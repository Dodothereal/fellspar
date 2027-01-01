//! The west furnace is a backlit grate recessed three blocks into its
//! surround. Above it, the two drop hammers cross on a single bronze pin.

use super::{Put, post};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, h: u32) {
    hearth(put);
    overlook(put);
    for side in [-1, 1] {
        let mut wing = |x, y, z: i32, b| put(x, y, side * z, b);
        let rise = match (h % 3, side) {
            (0, 1) | (1, -1) => 42,
            (2, _) => 39,
            _ => 34,
        };
        // The covered bend in the catwalk cuts across the stack at y=10.
        stack(
            &mut |x, y, z, b| {
                if !(10..=12).contains(&y) || !(30..=34).contains(&(z - x)) {
                    wing(x, y, z, b);
                }
            },
            rise,
        );
        feeds(&mut wing, rise);
        hammer(&mut wing, if side > 0 { -13 } else { -16 });
    }
    flywheel(put);
}

fn hearth(put: &mut Put<'_>) {
    // Each arch is one layer farther out. Behind the teeth are staggered
    // bars of amber glass. There is no liquid in the firebox.
    let widths = [4, 5, 5, 5, 5, 4, 3, 1, -1, -2];
    for (row, span) in widths.into_iter().enumerate() {
        let y = row as i32;
        for z in -8i32..=8 {
            let d = z.abs();
            let b = if d > span {
                id::CINDER_BRICK
            } else if (z + 2 * y).rem_euclid(5) == 0 || y == 0 {
                id::CINDERROCK
            } else {
                id::WICKLIGHT
            };
            put(-18, y, z, b);
            if d <= span {
                put(
                    -17,
                    y,
                    z,
                    if d == span {
                        id::CINDERROCK
                    } else {
                        id::GLASS_AMBER
                    },
                );
                if d % 2 == 0 && (d > 0 || !(2..=4).contains(&y)) {
                    put(
                        -16,
                        y,
                        z,
                        if y == 0 || y == 5 {
                            id::BASALT_BRICK
                        } else {
                            id::BASALT_PILLAR
                        },
                    );
                }
            } else {
                let b = match d - span {
                    1 => id::BASALT_BRICK,
                    _ => id::DARK_BRICK,
                };
                put(-17, y, z, b);
                put(-16, y, z, b);
                if d <= span + 2 {
                    put(
                        -15,
                        y,
                        z,
                        if d == span + 1 {
                            id::COPPER_PLATE
                        } else {
                            id::BASALT_BRICK
                        },
                    );
                }
            }
        }
    }

    for z in -6i32..=6 {
        let edge = z.abs();
        put(
            -15,
            0,
            z,
            id::CINDER_BRICK,
        );
        put(
            -14,
            0,
            z,
            if edge == 0 {
                id::WICKLIGHT
            } else {
                id::BASALT_BRICK
            },
        );
        if edge <= 3 {
            put(-14, 8, z, id::COPPER_PLATE);
            put(-14, 9, z, id::DARK_BRICK);
        }
    }
    for s in [-1, 1] {
        // Curved white teeth below the arch echo Kilnheart's tusks.
        for (z, y) in [(5, 5), (5, 4), (5, 3), (4, 3), (4, 2)] {
            put(-14, y, z * s, id::MARBLE_POLISHED);
        }
        put(-14, 6, 5 * s, id::COPPER_PLATE);
        put(-14, 7, 5 * s, id::CRYSTAL_CYAN);
        put(-13, 0, 6 * s, id::BASALT_PILLAR);
        put(-13, 1, 6 * s, id::WICK);
    }
}

