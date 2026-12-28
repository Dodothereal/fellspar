//! Terrain on the GPU: one big quad buffer, a section table, and per-frame
//! lists of visible quad runs.

mod bounds;
mod caves;
mod upload;
mod water;
#[cfg(test)]
mod tests;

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
/// Maximum batches per dispatch row, within the portable WebGPU limit.
const ROW: usize = 32_768;
const MAX_BATCHES: usize = ROW * 64;
/// Four coalesced writes per lane at most. Keep in sync with expand.wgsl.
const BATCH: u32 = 256;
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
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Batch {
    first: u32,
    out: u32,
    /// Low 16 bits select a section slot. High 16 bits are the quad count.
    packed: u32,
}

const _: () = assert!(MAX_SECTIONS <= 1 << 16 && BATCH <= 4 * 64);

struct Batches {
    entries: Vec<Batch>,
    limit: u32,
    clipped: bool,
}

/// Spread work evenly across rows. The last row has fewer than `rows`
/// empty entries, even if a single extra batch forced a second row.
fn dispatch_size(n: usize) -> (usize, usize) {
    let rows = n.div_ceil(ROW).max(1);
    (n.div_ceil(rows), rows)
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
    trim: bounds::Trim,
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
    trim: bounds::Trim,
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

/// Eye motion usually leaves only a handful of columns out of order.
/// Repair those in place without allocating sort scratch every frame.
/// A teleport or a new scene falls back to the full stable sort after
/// linear work. Equal-distance stands keep their previous draw order.
fn sort_stands(stands: &mut [Stand]) {
    let mut budget = stands.len();
    for i in 1..stands.len() {
        let mut j = i;
        while j > 0 && stands[j].distance2 < stands[j - 1].distance2 {
            stands.swap(j, j - 1);
            j -= 1;
            budget -= 1;
            if budget == 0 {
                stands.sort_by(|a, b| a.distance2.total_cmp(&b.distance2));
                return;
            }
        }
    }
}

/// Grass and leaf sprays shrink away before this distance; see `quad.wgsl`.
const FOLIAGE_REACH: f32 = 128.0;
/// Beyond this, leaves join the opaque pass. Relief follows the lens.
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
    /// Opaque land including the solid interior of distant crowns.
    pub far: Run,
    pub cutout: Run,
    pub blend: Run,
    /// Only present when the cached water view needs a refresh.
    pub reflection: Option<Run>,
    /// Above-water land visible along rays bent outside the main image.
    pub window: Option<[Run; 4]>,
    pub local_water: bool,
    /// A visible blend run may actually contain water (including its sides).
    pub has_water: bool,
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
    trim: bounds::Trim,
    faces: u32,
    distance2: f32,
    centre: Vec3,
    half: f32,
}

/// Stream order follows the quadtree. One conservative cube can reject
/// many adjacent shadow casters, especially for the two nearby cascades.
/// The mask retains the original order and excludes underground sections.
struct CasterBlock {
    centre: IVec3,
    half: f32,
    mask: u32,
}

impl CasterBlock {
    const SIZE: usize = u32::BITS as usize;

    fn new(items: &[Item]) -> Self {
        let mut lo = IVec3::MAX;
        let mut hi = IVec3::MIN;
        let mut mask = 0;
        for (i, it) in items.iter().enumerate() {
            if it.sunlit {
                mask |= 1 << i;
                lo = lo.min(it.origin);
                // The last voxel still fits in i32 at the world edge.
                hi = hi.max(it.origin + (it.size as i32 - 1));
            }
        }
        if mask == 0 { return Self { centre: IVec3::ZERO, half: 0.0, mask }; }
        // All section sizes are multiples of 32. Keep coordinates integral
        // until subtracting the eye, and allow another block of rounding
        // margin beyond the per-section wind allowance.
        let half = (hi - lo + 1) / 2;
        Self { centre: lo + half, half: half.max_element() as f32 + 2.0, mask }
    }
}

#[derive(Default)]
struct Visibility {
    eye: Option<(IVec3, Vec3)>,
    forward: Vec2,
    candidates: Vec<Candidate>,
    cutouts: bounds::Cutouts,
    near: Vec<(u32, u32, bool)>,
    far: Vec<(u32, u32)>,
    blend: Vec<(f32, u32)>,
    cut: Vec<u32>,
    casters: Vec<CasterBlock>,
    // The main passes occupy a stable prefix of the GPU visibility buffer.
    // Shadows are always written after it and never invalidate the prefix.
    prefix: Option<(Frustum, DrawLists, u32)>,
}

