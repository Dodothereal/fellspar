//! The high passes. The lodge, bell court and watch all face down the trail
//! (-Z). Reflecting the plan keeps the trail and each coffer on the same axis.

use super::Ruin;
use crate::block::{id, reg};

type Place<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::Lodge => (0, 0, 4),
        Ruin::Abbey => (0, 0, 9),
        Ruin::Beacon => (0, 12, 4),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut Place<'_>) {
    // The district roll already consumed bits 8..10 for the kind. Spread
    // the remaining variation across the plan, roof and colour choices.
    let hash = hash.wrapping_mul(0x9E37_79B1);
    let side = if hash & 0x8000 == 0 { 1 } else { -1 };
    let mut set = |x, y, z, b| put(side * x, y, z, b);
    match kind {
        Ruin::Lodge => lodge(&mut set, hash),
        Ruin::Abbey => abbey(&mut set, hash),
        Ruin::Beacon => beacon(&mut set, hash),
        _ => unreachable!(),
    }
}

fn post(put: &mut Place<'_>, x: i32, z: i32, bottom: i32, top: i32, b: u16) {
    for y in bottom..=top {
        put(x, y, z, b);
    }
}

fn lodge(put: &mut Place<'_>, h: u32) {
    let back = 6 + (h >> 16 & 3) as i32;
    let steep = h & 0x40 != 0;
    let tile = if h & 0x100 == 0 {
        id::SLATE_SHINGLE
    } else {
        id::CLAY_ROOF
    };
    let wool =
        [id::FELT_RED, id::FELT_MOSS, id::FELT_OCHRE, id::FELT_INDIGO][(h >> 20 & 3) as usize];
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let seat = reg().slab_of(id::CINDER_PLANK).unwrap();

    // A cut stone trail forks below the porch.
    for z in -12..=-9 {
        for x in -2i32..=2 {
            put(
                x,
                -1,
                z,
                if x.abs() == 2 {
                    id::SHALE
                } else {
                    id::RIVER_PAVING
                },
            );
        }
    }
    for x in 3..=10 {
        for z in -10..=-9 {
            put(x, -1, z, id::RIVER_PAVING);
        }
    }
    for z in -8..back {
        for x in -5i32..=5 {
            let b = match (x.abs(), z) {
                (0, -7 | -3 | 1 | 4) => id::SUNBELL_MOSAIC,
                (0, ..=4) => wool,
                (1, ..=4) => id::WOVEN_RUSHES,
                (_, ..=-4) => id::RIME_PLANK,
                _ => id::PARQUET,
            };
            put(x, -1, z, b);
        }
    }
    for s in [-1, 1] {
        for x in 2..=5 {
            put(s * x, 0, -8, rail);
        }
        for z in -8..=-5 {
            put(s * 5, 0, z, rail);
        }
        for (x, z) in [(2, -8), (5, -8), (3, -11)] {
            put(s * x, 0, z, id::BOUND_BEAM);
            put(
                s * x,
                1,
                z,
                if x == 5 {
                    id::RIME_LEAF
                } else {
                    id::LANTERN_WARM
                },
            );
        }
        for x in 2..=4 {
            put(s * x, 0, -5, seat);
        }
    }

    // Each run overlaps its neighbour by one course. The gables fit inside
    // this skin, with the front pair of exposed rafters projecting over the deck.
    let rise = |d: i32| 2 * d - if steep { 0 } else { (d - 3).max(0) };
    for x in -7i32..=7 {
        let a = x.abs();
        let base = rise(7 - a);
        let top = if a == 0 { base + 1 } else { rise(8 - a) };
        for z in -6..=back + 1 {
            let skin = if z == -6 || z == back + 1 || a == 0 {
                id::DUSK_LOG
            } else if (z + 4) % 4 == 0 {
                id::BOUND_BEAM
            } else {
                tile
            };
            post(put, x, z, base, top, skin);
            if a == 0 || (h & 0x800 != 0 && a >= 4 && (z + x).rem_euclid(5) != 0) {
                put(x, top + 1, z, id::SNOW_COVER);
            }
        }
        for z in [-4, back] {
            for y in 0..base {
                let b = match (a, y) {
                    (0..=1, 0..=2) if z == -4 => continue,
                    (_, 0) => id::FELL_BRICK,
                    (2, 1..=3) | (_, 3) | (0, 4..) => id::BOUND_BEAM,
                    (3..=4, 1..=2) => id::LATTICE_GLASS,
                    (1..=3, 4..) if y < base - 1 => id::GLASS_AMBER,
                    (_, 4..) => id::TIMBER_FRAME,
                    _ => id::LANTERN_PLANK,
                };
                put(x, y, z, b);
            }
        }
    }
    // Projected truss and a backlit sun at its centre.
    for z in [-5, back + 1] {
        for x in -4i32..=4 {
            put(x, 4, z, id::CINDER_PLANK);
            put(x, 4 + x.abs(), z, id::DUSK_LOG);
        }
        put(0, 5, z, id::SUNBELL_MOSAIC);
        put(0, 6, z, id::WICKLIGHT);
    }
    for x in [-5, 5] {
        post(put, x, -6, 0, 3, id::BOUND_BEAM);
    }
    // A pendant over the table, bunks and a flue through the roof.
    let hearth = back - 2;
    for x in -4..=-2 {
        post(put, x, hearth, 0, 3, id::FELL_BRICK);
        put(x, 2, hearth - 1, id::CINDER_PLANK);
        put(
            x,
            0,
            hearth - 1,
            if x == -3 { id::CINDERROCK } else { id::RUBBLE },
        );
    }
    put(-3, 1, hearth - 1, id::WICK);
    let flue = rise(7) + 2;
    post(put, -3, hearth, 4, flue, id::ROSE_BRICK);
    put(-3, flue + 1, hearth, id::DARK_BRICK);
    for x in -4..=4 {
        put(x, 6, 0, id::RIME_LOG);
    }
    post(put, -3, 0, 4, 5, rail);
    put(-3, 3, 0, id::WICKLIGHT);
    for z in -1..=1 {
        put(-3, 0, z, id::WORKBENCH);
        put(-2, 0, z, seat);
        put(4, 0, z, if z == 0 { id::LOOM } else { id::RIME_PLANK });
    }
    put(4, 1, -1, id::LANTERN_WARM);
    for z in 3..back {
        put(
            3,
            0,
            z,
            if z % 2 == 1 {
                id::BEDROLL
            } else {
                id::WOVEN_RUSHES
            },
        );
        put(4, 0, z, id::LANTERN_PLANK);
    }
    put(4, 1, back - 1, id::LANTERN_WARM);
    put(1, 0, 4, id::BOUND_BEAM);
    put(1, 1, 4, id::LANTERN_WARM);

    // Woodshed. Leave the near bay open for splitting, stack seasoned wood
    // against the back slats and carry the path right up to the chopping block.
    let end = 4 + (h >> 22 & 3) as i32;
    for z in -8..=end {
        for x in 9..=11 {
            put(
                x,
                -1,
                z,
                if z < -2 {
                    id::RIVER_PAVING
                } else {
                    id::DUSK_PLANK
                },
            );
        }
    }
    for x in 8..=12 {
        let y = 3 + if h & 0x1000 == 0 {
            (12 - x) / 2
        } else {
            (2 - (x - 10i32).abs()).max(0)
        };
        for z in -3..=end + 1 {
            put(x, y, z, tile);
            if y > 3 {
                put(x, y - 1, z, id::RIME_PLANK);
            }
            if x == 8 || x == 12 {
                if z == -2 || z == end {
                    post(put, x, z, 0, y - 1, id::BOUND_BEAM);
                }
            } else if z == end {
                post(put, x, z, 0, y - 1, id::TIMBER_FRAME);
            } else if (1..end).contains(&z) {
                let high = (h.rotate_left((x + z) as u32) % 3) as i32;
                post(
                    put,
                    x,
                    z,
                    0,
                    high,
                    if x == 9 {
                        id::RIME_LOG
                    } else {
                        id::LANTERN_LOG
                    },
                );
            }
        }
    }
    put(11, 0, -1, id::WORKBENCH);
    put(11, 1, -1, id::LANTERN_WARM);
    put(9, 0, -4, id::DUSK_LOG);
    for (x, z) in [(-9, -7), (-10, 1), (-9, 6), (8, 9)] {
        for i in -1..=1 {
            put(x + i, 0, z, id::RIME_LEAF);
            put(x + i, 0, z - 1, id::FIREWEED);
        }
        post(put, x, z, 1, 2, id::RIME_LEAF);
        put(x, 3, z, id::SNOW_COVER);
    }
}

