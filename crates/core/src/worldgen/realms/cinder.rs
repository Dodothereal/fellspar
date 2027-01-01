//! Cinderdeep. Flooded faults divide shelves of dark volcanic rock. Tall
//! fluted vents break the skyline and expose a second, mineral-rich landscape
//! of chambers in their sides.

use super::{Biome, Bridge, Generator, Landmark, Profile, Site, noise};
use crate::block::{id, reg};
use crate::chunk::Y_MIN;
use crate::noise::{mix, smooth};
use crate::worldgen::flora::{self, Tree};
use crate::worldgen::ruins::{self, Ruin};

pub(super) const CELL: i32 = 240;
pub(super) const OFFSET: i32 = -72;
/// Full columns prefill all rock below the first band in one contiguous pass.
pub(in crate::worldgen) const STRATA_BASE: i32 = -25;
const LANDING: i32 = 18;
pub(super) const MINE: Site = Site { x: 34, y: LANDING, z: 8, hash: 31, kind: Landmark::Mine };
const WORKS_X: i32 = -84;
const ROAD_Z: i32 = MINE.z;
const WEST: i32 = -58;
const EAST: i32 = -10;
const RAIL: i32 = 3;

pub(super) fn ironworks(seed: u32) -> ruins::Site {
    ruins::Site { x: WORKS_X, y: LANDING, z: ROAD_Z, hash: mix(WORKS_X, 83, ROAD_Z, seed), kind: Ruin::Ironworks }
}

fn foundation(x: i32, z: i32) -> bool {
    (x - WORKS_X).abs().max((z - ROAD_Z).abs()) <= Ruin::Ironworks.radius()
}

pub(super) fn site(seed: u32, i: i32, j: i32) -> Option<Site> {
    let hash = mix(i, 41, j, seed);
    if i == 0 && j == 0 {
        return Some(Site { x: 0, y: LANDING, z: OFFSET, hash, kind: Landmark::Foundry });
    }
    if hash & 3 == 0 {
        return None;
    }
    let x = i * CELL + (hash >> 3 & 127) as i32 - 63;
    let z = j * CELL + OFFSET + (hash >> 11 & 127) as i32 - 63;
    let kind = if hash & 12 == 0 { Landmark::Foundry } else { Landmark::Kilns };
    Some(Site { x, z, y: 12 + (hash >> 20 & 15) as i32, hash, kind })
}

/// Crown height and an exposed seam of liquid rock on the sunward face.
fn vent(dx: i32, dz: i32, radius: f32, height: f32, ribs: f32) -> (f32, bool) {
    let lava = (-1..=0).contains(&dx) && dz >= 0 && dz <= radius as i32;
    let v = if lava { (dz - 1).max(0) } else { dz };
    let dist = ((dx * dx + v * v) as f32).sqrt();
    let t = (1.0 - dist / radius).clamp(0.0, 1.0);
    // Flat-topped bundles of basalt columns, with a much steeper outer wall.
    let cut = if lava { 0.0 } else { (ribs * 3.0).round() * 2.4 };
    let y = -6.0 + smooth(0.0, 0.23, t) * (height * (0.50 + 0.5 * t) + cut);
    (y, lava)
}

/// Some vents collapse into lava-filled bowls. Others leave only a broken
/// cluster of fluted plugs. All three profiles fit inside the same cell.
fn volcano(m: u32, dx: i32, dz: i32, ribs: f32, rough: f32) -> (f32, bool) {
    let (u, v) = match m >> 24 & 3 {
        0 => (dx, dz),
        1 => (dz, -dx),
        2 => (-dx, -dz),
        _ => (-dz, dx),
    };
    let high = 48.0 + (m >> 18 & 63) as f32;
    match m & 7 {
        1 | 2 => vent(u, v, 12.0 + (m >> 13 & 11) as f32, high, ribs),
        3 | 4 => {
            let d = ((u * u + v * v) as f32).sqrt() + rough * 2.0 + ribs;
            let pool = 25.0 + (m >> 12 & 31) as f32;
            if d < 6.0 {
                (pool, true)
            } else {
                let wall = pool + 5.0 + (ribs + rough) * 4.0;
                (-6.0 + (wall + 6.0) * smooth(23.0, 9.0, d), false)
            }
        }
        _ => {
            let mut height = -6.0f32;
            for (x, z, r, h) in [(-7, 0, 13.0, 0.81), (4, 6, 9.0, 0.56), (7, -6, 7.0, 1.0)] {
                let d = (((u - x).pow(2) + (v - z).pow(2)) as f32).sqrt() + rough * 2.1;
                let shoulder = smooth(r, 0.60 * r, d);
                height = height.max(-6.0 + shoulder * (h * high + (ribs * 3.0).round() * 2.0));
            }
            (height, false)
        }
    }
}

