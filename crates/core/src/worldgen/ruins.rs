//! Built places scattered through the world: stone circles around sleeping
//! waystones, broken towers, wayfarers' camps and buried vaults.
//!
//! Like trees, a ruin is decided entirely by its own position, so any column
//! can draw its share without knowing about the others.

use super::Generator;
use super::flora::Canvas;
use super::surface::{Biome, Surface, surface};
use crate::block::id;
use crate::item::{Stack, it};
use crate::noise::{mix, unit};

/// Side of the square that holds at most one ruin.
const CELL: i32 = 288;
/// Furthest a ruin reaches from its centre.
const REACH: i32 = 13;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ruin {
    Circle,
    Tower,
    Camp,
    Vault,
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub kind: Ruin,
    pub x: i32,
    pub z: i32,
    /// First free cell above the ground.
    pub y: i32,
    pub hash: u32,
}

/// The ruin of a cell, if the ground there suits one.
fn site(g: &Generator, cx: i32, cz: i32) -> Option<Site> {
    if g.dimension != super::Dimension::Surface {
        return None;
    }
    let h = mix(cx, 401, cz, g.seed);
    if h & 7 == 0 {
        return None;
    }
    let span = CELL - 2 * REACH - 4;
    let x = cx * CELL + REACH + 2 + (h >> 4) as i32 % span;
    let z = cz * CELL + REACH + 2 + (h >> 17) as i32 % span;
    let s = surface(g.seed, x as f64 - 7.5, z as f64 - 7.5, 4.0, 5);
    let (lo, hi) = s.h.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let mid = s.h[12];
    let b = Biome::from_u8(s.biome[12]);
    if lo < 3.0 || hi - lo > 7.0 || s.max_rough > 0.0 || matches!(b, Biome::Mirefen | Biome::Beach) || s.has_isles {
        return None;
    }
    let kind = match h >> 9 & 15 {
        0..=4 => Ruin::Circle,
        5..=8 => Ruin::Tower,
        9..=12 => Ruin::Camp,
        _ => Ruin::Vault,
    };
    Some(Site { kind, x, z, y: mid.floor() as i32, hash: h.wrapping_mul(0x9E37_79B1) | 1 })
}

/// Every ruin whose reach touches a square of ground.
pub(super) fn near(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, mut f: impl FnMut(Site)) {
    for cz in (z0 - REACH).div_euclid(CELL)..=(z1 + REACH).div_euclid(CELL) {
        for cx in (x0 - REACH).div_euclid(CELL)..=(x1 + REACH).div_euclid(CELL) {
            if let Some(s) = site(g, cx, cz)
                && s.x + REACH >= x0 && s.x - REACH <= x1 && s.z + REACH >= z0 && s.z - REACH <= z1 {
                f(s);
            }
        }
    }
}

/// Closest ruin of a kind, for tests and for finding one's way.
pub fn nearest(g: &Generator, kind: Ruin, x: i32, z: i32) -> Option<Site> {
    let mut best: Option<(i64, Site)> = None;
    let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    for r in 0..12i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                if let Some(s) = site(g, cx + dx, cz + dz).filter(|s| s.kind == kind) {
                    let d = ((s.x - x) as i64).pow(2) + ((s.z - z) as i64).pow(2);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, s));
                    }
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|b| b.1)
}

/// Draw every structure that overlaps the grid.
pub fn stamp(g: &Generator, s: &Surface, c: &mut impl Canvas) {
    let span = (s.n as f64 * s.step) as i32;
    let (x0, z0) = (s.x0.floor() as i32, s.z0.floor() as i32);
    near(g, x0, z0, x0 + span, z0 + span, |site| build(&site, c));
}

/// Where a ruin keeps its coffer.
fn coffer(s: &Site) -> (i32, i32, i32) {
    match s.kind {
        Ruin::Circle => (s.x + 2, s.y, s.z - 2),
        Ruin::Tower => (s.x + 2, s.y, s.z + 1),
        Ruin::Camp => (s.x - 4, s.y, s.z + 3),
        Ruin::Vault => (s.x, s.y - 21, s.z + 5),
    }
}

