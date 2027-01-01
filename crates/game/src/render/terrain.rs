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
pub const PER_DRAW: u32 = 262_144;
/// Maximum indirect draw slots for GPU-culled opaque terrain (32 * 262,144 = 8.39M quads).
pub const INDIRECT_SLOTS: u32 = 32;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SectionGpu {
    origin: [i32; 3],
    level: u32,
    bounds: [u32; 4],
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

/// Byte offsets inside `cull_state`: counters (32 B), dispatch_args (48 B), indirect (1280 B), scan_info (16 B), block_sums (8192 B).
pub const DISPATCH_OFFSET: u64 = 32;
pub const SCATTER_DISPATCH_OFFSET: u64 = DISPATCH_OFFSET + 24;
pub const INDIRECT_OFFSET: u64 = 80;
const META_OFFSET: u64 = INDIRECT_OFFSET + (INDIRECT_SLOTS as u64 * 2) * 20;
const CULL_STATE_BYTES: u64 = META_OFFSET + 16 + 2048 * 4;

fn cull_bind_group(gpu: &Gpu, layout: &wgpu::BindGroupLayout, buffers: [&wgpu::Buffer; 8]) -> wgpu::BindGroup {
    let entries: [wgpu::BindGroupEntry; 8] = std::array::from_fn(|i| wgpu::BindGroupEntry {
        binding: i as u32,
        resource: buffers[i].as_entire_binding(),
    });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cull"),
        layout,
        entries: &entries,
    })
}

