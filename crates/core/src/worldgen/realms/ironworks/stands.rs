//! Two covered stairs and a pass behind the blast furnaces make a circuit.
//! The half landing serves a long gallery facing the fight.

use super::{Put, post};
use crate::block::{id, reg};

pub(super) fn build(put: &mut Put<'_>, apron: u16) {
    tribune(put, apron);
    casting_bays(put, apron);
    flight(put, 8, 0, 6);
    flight(put, -7, 6, 4);
    for x in -6..=-4 {
        for z in 17..=20 {
            put(x, 5, z, id::COPPER_PATINA);
        }
        put(x, 6, 20, id::DARK_BRICK);
        put(x, 7, 20, reg().fence_of(id::DARK_BRICK).unwrap());
    }
    canopy(put);
    bend(put);
}

// The return passes diagonally through the outer jacket of each stack.
// Squaring off this turn would take the player outside the siege radius.
fn bend(put: &mut Put<'_>) {
    for u in 14..=21 {
        for diagonal in 30..=34 {
            let z = diagonal - u;
            if u >= 19 && z <= 11 {
                continue;
            }
            if u > 14 && z > 12 {
                put(
                    -u,
                    9,
                    z,
                    if diagonal == 32 {
                        id::COPPER_PATINA
                    } else {
                        id::BASALT_BRICK
                    },
                );
            }
            if diagonal == 30 || diagonal == 34 || u == 21 && z == 12 {
                put(-u, 10, z, id::DARK_BRICK);
                put(
                    -u,
                    11,
                    z,
                    if diagonal == 30 {
                        id::WICKLIGHT
                    } else {
                        id::GLASS_TEAL
                    },
                );
                put(-u, 12, z, id::COPPER_PLATE);
                post(put, -u, z, 0, 8, id::BASALT_PILLAR);
            }
            put(
                -u,
                13,
                z,
                if diagonal == 32 {
                    id::COPPER_PATINA
                } else {
                    id::BASALT_BRICK
                },
            );
        }
    }
}

// Slabs paired with whole blocks make each riser walkable without input
// other than forward movement. The cheek walls double as seat backs.
fn flight(put: &mut Put<'_>, east: i32, base: i32, rise: i32) {
    let half = reg().slab_of(id::BASALT_BRICK).unwrap();
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    for i in 0..2 * rise {
        let x = east - i;
        let y = base + i / 2;
        for z in [18, 19] {
            if i % 2 == 0 && y > 0 {
                put(x, y - 1, z, id::DARK_BRICK);
            }
            put(x, y, z, if i % 2 == 0 { half } else { id::BASALT_BRICK });
        }
        for z in [17, 20] {
            let foot = if base == 0 { 0 } else { 5 };
            for h in foot..y {
                let b = if h == y - 1 && i % 4 == 2 {
                    id::WICKLIGHT
                } else {
                    id::DARK_BRICK
                };
                put(x, h, z, b);
            }
            put(x, y, z, id::COPPER_PATINA);
            if x != -14 || z != 17 {
                put(x, y + 1, z, rail);
            }
        }
    }
}

fn tribune(put: &mut Put<'_>, apron: u16) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    let bench = reg().slab_of(id::CINDER_PLANK).unwrap();
    for x in -11..=7 {
        for z in 13..=16 {
            let b = match z {
                13 => id::COPPER_PATINA,
                14 => id::PARQUET,
                _ => id::BASALT_BRICK,
            };
            put(x, 5, z, b);
        }
        let pier = matches!(x, -11 | -7 | -2 | 3 | 7);
        put(x, 6, 13, if pier { id::BASALT_PILLAR } else { rail });
        if pier {
            for z in [13, 16] {
                post(put, x, z, 0, 1, id::BASALT_BRICK);
                post(put, x, z, 2, 3, id::BASALT_PILLAR);
                put(x, 4, z, id::COPPER_PLATE);
            }
            put(x, 7, 13, id::WICK);
            // Split pennants and shiny studs on the architrave.
            let face = if x.abs() < 5 { 13 } else { 12 };
            put(x, 5, face, id::SUNMETAL_PLATE);
            put(x, 4, face, apron);
            for dx in [-1, 1] {
                put(x + dx, 4, 13, id::CINDER_BRICK);
                put(x + dx, 5, face, apron);
            }
        } else {
            put(
                x,
                4,
                16,
                if x % 4 == 0 {
                    id::WICKLIGHT
                } else {
                    id::BOUND_BEAM
                },
            );
        }
        if !(-6..=-4).contains(&x) {
            put(x, 6, 15, bench);
            put(x, 6, 16, if x % 5 == 0 { apron } else { id::CINDER_PLANK });
            if x >= -3 {
                put(x, 6, 17, id::BOUND_BEAM);
                put(x, 7, 17, rail);
            }
        }
    }
    for x in [-11, 7] {
        for z in 14..=16 {
            put(x, 6, z, rail);
        }
    }
}

