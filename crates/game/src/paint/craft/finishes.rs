//! Plaster, fired clay, stone and glazing for the house blocks.

use super::super::brush::{blend, tone};
use super::*;

/// A few trowel marks over broad warm patches. Leave enough plain wall
/// between them that the plaster can also fill a small timber frame.
pub(super) fn plaster(x: i32, y: i32) -> Px {
    let drag = [0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 2, 2, 1, 1, 0, 0][x as usize / 2];
    let row = (y + drag) & 31;
    let u = (x + [0, 19, 7, 24][row as usize / 8]) & 31;
    let (c, h) = match (u, row % 8) {
        (3..=7 | 18..=19, 3) if row < 20 => (0xD6B897, 0.34),
        (4..=8 | 19..=20, 4) if row < 21 => (0xFFFAE1, 0.42),
        (13, 6) if row >= 16 => (0xCCAF8E, 0.30),
        (14, 7) if row >= 16 => (0xFFFAE1, 0.42),
        (0..=11, 0..=3) | (1..=5, 4) => (0xE2C8A7, 0.37),
        (12..=20, 6..=7) | (21..=25, 4..=6) => (0xF9EACA, 0.47),
        _ if row < 6 || (14..=20).contains(&row) => (0xF2DEBE, 0.44),
        _ => (0xECD5B3, 0.41),
    };
    finish(c, h, 0.07)
}

/// Rounded folds of terracotta. End each course with a rolled edge,
/// leaving a narrow dark cavity under the high point of each arch.
pub(super) fn pantiles(x: i32, y: i32) -> Px {
    const CLAY: [u32; 8] = [0x552432, 0x7E3033, 0x9E3D32, 0xBE4C33, 0xD9603B, 0xED7D4A, 0xF89F62, 0xFFD28C];
    let u = x as usize % 8;
    let depth = (y + 16 - [0, 1, 2, 2, 2, 1, 1, 0][u]) & 31;
    let (row, v) = (depth / 16, depth % 16);
    let warm = (x / 8 + row) & 1 == 0;
    let shade: usize = [2, 4, 5, 4, 4, 3, 2, 2][u];
    let h = [0.27, 0.39, 0.54, 0.60, 0.57, 0.48, 0.36, 0.30][u];
    let (i, height) = match v {
        0 => (usize::from(u == 0 || u >= 6), 0.13),
        1 => (shade - 2, h - 0.15),
        2..=3 | 15 => (shade - 1, h - 0.07),
        14 if matches!((x, row), (10..=11, 0) | (25, 1)) => (shade - 1, h - 0.11),
        14 => (shade + 1 + usize::from(warm), h + 0.07),
        13 if matches!((x, row), (10..=12, 0) | (25..=26, 1)) => (shade + 1, h + 0.04),
        4..=7 if u == 2 && warm => (6, h + 0.05),
        9..=11 if (x + row * 3) % 13 == 3 => (shade - 1, h - 0.06),
        _ => (shade + usize::from(warm && u == 3), h),
    };
    finish(CLAY[i], height, if i >= 5 { 0.42 } else { 0.19 })
}

/// A shingle's scalloped toe overhangs the next row. Sample the preceding
/// row even across the tile boundary to keep every course eight pixels tall.
pub(super) fn slate(x: i32, y: i32) -> Px {
    const SLATE: [u32; 8] = [0x171C30, 0x212D45, 0x2F425D, 0x3B5674, 0x496E88, 0x648EA1, 0x8BB4BC, 0xBED6CD];
    let toe = |u: i32| [0, 1, 2, 3, 3, 4, 4, 4][u.min(15 - u) as usize];
    let mut row = y / 8;
    let above = toe((x + row * 8 + 8) & 15);
    let mut v = y % 8;
    if v < above {
        row = (row + 3) % 4;
        v += 8;
    }
    let across = (x + (row % 2) * 8) & 31;
    let u = across % 16;
    let foot = 7 + toe(u) - v;
    let shade = [3usize, 4, 3, 3, 4, 3, 2, 4][(row * 2 + across / 16) as usize];
    match (u, foot) {
        (0, _) | (_, 0) => finish(SLATE[0], 0.15, 0.09),
        (15, _) => finish(SLATE[1], 0.27, 0.12),
        (_, 1) if u + row == 7 => finish(SLATE[2], 0.31, 0.19),
        (_, 1) => finish(SLATE[shade + if u < 9 { 3 } else { 1 }], 0.56, 0.48),
        _ if v == above => finish(SLATE[1], 0.27, 0.16),
        (1, _) | (3..=5, 3) | (6..=8, 4) if row != 1 => finish(SLATE[shade + 1], 0.48, 0.38),
        _ if v <= above + 2 || u >= 12 => finish(SLATE[shade - 1], 0.36, 0.24),
        _ => finish(SLATE[shade], 0.44, 0.30),
    }
}

