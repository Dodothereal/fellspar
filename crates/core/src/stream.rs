//! Decides which land exists at which detail, and keeps workers busy making it.
//!
//! Space is a quadtree. Leaves near the player are full-detail columns that go
//! through generate → light → mesh and stay editable. Leaves further out are
//! distant columns that are generated and meshed in a single job. When the
//! wanted leaves change, old meshes stay on screen until their replacements are
//! complete, so the ground never flickers or opens up.

use crate::chunk::*;
use crate::light::light_column;
use crate::mesh::{Links, Patch, SectionMesh, Volume, mesh, mesh_far};
use crate::world::{LightStack, Loaded, World};
use crate::worldgen::column::generate;
use crate::worldgen::far::{MAX_LEVEL, Overlay, Skyline, generate_far};
use crate::worldgen::{Dimension, Generator};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// A square of land at some detail level. Level 0 is a full-detail column.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Node {
    pub level: u8,
    pub x: i32,
    pub z: i32,
}

impl Node {
    fn column(p: ColPos) -> Self {
        Self { level: 0, x: p.x, z: p.z }
    }
    fn parent(self) -> Self {
        Self { level: self.level + 1, x: self.x >> 1, z: self.z >> 1 }
    }
    pub fn size(self) -> i32 {
        32 << self.level
    }
    fn children(self) -> [Node; 4] {
        let f = |dx, dz| Node { level: self.level - 1, x: self.x * 2 + dx, z: self.z * 2 + dz };
        [f(0, 0), f(1, 0), f(0, 1), f(1, 1)]
    }
    /// Distance in blocks from a point to this square, 0 inside.
    fn distance(self, px: f64, pz: f64) -> f64 {
        let s = self.size() as f64;
        let (x0, z0) = (self.x as f64 * s, self.z as f64 * s);
        let dx = (x0 - px).max(px - (x0 + s)).max(0.0);
        let dz = (z0 - pz).max(pz - (z0 + s)).max(0.0);
        (dx * dx + dz * dz).sqrt()
    }
}

/// Saved player edits for a column, applied on top of generated terrain.
pub type EditSource = Arc<dyn Fn(&mut Column) -> u32 + Send + Sync>;
pub type CheckedEditSource = Arc<dyn Fn(&mut Column) -> std::io::Result<u32> + Send + Sync>;

type MeshInputs = ([Arc<Column>; 9], [Arc<LightStack>; 9]);

enum Job {
    Generate(ColPos),
    Light(ColPos, Box<[Arc<Column>; 9]>, u32),
    Mesh(ColPos, Box<MeshInputs>, u32),
    Far(Node),
}

enum Done {
    ReadFailed(ColPos, String),
    Generate(Column, u32, Option<Arc<Skyline>>, Option<Box<Skyline>>),
    Light(ColPos, LightStack, u32),
    Mesh(ColPos, Vec<(u8, SectionMesh)>, [Links; SY], u32),
    Far(Node, Vec<(i32, SectionMesh)>, i32),
}

/// Identity without the (potentially large) inputs or output of a job.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Generate(ColPos),
    Light(ColPos),
    Mesh(Node),
}

impl Request {
    fn node(self) -> Node {
        match self {
            Self::Generate(p) | Self::Light(p) => Node::column(p),
            Self::Mesh(n) => n,
        }
    }
}

impl Job {
    fn request(&self) -> Request {
        match self {
            Self::Generate(p) => Request::Generate(*p),
            Self::Light(p, ..) => Request::Light(*p),
            Self::Mesh(p, ..) => Request::Mesh(Node::column(*p)),
            Self::Far(n) => Request::Mesh(*n),
        }
    }
}

impl Done {
    fn quads(&self) -> usize {
        match self {
            Self::Mesh(_, sections, ..) => sections.iter().map(|(_, m)| m.quads.len()).sum(),
            Self::Far(_, sections, ..) => sections.iter().map(|(_, m)| m.quads.len()).sum(),
            _ => 0,
        }
    }

    fn request(&self) -> Request {
        match self {
            Self::Generate(col, ..) => Request::Generate(col.pos),
            Self::ReadFailed(p, _) => Request::Generate(*p),
            Self::Light(p, ..) => Request::Light(*p),
            Self::Mesh(p, ..) => Request::Mesh(Node::column(*p)),
            Self::Far(n, ..) => Request::Mesh(*n),
        }
    }
}

