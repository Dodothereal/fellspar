//! The Bellkeeper's sanctuary. Follow the copper lights up the eastern
//! processional stair, across the carillon and back round the west roof.

use super::{Put, post, tread};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, h: u32) {
    let plan = h % 3;
    let roof = if h & 16 == 0 {
        id::SLATE_SHINGLE
    } else {
        id::DARK_BRICK
    };
    for z in -14i32..=14 {
        for x in -14i32..=14 {
            let (a, b) = (x.abs(), z.abs());
            let r = a * a + b * b;
            let block = if z <= -8 && a <= 2 {
                match (a, z) {
                    (0, -8) => id::COPPER_PLATE,
                    (1, -8) | (0, -9) => id::SUNBELL_MOSAIC,
                    (2, _) => id::BASALT_PILLAR,
                    _ if (a + z) % 4 == 0 => id::FELT_OCHRE,
                    _ => id::FELT_RED,
                }
            } else if r < 64 {
                // Three peals spreading from a gilded boss. Quarter-turn
                // the breaks in the rings to point around the climbing walk.
                let turn = if x * z > 0 { a } else { b };
                match r {
                    0 => id::SUNMETAL_PLATE,
                    1..=2 => id::JASPER,
                    3..=6 => id::COPPER_PLATE,
                    7..=13 | 21..=30 => id::DARK_BRICK,
                    14..=20 if turn != 2 => id::SUNBELL_MOSAIC,
                    31..=42 if turn == 1 => id::WICKLIGHT,
                    31..=42 if turn > 1 => id::COPPER_PLATE,
                    43..=54 if a == b || a.min(b) == 0 => id::FELT_OCHRE,
                    43..=54 => id::FELT_RED,
                    _ => id::BASALT_BRICK,
                }
            } else if z == -11 && x == -5 {
                id::WICKLIGHT
            } else if a == 14 && b > 7 || b == 14 && a > 9 {
                continue;
            } else if a <= 1 || (a == 10 || a == 11) && z < -7 {
                id::JASPER
            } else if a == 7 || b == 7 || (a + b) % 6 == 0 {
                id::BASALT_BRICK
            } else {
                id::RIVER_PAVING
            };
            put(x, -1, z, block);
        }
    }

    entrance(put, plan, roof);
    galleries(put);
    votive_gates(put, plan, roof);
    western_shrine(put, plan, roof);
    great_bell(put, plan);
    belfry(put, plan, roof);
}

fn entrance(put: &mut Put<'_>, plan: u32, roof: u16) {
    let chain = reg().fence_of(id::DARK_BRICK).unwrap();
    // Twin red uprights and a slightly bowed lintel, with a second
    // smaller bell suggested by the negative space around the summons.
    for side in [-1, 1] {
        let x = 3 * side;
        put(x, 0, -8, id::BASALT_PILLAR);
        post(put, x, -8, 1, 4, id::CINDER_PLANK);
        put(x, 5, -8, id::COPPER_PLATE);
        put(x, 0, -9, id::JASPER);
        put(x, 1, -9, id::LANTERN_WARM);
        post(put, x, -9, 3, 5, id::FELT_RED);
        put(x, 6, -9, id::SUNBELL_MOSAIC);
        put(4 * side, 5, -8, id::BOUND_BEAM);
        post(put, 5 * side, -8, 4, 5, chain);
        put(5 * side, 3, -8, id::LANTERN_ROSE);
        put(6 * side, 7, -8, id::COPPER_PLATE);
        put(6 * side, 8, -8, id::LANTERN_WARM);
        // The bronze founders' stalls and banks of votive lamps.
        for u in 4..=8 {
            let b = if u % 2 == 0 {
                id::BASALT_PILLAR
            } else {
                id::JASPER
            };
            put(side * u, 0, -10, b);
            if u == 6 || u == 8 {
                put(side * u, 1, -10, id::LANTERN_WARM);
            }
            put(
                side * u,
                4,
                -10,
                if u % 2 == 0 { roof } else { id::CLAY_ROOF },
            );
            put(side * u, 4, -11, roof);
            put(side * u, 4, -12, roof);
        }
        post(put, side * 4, -10, 1, 3, id::BOUND_BEAM);
        post(put, side * 8, -11, 0, 3, id::BOUND_BEAM);
        put(
            7 * side,
            0,
            -11,
            if side < 0 { id::WORKBENCH } else { id::ANVIL },
        );
        if side > 0 {
            put(5, 0, -11, id::KILN);
        }
        let count = if plan == 1 { 3 } else { 2 };
        for i in 0..count {
            let x = (7 + i * 2) * side;
            put(x, 0, -13, id::DARK_BRICK);
            put(x, 1, -13, id::GLASS_AMBER);
            put(x, 2, -13, id::LANTERN_WARM);
        }
    }
    for x in -5i32..=5 {
        let a = x.abs();
        put(
            x,
            6,
            -8,
            if a == 0 {
                id::WICKLIGHT
            } else {
                id::CINDER_LOG
            },
        );
        put(x, 7, -8, if a == 5 { id::JASPER } else { roof });
        if a >= 4 {
            put(x, 8, -8, roof);
        }
    }
}

