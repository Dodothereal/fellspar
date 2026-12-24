//! Terrain on the GPU: one big quad buffer, a section table, and per-frame
//! lists of visible quad runs.

use super::gpu::{Gpu, Ranges};
use super::horizon::{Horizon, Plot};
use fellspar_core::chunk::{ColPos, SY, SY_MIN};
use fellspar_core::mesh::{G_BLEND, G_CUTOUT, G_FOLIAGE, GROUPS, Links, SectionMesh};
use fellspar_core::stream::{Node, SceneEvent, Streamer};
use glam::{IVec3, Mat4, Vec2, Vec3, Vec4};
use rustc_hash::FxHashMap;

pub const QUADS_START: u32 = 6 << 20;
pub const MAX_SECTIONS: u32 = 32_768;
/// Quads all passes of one frame may draw together.
pub const MAX_VISIBLE: u32 = 6 << 20;
/// Batches per dispatch row; must match the shader.
const ROW: usize = 32_768;
const MAX_BATCHES: usize = ROW * 5;
const BATCH: u32 = 64;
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

/// One drawable section.
#[derive(Clone)]
struct Part {
    sy: i32,
    slot: u32,
    first: u32,
    start: [u32; GROUPS + 1],
    sunlit: bool,
    /// Has its own allocation because it was rebuilt after an edit.
    own: bool,
}

struct NodeGpu {
    at: u32,
    len: u32,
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
    pub batches: u32,
}

pub struct Terrain {
    pub quads: wgpu::Buffer,
    pub sections: wgpu::Buffer,
    pub visible: wgpu::Buffer,
    pub index: wgpu::Buffer,
    batches: wgpu::Buffer,
    ranges: Ranges,
    slots: Vec<u32>,
    nodes: FxHashMap<Node, NodeGpu>,
    items: Vec<Item>,
    stands: Vec<Stand>,
    horizon: Horizon,
    /// Open sky is reachable, so distant land may be in view.
    outdoors: bool,
    list_version: u64,
    seen_from: Option<IVec3>,
    stale: bool,
    batch_data: Vec<Batch>,
    expand: wgpu::ComputePipeline,
    expand_bind: wgpu::BindGroup,
    pub stats: TerrainStats,
    /// Bumped when a buffer was replaced and bind groups must be rebuilt.
    pub generation: u32,
}

