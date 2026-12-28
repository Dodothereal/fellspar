//! Fitted wood, woven plant fibre and interior fittings.

use super::super::brush::tone;
use super::*;

const WALNUT: [u32; 7] = [0x2F1E29, 0x4F2C2B, 0x703D2E, 0x935333, 0xB97240, 0xD99958, 0xF5C17C];

// Broad earlywood in uneven bands interrupted by narrow dark pin knots.
// The grain runs in the second coordinate, including on diagonal braces.
fn timber(x: i32, y: i32, shade: usize) -> Px {
    let drift = [0, 0, 0, 1, 1, 2, 1, 1, 0, 0, 0, -1, -1, -1, 0, 0][(y as usize & 31) / 2];
    let u = (x + drift) & 15;
    match (u, y & 31) {
        (8, 8..=11) | (13, 23..=25) => finish(WALNUT[shade - 2], 0.32, 0.13),
        (0 | 7, 2..=18) | (3 | 12, 14..=28) => finish(WALNUT[shade - 1], 0.41, 0.16),
        (1, 4..=12) | (9, 8..=14) | (4 | 14, 21..=30) => finish(WALNUT[shade + 1], 0.52, 0.26),
        _ => finish(WALNUT[shade], 0.47, 0.19),
    }
}

/// Side stiles, mortised rails and the same small pegs on both panels.
fn border(x: i32, y: i32) -> Option<Px> {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    Some(match (a, b) {
        (1..=2, 1..=2) => stud(&OAK, x + 1, y + 1),
        (0, _) | (4, _) | (_, 0 | 4) => recess(WALNUT[0]),
        (1 | 3, _) => finish(WALNUT[if x == 1 || x == 28 { 4 } else { 1 }], 0.47, 0.23),
        (2, _) => timber(x, y, 3),
        (_, 1..=3) if y == 1 || y == 28 => finish(WALNUT[4], 0.51, 0.23),
        (_, 1..=3) => timber(y, x, 2),
        _ => return None,
    })
}

pub(super) fn frame(x: i32, y: i32) -> Px {
    if let Some(px) = border(x, y) {
        return px;
    }
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    if a == 15 && b == 15 {
        return stud(&OAK, x + 1, y + 1);
    }
    // A lap joint at the centre, with one continuous brace above it.
    let d = if (x + y - 31).abs() <= 3 { x + y - 31 } else { y - x };
    match d {
        -3 | 3 => recess(WALNUT[0]),
        -2 => finish(WALNUT[4], 0.50, 0.26),
        -1..=1 => timber(d + 4, x, if x + y > 34 { 2 } else { 3 }),
        2 => finish(WALNUT[1], 0.37, 0.13),
        _ if a.min(b) == 5 || d.abs() == 4 => finish(0xB28763, 0.26, 0.06),
        _ => finishes::plaster(x, y),
    }
}

pub(super) fn panel(x: i32, y: i32) -> Px {
    if let Some(px) = border(x, y) {
        return px;
    }
    match (x, y) {
        (_, 5) | (11 | 20, _) => recess(WALNUT[1]),
        (_, 26) | (5 | 12 | 21, _) => finish(WALNUT[5], 0.43, 0.25),
        _ => timber(x, y, if (12..20).contains(&x) { 4 } else { 3 }),
    }
}

/// Two forged copper bands. Offset the rivets from the little patches
/// of verdigris around their sockets.
pub(super) fn beam(x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    if (5..=6).contains(&a) && (4..=5).contains(&b) {
        return stud(&BRASS, x + 1, y);
    }
    match b {
        2 | 7 => recess(WALNUT[0]),
        3..=6 if matches!((x, y), (9..=12, 6) | (11..=14, 5) | (21..=24, 27) | (20..=21, 28)) => finish(0x539080, 0.50, 0.30),
        3..=6 if y == 3 || y == 25 => metal(if a < 11 { 0xFFBD77 } else { 0xED8E56 }),
        3..=6 if y == 6 || y == 28 => metal(0x8B3E2C),
        3..=6 => metal(if (x + y) % 13 < 4 { 0xD87543 } else { 0xB85337 }),
        _ if a == 0 => recess(WALNUT[1]),
        _ if x == 1 || x == 4 || x == 28 => finish(WALNUT[5], 0.46, 0.28),
        _ if a <= 3 || x == 27 => timber(x, y, 2),
        _ => timber(x, y, if (10..=18).contains(&x) { 4 } else { 3 }),
    }
}

