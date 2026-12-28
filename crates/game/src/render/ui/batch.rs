//! Keep the HUD's many pixel runs and glyphs in the instance stream.
//! Only controls, shaped boxes and pictures need a full storage record.

use super::{Gpu, Ink, Item, MAX_ITEMS};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Quad {
    origin: [f32; 2],
    size: [f32; 2],
    top: u32,
    kind: u32,
    // Glyph origin in atlas pixels, or an index into the detailed items.
    data: [u32; 2],
}

impl Quad {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRIBUTES: [wgpu::VertexAttribute; 5] =
            wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32, 3 => Uint32, 4 => Uint32x2];
        wgpu::VertexBufferLayout { array_stride: size_of::<Self>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRIBUTES }
    }
}

/// Pixel centres are tested against the original half-open clip in fs_ui.
/// Compute the equivalent integer edges once per clip for snapped quads.
#[derive(Clone, Copy)]
pub(super) struct PixelClip {
    lo: Vec2,
    hi: Vec2,
}

impl From<[f32; 4]> for PixelClip {
    fn from(clip: [f32; 4]) -> Self {
        let [x, y, r, b] = clip.map(|p| (p - 0.5).ceil());
        Self { lo: vec2(x, y), hi: vec2(r, b) }
    }
}

#[derive(Default)]
pub(super) struct Batch {
    pub quads: Vec<Quad>,
    pub details: Vec<Item>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.quads.clear();
        self.details.clear();
    }

    pub fn push(&mut self, it: Item) {
        if self.quads.len() == MAX_ITEMS {
            return;
        }
        let data = [self.details.len() as u32, 0];
        self.quads.push(Quad { origin: it.origin, size: it.size, top: it.top, kind: it.kind, data });
        self.details.push(it);
    }

    pub fn pixels(&mut self, origin: Vec2, size: Vec2, colour: Ink, clip: PixelClip, glyph: Option<Vec2>) {
        let (kind, uv) = glyph.map_or((7, Vec2::ZERO), |xy| (1, xy));
        self.clipped(origin, size, colour, clip, kind, uv);
    }

    pub fn stamp(&mut self, origin: Vec2, size: Vec2, clip: PixelClip, uv: Vec2) {
        self.clipped(origin, size, Ink(!0), clip, 8, uv);
    }

    #[inline]
    fn clipped(&mut self, origin: Vec2, size: Vec2, colour: Ink, clip: PixelClip, kind: u32, uv: Vec2) {
        let start = origin.max(clip.lo);
        let end = (origin + size).min(clip.hi);
        if start.x >= end.x || start.y >= end.y || colour.0 >> 24 == 0 || self.quads.len() == MAX_ITEMS {
            return;
        }
        let data = if kind == 7 { [0; 2] } else { (uv + (start - origin)).as_uvec2().to_array() };
        self.quads.push(Quad { origin: start.to_array(), size: (end - start).to_array(), top: colour.0, kind, data });
    }
}

/// At most one write per stream. Changing a label or selector often leaves
/// the whole belt and hundreds of health/food rectangles in place.
fn changed(old: &[u8], new: &[u8]) -> std::ops::Range<usize> {
    let common = old.len().min(new.len());
    if old[..common] == new[..common] {
        return common..new.len();
    }
    let head = old.as_chunks::<32>().0.iter().zip(new.as_chunks::<32>().0).take_while(|(a, b)| a == b).count() * 32;
    let tail = if old.len() == new.len() {
        old.rchunks_exact(32).zip(new.rchunks_exact(32)).take_while(|(a, b)| a == b).count() * 32
    } else {
        0
    };
    head..new.len() - tail
}

pub(super) fn upload<T: Pod>(gpu: &Gpu, buffer: &wgpu::Buffer, old: &[T], new: &[T]) {
    let new = bytemuck::cast_slice(new);
    let range = changed(bytemuck::cast_slice(old), new);
    if !range.is_empty() {
        gpu.queue.write_buffer(buffer, range.start as u64, &new[range]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipped_glyphs_match_pixel_centre_tests_and_keep_atlas_offsets() {
        let mut batch = Batch::default();
        assert_eq!(size_of::<Quad>(), 32);
        for start in [-2.0, 0.0, 0.49, 0.5, 0.51, 2.5, 6.0] {
            for end in [0.0, 1.5, 2.51, 4.5, 7.0] {
                batch.clear();
                let clip = [start, start, end, end].into();
                batch.pixels(vec2(-1.0, -1.0), Vec2::splat(7.0), Ink(!0), clip, Some(vec2(10.0, 20.0)));
                assert!(batch.details.is_empty());
                for x in -2..8 {
                    let p = x as f32 + 0.5;
                    let expected = (-1..6).contains(&x) && p >= start && p < end;
                    let visible = batch.quads.iter().any(|q| p >= q.origin[0] && p < q.origin[0] + q.size[0]);
                    assert_eq!(visible, expected, "{start}..{end} at {p}");
                }
                if let Some(q) = batch.quads.first() {
                    assert_eq!(q.data, [11 + q.origin[0] as i32, 21 + q.origin[1] as i32].map(|n| n as u32));
                }
            }
        }
    }

    #[test]
    fn dirty_uploads_preserve_the_entire_active_prefix() {
        let mut resident = vec![0u8; 32 * 128];
        let mut old = Vec::new();
        for (len, slot) in [(105, 50), (105, 50), (105, 51), (105, 0), (15, 0), (10, 9), (0, 0), (120, 98)] {
            let mut next = old.clone();
            next.resize(len * 32, 0);
            if let Some(byte) = next.get_mut(slot * 32 + 31) {
                *byte = 5;
            }
            let range = changed(&old, &next);
            if old == next {
                assert!(range.is_empty());
            } else if old.len() == next.len() {
                assert_eq!(range.len(), 32);
            }
            resident[range.clone()].copy_from_slice(&next[range]);
            assert_eq!(&resident[..next.len()], next);
            old = next;
        }
    }
}