struct Entry {
    /// Smaller runs first.
    rank: i64,
    job: Job,
}
impl PartialEq for Entry {
    fn eq(&self, o: &Self) -> bool {
        self.rank == o.rank
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Entry {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.rank.cmp(&self.rank)
    }
}

/// Time spent and items finished per stage, for the statistics overlay.
#[derive(Default)]
pub struct Counters {
    pub generate: AtomicU64,
    pub light: AtomicU64,
    pub mesh: AtomicU64,
    pub far: AtomicU64,
    pub busy_ns: AtomicU64,
}

/// A replan sees every request in exactly one of these three places. A worker
/// whose slot was cleared cannot publish, even if we have since flown back.
#[derive(Default)]
struct Queue {
    pending: BinaryHeap<Entry>,
    running: Vec<Option<Request>>,
    done: Vec<Done>,
    quads: usize,
}

impl Queue {
    /// About 4 MiB of uploads or 128 buffered results, plus jobs already
    /// running. Put backpressure on production instead of stockpiling meshes
    /// and whole columns when the game is busy or paused.
    fn full(&self) -> bool {
        self.done.len() >= 128 || self.quads >= 262_144
    }

    fn take_done(&mut self) -> Vec<Done> {
        self.quads = 0;
        std::mem::take(&mut self.done)
    }

    /// Smooth upload bursts after arrival. Leave excess meshes in the same
    /// bounded queue so backpressure, cancellation and overlay edits still
    /// see them. Never delay reads or jobs that unblock the next stage.
    fn take_frame(&mut self, progress: f32, upload: impl Fn(Node) -> bool) -> Vec<Done> {
        const FRAME_QUADS: usize = 65_536; // 1 MiB
        if self.quads <= FRAME_QUADS || progress <= 0.90 {
            return self.take_done();
        }
        let mut used = 0;
        let mut blocked = false;
        let mut batch = Vec::with_capacity(self.done.len());
        batch.extend(self.done.extract_if(.., |d| {
            let Request::Mesh(n) = d.request() else { return true };
            let count = d.quads();
            // Obsolete meshes can be cancelled or retried immediately.
            if upload(n) {
                // FIFO, allowing a single oversize mesh to make progress.
                blocked |= used != 0 && used + count > FRAME_QUADS;
                if blocked { return false; }
                used += count;
            }
            self.quads -= count;
            true
        }));
        batch
    }
}

struct Shared {
    queue: Mutex<Queue>,
    cancelled: Vec<AtomicBool>,
    wake: Condvar,
    stop: AtomicBool,
    generator: Arc<Generator>,
    edits: CheckedEditSource,
    /// What players have built, for land shown from afar.
    overlay: Overlay,
    counters: Counters,
}

/// Something the renderer must do.
pub enum SceneEvent {
    /// Replace everything drawn for a node. Sections are `(y index, mesh)` in
    /// units of the node's own voxels.
    Put(Node, Vec<(i32, SectionMesh)>),
    /// Replace one section of a full-detail column.
    PutSection(Node, i32, SectionMesh),
    Drop(Node),
}

#[derive(Clone, Copy, Debug)]
pub struct StreamConfig {
    /// Full-detail radius in 32-block columns.
    pub detail: f64,
    /// Horizon in blocks.
    pub horizon: f64,
    pub workers: usize,
}

impl Default for StreamConfig {
    fn default() -> Self {
        StreamConfig { detail: 9.0, horizon: 8192.0, workers: default_workers() }
    }
}

pub fn default_workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).max(2)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Generating,
    Generated,
    Lighting,
    Lit,
}

/// A part of the current draw list which can change before the next plan.
/// The range holds its stand-ins, or is empty for previously unseen ground.
struct Gap {
    node: Node,
    range: std::ops::Range<usize>,
}

/// Horizontal spans for the one-column light and two-column block aprons.
/// At each level a horizontal slice of the distance test is an interval
/// containing the focus X. Intersecting those tests down the tree, and then
/// padding neighbouring rows, keeps it an interval. Avoid hashing the same
/// nine neighbours for every column twice on every half-column crossing.
#[derive(Default)]
struct Apron {
    z0: i32,
    rows: Vec<(i32, i32)>,
}

impl Apron {
    fn fill(&mut self, leaves: &[ColPos], pad: i32) {
        self.rows.clear();
        let Some(z) = leaves.iter().map(|p| p.z).min() else { return };
        self.z0 = z - pad;
        for p in leaves {
            let first = (p.z - z) as usize;
            let end = first + 2 * pad as usize + 1;
            if self.rows.len() < end {
                self.rows.resize(end, (i32::MAX, i32::MIN));
            }
            for (lo, hi) in &mut self.rows[first..end] {
                *lo = (*lo).min(p.x - pad);
                *hi = (*hi).max(p.x + pad);
            }
        }
    }

    fn contains(&self, p: &ColPos) -> bool {
        self.rows.get(p.z.wrapping_sub(self.z0) as usize).is_some_and(|&(lo, hi)| lo <= p.x && p.x <= hi)
    }

    fn iter(&self) -> impl Iterator<Item = ColPos> + '_ {
        self.rows.iter().zip(self.z0..).flat_map(|(&(lo, hi), z)| (lo..=hi).map(move |x| ColPos::new(x, z)))
    }
}