/// View volume in camera-relative space.
#[derive(Clone, Copy)]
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
        use wgpu::BufferUsages as U;
        let quads = gpu.buffer("quads", QUADS_START as u64 * 16, U::STORAGE | U::COPY_DST | U::COPY_SRC);
        let sections = gpu.buffer("sections", MAX_SECTIONS as u64 * 16, U::STORAGE | U::COPY_DST);
        let visible = gpu.buffer("visible quads", MAX_VISIBLE as u64 * 8, U::STORAGE);
        let batches = gpu.buffer("batches", (MAX_BATCHES * 16) as u64, U::STORAGE | U::COPY_DST);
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
        let expand_bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("expand"),
            layout: &expand.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: batches.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: visible.as_entire_binding() },
            ],
        });
        Terrain {
            quads,
            sections,
            visible,
            index,
            batches,
            ranges: Ranges::new(QUADS_START),
            slots: (0..MAX_SECTIONS).rev().collect(),
            nodes: FxHashMap::default(),
            items: Vec::new(),
            stands: Vec::new(),
            horizon: Horizon::new(),
            outdoors: true,
            list_version: u64::MAX,
            seen_from: None,
            stale: true,
            batch_data: Vec::new(),
            expand,
            expand_bind,
            stats: TerrainStats::default(),
            generation: 0,
        }
    }

    /// Space for `n` quads, growing the buffer when full.
    fn reserve(&mut self, gpu: &Gpu, n: u32) -> Option<u32> {
        if let Some(at) = self.ranges.alloc(n) {
            return Some(at);
        }
        let limit = (gpu.device.limits().max_storage_buffer_binding_size as u64 / 16).min(u32::MAX as u64) as u32;
        let want = (self.ranges.capacity + self.ranges.capacity / 2).max(self.ranges.capacity + n).min(limit);
        if want < self.ranges.capacity + n {
            return None;
        }
        use wgpu::BufferUsages as U;
        let bigger = gpu.buffer("quads", want as u64 * 16, U::STORAGE | U::COPY_DST | U::COPY_SRC);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.quads, 0, &bigger, 0, self.ranges.capacity as u64 * 16);
        gpu.queue.submit([enc.finish()]);
        self.quads = bigger;
        self.ranges.grow(want);
        self.generation += 1;
        self.ranges.alloc(n)
    }

    fn slot(&mut self, gpu: &Gpu, node: Node, sy: i32) -> Option<u32> {
        let slot = self.slots.pop()?;
        let s = node.size();
        let data = SectionGpu { origin: [node.x * s, sy * s, node.z * s], level: node.level as u32 };
        gpu.queue.write_buffer(&self.sections, slot as u64 * 16, bytemuck::bytes_of(&data));
        Some(slot)
    }

    fn release(&mut self, n: NodeGpu) {
        self.ranges.free(n.at, n.len);
        for p in n.parts {
            self.slots.push(p.slot);
            if p.own {
                self.ranges.free(p.first, p.start[GROUPS]);
            }
        }
    }

    /// Drop everything, for switching worlds.
    pub fn clear(&mut self) {
        for n in std::mem::take(&mut self.nodes).into_values() {
            self.release(n);
        }
        self.items.clear();
        self.stands.clear();
        self.stale = true;
    }

    pub fn apply(&mut self, gpu: &Gpu, events: Vec<SceneEvent>) {
        if !events.is_empty() {
            self.stale = true;
        }
        for e in events {
            match e {
                SceneEvent::Put(node, sections) => {
                    if let Some(old) = self.nodes.remove(&node) {
                        self.release(old);
                    }
                    self.put(gpu, node, sections);
                }
                SceneEvent::PutSection(node, sy, mesh) => self.put_section(gpu, node, sy, mesh),
                SceneEvent::Drop(node) => {
                    if let Some(old) = self.nodes.remove(&node) {
                        self.release(old);
                    }
                }
            }
        }
    }

    fn put(&mut self, gpu: &Gpu, node: Node, sections: Vec<(i32, SectionMesh)>) {
        let len: usize = sections.iter().map(|s| s.1.quads.len()).sum();
        let mut out = NodeGpu { at: 0, len: 0, parts: Vec::with_capacity(sections.len()) };
        if len > 0 {
            let Some(at) = self.reserve(gpu, len as u32) else { return };
            out.at = at;
            out.len = len as u32;
            let mut first = at;
            // One upload per node keeps queue overhead low while streaming.
            if let Some(size) = wgpu::BufferSize::new(len as u64 * 16) {
                if let Some(mut dst) = gpu.queue.write_buffer_with(&self.quads, at as u64 * 16, size) {
                    let mut o = 0;
                    for (_, m) in &sections {
                        let b: &[u8] = bytemuck::cast_slice(&m.quads);
                        dst.slice(o..o + b.len()).copy_from_slice(b);
                        o += b.len();
                    }
                }
            }
            for (sy, m) in &sections {
                if let Some(slot) = self.slot(gpu, node, *sy) {
                    out.parts.push(Part { sy: *sy, slot, first, start: m.start, sunlit: m.sunlit, own: false });
                }
                first += m.quads.len() as u32;
            }
        }
        self.nodes.insert(node, out);
    }

    fn put_section(&mut self, gpu: &Gpu, node: Node, sy: i32, m: SectionMesh) {
        let Some(mut n) = self.nodes.remove(&node) else { return };
        if let Some(i) = n.parts.iter().position(|p| p.sy == sy) {
            let p = n.parts.swap_remove(i);
            self.slots.push(p.slot);
            if p.own {
                self.ranges.free(p.first, p.start[GROUPS]);
            }
        }
        let len = m.quads.len() as u32;
        if len > 0 {
            if let (Some(first), Some(slot)) = (self.reserve(gpu, len), self.slot(gpu, node, sy)) {
                gpu.queue.write_buffer(&self.quads, first as u64 * 16, bytemuck::cast_slice(&m.quads));
                n.parts.push(Part { sy, slot, first, start: m.start, sunlit: m.sunlit, own: true });
            }
        }
        self.nodes.insert(node, n);
    }

    /// Refresh the flat draw list and cave visibility if anything changed.
    fn refresh(&mut self, s: &Streamer, cam: IVec3) {
        let sec = IVec3::new(cam.x >> 5, cam.y >> 5, cam.z >> 5);
        let changed = self.stale || self.list_version != s.drawn_version;
        if !changed && self.seen_from == Some(sec) {
            return;
        }
        self.stale = false;
        self.list_version = s.drawn_version;
        self.seen_from = Some(sec);
        let (seen, outdoors) = reachable(s, sec);
        self.outdoors = outdoors;
        self.items.clear();
        self.stands.clear();
        for n in &s.drawn {
            let Some(g) = self.nodes.get(n) else { continue };
            let size = n.size();
            let mask = if n.level == 0 { seen.get(&ColPos::new(n.x, n.z)).copied().unwrap_or(0) } else { !0 };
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
            let wall = s.walls.get(n).copied().unwrap_or(i32::MIN / 2) as f32;
            self.stands.push(Stand { x: n.x * size, z: n.z * size, size: size as f32, wall, first, count: self.items.len() as u32 - first });
        }
    }

    /// Cull and list what each pass should draw, then queue the expansion.
    pub fn prepare(&mut self, gpu: &Gpu, s: &Streamer, v: &ViewSet) -> DrawLists {
        self.refresh(s, v.cam_block);
        let mut lists = DrawLists::default();
        let data = &mut self.batch_data;
        data.clear();
        let mut out = 0u32;

        // Walk outward so near hills can hide what lies behind them.
        let cy = v.cam_block.y as f32 + v.cam_frac.y;
        let plot = |s: &Stand| {
            let lo = Vec2::new((s.x - v.cam_block.x) as f32 - v.cam_frac.x, (s.z - v.cam_block.z) as f32 - v.cam_frac.z);
            Plot { lo, hi: lo + s.size }
        };
        // Mostly sorted already from the last frame, so this is quick.
        self.stands.sort_by(|a, b| plot(a).span().0.total_cmp(&plot(b).span().0));
        self.horizon.reset();
        // (item, faces turned this way, distance)
        let mut main: Vec<(u32, u32, f32)> = Vec::with_capacity(self.items.len());
        for st in &self.stands {
            let p = plot(st);
            for i in st.first..st.first + st.count {
                let it = &self.items[i as usize];
                if !it.seen || !(it.near || self.outdoors) {
                    continue;
                }
                let lo = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
                let half = it.size * 0.5;
                if !v.main.touches(lo + half, half + 1.0) || !self.horizon.shows(&p, lo.y + it.size + 1.0) {
                    continue;
                }
                let hi = lo + it.size;
                // A +X face can only be seen from its +X side, and so on.
                let toward = [lo.x < 0.0, hi.x > 0.0, lo.y < 0.0, hi.y > 0.0, lo.z < 0.0, hi.z > 0.0];
                let faces = toward.iter().enumerate().fold(0u32, |m, (f, &t)| m | (t as u32) << f);
                let near = Vec3::ZERO.clamp(lo, hi).length();
                main.push((i, faces, near));
            }
            self.horizon.block(&p, st.wall - cy);
        }
        for close in [true, false] {
            let start = out;
            for &(i, faces, d) in main.iter().filter(|m| (m.2 < CLOSE) == close) {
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
                if d >= CLOSE {
                    push(data, &mut out, it, G_CUTOUT, G_CUTOUT + 1);
                }
            }
            let run = Run { start, count: out - start };
            if close { lists.opaque = run } else { lists.far = run }
        }
        let start = out;
        for &(i, _, d) in main.iter().filter(|m| m.2 < CLOSE) {
            let it = &self.items[i as usize];
            push(data, &mut out, it, G_CUTOUT, G_CUTOUT + 1);
            if d < FOLIAGE_REACH {
                push(data, &mut out, it, G_FOLIAGE, G_FOLIAGE + 1);
            }
        }
        lists.cutout = Run { start, count: out - start };

        // Blended surfaces go back to front.
        let start = out;
        let mut blend: Vec<(f32, u32)> = main
            .iter()
            .filter(|(i, ..)| {
                let it = &self.items[*i as usize];
                it.start[G_BLEND + 1] > it.start[G_BLEND]
            })
            .map(|&(i, ..)| {
                let it = &self.items[i as usize];
                let c = (it.origin - v.cam_block).as_vec3() - v.cam_frac + it.size * 0.5;
                (c.length_squared(), i)
            })
            .collect();
        blend.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, i) in blend {
            push(data, &mut out, &self.items[i as usize], G_BLEND, G_BLEND + 1);
        }
        lists.blend = Run { start, count: out - start };
        self.stats.quads_drawn = out;

        // The ground is closed, so the faces turned toward the light are all
        // that is needed to cast its shadow.
        let l = v.light;
        let lit = [l.x > 0.0, l.x < 0.0, l.y > 0.0, l.y < 0.0, l.z > 0.0, l.z < 0.0];
        for &(c, ref f) in v.shadows {
            let start = out;
            let mut cut: Vec<u32> = Vec::new();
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
            for i in cut {
                push(data, &mut out, &self.items[i as usize], G_CUTOUT, if c == 0 { G_FOLIAGE + 1 } else { G_CUTOUT + 1 });
            }
            lists.shadow_cut[c] = Run { start, count: out - start };
        }
        self.stats = TerrainStats {
            sections: self.items.len() as u32,
            sections_drawn: main.len() as u32,
            quads_total: self.ranges.used,
            quads_drawn: self.stats.quads_drawn,
            quads_shadow: out - self.stats.quads_drawn,
            batches: data.len() as u32,
        };
        // Long lists dispatch as whole rows; pad with empty batches so the last
        // row never replays entries from an earlier frame.
        if data.len() > ROW {
            data.resize(data.len().next_multiple_of(ROW), Batch { first: 0, count: 0, section: 0, out: 0 });
        }
        gpu.queue.write_buffer(&self.batches, 0, bytemuck::cast_slice(data));
        lists
    }

    pub fn expand(&self, pass: &mut wgpu::ComputePass) {
        let n = self.batch_data.len() as u32;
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
fn push(data: &mut Vec<Batch>, out: &mut u32, it: &Item, g: usize, e: usize) {
    let (mut a, b) = (it.start[g], it.start[e]);
    while a < b {
        let n = (b - a).min(BATCH);
        if data.len() >= MAX_BATCHES || *out + n > MAX_VISIBLE {
            return;
        }
        data.push(Batch { first: it.first + a, count: n, section: it.slot, out: *out });
        *out += n;
        a += n;
    }
}

/// Flood outward from the camera through open section faces. Returns a bit per
/// section for every full-detail column, and whether the way leads outside.
fn reachable(s: &Streamer, cam: IVec3) -> (FxHashMap<ColPos, u32>, bool) {
    let mut outside = false;
    let mut seen: FxHashMap<ColPos, u32> = FxHashMap::default();
    let mut queue: Vec<(ColPos, i32, u8, u8)> = Vec::with_capacity(4096);
    let top = SY as i32 - 1;
    let sy = cam.y - SY_MIN;
    let here = ColPos::new(cam.x, cam.z);
    if (0..=top).contains(&sy) && s.links.contains_key(&here) {
        seen.insert(here, 1 << sy);
        queue.push((here, sy, 6, 0));
    } else {
        // Above, below or outside: anything touching the open air may show.
        outside = true;
        let edge = if sy < 0 { 0 } else { top };
        for p in s.links.keys() {
            seen.insert(*p, 1 << edge);
            queue.push((*p, edge, if sy < 0 { 3 } else { 2 }, 0));
        }
    }
    const STEP: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
    let mut at = 0;
    while at < queue.len() {
        let (p, y, from, went) = queue[at];
        at += 1;
        let links = s.links.get(&p).map_or(Links::ALL, |l| l[y as usize]);
        for (f, &(dx, dy, dz)) in STEP.iter().enumerate() {
            // Never double back along an axis, and only leave through open faces.
            if went >> (f ^ 1) & 1 != 0 || (from < 6 && !links.joined(from as usize, f)) {
                continue;
            }
            let (np, ny) = (p.offset(dx, dz), y + dy);
            if !(0..=top).contains(&ny) || !s.links.contains_key(&np) {
                outside |= ny > 0;
                continue;
            }
            let m = seen.entry(np).or_insert(0);
            if *m >> ny & 1 != 0 {
                continue;
            }
            *m |= 1 << ny;
            queue.push((np, ny, (f ^ 1) as u8, went | 1 << f));
        }
    }
    (seen, outside)
}
