//! A spring in the orchestra pit. The choir stalls curl round it and
//! climb to two open galleries, with a working bellows room behind the organ.

use super::{Put, approach, post, stair};
use crate::block::{id, reg};

struct Concert {
    velvet: u16,
    roof: u16,
    glass: u16,
    pipes: [i32; 6],
}

pub(super) fn build(h: u32, put: &mut Put<'_>) {
    // Pipe lengths are paired across the hall. A tall central crown, two
    // flanking banks, or an upswept lyre give the arcade its skyline.
    let hall = match h % 3 {
        0 => Concert {
            velvet: id::FELT_RED,
            roof: id::CLAY_ROOF,
            glass: id::GLASS_AMBER,
            pipes: [21, 19, 16, 13, 15, 17],
        },
        1 => Concert {
            velvet: id::FELT_INDIGO,
            roof: id::SLATE_SHINGLE,
            glass: id::GLASS_ROSE,
            pipes: [14, 16, 19, 22, 18, 14],
        },
        _ => Concert {
            velvet: id::FELT_TEAL,
            roof: id::COPPER_PATINA,
            glass: id::GLASS_TEAL,
            pipes: [13, 14, 16, 18, 20, 22],
        },
    };
    orchestra(put, &hall);
    for s in [-1, 1] {
        let mut wing = |x, y, z, b| put(s * x, y, z, b);
        stalls(&mut wing, &hall);
        arcade(&mut wing, &hall, h);
    }
    organ(put, &hall);
}

fn orchestra(put: &mut Put<'_>, hall: &Concert) {
    // Radial stonework around a spring with a submerged luminous rosette.
    let coping = reg().slab_of(id::MARBLE_TILE).unwrap();
    for z in -13i32..=13 {
        for x in -14i32..=14 {
            let d = x * x + (z - 2).pow(2);
            if x.abs() > 5 && x.abs() < 11 && z < -11 {
                continue;
            }
            if d <= 5 {
                let b = if x == 0 || z == 2 {
                    id::CRYSTAL_CYAN
                } else {
                    id::AZURE_TILE
                };
                put(x, -2, z, b);
                put(x, -1, z, id::WATER);
                continue;
            }
            let b = match d {
                6..=11 => id::MARBLE_POLISHED,
                12..=16 => id::AZURE_TILE,
                17..=21 => id::MARBLE_TILE,
                _ if z > 5 => id::PARQUET,
                _ if z < -5 && x.abs() < 6 => id::TRAVERTINE,
                _ if x.abs() == 5 || z == -6 => id::ROSE_BRICK,
                _ => id::RIVER_PAVING,
            };
            put(x, -1, z, b);
            if d <= 11 {
                put(x, 0, z, coping);
            }
        }
    }

    approach(put, id::MARBLE_TILE, hall.velvet, id::FELT_INK);
    // Four resonators separated by a black rest. Coloured felts on the
    // floor correspond to the caller's amber, cyan, rose and green notes.
    for (x, cloth) in [
        (2, id::FELT_OCHRE),
        (1, id::FELT_TEAL),
        (-1, id::FELT_RED),
        (-2, id::FELT_MOSS),
    ] {
        put(x, -1, -4, cloth);
        put(x, -1, -3, id::COPPER_PLATE);
        put(x, 0, -3, id::CHIME);
    }
    put(0, 0, -3, id::FELT_INK);
    put(0, -1, -6, id::SUNBELL_MOSAIC);
    for s in [-1, 1] {
        put(3 * s, 0, -3, id::DUSK_PLANK);
        put(3 * s, 1, -3, reg().slab_of(id::COPPER_PLATE).unwrap());
        for x in 3..=5 {
            put(s * x, -1, -10, id::PARQUET);
        }
        put(3 * s, 0, -12, id::ROSE_BRICK);
        put(3 * s, 1, -12, id::LANTERN_WARM);
    }
    // Stripes on the marble bridge fan out like piano keys.
    for x in -4i32..=4 {
        put(
            x,
            -1,
            -5,
            if matches!(x, -3 | -2 | 0 | 2 | 3) {
                id::FELT_INK
            } else {
                id::MARBLE_TILE
            },
        );
    }
}

