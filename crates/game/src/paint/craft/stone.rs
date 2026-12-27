//! Split fieldstone, dressed ashlar and decorative stonework.

use super::super::brush::{blend, tone};
use super::*;

const FELL: [u32; 7] = [0x42435C, 0x585B73, 0x6C728B, 0x81879E, 0x909AB0, 0xA6B1C2, 0xC4CFD4];
const BASALT: [u32; 7] = [0x22212D, 0x31303E, 0x3B3D4D, 0x4B4F5C, 0x595F6A, 0x71777D, 0x929896];

// Broken beds of mineral colour. Sample in tile space so neighbouring
// blocks don't all have the same fleck in the same corner. Use half steps
// just for the short, shadowed tool cuts and the lip underneath each.
fn bed(p: &[u32; 7], shade: usize, x: i32, y: i32, h: f32, gloss: f32) -> Px {
    const BEDS: [&[u8; 16]; 16] = [
        b"..++....---..++.",
        b"++++.....--...++",
        b"++...--......+++",
        b"..---......++...",
        b".---..++++......",
        b"..-..+++...----.",
        b".....+....---..+",
        b"++......---...++",
        b"++..--......+++.",
        b"...----....+....",
        b"...--...+++...--",
        b"..+....++++..---",
        b"+++..--..+...--.",
        b"+...--.....+....",
        b"...---...+++...-",
        b"..++....--...++.",
    ];
    let (x, y) = (x & 31, y & 31);
    match (x, y) {
        (5..=7, 5) | (19..=20, 10) | (21, 9) | (26..=27, 21) | (12..=13, 27) => {
            return finish(p[shade - 1], h - 0.10, 0.09);
        }
        (6..=8, 6) | (20, 11) | (21..=22, 10) | (27, 22) | (13..=14, 28) => {
            return finish(p[shade + 1], h - 0.02, gloss + 0.09);
        }
        _ => {}
    }
    let (i, rise) = match BEDS[y as usize / 2][x as usize / 2] {
        b'+' => (shade + 1, 0.045),
        b'-' => (shade - 1, -0.035),
        _ => (shade, 0.0),
    };
    Px::new(blend(hex(p[shade]), hex(p[i]), 0.64), h + rise).gloss(gloss + rise)
}

pub(super) fn bricks(t: Tex) -> Art {
    detail(|x, y| brick(t, x, y))
}

