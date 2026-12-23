//! Immediate-mode drawing for the interface: boxes, text, icons and pointers.
//! Everything goes out in one instanced draw.

use super::gpu::{Gpu, view};
use crate::paint;
use fellspar_core::block::{self, Shape, id_of, reg};
use fellspar_core::item::{FIRST_ITEM, Stack};
use fontdue::Font;
use glam::{Vec2, vec2};
use rustc_hash::FxHashMap;

const ATLAS: u32 = 2048;
const MAX_ITEMS: usize = 24_000;
/// Side of the picture used by the map screen.
pub const CHART: u32 = 512;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Face {
    /// Titles.
    Display,
    Body,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Item {
    origin: [f32; 2],
    u: [f32; 2],
    v: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    clip: [f32; 4],
    top: u32,
    bottom: u32,
    border: u32,
    kind: u32,
    radius: f32,
    stroke: f32,
    soft: f32,
    layer: u32,
}

/// sRGB colour with alpha.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ink(pub u32);

impl Ink {
    pub const fn rgb(c: u32) -> Ink {
        Ink((c >> 16 & 255) | (c & 0xFF00) | (c & 255) << 16 | 0xFF00_0000)
    }
    pub fn a(self, a: f32) -> Ink {
        Ink(self.0 & 0x00FF_FFFF | ((self.0 >> 24) as f32 * a.clamp(0.0, 1.0)) as u32 * 0x0100_0000)
    }
    pub fn mix(self, o: Ink, t: f32) -> Ink {
        let f = |s: u32| {
            let (a, b) = ((self.0 >> s & 255) as f32, (o.0 >> s & 255) as f32);
            ((a + (b - a) * t.clamp(0.0, 1.0)) as u32 & 255) << s
        };
        Ink(f(0) | f(8) | f(16) | f(24))
    }
}

/// The interface palette.
pub mod ink {
    use super::Ink;
    pub const WHITE: Ink = Ink::rgb(0xFFFFFF);
    pub const PAPER: Ink = Ink::rgb(0xEFE8D8);
    pub const MUTED: Ink = Ink::rgb(0xA9A9B8);
    pub const FAINT: Ink = Ink::rgb(0x6C7086);
    pub const NIGHT: Ink = Ink::rgb(0x0E1220);
    pub const SLATE: Ink = Ink::rgb(0x1B2136);
    pub const RAISED: Ink = Ink::rgb(0x2A3250);
    pub const BRASS: Ink = Ink::rgb(0xC8A96A);
    pub const TIDE: Ink = Ink::rgb(0x63DCCB);
    pub const EMBER: Ink = Ink::rgb(0xF0683C);
    pub const AMBER: Ink = Ink::rgb(0xF2BE4E);
    pub const ROSE: Ink = Ink::rgb(0xE8607F);
    pub const BLACK: Ink = Ink::rgb(0x000000);
}

#[derive(Clone, Copy)]
struct Glyph {
    uv: [f32; 4],
    w: f32,
    h: f32,
    left: f32,
    top: f32,
    advance: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - d * 2.0, self.h - d * 2.0)
    }
    pub fn mid(&self) -> Vec2 {
        vec2(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
}

/// Pointer and typing for one frame, in interface units.
#[derive(Clone, Debug, Default)]
pub struct Pointer {
    pub at: Vec2,
    pub down: bool,
    pub pressed: bool,
    pub alt_pressed: bool,
    pub wheel: f32,
    pub shift: bool,
}

pub struct Ui {
    items: Vec<Item>,
    /// Pixels per interface unit.
    pub scale: f32,
    /// Screen size in interface units.
    pub size: Vec2,
    pub mouse: Pointer,
    pub time: f32,
    clip: [f32; 4],
    fonts: [Font; 2],
    glyphs: FxHashMap<(Face, char, u16), Glyph>,
    pen: (u32, u32, u32),
    atlas: wgpu::Texture,
    chart: wgpu::Texture,
    buffer: wgpu::Buffer,
    globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipe: wgpu::RenderPipeline,
    /// Something under the pointer used the click already.
    pub captured: bool,
    /// Text shown beside the pointer at the end of the frame.
    tip: Option<Vec<(String, Ink)>>,
    /// Slider or scrollbar being dragged.
    pub active: Option<u64>,
}

impl Ui {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat, art: &wgpu::TextureView) -> Ui {
        use wgpu::{BufferUsages as U, TextureUsages as T};
        let font = |b: &[u8]| Font::from_bytes(b, fontdue::FontSettings::default()).expect("bundled font");
        let fonts = [font(include_bytes!("../../../../assets/fonts/marcellus/Marcellus-Regular.ttf")), font(include_bytes!("../../../../assets/fonts/alegreya-sans/AlegreyaSans-Medium.ttf"))];
        let atlas = gpu.target("glyphs", ATLAS, ATLAS, wgpu::TextureFormat::R8Unorm, T::TEXTURE_BINDING | T::COPY_DST);
        let chart = gpu.target("chart", CHART, CHART, wgpu::TextureFormat::Rgba8UnormSrgb, T::TEXTURE_BINDING | T::COPY_DST);
        let buffer = gpu.buffer("ui items", (MAX_ITEMS * size_of::<Item>()) as u64, U::STORAGE | U::COPY_DST);
        let globals = gpu.buffer("ui globals", 16, U::UNIFORM | U::COPY_DST);
        let module = gpu.shader("ui", &[include_str!("../shaders/ui.wgsl")]);
        let pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_ui"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_ui"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: output, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let smp = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view(&atlas)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(art) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&smp) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&view(&chart)) },
            ],
        });
        Ui {
            items: Vec::new(),
            scale: 1.0,
            size: vec2(1920.0, 1080.0),
            mouse: Pointer::default(),
            time: 0.0,
            clip: [0.0, 0.0, 1e6, 1e6],
            fonts,
            glyphs: FxHashMap::default(),
            pen: (1, 1, 0),
            atlas,
            chart,
            buffer,
            globals,
            bind,
            pipe,
            captured: false,
            tip: None,
            active: None,
        }
    }

    /// Start a frame. `px` is the target size, `zoom` a user preference.
    pub fn begin(&mut self, px: Vec2, zoom: f32, time: f32) {
        self.items.clear();
        self.scale = (px.y / 1080.0).min(px.x / 1500.0).max(0.4) * zoom;
        self.size = px / self.scale;
        self.clip = [0.0, 0.0, px.x, px.y];
        self.time = time;
        self.captured = false;
        self.tip = None;
        if !self.mouse.down {
            self.active = None;
        }
    }

    /// Draw everything queued this frame.
    pub fn finish(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, out: &wgpu::TextureView) {
        if let Some(lines) = self.tip.take() {
            self.draw_tip(gpu, &lines);
        }
        if self.items.is_empty() {
            return;
        }
        let n = self.items.len().min(MAX_ITEMS);
        let px = self.size * self.scale;
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&[px.x, px.y, self.time, 0.0]));
        gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.items[..n]));
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, &self.bind, &[]);
        p.draw(0..4, 0..n as u32);
    }

    /// Restrict drawing to a box until the returned value is restored.
    pub fn push_clip(&mut self, r: Rect) -> [f32; 4] {
        let old = self.clip;
        let s = self.scale;
        self.clip = [old[0].max(r.x * s), old[1].max(r.y * s), old[2].min((r.x + r.w) * s), old[3].min((r.y + r.h) * s)];
        old
    }
    pub fn pop_clip(&mut self, old: [f32; 4]) {
        self.clip = old;
    }

    fn raw(&mut self, r: Rect) -> Item {
        let s = self.scale;
        Item {
            origin: [r.x * s, r.y * s],
            u: [r.w * s, 0.0],
            v: [0.0, r.h * s],
            size: [r.w * s, r.h * s],
            uv: [0.0, 0.0, 1.0, 1.0],
            clip: self.clip,
            top: !0,
            bottom: !0,
            border: 0,
            kind: 0,
            radius: 0.0,
            stroke: 0.0,
            soft: 0.0,
            layer: 0,
        }
    }

    pub fn rect(&mut self, r: Rect, c: Ink) {
        self.boxed(r, c, c, 0.0, 0.0, Ink(0));
    }

    /// Rounded box with a vertical gradient and an optional border.
    pub fn boxed(&mut self, r: Rect, top: Ink, bottom: Ink, radius: f32, stroke: f32, border: Ink) {
        let s = self.scale;
        let mut i = self.raw(r);
        i.top = top.0;
        i.bottom = bottom.0;
        i.radius = (radius * s).min(i.size[0].min(i.size[1]) * 0.5);
        i.stroke = if stroke > 0.0 { (stroke * s).max(1.0) } else { 0.0 };
        i.border = border.0;
        self.items.push(i);
    }

    pub fn shadow(&mut self, r: Rect, radius: f32, soft: f32, c: Ink) {
        let s = self.scale;
        let mut i = self.raw(r);
        i.top = c.0;
        i.bottom = c.0;
        i.radius = radius * s;
        i.soft = soft * s;
        self.items.push(i);
    }

    /// The standard window background.
    pub fn panel(&mut self, r: Rect) {
        self.shadow(Rect::new(r.x, r.y + 8.0, r.w, r.h), 14.0, 26.0, ink::BLACK.a(0.55));
        self.boxed(r, ink::SLATE.a(0.96), ink::NIGHT.a(0.97), 12.0, 1.5, ink::BRASS.a(0.55));
        self.boxed(r.inset(5.0), Ink(0), Ink(0), 8.0, 1.0, ink::BRASS.a(0.16));
    }

    pub fn pie(&mut self, at: Vec2, radius: f32, amount: f32, c: Ink) {
        let mut i = self.raw(Rect::new(at.x - radius, at.y - radius, radius * 2.0, radius * 2.0));
        i.kind = 4;
        i.uv = [amount; 4];
        i.top = c.0;
        i.bottom = c.0;
        self.items.push(i);
    }

    /// Show the map picture.
    pub fn chart(&mut self, r: Rect, uv: [f32; 4], radius: f32) {
        let mut i = self.raw(r);
        i.kind = 3;
        i.uv = uv;
        i.radius = radius * self.scale;
        self.items.push(i);
    }
    pub fn set_chart(&self, gpu: &Gpu, px: &[u8]) {
        gpu.queue.write_texture(self.chart.as_image_copy(), px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(CHART * 4), rows_per_image: None }, self.chart.size());
    }

    // --- Text -------------------------------------------------------------

    fn glyph(&mut self, gpu: &Gpu, f: Face, c: char, px: f32) -> Glyph {
        let key = (f, c, (px * 2.0).round() as u16);
        if let Some(g) = self.glyphs.get(&key) {
            return *g;
        }
        let (m, bits) = self.fonts[f as usize].rasterize(c, key.2 as f32 * 0.5);
        let (w, h) = (m.width as u32, m.height as u32);
        if self.pen.0 + w + 1 > ATLAS {
            self.pen = (1, self.pen.1 + self.pen.2 + 1, 0);
        }
        if self.pen.1 + h + 1 > ATLAS {
            // Full: start over. Glyphs already queued keep their old spots this
            // frame, which is harmless in practice.
            self.glyphs.clear();
            self.pen = (1, 1, 0);
        }
        let (x, y) = (self.pen.0, self.pen.1);
        if w > 0 && h > 0 {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.atlas, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
                &bits,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: None },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        self.pen = (x + w + 1, y, self.pen.2.max(h));
        let k = 1.0 / ATLAS as f32;
        let g = Glyph {
            uv: [x as f32 * k, y as f32 * k, (x + w) as f32 * k, (y + h) as f32 * k],
            w: w as f32,
            h: h as f32,
            left: m.xmin as f32,
            top: m.ymin as f32 + h as f32,
            advance: m.advance_width,
        };
        self.glyphs.insert(key, g);
        g
    }

    pub fn width(&self, f: Face, size: f32, s: &str) -> f32 {
        let px = ((size * self.scale) * 2.0).round() * 0.5;
        let font = &self.fonts[f as usize];
        let mut x = 0.0;
        let mut last = None;
        for c in s.chars() {
            if let Some(l) = last {
                x += font.horizontal_kern(l, c, px).unwrap_or(0.0);
            }
            x += font.metrics(c, px).advance_width;
            last = Some(c);
        }
        x / self.scale
    }

    /// Draw a line with its baseline box starting at `at`. Returns its width.
    pub fn text(&mut self, gpu: &Gpu, f: Face, size: f32, at: Vec2, c: Ink, s: &str) -> f32 {
        let px = ((size * self.scale) * 2.0).round() * 0.5;
        let start = (at.x * self.scale).round();
        let base = (at.y * self.scale + px * 0.80).round();
        let mut x = start;
        let mut last = None;
        for ch in s.chars() {
            if let Some(l) = last {
                x += self.fonts[f as usize].horizontal_kern(l, ch, px).unwrap_or(0.0);
            }
            let g = self.glyph(gpu, f, ch, px);
            if g.w > 0.0 {
                let mut i = self.raw(Rect::new(0.0, 0.0, 0.0, 0.0));
                i.origin = [(x + g.left).round(), base - g.top];
                i.u = [g.w, 0.0];
                i.v = [0.0, g.h];
                i.size = [g.w, g.h];
                i.uv = g.uv;
                i.top = c.0;
                i.bottom = c.0;
                i.kind = 1;
                self.items.push(i);
            }
            x += g.advance;
            last = Some(ch);
        }
        (x - start) / self.scale
    }

    pub fn text_mid(&mut self, gpu: &Gpu, f: Face, size: f32, mid: Vec2, c: Ink, s: &str) {
        let w = self.width(f, size, s);
        self.text(gpu, f, size, vec2(mid.x - w * 0.5, mid.y - size * 0.5), c, s);
    }
    pub fn text_right(&mut self, gpu: &Gpu, f: Face, size: f32, at: Vec2, c: Ink, s: &str) {
        let w = self.width(f, size, s);
        self.text(gpu, f, size, vec2(at.x - w, at.y), c, s);
    }
    /// Text with a soft dark edge for reading over the world.
    pub fn text_over(&mut self, gpu: &Gpu, f: Face, size: f32, at: Vec2, c: Ink, s: &str) {
        let a = (c.0 >> 24) as f32 / 255.0;
        let o = (size * 0.06).max(1.0);
        self.text(gpu, f, size, at + vec2(0.0, o), ink::BLACK.a(0.65 * a), s);
        self.text(gpu, f, size, at + vec2(o, o), ink::BLACK.a(0.35 * a), s);
        self.text(gpu, f, size, at, c, s);
    }

    pub fn tip(&mut self, lines: Vec<(String, Ink)>) {
        self.tip = Some(lines);
    }

    fn draw_tip(&mut self, gpu: &Gpu, lines: &[(String, Ink)]) {
        let w = lines.iter().enumerate().map(|(i, l)| self.width(Face::Body, if i == 0 { 22.0 } else { 18.0 }, &l.0)).fold(0.0, f32::max) + 28.0;
        let h = 20.0 + lines.len() as f32 * 24.0;
        let mut at = self.mouse.at + vec2(20.0, 14.0);
        at.x = at.x.min(self.size.x - w - 6.0).max(6.0);
        at.y = at.y.min(self.size.y - h - 6.0).max(6.0);
        let r = Rect::new(at.x, at.y, w, h);
        self.shadow(r, 8.0, 12.0, ink::BLACK.a(0.5));
        self.boxed(r, ink::RAISED.a(0.98), ink::SLATE.a(0.98), 7.0, 1.0, ink::BRASS.a(0.6));
        for (i, (s, c)) in lines.iter().enumerate() {
            let size = if i == 0 { 22.0 } else { 18.0 };
            self.text(gpu, Face::Body, size, vec2(at.x + 14.0, at.y + 9.0 + i as f32 * 24.0), *c, s);
        }
    }

    // --- Pictures ---------------------------------------------------------

    /// One texture layer on a parallelogram.
    fn patch(&mut self, o: Vec2, u: Vec2, v: Vec2, uv: [f32; 4], layer: u32, tint: Ink) {
        let s = self.scale;
        let mut i = self.raw(Rect::new(0.0, 0.0, 0.0, 0.0));
        i.origin = (o * s).to_array();
        i.u = (u * s).to_array();
        i.v = (v * s).to_array();
        i.size = [(u * s).length(), (v * s).length()];
        i.uv = uv;
        i.top = tint.0;
        i.bottom = tint.0;
        i.kind = 2;
        i.layer = layer;
        self.items.push(i);
    }

    pub fn layer(&mut self, r: Rect, layer: u32, tint: Ink) {
        self.patch(vec2(r.x, r.y), vec2(r.w, 0.0), vec2(0.0, r.h), [0.0, 0.0, 1.0, 1.0], layer, tint);
    }

    /// An item as it looks in a slot: blocks as little models, the rest flat.
    pub fn icon(&mut self, item: u16, r: Rect, alpha: f32) {
        let white = ink::WHITE.a(alpha);
        if item >= FIRST_ITEM {
            self.layer(r, paint::item_layer(item), white);
            return;
        }
        let reg = reg();
        let d = reg.def(item);
        if matches!(d.shape, Shape::Cross | Shape::Pad) {
            // Grown crops look better than seedlings.
            self.layer(r.inset(r.w * 0.04), reg.tex[item as usize][0] as u32, white);
            return;
        }
        if matches!(d.shape, Shape::Model(block::Model::Ladder | block::Model::Door)) {
            self.layer(r.inset(r.w * 0.08), reg.tex[item as usize][0] as u32, white);
            return;
        }
        let shade = |k: f32| ink::BLACK.mix(ink::WHITE, k).a(alpha);
        let joins = if matches!(d.shape, Shape::Fence) { 0b11 } else { 0 };
        let boxes = block::cuboids(item, joins);
        // Dimetric projection: x runs down-right, z runs down-left.
        let k = r.w / 16.0;
        let mid = r.mid() + vec2(0.0, -0.1 * k);
        let p = |x: f32, y: f32, z: f32| mid + vec2((x - z) * 0.86, (x + z - 8.0) * 0.46 - (y - 4.0) * 0.98) * k;
        let mut list: Vec<_> = boxes.as_slice().to_vec();
        list.sort_by_key(|c| c.min[1] as i32 * 4 + c.max[0] as i32 + c.max[2] as i32);
        for c in list {
            let a = c.min.map(|v| v as f32);
            let b = c.max.map(|v| v as f32);
            let e = 1.0 / 8.0;
            // Top, then the two faces turned toward us.
            let o = p(a[0], b[1], a[2]);
            self.patch(o, p(b[0], b[1], a[2]) - o, p(a[0], b[1], b[2]) - o, [a[0] * e, a[2] * e, b[0] * e, b[2] * e], c.tex[2] as u32, shade(1.0));
            let v = [1.0 - b[1] * e, 1.0 - a[1] * e];
            let o = p(a[0], b[1], b[2]);
            self.patch(o, p(b[0], b[1], b[2]) - o, p(a[0], a[1], b[2]) - o, [a[0] * e, v[0], b[0] * e, v[1]], c.tex[4] as u32, shade(0.80));
            let o = p(b[0], b[1], b[2]);
            self.patch(o, p(b[0], b[1], a[2]) - o, p(b[0], a[1], b[2]) - o, [a[2] * e, v[0], b[2] * e, v[1]], c.tex[0] as u32, shade(0.60));
        }
        let _ = id_of(item);
    }

    /// Contents of a slot: icon, count and wear.
    pub fn stack(&mut self, gpu: &Gpu, s: &Stack, r: Rect) {
        if s.is_empty() {
            return;
        }
        self.icon(s.id, r.inset(r.w * 0.10), 1.0);
        if s.n > 1 {
            let t = s.n.to_string();
            let w = self.width(Face::Body, r.w * 0.34, &t);
            self.text_over(gpu, Face::Body, r.w * 0.34, vec2(r.x + r.w - w - 5.0, r.y + r.h - r.w * 0.36 - 1.0), ink::PAPER, &t);
        }
        let max = s.def().wear;
        if max > 0 && s.wear > 0 {
            let left = 1.0 - s.wear as f32 / max as f32;
            let b = Rect::new(r.x + r.w * 0.14, r.y + r.h - 9.0, r.w * 0.72, 4.0);
            self.boxed(b, ink::BLACK.a(0.7), ink::BLACK.a(0.7), 2.0, 0.0, Ink(0));
            let c = ink::EMBER.mix(ink::TIDE, left);
            self.boxed(Rect { w: b.w * left, ..b }, c, c, 2.0, 0.0, Ink(0));
        }
    }

    // --- Controls ---------------------------------------------------------

    pub fn hover(&self, r: Rect) -> bool {
        r.has(self.mouse.at)
    }

    /// A push button. Returns `true` when clicked.
    pub fn button(&mut self, gpu: &Gpu, r: Rect, label: &str, enabled: bool) -> bool {
        let hot = enabled && self.hover(r) && !self.captured;
        let (t, b) = if hot { (ink::RAISED.mix(ink::BRASS, 0.28), ink::RAISED) } else { (ink::RAISED.a(0.85), ink::SLATE.a(0.92)) };
        self.boxed(r, t, b, 8.0, 1.2, ink::BRASS.a(if hot { 0.95 } else { 0.42 }));
        let c = if !enabled { ink::FAINT } else if hot { ink::WHITE } else { ink::PAPER };
        self.text_mid(gpu, Face::Body, (r.h * 0.46).min(26.0), r.mid(), c, label);
        let hit = hot && self.mouse.pressed;
        if hit {
            self.captured = true;
        }
        hit
    }

    /// A labelled slider. Returns the new value while dragging.
    pub fn slider(&mut self, gpu: &Gpu, r: Rect, label: &str, shown: &str, v: f32) -> Option<f32> {
        let key = (r.x.to_bits() as u64) << 32 | r.y.to_bits() as u64;
        let hot = self.hover(r) && !self.captured;
        if hot && self.mouse.pressed {
            self.active = Some(key);
            self.captured = true;
        }
        let drag = self.active == Some(key);
        self.boxed(r, ink::SLATE.a(0.9), ink::NIGHT.a(0.9), 8.0, 1.0, ink::BRASS.a(if hot || drag { 0.8 } else { 0.3 }));
        let v = v.clamp(0.0, 1.0);
        let f = Rect::new(r.x + 3.0, r.y + 3.0, (r.w - 6.0) * v, r.h - 6.0);
        self.boxed(f, ink::TIDE.a(0.30), ink::TIDE.a(0.18), 6.0, 0.0, Ink(0));
        let kx = r.x + 3.0 + (r.w - 6.0) * v;
        self.boxed(Rect::new(kx - 2.0, r.y + 5.0, 4.0, r.h - 10.0), ink::TIDE, ink::TIDE, 2.0, 0.0, Ink(0));
        let ty = r.y + r.h * 0.5 - 10.0;
        self.text(gpu, Face::Body, 20.0, vec2(r.x + 16.0, ty), ink::PAPER, label);
        self.text_right(gpu, Face::Body, 20.0, vec2(r.x + r.w - 16.0, ty), ink::MUTED, shown);
        drag.then(|| ((self.mouse.at.x - r.x - 3.0) / (r.w - 6.0)).clamp(0.0, 1.0))
    }

    /// An on/off switch. Returns `true` when flipped.
    pub fn toggle(&mut self, gpu: &Gpu, r: Rect, label: &str, on: bool) -> bool {
        let hot = self.hover(r) && !self.captured;
        self.boxed(r, ink::SLATE.a(0.9), ink::NIGHT.a(0.9), 8.0, 1.0, ink::BRASS.a(if hot { 0.8 } else { 0.3 }));
        self.text(gpu, Face::Body, 20.0, vec2(r.x + 16.0, r.y + r.h * 0.5 - 10.0), ink::PAPER, label);
        let t = Rect::new(r.x + r.w - 58.0, r.y + r.h * 0.5 - 11.0, 42.0, 22.0);
        let c = if on { ink::TIDE } else { ink::FAINT };
        self.boxed(t, c.a(0.35), c.a(0.25), 11.0, 1.0, c.a(0.8));
        let kx = if on { t.x + 22.0 } else { t.x + 3.0 };
        self.boxed(Rect::new(kx, t.y + 3.0, 16.0, 16.0), c, c, 8.0, 0.0, Ink(0));
        let hit = hot && self.mouse.pressed;
        if hit {
            self.captured = true;
        }
        hit
    }

    /// An inventory slot. Returns whether the pointer is over it.
    pub fn slot(&mut self, gpu: &Gpu, r: Rect, s: &Stack, lit: bool) -> bool {
        let hot = self.hover(r) && !self.captured;
        let edge = if lit { ink::BRASS } else { ink::FAINT.a(if hot { 0.9 } else { 0.45 }) };
        self.boxed(r, ink::BLACK.a(0.42), ink::BLACK.a(0.28), 7.0, if lit { 2.0 } else { 1.0 }, edge);
        if hot {
            self.boxed(r.inset(2.0), ink::WHITE.a(0.09), ink::WHITE.a(0.05), 6.0, 0.0, Ink(0));
        }
        self.stack(gpu, s, r);
        hot
    }
}
