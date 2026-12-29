//! The sun road. All three buildings face down -Z and share a processional
//! axis. Keep the centre clear when moving rooms, pools and market stalls.
use super::Ruin;
use crate::block::{id, reg};
use crate::noise::mix;

type Place<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::Caravanserai => (0, 0, 9),
        Ruin::Bathhouse => (0, 0, 10),
        Ruin::SunTemple => (0, 6, 6),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    // Bits 8..10 influence the regional site choice. Keep the floor plans
    // independent of biome and of the two quarter-turn bits.
    let hash = mix(0, 0, 0, hash & 0x3fff_ffff);
    match kind {
        Ruin::Caravanserai => caravanserai(hash, put),
        Ruin::Bathhouse => bathhouse(hash, put),
        Ruin::SunTemple => sun_temple(hash, put),
        _ => unreachable!(),
    }
}

// A striped awning slopes out from the arcade. The merchant stands between
// the counter and the arch, with a way out at either end.
fn stall(put: &mut Place<'_>, side: i32, z: i32, dye: u16, goods: u16) {
    let pole = reg().fence_of(id::DUSK_PLANK).unwrap();
    for dz in -2i32..=2 {
        let stripe = if dz.abs() == 1 { id::FELT_WHITE } else { dye };
        for x in 3..=5 {
            put(side * x, 3 + i32::from(x == 5), z + dz, stripe);
        }
        put(side * 5, 3, z + dz, id::BOUND_BEAM);
        if dz.abs() == 2 {
            for y in 0..3 {
                put(side * 3, y, z + dz, pole);
            }
        } else {
            put(side * 3, 0, z + dz, id::LANTERN_PLANK);
        }
    }
    put(side * 3, 1, z - 1, id::LANTERN_WARM);
    put(side * 3, 1, z + 1, dye);
    put(side * 5, 0, z, goods);
}

// A hollow windcatcher with copper lips and tall open vents on four faces.
fn windcatcher(put: &mut Place<'_>, x: i32, z: i32, top: i32) {
    for dx in -1i32..=1 {
        for dz in -1i32..=1 {
            if dx == 0 && dz == 0 {
                put(x, top - 3, z, id::WICKLIGHT);
                continue;
            }
            for y in 6..top {
                let b = if y == top - 3 {
                    id::ROSE_BRICK
                } else if y > top - 3 && (dx == 0 || dz == 0) {
                    continue;
                } else if dx == 0 || dz == 0 {
                    id::OCHRE_BRICK
                } else {
                    id::LIME_PLASTER
                };
                put(x + dx, y, z + dz, b);
            }
        }
    }
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            let r = dx.abs().max(dz.abs());
            if dx.abs() + dz.abs() <= 3 {
                put(
                    x + dx,
                    top,
                    z + dz,
                    if r == 2 {
                        id::COPPER_PATINA
                    } else {
                        id::CLAY_ROOF
                    },
                );
            }
        }
    }
    put(x, top + 1, z, id::SUNBELL_MOSAIC);
}

