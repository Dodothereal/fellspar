//! Armour, horn, hair, feathers and live coals for the bell keepers. All are
//! neutral inks, multiplied by the colour of the part, and painted for the framed
//! panels of the actor pass: eight texels of rim around a middle that
//! repeats every sixteen. The light falls from the upper left throughout.

use super::{Art, Px, Skin};

/// Cool shadows and a faintly warm highlight on top of any tint.
fn ink(v: f32, h: f32, gloss: f32) -> Px {
    let cold = (1.0 - v).max(0.0) * 0.13;
    Px::new([v * (1.0 - cold), v * (1.0 - cold * 1.3), (v * (1.0 + cold)).min(1.0)], h).gloss(gloss)
}

/// Shading of the cut edge: the seam, the lit chamfer, then a soft return.
fn chamfer(x: i32, y: i32, top: [f32; 2], bottom: [f32; 2]) -> Option<f32> {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let e = a.min(b);
    let ramp = if b <= a {
        if y < 16 { top } else { bottom }
    } else if x < 16 {
        top.map(|v| v * 0.96)
    } else {
        bottom.map(|v| v * 1.09)
    };
    matches!(e, 1 | 2).then(|| ramp[e as usize - 1])
}

fn rim(x: i32, y: i32) -> bool {
    x == 0 || y == 0 || x == 31 || y == 31
}

/// Tone marks for the repeating middle, 0 dark to 9 bright.
fn grain(rows: &[&[u8; 16]; 16], x: i32, y: i32) -> f32 {
    let mark = rows[(y - 8).rem_euclid(16) as usize][(x - 8).rem_euclid(16) as usize];
    (mark - b'0') as f32
}

// Beaten plate. Each hammer blow has a bright upper lip and a dim lower
// one. The fields between them stay flat so large plates remain calm.
#[rustfmt::skip]
const BEATEN: [&[u8; 16]; 16] = [
    b"5555555555555555",
    b"5566655555555555",
    b"5644465555566655",
    b"5544455555644465",
    b"5544455555544455",
    b"5533355555544455",
    b"5555555555533355",
    b"5555555555555555",
    b"5555566655555555",
    b"5555644465555555",
    b"6555544455555566",
    b"4555544455555644",
    b"4555533355555544",
    b"3555555555555533",
    b"5555555555555555",
    b"5555555555555555",
];

fn plate(x: i32, y: i32) -> Px {
    if rim(x, y) {
        return ink(0.38, 0.02, 0.1);
    }
    if let Some(v) = chamfer(x, y, [1.0, 0.95], [0.66, 0.79]) {
        return ink(v, 0.22 + v * 0.06, 0.62);
    }
    // Dome-headed bolts, three texels wide, in each corner.
    let bolt = |v: i32| if v < 16 { v - 4 } else { v - 25 };
    let (u, v) = (bolt(x), bolt(y));
    if (0..3).contains(&u) && (0..3).contains(&v) {
        let k = [[0.91, 1.0, 0.94], [1.0, 0.97, 0.79], [0.88, 0.79, 0.64]][v as usize][u as usize];
        return ink(k, 0.36, 0.78);
    }
    if u == 3 && (1..4).contains(&v) || v == 3 && (1..4).contains(&u) {
        return ink(0.78, 0.18, 0.3);
    }
    let g = grain(&BEATEN, x, y) - 5.0;
    ink(0.91 + g * 0.021, 0.23 + g * 0.011, 0.5)
}

// Growth rings of horn, husk and bark. The bands wander by a texel so they
// never line up into planks.
#[rustfmt::skip]
const RINGS: [&[u8; 16]; 16] = [
    b"5555666665555555",
    b"6666555556666666",
    b"5555555555555555",
    b"5555333355555533",
    b"3333555533333355",
    b"6655666655556666",
    b"5566555566665555",
    b"5555555555555555",
    b"5533355555333555",
    b"3355533333555333",
    b"5666655555666555",
    b"6555566666555666",
    b"5555555555555555",
    b"5555553335555555",
    b"3333335553333333",
    b"6666665556666666",
];

