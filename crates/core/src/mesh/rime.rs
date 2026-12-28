//! Render a conifer at the width of its branches, even when a single
//! terrain cell could swallow the entire tree. Use ordinary opaque quads
//! so the same silhouette casts shadows and appears in water.
use super::{FarColumn, P, P2, Quad, Volume, Work, id, reg};

pub(super) fn draw(f: &FarColumn, v: &Volume, w: &mut Work, bottom: i32) {
    let l = f.level;
    let ly = f.layer_level;
    let width = 32 << l;
    let ceiling = 32 << ly;
    // Eighths of a voxel per world block before packing half-height layers.
    let s = 8 >> l;
    let dy = 8 >> ly;
    let bark = &reg().tex[id::RIME_LOG as usize];
    let leaves = &reg().tex[id::RIME_LEAF as usize];
    for pine in &f.rime {
        let base = pine.base as i32 - bottom;
        let h = pine.height as i32;
        if base >= ceiling || base + h <= 0 {
            continue;
        }
        let x = pine.x as i32;
        let z = pine.z as i32;
        let row = ((base.max(0) >> ly) + 1) as usize;
        let at = row * P2 + (1 + (z >> l) as usize) * P + 1 + (x >> l) as usize;
        let lit = [v.light[at]; 4];
        // Clip each tier to the current section. A cut through a branch
        // has no cap where the next section continues that branch.
        let turn = (x ^ z ^ h) & 1 != 0;
        let mut tier = |lo: i32, hi: i32, radii: [i32; 2], wood: bool, underside: bool| {
            let from = (base + lo).max(0);
            let to = (base + hi).min(ceiling);
            if from >= to { return; }
            let [rx, rz] = if turn { radii } else { [radii[1], radii[0]] };
            let x0 = (x - rx).max(0) * s;
            let x1 = (x + 1 + rx).min(width) * s;
            let z0 = (z - rz).max(0) * s;
            let z1 = (z + 1 + rz).min(width) * s;
            let (dx, dz, dh) = (x1 - x0, z1 - z0, (to - from) * dy);
            let y = from * dy;
            let tex = if wood { bark } else { leaves };
            let side = if wood { 0x55 } else { 0xFA };
            w.out[0].push(Quad::new(x1, y, z0, dz, dh, 0, tex[0] as u32, side, lit));
            w.out[1].push(Quad::new(x0, y, z0, dz, dh, 1, tex[1] as u32, side, lit));
            w.out[4].push(Quad::new(x0, y, z1, dx, dh, 4, tex[4] as u32, side, lit));
            w.out[5].push(Quad::new(x0, y, z0, dx, dh, 5, tex[5] as u32, side, lit));
            if !wood && to == base + hi {
                w.out[2].push(Quad::new(x0, y + dh, z0, dx, dz, 2, tex[2] as u32, 0xFF, lit));
            }
            if underside && from == base + lo {
                w.out[3].push(Quad::new(x0, y, z0, dx, dz, 3, tex[3] as u32, 0x55, lit));
            }
        };
        let stem = pine.stem as i32;
        let span = h - stem;
        if l == 3 {
            // The broad crown keeps its footprint on the coarsest grid.
            // A slim, continuous core connects it to the ground and spire.
            tier(0, h, [0, 1], false, false);
            tier(stem, stem + 2, [3, 2], false, true);
            tier(stem + 2, stem + span / 2, [1, 3], false, true);
            continue;
        }
        tier(0, stem, [0, 0], true, false);
        if l == 2 {
            let waist = stem + (span / 3).max(3);
            let tip = h - span / 4;
            tier(stem, stem + 2, [3, 2], false, true);
            tier(stem + 2, waist, [1, 3], false, true);
            tier(waist, tip, [1, 1], false, false);
            tier(tip, h, [0, 0], false, false);
        } else {
            // The broadest branches recur every three layers below the
            // last log in the full model. Leave daylight between whorls.
            let first = stem + ((h - 2 - stem) % 3).max(1);
            tier(stem, h, [0, 0], false, false);
            tier(stem, first, [3, 2], false, true);
            tier(first, first + 1, [1, 3], false, true);
            tier(first + 2, first + 4, [2, 2], false, true);
            tier(first + 5, h - 3, [1, 1], false, true);
        }
    }
}