fn abbey(put: &mut Place<'_>, h: u32) {
    let (stone, tile, glass, flowers) = if h & 0x40 == 0 {
        (
            id::TRAVERTINE,
            id::CLAY_ROOF,
            id::GLASS_ROSE,
            id::BLOSSOM_LEAF,
        )
    } else {
        (
            id::CHALK_BRICK,
            id::SLATE_SHINGLE,
            id::GLASS_TEAL,
            id::GOLD_LEAF,
        )
    };
    let bench = reg().slab_of(id::FELL_BRICK).unwrap();

    // Two arcades sharing a hipped roof. The piers repeat every four blocks,
    // leaving a wide central arch on all four sides of the garth.
    for z in -12i32..=12 {
        for x in -12i32..=12 {
            let r = x.abs().max(z.abs());
            let u = x.abs().min(z.abs());
            let paving = match (r, u) {
                (6 | 10, _) | (_, 1) => id::AZURE_TILE,
                (_, 0) if r % 4 == 0 => id::SUNBELL_MOSAIC,
                (_, 0) | (7..=9, _) => id::MARBLE_TILE,
                (5 | 11, _) => id::RIVER_PAVING,
                _ => continue,
            };
            put(x, -1, z, paving);
            if !(5..=11).contains(&r) || (x <= -4 && z >= 4) {
                continue;
            }
            if r == 6 || r == 10 {
                match u % 4 {
                    2 => {
                        put(x, 0, z, id::FELL_CARVED);
                        post(put, x, z, 1, 3, stone);
                        put(x, 4, z, id::ROSE_BRICK);
                    }
                    0 => put(x, 5, z, id::SUNBELL_MOSAIC),
                    _ => put(x, 4, z, stone),
                }
                if u % 4 != 0 {
                    put(x, 5, z, stone);
                }
            }
            let y = 9 - (r - 8).abs();
            put(
                x,
                y - 1,
                z,
                if r == 8 {
                    id::BOUND_BEAM
                } else {
                    id::DUSK_PLANK
                },
            );
            put(x, y, z, if r == 8 { id::ROSE_BRICK } else { tile });
        }
    }

    // Sound the procession one step at a time. Each treadle directly feeds
    // the chime below it, so there is no wiring across the walking surface.
    for z in [-8, 0, 7] {
        put(0, -1, z, id::CHIME);
        put(0, 0, z, id::TREADLE);
        for x in [-2, 2] {
            put(x, 0, z, id::FELL_CARVED);
            put(x, 1, z, id::LANTERN_ROSE);
        }
    }
    for s in [-1, 1] {
        for x in 2..=4 {
            put(s * x, 0, 9, bench);
        }
        put(s, 0, 9, id::BOOKSHELF);
        put(s, 1, 9, id::LANTERN_WARM);
        for z in -2..=2 {
            put(s * 9, 0, z, if z == 0 { id::WORKBENCH } else { bench });
        }
        // Each side gallery carries a rack of three graduated wind bells.
        for z in -1i32..=1 {
            post(put, s * 7, z, 4 - z, 6, id::BOUND_BEAM);
            put(s * 7, 3 - z, z, id::CHIME);
        }
    }

    // Alternate small orchards and stone-lined cisterns about the crossing.
    for (x, z) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
        let tree = (h & 0x400 != 0) == (x * z > 0);
        for dx in -1i32..=1 {
            for dz in -1i32..=1 {
                if tree {
                    put(x + dx, -1, z + dz, id::MOSS_SWARD);
                    put(
                        x + dx,
                        0,
                        z + dz,
                        if dx == 0 { id::HEATHER } else { id::STARFLOWER },
                    );
                } else {
                    put(x + dx, -2, z + dz, id::AZURE_TILE);
                    let b = if dx.abs() + dz.abs() < 2 {
                        id::WATER
                    } else {
                        stone
                    };
                    put(x + dx, -1, z + dz, b);
                }
            }
        }
        if tree {
            post(put, x, z, 0, 3, id::FEN_LOG);
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    let d = dx.abs() + dz.abs();
                    if d <= 2 && !(x + dx <= -4 && z + dz >= 4) {
                        post(put, x + dx, z + dz, 3 + i32::from(d == 0), 6 - d, flowers);
                    }
                }
            }
        } else {
            put(x, -1, z, id::ROSESTONE);
            put(x, 0, z, id::FELL_CARVED);
            put(x, 1, z, id::CRYSTAL_ROSE);
        }
    }
    belfry(
        &mut |x, y, z, b| put(x - 7, y, z + 7, b),
        h,
        stone,
        tile,
        glass,
    );
}

