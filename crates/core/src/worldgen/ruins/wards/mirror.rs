//! Glasswing's cloister. Climb either ruined aisle towards the entrance
//! and look back from the bridge to see the two wings of the great window.

use super::{Put, post, tread};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, h: u32) {
    let plan = h % 3;
    let rose = h & 16 != 0;
    for z in -14i32..=14 {
        for x in -14i32..=14 {
            let (a, b) = (x.abs(), z.abs());
            let tile = if z <= -8 && a <= 2 {
                match (a, z) {
                    (0, -8) => id::MARBLE_POLISHED,
                    (1, -8) | (0, -9) => id::CRYSTAL_ROSE,
                    (2, _) => id::VERDIGRIS,
                    _ if (z + a) % 4 == 0 => id::ROSE_BRICK,
                    _ => id::MARBLE_TILE,
                }
            } else if a.max(b) <= 7 && a + b <= 10 {
                mosaic(a, b)
            } else if (3..=6).contains(&a) && (9..=12).contains(&z) {
                // Inset reflecting pools under the two side windows.
                let lamp = (a == 4 || a == 5) && z == 11;
                put(
                    x,
                    -2,
                    z,
                    if lamp {
                        id::CRYSTAL_CYAN
                    } else {
                        id::AZURE_TILE
                    },
                );
                if (a == 3 && z == 12) || (a == 6 && z == 9) {
                    put(x, 0, z, id::MIREPAD);
                }
                id::WATER
            } else if z == -12 && x == 4 {
                id::CRYSTAL_CYAN
            } else if (a == 2 || a == 7) && z >= 8 || a == 8 || a == 13 {
                id::VERDIGRIS
            } else if a == 14 && z > -8 || b == 14 && a > 9 {
                continue;
            } else if (a + b) % 6 == 0 {
                id::AZURE_TILE
            } else {
                id::MARBLE_TILE
            };
            put(x, -1, z, tile);
        }
    }

    bridge(put, plan);
    for side in [-1, 1] {
        let mut wing = |x: i32, y, z, b| put(side * x, y, z, b);
        let warm = (side > 0) == rose;
        let (pane, gem, light) = if warm {
            (id::GLASS_ROSE, id::CRYSTAL_ROSE, id::LANTERN_ROSE)
        } else {
            (id::GLASS_TEAL, id::CRYSTAL_CYAN, id::LANTERN_CYAN)
        };
        // Open crystal lilies frame the bell without crossing the runway.
        wing(3, 0, -8, id::VERDIGRIS);
        wing(3, 1, -8, gem);
        wing(3, 2, -8, pane);
        wing(4, 0, -8, id::MARBLE_POLISHED);
        wing(4, 1, -8, pane);
        wing(4, 2, -8, gem);
        wing(4, 3, -8, pane);
        wing(3, 0, -9, id::AZURE_TILE);
        wing(3, 1, -9, light);
        wing(4, 0, -7, id::CRYSTAL_SPRIG);

        aisle(&mut wing, plan, side, pane, gem);
        turret(&mut wing, plan, side, pane, light);
        apse(&mut wing, side, pane, light);
    }
    rose_window(put, plan);
}

// A quarter of a marquetry butterfly, reflected in both axes.
fn mosaic(a: i32, b: i32) -> u16 {
    const INLAY: [&[u8; 8]; 8] = [
        b"oV...AAT",
        b"VPPPPVAT",
        b"VPPPPVTA",
        b".VPOPVTA",
        b".VPPVTA.",
        b"AVVVTA..",
        b"AATTA...",
        b"TTA.....",
    ];
    match INLAY[b as usize][a as usize] {
        b'o' => id::CRYSTAL_CYAN,
        b'O' => id::CRYSTAL_ROSE,
        b'V' => id::VERDIGRIS,
        b'P' => id::ROSESTONE,
        b'A' => id::AZURE_TILE,
        b'T' => id::MARBLE_TILE,
        _ => id::MARBLE_POLISHED,
    }
}

