//! A walkable astronomical instrument. The court is a horizontal sundial,
//! the hour face a vertical one. Its axle runs back into a small star room.

use super::{Put, flight};
use crate::block::{id, reg};

const GOLD: u16 = id::SUNMETAL_PLATE;
const BRASS: u16 = id::COPPER_PLATE;
const BLUE: u16 = id::AZURE_TILE;

pub(super) fn build(h: u32, put: &mut Put<'_>) {
    let season = (h % 3) as i32;
    let hub = 15 + season;
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    pavement(put);
    workshops(put);
    for s in [-1, 1] {
        let noon = season == 1;
        let tall = s == season - 1;
        // A low pair of orreries, or a high open armillary opposed by a
        // short glazed sun cage. Both are visible above the entrance.
        orrery(
            s,
            if noon {
                13
            } else if tall {
                18
            } else {
                10
            },
            noon || tall,
            put,
        );
        flight(put, 0, 5, id::OCHRE_BRICK, id::DARK_BRICK, |t, i| {
            (s * (14 + i), -6 + t)
        });
        flight(put, 5, 5, id::COPPER_PLATE, id::DARK_BRICK, |t, i| {
            (s * (12 - t), 14 + i)
        });
        let height = hub - 5 + if tall { 2 } else { 0 };
        escapement(s, height, rail, put);
    }
    clock(hub, h, put);
    observatory(hub, rail, put);
}

fn pavement(put: &mut Put<'_>) {
    for z in -18i32..=17 {
        for x in -18i32..=18 {
            let (a, b) = (x.abs(), z.abs());
            let (u, v) = (a.max(b), a.min(b));
            let d = a * a + b * b;
            let block = if d <= 110 {
                // Compass in a double chapter ring. Gold cardinal points
                // taper all the way to the hour marks, copper to the halves.
                if d == 0 || (u, v) == (7, 7) || (u, v) == (10, 0) {
                    id::WICKLIGHT
                } else if d <= 4 {
                    id::SUNBELL_MOSAIC
                } else if v == 0 || v == 1 && u <= 5 {
                    GOLD
                } else if (90..=110).contains(&d) {
                    // Matt brick at the edge. Polished gold here glared
                    // under the red and white warnings of the duel.
                    id::OCHRE_BRICK
                } else if u == v || d <= 10 || (u == 8 && v % 2 == 0) {
                    BRASS
                } else if u == 2 * v || (72..=89).contains(&d) {
                    id::TRAVERTINE
                } else if v == 1 || u == v + 1 {
                    id::DARK_BRICK
                } else {
                    BLUE
                }
            } else if z <= -11 && a <= 2 {
                match (a, z) {
                    (0, -11) => GOLD,
                    (0, _) if z % 2 == 0 => id::WICKLIGHT,
                    (0, _) | (2, _) => id::SUNBELL_MOSAIC,
                    _ => BLUE,
                }
            } else if a + b > 31 || (z == -18 && a > 2) || a == 18 && z < 5 {
                continue;
            } else if (z == -15 && a < 10) || a == 12 || z == 12 {
                if (a + z) % 4 == 0 { BRASS } else { id::OCHRE_BRICK }
            } else if [11, 13, 17].contains(&a) || [11, 13, 17].contains(&b) {
                if a % 4 == 0 || b % 4 == 0 {
                    BLUE
                } else {
                    id::OCHRE_BRICK
                }
            } else {
                id::TRAVERTINE
            };
            put(x, -1, z, block);
        }
    }

    // Twin gnomons with niches for the bell's two flame-coloured lamps.
    for s in [-1, 1] {
        for a in 3..=6 {
            for y in 0..=a - 2 {
                let b = if y == 0 {
                    BLUE
                } else if y == a - 2 {
                    GOLD
                } else {
                    BRASS
                };
                put(s * a, y, -11, b);
            }
            put(
                s * a,
                0,
                -12,
                if a == 4 {
                    id::WICKLIGHT
                } else {
                    id::OCHRE_BRICK
                },
            );
        }
        put(s * 3, 2, -11, id::LANTERN_WARM);
        put(s * 6, 5, -11, id::SUNBELL_MOSAIC);
        put(s * 6, 6, -11, id::LANTERN_WARM);
        put(s * 6, 0, -15, id::DARK_BRICK);
        put(s * 6, 1, -15, id::LANTERN_WARM);
        put(s * 5, 0, -14, BLUE);
        put(s * 5, 1, -14, id::SUNBELL_MOSAIC);
    }
    put(-5, 0, -15, id::WORKBENCH);
    put(-4, 0, -15, id::ANVIL);
}

