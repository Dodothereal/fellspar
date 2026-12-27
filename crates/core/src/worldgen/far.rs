//! Distant terrain. Detail level `l` uses voxels `2^l` blocks wide and is
//! generated straight from the surface function; no block data is kept once the
//! mesh exists.

use super::flora::{self, Canvas, Tree};
use super::surface::{Biome, Surface, surface};
use super::{Dimension, Generator, blotch, cliff_at, realms, skin};
use crate::block::{F_LEAVES, id, id_of, reg};
use crate::chunk::*;
use crate::noise::mix;
use crate::recipe::LOGS;

mod canopy;
mod relief;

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
    /// Standalone comparison for background save indexing. Streaming already
    /// has the pristine column and uses `changes` to avoid generating it twice.
    pub fn of(g: &Generator, c: &Column) -> Option<Skyline> {
        let natural = (g.dimension != Dimension::Surface).then(|| Self::natural(&super::column::generate(g, c.pos)));
        Self::changes(g, c, natural.as_deref())
    }

    /// Capture the exact outline before applying saved edits. Monuments and
    /// suspended cables are part of the landscape, not player-built walls.
    pub(crate) fn natural(c: &Column) -> Box<Self> {
        Box::new(Self::scan(c, |_, _, _| true))
    }

    /// Compare against the original realm outline or the Surface height field.
    pub(crate) fn changes(g: &Generator, c: &Column, natural: Option<&Self>) -> Option<Self> {
        debug_assert_eq!(natural.is_none(), g.dimension == Dimension::Surface);
        let out = if let Some(n) = natural {
            Self::scan(c, |i, t, b| (t > SEA || g.dimension == Dimension::Aether) && (t != n.top[i] as i32 || b != n.block[i] as u16))
        } else {
            let s = g.surface((c.pos.x * 32) as f64 + 0.5, (c.pos.z * 32) as f64 + 0.5, 1.0, CS + 1);
            Self::scan(c, |i, t, _| {
                let k = s.at(i % CS, i / CS);
                let top = if s.has_isles { s.h[k].max(s.isle_top[k]) } else { s.h[k] };
                t > SEA && t != top.floor() as i32
            })
        };
        out.top.iter().any(|&v| v != UNCHANGED).then_some(out)
    }

    fn scan(c: &Column, keep: impl Fn(usize, i32, u16) -> bool) -> Self {
        let r = reg();
        let mut out = Skyline { top: [UNCHANGED; CS2], block: [0; CS2] };
        for z in 0..CS {
            for x in 0..CS {
                let i = z * CS + x;
                // Look through foliage and trunks to what stands beneath.
                let mut top = (Y_MIN, id::AIR);
                for y in (Y_MIN + 1..c.sky[i] as i32).rev() {
                    let b = c.get(x, y, z);
                    if r.solid(b) && r.flags(b) & F_LEAVES == 0 && !LOGS.contains(&id_of(b)) {
                        top = (y + 1, id_of(b));
                        break;
                    }
                }
                let (t, b) = top;
                if keep(i, t, b) {
                    out.top[i] = t as i16;
                    out.block[i] = b as u8;
                }
            }
        }
        out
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
    /// Origin in coarse voxels, including the padding.
    ox: i32,
    oy: i32,
    oz: i32,
    ny: i32,
    /// Only touched plant cells need a support check after stamping.
    foliage: Vec<usize>,
}

