//! Coachwork and instrument tiles. The first eight surfaces are neutral
//! inks, multiplied by the colour of the part in the actor pass. Relief
//! follows the same pixel boundaries as the paint, including screw heads,
//! chamfered lips, individual tyre lugs and the backs of the radiator slats.

use super::{Art, Px, Skin, hex};

fn metal(l: u32, h: f32, gloss: f32) -> Px {
    let c = l as f32 / 255.0;
    Px::new([c * 0.99, c, (c * 1.018).min(1.0)], h).gloss(gloss)
}

fn ink(c: u32, h: f32, gloss: f32) -> Px {
    Px::new(hex(c), h).gloss(gloss)
}

fn clear() -> Px {
    Px::new([0.0; 3], 0.0).alpha(0.0)
}

fn grain(x: i32, y: i32) -> u32 {
    ((x * 269 + y * 383 + x * y * 113) as u32).wrapping_mul(0x9E37_79B9) >> 29
}

/// The cut edge of a framed panel: a dark shut line, a chamfer that catches
/// the light from the upper left, and a soft return to the face.
fn lip(x: i32, y: i32, gloss: f32) -> Option<Px> {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let (near, far) = if b <= a { (y < 16, b) } else { (x < 16, a) };
    match (far, near) {
        (0, _) => Some(metal(118, 0.05, 0.16)),
        (1, true) => Some(metal(255, 0.3, gloss)),
        (1, false) => Some(metal(183, 0.2, gloss)),
        (2, true) => Some(metal(246, 0.26, gloss)),
        (2, false) => Some(metal(217, 0.22, gloss)),
        _ => None,
    }
}

// The framed skins keep eight texels of rim. Everything in the middle
// repeats every sixteen, so a seam there would show up as a stray line.

/// Clear coat. Two soft reflections cross each panel at a shallow angle,
/// with no marks small enough to be taken for a chip or a missing pixel.
fn enamel(x: i32, y: i32) -> Px {
    if let Some(edge) = lip(x, y, 0.72) {
        return edge;
    }
    let shine = match (x + 2 * y).rem_euclid(16) {
        0..=2 => 7,
        3 | 15 => 4,
        8..=10 => 0,
        _ => 2,
    };
    metal(238 + shine, 0.235, 0.66)
}

/// Stressed aircraft skin. Flush rivets follow every edge at one pitch and
/// the field between them stays clear for the livery and the roundels.
fn airframe(x: i32, y: i32) -> Px {
    if let Some(edge) = lip(x, y, 0.55) {
        return edge;
    }
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let pitch = if b == 4 && a >= 4 { x } else if a == 4 { y } else { 1 };
    if pitch.rem_euclid(4) == 0 {
        return metal(206, 0.17, 0.6);
    }
    let sheet = if (x.div_euclid(2) + y.div_euclid(4)).rem_euclid(4) == 0 { 0 } else { 4 };
    metal(236 + sheet, 0.235, 0.48)
}

/// Milled alloy: a cap screw in each corner and fine passes of the cutter.
fn machined(x: i32, y: i32) -> Px {
    if let Some(edge) = lip(x, y, 0.8) {
        return edge;
    }
    let corner = |v: i32| if v < 16 { v - 4 } else { v - 26 };
    let (u, v) = (corner(x), corner(y));
    if (0..2).contains(&u) && (0..2).contains(&v) {
        return match (u, v) {
            (0, 0) => metal(255, 0.38, 0.84),
            (1, 1) => metal(132, 0.17, 0.3),
            _ => metal(194, 0.3, 0.6),
        };
    }
    let pass = [6, 2, 4, 0, 5, 3, 6, 1][y.rem_euclid(8) as usize];
    metal(208 + 3 * pass, 0.225 + 0.002 * pass as f32, 0.73)
}

fn tread(x: i32, y: i32) -> Px {
    let u = x.min(31 - x);
    let lug = (y + u / 2) % 8;
    if matches!(u, 0 | 7 | 8 | 15) || lug >= 6 {
        return metal(93, 0.035, 0.01);
    }
    if lug == 0 || u == 1 {
        return metal(243, 0.37, 0.11);
    }
    if u == 6 || (lug == 3 && u > 9) {
        return metal(138, 0.165, 0.05);
    }
    metal(197 + grain(x, y), 0.32, 0.075)
}

fn upholstery(x: i32, y: i32) -> Px {
    let (a, b) = ((x + y) % 16, (x + 32 - y) % 16);
    if a == 0 || b == 0 {
        return metal(133, 0.04, 0.06);
    }
    if (a == 2 || b == 2) && (x / 2) % 2 == 0 {
        return metal(251, 0.24, 0.16);
    }
    let high = a.min(16 - a).min(b.min(16 - b));
    metal(183 + 7 * high as u32 + grain(x, y), 0.12 + 0.026 * high as f32, 0.19)
}

fn canopy(x: i32, y: i32) -> Px {
    let rim = x.min(31 - x).min(y.min(31 - y));
    if rim == 0 {
        return ink(0x475873, 0.27, 0.37);
    }
    if rim == 1 {
        return ink(if y < 16 { 0x91CBE2 } else { 0x6393B5 }, 0.36, 0.86);
    }
    if y <= 3 || y >= 28 {
        return ink(if y <= 3 { 0x6098BA } else { 0x507D9D }, 0.2, 0.8);
    }
    // Keep a two-texel gap between each reflection and its shorter echo
    // so the stripes stay separate on low panes. Leave the visor clear.
    match x + y {
        10..=12 if y <= 6 => ink(0x9FD9F3, 0.19, 0.9),
        10..=11 if y <= 9 => ink(0x72B6D8, 0.19, 0.83),
        15..=16 if (8..=11).contains(&y) => ink(0x5084A6, 0.19, 0.76),
        40..=42 if y <= 15 => ink(0x84C3E5, 0.19, 0.86),
        41..=42 if y <= 19 => ink(0x609FC5, 0.19, 0.8),
        45..=46 if y <= 19 => ink(0x5084A6, 0.19, 0.76),
        _ => clear(),
    }
}