impl Visibility {
    /// Append to a shared expansion buffer. Only the primary view owns
    /// the cached prefix. A second frustum can start after existing runs.
    fn append_main(&mut self, items: &[Item], frustum: &Frustum, data: &mut Batches, offset: u32) -> (DrawLists, u32) {
        let mut lists = DrawLists::default();
        let mut out = offset;
        let near = &mut self.near;
        let far = &mut self.far;
        let blend = &mut self.blend;
        near.clear();
        far.clear();
        blend.clear();
        for c in &self.candidates {
            if !frustum.touches_mesh(c.centre, c.half, c.trim) { continue; }
            let it = &items[c.index as usize];
            let faces = c.faces & frustum.faces;
            #[cfg(test)]
            let faces = if self.cutouts.unpruned { c.faces } else { faces };
            if c.distance2 < CLOSE * CLOSE {
                near.push((c.index, faces, c.distance2 < FOLIAGE_REACH * FOLIAGE_REACH));
            } else {
                // Distant leaf cutouts use the same opaque pass as rock.
                far.push((c.index, faces));
            }
            if it.start[G_BLEND + 1] > it.start[G_BLEND] {
                blend.push((c.centre.length_squared(), c.index));
            }
        }
        for &(i, faces, _) in near.iter() {
            push_faces(data, &mut out, &items[i as usize], faces);
        }
        lists.opaque = Run { start: offset, count: out - offset };
        let start = out;
        for &(i, faces) in far.iter() {
            self.cutouts.push_far(data, &mut out, &items[i as usize], faces);
        }
        lists.far = Run { start, count: out - start };
        let start = out;
        for &(i, _, foliage) in near.iter() {
            let it = &items[i as usize];
            push(data, &mut out, it, G_CUTOUT, if foliage { G_FOLIAGE + 1 } else { G_CUTOUT + 1 });
        }
        lists.cutout = Run { start, count: out - start };

        // Blended surfaces go back to front.
        let start = out;
        blend.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, i) in blend.iter() {
            push(data, &mut out, &items[i as usize], G_BLEND, G_BLEND + 1);
        }
        lists.blend = Run { start, count: out - start };
        (lists, out)
    }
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
    pools: Vec<water::Pool>,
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
    // Test the four side planes together. The projection of a cube onto
    // each normal is its half-width times the normal's L1 length.
    x: Vec4,
    y: Vec4,
    z: Vec4,
    w: Vec4,
    extent: Vec4,
    depth: Vec4,
    depth_extent: f32,
    /// Directions that can face a ray in the camera lens.
    faces: u32,
    rays: bounds::Rays,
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
        let [a, b, c, d, depth] = planes;
        let sides = Mat4::from_cols(a, b, c, d).transpose();
        let (x, y, z, w) = (sides.x_axis, sides.y_axis, sides.z_axis, sides.w_axis);
        let extent = x.abs() + y.abs() + z.abs();
        let depth_extent = depth.x.abs() + depth.y.abs() + depth.z.abs();
        let (faces, rays) = bounds::view_faces(r);
        Frustum { x, y, z, w, extent, depth, depth_extent, faces, rays }
    }
    /// Before the water pass picks an elevation, the image of a bird
    /// above any pool can lie anywhere below -abs(y). The underwater
    /// case is symmetric. Reject only planes the entire ray is outside.
    pub(crate) fn can_reflect(&self, centre: Vec3, half: f32, submerged: bool) -> bool {
        let step = if submerged { 1.0 } else { -1.0 };
        let p = centre.with_y(centre.y.abs() * step);
        let side = self.x * p.x + self.y * p.y + self.z * p.z + self.w + self.extent * half;
        (side.cmpge(Vec4::ZERO) | (self.y * step).cmpgt(Vec4::ZERO)).all()
            && (self.depth.y * step > 0.0 || self.depth.truncate().dot(p) + self.depth.w + half * self.depth_extent >= 0.0)
    }
    #[inline(always)]
    pub(crate) fn touches(&self, centre: Vec3, half: f32) -> bool {
        let side = self.x * centre.x + self.y * centre.y + self.z * centre.z + self.w + self.extent * half;
        side.cmpge(Vec4::ZERO).all() && self.depth.truncate().dot(centre) + self.depth.w + half * self.depth_extent >= 0.0
    }

    #[inline(always)]
    fn touches_mesh(&self, centre: Vec3, half: f32, trim: bounds::Trim) -> bool {
        let centre = centre.with_y(centre.y + (trim.bottom - trim.top) * 0.5);
        let cut = (trim.bottom + trim.top) * 0.5;
        let side = self.x * centre.x + self.y * centre.y + self.z * centre.z + self.w
            + self.extent * half - self.y.abs() * cut;
        side.cmpge(Vec4::ZERO).all()
            && self.depth.truncate().dot(centre) + self.depth.w + half * self.depth_extent >= self.depth.y.abs() * cut
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reflection {
    Off,
    Above,
    /// Only the roof of the camera's own body of water can reflect the bed.
    Below(f32),
}

pub struct ViewSet<'a> {
    pub cam_block: IVec3,
    pub cam_frac: Vec3,
    pub main: Frustum,
    pub(super) reflect: Reflection,
    /// Light volumes to redraw this frame, by cascade.
    pub(super) shadows: &'a [super::ShadowDraw],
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
        let batches = gpu.buffer("batches", (ROW * size_of::<Batch>()) as u64, U::STORAGE | U::COPY_DST);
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
            pools: vec![water::Pool::default(); MAX_SECTIONS as usize],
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
        self.visibility.casters.clear();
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
                    trim: p.trim,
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

    /// Rebuild when the eye moves, a mesh changes or a turn reveals
    /// ground outside the half-plane used by the last horizon.
    fn sight_lines(&mut self, v: &ViewSet) {
        let vis = &mut self.visibility;
        let eye = (v.cam_block, v.cam_frac);
        let rays = v.main.rays;
        if vis.eye == Some(eye) && rays.fits(vis.forward) { return; }
        let forward = rays.forward();
        #[cfg(test)]
        let forward = if vis.cutouts.unpruned { Vec2::ZERO } else { forward };
        vis.forward = forward;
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
        sort_stands(&mut self.stands);
        self.horizon.reset();
        // Project the farthest corner onto the horizontal view direction.
        // Two blocks cover the one-block mesh margin on both axes. With
        // no safe separating plane, forward is zero and we keep every plot.
        let reach = forward.max(Vec2::ZERO).element_sum();
        for st in &self.stands {
            let square = plot(st);
            if forward.dot(square.lo) + st.size * reach < -2.0 { continue; }
            let sight = self.horizon.visit(&square, st.distance2, st.wall - cy);
            for i in st.first..st.first + st.count {
                let it = &self.items[i as usize];
                if !it.seen || !(it.near || self.caves.outside) { continue; }
                let lo = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                let hi = lo + it.size;
                let trim = it.trim;
                #[cfg(test)]
                let trim = if vis.cutouts.unpruned { bounds::Trim::default() } else { trim };
                if !sight.shows(hi.y - trim.top + 1.0) { continue; }
                // A +X face can only be seen from its +X side, and so on.
                let toward = [lo.x < 0.0, hi.x > 0.0, lo.y + trim.bottom < 0.0, hi.y - trim.top > 0.0, lo.z < 0.0, hi.z > 0.0];
                let faces = toward.iter().enumerate().fold(0u32, |m, (f, &t)| m | (t as u32) << f);
                let distance2 = Vec3::ZERO.clamp(lo, hi).length_squared();
                let half = it.size * 0.5;
                vis.candidates.push(Candidate { index: i, trim, faces, distance2, centre: lo + half, half: half + 1.0 });
            }
        }
    }

    fn main_passes(&mut self, v: &ViewSet) -> (DrawLists, u32) {
        let vis = &mut self.visibility;
        if let Some((frustum, lists, out)) = vis.prefix && frustum == v.main {
            return (lists, out);
        }
        let data = &mut self.batch_data;
        let (lists, out) = vis.append_main(&self.items, &v.main, data, 0);
        vis.prefix = (!data.clipped).then_some((v.main, lists, out));
        (lists, out)
    }

    /// Cull and list what each pass should draw, then queue the expansion.
    pub(super) fn prepare(&mut self, gpu: &Gpu, s: &Streamer, v: &ViewSet,
        mirror: impl FnOnce((Option<f32>, bool)) -> Option<super::reflection::View>) -> DrawLists {
        self.refresh(s, v.cam_block);
        self.sight_lines(v);
        self.batch_data.entries.clear();
        self.batch_data.clipped = false;
        let (mut lists, mut out) = self.main_passes(v);
        lists.has_water = lists.blend.count > 0 && self.visibility.blend.iter().any(|&(_, i)|
            self.pools[self.items[i as usize].slot as usize].has_water());
        let (plane, local, close) = if v.reflect != Reflection::Off { self.dominant_pool(v) } else { (None, false, false) };
        lists.local_water = local;
        let reflection = mirror((plane, close));
        self.stats.quads_drawn = out;
        let data = &mut self.batch_data;
        let cut = &mut self.visibility.cut;
        let casters = &mut self.visibility.casters;
        if !v.shadows.is_empty() && casters.is_empty() {
            casters.extend(self.items.chunks(CasterBlock::SIZE).map(CasterBlock::new));
        }
        // The ground is closed, so the faces turned toward the light are all
        // that is needed to cast its shadow.
        let l = v.light;
        let lit = [l.x > 0.0, l.x < 0.0, l.y > 0.0, l.y < 0.0, l.z > 0.0, l.z < 0.0];
        let faces = lit.iter().enumerate().fold(0u32, |m, (f, &t)| m | (t as u32) << f);
        for &(c, ref f, ref clip) in v.shadows {
            let start = out;
            cut.clear();
            // Blades of grass only throw shadows in the closest cascade.
            let last = if c == 0 { G_FOLIAGE + 1 } else { G_CUTOUT + 1 };
            for (b, block) in casters.iter().enumerate() {
                let mut mask = block.mask;
                if mask == 0 || !f.touches((block.centre - v.cam_block).as_vec3() - v.cam_frac, block.half) { continue; }
                while mask != 0 {
                    let i = b * CasterBlock::SIZE + mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    let it = &self.items[i];
                    let lo = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                    let half = it.size * 0.5;
                    if !f.touches(lo + half, half + 1.0) { continue; }
                    if clip.as_ref().is_some_and(|g| !g.keeps(lo + half, half + 1.0)) { continue; }
                    push_faces(data, &mut out, it, faces);
                    if it.start[last] > it.start[G_CUTOUT] {
                        cut.push(i as u32);
                    }
                }
            }
            lists.shadow[c] = Run { start, count: out - start };
            let start = out;
            for &i in cut.iter() {
                push(data, &mut out, &self.items[i as usize], G_CUTOUT, last);
            }
            lists.shadow_cut[c] = Run { start, count: out - start };
        }
        let quads_shadow = out - self.stats.quads_drawn;
        if let Some(view) = reflection && !data.clipped {
            lists.reflection = water::append(&self.items, &self.visibility.cutouts, v, view, None, data, &mut out);
            if view.window && lists.reflection.is_some() {
                lists.window = water::window(&self.items, &self.visibility.cutouts, v, view, data, &mut out);
            }
        }
        self.stats = TerrainStats {
            sections: self.items.len() as u32,
            sections_drawn: (self.visibility.near.len() + self.visibility.far.len()) as u32,
            quads_total: self.ranges.used,
            quads_drawn: self.stats.quads_drawn,
            quads_shadow,
            peak_visible: self.stats.peak_visible.max(out),
            clipped: !self.pending.is_empty() || data.clipped,
        };
        let data = &mut data.entries;
        // Never replay stale commands at the end of a partial dispatch.
        if data.len() > ROW {
            let (width, rows) = dispatch_size(data.len());
            data.resize(width * rows, Batch::default());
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
        let n = self.batch_data.entries.len();
        if n == 0 {
            return;
        }
        pass.set_pipeline(&self.expand);
        pass.set_bind_group(0, &self.expand_bind, &[]);
        let (width, rows) = dispatch_size(n);
        pass.dispatch_workgroups(width as u32, rows as u32, 1);
    }

    pub fn memory(&self) -> (u64, u64) {
        (self.ranges.used as u64 * 16, self.ranges.capacity as u64 * 16)
    }
}

/// Submit each maximal consecutive run of selected groups only once.
#[inline]
fn push_faces(data: &mut Batches, out: &mut u32, it: &Item, faces: u32) {
    push_selected(data, out, it, &it.start, faces);
}

#[inline]
fn push_selected(data: &mut Batches, out: &mut u32, it: &Item, start: &[u32], mut faces: u32) {
    while faces != 0 {
        let first = faces.trailing_zeros();
        let end = first + (faces >> first).trailing_ones();
        push_range(data, out, it, start[first as usize], start[end as usize]);
        faces &= !0 << end;
    }
}

/// Queue groups `g..e` of a section, split into compute-sized batches.
#[inline]
fn push(data: &mut Batches, out: &mut u32, it: &Item, g: usize, e: usize) {
    push_range(data, out, it, it.start[g], it.start[e]);
}

#[inline]
fn push_range(data: &mut Batches, out: &mut u32, it: &Item, mut a: u32, mut b: u32) {
    if b - a > data.limit - *out {
        b = a + (data.limit - *out);
        data.clipped = true;
    }
    while a < b {
        let n = (b - a).min(BATCH);
        if data.entries.len() >= MAX_BATCHES {
            data.clipped = true;
            return;
        }
        data.entries.push(Batch { first: it.first + a, out: *out, packed: it.slot | (n << 16) });
        *out += n;
        a += n;
    }
}
