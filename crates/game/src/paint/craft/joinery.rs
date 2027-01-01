//! Fitted wood, woven plant fibre and interior fittings.

use super::*;

const WALNUT: [u32; 7] = [0x49332D, 0x5D4034, 0x704D3A, 0x805941, 0x906749, 0xA47A56, 0xB68C64];

// Run the grain along the second coordinate so it can also follow rails
// and diagonal braces. The stripe doubles back around a single pin knot.
fn timber(x: i32, y: i32, shade: usize) -> Px {
    let drift = [0, 0, 1, 1, 1, 2, 2, 3, 3, 3, 2, 1, 1, 0, 0, 0][(y as usize & 31) / 2];
    let u = (x + drift) & 31;
    match (u, y & 31) {
        (13..=14, 14..=16) | (14, 17..=18) => finish(WALNUT[shade - 2], 0.365, 0.07),
        (11..=12, 12..=21) | (13, 19..=24) | (22..=23, 3..=12) | (6, 24..=31) => finish(WALNUT[shade - 1], 0.395, 0.08),
        (15..=16, 11..=20) | (7..=8, 2..=10) | (25..=26, 21..=28) => finish(WALNUT[shade + 1], 0.46, 0.14),
        _ => finish(WALNUT[shade], 0.43, 0.105),
    }
}

/// Mortised joints with two oak pegs. Continue the side stiles past
/// the ends of the rails so the corner reads on adjoining blocks.
fn border(x: i32, y: i32) -> Option<Px> {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    Some(match (a, b) {
        (1..=2, 1..=2) if (x < 16) == (y < 16) => finish(OAK[3], 0.46, 0.11),
        (0..=3, _) if x == 31 => finish(WALNUT[1], 0.355, 0.07),
        (3, 0..=3) => finish(WALNUT[1], 0.375, 0.075),
        (0..=3, _) => timber(x + 6, y, 2),
        (_, 0..=3) if y == 31 => finish(WALNUT[1], 0.37, 0.075),
        (_, 0..=3) => timber(y + 17, x, 3),
        _ => return None,
    })
}

pub(super) fn frame(x: i32, y: i32) -> Px {
    if let Some(px) = border(x, y) {
        return px;
    }
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    if a == 15 && b == 15 {
        return finish(OAK[4], 0.50, 0.15);
    }
    // A lap joint at the centre, with one continuous brace above it.
    let rising = x + y - 31;
    let d = if rising.abs() <= 2 { rising } else { y - x };
    match d {
        -2 if (6..=13).contains(&x) || x >= 21 => finish(WALNUT[4], 0.455, 0.125),
        -2..=1 => timber(d + 7, x, if rising.abs() <= 2 { 3 } else { 2 }),
        2 => finish(WALNUT[1], 0.35, 0.075),
        _ if a.min(b) == 4 || d.abs() == 3 => finish(0xB39A7B, 0.31, 0.035),
        _ => finishes::plaster(x, y),
    }
}

pub(super) fn panel(x: i32, y: i32) -> Px {
    if let Some(px) = border(x, y) {
        return px;
    }
    match (x, y) {
        (_, 4) | (4 | 27, _) => finish(WALNUT[1], 0.305, 0.07),
        (12 | 20, _) => finish(WALNUT[2], 0.36, 0.085),
        (13, 7..=16) | (21, 17..=24) | (7..=18, 27) => finish(WALNUT[5], 0.455, 0.155),
        _ => timber(x, y, if (13..20).contains(&x) { 4 } else { 3 }),
    }
}

