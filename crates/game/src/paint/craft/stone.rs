//! Split fieldstone, dressed ashlar and decorative stonework.

use super::*;
use crate::paint::pigments::{self, BASALT, FELL};

pub(super) fn bricks(t: Tex) -> Art {
    detail(|x, y| brick(t, x, y))
}

pub(super) fn brick(t: Tex, x: i32, y: i32) -> Px {
    use Tex::*;
    let (p, gloss) = match t {
        DarkBrick => (pigments::DARKFELL, 0.12),
        ChalkBrick => (pigments::CHALK, 0.03),
        OchreBrick => (pigments::OCHRE, 0.05),
        BasaltBrick => (BASALT, 0.115),
        CinderBrick => ([0x33262C, 0x432F32, 0x52383A, 0x654340, 0x754F49, 0x89594D, 0x986553], 0.085),
        KilnSide => ([0x54352F, 0x694339, 0x805040, 0x995E48, 0xA76C50, 0xB97E5A, 0xCA9269], 0.055),
        _ => (FELL, 0.075),
    };
    // Two massive basalt courses, close-set darkfell and firebrick,
    // irregular stretchers for the softer stones. The kiln front and
    // chimney also call this painter for the masonry around their openings.
    let (row, v, h) = match t {
        BasaltBrick => (y / 16, y % 16, 16),
        DarkBrick | KilnSide => (y / 8, y % 8, 8),
        ChalkBrick => match y {
            0..12 => (0, y, 12),
            12..20 => (1, y - 12, 8),
            _ => (2, y - 20, 12),
        },
        _ => match y {
            0..10 => (0, y, 10),
            10..22 => (1, y - 10, 12),
            _ => (2, y - 22, 10),
        },
    };
    let (shift, split) = match t {
        BasaltBrick => [(0, 18), (9, 16)][row as usize],
        ChalkBrick => [(5, 21), (14, 17), (0, 18)][row as usize],
        OchreBrick => [(12, 15), (3, 18), (8, 13)][row as usize],
        _ => [(0, 16), (11, 14), (5, 17), (13, 16)][row as usize],
    };
    let u = (x - shift) & 31;
    let (id, u, w) = if t == KilnSide {
        let u = (x + row * 4) & 31;
        (row * 4 + u / 8, u % 8, 8)
    } else if u < split {
        (row * 2, u, split)
    } else {
        (row * 2 + 1, u - split, 32 - split)
    };
    if t == MossyBrick && let Some(moss) = moss(x, y) {
        return moss;
    }
    // The pointing runs almost flush through the middle. Soft chalk
    // crumbles along a bed, while basalt loses a short triangular flake.
    let chip = match t {
        BasaltBrick => id == 1 && u >= w - 3 && v >= h - 2 && u + v >= w + h - 4,
        DarkBrick => id == 6 && u == w - 1 && v >= h - 2,
        ChalkBrick => id == 4 && v == h - 1 && (6..=9).contains(&u),
        OchreBrick => id == 1 && v == 1 && u >= w - 3,
        KilnSide => false,
        _ => matches!((id, u, v), (2, 1..=2, 1) | (4, 1, 1..=2)),
    };
    if v == 0 || u == 0 || chip {
        let (head, tail) = [(4, 2), (5, 2), (6, 4), (3, 5)][id as usize % 4];
        let open = chip || if v == 0 { u < head || u >= w - tail } else { v <= 3 || v >= h - 2 || id == 3 };
        if !open {
            return finish(p[2], 0.345, 0.05);
        }
        if t == CinderBrick {
            let (coal, heat) = match (id, u, v) {
                (1, 2..=3, 0) | (3, 0, 4..=6) | (4, 0..=1, 1) => (0xE59850, 0.68),
                (1, _, 0) | (3, 0, 1..=9) | (4, 0..=3, _) | (5, 12.., 0) => (0xB55B37, 0.38),
                (0, 14.., 0) | (2, _, 0..=1) | (3, _, 0) | (5, 0, 8..) => (0x924431, 0.20),
                _ => (0x633632, 0.065),
            };
            return finish(coal, 0.18, 0.09).glow(heat);
        }
        return finish(p[if chip || u + v <= 1 && id % 3 == 2 { 0 } else { 1 }], 0.18, 0.045);
    }
    let field = [3usize, 4, 3, 2, 3, 3, 4, 3, 2, 3, 4, 3, 4, 3, 3, 2][id as usize];
    let level = [0.445, 0.46, 0.42, 0.43][id as usize % 4];

    // Follow the grain of the individual stone. Keep the bed exposed
    // through most of each face, even on the smallest firebricks.
    match (t, id, u, v) {
        (BasaltBrick, 0, 6..=11, 4..=5) | (BasaltBrick, 0, 4..=8, 6..=7)
        | (BasaltBrick, 3, 3..=6, 8..=10) | (BasaltBrick, 3, 5..=7, 6..=7) => return finish(p[4], 0.48, 0.14),
        (BasaltBrick, 1, 9..=13, 11) | (BasaltBrick, 1, 8..=9, 12..=13) => return finish(p[2], 0.37, 0.08),
        (ChalkBrick, 0, 1..=9, 2..=3) | (ChalkBrick, 0, 2..=5, 4..=5)
        | (ChalkBrick, 5, 7..=13, 3..=4) => return finish(p[4], 0.48, 0.035),
        (ChalkBrick, 4, 8..=12, 7) | (ChalkBrick, 4, 11..=14, 6) => return finish(p[2], 0.385, 0.025),
        (OchreBrick, 0 | 4, 2..=7, 5) | (OchreBrick, 0 | 4, 7..=11, 4)
        | (OchreBrick, 2, 8..=16, 7..=8) => return finish(p[2], 0.41, 0.04),
        (OchreBrick, 0, 5..=10, 3) | (OchreBrick, 2, 3..=10, 6) => return finish(p[5], 0.47, 0.06),
        (DarkBrick, 1, 8..=10, 3) | (DarkBrick, 1, 10..=12, 4) | (DarkBrick, 4, 4..=7, 5) => return finish(p[5], 0.48, 0.15),
        (KilnSide, 1 | 10, 2..=5, 2..=3) | (KilnSide, 12, 1..=3, 3..=4) => return finish(p[5], 0.47, 0.065),
        (FellBrick | MossyBrick | CinderBrick, 2, 6..=10, 7) | (FellBrick | MossyBrick | CinderBrick, 2, 9..=11, 6) => {
            return finish(p[1], 0.35, 0.045);
        }
        _ => {}
    }
    match (id, u, v) {
        (0 | 5, 3..=8, 1) | (2, 2..=5, 2) | (4, 1..=2, 3) => finish(p[field + 1], 0.435, gloss + 0.03),
        (1, 1..=4, 2..=3) | (3, 1..=7, 1..=2) => finish(p[field + 1], level + 0.035, gloss),
        _ if v == h - 1 && u >= w / 2 || v >= h - 3 && u >= w - 3 => finish(p[field - 1], level - 0.055, 0.055),
        _ => finish(p[field], level, gloss),
    }
}

