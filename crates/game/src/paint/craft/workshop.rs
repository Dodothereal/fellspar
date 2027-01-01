//! Furniture drawn to the actual crops used by the block models.

use super::super::brush::blend;
use super::*;

// A curl of heartwood and two lengths of open grain on each short board.
// The same strokes run vertically down a door and across a box lid.
pub(super) fn sawn(x: i32, y: i32, shade: usize) -> Px {
    let u = (x + [0, 9, 21, 14][(y / 8) as usize]) & 31;
    let (to, amount, h) = match (u, y % 8) {
        (3..=10, 4) | (10..=14, 3) | (14..=16, 2) | (22..=27, 5) => (shade - 1, 0.39, 0.417),
        (6..=9, 3) | (10..=13, 2) | (17..=23, 1..=2) => (shade + 1, 0.34, 0.448),
        _ => return finish(OAK[shade], 0.44, 0.10),
    };
    Px::new(blend(hex(OAK[shade]), hex(OAK[to]), amount), h).gloss(0.10)
}

pub(super) fn bench_top() -> Art {
    // Steel mallet with a lacquered handle, and an iron try square. A
    // short cast shadow grounds both tools without tracing every edge.
    const TOOLS: [&[u8; 16]; 16] = [
        b"................",
        b"................",
        b".....HH.....HS..",
        b"....HHhH....HS..",
        b"....SshhH...HS..",
        b".....SsshH..HS..",
        b"......SshH..HS..",
        b".....BrSs...HS..",
        b"....Rrk.....HS..",
        b"...Rrk......HS..",
        b"..Rrk.......HS..",
        b"..Bk....hhhhhh..",
        b"........SSSSSS..",
        b"................",
        b"................",
        b"................",
    ];
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let d = edge(u).min(edge(v));
        match TOOLS[v as usize][u as usize] {
            b'H' => finish(IRON[4], 0.54, 0.36),
            b'h' => finish(IRON[3], 0.53, 0.35),
            b'S' => finish(IRON[1], 0.47, 0.27),
            b's' => finish(IRON[2], 0.51, 0.30),
            b'R' => finish(0xA94E39, 0.51, 0.14),
            b'r' => finish(0x7B372C, 0.50, 0.13),
            b'k' => finish(0x552F2A, 0.48, 0.10),
            b'B' => finish(BRASS[3], 0.51, 0.29),
            _ if x > 0 && y > 0 && TOOLS[((y - 1) / 2) as usize][((x - 1) / 2) as usize] != b'.' => ink(OAK[1]),
            _ if edge(u) == 1 && edge(v) == 1 => finish(IRON[2], 0.46, 0.26),
            _ if d == 0 => finish(OAK[2], 0.40, 0.09),
            _ if y % 8 == 7 => finish(OAK[2], 0.37, 0.08),
            _ if matches!((x, y), (11..=14, 21) | (13..=16, 20) | (17..=20, 19)) => finish(OAK[4], 0.41, 0.10),
            _ => sawn(x, y, 3),
        }
    })
}

pub(super) fn bench_side() -> Art {
    detail(|x, y| {
        let u = x.min(31 - x);
        if y < 8 {
            // A measuring rule cut into the apron, between two iron ends.
            return match (u, y) {
                (0..=3, 0..=5) => finish(IRON[if y < 2 { 3 } else { 1 }], 0.47, 0.29),
                (4..=5, 2 | 3) => finish(BRASS[3], 0.48, 0.31),
                (_, 0) => ink(OAK[4]),
                (_, 6..=7) => finish(OAK[1], 0.36, 0.08),
                (_, 1..=4) if x % 8 == 0 => ink(OAK[1]),
                (_, 1..=2) if x % 4 == 0 => ink(OAK[2]),
                _ => sawn(x, y, 3),
            };
        }
        // Only the corner eight-pixel squares survive below the worktop.
        match (x % 8, y) {
            (3..=4, 25..=26) => finish(BRASS[3], 0.51, 0.29),
            (_, 24) => finish(IRON[3], 0.49, 0.30),
            (_, 25..=27) => finish(IRON[2], 0.48, 0.25),
            (_, 28) => finish(IRON[1], 0.42, 0.18),
            (_, 8..=9 | 31) | (6..=7, _) => finish(OAK[1], 0.39, 0.08),
            (0..=1, 10..=20) => ink(OAK[3]),
            _ => sawn(y, x, 2),
        }
    })
}