fn belfry(put: &mut Place<'_>, h: u32, stone: u16, tile: u16, glass: u16) {
    let copper = if h & 0x2000 == 0 {
        id::COPPER_PLATE
    } else {
        id::COPPER_PATINA
    };
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    let spire = h & 0x80000 != 0;
    for x in -4i32..=4 {
        for z in -4i32..=4 {
            let r = x.abs().max(z.abs());
            let u = x.abs().min(z.abs());
            if r <= 3 {
                put(x, -1, z, id::MARBLE_TILE);
                put(x, 10, z, id::DUSK_PLANK);
            }
            if r == 3 {
                for y in 0..=17 {
                    let b = match (y, u) {
                        (0..=3, 0..=1) | (4, 0) => continue,
                        (0 | 5 | 10 | 17, _) => id::FELL_CARVED,
                        (6..=8, 0..=1) | (9, 0) => glass,
                        (11..=16, 3) => id::ROSE_BRICK,
                        (11 | 16, 2) => stone,
                        (11..=16, _) => continue,
                        (_, 3) => id::ROSE_BRICK,
                        _ => stone,
                    };
                    put(x, y, z, b);
                }
            }
            if r == 4 && u == 3 {
                post(put, x, z, 0, 6, id::FELL_BRICK);
                put(x, 7, z, stone);
            }
            put(x, 18, z, tile);
            if spire {
                post(
                    put,
                    x,
                    z,
                    18,
                    18 + (4 - r) * 2,
                    if u == r { copper } else { tile },
                );
            } else if r == 4 {
                put(x, 19, z, stone);
                if u % 2 == 0 {
                    put(x, 20, z, id::ROSE_BRICK);
                }
            } else if r <= 2 {
                post(put, x, z, 19, 21 - r, copper);
            }
            if r == 2 && u == 2 {
                put(x, 11, z, id::LANTERN_WARM);
            }
            // Hollow cast bell, flaring skirt, clapper and suspension yoke.
            if (r == 2 && u < 2) || (r == 1 && u == 1) {
                put(x, 13, z, copper);
            }
            if r == 1 {
                post(put, x, z, 14, 15, copper);
            }
        }
    }
    for x in -3..=3 {
        put(x, 17, 0, id::BOUND_BEAM);
    }
    put(0, 16, 0, copper);
    post(put, 0, 0, 13, 15, rail);
    put(0, 12, 0, id::CHIME);
    put(0, if spire { 27 } else { 22 }, 0, id::WICKLIGHT);
    for s in [-1, 1] {
        put(s * 2, 0, 0, id::FELL_CARVED);
        put(s * 2, 1, 0, id::CHIME);
        put(s * 2, 2, 0, id::BUTTON);
        put(s * 2, 6, 0, id::WICKLIGHT);
    }
}

