//! Thornback's lists. The stairs divide the raked seats, meet on a drinking
//! porch and continue behind the carved hunt screen to the winter stores.

use super::{Put, post, tread};
use crate::block::{id, reg};
use crate::noise::mix;

pub(super) fn build(put: &mut Put<'_>, h: u32) {
    let plan = h % 3;
    let colours = if h & 16 == 0 {
        id::FELT_MOSS
    } else {
        id::FELT_RED
    };
    for z in -14i32..=14 {
        for x in -13i32..=13 {
            let (a, b) = (x.abs(), z.abs());
            let r = a * a + b * b;
            let block = if z <= -8 && a <= 2 {
                match (a, z) {
                    (0, -8) => id::SUNBELL_MOSAIC,
                    (1, -8) | (0, -9) => id::WICKLIGHT,
                    (2, _) => id::CINDER_LOG,
                    _ if (a + z) % 3 == 0 => id::FELT_OCHRE,
                    _ => colours,
                }
            } else if r <= 63 {
                // Inlaid ivory tusks curl around a split hoof, inside a
                // course of end grain with eight copper trail markers.
                match (a, z) {
                    (1, -2..=0) | (2, 0..=1) | (1, 2) => id::CINDER_LOG,
                    (1..=3, 3) | (3..=4, 2) | (4, -2..=1) | (3, -3) => id::CHALK_BRICK,
                    _ if r <= 26 => id::PARQUET,
                    _ if r <= 38 => id::WOVEN_RUSHES,
                    _ if r <= 50 && (a == b || a.min(b) == 0) => id::COPPER_PLATE,
                    _ if r <= 50 => id::FEN_LOG,
                    _ => id::FELT_MOSS,
                }
            } else if z >= 8 && a <= 8 {
                if a <= 1 {
                    id::PARQUET
                } else {
                    id::LANTERN_PLANK
                }
            } else if a == 13 && (-5..=2).contains(&z) {
                id::MOSS_SWARD
            } else if a >= 8 && (-6..=9).contains(&z) {
                id::MOSSY_BRICK
            } else if (-9..=11).contains(&x) && a >= 3 && (-13..=-10).contains(&z) {
                if a == 5 && z == -11 {
                    id::BOUND_BEAM
                } else {
                    id::WOVEN_RUSHES
                }
            } else if a <= 2 || (-9..=-6).contains(&z) && a <= 11 {
                id::RIVER_PAVING
            } else if a + b <= 19 {
                id::MOSS_SWARD
            } else {
                continue;
            };
            put(x, -1, z, block);
        }
    }

    for side in [-1, 1] {
        let mut wing = |x: i32, y, z, b| put(side * x, y, z, b);
        gate(&mut wing, side, colours);
        stand(&mut wing, plan, side, colours);
        oak(&mut wing, mix(side, 7, 8, h), plan);
    }
    lodge(put, plan);
}

fn gate(put: &mut Put<'_>, side: i32, colours: u16) {
    let rail = reg().fence_of(id::CINDER_PLANK).unwrap();
    // A matched pair of sweeping tusks at the gong, strapped to oak shoes.
    for (x, y, top) in [(3, 1, 2), (4, 2, 4), (3, 4, 5)] {
        post(put, x, -8, y, top, id::MARBLE_POLISHED);
    }
    put(3, 0, -8, id::BOUND_BEAM);
    put(4, 1, -8, id::COPPER_PLATE);
    put(4, 0, -8, id::CINDER_LOG);
    put(3, 0, -9, id::CINDER_LOG);
    put(3, 1, -9, id::LANTERN_WARM);
    put(4, 4, -9, id::FEN_LEAF);
    put(4, 3, -9, id::HANGING_VINE);
    put(3, 5, -9, id::GOLD_LEAF);

    if side < 0 {
        // Quartermaster's fly, pitched away from the runway.
        for x in 4..=9 {
            for z in -13..=-10 {
                let peak = 6 - (x - 4) / 2;
                let b = if z % 2 == 0 { colours } else { id::FELT_WHITE };
                put(x, peak, z, b);
                if x == 9 || x == 5 || x == 7 {
                    put(x, peak - 1, z, if x == 9 { id::FELT_OCHRE } else { b });
                }
            }
        }
        for z in [-13, -10] {
            post(put, 4, z, 0, 5, rail);
            post(put, 9, z, 0, 2, id::BOUND_BEAM);
        }
        put(5, 0, -10, id::CINDER_LOG);
        put(5, 1, -10, id::LANTERN_WARM);
        put(7, 0, -10, id::WORKBENCH);
        put(8, 0, -10, id::LOOM);
        put(8, 0, -12, id::ANVIL);
        return;
    }

    // Double-faced archery butts with straw cores and splayed feet.
    for cx in [6, 10] {
        for dx in -1i32..=1 {
            for y in 1..=3 {
                let d = dx.abs() + (y - 2i32).abs();
                let face = [id::FELT_RED, id::FELT_WHITE, id::FELT_OCHRE][d as usize];
                put(cx + dx, y, -12, face);
                put(cx + dx, y, -13, id::THATCH);
                put(cx + dx, y, -14, face);
            }
            if dx != 0 {
                put(cx + dx, 0, -12, rail);
                put(cx + dx, 0, -13, rail);
            }
        }
        put(cx, 4, -12, id::LANTERN_WARM);
    }
    put(8, 0, -11, id::THATCH);
    put(9, 0, -11, id::WOVEN_RUSHES);
    put(9, 1, -11, id::THATCH);
}

