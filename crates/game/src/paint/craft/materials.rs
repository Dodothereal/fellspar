//! Sawn boards, roof bundles, woven felt, glazing and forged plate.

use super::super::brush::{blend, tone};
use super::*;

pub(super) fn planks(t: Tex) -> Art {
    let (p, offset) = match t {
        Tex::DuskPlank => ([0x4F3053, 0x6A4068, 0x825880, 0x986F97, 0xAD83A8, 0xC298B9, 0xDDB9D0], 3),
        Tex::CinderPlank => ([0x642C26, 0x8B3E29, 0xAE532F, 0xC66738, 0xDA814A, 0xF09B5D, 0xFFC582], 1),
        Tex::RimePlank => ([0x64737D, 0x7C9196, 0x9CAFB0, 0xB6C7C4, 0xCAD7CD, 0xDEE7D9, 0xF2F7E5], 2),
        Tex::FenPlank => ([0x55482C, 0x766336, 0x8C8342, 0xA29B4D, 0xB8B55D, 0xD3CB7B, 0xEADC9B], 5),
        _ => ([0x946035, 0xB1743F, 0xC9904C, 0xDFA75E, 0xECBD72, 0xF9D38C, 0xFFE6A5], 0),
    };
    // Three courses of quarter-sawn timber. Split highlights follow the
    // growth rings around a knot in the broad board. The two narrower
    // boards have staggered butt joints one half-square wide.
    const GRAIN: [&[u8; 16]; 16] = [
        b"....+++++.......",
        b"...++....+++++..",
        b"++..........--..",
        b"...---....--....",
        b"......----......",
        b"................",
        b"......------....",
        b"...---.++++.---.",
        b"---..+------+..-",
        b"....++......++..",
        b"......++++++....",
        b"...+++........++",
        b"......+++...++..",
        b".---.....+++....",
        b"....----........",
        b"...........---..",
    ];
    // Pin knot cut through at a shallow angle. Keep the eye small, with
    // a long sweep of pale latewood wrapping round the underside.
    const KNOT: [&[u8; 16]; 7] = [
        b".....------.....",
        b"...--++++++--...",
        b".-++........++-.",
        b"--...--oo---..--",
        b"..++..----..++..",
        b"+...++++++++....",
        b".........+++++++",
    ];
    detail(|x, y| {
        let y = (y + [0, 10, 22][offset as usize % 3]) % 32;
        let (u, v, h, field) = match y {
            0..10 => ((x + 6 + offset * 4) % 32, y, 10, 4usize),
            10..22 => ((x + 8 + offset * 6) % 32, y - 10, 12, 3),
            _ => ((x + 22 + offset * 4) % 32, y - 22, 10, 3),
        };
        let joined = h == 10;
        if v == h - 1 || (joined && u == 0) {
            let deep = (joined && !(3..=29).contains(&u)) || (u + y) % 16 < 4;
            return finish(p[usize::from(!deep)], if deep { 0.13 } else { 0.18 }, 0.06);
        }
        let bevel = (u + [0, 9, 21][(y - v) as usize / 10]) & 31;
        if v == 0 {
            return match bevel {
                3..=10 | 24..=26 => finish(p[6], 0.39, 0.32),
                16..=18 => finish(p[field], 0.32, 0.10),
                _ => finish(p[field + 1], 0.40, 0.23),
            };
        }
        if v == 1 && (16..=19).contains(&bevel) {
            return finish(p[5], 0.43, 0.27);
        }
        if joined {
            match (u, v) {
                (31, _) | (30, 6..=8) | (1, 8) => return finish(p[1], 0.30, 0.11),
                (1, _) => return finish(p[5], 0.39, 0.26),
                (25..=30, 5) | (22..=24, 6) if y < 10 => return finish(p[2], 0.36, 0.11),
                (25..=28, 6) if y < 10 => return finish(p[5], 0.46, 0.25),
                (2..=6, 3) | (7..=8, 4) if y >= 22 => return finish(p[2], 0.35, 0.09),
                (2..=5, 4) if y >= 22 => return finish(p[4], 0.46, 0.21),
                _ => {}
            }
        }
        if v == h - 2 && !(3..=8).contains(&bevel) {
            return finish(p[field - 1], 0.36, 0.14);
        }
        let grain = if !joined && (10..26).contains(&u) && (3..10).contains(&v) {
            KNOT[(v - 3) as usize][(u - 10) as usize]
        } else {
            GRAIN[y as usize / 2][u as usize / 2]
        };
        let level = if joined { 0.47 } else { 0.50 };
        match grain {
            b'o' => finish(p[1], 0.31, 0.15),
            b'-' => finish(p[field - 1], level - 0.045, 0.12),
            b'+' => finish(p[field + 1], level + 0.03, 0.23),
            _ => finish(p[field], level, 0.17),
        }
    })
}

