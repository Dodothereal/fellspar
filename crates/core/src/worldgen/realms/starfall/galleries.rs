//! Two flights with a broad landing over the north or south gate. A narrow
//! gallery behind the second flight leads back under its final three steps.

use super::{Put, post};
use crate::block::{id, reg};
use crate::noise::mix;

pub(super) fn build(put: &mut Put<'_>, side: i32, h: u32) {
    let light = if side > 0 {
        id::LANTERN_ROSE
    } else {
        id::LANTERN_CYAN
    };
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();

    // A continuous floor above the cloister. Six blocks of rise on each
    // side of the landing, so neither flight cuts the ground-level exits.
    for x in -18..=3 {
        for z in 12..=18 {
            let b = match (x, z) {
                (-10, 16) if side > 0 => id::GLASS_TEAL,
                (-10, 16) => id::DUSK_PLANK,
                (-18 | 3, _) | (_, 12 | 18) => id::VERDIGRIS,
                (-17..=-12, 13..=17) => id::PARQUET,
                (_, 13 | 14) => id::MARBLE_TILE,
                _ => id::AZURE_TILE,
            };
            put(x, 5, z, b);
        }
    }
    for z in [12, 18] {
        for x in [-18, -12, -8, -3, 3] {
            put(x, 0, z, id::DARK_BRICK);
            post(put, x, z, 1, 3, id::MARBLE_POLISHED);
            put(x, 4, z, id::SUNMETAL_PLATE);
        }
        // Elbow brackets and pendants stop short of the five-wide aisle.
        for x in [-17, -13, -11, -9, -7, -4] {
            put(x, 4, z, id::DARK_BRICK);
        }
        for x in [-15, -10, -5] {
            put(x, 4, z, rail);
            put(x, 3, z, light);
        }
    }
    for base in [0, 6] {
        let start = if base == 0 { 15 } else { -4 };
        let slab = reg().slab_of(id::MARBLE_TILE).unwrap();
        for step in 0..12 {
            let x = start - step;
            let y = base + step / 2;
            let under = if x <= -13 { 9 } else { base };
            for z in 13..=14 {
                // A slab alternating with a full-width tread lets Wander
                // walk the twenty-four risers without jumping.
                post(put, x, z, under, y - 1, id::BASALT_BRICK);
                put(x, y, z, if step % 2 == 0 { slab } else { id::MARBLE_TILE });
            }
            for z in [12, 15] {
                let foot = if z == 12 { base } else { under };
                post(put, x, z, foot, y - 1, id::DARK_BRICK);
                put(
                    x,
                    y,
                    z,
                    id::VERDIGRIS,
                );
                put(x, y + 1, z, if step % 4 == 0 { light } else { rail });
            }
        }
    }
    for x in -3..=3 {
        for z in [12, 18] {
            put(
                x,
                6,
                z,
                if x == 0 {
                    id::CRYSTAL_CYAN
                } else if x.abs() == 3 {
                    id::BASALT_PILLAR
                } else {
                    rail
                },
            );
        }
    }
    for z in 15..=17 {
        put(3, 6, z, rail);
    }
    // Turn the stair around the outside of the moon, at the same height
    // as the west bridge. The corner tower occupies the workshop ceiling.
    for x in -18..=-13 {
        for z in 12..=18 {
            if x > -16 && z < 16 {
                continue;
            }
            let edge = x == -18 || z == 18 || z >= 15 && x == -16;
            put(x, 11, z, if edge { id::VERDIGRIS } else { id::MARBLE_TILE });
            if edge {
                put(x, 12, z, if z == 12 { light } else { rail });
            }
        }
    }
    side_room(put, side, light);
    hanging_garden(put, side, mix(side, 42, 18, h));
    balconies(put, side);
}

fn side_room(put: &mut Put<'_>, side: i32, light: u16) {
    let rail = reg().fence_of(id::MARBLE_TILE).unwrap();
    // Two bays of open arcade lead to an offset door in a bookcase.
    // Treading on the threshold sounds a different voice in each wing.
    for x in -17..=-4 {
        if x == -10 {
            put(x, 6, 18, id::LAMP);
            put(x, 6, 17, id::TREADLE);
            put(x, 6, 16, id::CHIME);
        } else if x <= -9 {
            put(x, 6, 18, id::BASALT_PILLAR);
        } else {
            put(x, 6, 18, rail);
        }
        if x <= -9 {
            let b = if side > 0 {
                id::GLASS_ROSE
            } else {
                id::GLASS_TEAL
            };
            for y in 7..=10 {
                put(
                    x,
                    y,
                    18,
                    if x % 4 == 0 || y == 10 {
                        id::DARK_BRICK
                    } else {
                        b
                    },
                );
            }
        }
        if (-12..=-9).contains(&x) {
            for z in 16..=18 {
                put(
                    x,
                    11,
                    z,
                    if z == 17 {
                        id::LATTICE_GLASS
                    } else {
                        id::VERDIGRIS
                    },
                );
            }
        }
    }
    post(put, -9, 16, 6, 9, id::BOOKSHELF);
    put(-9, 10, 16, id::WICKLIGHT);
    put(-9, 10, 17, id::SUNMETAL_PLATE);
    for z in 12..=18 {
        let window = if z == 14 || z == 16 {
            id::LATTICE_GLASS
        } else {
            id::DARK_BRICK
        };
        put(-18, 6, z, id::DARK_BRICK);
        post(put, -18, z, 7, 9, window);
        put(-18, 10, z, id::VERDIGRIS);
    }
    for x in [-17, -16] {
        put(x, 6, 12, id::DARK_BRICK);
        post(
            put,
            x,
            12,
            7,
            10,
            if x == -16 {
                id::GLASS_TEAL
            } else {
                id::DARK_BRICK
            },
        );
    }
    put(-16, 6, 13, id::WOVEN_RUSHES);
    put(-16, 7, 13, light);
    put(-17, 6, 13, id::BOOKSHELF);
    put(-17, 7, 13, id::BOOKSHELF);
    put(-17, 8, 13, id::WICKLIGHT);
    if side > 0 {
        // Mantle weaver's workroom. Three live stations share one aisle.
        put(-17, 6, 14, id::LOOM);
        put(-17, 6, 15, id::KILN);
        put(-17, 6, 16, id::WORKBENCH);
        put(-13, 6, 13, id::FELT_INDIGO);
        put(-13, 7, 13, id::FELT_TEAL);
        put(-14, 6, 13, id::FELT_WHITE);
    } else {
        // The opposite door opens onto the keeper's chart room.
        for z in 14..=16 {
            put(-17, 6, z, if z == 15 { id::PARQUET } else { id::BOOKSHELF });
        }
        put(-17, 7, 15, id::LANTERN_CYAN);
        put(-13, 6, 13, id::DUSK_PLANK);
        put(-13, 7, 13, id::LANTERN_ROSE);
        put(-14, 6, 13, id::BEDROLL);
    }
    put(-12, 6, 16, id::DUSK_PLANK);
    put(-12, 7, 16, light);
}