fn stand(put: &mut Put<'_>, plan: u32, side: i32, colours: u16) {
    let rail = reg().fence_of(id::CINDER_PLANK).unwrap();
    let seat = reg().slab_of(id::LANTERN_PLANK).unwrap();
    for z in -5..=2 {
        for x in 10..=11 {
            tread(put, x, z, z + 5, id::LANTERN_PLANK, id::CINDER_LOG);
        }
        for x in [9, 12] {
            let y = (z + 5) / 2;
            post(
                put,
                x,
                z,
                0,
                y,
                if x == 9 {
                    id::FEN_PLANK
                } else {
                    id::BOUND_BEAM
                },
            );
            put(
                x,
                y + 1,
                z,
                if z == -5 || z == 2 {
                    id::LANTERN_WARM
                } else {
                    rail
                },
            );
        }
        if z.rem_euclid(4) != 2 {
            put(8, 0, z, seat);
        }
    }
    for z in 3..=9 {
        for x in 8..=13 {
            if x == 8 && z >= 8 {
                continue;
            }
            let edge = x == 8 || x == 13 || z == 9 || z == 3 && !(10..=11).contains(&x);
            put(x, 3, z, if edge { id::BOUND_BEAM } else { id::PARQUET });
            if edge {
                put(x, 4, z, rail);
                if (x == 8 || x == 13) && (z == 3 || z == 7 || z == 9) {
                    post(put, x, z, 0, 2, id::CINDER_LOG);
                }
            }
        }
    }
    put(9, 4, 5, seat);
    put(9, 4, 6, seat);
    put(12, 4, 8, id::WOVEN_RUSHES);
    put(12, 5, 8, id::LANTERN_GREEN);

    // A berry hedge against the back of the tiers, with two stumps at
    // the picking end. Keep the entrance to both flights open.
    let covered = plan != 0 || side < 0;
    let front = if plan == 2 { -6 } else { -2 };
    for z in -5..=1 {
        if covered && z == front {
            continue;
        }
        let b = match z {
            -5 | -4 => id::FEN_LOG,
            -3 | 0 => id::BRAMBLEBERRY,
            _ => id::FEN_LEAF,
        };
        put(13, 0, z, b);
        if z == -2 || z == 1 {
            put(13, 1, z, id::LANTERN_LEAF);
        }
    }

    // One visiting team, both teams, or a full pair of long striped roofs.
    if !covered {
        return;
    }
    for z in front..=2 {
        for x in 8i32..=13 {
            let high = 9 - (x - 10).abs();
            let b = if (z - front) % 3 == 1 {
                id::FELT_WHITE
            } else {
                colours
            };
            put(x, high, z, b);
            if x != 13 && x != 8 {
                put(x, high - 1, z, b);
            } else if z == front || z == 2 {
                post(put, x, z, 0, high - 1, id::BOUND_BEAM);
            } else {
                put(x, high - 1, z, id::FELT_OCHRE);
            }
        }
    }
    post(put, 10, front, 10, 13, rail);
    put(11, 13, front, colours);
    put(12, 13, front, colours);
    put(11, 12, front, id::FELT_OCHRE);
}