pub(super) fn thatch() -> Art {
    // Overlapping combs. The tips of the course above cast little stepped
    // shadows on this one, continuing across the top and bottom boundary.
    const STRAW: [u32; 7] = [0x775032, 0x946334, 0xB17D3B, 0xC99443, 0xDCAA54, 0xEFCA73, 0xFFE199];
    detail(|x, y| {
        let mut row = y / 16;
        let mut u = (x + row * 10) % 32;
        let mut v = y % 16;
        let tip = [4, 4, 3, 1, 2, 2, 5, 3, 2, 4, 0, 0, 2, 3, 1, 1][((x + (1 - row) * 10) % 32 / 2) as usize];
        if v == tip || v == tip + 1 {
            return finish(STRAW[usize::from(v > tip)], if v == tip { 0.14 } else { 0.25 }, 0.06);
        }
        if v < tip {
            row = 1 - row;
            u = (x + row * 10) % 32;
            v += 16;
        }
        let i = [4usize, 3, 5, 3, 4, 5, 5, 3, 4, 5, 4, 3, 5, 4, 4, 3][(u / 2) as usize];
        // Shafts bow out from under the previous bundle, then split at
        // their dry tips. Stagger the lit lengths instead of striping them.
        let ridge = [5, 6, 9, 8, 7, 9, 10, 7][(u / 4) as usize];
        let (level, height) = match v - ridge {
            ..=-3 => (i - 1, 0.32),
            -2..=-1 => (i, 0.39),
            0..=4 if u % 2 == 0 => (i + 1, 0.53),
            _ if v >= 15 && u % 2 == 1 => (i - 1, 0.48),
            _ if v >= 16 => (i + 1, 0.59),
            _ => (i, 0.46),
        };
        finish(STRAW[level], height, 0.10)
    })
}

pub(super) fn felt(c: u32) -> Art {
    const NAP: [&[u8; 8]; 8] = [b"34322223", b"23233232", b"12224331", b"23322212", b"22213332", b"32322423", b"23431122", b"32223232"];
    detail(|x, y| {
        let v = NAP[y as usize / 2 % 8][(x / 2 + y / 16 * 4) as usize % 8] - b'1';
        // Flattened tufts form short, offset runs. A few loose fibres
        // turn back towards the light, with no selvage at the tile edge.
        let nap = match (x, y) {
            (7..=9, 6) | (25..=26, 13) | (19..=21, 24) | (2..=3, 29) => 0.055,
            (8..=10, 7) | (26..=27, 14) | (19..=21, 25) | (3..=4, 30) => -0.06,
            _ => 0.0,
        };
        let k = [0.915, 0.975, 1.01, 1.055][v as usize] + nap;
        Px::new(tone(hex(c), k), 0.37 + v as f32 * 0.045 + nap).gloss(0.04)
    })
}

pub(super) fn glass(c: u32, rim: u32, body: f32) -> Art {
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let glint = match (u, v) {
            (2..=6, _) if u + v == 8 => 0.43,
            (3..=4, _) if u + v == 10 => 0.26,
            (10..=12, _) if u + v == 23 => 0.34,
            (12, 8) | (7, 3) => 0.24,
            _ => 0.0,
        };
        let (color, opacity, h) = if x == 0 || y == 0 {
            (blend(hex(c), hex(0xFFFFFF), 0.44), 0.79, 0.47)
        } else if x == 31 || y == 31 {
            (hex(rim), 0.76, 0.36)
        } else if (x == 1 && y < 9) || (y == 1 && x < 9) || (x >= 29 && y >= 29) {
            (hex(0xFCFFFA), 0.87, 0.45)
        } else {
            (blend(hex(c), hex(0xFFFFFF), glint * 1.6), body + glint, 0.4)
        };
        // A rolled lip and slight bow in the pane. Tint and transmission
        // stay independent of the surface relief, including stained glass.
        let (height, gloss) = match x.min(31 - x).min(y.min(31 - y)) {
            0 => (h - 0.07, 0.68),
            1 => (h + 0.08, 0.84),
            2..=4 => (h + 0.025, 0.91),
            _ => (h, 0.92),
        };
        Px::new(color, height).gloss(gloss).alpha(opacity)
    })
}

