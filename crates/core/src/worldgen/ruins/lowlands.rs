//! Lowland trades. The paved approach starts at (0, -12) in every plan.

use super::Ruin;
use crate::block::{id, reg};
use crate::noise::mix;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::Windmill => (0, 0, 5),
        Ruin::OrchardInn => (0, 0, 7),
        Ruin::Glasshouse => (0, 0, 8),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    // Separate architectural choices from the bits used for site placement.
    let hash = mix(36, 91, 28, hash);
    // All three coffers sit on the spine, so the annex can trade sides.
    let side = if hash & 0x4000 != 0 { -1 } else { 1 };
    let mut draw = |x, y, z, b| put(side * x, y, z, b);
    match kind {
        Ruin::Windmill => mill(hash, &mut draw),
        Ruin::OrchardInn => inn(hash, &mut draw),
        Ruin::Glasshouse => glasshouse(hash, &mut draw),
        _ => unreachable!(),
    }
}

fn stairs(put: &mut Put<'_>, x: i32, start: i32) {
    for step in 0..=5 {
        for y in 0..step {
            put(x, y, start + step, id::DUSK_PLANK);
        }
        put(x, step, start + step, id::LANTERN_PLANK);
    }
}

fn mill(h: u32, put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let hub = 13 + (h >> 5 & 3) as i32;
    let trim =
        [id::FELT_RED, id::FELT_TEAL, id::FELT_OCHRE, id::FELT_INDIGO][(h >> 12 & 3) as usize];
    let roof = if h & 0x100 != 0 {
        id::SLATE_SHINGLE
    } else {
        id::CLAY_ROOF
    };

    // The cart track forks at the loading apron. A sunken irrigation ditch
    // waters both halves of the fenced barley strip.
    for z in -12..=-2 {
        for x in -2i32..=2 {
            put(
                x,
                -1,
                z,
                if x.abs() == 1 {
                    id::RIVER_PAVING
                } else {
                    id::SCREE
                },
            );
        }
    }
    for z in -6..=-4 {
        for x in -6..=10 {
            put(x, -1, z, id::RIVER_PAVING);
        }
    }
    for x in -12..=-6 {
        for z in -9..=6 {
            if x == -12 || x == -6 || z == -9 || z == 6 {
                if x != -6 || !(-6..=-4).contains(&z) {
                    put(x, 0, z, rail);
                }
            } else if x == -9 {
                put(x, -1, z, id::WATER);
            } else {
                put(x, -1, z, id::TILLED_WET);
                put(x, 0, z, id::BARLEY);
            }
        }
    }
    for z in [-9, 6] {
        put(-6, 0, z, id::DUSK_LOG);
        put(-6, 1, z, id::LANTERN_WARM);
    }
    granary(h, put);

    // High-sided harvest cart parked across the track, shafts facing out.
    let board = reg().slab_of(id::LANTERN_PLANK).unwrap();
    let load = 6 + (h >> 16 & 3) as i32;
    for x in load - 2..=load + 2 {
        for z in -10..=-8 {
            let wheel = z != -9 && (x - load).abs() == 1;
            if wheel {
                put(x, 0, z, id::FELL_CARVED);
            }
            if z == -9 {
                put(x, 0, z, id::DUSK_PLANK);
                put(
                    x,
                    1,
                    z,
                    if x == load {
                        id::WOVEN_RUSHES
                    } else {
                        id::THATCH
                    },
                );
            } else {
                put(x, 1, z, board);
            }
        }
    }
    for z in [-10, -8] {
        put(load - 3, 0, z, rail);
        put(load - 2, 0, z, rail);
    }
    put(load, 2, -9, id::THATCH);
    put(load + 1, 2, -9, id::THATCH);
    put(load + 2, 2, -9, id::LANTERN_WARM);

    // Eight-sided stone footing, corbelled walk, then a whitewashed drum.
    // The stair rises along the inside of the east wall to the rear gallery.
    for y in -1..=hub + 1 {
        let r = match y {
            5 => 5,
            6.. => 3,
            _ => 4,
        };
        let bevel = if r == 3 { 1 } else { 2 };
        for x in -r..=r {
            for dz in -r..=r {
                let (a, b) = (i32::abs(x), i32::abs(dz));
                let z = 2 + dz;
                if a + b > 2 * r - bevel {
                    continue;
                }
                let edge = a.max(b) == r || a + b == 2 * r - bevel;
                let material = if y == -1 {
                    id::FELL_TILE
                } else if y == 5 {
                    if x == 2 && (1..=4).contains(&z) {
                        continue;
                    }
                    if edge {
                        put(x, 6, z, rail);
                        id::DUSK_PLANK
                    } else {
                        id::LANTERN_PLANK
                    }
                } else if !edge
                    || (a <= 1 && ((dz == -4 && y < 3) || (dz == 3 && (6..9).contains(&y))))
                {
                    continue;
                } else if y == 4 || y == 10 || y == hub + 1 {
                    id::DUSK_PLANK
                } else if a + b == 2 * r - bevel && a.max(b) == r {
                    id::BOUND_BEAM
                } else if a.min(b) == 0 && matches!(y, 1 | 2 | 7 | 8 | 12 | 13) {
                    if y == 8 || y == 13 {
                        id::WICKLIGHT
                    } else {
                        id::LATTICE_GLASS
                    }
                } else if y < 4 {
                    if y == 0 {
                        id::FELL_BRICK
                    } else {
                        id::TRAVERTINE
                    }
                } else {
                    id::LIME_PLASTER
                };
                put(x, y, z, material);
            }
        }
    }
    stairs(put, 2, -1);
    // A drive shaft ends in paired millstones beside the clear loading aisle.
    for y in 0..=hub {
        put(
            -2,
            y,
            2,
            match y {
                0 => id::BASALT_PILLAR,
                1 => id::FELL_CARVED,
                4 | 9 | 10 => id::COPPER_PLATE,
                _ => id::BOUND_BEAM,
            },
        );
    }
    put(-1, hub, 2, id::BOUND_BEAM);
    for side in [-1, 1] {
        put(2 * side, 3, -3, id::WICKLIGHT);
        put(2 * side, 4, -3, id::DUSK_PLANK);
    }
    for z in -5..=2 {
        put(0, hub, z, id::DUSK_LOG);
    }
    put(-2, 0, 0, id::WORKBENCH);
    put(-2, 0, 1, id::ANVIL);
    put(-2, 0, 3, id::KILN);
    put(-2, 0, 4, id::LOOM);
    put(-1, 0, 5, id::LANTERN_WARM);
    put(-1, 6, 1, id::THATCH);
    put(-1, 6, 2, id::WOVEN_RUSHES);
    put(-1, 7, 2, id::LANTERN_WARM);

    // Bell cap or low cap with a broad brim. The pennant matches the reef bands.
    let radii = if h & 0x200 != 0 {
        [4, 3, 2, 2, 1]
    } else {
        [4, 4, 3, 2, 0]
    };
    for (i, r) in radii.into_iter().enumerate() {
        for x in -r..=r {
            for dz in -r..=r {
                if i32::abs(x) + i32::abs(dz) <= (3 * r + 1) / 2 {
                    put(
                        x,
                        hub + 2 + i as i32,
                        2 + dz,
                        if i == 0 { id::DUSK_PLANK } else { roof },
                    );
                }
            }
        }
    }
    for i in 7..=9 {
        put(0, hub + i, 2, rail);
    }
    put(1, hub + 9, 2, trim);
    put(2, hub + 9, 2, trim);
    put(1, hub + 8, 2, trim);

    sails(h, hub, trim, put);
}