fn stalls(put: &mut Put<'_>, hall: &Concert) {
    // A pair of concert harps announces the two gallery staircases.
    let strings = reg().fence_of(id::LANTERN_PLANK).unwrap();
    for x in 6..=10 {
        let y = x - 4;
        put(x, 0, -8, id::CINDER_PLANK);
        post(
            put,
            x,
            -8,
            1,
            y - 1,
            if x == 10 { id::BOUND_BEAM } else { strings },
        );
        put(x, y, -8, id::COPPER_PLATE);
        put(x, y + 1, -8, id::CINDER_PLANK);
        for z in [-10, -6] {
            put(x, -1, z, id::ROSE_BRICK);
            put(
                x,
                0,
                z,
                if x % 2 == 0 {
                    id::GOLD_LEAF
                } else {
                    id::EMBER_POPPY
                },
            );
        }
    }
    put(10, 8, -8, id::LANTERN_WARM);

    // Three staggered ranks, each with a footboard and a padded bench.
    // The central gangway goes up a half block at a time to the boxes.
    for z in -5i32..=6 {
        let start = if (-2..=3).contains(&z) { 5 } else { 4 };
        if (0..=1).contains(&z) {
            for t in 0..8 {
                stair(put, 5 + t, z, t, id::MARBLE_TILE);
            }
            continue;
        }
        for row in 0..3 {
            let x = start + 2 * row;
            post(put, x, z, 0, row - 1, id::PARQUET);
            post(put, x + 1, z, 0, row - 1, id::DUSK_PLANK);
            let arm = matches!(z, -5 | -1 | 2 | 6);
            put(
                x + 1,
                row,
                z,
                if arm { id::BOUND_BEAM } else { hall.velvet },
            );
            if arm && row == 2 {
                put(x + 1, row + 1, z, id::LANTERN_WARM);
            }
        }
    }
}

fn arcade(put: &mut Put<'_>, hall: &Concert, h: u32) {
    let rail = reg().fence_of(id::CINDER_PLANK).unwrap();
    let ridge = reg().slab_of(id::COPPER_PLATE).unwrap();
    // Two ways into each box: from the audience or by the processional
    // stair beside the harps. An open colonnade runs beneath the boxes.
    for step in 0..8 {
        for x in 12..=13 {
            stair(put, x, step - 13, step, id::MARBLE_TILE);
        }
        for x in [11, 14] {
            post(put, x, step - 13, 0, step / 2, id::ROSE_BRICK);
            put(x, step / 2 + 1, step - 13, rail);
        }
    }
    for z in -5..=11 {
        let bay = (z + 5) % 4;
        for x in 11..=14 {
            if x == 11 && (0..=1).contains(&z) {
                continue;
            }
            put(
                x,
                3,
                z,
                if x == 11 || x == 14 {
                    id::ROSE_BRICK
                } else {
                    id::PARQUET
                },
            );
            if (x == 14 || z == 11) && bay != 0 {
                put(x, 4, z, rail);
            }
        }
        for x in [11, 14] {
            if bay == 0 {
                for y in 0..=9 {
                    let b = match y {
                        0 | 3 | 4 | 8 => id::ROSE_BRICK,
                        2 | 9 => id::FELL_CARVED,
                        _ => id::MARBLE_POLISHED,
                    };
                    put(x, y, z, b);
                }
            } else {
                if bay != 2 {
                    put(x, 8, z, id::TRAVERTINE);
                }
                put(
                    x,
                    9,
                    z,
                    if bay == 2 {
                        id::WICKLIGHT
                    } else {
                        id::MARBLE_TILE
                    },
                );
                if x == 14 && bay == 2 {
                    put(x, 1, z, id::LANTERN_WARM);
                    put(x, 0, z, id::FELL_CARVED);
                }
            }
        }
        if z == 11 {
            for x in 12..=13 {
                put(x, 4, z, rail);
            }
        }
        if bay == 0 {
            for x in 12..=13 {
                put(x, 9, z, id::BOUND_BEAM);
            }
        }
    }

    // Some halls have an open, glazed ridge instead of a metal crest.
    for z in -6..=12 {
        for x in 10i32..=14 {
            let rise = 2 - (x - 12).abs();
            let glazed = x == 12 && h & 0x80 != 0 && (z + 5) % 4 != 0;
            if rise > 0 {
                put(
                    x,
                    9 + rise,
                    z,
                    if glazed { hall.glass } else { id::CINDER_PLANK },
                );
            }
            put(x, 10 + rise, z, if glazed { hall.glass } else { hall.roof });
            if x == 12 && !glazed {
                put(x, 13, z, ridge);
            }
        }
    }
    // A pleated pelmet hangs above the entrance to the gallery.
    for x in 11..=14 {
        put(x, 9, -6, hall.velvet);
        put(
            x,
            8,
            -6,
            if x == 11 || x == 14 {
                id::FELT_OCHRE
            } else {
                hall.velvet
            },
        );
    }
}

