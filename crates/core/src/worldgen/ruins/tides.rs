//! Marine sites. The wreck and temple draw into undisturbed water. The light
//! station uses the waterline as its datum, eight blocks above the bottom.
use super::Ruin;
use crate::block::{id, reg};
use crate::noise::mix;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::Shipwreck => (0, 2, 4),
        Ruin::TideTemple => (0, 3, 6),
        Ruin::Lighthouse => (0, 2, -6),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    let h = mix(39, 72, 17, hash);
    let hand = if h & 1 == 0 { 1 } else { -1 };
    let mut draw = |x, y, z, b| put(hand * x, y, z, b);
    match kind {
        Ruin::Shipwreck => wreck(h, &mut draw),
        Ruin::TideTemple => temple(h, &mut draw),
        Ruin::Lighthouse => {
            // A plain ladder always faces world +Z. Pick the corresponding
            // face of the mooring pile before reflecting and turning the pier.
            let face = [(0, 1), (hand, 0), (0, -1), (-hand, 0)][(hash >> 30) as usize];
            lighthouse(h, face, &mut draw);
        }
        _ => unreachable!(),
    }
}

fn post(put: &mut Put<'_>, x: i32, z: i32, bottom: i32, top: i32, b: u16) {
    for y in bottom..=top {
        put(x, y, z, b);
    }
}

