//! Immediate-mode drawing for the interface: boxes, text, icons and pointers.
//! Everything goes out in one instanced draw.

use super::gpu::{Gpu, view};
use crate::paint;
use fellspar_core::block::{self, Shape, reg};
use fellspar_core::item::{FIRST_ITEM, Stack};
use fontdue::Font;
use glam::{Vec2, vec2};
use rustc_hash::FxHashMap;

mod batch;
mod controls;
mod stamps;
pub(crate) mod portraits;
pub(crate) use stamps::StampKey;
mod typeface;
use batch::{Batch, PixelClip, Quad};
pub(crate) use typeface::Strike;

const ATLAS: u32 = 2048;
const MAX_ITEMS: usize = 24_000;
/// Side of the picture used by the map screen.
pub const CHART: u32 = 512;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Face {
    /// Titles.
    Display,
    Body,
    Bold,
}

impl Face {
    fn fallback(self) -> usize {
        match self {
            Self::Display => 0,
            Self::Body | Self::Bold => 1,
        }
    }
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
        Ink(self.0 & 0x00FF_FFFF | (((self.0 >> 24) as f32 * a.clamp(0.0, 1.0)) as u32 * 0x0100_0000))
    }
    pub fn mix(self, o: Ink, t: f32) -> Ink {
        let f = |s: u32| {
            let (a, b) = ((self.0 >> s & 255) as f32, (o.0 >> s & 255) as f32);
            ((a + (b - a) * t.clamp(0.0, 1.0)) as u32 & 255) << s
        };
        Ink(f(0) | f(8) | f(16) | f(24))
    }
}

/// Pale limestone for paper and inventory screens, neutral stone keys
/// and a dark underside for the HUD. The artwork carries the biome colors.
pub mod ink {
    use super::Ink;
    pub const BASE: Ink = Ink::rgb(0xCFCBC1);
    pub const WELL: Ink = Ink::rgb(0x88847D);
    pub const TYPE: Ink = Ink::rgb(0x2F2923);
    pub const NOTE: Ink = Ink::rgb(0x514A42);
    pub const RUST: Ink = Ink::rgb(0x743709);
    pub const WHITE: Ink = Ink::rgb(0xFFFFFF);
    pub const PAPER: Ink = Ink::rgb(0xFCFAF4);
    pub const MUTED: Ink = Ink::rgb(0xE2DDD2);
    pub const FAINT: Ink = Ink::rgb(0xB9B3A7);
    pub const NIGHT: Ink = Ink::rgb(0x191714);
    pub const SLATE: Ink = Ink::rgb(0x423F39);
    pub const RAISED: Ink = Ink::rgb(0x756F67);
    pub const BRASS: Ink = Ink::rgb(0xF5C980);
    pub const TIDE: Ink = Ink::rgb(0xFFECB4);
    pub const EMBER: Ink = Ink::rgb(0xFF8761);
    pub const AMBER: Ink = Ink::rgb(0xFFCA63);
    pub const BLACK: Ink = Ink::rgb(0x000000);
    pub const LINE: Ink = Ink::rgb(0x100F0C);
}

#[derive(Clone, Copy)]
struct Glyph {
    atlas: Vec2,
    w: f32,
    h: f32,
    left: f32,
    top: f32,
    advance: f32,
}

/// HUD captions are stamped several times with different colours and
/// offsets. Cache just the last layout, independent of position and clip.
#[derive(Default)]
struct Line {
    key: Option<(Face, u16)>,
    text: String,
    glyphs: Vec<Glyph>,
    width: f32,
}

impl Line {
    fn matches(&self, face: Face, px: f32, text: &str) -> bool {
        self.key == Some((face, (px * 2.0) as u16)) && self.text == text
    }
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
    pub alt_down: bool,
    pub wheel: f32,
    pub shift: bool,
}

fn viewport(px: Vec2, zoom: f32) -> (f32, Vec2) {
    let minimum = vec2(1280.0, 850.0);
    let normal = (px.y / 1080.0).min(px.x / 1500.0).max(0.62);
    // Keep a 16-unit label at least one source pixel per letter cell
    // where possible. Fitting every control always takes precedence.
    let scale = (normal * zoom.clamp(0.7, 1.5)).max(0.58).min((px / minimum).min_element());
    (scale, (px / scale).max(minimum))
}

