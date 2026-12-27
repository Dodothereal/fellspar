//! The sunken foundries and the observatories are built around an open
//! central aisle. Even the largest landmark leaves the crossing usable.

use super::{Canvas, Landmark, Site};
use crate::block::{id, reg};

/// The inlaid compass on each landing is repeated in the distant court.
fn inlay(sky: bool, u: i32, v: i32, r: i32) -> u16 {
    let (a, b) = (u.abs(), v.abs());
    let (m, n) = (a.max(b), a.min(b));
    let (floor, rim, stroke, heart) = if sky {
        (id::CHALK_BRICK, id::COPPER_PATINA, id::DUSK_PLANK, id::CRYSTAL_CYAN)
    } else {
        (id::BASALT_BRICK, id::CINDER_BRICK, id::BASALT_PILLAR, id::CINDERROCK)
    };
    if m == 0 || (n == 0 && m == r - 1) {
        heart
    } else if a * a + b * b >= (r - 1).pow(2) || (n == 0 && m < r - 1) || m + 2 * n == r - 1 {
        rim
    } else if m == n || m + n == r - 2 {
        stroke
    } else {
        floor
    }
}

pub(super) fn landing(c: &mut impl Canvas, sky: bool, y: i32) {
    for z in -5..=5 {
        for x in -5..=5 {
            if x * x + z * z <= 26 {
                c.put(x, y - 1, z, inlay(sky, x, z, 5), false);
            }
        }
    }
}

pub(super) fn build(c: &mut impl Canvas, s: Site) {
    let sky = matches!(s.kind, Landmark::Observatory | Landmark::Carillon);
    let mut set = |x, y, z, block| c.put(s.x + x, s.y + y, s.z + z, block, false);
    let r: i32 = if s.kind == Landmark::Mine { 4 } else { 10 };
    for z in -r..=r {
        for x in -r..=r {
            if x.abs().max(z.abs()) + x.abs().min(z.abs()) / 2 > r {
                continue;
            }
            set(x, 1, z, id::AIR);
            set(x, 0, z, id::AIR);
            set(x, -1, z, inlay(sky, x, z, r));
        }
    }
    match s.kind {
        Landmark::Observatory => observatory(&mut set, s.hash),
        Landmark::Carillon => carillon(&mut set),
        Landmark::Foundry => foundry(&mut set, s.hash),
        Landmark::Kilns => kilns(&mut set, s.hash),
        Landmark::Mine => {
            set(2, 0, -2, id::WORKBENCH);
            set(3, 0, -2, id::LANTERN_WARM);
            for k in 0..=4 {
                set(4, k, -3, id::CINDER_LOG);
                set(4, k, 3, id::CINDER_LOG);
            }
            for z in -3..=3 {
                set(4, 5, z, id::CINDER_PLANK);
            }
            set(4, 4, 0, id::LANTERN_WARM);
        }
    }
    let (x, y, z) = s.coffer();
    c.put(x, y, z, id::COFFER, false);
}

type Place<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

/// A suspended, double-ended crystal with a one-block keel.
fn prism(set: &mut Place<'_>, x: i32, y: i32, z: i32, height: i32, radius: i32, block: u16) {
    for dy in -height..=height {
        let w = (height - dy.abs()) * radius / height;
        for dz in -w..=w {
            for dx in -(w - dz.abs())..=w - dz.abs() {
                set(x + dx, y + dy, z + dz, block);
            }
        }
    }
}

/// A great meridian ring with a floating tidecrystal needle. Each of the
/// two open ribs divides into a wing and a smaller outlying spire.
fn observatory(set: &mut Place<'_>, hash: u32) {
    let lift = (hash >> 3 & 3) as i32;
    let mid = 19 + lift;
    for side in [-1, 1] {
        for h in 0..=mid {
            let foot = if h < 3 { 2 } else { 1 };
            let axis = 6 + (h - 7).clamp(0, 9) / 3;
            for dz in -foot..=foot {
                for dx in -foot..=foot {
                    let b = match h {
                        1 | 3 | 10 | 15 => id::COPPER_PATINA,
                        _ if dx == 0 && dz != 0 => id::MARBLE_POLISHED,
                        _ => id::MARBLE_TILE,
                    };
                    set(side * (axis + dx), h, dz, b);
                }
            }
        }
        // Thin vanes sweep outward and upward from the spring of the ring.
        for k in 0..=7 {
            let x = side * (8 + k);
            let y = 9 + k * k / 8;
            for h in 0..=3 {
                set(x, y + h, 0, if h == 3 { id::COPPER_PATINA } else { id::MARBLE_POLISHED });
            }
            if k % 3 == 1 {
                set(x, y - 1, 0, id::LANTERN_CYAN);
            }
        }
        prism(set, side * 13, mid + 3, 0, 5, 1, id::CRYSTAL_ROSE);
        for z in [-6, 6] {
            for y in 0..=5 {
                set(
                    side * 5,
                    y,
                    z,
                    match y {
                        1 | 4 => id::COPPER_PATINA,
                        5 => id::LANTERN_CYAN,
                        _ => id::MARBLE_POLISHED,
                    },
                );
            }
        }
    }
    for y in -10..=10 {
        for x in -10..=10 {
            let r2 = x * x + y * y;
            if (69..=101).contains(&r2) {
                for z in -1..=1 {
                    let b = match (z, r2) {
                        (0, _) => id::MARBLE_TILE,
                        (_, 69..=78) => id::COPPER_PLATE,
                        _ => id::COPPER_PATINA,
                    };
                    set(x, mid + y, z, b);
                }
            }
        }
    }
    prism(set, 0, mid, 0, 7, 3, id::CRYSTAL_CYAN);
    for y in 9..=14 {
        let w = (15 - y) / 2;
        for x in -w..=w {
            set(x, mid + y, 0, if y % 3 == 0 { id::COPPER_PATINA } else { id::MARBLE_POLISHED });
        }
    }
    prism(set, 0, mid + 17, 0, 5, 1, id::CRYSTAL_CYAN);
    set(-3, 0, 2, id::LOOM);
}