// The refractory arch stands just proud of the shared firebricks.
// Changing the fire lights the grate and sill without moving their relief.
pub(super) fn kiln_front(lit: bool) -> Art {
    const ARCH: [&[u8; 16]; 16] = [
        b"................",
        b"......MMMM......",
        b"....MMkkKKMM....",
        b"...MkkWKKWkkM...",
        b"..MkKSmmmmSKkM..",
        b"..kkmmaaaammkk..",
        b"..KmaaaaaaaamK..",
        b"..kmaaaaaaaamk..",
        b"..smaaaaaaaams..",
        b"..KmaaaaaaaamK..",
        b"..kmaaaaaaaamk..",
        b"..smggggggggms..",
        b".MkkkkkkkkkkkkM.",
        b"..SSSSSSSSSSSS..",
        b"...MMMMMMMMMM...",
        b"................",
    ];
    const FLAME: [&[u8; 8]; 6] = [
        b".....r..",
        b"....or..",
        b".r.roy..",
        b".o.oyyor",
        b"rooyywyo",
        b"oyywwyyo",
    ];
    detail(|x, y| {
        let (u, v) = (x as usize / 2, y as usize / 2);
        match ARCH[v][u] {
            b'M' => finish(0x714338, 0.35, 0.06),
            b'm' => finish(if lit && v >= 8 { 0x8B4931 } else { 0x47312D }, 0.32, 0.06),
            b'W' => finish(0xD6B38B, 0.51, 0.08),
            b'K' => finish(0xC7A17A, 0.49, 0.07),
            b'k' => finish(if lit && v == 12 { 0xD99B60 } else { 0xB48D6D }, 0.47, 0.07),
            b'S' => finish(0x9B735B, 0.43, 0.06),
            b's' => finish(0x875D49, 0.39, 0.05),
            b'g' if x % 4 < 2 => finish(IRON[if y == 22 { 2 } else { 1 }], 0.38, 0.20),
            b'g' => finish(if lit { 0xC16132 } else { 0x33272A }, 0.27, 0.06).glow(if lit { 0.60 } else { 0.0 }),
            b'a' => {
                let (c, glow) = if lit {
                    match FLAME[v - 5][u - 4] {
                        b'r' => (0xAC472B, 0.37),
                        b'o' => (0xD97532, 0.63),
                        b'y' => (0xECAB4C, 0.78),
                        b'w' => (0xF5D888, 0.91),
                        _ => (0x572B27, 0.12),
                    }
                } else {
                    let ash = matches!((u, v), (4..=6, 10) | (6..=8, 9) | (8..=10, 10));
                    (if ash { 0x514041 } else { 0x2A2226 }, 0.0)
                };
                finish(c, 0.27, 0.06).glow(glow)
            }
            _ => stone::brick(Tex::KilnSide, x, y),
        }
    })
}

pub(super) fn kiln_top() -> Art {
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let (d, r) = (u.min(v), u + v);
        match (d, r) {
            (5.., 11..) => finish(0x292326, 0.25, 0.04),
            (4.., 9..) => finish(0x503B37, 0.33, 0.07),
            (3.., 8..) if u == v => finish(0x825A48, 0.39, 0.06),
            (3.., 7..) => finish(if x + y < 31 { 0xC39B76 } else { 0xA97E60 }, 0.48, 0.07),
            (2.., 6..) => finish(0x744C3C, 0.37, 0.07),
            _ => stone::brick(Tex::KilnSide, x, y),
        }
    })
}