fn organ(put: &mut Put<'_>, hall: &Concert) {
    let lip = reg().slab_of(id::COPPER_PLATE).unwrap();
    // The base is a vaulted sound box. Its three open arches run right
    // through to the bellows room, including a central view over the well.
    for x in -10i32..=10 {
        let a = x.abs();
        let face = 9 - a / 4;
        let pier = (2..=4).contains(&a) || a >= 8;
        for z in face..=13 {
            if pier && z <= 9 {
                let b = if z == face {
                    id::BASALT_PILLAR
                } else {
                    id::ROSE_BRICK
                };
                post(put, x, z, 0, 3, b);
                if z == face {
                    put(x, 0, z, id::FELL_CARVED);
                    put(x, 3, z, id::COPPER_PLATE);
                }
            }
            if z == 13 {
                put(x, 0, z, id::DUSK_PLANK);
                post(
                    put,
                    x,
                    z,
                    1,
                    3,
                    if a % 4 == 2 {
                        id::BOUND_BEAM
                    } else {
                        hall.glass
                    },
                );
            }
            let ceiling = if z == 12 && a % 4 != 2 {
                id::LATTICE_GLASS
            } else {
                id::DUSK_PLANK
            };
            put(x, 4, z, ceiling);
        }
        if !pier {
            put(
                x,
                3,
                face,
                if a % 2 == 0 {
                    id::WICKLIGHT
                } else {
                    id::FELL_CARVED
                },
            );
        }

        // Stagger the ranks in plan as well as in pitch. Each mouth has a
        // black cut-up between the brass foot and a rolled, projecting lip.
        let i = (a / 2) as usize;
        if a % 2 == 0 {
            let top = hall.pipes[i];
            for y in 5..=top {
                let b = match y {
                    5 | 7 => id::COPPER_PLATE,
                    6 => id::FELT_INK,
                    _ if y == top || y == top - 2 => id::COPPER_PLATE,
                    _ if y == top - 1 => id::FELT_INK,
                    _ if i.is_multiple_of(2) => id::MARBLE_POLISHED,
                    _ => id::IRON_PLATE,
                };
                put(x, y, face, b);
                put(x, y, face + 1, id::BOUND_BEAM);
            }
            put(x, 7, face - 1, lip);
            put(x, top, face - 1, lip);
            put(x, top + 1, face, lip);
        } else {
            let top = hall.pipes[i].min(hall.pipes[i + 1]) - 2;
            post(put, x, face + 1, 5, top, hall.velvet);
            put(x, 5, face, id::CHIME);
            put(x, 6, face, id::LANTERN_WARM);
            put(x, top, face, id::SUNBELL_MOSAIC);
            post(put, x, face, top + 1, top + 2, hall.glass);
        }
    }

    // The backs of the pipes carry a brass score over the skylights.
    // The stems and the staff share the same plane and join at the notes.
    let wire = reg().fence_of(id::LANTERN_PLANK).unwrap();
    for x in -10i32..=10 {
        if x.abs() == 10 {
            post(put, x, 11, 5, 10, id::BOUND_BEAM);
            put(x, 11, 11, id::COPPER_PLATE);
        } else {
            for y in [6, 8, 10] {
                put(x, y, 11, wire);
            }
        }
    }
    for (x, y) in [(-8, 6), (-5, 8), (-2, 7), (1, 9), (4, 8), (7, 6)] {
        put(x, y, 11, id::WICKLIGHT);
        post(put, x, 11, y + 1, y + 3, wire);
        put(x + 1, y + 3, 11, id::FELT_OCHRE);
    }
    for s in [-1, 1] {
        // A keyboard in each wing and the tuning benches behind the pipes.
        for a in 2..=4 {
            put(s * a, 0, 6, id::CHIME);
            put(
                s * a,
                1,
                6,
                if a == 3 {
                    id::FELT_INK
                } else {
                    id::MARBLE_TILE
                },
            );
            post(put, s * a, 10, 0, 1, id::BOOKSHELF);
        }
        put(3 * s, 2, 10, id::LANTERN_WARM);
        for x in 7..=9 {
            put(
                x * s,
                0,
                12,
                if x == 8 {
                    id::WORKBENCH
                } else {
                    id::BOUND_BEAM
                },
            );
        }
        put(7 * s, 1, 12, id::LANTERN_WARM);
        post(put, 9 * s, 10, 0, 1, id::WOVEN_RUSHES);
        put(8 * s, 0, 10, id::CHIME);
    }
}
