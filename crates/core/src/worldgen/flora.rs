//! Trees, boulders and small plants. Every feature is decided by hashing its
//! own origin, so a column can draw the parts of a neighbour's tree that lean
//! over the border without ever talking to that neighbour.

use super::surface::{Biome, Surface};
use crate::block::id;
use crate::noise::{mix, unit};
use glam::IVec3;

mod groves;
mod outcrop;
pub use groves::Species;
pub use outcrop::Outcrop;

/// Largest horizontal reach of any feature, in blocks.
pub const REACH: i32 = 8;
/// Spacing of the candidate grid for trees.
const CELL: i32 = 5;

// These rounded angles are part of the seeded Surface generator. Changing
// their precision shifts branches across column boundaries in old saves.
#[allow(clippy::approx_constant)]
const BRANCH_TURN: f32 = 6.283;

/// Destination for feature voxels in world coordinates. `soft` writes only
/// replace air and plants.
pub trait Canvas {
    fn put(&mut self, x: i32, y: i32, z: i32, block: u16, soft: bool);
}

/// Keep branch calculations in small local coordinates, even very far from
/// spawn. Only the destination knows which part crosses a column boundary.
struct Plot<'a, C> {
    canvas: &'a mut C,
    origin: IVec3,
}

impl<C: Canvas> Plot<'_, C> {
    fn block(&mut self, offset: IVec3, b: u16, soft: bool) {
        let p = self.origin + offset;
        self.canvas.put(p.x, p.y, p.z, b, soft);
    }
}

