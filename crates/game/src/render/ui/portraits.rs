//! A single filtered quad per model at any interface scale. Coverage is
//! premultiplied before downsampling so paint never bleeds outside a part.

use super::{Gpu, Rect, Ui};
use glam::Vec4;

pub(crate) const WIDTH: usize = 512;
pub(crate) const HEIGHT: usize = 320;
const LEVELS: u32 = 5;
const SLOTS: usize = 4;

pub(super) struct Portraits {
    pub texture: wgpu::Texture,
    uploaded: [bool; SLOTS],
}

impl Portraits {
    pub(super) fn new(gpu: &Gpu) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("inventory portraits"),
            size: wgpu::Extent3d {
                width: WIDTH as u32,
                height: HEIGHT as u32,
                depth_or_array_layers: SLOTS as u32,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            texture,
            uploaded: [false; SLOTS],
        }
    }

    fn upload(&mut self, gpu: &Gpu, slot: usize, mut pixels: Vec<Vec4>) {
        assert_eq!(pixels.len(), WIDTH * HEIGHT);
        let mut bytes = Vec::with_capacity(WIDTH * HEIGHT * 4);
        for mip in 0..LEVELS {
            let (w, h) = (WIDTH >> mip, HEIGHT >> mip);
            bytes.clear();
            for c in &pixels {
                bytes.extend(c.truncate().to_array().map(srgb));
                bytes.push((c.w * 255.0 + 0.5) as u8);
            }
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: slot as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w as u32 * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: w as u32,
                    height: h as u32,
                    depth_or_array_layers: 1,
                },
            );
            if mip + 1 < LEVELS {
                halve(&mut pixels, w);
            }
        }
        self.uploaded[slot] = true;
    }
}

fn srgb(v: f32) -> u8 {
    let v = if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0 + 0.5) as u8
}

/// Filter all four channels together in linear light. In-place traversal
/// writes each destination only after its old value is no longer needed.
pub(crate) fn halve(pixels: &mut Vec<Vec4>, width: usize) {
    let height = pixels.len() / width;
    for y in 0..height / 2 {
        for x in 0..width / 2 {
            let i = (y * width + x) * 2;
            pixels[y * (width / 2) + x] =
                (pixels[i] + pixels[i + 1] + pixels[i + width] + pixels[i + width + 1]) * 0.25;
        }
    }
    pixels.truncate(width * height / 4);
}

impl Ui {
    pub(crate) fn portrait(&mut self, gpu: &Gpu, slot: usize, rect: Rect, render: impl FnOnce() -> Vec<Vec4>) {
        if !self.portraits.uploaded[slot] {
            self.portraits.upload(gpu, slot, render());
        }
        let scale = (rect.w / WIDTH as f32).min(rect.h / HEIGHT as f32);
        let (w, h) = (WIDTH as f32 * scale, HEIGHT as f32 * scale);
        let mid = rect.mid();
        let mut it = self.snapped(Rect::new(mid.x - w * 0.5, mid.y - h * 0.5, w, h));
        it.kind = 9;
        it.layer = slot as u32;
        // A little negative bias keeps the thin rim of each decal legible.
        it.stroke = ((WIDTH as f32 / it.size[0]).log2() - 0.38).max(0.0);
        self.items.push(it);
    }
}

#[test]
fn filtering_preserves_opaque_rows_and_proportional_edge_coverage() {
    let mut px = vec![Vec4::ZERO; 8 * 8];
    for y in 0..8 {
        for x in 1..7 {
            px[y * 8 + x] = Vec4::new(1.0, 0.0, 0.0, 1.0);
        }
    }
    for w in [8, 4, 2] {
        halve(&mut px, w);
        assert!(px.iter().all(|c| c.x == c.w && c.y == 0.0 && c.w >= 0.5));
        assert_eq!(px.iter().map(|p| p.w).sum::<f32>(), 0.75 * px.len() as f32);
    }
}