fn sails(h: u32, hub: i32, trim: u16, put: &mut Put<'_>) {
    // Rotate one swept, tapering cloth around the axle. Bridge each change
    // of slope with timber so even the bare ends of the spars stay joined.
    let steep = h & 0x800 != 0;
    let span = if steep { 8 } else { 10 };
    for (dx, dy) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
        let mut last = 0;
        for t in 1..=span {
            let lean = if steep { t } else { (t + 1) / 3 };
            let width = match t {
                1 | 2 => 0,
                3 => 1,
                _ if t == span => 2,
                _ => 3,
            };
            for u in (lean - width).min(last)..=lean {
                let block = if u == lean || (u == last && width == 0) {
                    id::DUSK_LOG
                } else if t == span - 1 || (t == 4 && h & 0x400 != 0) {
                    trim
                } else {
                    id::FELT_WHITE
                };
                put(dx * t + dy * u, hub + dy * t - dx * u, -5, block);
            }
            last = lean;
        }
    }
    for x in -1..=1 {
        for y in -1..=1 {
            put(x, hub + y, -5, id::COPPER_PLATE);
        }
    }
    put(0, hub, -6, id::SUNBELL_MOSAIC);
}

fn granary(h: u32, put: &mut Put<'_>) {
    let front = if h & 0x10 != 0 { -2 } else { 1 };
    let back = 7 + (h >> 18 & 3) as i32;
    for z in -3..front {
        for x in 8..=10 {
            put(x, -1, z, id::RIVER_PAVING);
        }
    }
    for z in front - 1..=back + 1 {
        for dx in -3i32..=3 {
            let x = 9 + dx;
            let peak = 7 - dx.abs();
            put(
                x,
                peak,
                z,
                if dx == 0 {
                    id::CINDER_PLANK
                } else {
                    id::THATCH
                },
            );
            if !(front..=back).contains(&z) || dx.abs() == 3 {
                continue;
            }
            put(x, -1, z, id::WOVEN_RUSHES);
            if dx.abs() == 2 || z == front || z == back {
                for y in 0..peak {
                    if z == front && dx.abs() <= 1 && y < 3 {
                        continue;
                    }
                    let b = if y == 3 || (dx.abs() == 2 && (z == back || (z - front) % 4 == 0)) {
                        id::BOUND_BEAM
                    } else if y == 4 && dx == 0 {
                        id::WICKLIGHT
                    } else if y == 2 {
                        id::LATTICE_GLASS
                    } else {
                        id::LANTERN_PLANK
                    };
                    put(x, y, z, b);
                }
            } else if dx != 0 && z > front + 1 && (dx < 0 || z > back - 4) {
                for y in 0..=1 + (z + dx).rem_euclid(3) {
                    put(x, y, z, if y == 1 { id::WOVEN_RUSHES } else { id::THATCH });
                }
            }
        }
    }
    put(10, 0, front + 1, id::WORKBENCH);
    put(8, 0, front + 1, id::LANTERN_WARM);
}