fn galleries(put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    // The first flight rises six blocks. A second, split flight winds
    // back to the reliquary, leaving a covered passage at ground level.
    for z in -7..=4 {
        let step = z + 7;
        for x in 10..=11 {
            tread(put, x, z, step, id::BASALT_BRICK, id::CINDER_BRICK);
        }
        for x in [9, 12] {
            let y = step / 2;
            post(put, x, z, 0, y, id::JASPER);
            put(
                x,
                y + 1,
                z,
                if step % 4 == 0 { id::WICKLIGHT } else { rail },
            );
        }
    }
    for z in 2..=7 {
        let step = 7 - z;
        for x in -14..=-8 {
            if x == -14 || x == -11 || x == -8 {
                let top = 6 + step / 2;
                post(put, x, z, 5, top - 1, id::CINDER_BRICK);
                put(
                    x,
                    top,
                    z,
                    if step % 3 == 0 {
                        id::LANTERN_WARM
                    } else {
                        rail
                    },
                );
            } else {
                put(x, 5, z, id::CINDER_LOG);
                let mut rise = |a, y, b, block| put(a, y + 6, b, block);
                tread(&mut rise, x, z, step, id::CINDER_PLANK, id::JASPER);
            }
        }
    }
    // Six playable voices. The supporting blocks select timbre in the
    // sound engine. Leave a full aisle between the keyboard and the bell.
    let voices = [
        id::BASALT_PILLAR,
        id::CINDER_LOG,
        id::COPPER_PLATE,
        id::GLASS_AMBER,
        id::ASH_SWARD,
        id::FELT_RED,
    ];
    for z in 5..=12 {
        for x in -14i32..=13 {
            if z < 8 && x < 8 {
                continue;
            }
            let key = z == 12 && x.abs() <= 5 && x % 2 != 0;
            let edge = z == 12
                || x == -14
                || x == 13
                || (z == 8 && (-8..=8).contains(&x))
                || (z < 8 && x == 8)
                || (z == 5 && !(10..=11).contains(&x));
            let b = if key {
                voices[((x + 5) / 2) as usize]
            } else if edge {
                id::BOUND_BEAM
            } else if z == 10 || x == 10 || x == -10 {
                id::FELT_RED
            } else {
                id::PARQUET
            };
            put(x, 5, z, b);
            if x.abs() == 6 && matches!(z, 8 | 10 | 12) {
                put(x, 6, z, id::BASALT_PILLAR);
            } else if key {
                put(x, 6, z, id::CHIME);
            } else if edge {
                put(x, 6, z, rail);
            }
        }
    }
    for side in [-1, 1] {
        for x in [2, 8, 13] {
            for z in [8, 12] {
                put(side * x, 0, z, id::BASALT_PILLAR);
                post(put, side * x, z, 1, 3, id::CINDER_LOG);
                put(side * x, 4, z, id::COPPER_PLATE);
            }
        }
        for x in 3..=7 {
            let block = if x == 5 {
                id::WICKLIGHT
            } else {
                id::BOUND_BEAM
            };
            put(side * x, 4, 8, block);
            put(side * x, 4, 12, block);
            put(
                side * x,
                0,
                11,
                if x == 5 { id::ANVIL } else { id::BASALT_BRICK },
            );
            if x == 3 || x == 7 {
                put(side * x, 1, 11, id::LANTERN_WARM);
            }
        }
    }
}

