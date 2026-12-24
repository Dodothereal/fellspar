//! Distant terrain. Detail level `l` uses voxels `2^l` blocks wide and is
//! generated straight from the surface function; no block data is kept once the
//! mesh exists.

use super::flora::{self, Canvas, Tree};
use super::surface::{Biome, surface};
use super::{Generator, blotch, cliff_at, skin};
use crate::block::{F_LEAVES, id, id_of, reg};
use crate::recipe::LOGS;
use crate::chunk::*;
use crate::noise::mix;

/// Coarsest supported level: 128-block voxels, 4096-block columns.
pub const MAX_LEVEL: u32 = 7;
/// Column width including one voxel of padding on each side.
pub const FW: usize = CS + 2;
const FW2: usize = FW * FW;
/// How far border walls reach below the surface, hiding cracks between levels.
const SKIRT: i32 = 3;

/// Where a player has changed the lie of the land in one column: the new top
/// block and its height, or [`UNCHANGED`].
pub struct Skyline {
    pub top: [i16; CS2],
    pub block: [u8; CS2],
}
pub const UNCHANGED: i16 = i16::MIN;

/// Player-made changes that distant land should show.
pub type Overlay = std::sync::RwLock<rustc_hash::FxHashMap<ColPos, std::sync::Arc<Skyline>>>;

impl Skyline {
    /// Compare a column with the natural ground. `None` when nothing shows.
    pub fn of(g: &Generator, c: &Column) -> Option<Skyline> {
        let s = surface(g.seed, (c.pos.x * 32) as f64 + 0.5, (c.pos.z * 32) as f64 + 0.5, 1.0, CS + 1);
        let r = reg();
        let mut out = Skyline { top: [UNCHANGED; CS2], block: [0; CS2] };
        let mut any = false;
        for z in 0..CS {
            for x in 0..CS {
                let i = z * CS + x;
                let ground = s.h[s.at(x, z)].floor() as i32;
                let mut y = c.sky[i] as i32 - 1;
                // Look through foliage and trunks to what stands beneath.
                let top = loop {
                    if y <= Y_MIN {
                        break None;
                    }
                    let b = c.get(x, y, z);
                    let i = id_of(b);
                    if r.solid(b) && r.flags(b) & F_LEAVES == 0 && !LOGS.contains(&i) {
                        break Some((y + 1, i));
                    }
                    y -= 1;
                };
                if let Some((t, b)) = top.filter(|t| t.0 != ground && t.0 > SEA) {
                    out.top[i] = t as i16;
                    out.block[i] = b as u8;
                    any = true;
                }
            }
        }
        any.then_some(out)
    }
}

/// A padded stack of coarse voxels ready for meshing.
pub struct FarColumn {
    pub level: u32,
    /// Section indices covered, in units of 32 coarse voxels.
    pub sy0: i32,
    pub sections: usize,
    /// Solid ground everywhere up to this height, in blocks.
    pub wall: i32,
    /// `(sections * 32 + 2)` layers of `34 * 34`, y slowest, starting one voxel
    /// below `sy0`.
    pub blocks: Vec<u8>,
}

struct FarCanvas<'a> {
    blocks: &'a mut [u8],
    level: u32,
    /// World block position of coarse voxel (-1, y0, -1).
    ox: i32,
    oy: i32,
    oz: i32,
    ny: i32,
}

impl Canvas for FarCanvas<'_> {
    #[inline]
    fn put(&mut self, x: i32, y: i32, z: i32, block: u16, soft: bool) {
        let l = self.level;
        let half = (1 << l) >> 1;
        let mask = (1 << l) - 1;
        // Point-sample x and z so canopies keep their width; any y counts, so
        // thin layers survive.
        let trunk = !soft && l == 1;
        if !trunk && ((x & mask) != half || (z & mask) != half) {
            return;
        }
        let (cx, cy, cz) = ((x >> l) - self.ox, (y >> l) - self.oy, (z >> l) - self.oz);
        if cx < 0 || cz < 0 || cx >= FW as i32 || cz >= FW as i32 || cy < 1 || cy >= self.ny {
            return;
        }
        let i = cy as usize * FW2 + cz as usize * FW + cx as usize;
        if soft && self.blocks[i] != 0 {
            return;
        }
        self.blocks[i] = block as u8;
    }
}

