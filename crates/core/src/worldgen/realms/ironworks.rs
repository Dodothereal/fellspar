//! Kilnheart's ironworks. The east road points straight through the bell
//! towards the great hearth. Local y = 0 is the player's standing height.

mod cranes;
mod foundry;
mod quarters;
mod stands;
#[cfg(test)]
mod tests;

use crate::block::id;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn build(hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    for x in -22..=22 {
        for z in -22..=22 {
            put(x, -1, z, paving(x, z, hash));
        }
    }
    put(14, 0, 0, id::VIGIL_BELL);
    put(16, 0, 5, id::COFFER);
    put(18, 0, 5, id::ANVIL);
    for side in [-1, 1] {
        let mut wing = |x, y, z: i32, b| put(x, y, z * side, b);
        quarters::build(&mut wing, side > 0);
        stands::build(
            &mut wing,
            if side > 0 {
                id::FELT_TEAL
            } else {
                id::FELT_RED
            },
        );
        cranes::build(&mut wing, side > 0, crate::noise::mix(4, 17, side, hash));
    }
    stands::catwalk(put);
    foundry::build(put, crate::noise::mix(-15, 31, 0, hash));
}

fn post(put: &mut Put<'_>, x: i32, z: i32, bottom: i32, top: i32, b: u16) {
    for y in bottom..=top {
        put(x, y, z, b);
    }
}

// A pair of crossed hammers seen from the road and the two grandstands.
// The inlay is dark iron and fired brick. Bright copper here would hide the
// orange rings of falling slag.
// The haft runs along a diagonal. The striking faces run across it.
fn paving(x: i32, z: i32, hash: u32) -> u16 {
    let (a, b) = (x.abs(), z.abs());
    let (u, v) = (a.max(b), a.min(b));
    let diagonal = a + b;
    if u <= 12 && diagonal <= 17 {
        return match (u, v) {
            (0, 0) => id::WICKLIGHT,
            (1, 0) => id::SUNMETAL_PLATE,
            (2, 0) | (1, 1) => id::COPPER_PLATE,
            // Rivets mark the eight entry points of a siege wave.
            (9, 0) | (6, 6) => id::IRON_PLATE,
            (12, 0) | (9, 8) => id::CRYSTAL_CYAN,
            (12, 4) | (11, 6) => id::WICKLIGHT,
            (12, _) => id::COPPER_PLATE,
            _ if diagonal == 17 => id::COPPER_PLATE,
            (11, _) => id::CINDER_BRICK,
            _ if diagonal == 16 => id::CINDER_BRICK,
            _ if x < 0 && (9..=12).contains(&diagonal) && u - v <= 5 => match u - v {
                4 | 5 => id::BASALT_PILLAR,
                _ => id::CINDER_BRICK,
            },
            _ if u - v <= 1 && diagonal <= 12 => match diagonal {
                11 | 12 => id::BASALT_PILLAR,
                _ => id::CINDER_BRICK,
            },
            (8..=10, 0) => id::BASALT_PILLAR,
            _ if u > 8 || diagonal > 12 => id::DARK_BRICK,
            _ => id::BASALT_BRICK,
        };
    }

    match (x, b) {
        (14, 0) => id::SUNMETAL_PLATE,
        (13 | 15, 0) | (14, 1) => id::WICKLIGHT,
        (13.., 2) => id::COPPER_PATINA,
        (13.., 0 | 1) if (x + b) % 4 == 1 => id::COPPER_PLATE,
        (13.., 0 | 1) => id::BASALT_PILLAR,
        (16 | 18, 5) => id::IRON_PLATE,
        (14..=20, 4..=7) => id::VERDIGRIS,
        (12..=20, 10..=20) if z < 0 => id::PARQUET,
        (12..=20, 10..=20) => id::FELL_TILE,
        _ if u == 13 && diagonal <= 18 || diagonal == 18 => id::BASALT_PILLAR,
        (-11..=7, 14) if x % 4 == 0 => id::COPPER_PATINA,
        (-11..=7, 14) => id::BASALT_BRICK,
        (9, 11..=20) if b % 3 == 0 => id::COPPER_PLATE,
        (8..=10, 11..=20) => id::FELL_TILE,
        _ if u == 22 => id::DARK_BRICK,
        _ if crate::noise::mix(x, 71, z, hash) & 7 == 0 => id::DARKFELL,
        _ => id::DARK_BRICK,
    }
}