fn hanging_garden(put: &mut Put<'_>, side: i32, h: u32) {
    let leaf = if side > 0 {
        id::PLUM_LEAF
    } else {
        id::SILVER_LEAF
    };
    let seat = reg().slab_of(id::DUSK_PLANK).unwrap();
    for x in -16..=-5 {
        for z in [13, 17] {
            let b = match x {
                -14 | -7 => id::DUSK_LOG,
                -11..=-9 => seat,
                _ => id::GLOWMOSS,
            };
            put(x, 0, z, b);
            if b == id::GLOWMOSS {
                put(x, 1, z, if z == 13 { id::SKYFLAX } else { id::DUSKBELL });
            }
            if b == id::DUSK_LOG {
                post(put, x, z, 1, 3, id::DUSK_LOG);
                for dx in -1..=1 {
                    put(x + dx, 4, z, leaf);
                    put(x + dx, 4, 15 + (z - 15) / 2, id::WILLOW_LEAF);
                    if dx != 0 {
                        put(x + dx, 3, z, id::HANGING_VINE);
                    }
                }
            }
        }
    }
    // The lower balconies trail down the outside of the first flight.
    // Small pots in the gaps between branches are harvestable.
    for x in 5..=15 {
        let bed = 1 + (15 - x) / 3;
        let drupe = mix(x, 7, side, h);
        put(x, bed, 16, id::COPPER_PATINA);
        put(x, bed, 17, id::MOSS_SWARD);
        put(
            x,
            bed + 1,
            17,
            match drupe % 4 {
                0 => id::BRAMBLEBERRY,
                1 => id::STARFLOWER,
                _ => leaf,
            },
        );
        if x % 3 == 0 {
            post(put, x, 17, 0, bed - 1, id::MARBLE_TILE);
        } else {
            post(
                put,
                x,
                17,
                bed - 1 - (drupe % bed as u32) as i32,
                bed - 1,
                id::HANGING_VINE,
            );
        }
    }
}

// From the ring the two stair flights read as terraces. Flowering pots
// follow the low flight, with a much larger tree spilling over the high one.
fn balconies(put: &mut Put<'_>, side: i32) {
    let (leaf, bloom, gem) = if side > 0 {
        (id::PLUM_LEAF, id::BLOSSOM_LEAF, id::CRYSTAL_ROSE)
    } else {
        (id::WILLOW_LEAF, id::SILVER_LEAF, id::CRYSTAL_CYAN)
    };
    for x in 5..=10 {
        let y = (10 - x) / 2;
        post(put, x, 11, 0, y - 1, id::FELL_CARVED);
        put(x, y, 11, if x == 5 || x == 10 { gem } else { id::GLOWMOSS });
        put(
            x,
            y + 1,
            11,
            if x % 2 == 0 {
                id::SKYFLAX
            } else {
                id::DUSKBELL
            },
        );
    }
    for x in -11..=-7 {
        put(x, 6, 11, if x == -9 { gem } else { id::COPPER_PATINA });
        put(x, 7, 11, id::MOSS_SWARD);
        if x != -9 {
            put(x, 8, 11, if x % 2 == 0 { leaf } else { id::STARFLOWER });
            let drop = if x % 2 == 0 { 3 } else { 1 };
            post(put, x, 11, 6 - drop, 5, id::HANGING_VINE);
        }
    }
    post(put, -9, 11, 8, 10, id::DUSK_LOG);
    put(-9, 10, 10, id::DUSK_ROOT);
    put(-10, 10, 10, id::DUSK_ROOT);
    put(-8, 10, 11, id::DUSK_ROOT);
    for x in -11i32..=-7 {
        for z in 8i32..=11 {
            let d = (x + 9).pow(2) + (z - 10).pow(2);
            if d > 5 || x * x + z * z < 144 {
                continue;
            }
            put(x, 11, z, if d <= 2 { bloom } else { leaf });
            if d <= 2 {
                put(x, 12, z, bloom);
            } else if z < 11 {
                post(put, x, z, 7 + d % 3, 10, id::HANGING_VINE);
            }
        }
    }
    put(-9, 13, 10, bloom);
}