pub(super) fn sample(seed: u32, x: i32, z: i32, step: i32, vigils: bool) -> Profile {
    let broad = noise(seed, x, z, 102);
    let folds = noise(seed, x, z, 37);
    let rough = noise(seed, x, z, 11);
    let ribs = noise(seed, x, z, 4);
    let plate = broad * 0.56 + folds * 0.29 + rough * 0.15;
    let fault = (noise(seed ^ 291, x, z, 85) + 0.24 * folds + 0.055 * rough).abs();
    let rim = smooth(-0.31, -0.07, plate) * smooth(0.065, 0.19, fault);
    let shelf = 14.0 + 13.0 * smooth(0.03, 0.16, plate) + 17.0 * smooth(0.24, 0.36, plate);
    let mut h = -5.0 + 1.7 * rough + rim * (shelf + 4.0 * rough + ribs);
    let mut cascade = false;
    let mut bridge = None;

    // The first bay has a high bank, a sheltered landing and a long, clear
    // sightline down the viaduct. Beyond it the faults set their own course.
    if x.abs() < 100 && (-113..54).contains(&z) {
        let w = smooth(100.0, 48.0, x.abs() as f32) * smooth(-113.0, -68.0, z as f32) * smooth(54.0, 16.0, z as f32);
        let channel = ((z + 34) as f32 + 3.0 * folds + 2.5 * rough).abs();
        let bank = smooth(17.0, 26.0, channel);
        let bay = -5.5 + rough + bank * (23.5 + 2.5 * rough + 1.4 * ribs);
        h += (bay - h) * w;
        // The viaduct straddles x=0. Retain one board even where the
        // centres of eight-block voxels fall beyond both railings.
        let side = if step == 8 && x == step / 2 { 0 } else { x };
        if side.abs() <= 2 && (-62..=-6).contains(&z) {
            bridge = Some(Bridge { from: LANDING, to: LANDING, side, along: -z - 6, length: 56, sag: 0 });
            h = h.min((LANDING - 1) as f32);
        }
        // The entry to the rose geode is level with the landing. The first
        // part of the trail is outdoors, the last part inside a vaulted hall.
        let d = (((x - 34) as f32 * 0.82).powi(2) + ((z - 8) as f32).powi(2)).sqrt();
        let path = x.clamp(0, 34);
        let trail = (((x - path) as f32).powi(2) + ((z - 8) as f32).powi(2)).sqrt();
        h += (LANDING as f32 - h) * smooth(9.0, 3.0, trail);
        h += (LANDING as f32 - h) * smooth(13.0, 6.0, x.abs().max(z.abs()) as f32);
        let cliff = smooth(19.0, 10.0, d + rough * 1.8);
        h += (44.0 + 6.0 * rough + ribs * 3.0 - h) * cliff;
        if (8..=34).contains(&x) && (z - 8).abs() <= 4 && h < 31.0 {
            h = LANDING as f32;
        }
    }

    let mut add = |(v, lava)| {
        if v > h {
            h = v;
            cascade = lava;
        }
    };
    if x.abs() < 88 && (-115..65).contains(&z) {
        for (u, v, r, high) in
            [(-26, -48, 14.0, 66.0), (-41, -52, 9.0, 43.0), (35, -61, 16.0, 58.0), (23, -35, 7.0, 27.0), (-58, -82, 20.0, 88.0)]
        {
            add(vent(x - u, z - v, r, high, ribs));
        }
    } else {
        const PITCH: i32 = 68;
        let (i, j) = (x.div_euclid(PITCH), z.div_euclid(PITCH));
        let m = mix(i, 321, j, seed);
        let cx = i * PITCH + 26 + (m >> 5 & 15) as i32;
        let cz = j * PITCH + 26 + (m >> 9 & 15) as i32;
        if m & 7 != 0 && m & 7 != 7 && (cx.abs() >= 112 || !(-139..89).contains(&cz)) {
            add(volcano(m, x - cx, z - cz, ribs, rough));
        }
    }

    let (i, j) = ((x + CELL / 2).div_euclid(CELL), (z - OFFSET + CELL / 2).div_euclid(CELL));
    if let Some(s) = site(seed, i, j) {
        let d = (((x - s.x).pow(2) + (z - s.z).pow(2)) as f32).sqrt();
        let w = smooth(30.0, 12.0, d + 2.0 * rough);
        if w > 0.0 {
            h += w * (s.y as f32 - h);
            cascade = false;
        }
        if d <= 12.0 {
            h = s.y as f32;
        }
    }
    let top = if h < 0.5 { (h.round() as i32).min(-1) } else { h.round() as i32 };
    let hash = mix(x, 29, z, seed);
    let (cap, biome) = if cascade && top > 0 {
        (id::EMBERFLOW, Biome::River)
    } else if bridge.is_some() {
        (id::BASALT_BRICK, Biome::Stairlands)
    } else if top < 0 {
        (id::BASALT, Biome::River)
    } else if top > 35 {
        (if ribs > 0.4 { id::DARKFELL } else { id::BASALT }, Biome::Crags)
    } else if folds > 0.22 && rough > -0.35 {
        (id::EMBER_SWARD, Biome::Emberfall)
    } else {
        let stone = match (rough * 10.0) as i32 + (hash & 3) as i32 {
            ..=-5 => id::DARKFELL,
            1 if ribs > 0.55 || top < 4 => id::CINDERROCK,
            7.. if hash & 12 == 0 => id::CINDERROCK,
            _ => id::BASALT,
        };
        (stone, Biome::Stairlands)
    };
    let mut p = Profile { top, bottom: Y_MIN, biome, cap, strata: (folds * 3.0 + rough * 1.8) as i32, bridge };
    if vigils && (WORKS_X - 44..=2).contains(&x) && (z - ROAD_Z).abs() <= 44 {
        grade(&mut p, x, z, step, rough, ribs);
    }
    p
}