/// Fold two straps around the beam. A little verdigris has collected
/// against the lower rivet, leaving the worn centre of the strap bright.
pub(super) fn beam(x: i32, y: i32) -> Px {
    let a = x.min(31 - x);
    match (x, y) {
        (5..=6 | 25..=26, 4..=5 | 26..=27) => finish(BRASS[if y == 4 || y == 26 { 4 } else { 2 }], 0.56, 0.44),
        (22..=24, 28) => finish(0x486454, 0.45, 0.115),
        (20..=24, 27 | 28) | (23..=24, 26) => finish(0x688471, 0.485, 0.14),
        (3..=10, 3) | (12..=19, 25) => finish(0xCE935F, 0.525, 0.39),
        (_, 2 | 24) => finish(WALNUT[2], 0.37, 0.085),
        (_, 7 | 29) => finish(WALNUT[0], 0.315, 0.065),
        (_, 6 | 28) => finish(0x8B523C, 0.46, 0.205),
        (_, 3..=5 | 25..=27) => {
            let c = if a < 4 { 0x955A40 } else if a < 9 { 0xB3764C } else { 0xA36747 };
            finish(c, 0.49, 0.31)
        }
        (0..=2 | 29..=31, _) => finish(WALNUT[2], 0.37, 0.08),
        (3, 10..=19) | (17..=18, 8..=13) => finish(WALNUT[4], 0.45, 0.135),
        _ => timber(x, y, if (16..=21).contains(&x) { 4 } else { 3 }),
    }
}

pub(super) fn end_grain(x: i32, y: i32) -> Px {
    let edge = x.min(31 - x).min(y.min(31 - y));
    let (a, b) = ((x - 13).abs(), (y - 17).abs());
    let ring = a.max(b) + a.min(b) / 3 + i32::from(y < 10 && x > 12);
    match (x, y) {
        // A drying split from the outer corner towards the pith.
        (23, 0..=4) | (22, 4..=7) | (21, 7..=9) | (18..=20, 10) | (18, 11..=13) => finish(WALNUT[1], 0.31, 0.07),
        (19..=21, 11) => finish(WALNUT[5], 0.46, 0.105),
        _ if edge == 0 => finish(WALNUT[2], 0.365, 0.07),
        _ if ring <= 1 => finish(WALNUT[1], 0.345, 0.085),
        _ if ring == 4 || ring == 9 && y >= 12 || ring == 13 && x >= 9 => finish(WALNUT[3], 0.395, 0.085),
        _ if ring == 6 && y < 16 || ring == 10 && x < 15 || (14..=15).contains(&ring) && x >= 16 => finish(WALNUT[5], 0.455, 0.11),
        _ => finish(WALNUT[4], 0.43, 0.10),
    }
}

/// Four diagonal cells form each strip of parquet. The end grain butts
/// against the side of the next board. The two cuts take the wax differently.
pub(super) fn parquet(x: i32, y: i32) -> Px {
    let (a, b) = ((x + y) & 63, (y - x) & 63);
    let cell = (a / 8 + b / 8) & 7;
    let (along, across) = if cell < 4 { (a, b) } else { (b, a) };
    let (u, v) = ((cell % 4) * 8 + along % 8, across % 8);
    let shade = if cell < 4 { [5, 4, 4, 5] } else { [3, 3, 4, 3] }[(across / 8 % 4) as usize];
    match (u, v) {
        (0..=1, _) => finish(WALNUT[2], 0.365, 0.115),
        (_, 0) => finish(WALNUT[shade - 1], 0.39, 0.145),
        (6..=15, 3..=4) | (16..=21, 4..=5) if shade == 5 => finish(WALNUT[4], 0.425, 0.205),
        (8..=15, 5..=6) if shade == 3 => finish(WALNUT[4], 0.465, 0.24),
        _ => finish(WALNUT[shade], 0.44, if cell < 4 { 0.23 } else { 0.165 }),
    }
}

/// Two over, two under, stepping one bundle across on each row.
/// A split or kink follows the reed through the full length of a bend.
pub(super) fn rushes(x: i32, y: i32) -> Px {
    const RUSH: [u32; 6] = [0x685736, 0x79653F, 0x887749, 0x998956, 0xA99862, 0xBCAD77];
    let pass = (x / 8 + y / 8) % 4;
    let (across, along, shade) = if pass < 2 { (x, y, 4) } else { (y, x, 3) };
    let (u, v) = (across % 8, along % 8 + (pass % 2) * 8);
    let fold = [2, 4, 3, 5][across as usize / 8];
    match (u, v) {
        (0..=2, 15) => finish(RUSH[1], 0.32, 0.04),
        (_, 15) => finish(RUSH[2], 0.355, 0.045),
        (_, 0..=1 | 14) | (7, 5..=12) => finish(RUSH[shade - 1], 0.39, 0.055),
        (_, 4..=11) if u == fold => finish(RUSH[shade + 1], 0.49, 0.085),
        (_, 2..=7) if u == fold + 1 => finish(RUSH[shade - 1], 0.42, 0.06),
        _ => finish(RUSH[shade], 0.465, 0.065),
    }
}

