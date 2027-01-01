//! Instanced boxes for everything that is not terrain.

use super::gpu::Gpu;
use crate::paint::{items::Skin, skin_layer};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2};

mod contacts;
pub(crate) use contacts::Contact;

pub const MAX_ACTORS: usize = 160_000;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Actor {
    pub rows: [Vec4; 3],
    pub light: Vec4,
    pub tint: u32,
    pub flags: u32,
    pub layers: [u32; 2],
    pub uv: Vec4,
}

pub const CARD: u32 = 1;
pub const HAND: u32 = 2;
pub const UNLIT: u32 = 4;
pub const WHOLE: u32 = 8;
/// A solid cut from an icon. Each side picks up the colour at its own edge.
pub const EXTRUDED: u32 = 16;
/// Nine-slice the tile. The bevel keeps its width on a part of any shape.
pub const PANEL: u32 = 32;

pub fn rgb(c: u32) -> u32 {
    (c >> 16 & 255) | (c & 0xFF00) | (c & 255) << 16 | 0xFF00_0000
}

/// Same texture on all six faces.
pub fn all_faces(layer: u32) -> [u32; 2] {
    let three = layer | layer << 10 | layer << 20;
    [three, three]
}
pub fn faces(l: [u32; 6]) -> [u32; 2] {
    [l[0] | l[1] << 10 | l[2] << 20, l[3] | l[4] << 10 | l[5] << 20]
}

/// Turn a packed light cell into shader input.
pub fn light(l: u16) -> Vec4 {
    Vec4::new((l & 15) as f32, (l >> 4 & 15) as f32, (l >> 8 & 15) as f32, (l >> 12) as f32) / 15.0
}

/// Collects boxes for one frame with a current transform and look.
pub struct Stage {
    pub list: Vec<Actor>,
    pub(crate) contacts: Vec<Contact>,
    /// End of the creature and loose item instances, before weather, UI
    /// markers or the first-person model. Only this prefix enters the lake.
    pub world_end: u32,
    pub at: Mat4,
    pub light: Vec4,
    pub flags: u32,
    /// Blend from a corner carry to the centre sight line when aiming.
    pub hand_aim: f32,
    /// Rigid transform of the held object, or the bare fist for a punch.
    pub grip: Option<(u16, Mat4)>,
    /// Apparent squared distance multiplier for detail on a zoom lens.
    pub lens_scale2: f32,
}

impl Default for Stage {
    fn default() -> Self {
        Stage { list: Vec::new(), contacts: Vec::new(), world_end: 0, at: Mat4::IDENTITY, light: Vec4::X, flags: 0, hand_aim: 0.0, grip: None, lens_scale2: 1.0 }
    }
}

impl Stage {
    pub fn distance_squared(&self) -> f32 {
        self.at.w_axis.truncate().length_squared() * self.lens_scale2
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.contacts.clear();
        self.world_end = 0;
        self.flags = 0;
        self.hand_aim = 0.0;
        self.grip = None;
        self.lens_scale2 = 1.0;
    }

    /// Everything drawn inside `f` moves with a joint at `pivot`.
    pub fn joint(&mut self, pivot: Vec3, turn: glam::Quat, f: impl FnOnce(&mut Stage)) {
        let parent = self.at;
        self.at *= Mat4::from_rotation_translation(turn, pivot);
        f(self);
        self.at = parent;
    }

    pub fn held(&mut self, item: u16, pivot: Vec3, turn: glam::Quat, f: impl FnOnce(&mut Stage)) {
        self.joint(pivot, turn, |s| {
            s.grip = Some((item, s.at));
            f(s);
        });
    }

    /// A box centred at `c`.
    pub fn cube(&mut self, c: Vec3, size: Vec3, layer: u32, tint: u32) {
        self.push(c, size, all_faces(layer), tint, Vec4::new(c.x * 0.37 + 0.31, c.y * 0.41 + 0.17, 1.0, 1.0), 0);
    }