fn beacon(put: &mut Place<'_>, h: u32) {
    let (crystal, glass, lantern, flag) = if h & 0x200 == 0 {
        (
            id::CRYSTAL_CYAN,
            id::GLASS_TEAL,
            id::LANTERN_CYAN,
            id::FELT_TEAL,
        )
    } else {
        (
            id::CRYSTAL_ROSE,
            id::GLASS_ROSE,
            id::LANTERN_ROSE,
            id::FELT_RED,
        )
    };
    let rail = reg().fence_of(id::BASALT_BRICK).unwrap();

    // Signal lamps guide the last bend in the road. Two side tracks go to
    // the keeper's quarters and the open-fronted lens repair shop.
    for z in -12..=-5 {
        for x in -2i32..=2 {
            put(
                x,
                -1,
                z,
                if x.abs() == 2 {
                    id::AZURE_TILE
                } else {
                    id::FELL_TILE
                },
            );
        }
    }
    for s in [-1, 1] {
        for z in [-11, -6] {
            put(s * 3, 0, z, id::BASALT_PILLAR);
            put(s * 3, 1, z, lantern);
        }
        let front = if s == -1 { -4 } else { 1 + (h >> 8 & 3) as i32 };
        for x in 3..=10 {
            for z in -9..=-8 {
                put(s * x, -1, z, id::RIVER_PAVING);
            }
        }
        for z in -7..front {
            for x in 9..=10 {
                put(s * x, -1, z, id::RIVER_PAVING);
            }
        }
        signal_shed(
            &mut |x, y, z, b| put(s * (10 + x), y, front + z, b),
            s == -1,
            flag,
            lantern,
        );
    }

    // Work about the axis of the light, one block behind the site centre.
    let mut set = |x, y, z, b| put(x, y, z + 1, b);
    let canopy = 17 + (h >> 17 & 1) as i32;
    let dome = h & 0x1000 != 0;
    let lift = if dome {
        [5, 5, 4, 4, 3, 2, 1, 0]
    } else {
        [6, 5, 4, 3, 2, 1, 0, 0]
    };
    for z in -7i32..=7 {
        for x in -7i32..=7 {
            let r = x.abs().max(z.abs());
            let u = x.abs().min(z.abs());
            if r + u > 10 {
                continue;
            }
            if r <= 5 && u <= 4 {
                set(
                    x,
                    -1,
                    z,
                    if r == 2 {
                        id::AZURE_TILE
                    } else {
                        id::FELL_TILE
                    },
                );
            }
            if r == 5 && u < 5 {
                for y in 0..=10 {
                    let b = match (y, u) {
                        (0..=3, 0..=1) if z == -5 => continue,
                        (_, 4) => id::BASALT_PILLAR,
                        (0 | 1 | 9, _) => id::BASALT_BRICK,
                        (5 | 10, _) => id::VERDIGRIS,
                        (2..=4 | 6..=8, 0) => glass,
                        (2..=3 | 6..=7, 1) => id::GLASS,
                        _ => id::TRAVERTINE,
                    };
                    set(x, y, z, b);
                }
                for y in 12..canopy {
                    let b = match (u, y) {
                        (0..=1, 12..=14) if x.abs() == 5 => continue,
                        (4, _) => id::BOUND_BEAM,
                        (_, 12) => id::VERDIGRIS,
                        (2, _) => id::BASALT_PILLAR,
                        (_, 13) => glass,
                        _ => id::GLASS,
                    };
                    set(x, y, z, b);
                }
            }

            // Braced oversailing gallery, open to both sides of the lantern.
            if r == 6 && u == 3 {
                post(&mut set, x, z, 0, 2, id::BASALT_BRICK);
                post(&mut set, x, z, 3, 9, id::BOUND_BEAM);
            }
            if r == 6 {
                set(x, 10, z, id::COPPER_PATINA);
            }
            // Include the lower landing in the opening. The player's head
            // rises half a block before their feet have cleared the corner.
            if !((-4..=-3).contains(&z) && (-2..=4).contains(&x)) {
                let b = if r == 7 || r + u == 10 {
                    id::DARK_BRICK
                } else {
                    id::RIME_PLANK
                };
                set(x, 11, z, b);
            }
            if r == 7 || r + u == 10 {
                if u == 0 || r + u == 10 {
                    set(x, 12, z, id::BASALT_BRICK);
                    if u == 0 || r == 7 {
                        set(x, 13, z, lantern);
                    }
                } else {
                    set(x, 12, z, rail);
                }
            }
            // Eight-sided hood, alternating oxidised ribs and dark slates.
            let ring = r.max((2 * (r + u) + 2) / 3);
            let y = canopy + lift[ring as usize];
            let skin = if u == 0 || r == u || ring == 7 {
                id::COPPER_PATINA
            } else {
                id::SLATE_SHINGLE
            };
            post(&mut set, x, z, y - 1, y, skin);
        }
    }
    stair(&mut set, crystal);
    for x in -1..=4 {
        set(x, 12, -2, rail);
    }
    // The light sits on a copper turntable, visible through all four windows.
    for y in 12..canopy {
        set(0, y, 0, if y == 12 { id::COPPER_PLATE } else { crystal });
        for (x, z) in [(0, 1), (0, -1), (-1, 0), (1, 0)] {
            let b = if y == 12 || y == canopy - 1 {
                id::VERDIGRIS
            } else if y == 14 {
                crystal
            } else {
                glass
            };
            set(x, y, z, b);
        }
    }
    for x in [-2, 2] {
        set(x, 12, 3, id::WORKBENCH);
        set(x, 13, 3, lantern);
    }
    post(&mut set, 0, 0, canopy + lift[0] + 1, 26, rail);
    set(0, 27, 0, crystal);
    if !dome {
        for x in 1..=4 {
            set(x, 26, 0, if x == 2 { id::FELT_WHITE } else { flag });
            if x < 3 {
                set(x, 25, 0, flag);
            }
        }
    } else {
        for s in [-1, 1] {
            post(&mut set, s * 3, 0, canopy + lift[3] + 1, 24, rail);
            set(s * 3, 25, 0, crystal);
        }
    }
}

