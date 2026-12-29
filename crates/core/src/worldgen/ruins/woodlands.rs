//! Woodland landmarks. The causeway, garden path and nave all enter from -Z.

use super::Ruin;
use crate::block::{id, reg};
use crate::noise::mix;

type Place<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::MoonShrine => (0, 0, 7),
        Ruin::Apothecary => (0, 0, 6),
        Ruin::Archive => (0, 0, 8),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    // Decouple the plan from bits already used for site selection and rotation.
    let h = mix(17, 81, 5, hash);
    let hand = if h & 1 == 0 { 1 } else { -1 };
    let mut draw = |x: i32, y, z, b| put(hand * x, y, z, b);
    match kind {
        Ruin::MoonShrine => shrine(&mut draw, h),
        Ruin::Apothecary => apothecary(&mut draw, h),
        Ruin::Archive => archive(&mut draw, h),
        _ => unreachable!(),
    }
}

fn post(put: &mut Place<'_>, x: i32, z: i32, base: i32, top: i32, b: u16) {
    for y in base..=top {
        put(x, y, z, b);
    }
}

fn shrine(put: &mut Place<'_>, h: u32) {
    let rail = reg().fence_of(id::CINDER_PLANK).unwrap();
    let (leaf, light, glaze) = if h & 2 == 0 {
        (id::BLOSSOM_LEAF, id::LANTERN_ROSE, id::GLASS_ROSE)
    } else {
        (id::SILVER_LEAF, id::LANTERN_CYAN, id::GLASS_TEAL)
    };

    reflecting_pond(put, h, rail, leaf, light);
    shrine_hall(put, h, rail, light);
    pagoda(put, h, glaze, light);
}

fn reflecting_pond(put: &mut Place<'_>, h: u32, rail: u16, leaf: u16, light: u16) {
    // The stone lantern stands on a little island, reached by stepping stones.
    let island = 6 + (h >> 2 & 1) as i32;
    for z in -12i32..=-4 {
        for x in -12i32..=12 {
            let d = x * x + 5 * (z + 7).pow(2);
            let r = mix(x, 0, z, h);
            if x.abs() <= 2 {
                let edge = x.abs() == 2;
                put(
                    x,
                    -1,
                    z,
                    if edge {
                        id::CINDER_PLANK
                    } else {
                        id::LANTERN_PLANK
                    },
                );
                if edge && (-10..=-4).contains(&z) && (x < 0 || z != -7) {
                    if z == -10 || z == -4 {
                        put(x, 0, z, id::BOUND_BEAM);
                        put(x, 1, z, light);
                    } else {
                        put(x, 0, z, rail);
                    }
                }
            } else if (x - island).abs() + (z + 7).abs() <= 1 || (x < island && x > 0 && z == -7) {
                put(x, -1, z, id::MARBLE_TILE);
            } else if d <= 119 {
                put(
                    x,
                    -2,
                    z,
                    if r & 31 == 0 {
                        id::CRYSTAL_CYAN
                    } else {
                        id::AZURE_TILE
                    },
                );
                put(x, -1, z, id::WATER);
                if d > 65 && r & 7 == 0 {
                    put(x, 0, z, id::MIREPAD);
                }
            } else if d <= 148 {
                put(x, -1, z, id::RIVER_PAVING);
                if r & 3 == 0 {
                    put(x, 0, z, id::COTTON_GRASS);
                }
            }
        }
    }
    for (y, b) in [
        id::FELL_CARVED,
        id::BASALT_PILLAR,
        id::CRYSTAL_CYAN,
        id::SLATE_SHINGLE,
    ]
    .into_iter()
    .enumerate()
    {
        put(island, y as i32, -7, b);
    }

    // A low tree leans across the pond. Three staggered sprays leave the
    // causeway clear, even when the longest bough flowers.
    put(-9, -1, -9, id::MOSSY_BRICK);
    post(put, -9, -9, 0, 3, id::DUSK_LOG);
    for (x, y, z) in [(-11i32, 4, -9), (-8, 6, -10), (-6, 4, -8)] {
        for dx in x.min(-9)..=x.max(-9) {
            put(dx, 3, -9, id::DUSK_ROOT);
        }
        post(put, x, z, 3, y, id::DUSK_LOG);
        for dz in -2i32..=2 {
            for dx in -2i32..=2 {
                let d = dx * dx + dz * dz;
                if x + dx < -12 || d > 5 {
                    continue;
                }
                let drop = i32::from(mix(x + dx, y, z + dz, h) & 3 == 0);
                post(put, x + dx, z + dz, y - drop, y + i32::from(d < 3), leaf);
            }
        }
    }
}