impl<C: Canvas> Canvas for Plot<'_, C> {
    fn put(&mut self, x: i32, y: i32, z: i32, b: u16, soft: bool) {
        self.block(IVec3::new(x, y, z), b, soft);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tree {
    Lantern,
    Dusk,
    DuskElder,
    Cinder,
    Rime,
    Fen,
    Shroom,
    Boulder,
    Spire,
    Canopy(Species),
    Outcrop(Outcrop),
}

/// What grows at a candidate point, if anything.
pub fn choose(b: Biome, grove: f32, h: u32) -> Option<Tree> {
    let r = unit(h);
    let pick = (h & 0xFF) as f32 / 255.0;
    let thick = (grove * 2.2 + 0.5).clamp(0.0, 1.0);
    let (density, tree) = match b {
        Biome::Sunmead => (0.012 + 0.13 * thick * thick, if pick < 0.06 { Tree::Boulder } else { Tree::Lantern }),
        Biome::Duskwood => (
            0.16 + 0.42 * thick,
            if pick < 0.09 {
                Tree::DuskElder
            } else if pick < 0.14 {
                Tree::Shroom
            } else {
                Tree::Dusk
            },
        ),
        Biome::Emberfall => (0.07 + 0.34 * thick, if pick < 0.03 { Tree::Boulder } else { Tree::Cinder }),
        Biome::Mirefen => (0.10 + 0.18 * thick, if pick < 0.08 { Tree::Shroom } else { Tree::Fen }),
        Biome::Highlands => (0.015 + 0.16 * thick * thick, if pick < 0.22 { Tree::Boulder } else { Tree::Rime }),
        Biome::Frostfell => (0.03 + 0.26 * thick, if pick < 0.05 { Tree::Boulder } else { Tree::Rime }),
        Biome::OchreDunes => (0.006, if pick < 0.5 { Tree::Spire } else { Tree::Boulder }),
        Biome::Stairlands => (0.018, if pick < 0.4 { Tree::Boulder } else { Tree::Lantern }),
        Biome::Saltpans => (0.007, Tree::Spire),
        Biome::BlossomVale => (0.075 + 0.25 * thick, if pick < 0.06 { Tree::Canopy(Species::Thorn) } else { Tree::Canopy(Species::Cherry) }),
        Biome::Amberwood => (0.15 + 0.35 * thick, if pick < 0.13 { Tree::Cinder } else { Tree::Canopy(Species::Amber) }),
        Biome::WillowMarsh => (0.07 + 0.16 * thick, if pick < 0.14 { Tree::Fen } else { Tree::Canopy(Species::Willow) }),
        Biome::HeatherMoors => (0.025 + 0.05 * thick, if pick < 0.62 { Tree::Outcrop(Outcrop::Tor) } else { Tree::Canopy(Species::Thorn) }),
        Biome::CloudForest => (0.14 + 0.23 * thick, if pick < 0.18 { Tree::Shroom } else if pick < 0.37 { Tree::Dusk } else { Tree::Canopy(Species::Cloud) }),
        Biome::MoonGrove => (0.085 + 0.24 * thick, if pick < 0.17 { Tree::Shroom } else { Tree::Canopy(Species::Moon) }),
        Biome::Sunsteppe => (0.015 + 0.085 * thick * thick, Tree::Canopy(Species::Acacia)),
        Biome::RedCanyon => (0.018 + 0.035 * thick, Tree::Outcrop(Outcrop::Hoodoo)),
        Biome::GlassDesert => (0.015 + 0.06 * thick * thick, Tree::Outcrop(Outcrop::Glass)),
        Biome::AshBarrens => (0.035 + 0.055 * thick, Tree::Outcrop(Outcrop::Basalt)),
        Biome::SilverTaiga => (0.1 + 0.31 * thick, if pick < 0.12 { Tree::Rime } else { Tree::Canopy(Species::Silver) }),
        Biome::GlacierBasin => (0.018 + 0.075 * thick, Tree::Outcrop(Outcrop::Serac)),
        Biome::ChalkDowns => (0.015 + 0.055 * thick * thick, if pick < 0.47 { Tree::Outcrop(Outcrop::Chalk) } else { Tree::Canopy(Species::Thorn) }),
        Biome::MossKarst => (0.085 + 0.16 * thick, if pick < 0.55 { Tree::Outcrop(Outcrop::Karst) } else { Tree::Canopy(Species::Cloud) }),
        _ => return None,
    };
    (r < density).then_some(tree)
}

/// Visit every feature origin whose reach touches the grid.
pub fn origins(seed: u32, s: &Surface, mut f: impl FnMut(i32, i32, usize, Tree, u32)) {
    let span = (s.n as f64 * s.step) as i32;
    let (x0, z0) = (s.x0.floor() as i32, s.z0.floor() as i32);
    for gz in z0.div_euclid(CELL)..=(z0 + span).div_euclid(CELL) {
        for gx in x0.div_euclid(CELL)..=(x0 + span).div_euclid(CELL) {
            let h = mix(gx, 31, gz, seed);
            let x = gx * CELL + (h >> 4) as i32 % CELL;
            let z = gz * CELL + (h >> 12) as i32 % CELL;
            let ix = ((x as f64 + 0.5 - s.x0) / s.step).round() as i32;
            let iz = ((z as f64 + 0.5 - s.z0) / s.step).round() as i32;
            if ix < 0 || iz < 0 || ix >= s.n as i32 || iz >= s.n as i32 {
                continue;
            }
            let i = s.at(ix as usize, iz as usize);
            if s.rough[i] > 0.0 || s.h[i] < 0.0 {
                continue;
            }
            let h2 = mix(x, 57, z, seed);
            if let Some(t) = choose(Biome::from_u8(s.biome[i]), s.grove[i], h2) {
                f(x, z, i, t, h2.wrapping_mul(0x9E37_79B1));
            }
        }
    }
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn below(&mut self, n: i32) -> i32 {
        (self.next() >> 8) as i32 % n.max(1)
    }
    fn f(&mut self) -> f32 {
        unit(self.next())
    }
}

/// A soft-edged ellipsoid of leaves.
fn blob(c: &mut impl Canvas, r: &mut Rng, p: [f32; 3], rad: [f32; 3], leaf: u16) {
    let lo = |a: usize| (p[a] - rad[a]).floor() as i32;
    let hi = |a: usize| (p[a] + rad[a]).ceil() as i32;
    let d2 = |v: i32, a: usize| ((v as f32 - p[a]) / rad[a]).powi(2);
    for y in lo(1)..=hi(1) {
        let dy = d2(y, 1);
        for z in lo(2)..=hi(2) {
            let dz = d2(z, 2);
            // Entirely outside the fuzzy edge, so this row consumes no RNG.
            if dy + dz >= 1.08 {
                continue;
            }
            for x in lo(0)..=hi(0) {
                let q = d2(x, 0) + dy + dz;
                if q < 0.78 || (q < 1.08 && r.f() < 0.55) {
                    c.put(x, y, z, leaf, true);
                }
            }
        }
    }
}

/// Grow one feature with its base at (x, y, z); y is the first free cell.
pub fn grow(c: &mut impl Canvas, t: Tree, x: i32, y: i32, z: i32, hash: u32) {
    let mut r = Rng(hash | 1);
    let (fx, fz) = (x as f32, z as f32);
    match t {
        Tree::Canopy(species) => Plot { canvas: c, origin: IVec3::new(x, y, z) }.tree(species, hash, &mut r),
        Tree::Outcrop(kind) => Plot { canvas: c, origin: IVec3::new(x, y, z) }.outcrop(kind, hash),
        Tree::Lantern => {
            // A flat-topped umbrella on a leaning trunk.
            let h = 6 + r.below(4);
            let (lx, lz) = (r.f() - 0.5, r.f() - 0.5);
            let mut top = (x, z);
            for i in 0..h {
                let k = (i as f32 / h as f32).powi(2) * 3.0;
                top = (x + (lx * k).round() as i32, z + (lz * k).round() as i32);
                c.put(top.0, y + i, top.1, id::LANTERN_LOG, false);
            }
            let arms = 3 + r.below(3);
            let a0 = r.f() * BRANCH_TURN;
            for i in 0..arms {
                let a = a0 + i as f32 * BRANCH_TURN / arms as f32;
                let reach = 2.0 + r.f() * 1.3;
                for k in 1..=2 {
                    let f = reach * k as f32 / 2.0;
                    c.put(top.0 + (a.cos() * f).round() as i32, y + h - 2 + k, top.1 + (a.sin() * f).round() as i32, id::LANTERN_LOG, false);
                }
                let p = [top.0 as f32 + a.cos() * reach, (y + h) as f32 + 0.4, top.1 as f32 + a.sin() * reach];
                let rad = [2.9 + r.f(), 1.25, 2.9 + r.f()];
                blob(c, &mut r, p, rad, id::LANTERN_LEAF);
            }
            blob(c, &mut r, [top.0 as f32, (y + h + 1) as f32, top.1 as f32], [3.2, 1.35, 3.2], id::LANTERN_LEAF);
        }
        Tree::Dusk => {
            let h = 9 + r.below(6);
            for i in 0..h {
                c.put(x, y + i, z, id::DUSK_LOG, false);
            }
            let n = 3 + r.below(2);
            for i in 0..n {
                let a = r.f() * BRANCH_TURN;
                let k = i as f32 / n as f32;
                let off = 1.7 * (1.0 - k);
                let p = [fx + a.cos() * off, y as f32 + h as f32 * (0.55 + 0.45 * k), fz + a.sin() * off];
                let w = 3.4 - 1.3 * k + r.f() * 0.5;
                blob(c, &mut r, p, [w, 1.9, w], id::DUSK_LEAF);
            }
            blob(c, &mut r, [fx, (y + h) as f32, fz], [2.1, 1.7, 2.1], id::DUSK_LEAF);
        }
        Tree::DuskElder => {
            let h = 17 + r.below(8);
            for i in -2..h {
                for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    c.put(x + dx, y + i, z + dz, id::DUSK_LOG, false);
                }
            }
            for (dx, dz) in [(-1, 0), (2, 1), (0, 2), (1, -1), (-1, 1), (2, 0)] {
                for i in -1..1 + r.below(3) {
                    c.put(x + dx, y + i, z + dz, id::DUSK_ROOT, false);
                }
            }
            let n = 6 + r.below(3);
            for i in 0..n {
                let k = i as f32 / n as f32;
                let a = i as f32 * 2.4 + r.f();
                let off = 3.6 * (1.0 - k * 0.7);
                let py = y as f32 + h as f32 * (0.5 + 0.5 * k);
                for s in 1..=(off as i32) {
                    c.put(x + (a.cos() * s as f32).round() as i32, py as i32 - 1 + s / 2, z + (a.sin() * s as f32).round() as i32, id::DUSK_ROOT, false);
                }
                blob(c, &mut r, [fx + 0.5 + a.cos() * off, py + 0.8, fz + 0.5 + a.sin() * off], [3.3, 1.9, 3.3], id::DUSK_LEAF);
            }
            blob(c, &mut r, [fx + 0.5, (y + h) as f32 + 0.5, fz + 0.5], [3.6, 2.3, 3.6], id::DUSK_LEAF);
        }
        Tree::Cinder => {
            let h = 5 + r.below(4);
            for i in 0..h {
                c.put(x, y + i, z, id::CINDER_LOG, false);
            }
            let w = 2.7 + r.f() * 0.9;
            blob(c, &mut r, [fx, y as f32 + h as f32 - 0.2, fz], [w, 2.6, w], id::CINDER_LEAF);
            let a = r.f() * BRANCH_TURN;
            blob(c, &mut r, [fx + a.cos() * 1.7, y as f32 + h as f32 - 1.6, fz + a.sin() * 1.7], [2.2, 1.6, 2.2], id::CINDER_LEAF);
        }
        Tree::Rime => {
            let h = 9 + r.below(9);
            for i in 0..h {
                c.put(x, y + i, z, id::RIME_LOG, false);
            }
            let base = 2 + r.below(2);
            for i in base..=h + 1 {
                // Skirts of needles that narrow towards the tip.
                let t = (i - base) as f32 / (h + 1 - base) as f32;
                let skirt = [1.0, 0.72, 0.45][((h - i).rem_euclid(3)) as usize];
                let w = (1.0 - t) * 3.7 * skirt + 0.35;
                let ri = w.ceil() as i32;
                for dz in -ri..=ri {
                    for dx in -ri..=ri {
                        let d = ((dx * dx + dz * dz) as f32).sqrt();
                        if d <= w && (d < w - 0.7 || r.f() < 0.75) {
                            c.put(x + dx, y + i, z + dz, id::RIME_LEAF, true);
                        }
                    }
                }
            }
        }
        Tree::Fen => {
            // Stilt roots, a crooked bole and a drooping crown.
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (r.below(2), r.below(2));
                for i in -3..a {
                    c.put(x + dx * 3, y + i, z + dz * 3, id::FEN_ROOT, false);
                }
                for i in a - 1..2 + b {
                    c.put(x + dx * 2, y + i, z + dz * 2, id::FEN_ROOT, false);
                }
                for i in 1 + b..4 {
                    c.put(x + dx, y + i, z + dz, id::FEN_ROOT, false);
                }
            }
            let h = 7 + r.below(4);
            for i in 1..h {
                c.put(x, y + i, z, id::FEN_LOG, false);
            }
            blob(c, &mut r, [fx, (y + h) as f32, fz], [4.7, 1.7, 4.7], id::FEN_LEAF);
            for _ in 0..14 {
                let a = r.f() * BRANCH_TURN;
                let d = 2.5 + r.f() * 1.8;
                let (vx, vz) = (x + (a.cos() * d).round() as i32, z + (a.sin() * d).round() as i32);
                for k in 0..1 + r.below(4) {
                    c.put(vx, y + h - 1 - k, vz, id::FEN_LEAF, true);
                }
            }
        }
        Tree::Shroom => {
            let h = 4 + r.below(5);
            for i in 0..h {
                c.put(x, y + i, z, id::LUMEN_STEM, false);
            }
            let w = 2 + r.below(2);
            for dz in -w..=w {
                for dx in -w..=w {
                    let d = dx * dx + dz * dz;
                    if d <= w * w + 1 {
                        c.put(x + dx, y + h, z + dz, id::LUMEN_CAP, true);
                    }
                    if d <= (w - 1) * (w - 1) + 1 {
                        c.put(x + dx, y + h + 1, z + dz, id::LUMEN_CAP, true);
                    }
                }
            }
        }
        Tree::Boulder => {
            let rad = 1.4 + r.f() * 1.9;
            let b = if hash & 0x700 == 0 { id::MOSSY_BRICK } else { id::FELLSTONE };
            let ri = rad.ceil() as i32;
            for dy in -ri..=ri {
                for dz in -ri..=ri {
                    for dx in -ri..=ri {
                        let q = (dx * dx + dz * dz) as f32 + (dy * dy) as f32 * 1.6;
                        if q < rad * rad + (r.f() - 0.5) {
                            c.put(x + dx, y + dy, z + dz, b, false);
                        }
                    }
                }
            }
        }
        Tree::Spire => {
            // A leaning shard of crystal breaking the sand.
            let h = 4 + r.below(7);
            let b = if hash & 0x100 == 0 { id::CRYSTAL_CYAN } else { id::CRYSTAL_ROSE };
            let (lx, lz) = (r.f() - 0.5, r.f() - 0.5);
            for i in -1..h {
                let w = (1.0 - i as f32 / h as f32) * 1.5;
                let (px, pz) = (fx + lx * i as f32 * 0.8, fz + lz * i as f32 * 0.8);
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        if (dx * dx + dz * dz) as f32 <= w * w {
                            c.put(px.round() as i32 + dx, y + i, pz.round() as i32 + dz, b, false);
                        }
                    }
                }
            }
        }
    }
}