fn oak(put: &mut Put<'_>, h: u32, plan: u32) {
    // An old pollard comes right through each stand. The broken outer
    // branch carries a lamp over the seats, the inner one trails vines.
    let top = [14, 11, 16][plan as usize] + (h % 3) as i32;
    post(put, 12, 5, 0, 2, id::FEN_LOG);
    post(put, 12, 5, 4, top - 1, id::FEN_LOG);
    post(put, 12, 6, 4, 8, id::FEN_ROOT);
    post(put, 11, 5, 8, 10, id::FEN_ROOT);
    put(10, 8, 5, id::FEN_ROOT);
    put(10, 7, 5, id::LANTERN_WARM);
    for x in 8..=10 {
        put(x, 10, 5, id::FEN_ROOT);
    }
    let leaf = if h & 4 == 0 {
        id::LANTERN_LEAF
    } else {
        id::GOLD_LEAF
    };
    // Fork over the pennant. A low branch sweeps towards the arena and
    // a broader high crown spills over the front edge of the canopy.
    for (z, y) in [(4, top - 4), (3, top - 3), (2, top - 2)] {
        post(put, 12, z, y, y + 1, id::FEN_ROOT);
    }
    for (cx, cy, cz, r) in [(11i32, top, 3i32, 3), (8, 11, 5, 2)] {
        for x in cx - r..=cx + r {
            for z in cz - r..=cz + r {
                let d = (x - cx).pow(2) + (z - cz).pow(2);
                if d > r * r + 1 || (x == 6 && z == 6) {
                    continue;
                }
                let roll = mix(x, cy, z, h);
                let low = cy - i32::from(d > 1 && roll & 1 == 0 && x != 12 && z != 5);
                let high = cy + i32::from(d < r * r) + i32::from(d <= r - 2);
                // Where the two crowns meet, leave the low branch intact.
                let overlap = r == 3 && (x - 8).pow(2) + (z - 5).pow(2) <= 5;
                post(
                    put,
                    x,
                    z,
                    if overlap { low.max(13) } else { low },
                    high,
                    if d < r * r { leaf } else { id::FEN_LEAF },
                );
                if !overlap && d >= r * r && roll & 6 == 0 && low >= 12 {
                    post(put, x, z, low - 2, low - 1, id::HANGING_VINE);
                }
            }
        }
    }
    for (x, z) in [(11, 10), (12, 10), (10, 11), (11, 11), (10, 12)] {
        put(x, -1, z, id::MOSS_SWARD);
        put(
            x,
            0,
            z,
            if (x + z) % 2 == 0 {
                id::BRAMBLEBERRY
            } else {
                id::CAVE_FERN
            },
        );
    }
}