// A colonnaded forge runs beneath the axle. Each arch frames a different
// bench. Continue along the colonnade under the return stairs to the back.
fn workshops(put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    for x in -17i32..=17 {
        let a = x.abs();
        for z in (if a > 12 { 4 } else { 11 })..=17 {
            let edge = z == 17 || a == 17 || z == 4 || (a == 13 && z < 11) || (a <= 12 && z == 11);
            let mouth = z == 4 && (14..=15).contains(&a);
            put(
                x,
                4,
                z,
                if edge && !mouth {
                    BRASS
                } else if z == 12 {
                    BLUE
                } else {
                    id::TRAVERTINE
                },
            );
            if edge && !mouth {
                put(x, 5, z, rail);
            }
            if z == 11 || z == 17 || (a == 13 || a == 17) && z < 11 {
                let arch = if z >= 11 { (a + 2) % 4 } else { (z - 4) % 4 };
                if arch == 0 || a == 17 && z >= 11 {
                    for y in 0..4 {
                        put(
                            x,
                            y,
                            z,
                            match y {
                                0 => id::OCHRE_BRICK,
                                3 => GOLD,
                                _ => id::BASALT_PILLAR,
                            },
                        );
                    }
                } else {
                    put(
                        x,
                        3,
                        z,
                        if arch == 2 {
                            id::WICKLIGHT
                        } else {
                            id::OCHRE_BRICK
                        },
                    );
                }
            }
        }
    }
    for s in [-1, 1] {
        for (i, b) in [id::ANVIL, id::KILN, id::WORKBENCH, id::LOOM]
            .into_iter()
            .enumerate()
        {
            let x = s * (4 + 3 * i as i32);
            put(x, 0, 16, b);
            put(x + s, 0, 16, id::DARK_BRICK);
            put(x + s, 1, 16, id::LANTERN_WARM);
        }
        for z in [6, 9] {
            put(s * 16, 5, z, BLUE);
            put(s * 16, 6, z, id::LANTERN_WARM);
            put(s * 16, 0, z, id::BOUND_BEAM);
            put(s * 16, 1, z, id::COPPER_PLATE);
        }
        for x in [13, 16] {
            for z in -2..=3 {
                for y in 0..(z + 5) / 2 {
                    put(s * x, y, z, if y == 1 { BLUE } else { id::OCHRE_BRICK });
                }
            }
        }
    }
    // A brass door chime and strike plate at the centre of the passage.
    put(0, 0, 15, id::TREADLE);
    put(0, 0, 16, id::CHIME);
}

fn orrery(s: i32, hub: i32, open: bool, put: &mut Put<'_>) {
    let cx = s * 13;
    let cz = -12;
    let shaft = reg().fence_of(id::DARK_BRICK).unwrap();
    // Four feet, hollow plinth, eight flutes, then the flared bearing.
    for dx in -3i32..=3 {
        for dz in -3i32..=3 {
            let (a, b) = (dx.abs(), dz.abs());
            let (r, d) = (a.max(b), a + b);
            if d > 4 {
                continue;
            }
            let (x, z) = (cx + dx, cz + dz);
            if d == 4 && r == 2 {
                for y in 0..4 {
                    put(
                        x,
                        y,
                        z,
                        match y {
                            0 | 3 => BRASS,
                            _ => id::BASALT_PILLAR,
                        },
                    );
                }
            } else if d == 3 && r == 2 {
                put(x, 3, z, id::OCHRE_BRICK);
            }
            if r < 3 || d == 3 {
                put(x, 4, z, if d >= 3 { GOLD } else { id::WICKLIGHT });
            }
            if r <= 2 && d <= 3 {
                put(x, hub - 4, z, if r == 2 { GOLD } else { BRASS });
                if d == 3 {
                    put(x, hub - 3, z, reg().slab_of(id::COPPER_PLATE).unwrap());
                }
            }
            if r == 1 || r == 2 && d == 2 {
                for y in 5..hub - 4 {
                    let b = if y == 5 || y == hub - 5 {
                        BRASS
                    } else if d == 1 {
                        id::WICKLIGHT
                    } else if r == 2 {
                        if y % 4 == 1 { GOLD } else { BLUE }
                    } else {
                        id::OCHRE_BRICK
                    };
                    put(x, y, z, b);
                }
            }
        }
    }
    // Two perpendicular hoops on a brass equator enclose a lit sphere.
    // On the winter side the minor meridian is glazed in amber.
    for u in -4i32..=4 {
        for v in -4i32..=4 {
            let r = u * u + v * v;
            if (12..=20).contains(&r) {
                let b = if u == 0 || v == 0 {
                    id::WICKLIGHT
                } else {
                    GOLD
                };
                put(cx + u, hub + v, cz, b);
                if u != 0 {
                    put(cx, hub + v, cz + u, b);
                }
                if u != 0 && v != 0 {
                    put(cx + u, hub, cz + v, BRASS);
                }
            } else if r < 12 && !open && u != 0 {
                put(cx, hub + v, cz + u, id::GLASS_AMBER);
            }
        }
        let b = match u.abs() {
            0 => id::WICKLIGHT,
            1 => id::SUNBELL_MOSAIC,
            2 | 3 => shaft,
            _ => continue,
        };
        put(cx, hub + u, cz, b);
        if u.abs() == 1 {
            put(cx + u, hub, cz, id::GLASS_AMBER);
            put(cx, hub, cz + u, GOLD);
        }
    }
    put(cx, hub + 5, cz, id::LANTERN_WARM);
}