fn shrine_hall(put: &mut Place<'_>, h: u32, rail: u16, light: u16) {
    // Open verandah around a round, moonlit marble inlay.
    for z in -3i32..=11 {
        for x in -7i32..=7 {
            let d = x * x + (z - 3).pow(2);
            let rim = x.abs().max((z - 4).abs()) == 7;
            let floor = match d {
                0..=8 => id::MARBLE_POLISHED,
                9..=14 => id::AZURE_TILE,
                _ if rim => id::ROSE_BRICK,
                _ => id::DUSK_PLANK,
            };
            put(x, -1, z, floor);
            if rim && (z == 11 || x.abs() == 7) && (z - 4).abs() > 1 {
                put(x, 0, z, rail);
            }
            if x.abs().max((z - 4).abs()) == 6 {
                put(x, 5, z, id::CINDER_PLANK);
                if x % 3 == 0 && (z - 4) % 3 == 0 && x != 0 {
                    put(x, 0, z, id::FELL_CARVED);
                    post(put, x, z, 1, 4, id::CINDER_LOG);
                    put(x, 5, z, id::BOUND_BEAM);
                    for side in [-1, 1] {
                        put(x + side, 4, z, id::CINDER_PLANK);
                        put(x, 4, z + side, id::CINDER_PLANK);
                    }
                }
            }
        }
    }
    for s in [-1, 1] {
        side_court(put, s, h, light);
        for z in 1..=6 {
            put(s * 4, -1, z, id::WOVEN_RUSHES);
            if z % 2 == 0 {
                put(s * 4, 0, z, id::BEDROLL);
            }
        }
        for x in 1..=3 {
            put(s * x, 0, 7, id::ROSE_BRICK);
            put(s * x, 1, 7, if x == 3 { light } else { id::WICK });
        }
    }

    // Crescent screen behind the offerings.
    for (y, row) in [
        "...ooo...",
        "..oo.....",
        ".oo......",
        ".oo...*..",
        ".oo......",
        "..oo.....",
        "...ooo...",
    ]
    .iter()
    .enumerate()
    {
        for (i, glyph) in row.bytes().enumerate() {
            let b = match glyph {
                b'o' => id::MARBLE_POLISHED,
                b'*' => id::CRYSTAL_CYAN,
                _ if i == 0 || i == 8 => id::BOUND_BEAM,
                _ => id::AZURE_TILE,
            };
            put(i as i32 - 4, y as i32, 8, b);
        }
    }
}

fn pagoda(put: &mut Place<'_>, h: u32, glaze: u16, light: u16) {
    // The narrower variant exposes an extra walk around the second storey.
    let narrow = (h >> 4 & 1) as i32;
    let rise = 5 + (h >> 5 & 1) as i32;
    for (tier, radius) in [8, 6 - narrow, 4 - narrow].into_iter().enumerate() {
        let y = 6 + tier as i32 * rise;
        if tier != 0 {
            let wall = radius - 2;
            for x in -wall..=wall {
                for z in -wall..=wall {
                    if x.abs().max(z.abs()) != wall {
                        continue;
                    }
                    let corner = x.abs() == z.abs();
                    let lintel = if tier == 2 { -1 } else { 0 };
                    for k in lintel..=rise - 2 {
                        let b = if corner {
                            id::CINDER_LOG
                        } else if k <= 1 {
                            id::BOUND_BEAM
                        } else if k == 2 {
                            id::WICKLIGHT
                        } else {
                            glaze
                        };
                        put(x, y - k, z + 4, b);
                    }
                }
            }
        }
        swept_roof(put, y, radius, tier == 2, light);
    }
    let peak = 6 + 2 * rise + 4;
    put(0, peak, 4, id::COPPER_PLATE);
    put(2, peak + 2, 4, id::GLASS);
    for (y, row) in ["..###", ".##..", "##..*", ".##..", "..###"]
        .iter()
        .enumerate()
    {
        for (i, c) in row.bytes().enumerate() {
            if c != b'.' {
                put(
                    i as i32 - 2,
                    peak + 1 + y as i32,
                    4,
                    if c == b'*' {
                        id::CRYSTAL_CYAN
                    } else {
                        id::MARBLE_POLISHED
                    },
                );
            }
        }
    }
}

