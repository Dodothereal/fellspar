//! A living shrine. The lower hollow is the keepers' common room. Both
//! houses in the forks of the tree lead back into the heartwood above it.

use super::{Put, flight};
use crate::block::{id, reg};
use crate::noise::mix;

pub(super) fn build(h: u32, put: &mut Put<'_>) {
    garden(put);
    hollow(put);
    // The highest fork can stand over the heart or lean out over either
    // house. The flowering limb and high roof follow its weight.
    let lean = (h % 3) as i32 - 1;
    for s in [-1, 1] {
        let high = s == lean || (lean == 0 && h & 16 != 0);
        house(s, high, put);
        roots(s, put);
        flight(put, 0, 6, id::FEN_PLANK, id::DUSK_PLANK, |t, i| {
            (s * (12 + i), t - 7)
        });
        flight(put, 6, 3, id::PARQUET, id::DUSK_PLANK, |t, i| {
            (s * (10 - t), 13 + i)
        });
    }
    canopy(lean, h, put);
}

fn garden(put: &mut Put<'_>) {
    // Inside a copper-edged ring eight rose petals open around a seed.
    // The negative spaces between them are the dark, branching veins.
    for z in -18i32..=17 {
        for x in -17i32..=17 {
            let (a, b) = (x.abs(), z.abs());
            let (u, v) = (a.max(b), a.min(b));
            let d = a * a + b * b;
            let block = if d <= 110 {
                if d == 0 || matches!((u, v), (7, 0) | (5, 5)) {
                    id::CRYSTAL_ROSE
                } else if d <= 4 {
                    id::LANTERN_PLANK
                } else if (90..=110).contains(&d) {
                    id::COPPER_PATINA
                } else if d > 72 {
                    id::FEN_PLANK
                } else if v == 0 || u == v {
                    id::ROSE_BRICK
                } else if v < u.min(9 - u) && v <= 1 || (u - v == 1 && u <= 5 && v >= 2) {
                    id::ROSESTONE
                } else if 2 * v == u || 2 * v == u - 1 {
                    id::DUSK_ROOT
                } else {
                    id::VERDIGRIS
                }
            } else if z <= -11 && a <= 2 {
                match (a, z) {
                    (0, -11) => id::SUNBELL_MOSAIC,
                    (0, -17 | -14) | (2, -11) => id::CRYSTAL_ROSE,
                    (2, _) => id::VERDIGRIS,
                    (1, _) => id::PARQUET,
                    _ => id::FEN_PLANK,
                }
            } else if z >= 10 && a <= 4 {
                if a == 2 {
                    id::WOVEN_RUSHES
                } else {
                    id::PARQUET
                }
            } else if ((-10..=12).contains(&z) && (11..=14).contains(&a))
                || ((-15..=-13).contains(&z) && a <= 6)
                || ((-13..=-8).contains(&z) && (a + z).abs() <= 2)
            {
                if (a + z).rem_euclid(5) == 1 {
                    id::FEN_PLANK
                } else {
                    id::RIVER_PAVING
                }
            } else if (3..=6).contains(&a) && z == -12 {
                id::ROSE_SWARD
            } else if a == 15 && (-6..=2).contains(&z) {
                id::GLOWMOSS
            } else if d <= 265 || (z > 6 && a + z < 32) || (z == -16 && a <= 6) {
                if (x + 2 * z).rem_euclid(7) == 0 {
                    id::GLOWMOSS
                } else {
                    id::MOSS_SWARD
                }
            } else {
                continue;
            };
            put(x, -1, z, block);
        }
    }

    // Low, unfurling croziers flank the bell. Keep the centre open to
    // the sky, with the two stair mouths visible beyond the flower beds.
    for s in [-1, 1] {
        for (x, top) in [(3, 1), (4, 3), (5, 4), (6, 2)] {
            for y in 0..=top {
                put(
                    s * x,
                    y,
                    -11,
                    if y == top {
                        id::RIME_LEAF
                    } else {
                        id::DUSK_ROOT
                    },
                );
            }
            put(
                s * x,
                top + 1,
                -11,
                if x == 3 {
                    id::LANTERN_GREEN
                } else {
                    id::BLOSSOM_LEAF
                },
            );
        }
        put(s * 4, 4, -12, id::BLOSSOM_LEAF);
        put(s * 3, 4, -11, id::BLOSSOM_LEAF);
        put(s * 5, 3, -12, id::CRYSTAL_ROSE);
        for x in 3..=6 {
            put(
                s * x,
                0,
                -12,
                if x % 2 == 0 {
                    id::HEATHER
                } else {
                    id::STARFLOWER
                },
            );
        }
        for (x, z) in [(7, -13), (11, -8), (14, -8), (11, 5)] {
            put(s * x, 0, z, id::DUSK_LOG);
            put(
                s * x,
                1,
                z,
                if x == 11 {
                    id::LANTERN_GREEN
                } else {
                    id::LANTERN_ROSE
                },
            );
        }
        for i in 0..=8 {
            let z = i - 6;
            put(
                s * 15,
                0,
                z,
                [id::BRAMBLEBERRY, id::GLOWCAP, id::HEATHER][i as usize % 3],
            );
        }
    }
    put(-6, 0, -14, id::WORKBENCH);
    put(-6, 1, -14, id::LANTERN_ROSE);
    put(5, 0, -14, id::LOOM);
    put(6, 0, -14, id::WOVEN_RUSHES);
    put(6, 1, -14, id::LANTERN_GREEN);
}