fn caravanserai(hash: u32, put: &mut Place<'_>) {
    let dyes = [id::FELT_RED, id::FELT_INDIGO, id::FELT_TEAL, id::FELT_OCHRE];
    let dye = |n: usize| dyes[((hash >> 12) as usize + n) % dyes.len()];
    let tile = if hash & 0x80 == 0 {
        id::AZURE_TILE
    } else {
        id::SUNBELL_MOSAIC
    };
    for x in -11i32..=11 {
        for z in -12i32..=11 {
            let (a, b) = (x.abs(), z.abs());
            let (r, t) = (a.max(b), a.min(b));
            if r == 12 && a > 3 {
                continue;
            }
            let floor = if a == 1 || (a == 0 && b % 4 == 0) {
                tile
            } else if r < 8 || a < 4 {
                id::RIVER_PAVING
            } else {
                id::WOVEN_RUSHES
            };
            put(x, -1, z, floor);
            if !(6..=11).contains(&r) {
                continue;
            }
            // Three arches on each side, carried by timber on stone shoes.
            let pier = t % 4 == 2;
            if r == 6 {
                if pier {
                    put(x, 0, z, id::ROSE_BRICK);
                    for y in 1..=3 {
                        put(x, y, z, id::BOUND_BEAM);
                    }
                } else if t % 2 == 1 {
                    put(x, 3, z, id::OCHRE_BRICK);
                }
                put(x, 4, z, if t % 4 == 0 { tile } else { id::TRAVERTINE });
            }
            if r == 11 {
                for y in 0..5 {
                    let wall = match y {
                        _ if z == -11 && a <= 2 && y < 5 - a => continue,
                        0 | 4 => id::OCHRE_BRICK,
                        1 if t % 4 == 0 => tile,
                        2 if t % 4 == 0 => id::LATTICE_GLASS,
                        _ if t == 6 || t == 11 => id::ROSE_BRICK,
                        _ => id::LIME_PLASTER,
                    };
                    put(x, y, z, wall);
                }
                if t % 2 == 1 && !(z == -11 && a <= 3) {
                    put(x, 6, z, id::OCHRE_BRICK);
                }
            }
            put(
                x,
                5,
                z,
                if r == 6 || r == 11 {
                    id::CLAY_ROOF
                } else {
                    id::LANTERN_PLANK
                },
            );
        }
    }

    // Raised gate with two hanging lengths of the local cloth.
    for x in -3i32..=3 {
        for y in 6..=8 {
            if y < 8 || x.abs() % 2 == 1 {
                put(x, y, -11, if y == 7 { tile } else { id::TRAVERTINE });
            }
        }
        if x.abs() == 3 {
            for y in 2..=6 {
                put(x, y, -12, if y == 3 { id::FELT_WHITE } else { dye(0) });
            }
            put(x, 7, -12, id::BOUND_BEAM);
        }
    }
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let wing = if hash & 0x400 == 0 { 1 } else { -1 };
    for side in [-1, 1] {
        let h = mix(side, 0, 2, hash);
        // Long bunk room or short private cell. The covered walk at x=7
        // stays open all the way from the stables to the counting house.
        let end: i32 = if h & 1 == 0 { 4 } else { 2 };
        for z in -end..=end {
            for x in 8..=10 {
                if z.abs() != end && x != 8 {
                    continue;
                }
                for y in 0..5 {
                    if z == 0 && y < 3 {
                        continue;
                    }
                    let b = match (x, y) {
                        (8, 2) => id::LATTICE_GLASS,
                        (_, 4) => id::BOUND_BEAM,
                        _ => id::LIME_PLASTER,
                    };
                    put(side * x, y, z, b);
                }
            }
        }
        for z in [1 - end, end - 1] {
            put(10 * side, 0, z, id::BEDROLL);
        }
        put(10 * side, 0, 0, id::LANTERN_WARM);
        for z in 7..=10 {
            for y in 0..5 {
                put(
                    4 * side,
                    y,
                    z,
                    if z == 7 {
                        id::BOUND_BEAM
                    } else {
                        id::TIMBER_FRAME
                    },
                );
            }
        }
        put(2 * side, 0, 9, id::PARQUET);
        put(2 * side, 1, 9, id::LANTERN_WARM);
        put(3 * side, 0, 10, id::BOOKSHELF);
        put(8 * side, 0, 9, id::WORKBENCH);
        put(9 * side, 0, 9, id::KILN);
        // Hitching rail in front of the straw, open at both ends.
        for x in 7..=9 {
            put(x * side, 0, -9, id::THATCH);
            put(x * side, 0, -7, rail);
        }
        put(9 * side, 1, -9, id::THATCH);
        put(5 * side, 0, -10, id::LANTERN_WARM);

        let row = side * wing * 3;
        let wares = if side == 1 { id::LOOM } else { id::WORKBENCH };
        stall(put, side, row, dye((side + 1) as usize), wares);
        if h & 2 == 0 {
            stall(put, side, -row, dye((side + 2) as usize), id::LOOM);
        } else {
            // A tiled watering trough occupies an unsold pitch.
            for x in 3..=5 {
                for dz in -2i32..=2 {
                    let b = if x == 4 && dz.abs() < 2 {
                        id::WATER
                    } else {
                        tile
                    };
                    put(side * x, 0, dz - row, b);
                }
            }
        }
        let front = h & 4 == 0;
        windcatcher(
            put,
            side * 9,
            if front { -9 } else { 9 },
            10 + (h >> 6 & 3) as i32,
        );
    }
}