fn inn(h: u32, put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let seat = reg().slab_of(id::CINDER_PLANK).unwrap();
    let roof = if h & 0x40 != 0 {
        id::CLAY_ROOF
    } else {
        id::SLATE_SHINGLE
    };
    let silk = if h & 0x80 != 0 {
        id::FELT_RED
    } else {
        id::FELT_INDIGO
    };
    let front = if h & 0x100 != 0 { -5 } else { -1 };
    let pitch = if h & 0x200 != 0 {
        [16, 15, 13, 11, 10, 9, 9]
    } else {
        [14, 13, 12, 11, 10, 9, 8]
    };
    gable(put, 0, -3, 8, &pitch, roof);
    gable(put, 8, front, 7, &[9, 8, 7, 6, 5], roof);

    // From the orchard gate the runner continues through the taproom to
    // the luggage alcove. Leave a generous aisle beside the supper table.
    for z in -12..=7 {
        for x in -1i32..=1 {
            let b = if z <= -3 {
                if x == 0 && z % 3 == 0 {
                    id::SUNBELL_MOSAIC
                } else {
                    id::RIVER_PAVING
                }
            } else if x == 0 && z % 4 == 0 {
                id::FELT_OCHRE
            } else if x == 0 {
                silk
            } else {
                id::WOVEN_RUSHES
            };
            put(x, -1, z, b);
        }
    }
    for z in -1..=1 {
        put(-3, 0, z, if z == 0 { silk } else { id::WORKBENCH });
        put(-2, 0, z, seat);
        if z < 1 {
            put(-4, 0, z, seat);
        }
    }
    put(-3, 1, 0, id::LANTERN_WARM);
    for x in 2..=4 {
        put(x, 0, 0, if x == 3 { id::LOOM } else { id::PARQUET });
        put(x, 0, -2, if x == 3 { id::KILN } else { id::BOOKSHELF });
    }
    put(4, 1, 0, id::LANTERN_ROSE);
    put(-1, 0, 7, id::BOOKSHELF);
    put(1, 0, 7, id::BOOKSHELF);
    put(1, 1, 7, id::LANTERN_WARM);
    put(0, 3, 8, id::SUNBELL_MOSAIC);

    // Open sleeping loft over the back half, with a stair cut into one end.
    for x in -3..=4 {
        for z in 3..=7 {
            if z == 3 {
                put(x, 6, z, rail);
                put(
                    x,
                    4,
                    z,
                    if x == 0 {
                        id::WICKLIGHT
                    } else {
                        id::DUSK_PLANK
                    },
                );
            }
            put(x, 5, z, id::PARQUET);
        }
    }
    stairs(put, -4, 2);
    for x in [-2, 1, 3] {
        put(x, 6, 6, id::BEDROLL);
        put(x, 6, 7, id::CINDER_PLANK);
    }
    put(2, 6, 7, id::BOOKSHELF);
    put(2, 7, 7, id::LANTERN_WARM);

    // The snug has its own hearth and reading seats. Its front projects
    // into the courtyard in the long plan and holds a second guest bay.
    for z in 2..=4 {
        for y in 0..=3 {
            let b = match (z, y) {
                (3, 0) => id::CINDERROCK,
                (3, 1) => id::WICK,
                (3, 2) => id::DARK_BRICK,
                (_, 3) => id::DUSK_PLANK,
                _ => id::ROSE_BRICK,
            };
            put(10, y, z, b);
        }
        put(8, 0, z, seat);
    }
    for y in 0..=12 {
        put(
            11,
            y,
            3,
            if y == 10 || y == 12 {
                id::DARK_BRICK
            } else {
                id::ROSE_BRICK
            },
        );
    }
    for x in 6..=9 {
        put(x, 0, 6, id::BOOKSHELF);
        put(x, 1, 6, id::BOOKSHELF);
    }
    put(7, 2, 6, id::LANTERN_WARM);
    if front < -1 {
        for x in [7, 9] {
            put(x, 0, -3, id::BEDROLL);
            put(x, 0, -1, seat);
        }
        put(8, 0, -4, id::LANTERN_WARM);
    }

    inn_garden(h, silk, put);
}

