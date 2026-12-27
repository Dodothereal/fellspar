//! Furniture drawn to the actual crops used by the block models.

use super::super::brush::{blend, tone};
use super::*;

// Warm grain running the length of the shorter planks used for furniture.
// The same strokes run vertically down a door and across a box lid.
pub(super) fn sawn(x: i32, y: i32, shade: usize) -> Px {
    let u = (x + [0, 7, 18, 12][(y / 8) as usize]) & 31;
    match (u, y % 8) {
        (4..=10, 3) | (11..=14, 2) | (25..=29, 5) => finish(OAK[shade - 1], 0.38, 0.12),
        (5..=8, 4) | (11..=13, 3) | (21..=25, 6) => finish(OAK[shade + 1], 0.49, 0.24),
        (16..=21, 1..=2) | (14..=17, 3) => Px::new(blend(hex(OAK[shade]), hex(OAK[shade + 1]), 0.48), 0.48).gloss(0.20),
        _ => finish(OAK[shade], 0.45, 0.16),
    }
}

pub(super) fn bench_top() -> Art {
    // A forged mallet, red handle and steel try square on a scored worktop.
    const TOOLS: [&[u8; 16]; 16] = [
        b"................",
        b"................",
        b".....##.....###.",
        b"....#WS#....#S#.",
        b"....#SHS#...#H#.",
        b".....#SHS#..#S#.",
        b"......#SHW#.#H#.",
        b".....#r#HS#.#S#.",
        b"....#rrk##..#H#.",
        b"...#rrk#....#S#.",
        b"..#rrk#.....#H#.",
        b"..#ok#..#####S#.",
        b"...##...#WHSHS#.",
        b"........#######.",
        b"................",
        b"................",
    ];
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let d = edge(u).min(edge(v));
        match TOOLS[v as usize][u as usize] {
            b'#' => recess(IRON[0]),
            b'W' => finish(IRON[5], 0.66, 0.75),
            b'S' => finish(IRON[4], 0.61, 0.66),
            b'H' => finish(IRON[3], 0.53, 0.58),
            b'r' => finish(0xBE492C, 0.59, 0.19),
            b'k' => finish(0x792D26, 0.49, 0.14),
            b'o' => stud(&BRASS, x, y),
            _ if edge(u) == 1 && edge(v) == 1 => stud(&IRON, x, y),
            _ if d == 0 => ink(OAK[if x + y < 31 { 2 } else { 1 }]),
            _ if y % 8 == 7 => recess(OAK[2]),
            _ if y % 8 == 0 || (v == 14 && x % 4 == 2) => ink(OAK[5]),
            _ => sawn(x, y, 4),
        }
    })
}

pub(super) fn bench_side() -> Art {
    detail(|x, y| {
        let u = edge(x / 2);
        if y < 8 {
            return match y {
                0 => ink(OAK[5]),
                7 => recess(OAK[0]),
                1..=6 if u < 2 => metal(IRON[if y == 1 || x % 4 == 1 { 3 } else { 1 }]),
                2 | 3 if u == 2 => stud(&BRASS, x, y),
                1..=4 if x % 4 == 0 && u > 2 => ink(OAK[1]),
                1..=2 if x % 2 == 0 && u > 2 => ink(OAK[2]),
                1..=4 => ink(OAK[4]),
                _ => ink(OAK[2]),
            };
        }
        // Only the four corner squares survive below the worktop.
        match (x % 8, y) {
            (3..=4, 25..=26) => stud(&BRASS, x - 1, y - 1),
            (_, 24) => finish(IRON[4], 0.56, 0.71),
            (_, 25..=27) => finish(IRON[2], 0.58, 0.49),
            (_, 28) => recess(IRON[0]),
            (_, 8..=9 | 31) | (7, _) => recess(OAK[0]),
            (0, _) => ink(OAK[4]),
            (1..=2, 10..=18) | (4, 20..=23) => ink(OAK[3]),
            (6, _) => ink(OAK[1]),
            _ => sawn(y, x, 2),
        }
    })
}

