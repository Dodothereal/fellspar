//! Moonwake's palace in Skyreach. Local +X faces the landing. The four
//! processional ways meet in an open court. Only the bell breaks the axis.

mod galleries;
mod lunar;
mod towers;

use crate::block::{id, reg};
use crate::noise::mix;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn build(hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    let h = mix(17, 433, 91, hash);
    for x in -18..=18 {
        for z in -18..=18 {
            put(x, -1, z, pavement(x, z));
        }
    }
    put(13, 0, 0, id::VIGIL_BELL);
    put(14, 0, 4, id::COFFER);
    put(16, 0, 4, id::ANVIL);

    for side in [-1, 1] {
        let mut wing = |x, y, z: i32, b| put(x, y, side * z, b);
        forecourt(&mut wing, side, h);
        galleries::build(&mut wing, side, h);
        towers::build(&mut wing, side, h);
    }
    lunar::build(put, h);
}

// One tidecrystal lights the middle at night. Keep all other highlights
// outside the field of play, leaving a low-contrast eight-point compass.
fn pavement(x: i32, z: i32) -> u16 {
    let (a, b) = (x.abs(), z.abs());
    let (u, v) = (a.max(b), a.min(b));
    let r = x * x + z * z;
    if r <= 121 {
        return match r {
            0 => id::CRYSTAL_CYAN,
            1..=4 => id::FELT_INDIGO,
            5..=85 if u + 4 * v <= 9 || u - v <= 1 && u <= 5 => id::DARKFELL,
            5..=85 if (33..=45).contains(&r) => id::BASALT_BRICK,
            94..=110 if v == 0 || u == v => id::FELT_INDIGO,
            94..=110 => id::BASALT_PILLAR,
            _ => id::DARK_BRICK,
        };
    }
    if v <= 2 {
        return match (x, b) {
            (13, 0) => id::SUNMETAL_PLATE,
            (12 | 14, 0) | (13, 1) => id::COPPER_PLATE,
            _ if v == 2 => id::COPPER_PATINA,
            _ if u == 12 || u == 17 => id::AZURE_TILE,
            _ if v == 0 && u == 15 => id::SUNBELL_MOSAIC,
            _ => id::MARBLE_TILE,
        };
    }
    if r <= 154 {
        return if v == 5 || v == 8 {
            id::CRYSTAL_CYAN
        } else {
            id::VERDIGRIS
        };
    }
    match (x, b) {
        (14 | 16, 4) => id::WICKLIGHT,
        (-16, 5 | 7 | 9) => {
            let voices = if z > 0 {
                [id::COPPER_PLATE, id::GLASS_TEAL, id::DUSK_PLANK]
            } else {
                [id::BASALT_PILLAR, id::FELT_INDIGO, id::GLOWMOSS]
            };
            voices[((b - 5) / 2) as usize]
        }
        (-17..=-13, 5..=9) => id::FELT_INDIGO,
        (12..=17, 6..=10) => id::VERDIGRIS,
        (_, 12 | 18) | (-12 | -18, _) => id::BASALT_BRICK,
        _ if (u + v) % 8 == 0 => id::FELL_CARVED,
        _ => id::FELL_TILE,
    }
}

fn post(put: &mut Put<'_>, x: i32, z: i32, base: i32, top: i32, b: u16) {
    for y in base..=top {
        put(x, y, z, b);
    }
}

// Forked fins curl away from the bell. The taller fins turn into canopies
// above the smith's bench and the navigator's desk on the other side.
fn forecourt(put: &mut Put<'_>, side: i32, h: u32) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    let (jewel, light, glass) = if side > 0 {
        (id::CRYSTAL_ROSE, id::LANTERN_ROSE, id::GLASS_ROSE)
    } else {
        (id::CRYSTAL_CYAN, id::LANTERN_CYAN, id::GLASS_TEAL)
    };
    for (z, low, high) in [
        (3, 0, 3),
        (4, 2, 5),
        (5, 3, 7),
        (6, 5, 9),
        (7, 7, 11),
        (8, 10, 12),
    ] {
        for y in low..=high {
            let b = if y == high {
                id::SUNMETAL_PLATE
            } else if y == low {
                id::AZURE_TILE
            } else {
                id::MARBLE_POLISHED
            };
            put(12, y, z, b);
        }
        put(
            13,
            high - 1,
            z,
            if z == 4 || z == 7 {
                jewel
            } else {
                id::VERDIGRIS
            },
        );
    }
    put(13, 0, 3, id::BASALT_PILLAR);
    put(13, 1, 3, light);
    put(12, 0, 4, id::SUNMETAL_PLATE);
    put(12, 1, 4, id::GLASS_TEAL);
    put(12, 13, 8, jewel);
    if side < 0 {
        put(14, 0, 4, id::BOOKSHELF);
        put(15, 0, 4, id::PARQUET);
        put(16, 0, 4, id::WORKBENCH);
        put(15, 1, 4, light);
    }
    // A fan of translucent ribs shades the supplies without roofing over
    // the approach. The rear wall is a stack of coloured glass ingots.
    for x in 14..=17 {
        for z in 3..=5 {
            let top = 5 + (z - 3) / 2;
            let block = if x == 17 || z == 5 {
                id::COPPER_PATINA
            } else {
                glass
            };
            put(x, top, z, block);
            if z == 5 {
                put(x, top - 1, z, id::MARBLE_POLISHED);
            }
        }
        if x == 17 {
            post(put, x, 5, 0, 4, id::BASALT_PILLAR);
            put(x, 0, 3, id::MARBLE_TILE);
            put(x, 1, 3, id::LANTERN_WARM);
        } else {
            put(x, 0, 5, id::DARK_BRICK);
            put(x, 1, 5, if x == 15 { jewel } else { glass });
            put(x, 2, 5, id::SUNMETAL_PLATE);
            if x == 14 {
                post(put, x, 5, 3, 4, id::MARBLE_TILE);
            }
        }
    }
    put(13, 5, 4, id::SUNMETAL_PLATE);

    // Glass-lined dry basins catch the fallen stars. The glow comes from
    // within the water-coloured crystal, never a fluid source in Skyreach.
    let lift = ((h >> 8) % 3) as i32;
    for x in 12i32..=17 {
        for z in 6i32..=10 {
            let d = (x - 15).abs() + (z - 8).abs();
            let edge = x == 12 || x == 17 || z == 6 || z == 10;
            if edge {
                let b = if d == 4 {
                    id::COPPER_PATINA
                } else {
                    reg().slab_of(id::MARBLE_TILE).unwrap()
                };
                put(x, 0, z, b);
            } else {
                put(x, 0, z, if d == 0 { jewel } else { id::GLASS_TEAL });
                if d == 0 {
                    post(put, x, z, 1, 3 + lift, glass);
                    put(x, 4 + lift, z, jewel);
                    put(x, 5 + lift, z, rail);
                    put(x, 6 + lift, z, light);
                } else if d == 1 {
                    put(x, 1, z, id::CRYSTAL_SPRIG);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