fn inn_garden(h: u32, silk: u16, put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let seat = reg().slab_of(id::CINDER_PLANK).unwrap();
    // Striped porch and a sunbell sign.
    for z in -6..=-4 {
        for x in -3i32..=3 {
            if z == -4 && x.abs() == 3 {
                continue;
            }
            put(
                x,
                4 + (z + 6) / 2,
                z,
                if x % 2 == 0 { silk } else { id::FELT_WHITE },
            );
            if x.abs() >= 2 {
                put(x, -1, z, id::RIVER_PAVING);
            }
        }
    }
    for side in [-1, 1] {
        for y in 0..4 {
            put(3 * side, y, -6, if y == 0 { id::ROSE_BRICK } else { rail });
        }
        put(2 * side, 3, -6, id::WICKLIGHT);
        put(2 * side, 0, -11, id::ROSE_BRICK);
        put(2 * side, 1, -11, id::LANTERN_ROSE);
        for x in 3..=4 {
            put(x * side, 4, -4, id::DUSK_PLANK);
            put(x * side, 5, -4, id::LOAM);
            put(x * side, 6, -4, id::FIREWEED);
        }
    }
    put(-4, 4, -6, id::BOUND_BEAM);
    put(-4, 3, -6, id::SUNBELL_MOSAIC);

    for (x, z, leaf, shift) in [
        (-9, -7, id::BLOSSOM_LEAF, 18),
        (8, -9, id::BLOSSOM_LEAF, 21),
        (-9, 3, id::PLUM_LEAF, 24),
        (-8, 10, id::BLOSSOM_LEAF, 27),
    ] {
        orchard_tree(put, x, z, leaf, h >> shift);
    }
    for x in -10..=-5 {
        put(
            x,
            0,
            -11,
            if x == -10 || x == -5 {
                id::ROSE_BRICK
            } else {
                rail
            },
        );
        put(
            x,
            0,
            -10,
            if x % 2 == 0 {
                id::HEATHER
            } else {
                id::COTTON_GRASS
            },
        );
    }
    // A stepping-stone path leads off the porch to the orchard bench.
    for z in -8..=0 {
        let x = if z < -4 { -3 - (z + 8) } else { -7 };
        put(x, -1, z, id::RIVER_PAVING);
        if z < -4 {
            put(x - 1, -1, z, id::RIVER_PAVING);
        }
        if z > -4 {
            put(
                -6,
                0,
                z,
                if z % 2 == 0 {
                    id::BRAMBLEBERRY
                } else {
                    id::HEATHER
                },
            );
        }
    }
    put(-2, -1, -8, id::RIVER_PAVING);
    for z in -2..=0 {
        put(-8, 0, z, seat);
        put(-9, 0, z, id::DUSK_PLANK);
    }
}

