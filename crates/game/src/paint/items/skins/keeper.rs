//! Armour, horn, hair, feathers and live coals for the bell keepers. All are
//! neutral inks, multiplied by the colour of the part, and painted for the framed
//! panels of the actor pass: eight texels of rim around a middle that
//! repeats every sixteen. The light falls from the upper left throughout.

use super::{Art, Px, Skin, inset, pigment};

// Continue the grain into the rim so a cropped repeat still meets it.
fn grain(rows: &[&[u8; 16]; 16], x: i32, y: i32) -> u8 {
    rows[(y - 8).rem_euclid(16) as usize][(x - 8).rem_euclid(16) as usize]
}

// A pair of shallow hammer blows. Leave the main field satin, with a
// sharper reflection only on the turned lip and the heads of the bolts.
#[rustfmt::skip]
const BEATEN: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"....++++........",
    b"..+++---........",
    b"..------........",
    b"...---..........",
    b"................",
    b"................",
    b"................",
    b"................",
    b"...........+++..",
    b"..........++--..",
    b"..........---...",
    b"................",
    b"................",
    b"................",
];

fn plate(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0x98939A, 0.07, 0.06),
        1 if y == 1 && x < 23 => return pigment(0xF0ECE3, 0.27, 0.34),
        1 if x == 1 || y == 1 => return pigment(0xE4E1DD, 0.24, 0.24),
        1 => return pigment(0xB9B7BA, 0.16, 0.12),
        2 if y == 29 || x == 29 => return pigment(0xD1CFD0, 0.20, 0.17),
        _ => {}
    }
    let bolt = |v: i32| if v < 16 { v - 4 } else { v - 25 };
    match (bolt(x), bolt(y)) {
        (0..=1, 0) | (0, 1) => pigment(0xF5F1E7, 0.33, 0.42),
        (1, 1) | (2, 0) | (0, 2) => pigment(0xD9D5D0, 0.31, 0.31),
        (1..=2, 2) | (2, 1) => pigment(0xABA9AF, 0.25, 0.15),
        (3, 1..=3) | (1..=2, 3) => pigment(0xC6C4C5, 0.16, 0.09),
        _ => match grain(&BEATEN, x, y) {
            b'+' => pigment(0xE9E6DF, 0.24, 0.26),
            b'-' => pigment(0xD4D3D3, 0.19, 0.16),
            _ => pigment(0xDFDEDA, 0.22, 0.21),
        },
    }
}

// One growth ring splits, the next disappears under the surface. These
// bands also run down Moonwake's flanks, where a regular stripe reads large.
#[rustfmt::skip]
const RINGS: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b".....------.....",
    b"..----++++------",
    b"--..+++.......++",
    b"++..............",
    b"................",
    b"................",
    b"...........---..",
    b".........---....",
    b"........--...---",
    b"---...---..---..",
    b"..-----+++++....",
    b"...++++.........",
    b"................",
    b"................",
];

fn husk(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0xA29BA0, 0.09, 0.04),
        1 if y == 30 || x == 30 => return pigment(0xC3BFC0, 0.16, 0.07),
        1 if y == 1 => return pigment(0xEBE8DE, 0.24, 0.15),
        _ => {}
    }
    match grain(&RINGS, x, y) {
        b'-' => pigment(0xCCC9C8, 0.17, 0.07),
        b'+' => pigment(0xEAE6DB, 0.24, 0.12),
        _ => pigment(0xDEDBD5, 0.21, 0.09),
    }
}

// The rig supplies the heat and hue, even when this is an eye or a piece
// of glass. A cooling crust breaks at the corners around a clear heart.
fn ember(x: i32, y: i32) -> Px {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    match a.min(b) {
        0 => pigment(0x99949D, 0.06, 0.03),
        1 if a + b < 7 => pigment(0xB5B1B6, 0.10, 0.04),
        1 => pigment(0xC9C6C6, 0.12, 0.05),
        2 | 3 if a + b < 9 => pigment(0xD8D5D0, 0.14, 0.06),
        2 => pigment(0xE7E4DE, 0.17, 0.08),
        3..=4 if y < 5 && x < 21 => pigment(0xFCFAF3, 0.19, 0.14),
        3..=4 if y >= 27 || x >= 27 => pigment(0xE9E7E2, 0.16, 0.06),
        _ => pigment(0xF4F2ED, 0.18, 0.09),
    }
}