fn octagon(x: i32, z: i32, radius: i32) -> bool {
    x.abs().max(z.abs()) <= radius && x.abs() + z.abs() <= radius + (radius + 1) / 2
}

// Overlap each course with the foot of the next. This leaves an unbroken
// vault when seen from inside, even where the roof turns sharply at the crown.
fn dome(put: &mut Place<'_>, cx: i32, y: i32, cz: i32, radii: &[i32], glaze: u16) {
    for (i, &r) in radii.iter().enumerate() {
        let next = radii.get(i + 1).copied().unwrap_or(0);
        for dx in -r..=r {
            for dz in -r..=r {
                if !octagon(dx, dz, r) || octagon(dx, dz, next - 1) {
                    continue;
                }
                let b = if dx == 0 && dz == 0 {
                    id::WICKLIGHT
                } else if i == 0 {
                    id::AZURE_TILE
                } else if dx == 0 || dz == 0 || dx.abs() == dz.abs() {
                    id::COPPER_PLATE
                } else {
                    glaze
                };
                put(cx + dx, y + i as i32, cz + dz, b);
            }
        }
    }
    let peak = y + radii.len() as i32;
    put(cx, peak, cz, id::COPPER_PATINA);
    put(cx, peak + 1, cz, id::LANTERN_CYAN);
}

// A covered channel carried over the treasury arch. Its two glass-fronted
// downpipes show the water all the way to the cistern floor.
fn aqueduct(put: &mut Place<'_>) {
    for x in -11i32..=11 {
        let a = x.abs();
        for y in 0..=5 {
            let b = match (a, y) {
                (8, _) => id::WATER,
                (3 | 7 | 9 | 11, 0 | 4) => id::AZURE_TILE,
                (3 | 7 | 9 | 11, _) => id::TRAVERTINE,
                (_, 5) => id::MARBLE_TILE,
                (2 | 4 | 6 | 10, 4) => id::VERDIGRIS,
                _ => continue,
            };
            put(x, y, 10, b);
            if a == 8 {
                put(x, y, 9, id::GLASS_TEAL);
                put(x, y, 11, id::VERDIGRIS);
            }
        }
        for z in 9..=11 {
            let b = if z == 10 && a < 11 {
                id::WATER
            } else {
                id::VERDIGRIS
            };
            put(x, 6, z, b);
        }
        put(x, 7, 10, id::GLASS_TEAL);
    }
    for x in [-2, 2] {
        put(x, 0, 10, id::MARBLE_POLISHED);
        put(x, 1, 10, id::LANTERN_CYAN);
    }
}