fn side_court(put: &mut Place<'_>, side: i32, h: u32, light: u16) {
    // Each gap in the veranda rail leads out to a raked gravel court.
    // One can house a bronze chime. In a silent garden only the plinth remains.
    let bell = side == 1 && h & 8 != 0;
    for dz in -5i32..=5 {
        for dx in -2i32..=2 {
            let x = (10 + dx) * side;
            let z = 4 + dz;
            let r = mix(x, 11, z, h);
            let b = if dx == 2 || dz.abs() == 5 {
                id::MOSSY_BRICK
            } else if dz == 0 || (dx == 0 && dz.abs() <= 2) {
                id::RIVER_PAVING
            } else if dz.abs() % 2 == 0 {
                id::PUMICE
            } else {
                id::TRAVERTINE
            };
            put(x, -1, z, b);
            if dx == 0 && dz.abs() == 3 {
                post(put, x, z, 0, (r % 3) as i32, id::SHALE);
                put(x + side, 0, z, id::MOSSY_BRICK);
            } else if b == id::MOSSY_BRICK && r & 3 == 0 {
                put(x, 0, z, id::STARFLOWER);
            }
        }
    }
    let x = side * 10;
    put(x, 0, 4, id::FELL_CARVED);
    if bell {
        for i in -1..=1 {
            if i != 0 {
                post(put, x + i, 4, 0, 3, id::CINDER_LOG);
            }
            put(x + i, 4, 4, id::BOUND_BEAM);
            for z in 3..=5 {
                put(x + i, 5, z, id::AZURE_TILE);
            }
        }
        put(x, 3, 4, id::COPPER_PLATE);
        put(x, 2, 4, id::CHIME);
    } else {
        put(x, 1, 4, light);
    }
}

fn swept_roof(put: &mut Place<'_>, base: i32, radius: i32, crown: bool, light: u16) {
    for x in -radius..=radius {
        for z in -radius..=radius {
            let inner = radius - x.abs().max(z.abs());
            let tip = radius - x.abs().min(z.abs());
            let curl = i32::from(tip <= 2) + i32::from(tip == 0);
            let slope = if crown { inner } else { (inner / 2).min(2) };
            let y = base + slope + curl;
            let tile = if inner == 0 {
                id::AZURE_TILE
            } else if x.abs() == z.abs() {
                id::COPPER_PATINA
            } else {
                id::SLATE_SHINGLE
            };
            put(
                x,
                y - 1,
                z + 4,
                if inner == 0 {
                    id::CINDER_PLANK
                } else {
                    id::DUSK_PLANK
                },
            );
            put(x, y, z + 4, tile);
            if tip == 0 {
                put(x, y, z + 4, id::COPPER_PLATE);
                put(x, y + 1, z + 4, light);
            }
        }
    }
}

fn apothecary(put: &mut Place<'_>, h: u32) {
    let bay = if h & 2 == 0 { 2 } else { 5 };
    let (roof, potion, lamp) = if h & 4 == 0 {
        (id::PLUM_LEAF, id::GLASS_ROSE, id::LANTERN_ROSE)
    } else {
        (id::WILLOW_LEAF, id::GLASS_TEAL, id::LANTERN_GREEN)
    };
    herb_garden(put, h, lamp);
    glasshouse(put, bay, potion);

    cottage(put, h, bay, roof, lamp);
    flask_sign(put, potion, lamp);

    // Specimen shelves, an infusion bench and a pallet in the warm corner.
    for x in -4i32..=4 {
        put(x, 0, 8, id::FEN_PLANK);
        put(
            x,
            1,
            8,
            match x {
                -4 | 4 => id::LANTERN_WARM,
                -3 | 3 => id::CRYSTAL_SPRIG,
                -1 | 1 => id::GLOWCAP,
                0 => id::WORKBENCH,
                _ => id::GLASS_AMBER,
            },
        );
        put(x, 3, 8, id::DUSK_PLANK);
        put(x, 4, 8, if x % 2 == 0 { id::GLASS_TEAL } else { potion });
    }
    for z in 0..=4 {
        put(3, 0, z, id::WORKBENCH);
        put(
            3,
            1,
            z,
            [lamp, id::AGAVE, id::WICK, id::DUSKBELL, id::GLOWCAP][z as usize],
        );
    }
    put(-3, 0, 7, id::BEDROLL);
    put(-4, 0, 7, id::LANTERN_WARM);
    chimney(put, 2 + (h >> 4 & 3) as i32, 16 + (h >> 6 & 3) as i32, h);
}