    /// A box with a framed surface at `density` tiles per block. The skin
    /// has to be opaque. Panels cast shadows without sampling a mask.
    pub fn panel(&mut self, c: Vec3, size: Vec3, layer: u32, tint: u32, density: f32, glow: f32) {
        self.push(c, size, all_faces(layer), tint, Vec4::new(0.0, 0.0, density, density), PANEL | ((glow * 255.0) as u32) << 8);
    }

    /// A box that glows. `glow` is 0..1.
    pub fn lamp(&mut self, c: Vec3, size: Vec3, layer: u32, tint: u32, glow: f32) {
        self.push(c, size, all_faces(layer), tint, Vec4::new(0.0, 0.0, 1.0, 1.0), ((glow * 255.0) as u32) << 8);
    }

    /// A flat picture facing ±Z.
    pub fn card(&mut self, c: Vec3, size: Vec2, layer: u32, tint: u32) {
        self.push(c, size.extend(0.002), all_faces(layer), tint, Vec4::new(0.0, 0.0, 1.0, 1.0), CARD | WHOLE);
    }

    pub fn push(&mut self, c: Vec3, size: Vec3, layers: [u32; 2], tint: u32, uv: Vec4, flags: u32) {
        if self.list.len() >= MAX_ACTORS {
            return;
        }
        // The local transform is diagonal apart from translation. Scale
        // each basis vector once, then transpose directly into GPU rows.
        let m = self.at;
        let t = Mat4::from_cols(m.x_axis * size.x, m.y_axis * size.y, m.z_axis * size.z, m * c.extend(1.0)).transpose();
        self.list.push(Actor { rows: [t.x_axis, t.y_axis, t.z_axis], light: self.light, tint, flags: flags | self.flags, layers, uv });
    }

    /// Lightweight slices for distant drops. Held items use solid profiles.
    fn slab_card(&mut self, size: f32, layer: u32) {
        for k in 0..5 {
            let z = (k as f32 - 2.0) * 0.012 * size;
            // Inner slices are darker so the edge reads as a side.
            let edge = if k == 0 || k == 4 { 0xFFFF_FFFF } else { rgb(0x9A9A9A) };
            self.card(Vec3::new(0.0, 0.0, z), vec2(size, size), layer, edge);
        }
    }

