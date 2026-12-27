//! Terrain on the GPU: one big quad buffer, a section table, and per-frame
//! lists of visible quad runs.

mod caves;
mod upload;

use super::gpu::{Gpu, Ranges};
use super::horizon::{Horizon, Plot};
use fellspar_core::chunk::{ColPos, SY_MIN};
use fellspar_core::mesh::{G_BLEND, G_CUTOUT, G_FOLIAGE, GROUPS, SectionMesh};
use fellspar_core::stream::{Node, SceneEvent, Streamer};
use glam::{DVec3, IVec3, Mat4, Vec2, Vec3, Vec4};
use rustc_hash::FxHashMap;

pub const QUADS_START: u32 = 6 << 20;
const MAX_SECTIONS: u32 = 65_536;
const VISIBLE_START: u32 = 2 << 20;
/// Batches per dispatch row; must match the shader.
const ROW: usize = 32_768;
const MAX_BATCHES: usize = ROW * 64;
const BATCH: u32 = 64;
// Group adjacent section metadata writes into 1 KiB pages.
const PAGE: usize = 64;
const PAGES: usize = MAX_SECTIONS as usize / PAGE;
/// Quads per draw call, limited by the shared index buffer.
pub const PER_DRAW: u32 = 65_536;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SectionGpu {
    origin: [i32; 3],
    level: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Batch {
    first: u32,
    count: u32,
    section: u32,
    out: u32,
}

struct Batches {
    entries: Vec<Batch>,
    limit: u32,
    clipped: bool,
}

fn expansion_bind(gpu: &Gpu, pipeline: &wgpu::ComputePipeline, batches: &wgpu::Buffer, visible: &wgpu::Buffer) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("expand"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: batches.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: visible.as_entire_binding() },
        ],
    })
}

/// One drawable section.
#[derive(Clone)]
struct Part {
    sy: i32,
    slot: u32,
    first: u32,
    start: [u32; GROUPS + 1],
    sunlit: bool,
}

struct NodeGpu {
    parts: Vec<Part>,
}

/// Flattened draw data, rebuilt only when the scene changes.
#[derive(Clone, Copy)]
struct Item {
    origin: IVec3,
    size: f32,
    first: u32,
    slot: u32,
    start: [u32; GROUPS + 1],
    sunlit: bool,
    /// Full-detail section reachable through open space from the camera.
    seen: bool,
    near: bool,
}

/// The drawn sections standing on one square of ground.
#[derive(Clone, Copy)]
struct Stand {
    x: i32,
    z: i32,
    size: f32,
    wall: f32,
    distance2: f32,
    first: u32,
    count: u32,
}

/// Grass and leaf sprays shrink away before this distance; see `quad.wgsl`.
const FOLIAGE_REACH: f32 = 128.0;
/// Beyond this, leaves are drawn solid and ground uses the cheap shader.
const CLOSE: f32 = 150.0;

