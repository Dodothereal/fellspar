//! An outside stair winding up a hollow paper lantern. The well through its
//! centre is the express way down. There is no ladder up the inside.

use super::{Point, Put, approach, post};
use crate::block::{id, reg};

pub(super) const LAMPS: [Point; 6] = [
    (0, 2, -3),
    (5, 8, 7),
    (-5, 12, 7),
    (-5, 16, -3),
    (5, 20, -3),
    (5, 24, 7),
];

struct Trim {
    roof: u16,
    silk: u16,
    pane: u16,
    stone: u16,
}

pub(super) fn build(h: u32, put: &mut Put<'_>) {
    let style = h % 3;
    let trim = match style {
        0 => Trim {
            roof: id::COPPER_PATINA,
            silk: id::FELT_RED,
            pane: id::GLASS_AMBER,
            stone: id::TRAVERTINE,
        },
        1 => Trim {
            roof: id::SLATE_SHINGLE,
            silk: id::FELT_TEAL,
            pane: id::GLASS_TEAL,
            stone: id::MARBLE_TILE,
        },
        _ => Trim {
            roof: id::CLAY_ROOF,
            silk: id::FELT_INDIGO,
            pane: id::GLASS_ROSE,
            stone: id::ROSE_BRICK,
        },
    };
    court(put, &trim, h);
    lightwell(put, &trim, style);
    flights(put, &trim);
    summit(put, &trim, style);
}

// The tower axis is two blocks behind the site centre. Increasing u is
// always uphill, r measures distance out from the wall on this face.
fn face(turn: i32, u: i32, r: i32) -> (i32, i32) {
    match turn % 4 {
        0 => (u, 2 - r),
        1 => (r, 2 + u),
        2 => (-u, 2 + r),
        _ => (-r, 2 - u),
    }
}

fn flights(put: &mut Put<'_>, trim: &Trim) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let slab = reg().slab_of(id::LANTERN_PLANK).unwrap();
    for x in -2..=2 {
        put(x, 0, -7, slab);
    }
    for turn in 0..=5 {
        // Every quarter after the short entry rises four blocks. There is a
        // four-wide landing at each corner and a level, one-cell jump across
        // the break at u=0. A short fall lands on thatch. The inside block
        // is higher so a missed jump can be retried from either side.
        let base = 4 * turn - 1;
        for u in if turn == 0 { -2 } else { -4 }..=8 {
            let gap = turn > 0 && u == 0;
            let rise = match u {
                -4 | -3 => 1,
                -2..=2 => 2,
                3 | 4 => 3,
                _ => 4,
            };
            let feet = base + rise;
            for r in 5..=9 {
                let (x, z) = face(turn, u, r);
                if r == 9 {
                    if turn == 0 && u < 3 {
                        continue;
                    }
                    // Glass at each break makes the drop readable from the
                    // run-up while closing the outside of the safety net.
                    if gap {
                        post(put, x, z, base - 1, feet - 1, trim.pane);
                    } else {
                        put(x, feet - 1, z, trim.roof);
                    }
                    put(x, feet, z, rail);
                } else if gap {
                    put(x, base - 1, z, id::THATCH);
                    if r == 5 {
                        put(x, base, z, id::LANTERN_PLANK);
                    }
                } else {
                    let b = match (r, u) {
                        (7, -1 | 1 | 7) | (6 | 8, -2 | 6) => id::MARBLE_TILE,
                        (7, _) => id::FELT_OCHRE,
                        (5, _) => id::BOUND_BEAM,
                        (8, _) => id::COPPER_PLATE,
                        _ => id::LANTERN_PLANK,
                    };
                    put(x, feet - 1, z, b);
                    if feet > 1 && (u.abs() % 2 == 1 || r == 5) {
                        put(x, feet - 2, z, id::DUSK_PLANK);
                    }
                }
            }
        }

        // Wrap the rail round the outside of the turn. The summit instead
        // continues straight on to a broad observation deck.
        let top = base + 4;
        for r in 5..=9 {
            let (x, z) = face(turn, 9, r);
            put(x, top - 1, z, trim.roof);
            put(x, top, z, if r == 9 { id::BOUND_BEAM } else { rail });
            if r == 9 {
                put(x, top + 1, z, id::LANTERN_WARM);
            }
        }
        // Corbel the far corner back to the tower. A page of coloured
        // silk hangs below each bay, well clear of the previous turn.
        for n in 0..=3 {
            let (x, z) = face(turn, 4 + n, 4 + n);
            let y = top - 5 + n;
            post(put, x, z, y.max(0), top - 2, id::BOUND_BEAM);
            if n > 0 && y > 0 {
                let (x, z) = face(turn, 3 + n, 4 + n);
                put(x, y, z, id::COPPER_PLATE);
            }
        }
        if turn > 0 {
            for u in 6..=8 {
                let (x, z) = face(turn, u, 8);
                post(put, x, z, top - 4 - i32::from(u == 7), top - 2, trim.silk);
                put(
                    x,
                    top - 3,
                    z,
                    if u == 7 {
                        id::FELT_WHITE
                    } else {
                        id::FELT_OCHRE
                    },
                );
            }
        }
    }

    for (x, y, z) in LAMPS {
        put(x, y - 2, z, id::COPPER_PLATE);
        put(x, y - 1, z, id::FELL_CARVED);
    }
}