// One profile per half roof, including the overhang. Drop the deeper courses
// down to the next one so stepped pitches meet without slits in the gables.
fn gable(put: &mut Put<'_>, cx: i32, front: i32, back: i32, profile: &[i32], roof: u16) {
    let eave = profile.len() as i32 - 1;
    for dx in -eave..=eave {
        let x = cx + dx;
        let a = dx.unsigned_abs() as usize;
        let peak = profile[a];
        let under = profile.get(a + 1).copied().unwrap_or(peak);
        for z in front - 1..=back + 1 {
            // The annex roof dies into the main wall along the shared side.
            if cx != 0 && dx == -eave && z >= -4 {
                continue;
            }
            let verge = z == front - 1 || z == back + 1;
            for y in under..=peak {
                put(
                    x,
                    y,
                    z,
                    if dx == 0 || verge {
                        id::DUSK_PLANK
                    } else {
                        roof
                    },
                );
            }
            if verge || dx.abs() == eave {
                continue;
            }
            put(x, -1, z, id::PARQUET);
            let end = z == front || z == back;
            let side = dx.abs() == eave - 1;
            if !end && !side {
                continue;
            }
            let opening = (cx == 0 && z == front && a <= 1) || (x == 5 && (1..=3).contains(&z));
            let post = (side && (end || z == 0 || z == 4)) || (end && a == 2);
            for y in 0..under {
                if opening && y < 3 {
                    continue;
                }
                let block = if post || y == 4 || y == 8 || (opening && y == 3) {
                    id::BOUND_BEAM
                } else if y == 0 {
                    id::ROSE_BRICK
                } else if (matches!(y, 1 | 2 | 6 | 7) && (end || z % 4 != 0))
                    || (end && a == 0 && y == 10)
                {
                    if (x + z + y).rem_euclid(5) == 0 || y == 10 {
                        id::WICKLIGHT
                    } else {
                        id::LATTICE_GLASS
                    }
                } else if end && y > 4 && (a == 0 || y == 9) {
                    id::TIMBER_FRAME
                } else {
                    id::LIME_PLASTER
                };
                put(x, y, z, block);
            }
        }
    }
}

fn orchard_tree(put: &mut Put<'_>, x: i32, z: i32, leaf: u16, h: u32) {
    let crown = 4 + (h & 1) as i32;
    let lean = if h & 2 != 0 { 1 } else { -1 };
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            let d = dx * dx + dz * dz;
            if d > 5 {
                continue;
            }
            put(x + dx, -1, z + dz, id::ROSE_SWARD);
            if d >= 4 {
                put(
                    x + dx,
                    0,
                    z + dz,
                    if dx * dz > 0 {
                        id::HEATHER
                    } else {
                        id::STARFLOWER
                    },
                );
            }
            for y in -1i32..=2 {
                if d + 2 * y.abs() <= 5 || (y == 1 && (dx - lean).pow(2) + dz * dz <= 2) {
                    put(x + dx, crown + y, z + dz, leaf);
                }
            }
        }
    }
    for y in 0..crown {
        put(x, y, z, id::CINDER_LOG);
    }
    put(x + lean, crown - 2, z, id::CINDER_LOG);
    put(x + lean, crown - 1, z, id::CINDER_LOG);
    put(x - lean, crown - 1, z, id::CINDER_LOG);
}

