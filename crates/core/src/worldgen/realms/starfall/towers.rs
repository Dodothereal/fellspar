//! Twin clock towers. The dials share an hour, read from opposite sides
//! of the palace. Paired breaching whales carry the eastern canopies.

use super::{Put, post};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, side: i32, h: u32) {
    let (crystal, pane) = if side > 0 {
        (id::CRYSTAL_ROSE, id::GLASS_ROSE)
    } else {
        (id::CRYSTAL_CYAN, id::GLASS_TEAL)
    };
    for z in [12, 18] {
        for x in [-3, 3] {
            post(put, x, z, 7, 9, id::MARBLE_POLISHED);
            put(x, 10, z, id::SUNMETAL_PLATE);
            put(x, 12, z, id::MARBLE_TILE);
        }
        for x in -3i32..=3 {
            put(x, 11, z, if x == 0 { crystal } else { id::VERDIGRIS });
            if x.abs() == 2 {
                put(x, 10, z, id::MARBLE_POLISHED);
            }
        }
        dial(put, z, side, h);
    }
    // Deep glass reveal between the clock faces. The lower transom sits
    // well above the landing, framing a view from one tower to the other.
    for z in 13..=17 {
        for x in [-5, 5] {
            for y in 15..=19 {
                let b = if y == 15 || y == 19 {
                    id::SUNMETAL_PLATE
                } else if z == 15 {
                    crystal
                } else {
                    pane
                };
                put(x, y, z, b);
            }
        }
        for x in [-4, 4] {
            for y in [13, 14, 20, 21] {
                put(
                    x,
                    y,
                    z,
                    if z == 15 {
                        id::SUNMETAL_PLATE
                    } else {
                        id::MARBLE_POLISHED
                    },
                );
            }
        }
        for x in -3i32..=3 {
            put(
                x,
                12,
                z,
                if x.abs() == 3 {
                    id::COPPER_PATINA
                } else {
                    pane
                },
            );
            put(
                x,
                22,
                z,
                if x.abs() == 3 {
                    id::MARBLE_POLISHED
                } else {
                    id::DARK_BRICK
                },
            );
        }
    }
    put(0, 11, 15, id::SUNMETAL_PLATE);
    put(0, 10, 15, crystal);
    put(0, 9, 15, pane);
    crown(put, crystal, pane, h);
    whale(put, side, h);
}

fn dial(put: &mut Put<'_>, z: i32, side: i32, h: u32) {
    // The hollow gold chapter ring has four lit cardinal points. A long
    // hand sets with the world seed, a short counterweight balances it.
    let (a, b) = [(1, 0), (1, 1), (0, 1), (-1, 1)][(h & 3) as usize];
    let a = a * side;
    for x in -5i32..=5 {
        for y in -5i32..=5 {
            let r = x * x + y * y;
            if r > 29 {
                continue;
            }
            let block = if r >= 21 {
                if x * y == 0 {
                    id::WICKLIGHT
                } else {
                    id::SUNMETAL_PLATE
                }
            } else if r == 0 {
                id::CRYSTAL_CYAN
            } else if a * y == b * x && a * x + b * y >= -2 {
                id::MARBLE_POLISHED
            } else if r == 16 || r == 18 {
                // Eight enamel hour marks on a clear night field.
                id::AZURE_TILE
            } else {
                id::DARK_BRICK
            };
            put(x, 17 + y, z, block);
        }
    }
}

fn crown(put: &mut Put<'_>, crystal: u16, pane: u16, h: u32) {
    let rail = reg().fence_of(id::MARBLE_TILE).unwrap();
    // Lantern dome, tall pavilion, or an exposed crystalline needle.
    let profile: &[i32] = match (h >> 4) % 3 {
        0 => &[4, 3, 3, 2, 1],
        1 => &[4, 3, 3, 3, 2, 2, 1],
        _ => &[4, 3, 2, 1, 1, 1],
    };
    for (i, &r) in profile.iter().enumerate() {
        for x in -r..=r {
            for dz in -r.min(3)..=r.min(3) {
                let (u, v) = (x.abs(), dz.abs());
                let d = u.max(v) + u.min(v) / 2;
                if d > r || (i != 0 && d < r - 1) {
                    continue;
                }
                let b = if u * v == 0 && d == r {
                    id::SUNMETAL_PLATE
                } else if i == 0 || i + 1 == profile.len() {
                    id::DARK_BRICK
                } else if u == v {
                    id::MARBLE_POLISHED
                } else {
                    pane
                };
                put(x, 23 + i as i32, 15 + dz, b);
            }
        }
    }
    let top = 23 + profile.len() as i32;
    post(put, 0, 15, top, top + 1, id::SUNMETAL_PLATE);
    put(0, top + 2, 15, crystal);
    post(put, 0, 15, top + 3, top + 4, rail);
}