/// A run of entries in the visible list.
#[derive(Clone, Copy, Default, Debug)]
pub struct Run {
    pub start: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct DrawLists {
    pub opaque: Run,
    /// Opaque land too far away for relief or gloss to show.
    pub far: Run,
    pub cutout: Run,
    pub blend: Run,
    pub shadow: [Run; 4],
    pub shadow_cut: [Run; 4],
}

#[derive(Clone, Copy, Default, Debug)]
pub struct TerrainStats {
    pub sections: u32,
    pub sections_drawn: u32,
    pub quads_total: u32,
    pub quads_drawn: u32,
    pub quads_shadow: u32,
    /// High-water mark across frames, including a full four-cascade update.
    pub peak_visible: u32,
    /// An upload is still blocked, or a visibility list hit the GPU limit.
    pub clipped: bool,
}

/// Eye-space data depends on position and terrain, but not on yaw, pitch
/// or temporal jitter. Keep it through camera turns.
struct Candidate {
    index: u32,
    faces: u32,
    distance2: f32,
    centre: Vec3,
}

#[derive(Default)]
struct Visibility {
    eye: Option<(IVec3, Vec3)>,
    candidates: Vec<Candidate>,
    main: Vec<(u32, u32, f32)>,
    blend: Vec<(f32, u32)>,
    cut: Vec<u32>,
    // The main passes occupy a stable prefix of the GPU visibility buffer.
    // Shadows are always written after it and never invalidate the prefix.
    prefix: Option<(Frustum, DrawLists, u32)>,
}

pub struct Terrain {
    pub quads: wgpu::Buffer,
    pub sections: wgpu::Buffer,
    pub visible: wgpu::Buffer,
    pub index: wgpu::Buffer,
    batches: wgpu::Buffer,
    ranges: Ranges,
    quad_limit: u32,
    pending: upload::Pending,
    slots: Vec<u32>,
    section_data: Vec<SectionGpu>,
    pages: upload::Pages,
    visibility: Visibility,
    nodes: FxHashMap<Node, NodeGpu>,
    items: Vec<Item>,
    stands: Vec<Stand>,
    horizon: Horizon,
    caves: caves::Caves,
    list_version: u64,
    stale: bool,
    batch_data: Batches,
    expand: wgpu::ComputePipeline,
    expand_bind: wgpu::BindGroup,
    pub stats: TerrainStats,
    /// Bumped when a buffer was replaced and bind groups must be rebuilt.
    pub generation: u32,
}

/// View volume in camera-relative space.
#[derive(Clone, Copy, PartialEq)]
pub struct Frustum {
    planes: [Vec4; 5],
}

impl Frustum {
    pub fn new(m: &Mat4) -> Frustum {
        let r = [m.row(0), m.row(1), m.row(2), m.row(3)];
        // Left, right, bottom, top, and w >= z: the near plane with reversed
        // depth, or the far side of a light volume. Casters in front still count.
        let mut planes = [r[3] + r[0], r[3] - r[0], r[3] + r[1], r[3] - r[1], r[3] - r[2]];
        for p in &mut planes {
            *p /= p.truncate().length().max(1e-6);
        }
        Frustum { planes }
    }
    #[inline(always)]
    fn touches(&self, centre: Vec3, half: f32) -> bool {
        self.planes.iter().all(|p| p.truncate().dot(centre) + p.w + half * (p.x.abs() + p.y.abs() + p.z.abs()) >= 0.0)
    }
}

pub struct ViewSet<'a> {
    pub cam_block: IVec3,
    pub cam_frac: Vec3,
    pub main: Frustum,
    /// Light volumes to redraw this frame, by cascade.
    pub shadows: &'a [(usize, Frustum)],
    /// Direction toward the light.
    pub light: Vec3,
}

impl Terrain {
    pub fn new(gpu: &Gpu) -> Terrain {
        Self::with_capacity(gpu, QUADS_START)
    }

    fn with_capacity(gpu: &Gpu, capacity: u32) -> Terrain {
        use wgpu::BufferUsages as U;
        let quad_limit = (gpu.storage_limit() / 16) as u32;
        let capacity = capacity.min(quad_limit);
        let quads = gpu.buffer("quads", capacity as u64 * 16, U::STORAGE | U::COPY_DST | U::COPY_SRC);
        let sections = gpu.buffer("sections", MAX_SECTIONS as u64 * 16, U::STORAGE | U::COPY_DST);
        let visible = gpu.buffer("visible quads", VISIBLE_START as u64 * 8, U::STORAGE | U::COPY_SRC | U::COPY_DST);
        let batches = gpu.buffer("batches", (ROW * 16) as u64, U::STORAGE | U::COPY_DST);
        let index = gpu.buffer("quad indices", PER_DRAW as u64 * 24, U::INDEX | U::COPY_DST);
        let mut idx = Vec::with_capacity(PER_DRAW as usize * 6);
        for q in 0..PER_DRAW {
            idx.extend([0, 1, 2, 2, 1, 3].map(|k| q * 4 + k));
        }
        gpu.queue.write_buffer(&index, 0, bytemuck::cast_slice(&idx));
        let module = gpu.shader("expand", &[include_str!("../shaders/expand.wgsl")]);
        let expand = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("expand"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let expand_bind = expansion_bind(gpu, &expand, &batches, &visible);
        Terrain {
            quads,
            sections,
            visible,
            index,
            batches,
            ranges: Ranges::new(capacity),
            quad_limit,
            pending: upload::Pending::default(),
            slots: (0..MAX_SECTIONS).rev().collect(),
            section_data: vec![SectionGpu { origin: [0; 3], level: 0 }; MAX_SECTIONS as usize],
            pages: upload::Pages::new(),
            visibility: Visibility::default(),
            nodes: FxHashMap::default(),
            items: Vec::new(),
            stands: Vec::new(),
            horizon: Horizon::new(),
            caves: caves::Caves::default(),
            list_version: u64::MAX,
            stale: true,
            batch_data: Batches { entries: Vec::new(), limit: (gpu.storage_limit() / 8) as u32, clipped: false },
            expand,
            expand_bind,
            stats: TerrainStats::default(),
            generation: 0,
        }
    }

    /// Drop everything, for switching worlds.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.pending = upload::Pending::default();
        self.ranges = Ranges::new(self.ranges.capacity);
        self.slots.clear();
        self.slots.extend((0..MAX_SECTIONS).rev());
        self.batch_data.clipped = false;
        self.items.clear();
        self.stands.clear();
        self.stale = true;
        self.stats = TerrainStats::default();
        self.caves.invalidate();
    }