fn lightwell(put: &mut Put<'_>, trim: &Trim, style: u32) {
    // The full inside of the lantern is open to the plunge pool. Its sides
    // are flush, even behind the lit glass ribs. Two doors lead back out.
    for x in -3i32..=3 {
        for v in -3i32..=3 {
            let b = match x.abs() + v.abs() {
                0 | 3 => id::CRYSTAL_CYAN,
                1 | 2 => id::MARBLE_POLISHED,
                _ => id::AZURE_TILE,
            };
            put(x, -5, v + 2, b);
            post(put, x, v + 2, -4, -1, id::WATER);
        }
    }
    for turn in 0..4 {
        for u in -4i32..4 {
            let (x, z) = face(turn, u, 4);
            let d = u.abs();
            post(put, x, z, -4, -1, id::AZURE_TILE);
            for y in 0..=21 {
                if matches!(turn, 2 | 3) && d <= 1 && y < 3 {
                    continue;
                }
                let row = (y + 1) % 8;
                let b = if turn == 0 && d <= 1 && (1..=3).contains(&y) {
                    // A shadow box sets off the first gold lamp, including
                    // in the variant with sun-coloured glass behind it.
                    id::DARK_BRICK
                } else if d == 4 {
                    if row == 0 {
                        id::COPPER_PLATE
                    } else {
                        id::BASALT_PILLAR
                    }
                } else if row == 0 || y == 0 {
                    id::DUSK_PLANK
                } else if d == 3 {
                    if row == 4 {
                        id::WICKLIGHT
                    } else {
                        id::BOUND_BEAM
                    }
                } else if d + (row - 4i32).abs() <= 2 {
                    // Three leaded-glass designs: a sun, a lozenge, a cross.
                    match (style, d, row) {
                        (_, 0, 4) => id::WICKLIGHT,
                        (0, 1, 3 | 5) | (1, 0, _) | (2, _, 4) => id::GLASS_AMBER,
                        (2, 0, _) => id::LATTICE_GLASS,
                        _ => trim.pane,
                    }
                } else if d == 0 {
                    id::LATTICE_GLASS
                } else if row == 1 || row == 7 {
                    trim.stone
                } else {
                    id::LIME_PLASTER
                };
                put(x, y, z, b);
            }
        }
        // Brackets carry the outside stair across the windows. Leave the
        // bottom of each hanging silk above the lower flight's jump arc.
        let top = [13, 17, 21, 9][turn as usize];
        for u in -3i32..=3 {
            let (x, z) = face(turn, u, 5);
            put(
                x,
                top,
                z,
                if u == 0 {
                    id::FELL_CARVED
                } else {
                    id::DUSK_PLANK
                },
            );
            if u.abs() == 3 {
                put(x, top - 1, z, id::COPPER_PLATE);
                let hem = if turn == 3 { 6 } else { top - 5 };
                post(put, x, z, hem + 1, top - 2, trim.silk);
                put(x, hem, z, id::WICKLIGHT);
            } else if u.abs() == 2 {
                put(x, top - 1, z, id::BOUND_BEAM);
            }
        }
    }
}