/// A broad pedestal of ash and fluted rock with a channel to the east.
/// Carve the fault independently from the bridge so the map shows a road
/// and the view from below shows four open arches over the ember sea.
fn grade(p: &mut Profile, x: i32, z: i32, step: i32, rough: f32, ribs: f32) {
    if foundation(x, z) {
        p.top = LANDING;
        p.cap = id::BASALT_BRICK;
        p.biome = Biome::Stairlands;
        return;
    }

    let side = z - ROAD_Z;
    let (a, b) = ((x - WORKS_X).abs(), side.abs());
    // Clip only the outer corners. Keep a shoulder beyond every wall.
    let edge = a.max(b) as f32 + 0.25 * (a.min(b) - 14).max(0) as f32;
    let cut = edge + (rough * 2.7 + ribs) * smooth(24.0, 31.0, edge);
    let apron = smooth(40.0, 33.0, cut);
    let coast = smooth(25.0, 31.0, cut);
    let channel = smooth(-62.0, -53.0, x as f32) * smooth(-6.0, -17.0, x as f32)
        * smooth(22.0, 12.0, b as f32 + 3.0 * rough + 1.5 * ribs);
    if apron > 0.0 || channel > 0.0 {
        let bed = -6.0 + rough * 2.0;
        let cliff = LANDING as f32 + coast * (bed - LANDING as f32);
        let bank = p.top as f32 + apron * (cliff - p.top as f32);
        let top = (bank + channel * (bed - bank)).round() as i32;
        p.top = if top == 0 { -1 } else { top };
        (p.cap, p.biome) = if p.top < 0 {
            (id::BASALT, Biome::River)
        } else {
            let cap = if ribs > 0.5 {
                id::CINDERROCK
            } else if rough < -0.15 {
                id::SHALE
            } else {
                id::ASH_SWARD
            };
            (cap, Biome::Stairlands)
        };
    }

    // L3 samples fall four blocks to either side of the centre line.
    // Retain one strip, including both abutments. Ordinary terrain rounds
    // down to y=16 here, leaving a gap against the y=17 deck and paving.
    let side = if step == 8 && side == 4 { 0 } else { side };
    if side.abs() > RAIL || x <= WORKS_X || step > 8 {
        return;
    }
    p.biome = Biome::Stairlands;
    if (WEST..=EAST).contains(&x) || step == 8 && x < 0 {
        p.top = p.top.min(LANDING - 2);
        p.cap = id::BASALT;
        let along = EAST - x.clamp(WEST, EAST);
        p.bridge = Some(Bridge { from: LANDING, to: LANDING, side, along, length: EAST - WEST, sag: 0 });
    } else {
        // The elbow at the arrival compass and the last three blocks up
        // to the ironworks are solid ground, flush with the bridge deck.
        p.top = LANDING;
        p.cap = paving(EAST - x, side.abs());
    }
}