fn wreck(h: u32, put: &mut Put<'_>) {
    let (strake, flag) = if h & 2 == 0 {
        (id::CINDER_PLANK, id::FELT_RED)
    } else {
        (id::FEN_PLANK, id::FELT_TEAL)
    };
    let split = (h >> 3 & 3) as i32;
    let mast = -5 + (h >> 6 & 1) as i32;
    // The keel, flared ribs, and weather deck share a changing beam. The
    // impact opened one side right through to the hold and peeled up the deck.
    for z in -10i32..=9 {
        let w: i32 = match z {
            -10 => 0,
            -9 => 1,
            -8 => 2,
            -7..=-5 | 7..=9 => 3,
            _ => 4,
        };
        let rib = z.rem_euclid(3) == 0;
        put(0, 0, z, id::DUSK_LOG);
        for x in -w..=w {
            let a = x.abs();
            let tear = (z - split).abs();
            if a <= (w - 2).max(0) {
                put(x, 1, z, if rib { id::BOUND_BEAM } else { id::DUSK_PLANK });
            }
            if a == (w - 1).max(0) && !(x > 0 && tear < 2) {
                post(
                    put,
                    x,
                    z,
                    1,
                    2,
                    if rib { id::BOUND_BEAM } else { id::DUSK_LOG },
                );
            }
            if a == w || z == 9 || z <= -9 {
                if x > 0 && tear <= 2 {
                    continue;
                }
                put(x, 2, z, id::DUSK_PLANK);
                put(x, 3, z, if rib { id::BOUND_BEAM } else { strake });
                put(x, 4, z, id::DUSK_LOG);
                if z.abs() > 5 || mix(x, 5, z, h) & 3 != 0 {
                    put(x, 5, z, if rib { id::BOUND_BEAM } else { id::DUSK_PLANK });
                }
            } else if !(x >= -1 && tear <= 1 + (mix(x, 4, z, h) & 1) as i32
                || a <= 1 && (2..=4).contains(&z))
            {
                put(
                    x,
                    4,
                    z,
                    if rib {
                        id::BOUND_BEAM
                    } else {
                        id::LANTERN_PLANK
                    },
                );
            }
        }
        if z <= -8 {
            put(0, 5, z, id::DUSK_LOG);
        }
    }
    for z in -12..=-10 {
        put(0, 6, z, id::BOUND_BEAM);
    }
    put(0, 7, -12, id::LANTERN_CYAN);

    // High transom with a row of amber panes, a chart room open to the
    // foredeck and a ripped-away corner of the poop deck.
    for z in 6..=9 {
        for x in -3i32..=3 {
            let frame = x.abs() == 3 || z == 9;
            if frame {
                put(x, 5, z, id::DUSK_LOG);
                put(
                    x,
                    6,
                    z,
                    if (z == 9 && x.abs() == 1) || (z == 8 && x.abs() == 3) {
                        id::GLASS_AMBER
                    } else {
                        strake
                    },
                );
            }
            if x + z <= 10 || h & 128 == 0 {
                put(
                    x,
                    7,
                    z,
                    if frame {
                        id::BOUND_BEAM
                    } else {
                        id::LANTERN_PLANK
                    },
                );
            }
        }
    }
    put(-2, 5, 8, id::BOOKSHELF);
    put(-2, 6, 8, id::LANTERN_WARM);
    put(-1, 5, 8, id::WORKBENCH);
    put(2, 5, 7, id::BEDROLL);
    post(put, 0, 8, 8, 9, id::DUSK_LOG);
    put(0, 10, 8, id::FAN_CORAL);
    // The aft gaff snapped short. A scrap of the matching sail remains.
    for x in -3..0 {
        put(x, 9, 8, id::BOUND_BEAM);
        if x != -2 || h & 512 != 0 {
            put(x, 8, 8, if x == -3 { flag } else { id::FELT_WHITE });
        }
    }
    for x in [-3, 3] {
        put(x, 8, 6, id::LANTERN_CYAN);
    }

    // Ragged reef bands, each strip still attached to its yard. The lost
    // section of the second mast lies beside the breach with its sail furled.
    post(put, 0, mast, 2, 12, id::DUSK_LOG);
    for x in -5i32..=5 {
        put(x, 11, mast, id::BOUND_BEAM);
        let drop = if x == 0 {
            0
        } else {
            1 + (mix(x, 11, mast, h) % 5) as i32
        };
        for d in 1..=drop {
            put(
                x,
                11 - d,
                mast,
                if d == 2 || x.abs() == 5 {
                    flag
                } else {
                    id::FELT_WHITE
                },
            );
        }
    }
    put(1, 12, mast, flag);
    put(2, 12, mast, flag);
    for x in 5..=11 {
        put(x, 0, split, id::DUSK_LOG);
        if x > 6 {
            put(x, 0, split + 1, if x == 9 { flag } else { id::FELT_GREY });
        }
    }
    for z in split - 2..=split + 2 {
        put(9, 1, z, id::BOUND_BEAM);
    }
    // A consignment of copper or dye has spilled out of the packing.
    let cargo = if h & 256 == 0 {
        id::COPPER_PLATE
    } else {
        id::FELT_INDIGO
    };
    for (x, z) in [(-2, 1), (-2, 2), (-2, 4), (1, 5), (2, 5)] {
        put(x, 2, z, id::WOVEN_RUSHES);
    }
    put(-2, 3, 2, cargo);
    put(-1, 2, 5, id::LANTERN_CYAN);
    for i in 0..15 {
        let r = mix(i, 9, 3, h);
        let x = 5 + (r % 7) as i32;
        let z = split - 3 - (r >> 4 & 3) as i32;
        put(
            x,
            0,
            z,
            match i % 5 {
                0 => cargo,
                1 => id::WOVEN_RUSHES,
                2 => id::DUSK_PLANK,
                3 => id::FAN_CORAL,
                _ => id::SEA_RIBBON,
            },
        );
    }
    // Iron flukes and a length of chain off the intact bow.
    for x in -8..=-5 {
        put(x, 0, -6, id::IRON_PLATE);
    }
    for z in -8..=-4 {
        put(-8, 0, z, id::IRON_PLATE);
    }
    for z in [-8, -4] {
        put(-7, 0, z, id::IRON_PLATE);
        put(-7, 1, z, id::FAN_CORAL);
    }
    for z in -8..=9 {
        let r = mix(-6, 0, z, h);
        if r & 1 == 0 {
            post(
                put,
                -5 - (r >> 4 & 1) as i32,
                z,
                0,
                (r >> 1 & 3) as i32,
                id::SEA_RIBBON,
            );
        }
    }
}

// Antler-like colonies grow up the outer piers and along the fallen cornice.
fn coral(put: &mut Put<'_>, x: i32, y: i32, z: i32, pink: bool, h: u32) {
    let (root, tip) = if pink {
        (id::ROSESTONE, id::CRYSTAL_ROSE)
    } else {
        (id::VERDIGRIS, id::CRYSTAL_CYAN)
    };
    let fork = y + 1 + (h & 1) as i32;
    post(put, x, z, y, fork + 1, root);
    put(x, fork + 2, z, tip);
    for side in [-1, 1] {
        let level = if side < 0 { fork } else { fork - 1 };
        put(x + side, level, z, root);
        put(x + side, level + 1, z, tip);
        put(x + side, level + 2, z, id::FAN_CORAL);
    }
}