/// What lies in a coffer nobody has opened yet, if a ruin put it there.
pub fn loot(g: &Generator, x: i32, y: i32, z: i32) -> Option<Vec<Stack>> {
    if g.dimension != super::Dimension::Surface {
        return super::realms::loot(g, x, y, z);
    }
    let mut found = None;
    near(g, x, z, x, z, |s| {
        if coffer(&s) == (x, y, z) {
            found = Some(s);
        }
    });
    let s = found?;
    // (item, fewest, most, chance)
    let table: &[(u16, u16, u16, f32)] = match s.kind {
        Ruin::Circle => &[(it::FELLSPAR, 1, 3, 0.7), (it::LUMEN_DUST, 2, 6, 0.8), (it::TONIC, 1, 1, 0.5), (it::COPPER_BAR, 1, 4, 0.6)],
        Ruin::Tower => &[(it::IRON_BAR, 2, 5, 0.8), (it::ARROW, 6, 18, 0.8), (it::BOW, 1, 1, 0.35), (it::IRON_BLADE, 1, 1, 0.3), (it::BARLEY_LOAF, 1, 4, 0.7), (it::COAL, 3, 9, 0.7)],
        Ruin::Camp => &[(it::ROAST_HAUNCH, 1, 3, 0.8), (it::BARLEY_SEED, 2, 6, 0.9), (it::BEANS, 2, 5, 0.6), (it::CORD, 2, 5, 0.8), (it::COPPER_PICK, 1, 1, 0.45), (id::BEDROLL, 1, 1, 0.5)],
        Ruin::Vault => &[(it::OLD_CORE, 1, 1, 1.0), (it::SUNMETAL_BAR, 3, 7, 0.9), (it::FELLSPAR, 4, 9, 1.0), (it::STARSTEEL_BAR, 1, 2, 0.45), (it::STEW, 1, 2, 0.6)],
    };
    let mut out = Vec::new();
    for (i, &(item, lo, hi, chance)) in table.iter().enumerate() {
        let h = mix(s.x, i as i32, s.z, s.hash);
        if unit(h) < chance {
            out.push(Stack::new(item, lo + (h >> 3) as u16 % (hi - lo + 1)));
        }
    }
    Some(out)
}