/// Paired blast chimneys flank a stepped arch. Two chains suspend the
/// rosecrystal counterweight over the middle of the forge.
fn foundry(set: &mut Place<'_>, hash: u32) {
    let chain = reg().fence_of(id::DARK_BRICK).unwrap();
    let lintel = 19 + (hash >> 9 & 3) as i32;
    for side in [-1, 1] {
        let crown = lintel + 9 + (hash >> if side < 0 { 14 } else { 17 } & 3) as i32;
        for y in 0..=crown {
            let r: i32 = if y <= 3 || y == lintel || y == crown - 3 {
                3
            } else if y + 3 > crown {
                1
            } else {
                2
            };
            let x = side * (8 + (y - lintel).max(0) / 4);
            for dz in -r..=r {
                for dx in -r..=r {
                    let b = if y == 2 || y == lintel || y == crown - 3 {
                        id::CINDER_BRICK
                    } else if dx == 0 && dz.abs() == r && (5..crown - 4).contains(&y) {
                        if y % 5 == 0 { id::COPPER_PLATE } else { id::CINDERROCK }
                    } else if dx.abs() == r && dz.abs() == r {
                        id::BASALT_PILLAR
                    } else {
                        id::DARK_BRICK
                    };
                    set(x + dx, y, dz, b);
                }
            }
        }
        for k in 0i32..=8 {
            let y = lintel - (k.saturating_sub(2).max(0).pow(2) / 5);
            for dz in -2..=2 {
                for h in 0..=3 {
                    set(
                        side * k,
                        y + h,
                        dz,
                        match h {
                            0 => id::CINDER_BRICK,
                            3 => id::BASALT_PILLAR,
                            _ => id::DARK_BRICK,
                        },
                    );
                }
            }
        }
        for y in 11..lintel {
            set(side, y, 0, chain);
        }
        for z in [-6, 6] {
            for y in 0..=4 {
                set(
                    side * 5,
                    y,
                    z,
                    match y {
                        0 | 3 => id::CINDER_BRICK,
                        4 => id::LANTERN_WARM,
                        _ => id::BASALT_PILLAR,
                    },
                );
            }
        }
    }
    prism(set, 0, 10, 0, 5, 3, id::CRYSTAL_ROSE);
    set(-3, 0, 2, id::ANVIL);
    set(-4, 0, 2, id::KILN);
}

/// Walking the east-west aisle plays six different timbres. Each pressure
/// plate feeds the bell on one side and the lamp on the other directly.
fn carillon(set: &mut Place<'_>) {
    let voices = [id::MARBLE_TILE, id::DUSK_PLANK, id::COPPER_PLATE, id::CRYSTAL_CYAN, id::LOAM, id::FELT_TEAL];
    for (i, b) in voices.into_iter().enumerate() {
        let x = 2 * i as i32 - 5;
        set(x, -1, -1, b);
        set(x, 0, -1, id::CHIME);
        set(x, 0, 0, id::TREADLE);
        set(x, 0, 1, id::LAMP);
        let h = 19 - i as i32 * 2;
        for y in 0..=h {
            set(x, y, -3, if y == h || y <= 2 { id::COPPER_PATINA } else { id::MARBLE_POLISHED });
            set(x, y, -4, if y == h - 1 { id::CRYSTAL_CYAN } else { id::DUSK_LOG });
        }
        set(x, h + 1, -3, id::LANTERN_CYAN);
    }
    for x in -7i32..=7 {
        let y = 12 - x;
        for h in y..=y + 1 {
            set(x, h, -2, id::COPPER_PLATE);
        }
        if x.abs() == 7 {
            for h in 0..=y + 2 {
                set(x, h, -2, if h % 5 == 0 { id::COPPER_PATINA } else { id::DUSK_LOG });
            }
        }
    }
}

/// A battery of furnaces with irregular, broken chimneys around a warm court.
fn kilns(set: &mut Place<'_>, hash: u32) {
    for (i, (x, z)) in [(-5, -4), (0, -6), (5, -4)].into_iter().enumerate() {
        let h = 5 + (hash >> (3 * i + 8) & 7) as i32;
        for y in 0..=h {
            let r: i32 = if y <= 3 { 2 } else { 1 };
            for v in -r..=r {
                for u in -r..=r {
                    let b = if u == 0 && v == 0 {
                        if y < 3 { id::EMBERFLOW } else { id::AIR }
                    } else if y == 3 || y == h {
                        id::CINDER_BRICK
                    } else if u == 0 && v.abs() == r && y < 3 {
                        id::GLASS_AMBER
                    } else {
                        id::BASALT_BRICK
                    };
                    set(x + u, y, z + v, b);
                }
            }
        }
        set(x, 0, z + 2, id::KILN);
    }
    set(-3, 0, 2, id::WORKBENCH);
}