pub(super) fn brick(t: Tex, x: i32, y: i32) -> Px {
    use Tex::*;
    let p = match t {
        DarkBrick => [0x191932, 0x272540, 0x353351, 0x424363, 0x51577A, 0x636C8F, 0x828BA7],
        ChalkBrick => [0xAA9381, 0xC6AE94, 0xD6C5AA, 0xE5D8BC, 0xF1E8D0, 0xFCF4E1, 0xFFFBEF],
        OchreBrick => [0x874238, 0x9E553C, 0xB96640, 0xD4824C, 0xE39757, 0xF2B774, 0xFFD692],
        BasaltBrick => BASALT,
        CinderBrick => [0x7C3033, 0x341E2A, 0x472637, 0x60303A, 0x793E41, 0x995144, 0xC17452],
        KilnSide => [0x532837, 0x743338, 0x944337, 0xB65939, 0xCB7047, 0xDD8959, 0xF3AB70],
        _ => FELL,
    };
    // Offset courses wrap across both seams. A full-size brick is 7-9 squares
    // wide. The kiln uses smaller firebricks and basalt uses long header stones.
    let (row, v, h) = match t {
        ChalkBrick | DarkBrick => match y {
            0..10 => (0, y, 10),
            10..22 => (1, y - 10, 12),
            _ => (2, y - 22, 10),
        },
        BasaltBrick => (y / 16, y % 16, 16),
        _ => (y / 8, y % 8, 8),
    };
    let (shift, split) = [(0, 16), (8, 18), (20, 16), (10, 14)][row as usize];
    let u = (x + 32 - shift) % 32;
    let (col, u, w) = if t == KilnSide {
        ((x + row * 4) % 32 / 8, (x + row * 4) % 8, 8)
    } else if u < split {
        (0, u, split)
    } else {
        (1, u - split, 32 - split)
    };
    let id = (row * 2 + col) as usize;
    let chip = (u == 1 && v == 1 && id % 3 == 2) || (u == w - 1 && v == h - 1 && id.is_multiple_of(3));
    let joint = u == 0 || v == 0 || chip;
    if t == MossyBrick {
        const MOSS: [&[u8; 16]; 16] = [
            b"++ooox..xxoooxx+",
            b"oxoo......+oo..o",
            b"...x......xo....",
            b"............ox..",
            b"..xoo+........x.",
            b"....oo.........x",
            b"....o....x.....o",
            b"........oo+...oo",
            b"oox...o++o+oo++o",
            b"o.....xo.oo..oo.",
            b"..........x..o..",
            b"..x.........oo..",
            b".ooo+ox....x+o..",
            b"..o..o......x...",
            b"o....x..........",
            b"oo..........x..o",
        ];
        let growth = |x: i32, y: i32| MOSS[((y & 31) / 2) as usize][((x & 31) / 2) as usize];
        match growth(x, y) {
            b'+' => return finish(if y % 2 == 0 { 0xC2CE64 } else { 0x9DBC4B }, 0.68, 0.13),
            b'o' if growth(x, y + 1) == b'.' => return finish(0x4D7540, 0.50, 0.07),
            b'o' if growth(x - 1, y - 1) == b'.' => return finish(0x96B453, 0.59, 0.12),
            b'o' => return finish(if joint { 0x61883E } else { 0x799F49 }, 0.63, 0.09),
            b'x' => return finish(0x365746, 0.34, 0.11),
            _ if growth(x, y - 1) == b'o' => return finish(FELL[1], 0.33, 0.09),
            _ => {}
        }
    }
    if joint {
        if t == CinderBrick {
            let heat = match (x / 2 + y / 2 * 3) % 11 {
                0 => (0xFFBB55, 0.88),
                1 | 9 | 10 => (0xEE6228, 0.64),
                2 | 3 | 8 => (0xBC3B25, 0.42),
                _ => (p[0], 0.25),
            };
            return finish(heat.0, 0.16, 0.26).glow(heat.1);
        }
        let dark = u <= 2 || u >= w - 2 || v == 1 || v >= h - 2;
        return Px::new(tone(hex(p[0]), if dark { 0.86 } else { 1.0 }), if dark { 0.13 } else { 0.18 }).gloss(0.06);
    }

    // Break the arris at different points on each course. A chipped
    // bevel reveals a second, shorter ledge one pixel further in.
    let field = [3usize, 4, 3, 2, 3, 3, 4, 3, 2, 3][id];
    let level = 0.48 + [0.0, 0.04, -0.025, 0.01][id % 4];
    let notch = [10, 3, 15, 7, 5, 11, 3, 12, 8, 4][id];
    let chipped = (notch..=notch + 2).contains(&u) && id % 3 != 1;
    if v == 1 && chipped {
        return finish(p[1], 0.26, 0.08);
    }
    if v == h - 1 || u == w - 1 {
        let worn = u + v > w + h - 6 || (u + notch) % 13 < 3;
        return finish(p[if worn { 1 } else { field - 1 }], level - if worn { 0.20 } else { 0.12 }, 0.11);
    }
    if v == 1 || u == 1 || (v == 2 && chipped) {
        let gleam = (v == 1 && (u + notch) % 13 < 6) || (u == 1 && v <= 3);
        let i = if v > h - 4 {
            field
        } else if gleam {
            field + 2
        } else {
            field + 1
        };
        return finish(p[i], level - 0.09, if gleam { 0.32 } else { 0.18 });
    }
    if (v == h - 2 && u + 2 > notch) || (u == w - 2 && v > h / 2) {
        return finish(p[field - 1], level - 0.06, 0.13);
    }
    let mut px = bed(&p, field, x, y, level, if t == BasaltBrick { 0.24 } else { 0.14 });
    if (v < 4 && u < notch) || (u == 2 && v < h / 2) {
        px.c = blend(px.c, hex(p[field + 1]), 0.60);
    }
    px
}