pub(super) fn anvil(top: bool) -> Art {
    detail(|x, y| {
        if top {
            // The strike face runs down the middle sixteen rows or columns.
            // One hardy hole survives either crop. Only its lower lip and
            // the few peened facets on the face catch a sharp reflection.
            return match (x, y) {
                (4..=7, 14..=17) | (14..=17, 4..=7) => finish(IRON[0], 0.30, 0.14),
                (4..=8, 18) | (8, 14..=17) | (14..=17, 8) | (18, 4..=8) => finish(IRON[4], 0.46, 0.33),
                (11..=14, 17) | (15..=17, 16) | (21..=23, 12) => finish(IRON[4], 0.45, 0.39),
                (11..=14, 16) | (15..=17, 15) | (20..=22, 11) => finish(IRON[2], 0.42, 0.28),
                (0..=1 | 30..=31, _) | (_, 0..=1 | 30..=31) => finish(IRON[2], 0.42, 0.26),
                (2..=10, 9..=11) | (4..=11, 12..=13) | (9..=14, 10..=11) => finish(0x999F9E, 0.47, 0.36),
                _ if x + y >= 45 => finish(0x72787B, 0.46, 0.30),
                _ => finish(IRON[3], 0.46, 0.34),
            };
        }
        let i = match y {
            0..=1 if (9..=12).contains(&x) => 3,
            0..=1 => 4,
            2..=6 | 24..=25 => 3,
            7..=9 | 26..=29 => 2,
            11..=13 | 31 => 0,
            15..=21 if (12..=15).contains(&x) => 2,
            _ => 1,
        };
        finish(IRON[i], [0.34, 0.38, 0.43, 0.46, 0.49][i], [0.12, 0.17, 0.22, 0.30, 0.37][i])
    })
}

pub(super) fn coffer(t: Tex) -> Art {
    // The proud lid uses rows 4..12 around all four edges. Its straps
    // continue down the inset body at x=6..10 and x=22..26.
    const LOCK: [&[u8; 6]; 6] = [b"..yy..", b".HYYH.", b"hY##Yh", b"hY##Yh", b".y##y.", b".hhhh."];
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let a = edge(u);
        let lid = t == Tex::CofferTop;
        if t == Tex::CofferFront && (5..11).contains(&u) && (6..12).contains(&v) {
            match LOCK[(v - 6) as usize][(u - 5) as usize] {
                b'H' => return finish(BRASS[4], 0.53, 0.30),
                b'Y' => return finish(BRASS[4], 0.52, 0.35),
                b'y' => return finish(BRASS[3], 0.49, 0.29),
                b'h' => return finish(BRASS[1], 0.47, 0.26),
                b'#' => return finish(IRON[0], 0.32, 0.11),
                _ => {}
            }
        }
        if lid && (7..=8).contains(&u) && v == 5 {
            return finish(BRASS[3], 0.50, 0.30);
        }
        if a == 3 || a == 4 {
            return match (x % 8, v) {
                (0 | 7, 3 | 13) => finish(BRASS[3], 0.52, 0.31),
                (_, 15) => finish(IRON[0], 0.39, 0.18),
                (6, _) => finish(IRON[3], 0.49, 0.31),
                (1, _) => finish(IRON[1], 0.45, 0.22),
                _ => finish(IRON[2], 0.48, 0.28),
            };
        }
        if lid {
            match y {
                0..=1 | 11 | 30..=31 => finish(OAK[1], 0.37, 0.08),
                4..=5 => ink(OAK[4]),
                10 | 21 => finish(OAK[2], 0.39, 0.08),
                _ if a == 0 => ink(OAK[2]),
                _ => sawn(x, y, 3),
            }
        } else {
            match y {
                12..=13 | 30..=31 => finish(OAK[0], 0.36, 0.07),
                28..=29 => finish(IRON[1], 0.46, 0.23),
                21 => finish(OAK[1], 0.39, 0.08),
                _ if a <= 2 => ink(OAK[1]),
                _ => sawn(x, y, if y < 21 { 3 } else { 2 }),
            }
        }
    })
}