fn glasshouse(h: u32, put: &mut Put<'_>) {
    let high = h & 0x80 != 0;
    let arch = if high {
        [14, 14, 13, 11, 9, 6]
    } else {
        [11, 11, 11, 10, 9, 6]
    };
    let tint = if h & 0x100 != 0 {
        id::GLASS_TEAL
    } else {
        id::GLASS_ROSE
    };
    let coping = reg().slab_of(id::MARBLE_TILE).unwrap();
    vault(put, 0, -7, 9, &arch, tint);

    // Cross the lily pools on a blue and white causeway. The same inlay
    // leads through the full length of the nave to the collector's coffer.
    for z in -12..=8 {
        for x in -2i32..=2 {
            let b = if (x == 0 && z % 4 == 0) || x.abs() == 2 {
                id::AZURE_TILE
            } else if (x.abs() + z).rem_euclid(4) == 2 {
                id::TRAVERTINE
            } else {
                id::MARBLE_TILE
            };
            put(x, -1, z, b);
        }
    }
    for side in [-1, 1] {
        for x in 3..=9 {
            for z in -12..=-8 {
                let edge = z == -12 || z == -8 || x == 3 || x == 9;
                put(
                    side * x,
                    -1,
                    z,
                    if edge { id::TRAVERTINE } else { id::WATER },
                );
                if edge {
                    put(side * x, 0, z, coping);
                } else {
                    let tile = if x == 6 && z == -10 {
                        id::CRYSTAL_CYAN
                    } else {
                        id::AZURE_TILE
                    };
                    put(side * x, -2, z, tile);
                    if mix(side * x, 0, z, h).is_multiple_of(5) {
                        put(side * x, 0, z, id::MIREPAD);
                    }
                }
            }
        }
        for z in [-12, -8] {
            put(side * 3, 0, z, id::VERDIGRIS);
            put(side * 3, 1, z, id::LANTERN_CYAN);
        }
        specimen_wing(h, side, put);
        for z in [-4, 4] {
            for x in 2..=4 {
                for dz in -1..=1 {
                    let tree = x == 3 && dz == 0;
                    let b = if tree {
                        id::LOAM
                    } else if x == 2 {
                        id::VERDIGRIS
                    } else {
                        id::MOSS_SWARD
                    };
                    put(side * x, 0, z + dz, b);
                    if !tree {
                        put(
                            side * x,
                            1,
                            z + dz,
                            if x == 2 {
                                id::STARFLOWER
                            } else {
                                id::CAVE_FERN
                            },
                        );
                    }
                }
            }
            // Stagger the two rows of specimens under the barrel.
            let tall = (z > 0) == (h & 0x800 != 0);
            let top = if tall { 7 } else { 4 };
            let leaf = if side < 0 {
                id::SILVER_LEAF
            } else {
                id::WILLOW_LEAF
            };
            for y in 1..top {
                put(side * 3, y, z, id::FEN_LOG);
            }
            // The outer pane descends to six blocks. Tall specimens bend
            // inwards under the higher part of the arch.
            let crown = if tall { 2 } else { 3 };
            if tall {
                put(side * crown, top - 1, z, id::FEN_LOG);
            }
            for dx in -1i32..=1 {
                for dz in -2i32..=2 {
                    let d = dx.abs() + dz.abs();
                    if d <= 2 {
                        put(side * (crown + dx), top, z + dz, leaf);
                        if d == 2 {
                            put(side * (crown + dx), top - 1, z + dz, id::HANGING_VINE);
                        }
                    }
                }
            }
            put(side * crown, top + 1, z, leaf);
        }
        put(side, 0, 8, id::VERDIGRIS);
        put(side, 1, 8, id::LANTERN_GREEN);
    }
    // A pendant at each transverse rib; a line of finials above the ridge.
    let chain = reg().fence_of(id::DARK_BRICK).unwrap();
    for z in [-3, 1, 5] {
        for y in arch[0] - 3..arch[0] {
            put(0, y, z, chain);
        }
        put(0, arch[0] - 4, z, id::WICKLIGHT);
        if z == 1 && h & 0x1000 != 0 {
            roof_lantern(put, arch[0], tint);
        } else {
            put(0, arch[0] + 1, z, id::COPPER_PATINA);
            put(0, arch[0] + 2, z, id::LANTERN_CYAN);
        }
    }
}

