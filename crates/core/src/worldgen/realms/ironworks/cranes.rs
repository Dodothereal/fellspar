//! Paired cantilever cranes, staggered in depth so both loads read from
//! the east. A lit ladle hangs from one, an empty casting hook from the other.

use super::{Put, post};
use crate::block::id;

pub(super) fn build(put: &mut Put<'_>, ladle: bool, h: u32) {
    let x = if ladle { 4 } else { -2 };
    let y = if ladle { 20 } else { 22 } + (h % 2) as i32;
    let end = if ladle { 7 } else { 8 } + ((h >> 4) % 2) as i32;
    mast(put, x, y);
    jib(put, x, y, end);
    let at = end + 1;
    let bottom = y - 7;
    chain(put, x, at, bottom);
    if ladle {
        crucible(put, x, at, bottom - 3);
    } else {
        for (dz, dy) in [
            (0, 0),
            (0, -1),
            (-1, -1),
            (-1, -2),
            (-1, -3),
            (0, -3),
            (1, -3),
            (2, -3),
            (2, -2),
        ] {
            let b = match (dz, dy) {
                (0, 0) => id::COPPER_PLATE,
                (2, -2) => id::WICKLIGHT,
                (_, -3) => id::IRON_PLATE,
                _ => id::BASALT_PILLAR,
            };
            put(x, bottom + dy, at + dz, b);
        }
    }
}

fn mast(put: &mut Put<'_>, x: i32, beam: i32) {
    // Bridge the aisle above the last row of seats. Paired uprights
    // enclose a furnace-bright piston, visible between the cross ties.
    for dx in [-1, 1] {
        let u = x + dx;
        post(put, u, 16, 0, 4, id::DARK_BRICK);
        for y in 6..=beam {
            let b = match y {
                6 | 7 => id::BASALT_BRICK,
                _ if y % 4 == 0 => id::COPPER_PLATE,
                _ => id::BASALT_PILLAR,
            };
            put(u, y, 16, b);
            if y > 8 && y % 4 == 0 {
                put(u, y, 15, id::BASALT_BRICK);
                put(u, y, 17, id::BASALT_BRICK);
            }
        }
        // Curved underside of the jib. Two light lines pick out each
        // change of slope against the dark sky of the cavern.
        for (z, low, high) in [
            (15, 9, 12),
            (14, 11, 14),
            (13, 13, 15),
            (12, 14, 17),
            (11, 16, beam - 1),
        ] {
            for y in low..=high {
                let b = if y == low {
                    if z % 2 == 0 {
                        id::WICKLIGHT
                    } else {
                        id::COPPER_PLATE
                    }
                } else {
                    id::DARK_BRICK
                };
                put(u, y, z, b);
            }
        }
    }
    for y in 7..beam {
        put(
            x,
            y,
            16,
            if y % 4 == 0 {
                id::COPPER_PLATE
            } else {
                id::CINDER_BRICK
            },
        );
        if y % 4 == 0 {
            put(x, y, 15, id::WICKLIGHT);
            put(x, y, 17, id::BASALT_BRICK);
        }
    }
}

fn jib(put: &mut Put<'_>, x: i32, y: i32, end: i32) {
    // Alternating open triangles over a single runner. The thick end
    // doubles as a counterweight, tied back to the kingpost by a stay.
    for z in end..=22 {
        put(
            x,
            y,
            z,
            id::COPPER_PLATE,
        );
        put(x, y + 3, z, id::COPPER_PATINA);
        let rib = (z - end) % 4;
        for dx in [-1, 1] {
            put(
                x + dx,
                y,
                z,
                if rib == 0 {
                    id::BASALT_PILLAR
                } else {
                    id::DARK_BRICK
                },
            );
            put(x + dx, y + 3, z, id::BASALT_BRICK);
            if z == end || z >= 20 {
                post(put, x + dx, z, y + 1, y + 2, id::COPPER_PLATE);
                if z >= 20 {
                    post(put, x + dx, z, y - 2, y - 1, id::BASALT_BRICK);
                }
            } else {
                put(
                    x + dx,
                    y + 1 + i32::from(rib == 1 || rib == 2),
                    z,
                    id::COPPER_PLATE,
                );
            }
        }
        if z >= 20 {
            put(x, y - 2, z, id::COPPER_PATINA);
            put(x, y - 1, z, id::CINDER_BRICK);
        }
    }
    for z in [end, 16, 22] {
        post(put, x, z, y + 1, y + 2, id::WICKLIGHT);
    }
    post(put, x, 16, y + 4, y + 7, id::BOUND_BEAM);
    put(x, y + 8, 16, id::LANTERN_CYAN);
    for z in end + 1..=21 {
        let height = y + 7 - ((16 - z).abs() / 2).min(3);
        put(x, height, z, id::DARK_BRICK);
        if z % 2 != 0 && height > y + 4 {
            put(x, height - 1, z, id::COPPER_PLATE);
        }
    }
    put(x, y + 4, 22, id::WICK);
    put(x, y + 4, end, id::WICK);
}

// Successive links turn a quarter turn around their shared pin.
fn chain(put: &mut Put<'_>, x: i32, z: i32, bottom: i32) {
    for link in 0..2 {
        let y = bottom + 3 * link;
        let (dx, dz) = (link, 1 - link);
        put(x, y, z, id::COPPER_PLATE);
        for side in [-1, 1] {
            for dy in 0..=3 {
                put(
                    x + side * dx,
                    y + dy,
                    z + side * dz,
                    if dy == 1 || dy == 2 {
                        id::DARK_BRICK
                    } else {
                        id::BASALT_PILLAR
                    },
                );
            }
        }
    }
    put(x, bottom + 6, z, id::COPPER_PLATE);
}

fn crucible(put: &mut Put<'_>, x: i32, z: i32, foot: i32) {
    for dx in -1i32..=1 {
        for dz in -1i32..=1 {
            let d = dx.abs() + dz.abs();
            if d <= 1 {
                put(x + dx, foot, z + dz, id::BASALT_PILLAR);
            }
            put(
                x + dx,
                foot + 1,
                z + dz,
                if d == 1 {
                    id::CINDER_BRICK
                } else {
                    id::DARK_BRICK
                },
            );
            put(
                x + dx,
                foot + 2,
                z + dz,
                if d == 0 {
                    id::WICKLIGHT
                } else {
                    id::COPPER_PLATE
                },
            );
        }
    }
    put(x + 2, foot + 2, z, id::WICKLIGHT);
}