fn cottage(put: &mut Place<'_>, h: u32, bay: i32, roof: u16, lamp: u16) {
    // Low walls, then a steepening pitch with a long crooked cap at the ridge.
    let lift = (h >> 3 & 1) as i32;
    let pitch = |x: i32| {
        let d = 7 - (x - 1).abs();
        [4, 5, 5, 6, 7, 9, 11, 13][d as usize] + lift * (d - 4).max(0)
    };
    for x in -6i32..=8 {
        for z in -4i32..=10 {
            let top = pitch(x);
            let end = z == -4 || z == 10;
            let edge = x == -6 || x == 8;
            let b = if (x == 1 || edge) && end {
                id::COPPER_PLATE
            } else if end || edge || x == 1 {
                id::COPPER_PATINA
            } else if (z - bay).abs() <= 1 && (-3..=-2).contains(&x) {
                id::LATTICE_GLASS
            } else if mix(x, top, z, h) & 7 == 0 {
                roof
            } else {
                id::THATCH
            };
            let lower = if edge {
                top
            } else if x < 1 {
                pitch(x - 1)
            } else {
                pitch(x + 1)
            };
            post(put, x, z, lower, top, b);
            if edge || end {
                continue;
            }
            put(
                x,
                -1,
                z,
                if x.abs() < 2 {
                    id::WOVEN_RUSHES
                } else {
                    id::PARQUET
                },
            );
            if x != -5 && x != 7 && z != -3 && z != 9 {
                continue;
            }
            let door = (z == -3 && x.abs() <= 1) || (x == -5 && (z - bay).abs() <= 1);
            for y in 0..top {
                if door && y < 3 {
                    continue;
                }
                let stud = x == -5 || x == 7;
                let frame = if stud {
                    z % 3 == 0 || (x == -5 && (z - bay).abs() == 2)
                } else {
                    x.abs() == 2 || x == 5 || (y > 5 && x == 1)
                };
                let b = if frame || y == 4 || (door && y == 3) {
                    id::TIMBER_FRAME
                } else if y == 0 {
                    id::ROSE_BRICK
                } else if y <= 2 {
                    id::LATTICE_GLASS
                } else if y == 3 && (x + z) % 4 == 0 {
                    id::WICKLIGHT
                } else {
                    id::LIME_PLASTER
                };
                put(x, y, z, b);
            }
        }
    }
    for (x, y, z) in [
        (1, pitch(1) + 1, -4),
        (1, pitch(1) + 1, -5),
        (1, pitch(1) + 2, -5),
    ] {
        put(x, y, z, id::COPPER_PLATE);
    }
    put(1, pitch(1) + 3, -5, lamp);
}

fn flask_sign(put: &mut Place<'_>, potion: u16, lamp: u16) {
    // A blown-glass flask sign with a cork, a narrow neck and a lit meniscus.
    for (y, row) in [
        ".###.", "#ppp#", "#***#", ".#g#.", "..g..", ".###.", "..c..",
    ]
    .iter()
    .enumerate()
    {
        for (i, glyph) in row.bytes().enumerate() {
            let b = match glyph {
                b'#' => id::COPPER_PLATE,
                b'p' => potion,
                b'*' => id::WICKLIGHT,
                b'g' => id::GLASS,
                b'c' => id::CINDER_PLANK,
                _ => continue,
            };
            put(i as i32 - 1, y as i32 + 5, -4, b);
        }
    }
    for x in -2i32..=2 {
        put(x, 4, -4, id::FEN_PLANK);
        put(
            x,
            3,
            -5,
            if x.abs() == 2 {
                id::BOUND_BEAM
            } else {
                id::CLAY_ROOF
            },
        );
        if x.abs() == 2 {
            post(put, x, -5, 0, 2, id::FEN_LOG);
            put(x, 0, -6, id::ROSE_BRICK);
            put(x, 1, -6, lamp);
        }
    }
}