pub(super) fn bedroll(top: bool) -> Art {
    // A single woven lozenge survives the pillow on any of the four ends.
    // The side has just eight pixels of folded wool and stitched binding.
    const WOOL: [u32; 5] = [0x62343C, 0x833D42, 0xA14B49, 0xB35C52, 0xBE6C5B];
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        if top {
            let r = 14 - u - v;
            if r == 3 || (u == 7 && v == 7) {
                return finish(if r == 3 { 0xCC935F } else { 0xE2B77B }, 0.46, 0.03);
            }
            if (u == 7 && v == 3) || (v == 7 && u == 3) {
                return finish(0xC87D5B, 0.45, 0.03);
            }
            let i = match (u, v) {
                (2, _) | (_, 0) => 0,
                (3, _) | (_, 1) => 1,
                (_, 2) => 4,
                _ if r <= 2 => 1,
                _ if matches!((x, y), (8..=10, 6..=11) | (19..=23, 21..=25) | (12..=15, 23..=25)) => 3,
                _ => 2,
            };
            return finish(WOOL[i], [0.37, 0.40, 0.44, 0.47, 0.45][i], 0.025);
        }
        let i = match (x, y) {
            (_, 30..=31) => 0,
            (5..=7 | 24..=26, 24..=29) => 1,
            (_, 25..=26) => 3,
            (_, 29) => 1,
            _ => 2,
        };
        finish(WOOL[i], 0.38 + 0.025 * i as f32, 0.025)
    })
}

pub(super) fn loom() -> Art {
    detail(|x, y| {
        let u = x.min(31 - x);
        match (u, y) {
            (2..=3, 2..=3 | 28..=29) => finish(BRASS[3], 0.50, 0.30),
            (0..=1, _) | (_, 0..=1 | 30..=31) => finish(OAK[1], 0.40, 0.09),
            (2..=3, _) => sawn(y, x, 3),
            (_, 2..=3 | 28..=29) => sawn(x, y, 3),
            // Six paired bundles of linen drawn over a dark walnut beam.
            (_, 4..=13) => {
                let p = match x % 4 {
                    1..=2 if y == 4 || y >= 12 => 0xAD8963,
                    1 => 0xD6BF94,
                    2 => 0xC5AC83,
                    _ => 0x644739,
                };
                finish(p, 0.39, 0.04)
            }
            // A shuttle wound with red yarn rests above the woven cloth.
            (12.., 14..=16) => finish(0xAB5140, 0.51, 0.06),
            (8.., 14..=15) => finish(OAK[4], 0.51, 0.13),
            (_, 14..=17) => finish(OAK[2], 0.46, 0.12),
            (_, 18..=19 | 26..=27) => finish(0x376663, 0.40, 0.03),
            _ => {
                let step = (u / 2 - 2) % 4;
                let row = y / 2 - 10;
                let c = if row == step.min(4 - step) { 0xD3AD70 } else { 0x508781 };
                finish(c, 0.43, 0.03)
            }
        }
    })
}

pub(super) fn wick() -> Art {
    // At either mounting height the flame crosses the middle of the
    // stick. Wall brackets can also sample the outermost eight columns.
    detail(|x, y| {
        let u = if (12..20).contains(&x) { x - 12 } else { x % 8 };
        let a = u.min(7 - u);
        match (a, y) {
            (3, 8..=16) | (2, 12..=15) => finish(0xF5D798, 0.46, 0.10).glow(0.90),
            (1.., 6..=17) => finish(0xEEAF54, 0.44, 0.09).glow(0.76),
            (_, 0..=19) => finish(0xD47635, 0.42, 0.08).glow(0.54),
            (_, 20..=21) => finish(BRASS[if u < 3 { 4 } else { 3 }], 0.50, 0.30),
            (_, 22..=23) => finish(IRON[1], 0.43, 0.20),
            (_, 24..=29) => sawn(y, x, if u < 3 { 3 } else { 2 }),
            _ => ink(OAK[1]),
        }
    })
}