fn bathhouse(hash: u32, put: &mut Place<'_>) {
    let high = hash & 0x80 != 0;
    let glaze = if hash & 0x40 == 0 {
        id::VERDIGRIS
    } else {
        id::COPPER_PATINA
    };
    let cold = if hash & 0x8000 == 0 { -1 } else { 1 };
    let paired = hash & 0x200 != 0;
    for x in -11i32..=11 {
        for z in -12i32..=11 {
            let (a, b) = (x.abs(), z.abs());
            if z < -9 && a > 3 {
                continue;
            }
            // The blue and rose baths share a dry marble spine. One plan
            // has long lap pools, the other divides each into two basins.
            let wet = a >= 2 && octagon(x, z, 4) && !(paired && z == 0);
            let floor = if wet {
                let bed = match (a, b) {
                    (3, 2) if x.signum() == cold => id::CRYSTAL_CYAN,
                    (3, 2) => id::CRYSTAL_ROSE,
                    _ if (a + b) % 2 == 0 => id::MARBLE_TILE,
                    _ if x.signum() == cold => id::AZURE_TILE,
                    _ => id::ROSE_BRICK,
                };
                put(x, -2, z, bed);
                id::WATER
            } else if a == 1 || (a > 1 && octagon(x, z, 5)) {
                id::VERDIGRIS
            } else if (a + b) % 4 == 0 {
                id::AZURE_TILE
            } else if (a + b) % 4 == 2 {
                id::MARBLE_TILE
            } else {
                id::MARBLE_POLISHED
            };
            put(x, -1, z, floor);
            if octagon(x, z, 6) && !octagon(x, z, 5) {
                let pier = a.max(b) == 6 && a.min(b) == 3;
                for y in 0..5 {
                    let b = match y {
                        4 if (a + b) % 2 == 0 => id::GLASS_TEAL,
                        4 => id::CHALK_BRICK,
                        3 if a.min(b) >= 2 => id::TRAVERTINE,
                        0 if pier => id::AZURE_TILE,
                        _ if pier => id::MARBLE_POLISHED,
                        _ => continue,
                    };
                    put(x, y, z, b);
                }
            }
        }
    }
    let radii: &[i32] = if high {
        &[6, 6, 6, 5, 5, 4, 3, 1]
    } else {
        &[6, 6, 5, 4, 2, 1]
    };
    dome(put, 0, 5, 0, radii, glaze);
    aqueduct(put);
    for side in [-1, 1] {
        let cx = side * 9;
        let h = mix(side, 7, 2, hash);
        let cz = if h & 1 == 0 { -6 } else { 6 };
        let (stone, light) = if side == cold {
            (id::AZURE_TILE, id::CRYSTAL_CYAN)
        } else {
            (id::ROSE_BRICK, id::CRYSTAL_ROSE)
        };
        // Private plunge room opposite a towel bench and planted rest court.
        for dx in -1..=1 {
            for dz in -1..=1 {
                put(
                    cx + dx,
                    -2,
                    cz + dz,
                    if dx == 0 && dz == 0 { light } else { stone },
                );
                put(cx + dx, -1, cz + dz, id::WATER);
            }
        }
        for dx in [-2, 2] {
            for dz in [-2, 2] {
                for y in 0..=3 {
                    let b = if y == 0 || y == 3 {
                        stone
                    } else {
                        id::MARBLE_POLISHED
                    };
                    put(cx + dx, y, cz + dz, b);
                }
            }
        }
        let glass = if side == cold {
            id::GLASS_TEAL
        } else {
            id::GLASS_ROSE
        };
        for offset in -1..=1 {
            for y in 0..=2 {
                let panel = if y == 0 { stone } else { glass };
                put(cx + side * 2, y, cz + offset, panel);
                if h & 2 != 0 {
                    put(cx + offset, y, cz + cz.signum() * 2, panel);
                }
            }
        }
        let cap = if side == cold { glaze } else { id::ROSESTONE };
        let profile: &[i32] = if h & 4 == 0 {
            &[2, 2, 1]
        } else {
            &[2, 2, 2, 1]
        };
        dome(put, cx, 3, cz, profile, cap);
        for z in -cz - 2..=-cz + 2 {
            put(cx + side, 0, z, id::WOVEN_RUSHES);
        }
        put(cx + side, 1, -cz - 1, id::FELT_WHITE);
        put(
            cx + side,
            1,
            -cz,
            if side == cold {
                id::FELT_TEAL
            } else {
                id::FELT_RED
            },
        );
        for z in [-9, 8] {
            put(side * 4, 0, z, id::ROSE_BRICK);
            put(side * 4, 1, z, id::AGAVE);
        }
        for x in 7..=11 {
            put(x * side, 0, 0, stone);
            if x % 2 == 1 {
                put(
                    x * side,
                    1,
                    0,
                    if x == 9 {
                        id::LANTERN_WARM
                    } else {
                        id::STARFLOWER
                    },
                );
            }
        }
    }
}

