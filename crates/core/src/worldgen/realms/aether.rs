//! Skyreach. Taller, younger islands hang between the large inhabited ones.
//! Their chalk skirts weather into flutes and long pendant crystal roots.

use super::{Biome, Bridge, Landmark, Profile, Site, noise};
use crate::block::{id, reg};
use crate::chunk::Y_MIN;
use crate::noise::{mix, smooth};
use crate::worldgen::flora::Tree;

pub(super) const CELL: i32 = 128;
pub(super) const OFFSET: i32 = 24;
const LANDING: i32 = 136;

#[derive(Clone, Copy)]
struct Island {
    x: i32,
    z: i32,
    y: i32,
    radius: i32,
    hash: u32,
}

fn island(seed: u32, i: i32, j: i32) -> Island {
    // Each row and column has its own offset. Bridge heads on opposite
    // islands agree without consulting the chunks in between.
    let x = i * CELL + if i == 0 { 0 } else { (mix(i, 2, 0, seed) % 21) as i32 - 10 };
    let z = j * CELL + OFFSET + if j.abs() <= 1 { 0 } else { (mix(j, 3, 0, seed) % 21) as i32 - 10 };
    let hash = mix(i, 4, j, seed);
    let (radius, y) = match (i, j) {
        (0, 0) => (39, LANDING),
        (0, -1) => (39, LANDING + 4),
        _ => (29 + (hash & 13) as i32, LANDING + (hash >> 11) as i32 % 25 - 12),
    };
    Island { x, z, y, radius, hash }
}

pub(super) fn palace(seed: u32) -> crate::worldgen::ruins::Site {
    use crate::worldgen::ruins::{Ruin, Site};
    let Island { x, z, y, hash, .. } = island(seed, -1, 0);
    Site { x, z, y, hash, kind: Ruin::StarfallPalace }
}

pub(super) fn site(seed: u32, i: i32, j: i32) -> Option<Site> {
    let Island { x, z, y, hash, .. } = island(seed, i, j);
    let kind = match (i, j) {
        (0, 0) => return None,
        (0, -1) => Landmark::Observatory,
        (1, 0) => Landmark::Carillon,
        _ if hash >> 16 & 7 < 2 => Landmark::Carillon,
        _ if hash >> 16 & 7 == 2 => Landmark::Observatory,
        _ => return None,
    };
    Some(Site { x, z, y, hash, kind })
}

fn crossing(seed: u32, i: i32, j: i32, a: Island, dx: i32, dz: i32) -> Option<Bridge> {
    let (along, side, di, dj) = if dx.abs() <= 2 {
        (dz.abs(), dx, 0, dz.signum())
    } else if dz.abs() <= 2 && (j % 4 == 0 || mix(i.min(i + dx.signum()), 27, j, seed) & 3 == 0) {
        (dx.abs(), dz, dx.signum(), 0)
    } else {
        return None;
    };
    let along = along - (a.radius - 9);
    if along < 0 {
        return None;
    }
    let b = island(seed, i + di, j + dj);
    let length = (a.x - b.x).abs() + (a.z - b.z).abs() - a.radius - b.radius + 18;
    // Integer interpolation keeps the midpoint identical whichever end was
    // sampled. The longest possible rise is one block per horizontal step.
    let (from, to, along) = if di + dj < 0 { (b.y, a.y, length - along) } else { (a.y, b.y, along) };
    Some(Bridge { from, to, side, along, length, sag: 4 })
}

/// A second, less regular scattering of high and low islands. These do not
/// touch the suspension paths. Reaching their ore takes some building.
fn satellite(seed: u32, x: i32, z: i32) -> Island {
    let (i, j) = (x.div_euclid(CELL), (z - OFFSET).div_euclid(CELL));
    let hash = mix(i, 51, j, seed);
    let (x, z, y, radius) = match (i, j) {
        (-1, -1) => (-40, -48, LANDING + 20, 15),
        (0, -1) => (48, -59, LANDING - 11, 19),
        _ => (
            i * CELL + 49 + (hash >> 8 & 31) as i32,
            j * CELL + OFFSET + 49 + (hash >> 13 & 31) as i32,
            LANDING + if hash & 1 == 0 { 29 + (hash >> 17 & 63) as i32 } else { -31 - (hash >> 17 & 31) as i32 },
            9 + (hash >> 23 & 15) as i32,
        ),
    };
    Island { x, z, y, radius, hash }
}