/// Ground cover for one cell.
#[inline]
pub fn cover(b: Biome, grove: f32, patch: u32, h: u32) -> u16 {
    let r = unit(h);
    let k = (h & 0xFF) as u16;
    // Flowers gather in drifts: `patch` is shared by a small neighbourhood.
    let drift = patch & 15 == 0;
    match b {
        Biome::Sunmead => {
            if drift && r < 0.42 {
                [id::SUNBELL, id::SKYFLAX, id::MOONTHISTLE, id::SUNBELL][(patch >> 5 & 3) as usize]
            } else if r < 0.34 + grove * 0.25 {
                id::SUN_GRASS
            } else if r > 0.9985 {
                id::BRAMBLEBERRY
            } else {
                id::AIR
            }
        }
        Biome::Duskwood => {
            if drift && r < 0.3 {
                [id::DUSKBELL, id::GLOWCAP][(patch >> 5 & 1) as usize]
            } else if r < 0.24 {
                id::DUSK_GRASS
            } else if r > 0.998 {
                id::BRAMBLEBERRY
            } else {
                id::AIR
            }
        }
        Biome::Emberfall => {
            if drift && r < 0.36 {
                id::EMBER_POPPY
            } else if r < 0.27 {
                id::EMBER_GRASS
            } else if r > 0.998 {
                id::BRAMBLEBERRY
            } else {
                id::AIR
            }
        }
        Biome::Highlands => {
            if drift && r < 0.3 {
                [id::MOONTHISTLE, id::SKYFLAX][(patch >> 5 & 1) as usize]
            } else if r < 0.3 {
                id::TEAL_GRASS
            } else {
                id::AIR
            }
        }
        Biome::Mirefen => {
            if r < 0.12 {
                id::REED
            } else if r < 0.3 {
                id::TEAL_GRASS
            } else if r > 0.992 {
                id::GLOWCAP
            } else {
                id::AIR
            }
        }
        Biome::Frostfell => {
            if r < 0.07 {
                id::FROST_TUFT
            } else if r < 0.55 {
                id::SNOW_COVER
            } else {
                id::AIR
            }
        }
        Biome::OchreDunes | Biome::Stairlands => {
            if r < 0.012 {
                id::DRY_SHRUB
            } else if r > 0.9994 {
                id::CRYSTAL_SPRIG
            } else {
                id::AIR
            }
        }
        Biome::Saltpans => {
            if r > 0.997 {
                id::CRYSTAL_SPRIG
            } else {
                id::AIR
            }
        }
        Biome::Beach => {
            if k < 6 && r < 0.4 {
                id::DRY_SHRUB
            } else {
                id::AIR
            }
        }
        _ => {
            // A common ground layer with a companion plant that waxes and
            // wanes in patches. Keep some of it between drifts as well.
            let (base, companion, density, share, rare) = match b {
                Biome::BlossomVale => (id::SUN_GRASS, id::STARFLOWER, 0.38, 0.13, id::BRAMBLEBERRY),
                Biome::Amberwood => (id::EMBER_GRASS, id::FIREWEED, 0.27, 0.11, id::BRAMBLEBERRY),
                Biome::WillowMarsh => (id::REED, id::COTTON_GRASS, 0.43, 0.36, id::GLOWCAP),
                Biome::HeatherMoors => (id::HEATHER, id::COTTON_GRASS, 0.5, 0.16, id::BRAMBLEBERRY),
                Biome::CloudForest => (id::CAVE_FERN, id::DUSK_GRASS, 0.48, 0.25, id::GLOWCAP),
                Biome::MoonGrove => (id::DUSK_GRASS, id::STARFLOWER, 0.33, 0.27, id::DUSKBELL),
                Biome::Sunsteppe => (id::SUN_GRASS, id::AGAVE, 0.22, 0.12, id::DRY_SHRUB),
                Biome::RedCanyon => (id::DRY_SHRUB, id::AGAVE, 0.057, 0.24, id::FIREWEED),
                Biome::GlassDesert => (id::DRY_SHRUB, id::CRYSTAL_SPRIG, 0.014, 0.25, id::AGAVE),
                Biome::AshBarrens => (id::DRY_SHRUB, id::FIREWEED, 0.044, 0.31, id::EMBER_POPPY),
                Biome::SilverTaiga => (id::SNOW_COVER, id::FROST_TUFT, 0.51, 0.19, id::COTTON_GRASS),
                Biome::GlacierBasin => (id::SNOW_COVER, id::FROST_TUFT, 0.3, 0.025, id::CRYSTAL_SPRIG),
                Biome::ChalkDowns => (id::SUN_GRASS, id::SKYFLAX, 0.32, 0.075, id::SUNBELL),
                Biome::MossKarst => (id::CAVE_FERN, id::TEAL_GRASS, 0.39, 0.42, id::HEATHER),
                _ => return id::AIR,
            };
            if r < density * (1.0 + grove * 0.4) {
                if (k as f32) < 256.0 * if drift { 0.75 } else { share } { companion } else { base }
            } else if r > 0.997 {
                rare
            } else {
                id::AIR
            }
        }
    }
}

#[cfg(test)]
mod tests;