// The ring faces the road. At some shrines a perforated sun casts daylight
// down through the roof, at others the centre is a glowing amber lens.
fn sun_wheel(put: &mut Place<'_>, open: bool, winged: bool) {
    for x in -4i32..=4 {
        for dy in -4i32..=4 {
            let d = x * x + dy * dy;
            let b = match d {
                0..=4 if open => continue,
                0 => id::SUNBELL_MOSAIC,
                1..=4 => id::WICKLIGHT,
                5..=8 if open => id::WICKLIGHT,
                5..=8 => id::GLASS_AMBER,
                9..=13 => id::OCHRESTONE,
                14..=20 => id::JASPER,
                _ => continue,
            };
            put(x, 18 + dy, 2, b);
            // A projecting double lip makes the disc legible in profile.
            if d >= 9 {
                let rim = if d <= 13 {
                    id::OCHRE_BRICK
                } else {
                    id::BASALT_BRICK
                };
                put(x, 18 + dy, 1, rim);
                put(x, 18 + dy, 3, rim);
            }
        }
    }
    for side in [-1, 1] {
        for k in 5..=7 {
            let b = if k == 6 {
                id::WICKLIGHT
            } else {
                id::SUNBELL_MOSAIC
            };
            put(0, 18 + side * k, 2, b);
            if !winged {
                put(side * k, 18, 2, b);
            }
        }
        for sign in [-1, 1] {
            for k in 3..=4 {
                if winged && sign < 0 && k == 4 {
                    continue;
                }
                put(side * (k + 1), 18 + sign * k, 2, id::OCHRE_BRICK);
                put(side * (k + 1), 18 + sign * (k + 1), 2, id::COPPER_PLATE);
            }
        }
        if winged {
            for k in 5..=10 {
                for dy in 0..=10 - k {
                    put(
                        side * k,
                        18 - dy,
                        2,
                        if dy % 2 == 0 {
                            id::OCHRE_BRICK
                        } else {
                            id::JASPER
                        },
                    );
                }
            }
        }
        for y in 12..=14 {
            put(
                side * 3,
                y,
                2,
                if y == 14 {
                    id::SUNBELL_MOSAIC
                } else {
                    id::BASALT_PILLAR
                },
            );
        }
    }
}

fn ritual_hall(put: &mut Place<'_>, hash: u32) {
    let screened = hash & 0x2000 != 0;
    let open = hash & 0x800 != 0;
    for x in -5i32..=5 {
        for z in -3i32..=7 {
            let (a, b) = (x.abs(), (z - 2).abs());
            let r = a.max(b);
            if a + b > 9 {
                continue;
            }
            if z >= -1 {
                let inlay = match (a, b) {
                    (0, 0) | (1, 1) => id::SUNBELL_MOSAIC,
                    (0, 1..=3) | (1..=3, 0) => id::OCHRE_BRICK,
                    _ if a + b == 3 || a == 4 => id::JASPER,
                    _ => id::TRAVERTINE,
                };
                put(x, 4, z, inlay);
            }
            if a == 4 && b % 4 == 0 {
                for y in 5..=9 {
                    let block = match y {
                        5 => id::FELL_CARVED,
                        9 => id::SUNBELL_MOSAIC,
                        _ => id::BASALT_PILLAR,
                    };
                    put(x, y, z, block);
                }
            } else if a == 4 && b < 4 && screened {
                for y in 5..=9 {
                    let b = if (6..=8).contains(&y) {
                        id::GLASS_AMBER
                    } else {
                        id::JASPER
                    };
                    put(x, y, z, b);
                }
            }
            if z == 7 {
                for y in 5i32..=9 {
                    let b = match a + (y - 7).abs() {
                        0 | 1 => id::WICKLIGHT,
                        2 => id::SUNBELL_MOSAIC,
                        _ if a % 2 == 1 => id::JASPER,
                        _ => id::OCHRE_BRICK,
                    };
                    put(x, y, z, b);
                }
            }
            if r == 4 || z == 7 {
                put(
                    x,
                    10,
                    z,
                    if (a + b) % 2 == 0 {
                        id::JASPER
                    } else {
                        id::SUNBELL_MOSAIC
                    },
                );
            }
            if r >= 2 {
                put(
                    x,
                    11,
                    z,
                    if r == 5 {
                        id::BASALT_BRICK
                    } else {
                        id::OCHRE_BRICK
                    },
                );
            } else if !open && r != 0 {
                put(x, 11, z, id::GLASS_AMBER);
            }
            if r == 2 || (!open && r == 3 && b != 0) {
                put(x, 12, z, id::TRAVERTINE);
            }
        }
    }
    for x in -2i32..=2 {
        put(
            x,
            5,
            6,
            if x == 0 {
                id::SUNBELL_MOSAIC
            } else {
                id::BASALT_BRICK
            },
        );
    }
    for side in [-1, 1] {
        put(2 * side, 6, 6, id::LANTERN_WARM);
        for z in [0, 4] {
            put(3 * side, 5, z, id::FELL_CARVED);
            put(3 * side, 6, z, id::WICK);
        }
    }
    sun_wheel(put, open, hash & 0x4000 != 0);
}