// Thornback's guard hairs gather into locks, with a fork at the tip.
#[rustfmt::skip]
const LOCKS: [&[u8; 16]; 16] = [
    b"............--..",
    b"...+++......--..",
    b"..+++......--...",
    b"..++...--..-....",
    b"..+....--.......",
    b"......--....+++.",
    b".....--.-..+++..",
    b".....-..-.+++...",
    b"........-.++....",
    b"--........+....-",
    b"-....++.......--",
    b"....+++.......-.",
    b"...+++....--....",
    b"...+.....----...",
    b".........-.--...",
    b"...........--...",
];

fn coat(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0xB2ADB0, 0.12, 0.02),
        1 if y == 30 => return pigment(0xC9C5C3, 0.16, 0.02),
        _ => {}
    }
    match grain(&LOCKS, x, y) {
        b'+' => pigment(0xEDE9DF, 0.26, 0.05),
        b'-' => pigment(0xCAC6C5, 0.16, 0.02),
        _ => pigment(0xDDD9D3, 0.21, 0.03),
    }
}

// Stormcrown's long vanes meet along a pale, interrupted shaft. The
// lower barbs overlap the next flight feather in staggered steps.
#[rustfmt::skip]
const VANES: [&[u8; 16]; 16] = [
    b".......++.......",
    b"......+++.......",
    b"....+++.........",
    b"..+++....--.....",
    b".++.......---...",
    b"............---.",
    b".......++.....--",
    b".......++.......",
    b".......+++......",
    b".....--..+++....",
    b"...---.....+++..",
    b".---.........++.",
    b"--..............",
    b"................",
    b".......++.......",
    b".......++.......",
];

fn plume(x: i32, y: i32) -> Px {
    match inset(x, y) {
        0 => return pigment(0xADAAB3, 0.11, 0.03),
        1 if y == 30 || x == 30 => return pigment(0xC8C7CC, 0.15, 0.04),
        _ => {}
    }
    match grain(&VANES, x, y) {
        b'-' => pigment(0xD1D1D5, 0.16, 0.05),
        b'+' => pigment(0xF0EFE8, 0.24, 0.11),
        _ => pigment(0xE2E2E0, 0.20, 0.07),
    }
}

pub(super) fn paint(s: Skin) -> Art {
    let (relief, face): (f32, fn(i32, i32) -> Px) = match s {
        Skin::Plate => (0.23, plate),
        Skin::Husk => (0.15, husk),
        Skin::Ember => (0.09, ember),
        Skin::Coat => (0.11, coat),
        Skin::Plume => (0.12, plume),
        _ => unreachable!("only keepers wear these"),
    };
    Art::fill(relief, |u, v| face((u * 32.0) as i32, (v * 32.0) as i32))
}

#[test]
fn panels_have_a_closed_rim_and_a_middle_that_repeats_without_a_seam() {
    for skin in [Skin::Plate, Skin::Husk, Skin::Ember, Skin::Coat, Skin::Plume] {
        let art = paint(skin);
        let at = |x: usize, y: usize| art.rgb[y * 32 + x][1];
        for i in 0..32 {
            for v in [at(i, 0), at(0, i), at(i, 31), at(31, i)] {
                assert!(v < 0.75 && v == at(0, 0), "{skin:?} open at {i}");
            }
        }
        let mid: Vec<_> = (8..24).flat_map(|y| (8..24).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
        let (lo, hi) = mid.iter().fold((1.0f32, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(lo > 0.72 && hi - lo < 0.24, "{skin:?} middle is too busy: {lo}..{hi}");
        // The rim continues the same marks, so wrapping the middle around
        // to meet it again can't expose an edge.
        for i in 8..24 {
            assert_eq!(at(i, 7), at(i, 23), "{skin:?} column {i}");
            assert_eq!(at(7, i), at(23, i), "{skin:?} row {i}");
        }
    }
}
