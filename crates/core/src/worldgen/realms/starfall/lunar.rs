//! The west gate. A pair of vaulted music rooms supports the high walk.
//! Above it the moon cradles a star on a brass meridian.

use super::{Put, post};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, h: u32) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    // A two-block-wide walk behind the moon joins the stair landings.
    for z in -11i32..=11 {
        let a = z.abs();
        for x in -18..=-12 {
            let b = match x {
                -18 | -12 => id::COPPER_PATINA,
                -17 | -16 if a % 5 == 0 => id::AZURE_TILE,
                -17 | -16 => id::MARBLE_TILE,
                _ => id::DARK_BRICK,
            };
            put(x, 11, z, b);
            if x == -18 || x == -15 && a > 3 {
                put(x, 12, z, if a % 5 == 0 { id::BASALT_PILLAR } else { rail });
                if a % 5 == 0 && x == -18 {
                    put(x, 13, z, id::LANTERN_CYAN);
                }
            } else if x >= -15 && a <= 3 {
                put(
                    x,
                    12,
                    z,
                    if x == -12 {
                        id::SUNMETAL_PLATE
                    } else {
                        id::VERDIGRIS
                    },
                );
            }
        }
        // An open arch in the middle and two lower arched bays. The curve
        // is repeated on the outside so the palace has no blank back.
        let spring = [10, 9, 8, 6, 0, 4, 6, 7, 6, 4, 0, 6][a as usize];
        for x in [-18, -12] {
            for y in spring..=10 {
                let b = if a == 4 || a == 10 {
                    match y {
                        0 | 9 => id::BASALT_PILLAR,
                        1 | 8 => id::SUNMETAL_PLATE,
                        5 => id::CRYSTAL_CYAN,
                        _ => id::MARBLE_POLISHED,
                    }
                } else if y == spring {
                    if a == 0 || a == 7 {
                        id::WICKLIGHT
                    } else {
                        id::MARBLE_TILE
                    }
                } else if y == 10 {
                    id::AZURE_TILE
                } else if y == 9 && (a == 7 || a == 3) {
                    id::CRYSTAL_ROSE
                } else {
                    id::DARK_BRICK
                };
                put(x, y, z, b);
            }
        }
        if a == 0 || a == 7 {
            post(put, -15, z, 8, 10, rail);
            put(
                -15,
                7,
                z,
                if a == 0 {
                    id::LANTERN_CYAN
                } else {
                    id::LANTERN_ROSE
                },
            );
        }
    }

    for side in [-1, 1] {
        let mut wing = |x, y, z: i32, b| put(x, y, side * z, b);
        harp(&mut wing, side);
        minaret(&mut wing, side, h);
    }
    crescent(put);
    polestar(put);
}

fn harp(put: &mut Put<'_>, side: i32) {
    // Sound the harps by walking down either side aisle. The lit strings
    // are behind the instrument so every key is visible from the court.
    for i in 0..3 {
        let z = 5 + i * 2;
        put(-16, 0, z, id::CHIME);
        put(-15, 0, z, id::TREADLE);
        put(-14, 0, z, id::LAMP);
        put(-17, 1, z, id::WICKLIGHT);
        put(-17, 0, z, id::DARK_BRICK);
        post(
            put,
            -17,
            z,
            2,
            4 + i,
            if side > 0 {
                id::GLASS_ROSE
            } else {
                id::GLASS_TEAL
            },
        );
        put(-17, 5 + i, z, id::SUNMETAL_PLATE);
        if i < 2 {
            post(put, -17, z + 1, 5 + i, 6 + i, id::SUNMETAL_PLATE);
        }
    }
    for z in [4, 10] {
        post(put, -17, z, 0, if z == 4 { 5 } else { 7 }, id::DUSK_LOG);
        put(-14, 0, z, id::MARBLE_TILE);
        put(-14, 1, z, id::LANTERN_WARM);
    }
}