fn sun_temple(hash: u32, put: &mut Place<'_>) {
    let cut = 2 + (hash >> 3 & 1) as i32;
    let stone = if hash & 0x100 == 0 {
        id::OCHRE_BRICK
    } else {
        id::ROSE_BRICK
    };
    // Five receding courses, broken at the front for the stair.
    for y in 0i32..5 {
        let r = 11 - y;
        for x in -r..=r {
            for z in 1 - r..=1 + r {
                let (a, b) = (x.abs(), (z - 1).abs());
                if (a <= 3 && z <= -2) || a + b > 2 * r - cut {
                    continue;
                }
                let b = if a + b == 2 * r - cut {
                    id::JASPER
                } else if a.max(b) == r && a.min(b) % 4 == 0 {
                    id::SUNBELL_MOSAIC
                } else if y % 2 == 0 {
                    stone
                } else {
                    id::TRAVERTINE
                };
                put(x, y, z, b);
            }
        }
    }
    // A half-block per pace, independent of the site's rotation.
    let slab = reg().slab_of(id::MARBLE_TILE).unwrap();
    for x in -3i32..=3 {
        put(x, -1, -12, id::RIVER_PAVING);
        for step in 0..10 {
            let z = step - 11;
            let top = step / 2;
            for y in 0..top {
                put(x, y, z, stone);
            }
            if x.abs() == 3 {
                put(x, top, z, id::JASPER);
                put(x, top + 1, z, id::OCHRE_BRICK);
                if step % 4 == 0 {
                    put(x, top + 2, z, id::LANTERN_WARM);
                }
            } else {
                put(
                    x,
                    top,
                    z,
                    if step % 2 == 0 { slab } else { id::MARBLE_TILE },
                );
            }
        }
    }
    // Tall paired obelisks guard either the approach or the far terrace.
    let tall_row = if hash & 0x20 == 0 { -5 } else { 5 };
    for side in [-1, 1] {
        for z in [-5, 5] {
            let x = 8 * side;
            for dx in -1..=1 {
                for dz in -1..=1 {
                    for y in 3..=5 {
                        put(
                            x + dx,
                            y,
                            z + dz,
                            if y == 4 { id::JASPER } else { id::OCHRE_BRICK },
                        );
                    }
                }
            }
            let top = if z == tall_row {
                11 + (hash >> 16 & 3) as i32
            } else {
                7
            };
            for y in 6..=top {
                let b = match top - y {
                    0 => id::COPPER_PLATE,
                    1 => id::WICKLIGHT,
                    2 => id::SUNBELL_MOSAIC,
                    _ => id::BASALT_PILLAR,
                };
                put(x, y, z, b);
            }
            put(x, top + 1, z, id::LANTERN_WARM);
        }
    }
    ritual_hall(put, hash);
}
