//! Under Stormcrown's outstretched pinions the stair parts at the foot of
//! the palace. Follow the wind along the arcades to light the watch fires,
//! or turn back up the inner stair to the chapel behind the owl's eyes.

use super::{Put, flight};
use crate::block::{id, reg};

const SILVER: u16 = id::IRON_PLATE;
const LIGHT: u16 = id::CRYSTAL_CYAN;
const WHITE: u16 = id::MARBLE_POLISHED;
const NIGHT: u16 = id::DARK_BRICK;
const BLUE: u16 = id::FELT_INDIGO;

pub(super) fn build(h: u32, put: &mut Put<'_>) {
    // A tall central needle, a pair of tall gatehouses, or an entire
    // high rear ridge. The flag tails all blow in the same direction.
    let wind = if h & 16 == 0 { 1 } else { -1 };
    let (front, back, peak) = match h % 3 {
        0 => (16, 20, 29),
        1 => (24, 18, 26),
        _ => (18, 26, 28),
    };
    snowflake(put);
    for s in [-1, 1] {
        gallery(s, put);
        watch(s, put);
        flight(put, 0, 6, id::MARBLE_TILE, id::DARK_BRICK, |t, i| {
            (s * (t + 1), 11 + i)
        });
        flight(put, 6, 5, id::RIME_PLANK, id::MARBLE_TILE, |t, i| {
            (s * (13 - t), 15 + i)
        });
        tower(14 * s, -10, front, wind, put);
        tower(14 * s, 14, back, wind, put);
    }
    chapel(put);
    owl(put);
    tower(0, 14, peak, wind, put);
}

fn snowflake(put: &mut Put<'_>) {
    for z in -18i32..=18 {
        for x in -18i32..=18 {
            let (a, b) = (x.abs(), z.abs());
            let (u, v) = (a.max(b), a.min(b));
            let d = a * a + b * b;
            let block = if d <= 110 {
                // Branching silver rime, with light at the end of each arm.
                if d == 0 || matches!((u, v), (8, 0) | (6, 6) | (5, 2)) {
                    LIGHT
                } else if (90..=110).contains(&d) {
                    if v % 2 == 0 { SILVER } else { WHITE }
                } else if v == 0 || u == v || u == v + 3 && v <= 2 || u == 5 && v == 4 {
                    WHITE
                } else if d <= 5 || v == 1 || u == v + 1 {
                    id::DEEP_ICE
                } else if d >= 68 {
                    NIGHT
                } else {
                    BLUE
                }
            } else if z <= -11 && a <= 2 {
                match (a, z) {
                    (0, -11) => SILVER,
                    (0, -14 | -17) => LIGHT,
                    (2, _) => WHITE,
                    _ => BLUE,
                }
            } else if a == 18 || z == 18 || z < -15 || z < -13 && a > 7 {
                continue;
            } else if z > 9 && a == 0 || a == 14 && z > -11 {
                if z.rem_euclid(4) == 1 {
                    LIGHT
                } else {
                    id::DEEP_ICE
                }
            } else if a == 11 || b == 10 || a == 17 {
                NIGHT
            } else if (a + z).rem_euclid(6) == 0 {
                id::RIME_PLANK
            } else {
                id::MARBLE_TILE
            };
            put(x, -1, z, block);
        }
    }

    // Swept stone feathers and chimes flank the bell, repeated at a
    // much larger scale above the windows of the sanctuary.
    for s in [-1, 1] {
        for i in 0..=4 {
            let x = s * (i + 3);
            let top = [1, 2, 2, 4, 6][i as usize];
            for y in 0..=top {
                let b = if y == top {
                    WHITE
                } else if y + 1 == top {
                    LIGHT
                } else {
                    NIGHT
                };
                put(x, y, -11, b);
            }
            if i >= 2 {
                put(x, top + 1, -11, id::SNOW_COVER);
                put(x, top - 2, -12, SILVER);
            }
        }
        put(s * 5, 0, -13, SILVER);
        put(s * 5, 1, -13, id::LANTERN_CYAN);
        put(s * 7, 0, -12, id::CHIME);
        put(s * 7, 0, -13, id::TREADLE);
        put(s * 3, 0, -16, NIGHT);
        put(s * 3, 1, -16, id::LANTERN_CYAN);
        put(s * 3, -1, -16, id::MARBLE_TILE);
    }
    put(-4, 0, -13, id::WORKBENCH);
}

