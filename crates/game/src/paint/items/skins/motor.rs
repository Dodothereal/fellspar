//! Coachwork and instruments. The model supplies the colours of the
//! panels, trim, tyres, seats and lamps. Glass and decals carry their own.

use super::{Art, Px, Skin, inset, pigment};

fn clear() -> Px {
    Px::new([0.0; 3], 0.0).alpha(0.0)
}

// On framed faces the first eight texels stay at the edge, with the
// middle sixteen repeating. Thin pillars keep just the outer three.

/// A satin field for the racing stripes, catching light on one shoulder.
fn enamel(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => pigment(0x9E9AA0, 0.08, 0.06),
        1 if y == 1 => pigment(0xECEAE3, 0.24, 0.27),
        1 if x == 30 || y == 30 => pigment(0xBFBDBF, 0.16, 0.14),
        2 if x == 29 || y == 29 => pigment(0xD4D2CF, 0.20, 0.18),
        _ if y <= 3 && x < 26 || y <= 5 && x < 7 => pigment(0xE9E7E1, 0.23, 0.24),
        _ => pigment(0xE1E0DB, 0.22, 0.19),
    }
}

/// Folded sheets with pairs of flush rivets along the flange.
fn airframe(x: i32, y: i32) -> Px {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    match a.min(b) {
        0 => pigment(0x99989D, 0.08, 0.05),
        1 if x == 30 || y == 30 => pigment(0xC4C4C5, 0.17, 0.08),
        1 => pigment(0xE9E8E2, 0.23, 0.19),
        3..=4 if matches!(a.max(b), 4 | 5 | 12 | 13) => pigment(0xBDBDC0, 0.16, 0.14),
        2..=4 => pigment(0xD9D9D8, 0.20, 0.13),
        _ => pigment(0xE3E3E0, 0.21, 0.15),
    }
}

/// Slot heads and two broad passes of the cutter on the exposed alloy.
fn machined(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0x918E97, 0.07, 0.05),
        1 if y == 1 || x == 1 => return pigment(0xE7E6E2, 0.26, 0.37),
        1 => return pigment(0xB3B2B7, 0.17, 0.19),
        _ => {}
    }
    let screw = |v: i32| if v < 16 { v - 4 } else { v - 25 };
    match (screw(x), screw(y)) {
        (0..=2, 0) => pigment(0xEFEDE4, 0.29, 0.42),
        (0..=2, 1) => pigment(0x8B8A93, 0.15, 0.11),
        (0..=2, 2) => pigment(0xBBBBC0, 0.24, 0.27),
        _ => match y % 16 {
            4..=6 => pigment(0xDEDEDB, 0.22, 0.29),
            12..=13 => pigment(0xCECFD1, 0.20, 0.24),
            _ => pigment(0xD6D7D6, 0.21, 0.27),
        },
    }
}

// Continuous diagonal bundles across the sidewalls and narrow struts.
fn carbon(x: i32, y: i32) -> Px {
    match (x / 4 + y / 4) % 4 {
        0 if y % 4 < 2 => pigment(0xD7D6D4, 0.22, 0.12),
        0 | 1 => pigment(0xCECECD, 0.21, 0.10),
        2 if x % 4 < 2 => pigment(0xBABAC0, 0.16, 0.06),
        _ => pigment(0xC3C4C7, 0.18, 0.08),
    }
}

// Each rotating shoulder samples only the first quarter of the tyre.
// Mirror one stepped lug, including the channel down its centre.
#[rustfmt::skip]
const LUG: [&[u8; 16]; 8] = [
    b".------_..__....",
    b".----__......++.",
    b".--__......++--.",
    b".__....+..+----.",
    b".....++-..-----.",
    b"...++---..-----.",
    b".++-----..---__.",
    b".-------..-__...",
];