    /// A block or item as an object about one unit across, centred here.
    pub fn thing(&mut self, item: u16, size: f32) {
        use fellspar_core::block::{self, Shape, reg};
        if item >= fellspar_core::item::FIRST_ITEM {
            self.slab_card(size, crate::paint::item_layer(item));
            return;
        }
        let d = reg().def(item);
        if matches!(d.shape, Shape::Cross | Shape::Pad) || matches!(d.shape, Shape::Model(block::Model::Ladder | block::Model::Door)) {
            self.slab_card(size, reg().tex[item as usize][0] as u32);
            return;
        }
        for c in block::cuboids(item, 0b11).as_slice() {
            let a = Vec3::from_array(c.min.map(|v| v as f32 / 8.0));
            let b = Vec3::from_array(c.max.map(|v| v as f32 / 8.0));
            let mid = (a + b) * 0.5 - 0.5;
            // Texture windows follow the box's place inside the block.
            let k = 1.0 / size;
            self.push(mid * size, (b - a) * size, faces(c.tex.map(|t| t as u32)), !0, Vec4::new(mid.x + 0.5, 0.5 - mid.y, k, k), 0);
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct HandData {
    pub proj: Mat4,
    pub to_world: Mat4,
}

impl HandData {
    /// Map a point in the jittered hand view back to its position in the
    /// last resolved frame. The hand uses its own lens and follows the
    /// tool even when the camera is stationary. A switch invalidates it.
    pub(crate) fn track(&mut self, jitter: Vec3, stage: &Stage, previous: &mut Option<(u16, Mat4)>) -> Mat4 {
        let last = *previous;
        *previous = stage.grip.map(|(item, grip)| (item, self.proj * grip));
        self.proj = Mat4::from_translation(jitter) * self.proj;
        match (last, stage.grip) {
            (Some((before, proj)), Some((now, grip))) if before == now => proj * (self.proj * grip).inverse(),
            _ => Mat4::ZERO,
        }
    }

    /// Move the resting hand out on wide displays. On narrow windows scale
    /// both axes together about the lower edge. Preserve the TAA jitter.
    pub(crate) fn framed(mut self, aim: f32) -> Self {
        let aspect = self.proj.y_axis.y / self.proj.x_axis.x;
        let fit = (aspect / 1.65).min(1.0);
        let wide = (1.0 - (16.0 / 9.0) / aspect).max(0.0);
        self.proj.x_axis.x *= fit;
        self.proj.y_axis.y *= fit;
        self.proj.z_axis.x -= wide * 0.52 * (1.0 - aim);
        self.proj.z_axis.y += 1.0 - fit - aim * (1.0 - fit).min(0.18);
        self
    }
}

// The first 36 indices preserve the per-face UV seams. For depth-only
// boxes, the same winding and diagonals need just eight distinct vertices.
fn box_indices() -> [u16; 72] {
    let corners = [[1, 3, 5, 7], [0, 4, 2, 6], [2, 6, 3, 7], [0, 1, 4, 5], [4, 5, 6, 7], [0, 2, 1, 3]];
    std::array::from_fn(|i| {
        let face = i % 36 / 6;
        let c = [0, 1, 2, 2, 1, 3][i % 6];
        if i < 36 { (face * 4 + c) as u16 } else { corners[face][c] }
    })
}

fn solid_skin(layers: [u32; 2]) -> bool {
    let layer = layers[0] & 1023;
    let index = layer.wrapping_sub(skin_layer(Skin::Plain)) as usize;
    matches!(Skin::ALL.get(index), Some(Skin::Plain | Skin::Fluff | Skin::Pelt | Skin::Shell | Skin::Chitin | Skin::Scales | Skin::Feather | Skin::Charcoal | Skin::Sleeve
        | Skin::Enamel | Skin::Airframe | Skin::Machined | Skin::Carbon | Skin::Tread | Skin::Radiator
        | Skin::Upholstery | Skin::Lens | Skin::Console | Skin::Chevron))
        && layers == all_faces(layer)
}

/// Keep colour draw order intact. Only shadow depth is order independent.
/// Fill from both ends, leaving a gap for non-casters. Animated transforms
/// usually leave the exact same instance IDs on the GPU for many frames.
#[derive(Default)]
struct Casters {
    ids: Vec<u32>,
    solid_end: u32,
    masked_start: u32,
}

impl Casters {
    fn update(&mut self, actors: &[Actor]) -> bool {
        let n = actors.iter().rposition(|a| a.flags & (HAND | UNLIT) == 0).map_or(0, |i| i + 1);
        let mut changed = n > self.ids.len();
        self.ids.resize(n, 0);
        let (mut front, mut back) = (0, n);
        for (i, a) in actors[..n].iter().enumerate() {
            if a.flags & (HAND | UNLIT) != 0 {
                continue;
            }
            let slot = if a.flags & CARD == 0 && (a.flags & PANEL != 0 || solid_skin(a.layers)) {
                front += 1;
                front - 1
            } else {
                back -= 1;
                back
            };
            changed |= self.ids[slot] != i as u32;
            self.ids[slot] = i as u32;
        }
        self.solid_end = front as u32;
        self.masked_start = back as u32;
        changed
    }
}

pub struct ActorPass {
    buffer: wgpu::Buffer,
    contacts: wgpu::Buffer,
    pub contact_count: u32,
    indices: wgpu::Buffer,
    shadow_ids: wgpu::Buffer,
    casters: Casters,
    pub hand: wgpu::Buffer,
    pub bind: wgpu::BindGroup,
    pipe: super::ScenePipelines,
    reflection: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub count: u32,
    solid_shadow: wgpu::RenderPipeline,
}

pub struct Layouts<'a> {
    pub frame: &'a wgpu::BindGroupLayout,
    pub lite: &'a wgpu::BindGroupLayout,
    pub cascade: &'a wgpu::BindGroupLayout,
}

impl ActorPass {
    pub fn new(gpu: &Gpu, common: &str, l: Layouts, art: &wgpu::TextureView, surface: &wgpu::TextureView, smp: &wgpu::Sampler) -> ActorPass {
        use wgpu::BufferUsages as U;
        use wgpu::ShaderStages as S;
        let buffer = gpu.buffer("actors", (MAX_ACTORS * size_of::<Actor>()) as u64, U::STORAGE | U::COPY_DST);
        let contacts = gpu.buffer("ground contacts", (contacts::CAPACITY * size_of::<Contact>()) as u64, U::VERTEX | U::COPY_DST);
        let data = box_indices();
        let indices = gpu.buffer("box indices", size_of_val(&data) as u64, U::INDEX | U::COPY_DST);
        gpu.queue.write_buffer(&indices, 0, bytemuck::cast_slice(&data));
        let shadow_ids = gpu.buffer("shadow casters", (MAX_ACTORS * 4) as u64, U::VERTEX | U::COPY_DST);
        let hand = gpu.buffer("hand", size_of::<HandData>() as u64, U::UNIFORM | U::COPY_DST);
        let both = S::VERTEX | S::FRAGMENT;
        let tex = |b| super::entry(b, S::FRAGMENT, super::texture(wgpu::TextureViewDimension::D2Array, false));
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("actors"),
            entries: &[super::entry(0, both, super::storage()), tex(1), tex(2), super::entry(3, S::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)), super::entry(4, S::VERTEX, super::uniform())],
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("actors"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(art) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(surface) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(smp) },
                wgpu::BindGroupEntry { binding: 4, resource: hand.as_entire_binding() },
            ],
        });
        let (enable, half_ty) = if gpu.half { ("enable f16;\n", "f16") } else { ("", "f32") };
        let actor_src = include_str!("../shaders/actors.wgsl").replace("HALF", half_ty);
        let module = gpu.shader("actors", &[enable, common, &actor_src]);
        let caster = [Some(wgpu::VertexBufferLayout {
            array_stride: 4,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Uint32],
        })];
        let make = |label, groups: &[Option<&wgpu::BindGroupLayout>], vs, fs: Option<&str>, targets: &[Option<wgpu::ColorTargetState>], cmp, bias| {
            let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 });
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: if targets.is_empty() { &caster } else { &[] } },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: super::DEPTH, depth_write_enabled: Some(true), depth_compare: Some(cmp), stencil: Default::default(), bias }),
                multisample: Default::default(),
                fragment: fs.map(|name| wgpu::FragmentState { module: &module, entry_point: Some(name), compilation_options: Default::default(), targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipe = super::scene_pipelines(gpu, |targets| make("actors", &[Some(l.frame), Some(&layout)], "vs_actor", Some("fs_actor"), targets, wgpu::CompareFunction::GreaterEqual, Default::default()));
        let reflection = make("reflected actors", &[Some(l.frame), Some(&layout)], "vs_mirror_actor", Some("fs_mirror_actor"), &[super::color_target(super::HDR, None)], wgpu::CompareFunction::GreaterEqual, Default::default());
        let slope = wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 };
        let groups = &[Some(l.lite), Some(&layout), Some(l.cascade)];
        let shadow = make("actor shadows", groups, "vs_actor_shadow", Some("fs_actor_shadow"), &[], wgpu::CompareFunction::Less, slope);
        let solid_shadow = make("solid actor shadows", groups, "vs_solid_shadow", None, &[], wgpu::CompareFunction::Less, slope);
        ActorPass { buffer, contacts, contact_count: 0, indices, shadow_ids, casters: Casters::default(), hand, bind, pipe, reflection, shadow, count: 0, solid_shadow }
    }

    pub fn upload(&mut self, gpu: &Gpu, stage: &Stage, hand: &HandData) {
        self.count = stage.list.len() as u32;
        self.contact_count = stage.contacts.len() as u32;
        if self.contact_count > 0 {
            gpu.queue.write_buffer(&self.contacts, 0, bytemuck::cast_slice(&stage.contacts));
        }
        if self.casters.update(&stage.list) {
            gpu.queue.write_buffer(&self.shadow_ids, 0, bytemuck::cast_slice(&self.casters.ids));
        }
        if self.count > 0 {
            gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&stage.list));
        }
        if stage.grip.is_some() || stage.list.iter().rev().any(|a| a.flags & HAND != 0) {
            gpu.queue.write_buffer(&self.hand, 0, bytemuck::bytes_of(hand));
        }
    }

    pub fn draw(&self, p: &mut wgpu::RenderPass, tracking: bool) {
        if self.count > 0 {
            p.set_pipeline(&self.pipe[tracking as usize]);
            p.set_bind_group(1, &self.bind, &[]);
            p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            p.draw_indexed(0..36, 0, 0..self.count);
        }
    }

    pub fn draw_contacts(&self, p: &mut wgpu::RenderPass) {
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        p.set_vertex_buffer(0, self.contacts.slice(..));
        p.draw_indexed(36..72, 0, 0..self.contact_count);
    }

    pub fn draw_reflection(&self, p: &mut wgpu::RenderPass, end: u32) {
        debug_assert!(end <= self.count);
        p.set_pipeline(&self.reflection);
        p.set_bind_group(1, &self.bind, &[]);
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        p.draw_indexed(0..36, 0, 0..end);
    }

    pub fn draw_shadow(&self, p: &mut wgpu::RenderPass) {
        let c = &self.casters;
        if c.ids.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        p.set_vertex_buffer(0, self.shadow_ids.slice(..));
        if c.solid_end > 0 {
            p.set_pipeline(&self.solid_shadow);
            p.draw_indexed(36..72, 0, 0..c.solid_end);
        }
        if c.masked_start < c.ids.len() as u32 {
            p.set_pipeline(&self.shadow);
            p.draw_indexed(0..36, 0, c.masked_start..c.ids.len() as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, vec3};

    #[test]
    fn nested_boxes_keep_the_original_transform_and_restore_parents() {
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(0.73), vec3(-12.0, 3.0, 1.0));
        let mut stage = Stage { at: root, ..Default::default() };
        let centre = vec3(-0.2, 0.4, 0.8);
        let size = vec3(1.3, 0.14, 0.002);
        stage.joint(Vec3::Y, Quat::from_rotation_x(0.3), |s| {
            let outer = s.at;
            s.joint(centre, Quat::from_rotation_z(-0.6), |s| {
                let expected = s.at * Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, centre);
                s.cube(centre, size, 1, !0);
                assert_eq!(s.list[0].rows, [expected.row(0), expected.row(1), expected.row(2)]);
            });
            assert_eq!(s.at, outer);
        });
        assert_eq!(stage.at, root);
    }

    #[test]
    fn indexed_boxes_keep_the_same_triangles_and_face_winding() {
        let indices = box_indices();
        for i in 0..36 {
            let face = i / 6;
            let c = [0, 1, 2, 2, 1, 3][i % 6];
            assert_eq!(indices[i] as usize, 4 * face + c);
            let (mut a, mut b) = (c & 1, c >> 1);
            if matches!(face, 0 | 2 | 5) {
                std::mem::swap(&mut a, &mut b);
            }
            let s = 1 - (face & 1);
            let [x, y, z] = match face / 2 {
                0 => [s, b, a],
                1 => [a, s, b],
                _ => [a, b, s],
            };
            assert_eq!(indices[i + 36] as usize, x + 2 * y + 4 * z);
        }
    }

    #[test]
    fn only_opaque_skin_boxes_take_the_depth_only_path() {
        for &skin in Skin::ALL {
            if solid_skin(all_faces(skin_layer(skin))) {
                let art = crate::paint::items::paint_skin(skin);
                assert!(art.alpha.iter().all(|&a| a == 1.0), "{skin:?}");
            }
        }
        let plain = skin_layer(Skin::Plain);
        let mask = skin_layer(Skin::Puff);
        let mut s = Stage::default();
        for (layer, flags) in [(plain, 0), (mask, 0), (plain, HAND), (plain, CARD), (plain, UNLIT), (plain, 255 << 16), (plain, HAND)] {
            s.push(Vec3::ZERO, Vec3::ONE, all_faces(layer), !0, Vec4::ZERO, flags);
        }
        let mut c = Casters::default();
        assert!(c.update(&s.list));
        assert_eq!(&c.ids[..c.solid_end as usize], &[0, 5]);
        assert_eq!(&c.ids[c.masked_start as usize..], &[3, 1]);
        s.list[0].rows[2].w += 3.0;
        assert!(!c.update(&s.list));
        s.list[0].layers = faces([plain, plain, plain, plain, mask, plain]);
        assert!(c.update(&s.list));
        assert_eq!(&c.ids[..c.solid_end as usize], &[5]);
        assert_eq!(&c.ids[c.masked_start as usize..], &[3, 1, 0]);
        c.update(&s.list[6..]);
        assert!(c.ids.is_empty());
    }

    #[test]
    #[ignore = "requires a graphics adapter"]
    fn solid_and_masked_shadow_paths_agree_on_opaque_boxes() {
        use crate::headless::Studio;
        use crate::render::{Quality, Scene, gpu::view, read_pixels};
        use fellspar_core::stream::StreamConfig;

        let quality = Quality { shadow_size: 512, cascades: 1, taa: false, bloom: false, sunbeams: false, reflections: 0, scale: 1.0 };
        let config = StreamConfig { detail: 1.0, horizon: 640.0, workers: 1 };
        let mut st = Studio::new(2026, 192, 128, config, quality);
        let scene = Scene { pitch: -0.23, ..Default::default() };
        let draw = |st: &mut Studio| {
            st.renderer.cut();
            let frame = st.renderer.render(&scene, &st.stream, vec![], &st.stage, &view(&st.target));
            st.renderer.submit(frame);
            read_pixels(&st.renderer.gpu, &st.target)
        };
        st.stage.cube(vec3(0.0, -1.6, -5.0), vec3(12.0, 0.1, 9.0), skin_layer(Skin::Plain), !0);
        st.stage.card(vec3(-1.6, 0.0, -4.0), Vec2::splat(1.3), skin_layer(Skin::Puff), !0);
        st.stage.joint(vec3(0.5, -0.2, -4.0), Quat::from_rotation_y(0.65), |s| {
            s.cube(Vec3::ZERO, vec3(1.2, 2.5, 0.7), skin_layer(Skin::Pelt), !0);
        });
        let fast = draw(&mut st);
        assert_eq!(st.renderer.actors.casters.solid_end, 2);
        // A spare high bit bypasses the uniform-layer fast path without
        // changing any of the six ten-bit texture indices in the shader.
        for actor in &mut st.stage.list {
            actor.layers[0] |= 1 << 31;
        }
        let masked = draw(&mut st);
        assert_eq!(st.renderer.actors.casters.solid_end, 0);
        assert!(fast == masked, "solid depth changed the shadow");
        st.renderer.quality.cascades = 0;
        assert!(fast != draw(&mut st), "fixture needs a visible shadow");
    }
}