/// Amber paper under a clipped walnut grille. The four short diagonal
/// ribs screen the edges of the light, leaving its centre unobstructed.
pub(super) fn wicklight(x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let (rim, corner) = (a.min(b), a + b);
    match (rim, corner) {
        (0, _) => finish(WALNUT[1], 0.37, 0.075),
        (2..=3, _) if a.max(b) <= 3 => finish(BRASS[3], 0.51, 0.34),
        (1..=3, _) | (_, ..=9) => timber(a, b, 2),
        (4, _) | (_, 10) => finish(BRASS[if x + y < 31 { 3 } else { 2 }], 0.48, 0.28),
        (5, _) | (_, 11) => finish(WALNUT[1], 0.35, 0.085),
        (_, 18..=19) => finish(WALNUT[3], 0.46, 0.115),
        _ => {
            let (c, glow) = match (rim, corner) {
                (6, _) | (_, 12) => (0xB46436, 0.24),
                (7..=8, _) | (_, ..=17) => (0xD98A40, 0.44),
                (_, 20..=23) => (0xE2A04C, 0.625),
                (_, 24..=26) => (0xEAB963, 0.805),
                _ => (0xF5D891, 0.96),
            };
            finish(c, 0.385, 0.045).glow(glow)
        }
    }
}

/// Uneven rows of cloth and leather spines. Leave space above the two
/// folios laid flat. Only the treasured volumes have gilt labels.
pub(super) fn books(x: i32, y: i32) -> Px {
    const CLOTH: [[u32; 3]; 7] = [
        [0x703D33, 0x9D503E, 0xAD6449],
        [0x374C47, 0x50736B, 0x66877C],
        [0x875832, 0xB87B3F, 0xC59455],
        [0x3B4053, 0x536076, 0x697386],
        [0x4C5037, 0x777947, 0x898B55],
        [0x603842, 0x844956, 0x9D6066],
        [0x785E44, 0x9E8158, 0xB4986D],
    ];
    let v = y % 16;
    match (x, v) {
        (_, 0) => return finish(WALNUT[4], 0.49, 0.145),
        (_, 1) => return timber(y, x, 3),
        (0..=2 | 29..=31, _) => return timber(x, y, 2),
        (_, 2) => return recess(WALNUT[0]),
        _ => {}
    }
    let empty = recess(0x392D2C);
    if x >= 18 && y >= 16 {
        return match (x, v) {
            (19..=27, 12 | 15) | (27, 13..=14) => finish(CLOTH[0][1], 0.44, 0.12),
            (20..=26, 13..=14) => ink(if v == 13 { 0xA98C61 } else { 0xC8AB76 }),
            (18..=25, 9 | 11) => finish(CLOTH[1][1], 0.43, 0.12),
            (18..=24, 10) => ink(0xB49A70),
            _ => empty,
        };
    }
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
    if v < top || u < 0 || u >= width {
        return empty;
    }
    let shade = if v == top || u == width - 1 { 0 } else if u == 0 { 2 } else { 1 };
    match (cloth, u, v) {
        (0, 1..=3, 7..=8) | (5, 0..=2, 6) if width >= 4 => finish(0xC9A265, 0.45, 0.285),
        (0 | 3, 0..=3, 13) | (1, 0..=2, 7) => finish(0xAD854D, 0.445, 0.21),
        (4, 1..=2, 8..=10) if y >= 16 => finish(0x564835, 0.41, 0.095),
        _ => finish(CLOTH[cloth][shade], if shade == 0 { 0.36 } else { 0.435 }, 0.08),
    }
}