    /// Test both the new mesh and the one it will replace. A removed wall
    /// can change the light even if its replacement is completely empty.
    /// Use the stored light-space projection and its own camera origin, just
    /// like the shadow drawing code. A distant streamed tile can usually be
    /// rejected by all but the widest cascade.
    pub(super) fn affects_shadow(&self, stream: &Streamer, changes: &[SceneEvent], matrix: &Mat4, eye: DVec3) -> bool {
        // A release can unblock a different node, including in an otherwise
        // idle frame when a bounded retry pass carries over.
        if self.pending.due() || (!self.pending.is_empty() && !changes.is_empty()) { return true; }
        if changes.is_empty() {
            return self.list_version != stream.drawn_version;
        }
        let volume = Frustum::new(matrix);
        let block = eye.floor().as_ivec3();
        let frac = (eye - eye.floor()).as_vec3();
        let hits = |n: Node, y: i32| {
            let size = n.size();
            let origin = IVec3::new(n.x, y, n.z) * size;
            let half = size as f32 * 0.5;
            volume.touches((origin - block).as_vec3() - frac + half, half + 1.0)
        };
        changes.iter().any(|e| {
            let n = match e {
                SceneEvent::PutSection(n, sy, _) => return hits(*n, *sy),
                SceneEvent::Put(n, parts) => {
                    if parts.iter().any(|(y, m)| m.sunlit && hits(*n, *y)) { return true; }
                    n
                }
                SceneEvent::Drop(n) => n,
            };
            self.nodes.get(n).is_some_and(|g| g.parts.iter().any(|p| p.sunlit && hits(*n, p.sy)))
        })
    }

    /// Refresh the flat draw list and cave visibility if anything changed.
    fn refresh(&mut self, s: &Streamer, cam: IVec3) {
        let sec = IVec3::new(cam.x >> 5, cam.y >> 5, cam.z >> 5);
        let changed = self.stale || self.list_version != s.drawn_version;
        if !changed && self.caves.current(s.links_version, sec) {
            return;
        }
        self.stale = false;
        self.visibility.eye = None;
        self.visibility.prefix = None;
        self.list_version = s.drawn_version;
        self.caves.trace(&s.links, s.links_version, sec, |p| self.pending.contains(Node { level: 0, x: p.x, z: p.z }));
        self.items.clear();
        self.stands.clear();
        for n in &s.drawn {
            let Some(g) = self.nodes.get(n) else { continue };
            let size = n.size();
            let mask = if n.level == 0 { self.caves.seen(ColPos::new(n.x, n.z)) } else { !0 };
            let first = self.items.len() as u32;
            for p in &g.parts {
                self.items.push(Item {
                    origin: IVec3::new(n.x * size, p.sy * size, n.z * size),
                    size: size as f32,
                    first: p.first,
                    slot: p.slot,
                    start: p.start,
                    sunlit: p.sunlit,
                    seen: n.level > 0 || mask >> (p.sy - SY_MIN) & 1 != 0,
                    near: n.level == 0,
                });
            }
            // Streamer walls and portals already describe the incoming mesh.
            // A retained older version cannot safely occlude its neighbours.
            let wall = if self.pending.contains(*n) { None } else { s.walls.get(n) };
            let wall = wall.copied().unwrap_or(i32::MIN / 2) as f32;
            self.stands.push(Stand { x: n.x * size, z: n.z * size, size: size as f32, wall, distance2: 0.0, first, count: self.items.len() as u32 - first });
        }
    }