pub struct Ui {
    stamps: stamps::Stamps,
    portraits: portraits::Portraits,
    #[cfg(test)]
    pub(crate) reference_stamps: bool,
    items: Batch,
    previous: Batch,
    uploaded_size: Vec2,
    art_size: Vec2,
    pixel_clip: PixelClip,
    line: Line,
    instances: wgpu::Buffer,
    /// Pixels per interface unit.
    pub scale: f32,
    /// Screen size in interface units.
    pub size: Vec2,
    pub mouse: Pointer,
    pub time: f32,
    zoom: f32,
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
        let stamps = stamps::Stamps::new(gpu);
        let portraits = portraits::Portraits::new(gpu);
        let instances = gpu.buffer("ui instances", (MAX_ITEMS * size_of::<Quad>()) as u64, U::VERTEX | U::COPY_DST);
        let buffer = gpu.buffer("ui items", (MAX_ITEMS * size_of::<Item>()) as u64, U::STORAGE | U::COPY_DST);
        let globals = gpu.buffer("ui globals", 16, U::UNIFORM | U::COPY_DST);
        let module = gpu.shader("ui", &[include_str!("../shaders/ui.wgsl")]);
        let pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_ui"), compilation_options: Default::default(), buffers: &[Some(Quad::layout())] },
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
            mag_filter: wgpu::FilterMode::Nearest,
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
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&view(&stamps.texture)) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&view(&portraits.texture)) },
            ],
        });
        Ui {
            stamps,
            portraits,
            #[cfg(test)]
            reference_stamps: false,
            items: Batch::default(),
            previous: Batch::default(),
            uploaded_size: Vec2::ZERO,
            art_size: vec2(art.texture().width() as f32, art.texture().height() as f32),
            pixel_clip: [0.0, 0.0, 1e6, 1e6].into(),
            line: Line::default(),
            instances,
            scale: 1.0,
            size: vec2(1920.0, 1080.0),
            mouse: Pointer::default(),
            time: 0.0,
            zoom: 1.0,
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

    #[cfg(test)]
    pub(crate) fn queued_quads(&self) -> usize { self.items.quads.len() }

    /// Start a frame. `px` is the target size, `zoom` a user preference.
    pub fn begin(&mut self, px: Vec2, zoom: f32, time: f32) {
        self.items.clear();
        // Reclaim old zoom levels between frames, before queuing any UVs.
        if self.pen.1 + self.pen.2 > ATLAS * 3 / 4 {
            self.glyphs.clear();
            self.line.key = None;
            self.pen = (1, 1, 0);
        }
        // Keep the zoom slider stationary while it is being dragged.
        if !self.mouse.down || self.active.is_none() {
            self.zoom = zoom;
        }
        let px = px.max(Vec2::ONE);
        (self.scale, self.size) = viewport(px, self.zoom);
        self.set_clip([0.0, 0.0, px.x, px.y]);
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
        let n = self.items.quads.len();
        if n == 0 {
            return;
        }
        let px = self.size * self.scale;
        if self.uploaded_size != px {
            gpu.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&[px.x, px.y, self.art_size.x, self.art_size.y]));
            self.uploaded_size = px;
        }
        batch::upload(gpu, &self.instances, &self.previous.quads, &self.items.quads);
        batch::upload(gpu, &self.buffer, &self.previous.details, &self.items.details);
        std::mem::swap(&mut self.items, &mut self.previous);
        self.items.clear();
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
        p.set_vertex_buffer(0, self.instances.slice(..));
        p.draw(0..4, 0..n as u32);
    }

    fn set_clip(&mut self, clip: [f32; 4]) {
        self.clip = clip;
        self.pixel_clip = clip.into();
    }

    /// Restrict drawing to a box until the returned value is restored.
    pub fn push_clip(&mut self, r: Rect) -> [f32; 4] {
        let old = self.clip;
        let s = self.scale;
        self.set_clip([old[0].max(r.x * s), old[1].max(r.y * s), old[2].min((r.x + r.w) * s), old[3].min((r.y + r.h) * s)]);
        old
    }
    pub fn pop_clip(&mut self, old: [f32; 4]) {
        self.set_clip(old);
    }

    fn raw(&self, r: Rect) -> Item {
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

    /// Round shared edges so adjacent tiles meet even at fractional zoom.
    fn snapped(&self, r: Rect) -> Item {
        let mut i = self.raw(r);
        let x = i.origin[0].round();
        let y = i.origin[1].round();
        i.u[0] = ((i.origin[0] + i.size[0]).round() - x).max(1.0);
        i.v[1] = ((i.origin[1] + i.size[1]).round() - y).max(1.0);
        i.size = [i.u[0], i.v[1]];
        i.origin = [x, y];
        i
    }

    pub fn rect(&mut self, r: Rect, c: Ink) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let (origin, size) = stamps::snap_pixels(r, self.scale);
        self.items.pixels(origin, size, c, self.pixel_clip, None);
    }

    /// Rounded box with a vertical gradient and an optional border.
    pub fn boxed(&mut self, r: Rect, top: Ink, bottom: Ink, radius: f32, stroke: f32, border: Ink) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let s = self.scale;
        let mut i = if radius == 0.0 { self.snapped(r) } else { self.raw(r) };
        i.top = top.0;
        i.bottom = bottom.0;
        i.radius = (radius * s).min(i.size[0].min(i.size[1]) * 0.5);
        i.stroke = if stroke > 0.0 { (stroke * s).round().max(1.0) } else { 0.0 };
        i.border = border.0;
        self.items.push(i);
    }

    #[allow(dead_code)]
    pub fn shadow(&mut self, r: Rect, radius: f32, soft: f32, c: Ink) {
        let s = self.scale;
        let mut i = self.raw(r);
        i.top = c.0;
        i.bottom = c.0;
        i.radius = radius * s;
        i.soft = soft * s;
        self.items.push(i);
    }

    /// A cut stone slab or an inset well, lit from above and left.
    pub fn bevel(&mut self, r: Rect, color: Ink, inset: bool) {
        self.slab(r, color, inset, ink::LINE);
    }

    fn slab(&mut self, r: Rect, color: Ink, inset: bool, edge: Ink) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let mut i = self.snapped(r);
        let thin = r.w.min(r.h) < 28.0;
        i.kind = 5;
        i.top = color.0;
        i.bottom = color.mix(ink::WHITE, if inset { 0.24 } else { 0.32 }).0;
        i.border = edge.0;
        i.stroke = (self.scale * if thin { 1.0 } else { 2.0 }).round().max(1.0);
        i.layer = u32::from(inset);
        self.items.push(i);
    }

    /// Two clipped corners at each end of the rim keep the panel on the
    /// pixel grid. There are no rounded paths or subpixel shadows.
    pub fn panel(&mut self, r: Rect) {
        let px = (3.0 * self.scale).round().max(1.0) / self.scale;
        let cut = |ui: &mut Ui, a: Rect, c: Ink| {
            ui.rect(Rect { x: a.x + px, w: a.w - 2.0 * px, ..a }, c);
            ui.rect(Rect { y: a.y + px, h: a.h - 2.0 * px, ..a }, c);
        };
        self.rect(Rect { x: r.x + px, y: r.y + px * 2.0, w: r.w - px * 2.0, ..r }, ink::BLACK.a(0.46));
        cut(self, r, ink::LINE);
        let a = r.inset(px);
        cut(self, a, ink::RAISED);
        self.rect(Rect { x: a.x + px, w: a.w - 2.0 * px, h: 2.0 * px, ..a }, ink::PAPER);
        self.rect(Rect { y: a.y + px, h: a.h - 2.0 * px, w: 2.0 * px, ..a }, ink::PAPER);
        cut(self, a.inset(2.0 * px), ink::BASE);
    }

    #[allow(dead_code)]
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

    fn text_px(&self, size: f32) -> f32 {
        // Half-pixel cache keys, bounded so even the widest fallback fits.
        (size * self.scale * 2.0).round().clamp(1.0, 768.0) * 0.5
    }

    fn fallback_font(&self, f: Face, c: char) -> Option<&Font> {
        if (' '..='~').contains(&c) {
            return None;
        }
        let primary = f.fallback();
        [primary, 1 - primary].into_iter().map(|i| &self.fonts[i]).find(|font| font.has_glyph(c))
    }

    fn glyph(&mut self, gpu: &Gpu, f: Face, c: char, px: f32, strike: Strike) -> Glyph {
        let key = (f, c, (px * 2.0) as u16);
        if let Some(g) = self.glyphs.get(&key) {
            return *g;
        }
        let (m, bits) = match self.fallback_font(f, c) {
            Some(font) => font.rasterize(c, px),
            None => strike.rasterize(c),
        };
        let (w, h) = (m.width as u32, m.height as u32);
        if self.pen.0 + w + 1 > ATLAS {
            self.pen = (1, self.pen.1 + self.pen.2 + 1, 0);
        }
        if self.pen.1 + h + 1 > ATLAS {
            // Full: start over. Glyphs already queued keep their old spots this
            // frame, which is harmless in practice.
            self.glyphs.clear();
            self.line.key = None;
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
        let g = Glyph {
            atlas: vec2(x as f32, y as f32),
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
        let px = self.text_px(size);
        if self.line.matches(f, px, s) {
            return self.line.width / self.scale;
        }
        let strike = Strike::new(f, px);
        s.chars().map(|c| match self.fallback_font(f, c) {
            Some(font) => font.metrics(c, px).advance_width,
            None => strike.advance(c),
        }).sum::<f32>() / self.scale
    }

    /// Draw a line with its baseline box starting at `at`. Returns its width.
    pub fn text(&mut self, gpu: &Gpu, f: Face, size: f32, at: Vec2, c: Ink, s: &str) -> f32 {
        let px = self.text_px(size);
        if !self.line.matches(f, px, s) {
            let strike = Strike::new(f, px);
            self.line.key = Some((f, (px * 2.0) as u16));
            self.line.text.clear();
            self.line.text.push_str(s);
            self.line.glyphs.clear();
            let mut x = 0.0;
            for ch in s.chars() {
                let mut g = self.glyph(gpu, f, ch, px, strike);
                if g.w > 0.0 {
                    g.left = (x + g.left).round();
                    self.line.glyphs.push(g);
                }
                x += g.advance;
            }
            self.line.width = x;
        }
        let start = (at.x * self.scale).round();
        let base = (at.y * self.scale + px * 0.84).round();
        for g in &self.line.glyphs {
            self.items.pixels(vec2(start + g.left, base - g.top), vec2(g.w, g.h), c, self.pixel_clip, Some(g.atlas));
        }
        self.line.width / self.scale
    }

    pub fn text_mid(&mut self, gpu: &Gpu, f: Face, size: f32, mid: Vec2, c: Ink, s: &str) {
        let w = self.width(f, size, s);
        self.text(gpu, f, size, vec2(mid.x - w * 0.5, mid.y - size * 0.5), c, s);
    }
    pub fn text_right(&mut self, gpu: &Gpu, f: Face, size: f32, at: Vec2, c: Ink, s: &str) {
        let w = self.width(f, size, s);
        self.text(gpu, f, size, vec2(at.x - w, at.y), c, s);
    }
    /// Text with a solid, pixel-aligned shadow for reading over the world.
    pub fn text_over(&mut self, gpu: &Gpu, f: Face, size: f32, at: Vec2, c: Ink, s: &str) {
        let a = (c.0 >> 24) as f32 / 255.0;
        let o = (size * self.scale * 0.08).round().max(1.0) / self.scale;
        self.text(gpu, f, size, at + vec2(o, o), ink::LINE.a(0.90 * a), s);
        self.text(gpu, f, size, at, c, s);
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
        let mut i = self.snapped(r);
        i.top = tint.0;
        i.bottom = tint.0;
        i.kind = 2;
        i.layer = layer;
        self.items.push(i);
    }

    /// One face of a block, square on. An emblem too fine to read on the
    /// three small faces of its icon stays legible in a list.
    pub fn emblem(&mut self, block: u16, r: Rect) {
        let drop = (0.05 * r.h * self.scale).round().max(1.0) / self.scale;
        self.rect(Rect { y: r.y + drop, ..r }, ink::BLACK.a(0.5));
        self.layer(r, reg().tex[block as usize][0] as u32, ink::WHITE);
    }

    /// An item as it looks in a slot: blocks as little models, the rest flat.
    pub fn icon(&mut self, item: u16, r: Rect, alpha: f32) {
        if alpha <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let white = ink::WHITE.a(alpha);
        if item >= FIRST_ITEM {
            let dy = (0.05 * r.h * self.scale).round().max(1.0) / self.scale;
            self.layer(Rect { y: r.y + dy, ..r }, paint::item_layer(item), ink::BLACK.a(0.5 * alpha));
            self.layer(r, paint::item_layer(item), white);
            return;
        }
        let reg = reg();
        let d = reg.def(item);
        if matches!(d.shape, Shape::Cross | Shape::Pad | Shape::Fluid) {
            self.layer(r.inset(r.w * 0.04), reg.tex[item as usize][0] as u32, white);
            return;
        }
        if matches!(d.shape, Shape::Model(block::Model::Ladder | block::Model::Door)) {
            self.layer(r.inset(r.w * 0.08), reg.tex[item as usize][0] as u32, white);
            return;
        }
        let shade = |k: f32| ink::BLACK.mix(ink::WHITE, k).a(alpha);
        let joins = match d.shape {
            Shape::Fence => 0b11,
            Shape::Model(block::Model::Filament) => 0b11_0011,
            _ => 0,
        };
        let boxes = block::cuboids(item, joins);
        let mut list = std::borrow::Cow::Borrowed(boxes.as_slice());
        if list.is_empty() {
            return;
        }
        if list.len() > 1 {
            list.to_mut().sort_by_key(|c| c.min[1] as i32 * 4 + c.max[0] as i32 + c.max[2] as i32);
        }
        // Two pixels across for every pixel down. Fit the projected bounds
        // so small models (lanterns, switches) don't sink to the slot floor.
        let project = |x: f32, y: f32, z: f32| vec2(x - z, (x + z) * 0.5 - y);
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for c in list.iter() {
            let [x, y, z] = c.min.map(f32::from);
            let [u, v, w] = c.max.map(f32::from);
            lo = lo.min(vec2(x - w, project(x, v, z).y));
            hi = hi.max(vec2(u - z, project(u, y, w).y));
        }
        let k = (vec2(r.w, r.h) / (hi - lo).max(Vec2::splat(7.0))).min_element() * 0.94;
        let p = |x, y, z| r.mid() + (project(x, y, z) - (lo + hi) * 0.5) * k;
        for c in list.iter() {
            let a = c.min.map(|v| v as f32);
            let b = c.max.map(|v| v as f32);
            let e = 1.0 / 8.0;
            // Top, then the two faces turned toward us.
            let o = p(a[0], b[1], a[2]);
            self.patch(o, p(b[0], b[1], a[2]) - o, p(a[0], b[1], b[2]) - o, [a[0] * e, a[2] * e, b[0] * e, b[2] * e], c.tex[2] as u32, shade(1.0));
            let v = [1.0 - b[1] * e, 1.0 - a[1] * e];
            let o = p(a[0], b[1], b[2]);
            self.patch(o, p(b[0], b[1], b[2]) - o, p(a[0], a[1], b[2]) - o, [a[0] * e, v[0], b[0] * e, v[1]], c.tex[4] as u32, shade(0.88));
            let o = p(b[0], b[1], b[2]);
            self.patch(o, p(b[0], b[1], a[2]) - o, p(b[0], a[1], b[2]) - o, [b[2] * e, v[0], a[2] * e, v[1]], c.tex[0] as u32, shade(0.67));
        }
    }

    /// Contents of a slot: icon, count and wear.
    pub fn stack(&mut self, gpu: &Gpu, s: &Stack, r: Rect) {
        if s.is_empty() {
            return;
        }
        let side = r.w.min(r.h);
        self.icon(s.id, r.inset(side * 0.095), 1.0);
        let max = s.def().wear;
        let worn = max > 0 && s.wear > 0;
        if s.n > 1 {
            let t = s.n.to_string();
            let size = (side * 0.36).min(side * 1.36 / t.len() as f32);
            let w = self.width(Face::Bold, size, &t);
            let at = vec2(r.x + r.w - w - 4.0, r.y + r.h - size - if worn { 10.0 } else { 3.0 });
            let px = (size * self.scale * 0.07).round().max(1.0) / self.scale;
            // A thin dark outline stays readable on the brightest icons.
            for dir in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                self.text(gpu, Face::Bold, size, at + dir * px, ink::LINE, &t);
            }
            self.text(gpu, Face::Bold, size, at, ink::WHITE, &t);
        }
        if worn {
            let left = max.saturating_sub(s.wear) as f32 / max as f32;
            let track = Rect::new(r.x + side * 0.13, r.y + r.h - side * 0.18, r.w - side * 0.26, side * 0.09);
            let color = if left < 0.2 { ink::EMBER } else if left < 0.5 { ink::AMBER } else { Ink::rgb(0x87E5AE) };
            self.rect(track.inset(-1.0), ink::LINE);
            self.rect(track, ink::RAISED);
            self.rect(Rect { w: track.w * left, ..track }, color);
        }
    }
}

#[cfg(test)]
mod tests;