fn lodge(put: &mut Put<'_>, plan: u32) {
    let rail = reg().fence_of(id::CINDER_PLANK).unwrap();
    // Single high ridge, paired gables, or a steep central lantern with
    // low side aisles. A dark fascia traces the eaves on both faces.
    let ridge = match plan {
        0 => [20, 19, 17, 15, 13, 12, 11, 10, 9],
        1 => [16, 17, 19, 20, 18, 15, 12, 10, 9],
        _ => [23, 21, 18, 15, 12, 11, 10, 9, 9],
    };
    for x in -8i32..=8 {
        let a = x.abs();
        let top = ridge[a as usize];
        let under = top
            .min(ridge[(a - 1).max(0) as usize])
            .min(ridge[(a + 1).min(8) as usize]);
        if a <= 6 {
            trophy(put, x, under, top);
        }
        for z in 8..=14 {
            let beam = z == 8 || z == 14 || a == 8 || top == ridge[3].max(ridge[0]);
            post(
                put,
                x,
                z,
                under,
                top,
                if beam { id::CINDER_LOG } else { id::THATCH },
            );
            if z == 14 {
                continue;
            }
            put(
                x,
                3,
                z,
                match (a, z) {
                    (0, 12) => id::SUNBELL_MOSAIC,
                    (_, 8 | 13) | (8, _) => id::BOUND_BEAM,
                    (0..=2, 11..=12) => id::FELT_MOSS,
                    _ => id::PARQUET,
                },
            );
            if z == 8 {
                if a < 8 {
                    put(x, 4, z, if a % 3 == 0 { id::CINDER_LOG } else { rail });
                    if a % 3 == 0 {
                        put(x, 5, z, id::LANTERN_WARM);
                    }
                }
                continue;
            }
            let frame = (z == 9 || z == 13) && (a == 7 || a == 3);
            // The through passage below the loft also serves the work bays.
            if frame {
                post(put, x, z, 0, 2, id::BOUND_BEAM);
            } else if (z == 13 && (2..7).contains(&a)) || (a == 7 && z > 9) {
                for y in 0..=2 {
                    let b = [id::MOSSY_BRICK, id::LATTICE_GLASS, id::TIMBER_FRAME][y as usize];
                    put(x, y, z, b);
                }
            }
            if a >= 8 {
                continue;
            }
            let wall = z == 13 || (a == 7 && z >= 10);
            let screen = z == 10 && a <= 3;
            let gable = z == 9 || wall;
            let foot = if wall || screen { 4 } else { 7 };
            let end = if gable {
                under
            } else if screen {
                8
            } else {
                7
            };
            for y in foot..end {
                let b = if frame || y == 7 || (screen && a == 3) || (gable && a == 0 && y > 8) {
                    id::BOUND_BEAM
                } else if screen {
                    if a == 0 && y == 5 {
                        id::WICKLIGHT
                    } else {
                        id::TIMBER_FRAME
                    }
                } else if y == 5 || y == 6 || (y > 8 && a == 1) {
                    if (a + y) % 4 == 0 {
                        id::WICKLIGHT
                    } else {
                        id::GLASS_AMBER
                    }
                } else if y % 3 == 0 || a == 7 {
                    id::TIMBER_FRAME
                } else {
                    id::LIME_PLASTER
                };
                put(x, y, z, b);
            }
        }
    }
    for side in [-1, 1] {
        let x = 5 * side;
        put(x, 0, 12, if side < 0 { id::WORKBENCH } else { id::KILN });
        put(x - side, 0, 12, id::CINDER_LOG);
        put(x - side, 1, 12, id::LANTERN_WARM);
        put(x + side, 0, 12, if side < 0 { id::ANVIL } else { id::LOOM });
        put(x, 0, 10, reg().slab_of(id::CINDER_PLANK).unwrap());
        put(x, 4, 12, id::BEDROLL);
        put(x + side, 4, 12, id::BOOKSHELF);
        put(side * 2, 4, 12, id::WOVEN_RUSHES);
        put(side * 2, 5, 12, id::THATCH);
        put(side * 2, 6, 12, id::LANTERN_GREEN);
        put(side * 2, 2, 9, id::WICKLIGHT);
        // Carved, upswept ridge ends.
        let peak = if plan == 1 { side * 3 } else { 0 };
        let y = ridge[peak.unsigned_abs() as usize];
        post(put, peak + side, 8, y, y + 1, id::FEN_LOG);
        post(put, peak + 2 * side, 8, y + 1, y + 2, id::FEN_ROOT);
        put(peak + 2 * side, y + 3, 8, id::GOLD_LEAF);
    }
}

// Carved in relief above the porch. Read each row from the centre out:
// bristles, copper brows, lit eyes, a projecting muzzle and ivory hooks.
fn trophy(put: &mut Put<'_>, x: i32, under: i32, top: i32) {
    const MASK: [&[u8; 7]; 9] = [
        b".D..DD.", b"DD.DRD.", b"RDDDD..", b"BRRBD..", b"BDWD..I", b"BBBBD.I", b"RDRBDII",
        b"RRRBII.", b"BBBI...",
    ];
    let a = x.unsigned_abs() as usize;
    for (i, row) in MASK.iter().enumerate() {
        let y = 17 - i as i32;
        let b = match row[a] {
            b'D' => id::DUSK_LOG,
            b'R' => id::CINDER_PLANK,
            b'B' => id::CINDER_LOG,
            b'W' => id::WICKLIGHT,
            b'I' => id::MARBLE_POLISHED,
            _ => continue,
        };
        let z = if b == id::MARBLE_POLISHED || (y <= 11 && a <= 2) {
            6
        } else {
            7
        };
        // The dark roof fascia already backs part of the carving.
        let back = if (under..=top).contains(&y) { 7 } else { 8 };
        for at in z..=back {
            put(x, y, at, if at == z { b } else { id::CINDER_LOG });
        }
    }
}