// A copper chevron points west in each bay and on the turn off the
// arrival compass. Five full blocks of paving fit between the rails.
fn paving(along: i32, side: i32) -> u16 {
    let phase = along.rem_euclid(12);
    match (side, phase) {
        (RAIL, 0) => id::IRON_PLATE,
        (RAIL, _) => id::VERDIGRIS,
        (_, 0) => id::BASALT_PILLAR,
        (0, 8) => id::WICKLIGHT,
        _ if phase + side == 8 => id::COPPER_PLATE,
        (2, _) => id::COPPER_PATINA,
        (0, 5..=7) => id::CINDER_BRICK,
        _ => id::BASALT_BRICK,
    }
}

fn causeway(b: Bridge, bed: i32, step: i32, mut put: impl FnMut(i32, u16)) {
    let side = b.side.abs();
    let mut pier = ((b.along + 6) % 12 - 6).abs();
    // At L3 keep the middle pier. Both of its neighbours miss that grid.
    if step == 8 && (b.along - b.length / 2).abs() <= 4 {
        pier = 0;
    }
    let spring = match pier {
        0 | 1 => bed,
        2 => LANDING - 11,
        3 => LANDING - 7,
        4 => LANDING - 5,
        5 => LANDING - 4,
        _ => LANDING - 3,
    };
    for y in spring.max(bed)..LANDING - 1 {
        let block = if side < RAIL {
            id::DARK_BRICK
        } else if pier <= 1 {
            match y {
                1 | 12 | 16 => id::IRON_PLATE,
                2 | 11 => id::COPPER_PLATE,
                5..=8 if pier == 0 => id::CINDERROCK,
                _ => id::BASALT_PILLAR,
            }
        } else if y == spring {
            if pier == 6 { id::WICKLIGHT } else { id::IRON_PLATE }
        } else {
            id::CINDER_BRICK
        };
        put(y, block);
    }
    put(LANDING - 1, paving(b.along, side));
    if side != RAIL || step > 1 {
        return;
    }

    // The amber crowns mark both ends and the midpoint. Shorter teal
    // beacons sit between them, all on the same line as the guard rail.
    let finial: &[u16] = match pier {
        0 if b.along % 24 == 0 => &[
            id::BASALT_PILLAR, id::COPPER_PLATE, id::GLASS_TEAL, id::CRYSTAL_CYAN, id::IRON_PLATE, id::LANTERN_WARM,
        ],
        0 => &[id::BASALT_PILLAR, id::WICKLIGHT, id::VERDIGRIS, id::LANTERN_CYAN],
        1 => &[id::DARK_BRICK, id::COPPER_PATINA],
        _ => &[reg().fence_of(id::DARK_BRICK).unwrap()],
    };
    for (dy, &block) in finial.iter().enumerate() {
        put(LANDING + dy as i32, block);
    }
}

pub(super) fn tree(g: &Generator, x: i32, z: i32, p: Profile, hash: u32) -> Option<Tree> {
    if g.has_vigils() && (WORKS_X..=0).contains(&x) && (z - ROAD_Z).abs() <= RAIL + flora::REACH {
        return None;
    }
    if (x.abs() <= 13 && z.abs() < 84) || ((-5..=44).contains(&x) && (z - 8).abs() < 8) {
        return None;
    }
    let (i, j) = ((x + CELL / 2).div_euclid(CELL), (z - OFFSET + CELL / 2).div_euclid(CELL));
    if site(g.seed, i, j).is_some_and(|s| (x - s.x).abs().max((z - s.z).abs()) < 15) {
        return None;
    }
    match p.cap {
        id::EMBER_SWARD => Some(Tree::Cinder),
        id::DARKFELL if hash & 14 < 6 => Some(Tree::Spire),
        _ => None,
    }
}