fn temple(h: u32, put: &mut Put<'_>) {
    let (tile, trim) = if h & 2 == 0 {
        (id::AZURE_TILE, id::ROSE_BRICK)
    } else {
        (id::ROSE_BRICK, id::AZURE_TILE)
    };
    // A processional causeway meets a transverse aisle and a scalloped apse.
    // Two bands of inlay weave around white lozenges along its full length.
    for x in -10i32..=10 {
        for z in -12i32..=11 {
            let a = x.abs();
            let d = a + (z - 6).abs();
            let r = mix(x, 0, z, h);
            if a <= 3 || z.abs() <= 2 || d <= 8 {
                let wave = (z.rem_euclid(6) - 3).abs();
                let b = if d == 7 || (a == 3 && z < 0) {
                    trim
                } else if a == wave {
                    tile
                } else if a == 0 && z % 3 == 0 {
                    id::SUNBELL_MOSAIC
                } else if r & 15 == 0 {
                    id::MOSSY_BRICK
                } else {
                    id::MARBLE_TILE
                };
                put(x, 0, z, b);
                if d <= 5 {
                    put(
                        x,
                        1,
                        z,
                        if d == 5 {
                            id::COPPER_PATINA
                        } else {
                            id::MARBLE_POLISHED
                        },
                    );
                }
            } else if a >= 7 && (z <= -11 || z >= 9 || (-6..=-5).contains(&z)) && r & 3 == 0 {
                post(put, x, z, 0, (r >> 5 & 3) as i32, id::SEA_RIBBON);
            }
        }
    }
    // Three pointed vaults, with a bright keystone and a reef on each
    // shoulder. Leave their throats open both vertically and across the nave.
    for (i, (z, w, apex)) in [(-9, 4, 7), (-3, 5, 9), (3, 6, 11)].into_iter().enumerate() {
        let band = if i == 1 { trim } else { tile };
        for side in [-1, 1] {
            let x = w * side;
            for dx in -1..=1 {
                for dz in -1..=1 {
                    put(x + dx, 0, z + dz, id::TRAVERTINE);
                    if dx == 0 || dz == 0 {
                        put(x + dx, 1, z + dz, band);
                    }
                }
            }
            for y in 2..=apex - 3 {
                put(
                    x,
                    y,
                    z,
                    if y == 3 {
                        id::FELL_CARVED
                    } else {
                        id::MARBLE_POLISHED
                    },
                );
                put(x, y, z + 1, if y % 3 == 0 { trim } else { id::VERDIGRIS });
            }
            let mut last = apex - 3;
            for a in (0..=w).rev() {
                let top = apex - (3 * a * a) / (w * w);
                post(put, a * side, z, last, top, band);
                put(a * side, top - 1, z + 1, id::MARBLE_TILE);
                put(
                    a * side,
                    top,
                    z + 1,
                    if a == 0 {
                        id::CRYSTAL_CYAN
                    } else {
                        id::ROSE_BRICK
                    },
                );
                last = top;
            }
            coral(put, x + side, 1, z - 1, side < 0, mix(x, 2, z, h));
            put(
                x - side,
                2,
                z,
                if side < 0 {
                    id::CRYSTAL_ROSE
                } else {
                    id::CRYSTAL_CYAN
                },
            );
        }
        put(0, apex, z, id::SUNBELL_MOSAIC);
        put(0, apex + 1, z, id::FAN_CORAL);
    }
    // An intact votive gallery to one side. Opposite it the roof lies on
    // the bottom, or a smaller pair of spires marks a second entrance.
    for side in [-1, 1] {
        let fallen = side == 1 && h & 4 == 0;
        let x = 9 * side;
        for z in [-3, 3] {
            let top = if fallen { 2 } else { 5 + (h >> 4 & 1) as i32 };
            post(put, x, z, 0, top, id::TRAVERTINE);
            put(x, 2, z, trim);
            put(x, top + 1, z, id::CRYSTAL_ROSE);
            put(x, top + 2, z, id::FAN_CORAL);
        }
        for z in -2i32..=2 {
            let y = if fallen { 1 } else { 6 + (h >> 4 & 1) as i32 };
            put(x, y, z, if z == 0 { id::CRYSTAL_CYAN } else { tile });
            if !fallen && z.abs() == 2 {
                put(x, y - 1, z, trim);
            }
        }
        coral(put, 10 * side, 0, 7, side > 0, h >> 5);
        coral(put, 8 * side, 0, -8, side < 0, h >> 7);
    }

    // A fluted shell fans up behind the offering step. A luminous, milky
    // pearl set in pink glass is visible over the coffer from the causeway.
    for x in -4i32..=4 {
        let a = x.abs();
        let z = 10 - a / 2;
        let top = 9 - a + (h >> 8 & 1) as i32;
        post(
            put,
            x,
            z,
            1,
            top,
            if a % 2 == 0 {
                id::ROSE_BRICK
            } else {
                id::ROSESTONE
            },
        );
        put(x, top, z, id::MARBLE_POLISHED);
        put(x, top + 1, z, id::FAN_CORAL);
        if a % 2 == 0 {
            post(put, x, z - 1, 2, top - 1, id::GLASS_ROSE);
        }
    }
    for x in -2i32..=2 {
        for z in 6..=8 {
            put(
                x,
                2,
                z,
                if x.abs() == 2 {
                    tile
                } else {
                    id::MARBLE_POLISHED
                },
            );
        }
    }
    for x in -1i32..=1 {
        post(put, x, 8, 3, 4, trim);
        for y in 4i32..=6 {
            put(
                x,
                y,
                8,
                if x.abs() + (y - 5).abs() <= 1 {
                    id::WICKLIGHT
                } else {
                    id::GLASS_ROSE
                },
            );
        }
    }
    put(0, 5, 7, id::MARBLE_POLISHED);
    put(0, 6, 8, id::CRYSTAL_ROSE);
    for x in [-2, 2] {
        put(x, 3, 6, id::CRYSTAL_CYAN);
        put(x, 4, 6, id::FAN_CORAL);
    }
}