fn summit(put: &mut Put<'_>, trim: &Trim, style: u32) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    // An apron links the last lamp to a railed viewing walk. The only gap
    // in the inner rail is at the broad blue strip leading to the water.
    // Stop flush at x=4. The inside recovery step of the final jump is
    // directly beside this wall and needs the full arc above x=5.
    for x in -5i32..=4 {
        for v in -5i32..=9 {
            let (a, r) = (x.abs(), x.abs().max(v.abs()));
            if r < 3 || (v < 0 && a + v.abs() >= 10) {
                continue;
            }
            let spout = a <= 1 && v >= 3;
            let edge = v == 9 || x == -5 || v == -5 || (x == 4 && v < 5);
            let b = if spout {
                if x == 0 {
                    id::GLASS_TEAL
                } else {
                    id::AZURE_TILE
                }
            } else if edge || r == 3 {
                id::COPPER_PLATE
            } else {
                id::PARQUET
            };
            put(x, 22, v + 2, b);
            if edge || (r == 3 && !spout) {
                put(x, 23, v + 2, rail);
            }
        }
    }
    for s in [-1, 1] {
        for v in 5..=8 {
            post(put, 3 * s, 2 + v, 13 + v, 21, id::BOUND_BEAM);
        }
        put(2 * s, 23, 6, id::BASALT_PILLAR);
        put(2 * s, 24, 6, id::LANTERN_CYAN);
        for t in [-1, 1] {
            post(put, 4 * s, 2 + 4 * t, 23, 26, id::BOUND_BEAM);
            put(4 * s, 26, 2 + 3 * t, trim.silk);
            put(3 * s, 26, 2 + 4 * t, trim.silk);
        }
    }

    // One of three high crowns: an octagonal bell cap, a wide square
    // canopy with raised tips, or two crossing ridges with cut-away eaves.
    for x in -6i32..=6 {
        for v in -6i32..=6 {
            let (a, b) = (x.abs(), v.abs());
            let (r, d) = (a.max(b), a + b);
            let lift = match style {
                0 if d <= 9 => (6 - r).min(2),
                1 if d <= 11 => i32::from(r <= 4 || d >= 10) + i32::from(r <= 2),
                2 if r <= 4 || a.min(b) <= 2 => 2 - a.min(b).min(2),
                _ => continue,
            };
            let beam = x == 0 || v == 0 || a == b;
            let base = if r <= 2 {
                trim.pane
            } else if beam {
                id::DUSK_PLANK
            } else {
                trim.roof
            };
            put(x, 27, v + 2, base);
            if lift > 0 {
                put(
                    x,
                    27 + lift,
                    v + 2,
                    if beam { id::COPPER_PLATE } else { trim.roof },
                );
            }
            if lift == 2 && beam {
                put(
                    x,
                    28,
                    v + 2,
                    if r <= 1 {
                        id::WICKLIGHT
                    } else {
                        id::BOUND_BEAM
                    },
                );
            }
        }
    }
}