pub struct Streamer {
    pub config: StreamConfig,
    shared: Arc<Shared>,
    threads: Vec<std::thread::JoinHandle<()>>,
    centre: Option<(i32, i32)>,
    focus: (f64, f64),

    /// Leaves the current position asks for.
    wanted: FxHashSet<Node>,
    interior: FxHashSet<Node>,
    /// Branches with old, finer meshes available as stand-ins.
    finer: FxHashSet<Node>,
    /// Ready meshes outside the wanted set, kept only while visible.
    stand_ins: FxHashSet<Node>,
    roots: Vec<Node>,
    /// Columns that must be generated / lit to support the full-detail leaves.
    want_lit: Apron,
    want_blocks: Apron,

    stage: FxHashMap<ColPos, Stage>,
    /// Pristine outlines for resident Cinder and Aether columns only.
    natural: FxHashMap<ColPos, Box<Skyline>>,
    meshing: FxHashSet<Node>,
    /// An edit arrived after a distant job could have sampled the overlay.
    refresh_far: FxHashSet<Node>,
    ready: FxHashSet<Node>,
    /// Submit newly unblocked neighbours together, once per update.
    pending: Vec<Entry>,
    /// Face links of full-detail sections, for cave culling.
    pub links: FxHashMap<ColPos, [Links; SY]>,
    /// Far terrain swaps do not change near cave connectivity.
    pub links_version: u64,
    /// Height below which each distant node is solid, for hiding land behind it.
    pub walls: FxHashMap<Node, i32>,
    /// Nodes to draw this frame.
    pub drawn: Vec<Node>,
    pub drawn_version: u64,
    pub events: Vec<SceneEvent>,
    dirty_tree: bool,
    gaps: Vec<Gap>,
    next_gaps: Vec<Gap>,
    next_drawn: Vec<Node>,
    /// Columns leaving the active area; the owner should save them.
    pub unloaded: Vec<(ColPos, Loaded)>,
    pub in_flight: usize,
    /// The first missing base. Failed columns are never admitted to World.
    pub read_error: Option<String>,
}

impl Streamer {
    pub fn new(config: StreamConfig, generator: Arc<Generator>, edits: EditSource) -> Streamer {
        Self::checked(config, generator, Arc::new(move |c| Ok(edits(c))))
    }