// A hollow octagonal shaft, cinched by iron hoops. Slits of firebrick
// show between the flutes. The rim opens out again into a crown of vents.
fn stack(put: &mut Put<'_>, top: i32) {
    for y in 0..=top {
        let rim = top - y;
        let band = (y + 3) % 7;
        let flare = y < 8 || band == 0 || rim <= 4;
        let radius = if flare { 3 } else { 2 };
        for u in -radius..=radius {
            for v in -radius..=radius {
                let (a, b) = (i32::abs(u), i32::abs(v));
                let (m, n) = (a.max(b), a.min(b));
                if m != radius || n == radius {
                    continue;
                }
                let block = match (rim, y, band, n) {
                    (0, _, _, 0) => id::WICKLIGHT,
                    (0, _, _, _) => id::COPPER_PLATE,
                    (1..=3, _, _, 0) => id::GLASS_AMBER,
                    (4, _, _, _) => id::COPPER_PATINA,
                    (_, 0 | 6 | 7, _, _) => id::BASALT_BRICK,
                    (_, _, 0, _) if y > 7 => id::COPPER_PLATE,
                    (_, _, _, 0) if y % 7 == 2 => id::WICKLIGHT,
                    (_, _, _, 0) => id::CINDER_BRICK,
                    (_, _, _, _) => id::BASALT_PILLAR,
                };
                put(-16 + u, y, 13 + v, block);
                if n == 1 && rim == 0 {
                    put(-16 + u, y + 1, 13 + v, id::DARK_BRICK);
                }
            }
        }
        // Inner lip connects the changes in diameter. Leave an open flue.
        if flare && (y == 7 || band == 0 || rim == 4 || rim == 0) {
            for u in -2i32..=2 {
                for v in -2i32..=2 {
                    if u.abs().max(v.abs()) == 2 {
                        put(
                            -16 + u,
                            y,
                            13 + v,
                            if rim == 0 {
                                id::CINDERROCK
                            } else {
                                id::DARK_BRICK
                            },
                        );
                    }
                }
            }
        }
    }

    // Narrow brass exhausts on the outer corners. Their unequal heights
    // let the main flue read even from directly behind the building.
    for (x, z, height) in [(-13, 16, top - 8), (-19, 16, top - 13)] {
        for y in 0..=height {
            let b = if y == height {
                id::CINDERROCK
            } else if y % 4 == 0 || y == height - 1 {
                id::BASALT_BRICK
            } else {
                id::COPPER_PLATE
            };
            put(x, y, z, b);
        }
        put(x, height + 1, z, reg().slab_of(id::COPPER_PLATE).unwrap());
    }
}

fn feeds(put: &mut Put<'_>, rise: i32) {
    // A sight glass, two elbows and a stepped steam return. These curl
    // around the mouth instead of filling the space between the hammers.
    for z in 7..=10 {
        for y in 0..=8 {
            let b = match (z, y) {
                (_, 0 | 8) | (7 | 10, _) => id::BASALT_BRICK,
                (8, 2..=6) => id::CRYSTAL_CYAN,
                _ => id::COPPER_PATINA,
            };
            put(-15, y, z, b);
            if z == 8 {
                put(
                    -14,
                    y,
                    z,
                    if (2..=6).contains(&y) {
                        id::GLASS_TEAL
                    } else {
                        id::BASALT_BRICK
                    },
                );
            }
        }
    }
    for (x, z, top) in [(-13, 9, 12), (-17, 9, rise / 2)] {
        for y in 0..=top {
            put(
                x,
                y,
                z,
                match y % 5 {
                    0 => id::COPPER_PATINA,
                    _ => id::COPPER_PLATE,
                },
            );
        }
        for d in 1..=2 {
            put(x, top, z + d, id::COPPER_PLATE);
        }
        put(x, top + 1, z, id::WICKLIGHT);
    }
    for z in 6..=10 {
        put(
            -13,
            2,
            z,
            if z == 8 {
                id::COPPER_PATINA
            } else {
                id::COPPER_PLATE
            },
        );
        put(
            -14,
            8,
            z,
            if z == 8 {
                id::WICKLIGHT
            } else {
                id::COPPER_PLATE
            },
        );
    }
}