fn tread(x: i32, y: i32) -> Px {
    match LUG[(y % 8) as usize][x.min(31 - x) as usize] {
        b'.' => pigment(0x74747D, 0.07, 0.01),
        b'_' => pigment(0x9D9DA3, 0.15, 0.02),
        b'+' => pigment(0xD8D6D3, 0.28, 0.06),
        _ => pigment(0xC1C1C3, 0.25, 0.04),
    }
}

/// Four recessed vents with a cast centre rib. The whole face can be
/// only a few screen pixels tall on a bonnet or engine cowling.
fn radiator(x: i32, y: i32) -> Px {
    match x {
        0 | 31 => pigment(0x999BA0, 0.20, 0.12),
        1 | 15 => pigment(0xDBDCDB, 0.29, 0.25),
        16 | 30 => pigment(0xACADB0, 0.23, 0.16),
        _ => match y % 8 {
            0 | 1 => pigment(0xDBDBD8, 0.26, 0.26),
            2 | 3 => pigment(0xB2B3B7, 0.22, 0.16),
            4 => pigment(0x797B83, 0.14, 0.06),
            _ => pigment(0x52545D, 0.05, 0.02),
        },
    }
}

/// A pressed diamond between two lengths of piping. Keep the centre
/// unbroken on the thin side cushions and the crew's headrests.
fn upholstery(x: i32, y: i32) -> Px {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    match a {
        0..=1 => pigment(0xA29FA1, 0.12, 0.03),
        2..=3 => pigment(0xDAD6CE, 0.24, 0.08),
        4 => pigment(0xB4B0AF, 0.16, 0.04),
        _ => match a + b {
            16..=17 => pigment(0xB5B1B0, 0.13, 0.04),
            18..=19 if y < 16 => pigment(0xE3DFD7, 0.22, 0.08),
            18.. => pigment(0xD7D3CE, 0.23, 0.07),
            _ => pigment(0xCAC7C4, 0.20, 0.06),
        },
    }
}

fn canopy(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0x424B58, 0.19, 0.10),
        1 if y == 1 || x == 1 => return pigment(0x89A5AD, 0.22, 0.25),
        1 => return pigment(0x607C89, 0.20, 0.20),
        _ => {}
    }
    if y <= 3 || y >= 28 {
        return pigment(if y <= 3 { 0x658692 } else { 0x526B7A }, 0.16, 0.19);
    }
    // Preserve the clear sight line over the visor and the two-texel gap
    // between each main reflection and its shorter echo on low panes.
    match x + y {
        10..=12 if y <= 6 => pigment(0xB5C9C6, 0.16, 0.34),
        10..=11 if y <= 9 => pigment(0x88A8AF, 0.16, 0.27),
        15..=16 if (8..=11).contains(&y) => pigment(0x648693, 0.16, 0.21),
        40..=42 if y <= 15 => pigment(0x98B7B9, 0.16, 0.30),
        41..=42 if y <= 19 => pigment(0x7C9DA6, 0.16, 0.24),
        45..=46 if y <= 19 => pigment(0x5E7C8B, 0.16, 0.18),
        _ => clear(),
    }
}

/// Wide flutes in a moulded lamp. The centre carries the model's light
/// through the smallest brake lights and the seeker on a missile nose.
fn lens(x: i32, y: i32) -> Px {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    match a.min(b) {
        0..=1 => pigment(0xA7A5AA, 0.09, 0.12),
        2..=3 => pigment(0xC5C6C8, 0.14, 0.19),
        _ if (6..=9).contains(&y) && x < 19 => pigment(0xFAF8EF, 0.24, 0.38),
        _ if y >= 24 => pigment(0xCDCDCB, 0.16, 0.17),
        _ => match x % 8 {
            0 | 1 => pigment(0xD4D4D4, 0.18, 0.18),
            2..=4 => pigment(0xEEEEE8, 0.24, 0.29),
            _ => pigment(0xE2E2DE, 0.21, 0.24),
        },
    }
}