fn court(put: &mut Put<'_>, trim: &Trim, h: u32) {
    // The surveyor's compass rose continues under the elevated walks.
    for x in -13i32..=13 {
        for z in -12i32..=14 {
            let (a, b) = (x.abs(), (z - 2).abs());
            let d = a.max(b) * 2 + a.min(b);
            if d <= 28 || (a <= 5 && z <= -8) {
                let ground = match d {
                    21 | 22 | 27 | 28 => trim.stone,
                    _ if a == b || a == 0 || b == 0 => id::AZURE_TILE,
                    _ if a + b == 14 => id::COPPER_PLATE,
                    _ => id::RIVER_PAVING,
                };
                put(x, -1, z, ground);
            }
        }
    }
    approach(put, id::RIVER_PAVING, trim.stone, id::AZURE_TILE);
    for s in [-1, 1] {
        for x in 3..=5 {
            put(s * x, -1, -10, id::PARQUET);
        }
        put(4 * s, -1, -10, id::COPPER_PLATE);
        for z in [-11, -9] {
            put(5 * s, 0, z, id::FELL_CARVED);
            put(
                5 * s,
                1,
                z,
                if z == -11 {
                    id::LANTERN_WARM
                } else {
                    id::SUNBELL
                },
            );
        }

        // Tall festival lanterns behind the tower, shorter ones flanking
        // the court entrance. Their roofs and skirts change with the wind.
        for (x, z, high) in [(12 * s, 10, true), (9 * s, -10, false)] {
            let n = if high { 8 + (h >> 8 & 3) as i32 } else { 2 };
            let tall = if high { 4 } else { 2 };
            post(put, x, z, 0, n, id::BOUND_BEAM);
            for u in -2i32..=2 {
                for v in -2i32..=2 {
                    let r = u.abs().max(v.abs());
                    let d = u.abs() + v.abs();
                    if r <= 1 {
                        put(x + u, 0, z + v, trim.stone);
                        put(x + u, n, z + v, id::DUSK_PLANK);
                        for y in 1..=tall {
                            let b = match d {
                                0 => id::WICKLIGHT,
                                2 => id::COPPER_PLATE,
                                _ if y == tall => trim.silk,
                                _ => trim.pane,
                            };
                            put(x + u, n + y, z + v, b);
                        }
                    }
                    if d <= if high { 3 } else { 2 } {
                        put(x + u, n + tall + 1, z + v, trim.roof);
                    }
                }
            }
            put(x, n + tall + 2, z, id::COPPER_PLATE);
            if high {
                for side in [-1, 1] {
                    post(put, x + side, z - 1, n - 3, n - 1, trim.silk);
                    put(x + side, n - 4, z - 1, id::FELT_OCHRE);
                }
            }
        }
    }

    // One exit opens into a chart room tucked below the third flight. The
    // other emerges by the bellows and kilns that lit the paper beacons.
    for x in -12..=-5 {
        for z in -2..=6 {
            put(x, -1, z, if x == -12 { trim.stone } else { id::PARQUET });
            if (x == -12 || x == -5) && (z == -2 || z == 6) {
                post(put, x, z, 0, 4, id::BOUND_BEAM);
            } else if x == -12 || (z == 6 && x < -8) {
                put(x, 0, z, trim.stone);
                post(
                    put,
                    x,
                    z,
                    1,
                    3,
                    if z % 2 == 0 {
                        id::TIMBER_FRAME
                    } else {
                        trim.pane
                    },
                );
            }
            let beam = z == 2 || x == -8;
            put(x, 4, z, if beam { id::BOUND_BEAM } else { trim.roof });
        }
    }
    for z in [-1, 5] {
        put(-11, 0, z, id::WORKBENCH);
        put(-10, 0, z, id::LOOM);
        put(-10, 1, z, id::LANTERN_WARM);
    }
    for x in -9..=-6 {
        post(put, x, -2, 3, 4, id::DUSK_PLANK);
        put(x, 0, 5, id::BOOKSHELF);
    }
    for s in [-1, 1] {
        put(3 * s, 0, 8, id::KILN);
        put(3 * s, 1, 8, id::WICKLIGHT);
        put(3 * s, 0, 9, id::ANVIL);
        put(3 * s, 0, 10, id::WORKBENCH);
    }
}