// The wall behind the lower arcade holds a glowing vent, a pattern
// maker's desk and a rack of castings. Keep the aisle at z=14 free.
fn casting_bays(put: &mut Put<'_>, apron: u16) {
    let bar = reg().fence_of(id::BASALT_BRICK).unwrap();
    for dx in -1..=1 {
        let b = if dx == 0 {
            id::WICKLIGHT
        } else {
            id::CINDER_BRICK
        };
        put(-9 + dx, 0, 16, id::DARK_BRICK);
        post(put, -9 + dx, 16, 1, 2, b);
        post(put, -9 + dx, 15, 0, 2, bar);
        put(-9 + dx, 3, 16, id::BASALT_BRICK);
        put(-9 + dx, 3, 15, id::COPPER_PLATE);
        put(
            -5 + dx,
            0,
            16,
            if dx == 0 {
                id::WORKBENCH
            } else {
                id::BOOKSHELF
            },
        );
        put(-5 + dx, 3, 16, id::BOUND_BEAM);
        put(1 + dx, 0, 16, id::CINDER_PLANK);
        put(1 + dx, 1, 16, if dx == 0 { apron } else { id::IRON_PLATE });
        put(1 + dx, 2, 16, id::BOUND_BEAM);
    }
    put(-6, 1, 16, id::WICK);
    put(-4, 1, 16, apron);
    put(1, 3, 16, id::LANTERN_CYAN);
}

fn canopy(put: &mut Put<'_>) {
    let rail = reg().fence_of(id::BASALT_BRICK).unwrap();
    // Clerestory sawteeth over the stairs. The upper roof rises with
    // the flight, leaving a continuous slot of amber glass overhead.
    for x in -14..=9 {
        let y = 11 + ((-x - 6) / 2).clamp(0, 4);
        let rib = matches!(x, -14 | -10 | -6 | -1 | 4 | 8);
        for z in 16..=21 {
            let b = match z {
                16 | 21 => id::COPPER_PATINA,
                _ if rib => id::BASALT_BRICK,
                18 | 19 => id::GLASS_AMBER,
                _ => id::SLATE_SHINGLE,
            };
            put(x, y, z, b);
            if rib || z == 16 || z == 21 {
                put(
                    x,
                    y - 1,
                    z,
                    if rib { id::BOUND_BEAM } else { id::DARK_BRICK },
                );
            }
        }
        if rib {
            for z in [17, 20] {
                let start = if x == -14 && z == 17 { 13 } else { 0 };
                post(put, x, z, start, y - 2, id::BASALT_PILLAR);
                put(x, y - 2, z, id::COPPER_PLATE);
            }
            put(x, y - 2, 19, id::WICKLIGHT);
        } else {
            put(x, y - 2, 21, rail);
        }
    }
}

// The landing behind the grate can be reached from either wing. Through
// the two hammer shafts there is a narrow view all the way to the bell.
pub(super) fn catwalk(put: &mut Put<'_>) {
    let rail = reg().fence_of(id::DARK_BRICK).unwrap();
    for z in -12i32..=12 {
        let frame = z % 5 == 0;
        for x in -22..=-19 {
            let edge = x == -22 || x == -19;
            let b = match (edge, frame) {
                (true, _) => id::COPPER_PATINA,
                (_, true) => id::BASALT_PILLAR,
                _ => id::BASALT_BRICK,
            };
            put(x, 9, z, b);
            if x == -22 || x == -19 && (3..12).contains(&z.abs()) {
                put(x, 10, z, rail);
            }
            if frame {
                put(x, 8, z, id::BOUND_BEAM);
                if edge {
                    post(put, x, z, 0, 7, id::BASALT_PILLAR);
                    if x == -22 {
                        put(x, 10, z, id::COPPER_PLATE);
                        put(x, 11, z, id::LANTERN_WARM);
                    }
                }
            }
        }
    }
}