/// Rounded, water-worn stones. Distances wrap in both axes. The gap
/// between the closest two stones gives each piece its own bevel.
pub(super) fn paving(x: i32, y: i32) -> Px {
    const STONES: [(i32, i32, u32); 16] = [
        (2, 1, 0x91A6A7), (10, 4, 0x788786), (20, 2, 0xBFA891), (26, 5, 0x89919B),
        (4, 10, 0x7D8090), (13, 11, 0xB4C0B1), (21, 9, 0x64828A), (30, 13, 0xA4AEA6),
        (6, 18, 0xA5B5B2), (16, 17, 0x938C94), (22, 20, 0xCBB8A1), (28, 22, 0x82989B),
        (1, 24, 0x6B7987), (10, 26, 0xBBAC99), (17, 27, 0x719498), (24, 29, 0x9DA9A4),
    ];
    let (mut closest, mut next) = (i32::MAX, i32::MAX);
    let mut stone = (0, 0, 0);
    for (cx, cy, c) in STONES {
        let dx = ((x - cx + 16) & 31) - 16;
        let dy = ((y - cy + 16) & 31) - 16;
        let d = 2 * dx * dx + 3 * dy * dy;
        if d < closest {
            next = closest;
            closest = d;
            stone = (dx, dy, c);
        } else {
            next = next.min(d);
        }
    }
    let (dx, dy, color) = stone;
    let lit = dx + dy < 0;
    let (gain, h, polish) = match next - closest {
        0..=14 => return finish(0x41404C, 0.14, 0.06),
        15..=38 if closest > 62 => return finish(0x5D5961, 0.23, 0.10),
        15..=44 if lit => (1.20, 0.39, 0.41),
        15..=44 => (0.71, 0.33, 0.20),
        _ if matches!((dx, dy), (-2..=0, -2) | (-2, -1)) => (1.13, 0.54, 0.50),
        _ if dx + dy > 2 => (0.90, 0.46, 0.28),
        _ => (1.0, 0.52, 0.37),
    };
    Px::new(tone(hex(color), gain), h).gloss(polish)
}

/// One quarter of an encaustic tile. Four golden bells meet at a burnt
/// orange centre. Glaze pools along the dark boundaries between colours.
pub(super) fn mosaic(x: i32, y: i32) -> Px {
    const FLOWER: [&[u8; 8]; 8] = [
        b"YII....I",
        b"I..TT.IG",
        b"I.TLL.IG",
        b".TLT.IYY",
        b".TL.IYOG",
        b"...IYYOO",
        b".IIYOOII",
        b"IGGYGOIR",
    ];
    let at = |x, y| FLOWER[edge(y / 2) as usize][edge(x / 2) as usize];
    if x == 31 || y == 31 {
        return finish(0x66544B, 0.21, 0.10);
    }
    let c = match at(x, y) {
        b'Y' => 0xFFBE39, b'G' => 0xFFDE71, b'O' => 0xD56A26, b'R' => 0x9C4230,
        b'I' => 0xFFF2C8, b'T' => 0x168895, b'L' => 0x69CDC2, _ => 0x194061,
    };
    if x == 0 || y == 0 {
        return Px::new(blend(hex(c), hex(0xFFF9E5), 0.36), 0.39).gloss(0.52);
    }
    if at(x + 1, y) != at(x, y) || at(x, y + 1) != at(x, y) {
        return Px::new(tone(hex(c), 0.83), 0.40).gloss(0.67);
    }
    let flash = (x + y) % 13 < 2;
    Px::new(blend(hex(c), hex(0xFFF9E5), if flash { 0.24 } else { 0.0 }), 0.48).gloss(if flash { 0.87 } else { 0.60 })
}

/// A continuous diamond lattice with small amber cabochons at the joints.
/// The lights between them are clear enough to see through from indoors.
pub(super) fn glass(x: i32, y: i32) -> Px {
    let dx = ((x + 8) & 15) - 8;
    let dy = ((y + 8) & 15) - 8;
    let d = dx.abs() + dy.abs();
    let seam = (x - y) & 15;
    let cross = (x + y) & 15;
    match d {
        0..=2 => return finish(if dx + dy < 0 { 0xFFF3AC } else { 0xF69736 }, 0.63, 0.88).alpha(0.84),
        3 => return metal(if dx + dy < 0 { 0xE5A462 } else { 0x784038 }).alpha(0.96),
        4 => return recess(0x303645).alpha(0.91),
        _ => {}
    }
    if seam == 0 || cross == 0 {
        return finish(0x273446, 0.46, 0.43).alpha(0.94);
    }
    if cross == 15 || seam == 1 {
        return finish(if d >= 12 { 0xCC935B } else { 0x508E8B }, 0.53, 0.66).alpha(0.87);
    }
    let glint = (cross == 12 && seam < 9) || (cross == 4 && seam > 11);
    let tint = if ((x + y) / 16 + (x - y).div_euclid(16)) & 1 == 0 { 0x68CDBF } else { 0xA8D9FA };
    if glint {
        finish(0xECFFFF, 0.39, 0.95).alpha(0.53)
    } else {
        finish(tint, if d < 8 { 0.35 } else { 0.38 }, 0.90).alpha(0.24)
    }
}