fn escapement(s: i32, hub: i32, rail: u16, put: &mut Put<'_>) {
    let x = s * 14;
    // The smaller wheel sits on an exposed axle, with two hanging weights.
    for y in 5..=hub {
        put(x, y, 13, if y % 3 == 0 { BLUE } else { id::BASALT_PILLAR });
    }
    for i in -4i32..=4 {
        for j in -4i32..=4 {
            let d = i * i + j * j;
            let block = if i == 0 && j == 0 {
                id::WICKLIGHT
            } else if (7..=13).contains(&d) {
                BRASS
            } else if i.abs().max(j.abs()) == 4 && i * j == 0 || d == 18 {
                GOLD
            } else if d <= 6 && i * j == 0 {
                BLUE
            } else {
                continue;
            };
            put(x + i, hub + j, 12, block);
        }
    }
    put(x, hub, 11, GOLD);
    for a in [-1, 1] {
        let start = 6 + i32::from(a == s);
        let x = x + a * 3;
        put(x, start, 12, id::SUNBELL_MOSAIC);
        for y in start + 1..hub - 1 {
            put(x, y, 12, rail);
        }
    }
}

fn clock(cy: i32, h: u32, put: &mut Put<'_>) {
    // A dark enamel face behind gilt hands, a band of lapis and a pale
    // chapter ring. The long rays and shorter hour studs are proud of the
    // face, so they read edge-on too.
    for dx in -10i32..=10 {
        for dy in -10i32..=10 {
            let r = dx * dx + dy * dy;
            let block = match r {
                0..=2 => BRASS,
                3..=25 => id::DARK_BRICK,
                26..=40 => BLUE,
                41..=65 if dx == 0 || dy == 0 || dx.abs() == dy.abs() => id::WICKLIGHT,
                41..=65 => id::TRAVERTINE,
                66..=87 => id::DARK_BRICK,
                88..=110 => GOLD,
                _ => continue,
            };
            put(dx, cy + dy, 12, block);
        }
    }
    for (a, b) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
        for (u, v) in [(0, 9), (5, 8), (8, 5)] {
            let (x, y) = (a * v + b * u, cy + b * v - a * u);
            put(x, y, 11, id::WICKLIGHT);
            put(x - a, y - b, 11, GOLD);
        }
        for r in 10..=12 {
            let y = cy + b * r;
            if y < 5 {
                continue;
            }
            put(
                a * r,
                y,
                11,
                if r == 12 { id::SUNBELL_MOSAIC } else { GOLD },
            );
            if r == 11 {
                put(a * r + b, y - a, 11, BRASS);
                put(a * r - b, y + a, 11, BRASS);
            }
        }
    }
    // Hands in relief against the dark dial. They point into different
    // quadrants at dawn, noon and dusk, independently of the site rotation.
    let (long, short) = match h % 3 {
        0 => ((6, 3), (-3, 4)),
        1 => ((0, 7), (4, -2)),
        _ => ((-6, -3), (3, 4)),
    };
    for (dx, dy) in [long, short] {
        let n = i32::abs(dx).max(i32::abs(dy));
        for i in 1..=n {
            let (x, y) = (i * dx / n, cy + i * dy / n);
            if i * dx / n != (i - 1) * dx / n && i * dy / n != (i - 1) * dy / n {
                put(x, cy + (i - 1) * dy / n, 11, GOLD);
            }
            put(x, y, 11, if i == n { id::WICKLIGHT } else { GOLD });
        }
    }
    put(0, cy, 11, BRASS);
    put(0, cy, 10, id::SUNBELL_MOSAIC);
    put(0, cy, 9, id::WICKLIGHT);
}

fn observatory(hub: i32, rail: u16, put: &mut Put<'_>) {
    // The countershaft is a roof ridge over the secret. At the back of
    // the instrument a narrow amber prow frames the view over the land.
    for z in 13..=17 {
        for x in -2i32..=2 {
            let edge = z == 13 || z == 17;
            put(
                x,
                9,
                z,
                if edge {
                    BRASS
                } else if x == 0 {
                    id::SUNBELL_MOSAIC
                } else {
                    BLUE
                },
            );
            if edge && x.abs() < 2 {
                put(x, 10, z, rail);
            }
            if edge && x.abs() == 2 {
                for y in 10..hub - 2 {
                    put(
                        x,
                        y,
                        z,
                        if y == 12 {
                            id::WICKLIGHT
                        } else {
                            id::BASALT_PILLAR
                        },
                    );
                }
            }
            put(
                x,
                hub - x.abs(),
                z,
                if x == 0 {
                    BRASS
                } else if edge {
                    GOLD
                } else {
                    id::GLASS_AMBER
                },
            );
            if x != 0 {
                put(x, hub - x.abs() + 1, z, if edge { GOLD } else { BRASS });
            }
        }
    }
    for s in [-1, 1] {
        for y in 5..9 {
            put(s * 2, y, 15, if y == 8 { BRASS } else { BLUE });
        }
        put(s, 10, 16, id::BOOKSHELF);
        put(s, 11, 16, id::LANTERN_WARM);
    }
}
