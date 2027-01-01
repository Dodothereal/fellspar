//! The armoury and mess share the same iron frame. Each has a door off
//! the bell road and another into the stair court. Windows overlook both.

use super::{Put, post};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, armoury: bool) {
    let light = if armoury {
        id::LANTERN_CYAN
    } else {
        id::LANTERN_WARM
    };
    let roof = if armoury {
        id::SLATE_SHINGLE
    } else {
        id::CLAY_ROOF
    };
    stalls(put, armoury, light);
    for x in 11..=21 {
        for z in 9..=21 {
            if x != 11 && x != 21 && z != 9 && z != 21 {
                continue;
            }
            let door = x == 11 && (11..=13).contains(&z) || z == 9 && (12..=14).contains(&x);
            let rib = matches!(x, 11 | 16 | 21) && matches!(z, 9 | 15 | 21);
            for y in 0..=5 {
                if door && y <= 3 {
                    continue;
                }
                let b = match y {
                    0 => id::BASALT_BRICK,
                    5 => id::COPPER_PATINA,
                    4 if door => id::WICKLIGHT,
                    4 => id::BOUND_BEAM,
                    _ if rib => id::BASALT_PILLAR,
                    _ if x == 15 && z == 9 || x == 11 && matches!(z, 10 | 14) => id::COPPER_PLATE,
                    1..=3 if (x + z) % 4 == 0 => id::TIMBER_FRAME,
                    2..=3 if armoury => id::GLASS_TEAL,
                    2..=3 => id::LATTICE_GLASS,
                    _ if armoury => id::CINDER_BRICK,
                    _ => id::CINDER_PLANK,
                };
                put(x, y, z, b);
            }
        }
    }

    // Stepped tiles over a high clerestory. Leave the two header trusses
    // exposed inside, with a chain of lamps hanging from the ridge.
    let chain = reg().fence_of(id::DARK_BRICK).unwrap();
    let tile = reg().slab_of(roof).unwrap();
    for x in 10i32..=22 {
        let d = (x - 16).abs();
        let top = 10 - d / 2;
        for z in 8..=22 {
            let b = match (d, z) {
                (0, _) => id::COPPER_PLATE,
                (_, 8 | 22) | (6, _) => id::COPPER_PATINA,
                (2..=4, 12..=13 | 17..=18) => id::GLASS_AMBER,
                _ if d % 2 == 1 => tile,
                _ => roof,
            };
            put(x, top, z, b);
            if z == 9 || z == 21 {
                for y in 6..top {
                    let b = match (d, y) {
                        (0, 7) => id::CRYSTAL_CYAN,
                        (0, _) | (_, 6) => id::BOUND_BEAM,
                        (1..=2, _) => id::GLASS_AMBER,
                        _ => id::CINDER_BRICK,
                    };
                    put(x, y, z, b);
                }
            } else if d == 5 {
                put(x, 6, z, id::BOUND_BEAM);
                put(
                    x,
                    7,
                    z,
                    if z % 4 == 3 {
                        id::WICKLIGHT
                    } else {
                        id::GLASS_AMBER
                    },
                );
            } else if (z == 11 || z == 19) && d < 5 {
                put(x, 6, z, id::BOUND_BEAM);
                if d == 3 || d == 0 {
                    post(put, x, z, 7, top - 1, chain);
                    put(x, 5, z, chain);
                    put(x, 4, z, id::WICKLIGHT);
                }
            }
        }
    }
    for z in [10, 14] {
        put(10, 0, z, id::BASALT_BRICK);
        put(10, 1, z, light);
        put(10, 4, z, id::COPPER_PLATE);
    }
    // Broad piers, projecting sills and lanterns facing the causeway.
    let sill = reg().slab_of(id::COPPER_PLATE).unwrap();
    for z in 9..=21 {
        put(10, 6, z, id::BOUND_BEAM);
        put(22, 6, z, id::BOUND_BEAM);
        if matches!(z, 9 | 15 | 21) {
            post(put, 22, z, 0, 3, id::BASALT_PILLAR);
            put(22, 4, z, id::COPPER_PLATE);
            put(22, 5, z, id::COPPER_PATINA);
        } else {
            put(22, 1, z, sill);
            if z % 6 == 0 {
                put(22, 3, z, id::COPPER_PATINA);
                put(22, 4, z, light);
            }
        }
    }
    if armoury {
        smithy(put);
    } else {
        mess(put);
    }
}

// Nothing spans the five-wide road. The two rows of lamps frame the bell
// and a copper eyebrow projects over the worktops on either side.
fn stalls(put: &mut Put<'_>, armoury: bool, light: u16) {
    for x in [13, 21] {
        put(x, 0, 3, id::BASALT_PILLAR);
        put(x, 1, 3, id::WICK);
        post(put, x, 4, 0, 1, id::COPPER_PATINA);
        put(x, 2, 4, light);
    }
    for x in 15..=20 {
        for z in 4..=8 {
            let y = if z < 7 { 4 } else { 5 };
            let b = match (x, z) {
                (_, 4 | 8) | (15 | 20, _) => id::COPPER_PLATE,
                (_, 6) => id::WICKLIGHT,
                _ if armoury => id::GLASS_TEAL,
                _ => id::GLASS_AMBER,
            };
            put(x, y, z, b);
            if z == 7 {
                put(x, 4, z, id::BOUND_BEAM);
            }
        }
        if x == 15 || x == 20 {
            post(put, x, 5, 0, 3, id::BOUND_BEAM);
            put(x, 3, 4, id::COPPER_PATINA);
        } else {
            put(
                x,
                3,
                4,
                if x % 2 == 0 {
                    id::FELT_TEAL
                } else {
                    id::FELT_OCHRE
                },
            );
        }
    }
    if armoury {
        // Leave the supply coffer and its anvil open from both sides.
        put(17, 0, 5, id::WORKBENCH);
    } else {
        put(16, 0, 5, id::BOOKSHELF);
        put(17, 0, 5, id::PARQUET);
        put(18, 0, 5, id::LOOM);
    }
    put(19, 0, 5, id::BOUND_BEAM);
    put(19, 1, 5, light);
}