fn bridge(put: &mut Put<'_>, plan: u32) {
    let rail = reg().fence_of(id::MARBLE_TILE).unwrap();
    // Two shallow arches with an open, luminous soffit above the coffer.
    for x in -8i32..=8 {
        let a = x.abs();
        for z in -13..=-9 {
            let rim = z == -13 || z == -9;
            // The rose stays visible through the span at walking height.
            let block = if a <= 2 {
                id::GLASS_ROSE
            } else if rim {
                id::VERDIGRIS
            } else if z == -11 && a % 4 == 0 {
                id::CRYSTAL_CYAN
            } else if z == -11 {
                id::AZURE_TILE
            } else {
                id::MARBLE_POLISHED
            };
            put(x, 6, z, block);
            if !rim {
                continue;
            }
            if a == 4 || a == 8 {
                put(x, 7, z, id::MARBLE_TILE);
                put(x, 8, z, if a == 4 { id::LANTERN_ROSE } else { id::LANTERN_CYAN });
            } else {
                put(x, 7, z, rail);
            }
            match a {
                4 => put(x, 5, z, id::VERDIGRIS),
                5 => post(put, x, z, 4, 5, id::MARBLE_TILE),
                6 => post(put, x, z, 2, 5, id::MARBLE_POLISHED),
                7 => {
                    put(x, 0, z, id::AZURE_TILE);
                    post(put, x, z, 1, 4, id::MARBLE_POLISHED);
                    put(x, 5, z, id::VERDIGRIS);
                }
                _ => {}
            }
        }
    }
    for side in [-1, 1] {
        put(4 * side, 4, -13, id::LANTERN_CYAN);
        put(5 * side, 0, -12, id::AZURE_TILE);
        put(5 * side, 1, -12, id::LANTERN_ROSE);
        put(5 * side, 0, -11, id::WORKBENCH);
    }
    put(-4, 0, -12, id::LOOM);
    // Bottle-glass harps below the approach. One collapsed end leaves
    // either a short row or an octave of coloured pendants.
    for x in -6i32..=6 {
        let a = x.abs();
        if (2..=3 + plan as i32).contains(&a) {
            let len = 1 + (a - 2) % 3;
            post(
                put,
                x,
                -10,
                6 - len,
                5,
                if x > 0 {
                    id::GLASS_ROSE
                } else {
                    id::GLASS_TEAL
                },
            );
            put(
                x,
                5 - len,
                -10,
                if x > 0 {
                    id::CRYSTAL_ROSE
                } else {
                    id::CRYSTAL_CYAN
                },
            );
        }
    }
}

fn aisle(put: &mut Put<'_>, plan: u32, side: i32, pane: u16, gem: u16) {
    let rail = reg().fence_of(id::MARBLE_TILE).unwrap();
    for z in -8..=5 {
        let step = 5 - z;
        for x in 10..=11 {
            tread(put, x, z, step, id::MARBLE_TILE, id::TRAVERTINE);
        }
        for x in [9, 12] {
            let y = step / 2;
            // One copper string course picks out the line of the inner stair.
            let (wall, cap) = if x == 9 {
                (id::MARBLE_POLISHED, id::VERDIGRIS)
            } else {
                (id::AZURE_TILE, id::AZURE_TILE)
            };
            post(put, x, z, 0, y - 1, wall);
            put(x, y, z, cap);
            put(x, y + 1, z, if step % 5 == 0 { gem } else { rail });
        }
    }
    // Where a bay fell, its pointed tracery stops short and the outside
    // wall opens on a garden. The remaining lancets light the ascent.
    let broken = (plan as i32 + side + 1) % 3;
    for z in -7i32..=8 {
        let t = z + 7;
        let arch = (t / 5).min(2);
        let d = (t % 5).min(5 - t % 5);
        let spring = 10 - 2 * arch;
        let top = spring + d * 2;
        if d == 0 {
            let height = if t == 15 { 6 } else { spring + 3 };
            post(put, 8, z, 0, height - 2, id::MARBLE_POLISHED);
            put(8, height - 1, z, gem);
            put(8, height, z, id::VERDIGRIS);
            put(8, height + 1, z, rail);
            put(8, height + 2, z, pane);
            post(put, 13, z, 0, height - 3, id::MARBLE_TILE);
            put(13, height - 2, z, gem);
            if arch != broken {
                for x in 9..=12 {
                    put(
                        x,
                        height - 2,
                        z,
                        if x == 9 || x == 12 {
                            id::VERDIGRIS
                        } else {
                            pane
                        },
                    );
                }
            }
        } else if arch == broken {
            if d == 1 {
                post(put, 8, z, spring - 1, spring, id::VERDIGRIS);
            }
            put(13, 0, z, id::MOSS_SWARD);
            put(
                13,
                1,
                z,
                if d == 1 {
                    id::SILVER_LEAF
                } else {
                    id::STARFLOWER
                },
            );
        } else {
            post(put, 8, z, top - 3, top - 2, pane);
            post(put, 8, z, top - 1, top, id::VERDIGRIS);
            for y in 0..=spring - 3 {
                let b = if y == 0 {
                    id::AZURE_TILE
                } else if y + d == spring - 2 {
                    id::MARBLE_TILE
                } else {
                    pane
                };
                put(13, y, z, b);
            }
            put(13, spring - 2, z, id::MARBLE_TILE);
        }
    }
    // A fallen capital and luminous shoots mark the foot of the stairs.
    put(12, 0, 7, id::ROSE_BRICK);
    put(12, 1, 7, gem);
    put(12, 0, 6, id::VERDIGRIS);
    put(12, 1, 6, id::CRYSTAL_SPRIG);

    // Two flying ribs rise off the final bay and fold into the sides
    // of the great window. Only their stumps survive in the broken wing.
    let ruin = plan == 2 && side < 0;
    post(put, 13, 8, 5, 7, id::VERDIGRIS);
    for (x, z, y) in [
        (8, 8, 9),
        (8, 9, 11),
        (8, 10, 13),
        (13, 8, 8),
        (13, 9, 10),
        (13, 10, 12),
    ] {
        if ruin && z == 10 {
            continue;
        }
        let b = if z == 9 { gem } else { id::VERDIGRIS };
        post(put, x, z, y, y + 1, id::MARBLE_POLISHED);
        put(x, y + 2, z, b);
        if z > 8 && !ruin {
            post(put, x, z, y + 3, y + 4, pane);
        }
    }
}