fn herb_garden(put: &mut Place<'_>, h: u32, lamp: u16) {
    let curb = reg().slab_of(id::FEN_PLANK).unwrap();
    let rail = reg().fence_of(id::FEN_PLANK).unwrap();
    let herbs = [
        id::MOONTHISTLE,
        id::HEATHER,
        id::FIREWEED,
        id::SKYFLAX,
        id::AGAVE,
        id::BRAMBLEBERRY,
    ];
    for z in -12i32..=-4 {
        for x in -2i32..=2 {
            let r = mix(x, 1, z, h);
            if x.abs() < 2 || r & 1 == 0 {
                put(
                    x,
                    -1,
                    z,
                    if r & 3 == 0 {
                        id::TRAVERTINE
                    } else {
                        id::RIVER_PAVING
                    },
                );
            }
        }
    }
    for side in [-1, 1] {
        let channel = 6 + (mix(side, 2, 0, h) % 3) as i32;
        for i in 3..=11 {
            let x = i * side;
            for z in -11..=-5 {
                if i == 3 || i == 11 || z == -11 || z == -5 {
                    put(x, 0, z, curb);
                } else if i == channel {
                    put(x, -1, z, id::WATER);
                } else {
                    let row = (i + side + (h >> 12 & 7) as i32) as usize;
                    put(x, -1, z, id::LOAM);
                    put(
                        x,
                        0,
                        z,
                        if mix(x, 3, z, h) & 7 == 0 {
                            id::GLOWCAP
                        } else {
                            herbs[row % herbs.len()]
                        },
                    );
                }
            }
            put(x, 0, -12, rail);
            if i == 3 || i == 11 {
                put(x, 0, -12, id::FEN_LOG);
                put(x, 1, -12, lamp);
            }
            // One bed has a leafy drying arbor. The other gets full sun.
            if side == 1 {
                if i == 3 || i == 11 {
                    post(put, x, -7, 0, 2, id::FEN_LOG);
                }
                put(x, 3, -7, rail);
                put(x, 4, -7, id::WILLOW_LEAF);
                if i % 2 == 0 {
                    put(x, 3, -8, id::WILLOW_LEAF);
                    put(x, 2, -8, id::HANGING_VINE);
                }
            }
        }
    }
}

fn glasshouse(put: &mut Place<'_>, bay: i32, glass: u16) {
    // Chamfer the corners, then step the copper ribs inward to a single vent.
    // The main wall and its doorway close the fourth side at dx = 3.
    for dx in -3i32..=2 {
        for dz in -3i32..=3 {
            let (x, z) = (dx - 8, bay + dz);
            let r = dx.abs().max(dz.abs());
            let d = dx.abs() + dz.abs();
            if d > 5 {
                continue;
            }
            let rib = dx == 0 || dz == 0;
            let top = 7 - r;
            put(x, -1, z, id::RIVER_PAVING);
            if r == 3 {
                put(x, 0, z, id::MOSSY_BRICK);
                post(
                    put,
                    x,
                    z,
                    1,
                    3,
                    if d == 5 { id::BOUND_BEAM } else { id::GLASS },
                );
                put(x, 4, z, id::COPPER_PATINA);
            } else {
                let b = if rib { id::COPPER_PATINA } else { glass };
                post(put, x, z, top - 1, top, b);
                if dz.abs() == 2 {
                    put(x, 0, z, id::MOSS_SWARD);
                    put(
                        x,
                        1,
                        z,
                        if dx == 0 {
                            id::GLOWCAP
                        } else if dz < 0 {
                            id::CAVE_FERN
                        } else {
                            id::STARFLOWER
                        },
                    );
                }
            }
        }
    }
    put(-8, 8, bay, id::LANTERN_GREEN);
    put(-9, 0, bay, id::WORKBENCH);
    put(-9, 1, bay, id::LANTERN_GREEN);
}

