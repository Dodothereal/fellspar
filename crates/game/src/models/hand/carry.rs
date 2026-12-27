//! Small block models and single-pixel-thick inventory silhouettes.
use super::{PX, Stage, grip, rx, ry};
use crate::paint::{self, brush::SIZE};
use crate::render::actors::{EXTRUDED, WHOLE, all_faces};
use fellspar_core::block::{Model, Shape, reg};
use fellspar_core::item::FIRST_ITEM;
use fellspar_core::tex::Tex;
use glam::{Quat, Vec3, Vec4, vec3};
use std::sync::{LazyLock, OnceLock};

pub(super) fn object(s: &mut Stage, held: u16, at: Vec3, turn: Quat) {
    // All objects meet the palm at their bottom face. Bring that face
    // towards the thumb for shallow loads and narrow cutouts.
    let shape = if held < FIRST_ITEM { reg().def(held).shape } else { Shape::Cross };
    if matches!(shape, Shape::Cross | Shape::Pad | Shape::Model(Model::Door | Model::Ladder)) {
        let layer = if held < FIRST_ITEM { reg().tex[held as usize][0] as u32 } else { paint::item_layer(held) };
        let turn = turn * ry(-0.18) * rx(-0.17);
        s.held(held, at * PX, turn, |s| sprite(s, layer));
        grip::palm(s, at, turn, 1.8);
        return;
    }
    let size = match shape {
        Shape::Model(Model::Lantern | Model::Switch | Model::Button) => 28.0,
        _ => 17.0,
    };
    let depth = match shape {
        Shape::Model(Model::Button | Model::Filament) | Shape::Fence => 0.25,
        Shape::Model(Model::Lantern | Model::Switch) => 0.50,
        _ => 1.0,
    };
    let turn = turn * ry(0.35);
    let center = vec3(0.0, size * 0.5, 4.4 - size * depth * 0.5);
    s.held(held, (at + turn * center) * PX, turn, |s| s.thing(held, size * PX));
    grip::palm(s, at, turn, 5.5);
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
    let size = 24.0 * PX;
    for &uv in &icon.windows {
        let c = vec3(uv.x + uv.z * 0.5 - 0.5, icon.bottom - uv.y - uv.w * 0.5, 0.0);
        let dims = vec3(uv.z, uv.w, 1.0 / 16.0);
        s.push(c * size, dims * size, all_faces(layer), !0, uv, WHOLE | EXTRUDED);
    }
}