/// Painted cobalt slip under a clear glaze. Fold a single octant around
/// the centre for the eight petals and let the corners form a second star
/// where four tiles meet. Keep the specular streak on just one side.
pub(super) fn azure_tile(x: i32, y: i32) -> Px {
    let edge = x.min(31 - x).min(y.min(31 - y));
    let (a, b) = (15 - x.min(31 - x), 15 - y.min(31 - y));
    let (u, v) = (a.max(b), a.min(b));
    let corner = 30 - u - v;
    let (c, h) = match (u, v) {
        _ if edge == 0 => return finish(0x263957, 0.13, 0.09),
        _ if corner <= 3 => (0xFFD269, 0.39),
        _ if corner == 4 => (0xFFFADE, 0.45),
        _ if corner == 5 => (0x1767B8, 0.40),
        (14, _) => (0x6CE4ED, 0.49),
        (13, _) => (0x1B499B, 0.34),
        (0..=1, _) => (0xFFF3AC, 0.56),
        (2, 0..=1) => (0xFAB335, 0.51),
        (2, 2) | (3, 0..=2) => (0x16387E, 0.40),
        // Ivory ridges divide alternating sky-blue and turquoise petals.
        (4..=11, _) if v == (11 - u).min(3) => (0xECFFFF, 0.51),
        (4..=10, _) if v < (11 - u).min(3) => match v {
            0 => (0x67E8EC, 0.54),
            1 => (0x179DD0, 0.46),
            _ => (0x1B68B5, 0.42),
        },
        _ if (8..=16).contains(&(u + v)) && u - v <= 2 => {
            if u + v >= 15 || u - v == 2 {
                (0xB9F5FA, 0.48)
            } else if u == v {
                (0x30CDD1, 0.50)
            } else {
                (0x0972B4, 0.43)
            }
        }
        (10, 5) | (11, 4..=6) | (12, 5) => (0xFCE397, 0.48),
        (11 | 12, 9..=12) => (0x198CC2, 0.42),
        _ if (u + v) % 4 == 0 => (0x194DAF, 0.39),
        _ => (0x143B94, 0.37),
    };
    let glaze = if matches!(x + y, 9 | 10 | 16) { blend(hex(c), hex(0xCCFCFF), 0.21) } else { hex(c) };
    Px::new(glaze, h).gloss(0.82)
}

/// Staggered split rosestone with pale lime pointing. The warm and cool
/// beds run through each individual brick and stop short of the joints.
pub(super) fn rose_brick(x: i32, y: i32) -> Px {
    const ROSE: [u32; 8] = [0x743446, 0x914051, 0xA8515B, 0xBF6268, 0xD57A78, 0xE99487, 0xF9B8A0, 0xFFDABC];
    let row = y / 8;
    let across = (x + (row & 1) * 8) % 32;
    let (u, v) = (across % 16, y % 8);
    let stone = (row * 2 + across / 16) as usize;
    let base = [4, 3, 4, 5, 3, 4, 5, 4][stone];
    let vein = (u + 3 * stone as i32) % 16;
    let (shade, h) = match (u, v) {
        (0, _) | (_, 0) => return finish(if (x + y) % 5 == 0 { 0xC29387 } else { 0xD8B19D }, 0.17, 0.05),
        (1, 1) | (15, 7) | (1, 7) => (base - 2, 0.23),
        (15, _) | (_, 7) => (base - 2, 0.29),
        (1..=2, 2) | (1, _) | (_, 1) => (base + 1, 0.47),
        _ if matches!((vein, v), (4..=8, 3) | (2..=4, 4) | (9..=11, 2)) => (base + 1, 0.48),
        _ if matches!((vein, v), (4..=5, 5) | (12, 3)) => (base - 2, 0.34),
        _ if v == 6 || (vein > 8 && v == 5) => (base - 1, 0.40),
        _ => (base, 0.44),
    };
    finish(ROSE[shade], h, 0.15)
}
