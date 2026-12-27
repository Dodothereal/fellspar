//! Small block models and single-pixel-thick inventory silhouettes.
use super::{PX, Stage, rx, ry, rz};
use crate::paint::{self, brush::SIZE};
use crate::render::actors::{EXTRUDED, WHOLE, all_faces};
use fellspar_core::block::{Model, Shape, reg};
use fellspar_core::item::FIRST_ITEM;
use fellspar_core::tex::Tex;
use glam::{Vec3, Vec4, vec3};
use std::sync::{LazyLock, OnceLock};

pub(super) fn object(s: &mut Stage, held: u16) {
    if held >= FIRST_ITEM {
        sprite(s, paint::item_layer(held));
        return;
    }
    let shape = reg().def(held).shape;
    if matches!(shape, Shape::Cross | Shape::Pad | Shape::Model(Model::Door | Model::Ladder)) {
        sprite(s, reg().tex[held as usize][0] as u32);
        return;
    }
    let (size, up) = match shape {
        Shape::Model(Model::Wick) => (42.0, 8.0),
        Shape::Model(Model::Lantern) => (32.0, 4.0),
        Shape::Model(Model::Switch | Model::Button) => (30.0, 8.0),
        Shape::Slab | Shape::Model(Model::Treadle | Model::Hatch | Model::Bedroll | Model::SnowCover | Model::Filament) => (21.0, 6.0),
        _ => (19.0, 0.0),
    };
    s.joint(Vec3::Y * (up * PX), rz(0.06) * rx(0.10) * ry(0.32), |s| s.thing(held, size * PX));
}

struct Cutout {
    windows: Vec<Vec4>,
    bottom: f32,
}

impl Cutout {
    /// Merge runs of opaque texels into rectangles once per painting. Keep
    /// the original UVs so every colour and material hint survives the cut.
    fn new(layer: usize) -> Cutout {
        let art = if layer < Tex::COUNT { paint::paint(Tex::ALL[layer]) } else { paint::items::paint((layer - Tex::COUNT) as u16 + FIRST_ITEM) };
        let mut spans: Vec<[usize; 4]> = Vec::new();
        let mut bottom = 0;
        for (y, row) in art.alpha.as_chunks::<SIZE>().0.iter().enumerate() {
            let mut x = 0;
            while x < SIZE {
                if row[x] < 0.42 {
                    x += 1;
                    continue;
                }
                let left = x;
                while x < SIZE && row[x] >= 0.42 {
                    x += 1;
                }
                bottom = y + 1;
                if let Some(span) = spans.iter_mut().rev().find(|r| r[0] == left && r[2] == x && r[3] == y) {
                    span[3] += 1;
                } else {
                    spans.push([left, y, x, y + 1]);
                }
            }
        }
        let windows = spans.into_iter().map(|[l, t, r, b]| Vec4::from_array([l, t, r - l, b - t].map(|u| u as f32 / SIZE as f32))).collect();
        Self { windows, bottom: bottom as f32 / SIZE as f32 }
    }
}

fn sprite(s: &mut Stage, layer: u32) {
    static CUTOUTS: LazyLock<Vec<OnceLock<Cutout>>> = LazyLock::new(|| (0..paint::layer_count()).map(|_| OnceLock::new()).collect());
    let icon = CUTOUTS[layer as usize].get_or_init(|| Cutout::new(layer as usize));
    let size = 30.0 * PX;
    s.joint(Vec3::ZERO, rz(0.22) * ry(-0.18) * rx(-0.18), |s| {
        for &uv in &icon.windows {
            let c = vec3(uv.x + uv.z * 0.5 - 0.5, icon.bottom - uv.y - uv.w * 0.5 - 0.45, 0.0);
            let dims = vec3(uv.z, uv.w, 1.0 / 16.0);
            s.push(c * size, dims * size, all_faces(layer), !0, uv, WHOLE | EXTRUDED);
        }
    });
}