fn turret(put: &mut Put<'_>, plan: u32, side: i32, pane: u16, light: u16) {
    let rail = reg().fence_of(id::MARBLE_TILE).unwrap();
    // Walk round the short screen into the western jeweller's cell.
    for z in -14..=-8 {
        for x in 9..=14 {
            if z == -8 && x < 13 {
                continue;
            }
            let edge = z == -14 || z == -8 || x == 14;
            put(
                x,
                6,
                z,
                match (x, z) {
                    (12, -11) => id::ROSE_BRICK,
                    (11..=13, -12..=-10) => id::MARBLE_POLISHED,
                    _ if edge => id::VERDIGRIS,
                    _ => id::MARBLE_TILE,
                },
            );
            if edge {
                put(x, 7, z, rail);
            }
        }
    }
    for z in [-13, -9] {
        for x in [9, 13] {
            post(put, x, z, 0, 5, id::MARBLE_TILE);
            put(x, 7, z, id::VERDIGRIS);
            // Slender inner mullions leave a view across to the rose.
            let shaft = if x == 9 { rail } else { id::MARBLE_POLISHED };
            post(put, x, z, 8, 11, shaft);
            put(x, 12, z, id::AZURE_TILE);
        }
    }
    for z in -12..=-10 {
        post(
            put,
            13,
            z,
            7,
            11,
            if z == -11 { pane } else { id::LATTICE_GLASS },
        );
        if side < 0 && z != -12 {
            post(
                put,
                10,
                z,
                7,
                9,
                if z == -11 {
                    id::VERDIGRIS
                } else {
                    id::MARBLE_POLISHED
                },
            );
            put(10, 10, z, pane);
        }
    }
    put(12, 7, -13, id::AZURE_TILE);
    put(12, 8, -13, light);
    if side > 0 {
        put(12, 7, -11, id::BOOKSHELF);
        put(12, 7, -10, id::BEDROLL);
    }
    // A clipped lantern roof, a high paired needle, or only bare ribs
    // above the eastern tower. The garden occupies the shell downstairs.
    let spire = plan == 1 || plan == 2 && side < 0;
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            let r = dx.abs().max(dz.abs());
            if dx.abs() + dz.abs() == 4 || (plan == 2 && side > 0 && dx * dz != 0) {
                continue;
            }
            let high = if spire { 12 + 3 * (2 - r) } else { 14 - r };
            let b = if dx == 0 || dz == 0 {
                id::VERDIGRIS
            } else {
                pane
            };
            post(put, 11 + dx, dz - 11, (high - 3).max(12), high, b);
        }
    }
    let peak = if spire { 18 } else { 14 };
    post(put, 11, -11, peak + 1, peak + 2, rail);
    put(11, peak + 3, -11, light);
    for z in -12..=-10 {
        put(12, 0, z, id::ROSE_SWARD);
        put(
            12,
            1,
            z,
            if z == -11 {
                id::BLOSSOM_LEAF
            } else {
                id::STARFLOWER
            },
        );
    }
    put(12, 2, -11, light);
}