fn hollow(put: &mut Put<'_>) {
    for z in 11..=17 {
        for x in -4i32..=4 {
            let (a, b) = (x.abs(), i32::abs(z - 14));
            if a + b > 6 {
                continue;
            }
            let edge = a == 4 || b == 3 || a + b == 6;
            for y in 0..=16 {
                let b = if y == 8 && !edge {
                    if a == 0 || z == 14 {
                        id::GLOWMOSS
                    } else {
                        id::PARQUET
                    }
                } else if !edge {
                    if y < 15 {
                        continue;
                    }
                    id::FEN_ROOT
                } else if (z == 11 && a <= 1 && y <= 4 - a)
                    || (a == 4 && (13..=14).contains(&z) && (9..=12).contains(&y))
                {
                    continue;
                } else if z == 11 && a == 0 && y == 5 {
                    id::CRYSTAL_ROSE
                } else if z == 11 && a + (y - 10i32).abs() <= 3 {
                    // Heart window. A lit seed sits inside the rose glass.
                    match a + (y - 10).abs() {
                        0 | 1 => id::CRYSTAL_ROSE,
                        2 => id::GLASS_ROSE,
                        _ => id::COPPER_PATINA,
                    }
                } else if (z == 17 && a <= 1 || a == 4 && z == 14) && matches!(y, 2..=4 | 10..=12) {
                    if y == 4 || y == 12 {
                        id::WICKLIGHT
                    } else {
                        id::LATTICE_GLASS
                    }
                } else if a == 2 || a == 4 && z != 14 {
                    id::FEN_LOG
                } else {
                    id::DUSK_ROOT
                };
                put(x, y, z, b);
            }
        }
    }
    // A potting table, a reader's alcove and a pair of tall seed stacks.
    for s in [-1, 1] {
        for y in 0..=4 {
            put(
                2 * s,
                y,
                12,
                if y == 4 { id::WICKLIGHT } else { id::BOOKSHELF },
            );
        }
        put(s * 2, 0, 16, id::FEN_LOG);
        put(s * 2, 1, 16, id::LANTERN_GREEN);
        put(s * 2, 9, 16, id::GLOWMOSS);
        put(s * 2, 10, 16, id::GLOWCAP);
        put(s * 2, 9, 12, id::FEN_PLANK);
        put(s * 2, 10, 12, id::LANTERN_ROSE);
        put(s * 2, 3, 10, id::RIME_LEAF);
        put(s * 2, 4, 10, id::BLOSSOM_LEAF);
        // A curtain of ivy falls around the high rear window. Below,
        // little shelves of glowcap follow the buttress down to the soil.
        for (i, bottom) in [13, 9, 6, 8, 11].into_iter().enumerate() {
            let x = s * (i as i32 + 1);
            for y in bottom..=15 - (i as i32 - 2).max(0) {
                let b = if y == bottom {
                    id::BLOSSOM_LEAF
                } else if (x + y).rem_euclid(5) == 1 {
                    id::WILLOW_LEAF
                } else {
                    id::RIME_LEAF
                };
                put(x, y, 18, b);
            }
        }
        put(s * 4, 0, 17, id::DUSK_ROOT);
        for i in 0..3 {
            put(s * (2 + i), 4 - 2 * i, 18, id::FEN_ROOT);
            put(s * (2 + i), 5 - 2 * i, 18, id::GLOWCAP);
        }
    }
    put(0, 15, 18, id::RIME_LEAF);
    put(0, 14, 18, id::CRYSTAL_ROSE);
    put(-3, 0, 14, id::WORKBENCH);
    put(-3, 1, 14, id::LANTERN_ROSE);
    put(-3, 0, 15, id::LOOM);
    put(3, 0, 14, id::BEDROLL);
    put(3, 0, 15, reg().slab_of(id::FEN_PLANK).unwrap());
}