// A firebrick dome with pale refractory voussoirs, a soot-dark arch and
// deep-set grate. The lit version changes only the firebox and bounced light.
pub(super) fn kiln_front(lit: bool) -> Art {
    const ARCH: [&[u8; 16]; 16] = [
        b"................",
        b"......kkkk......",
        b"....kkSSSSkk....",
        b"...kWWKwwKWWk...",
        b"..kWKSksskSKWk..",
        b"..kSkkaaaakkSk..",
        b".kWKkaaaaaakKWk.",
        b".kSkaaaaaaaakSk.",
        b".kkkaaaaaaaakkk.",
        b".kWkaaaaaaaakWk.",
        b".kSkaaaaaaaakSk.",
        b".kskggggggggksk.",
        b".kWWWWWWWWWWWwk.",
        b".kSSSSSSSSSSSsk.",
        b"..kkkkkkkkkkkk..",
        b"................",
    ];
    const FLAME: [&[u8; 8]; 6] = [b"....r...", b".r..o..r", b".o.ryr..", b"royoyyor", b"oyyyyoyo", b"ywyywwyy"];
    detail(|x, y| {
        let (u, v) = (x as usize / 2, y as usize / 2);
        match ARCH[v][u] {
            b'k' => recess(0x352031),
            b'W' => finish(if lit && v == 12 { 0xFFD593 } else { 0xF5D29B }, 0.60, 0.21),
            b'w' => finish(0xFFEBB8, 0.55, 0.24),
            b'K' => finish(0x815042, 0.32, 0.12),
            b'S' => finish(0xC8956C, 0.53, 0.17),
            b's' => finish(0xA36855, 0.40, 0.13),
            b'g' if x % 4 < 2 => metal(IRON[if y == 22 { 3 } else { 1 }]),
            b'g' if lit => recess(0xFF812C).glow(0.82),
            b'a' if lit => {
                let (c, glow) = match FLAME[v - 5][u - 4] {
                    b'r' => (0xDA391B, 0.57),
                    b'o' => (0xFF791B, 0.87),
                    b'y' => (0xFFCA35, 0.96),
                    b'w' => (0xFFF9B2, 1.0),
                    _ => (0x6C2022, 0.18),
                };
                recess(c).glow(glow)
            }
            b'a' if v >= 9 => {
                let ash = ((u + v) % 3 == 0) || (v == 10 && u % 3 == 0);
                recess(if ash { 0x51404A } else { 0x2F2431 })
            }
            b'a' | b'g' => recess(0x170F1D),
            _ => stone::brick(Tex::KilnSide, x, y),
        }
    })
}

pub(super) fn kiln_top() -> Art {
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let lit = x + y < 31;
        let ring = u.min(v).min((u + v) / 2 - 1);
        match ring {
            2 => recess(0x552432),
            3 if u == v => recess(0x815042),
            3 => finish(if lit { 0xF5D29B } else { 0xC8956C }, 0.54, 0.16),
            4 => metal(IRON[if lit { 3 } else { 1 }]),
            5 => recess(0x362133),
            6.. => finish(0x170F1D, 0.10, 0.05),
            _ => stone::brick(Tex::KilnSide, x, y),
        }
    })
}

pub(super) fn anvil(top: bool) -> Art {
    detail(|x, y| {
        let u = edge(x / 2);
        if top {
            // Strike face spans the middle eight rows or columns.
            let v = edge(y / 2);
            return match (x, y) {
                (4..=7, 14..=17) | (14..=17, 4..=7) => finish(IRON[0], 0.12, 0.13),
                (4..=8, 18) | (8, 14..=17) | (18, 4..=8) | (14..=17, 8) => finish(IRON[4], 0.43, 0.68),
                (11..=14, 17) | (15..=16, 16) | (19..=20, 13) => finish(IRON[5], 0.54, 0.84),
                (10..=13, 16) | (14..=15, 15) | (18..=19, 12) | (23..=25, 19) => finish(IRON[2], 0.46, 0.43),
                _ if u.min(v) == 0 => finish(IRON[2], 0.38, 0.47),
                _ if x + y < 22 || (29..=31).contains(&(x + y)) => finish(IRON[4], 0.56, 0.76),
                _ if x + y > 45 => finish(IRON[2], 0.50, 0.47),
                _ => metal(IRON[3]),
            };
        }
        let i = match y {
            0..=1 => 5,
            2..=3 => 4,
            4..=8 | 24..=25 => 3,
            9..=10 | 26..=29 => 2,
            14..=21 if u == 5 || u == 7 => 2,
            11 | 12 | 31 => 0,
            _ => 1,
        };
        let nick = matches!((x, y), (9..=11, 1..=2) | (21..=22, 6) | (17..=21, 25));
        if nick {
            return finish(IRON[i - 1], 0.41, 0.44);
        }
        finish(IRON[i], [0.23, 0.32, 0.41, 0.51, 0.57, 0.54][i], 0.37 + 0.07 * i as f32)
    })
}