impl Canvas for FarCanvas<'_> {
    #[inline]
    fn put(&mut self, x: i32, y: i32, z: i32, block: u16, soft: bool) {
        let l = self.level;
        let half = (1 << l) >> 1;
        let mask = (1 << l) - 1;
        // Keep narrow supports even when they miss the centre of a voxel.
        // A leaf and its stem must use the same vertical grid.
        let stem = matches!(block, id::LANTERN_LOG..=id::FEN_ROOT | id::LUMEN_STEM);
        if !stem && (soft || l != 1) && ((x & mask) != half || (z & mask) != half) {
            return;
        }
        let (cx, cy, cz) = ((x >> l) - self.ox, (y >> l) - self.oy, (z >> l) - self.oz);
        if cx < 0 || cz < 0 || cx >= FW as i32 || cz >= FW as i32 || cy < 1 || cy >= self.ny - 1 {
            return;
        }
        let i = cy as usize * FW2 + cz as usize * FW + cx as usize;
        let old = self.blocks[i] as u16;
        if soft && old != id::AIR {
            // In a four-block cell the terminal whorl often shares its
            // sample with the end of the trunk. Keep its silhouette.
            if l == 2
                && (id::LANTERN_LOG..=id::FEN_LOG).contains(&old)
                && block == old - id::LANTERN_LOG + id::LANTERN_LEAF
                && self.blocks[i - FW2] == old as u8
                && self.blocks[i + FW2] == 0
            {
                self.blocks[i] = block as u8;
            }
            return;
        }
        if stem || matches!(block, id::LANTERN_LEAF..=id::FEN_LEAF | id::LUMEN_CAP) {
            if old != id::AIR && !canopy::is_tree(old) {
                return;
            }
            if old == id::AIR {
                self.foliage.push(i);
            }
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

#[inline]
fn edge(i: usize) -> bool {
    i.is_multiple_of(FW) || i % FW == FW - 1 || i / FW == 0 || i / FW == FW - 1
}

/// Generate one far column at detail `level`; `cx`, `cz` are in columns of that level.
pub fn generate_far(g: &Generator, level: u32, cx: i32, cz: i32, changes: Option<&Overlay>) -> FarColumn {
    if g.dimension != Dimension::Surface {
        return realm_far(g, level, cx, cz, changes);
    }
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
    let s = surface(g.seed, wx(-(pad as i32)), wz(-(pad as i32)), step as f64, n);
    // Keep edit heights separate so they cannot bend adjacent natural terrain.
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
                    built[i] = (coarse_height(k.top[j] as f32, fstep), k.block[j]);
                }
            }
        }
    }
    let at = |x: i32, z: i32| s.at((x + pad as i32) as usize, (z + pad as i32) as usize);

    let edit = |i: usize| built.get(i).copied().filter(|b| b.1 != 0);

    // Keep actual ground, island and player-built heights independent. In
    // particular, building on an island must not fill the air beneath it.
    let mut ih = [0i32; FW2];
    let (mut lo, mut hi) = (i32::MAX, SEA);
    let mut wall = i32::MAX;
    let mut sky = Vec::new();
    if s.has_isles {
        sky.resize(FW2, (0, 0));
    }
    for z in 0..FW {
        for x in 0..FW {
            let i = at(x as i32 - 1, z as i32 - 1);
            let c = z * FW + x;
            let mut t = relief::ground(&s, i);
            if edge(c) {
                // Leave the rim exposed without allocating sections all the
                // way to sea level on high plateaus. Account for the local
                // drop as well as the change of grid at steep cliffs.
                let rim = at(x.clamp(1, CS) as i32 - 1, z.clamp(1, CS) as i32 - 1);
                let inside = relief::ground(&s, rim);
                t = t.min(inside) - SKIRT - (t - inside).abs().min(8);
            } else {
                if let Some((bottom, top)) = relief::island(&s, i, t) {
                    sky[c] = (bottom, top);
                    hi = hi.max(top);
                }
                if let Some((top, _)) = edit(i) {
                    // A built-on rim must survive even if it would otherwise
                    // be too thin to resolve at this level.
                    if s.has_isles && sky[c].1 == 0 && s.isle_top[i] > s.isle_bottom[i] && (top * step) as f32 > s.isle_bottom[i] {
                        let roof = (s.isle_top[i] / fstep).round() as i32;
                        sky[c] = ((roof - 1).max(t + 1), roof);
                    }
                    hi = hi.max(top);
                    t = t.min(top);
                }
                wall = wall.min(t);
            }
            ih[c] = t;
            lo = lo.min(t);
            hi = hi.max(t);
        }
    }
    let trees = level <= 3;
    let top = hi + if trees { (30 >> level) + 1 } else { 1 };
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
            if edge(c) {
                for y in t..SEA {
                    blocks[(y - y0) as usize * FW2 + c] = id::WATER as u8;
                }
                continue;
            }
            let b = Biome::from_u8(s.biome[k]);
            let (kx, kz) = (k % n, k / n);
            let dx = s.h[k + 1] - s.h[k - 1];
            let dz = s.h[k + n] - s.h[k - n];
            let rise = dx.abs().max(dz.abs()) / fstep;
            let (px, pz) = ((s.x0 + kx as f64 * s.step).floor() as i32, (s.z0 + kz as f64 * s.step).floor() as i32);
            let h = mix(px, 5, pz, g.seed);
            let steep = rise > cliff_at(b) || s.rough[k] > 7.0 && rise > 1.6;
            let (mut cap, fill, depth) = skin(g, b, s.h[k].floor(), steep, blotch(s.patch[k], h));
            if t < SEA && (id::SUN_SWARD..=id::SNOW_SWARD).contains(&cap) {
                cap = fill;
            }
            let mut put = |y: i32, b: u16| {
                let l = y - y0;
                if l >= 0 && (l as usize) < ny {
                    blocks[l as usize * FW2 + c] = b as u8;
                }
            };
            let made = edit(k);
            // At distances where trees are sub-voxel, keep their colour
            // on broad surfaces only. A 32-block cliff is never all leaves.
            if !trees
                && made.is_none()
                && !steep
                && s.h[k] > 1.0
                && s.rough[k] == 0.0
                && [c - 1, c + 1, c - FW, c + FW].iter().all(|&j| edge(j) || ih[j] >= t)
                && let Some(leaf) = canopy::cover(b, s.grove[k], px, pz, g.seed)
            {
                cap = leaf;
            }
            put(t - 1, cap);
            relief::subsurface(g, &s, k, t, fill, depth + (h >> 28 & 1) as i32, &mut put);
            for y in t..SEA {
                put(y, id::WATER);
            }
            if t < SEA && s.heat[k] < -0.215 {
                put(SEA - 1, id::ICE);
            }
            let mut ground = t;
            if let Some(&(bottom, top)) = sky.get(c)
                && top > bottom
                && made.is_none_or(|(y, _)| y > bottom)
            {
                ground = top.min(made.map_or(top, |(y, _)| y));
                for y in bottom..ground {
                    put(y, relief::island_rock(g.seed, px, pz, y, bottom, ground, step));
                }
            }
            if let Some((top, block)) = made {
                for y in ground.min(top - 1)..top {
                    put(y, block as u16);
                }
            }
        }
    }

    if trees {
        let mut c = FarCanvas { blocks: &mut blocks, level, ox: cx * 32 - 1, oy: y0, oz: cz * 32 - 1, ny: ny as i32, foliage: Vec::new() };
        flora::origins(g.seed, &s, |x, z, i, t, h| {
            if edit(i).is_some() {
                return;
            }
            let base = relief::ground(&s, i);
            if s.has_isles && s.isle_top[i] > s.isle_bottom[i] && h & 1 == 0 {
                if let Some((_, top)) = relief::island(&s, i, base) {
                    c.tree(if h & 2 == 0 { Tree::Lantern } else { Tree::Dusk }, x, top, z, h);
                }
            } else {
                c.tree(t, x, base, z, h);
            }
        });
        if level == 1 {
            super::ruins::stamp(g, &s, &mut c);
        }
        c.ground_stamps();
    }
    FarColumn { level, sy0, sections, wall: wall * step, blocks }
}