fn house(s: i32, high: bool, put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DUSK_PLANK).unwrap();
    // Two porches and a covered passage right through the cottage. The
    // wraparound walk is wide enough to bypass the beds and workstations.
    for x in 9..=17 {
        for z in 5..=15 {
            if x <= 10 && z >= 12 {
                continue;
            }
            let edge = x == 17 || x == 9 || z == 5 || z == 15 || (x <= 10 && z == 11);
            let gap = z == 5 && (12..=13).contains(&x);
            put(
                s * x,
                5,
                z,
                if edge && !gap {
                    id::DUSK_PLANK
                } else {
                    id::PARQUET
                },
            );
            if edge && !gap {
                put(s * x, 6, z, rail);
            }
            if (x == 10 || x == 16) && (z == 6 || z == 14) {
                for y in 0..5 {
                    put(
                        s * x,
                        y,
                        z,
                        if y == 3 {
                            id::WICKLIGHT
                        } else {
                            id::BOUND_BEAM
                        },
                    );
                }
                put(s * x, 4, z - 1, id::DUSK_ROOT);
                put(s * x, 4, z + 1, id::DUSK_ROOT);
            }
        }
    }
    let peak = if high { 14 } else { 12 };
    for dz in -3i32..=3 {
        for dx in -3i32..=3 {
            let (a, b) = (dx.abs(), dz.abs());
            if a + b > 5 {
                continue;
            }
            let (x, z) = (s * (13 + dx), 9 + dz);
            let r = a.max(b);
            let lip = peak - 2 - i32::from(high);
            if r == 2 && a < 2 && b == 2 {
                put(
                    x,
                    lip - 1,
                    z,
                    if a == 0 {
                        id::WICKLIGHT
                    } else {
                        id::BOUND_BEAM
                    },
                );
            } else if r == 2 {
                for y in 6..lip {
                    let block = if a == b || y == lip - 1 {
                        id::BOUND_BEAM
                    } else if b == 0 && y > 6 {
                        id::LATTICE_GLASS
                    } else if y == 6 {
                        id::DUSK_PLANK
                    } else {
                        id::LIME_PLASTER
                    };
                    put(x, y, z, block);
                }
            }
            // Bell-shaped living roofs, pink-edged with a skylight.
            let top = match r {
                3 => lip,
                2 => lip + 1,
                1 => peak,
                _ => peak + 1,
            };
            for y in lip + (2 - r).max(0)..=top {
                let b = match r {
                    0 => id::WICKLIGHT,
                    3 if a + b == 5 => id::BLOSSOM_LEAF,
                    3 => id::DUSK_PLANK,
                    _ if a == 0 || b == 0 => id::COPPER_PATINA,
                    _ => id::RIME_LEAF,
                };
                put(x, y, z, b);
            }
        }
    }
    put(s * 14, 6, 9, id::BEDROLL);
    put(s * 14, 6, 10, id::FEN_PLANK);
    put(s * 14, 7, 10, id::LANTERN_ROSE);
    put(s * 12, 6, 10, if s < 0 { id::LOOM } else { id::WORKBENCH });
    put(s * 15, 6, 6, id::LANTERN_GREEN);
    put(s * 11, 6, 12, id::LANTERN_ROSE);
    for z in 7..=11 {
        put(s * 16, 0, z, id::GLOWMOSS);
        put(
            s * 16,
            1,
            z,
            if z == 9 {
                id::LUMEN_STEM
            } else {
                id::CAVE_FERN
            },
        );
    }
    put(s * 16, 2, 9, id::LUMEN_CAP);
}