/// One drawable section.
#[derive(Clone)]
struct Part {
    sy: i32,
    bounds: bounds::Bounds,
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
    bounds: bounds::Bounds,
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
    /// Only present when the cached water view needs a refresh: `(opaque_no_discard, clipped_and_cutout)`.
    pub reflection: Option<(Run, Run)>,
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
    faces: u32,
    distance2: f32,
    lo: Vec3,
    hi: Vec3,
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
    /// Returns `(lists, out_quads, opaque_far_batch_end)`.
    fn append_main(&mut self, items: &[Item], frustum: &Frustum, data: &mut Batches, offset: u32) -> (DrawLists, u32, usize) {
        let mut lists = DrawLists::default();
        let mut out = offset;
        let near = &mut self.near;
        let far = &mut self.far;
        let blend = &mut self.blend;
        near.clear();
        far.clear();
        blend.clear();
        for c in &self.candidates {
            if !frustum.touches_box(c.lo, c.hi) { continue; }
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
                blend.push((((c.lo + c.hi) * 0.5).length_squared(), c.index));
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
        let opaque_far_batches = data.entries.len();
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
        (lists, out, opaque_far_batches)
    }
}

pub struct Terrain {
    pub quads: wgpu::Buffer,
    pub sections: wgpu::Buffer,
    pub visible: wgpu::Buffer,
    pub index: wgpu::Buffer,
    pub cull_state: wgpu::Buffer,
    pub dispatch_args: wgpu::Buffer,
    pub cull_frame_layout: wgpu::BindGroupLayout,
    pub hiz_read_layout: wgpu::BindGroupLayout,
    batches: wgpu::Buffer,
    cull_batches_buf: wgpu::Buffer,
    rejected_batches: wgpu::Buffer,
    retest_batches: wgpu::Buffer,
    kept_meta: wgpu::Buffer,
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
    cull_batches: Batches,
    cull_batches_len: usize,
    cull_batches_dirty: bool,
    opaque_far_cap: u32,
    expand: wgpu::ComputePipeline,
    expand_bind: wgpu::BindGroup,
    cull_layout: wgpu::BindGroupLayout,
    cull_pass1_pipe: wgpu::ComputePipeline,
    scan_blocks_pipe: wgpu::ComputePipeline,
    scan_spine_pipe: wgpu::ComputePipeline,
    scatter_pass1_pipe: wgpu::ComputePipeline,
    cull_pass2_batches_pipe: wgpu::ComputePipeline,
    cull_pass2_retest_pipe: wgpu::ComputePipeline,
    fill_indirect2_pipe: wgpu::ComputePipeline,
    cull_bind: wgpu::BindGroup,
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
    pub(crate) fn touches_box(&self, lo: Vec3, hi: Vec3) -> bool {
        let centre = (lo + hi) * 0.5;
        let half = (hi - lo) * 0.5;
        let side = self.x * centre.x + self.y * centre.y + self.z * centre.z + self.w
            + self.x.abs() * half.x + self.y.abs() * half.y + self.z.abs() * half.z;
        side.cmpge(Vec4::ZERO).all()
            && self.depth.truncate().dot(centre) + self.depth.w
                + self.depth.x.abs() * half.x + self.depth.y.abs() * half.y + self.depth.z.abs() * half.z >= 0.0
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
        use wgpu::ShaderStages as S;
        let quad_limit = (gpu.storage_limit() / 16) as u32;
        let capacity = capacity.min(quad_limit);
        let quads = gpu.buffer("quads", capacity as u64 * 16, U::STORAGE | U::COPY_DST | U::COPY_SRC);
        let sections = gpu.buffer("sections", (MAX_SECTIONS as usize * size_of::<SectionGpu>()) as u64, U::STORAGE | U::COPY_DST);
        let visible = gpu.buffer("visible quads", VISIBLE_START as u64 * 8, U::STORAGE | U::COPY_SRC | U::COPY_DST);
        let batches = gpu.buffer("batches", (ROW * size_of::<Batch>()) as u64, U::STORAGE | U::COPY_DST);
        let cull_batches_buf = gpu.buffer("cull batches", (ROW * size_of::<Batch>()) as u64, U::STORAGE | U::COPY_DST);
        let rejected_batches = gpu.buffer("rejected batches", (ROW * 4) as u64, U::STORAGE);
        let retest_batches = gpu.buffer("retest batches", (ROW * 64) as u64, U::STORAGE);
        let kept_meta = gpu.buffer("kept meta", (ROW * 40) as u64, U::STORAGE);
        let cull_state = gpu.buffer("cull state", CULL_STATE_BYTES, U::STORAGE | U::INDIRECT | U::COPY_DST | U::COPY_SRC);
        let dispatch_args = gpu.buffer("cull dispatch", 36, U::INDIRECT | U::COPY_DST);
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

        let cull_frame_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cull frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: S::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let ro = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let rw = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None };
        let ce = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: S::COMPUTE, ty, count: None };
        let cull_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cull"),
            entries: &[ce(0, ro), ce(1, ro), ce(2, ro), ce(3, rw), ce(4, rw), ce(5, rw), ce(6, rw), ce(7, rw)],
        });
        let hiz_read_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hiz read"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: S::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let cull_pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cull"),
            bind_group_layouts: &[Some(&cull_frame_layout), Some(&cull_layout), Some(&hiz_read_layout)],
            immediate_size: 0,
        });
        let (half_enable, half_ty) = if gpu.half { ("enable f16;\n", "f16") } else { ("", "f32") };
        let common_cull = include_str!("../shaders/common.wgsl").replace("HALF", half_ty);
        let cull_src = include_str!("../shaders/cull.wgsl")
            .replace("WATER_LAYER", &(fellspar_core::tex::Tex::Water as u32).to_string())
            .replace("EMBER_LAYER", &(fellspar_core::tex::Tex::Emberflow as u32).to_string())
            .replace("PER_DRAW_QUADS_", &PER_DRAW.to_string());
        let cull_mod = gpu.shader("cull", &[half_enable, &common_cull, &cull_src]);
        let make_cull = |label, entry| gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&cull_pl),
            module: &cull_mod,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        let cull_pass1_pipe = make_cull("cull pass 1", "cull_pass1");
        let scan_blocks_pipe = make_cull("scan pass 1 blocks", "scan_pass1_blocks");
        let scan_spine_pipe = make_cull("scan pass 1 spine", "scan_pass1_spine");
        let scatter_pass1_pipe = make_cull("scatter pass 1", "scatter_pass1");
        let cull_pass2_batches_pipe = make_cull("cull pass 2 batches", "cull_pass2_batches");
        let cull_pass2_retest_pipe = make_cull("cull pass 2 retest", "cull_pass2_retest");
        let fill_indirect2_pipe = make_cull("fill indirect 2", "fill_indirect_pass2");
        let cull_bind = cull_bind_group(
            gpu, &cull_layout,
            [&cull_batches_buf, &quads, &sections, &visible, &cull_state, &rejected_batches, &retest_batches, &kept_meta],
        );
        let limit = (gpu.storage_limit() / 8) as u32;
        Terrain {
            quads,
            sections,
            visible,
            index,
            cull_state,
            dispatch_args,
            cull_frame_layout,
            hiz_read_layout,
            batches,
            cull_batches_buf,
            rejected_batches,
            retest_batches,
            kept_meta,
            ranges: Ranges::new(capacity),
            quad_limit,
            pending: upload::Pending::default(),
            slots: (0..MAX_SECTIONS).rev().collect(),
            section_data: vec![SectionGpu { origin: [0; 3], level: 0, bounds: [0; 4] }; MAX_SECTIONS as usize],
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
            batch_data: Batches { entries: Vec::new(), limit, clipped: false },
            cull_batches: Batches { entries: Vec::new(), limit, clipped: false },
            cull_batches_len: 0,
            cull_batches_dirty: false,
            opaque_far_cap: 0,
            expand,
            expand_bind,
            cull_layout,
            cull_pass1_pipe,
            scan_blocks_pipe,
            scan_spine_pipe,
            scatter_pass1_pipe,
            cull_pass2_batches_pipe,
            cull_pass2_retest_pipe,
            fill_indirect2_pipe,
            cull_bind,
            stats: TerrainStats::default(),
            generation: 0,
        }
    }

    fn rebuild_cull_bind(&mut self, gpu: &Gpu) {
        self.cull_bind = cull_bind_group(
            gpu, &self.cull_layout,
            [&self.cull_batches_buf, &self.quads, &self.sections, &self.visible, &self.cull_state, &self.rejected_batches, &self.retest_batches, &self.kept_meta],
        );
    }

    /// Drop everything, for switching worlds.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.pending = upload::Pending::default();
        self.ranges = Ranges::new(self.ranges.capacity);
        self.slots.clear();
        self.slots.extend((0..MAX_SECTIONS).rev());
        self.batch_data.clipped = false;
        self.cull_batches.entries.clear();
        self.cull_batches.clipped = false;
        self.cull_batches_len = 0;
        self.cull_batches_dirty = false;
        self.opaque_far_cap = 0;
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
                    bounds: p.bounds,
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
                let origin = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                let b = it.bounds;
                #[cfg(test)]
                let b = if vis.cutouts.unpruned { bounds::Bounds::full(it.size) } else { b };
                let lo = origin + b.min;
                let hi = origin + b.max;
                if !sight.shows(hi.y + 0.25) { continue; }
                // A +X face can only be seen from its +X side, and so on.
                let toward = [lo.x < 0.0, hi.x > 0.0, lo.y < 0.0, hi.y > 0.0, lo.z < 0.0, hi.z > 0.0];
                let faces = toward.iter().enumerate().fold(0u32, |m, (f, &t)| m | (t as u32) << f);
                let distance2 = Vec3::ZERO.clamp(origin, origin + Vec3::splat(it.size)).length_squared();
                vis.candidates.push(Candidate { index: i, faces, distance2, lo, hi });
            }
        }
    }

    fn main_passes(&mut self, v: &ViewSet) -> (DrawLists, u32) {
        let vis = &mut self.visibility;
        if let Some((frustum, lists, out)) = vis.prefix && frustum == v.main {
            return (lists, out);
        }
        let data = &mut self.batch_data;
        let (lists, out, split) = vis.append_main(&self.items, &v.main, data, 0);
        self.cull_batches.entries.clear();
        self.cull_batches.entries.extend(data.entries.drain(..split));
        self.cull_batches_len = self.cull_batches.entries.len();
        self.cull_batches_dirty = true;
        self.opaque_far_cap = lists.opaque.count + lists.far.count;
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
                    let origin = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                    let lo = origin + it.bounds.min;
                    let hi = origin + it.bounds.max;
                    if !f.touches_box(lo, hi) { continue; }
                    if clip.as_ref().is_some_and(|g| !g.keeps_box((lo + hi) * 0.5, (hi - lo) * 0.5)) { continue; }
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
            lists.reflection = water::append_reflection(&self.items, &self.visibility.cutouts, v, view, data, &mut out);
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
        let prefix = if self.cull_batches_dirty { 0 } else { data.first().map_or(self.opaque_far_cap, |b| b.out) };
        let has_expand = !data.is_empty();
        if has_expand || out > 0 {
            self.ensure_expansion(gpu, prefix, out);
        }
        if has_expand {
            gpu.queue.write_buffer(&self.batches, 0, bytemuck::cast_slice(&self.batch_data.entries));
        }
        if self.cull_batches_dirty {
            self.cull_batches_dirty = false;
            if self.cull_batches.entries.len() > ROW {
                let (width, rows) = dispatch_size(self.cull_batches.entries.len());
                self.cull_batches.entries.resize(width * rows, Batch::default());
            }
            self.cull_batches_len = self.cull_batches.entries.len();
            if !self.cull_batches.entries.is_empty() {
                let n = self.cull_batches.entries.len();
                let bytes = (n * size_of::<Batch>()) as u64;
                let rej_bytes = (n * 4) as u64;
                let ret_bytes = (n * 64) as u64;
                let kept_bytes = (n * 40) as u64;
                let mut resized = false;
                if bytes > self.cull_batches_buf.size() {
                    self.cull_batches_buf = gpu.buffer("cull batches", bytes.next_power_of_two(), wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
                    resized = true;
                }
                if rej_bytes > self.rejected_batches.size() {
                    self.rejected_batches = gpu.buffer("rejected batches", rej_bytes.next_power_of_two(), wgpu::BufferUsages::STORAGE);
                    resized = true;
                }
                if ret_bytes > self.retest_batches.size() {
                    self.retest_batches = gpu.buffer("retest batches", ret_bytes.next_power_of_two(), wgpu::BufferUsages::STORAGE);
                    resized = true;
                }
                if kept_bytes > self.kept_meta.size() {
                    self.kept_meta = gpu.buffer("kept meta", kept_bytes.next_power_of_two(), wgpu::BufferUsages::STORAGE);
                    resized = true;
                }
                if resized {
                    self.rebuild_cull_bind(gpu);
                }
                gpu.queue.write_buffer(&self.cull_batches_buf, 0, bytemuck::cast_slice(&self.cull_batches.entries));
                let meta = [n as u32, (n.div_ceil(512)) as u32, 0u32, 0u32];
                gpu.queue.write_buffer(&self.cull_state, META_OFFSET, bytemuck::bytes_of(&meta));
            }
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
        let mut visible_grew = false;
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
            visible_grew = true;
        }
        self.expand_bind = expansion_bind(gpu, &self.expand, &self.batches, &self.visible);
        if visible_grew {
            self.rebuild_cull_bind(gpu);
        }
    }

    pub fn needs_expansion(&self) -> bool {
        !self.batch_data.entries.is_empty()
    }

    pub fn needs_cull(&self) -> bool {
        self.cull_batches_len > 0
    }

    pub fn opaque_indirect_slots(&self) -> u32 {
        if self.cull_batches_len == 0 { return 0; }
        self.opaque_far_cap.div_ceil(PER_DRAW).min(INDIRECT_SLOTS)
    }

    pub fn cull_pass1_scan(&self, pass: &mut wgpu::ComputePass, frame_cull: &wgpu::BindGroup, hiz_read: &wgpu::BindGroup) {
        let n = self.cull_batches_len;
        if n == 0 {
            return;
        }
        pass.set_pipeline(&self.cull_pass1_pipe);
        pass.set_bind_group(0, frame_cull, &[]);
        pass.set_bind_group(1, &self.cull_bind, &[]);
        pass.set_bind_group(2, hiz_read, &[]);
        let (width, rows) = dispatch_size(n);
        pass.dispatch_workgroups(width as u32, rows as u32, 1);
        pass.set_pipeline(&self.scan_blocks_pipe);
        pass.dispatch_workgroups(n.div_ceil(512) as u32, 1, 1);
        pass.set_pipeline(&self.scan_spine_pipe);
        pass.dispatch_workgroups(1, 1, 1);
    }

    pub fn scatter_pass1(&self, pass: &mut wgpu::ComputePass, frame_cull: &wgpu::BindGroup, hiz_read: &wgpu::BindGroup) {
        if self.cull_batches_len == 0 {
            return;
        }
        pass.set_pipeline(&self.scatter_pass1_pipe);
        pass.set_bind_group(0, frame_cull, &[]);
        pass.set_bind_group(1, &self.cull_bind, &[]);
        pass.set_bind_group(2, hiz_read, &[]);
        pass.dispatch_workgroups_indirect(&self.dispatch_args, 24);
    }

    pub fn cull_pass2(&self, pass: &mut wgpu::ComputePass, frame_cull: &wgpu::BindGroup, hiz_read: &wgpu::BindGroup) {
        if self.cull_batches_len == 0 {
            return;
        }
        pass.set_bind_group(0, frame_cull, &[]);
        pass.set_bind_group(1, &self.cull_bind, &[]);
        pass.set_bind_group(2, hiz_read, &[]);
        pass.set_pipeline(&self.cull_pass2_batches_pipe);
        pass.dispatch_workgroups_indirect(&self.dispatch_args, 0);
        pass.set_pipeline(&self.cull_pass2_retest_pipe);
        pass.dispatch_workgroups_indirect(&self.dispatch_args, 12);
        pass.set_pipeline(&self.fill_indirect2_pipe);
        pass.dispatch_workgroups(1, 1, 1);
    }

    /// Diagnostic readback of `[pass1_quads, rejected_batches, retest_quads, pass2_quads]`.
    pub fn read_cull_counters(&self, gpu: &Gpu) -> [u32; 4] {
        let buf = gpu.buffer("read cull count", 16, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.cull_state, 0, &buf, 0, 16);
        gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let bytes = buf.slice(..).get_mapped_range().unwrap();
        *bytemuck::from_bytes(&bytes[..16])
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

    /// Breakdown of currently visible quads by category for profiling.
    pub fn quad_breakdown(&self) -> [u32; 6] {
        // [near_opaque, near_cutout, near_foliage, far_L0_opaque, far_L0_cutout, far_L1plus]
        let mut out = [0u32; 6];
        for &(i, faces, foliage) in &self.visibility.near {
            let it = &self.items[i as usize];
            for f in 0..G_CUTOUT {
                if faces & (1 << f) != 0 { out[0] += it.start[f + 1] - it.start[f]; }
            }
            out[1] += it.start[G_FOLIAGE] - it.start[G_CUTOUT];
            if foliage { out[2] += it.start[G_BLEND] - it.start[G_FOLIAGE]; }
        }
        for &(i, faces) in &self.visibility.far {
            let it = &self.items[i as usize];
            let mut opq = 0;
            for f in 0..G_CUTOUT {
                if faces & (1 << f) != 0 { opq += it.start[f + 1] - it.start[f]; }
            }
            let cut = it.start[G_FOLIAGE] - it.start[G_CUTOUT];
            if it.near {
                out[3] += opq;
                out[4] += cut;
            } else {
                out[5] += opq + cut;
            }
        }
        out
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