fn votive_gates(put: &mut Put<'_>, plan: u32, roof: u16) {
    // The bells draw closer together as the procession climbs. Pass
    // under each gong, then turn left at the unlit iron striking block.
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    let stations: &[i32] = match plan {
        0 => &[-6, -2, 1, 4],
        1 => &[-5, 0, 4],
        _ => &[-4, 3],
    };
    for &z in stations {
        let foot = (z + 7) / 2;
        let top = foot + 6;
        for x in [8, 13] {
            put(x, 0, z, id::BASALT_PILLAR);
            post(put, x, z, 1, foot + 1, id::CINDER_BRICK);
            put(x, foot + 2, z, id::COPPER_PLATE);
            post(put, x, z, foot + 3, top - 1, id::CINDER_PLANK);
            put(x, top - 2, z - 1, id::LANTERN_WARM);
            put(x, top - 1, z - 1, rail);
        }
        for x in 8..=13 {
            put(x, top, z, roof);
            if x == 10 || x == 11 {
                put(
                    x,
                    top - 1,
                    z,
                    if x == 10 { id::CHIME } else { id::WICKLIGHT },
                );
            }
        }
        for x in [7, 14] {
            put(x, top, z, id::JASPER);
            put(x, top + 1, z, id::COPPER_PLATE);
        }
    }
    put(12, 6, 6, id::IRON_PLATE);
    put(12, 7, 6, id::ANVIL);
}

fn western_shrine(put: &mut Put<'_>, plan: u32, roof: u16) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    // Enter through either end of the silk screen. The short walkway
    // behind it looks down through amber windows on a retired forge.
    for z in -6..=1 {
        for x in -14..=-8 {
            let edge = z == -6 || x == -14 || x == -8;
            let block = if edge {
                id::BOUND_BEAM
            } else if x == -11 {
                id::FELT_RED
            } else {
                id::PARQUET
            };
            put(x, 8, z, block);
            if edge {
                put(x, 9, z, if z == -6 { id::GLASS_AMBER } else { rail });
            }
        }
        if z == -5 || z == 0 {
            for x in [-13, -9] {
                put(x, 0, z, id::DARK_BRICK);
                post(put, x, z, 1, 6, id::CINDER_LOG);
                put(x, 7, z, id::WICKLIGHT);
                post(
                    put,
                    x,
                    z,
                    9,
                    if z == -5 { 13 } else { 12 },
                    id::CINDER_PLANK,
                );
            }
        }
    }
    for x in -12..=-10 {
        post(
            put,
            x,
            -2,
            9,
            11,
            if x == -11 { id::JASPER } else { id::FELT_RED },
        );
        put(x, 12, -2, id::BOUND_BEAM);
        put(x, 0, -5, if x == -11 { id::KILN } else { id::CINDER_BRICK });
        if x != -11 {
            put(x, 1, -5, id::WICK);
            put(x, 9, -5, id::JASPER);
            put(x, 10, -5, id::LANTERN_ROSE);
        }
    }
    put(-11, 11, -1, id::SUNBELL_MOSAIC);
    for z in -4..=1 {
        for x in [-13, -9] {
            if z == 0 {
                continue;
            }
            put(x, 7, z, id::BOUND_BEAM);
            put(
                x,
                6,
                z,
                if z % 2 == 0 {
                    id::FELT_OCHRE
                } else {
                    id::FELT_RED
                },
            );
            if z % 2 != 0 {
                put(x, 5, z, id::FELT_RED);
            }
        }
    }
    for z in -4..=-1 {
        put(-13, 0, z, id::BASALT_BRICK);
        post(
            put,
            -13,
            z,
            1,
            3,
            if z % 2 == 0 {
                id::GLASS_AMBER
            } else {
                id::CINDER_PLANK
            },
        );
        put(-13, 4, z, id::BOUND_BEAM);
    }
    put(-11, 0, -1, id::ANVIL);
    put(-12, 0, -2, id::WORKBENCH);
    put(-10, 0, -2, id::COPPER_PLATE);
    eaves(put, (-11, 13, -2), 3, 4, roof);
    if plan == 2 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                post(
                    put,
                    dx - 11,
                    dz - 2,
                    16 + i32::from(dx == 0),
                    18,
                    if dx * dz == 0 {
                        id::GLASS_AMBER
                    } else {
                        id::JASPER
                    },
                );
            }
        }
        eaves(put, (-11, 19, -2), 2, 2, roof);
        put(-11, 22, -2, id::WICKLIGHT);
    }
}