pub(super) fn coffer(t: Tex) -> Art {
    // The proud lid exposes rows 2..6 around all four edges. Its two iron
    // bands align with those on the inset body (columns 2..14, rows 6..16).
    const LOCK: [&[u8; 6]; 6] = [b"######", b"#WWWH#", b"#Y##Y#", b"#Y##Y#", b"#hYyh#", b".####."];
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let a = edge(u);
        let lid = t == Tex::CofferTop;
        if t == Tex::CofferFront && (5..11).contains(&u) && (6..12).contains(&v) {
            match LOCK[(v - 6) as usize][(u - 5) as usize] {
                b'#' => return recess(IRON[0]),
                b'W' => return metal(BRASS[5]),
                b'H' => return metal(BRASS[4]),
                b'Y' => return metal(BRASS[3]),
                b'y' => return metal(BRASS[2]),
                b'h' => return metal(BRASS[1]),
                _ => {}
            }
        }
        if lid && (7..=8).contains(&u) && edge(v) == 5 {
            return finish(BRASS[if y % 2 == 0 { 4 } else { 2 }], 0.64, 0.65);
        }
        if a == 3 || a == 4 {
            return match (x % 8, v) {
                (0 | 7, 3 | 7 | 13) => stud(&BRASS, x + 1, y),
                (_, 5 | 15) => finish(IRON[0], 0.33, 0.26),
                (6, _) => finish(IRON[if y < 9 { 4 } else { 3 }], 0.50, 0.66),
                (1, _) => finish(IRON[1], 0.40, 0.37),
                (7, _) => metal(IRON[3]),
                _ => metal(IRON[2]),
            };
        }
        if lid {
            match v {
                0 | 5 | 15 => recess(OAK[0]),
                2 | 14 => ink(OAK[4]),
                4 | 12 => ink(OAK[2]),
                _ if a == 0 => ink(OAK[1]),
                _ if y % 8 == 7 => recess(OAK[1]),
                _ => sawn(x, y, if (u + v * 3) % 8 < 3 { 4 } else { 3 }),
            }
        } else {
            match v {
                6 | 15 => recess(OAK[0]),
                14 => metal(IRON[1]),
                _ if a <= 2 => ink(OAK[1]),
                _ if y % 8 == 4 => recess(OAK[1]),
                _ if y % 8 == 5 => ink(OAK[4]),
                _ => sawn(x, y, if (u + v * 4) % 7 < 2 { 2 } else { 3 }),
            }
        }
    })
}

pub(super) fn bedroll(top: bool) -> Art {
    detail(|u, v| {
        let (x, y) = (u / 2, v / 2);
        let a = edge(x);
        let fold = (x + 2) % 6;
        let zig = fold.min(5 - fold);
        let hem = if top { a == 2 || y == 15 } else { y == 15 };
        let shade = match (y, top) {
            _ if hem => 0x632538,
            (3 | 13, true) => 0xED9950,
            (12..=14, false) if x % 4 == 2 => 0xF5C282,
            _ if top && y == 8 + zig => 0xFFE2A4,
            _ if top && (y == 7 + zig || y == 9 + zig) => 0x8B2C40,
            _ if a == 3 || y == 12 || x % 5 == 0 => 0xDD554A,
            _ => 0xB73542,
        };
        let embroidered = top && (y == 8 + zig || y == 3 || y == 13);
        let (k, h) = if hem {
            if u % 4 < 2 && y == 15 { (1.24, 0.39) } else { (0.90, 0.32) }
        } else if embroidered {
            if v % 2 == 0 { (1.07, 0.57) } else { (0.94, 0.52) }
        } else {
            match (x, y) {
                (3..=4, 4..=8) | (9..=10, 10..=12) | (6, 12..=14) => (1.08, 0.53),
                (5, 5..=7) | (11, 9..=12) | (12, 12..=14) => (0.84, 0.37),
                _ => (1.0, 0.46),
            }
        };
        Px::new(tone(hex(shade), k), h).gloss(0.03)
    })
}