fn gallery(s: i32, put: &mut Put<'_>) {
    let rail = reg().fence_of(id::MARBLE_TILE).unwrap();
    // Two rows of lancets. Every bay has an open side exit at grade.
    for z in -13..=17 {
        for x in 11..=17 {
            let outer = x == 11 || x == 17;
            let edge = outer || z == -13 || z == 17;
            let stair = z >= 10 && x <= 12 || z >= 14 && x == 13;
            if !stair {
                let tile = if edge {
                    NIGHT
                } else if x == 14 {
                    BLUE
                } else {
                    id::RIME_PLANK
                };
                put(s * x, 5, z, tile);
                if (edge || x == 13 && z == 10) && z > -7 {
                    put(s * x, 6, z, rail);
                }
            }
            if !outer {
                continue;
            }
            let rib = (z + 13).rem_euclid(6);
            let depth = match rib {
                0 => 5,
                1 | 5 => 2,
                2 | 4 => 1,
                _ => 0,
            };
            if x == 11 && z >= 10 {
                continue;
            }
            for y in 5 - depth..5 {
                let b = if y == 0 || y == 4 {
                    NIGHT
                } else if y == 3 {
                    SILVER
                } else {
                    WHITE
                };
                put(s * x, y, z, b);
            }
            if rib == 3 {
                put(s * x, 4, z, LIGHT);
            }
            if rib == 0 && (-6..=5).contains(&z) {
                for y in 6..=9 {
                    put(s * x, y, z, if y == 8 { LIGHT } else { id::RIME_LOG });
                }
                put(s * x, 10, z, id::SNOW_COVER);
                // Silver-blue banners narrowing to a split point.
                if x == 11 && z == -1 {
                    continue;
                }
                let side = s * if x == 11 { 10 } else { 18 };
                for dz in -1i32..=1 {
                    for y in (7 - dz.abs())..=9 {
                        put(
                            side,
                            y,
                            z + dz,
                            if y == 9 {
                                SILVER
                            } else if dz == 0 {
                                LIGHT
                            } else {
                                BLUE
                            },
                        );
                    }
                }
            }
        }
    }
    for x in 7..=12 {
        for z in [10, 13] {
            for y in 0..(x - 2) / 2 {
                put(s * x, y, z, if x == 9 { LIGHT } else { id::FELL_BRICK });
            }
        }
        if x == 7 || x == 12 {
            for y in 0..6 + (12 - x) / 2 {
                put(
                    s * x,
                    y,
                    17,
                    if y == 4 { SILVER } else { id::BASALT_PILLAR },
                );
            }
        }
    }
    for z in [11, 17] {
        for y in 6..=10 {
            put(s * 17, y, z, if y == 9 { LIGHT } else { WHITE });
        }
        for x in 14..=16 {
            put(s * x, 10, z, NIGHT);
            put(s * x, 9, z, if x == 15 { LIGHT } else { WHITE });
        }
    }
}