pub(super) fn sample(seed: u32, x: i32, z: i32, step: i32, vigils: bool) -> Profile {
    let (i, j) = ((x + CELL / 2).div_euclid(CELL), (z - OFFSET + CELL / 2).div_euclid(CELL));
    let main = island(seed, i, j);
    let (dx, dz) = (x - main.x, z - main.z);
    // At four and eight blocks per voxel, a centre sample alone can miss
    // an entire bridge along a chunk boundary. Keep one board in its place.
    let snap = |d: i32| if (4..=8).contains(&step) && d > -step / 2 && d <= step / 2 { 0 } else { d };
    let bridge = if step <= 8 { crossing(seed, i, j, main, snap(dx), snap(dz)) } else { None };
    let mut p = Profile {
        top: Y_MIN,
        bottom: Y_MIN,
        cap: id::AIR,
        strata: 0,
        bridge,
        biome: if bridge.is_some() { Biome::Highlands } else { Biome::Abyss },
    };
    let small = dx * dx + dz * dz > (main.radius + 9).pow(2);
    let a = if small { satellite(seed, x, z) } else { main };
    let (u, v) = ((x - a.x) as f32, (z - a.z) as f32);
    let r = a.radius as f32;
    let dist = (u * u + v * v).sqrt();
    if dist > r + 8.0 {
        return p;
    }
    let broad = noise(seed, x, z, 17);
    // At a distance keep the round shoulders of the island. Sampling
    // individual crystal roots on a wider lattice made whole cubes hang
    // below the skirt and change sides as the camera moved.
    let ribs = if step >= 16 { 0.0 } else { noise(seed, x, z, 5) * (3.0 / step as f32).min(1.0) };
    let edge = (r - dist) + (5.8 * broad + 2.2 * ribs) * (r / 30.0).min(1.0);
    // Give the square foundation a solid skirt even on the smallest
    // islands, without moving the old bridge heads or their support chains.
    let palace = vigils && (i, j) == (-1, 0) && !small;
    let extent = dx.abs().max(dz.abs());
    let rim = if palace { 1.0 - smooth(18.0, 25.0, extent as f32) } else { 0.0 };
    let edge = if rim > 0.0 { edge.max(10.0 * rim - 5.0) } else { edge };
    if edge < 0.0 {
        return p;
    }

    // Flat courts, gentle walks out to the bridges and natural stepped
    // gardens between them. The arrival ledge stays clear for the waystone.
    let safe = x.abs() <= 5 && z.abs() <= 5;
    let open = if small {
        1.0
    } else if safe {
        0.0
    } else {
        (1.0 - rim) * smooth(10.0, 19.0, dist) * smooth(3.0, 14.0, u.abs().min(v.abs()))
    };
    let mound = 4.0 * noise(seed, x, z, 28) + 2.2 * broad + 0.7 * ribs;
    let terraces = (mound / 2.4).round() * 2.0 + 0.25 * mound;
    let top = bridge.map_or(a.y + (open * (terraces + 2.0)).round() as i32, |b| b.deck(0));
    let root = (edge / r).clamp(0.0, 1.0);
    let depth = 3.5 + edge * 0.57 + root * root * (r * 0.7 + 7.0) + (ribs + 0.4) * 7.5 * root.sqrt();
    let tip = (ribs - 0.38).max(0.0) * 23.0;
    p.top = top;
    p.bottom = (a.y - (depth + tip).round() as i32).min(top - 3).max(6);
    p.strata = (broad * 4.0 + ribs * 1.5) as i32;
    let violet = a.hash & 6 == 2 || step <= 4 && broad < -0.5;
    (p.cap, p.biome) = if (palace && extent <= 18) || (!small && open < 0.1 && dx.abs().min(dz.abs()) == 0) {
        (id::MARBLE_TILE, Biome::Highlands)
    } else if small && a.y > LANDING + 60 {
        (id::SNOW_SWARD, Biome::Frostfell)
    } else if violet {
        (id::DUSK_SWARD, Biome::Duskwood)
    } else {
        (id::TEAL_SWARD, Biome::Highlands)
    };
    p
}