fn chimney(put: &mut Place<'_>, z: i32, height: i32, h: u32) {
    // A broad fireplace kicks out through the eave and splits into two pots.
    for y in 0..=height {
        let axis = 6 + ((y - 6) / 3).clamp(0, 2);
        for dx in -1i32..=1 {
            for dz in -1i32..=1 {
                let x = axis + dx;
                let b = if y == 0 && dz.abs() == 1 && dx == 0 {
                    id::KILN
                } else if y == 1 && dx == -1 && dz == 0 {
                    id::CINDERROCK
                } else if y == 3 || y == 8 || y == height - 1 {
                    id::COPPER_PLATE
                } else if mix(x, y, z + dz, h) & 7 == 0 {
                    id::JASPER
                } else {
                    id::ROSE_BRICK
                };
                put(x, y, z + dz, b);
            }
        }
    }
    for side in [-1, 1] {
        let top = height + 3 + side;
        post(put, 8, z + side, height + 1, top, id::CINDER_BRICK);
        put(8, top, z + side, id::COPPER_PATINA);
        put(8, top + 1, z + side, id::DARKFELL);
    }
}

fn archive(put: &mut Place<'_>, h: u32) {
    let tower = if h & 2 == 0 { -6 } else { 6 };
    let (glass, runner, leaves) = if h & 4 == 0 {
        (id::GLASS_TEAL, id::FELT_TEAL, id::GOLD_LEAF)
    } else {
        (id::GLASS_ROSE, id::FELT_RED, id::PLUM_LEAF)
    };
    let seat = reg().slab_of(id::LANTERN_PLANK).unwrap();
    forecourt(put, seat, leaves);
    reading_hall(put, h, tower, runner, glass, leaves);
    galleries(put, h, seat);
    clock_tower(put, tower, 18 + (h >> 6 & 1) as i32, glass);
}

fn forecourt(put: &mut Place<'_>, seat: u16, leaves: u16) {
    // Two outdoor reading benches face the mosaic walk.
    for z in -12i32..=-7 {
        for x in -7i32..=7 {
            let b = if (x.abs() + (z + 10).abs()) % 4 == 0 {
                id::SUNBELL_MOSAIC
            } else if x.abs() == 3 {
                id::TRAVERTINE
            } else {
                id::RIVER_PAVING
            };
            put(x, -1, z, b);
        }
    }
    for side in [-1, 1] {
        for z in -11..=-8 {
            put(side * 5, 0, z, seat);
            put(side * 6, 0, z, id::LANTERN_PLANK);
            put(side * 7, 0, z, leaves);
            put(side * 7, 1, z, id::WILLOW_LEAF);
        }
        for z in [-11, -8] {
            put(side * 4, 0, z, id::FELL_CARVED);
            put(side * 4, 1, z, id::LANTERN_WARM);
        }
    }
}