/// Coarse surface height. Land and sea never swap sides of the shoreline.
#[inline(always)]
fn coarse_height(h: f32, step: f32) -> i32 {
    let v = (h / step + 0.5).floor() as i32;
    if h < -0.3 { v.min(-1) } else { v.max(0) }
}

/// Generate one far column at detail `level`; `cx`, `cz` are in columns of that level.
pub fn generate_far(g: &Generator, level: u32, cx: i32, cz: i32, changes: Option<&Overlay>) -> FarColumn {
    let step = 1i32 << level;
    let fstep = step as f32;
    // Extra samples so trees rooted outside still reach in.
    let pad = match level {
        1 => 4usize,
        2 => 2,
        _ => 1,
    };
    let n = (CS + 2 * pad).next_multiple_of(4) + 1;
    let half = step as f64 * 0.5;
    let wx = |i: i32| (cx as i64 * 32 + i as i64) as f64 * step as f64 + half;
    let wz = |i: i32| (cz as i64 * 32 + i as i64) as f64 * step as f64 + half;
    let mut s = surface(g.seed, wx(-(pad as i32)), wz(-(pad as i32)), step as f64, n);
    // Built blocks by sample: natural height below and the block to show.
    let mut built: Vec<(i32, u8)> = Vec::new();
    if let Some(o) = changes {
        let o = o.read().unwrap();
        if !o.is_empty() {
            let mut last: (ColPos, Option<&std::sync::Arc<Skyline>>) = (ColPos::new(i32::MIN, 0), None);
            for i in 0..n * n {
                let (x, z) = ((s.x0 + (i % n) as f64 * s.step).floor() as i32, (s.z0 + (i / n) as f64 * s.step).floor() as i32);
                let p = ColPos::of_block(x, z);
                if last.0 != p {
                    last = (p, o.get(&p));
                }
                let Some(k) = last.1 else { continue };
                let j = ((z & 31) << 5 | (x & 31)) as usize;
                if k.top[j] != UNCHANGED {
                    if built.is_empty() {
                        built = vec![(0, 0); n * n];
                    }
                    built[i] = (coarse_height(s.h[i], fstep), k.block[j]);
                    s.h[i] = k.top[j] as f32;
                }
            }
        }
    }
    let at = |x: i32, z: i32| s.at((x + pad as i32) as usize, (z + pad as i32) as usize);

    // Heights for the padded footprint, with the outer ring lowered into a skirt.
    let mut ih = [0i32; FW2];
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    let mut wall = i32::MAX;
    for z in -1..=CS as i32 {
        for x in -1..=CS as i32 {
            let i = at(x, z);
            let mut v = coarse_height(s.h[i], fstep);
            let (ix, iz) = (x.clamp(0, 31), z.clamp(0, 31));
            if ix == x && iz == z {
                wall = wall.min(v);
            } else {
                v = v.min(coarse_height(s.h[at(ix, iz)], fstep) - SKIRT);
            }
            ih[(z + 1) as usize * FW + (x + 1) as usize] = v;
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    let mut top = hi.max(SEA);
    if s.has_isles {
        for i in 0..n * n {
            if s.isle_top[i] > s.isle_bottom[i] {
                top = top.max((s.isle_top[i] / fstep).ceil() as i32 + 1);
            }
        }
    }
    let trees = level <= 2;
    top += if trees { (30 >> level) + 1 } else { 2 };
    let sy0 = (lo - 1).div_euclid(32);
    let sections = ((top + 1).div_euclid(32) - sy0 + 1) as usize;
    let ny = sections * CS + 2;
    let y0 = sy0 * 32 - 1;
    let mut blocks = vec![0u8; ny * FW2];

    // Everything below the lowest visible voxel is solid.
    let solid = ((lo - y0).max(0) as usize).min(ny);
    blocks[..solid * FW2].fill(id::FELLSTONE as u8);
    for z in 0..FW {
        for x in 0..FW {
            let c = z * FW + x;
            let k = at(x as i32 - 1, z as i32 - 1);
            let t = ih[c];
            for y in lo..t {
                blocks[(y - y0) as usize * FW2 + c] = id::FELLSTONE as u8;
            }
            let b = Biome::from_u8(s.biome[k]);
            let (kx, kz) = (k % n, k / n);
            let dx = s.h[kz * n + (kx + 1).min(n - 1)] - s.h[kz * n + kx.saturating_sub(1)];
            let dz = s.h[(kz + 1).min(n - 1) * n + kx] - s.h[kz.saturating_sub(1) * n + kx];
            let rise = dx.abs().max(dz.abs()) / fstep;
            let (px, pz) = ((s.x0 + kx as f64 * s.step).floor() as i32, (s.z0 + kz as f64 * s.step).floor() as i32);
            let h = mix(px, 5, pz, g.seed);
            let steep = rise > cliff_at(b) - 0.2;
            let (mut cap, fill, _) = skin(g, b, s.h[k], steep, blotch(s.patch[k], h));
            if t < SEA && (id::SUN_SWARD..=id::SNOW_SWARD).contains(&cap) {
                cap = fill;
            }

            // Forests at a distance: a raised, broken canopy, then just its colour.
            let mut cover = 0u16;
            if level >= 3 && !steep && t >= 0 && s.h[k] > 1.0 && s.rough[k] == 0.0 {
                let per_cell = (step * step) as f32 / 25.0;
                let mut crown = 0.0f32;
                for i in 0..3u32 {
                    let hh = mix(px, 57 + i as i32, pz, g.seed);
                    if let Some(tr) = flora::choose(b, s.grove[k], hh) {
                        let leaf = match tr {
                            Tree::Lantern => id::LANTERN_LEAF,
                            Tree::Dusk | Tree::DuskElder => id::DUSK_LEAF,
                            Tree::Cinder => id::CINDER_LEAF,
                            Tree::Rime => id::RIME_LEAF,
                            Tree::Fen => id::FEN_LEAF,
                            _ => continue,
                        };
                        crown += per_cell / 3.0;
                        cover = leaf;
                    }
                }
                if crown < 0.6 {
                    cover = 0;
                }
            }
            let made = built.get(k).copied().filter(|b| b.1 != 0);
            if made.is_some() {
                cover = 0;
            }
            let mut put = |y: i32, b: u16| {
                let l = y - y0;
                if l >= 0 && (l as usize) < ny {
                    blocks[l as usize * FW2 + c] = b as u8;
                }
            };
            if cover != 0 && level == 3 {
                put(t, cover);
                put(t - 1, cap);
            } else if cover != 0 {
                put(t - 1, cover);
            } else {
                put(t - 1, cap);
            }
            if b == Biome::Stairlands {
                for d in 1..(64 / step).max(2) {
                    let wy = (t - 1 - d) * step;
                    put(t - 1 - d, g.bands[(wy + (s.grove[k] * 9.0) as i32) as usize & 63]);
                }
            } else if level == 1 {
                put(t - 2, fill);
            } else if b.arid() || b == Biome::Emberfall {
                for d in 1..(34 / step).max(2) {
                    put(t - 1 - d, id::OCHRESTONE);
                }
            }
            for y in t.max(lo)..SEA {
                put(y, id::WATER);
            }
            if let Some((ground, b)) = made {
                // Walls show what they are made of, down to the old ground.
                for y in ground.min(t - 1)..t {
                    put(y, b as u16);
                }
            }
            if t < SEA && s.heat[k] < -0.215 {
                put(SEA - 1, id::ICE);
            }
            if s.has_isles && s.isle_top[k] > s.isle_bottom[k] {
                let it = (s.isle_top[k] / fstep).round() as i32;
                let ib = ((s.isle_bottom[k] / fstep).round() as i32).min(it - 1);
                for y in ib..it {
                    put(y, if y == it - 1 { id::TEAL_SWARD } else if (y * step >> 2) & 3 == 0 { id::CHALK } else { id::FELLSTONE });
                }
            }
        }
    }

    if trees {
        let mut c = FarCanvas { blocks: &mut blocks, level, ox: cx * 32 - 1, oy: y0, oz: cz * 32 - 1, ny: ny as i32 };
        flora::origins(g.seed, &s, |x, z, i, t, h| {
            if built.get(i).is_some_and(|b| b.1 != 0) {
                return;
            }
            if s.has_isles && s.isle_top[i] > s.isle_bottom[i] && h & 1 == 0 {
                let t = if h & 2 == 0 { Tree::Lantern } else { Tree::Dusk };
                flora::grow(&mut c, t, x, s.isle_top[i].floor() as i32, z, h);
            } else {
                // Sit trees on the coarse surface, not the exact one.
                let base = coarse_height(s.h[i], fstep) * step;
                flora::grow(&mut c, t, x, base, z, h);
            }
        });
    }
    if level == 1 {
        let mut c = FarCanvas { blocks: &mut blocks, level, ox: cx * 32 - 1, oy: y0, oz: cz * 32 - 1, ny: ny as i32 };
        super::ruins::stamp(g, &s, &mut c);
    }
    FarColumn { level, sy0, sections, wall: wall * step, blocks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towers_show_from_afar_and_untouched_land_does_not_change() {
        let g = Generator::new(5);
        let pos = ColPos::new(9, -10);
        let mut c = crate::worldgen::column::generate(&g, pos);
        let top = c.sky.iter().copied().max().unwrap() as i32 + 30;
        for y in 0..top {
            for z in 8..24 {
                for x in 8..24 {
                    let s = section_of(y).unwrap();
                    std::sync::Arc::make_mut(&mut c.blocks[s]).set(vi(x, (y & 31) as usize, z), id::MARBLE_TILE);
                }
            }
        }
        for z in 0..CS {
            for x in 0..CS {
                let h = c.scan_sky(x, z);
                std::sync::Arc::make_mut(&mut c.sky)[z * CS + x] = h;
            }
        }
        let o = Overlay::default();
        o.write().unwrap().insert(pos, std::sync::Arc::new(Skyline::of(&g, &c).expect("the tower")));
        for level in 1..=3 {
            let at = |v: i32| v >> level;
            let count = |f: &FarColumn| f.blocks.iter().filter(|&&b| b == id::MARBLE_TILE as u8).count();
            let with = generate_far(&g, level, at(pos.x), at(pos.z), Some(&o));
            assert!(count(&with) > 20 >> level, "level {level} shows {}", count(&with));
            // Somewhere else, the overlay makes no difference at all.
            let (a, b) = (generate_far(&g, level, 40, 40, Some(&o)), generate_far(&g, level, 40, 40, None));
            assert_eq!(a.blocks, b.blocks);
        }
    }

    #[test]
    fn covers_the_surface_at_every_level() {
        let g = Generator::new(5);
        for level in 1..=MAX_LEVEL {
            let f = generate_far(&g, level, 2, -3, None);
            let layers = f.sections * CS + 2;
            assert_eq!(f.blocks.len(), layers * FW2);
            // Bottom layer solid, top layer empty, for every (x, z).
            assert!(f.blocks[..FW2].iter().all(|&b| b != 0), "hole at level {level}");
            assert!(f.blocks[(layers - 1) * FW2..].iter().all(|&b| b == 0), "ceiling at level {level}");
        }
    }
}
