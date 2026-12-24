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
use crate::worldgen::Generator;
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

enum Job {
    Generate(ColPos),
    Light(ColPos, Box<[Arc<Column>; 9]>, u32),
    Mesh(ColPos, Box<([Arc<Column>; 9], [Arc<LightStack>; 9])>, u32),
    Far(Node),
}

enum Done {
    Generate(Column, u32),
    Light(ColPos, LightStack, u32),
    Mesh(ColPos, Vec<(u8, SectionMesh)>, [Links; SY], u32),
    Far(Node, Vec<(i32, SectionMesh)>, i32),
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

struct Shared {
    queue: Mutex<BinaryHeap<Entry>>,
    wake: Condvar,
    done: Mutex<Vec<Done>>,
    stop: AtomicBool,
    generator: Arc<Generator>,
    edits: EditSource,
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

pub struct Streamer {
    pub config: StreamConfig,
    shared: Arc<Shared>,
    threads: Vec<std::thread::JoinHandle<()>>,
    centre: Option<(i32, i32)>,
    focus: (f64, f64),

    /// Leaves the current position asks for.
    wanted: FxHashSet<Node>,
    interior: FxHashSet<Node>,
    roots: Vec<Node>,
    /// Columns that must be generated / lit to support the full-detail leaves.
    want_lit: FxHashSet<ColPos>,
    want_blocks: FxHashSet<ColPos>,