// A copper hood with a hot throat. The fire is sealed into the masonry,
// with ordinary usable kilns below. Both flues vent above the tiled ridge.
fn range(put: &mut Put<'_>, z: i32) {
    for x in 16..=20 {
        if x == 16 || x == 20 {
            post(put, x, z, 0, 3, id::BASALT_PILLAR);
            put(x, 4, z, id::COPPER_PATINA);
        } else {
            put(x, 0, z, if x == 18 { id::CINDER_BRICK } else { id::KILN });
            put(
                x,
                1,
                z,
                if x == 18 {
                    id::WICKLIGHT
                } else {
                    id::CINDERROCK
                },
            );
            put(x, 2, z, id::CINDER_BRICK);
            put(x, 3, z, id::COPPER_PLATE);
            put(x, 4, z, id::IRON_PLATE);
        }
    }
    post(put, 18, z, 5, 12, id::BASALT_BRICK);
    for y in [6, 10, 13] {
        put(18, y, z, id::COPPER_PLATE);
    }
    put(18, 14, z, id::CINDERROCK);
    let lip = reg().slab_of(id::DARK_BRICK).unwrap();
    for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
        put(18 + dx, 13, z + dz, lip);
    }
}

fn smithy(put: &mut Put<'_>) {
    range(put, 10);
    // Two suits on trestles under the high windows, a tool island, a
    // quench trough of blue glass and stock sorted on the back shelves.
    let stand = reg().fence_of(id::DARK_BRICK).unwrap();
    let shoulder = reg().slab_of(id::COPPER_PLATE).unwrap();
    for x in [14, 18] {
        for dx in [-1, 1] {
            put(x + dx, 0, 19, id::DARK_BRICK);
            put(x + dx, 2, 19, shoulder);
        }
        put(x, 0, 19, id::COPPER_PLATE);
        put(x, 1, 19, stand);
        put(
            x,
            2,
            19,
            if x == 14 {
                id::COPPER_PATINA
            } else {
                id::IRON_PLATE
            },
        );
        put(x, 3, 19, id::BASALT_PILLAR);
        put(x, 4, 19, id::FELT_TEAL);
        put(x, 0, 20, id::CINDER_PLANK);
        put(x, 1, 20, id::BOUND_BEAM);
    }
    for (x, b) in [
        (14, id::ANVIL),
        (15, id::WORKBENCH),
        (16, id::BOUND_BEAM),
        (17, id::LOOM),
    ] {
        put(x, 0, 15, b);
    }
    put(16, 1, 15, id::WICK);
    for z in 12..=17 {
        put(
            20,
            0,
            z,
            if z == 14 {
                id::CRYSTAL_CYAN
            } else {
                id::DARK_BRICK
            },
        );
        put(
            20,
            1,
            z,
            if z == 13 || z == 14 {
                id::GLASS_TEAL
            } else {
                id::COPPER_PLATE
            },
        );
        put(20, 3, z, id::BOUND_BEAM);
        if z % 2 == 0 {
            put(20, 2, z, id::IRON_PLATE);
        }
    }
    put(12, 0, 17, id::BOOKSHELF);
    put(12, 1, 17, id::LANTERN_WARM);
}

fn mess(put: &mut Put<'_>) {
    range(put, 20);
    let seat = reg().slab_of(id::CINDER_PLANK).unwrap();
    for x in 14..=18 {
        put(
            x,
            0,
            15,
            if x == 14 || x == 18 {
                id::WORKBENCH
            } else {
                id::PARQUET
            },
        );
        if x != 16 {
            put(x, 0, 14, seat);
            put(x, 0, 16, seat);
        }
    }
    put(16, 1, 15, id::LANTERN_WARM);
    for x in 12..=15 {
        put(
            x,
            0,
            20,
            if x == 14 {
                id::WORKBENCH
            } else {
                id::BOOKSHELF
            },
        );
        put(x, 2, 20, id::BOUND_BEAM);
        put(
            x,
            3,
            20,
            if x == 13 {
                id::WICKLIGHT
            } else {
                id::WOVEN_RUSHES
            },
        );
    }
    put(12, 1, 20, id::WICK);
    // Sleeper's nook tucked under the loft by the door.
    for x in [17, 19] {
        put(x, 0, 11, id::BEDROLL);
        put(x, 0, 10, id::FELT_RED);
    }
    put(18, 0, 11, id::PARQUET);
    put(18, 1, 11, id::LANTERN_CYAN);
    for x in 16..=20 {
        put(x, 3, 10, id::CINDER_PLANK);
        put(x, 3, 11, id::CINDER_PLANK);
        if x % 2 == 0 {
            put(x, 4, 10, id::WOVEN_RUSHES);
        }
    }
}