pub(super) fn end_grain(x: i32, y: i32) -> Px {
    let edge = x.min(31 - x).min(y.min(31 - y));
    if edge < 2 {
        return finish(WALNUT[if edge == 0 { 1 } else { 4 }], 0.31, 0.16);
    }
    let (a, b) = ((x - 14).abs(), (y - 16).abs());
    let ring = a.max(b) + a.min(b) / 3 + i32::from(y < 10 && x > 12);
    if matches!((x, y), (18..=21, 11) | (21, 7..=10) | (22, 3..=7) | (2..=6, 20) | (7..=8, 19)) {
        return recess(WALNUT[1]);
    }
    match ring {
        0..=1 => finish(WALNUT[2], 0.38, 0.19),
        3 | 7 | 10 | 14 => finish(WALNUT[3], 0.40, 0.17),
        4 | 8 | 11 | 15 => finish(WALNUT[5], 0.50, 0.25),
        _ => finish(WALNUT[4], 0.45, 0.21),
    }
}

/// Rotate the floor lattice 45 degrees. Four cells along each diagonal
/// make a board, then the short end butts into the following board's side.
pub(super) fn parquet(x: i32, y: i32) -> Px {
    let (a, b) = ((x + y) & 63, (y - x) & 63);
    let cell = (a / 8 + b / 8) & 7;
    let (along, across) = if cell < 4 { (a, b) } else { (b, a) };
    let (u, v) = ((cell % 4) * 8 + along % 8, across % 8);
    let i = 3 + usize::from(cell < 4) + (across / 8 % 2) as usize;
    match (u, v) {
        (0, _) | (_, 0) => finish(WALNUT[1], 0.29, 0.15),
        (1, _) | (_, 1) => finish(WALNUT[i + 1], 0.43, 0.52),
        (31, _) | (_, 7) => finish(WALNUT[i - 1], 0.39, 0.26),
        (4..=18, 3) | (19..=24, 4) => finish(WALNUT[i - 1], 0.44, 0.31),
        (10..=14, 4) | (22..=27, 5) => finish(WALNUT[i + 1], 0.53, 0.56),
        _ => finish(WALNUT[i], 0.49, 0.43),
    }
}

/// Loose strands catch the light as each bundle passes over its neighbour.
pub(super) fn rushes(x: i32, y: i32) -> Px {
    const RUSH: [u32; 7] = [0x53422B, 0x786130, 0x968239, 0xB4A34E, 0xCEC066, 0xE2D984, 0xFFF2AB];
    let upright = (x / 8 + y / 8) % 2 == 0;
    let (u, v) = if upright { (x % 8, y % 8) } else { (y % 8, x % 8) };
    let crown = v.min(7 - v);
    let strand = [1usize, 3, 2, 3, 3, 2, 3, 2][u as usize];
    let hue = usize::from(upright) + usize::from(crown >= 2);
    let i = match (u, v) {
        (0, 0 | 7) => 0,
        (1 | 4 | 6, 2..=4) => strand + hue + 1,
        (_, 0 | 7) => strand - 1,
        _ => strand + hue,
    };
    finish(RUSH[i], 0.18 + 0.065 * (crown as f32 + strand as f32), 0.12)
}