    stage: FxHashMap<ColPos, Stage>,
    meshing: FxHashSet<Node>,
    ready: FxHashSet<Node>,
    /// Face links of full-detail sections, for cave culling.
    pub links: FxHashMap<ColPos, [Links; SY]>,
    /// Height below which each distant node is solid, for hiding land behind it.
    pub walls: FxHashMap<Node, i32>,
    /// Nodes to draw this frame.
    pub drawn: Vec<Node>,
    pub drawn_version: u64,
    pub events: Vec<SceneEvent>,
    dirty_tree: bool,
    /// Columns leaving the active area; the owner should save them.
    pub unloaded: Vec<(ColPos, Loaded)>,
    pub in_flight: usize,
}

impl Streamer {
    pub fn new(config: StreamConfig, generator: Arc<Generator>, edits: EditSource) -> Streamer {
        let shared = Arc::new(Shared {
            queue: Mutex::new(BinaryHeap::new()),
            wake: Condvar::new(),
            done: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            generator,
            edits,
            overlay: Overlay::default(),
            counters: Counters::default(),
        });
        let threads = (0..config.workers)
            .map(|i| {
                let s = shared.clone();
                std::thread::Builder::new().name(format!("land-{i}")).stack_size(4 << 20).spawn(move || worker(&s)).expect("spawn worker")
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
            roots: Vec::new(),
            want_lit: FxHashSet::default(),
            want_blocks: FxHashSet::default(),
            stage: FxHashMap::default(),
            meshing: FxHashSet::default(),
            ready: FxHashSet::default(),
            links: FxHashMap::default(),
            walls: FxHashMap::default(),
            drawn: Vec::new(),
            drawn_version: 0,
            events: Vec::new(),
            dirty_tree: false,
            unloaded: Vec::new(),
            in_flight: 0,
        }
    }

    pub fn counters(&self) -> &Counters {
        &self.shared.counters
    }

    /// Whether everything wanted from here is on screen.
    pub fn settled(&self) -> bool {
        self.in_flight == 0 && self.centre.is_some() && self.wanted.iter().all(|n| self.ready.contains(n))
    }

    /// Fraction of wanted leaves that are ready.
    pub fn progress(&self) -> f32 {
        if self.wanted.is_empty() {
            return 0.0;
        }
        self.wanted.iter().filter(|n| self.ready.contains(n)).count() as f32 / self.wanted.len() as f32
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
        if self.centre != Some(here) {
            self.centre = Some(here);
            self.plan(world);
        }
        let done = std::mem::take(&mut *self.shared.done.lock().unwrap());
        if !done.is_empty() {
            self.collect(world, done);
        }
        if !world.dirty.is_empty() {
            self.remesh(world);
        }
        if self.dirty_tree {
            self.dirty_tree = false;
            self.choose_drawn();
        }
    }

    fn rank(&self, n: Node) -> i64 {
        let d = n.distance(self.focus.0, self.focus.1);
        // Near ground first, but let coarse far rings fill in early.
        (d / (1 << n.level) as f64 * 16.0) as i64
    }

    /// Show a changed column in distant land, redoing whatever already covers it.
    pub fn show_changes(&mut self, p: ColPos, s: Skyline) {
        self.shared.overlay.write().unwrap().insert(p, Arc::new(s));
        let mut jobs = Vec::new();
        for level in 1..=MAX_LEVEL as u8 {
            let n = Node { level, x: p.x >> level, z: p.z >> level };
            if self.ready.contains(&n) && self.wanted.contains(&n) && self.meshing.insert(n) {
                jobs.push((n, Job::Far(n)));
            }
        }
        self.submit(jobs);
    }

    /// Recompute wanted leaves around the focus and request missing work.
    fn plan(&mut self, world: &mut World) {
        // Note what was built before any distant view of it is made.
        for l in world.columns.values_mut() {
            if l.edited != 0 && l.shown != l.rev {
                l.shown = l.rev;
                let line = Skyline::of(&self.shared.generator, &l.col);
                let mut o = self.shared.overlay.write().unwrap();
                match line {
                    Some(s) => {
                        o.insert(l.col.pos, Arc::new(s));
                    }
                    None => {
                        o.remove(&l.col.pos);
                    }
                }
            }
        }
        let (px, pz) = self.focus;
        self.wanted.clear();
        self.interior.clear();
        self.roots.clear();
        let top = (0..=MAX_LEVEL).find(|&l| self.config.detail * 32.0 * (1 << l) as f64 >= self.config.horizon).unwrap_or(MAX_LEVEL).max(1) as u8;
        let size = (32i32 << top) as f64;
        let h = self.config.horizon;
        let (x0, x1) = (((px - h) / size).floor() as i32, ((px + h) / size).floor() as i32);
        let (z0, z1) = (((pz - h) / size).floor() as i32, ((pz + h) / size).floor() as i32);
        let mut stack = Vec::new();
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
            if n.level > 0 && n.distance(px, pz) < self.config.detail * 32.0 * (1u32 << (n.level - 1)) as f64 {
                self.interior.insert(n);
                stack.extend(n.children());
            } else if n.distance(px, pz) <= h {
                self.wanted.insert(n);
            } else {
                // Beyond the horizon: counts as covered.
                self.interior.insert(n);
            }
        }

        self.want_lit.clear();
        self.want_blocks.clear();
        for n in &self.wanted {
            if n.level == 0 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        self.want_lit.insert(ColPos::new(n.x + dx, n.z + dz));
                    }
                }
            }
        }
        for c in &self.want_lit {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    self.want_blocks.insert(c.offset(dx, dz));
                }
            }
        }

        // Forget queued work nobody wants any more.
        {
            let mut q = self.shared.queue.lock().unwrap();
            let old = std::mem::take(&mut *q);
            let mut keep = Vec::with_capacity(old.len());
            for e in old.into_vec() {
                let (wanted, node) = match &e.job {
                    Job::Generate(p) => (self.want_blocks.contains(p), Node { level: 0, x: p.x, z: p.z }),
                    Job::Light(p, ..) => (self.want_lit.contains(p), Node { level: 0, x: p.x, z: p.z }),
                    Job::Mesh(p, ..) => (self.wanted.contains(&Node { level: 0, x: p.x, z: p.z }), Node { level: 0, x: p.x, z: p.z }),
                    Job::Far(n) => (self.wanted.contains(n), *n),
                };
                if wanted {
                    keep.push(Entry { rank: self.rank(node), job: e.job });
                    continue;
                }
                self.in_flight -= 1;
                match e.job {
                    Job::Generate(p) => {
                        self.stage.remove(&p);
                    }
                    Job::Light(p, ..) => {
                        self.stage.insert(p, Stage::Generated);
                    }
                    Job::Mesh(..) | Job::Far(_) => {
                        self.meshing.remove(&node);
                    }
                }
            }
            *q = keep.into();
        }

        // Drop full-detail data that is no longer needed, with some slack so
        // pacing across a border does not thrash.
        let slack = self.config.detail * 32.0 + 160.0;
        let gone: Vec<ColPos> = world
            .columns
            .keys()
            .filter(|p| !self.want_blocks.contains(p) && Node { level: 0, x: p.x, z: p.z }.distance(px, pz) > slack)
            .copied()
            .collect();
        for p in gone {
            if matches!(self.stage.get(&p), Some(Stage::Generated | Stage::Lit)) {
                self.stage.remove(&p);
                if let Some(l) = world.columns.remove(&p) {
                    self.unloaded.push((p, l));
                }
                let n = Node { level: 0, x: p.x, z: p.z };
                if self.ready.contains(&n) {
                    // Its mesh may still be on screen as a stand-in; it can stay
                    // until the coarser replacement arrives.
                    self.links.remove(&p);
                }
            }
        }

        let mut jobs = Vec::new();
        for &p in &self.want_blocks {
            if let std::collections::hash_map::Entry::Vacant(v) = self.stage.entry(p) {
                v.insert(Stage::Generating);
                jobs.push((Node { level: 0, x: p.x, z: p.z }, Job::Generate(p)));
            }
        }
        for &n in &self.wanted {
            if n.level > 0 && !self.ready.contains(&n) && self.meshing.insert(n) {
                jobs.push((n, Job::Far(n)));
            }
        }
        self.submit(jobs);
        let lit: Vec<ColPos> = self.want_lit.iter().copied().collect();
        for p in lit {
            self.try_light(world, p);
        }
        let leaves: Vec<Node> = self.wanted.iter().filter(|n| n.level == 0).copied().collect();
        for n in leaves {
            self.try_mesh(world, ColPos::new(n.x, n.z));
        }
        self.dirty_tree = true;
    }

    fn submit(&mut self, jobs: Vec<(Node, Job)>) {
        if jobs.is_empty() {
            return;
        }
        self.in_flight += jobs.len();
        let ranked: Vec<Entry> = jobs.into_iter().map(|(n, job)| Entry { rank: self.rank(n), job }).collect();
        let many = ranked.len() > 1;
        self.shared.queue.lock().unwrap().extend(ranked);
        if many { self.shared.wake.notify_all() } else { self.shared.wake.notify_one() }
    }

    /// Queue a light pass once all nine columns exist.
    fn try_light(&mut self, world: &World, p: ColPos) {
        if self.stage.get(&p) != Some(&Stage::Generated) || !self.want_lit.contains(&p) {
            return;
        }
        let mut rev = 0u32;
        let mut cols = Vec::with_capacity(9);
        for i in 0..9 {
            let Some(l) = world.columns.get(&p.offset(i % 3 - 1, i / 3 - 1)) else { return };
            rev = rev.wrapping_add(l.rev);
            cols.push(l.col.clone());
        }
        self.stage.insert(p, Stage::Lighting);
        let cols: [Arc<Column>; 9] = cols.try_into().ok().unwrap();
        self.submit(vec![(Node { level: 0, x: p.x, z: p.z }, Job::Light(p, Box::new(cols), rev))]);
    }

    /// Queue meshing once all nine columns are lit.
    fn try_mesh(&mut self, world: &World, p: ColPos) {
        let n = Node { level: 0, x: p.x, z: p.z };
        if !self.wanted.contains(&n) || self.ready.contains(&n) || self.meshing.contains(&n) {
            return;
        }
        let mut rev = 0u32;
        let mut cols = Vec::with_capacity(9);
        let mut lights = Vec::with_capacity(9);
        for i in 0..9 {
            let Some(l) = world.columns.get(&p.offset(i % 3 - 1, i / 3 - 1)) else { return };
            let Some(li) = &l.light else { return };
            rev = rev.wrapping_add(l.rev);
            cols.push(l.col.clone());
            lights.push(li.clone());
        }
        self.meshing.insert(n);
        let data = (cols.try_into().ok().unwrap(), lights.try_into().ok().unwrap());
        self.submit(vec![(n, Job::Mesh(p, Box::new(data), rev))]);
    }

    fn patch_rev(world: &World, p: ColPos) -> u32 {
        (0..9).filter_map(|i| world.columns.get(&p.offset(i % 3 - 1, i / 3 - 1))).fold(0u32, |a, l| a.wrapping_add(l.rev))
    }

    fn collect(&mut self, world: &mut World, done: Vec<Done>) {
        self.in_flight -= done.len();
        for d in done {
            match d {
                Done::Generate(col, edited) => {
                    let p = col.pos;
                    self.stage.insert(p, Stage::Generated);
                    world.columns.insert(p, Loaded { col: Arc::new(col), light: None, rev: 0, edited, unsaved: false, shown: u32::MAX });
                    for i in 0..9 {
                        self.try_light(world, p.offset(i % 3 - 1, i / 3 - 1));
                    }
                }
                Done::Light(p, light, rev) => {
                    let Some(l) = world.columns.get_mut(&p) else { continue };
                    l.light = Some(Arc::new(light));
                    self.stage.insert(p, Stage::Lit);
                    if Self::patch_rev(world, p) != rev {
                        // A neighbour changed while we worked; run it again.
                        self.stage.insert(p, Stage::Generated);
                        self.try_light(world, p);
                        continue;
                    }
                    for i in 0..9 {
                        self.try_mesh(world, p.offset(i % 3 - 1, i / 3 - 1));
                    }
                }
                Done::Mesh(p, sections, links, rev) => {
                    let n = Node { level: 0, x: p.x, z: p.z };
                    self.meshing.remove(&n);
                    if !self.wanted.contains(&n) {
                        continue;
                    }
                    self.ready.insert(n);
                    self.links.insert(p, links);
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
                    if !self.wanted.contains(&n) {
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
        let dirty: Vec<(ColPos, u8)> = world
            .dirty
            .drain()
            .filter(|(p, _)| self.ready.contains(&Node { level: 0, x: p.x, z: p.z }))
            .collect();
        let build = |&(p, s): &(ColPos, u8)| -> Option<(ColPos, u8, SectionMesh)> {
            let cols: Vec<&Loaded> = (0..9).filter_map(|i| world.columns.get(&p.offset(i % 3 - 1, i / 3 - 1))).collect();
            if cols.len() < 9 || cols.iter().any(|c| c.light.is_none()) {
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
                self.walls.insert(Node { level: 0, x: p.x, z: p.z }, l.col.wall as i32);
            }
            if let Some(l) = self.links.get_mut(&p) {
                if l[s as usize] != m.links {
                    l[s as usize] = m.links;
                    self.drawn_version += 1;
                }
            }
            self.events.push(SceneEvent::PutSection(Node { level: 0, x: p.x, z: p.z }, s as i32 + SY_MIN, m));
        }
    }

    /// Pick meshes to draw: the wanted leaf where it is ready, otherwise the
    /// best stand-in that still covers the same ground.
    fn choose_drawn(&mut self) {
        let mut out = Vec::with_capacity(self.wanted.len() + 64);
        let roots = std::mem::take(&mut self.roots);
        for &r in &roots {
            self.cover(r, &mut out);
        }
        self.roots = roots;
        let keep: FxHashSet<Node> = out.iter().copied().collect();
        let gone: Vec<Node> = self.ready.iter().filter(|n| !keep.contains(n) && !self.wanted.contains(n)).copied().collect();
        for n in gone {
            self.ready.remove(&n);
            self.walls.remove(&n);
            if n.level == 0 {
                self.links.remove(&ColPos::new(n.x, n.z));
            }
            self.events.push(SceneEvent::Drop(n));
        }
        self.drawn = out;
        self.drawn_version += 1;
    }

    fn cover(&self, n: Node, out: &mut Vec<Node>) -> bool {
        if self.interior.contains(&n) {
            if n.level == 0 || n.distance(self.focus.0, self.focus.1) > self.config.horizon {
                return true;
            }
            let mark = out.len();
            let mut all = true;
            for c in n.children() {
                all &= self.cover(c, out);
            }
            if !all && self.ready.contains(&n) {
                out.truncate(mark);
                out.push(n);
                return true;
            }
            return all;
        }
        if self.ready.contains(&n) {
            out.push(n);
            return true;
        }
        // Wanted but not here yet: any finer meshes left over from before?
        n.level > 0 && self.leftovers(n, out)
    }

    fn leftovers(&self, n: Node, out: &mut Vec<Node>) -> bool {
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
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.queue.lock().unwrap().clear();
        self.shared.wake.notify_all();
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

fn worker(s: &Shared) {
    loop {
        let job = {
            let mut q = s.queue.lock().unwrap();
            loop {
                if s.stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(e) = q.pop() {
                    break e.job;
                }
                q = s.wake.wait(q).unwrap();
            }
        };
        let t = Instant::now();
        let c = &s.counters;
        let done = match job {
            Job::Generate(p) => {
                let mut col = generate(&s.generator, p);
                let edited = (s.edits)(&mut col);
                c.generate.fetch_add(1, Ordering::Relaxed);
                Done::Generate(col, edited)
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
                for sec in 0..SY {
                    let m = build_section(&patch, p, sec);
                    links[sec] = m.links;
                    if !m.quads.is_empty() {
                        out.push((sec as u8, m));
                    }
                }
                c.mesh.fetch_add(1, Ordering::Relaxed);
                Done::Mesh(p, out, links, rev)
            }
            Job::Far(n) => {
                let f = generate_far(&s.generator, n.level as u32, n.x, n.z, Some(&s.overlay));
                let m = mesh_far(&f);
                c.far.fetch_add(1, Ordering::Relaxed);
                Done::Far(n, m, f.wall)
            }
        };
        c.busy_ns.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        s.done.lock().unwrap().push(done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Streamer, w: &mut World, x: f64, z: f64) {
        for _ in 0..20_000 {
            s.update(w, x, z);
            if s.settled() && !s.dirty_tree {
                s.update(w, x, z);
                return;
            }
            std::thread::sleep(std::time::Duration::from_micros(500));
        }
        panic!("streaming never settled: {:.2}", s.progress());
    }

    /// Every drawn node covers its own ground exactly once.
    fn check_cover(s: &Streamer) {
        let mut seen = FxHashSet::default();
        for n in &s.drawn {
            assert!(s.ready.contains(n));
            assert!(seen.insert(*n));
            let mut p = *n;
            while p.level < MAX_LEVEL as u8 {
                p = Node { level: p.level + 1, x: p.x >> 1, z: p.z >> 1 };
                assert!(!seen.contains(&p), "{n:?} overlaps {p:?}");
            }
        }
    }

    #[test]
    fn walking_keeps_ground_covered_and_memory_bounded() {
        let mut w = World::new(8);
        let cfg = StreamConfig { detail: 2.0, horizon: 700.0, workers: 4 };
        let mut s = Streamer::new(cfg, w.generator.clone(), Arc::new(|_| 0));
        run(&mut s, &mut w, 0.0, 0.0);
        check_cover(&s);
        let first = w.columns.len();
        for i in 1..30 {
            // Do not wait: the tree must stay valid while work is pending.
            s.update(&mut w, i as f64 * 33.0, i as f64 * 7.0);
            check_cover(&s);
        }
        run(&mut s, &mut w, 1000.0, 200.0);
        check_cover(&s);
        assert!(s.drawn.iter().all(|n| s.wanted.contains(n)));
        assert!(w.columns.len() < first * 5, "{} columns after walking, {first} at first", w.columns.len());
    }

    #[test]
    fn edits_remesh_immediately() {
        let mut w = World::new(9);
        let mut s = Streamer::new(StreamConfig { detail: 2.0, horizon: 200.0, workers: 3 }, w.generator.clone(), Arc::new(|_| 0));
        run(&mut s, &mut w, 16.0, 16.0);
        s.events.clear();
        let y = w.sky_at(16, 16);
        w.set(16, y, 16, crate::block::id::MARBLE).unwrap();
        s.update(&mut w, 16.0, 16.0);
        assert!(s.events.iter().any(|e| matches!(e, SceneEvent::PutSection(..))));
        assert!(w.dirty.is_empty());
    }
}