pub(super) fn lantern(shade: u32, light: u32, core: u32) -> Art {
    // Both mounts show the same central window. Choose the cut by the
    // hue of the glass so the four lamps also read by shape in the dark.
    let [r, g, b] = hex(light);
    let pane = if g > r && g > b {
        // Fen leaf
        [b"001111", b"012332", b"123432", b"134321", b"132210", b"111000"]
    } else if b > r {
        // Tide crest
        [b"001110", b"012321", b"123223", b"334433", b"223321", b"011110"]
    } else if b > g {
        // Rose petals
        [b"011110", b"132231", b"233332", b"134431", b"013310", b"001100"]
    } else {
        // Amber flame
        [b"001200", b"012310", b"013321", b"123432", b"124431", b"012210"]
    };
    let glass = [
        hex(shade),
        blend(hex(shade), hex(light), 0.45),
        hex(light),
        blend(hex(light), hex(core), 0.36),
        hex(core),
    ];
    detail(|x, y| {
        let u = x.min(31 - x);
        let v = y.min(35 - y);
        let i = match (u, v) {
            (8..=9, _) | (_, 4..=5) => {
                let f = match (x, y) {
                    (8, 8..=15) | (_, 4 | 30) => 3,
                    (8..=9, _) | (_, 5) => 2,
                    _ => 1,
                };
                return finish(IRON[f], 0.49, 0.31);
            }
            (10 | 11, 10..=11) | (14.., 6..=7) => return finish(BRASS[3], 0.52, 0.32),
            // These rails meet the top of the standing body and the
            // bottom of the hanging body, closing the glass on both.
            (10.., 12) => return finish(IRON[1], 0.47, 0.27),
            (10.., 13..) => (pane[((y - 12) / 2) as usize][((x - 10) / 2) as usize] - b'0') as usize,
            (12.., 8..) => 1,
            (14.., 0..=3) => 2, // The lantern on the crown of the Vigil Bell.
            _ => 0,
        };
        Px::new(glass[i], [0.37, 0.39, 0.42, 0.44, 0.45][i]).gloss(0.26).glow([0.24, 0.38, 0.54, 0.70, 0.90][i])
    })
}

pub(super) fn cap() -> Art {
    tile(|x, y| {
        let (u, v) = (edge(x), edge(y));
        match (u, v) {
            (7, 7) => finish(BRASS[if y == 7 { 4 } else { 3 }], 0.53, 0.35),
            (6.., 1 | 5) => finish(BRASS[if x < 8 { 3 } else { 2 }], 0.49, 0.30),
            (6.., 0 | 4) => finish(IRON[2], 0.45, 0.27),
            _ if u.min(v) == 5 && x + y < 15 => finish(IRON[3], 0.47, 0.30),
            _ if u.min(v) > 4 => finish(IRON[2], 0.43, 0.24),
            _ => finish(IRON[1], 0.38, 0.20),
        }
    })
}

