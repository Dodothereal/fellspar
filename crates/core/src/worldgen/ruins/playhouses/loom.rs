//! A weavers' hall. The unfinished hanging, the rug under the drafting
//! table and the bolts on the drying frames all use the same two dyes.

use super::{Put, approach, post, stair};
use crate::block::{id, reg};

struct Cloth {
    ground: u16,
    dye: u16,
    tile: u16,
    glass: u16,
    ridge: [i32; 9],
    // One quadrant of the design, starting at its heart.
    star: [&'static [u8; 6]; 5],
}

pub(super) fn build(h: u32, put: &mut Put<'_>) {
    let cloth = match h % 3 {
        0 => Cloth {
            ground: id::FELT_INDIGO,
            dye: id::FELT_OCHRE,
            tile: id::SLATE_SHINGLE,
            glass: id::GLASS_AMBER,
            ridge: [21, 20, 19, 18, 17, 16, 15, 14, 13],
            star: [b"*++**.", b"+**..+", b"+*+...", b"*..*.+", b"*+..+*"],
        },
        1 => Cloth {
            ground: id::FELT_TEAL,
            dye: id::FELT_RED,
            tile: id::COPPER_PATINA,
            glass: id::GLASS_ROSE,
            ridge: [16, 17, 18, 19, 20, 19, 17, 15, 13],
            star: [b"+*.+*+", b"**+.*.", b".+.*.+", b"+.*.+.", b"**.+.*"],
        },
        _ => Cloth {
            ground: id::FELT_RED,
            dye: id::FELT_OCHRE,
            tile: id::CLAY_ROOF,
            glass: id::GLASS_TEAL,
            ridge: [19, 19, 19, 18, 18, 17, 16, 14, 13],
            star: [b"**+**+", b"*++*..", b"+++..*", b"**.+..", b"*.*.+*"],
        },
    };
    hall(put, &cloth);
    spindle(put, &cloth);
    let hand = if h & 0x80 == 0 { 1 } else { -1 };
    workshop(&mut |x, y, z, b| put(hand * x, y, z, b), &cloth);
    dyeyard(put, &cloth);
}

fn pattern(cloth: &Cloth, x: i32, y: i32) -> u16 {
    match cloth.star[y.unsigned_abs() as usize][x.unsigned_abs() as usize] {
        b'*' => id::FELT_WHITE,
        b'+' => cloth.dye,
        _ => cloth.ground,
    }
}

fn spindle(put: &mut Put<'_>, cloth: &Cloth) {
    // The tapestry hangs one block behind the switches. No thread or beam
    // intrudes into the nine front faces, even at the bottom of the grid.
    let warp = reg().fence_of(id::LANTERN_PLANK).unwrap();
    for x in -5i32..=5 {
        for y in 4..=12 {
            put(x, y, -2, pattern(cloth, x, y - 8));
        }
        post(
            put,
            x,
            -2,
            13,
            14,
            if x % 2 == 0 { warp } else { id::WOVEN_RUSHES },
        );
        put(x, 15, -2, id::BOUND_BEAM);
        put(x, 3, -2, id::LANTERN_PLANK);
        if x.abs() <= 2 {
            post(put, x, -2, 0, 2, id::DUSK_PLANK);
            put(
                x,
                3,
                -3,
                if x == 0 {
                    id::SUNBELL_MOSAIC
                } else {
                    id::COPPER_PLATE
                },
            );
            put(x, -1, -3, id::MARBLE_POLISHED);
        } else {
            put(
                x,
                2,
                -2,
                if x.abs() == 4 {
                    cloth.dye
                } else {
                    cloth.ground
                },
            );
            put(x, 0, -2, id::LOOM);
        }
    }

    for s in [-1, 1] {
        for y in 0..=2 {
            put(
                2 * s,
                y,
                -3,
                if y == 1 {
                    id::MARBLE_POLISHED
                } else {
                    id::COPPER_PLATE
                },
            );
        }
        // Copper journals on the two rollers, brackets on the feet and
        // narrow bobbins down each cheek of the frame.
        for z in -4..=0 {
            put(6 * s, 0, z, id::DUSK_PLANK);
        }
        post(put, 6 * s, -2, 1, 15, id::BOUND_BEAM);
        for z in [-3, -1] {
            put(6 * s, 1, z, id::FELL_CARVED);
        }
        for y in [3, 15] {
            put(6 * s, y, -2, id::COPPER_PLATE);
            put(7 * s, y, -2, id::FELL_CARVED);
            put(6 * s, y, -3, id::SUNBELL_MOSAIC);
        }
        for y in [5, 10] {
            put(6 * s, y, -3, id::DUSK_PLANK);
            post(
                put,
                6 * s,
                -3,
                y + 1,
                y + 2,
                if y == 5 { cloth.dye } else { cloth.ground },
            );
            put(6 * s, y + 3, -3, id::DUSK_PLANK);
            put(6 * s, y + 4, -3, id::LANTERN_WARM);
        }
        put(4 * s, 1, -2, id::WOVEN_RUSHES);
    }
}

fn hall(put: &mut Put<'_>, cloth: &Cloth) {
    for z in -5i32..=14 {
        let rib = matches!(z, -4 | 1 | 6 | 12);
        for x in -14i32..=14 {
            let a = x.abs();
            // The broad roof sits above two low lean-tos. A strip of
            // leaded lights above each one shines onto the working floor.
            if a <= 8 {
                let top = cloth.ridge[a as usize];
                let neighbour = cloth.ridge[(a + 1).min(8) as usize];
                let skylight = !rib && z > -4 && z < 12 && (a == 2 || a == 5);
                let b = if rib {
                    id::BOUND_BEAM
                } else if skylight {
                    cloth.glass
                } else {
                    cloth.tile
                };
                let low = top.min(neighbour).min(cloth.ridge[(a - 1).max(0) as usize]);
                post(put, x, z, low, top, b);
                if z == -5 || z == 14 {
                    put(
                        x,
                        low - 1,
                        z,
                        if a % 3 == 0 {
                            id::WICKLIGHT
                        } else {
                            id::DUSK_PLANK
                        },
                    );
                }
                if a == 0 && z % 5 == 0 {
                    put(x, top + 1, z, id::COPPER_PLATE);
                }
            }
            if a >= 7 {
                let roof = 10 - (a - 7) / 2;
                put(x, roof, z, if rib { id::DUSK_PLANK } else { cloth.tile });
                if a % 2 == 0 && a < 14 {
                    put(
                        x,
                        roof - 1,
                        z,
                        if rib { id::DUSK_PLANK } else { cloth.tile },
                    );
                }
            }
            if a > 13 || z == 14 {
                continue;
            }
            let floor = if a == 7 || a == 13 {
                id::DUSK_PLANK
            } else if a <= 5 && (1..=9).contains(&z) {
                pattern(cloth, x, z - 5)
            } else if a <= 3 && z < -2 {
                id::WOVEN_RUSHES
            } else {
                id::PARQUET
            };
            put(x, -1, z, floor);
            if z < -4 {
                continue;
            }
            if a == 13 {
                for y in 0..=7 {
                    let b = if rib {
                        id::BOUND_BEAM
                    } else if matches!(y, 2..=4) {
                        id::LATTICE_GLASS
                    } else if y == 0 || y == 6 {
                        id::ROSE_BRICK
                    } else {
                        id::LIME_PLASTER
                    };
                    put(x, y, z, b);
                }
            }
            if a == 7 {
                if rib {
                    post(put, x, z, 0, cloth.ridge[7], id::BOUND_BEAM);
                    put(x, 0, z, id::ROSE_BRICK);
                    put(x, 5, z, id::COPPER_PLATE);
                } else {
                    post(put, x, z, 11, cloth.ridge[7] - 1, cloth.glass);
                }
            }
            if z == 13 {
                let height = if a < 7 {
                    cloth.ridge[a as usize]
                } else {
                    10 - (a - 7) / 2
                };
                for y in 0..height {
                    if a <= 1 && y < 3 {
                        continue;
                    }
                    let d = a + (y - 11i32).abs();
                    let b = if a < 7 && d <= 5 {
                        match d {
                            0 => id::WICKLIGHT,
                            2 | 5 => id::DUSK_PLANK,
                            _ if a == 0 || y == 11 => id::GLASS_AMBER,
                            _ => cloth.glass,
                        }
                    } else if y % 5 == 4 || a % 4 == 3 {
                        id::BOUND_BEAM
                    } else if (1..=2).contains(&y) && a % 4 != 2 {
                        id::LATTICE_GLASS
                    } else {
                        id::TIMBER_FRAME
                    };
                    put(x, y, z, b);
                }
            }
        }
        // Lit tie-beams behind the warp frame.
        if rib && z > 0 {
            for x in -6i32..=6 {
                put(
                    x,
                    13,
                    z,
                    if x.abs() == 4 {
                        id::WICKLIGHT
                    } else {
                        id::DUSK_PLANK
                    },
                );
            }
        }
    }
    // A potter's row of flax beneath the rear windows. The centre bay
    // opens onto the cutting room under the loft.
    for x in -12i32..=12 {
        match x.abs() {
            0 | 1 => {
                put(x, -1, 14, id::RIVER_PAVING);
                put(
                    x,
                    3,
                    14,
                    if x == 0 {
                        id::WICKLIGHT
                    } else {
                        id::BOUND_BEAM
                    },
                );
            }
            2 => post(put, x, 14, 0, 3, id::BOUND_BEAM),
            4..=6 | 9..=11 => {
                put(x, 0, 14, id::ROSE_BRICK);
                put(
                    x,
                    1,
                    14,
                    if x.abs() % 2 == 0 {
                        id::SKYFLAX
                    } else {
                        id::COTTON_GRASS
                    },
                );
            }
            _ => {}
        }
    }
}

fn workshop(put: &mut Put<'_>, cloth: &Cloth) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    // A broad flight leads to the pattern library and yarn store. The
    // reverse of the enormous hanging is visible from its reading rail.
    for t in 0..10 {
        for x in 8..=9 {
            stair(put, x, t - 2, t, id::LANTERN_PLANK);
        }
        post(put, 10, t - 2, 0, t / 2, id::DUSK_PLANK);
        put(10, t / 2 + 1, t - 2, rail);
        if !matches!(t, 3 | 8) {
            post(put, 7, t - 2, 0, t / 2, id::DUSK_PLANK);
            put(7, t / 2 + 1, t - 2, rail);
        }
    }
    for x in -10i32..=10 {
        for z in 8..=12 {
            let edge = x.abs() == 10 || z == 8;
            put(x, 4, z, if edge { id::BOUND_BEAM } else { id::PARQUET });
            if edge && !(8..=9).contains(&x) {
                put(x, 5, z, rail);
            }
            if x.abs() == 10 && z == 8 {
                post(put, x, z, 0, 3, id::BOUND_BEAM);
            }
        }
        if (2..=6).contains(&x.abs()) {
            post(put, x, 12, 5, 6, id::BOOKSHELF);
        }
    }
    for s in [-1, 1] {
        put(5 * s, 5, 9, id::LOOM);
        put(5 * s, 6, 9, id::LANTERN_WARM);
        post(put, 5 * s, 8, 0, 3, id::BOUND_BEAM);
        for x in 2..=4 {
            put(s * x, 0, 11, if x == 3 { id::WORKBENCH } else { id::LOOM });
            put(
                s * x,
                3,
                10,
                if x == 3 {
                    id::WICKLIGHT
                } else {
                    id::DUSK_PLANK
                },
            );
        }
    }
    // A roll of uncut cloth unfurls off the table onto the carpet.
    for z in 4..=6 {
        for x in -2i32..=2 {
            let b = if x.abs() == 2 || z == 4 {
                id::LOOM
            } else {
                pattern(cloth, x, z - 5)
            };
            put(x, 0, z, b);
        }
    }
    put(2, 1, 6, id::LANTERN_ROSE);
    put(-2, 1, 6, id::LANTERN_WARM);
    for z in [-2, 2, 6, 10] {
        let fabric = if z % 8 == 2 { cloth.dye } else { cloth.ground };
        for x in [-12, 12] {
            put(x, 0, z, id::DUSK_PLANK);
            post(put, x, z, 1, 3, fabric);
            put(x, 4, z, id::COPPER_PLATE);
            put(x, 5, z, id::LANTERN_WARM);
        }
        if z < 10 {
            for x in -10..=-8 {
                put(x, 0, z, if x == -9 { id::WORKBENCH } else { id::LOOM });
            }
            put(-8, 1, z, fabric);
        }
    }
}
fn dyeyard(put: &mut Put<'_>, cloth: &Cloth) {
    // A long runner starts outside, with a circular brass stop at the bell.
    for z in -14..=-6 {
        for x in -6i32..=6 {
            let b = if (x + z).rem_euclid(4) == 1 {
                id::WOVEN_RUSHES
            } else {
                id::RIVER_PAVING
            };
            put(x, -1, z, b);
        }
    }
    approach(put, id::WOVEN_RUSHES, cloth.ground, cloth.dye);
    put(0, -1, -6, id::SUNBELL_MOSAIC);
    for s in [-1, 1] {
        let dye = if s > 0 { cloth.dye } else { cloth.ground };
        for x in 3..=5 {
            put(s * x, -1, -9, id::PARQUET);
        }
        for z in [-12, -8] {
            put(5 * s, 0, z, id::ROSE_BRICK);
            put(
                5 * s,
                1,
                z,
                if z == -12 {
                    id::LANTERN_WARM
                } else {
                    id::SKYFLAX
                },
            );
        }
        // Wash troughs with coloured, illuminated tile beneath the water.
        for x in 8..=13 {
            for z in -13..=-8 {
                if x == 8 || x == 13 || z == -13 || z == -8 {
                    put(s * x, -1, z, id::TRAVERTINE);
                    put(s * x, 0, z, reg().slab_of(id::RIVER_PAVING).unwrap());
                } else {
                    let light = if s > 0 {
                        id::CRYSTAL_ROSE
                    } else {
                        id::CRYSTAL_CYAN
                    };
                    put(s * x, -2, z, if x == 10 && z == -11 { light } else { dye });
                    put(s * x, -1, z, id::WATER);
                }
            }
        }
        for x in 7..=13 {
            put(s * x, -1, -6, id::PARQUET);
            put(s * x, 4, -6, id::BOUND_BEAM);
            if x == 7 || x == 13 {
                post(put, s * x, -6, 0, 3, id::DUSK_LOG);
                put(s * x, 5, -6, id::COPPER_PLATE);
            } else if x >= 10 {
                put(s * x, 3, -6, dye);
                put(s * x, 2, -6, if x == 11 { dye } else { id::FELT_WHITE });
                put(s * x, 1, -6, dye);
            }
        }
    }
}