// One mat rooted at the top joint, another trailing down the broken
// middle stretcher. The edge wraps from the right onto the next block.
fn moss(x: i32, y: i32) -> Option<Px> {
    const MOSS: [&[u8; 16]; 16] = [
        b"oo+++oo........o",
        b"ooooooo........o",
        b".xxoox..........",
        b"...ox.......oo..",
        b"..........oooo..",
        b"..........oo++oo",
        b".........oo++ooo",
        b".........xooxxoo",
        b"..........ox..xx",
        b".........oo.....",
        b".......ooo......",
        b"......ooox......",
        b"......xx........",
        b"................",
        b"................",
        b"ooooo..........o",
    ];
    let at = |x: i32, y: i32| MOSS[((y & 31) / 2) as usize][((x & 31) / 2) as usize];
    match at(x, y) {
        b'+' => Some(finish(0x909557, 0.555, 0.06)),
        b'o' if at(x, y + 1) == b'x' => Some(finish(0x506041, 0.45, 0.04)),
        b'o' => Some(finish(if at(x - 1, y - 1) == b'.' { 0x7D894F } else { 0x69784A }, 0.515, 0.055)),
        b'x' => Some(finish(0x525E49, 0.39, 0.035)),
        _ => None,
    }
}

/// Hand-fitted rubble. Match the stones across both borders. The narrow
/// ledges only run partway around a stone, with dark pockets at the forks.
pub(super) fn rubble() -> Art {
    const ROCKS: [&[u8; 16]; 16] = [
        b"aaabbbbbbccccddd",
        b"aaabbbbbbcccccdd",
        b"aaaabbbbccccccdd",
        b"aaaeeeeeffffffdd",
        b"ggeeeeeeefffffgg",
        b"gggeeeeefffffggg",
        b"ggggggghhhhhgggg",
        b"iigggghhhhhhhiii",
        b"iiijjjhhhhhhhiii",
        b"iiijjjjhhhkkkiii",
        b"iijjjjjkkkkkkkii",
        b"lljjjjjkkkkkkkll",
        b"llmmmmmmkkknnnll",
        b"llmmmmmmnnnnnnnl",
        b"aammmmmmbnnnnddd",
        b"aaabbbbbbcccdddd",
    ];
    detail(|x, y| {
        let at = |x: i32, y: i32| ROCKS[((y & 31) / 2) as usize][((x & 31) / 2) as usize];
        let rock = at(x, y);
        let shade = [3usize, 4, 3, 2, 3, 2, 3, 4, 3, 2, 3, 4, 4, 3][(rock - b'a') as usize];
        let right = at(x + 1, y) != rock;
        let below = at(x, y + 1) != rock;
        let (p, h) = match rock {
            b'e' | b'n' => ([0x585350, 0x6E645D, 0x7A7166, 0x8B8070, 0x998F7D, 0xABA089, 0xB9AA92], 0.455),
            _ => (FELL, if shade == 2 { 0.41 } else { 0.455 }),
        };
        match (x, y) {
            _ if right && below || below && at(x + 2, y) != rock => finish(FELL[0], 0.225, 0.04),
            _ if below => finish(p[1], 0.30, 0.045),
            _ if right => finish(p[2], 0.33, 0.045),
            (9..=14, 7) | (19..=22, 14) | (22..=24, 13) | (4..=8, 24) => finish(p[5], 0.47, 0.105),
            (13..=16, 10) | (14..=15, 9) | (2..=6, 15) | (9..=13, 27) => finish(p[shade - 1], 0.385, 0.055),
            _ if at(x, y + 2) != rock && at(x + 3, y + 3) != rock => finish(p[shade - 1], h - 0.055, 0.055),
            _ if at(x - 2, y - 2) != rock && at(x + 2, y - 1) == rock => finish(p[shade + 1], h + 0.035, 0.085),
            _ => finish(p[shade], h, 0.065),
        }
    })
}