pub(super) fn loom() -> Art {
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let a = edge(u);
        let zig = (a - 2) % 4;
        match (a, v) {
            (1, 1 | 14) => stud(&BRASS, x, y),
            (0, _) | (_, 0 | 15) => finish(OAK[1], 0.29, 0.13),
            (1, _) => sawn(y, x, 4),
            (_, 1 | 14) => sawn(x, y, 4),
            (_, 2) if x % 3 != 1 => ink(0xB59468),
            (_, 2..=6) => match x % 3 {
                0 => ink(0xF8E8B3),
                1 => ink(0xB99476),
                _ => recess(0x462637),
            },
            (3..=4, 7) => finish(OAK[5], 0.62, 0.27),
            (5.., 7) => finish(0xE98643, 0.60, 0.24),
            (_, 7..=8) => ink(OAK[2]),
            (_, 9 | 13) => ink(0xF2AA40),
            _ if v == 10 + zig.min(4 - zig) => finish(0xFFE7AF, 0.48, 0.06),
            _ if x % 2 == 1 => finish(0x22666B, 0.33, 0.04),
            _ => finish(0x43A699, 0.38, 0.04),
        }
    })
}

pub(super) fn wick() -> Art {
    // Floor-mounted wicks sample rows 6..16. Wall mounts sample 2..12.
    // The top face of a standing wick takes its flame from the central 4x4.
    tile(|x, y| {
        let centre = edge(x) == 7;
        match y {
            0..=7 => finish(if centre { 0xFFF9CA } else { 0xFFC040 }, 0.47, 0.32).glow(0.94),
            8..=9 => finish(if centre { 0xFFAE2A } else { 0xFA681D }, 0.37, 0.23).glow(0.77),
            10 => metal(BRASS[if x % 4 == 3 { 4 } else { 3 }]),
            11 => finish(IRON[1], 0.41, 0.49),
            12..=14 => finish(OAK[if x % 4 == 2 { 4 } else { 2 }], 0.47, 0.16),
            _ => ink(OAK[1]),
        }
    })
}

pub(super) fn lantern(shade: u32, light: u32, core: u32) -> Art {
    detail(|u, v| {
        let (x, y) = (u / 2, v / 2);
        // The two mounting heights overlap in rows 6..12. Keep the hanging
        // and standing versions equally bright without moving the glow.
        let a = edge(x);
        let (pigment, glow, gloss) = match (a, y) {
            (4, _) | (_, 2 | 15) => {
                let i = match (u, v) {
                    (8 | 22, 8..=11 | 24..=26) | (_, 4) => 4,
                    (8, _) | (_, 30) => 2,
                    (22, _) => 1,
                    _ => 0,
                };
                return finish(IRON[i], 0.53 + 0.02 * i as f32, 0.52);
            }
            (5, 6 | 11) | (7, 3 | 14) => return stud(&BRASS, u, v),
            (7, 7..=10) | (6, 8..=9) => (core, 0.96, 0.72),
            (5.., 7..=10) | (6.., 4..=13) => (light, 0.77, 0.68),
            _ => (shade, 0.46, 0.60),
        };
        let (c, h) = match (u, v) {
            (10 | 21, _) | (_, 6 | 29) => (blend(hex(pigment), hex(shade), 0.46), 0.31),
            (12, 10..=13) | (13, 9..=10) | (18, 22..=23) => (blend(hex(pigment), hex(core), 0.55), 0.42),
            (14..=17, 12..=23) => (hex(pigment), 0.52),
            _ => (hex(pigment), 0.42),
        };
        Px::new(c, h).glow(glow).gloss(gloss)
    })
}