/// Retain the undersides of sky islands and the empty arches below bridges.
/// A height-only column with the usual solid skirt would fill the whole void.
fn realm_far(g: &Generator, level: u32, cx: i32, cz: i32, changes: Option<&Overlay>) -> FarColumn {
    let step = 1 << level;
    let (ox, oz) = (cx * 32 - 1, cz * 32 - 1);
    let at = |i: usize| ((ox + (i % FW) as i32) * step + step / 2, (oz + (i / FW) as i32) * step + step / 2);
    let volcanic = g.dimension == Dimension::Cinder;
    let mut built = Vec::new();
    let mut sy0 = if volcanic { -1 } else { 0 };
    let mut high = if volcanic { 140 } else { 260 };
    if let Some(changes) = changes {
        let edits = changes.read().unwrap();
        if !edits.is_empty() {
            for i in 0..FW2 {
                let (x, z) = at(i);
                let Some(line) = edits.get(&ColPos::of_block(x, z)) else { continue };
                let j = ((z & 31) << 5 | (x & 31)) as usize;
                if line.top[j] != UNCHANGED {
                    let y = line.top[j] as i32;
                    if y != Y_MIN {
                        sy0 = sy0.min((y - 1) >> (level + 5));
                    }
                    high = high.max(y);
                    built.push((i, y, line.block[j]));
                }
            }
        }
    }
    let y0 = sy0 * 32 - 1;
    let sections = ((high >> level) / 32 + 1 - sy0) as usize;
    let ny = sections * CS + 2;
    let mut blocks = vec![0u8; ny * FW2];
    if volcanic {
        blocks[..(((-16 >> level) - y0) as usize) * FW2].fill(id::BASALT as u8);
    }
    for i in 0..FW2 {
        // The rim above sea level is deliberately empty for the mesher.
        // Below the lava line every volcanic neighbour is occupied, so
        // there is no need to evaluate a whole profile for this padding.
        if edge(i) {
            if volcanic {
                for y in (-16 >> level)..SEA {
                    blocks[(y - y0) as usize * FW2 + i] = id::BASALT as u8;
                }
            }
            continue;
        }
        let (x, z) = at(i);
        let mut p = realms::coarse(g, x, z, step);
        // Keep the viaduct separate from the rock. Ceil rounding every dry
        // shelf can otherwise lift a low volcanic coast by an entire voxel.
        if volcanic && level >= 2 && p.top > 0 && p.top == p.height() {
            p.top = ((p.top + step / 2) / step).max(1) * step;
        }
        p.paint(g, x, z, step, |y, b| {
            let j = (y >> level) - y0;
            if (0..ny as i32 - 1).contains(&j) {
                let cell = j as usize * FW2 + i;
                blocks[cell] = b as u8;
                if y == p.top - 1 && matches!(b, id::TEAL_SWARD | id::DUSK_SWARD | id::SNOW_SWARD | id::EMBER_SWARD) {
                    // A very thin sky rim seen from below must still read as
                    // rock. Keep snow and orchard colour on the deeper lobes.
                    if !volcanic && j > 1 && blocks[cell - FW2] == 0 {
                        if p.top - p.bottom >= step / 2 {
                            blocks[cell - FW2] = id::FELLSTONE as u8;
                        } else {
                            blocks[cell] = id::CHALK as u8;
                        }
                    }
                    // Beyond the stamped tree range, retain sparse groves on
                    // sampled fertile surfaces only, never on a bridge.
                    if level == 3 && p.top - p.bottom > step {
                        let h = mix(x, 391, z, g.seed);
                        if h & 7 < if volcanic { 4 } else { 2 } {
                            let leaf = match b {
                                id::DUSK_SWARD => id::DUSK_LEAF,
                                id::SNOW_SWARD => id::RIME_LEAF,
                                id::EMBER_SWARD => id::CINDER_LEAF,
                                _ if h & 24 == 0 => id::DUSK_LEAF,
                                _ => id::LANTERN_LEAF,
                            };
                            blocks[cell + FW2] = leaf as u8;
                        }
                    }
                }
            }
        });
    }
    let mut c = FarCanvas { blocks: &mut blocks, level, ox, oy: y0, oz, ny: ny as i32, foliage: Vec::new() };
    // stamp already includes the reach of every neighbouring feature.
    realms::stamp(g, (ox + 1) * step, (oz + 1) * step, CS as i32 * step, level, &mut c);
    for (i, top, block) in built {
        let (x, z) = at(i);
        let ground = realms::sample(g, x, z).height();
        let t = if top == Y_MIN { 0 } else { ((top - 1) >> level) - y0 };
        // A platform over open sky has no supporting wall.
        let bottom = if ground == Y_MIN { t } else { ((ground >> level) - y0).min(t) };
        for j in bottom.max(1)..=t {
            c.blocks[j as usize * FW2 + i] = block;
        }
        for j in t as usize + 1..ny {
            c.blocks[j * FW2 + i] = 0;
        }
    }
    c.ground_stamps();
    FarColumn { level, sy0, sections, wall: if volcanic { -16 } else { Y_MIN }, blocks }
}