pub(super) fn tiles() -> Art {
    detail(|x, y| {
        let (u, v) = (x % 16, y % 16);
        let id = (x / 16 + y / 16 * 2) as usize;
        let shade = [3, 4, 3, 3][id];
        match (u, v) {
            (1..=2, 1..=2) | (3, 1) if id == 2 => finish(FELL[1], 0.30, 0.075),
            (0, _) | (_, 0) => finish(FELL[if (5..=10).contains(&(u + v)) { 2 } else { 1 }], 0.34, 0.08),
            (1..=6, 1) if id != 2 => finish(FELL[shade + 1], 0.45, 0.19),
            (3..=6, 3) | (3..=4, 4) if id == 2 => finish(FELL[4], 0.43, 0.15),
            (9..=14, 15) | (15, 10..=15) => finish(FELL[shade - 1], 0.40, 0.115),
            _ if id == 0 && u + v <= 8 || id == 3 && (7..=12).contains(&u) && (4..=5).contains(&v) => {
                finish(FELL[4], 0.475, 0.235)
            }
            _ if id == 2 && u + v >= 21 => finish(FELL[2], 0.40, 0.115),
            _ => finish(FELL[shade], 0.44, 0.17),
        }
    })
}

/// A wind rose cut into an open field. Leave the tips in relief and
/// undercut each point on one side so the blades turn around the hub.
pub(super) fn carved() -> Art {
    const ROSE: [&[u8; 16]; 16] = [
        b"................",
        b".......aa.......",
        b"......baaa......",
        b"......bbaa......",
        b".....xbbbaa.....",
        b"....xxbbbaa.....",
        b"..aaaaxbbxxxbb..",
        b".aaaaaaxxbbbbbb.",
        b".bbbbbbxxaaaaaa.",
        b"..bbxxxbbxaaaa..",
        b".....aabbbxx....",
        b".....aabbbx.....",
        b"......aabb......",
        b"......aaab......",
        b".......aa.......",
        b"................",
    ];
    detail(|x, y| {
        let at = |x: i32, y: i32| ROSE[((y & 31) / 2) as usize][((x & 31) / 2) as usize];
        let (a, b) = (x.min(31 - x), y.min(31 - y));
        match at(x, y) {
            b'x' => finish(0x515154, 0.285, 0.05),
            b'b' => finish(FELL[1], 0.35, 0.075),
            b'a' if at(x - 1, y - 1) == b'.' => finish(FELL[5], 0.515, 0.16),
            b'a' => finish(FELL[4], 0.47, 0.12),
            _ if at(x - 1, y - 1) == b'b' => finish(FELL[5], 0.46, 0.14),
            _ if a + b == 7 && a.min(b) >= 2 => finish(FELL[1], 0.32, 0.07),
            _ if a + b < 7 => finish(FELL[2], 0.39, 0.085),
            _ => finish(FELL[3], 0.43, 0.105),
        }
    })
}