/// Hand-fitted rubble. Match stone IDs across the outer edges, then facet
/// each fragment using its neighbours, including across block boundaries.
pub(super) fn rubble() -> Art {
    const ROCKS: [&[u8; 16]; 16] = [
        b"aaabbbbbcccccddd",
        b"aaaabbbbccccccdd",
        b"aaaabbbbccccccdd",
        b"aaafffffeeeeeedd",
        b"ggffffffeeeeeggg",
        b"gggfffffhhhggggg",
        b"gggffffhhhhhgggg",
        b"jjjkkkhhhhhhijjj",
        b"jjjkkkkhhhhiiijj",
        b"jjkkkkkllliiiijj",
        b"jjkkkkkllliiiijj",
        b"mmknnnnllloooomm",
        b"mmmnnnnllloooomm",
        b"mmmnnnnbbboooomm",
        b"aamnnnbbbccooddd",
        b"aaabbbbbcccddddd",
    ];
    detail(|x, y| {
        let at = |x: i32, y: i32| ROCKS[((y & 31) / 2) as usize][((x & 31) / 2) as usize];
        let rock = at(x, y);
        let shade = [3usize, 4, 3, 2, 3, 4, 3, 2, 4, 3, 3, 2, 4, 3, 3][(rock - b'a') as usize];
        const WARM: [u32; 7] = [0x42435C, 0x665C6A, 0x746A72, 0x817D87, 0x99949A, 0xAAA9A8, 0xC6BFB5];
        let p = if rock == b'f' || rock == b'o' { &WARM } else { &FELL };
        let level = 0.46 + [0.08, -0.035, 0.015, 0.0][(rock % 4) as usize];
        let (right, below) = (at(x + 1, y), at(x, y + 1));
        if right != rock || below != rock {
            return finish(if right != below { FELL[0] } else { 0x323346 }, 0.14, 0.06);
        }
        if at(x, y - 1) != rock || at(x - 1, y) != rock {
            let worn = at(x + 2, y + 2) != rock;
            return finish(p[shade + if worn { 1 } else { 2 }], level - 0.11, 0.26);
        }
        if at(x, y + 2) != rock || at(x + 2, y) != rock {
            return finish(p[shade - 1], level - 0.13, 0.11);
        }
        if at(x - 2, y - 2) != rock {
            return finish(p[shade + 1], level - 0.03, 0.20);
        }
        bed(p, shade, x + 7, y, level, 0.15)
    })
}

pub(super) fn tiles() -> Art {
    detail(|x, y| {
        let (u, v) = (x % 16, y % 16);
        let id = (x / 16 + y / 16 * 2) as usize;
        let shade = [3, 4, 3, 3][id];
        if u == 0 || v == 0 {
            return finish(FELL[0], 0.19, 0.07);
        }
        match (u, v) {
            (1, 1..=2) | (2, 1) if id == 2 => finish(FELL[1], 0.25, 0.12),
            (1, _) | (_, 1) => finish(FELL[shade + if u + v < 9 { 2 } else { 1 }], 0.39, 0.34),
            (15, _) | (_, 15) => finish(FELL[shade - 2], 0.34, 0.17),
            _ if u + v <= 6 || (u + v < 10 && id == 1) => finish(FELL[shade + 1], 0.45, 0.33),
            _ if u + v >= 24 || (v == 14 && u > 5) => finish(FELL[shade - 1], 0.42, 0.21),
            _ => bed(&FELL, shade, x + 2, y, 0.49, 0.28),
        }
    })
}

/// A wind rose chiseled into a square frame. Light catches the far edge of
/// each incision, including the small compass points at the corners.
pub(super) fn carved() -> Art {
    const CUT: [&[u8; 16]; 16] = [
        b"................",
        b".####..##..####.",
        b".#....####....#.",
        b".#.##.#..#.##.#.",
        b".#.#..#..#..#.#.",
        b".....##..##.....",
        b"..####.##.####..",
        b".##...####...##.",
        b".##...####...##.",
        b"..####.##.####..",
        b".....##..##.....",
        b".#.#..#..#..#.#.",
        b".#.##.#..#.##.#.",
        b".#....####....#.",
        b".####..##..####.",
        b"................",
    ];
    detail(|x, y| {
        let cut = |x: i32, y: i32| CUT[y as usize / 2][x as usize / 2] == b'#';
        if x == 0 || y == 0 {
            return finish(FELL[if (x + y) % 16 < 5 { 5 } else { 4 }], 0.40, 0.30);
        }
        if x == 31 || y == 31 {
            return recess(FELL[1]);
        }
        let d = (x - 15).abs() + (y - 15).abs();
        if cut(x, y) {
            if cut(x + 1, y + 1) {
                return finish(0x34364F, 0.15, 0.06);
            }
            return finish(FELL[1], 0.27, 0.16);
        }
        if cut(x - 1, y - 1) {
            finish(FELL[if d < 12 || x + y < 30 { 6 } else { 5 }], 0.42, 0.34)
        } else if cut(x + 1, y + 1) {
            finish(FELL[2], 0.36, 0.19)
        } else {
            bed(&FELL, if x + y < 28 { 4 } else { 3 }, x, y, 0.53, 0.25)
        }
    })
}