fn roof_lantern(put: &mut Put<'_>, ridge: i32, tint: u16) {
    // Glazed octagonal vent, straddling the central transverse rib.
    for x in -2i32..=2 {
        for dz in -2i32..=2 {
            let d = x.abs() + dz.abs();
            if d > 3 {
                continue;
            }
            let z = 1 + dz;
            if x.abs().max(dz.abs()) == 2 {
                put(x, ridge, z, id::VERDIGRIS);
                for y in 1..=2 {
                    put(
                        x,
                        ridge + y,
                        z,
                        if d == 3 { id::COPPER_PATINA } else { tint },
                    );
                }
            } else {
                put(x, ridge + 1, z, id::WICKLIGHT);
            }
            put(x, ridge + 3, z, id::VERDIGRIS);
            if d < 2 {
                put(x, ridge + 4, z, id::COPPER_PATINA);
            }
        }
    }
    put(0, ridge + 5, 1, id::LANTERN_CYAN);
}

// Desert and shade collections trade places independently of the wing lengths.
fn specimen_wing(h: u32, side: i32, put: &mut Put<'_>) {
    let coping = reg().slab_of(id::MARBLE_TILE).unwrap();
    let long = (side < 0) == (h & 0x200 != 0);
    let front = if long { -5 } else { -2 };
    let wing = if long { [8, 8, 7, 4] } else { [7, 7, 6, 4] };
    let dry = (side < 0) == (h & 0x400 != 0);
    vault(
        put,
        8 * side,
        front,
        if h & 0x2000 != 0 { 9 } else { 7 },
        &wing,
        if dry { id::GLASS_AMBER } else { id::GLASS_TEAL },
    );
    for x in 7..=9 {
        for z in 0..=4 {
            let edge = x != 8 || z == 0 || z == 4;
            put(
                side * x,
                0,
                z,
                if edge {
                    coping
                } else if dry {
                    id::OCHRE_SAND
                } else {
                    id::GLOWMOSS
                },
            );
            if !edge {
                let specimen = match (dry, z) {
                    (true, 2) => id::JASPER,
                    (true, _) => id::AGAVE,
                    (false, 2) => id::LUMEN_STEM,
                    (false, _) => id::GLOWCAP,
                };
                put(side * x, 1, z, specimen);
                if z == 2 {
                    put(
                        side * x,
                        2,
                        z,
                        if dry { id::FIREWEED } else { id::LUMEN_CAP },
                    );
                }
            }
        }
    }
    if long {
        for x in 7..=9 {
            put(side * x, 0, -4, id::WORKBENCH);
            put(
                side * x,
                1,
                -4,
                if x == 8 {
                    id::LANTERN_GREEN
                } else {
                    id::CAVE_FERN
                },
            );
        }
    }
}

// Continuous curved panes between transverse ribs. A common opening in
// the two adjoining spring walls keeps both wings connected to the nave.
fn vault(put: &mut Put<'_>, cx: i32, front: i32, back: i32, profile: &[i32], tint: u16) {
    let r = profile.len() as i32 - 1;
    for dx in -r..=r {
        let x = cx + dx;
        let a = dx.unsigned_abs() as usize;
        let top = profile[a];
        let under = profile.get(a + 1).copied().unwrap_or(top);
        for z in front..=back {
            let end = z == front || z == back;
            let rib = end || (z - front) % 4 == 0;
            let wall = dx.abs() == r;
            let door = (cx == 0 && z == front && a <= 1) || (x.abs() == 5 && (-1..=2).contains(&z));
            put(x, -1, z, if wall { id::AZURE_TILE } else { id::TRAVERTINE });
            let low = if end || wall { 0 } else { under };
            for y in low..=top {
                if door && y < 4 {
                    continue;
                }
                let fan = end && cx == 0 && dx.abs() + (y - 7).abs() == 3;
                let b = if y == 0 {
                    id::TRAVERTINE
                } else if (door && y == 4) || (end && cx == 0 && a == 2 && y < 5) || fan {
                    id::VERDIGRIS
                } else if (rib && (wall || y >= under)) || (end && a == 0 && y > 7) {
                    if y == 3 || (a == 0 && y == top) {
                        id::WICKLIGHT
                    } else {
                        id::COPPER_PATINA
                    }
                } else if end && cx == 0 && a == 0 && y == 7 {
                    id::SUNBELL_MOSAIC
                } else if (end && cx == 0 && dx.abs() + (y - 7).abs() < 3) || y == 1 || a == 0 {
                    tint
                } else {
                    id::GLASS
                };
                put(x, y, z, b);
            }
        }
    }
}