    /// Rebuild the horizon when the eye moves or a mesh changes.
    fn sight_lines(&mut self, v: &ViewSet) {
        let vis = &mut self.visibility;
        let eye = (v.cam_block, v.cam_frac);
        if vis.eye == Some(eye) { return; }
        vis.eye = Some(eye);
        vis.prefix = None;
        vis.candidates.clear();
        let cy = v.cam_block.y as f32 + v.cam_frac.y;
        let plot = |s: &Stand| {
            let lo = Vec2::new((s.x - v.cam_block.x) as f32 - v.cam_frac.x, (s.z - v.cam_block.z) as f32 - v.cam_frac.z);
            Plot { lo, hi: lo + s.size }
        };
        // Most columns retain the same order as we walk. Compute the key
        // once per column instead of twice for each sort comparison.
        for st in &mut self.stands {
            st.distance2 = plot(st).nearest_squared();
        }
        self.stands.sort_by(|a, b| a.distance2.total_cmp(&b.distance2));
        self.horizon.reset();
        for st in &self.stands {
            let sight = self.horizon.visit(&plot(st), st.distance2, st.wall - cy);
            for i in st.first..st.first + st.count {
                let it = &self.items[i as usize];
                if !it.seen || !(it.near || self.caves.outside) { continue; }
                let lo = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                let hi = lo + it.size;
                if !sight.shows(hi.y + 1.0) { continue; }
                // A +X face can only be seen from its +X side, and so on.
                let toward = [lo.x < 0.0, hi.x > 0.0, lo.y < 0.0, hi.y > 0.0, lo.z < 0.0, hi.z > 0.0];
                let faces = toward.iter().enumerate().fold(0u32, |m, (f, &t)| m | (t as u32) << f);
                let distance2 = Vec3::ZERO.clamp(lo, hi).length_squared();
                vis.candidates.push(Candidate { index: i, faces, distance2, centre: lo + it.size * 0.5 });
            }
        }
    }