// View along -X. The haft climbs one block per block of run. The head
// is a bevelled rectangle perpendicular to it, with a bright striking die
// at the low end and a counterweight wrapped in enamel at the high end.
fn hammer(put: &mut Put<'_>, x: i32) {
    for z in -7..=5 {
        for k in -1..=1 {
            let y = 15 + z + k;
            put(
                x - 1,
                y,
                z,
                if k == 0 {
                    id::COPPER_PLATE
                } else {
                    id::DARK_BRICK
                },
            );
            put(
                x,
                y,
                z,
                match (z, k) {
                    (-6 | -5 | 3, _) => id::COPPER_PATINA,
                    (_, 0) => id::WICKLIGHT,
                    (_, -1) => id::BASALT_PILLAR,
                    _ => id::COPPER_PLATE,
                },
            );
        }
    }
    for u in -5i32..=5 {
        for v in -5i32..=5 {
            let (along, across) = (u + v, u - v);
            if along.abs() > 3 || across.abs() > 7 {
                continue;
            }
            let (z, y) = (6 + u, 21 + v);
            put(
                x - 1,
                y,
                z,
                id::BASALT_BRICK,
            );
            let block = match across {
                6.. => id::IRON_PLATE,
                5 => id::WICKLIGHT,
                -7..=-5 => id::COPPER_PATINA,
                _ if along.abs() == 3 => id::SUNMETAL_PLATE,
                _ => id::COPPER_PLATE,
            };
            put(x, y, z, block);
            if across.abs() >= 5 || along.abs() + across.abs() <= 2 {
                let b = match (along.abs() + across.abs(), across) {
                    (_, 5..) => block,
                    (_, ..=-5) => id::COPPER_PATINA,
                    (0, _) => id::WICKLIGHT,
                    _ => id::SUNMETAL_PLATE,
                };
                put(x + 1, y, z, b);
            }
        }
    }
}

// Step out above the firebox, under the axle. The front parapet has
// a clear panel on the bell axis and a pair of cyan signal lanterns.
fn overlook(put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    for z in -2i32..=2 {
        for x in -18..=-14 {
            put(
                x,
                9,
                z,
                if x == -14 {
                    id::COPPER_PLATE
                } else {
                    id::BASALT_BRICK
                },
            );
            if z.abs() == 2 {
                put(x, 10, z, rail);
            } else if x == -14 {
                put(
                    x,
                    10,
                    z,
                    if z == 0 {
                        id::GLASS_TEAL
                    } else {
                        id::COPPER_PATINA
                    },
                );
            }
        }
    }
    for z in [-2, 2] {
        put(-14, 10, z, id::BASALT_PILLAR);
        put(-14, 11, z, id::LANTERN_CYAN);
    }
    for z in -7i32..=7 {
        if z % 5 == 0 {
            continue;
        }
        put(-19, 0, z, id::DARK_BRICK);
        if z.abs() % 2 == 0 {
            post(put, -19, z, 1, 7, id::BASALT_PILLAR);
            put(-19, 3, z, id::COPPER_PLATE);
        } else {
            post(put, -19, z, 1, 5, id::GLASS_AMBER);
            post(put, -19, z, 6, 7, id::CINDER_BRICK);
        }
        put(-19, 8, z, id::BASALT_BRICK);
    }
}

fn flywheel(put: &mut Put<'_>) {
    for x in -17..=-13 {
        put(x, 15, 0, id::BASALT_PILLAR);
    }
    for z in -3i32..=3 {
        for dy in -3i32..=3 {
            let r = z * z + dy * dy;
            let block = match r {
                0 => id::WICKLIGHT,
                1 => id::SUNMETAL_PLATE,
                2 | 4 => id::COPPER_PATINA,
                5 | 9 => id::COPPER_PLATE,
                _ => continue,
            };
            put(-12, 15 + dy, z, block);
            if r <= 2 {
                put(-11, 15 + dy, z, block);
            }
        }
    }
}