fn pile(put: &mut Put<'_>, x: i32, z: i32) {
    for y in -7..=1 {
        put(
            x,
            y,
            z,
            match y {
                -7 | -6 => id::BASALT_PILLAR,
                -2 => id::COPPER_PATINA,
                0 => id::IRON_PLATE,
                _ => id::DUSK_LOG,
            },
        );
    }
}

fn lighthouse(h: u32, face: (i32, i32), put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    // Crossbeams tie together an open forest of tide-stained piles. The
    // narrower western apron serves either a cargo derrick or a net loft.
    for z in -9..=3 {
        for x in -6..=11 {
            if x > 5 && z < -7 {
                continue;
            }
            if matches!(z, -9 | -7 | -3 | 2) {
                put(x, 0, z, id::BOUND_BEAM);
            }
            let rim = x == -6 || x == 11 || z == 3 || z == -9 || (x >= 6 && z == -7);
            put(
                x,
                1,
                z,
                if rim {
                    id::DUSK_PLANK
                } else {
                    id::LANTERN_PLANK
                },
            );
            if rim && !(z == 3 && (-2..=2).contains(&x)) && !(x == -6 && (-5..=0).contains(&z)) {
                put(x, 2, z, rail);
            }
        }
    }
    for z in [-9, -3, 2] {
        for x in [-6, -3, 0, 3, 5, 8, 11] {
            pile(put, x, if x > 5 && z == -9 { -7 } else { z });
        }
    }
    for z in 4..=11 {
        for x in -2i32..=2 {
            put(
                x,
                1,
                z,
                if x.abs() == 2 {
                    id::DUSK_PLANK
                } else {
                    id::LANTERN_PLANK
                },
            );
            if x.abs() == 2 && z <= 7 {
                put(x, 2, z, rail);
            }
        }
    }
    for x in [-2, 2] {
        for z in [4, 8] {
            pile(put, x, z);
            put(x, 2, z, id::BOUND_BEAM);
            put(x, 3, z, id::LANTERN_WARM);
        }
    }
    // A boarding well in the end of the pier, with open water underneath.
    // The top rung extends past deck height so a swimmer can walk off it.
    pile(put, 0, 10);
    put(0, 2, 10, id::BOUND_BEAM);
    post(put, face.0, 10 + face.1, -2, 2, id::LADDER);
    for x in [-2, 2] {
        pile(put, x, 11);
        put(x, 0, 11, id::BOUND_BEAM);
        put(x, 1, 11, id::AIR);
        put(x, -1, 12, id::DUSK_LOG);
    }

    for z in -5..=0 {
        for x in -11..=-7 {
            put(
                x,
                1,
                z,
                if z == 0 || z == -5 {
                    id::BOUND_BEAM
                } else {
                    id::FEN_PLANK
                },
            );
        }
    }
    for x in [-11, -7] {
        for z in [-5, 0] {
            pile(put, x, z);
        }
    }
    if h & 2 == 0 {
        post(put, -9, -3, 2, 7, id::BOUND_BEAM);
        for x in -12..=-8 {
            put(x, 7, -3, id::DUSK_LOG);
        }
        put(-10, 6, -3, id::BOUND_BEAM);
        post(put, -12, -3, 4, 6, rail);
        put(-12, 3, -3, id::IRON_PLATE);
        put(-9, 8, -3, id::LANTERN_WARM);
        put(-8, 2, -3, id::ANVIL);
        put(-10, 2, -1, id::WOVEN_RUSHES);
    } else {
        for x in [-11, -7] {
            for z in [-5, 0] {
                post(put, x, z, 2, 5, id::BOUND_BEAM);
            }
        }
        for x in -11..=-7 {
            for z in -5..=0 {
                put(
                    x,
                    5,
                    z,
                    if z % 2 == 0 {
                        id::FELT_TEAL
                    } else {
                        id::FELT_WHITE
                    },
                );
            }
        }
        put(-10, 2, -4, id::LOOM);
        put(-10, 2, -3, id::WORKBENCH);
        put(-10, 2, -2, id::LANTERN_CYAN);
        put(-10, 2, -1, id::WOVEN_RUSHES);
    }
    cottage(h, put);
    tower(h, rail, put);
}