fn reading_hall(put: &mut Place<'_>, h: u32, tower: i32, runner: u16, glass: u16, leaves: u16) {
    // Some halls have a narrow pointed vault, others a broad barrel vault.
    // The ribs line up with the buttresses and the columns in the nave.
    let vault = |x: i32| {
        let d = 9 - x.abs();
        10 + if h & 8 == 0 {
            d
        } else {
            [0, 1, 3, 5, 6, 7, 7, 8, 8, 8][d as usize]
        }
    };
    for z in -7i32..=11 {
        let rib = (z - 2) % 4 == 0;
        for x in -9i32..=9 {
            let a = x.abs();
            let top = vault(x);
            let low = vault((a + 1).min(9));
            let b = if a == 0 || rib || z == -7 || z == 11 {
                id::COPPER_PATINA
            } else if a == 2 && z % 2 != 0 {
                id::LATTICE_GLASS
            } else {
                id::SLATE_SHINGLE
            };
            post(put, x, z, low, top, b);
            if rib {
                post(put, x, z, low - 2, low - 1, id::DUSK_PLANK);
            }
            if a == 9 || z == -7 || z == 11 {
                continue;
            }
            let floor = match a {
                0 if rib => id::SUNBELL_MOSAIC,
                0 | 1 => runner,
                2 => id::LANTERN_PLANK,
                _ => id::PARQUET,
            };
            put(x, -1, z, floor);
            if z == -6 || z == 10 {
                for y in 0..low {
                    if z == -6 && a <= 2 && y < 5 - a {
                        continue;
                    }
                    put(x, y, z, gable(x, y, glass));
                }
            } else if a == 8 {
                for y in 0..low {
                    let b = if rib {
                        id::BOUND_BEAM
                    } else if y == 0 || y == 5 {
                        id::TRAVERTINE
                    } else if y == 1 || y == 6 {
                        id::TIMBER_FRAME
                    } else if y == 9 {
                        glass
                    } else {
                        id::LATTICE_GLASS
                    };
                    put(x, y, z, b);
                }
            }
        }
        // Vines hang from the eaves between buttresses, clear of the clock.
        for s in [-1, 1] {
            if s == 1 && (z - tower).abs() <= 2 {
                continue;
            }
            if rib {
                post(put, s * 9, z, 0, 9, id::TRAVERTINE);
                post(put, s * 10, z, 0, 6, id::FELL_BRICK);
                post(put, s * 11, z, 0, 2, id::MOSSY_BRICK);
                for (x, y) in [(9, 10), (10, 7), (11, 3)] {
                    put(s * x, y, z, id::COPPER_PATINA);
                }
                if mix(s, 1, z, h) & 1 == 0 {
                    post(put, s * 11, z, 3, 5, leaves);
                }
            } else {
                let ivy = mix(s, 9, z, h);
                if ivy & 3 == 0 {
                    put(s * 9, 9, z, leaves);
                    post(
                        put,
                        s * 9,
                        z,
                        7 - (ivy >> 2 & 3) as i32,
                        8,
                        id::HANGING_VINE,
                    );
                }
            }
        }
    }

    // Bring the doorway forward one course, leaving the rose window recessed.
    for x in -3i32..=3 {
        let y = 5 - x.abs();
        put(x, y, -7, id::FELL_CARVED);
        if x.abs() == 3 {
            post(put, x, -7, 0, y, id::BASALT_PILLAR);
            put(x, y + 1, -7, id::WICKLIGHT);
        }
    }
    for z in [-2, 6] {
        let chain = reg().fence_of(id::DUSK_PLANK).unwrap();
        post(put, 0, z, 10, vault(1) - 2, chain);
        for k in -2i32..=2 {
            put(k, 9, z, id::COPPER_PLATE);
            put(0, 9, z + k, id::COPPER_PLATE);
            if k.abs() == 2 {
                put(k, 10, z, id::LANTERN_WARM);
                put(0, 10, z + k, id::LANTERN_WARM);
            }
        }
        put(0, 8, z, id::WICKLIGHT);
    }
}

fn gable(x: i32, y: i32, glass: u16) -> u16 {
    let a = x.abs();
    let b = (y - 11).abs();
    let d = a * a + b * b;
    match d {
        0 => id::SUNBELL_MOSAIC,
        21..=26 => id::COPPER_PLATE,
        1..=20 if a == b || a == 0 || b == 0 => id::BOUND_BEAM,
        1..=10 => id::GLASS_AMBER,
        11..=20 => glass,
        _ if a == 6 || a == 8 || y == 5 => id::TIMBER_FRAME,
        _ if a == 3 && y <= 4 => id::BASALT_PILLAR,
        _ if (4..=5).contains(&a) && (1..=3).contains(&y) => id::LATTICE_GLASS,
        _ if y == 0 => id::FELL_BRICK,
        _ => id::TRAVERTINE,
    }
}

