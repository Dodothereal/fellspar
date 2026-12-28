//! Project the editable terrain onto a coarser horizontal grid.

use super::{Biome, CS, FW, FW2, Surface, coarse_height, id, mix};
use crate::noise::{Grid3, grid3};
use std::borrow::Cow;

/// Trace the highest crossing of the same displaced density field as
/// column::overhangs. Only rocky patches need the lattice. Work in small
/// tiles so a cliff at one end doesn't cost a whole mountainside of noise.
/// Smooth terrain doesn't even allocate a scratch buffer.
pub(super) fn cliffs(seed: u32, s: &Surface, pad: usize) -> Cow<'_, [f32]> {
    if s.max_rough == 0.0 || s.step > 4.0 {
        return Cow::Borrowed(&s.h);
    }
    let mut heights = s.h.clone();
    let mut lattice = Vec::new();
    let step = s.step as usize;
    // At L2 take every second horizontal lattice point. Retain all the
    // vertical planes so we still pick the top of a folded cliff.
    let span = 16;
    let spacing = s.step * 2.0;
    for z in (pad..pad + super::CS).step_by(span) {
        for x in (pad..pad + super::CS).step_by(span) {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            let (mut x0, mut z0, mut x1, mut z1) = (span, span, 0, 0);
            for v in 0..span {
                for u in 0..span {
                    let i = s.at(x + u, z + v);
                    if s.rough[i] > 0.0 {
                        x0 = x0.min(u / 2);
                        z0 = z0.min(v / 2);
                        x1 = x1.max(u / 2 + 1);
                        z1 = z1.max(v / 2 + 1);
                        lo = lo.min(s.h[i] - s.rough[i]);
                        hi = hi.max(s.h[i] + s.rough[i]);
                    }
                }
            }
            if hi < lo {
                continue;
            }
            let y0 = (lo.floor() as i32 & !3) - 4;
            let ny = ((hi.ceil() as i32 - y0) / 4 + 2) as usize;
            // Crop to the active part of the lattice without shifting
            // the sample phase between adjacent patches.
            let (nx, nz) = (x1 - x0 + 1, z1 - z0 + 1);
            let plane = nx * nz;
            let start = |base: f64, i| base + (i * step) as f64 - s.step * 0.5;
            let origin = [start(s.x0, x + 2 * x0), y0 as f64, start(s.z0, z + 2 * z0)];
            lattice.resize(ny * plane, 0.0);
            grid3(seed ^ 0x0C1F, &Grid3 { origin, step: [spacing, 4.0, spacing], n: [nx, ny, nz] }, [44.0, 30.0, 44.0], 2, 0.5, &mut lattice);
            // The near lattice is indexed by integer block addresses, so
            // subtract half a block from the geometric midpoint.
            let offset = (step - 1) as f32 * 0.5 / spacing as f32;
            let fraction = |v: usize| offset + (v & 1) as f32 * 0.5;
            for v in 2 * z0..2 * z1 {
                let fz = fraction(v);
                for u in 2 * x0..2 * x1 {
                    let k = s.at(x + u, z + v);
                    let r = s.rough[k];
                    if r == 0.0 {
                        continue;
                    }
                    let fx = fraction(u);
                    let base = (v / 2 - z0) * nx + u / 2 - x0;
                    let h = s.h[k];
                    let density = |y: i32| {
                        let j = ((y - y0) / 4) as usize * plane + base;
                        let row = |i| lattice[i] + fx * (lattice[i + 1] - lattice[i]);
                        let a = row(j);
                        h - 0.5 - y as f32 + (a + fz * (row(j + nx) - a)) * (1.7 * r)
                    };
                    // Density is linear between lattice planes. Descend
                    // through air, then solve the first sign change once.
                    let mut y = (h + r).ceil() as i32 & !3;
                    let mut upper = density(y + 4).min(0.0);
                    while y >= y0 {
                        let d = density(y);
                        if d > 0.0 {
                            heights[k] = (y as f32 + 4.0 * d / (d - upper)).ceil();
                            break;
                        }
                        upper = d;
                        y -= 4;
                    }
                }
            }
        }
    }
    Cow::Owned(heights)
}