pub(super) fn pillar() -> Art {
    detail(|x, y| {
        // The narrow throat beneath each moulding opens into four flutes.
        // Stop the highlights short of the overhang and break two ridges.
        let u = x % 8;
        match y {
            0 | 26 => return finish(BASALT[if matches!(x, 2..=10 | 23..=26) { 6 } else { 5 }], 0.53, 0.38),
            1..=2 | 27..=28 => return bed(&BASALT, 4, x, y, 0.63, 0.29),
            3 | 29 => return finish(BASALT[2], 0.50, 0.24),
            4 | 30 => return finish(BASALT[1], 0.39, 0.19),
            5 | 31 => return finish(BASALT[0], 0.21, 0.13),
            _ => {}
        }
        let nick = matches!((x, y), (10..=11, 12..=14) | (10, 15..=16) | (27..=28, 20..=21) | (18, 8));
        if nick {
            return finish(BASALT[2], 0.35, 0.15);
        }
        let glint = matches!((x, y), (10..=11, 17) | (11..=12, 15) | (27..=29, 22) | (2..=3, 10..=12));
        let height = [0.23, 0.31, 0.45, 0.53, 0.55, 0.51, 0.39, 0.28][u as usize];
        let i = [1, 2, 5, 4, 3, 3, 2, 1][u as usize];
        let shadow = y == 6 || (y == 7 && u != 3) || (y == 25 && u >= 4);
        let shade = if glint { 6 } else { i - usize::from(shadow) };
        finish(BASALT[shade], height, if u == 2 || glint { 0.40 } else { 0.23 })
    })
}

pub(super) fn capital() -> Art {
    detail(|x, y| {
        let (a, b) = (x.min(31 - x), y.min(31 - y));
        let (near, far) = (a.min(b), a.max(b));
        let lit = x + y < 31;
        // Clipped corners, a deep channel and the same compass points as
        // the carved paving. Leave the flats between the two rims mottled.
        let d = near.min((a + b - 4).div_euclid(2) + 1);
        let (i, h) = match d {
            ..=0 => (1, 0.24),
            1 if far == 9 || far == 10 => (3, 0.38),
            1 => (if lit { 6 } else { 2 }, 0.46),
            2..=4 => return bed(&BASALT, if lit { 4 } else { 3 }, x, y, 0.57, 0.29),
            5 => (if lit { 2 } else { 4 }, 0.42),
            6 => (0, 0.19),
            7 => (if lit { 4 } else { 1 }, 0.35),
            _ if near == 15 => (if lit { 6 } else { 4 }, 0.58),
            _ if far == 15 || (far == 14 && near >= 12) => (if lit { 5 } else { 3 }, 0.49),
            _ if far == 14 || (far == 13 && near >= 11) => (1, 0.27),
            _ => return bed(&BASALT, 3, x + 7, y, 0.41, 0.24),
        };
        finish(BASALT[i], h, if i >= 4 { 0.39 } else { 0.19 })
    })
}

pub(super) fn marble(checker: bool) -> Art {
    // Two veins crossing the edge at different slopes. The polished slab
    // runs continuously. Only the small checker tiles get brass inlay.
    const VEIN: [i32; 32] =
        [24, 24, 23, 22, 21, 21, 20, 18, 17, 17, 16, 15, 13, 12, 12, 12, 11, 10, 8, 7, 6, 5, 5, 4, 2, 1, -1, -3, -4, -4, -5, -7];
    detail(|x, y| {
        let (u, v) = (x % 16, y % 16);
        if checker {
            if u == 0 || v == 0 {
                return finish(if u + v < 3 { 0x997654 } else { 0xBA9763 }, 0.29, 0.44);
            }
            if u == 1 || v == 1 {
                return finish(if u + v < 7 { 0xFFF0B7 } else { 0xF0CE8B }, 0.42, 0.68);
            }
        }
        let p = if checker && (x / 16 != y / 16) {
            [0x575576, 0x717491, 0x8586A0, 0x9D99AD, 0xB6AFBC]
        } else {
            [0xA08A9A, 0xB4ACBF, 0xD6D1DD, 0xEFEAE8, 0xFFFDF3]
        };
        let seam = (y - VEIN[x as usize]) & 31;
        let branch = (y + [0, 2, 5, 6, 6, 7, 11, 13, 16, 18, 20, 21, 22, 24, 27, 30][x as usize / 2]) & 31;
        if matches!((x, seam), (5..=9 | 24..=26, 0)) || matches!((x, branch), (14..=17, 4)) {
            return finish(if seam == 0 { 0xD6B581 } else { 0xEACF96 }, 0.47, 0.76);
        }
        let s: usize = match (seam, branch) {
            (0, _) if x < 4 || (10..=13).contains(&x) => 0,
            (0 | 31, _) | (_, 4) => 1,
            (27..=30, _) | (_, 2..=3 | 5..=6) => 2,
            (1..=3, _) | (_, 7..=9) => 4,
            _ => 3,
        };
        if checker && (u == 15 || v == 15) {
            return finish(p[s.saturating_sub(1)], 0.39, 0.52);
        }
        finish(p[s], [0.37, 0.40, 0.44, 0.47, 0.50][s], 0.56 + 0.045 * s as f32)
    })
}