fn watch(s: i32, put: &mut Put<'_>) {
    // At ground level each gatehouse has a small shelter. Upstairs, the
    // switches feed a pair of signal lamps under the front windows.
    for i in -3i32..=3 {
        for j in -3i32..=3 {
            let (x, z) = (s * (14 + i), j - 10);
            if i.abs().max(j.abs()) != 3 {
                continue;
            }
            for y in 0..=10 {
                if y == 5 || i.abs() == 3 && y < 5 {
                    continue;
                }
                let door = j == 3 && i.abs() <= 1 || j == -3 && i == 0 && y < 5;
                if door && (y % 6) <= 3 - i.abs() {
                    continue;
                }
                let b = if i.abs() == 3 && j.abs() == 3 {
                    if y == 9 { LIGHT } else { id::RIME_LOG }
                } else if y == 0 || y == 6 || y == 10 {
                    if y == 6 && j == -3 && i.abs() == 1 {
                        id::LAMP
                    } else {
                        NIGHT
                    }
                } else if i == 0 || j == 0 {
                    id::GLASS_TEAL
                } else if y == 4 || i.abs() == 2 || j.abs() == 2 {
                    WHITE
                } else {
                    id::LATTICE_GLASS
                };
                put(x, y, z, b);
            }
        }
    }
    for i in [-1, 1] {
        let x = s * (14 + i);
        put(x, 6, -12, id::SWITCH);
        put(x, 0, -12, id::BEDROLL);
    }
    put(s * 16, 0, -10, id::BOOKSHELF);
    put(s * 16, 1, -10, id::LANTERN_CYAN);
    put(s * 12, 0, -10, if s < 0 { id::LOOM } else { id::WORKBENCH });
    put(s * 12, 6, -10, id::ANVIL);
    put(s * 16, 6, -10, id::WORKBENCH);
}

fn chapel(put: &mut Put<'_>) {
    // A small barrel-vaulted crypt is visible through the foot of the
    // stair. Its cyan floor line continues directly above in the chapel.
    for x in -3i32..=3 {
        let a = x.abs();
        for z in 12..=17 {
            put(
                x,
                10,
                z,
                if a == 0 {
                    id::DEEP_ICE
                } else {
                    id::MARBLE_TILE
                },
            );
            if z < 14 {
                continue;
            }
            if a == 3 || z == 14 || z == 17 {
                for y in 0..=9 {
                    if z == 14 && a <= 1 && y <= 3 - a {
                        continue;
                    }
                    let b = if z == 17 && a <= 1 && (1..=4).contains(&y) {
                        if a == 0 { LIGHT } else { id::GLASS_TEAL }
                    } else if a == 3 && (z == 14 || z == 17) {
                        if y % 4 == 0 { SILVER } else { WHITE }
                    } else if y == 5 || y == 9 {
                        id::FELL_CARVED
                    } else {
                        NIGHT
                    };
                    put(x, y, z, b);
                }
            } else {
                put(x, 5 - a, z, id::FELL_CARVED);
            }
            if z == 17 || a == 3 && z == 14 {
                for y in 11..=16 {
                    let b = if a == 3 {
                        WHITE
                    } else if y == 11 || y == 16 {
                        SILVER
                    } else if y == 14 - a {
                        LIGHT
                    } else {
                        id::GLASS_TEAL
                    };
                    put(x, y, z, b);
                }
            }
        }
        for y in 11..=16 {
            put(
                x,
                y,
                12,
                if a == 2 && y > 12 {
                    id::GLASS_TEAL
                } else {
                    NIGHT
                },
            );
        }
    }
    for s in [-1, 1] {
        put(2 * s, 0, 15, id::BOOKSHELF);
        put(2 * s, 1, 15, id::LANTERN_CYAN);
        put(2 * s, 11, 13, id::RIME_LOG);
        put(2 * s, 12, 13, id::LANTERN_CYAN);
        put(s, 11, 14, reg().slab_of(id::RIME_PLANK).unwrap());
    }
}