/// A pocket with connected floors and clusters of larger crystals growing
/// both up and down. An irregular ceiling opens out of the side of the crag.
fn grotto(g: &Generator, x: i32, z: i32, top: i32, mut put: impl FnMut(i32, u16)) {
    let seed = g.seed;
    let h = mix(x, 127, z, seed);
    let chamber = noise(seed ^ 91, x, z, 22);
    let detail = noise(seed, x, z, 6);
    let geode = (x - 34).abs() < 24 && (z - 8).abs() < 15;
    let mut carve = |floor: i32, roof: i32, lane: bool| {
        if roof - floor < 3 || floor >= top {
            return;
        }
        let roof = roof.min(top);
        let vein = mix(x.div_euclid(3), floor, z.div_euclid(3), seed);
        let ore = match vein >> 6 & 127 {
            0 => id::STARSTEEL_SEAM,
            1..=4 => id::FELLSPAR_SEAM,
            5..=12 => id::SUNMETAL_SEAM,
            _ if detail > 0.16 => id::GLOWMOSS,
            _ => id::DARKFELL,
        };
        put(floor - 1, ore);
        let crystal = if vein & 2 == 0 { id::CRYSTAL_ROSE } else { id::CRYSTAL_CYAN };
        let spike = (1.5 + 5.0 * detail.abs()) as i32 + (h >> 16 & 1) as i32;
        for y in floor..roof {
            let rising = !lane && detail > 0.43 && h & 3 != 0 && y - floor < spike;
            let hanging = detail < -0.36 && y >= floor + 3 && roof < top && roof - y <= spike;
            let b = if rising || hanging {
                crystal
            } else if y == floor && !lane && h & 7 == 0 {
                id::CRYSTAL_SPRIG
            } else if y == floor && h & 15 == 1 {
                id::GLOWCAP
            } else {
                id::AIR
            };
            put(y, b);
        }
    };
    let floor = -53 + (noise(seed, x, z, 57) * 8.0) as i32;
    carve(floor, floor + (8.0 + chamber * 19.0 + detail * 3.0) as i32, false);
    if g.has_vigils() && foundation(x, z) {
        return;
    }
    if geode {
        let d = ((x - 34) as f32 / 15.0).powi(2) + ((z - 8) as f32 / 10.0).powi(2);
        let lane = x <= 34 && (z - 8).abs() <= 3;
        let high = (14.0 * (1.0 - d).max(0.0).sqrt() + detail * 2.5) as i32;
        if top >= 31 {
            carve(LANDING, (LANDING + high.max(if lane { 8 } else { 0 })).min(top - 2), lane);
        }
    } else if top >= 11 && (x.abs() > 10 || z.abs() > 14) {
        let floor = 4 + (chamber * 3.0) as i32;
        let high = (-chamber * 20.0 + 4.0 + detail * 2.5) as i32;
        if floor + high <= top - 2 {
            carve(floor, floor + high, false);
        }
    }
}

#[inline]
pub(super) fn paint(p: Profile, g: &Generator, x: i32, z: i32, step: i32, mut put: impl FnMut(i32, u16)) {
    let seed = g.seed;
    let h = mix(x, 61, z, seed);
    let base = if step == 1 { STRATA_BASE } else { -16 };
    debug_assert!(p.top > STRATA_BASE);
    for y in (base..p.top - 1).step_by(step as usize) {
        let band = (y + p.strata).rem_euclid(17);
        let rock = if y >= 0.max(p.top - 15) && p.cap == id::EMBERFLOW {
            id::EMBERFLOW
        } else if band <= 3 {
            id::DARKFELL
        } else if band == 4 && h & 15 == 0 {
            id::CINDERROCK
        } else if band == 5 && p.strata > 0 {
            id::OCHRESTONE
        } else {
            id::BASALT
        };
        put(y, rock);
    }
    put(p.top - 1, p.cap);
    if p.top < 0 {
        for y in (p.top..0).step_by(step as usize) {
            put(y, id::EMBERFLOW);
        }
    }
    if step == 1 {
        if p.cap != id::EMBERFLOW {
            grotto(g, x, z, p.top, &mut put);
        }
        if p.cap == id::EMBER_SWARD && (x.abs() > 5 || z.abs() > 5) && h & 3 == 0 {
            put(
                p.top,
                match h >> 8 & 15 {
                    0 => id::BRAMBLEBERRY,
                    1..=3 => id::EMBER_POPPY,
                    _ => id::EMBER_GRASS,
                },
            );
        }
    }
    let Some(b) = p.bridge else { return };
    // The foundry viaduct runs north of the landing, the mine road south.
    if z > 0 {
        causeway(b, p.top, step, put);
        return;
    }
    let edge = b.side.abs() == 2;
    let pier = (b.along + 7).rem_euclid(14) - 7;
    let depth = match pier.abs() {
        0 | 1 => LANDING + 2,
        2 => 10,
        3 => 6,
        4 => 4,
        _ => 2,
    };
    for k in (2..=depth).rev() {
        put(LANDING - k, if edge && pier.abs() == 1 { id::BASALT_PILLAR } else { id::DARK_BRICK });
    }
    put(
        LANDING - 1,
        if edge {
            id::CINDER_BRICK
        } else if b.side == 0 && b.along % 7 == 0 {
            id::FELL_CARVED
        } else {
            id::BASALT_BRICK
        },
    );
    if edge && step == 1 {
        if pier == 0 {
            put(LANDING, id::BASALT_PILLAR);
            put(LANDING + 1, id::LANTERN_WARM);
        } else {
            put(LANDING, reg().fence_of(id::DARK_BRICK).unwrap());
        }
    }
}

#[cfg(test)]
mod tests;