fn galleries(put: &mut Place<'_>, h: u32, seat: u16) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    for s in [-1, 1] {
        for z in -5..=9 {
            for i in 4..=7 {
                let x = s * i;
                if x == -6 && (0..=6).contains(&z) {
                    continue;
                }
                put(x, 5, z, id::PARQUET);
                if i == 4 && z < 8 {
                    put(x, 6, z, rail);
                }
            }
            if (z - 2) % 4 == 0 {
                post(put, s * 5, z, 0, 12, id::BOUND_BEAM);
                put(s * 5, 4, z, id::FELL_CARVED);
                put(s * 5, 11, z, id::WICKLIGHT);
                put(s * 4, 12, z, id::DUSK_PLANK);
                put(s * 6, 11, z, id::DUSK_PLANK);
            }
        }

        // Stacks run across each wing so their spines face into the next bay.
        for z in [-4, 0, 4] {
            for i in 6..=7 {
                if s == 1 || z < 0 {
                    post(put, s * i, z, 6, 9, id::BOOKSHELF);
                    put(s * i, 10, z, id::DUSK_PLANK);
                }
                if s == 1 {
                    post(put, s * i, z, 0, 3, id::BOOKSHELF);
                    put(s * i, 4, z, id::DUSK_PLANK);
                }
            }
        }
        // The last two stacks tuck under the landing, clear of the stair.
        for i in 5..=7 {
            post(put, s * i, 7, 0, 3, id::BOOKSHELF);
            put(s * i, 4, 7, id::DUSK_PLANK);
        }
        // Paired writing desks or a single long communal table on either side.
        for z in -4i32..=5 {
            if h & 16 == 0 && (0..=1).contains(&z) {
                continue;
            }
            put(s * 3, 0, z, id::WORKBENCH);
            if z == -3 || z == 4 || (h & 16 != 0 && z == 0) {
                put(s * 3, 1, z, id::LANTERN_WARM);
            } else if z % 2 == 0 {
                put(s * 2, 0, z, seat);
            }
        }
        for i in 1..=3 {
            put(s * i, 0, 8, id::DUSK_PLANK);
            put(
                s * i,
                1,
                8,
                if i == 2 {
                    id::LANTERN_GREEN
                } else {
                    id::BOOKSHELF
                },
            );
        }
    }

    // Half-block treads climb six blocks to a continuous U-shaped gallery.
    for step in 0..12 {
        let z = step - 5;
        let y = step / 2;
        post(put, -6, z, 0, y - 1, id::DUSK_PLANK);
        put(
            -6,
            y,
            z,
            if step % 2 == 0 {
                seat
            } else {
                id::LANTERN_PLANK
            },
        );
    }
    for x in -3..=3 {
        put(x, 5, 8, id::PARQUET);
        put(x, 5, 9, id::PARQUET);
        put(x, 6, 8, rail);
        if x == -3 || x == 3 {
            put(x, 6, 8, id::BOUND_BEAM);
            put(x, 7, 8, id::LANTERN_WARM);
        }
    }
}

fn clock_tower(put: &mut Place<'_>, z: i32, eave: i32, glass: u16) {
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            let (x, p) = (10 + dx, z + dz);
            let r = dx.abs().max(dz.abs());
            let corner = dx.abs() == 2 && dz.abs() == 2;
            put(x, -1, p, id::PARQUET);
            if r == 2 {
                for y in 0..eave {
                    if dx == -2 && !corner && y < 4 {
                        put(x, y, p, id::AIR);
                        continue;
                    }
                    let b = if corner {
                        id::BOUND_BEAM
                    } else if y == 5 || y == eave - 6 {
                        id::COPPER_PATINA
                    } else if (1..=3).contains(&y) || (7..=10).contains(&y) {
                        glass
                    } else if y > eave - 6 {
                        let u = if dz.abs() == 2 { dx } else { dz };
                        let v = y - eave + 3;
                        if u * u + v * v > 4 {
                            id::DUSK_PLANK
                        } else if (u == 0 && v >= 0) || (u == 1 && v == 0) {
                            id::BASALT
                        } else {
                            id::WICKLIGHT
                        }
                    } else {
                        id::ROSE_BRICK
                    };
                    put(x, y, p, b);
                }
            } else {
                put(x, 5, p, id::DUSK_PLANK);
            }
            let roof = eave + 2 * (2 - r);
            post(
                put,
                x,
                p,
                if r == 2 { roof } else { roof - 2 },
                roof,
                id::COPPER_PATINA,
            );
        }
    }
    post(put, 10, z, eave + 5, eave + 6, id::COPPER_PLATE);
    put(10, eave + 7, z, id::LANTERN_WARM);
    put(11, 0, z, id::WORKBENCH);
    put(11, 1, z, id::LANTERN_GREEN);
}