/// Paper panes behind a chamfered wooden grille. Only the paper glows.
pub(super) fn wicklight(x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let (rim, corner) = (a.min(b), a + b);
    match (rim, corner) {
        (0, _) => recess(WALNUT[0]),
        (1, _) => finish(WALNUT[if x == 1 || y == 1 { 4 } else { 2 }], 0.54, 0.31),
        (2..=3, _) if a.max(b) <= 3 => stud(&BRASS, x, y),
        (2..=3, _) | (_, ..=9) => timber(a, b, 2),
        (4, _) | (_, 10) => metal(BRASS[3]),
        (5, _) | (_, 11) => recess(WALNUT[1]),
        _ if a == 8 || b == 8 || corner == 19 => finish(WALNUT[2], 0.55, 0.21),
        _ => {
            let (c, glow) = match (rim, corner) {
                (6, _) | (_, 12) => (0xDA6730, 0.31),
                (7..=9, _) | (_, ..=21) => (0xFF9B38, 0.59),
                (_, 22..=25) => (0xFFD05B, 0.80),
                (_, 26..=28) => (0xFFEC9D, 0.92),
                _ => (0xFFFACC, 1.0),
            };
            finish(c, 0.34, 0.08).glow(glow)
        }
    }
}

/// Cloth-bound books of uneven heights, gilt spine labels and two large
/// folios laid flat. Each row leaves a little darkness above the books.
pub(super) fn books(x: i32, y: i32) -> Px {
    const CLOTH: [u32; 7] = [0xB94A3F, 0x368C89, 0xCC8738, 0x57649E, 0x8E9C4F, 0xA45465, 0xE0BF82];
    let v = y % 16;
    match (x, v) {
        (_, 0) => return finish(WALNUT[5], 0.54, 0.29),
        (_, 1) => return workshop::sawn(x, y, 2),
        (_, 2) | (0 | 31, _) => return recess(WALNUT[0]),
        (1..=2 | 29..=30, _) => return workshop::sawn(y, x, 3),
        _ => {}
    }
    if x >= 18 && y >= 16 {
        return match (x, v) {
            (19..=27, 12 | 15) => finish(CLOTH[0], 0.46, 0.17),
            (20..=27, 13..=14) => ink(if v == 13 { 0xD9AA72 } else { 0xFFE2A3 }),
            (18..=25, 9 | 11) => finish(CLOTH[1], 0.43, 0.22),
            (18..=24, 10) => ink(0xE5C38C),
            _ => recess(0x261B29),
        };
    }
    // Position, top, width and cloth colour of each spine. The two slim
    // volumes on the right lean against the side of the case.
    let lean = (15 - v) / 5;
    let (left, top, width, cloth) = match (y / 16, x) {
        (0, 3..=7) => (3, 5, 5, 0),
        (0, 8..=10) => (8, 6, 3, 2),
        (0, 11..=14) => (11, 4, 4, 1),
        (0, 15..=19) => (15, 7, 5, 3),
        (0, _) if x < 25 + lean => (20 + lean, 6, 5, 4),
        (0, _) => (25 + lean, 5, 3, 5),
        (_, 3..=5) => (3, 7, 3, 1),
        (_, 6..=10) => (6, 5, 5, 4),
        (_, 11..=14) => (11, 4, 4, 5),
        _ => (15, 6, 3, 6),
    };
    let u = x - left;
    if v < top || u < 0 || u >= width - 1 {
        return recess(0x261B29);
    }
    if (v == top + 2 && cloth != 4) || (v == 14 && width >= 4) || (v == 12 && cloth == 0) {
        return finish(if u == 0 { 0xFFE39A } else { 0xDF9A49 }, 0.53, 0.58);
    }
    let shadow = u == width - 2 || v == top;
    let light = if shadow { 0.66 } else if u == 0 { 1.23 } else { 1.0 };
    Px::new(tone(hex(CLOTH[cloth]), light), if shadow { 0.35 } else { 0.45 }).gloss(0.13)
}