fn apse(put: &mut Put<'_>, side: i32, pane: u16, light: u16) {
    for x in 1..=13 {
        let pier = matches!(x, 2 | 7 | 12);
        if pier {
            post(put, x, 11, 0, 4, id::MARBLE_POLISHED);
            put(x, 4, 10, id::VERDIGRIS);
            put(x, 3, 10, light);
        } else if x != 1 && (x + 1) % 5 != 0 && x % 5 != 0 {
            put(x, 4, 11, id::AZURE_TILE);
        }
        let gem = if side < 0 {
            id::CRYSTAL_CYAN
        } else {
            id::CRYSTAL_ROSE
        };
        put(x, 5, 11, if pier { gem } else { id::VERDIGRIS });
        if (2..=7).contains(&x) {
            put(x, 0, 13, id::AZURE_TILE);
            put(x, 1, 13, if x == 2 || x == 7 { gem } else { pane });
        }
    }
    // The backs of the wings are reading alcoves open to the processional
    // walk behind the pools. Their shelves face out into the landscape.
    for x in 9..=11 {
        post(put, x, 12, 0, 1, id::BOOKSHELF);
        put(x, 2, 12, if x == 10 { light } else { id::SILVER_LEAF });
        put(x, 0, 10, reg().slab_of(id::MARBLE_TILE).unwrap());
    }
}

fn rose_window(put: &mut Put<'_>, plan: u32) {
    // Tall swept wings, a single nave spire, or a shattered west transept.
    // The slopes of the outside silhouette also determine the width of
    // the leading, so changing pitch never leaves a gap in the frame.
    let wing = match plan {
        0 => [20, 19, 17, 16, 16, 17, 18, 19, 21, 22, 23, 22, 20, 17],
        1 => [26, 23, 21, 19, 18, 17, 16, 16, 17, 18, 19, 18, 16, 13],
        _ => [23, 21, 19, 17, 17, 18, 20, 21, 22, 23, 24, 22, 19, 15],
    };
    let height = |x: i32| {
        if plan == 2 && x < -4 {
            [14, 14, 11, 13, 10, 8, 9, 12, 10][(-x - 5) as usize]
        } else {
            wing[x.unsigned_abs() as usize]
        }
    };
    put(0, 5, 11, id::CRYSTAL_ROSE);
    for x in -13i32..=13 {
        let a = x.abs();
        let top = height(x);
        let edge = top
            .min(height((x - 1).max(-13)))
            .min(height((x + 1).min(13)));
        let broken = plan == 2 && x < -4;
        for y in 6..=top {
            let rise = y - 12i32;
            let dy = rise.abs();
            let d = a * a + dy * dy;
            let eye = (a - 9).abs() + (y - 14).abs();
            // Veins fan out from the rose through both pairs of wings. A
            // line one block wide follows each slope without breaking.
            let vein = [(2, 1), (1, 2), (3, -2)].into_iter().any(|(u, v): (i32, i32)| {
                rise * v > 0 && ((a * v - rise * u).abs() * 2) <= u.max(v.abs())
            });
            let b = if y >= edge || a == 13 {
                if broken {
                    id::TRAVERTINE
                } else {
                    id::MARBLE_POLISHED
                }
            } else if d <= 2 {
                if d == 0 {
                    id::CRYSTAL_ROSE
                } else {
                    id::GLASS_ROSE
                }
            } else if d <= 5 || (20..=27).contains(&d) {
                id::VERDIGRIS
            } else if d <= 19 {
                // Four broad petals between slim marble spokes.
                if a == dy {
                    id::MARBLE_POLISHED
                } else {
                    id::GLASS_ROSE
                }
            } else if eye == 0 || (a == 2 && y == 7) {
                id::CRYSTAL_CYAN
            } else if eye == 1 {
                id::VERDIGRIS
            } else if a == 0 || rise == 0 || vein {
                id::MARBLE_POLISHED
            } else if rise < 0 || y + 3 >= edge {
                // The hindwings and the margin of the forewings.
                id::GLASS_TEAL
            } else {
                id::GLASS_ROSE
            };
            put(x, y, 11, b);
            // The ring stands proud of both faces. Lit cabochons mark
            // the four axes, with split stone fins framing the side lights.
            if (20..=27).contains(&d) {
                let trim = if a * dy == 0 {
                    id::CRYSTAL_ROSE
                } else {
                    id::AZURE_TILE
                };
                put(x, y, 10, trim);
                put(x, y, 12, trim);
            } else if a == 12 && (y <= 9 || y > top - 4) {
                put(x, y, 10, id::VERDIGRIS);
                put(x, y, 12, id::VERDIGRIS);
            }
        }
        if (a == 0 || a == 10) && !broken {
            put(x, top + 1, 11, id::VERDIGRIS);
            put(x, top + 2, 11, id::CRYSTAL_ROSE);
            put(x, top + 3, 11, id::GLASS_TEAL);
        }
    }
}