// One turn gains twelve blocks. Each flight has five half-steps and a
// full-width landing. The last flight rises through the slot in the gallery.
fn stair(put: &mut Place<'_>, crystal: u16) {
    let slab = reg().slab_of(id::RIME_PLANK).unwrap();
    for flight in 0..4 {
        let y = flight * 3;
        let mut step = |x: i32, dy, z: i32, b| {
            let (x, z) = match flight {
                0 => (x, z),
                1 => (z, -x),
                2 => (-x, -z),
                _ => (-z, x),
            };
            put(x, y + dy, z, b);
        };
        for x in -4..=-3 {
            for i in 0..5 {
                step(x, (i + 1) / 2 - 1, i - 2, id::RIME_PLANK);
                if i % 2 == 0 {
                    step(x, i / 2, i - 2, slab);
                }
            }
            for z in 3..=4 {
                step(x, 2, z, id::BOUND_BEAM);
            }
        }
        // A lit newel at each turn, clear of the stair itself.
        for dy in -y..=2 {
            step(-2, dy, 2, id::BASALT_PILLAR);
        }
        step(-2, 3, 2, crystal);
    }
    for y in 0..=10 {
        put(0, y, 0, if y % 3 == 1 { crystal } else { id::VERDIGRIS });
    }
}

fn signal_shed(put: &mut Place<'_>, quarters: bool, flag: u16, lamp: u16) {
    for z in -1..=6 {
        for x in -2i32..=2 {
            let roof = if quarters {
                5 - x.abs()
            } else {
                4 - (x + 2) / 3
            };
            post(
                put,
                x,
                z,
                roof - 1,
                roof,
                if quarters {
                    id::SLATE_SHINGLE
                } else {
                    id::COPPER_PATINA
                },
            );
            if !(0..=5).contains(&z) {
                continue;
            }
            put(x, -1, z, id::DUSK_PLANK);
            if x.abs() == 2 || z == 5 || (quarters && z == 0 && x != 0) {
                for y in 0..roof - 1 {
                    let b = if z == 0 || z == 5 {
                        id::BOUND_BEAM
                    } else if y == 1 && (2..=3).contains(&z) {
                        id::LATTICE_GLASS
                    } else {
                        id::LIME_PLASTER
                    };
                    put(x, y, z, b);
                }
            }
        }
    }
    put(0, 0, 4, id::WORKBENCH);
    put(0, 1, 4, lamp);
    put(1, 0, 2, if quarters { id::BEDROLL } else { id::ANVIL });
    put(-1, 0, 3, if quarters { id::LOOM } else { id::GLASS_TEAL });
    put(0, 2, -1, flag);
    put(0, 3, -1, id::FELT_WHITE);
}