pub(super) fn tree(seed: u32, x: i32, z: i32, p: Profile, hash: u32) -> Option<Tree> {
    let a = island(seed, (x + CELL / 2).div_euclid(CELL), (z - OFFSET + CELL / 2).div_euclid(CELL));
    let (dx, dz) = ((x - a.x).abs(), (z - a.z).abs());
    if dx.min(dz) < 8 || dx.max(dz) <= 12 || (x.abs() <= 13 && z.abs() <= 10) || hash >> 5 & 3 < 2 {
        return None;
    }
    Some(match p.biome {
        Biome::Duskwood => Tree::Dusk,
        Biome::Frostfell => Tree::Rime,
        _ if hash & 6 == 0 => Tree::Dusk,
        _ => Tree::Lantern,
    })
}

#[inline]
pub(super) fn paint(p: Profile, seed: u32, x: i32, z: i32, step: i32, mut put: impl FnMut(i32, u16)) {
    if p.top > p.bottom {
        let h = mix(x, 101, z, seed);
        let vein = mix(x.div_euclid(3), 15, z.div_euclid(3), seed);
        let tip = if vein & 2 == 0 { id::CRYSTAL_CYAN } else { id::CRYSTAL_ROSE };
        for y in (p.bottom..p.top - 1).step_by(step as usize) {
            let from_root = y - p.bottom;
            // Choose a single bed by its centre, not by the phase of
            // the lowest root. Thin seams should never grow to 8 m wide.
            let band = (y.div_euclid(step) * step + step / 2 + p.strata).rem_euclid(14);
            let block = if p.top - y <= 3 {
                id::LOAM
            } else if step <= 2 && from_root <= 2 && vein & 56 == 0 {
                tip
            } else if from_root == 3 && vein & 0x7C == 0 {
                id::FELLSPAR_SEAM
            } else if step <= 4 && band < 3 {
                id::MARBLE
            } else if from_root < 5 || step <= 4 && band > 10 {
                id::FELLSTONE
            } else {
                id::CHALK
            };
            put(y, block);
        }
        put(p.top - 1, p.cap);
        if step == 1 {
            if h & 31 == 0 {
                for k in 1..=1 + (h >> 8 & 3) as i32 {
                    put(p.bottom - k, id::HANGING_VINE);
                }
            }
            if p.bridge.is_none() && p.cap != id::MARBLE_TILE && (x.abs() > 5 || z.abs() > 5) {
                let b = match h >> 8 & 63 {
                    0..=3 => id::SKYFLAX,
                    4 => id::DUSKBELL,
                    5 => id::BRAMBLEBERRY,
                    6..=19 if p.cap == id::DUSK_SWARD => id::DUSK_GRASS,
                    6..=19 if p.cap == id::SNOW_SWARD => id::FROST_TUFT,
                    6..=19 => id::TEAL_GRASS,
                    _ => return,
                };
                put(p.top, b);
            }
        }
    }
    let Some(b) = p.bridge else { return };
    let deck = b.deck(0);
    let d = b.along.min(b.length - b.along);
    let edge = b.side.abs() == 2;
    let board = if d % 6 == 0 || edge { id::DUSK_PLANK } else { id::LANTERN_PLANK };
    if d % 6 == 0 {
        put(deck - 2, id::DUSK_LOG);
    }
    put(deck - 1, board);
    if !edge || step > 2 {
        // Half-steps smooth the rising planks in either direction.
        if step == 1 && deck < b.deck(-1).max(b.deck(1)) {
            put(deck, reg().slab_of(board).unwrap());
        }
        return;
    }
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    put(deck, rail);
    // Two parabolic cables link the towers. The deck sags less than the
    // cables; vertical hangers carry each sixth beam.
    let cable = |delta: i32| {
        let q = (b.length - 2 * (b.along + delta)) as f32 / (b.length - 22) as f32;
        b.deck(delta) + 2 + (5.0 * q * q).round() as i32
    };
    if (10..=11).contains(&d) {
        for k in 0..=8 {
            put(
                deck + k,
                match k {
                    0 | 5 | 7 => id::COPPER_PATINA,
                    6 => id::CRYSTAL_CYAN,
                    8 => id::MARBLE_POLISHED,
                    _ => id::MARBLE_TILE,
                },
            );
        }
    } else if d >= 12 {
        let (a, b) = (cable(0), cable(-1));
        let from = if d % 6 == 0 { deck + 1 } else { a.min(b) };
        for y in from..=a.max(b) {
            put(y, rail);
        }
        if d % 12 == 0 {
            put(deck - 3, id::LANTERN_CYAN);
        }
    } else if d == 2 {
        put(deck + 1, id::LANTERN_WARM);
    }
}