pub(super) fn door(t: Tex) -> Art {
    let iron = t == Tex::DoorIron;
    let hatch = t == Tex::HatchWood;
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let (a, b) = (edge(u), edge(v));
        let d = a.min(b);
        if hatch {
            // A broad recessed pull below the two transverse braces.
            match (x, y) {
                (11..=20, 22..=23) => return finish(BRASS[4], 0.53, 0.33),
                (11..=12 | 19..=20, 24..=25) => return finish(BRASS[2], 0.49, 0.26),
                (10..=21, 21..=25) => return finish(IRON[1], 0.36, 0.18),
                (5..=6 | 25..=26, 6..=7 | 17..=18) => return finish(BRASS[3], 0.50, 0.30),
                (2..=29, 5..=8 | 16..=19) => return finish(OAK[1], 0.48, 0.12),
                _ => {}
            }
        } else {
            match (u, v) {
                (12..=13, 8) => return finish(BRASS[4], 0.54, 0.35),
                (12..=13, 9) => return finish(BRASS[3], 0.51, 0.31),
                (12..=13, 10) | (11, 8..=9) => return finish(IRON[1], 0.46, 0.23),
                (1, 2 | 12) => return finish(IRON[3], 0.52, 0.30),
                (0..=4, 2 | 12) | (0..=2, 3 | 13) => return finish(IRON[1], 0.49, 0.24),
                _ => {}
            }
        }
        if iron && (3..=6).contains(&v) && (3..=12).contains(&u) {
            return match (u, v) {
                (_, 3 | 6) => finish(IRON[1], 0.39, 0.22),
                (5 | 7 | 8 | 10, _) => finish(IRON[3], 0.47, 0.32),
                _ => finish(IRON[0], 0.34, 0.11).alpha(0.0),
            };
        }
        if t == Tex::DoorLantern {
            let r = 7 - a + (v - 5).abs();
            match r {
                0 => return finish(BRASS[4], 0.53, 0.34),
                1 => return finish(BRASS[2], 0.51, 0.27),
                2 => return finish(OAK[0], 0.38, 0.13),
                _ => {}
            }
        }
        if d == 0 {
            return finish(if iron { IRON[1] } else { OAK[0] }, 0.36, 0.14);
        }
        let brace = !hatch && (16..=19).contains(&y);
        if iron {
            let i = match (x, y) {
                _ if d == 1 || brace => 3,
                (5..=6 | 25..=26, 20..=27) | (_, 15) => 1,
                (8..=14, 21..=22) | (9..=11, 23..=24) => 3,
                _ => 2,
            };
            return finish(IRON[i], if d == 1 || brace { 0.48 } else { 0.42 }, 0.25);
        }
        if d == 1 || brace {
            return finish(OAK[2], 0.48, 0.12);
        }
        if x % 8 == 0 || !hatch && y == 15 {
            return finish(OAK[1], 0.37, 0.08);
        }
        sawn(y, x, 3)
    })
}

pub(super) fn ladder() -> Art {
    detail(|x, y| {
        let rail = edge(x / 2);
        match (rail, y % 8) {
            (0, _) => ink(OAK[2]).alpha(0.0),
            (2, 3..=4) => finish(IRON[2], 0.50, 0.27),
            (_, 2) => finish(OAK[4], 0.48, 0.13),
            (_, 3..=4) => sawn(x, y, 3),
            (_, 5) => finish(OAK[1], 0.39, 0.09),
            (2..=3, _) => finish(OAK[[3, 2, 2, 1][(x % 4) as usize]], 0.43, 0.10),
            _ => ink(OAK[2]).alpha(0.0),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanterns_keep_different_lit_shapes_in_both_mounts() {
        use Tex::*;
        let mut panes = std::collections::HashSet::new();
        for t in [LanternWarm, LanternCyan, LanternRose, LanternGreen] {
            let a = paint(t).unwrap();
            let mut shape = Vec::new();
            // Only rows 12..24 are present on both models.
            for row in &a.glow.as_chunks::<32>().0[12..24] {
                assert_eq!((row[8], row[23]), (0.0, 0.0));
                shape.extend(row[10..22].iter().map(|&g| g > 0.65));
            }
            assert!(shape.iter().filter(|&&lit| lit).count() >= 16, "{t:?}");
            assert!(panes.insert(shape), "{t:?} lost its cut glass");
        }
    }
}