    fn main_passes(&mut self, v: &ViewSet) -> (DrawLists, u32) {
        let vis = &mut self.visibility;
        if let Some((frustum, lists, out)) = vis.prefix && frustum == v.main {
            return (lists, out);
        }
        let mut lists = DrawLists::default();
        let data = &mut self.batch_data;
        let mut out = 0u32;
        let main = &mut vis.main;
        let blend = &mut vis.blend;
        main.clear();
        blend.clear();
        for c in &vis.candidates {
            let it = &self.items[c.index as usize];
            if !v.main.touches(c.centre, it.size * 0.5 + 1.0) { continue; }
            main.push((c.index, c.faces, c.distance2));
            if it.start[G_BLEND + 1] > it.start[G_BLEND] {
                blend.push((c.centre.length_squared(), c.index));
            }
        }
        for close in [true, false] {
            let start = out;
            for &(i, faces, d) in main.iter().filter(|m| (m.2 < CLOSE * CLOSE) == close) {
                let it = &self.items[i as usize];
                let mut g = 0;
                while g < 6 {
                    if faces >> g & 1 == 0 {
                        g += 1;
                        continue;
                    }
                    let mut e = g + 1;
                    while e < 6 && faces >> e & 1 != 0 {
                        e += 1;
                    }
                    push(data, &mut out, it, g, e);
                    g = e;
                }
                if d >= CLOSE * CLOSE {
                    push(data, &mut out, it, G_CUTOUT, G_CUTOUT + 1);
                }
            }
            let run = Run { start, count: out - start };
            if close { lists.opaque = run } else { lists.far = run }
        }
        let start = out;
        for &(i, _, d) in main.iter().filter(|m| m.2 < CLOSE * CLOSE) {
            let it = &self.items[i as usize];
            push(data, &mut out, it, G_CUTOUT, G_CUTOUT + 1);
            if d < FOLIAGE_REACH * FOLIAGE_REACH {
                push(data, &mut out, it, G_FOLIAGE, G_FOLIAGE + 1);
            }
        }
        lists.cutout = Run { start, count: out - start };

        // Blended surfaces go back to front.
        let start = out;
        blend.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, i) in blend.iter() {
            push(data, &mut out, &self.items[i as usize], G_BLEND, G_BLEND + 1);
        }
        lists.blend = Run { start, count: out - start };
        vis.prefix = Some((v.main, lists, out));
        (lists, out)
    }

    /// Cull and list what each pass should draw, then queue the expansion.
    pub fn prepare(&mut self, gpu: &Gpu, s: &Streamer, v: &ViewSet) -> DrawLists {
        self.refresh(s, v.cam_block);
        self.sight_lines(v);
        self.batch_data.entries.clear();
        let (mut lists, mut out) = self.main_passes(v);
        self.stats.quads_drawn = out;
        let data = &mut self.batch_data;
        let cut = &mut self.visibility.cut;
        // The ground is closed, so the faces turned toward the light are all
        // that is needed to cast its shadow.
        let l = v.light;
        let lit = [l.x > 0.0, l.x < 0.0, l.y > 0.0, l.y < 0.0, l.z > 0.0, l.z < 0.0];
        for &(c, ref f) in v.shadows {
            let start = out;
            cut.clear();
            for (i, it) in self.items.iter().enumerate() {
                if !it.sunlit {
                    continue;
                }
                let lo = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                let half = it.size * 0.5;
                if !f.touches(lo + half, half + 1.0) {
                    continue;
                }
                for (g, &on) in lit.iter().enumerate() {
                    if on {
                        push(data, &mut out, it, g, g + 1);
                    }
                }
                // Blades of grass only throw shadows in the closest cascade.
                let last = if c == 0 { G_FOLIAGE + 1 } else { G_CUTOUT + 1 };
                if it.start[last] > it.start[G_CUTOUT] {
                    cut.push(i as u32);
                }
            }
            lists.shadow[c] = Run { start, count: out - start };
            let start = out;
            for &i in cut.iter() {
                push(data, &mut out, &self.items[i as usize], G_CUTOUT, if c == 0 { G_FOLIAGE + 1 } else { G_CUTOUT + 1 });
            }
            lists.shadow_cut[c] = Run { start, count: out - start };
        }
        self.stats = TerrainStats {
            sections: self.items.len() as u32,
            sections_drawn: self.visibility.main.len() as u32,
            quads_total: self.ranges.used,
            quads_drawn: self.stats.quads_drawn,
            quads_shadow: out - self.stats.quads_drawn,
            peak_visible: self.stats.peak_visible.max(out),
            clipped: !self.pending.is_empty() || data.clipped,
        };
        let data = &mut data.entries;
        // Long lists dispatch as whole rows; pad with empty batches so the last
        // row never replays entries from an earlier frame.
        if data.len() > ROW {
            data.resize(data.len().next_multiple_of(ROW), Batch { first: 0, count: 0, section: 0, out: 0 });
        }
        if !data.is_empty() {
            let prefix = data[0].out;
            self.ensure_expansion(gpu, prefix, out);
            gpu.queue.write_buffer(&self.batches, 0, bytemuck::cast_slice(&self.batch_data.entries));
        }
        lists
    }

    /// A wide view plus all four shadow cascades can exceed the old
    /// six-million-quad limit. Grow the two buffers independently on demand.
    fn ensure_expansion(&mut self, gpu: &Gpu, prefix: u32, count: u32) {
        use wgpu::BufferUsages as U;
        let commands = (self.batch_data.entries.len() * size_of::<Batch>()) as u64;
        let size = count as u64 * 8;
        if commands <= self.batches.size() && size <= self.visible.size() { return; }
        if commands > self.batches.size() {
            self.batches = gpu.buffer("batches", commands.next_power_of_two(), U::STORAGE | U::COPY_DST);
        }
        if size > self.visible.size() {
            let cap = (size + size / 4).next_multiple_of(1 << 20).min(gpu.storage_limit());
            let next = gpu.buffer("visible quads", cap, U::STORAGE | U::COPY_SRC | U::COPY_DST);
            if prefix > 0 {
                // A stationary view may only be dispatching shadows today.
                // Its main list is still valid, including across this resize.
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                enc.copy_buffer_to_buffer(&self.visible, 0, &next, 0, prefix as u64 * 8);
                gpu.queue.submit([enc.finish()]);
            }
            self.visible = next;
            self.generation += 1;
        }
        self.expand_bind = expansion_bind(gpu, &self.expand, &self.batches, &self.visible);
    }

    pub fn needs_expansion(&self) -> bool {
        !self.batch_data.entries.is_empty()
    }

    pub fn expand(&self, pass: &mut wgpu::ComputePass) {
        let n = self.batch_data.entries.len() as u32;
        if n == 0 {
            return;
        }
        pass.set_pipeline(&self.expand);
        pass.set_bind_group(0, &self.expand_bind, &[]);
        let row = ROW as u32;
        if n <= row {
            pass.dispatch_workgroups(n, 1, 1);
        } else {
            pass.dispatch_workgroups(row, n / row, 1);
        }
    }

    pub fn memory(&self) -> (u64, u64) {
        (self.ranges.used as u64 * 16, self.ranges.capacity as u64 * 16)
    }
}

/// Queue groups `g..e` of a section, split into compute-sized batches.
#[inline]
fn push(data: &mut Batches, out: &mut u32, it: &Item, g: usize, e: usize) {
    let (mut a, b) = (it.start[g], it.start[e]);
    while a < b {
        let n = (b - a).min(BATCH);
        if data.entries.len() >= MAX_BATCHES || *out + n > data.limit {
            data.clipped = true;
            return;
        }
        data.entries.push(Batch { first: it.first + a, count: n, section: it.slot, out: *out });
        *out += n;
        a += n;
    }
}
