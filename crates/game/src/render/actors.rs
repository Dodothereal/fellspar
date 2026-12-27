//! Instanced boxes for everything that is not terrain.

use super::gpu::Gpu;
use glam::{Mat4, Vec2, Vec3, Vec4, vec2};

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
    pub at: Mat4,
    pub light: Vec4,
    pub flags: u32,
    /// Blend from a corner carry to the centre sight line when aiming.
    pub hand_aim: f32,
    stack: Vec<Mat4>,
}

impl Default for Stage {
    fn default() -> Self {
        Stage { list: Vec::new(), at: Mat4::IDENTITY, light: Vec4::new(1.0, 0.0, 0.0, 0.0), flags: 0, hand_aim: 0.0, stack: Vec::new() }
    }
}

impl Stage {
    pub fn clear(&mut self) {
        self.list.clear();
        self.flags = 0;
        self.hand_aim = 0.0;
    }

    /// Everything drawn inside `f` moves with a joint at `pivot`.
    pub fn joint(&mut self, pivot: Vec3, turn: glam::Quat, f: impl FnOnce(&mut Stage)) {
        self.stack.push(self.at);
        self.at *= Mat4::from_rotation_translation(turn, pivot);
        f(self);
        self.at = self.stack.pop().unwrap();
    }

    /// A box centred at `c`.
    pub fn cube(&mut self, c: Vec3, size: Vec3, layer: u32, tint: u32) {
        self.push(c, size, all_faces(layer), tint, Vec4::new(c.x * 0.37 + 0.31, c.y * 0.41 + 0.17, 1.0, 1.0), 0);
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
        let m = self.at * Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, c);
        self.list.push(Actor { rows: [m.row(0), m.row(1), m.row(2)], light: self.light, tint, flags: flags | self.flags, layers, uv });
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

pub struct ActorPass {
    buffer: wgpu::Buffer,
    pub hand: wgpu::Buffer,
    pub bind: wgpu::BindGroup,
    pub pipe: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub count: u32,
    shadow_count: u32,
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
        let module = gpu.shader("actors", &[common, include_str!("../shaders/actors.wgsl")]);
        let make = |label, groups: &[Option<&wgpu::BindGroupLayout>], vs, fs, color: Option<wgpu::TextureFormat>, cmp, bias| {
            let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 });
            let targets = color.map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL }));
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: super::DEPTH, depth_write_enabled: Some(true), depth_compare: Some(cmp), stencil: Default::default(), bias }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: targets.as_slice() }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipe = make("actors", &[Some(l.frame), Some(&layout)], "vs_actor", "fs_actor", Some(gpu.scene_format()), wgpu::CompareFunction::GreaterEqual, Default::default());
        let slope = wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 };
        let shadow = make("actor shadows", &[Some(l.lite), Some(&layout), Some(l.cascade)], "vs_actor_shadow", "fs_actor_shadow", None, wgpu::CompareFunction::Less, slope);
        ActorPass { buffer, hand, bind, pipe, shadow, count: 0, shadow_count: 0 }
    }

    pub fn upload(&mut self, gpu: &Gpu, stage: &Stage, hand: &HandData) {
        self.count = stage.list.len() as u32;
        // The entire view model comes last. Skip its vertices in every
        // shadow cascade; the shader still handles any interleaved flags.
        self.shadow_count = stage.list.iter().rposition(|a| a.flags & HAND == 0).map_or(0, |i| i as u32 + 1);
        if self.count > 0 {
            gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&stage.list));
        }
        gpu.queue.write_buffer(&self.hand, 0, bytemuck::bytes_of(&hand.framed(stage.hand_aim)));
    }

    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        if self.count > 0 {
            p.set_pipeline(&self.pipe);
            p.set_bind_group(1, &self.bind, &[]);
            p.draw(0..36, 0..self.count);
        }
    }

    pub fn draw_shadow(&self, p: &mut wgpu::RenderPass) {
        if self.shadow_count > 0 {
            p.set_pipeline(&self.shadow);
            p.set_bind_group(1, &self.bind, &[]);
            p.draw(0..36, 0..self.shadow_count);
        }
    }
}
