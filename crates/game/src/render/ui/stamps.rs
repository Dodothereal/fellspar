//! Retained, native-pixel stamps for the survival HUD. The source rectangles
//! still set every pixel boundary, including the 1px minimum at small zoom.
//! Never bake a translucent overlap: blending it against an unknown background
//! requires the original two operations. Framebuffer blending stays on the GPU.

use super::{Gpu, Ink, MAX_ITEMS, Rect, Ui, Vec2, vec2};

const TILE: u32 = 64;
const ACROSS: u32 = 8;
pub(crate) const SLOTS: usize = 40;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct StampKey {
    pub at: Vec2,
    pub unit: f32,
    pub variant: u16,
    pub palette: [Ink; 6],
}

#[derive(Clone, Copy)]
struct Cached {
    key: StampKey,
    scale: f32,
    drawable: bool,
}

pub(super) struct Stamps {
    pub texture: wgpu::Texture,
    slots: [Option<Cached>; SLOTS],
    scratch: Vec<u32>,
}

impl Stamps {
    pub(super) fn new(gpu: &Gpu) -> Self {
        let texture = gpu.target("HUD pixel stamps", TILE * ACROSS, TILE * (SLOTS as u32).div_ceil(ACROSS),
            wgpu::TextureFormat::R32Uint, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        Self { texture, slots: [None; SLOTS], scratch: Vec::new() }
    }
}

impl Ui {
    /// Each slot is reserved for one pip and drawn at most once per frame.
    /// The caller's variant identifies the pattern and fill; clip is applied
    /// on replay, not baked, so fractional scissor edges remain independent.
    pub(crate) fn pixel_stamp(&mut self, gpu: &Gpu, slot: usize, key: StampKey,
        paint: impl Fn(&mut dyn FnMut(Rect, Ink))) {
        let origin = (key.at * self.scale).round();
        let size = (vec2(14.0, 13.0) * (key.unit * self.scale)).ceil() + 2.0;
        // Very large UI scales exceed the bounded atlas; keep native resolution.
        // Leave headroom for the reference run count if the UI is nearly full.
        let allowed = size.max_element() <= TILE as f32 && self.items.quads.len() + 14 * 13 < MAX_ITEMS;
        #[cfg(test)]
        let allowed = allowed && !self.reference_stamps;
        if allowed {
            let tx = slot as u32 % ACROSS * TILE;
            let ty = slot as u32 / ACROSS * TILE;
            let store = &mut self.stamps;
            let cached = &mut store.slots[slot];
            if !cached.is_some_and(|c| c.key == key && c.scale == self.scale) {
                let w = size.x as usize;
                let h = size.y as usize;
                let px = &mut store.scratch;
                px.clear();
                px.resize(w * h, 0);
                let mut drawable = true;
                paint(&mut |r, color| {
                    if !drawable || color.0 >> 24 == 0 { return; }
                    let (lo, extent) = snap_pixels(r, self.scale);
                    let a = (lo - origin).as_ivec2();
                    let b = a + extent.as_ivec2();
                    if a.x < 0 || a.y < 0 || b.x > w as i32 || b.y > h as i32 { drawable = false; return; }
                    for row in a.y..b.y {
                        let j = row as usize * w;
                        let run = &mut px[j + a.x as usize..j + b.x as usize];
                        if color.0 >> 24 != 255 && run.iter().any(|&old| old != 0) { drawable = false; return; }
                        run.fill(color.0);
                    }
                });
                if drawable {
                    gpu.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &store.texture, mip_level: 0,
                            origin: wgpu::Origin3d { x: tx, y: ty, z: 0 }, aspect: wgpu::TextureAspect::All },
                        bytemuck::cast_slice(px),
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32 * 4), rows_per_image: None },
                        wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 });
                }
                *cached = Some(Cached { key, scale: self.scale, drawable });
            }
            if cached.is_some_and(|c| c.drawable) {
                self.items.stamp(origin, size, self.pixel_clip, vec2(tx as f32, ty as f32));
                return;
            }
        }
        paint(&mut |r, c| self.rect(r, c));
    }
}

#[inline]
pub(super) fn snap_pixels(r: Rect, scale: f32) -> (Vec2, Vec2) {
    let p = vec2(r.x, r.y) * scale;
    let origin = p.round();
    let size = ((p + vec2(r.w, r.h) * scale).round() - origin).max(Vec2::ONE);
    (origin, size)
}