pub(super) fn cap() -> Art {
    tile(|x, y| {
        let (u, v) = (edge(x), edge(y));
        match (u, v) {
            (7, 7) => finish(BRASS[if x + y < 15 { 4 } else { 2 }], 0.67, 0.72),
            (6.., 1 | 5) => finish(BRASS[if x < 8 { 3 } else { 2 }], 0.54, 0.56),
            (6.., 0 | 4) => finish(IRON[3], 0.49, 0.62),
            _ if u.min(v) == 5 => finish(IRON[if x + y < 15 { 4 } else { 2 }], 0.54, 0.58),
            _ => finish(IRON[1], 0.35, 0.44),
        }
    })
}

pub(super) fn door(t: Tex) -> Art {
    let iron = t == Tex::DoorIron;
    let hatch = t == Tex::HatchWood;
    let p = if iron { IRON } else { OAK };
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let d = edge(u).min(edge(v));
        let grip = if hatch { (6..=9).contains(&u) && (11..=12).contains(&v) } else { (12..=13).contains(&u) && (8..=9).contains(&v) };
        if grip {
            let i = [5, 4, 3, 1][(y % 4) as usize];
            return finish(BRASS[i], 0.67, 0.72);
        }
        if iron && (3..=6).contains(&v) && (3..=12).contains(&u) {
            return match (u, v) {
                (_, 3 | 6) => finish(IRON[1], 0.35, 0.45),
                (5 | 7 | 8 | 10, _) => metal(IRON[if x % 2 == 0 { 4 } else { 2 }]),
                _ => recess(IRON[0]).alpha(0.0),
            };
        }
        if !iron && !hatch && v <= 7 && (u - 7).abs() + (v - 5).abs() <= 2 {
            return match (u, v) {
                (7, 5) => stud(&BRASS, x, y),
                (7, _) | (_, 5) => metal(BRASS[2]),
                _ => metal(IRON[1]),
            };
        }
        if (v == 2 || v == 12) && u < 5 {
            return if u == 1 || u == 3 { stud(&IRON, x, y) } else { metal(IRON[1]) };
        }
        let i = match d {
            0 => 0,
            1 => {
                if x + y < 31 {
                    3
                } else {
                    2
                }
            }
            _ if y == 15 || y == 19 || x == 4 || x == 27 => 1,
            _ if y == 16 => 4,
            _ if v == 8 || v == 9 => 2,
            _ if x % 8 == 0 => 1,
            _ if x % 8 == 1 => 4,
            _ if !iron => return sawn(y, x, 3),
            _ if (u + v / 4) % 7 == 1 || matches!((x, y), (13..=15, 23) | (16..=18, 22)) => 4,
            _ => 3,
        };
        let h = match (d, i) {
            (0, _) => 0.25,
            (1, _) => 0.55,
            (_, 1) => 0.29,
            _ if v == 8 || v == 9 => 0.58,
            _ if i == 4 => 0.40,
            _ => 0.46,
        };
        finish(p[i], h, if iron { 0.55 } else { 0.18 })
    })
}

pub(super) fn ladder() -> Art {
    detail(|x, y| {
        let rail = edge(x / 2);
        match (rail, y % 8) {
            (0, _) => ink(OAK[2]).alpha(0.0),
            (2, 3..=4) => stud(&IRON, x, y - 1),
            (_, 2) => finish(OAK[5], 0.54, 0.25),
            (_, 3..=4) => finish(OAK[if (x + y / 8 * 4) % 16 < 5 { 3 } else { 4 }], 0.58, 0.19),
            (_, 5) => finish(OAK[1], 0.36, 0.10),
            (2..=3, _) => finish(OAK[[4, 3, 2, 1][(x % 4) as usize]], 0.43, 0.14),
            _ => ink(OAK[2]).alpha(0.0),
        }
    })
}