    pub fn checked(config: StreamConfig, generator: Arc<Generator>, edits: CheckedEditSource) -> Streamer {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue { running: vec![None; config.workers], ..Queue::default() }),
            cancelled: (0..config.workers).map(|_| AtomicBool::new(false)).collect(),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            generator,
            edits,
            overlay: Overlay::default(),
            counters: Counters::default(),
        });
        let threads = (0..config.workers)
            .map(|i| {
                let s = shared.clone();
                std::thread::Builder::new().name(format!("land-{i}")).stack_size(4 << 20).spawn(move || worker(&s, i)).expect("spawn worker")
            })
            .collect();
        Streamer {
            config,
            shared,
            threads,
            centre: None,
            focus: (0.0, 0.0),
            wanted: FxHashSet::default(),
            interior: FxHashSet::default(),
            finer: FxHashSet::default(),
            stand_ins: FxHashSet::default(),
            roots: Vec::new(),
            want_lit: Apron::default(),
            want_blocks: Apron::default(),
            stage: FxHashMap::default(),
            natural: FxHashMap::default(),
            meshing: FxHashSet::default(),
            refresh_far: FxHashSet::default(),
            ready: FxHashSet::default(),
            pending: Vec::new(),
            links: FxHashMap::default(),
            links_version: 0,
            walls: FxHashMap::default(),
            drawn: Vec::new(),
            drawn_version: 0,
            events: Vec::new(),
            dirty_tree: false,
            gaps: Vec::new(),
            next_gaps: Vec::new(),
            next_drawn: Vec::new(),
            unloaded: Vec::new(),
            in_flight: 0,
            read_error: None,
        }
    }

    pub fn counters(&self) -> &Counters {
        &self.shared.counters
    }

    /// Leave healthy work intact. Replanning will request just the gaps.
    pub fn retry_reads(&mut self) {
        self.read_error = None;
        self.centre = None;
    }

    /// Whether everything wanted from here is on screen.
    pub fn settled(&self) -> bool {
        self.read_error.is_none() && self.in_flight == 0 && self.centre.is_some() && self.ready.len() - self.stand_ins.len() == self.wanted.len()
    }

    /// Fraction of wanted leaves that are ready.
    pub fn progress(&self) -> f32 {
        if self.wanted.is_empty() {
            return 0.0;
        }
        (self.ready.len() - self.stand_ins.len()) as f32 / self.wanted.len() as f32
    }

    /// Change distances; takes effect on the next update.
    pub fn configure(&mut self, detail: f64, horizon: f64) {
        self.config.detail = detail;
        self.config.horizon = horizon;
        self.centre = None;
    }

    /// Advance streaming. Call once per frame with the viewer's position.
    pub fn update(&mut self, world: &mut World, px: f64, pz: f64) {
        self.focus = (px, pz);
        let here = ((px / 16.0).floor() as i32, (pz / 16.0).floor() as i32);
        let replan = self.centre != Some(here);
        let done = if replan {
            self.centre = Some(here);
            self.plan(world)
        } else {
            let mut queue = self.shared.queue.lock().unwrap();
            let full = queue.full();
            let done = self.take_completed(&mut queue);
            if full && !queue.full() && !queue.pending.is_empty() {
                self.shared.wake.notify_all();
            }
            done
        };
        if !done.is_empty() {
            self.collect(world, done);
        }
        self.submit();
        if !world.dirty.is_empty() {
            self.remesh(world);
        }
        if self.dirty_tree {
            self.dirty_tree = false;
            self.choose_drawn(replan);
        }
    }

    fn take_completed(&self, queue: &mut Queue) -> Vec<Done> {
        queue.take_frame(self.progress(), |n| self.wanted.contains(&n) && !self.refresh_far.contains(&n))
    }

    fn rank(&self, n: Node) -> i64 {
        let d = n.distance(self.focus.0, self.focus.1);
        // Near ground first, but let coarse far rings fill in early.
        (d / (1 << n.level) as f64 * 16.0) as i64
    }

    /// Show a changed column in distant land, redoing whatever already covers it.
    pub fn show_changes(&mut self, p: ColPos, s: Skyline) {
        self.set_skyline(p, Some(Arc::new(s)), &[]);
        self.submit();
    }

    fn set_skyline(&mut self, p: ColPos, line: Option<Arc<Skyline>>, batch: &[Done]) {
        let mut overlay = self.shared.overlay.write().unwrap();
        if let Some(line) = line {
            // The save loader may have supplied this same outline already.
            if overlay.get(&p).is_some_and(|s| s.top == line.top && s.block == line.block) {
                return;
            }
            overlay.insert(p, line);
        } else if overlay.remove(&p).is_none() {
            return;
        }
        drop(overlay);
        for level in 1..=MAX_LEVEL as u8 {
            let n = Node { level, x: p.x >> level, z: p.z >> level };
            if self.meshing.contains(&n) {
                // A queued job will already read the latest value. Coalesce
                // changes to an active or completed job into one follow-up.
                let q = self.shared.queue.lock().unwrap();
                if q.running.contains(&Some(Request::Mesh(n))) || q.done.iter().chain(batch).any(|d| d.request() == Request::Mesh(n)) {
                    self.refresh_far.insert(n);
                }
            } else if self.ready.contains(&n) {
                self.refresh_far.insert(n);
            }
        }
    }

    /// Recompute wanted leaves around the focus and request missing work.
    fn plan(&mut self, world: &mut World) -> Vec<Done> {
        // Note what was built before any distant view of it is made.
        for l in world.columns.values_mut() {
            if l.edited != 0 && l.shown != l.rev {
                l.shown = l.rev;
                let natural = self.natural.get(&l.col.pos).map(Box::as_ref);
                let line = Skyline::changes(&self.shared.generator, &l.col, natural);
                self.set_skyline(l.col.pos, line.map(Arc::new), &[]);
            }
        }
        let (px, pz) = self.focus;
        self.wanted.clear();
        self.interior.clear();
        let old_top = self.roots.first().map_or(0, |r| r.level);
        self.roots.clear();
        let top = (0..=MAX_LEVEL).find(|&l| self.config.detail * 32.0 * (1 << l) as f64 >= self.config.horizon).unwrap_or(MAX_LEVEL).max(1) as u8;
        let size = (32i32 << top) as f64;
        let h = self.config.horizon;
        let (x0, x1) = (((px - h) / size).floor() as i32, ((px + h) / size).floor() as i32);
        let (z0, z1) = (((pz - h) / size).floor() as i32, ((pz + h) / size).floor() as i32);
        let mut stack = Vec::new();
        let mut leaves = Vec::new();
        for z in z0..=z1 {
            for x in x0..=x1 {
                let n = Node { level: top, x, z };
                if n.distance(px, pz) <= h {
                    self.roots.push(n);
                    stack.push(n);
                }
            }
        }
        while let Some(n) = stack.pop() {
            let distance = n.distance(px, pz);
            if distance > h {
                continue;
            }
            if n.level > 0 && distance < self.config.detail * 32.0 * (1u32 << (n.level - 1)) as f64 {
                self.interior.insert(n);
                stack.extend(n.children());
            } else {
                self.wanted.insert(n);
                if n.level == 0 {
                    leaves.push(ColPos::new(n.x, n.z));
                }
            }
        }
        // A shorter horizon can put the old stand-in *above* a new root.
        // Keep it eligible until all the wanted ground below it is ready.
        for _ in top..old_top {
            for n in self.roots.drain(..) {
                let parent = n.parent();
                if self.interior.insert(parent) {
                    stack.push(parent);
                }
            }
            std::mem::swap(&mut stack, &mut self.roots);
        }

        // Only meshes already here can be finer than a wanted leaf. Index
        // their paths once, so a missing 4 km tile doesn't trigger a search
        // through all 16,384 full-detail columns below it on every frame.
        self.finer.clear();
        self.stand_ins.clear();
        for &n in self.ready.difference(&self.wanted) {
            self.stand_ins.insert(n);
            let mut child = n;
            while child.level < MAX_LEVEL as u8 && self.finer.insert(child.parent()) {
                child = child.parent();
            }
        }

        self.want_lit.fill(&leaves, 1);
        self.want_blocks.fill(&leaves, 2);

        let done = self.reprioritize();

        // Drop full-detail data that is no longer needed, with some slack so
        // pacing across a border does not thrash.
        let slack = self.config.detail * 32.0 + 160.0;
        let gone: Vec<ColPos> = world
            .columns
            .keys()
            .filter(|p| !self.want_blocks.contains(p) && Node::column(**p).distance(px, pz) > slack)
            .copied()
            .collect();
        for p in gone {
            if matches!(self.stage.get(&p), Some(Stage::Generated | Stage::Lit)) {
                self.stage.remove(&p);
                self.natural.remove(&p);
                if let Some(l) = world.columns.remove(&p) {
                    self.unloaded.push((p, l));
                }
                // Keep the mesh's cave links until the stand-in is dropped.
            }
        }

        for p in self.want_blocks.iter() {
            if let std::collections::hash_map::Entry::Vacant(v) = self.stage.entry(p) {
                v.insert(Stage::Generating);
                self.pending.push(Entry { rank: self.rank(Node::column(p)), job: Job::Generate(p) });
                self.in_flight += 1;
            }
        }
        for &n in &self.wanted {
            if n.level > 0 && !self.ready.contains(&n) && self.meshing.insert(n) {
                self.pending.push(Entry { rank: self.rank(n), job: Job::Far(n) });
                self.in_flight += 1;
            }
        }
        let lit: Vec<_> = self.want_lit.iter().filter(|p| self.stage.get(p) == Some(&Stage::Generated)).collect();
        for p in lit {
            self.try_light(world, p);
        }
        for p in leaves {
            self.try_mesh(world, p);
        }
        self.dirty_tree = true;
        done
    }

    /// Cancel obsolete work before evicting columns, including a light pass
    /// that would otherwise keep its entire neighbourhood alive after a jump.
    fn retain_request(&mut self, request: Request) -> bool {
        match request {
            Request::Generate(p) if !self.want_blocks.contains(&p) => {
                self.stage.remove(&p);
            }
            Request::Light(p) if !self.want_lit.contains(&p) => {
                self.stage.insert(p, Stage::Generated);
            }
            Request::Mesh(n) if !self.wanted.contains(&n) => {
                self.meshing.remove(&n);
                if n.level > 0 && self.ready.contains(&n) {
                    self.refresh_far.insert(n);
                } else {
                    self.refresh_far.remove(&n);
                }
            }
            _ => return true,
        }
        self.in_flight -= 1;
        false
    }

    fn reprioritize(&mut self) -> Vec<Done> {
        let shared = self.shared.clone();
        let mut queue = shared.queue.lock().unwrap();
        for (i, slot) in queue.running.iter_mut().enumerate() {
            if slot.is_some_and(|r| !self.retain_request(r)) {
                *slot = None;
                shared.cancelled[i].store(true, Ordering::Relaxed);
            }
        }
        let mut done = self.take_completed(&mut queue);
        let mut entries = std::mem::take(&mut queue.pending).into_vec();
        drop(queue);
        done.retain(|d| self.retain_request(d.request()));
        entries.retain_mut(|e| {
            let r = e.job.request();
            if !self.retain_request(r) {
                return false;
            }
            e.rank = self.rank(r.node());
            true
        });
        debug_assert!(self.pending.is_empty());
        self.pending = entries;
        done
    }

    fn enqueue(&mut self, job: Job) {
        self.pending.push(Entry { rank: self.rank(job.request().node()), job });
        self.in_flight += 1;
    }

    fn submit(&mut self) {
        if !self.refresh_far.is_empty() {
            let redo: Vec<_> = self.refresh_far.iter().copied().filter(|n| self.wanted.contains(n) && !self.meshing.contains(n)).collect();
            for n in redo {
                self.refresh_far.remove(&n);
                self.meshing.insert(n);
                self.enqueue(Job::Far(n));
            }
        }
        if self.pending.is_empty() {
            return;
        }
        let mut queue = self.shared.queue.lock().unwrap();
        let wake = if queue.full() { 0 } else { self.pending.len().min(queue.running.iter().filter(|r| r.is_none()).count()) };
        if queue.pending.is_empty() {
            queue.pending = std::mem::take(&mut self.pending).into();
        } else {
            queue.pending.extend(self.pending.drain(..));
        }
        drop(queue);
        if wake == self.threads.len() {
            self.shared.wake.notify_all();
        } else {
            for _ in 0..wake { self.shared.wake.notify_one(); }
        }
    }

    /// Check dependencies before allocating a job or cloning any Arcs.
    fn neighbours(world: &World, p: ColPos) -> Option<[&Loaded; 9]> {
        let mut cols = [world.columns.get(&p)?; 9];
        for (i, col) in cols.iter_mut().enumerate() {
            if i != 4 {
                *col = world.columns.get(&p.offset(i as i32 % 3 - 1, i as i32 / 3 - 1))?;
            }
        }
        Some(cols)
    }

    /// Queue a light pass once all nine columns exist.
    fn try_light(&mut self, world: &World, p: ColPos) {
        if self.stage.get(&p) != Some(&Stage::Generated) || !self.want_lit.contains(&p) {
            return;
        }
        let Some(cols) = Self::neighbours(world, p) else { return };
        let rev = cols.iter().fold(0u32, |a, l| a.wrapping_add(l.rev));
        self.stage.insert(p, Stage::Lighting);
        self.enqueue(Job::Light(p, Box::new(cols.map(|l| l.col.clone())), rev));
    }

    /// Queue meshing once all nine columns are lit.
    fn try_mesh(&mut self, world: &World, p: ColPos) {
        let n = Node::column(p);
        if !self.wanted.contains(&n) || self.ready.contains(&n) || self.meshing.contains(&n) {
            return;
        }
        let Some(cols) = Self::neighbours(world, p) else { return };
        if cols.iter().any(|l| l.light.is_none()) {
            return;
        }
        let rev = cols.iter().fold(0u32, |a, l| a.wrapping_add(l.rev));
        self.meshing.insert(n);
        let data = (cols.map(|l| l.col.clone()), cols.map(|l| l.light.clone().unwrap()));
        self.enqueue(Job::Mesh(p, Box::new(data), rev));
    }

    fn patch_rev(world: &World, p: ColPos) -> u32 {
        (0..9).filter_map(|i| world.columns.get(&p.offset(i % 3 - 1, i / 3 - 1))).fold(0u32, |a, l| a.wrapping_add(l.rev))
    }

    fn collect(&mut self, world: &mut World, done: Vec<Done>) {
        self.in_flight -= done.len();
        // Apply restored outlines before accepting any distant meshes that
        // completed in the same batch, regardless of worker completion order.
        for d in &done {
            if let Done::Generate(col, edited, line, _) = d && *edited != 0 {
                self.set_skyline(col.pos, line.clone(), &done);
            }
        }
        for d in done {
            match d {
                Done::ReadFailed(p, reason) => {
                    self.stage.remove(&p);
                    if self.want_blocks.contains(&p) { self.read_error.get_or_insert(reason); }
                }
                Done::Generate(col, edited, _, natural) => {
                    let p = col.pos;
                    if let Some(natural) = natural {
                        self.natural.insert(p, natural);
                    }
                    self.stage.insert(p, Stage::Generated);
                    world.columns.insert(p, Loaded { col: Arc::new(col), light: None, rev: 0, edited, unsaved: false, shown: 0 });
                    for i in 0..9 {
                        self.try_light(world, p.offset(i % 3 - 1, i / 3 - 1));
                    }
                }
                Done::Light(p, light, rev) => {
                    if Self::patch_rev(world, p) != rev {
                        // A neighbour changed while we worked; run it again.
                        self.stage.insert(p, Stage::Generated);
                        self.try_light(world, p);
                        continue;
                    }
                    let Some(l) = world.columns.get_mut(&p) else { continue };
                    l.light = Some(Arc::new(light));
                    self.stage.insert(p, Stage::Lit);
                    for i in 0..9 {
                        self.try_mesh(world, p.offset(i % 3 - 1, i / 3 - 1));
                    }
                }
                Done::Mesh(p, sections, links, rev) => {
                    let n = Node::column(p);
                    self.meshing.remove(&n);
                    if !self.wanted.contains(&n) {
                        continue;
                    }
                    self.ready.insert(n);
                    self.links.insert(p, links);
                    self.links_version += 1;
                    if let Some(l) = world.columns.get(&p) {
                        self.walls.insert(n, l.col.wall as i32);
                    }
                    self.events.push(SceneEvent::Put(n, sections.into_iter().map(|(s, m)| (s as i32 + SY_MIN, m)).collect()));
                    if Self::patch_rev(world, p) != rev {
                        world.dirty.extend((0..SY as u8).map(|s| (p, s)));
                    }
                    self.dirty_tree = true;
                }
                Done::Far(n, sections, wall) => {
                    self.meshing.remove(&n);
                    if !self.wanted.contains(&n) || self.refresh_far.contains(&n) {
                        continue;
                    }
                    self.ready.insert(n);
                    self.walls.insert(n, wall);
                    self.events.push(SceneEvent::Put(n, sections));
                    self.dirty_tree = true;
                }
            }
        }
    }

    /// Rebuild edited sections right now, so the change shows this frame.
    fn remesh(&mut self, world: &mut World) {
        let dirty: Vec<(ColPos, u8)> = world.dirty.drain().filter(|(p, _)| self.ready.contains(&Node::column(*p))).collect();
        let build = |&(p, s): &(ColPos, u8)| -> Option<(ColPos, u8, SectionMesh)> {
            let cols = Self::neighbours(world, p)?;
            if cols.iter().any(|c| c.light.is_none()) {
                return None;
            }
            let patch = Patch {
                blocks: std::array::from_fn(|i| &cols[i].col.blocks),
                light: std::array::from_fn(|i| &**cols[i].light.as_ref().unwrap()),
            };
            Some((p, s, build_section(&patch, p, s as usize)))
        };
        let built: Vec<_> = if dirty.len() < 3 {
            dirty.iter().filter_map(build).collect()
        } else {
            use rayon::prelude::*;
            dirty.par_iter().filter_map(build).collect()
        };
        for (p, s, m) in built {
            if let Some(l) = world.columns.get(&p) {
                self.walls.insert(Node::column(p), l.col.wall as i32);
            }
            if let Some(l) = self.links.get_mut(&p) && l[s as usize] != m.links {
                l[s as usize] = m.links;
                self.links_version += 1;
                self.drawn_version += 1;
            }
            self.events.push(SceneEvent::PutSection(Node::column(p), s as i32 + SY_MIN, m));
        }
    }

    /// Pick meshes to draw: the wanted leaf where it is ready, otherwise the
    /// best stand-in that still covers the same ground.
    fn choose_drawn(&mut self, replan: bool) {
        let mut out = std::mem::take(&mut self.next_drawn);
        let mut gaps = std::mem::take(&mut self.next_gaps);
        out.clear();
        gaps.clear();
        if replan {
            for &r in &self.roots {
                self.cover(r, &mut out, &mut gaps);
            }
        } else {
            // Until the next plan, ready wanted leaves can only accumulate.
            // Copy complete runs in tree order and reconsider just the gaps.
            let mut start = 0;
            for gap in &self.gaps {
                out.extend_from_slice(&self.drawn[start..gap.range.start]);
                self.cover(gap.node, &mut out, &mut gaps);
                start = gap.range.end;
            }
            out.extend_from_slice(&self.drawn[start..]);
        }
        if !self.stand_ins.is_empty() {
            let mut obsolete = std::mem::take(&mut self.stand_ins);
            for gap in &gaps {
                for &n in &out[gap.range.clone()] {
                    obsolete.remove(&n);
                    self.stand_ins.insert(n);
                }
            }
            for n in obsolete {
                self.ready.remove(&n);
                self.walls.remove(&n);
                self.refresh_far.remove(&n);
                if n.level == 0 {
                    self.links.remove(&ColPos::new(n.x, n.z));
                    self.links_version += 1;
                }
                self.events.push(SceneEvent::Drop(n));
            }
        }
        if self.drawn != out {
            std::mem::swap(&mut self.drawn, &mut out);
            self.drawn_version += 1;
        }
        self.next_drawn = out;
        self.next_gaps = std::mem::replace(&mut self.gaps, gaps);
    }

    fn cover(&self, n: Node, out: &mut Vec<Node>, gaps: &mut Vec<Gap>) -> bool {
        if self.interior.contains(&n) {
            let mark = out.len();
            let first_gap = gaps.len();
            let mut all = true;
            for c in n.children() {
                all &= self.cover(c, out, gaps);
            }
            if !all && self.ready.contains(&n) {
                out.truncate(mark);
                out.push(n);
                // This entire branch must switch as a unit.
                gaps.truncate(first_gap);
                gaps.push(Gap { node: n, range: mark..out.len() });
                return true;
            }
            return all;
        }
        // Outside the planned horizon. Use the same footprint until the
        // next plan, even if the viewer moved within the current half-column.
        if !self.wanted.contains(&n) {
            return true;
        }
        if self.ready.contains(&n) {
            out.push(n);
            return true;
        }
        // Wanted but not here yet: any finer meshes left over from before?
        let mark = out.len();
        let all = n.level > 0 && self.leftovers(n, out);
        gaps.push(Gap { node: n, range: mark..out.len() });
        all
    }

    fn leftovers(&self, n: Node, out: &mut Vec<Node>) -> bool {
        if !self.finer.contains(&n) {
            return false;
        }
        let mut all = true;
        for c in n.children() {
            if self.ready.contains(&c) {
                out.push(c);
            } else {
                all &= c.level > 0 && self.leftovers(c, out);
            }
        }
        all
    }
}