fn cottage(h: u32, put: &mut Put<'_>) {
    let roof = if h & 4 == 0 {
        id::CLAY_ROOF
    } else {
        id::SLATE_SHINGLE
    };
    // The gable looks down the jetty. A side door opens to the narrow
    // passage between the kitchen and the light.
    for z in -6..=2 {
        for x in 6i32..=10 {
            let gable = z == -6 || z == 2;
            let a = (x - 8).abs();
            put(x, 1, z, id::PARQUET);
            if !gable && a != 2 {
                continue;
            }
            for y in 2..=if gable { 8 - a } else { 5 } {
                if x == 6 && z == 0 && y <= 4 {
                    continue;
                }
                let b = if gable && a == 2 || y == 5 {
                    id::BOUND_BEAM
                } else if (gable && a == 0 && y == 6)
                    || (y == 3 || y == 4)
                        && ((gable && a <= 1) || (!gable && matches!(z, -4 | -3 | -1)))
                {
                    id::LATTICE_GLASS
                } else if y == 2 {
                    id::CINDER_PLANK
                } else {
                    id::TIMBER_FRAME
                };
                put(x, y, z, b);
            }
        }
    }
    for z in -7..=3 {
        for x in 5i32..=11 {
            let y = 9 - (x - 8).abs();
            put(x, y, z, roof);
            if x != 8 {
                put(x, y - 1, z, roof);
            }
        }
    }
    post(put, 9, -4, 2, 9, id::CINDER_BRICK);
    put(9, 10, -4, id::BASALT_BRICK);
    put(9, 2, -3, id::KILN);
    put(7, 2, -5, id::BEDROLL);
    put(7, 2, -4, id::BOOKSHELF);
    put(7, 3, -4, id::LANTERN_WARM);
    put(9, 2, 0, id::WORKBENCH);
    put(9, 2, 1, id::BOOKSHELF);
    put(9, 3, 1, id::LANTERN_WARM);
    put(8, 1, -1, id::SUNBELL_MOSAIC);
    put(8, 6, 2, id::WICKLIGHT);
}