/// Attenuate isolated peaks and pits without shifting a planar slope or
/// pulling a river bank out to sea. Save edits never enter this filter.
pub(super) fn ground(s: &Surface, heights: &[f32], k: usize, dy: f32) -> i32 {
    let h = heights[k];
    let step = s.step as f32;
    let n = s.n;
    if k < n || k >= s.h.len() - n || k.is_multiple_of(n) || k % n == n - 1 {
        return coarse_height(h, dy);
    }
    let neighbourhood = [heights[k - 1], heights[k + 1], heights[k - n], heights[k + n]];
    filtered(h, neighbourhood, s.rough[k], step, dy)
}

/// The interior has a full neighbour on every side. Filter one row at a
/// time with the same arithmetic as isolated tree and border samples.
pub(super) fn project_interior(s: &Surface, heights: &[f32], pad: usize, dy: f32, ground: &mut [i32; FW2]) {
    for z in 0..CS {
        let k = s.at(pad, pad + z);
        let row = &heights[k - 1..k + CS + 1];
        let up = &heights[k - s.n..k - s.n + CS];
        let down = &heights[k + s.n..k + s.n + CS];
        let rough = &s.rough[k..k + CS];
        let start = (z + 1) * FW + 1;
        for x in 0..CS {
            let neighbours = [row[x], row[x + 2], up[x], down[x]];
            ground[start + x] = filtered(row[x + 1], neighbours, rough[x], s.step as f32, dy);
        }
    }
}

#[inline]
fn filtered(h: f32, neighbourhood: [f32; 4], rough: f32, step: f32, dy: f32) -> i32 {
    let mut delta = 0.0;
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for v in neighbourhood {
        delta += v - h;
        lo = lo.min(v);
        hi = hi.max(v);
    }
    // A broad ridge still has a neighbour near its own height. Short
    // needles and notches stand well outside the whole neighbourhood.
    // These are ordered by construction. Avoid a per-cell clamp assertion.
    let outlier = h - h.max(lo).min(hi);
    let strength = if step <= 2.0 {
        0.16
    } else if step <= 4.0 {
        0.28
    } else {
        0.48
    };
    let filtered = h - outlier * 0.36 + (delta * 0.25 + outlier).clamp(-step, step) * strength;
    // Near terrain floors the continuous height *before* flooding.
    // Preserve the sign even if adjacent shelves straddle the waterline.
    let offset = if rough > 0.0 && step <= 4.0 { 0.0 } else { 0.5 };
    let rounded = coarse_height(filtered - offset, dy);
    if h < 0.0 { rounded.min(-1) } else { rounded.max(0) }
}

/// Coarse half-open interval of a real Surface island. Thin aprons matter
/// to the outline: a broad shelf can be only two blocks deep. Cull isolated
/// samples at long range, never a whole connected shelf based on thickness.
#[inline]
pub(super) fn island(s: &Surface, k: usize, ground: i32, dy: f32) -> Option<(i32, i32)> {
    if !s.has_isles {
        return None;
    }
    let (a, b) = (s.isle_top[k], s.isle_bottom[k]);
    let step = s.step as f32;
    let depth = a.floor() - b.floor();
    if depth <= 0.0 {
        return None;
    }
    let top = (a.floor() / dy).round() as i32;
    // A single, unconnected sample becomes an enormous cube on the horizon.
    // Neighbours must be part of the same stratum, not just another island.
    if step >= 8.0 && depth < dy {
        let n = s.n;
        if k < n || k >= s.h.len() - n || k.is_multiple_of(n) || k % n == n - 1 {
            return None;
        }
        if ![k - 1, k + 1, k - n, k + n].iter().any(|&i| s.isle_top[i].min(a) > s.isle_bottom[i].max(b)) {
            return None;
        }
    }
    // Snap the underside independently so its taper doesn't echo changes
    // in the roof. Always retain a layer of rock and an open gap.
    let bottom = ((b.floor() / dy).round() as i32).min(top - 1).max(ground.max(0) + 1);
    (bottom < top).then_some((bottom, top))
}