fn roots(s: i32, put: &mut Put<'_>) {
    // Split the feet of the tree into low surface roots and high arches.
    // The arch is also the stringer of the second, inward flight.
    for (i, start) in [0, 1, 2, 3, 3, 2, 1, 0].into_iter().enumerate() {
        let x = 5 + i as i32;
        let z = 12 - (x - 3) / 2;
        for y in start..=start + 1 {
            put(s * x, y, z, id::FEN_ROOT);
            if x % 2 == 1 {
                put(s * x, y, z + 1, id::DUSK_ROOT);
            }
        }
        if x % 2 == 0 {
            put(s * x, start + 2, z, id::GLOWCAP);
        }
    }
    for x in 5..=10 {
        for z in [12, 15] {
            let top = 5 + (10 - x) / 2;
            let bottom = if x <= 6 || x == 10 { 0 } else { top - 1 };
            for y in bottom..top {
                put(
                    s * x,
                    y,
                    z,
                    if y == top - 1 {
                        id::FEN_ROOT
                    } else {
                        id::DUSK_ROOT
                    },
                );
            }
        }
        let z = 16 + (x - 4) / 4;
        for y in 0..=10 - x {
            put(s * x, y, z, id::FEN_ROOT);
        }
        put(s * x, 11 - x, z, id::RIME_LEAF);
    }
    for x in [11, 14] {
        for z in 0..=4 {
            for y in 0..(z + 5) / 2 {
                put(
                    s * x,
                    y,
                    z,
                    if y == 1 && z == 2 {
                        id::GLOWMOSS
                    } else {
                        id::FEN_ROOT
                    },
                );
            }
        }
    }
}

type Point = (i32, i32, i32);

fn canopy(lean: i32, h: u32, put: &mut Put<'_>) {
    // One leader, two lateral limbs and two reaching over the arena. Keep
    // windows of sky between crowns, especially above the central flower.
    let crown = (7 * lean, 27, 10);
    limb(put, &[(0, 16, 14), (lean, 21, 12), crown], 2);
    spray(put, crown, 6, h);
    spray(put, (2 * lean, 23, 14), 4, h ^ 1);
    for s in [-1, 1] {
        let near = lean == s;
        let y = if near {
            21
        } else if lean == 0 {
            22
        } else {
            24
        };
        let far = (s * 13, y, if near { 8 } else { 13 });
        let elbow = (s * 7, y - 3, 12);
        let forward = (
            s * (if near { 10 } else { 13 }),
            y - 4,
            if near { -4 } else { 0 },
        );
        let joint = (s * 8, 15, 6);
        limb(put, &[(s * 2, 15, 14), elbow, far], 1);
        limb(put, &[(s * 3, 13, 12), joint, (s * 11, 16, 3), forward], 1);
        limb(put, &[elbow, (s * 7, y, 10), (s * 8, y + 1, 7)], 0);
        spray(put, far, 5, h ^ s as u32);
        spray(put, (s * 8, y + 1, 7), 4, h.wrapping_add(7));
        spray(put, forward, 5, h.wrapping_add(29));
        let (x, y, z) = forward;
        flower(put, x, y - 1, z - 4);
        for i in 0..=3 {
            put(
                s * 8,
                14 - i,
                6,
                if i == 3 {
                    id::CRYSTAL_ROSE
                } else {
                    id::RIME_LEAF
                },
            );
        }
    }
    // A pendant flower borne out from the fork above the heart window.
    limb(put, &[(0, 16, 12), (0, 18, 8), (0, 18, 5)], 1);
    flower(put, 0, 18, 4);
}