pub(super) fn plate(t: Tex) -> Art {
    use Tex::*;
    let p = match t {
        CopperPlate => [0x6B342D, 0x924531, 0xB96039, 0xD97C47, 0xF09F66, 0xFFCA8E, 0xFFE6AD],
        CopperPatina => [0x234A51, 0x28645D, 0x33816D, 0x4FA389, 0x76C29E, 0xA1DAB3, 0xD6F1C4],
        SunmetalPlate => [0x935426, 0xB36723, 0xE79724, 0xF5B532, 0xFFCC51, 0xFFE88B, 0xFFF9CA],
        StarsteelPlate => [0x212449, 0x343867, 0x4D518D, 0x616DBC, 0x808EDD, 0xABBFF3, 0xE2F8FF],
        _ => [0x444557, 0x616276, 0x868CA2, 0xA6ACBA, 0xC3CBD4, 0xDDE4E7, 0xFFFEF3],
    };
    // Broad hammer planes turn through the light in steps. The verdigris
    // has eaten into two corners, exposing islands of bare copper (c).
    const FORGED: [&[u8; 16]; 16] = [
        b"4444444444444433",
        b"4444445554443333",
        b"4444455544433333",
        b"4444454433333223",
        b"4444443333332223",
        b"4544333333222333",
        b"4443333344444433",
        b"4333334444443333",
        b"3333344444333333",
        b"3334444333333322",
        b"3344433333332222",
        b"3443333333222223",
        b"3333333222222333",
        b"3322222222233333",
        b"3322222333333332",
        b"3333333333332222",
    ];
    const OXIDE: [&[u8; 16]; 16] = [
        b"4444444443323333",
        b"444444443322cc33",
        b"4444454432cc2233",
        b"44455544322322c3",
        b"4444433344333222",
        b"4433333333344322",
        b"4333333333444433",
        b"4333333444443333",
        b"3333444444333333",
        b"3323344433333322",
        b"3223333333222222",
        b"3c22333332222233",
        b"3cc2333222333333",
        b"3222c23333333443",
        b"33cc223333344333",
        b"3333333333333222",
    ];
    let patina = t == CopperPatina;
    let gloss = match t {
        CopperPatina => 0.25,
        StarsteelPlate => 0.79,
        _ => 0.59,
    };
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let (a, b) = (x.min(31 - x), y.min(31 - y));
        if t == StarsteelPlate && matches!((u, v), (6..=8, 6) | (7, 5..=8) | (10, 10) | (4, 11)) {
            return metal(p[6]).glow(0.61);
        }
        // Domed heads and counterbores. The narrow shadow falls to the
        // lower right of each head, even on the opposite side of the plate.
        let (dx, dy) = (x - if x < 16 { 4 } else { 26 }, y - if y < 16 { 4 } else { 26 });
        if (-1..=2).contains(&dx) && (-1..=2).contains(&dy) {
            if (0..=1).contains(&dx) && (0..=1).contains(&dy) {
                let i = [6, 4, 3, 2][(dx + 2 * dy) as usize];
                return finish(p[i], 0.68, 0.76);
            }
            if dx == 0 || dx == 1 || dy == 0 || dy == 1 || dx + dy == 4 {
                return finish(p[if dx + dy < 1 { 2 } else { 1 }], 0.33, gloss * 0.6);
            }
        }
        let worn = matches!((x, y), (9..=11 | 24, 0..=1) | (0..=1, 21..=24) | (30, 8..=10));
        match a.min(b) {
            0 if x == 31 || y == 31 => return finish(p[0], 0.20, 0.16),
            0 if worn => return finish(p[2], 0.31, 0.30),
            0 => return finish(p[if a + b <= 7 { 5 } else { 4 }], 0.40, 0.55),
            1 if x == 30 || y == 30 => return finish(p[if worn { 3 } else { 2 }], 0.41, 0.43),
            1 if worn || x + y < 7 => return finish(p[5], 0.50, 0.67),
            1 => return finish(p[4], 0.51, 0.47),
            _ => {}
        }
        let face = if patina { &OXIDE } else { &FORGED };
        let mark = face[v as usize][u as usize];
        if mark == b'c' {
            let exposed = y % 2 == 0 && face[v as usize - 1][u as usize] != b'c';
            return finish(if exposed { 0xDE9152 } else { 0xA2583A }, 0.39, 0.53);
        }
        match (x, y) {
            (7..=10, 9) | (11..=13, 8) | (21..=23, 18) => return finish(p[2], 0.40, gloss - 0.08),
            (8..=10, 10) | (11..=12, 9) | (22..=24, 19) => return finish(p[4], 0.47, gloss + 0.10),
            (14..=16, 5) | (3, 12..=14) => return finish(p[5], 0.49, 0.74),
            _ => {}
        }
        let i = (mark - b'0') as usize;
        let polished = i >= 4;
        let h = if a.min(b) <= 3 {
            0.44
        } else if polished {
            0.54
        } else {
            0.49
        };
        // Patina diffuses the reflection. The copper peeking through it
        // and the surviving burnished edges still catch sharp glints.
        let c = blend(hex(p[3]), hex(p[i]), if patina { 0.68 } else { 0.83 });
        Px::new(c, h).gloss(if polished { gloss + 0.08 } else { gloss })
    })
}