fn tower(h: u32, rail: u16, put: &mut Put<'_>) {
    let stripe = if h & 8 == 0 {
        id::CINDER_BRICK
    } else {
        id::AZURE_TILE
    };
    let cap = if h & 16 == 0 {
        id::COPPER_PATINA
    } else {
        id::SLATE_SHINGLE
    };
    // Octagonal ashlar base, whitewashed shaft and two wide daymarks.
    // A ring of corbels carries the overhanging keeper's walk.
    for y in 2..=17 {
        let r = if y <= 7 || y == 17 { 4 } else { 3 };
        let cut = if r == 4 { 6 } else { 5 };
        for x in -r..=r {
            for dz in -r..=r {
                let (a, b) = (i32::abs(x), i32::abs(dz));
                if a + b > cut || (a.max(b) < r && a + b < cut) {
                    continue;
                }
                if dz == 4 && a <= 1 && y <= 4 {
                    continue;
                }
                let block = if y == 7 || y == 17 {
                    id::BASALT_BRICK
                } else if a.min(b) == 0 && matches!(y, 4 | 5 | 10 | 11 | 15 | 16) {
                    id::LATTICE_GLASS
                } else if matches!(y, 6 | 8 | 9 | 13 | 14) {
                    stripe
                } else if y < 4 {
                    id::FELL_BRICK
                } else {
                    id::LIME_PLASTER
                };
                put(x, y, dz - 3, block);
            }
        }
    }
    for x in [-2, 2] {
        put(x, 3, 2, id::BOUND_BEAM);
        put(x, 4, 2, id::LANTERN_WARM);
    }
    post(put, 0, -3, 2, 17, id::BOUND_BEAM);
    // One complete turn. Each tread has a stringer pointing in toward the
    // axle. Leave the last three rises open through the lantern-room floor.
    let steps = [
        (0, 2),
        (1, 2),
        (2, 2),
        (2, 1),
        (2, 0),
        (2, -1),
        (2, -2),
        (1, -2),
        (0, -2),
        (-1, -2),
        (-2, -2),
        (-2, -1),
        (-2, 0),
        (-2, 1),
        (-2, 2),
        (-1, 2),
    ];
    for (i, &(x, dz)) in steps.iter().enumerate() {
        let y = 2 + i as i32;
        if i > 0 {
            put(x, y - 1, dz - 3, id::DUSK_PLANK);
        }
        put(x, y, dz - 3, id::LANTERN_PLANK);
        put(
            i32::signum(x),
            y,
            i32::signum(dz) - 3,
            if i % 4 == 0 {
                id::WICKLIGHT
            } else {
                id::DUSK_PLANK
            },
        );
    }
    // Glazed lantern room with an open door to the gallery. The glowing
    // optic has a metal waist and concentric ribs of amber glass.
    for x in -5i32..=5 {
        for dz in -5i32..=5 {
            let (a, b) = (x.abs(), dz.abs());
            let r = a.max(b);
            let z = dz - 3;
            if a + b > 7 {
                continue;
            }
            if r == 5 || a + b == 7 {
                put(x, 18, z, id::DUSK_PLANK);
                put(x, 19, z, rail);
            } else if !steps[13..].contains(&(x, dz)) {
                put(x, 18, z, id::PARQUET);
            }
            if r <= 3 && a + b <= 5 && (r == 3 || a + b == 5) {
                for y in 19..=22 {
                    if dz == 3 && a == 0 && y < 22 {
                        continue;
                    }
                    put(
                        x,
                        y,
                        z,
                        if a + b == 5 {
                            id::BOUND_BEAM
                        } else if y == 19 {
                            stripe
                        } else {
                            id::GLASS
                        },
                    );
                }
            }
            if a + b <= 1 {
                put(x, 19, z, id::COPPER_PLATE);
                for y in 20..=22 {
                    put(
                        x,
                        y,
                        z,
                        if r == 0 || y == 21 {
                            id::WICKLIGHT
                        } else {
                            id::GLASS_AMBER
                        },
                    );
                }
            }
            if r <= 4 && a + b <= 6 {
                put(x, 23, z, cap);
            }
            if r <= 3 && a + b <= 4 {
                put(x, 24, z, cap);
            }
            if a + b <= 2 {
                put(x, 25, z, cap);
            }
        }
    }
    put(0, 26, -3, id::COPPER_PLATE);
    put(0, 27, -3, id::LANTERN_WARM);
}