impl Drop for Streamer {
    fn drop(&mut self) {
        let abandoned = {
            let mut queue = self.shared.queue.lock().unwrap();
            self.shared.stop.store(true, Ordering::Relaxed);
            (std::mem::take(&mut queue.pending), queue.take_done())
        };
        self.shared.wake.notify_all();
        // Release old world data outside the lock while active jobs stop.
        drop(abandoned);
        self.events.clear();
        self.unloaded.clear();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

thread_local!(static VOLUME: RefCell<Volume> = RefCell::new(Volume::default()));

/// Mesh one section, returning an empty mesh with correct links when there is
/// nothing to draw.
fn build_section(p: &Patch, pos: ColPos, s: usize) -> SectionMesh {
    VOLUME.with(|v| {
        let v = &mut *v.borrow_mut();
        if v.gather(p, pos, s) {
            mesh(v)
        } else {
            let open = p.blocks[4][s].uniform() == Some(crate::block::id::AIR);
            SectionMesh { links: if open { Links::ALL } else { Links::default() }, ..Default::default() }
        }
    })
}

fn worker(s: &Shared, id: usize) {
    let cancelled = || s.stop.load(Ordering::Relaxed) || s.cancelled[id].load(Ordering::Relaxed);
    loop {
        let job = {
            let mut q = s.queue.lock().unwrap();
            loop {
                if s.stop.load(Ordering::Relaxed) {
                    return;
                }
                if !q.full() && let Some(e) = q.pending.pop() {
                    q.running[id] = Some(e.job.request());
                    s.cancelled[id].store(false, Ordering::Relaxed);
                    break e.job;
                }
                q = s.wake.wait(q).unwrap();
            }
        };
        let t = Instant::now();
        let done = execute(s, job, cancelled);
        s.counters.busy_ns.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        let Some(done) = done else { continue };
        let mut q = s.queue.lock().unwrap();
        if q.running[id].take().is_some() && !s.stop.load(Ordering::Relaxed) {
            q.quads += done.quads();
            q.done.push(done);
        }
    }
}

fn execute(s: &Shared, job: Job, cancelled: impl Fn() -> bool) -> Option<Done> {
    if cancelled() {
        return None;
    }
    let c = &s.counters;
    Some(match job {
        Job::Generate(p) => {
            let mut col = generate(&s.generator, p);
            if cancelled() {
                return None;
            }
            // Keep just the visible height and material (3 KiB), including
            // generated structures, before the loader replaces any sections.
            let natural = (s.generator.dimension != Dimension::Surface).then(|| Skyline::natural(&col));
            let edited = match (s.edits)(&mut col) {
                Ok(mask) => mask,
                Err(e) => return Some(Done::ReadFailed(p, e.to_string())),
            };
            // A saved town can contain hundreds of edited columns. Sample
            // their outlines here instead of on the first frame that moves.
            let line = if edited != 0 && !cancelled() { Skyline::changes(&s.generator, &col, natural.as_deref()).map(Arc::new) } else { None };
            c.generate.fetch_add(1, Ordering::Relaxed);
            Done::Generate(col, edited, line, natural)
        }
        Job::Light(p, cols, rev) => {
            let l = light_column(&std::array::from_fn(|i| &*cols[i]));
            c.light.fetch_add(1, Ordering::Relaxed);
            Done::Light(p, l, rev)
        }
        Job::Mesh(p, data, rev) => {
            let (cols, lights) = &*data;
            let patch = Patch { blocks: std::array::from_fn(|i| &cols[i].blocks), light: std::array::from_fn(|i| &*lights[i]) };
            let mut links = [Links::default(); SY];
            let mut out = Vec::new();
            for (sec, link) in links.iter_mut().enumerate() {
                if cancelled() {
                    return None;
                }
                let m = build_section(&patch, p, sec);
                *link = m.links;
                if !m.quads.is_empty() {
                    out.push((sec as u8, m));
                }
            }
            c.mesh.fetch_add(1, Ordering::Relaxed);
            Done::Mesh(p, out, links, rev)
        }
        Job::Far(n) => {
            let f = generate_far(&s.generator, n.level as u32, n.x, n.z, Some(&s.overlay));
            if cancelled() {
                return None;
            }
            let m = mesh_far(&f);
            c.far.fetch_add(1, Ordering::Relaxed);
            Done::Far(n, m, f.wall)
        }
    })
}

#[cfg(test)]
mod tests;