fn display(x: i32, y: i32) -> Px {
    let rim = x.min(31 - x).min(y.min(31 - y));
    if rim == 0 {
        return ink(0x18202F, 0.13, 0.17);
    }
    if rim == 1 {
        return ink(0x617186, 0.36, 0.5);
    }
    if rim == 2 {
        return ink(0x243349, 0.25, 0.22);
    }
    let led = |c| ink(c, 0.17, 0.61).glow(0.45);
    let dx = x - 15;
    let dy = y - 13;
    let r = dx * dx + dy * dy;
    if (24..=27).contains(&y) && x % 4 < 3 && (5..27).contains(&x) {
        return led(match x {
            5..=11 => 0xFF9256,
            12..=20 => 0xFFE9A7,
            _ => 0x61E5FF,
        });
    }
    if dy == -1 && dx.abs() < 5 || dx == 0 && (-3..=2).contains(&dy) {
        return led(0xFFF793);
    }
    if (69..=85).contains(&r) || (28..=35).contains(&r) {
        return led(0x67E5DB);
    }
    if (x + 3 * y) % 8 == 3 && r < 66 {
        return led(0x278FA5);
    }
    if (x == 5 || x == 26) && y % 3 == 2 {
        return led(0xABDFFF);
    }
    ink(if y % 2 == 0 { 0x153044 } else { 0x1B435C }, 0.16, 0.57)
}

fn roundel(x: i32, y: i32) -> Px {
    // Folded wings around a four-point star. Keep the centre line bright
    // and repeat the outline under each feather for a stamped badge.
    let a = if x < 16 { 15 - x } else { x - 16 };
    let b = (y - 15).abs();
    if a + b < 5 || (a <= 1 && b <= 7) || (b <= 1 && a <= 6) {
        return ink(if a + b < 3 { 0xFFF1A9 } else { 0xFFFDF0 }, 0.32, 0.64);
    }
    if a * a + b * b <= 9 * 9 {
        return ink(if a * a + b * b >= 7 * 7 { 0x91E6FF } else { 0x214881 }, 0.26, 0.55);
    }
    if (10..22).contains(&y) && a < 16 - ((y - 10) / 4) * 2 {
        return ink(
            match (y - 10) % 4 {
                0 => 0xF9FFFF,
                1..=2 => 0xBCE7FF,
                _ => 0x1D3253,
            },
            0.26,
            0.56,
        );
    }
    clear()
}

pub(super) fn paint(s: Skin) -> Art {
    let relief = match s {
        Skin::Tread | Skin::Radiator => 0.64,
        Skin::Canopy | Skin::Enamel => 0.17,
        _ => 0.32,
    };
    Art::fill(relief, |u, v| {
        let (x, y) = ((u * 32.0) as i32, (v * 32.0) as i32);
        match s {
            Skin::Enamel => enamel(x, y),
            Skin::Airframe => airframe(x, y),
            Skin::Machined => machined(x, y),
            Skin::Carbon => {
                let b = ((x / 2 + y / 2) % 4) < 2;
                let strand = if b { y } else { x };
                let k = if b { 206 } else { 182 };
                metal(
                    k + (strand % 2) as u32 * 18 + grain(x, y),
                    if b { 0.20 } else { 0.15 },
                    0.21,
                )
            }
            Skin::Tread => tread(x, y),
            Skin::Radiator => match (x % 16, y % 4) {
                (0, _) => metal(162, 0.31, 0.34),
                (1, _) | (_, 0) => metal(255, 0.39, 0.68),
                (_, 1) => metal(184, 0.28, 0.48),
                (_, 2) => metal(109, 0.12, 0.14),
                _ => metal(54, 0.02, 0.04),
            },
            Skin::Upholstery => upholstery(x, y),
            Skin::Canopy => canopy(x, y),
            Skin::Lens => {
                let k = [166, 203, 239, 255][(x % 4) as usize];
                metal(
                    if y % 4 == 0 { k * 3 / 4 } else { k },
                    0.12 + (x % 4) as f32 * 0.05,
                    0.87,
                )
            }
            Skin::Console => display(x, y),
            Skin::Chevron => {
                if (x + y) % 16 < 8 {
                    ink(0xFFC856, 0.21, 0.51)
                } else {
                    ink(0x252A38, 0.14, 0.34)
                }
            }
            Skin::Roundel => roundel(x, y),
            _ => unreachable!("only motor surfaces reach this painter"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn built_panels_are_distinct_and_masks_keep_their_centres_open() {
        let mut distinct = HashSet::new();
        for skin in Skin::ALL.iter().copied().skip(Skin::Enamel as usize) {
            let art = paint(skin);
            let coverage = art.alpha.iter().filter(|&&a| a == 1.0).count();
            assert!(art.rgb.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            assert!(art.height.iter().any(|&v| v != art.height[0]), "{skin:?} is flat");
            assert!(distinct.insert(art.bake().0), "{skin:?} duplicates another material");
            match skin {
                Skin::Canopy => {
                    assert!(coverage > 200 && coverage < 750);
                    assert_eq!(art.alpha[16 * 32 + 16], 0.0);
                }
                Skin::Roundel => {
                    assert_eq!(art.alpha[0], 0.0);
                    assert_eq!(art.alpha[16 * 32 + 16], 1.0);
                }
                _ => assert_eq!(coverage, 1024),
            }
        }
        assert_eq!(distinct.len(), 12);
    }
}