pub(super) fn pillar() -> Art {
    detail(|x, y| {
        // Four scooped flutes between two projecting mouldings. Most of
        // the light sits along the throat rather than the top of every rib.
        let u = (x % 8) as usize;
        match y {
            0..=2 | 28..=30 => {
                let lip = matches!((x, y), (4..=13 | 20..=23, 0) | (12..=23, 28));
                return finish(BASALT[if lip { 5 } else { 4 }], 0.52, 0.18);
            }
            3 | 31 => return finish(BASALT[2], 0.43, 0.11),
            4 => return finish(BASALT[0], 0.29, 0.07),
            27 => return finish(BASALT[1], 0.345, 0.10),
            _ => {}
        }
        let h = [0.33, 0.37, 0.46, 0.50, 0.50, 0.46, 0.40, 0.345][u];
        let shade = [1, 2, 4, 4, 3, 3, 2, 2][u];
        match (x, y) {
            (10..=12, 12..=13) | (10..=11, 14..=15) | (27..=28, 22) => finish(BASALT[2], 0.39, 0.09),
            (10..=11, 16) | (18, 8..=12) | (2..=3, 16..=21) => finish(BASALT[5], 0.48, 0.195),
            _ if y == 5 || y == 6 && u >= 4 => finish(BASALT[shade - 1], h - 0.035, 0.105),
            _ => finish(BASALT[shade], h, if u == 2 { 0.17 } else { 0.12 }),
        }
    })
}

pub(super) fn capital() -> Art {
    detail(|x, y| {
        let (a, b) = (x.min(31 - x), y.min(31 - y));
        let (near, far) = (a.min(b), a.max(b));
        let d = near.min((a + b - 5).div_euclid(2) + 1);
        let lit = x + y < 31;
        // Chamfer the octagon and stop the groove either side of the
        // four raised points. Its outline still reads on a bell plinth.
        match d {
            ..=-1 => finish(BASALT[1], 0.32, 0.08),
            0..=1 => finish(BASALT[2], 0.40, 0.11),
            2 if lit && far <= 11 => finish(BASALT[5], 0.49, 0.19),
            2..=4 => finish(BASALT[if lit { 4 } else { 3 }], 0.485, 0.15),
            5..=6 if far < 14 => finish(BASALT[if d == 5 { 1 } else { 0 }], 0.30, 0.075),
            _ if far == 15 || near + far >= 26 => finish(BASALT[if lit { 5 } else { 4 }], 0.515, 0.19),
            _ if far == 14 || near + far == 25 => finish(BASALT[1], 0.365, 0.105),
            _ => finish(BASALT[3], 0.43, 0.13),
        }
    })
}

pub(super) fn marble(checker: bool) -> Art {
    // Follow one seam of smoky calcite through the slab. The thin branch
    // breaks away for a few steps and dissolves into the pale ground.
    const VEIN: [i32; 32] = [
        23, 23, 22, 21, 19, 18, 18, 17, 17, 17, 16, 16, 15, 15, 15, 14,
        13, 12, 11, 9, 7, 5, 4, 3, 1, 0, -1, -3, -5, -6, -7, -8,
    ];
    detail(|x, y| {
        let dark = checker && x / 16 != y / 16;
        // Cut the checker from the pale end of the slab. Pair it with a
        // cool, lilac stone so the two still read as marble at a distance.
        let p: &[u32] = if dark {
            &[0x554966, 0x706185, 0x8377A1, 0x968CB7, 0xA39BC1]
        } else if checker {
            let m = pigments::MARBLE;
            &[m[0], m[1], m[3], 0xB1B0B5, m[5]]
        } else {
            &pigments::MARBLE
        };
        let (u, v) = (x % 16, y % 16);
        if checker && (u == 0 || v == 0) {
            // Flush brass wire. The worn stretches catch a little light.
            return finish(if (3..=6).contains(&(u + v)) { 0xC3A06B } else { 0xAD8C60 }, 0.41, 0.44);
        }
        let seam = (y - VEIN[x as usize]) & 31;
        let branch = match (x, y) {
            (8..=10, 15) | (10..=11, 14) | (11..=12, 13) | (12..=13, 11..=12) | (13..=14, 9..=10) => 1,
            (14..=16, 6..=8) | (16..=18, 5) | (19..=22, 4) => 2,
            _ => 3,
        };
        if !dark && seam == 0 && matches!(x, 6..=9 | 27..=28) {
            return finish(0xB59A72, 0.44, 0.38);
        }
        let i = match (x, seam) {
            (2..=5, 0) => 0,
            (0..=13 | 26..=31, 0) | (26..=29, 1) => 1,
            (0..=17 | 24..=31, 30..=31) | (14..=16 | 23..=25, 0) => 2,
            (3..=12, 1..=4) | (13..=15, 2..=3) | (23..=29, 2..=6) => 4,
            (16..=25, 17..=20) | (22..=31, 21..=22) => 2,
            _ => 3,
        };
        let shade = if branch < 3 { branch } else { i };
        finish(p[shade], [0.41, 0.425, 0.44, 0.455, 0.46][shade], if shade < 2 { 0.27 } else { 0.34 })
    })
}
