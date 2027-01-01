//! Coachwork and instrument tiles. The first eight surfaces are neutral
//! inks, multiplied by the colour of the part in the actor pass. Relief
//! follows the same pixel boundaries as the paint, including screw heads,
//! pressed lips, individual tyre lugs and the backs of the radiator slats.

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

fn screw(x: i32, y: i32) -> Px {
    match (x, y) {
        (0, 0) => metal(124, 0.17, 0.29),
        (1, 0) | (0, 1) => metal(255, 0.37, 0.82),
        _ => metal(173, 0.31, 0.53),
    }
}

/// Clear coat on stamped panels. Two different bevels prevent the wide
/// bonnet from reading as a flat screen even when the sun is behind it.
fn enamel(x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let sparkle = grain(x / 2, y / 2);
    match (a, b) {
        (_, 0) | (0, _) => metal(173, 0.09, 0.21),
        (1, _) | (_, 1) if x < 30 && y < 30 => metal(255, 0.25, 0.68),
        (1, _) | (_, 1) => metal(218, 0.18, 0.56),
        (3..=4, 3..=4) => screw(x % 2, y % 2),
        (_, 5) if (8..24).contains(&x) => metal(255, 0.23, 0.78),
        _ => {
            let shine = match (2 * x + y) % 46 {
                5..=7 | 10..=18 => 8,
                36..=44 => 0,
                _ => 4,
            };
            metal(237 + shine + sparkle, 0.215, 0.62)
        }
    }
}

/// Overlapping aircraft skins, offset flush fasteners and a small recessed
/// inspection door with two catches. Small details share a restrained value
/// range so the livery and silhouette still read on a distant plane.
fn airframe(x: i32, y: i32) -> Px {
    let row = y % 16;
    let u = (x + (y / 16) * 13) % 32;
    if row == 0 || u == 0 {
        return metal(136, 0.08, 0.16);
    }
    if row == 1 || u == 1 {
        return metal(255, 0.29, 0.54);
    }
    if row == 14 && u % 5 == 3 || u == 3 && row % 5 == 3 {
        return metal(162, 0.15, 0.61);
    }
    if (7..=19).contains(&x) && (5..=12).contains(&y) {
        let (u, v) = (x - 7, y - 5);
        let edge = u.min(12 - u).min(v.min(7 - v));
        if edge == 0 {
            return metal(169, 0.1, 0.32);
        }
        if v == 1 && (u == 3 || u == 9) {
            return metal(112, 0.15, 0.47);
        }
        if u == 11 || v == 6 {
            return metal(255, 0.26, 0.58);
        }
        return metal(213 + grain(x, y), 0.17, 0.51);
    }
    if y == 22 && (11..=17).contains(&x) || y == 24 && (11..=14).contains(&x) {
        return metal(175, 0.23, 0.26);
    }
    metal(227 + (y / 16) as u32 * 9 + grain(x / 3, y / 2), 0.23, 0.46)
}

fn machined(x: i32, y: i32) -> Px {
    let (u, v) = (x % 16, y % 16);
    if u.min(v) == 0 {
        return metal(107, 0.08, 0.2);
    }
    if u == 1 || v == 1 {
        return metal(250, 0.34, 0.79);
    }
    if matches!(u, 3..=4 | 12..=13) && matches!(v, 3..=4 | 12..=13) {
        return screw(x % 2, y % 2);
    }
    let top = if (6..=9).contains(&v) { 17 } else { 0 };
    metal(194 + top + 3 * grain(x / 8, y) + grain(x, y), 0.23, 0.71)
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
        return ink(if y < 16 { 0xC5EEFA } else { 0x78A5C5 }, 0.36, 0.86);
    }
    if y <= 3 || y >= 28 {
        return ink(0x7FBEDB, 0.2, 0.8);
    }
    match x + y {
        11..=12 | 16 | 39..=40 if y < 22 => ink(0xC9EFFC, 0.19, 0.9),
        14..=15 | 43 if y < 20 => ink(0x9BD5F4, 0.19, 0.85),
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
        for skin in Skin::ALL.into_iter().skip(Skin::Enamel as usize) {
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