fn minaret(put: &mut Put<'_>, side: i32, h: u32) {
    let crown = 23 + if side < 0 { (h >> 7 & 3) as i32 } else { 0 };
    let gem = if side < 0 {
        id::CRYSTAL_CYAN
    } else {
        id::CRYSTAL_ROSE
    };
    for x in -15..=-13 {
        for z in 16..=17 {
            let foot = if x == -14 {
                id::SUNMETAL_PLATE
            } else {
                id::VERDIGRIS
            };
            put(x, 12, z, foot);
            for y in 13..=crown {
                let b = if y == crown || y == 14 {
                    id::AZURE_TILE
                } else if x != -14 {
                    id::MARBLE_POLISHED
                } else if y == crown - 2 || y == 16 {
                    gem
                } else {
                    id::LATTICE_GLASS
                };
                put(x, y, z, b);
            }
        }
    }
    for y in 15..=crown + 2 {
        let b = if y == crown + 1 || y == 17 {
            id::SUNMETAL_PLATE
        } else {
            id::MARBLE_TILE
        };
        put(-14, y, 15, b);
        put(-14, y, 18, b);
    }
    // A split cap with a shard of crystal set in the cleft.
    for x in -15..=-13 {
        for z in 16..=17 {
            post(
                put,
                x,
                z,
                crown + 1,
                crown + 2,
                if x == -14 { gem } else { id::SUNMETAL_PLATE },
            );
        }
    }
    post(put, -14, 16, crown + 3, crown + 6, id::GLASS_TEAL);
    put(-14, crown + 7, 16, gem);
    let rod = reg().fence_of(id::MARBLE_TILE).unwrap();
    post(put, -14, 16, crown + 8, crown + 9, rod);
}

fn crescent(put: &mut Put<'_>) {
    // Subtract an eccentric disc. The lit inner edge tapers to two sharp
    // horns, while the thickest part carries a line of inset blue enamel.
    for z in -14i32..=14 {
        for dy in -14i32..=14 {
            let r = z * z + dy * dy;
            let shadow = (z + 5).pow(2) + (dy - 3).pow(2);
            if r > 206 || shadow < 164 {
                continue;
            }
            let y = 27 + dy;
            let edge = r >= 179 || shadow <= 192;
            let light = edge && (z + dy).rem_euclid(5) == 0;
            let face = if light {
                id::CRYSTAL_CYAN
            } else if edge {
                id::MARBLE_POLISHED
            } else if (123..=142).contains(&r) && shadow > 240 {
                id::AZURE_TILE
            } else {
                id::MARBLE_TILE
            };
            put(
                -14,
                y,
                z,
                if edge {
                    id::SUNMETAL_PLATE
                } else {
                    id::VERDIGRIS
                },
            );
            put(-13, y, z, face);
            put(-15, y, z, face);
            if r >= 185 {
                put(
                    -12,
                    y,
                    z,
                    if light {
                        id::WICKLIGHT
                    } else {
                        id::SUNMETAL_PLATE
                    },
                );
            } else if shadow <= 191 {
                put(
                    -12,
                    y,
                    z,
                    if light {
                        id::CRYSTAL_CYAN
                    } else {
                        id::GLASS_TEAL
                    },
                );
            }
        }
    }
}

fn polestar(put: &mut Put<'_>) {
    // A brass sight on a slender shaft within the cut-out. The star
    // projects towards the arena and has a smaller reverse on the walk.
    let rod = reg().fence_of(id::MARBLE_TILE).unwrap();
    post(put, -14, -5, 18, 20, rod);
    put(-14, 21, -5, id::CRYSTAL_ROSE);
    for dz in -6i32..=6 {
        for dy in -8i32..=8 {
            let (y, z) = (30 + dy, -5 + dz);
            let d = dy * dy + dz * dz;
            let (u, v) = (dy.abs().max(dz.abs()), dy.abs().min(dz.abs()));
            let ray = u + 3 * v <= 6 || (dz == 0 && u <= 8);
            let diagonal = u <= 3 && v >= u - 1;
            if (25..=37).contains(&d) {
                put(
                    -14,
                    y,
                    z,
                    if v == 0 {
                        id::WICKLIGHT
                    } else {
                        id::SUNMETAL_PLATE
                    },
                );
            } else if ray || diagonal {
                put(-14, y, z, id::AZURE_TILE);
            }
            if ray || diagonal {
                let b = if u + v <= 2 {
                    id::CRYSTAL_CYAN
                } else if v == 0 {
                    id::MARBLE_POLISHED
                } else if diagonal {
                    id::GLASS_ROSE
                } else {
                    id::GLASS_TEAL
                };
                put(-13, y, z, b);
                if u <= 2 || dz == 0 {
                    put(-15, y, z, b);
                }
            }
        }
    }
    put(-12, 30, -5, id::SUNMETAL_PLATE);
}