fn display(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0x24232D, 0.13, 0.06),
        1 if x == 1 || y == 1 => return pigment(0x716C6C, 0.27, 0.17),
        1..=2 => return pigment(0x434652, 0.22, 0.12),
        _ => {}
    }
    // Three status lights below the sight, with amber at the centre.
    let led = |c| pigment(c, 0.17, 0.14).glow(0.26);
    if (24..=26).contains(&y) {
        match x {
            5..=10 => return led(0xDC7856),
            12..=19 => return led(0xE9BE74),
            21..=26 => return led(0x77BBAF),
            _ => {}
        }
    }
    let dx = 15 - x.min(31 - x);
    let dy = (y - 13).abs();
    let r = dx * dx + dy * dy;
    if dx + dy <= 3 || dx == 0 && dy <= 5 || dy == 0 && dx <= 5 {
        return led(0xF5CE7D);
    }
    if (8..=11).contains(&dx) && dy <= 1 {
        return led(0xB2D5BF);
    }
    if (49..=80).contains(&r) {
        return led(if y < 14 { 0x80C6B9 } else { 0x548F92 });
    }
    pigment(if r < 50 { 0x27404A } else { 0x1D2833 }, 0.16, 0.11)
}

fn chevron(x: i32, y: i32) -> Px {
    match (x + y) % 16 {
        0..=5 => pigment(0xE2AA50, 0.21, 0.14),
        6..=7 => pigment(0xC88A40, 0.19, 0.10),
        _ => pigment(0x38333A, 0.16, 0.08),
    }
}

fn roundel(x: i32, y: i32) -> Px {
    // A brass star on midnight enamel. The stepped wings are read as a
    // single pale silhouette at distance, with three vanes up close.
    let a = 15 - x.min(31 - x);
    let b = (y - 15).abs();
    if a + b <= 5 || a == 0 && b <= 7 || b == 0 && a <= 6 {
        return pigment(if y <= 15 { 0xF8DB93 } else { 0xE7AC56 }, 0.28, 0.28);
    }
    if a * a + b * b <= 9 * 9 {
        return if a * a + b * b >= 7 * 7 {
            pigment(0xAEC7BD, 0.23, 0.19)
        } else {
            pigment(0x2F425D, 0.19, 0.15)
        };
    }
    if (10..22).contains(&y) && a < 16 - ((y - 10) / 4) * 2 {
        return match (y - 10) % 4 {
            3 => pigment(0x536477, 0.13, 0.09),
            _ if y < 14 => pigment(0xEEE4C8, 0.24, 0.20),
            _ => pigment(0xC7D3C7, 0.22, 0.16),
        };
    }
    clear()
}

pub(super) fn paint(s: Skin) -> Art {
    let (relief, face): (f32, fn(i32, i32) -> Px) = match s {
        Skin::Enamel => (0.12, enamel),
        Skin::Airframe => (0.14, airframe),
        Skin::Machined => (0.20, machined),
        Skin::Carbon => (0.11, carbon),
        Skin::Tread => (0.31, tread),
        Skin::Radiator => (0.27, radiator),
        Skin::Upholstery => (0.15, upholstery),
        Skin::Canopy => (0.04, canopy),
        Skin::Lens => (0.11, lens),
        Skin::Console => (0.08, display),
        Skin::Chevron => (0.07, chevron),
        Skin::Roundel => (0.09, roundel),
        _ => unreachable!("only motor surfaces reach this painter"),
    };
    Art::fill(relief, |u, v| face((u * 32.0) as i32, (v * 32.0) as i32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn rotating_shoulders_match_all_four_tread_sections() {
        let art = paint(Skin::Tread);
        for y in 8..32 {
            for x in 0..32 {
                let i = y * 32 + x;
                let shoulder = (y % 8) * 32 + x;
                assert_eq!(art.rgb[i], art.rgb[shoulder]);
                assert_eq!(art.height[i], art.height[shoulder]);
            }
        }
    }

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