fn great_bell(put: &mut Put<'_>, plan: u32) {
    // Hollow bronze shell with a flared skirt and four striking bosses.
    // The tongue hangs clear of the gallery and is visible from below.
    let chain = reg().fence_of(id::DARK_BRICK).unwrap();
    let foot = if plan == 1 { 11 } else { 10 };
    post(put, 0, 10, foot - 1, 15, chain);
    put(0, foot - 2, 10, id::JASPER);
    for y in foot..=16 {
        let (inner, outer) = match y {
            _ if y == foot => (8, 13),
            _ if y == foot + 1 => (5, 10),
            15 => (2, 5),
            16 => (0, 2),
            _ => (3, 5),
        };
        for x in -3i32..=3 {
            for dz in -3i32..=3 {
                let d = x * x + dz * dz;
                if !(inner..=outer).contains(&d) {
                    continue;
                }
                let b = if y == foot || y == 14 {
                    if x * dz == 0 {
                        id::WICKLIGHT
                    } else {
                        id::COPPER_PLATE
                    }
                } else if y == 12 && x * dz == 0 {
                    id::SUNMETAL_PLATE
                } else if y == foot + 1 || y == 15 {
                    id::OCHRE_BRICK
                } else {
                    id::COPPER_PLATE
                };
                put(x, y, 10 + dz, b);
            }
        }
    }
    for x in [-1, 1] {
        put(x, 17, 10, id::IRON_PLATE);
    }
}

fn belfry(put: &mut Put<'_>, plan: u32, roof: u16) {
    let chain = reg().fence_of(id::DARK_BRICK).unwrap();
    for side in [-1, 1] {
        let x = 6 * side;
        for z in [8, 12] {
            for y in 7..=17 {
                let b = match y {
                    7 | 15 => id::COPPER_PLATE,
                    8 | 14 => id::JASPER,
                    16 | 17 => id::BOUND_BEAM,
                    _ => id::CINDER_PLANK,
                };
                put(x, y, z, b);
            }
            put(x + side, 17, z, id::BOUND_BEAM);
            put(x + side, 16, z, id::JASPER);
        }
        // Split silk streamers, hung outside the bell's swing.
        for u in 5..=6 {
            for y in 10 + (u + side).rem_euclid(2)..=16 {
                let b = if y == 12 && u == 5 {
                    id::SUNBELL_MOSAIC
                } else {
                    id::FELT_RED
                };
                put(u * side, y, 7, b);
            }
        }
        post(put, x, 10, 7, 17, id::BASALT_PILLAR);
        for z in [9, 11] {
            put(x, 17, z, id::CINDER_LOG);
        }
        let span = if plan == 2 { 10 } else { 8 };
        for z in [6, 14] {
            post(put, span * side, z, 15, 19, chain);
            put(span * side, 14, z, id::LANTERN_WARM);
        }
    }
    for x in -6i32..=6 {
        for z in [8, 10, 12] {
            let b = if x == 0 {
                id::SUNBELL_MOSAIC
            } else {
                id::BOUND_BEAM
            };
            put(x, 18, z, b);
            if x.abs() == 6 {
                post(
                    put,
                    x,
                    z,
                    19,
                    19 + i32::from(plan == 2 && z == 10),
                    id::JASPER,
                );
            } else if z != 10 && x.abs() >= 4 {
                put(x, 17, z, id::CINDER_LOG);
            }
        }
    }
    eaves(put, (0, 19, 10), if plan == 2 { 10 } else { 8 }, 4, roof);
    if plan == 0 {
        // A low ridge with two horn tips.
        for side in [-1, 1] {
            post(put, 5 * side, 10, 23, 24, id::JASPER);
            put(6 * side, 24, 10, id::COPPER_PLATE);
            put(6 * side, 25, 10, id::LANTERN_WARM);
        }
    } else {
        // Twin lanterns or a broad second storey.
        let width: i32 = if plan == 1 { 2 } else { 5 };
        for x in -width..=width {
            for z in 9..=11 {
                if z == 10 && x.abs() != width {
                    continue;
                }
                let b = if x % 2 == 0 {
                    id::CINDER_LOG
                } else {
                    id::WICKLIGHT
                };
                post(put, x, z, 23, 24, b);
            }
        }
        eaves(put, (0, 25, 10), width + 2, 2, roof);
        put(0, 28, 10, id::COPPER_PLATE);
        put(0, 29, 10, id::LANTERN_WARM);
    }
}

// Hipped tile courses kick up at the four corners. A band of red trim
// follows the underside, visible both from the court and the upper walk.
fn eaves(put: &mut Put<'_>, (cx, y, cz): (i32, i32, i32), rx: i32, rz: i32, roof: u16) {
    for dx in -rx..=rx {
        for dz in -rz..=rz {
            let (a, b) = (rx - dx.abs(), rz - dz.abs());
            let course = a.min(b);
            let top = y + course.min(3) + (2 - a.max(b)).max(0);
            let block = if a == b || dz == 0 && a >= rz {
                id::COPPER_PLATE
            } else {
                roof
            };
            put(cx + dx, top, cz + dz, block);
            if course > 0 || top > y {
                put(
                    cx + dx,
                    top - 1,
                    cz + dz,
                    if course == 0 { id::JASPER } else { roof },
                );
            }
        }
    }
}
