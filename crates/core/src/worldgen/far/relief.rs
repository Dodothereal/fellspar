//! Band-limit relief on the existing sample grid. A second noise pass per
//! tile would cost considerably more than inspecting the adjacent samples.

use super::{Biome, Surface, coarse_height, id, mix};

/// Attenuate isolated peaks and pits without shifting a planar slope or
/// pulling a river bank out to sea. Save edits never enter this filter.
pub(super) fn ground(s: &Surface, k: usize) -> i32 {
    let h = s.h[k];
    let step = s.step as f32;
    let n = s.n;
    if k < n || k >= s.h.len() - n || k.is_multiple_of(n) || k % n == n - 1 {
        return coarse_height(h, step);
    }
    let neighbourhood = [s.h[k - 1], s.h[k + 1], s.h[k - n], s.h[k + n]];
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
    let outlier = h - h.clamp(lo, hi);
    let strength = if step <= 2.0 {
        0.16
    } else if step <= 4.0 {
        0.28
    } else {
        0.48
    };
    let filtered = h - outlier * 0.36 + (delta * 0.25 + outlier).clamp(-step, step) * strength;
    let filtered = if h < -0.3 { filtered.min(-0.31) } else { filtered.max(0.0) };
    coarse_height(filtered, step)
}

/// Coarse half-open interval of a real Surface island. Thin aprons that
/// collapse into single floating sheets recede first. Preserve a little more
/// of the tapered rock than a nearest-centre sample would retain.
pub(super) fn island(s: &Surface, k: usize, ground: i32) -> Option<(i32, i32)> {
    if !s.has_isles {
        return None;
    }
    let (a, b) = (s.isle_top[k], s.isle_bottom[k]);
    let step = s.step as f32;
    let depth = a - b;
    let rim = if step >= 16.0 { step * 0.85 } else { (step * 0.55).max(1.0) };
    if depth < rim {
        return None;
    }
    let top = (a / step).round() as i32;
    // A single, unconnected sample becomes an enormous cube on the horizon.
    // Neighbours must be part of the same stratum, not just another island.
    if step >= 4.0 {
        let n = s.n;
        if k < n || k >= s.h.len() - n || k.is_multiple_of(n) || k % n == n - 1 {
            return None;
        }
        let mut neighbours = 0;
        for i in [k - 1, k + 1, k - n, k + n] {
            if s.isle_top[i].min(a) - s.isle_bottom[i].max(b) >= rim {
                neighbours += 1;
            }
        }
        if neighbours < 2 && (neighbours == 0 || depth < step * 1.5) {
            return None;
        }
    }
    // Preserve the hanging core when the bottom falls between samples.
    // The thin fringe still rounds to a single layer of exposed stone.
    let thickness = (depth / step + 0.5 + (depth / 100.0).min(0.5)).floor() as i32;
    let bottom = (top - thickness).max(ground.max(0) + 1);
    (bottom < top).then_some((bottom, top))
}

pub(super) fn island_rock(seed: u32, x: i32, z: i32, y: i32, bottom: i32, top: i32, step: i32) -> u16 {
    // At great distances a single turf block is many metres of green wall.
    // Expose the stone at thin rims and reserve garden turf for deeper cores.
    let wy = y * step + step / 2;
    if y == top - 1 && y > bottom {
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
pub(super) fn subsurface(g: &super::Generator, s: &Surface, k: usize, t: i32, fill: u16, depth: i32, mut put: impl FnMut(i32, u16)) {
    let b = Biome::from_u8(s.biome[k]);
    let step = s.step as i32;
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