fn owl(put: &mut Put<'_>) {
    // Two pointed windows behind deep silver brows. A keel projects
    // forward beneath them to catch the light even from the first stair.
    for x in -5i32..=5 {
        let a = x.abs();
        let brow = 16 + (a - 1).max(0);
        for y in 9 + a / 2..=brow {
            let d = (a - 3).abs() + (y - 14).abs();
            let b = if y == brow {
                WHITE
            } else if d == 0 {
                LIGHT
            } else if d == 1 {
                id::GLASS_TEAL
            } else if d == 2 {
                SILVER
            } else if a == 0 || y == 9 + a / 2 {
                WHITE
            } else {
                BLUE
            };
            put(x, y, 11, b);
            if y == brow {
                put(x, y, 10, if a == 0 { LIGHT } else { SILVER });
            } else if d == 2 {
                put(x, y, 10, if y > 14 { NIGHT } else { WHITE });
            } else if d == 0 {
                put(x, y, 10, LIGHT);
            } else if a == 0 && (11..=14).contains(&y) {
                put(x, y, 10, if y == 11 { SILVER } else { id::DEEP_ICE });
            }
        }
    }
    put(0, 13, 9, WHITE);
    put(0, 12, 9, SILVER);
    for s in [-1, 1] {
        for i in 0..=8 {
            let x = s * (6 + i);
            let top = 17 + (i - 3).max(0);
            let base = 10 + i / 2;
            // Each flight feather has a dark underside, a stripe of
            // luminous ice and a raised white ridge. Leave slits of sky.
            for y in base..=top {
                if i % 2 == 1 && y < base + 3 {
                    continue;
                }
                let b = if y == top || y == base {
                    WHITE
                } else if y == top - 1 {
                    LIGHT
                } else if y < top - 3 {
                    NIGHT
                } else {
                    BLUE
                };
                put(x, y, 11, b);
            }
            if i % 2 == 0 {
                for y in base..=top - 2 {
                    put(x, y, 10, if y == base + 1 { LIGHT } else { SILVER });
                }
                put(x, base, 9, id::DEEP_ICE);
                put(x, base - 1, 9, LIGHT);
            }
        }
    }
}

fn tower(cx: i32, cz: i32, peak: i32, wind: i32, put: &mut Put<'_>) {
    let start = if cx == 0 { 17 } else { 11 };
    let height = peak - start;
    // Open belfry between two flared eaves, then a tapering snow cap.
    // The taller profiles have longer windows and spires.
    let cornice = (height / 3).max(2);
    for dy in 0..=height - 2 {
        let y = start + dy;
        let r = if dy == 0 {
            4
        } else if dy == cornice {
            3
        } else if dy < cornice {
            2
        } else {
            (height - dy - 1).min(3)
        };
        for dx in -r..=r {
            for dz in -r..=r {
                let (a, b) = (dx.abs(), dz.abs());
                let (x, z) = (cx + dx, cz + dz);
                if a + b > r + r / 2 || cx == 0 && dy == 0 && dz <= -3 {
                    continue;
                }
                let edge = a.max(b) == r || a + b == r + r / 2;
                let block = if dy == 0 || dy == cornice {
                    if edge {
                        WHITE
                    } else if a + b >= 4 {
                        id::SLATE_SHINGLE
                    } else {
                        NIGHT
                    }
                } else if dy < cornice {
                    if !edge {
                        continue;
                    }
                    if a == 0 || b == 0 { LIGHT } else { WHITE }
                } else if !edge && r >= 3 && dy > cornice + 1 && height - dy > 4 {
                    continue;
                } else if a == 0 || b == 0 {
                    SILVER
                } else if a == b {
                    id::SNOW
                } else {
                    id::SLATE_SHINGLE
                };
                put(x, y, z, block);
                if r == 4 && a == 4 && b == 2 {
                    put(x, y + 1, z, id::DEEP_ICE);
                    put(x, y + 2, z, LIGHT);
                }
            }
        }
    }
    let pole = reg().fence_of(id::MARBLE_TILE).unwrap();
    put(cx, peak - 1, cz, pole);
    put(cx, peak, cz, id::LANTERN_CYAN);
    for i in 1..=4 {
        put(
            cx + wind * i,
            peak - 1,
            cz,
            if i == 3 { id::FELT_WHITE } else { BLUE },
        );
        if i == 2 {
            put(cx + wind * i, peak - 2, cz, BLUE);
        }
    }
}