// Walk from knot to knot, closing the elbow when two axes change at once.
fn limb(put: &mut Put<'_>, knots: &[Point], girth: i32) {
    for pair in knots.windows(2) {
        let (x, y, z) = pair[0];
        let (u, v, w) = pair[1];
        let n = (u - x).abs().max((v - y).abs()).max((w - z).abs());
        let mut last = (x, y, z);
        for i in 1..=n {
            let at = (
                x + (u - x) * i / n,
                y + (v - y) * i / n,
                z + (w - z) * i / n,
            );
            if girth == 0 && last.0 != at.0 && (at.1 != last.1 || at.2 != last.2) {
                put(at.0, last.1, last.2, id::DUSK_ROOT);
            }
            if girth == 0 && last.1 != at.1 && at.2 != last.2 {
                put(at.0, at.1, last.2, id::DUSK_ROOT);
            }
            for dx in -girth..=girth {
                for dy in -girth..=girth {
                    // Adjacent sections in the same plane share most of their wood.
                    let overlap = i > 1
                        && last.2 == at.2
                        && (at.0 + dx - last.0).abs() + (at.1 + dy - last.1).abs() <= girth;
                    if dx.abs() + dy.abs() <= girth && !overlap {
                        put(
                            at.0 + dx,
                            at.1 + dy,
                            at.2,
                            if dy < 0 { id::DUSK_ROOT } else { id::FEN_ROOT },
                        );
                    }
                }
            }
            last = at;
        }
    }
}

fn spray(put: &mut Put<'_>, (x, y, z): Point, r: i32, h: u32) {
    // Shaded undersides, scattered sprays of pink, chartreuse new growth,
    // and long trailing tassels. Draw just the leafy shell on wide crowns.
    for i in -r..=r {
        for j in -r..=r {
            let d = i * i + j * j;
            let seed = mix(x + i, y, z + j, h);
            if d > r * r - (seed % 5) as i32 {
                continue;
            }
            let top = if d < r * r / 3 {
                2
            } else if d < r * r * 3 / 4 {
                1
            } else {
                0
            };
            let bloom = (i + 2 * j + h as i32 % 7).rem_euclid(9) <= 1;
            let bottom = if top == 0 && seed.is_multiple_of(5) {
                -2 - (seed >> 3 & 3) as i32
            } else if top == 2 || seed & 4 == 0 {
                -2
            } else {
                -1
            };
            for dy in bottom..=top {
                if top == 2 && (-1..=0).contains(&dy) {
                    continue;
                }
                let leaf = if dy == bottom && dy < -2 {
                    id::CRYSTAL_ROSE
                } else if bloom && dy >= 0 || dy < -1 && seed & 32 != 0 || dy == -1 && seed % 9 == 2
                {
                    id::BLOSSOM_LEAF
                } else if dy == top && seed & 2 != 0 {
                    id::WILLOW_LEAF
                } else {
                    id::RIME_LEAF
                };
                put(x + i, y + dy, z + j, leaf);
            }
        }
    }
}

fn flower(put: &mut Put<'_>, x: i32, y: i32, z: i32) {
    for dx in -2i32..=2 {
        for dy in -2i32..=2 {
            let d = dx.abs() + dy.abs();
            if d == 4 {
                continue;
            }
            let petal = match d {
                0 => id::WICKLIGHT,
                1 => id::CRYSTAL_ROSE,
                _ if dx.abs() == dy.abs() => id::PLUM_LEAF,
                _ => id::BLOSSOM_LEAF,
            };
            if d <= 2 {
                put(x + dx, y + dy, z, petal);
            }
            if d >= 1 {
                put(x + dx, y + dy, z + 1, petal);
            }
        }
    }
}