fn build(s: &Site, c: &mut impl Canvas) {
    let Site { x, z, y, hash, .. } = *s;
    let roll = |a: i32, b: i32| mix(x + a, y + b, z, hash);
    // Clear plants and level the floor under a disc.
    let floor = |c: &mut dyn FnMut(i32, i32, i32, u16), r: i32, b: &dyn Fn(u32) -> u16| {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz > r * r + r {
                    continue;
                }
                let h = mix(x + dx, 9, z + dz, hash);
                c(x + dx, y - 1, z + dz, b(h));
                for k in 2..6 {
                    c(x + dx, y - k, z + dz, id::RUBBLE);
                }
                for k in 0..7 {
                    c(x + dx, y + k, z + dz, id::AIR);
                }
            }
        }
    };
    let mut put = |x: i32, y: i32, z: i32, b: u16| c.put(x, y, z, b, false);
    match s.kind {
        Ruin::Circle => {
            floor(&mut put, 7, &|h| match h & 7 {
                0..=2 => id::FELL_TILE,
                3 | 4 => id::MOSSY_BRICK,
                _ => id::TEAL_SWARD,
            });
            for k in 0..9 {
                let a = k as f32 / 9.0 * std::f32::consts::TAU + unit(hash);
                let (px, pz) = (x + (a.cos() * 6.4).round() as i32, z + (a.sin() * 6.4).round() as i32);
                let h = roll(k, 3);
                // Some have fallen, some have lost their tops.
                let tall = if h & 7 == 0 { 0 } else { 2 + (h >> 4) as i32 % 4 };
                for i in 0..tall {
                    put(px, y + i, pz, if i == tall - 1 { id::FELL_CARVED } else if h >> (i + 8) & 1 == 0 { id::MOSSY_BRICK } else { id::FELLSTONE });
                }
            }
            put(x, y - 1, z, id::MARBLE_POLISHED);
            put(x, y, z, id::WAYSTONE);
            put(x, y + 1, z, id::WAYSTONE_TOP);
        }
        Ruin::Tower => {
            floor(&mut put, 5, &|_| id::FELL_TILE);
            let full = 11 + (hash >> 6) as i32 % 6;
            for dz in -5i32..=5 {
                for dx in -5i32..=5 {
                    let d = dx * dx + dz * dz;
                    if !(17..=29).contains(&d) {
                        continue;
                    }
                    // A wound down one side
                    let bite = ((dx as f32 * 0.9 + dz as f32 * 0.5) * 1.1 + unit(roll(dx, dz)) * 3.0) as i32;
                    for i in 0..(full - bite.max(-1) * 2).max(1) {
                        let door = dz == -5 && dx.abs() <= 1 && i < 3;
                        let slit = i % 5 == 3 && (dx == 0 || dz == 0);
                        if door || slit {
                            continue;
                        }
                        let h = mix(x + dx, y + i, z + dz, hash);
                        put(x + dx, y + i, z + dz, if h & 7 < 2 { id::MOSSY_BRICK } else if h & 31 == 9 { id::RUBBLE } else { id::FELL_BRICK });
                    }
                }
            }
            // One floor, half gone
            for dz in -3i32..=3 {
                for dx in -3i32..=3 {
                    if dx * dx + dz * dz <= 13 && dx + dz < 2 {
                        put(x + dx, y + 5, z + dz, id::LANTERN_PLANK);
                    }
                }
            }
            put(x - 2, y, z + 2, id::LANTERN_WARM);
        }
        Ruin::Camp => {
            floor(&mut put, 6, &|h| if h & 3 == 0 { id::SCREE } else { id::LOAM });
            let felt = [id::FELT_RED, id::FELT_TEAL, id::FELT_OCHRE, id::FELT_INDIGO][(hash >> 8 & 3) as usize];
            for (tx, tz) in [(-4, 2), (3, -3)] {
                // A ridge tent, open at both ends
                for dz in -2..=2 {
                    for i in 0..3 {
                        put(x + tx - 2 + i, y + i, z + tz + dz, felt);
                        put(x + tx + 2 - i, y + i, z + tz + dz, felt);
                    }
                }
                put(x + tx, y, z + tz - 1, id::BEDROLL);
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                put(x + dx, y, z + dz, id::RUBBLE);
            }
            put(x, y - 1, z, id::CINDERROCK);
            put(x, y, z, id::WICK);
            put(x + 2, y, z + 2, id::DUSK_LOG);
            put(x - 1, y, z - 3, id::WORKBENCH);
        }
        Ruin::Vault => {
            floor(&mut put, 3, &|_| id::DARK_BRICK);
            let deep = y - 22;
            // A square shaft with a ladder's worth of footholds spiralling down
            for i in deep..y {
                for dz in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let wall = dx.abs() == 2 || dz.abs() == 2;
                        put(x + dx, i, z + dz, if wall { id::DARK_BRICK } else { id::AIR });
                    }
                }
                const STEP: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
                let (dx, dz) = STEP[(y - 1 - i) as usize % 8];
                if i > deep {
                    put(x + dx, i, z + dz, id::DARK_BRICK);
                }
            }
            // The hall
            for dz in -10i32..=10 {
                for dx in -10i32..=10 {
                    let edge = dx.abs().max(dz.abs());
                    for i in -1..9 {
                        let shell = edge == 10 || i == -1 || i == 8;
                        let yy = deep + i;
                        if i == 8 && dx.abs() <= 1 && dz.abs() <= 1 {
                            continue;
                        }
                        let h = mix(x + dx, yy, z + dz, hash);
                        let b = if !shell {
                            id::AIR
                        } else if i == -1 && (dx + dz) & 1 == 0 {
                            id::MARBLE_TILE
                        } else if h & 15 == 0 {
                            id::MOSSY_BRICK
                        } else {
                            id::DARK_BRICK
                        };
                        put(x + dx, yy, z + dz, b);
                    }
                }
            }
            for (dx, dz) in [(-6, -6), (6, -6), (-6, 6), (6, 6)] {
                for i in 0..8 {
                    put(x + dx, deep + i, z + dz, if i == 4 { id::LAMP } else { id::BASALT_PILLAR });
                }
                put(x + dx, deep + 3, z + dz, id::CRYSTAL_CYAN);
            }
            // The altar waits for a core.
            for dz in -1..=1 {
                for dx in -1..=1 {
                    put(x + dx, deep, z + 7 + dz, id::MARBLE_POLISHED);
                }
            }
            put(x, deep + 1, z + 7, id::FELL_CARVED);
        }
    }
    let (kx, ky, kz) = coffer(s);
    put(kx, ky, kz, id::COFFER);
    if s.kind == Ruin::Vault {
        put(kx, ky - 1, kz, id::MARBLE_POLISHED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ColPos;
    use crate::worldgen::column::generate;

    #[test]
    fn every_kind_exists_and_keeps_a_coffer_with_something_in_it() {
        let g = Generator::new(2026);
        for kind in [Ruin::Circle, Ruin::Tower, Ruin::Camp, Ruin::Vault] {
            let s = nearest(&g, kind, 0, 0).unwrap_or_else(|| panic!("no {kind:?}"));
            let (x, y, z) = coffer(&s);
            let c = generate(&g, ColPos::of_block(x, z));
            assert_eq!(c.get((x & 31) as usize, y, (z & 31) as usize), id::COFFER, "{kind:?} at {},{},{}", s.x, s.y, s.z);
            let l = loot(&g, x, y, z).expect("loot");
            assert_eq!(l, loot(&g, x, y, z).unwrap());
            assert!(kind != Ruin::Vault || l.iter().any(|i| i.id == it::OLD_CORE));
            assert!(loot(&g, x + 1, y, z).is_none());
        }
    }

    #[test]
    fn a_ruin_split_between_columns_joins_up() {
        // Walk a tower's wall ring and make sure neighbouring columns agree.
        let g = Generator::new(2026);
        let s = nearest(&g, Ruin::Circle, 0, 0).unwrap();
        let c = generate(&g, ColPos::of_block(s.x, s.z));
        assert_eq!(c.get((s.x & 31) as usize, s.y, (s.z & 31) as usize), id::WAYSTONE);
        assert_eq!(c.get((s.x & 31) as usize, s.y + 1, (s.z & 31) as usize), id::WAYSTONE_TOP);
        for (dx, dz) in [(7, 0), (-7, 0), (0, 7), (0, -7)] {
            let (x, z) = (s.x + dx, s.z + dz);
            let c = generate(&g, ColPos::of_block(x, z));
            let b = c.get((x & 31) as usize, s.y - 1, (z & 31) as usize);
            assert!(matches!(b, id::FELL_TILE | id::MOSSY_BRICK | id::TEAL_SWARD | id::FELLSTONE), "gap in the floor at {x},{z}: {b}");
        }
    }
}