fn husk(x: i32, y: i32) -> Px {
    if rim(x, y) {
        return ink(0.53, 0.05, 0.12);
    }
    if let Some(v) = chamfer(x, y, [1.0, 0.97], [0.72, 0.84]) {
        return ink(v, 0.2 + v * 0.05, 0.34);
    }
    let g = grain(&RINGS, x, y) - 5.0;
    ink(0.92 + g * 0.05, 0.22 + g * 0.018, 0.27)
}

// A skin of scale on white heat. Dark flecks gather towards the rim.
#[rustfmt::skip]
const SCALE: [&[u8; 16]; 16] = [
    b"8888888888888888",
    b"8888888998888888",
    b"8866888888888888",
    b"8888888888886688",
    b"8888888888888888",
    b"8899888888888888",
    b"8888888866888888",
    b"8888888888888888",
    b"8888888888899888",
    b"8668888888888888",
    b"8888888888888888",
    b"8888899888888866",
    b"8888888888888888",
    b"8888888888888888",
    b"8888886688888998",
    b"8888888888888888",
];

fn ember(x: i32, y: i32) -> Px {
    if rim(x, y) {
        return ink(0.56, 0.04, 0.05);
    }
    if let Some(v) = chamfer(x, y, [0.84, 0.97], [0.74, 0.91]) {
        return ink(v, 0.16, 0.12);
    }
    // A second, fainter line of cooling scale frames the broad faces.
    let e = x.min(31 - x).min(y.min(31 - y));
    if e == 5 {
        return ink(0.86, 0.17, 0.12);
    }
    let g = grain(&SCALE, x, y) - 8.0;
    ink((0.97 + g * 0.045).min(1.0), 0.2, 0.18)
}

/// Coarse guard hair. Each lock is a lit root, a long shaft and a dark tip,
/// and the locks of neighbouring columns start at different heights.
fn coat(x: i32, y: i32) -> Px {
    const START: [i32; 16] = [0, 5, 2, 7, 3, 1, 6, 4, 7, 2, 5, 0, 4, 6, 1, 3];
    const LOCK: [f32; 8] = [0.99, 0.95, 0.93, 0.92, 0.91, 0.89, 0.84, 0.79];
    let t = (y + START[x.rem_euclid(16) as usize]).rem_euclid(8);
    let e = x.min(31 - x).min(y.min(31 - y));
    // A softer edge than armour. Loose tips break the line of the rim.
    let edge = match e {
        0 => 0.7,
        1 if y < 16 => 1.06,
        1 => 0.87,
        2 if y > 16 => 0.94,
        _ => 1.0,
    };
    let v = if e == 0 { edge } else { (LOCK[t as usize] * edge).min(1.0) };
    ink(v, 0.16 + v * 0.1, 0.09)
}

/// Barbs fall away from both sides of the shafts, eight texels apart.
fn plume(x: i32, y: i32) -> Px {
    if rim(x, y) {
        return ink(0.58, 0.06, 0.1);
    }
    if let Some(v) = chamfer(x, y, [1.0, 0.96], [0.77, 0.87]) {
        return ink(v, 0.21 + v * 0.05, 0.2);
    }
    let across = (x - 8).rem_euclid(16);
    let fold = if across < 8 { 7 - across } else { across - 8 };
    let v = match (y - 8 - fold).rem_euclid(8) {
        0 => 1.0,
        6 => 0.92,
        7 => 0.87,
        _ => 0.95,
    };
    ink(if fold == 0 { (v + 0.04f32).min(1.0) } else { v }, 0.17 + v * 0.08, 0.16)
}

pub(super) fn paint(s: Skin) -> Art {
    let (relief, face): (f32, fn(i32, i32) -> Px) = match s {
        Skin::Plate => (0.42, plate),
        Skin::Husk => (0.36, husk),
        Skin::Ember => (0.15, ember),
        Skin::Coat => (0.3, coat),
        Skin::Plume => (0.32, plume),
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