#[cfg(test)]
#[path = "far/tests.rs"]
mod silhouette_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn cached_realm_outline_distinguishes_replaced_ground_and_open_sky() {
        for dimension in [Dimension::Cinder, Dimension::Aether] {
            let g = Generator::in_dimension(2026, dimension);
            let mut c = super::super::column::generate(&g, ColPos::new(0, 0));
            let natural = Skyline::natural(&c);
            assert!(Skyline::changes(&g, &c, Some(&natural)).is_none());
            // Replace one landing tile at the same height.
            let i = CS + 1;
            let y = natural.top[i] as i32 - 1;
            let sec = section_of(y).unwrap();
            Arc::make_mut(&mut c.blocks[sec]).set(vi(1, (y & 31) as usize, 1), id::FELT_RED);
            let line = Skyline::changes(&g, &c, Some(&natural)).unwrap();
            assert_eq!((line.top[i], line.block[i]), (natural.top[i], id::FELT_RED as u8));
            let indexed = Skyline::of(&g, &c).unwrap();
            assert_eq!(line.top, indexed.top);
            assert_eq!(line.block, indexed.block);

            if dimension == Dimension::Aether {
                // Removing the entire stack must cut a hole through the far
                // island. An empty stack is different from an unchanged one.
                for y in Y_MIN..=y {
                    Arc::make_mut(&mut c.blocks[section_of(y).unwrap()]).set(vi(1, (y & 31) as usize, 1), id::AIR);
                }
                Arc::make_mut(&mut c.sky)[i] = c.scan_sky(1, 1);
                let line = Skyline::changes(&g, &c, Some(&natural)).unwrap();
                assert_eq!((line.top[i], line.block[i]), (Y_MIN as i16, id::AIR as u8));
                let overlay = Overlay::default();
                overlay.write().unwrap().insert(c.pos, Arc::new(line));
                let f = generate_far(&g, 1, 0, 0, Some(&overlay));
                assert!(f.blocks.as_chunks::<FW2>().0.iter().all(|layer| layer[FW + 1] == 0));
            }
        }
    }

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