pub(super) fn island_rock(seed: u32, x: i32, z: i32, y: i32, bottom: i32, top: i32, step: i32) -> u16 {
    // Keep the grass on top all the way to the lip. The mesher exposes
    // rock on the underside even when both faces share one coarse cell.
    let wy = y * step + step / 2;
    if y == top - 1 {
        id::TEAL_SWARD
    } else if y > bottom && (top - 1 - y) * step < 4 {
        id::LOAM
    } else if step <= 4 && y == bottom && mix(x, wy, z, seed) & 127 == 0 {
        id::CRYSTAL_CYAN
    } else if y > bottom && (wy >> 2) & 3 == 0 {
        id::CHALK
    } else {
        id::FELLSTONE
    }
}

/// The same soil and sediment depths as the editable surface. Sample bands
/// near the middle of an exposed block rather than at its lower boundary.
#[inline(always)]
pub(super) fn subsurface(g: &super::Generator, s: &Surface, k: usize, t: i32, step: i32, soil: (u16, i32), mut put: impl FnMut(i32, u16)) {
    let b = Biome::from_u8(s.biome[k]);
    let (fill, depth) = soil;
    let soil = (depth + step / 2) / step;
    let rock = if b == Biome::Stairlands {
        70
    } else if b.arid() || b == Biome::Emberfall {
        34
    } else {
        0
    };
    for d in 1..=soil.max(rock / step) {
        let y = t - 1 - d;
        let material = if d <= soil {
            fill
        } else if b == Biome::Stairlands {
            let wy = y * step + step / 2;
            g.bands[(wy + (s.grove[k] * 9.0) as i32) as usize & 63]
        } else {
            id::OCHRESTONE
        };
        put(y, material);
    }
}

/// A shelf can be just two blocks deep across dozens of cells. Repeat
/// stamped layers so terrain and tree proportions stay on the original
/// grid, then refine only the exposed island outline.
pub(super) fn refine_islands(f: &mut super::FarColumn, s: &Surface, pad: usize, sky: &[(i32, i32)]) {
    // Limit the extra mesh work to tiles with at least 512 square
    // blocks of one-cell apron (32 samples at L2, eight at L3).
    let minimum = 512 >> (2 * f.level);
    if sky.iter().filter(|&&(b, t)| t == b + 1).nth(minimum - 1).is_none() {
        return;
    }
    let n = f.sections * CS;
    let mut layers = Vec::with_capacity((2 * n + 2) * FW2);
    layers.extend_from_slice(&f.blocks[..FW2]);
    for row in f.blocks[FW2..(n + 1) * FW2].as_chunks::<FW2>().0 {
        layers.extend_from_slice(row);
        layers.extend_from_slice(row);
    }
    layers.extend_from_slice(&f.blocks[(n + 1) * FW2..]);
    f.layer_level -= 1;
    f.sy0 *= 2;
    f.sections *= 2;
    let dy = (1 << f.layer_level) as f32;
    for (c, &(b, t)) in sky.iter().enumerate() {
        if t <= b {
            continue;
        }
        let k = s.at(c % FW + pad - 1, c / FW + pad - 1);
        let at = |y: i32| (y - f.sy0 * CS as i32 + 1) as usize * FW2 + c;
        let (lo, hi) = (2 * b, 2 * t);
        // Keep tree roots planted and don't move any stamped models.
        if layers[at(hi - 1)] != id::TEAL_SWARD as u8 {
            continue;
        }
        let top = if layers[at(hi)] == 0 { (s.isle_top[k].floor() / dy).round() as i32 } else { hi };
        // At L2 thick stone already resolves well. At L3 also taper the
        // eight-block steps below it. Never stretch a crystal or chalk band.
        let foot = layers[at(lo)];
        if t == b + 1 || (f.level == 3 && foot == id::FELLSTONE as u8) {
            let bottom = ((s.isle_bottom[k].floor() / dy).round() as i32).min(top - 1);
            for y in bottom..lo {
                if layers[at(y)] == 0 {
                    layers[at(y)] = foot;
                }
            }
            for y in lo..bottom {
                layers[at(y)] = 0;
            }
        }
        if top < hi {
            layers[at(top)] = 0;
        } else if top > hi {
            layers[at(hi)] = id::TEAL_SWARD as u8;
        }
    }
    f.blocks = layers;
}