// The whales have a rounded back, a white belly, two swept flukes and
// an outstretched flipper. Their ribs show through the glass from below.
fn whale(put: &mut Put<'_>, side: i32, h: u32) {
    const BODY: [(i32, i32); 12] = [
        (13, 15),
        (12, 14),
        (11, 13),
        (10, 12),
        (10, 13),
        (9, 14),
        (9, 15),
        (8, 15),
        (8, 15),
        (8, 14),
        (9, 14),
        (10, 13),
    ];
    let eye = if side > 0 {
        id::CRYSTAL_ROSE
    } else {
        id::CRYSTAL_CYAN
    };
    for (i, &(belly, back)) in BODY.iter().enumerate() {
        let x = 6 + i as i32;
        // The paired reliefs are joined by a vaulted ambulatory.
        for z in [12, 18] {
            for y in belly..=back {
                let block = match (x, y) {
                    (15, 12) => eye,
                    (14, 13) | (11, 12) | (12, 14) | (9, 11) => id::STARSTEEL_PLATE,
                    _ if y == belly && x >= 9 => id::MARBLE_POLISHED,
                    _ if y == back || x == 6 => id::AZURE_TILE,
                    _ if y == belly + 1 && x >= 12 => id::COPPER_PATINA,
                    _ => id::DARK_BRICK,
                };
                put(x, y, z, block);
            }
        }
        for z in 13..=17 {
            let rib = matches!(x, 6 | 9 | 13 | 17);
            let block = if rib {
                id::VERDIGRIS
            } else if z == 15 {
                id::GLASS_ROSE
            } else {
                id::GLASS_TEAL
            };
            put(x, belly, z, block);
            if rib {
                put(x, belly - 1, z, if z == 15 { eye } else { id::MARBLE_TILE });
            }
        }
    }
    for z in [12, 18] {
        // The tail forks above the lower stair. A narrow marble foot at
        // each end supports the canopy, leaving both stairs fully clear.
        for (x, y, hi) in [(6, 8, 9), (7, 9, 10), (8, 10, 10)] {
            post(put, x, z, y, hi, id::AZURE_TILE);
        }
        post(put, 6, z, if z == 12 { 6 } else { 0 }, 7, id::MARBLE_TILE);
        post(put, 6, z, 10, 12, id::VERDIGRIS);
        put(17, 0, z, id::BASALT_PILLAR);
        put(17, 1, z, id::COPPER_PATINA);
        post(put, 17, z, 2, 6, id::MARBLE_TILE);
        put(17, 7, z, eye);
        put(17, 8, z, id::VERDIGRIS);
        put(17, 9, z, id::SUNMETAL_PLATE);
        for x in 13..=14 {
            let y = if x == 13 { 16 } else { 17 };
            post(put, x, z, 16, y, id::GLASS_TEAL);
            put(x, y + 1, z, eye);
        }
        put(15, 18, z, id::GLASS_TEAL);
    }
    for (x, y, z) in [
        (13, 9, 11),
        (12, 9, 11),
        (12, 8, 11),
        (11, 8, 11),
        (11, 7, 11),
        (10, 7, 11),
    ] {
        put(x, y, z, if x == 10 { eye } else { id::AZURE_TILE });
    }
    // Thin curtains of flowering vine between the corbels.
    for x in [9, 10, 12, 14, 16] {
        let y = BODY[(x - 6) as usize].0 - 1;
        put(
            x,
            y,
            18,
            if side > 0 {
                id::PLUM_LEAF
            } else {
                id::SILVER_LEAF
            },
        );
        let drop = 1 + ((h >> x) & 3) as i32;
        post(put, x, 18, y - drop, y - 1, id::HANGING_VINE);
    }
}
