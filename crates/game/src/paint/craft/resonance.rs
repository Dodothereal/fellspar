//! Resonance hardware. Amber indicates driven copper. Blue light marks
//! crystal sources and echoes. A dark housing keeps both visible at noon.

use super::super::brush::blend;
use super::*;
use workshop::sawn;

pub(super) fn filament(on: bool) -> Art {
    let c = if on { [0xC7521E, 0xFE9525, 0xFFCE49, 0xFFF4AE] } else { [0x682B25, 0x9E4528, 0xCF6636, 0xF09A5D] };
    tile(|x, y| {
        let i = [2, 3, 2, 0, 1, 2, 3, 1][((x + y) % 8) as usize];
        finish(c[i], [0.31, 0.43, 0.55, 0.60][i], 0.63).glow(if on { 0.88 } else { 0.0 })
    })
}

pub(super) fn cell() -> Art {
    // The active face is the middle eight columns between two copper caps.
    const CORE: [&[u8; 8]; 10] =
        [b"01233210", b"01244210", b"12355321", b"13454331", b"24554432", b"24554332", b"13444321", b"12344321", b"01233210", b"00122100"];
    let c = [0x154374, 0x176CAE, 0x1B9DD1, 0x42DBE4, 0x8FFFEF, 0xEDFFF6];
    tile(|x, y| {
        if (4..12).contains(&x) && (2..12).contains(&y) {
            let i = (CORE[y as usize - 2][x as usize - 4] - b'0') as usize;
            finish(c[i], 0.31 + 0.06 * i as f32, 0.82).glow(0.26 + 0.13 * i as f32)
        } else {
            match y {
                1 | 12 => finish(BRASS[1], 0.34, 0.33),
                0 | 13 => metal(BRASS[if x < 8 { 4 } else { 3 }]),
                _ => metal(BRASS[2]),
            }
        }
    })
}

pub(super) fn switch(t: Tex) -> Art {
    detail(|a, b| {
        let (x, y) = (a / 2, b / 2);
        let (u, v) = (edge(x), edge(y));
        match t {
            // The centre four squares double as the top of a striker.
            Tex::SwitchArm if u >= 6 && v >= 6 => metal(BRASS[if x + y < 15 { 4 } else { 3 }]),
            Tex::SwitchArm => match y {
                9 | 13 => finish(IRON[1], 0.40, 0.49),
                8 | 12 => metal(BRASS[if b % 2 == 0 { 4 } else { 2 }]),
                _ => sawn(b, a, if x % 4 == 0 { 4 } else { 2 }),
            },
            Tex::SwitchBase => match (u, v) {
                (5, 5) => stud(&IRON, a, b),
                (4, _) | (_, 4) => finish(IRON[if x + y < 15 { 3 } else { 1 }], 0.37, 0.46),
                (_, 5) if u >= 6 => metal(BRASS[if y < 8 { 3 } else { 2 }]),
                (5.., 6..) => recess(IRON[0]),
                _ => metal(IRON[2]),
            },
            _ => match (u, v) {
                (2, 2) => stud(&BRASS, a, b),
                (2, _) | (_, 2) => finish(IRON[if x + y < 15 { 3 } else { 1 }], 0.34, 0.41),
                (3..=4, 5..) => finish(IRON[2], 0.44, 0.50),
                (5.., 4 | 7) => finish(IRON[if b % 2 == 0 { 4 } else { 2 }], 0.60, 0.65),
                _ => finish(IRON[3], 0.51, 0.46),
            },
        }
    })
}

pub(super) fn lamp(on: bool) -> Art {
    let lens = if on { [0xBD4920, 0xF28E23, 0xFFC63C, 0xFFEA7A, 0xFFFFD1] } else { [0x482733, 0x613337, 0x88503A, 0xA96845, 0xD69554] };
    detail(|sx, sy| {
        let (x, y) = (sx / 2, sy / 2);
        let (u, v) = (edge(x), edge(y));
        let (a, b) = (u.min(v), u.max(v));
        match (a, b) {
            (0, _) => finish(IRON[if x + y < 15 { 1 } else { 0 }], 0.34, 0.33),
            (1, 1) => stud(&BRASS, sx, sy),
            (1, _) | (2, 2..=3) => metal(BRASS[if x + y < 15 { 3 } else { 1 }]),
            (2, _) | (3, 3) => finish(IRON[1], 0.35, 0.39),
            _ => {
                let i = match (a, b) {
                    (7, _) | (5.., 7) => 4,
                    (_, 7) | (6, _) => 3,
                    (3, _) => 0,
                    (4, 4) => 1,
                    _ => 2,
                };
                // A short curved reflection on the dome, clear of the
                // central star that signals whether the lamp is powered.
                let glint = matches!((sx, sy), (9, 12..=14) | (10..=11, 10..=11) | (12..=14, 9));
                let c = blend(hex(lens[i]), hex(lens[4]), if glint { 0.48 } else { 0.0 });
                Px::new(c, 0.32 + (a - 3) as f32 * 0.075).gloss(0.83).glow(if on { 0.46 + 0.12 * i as f32 } else { 0.0 })
            }
        }
    })
}

pub(super) fn rim() -> Art {
    detail(|x, y| {
        if y / 2 == 14 && x / 2 % 4 == 1 {
            stud(&BRASS, x, y)
        } else {
            let i = (y % 4) as usize;
            finish(IRON[[3, 2, 1, 0][i]], [0.50, 0.56, 0.43, 0.31][i], 0.50)
        }
    })
}

pub(super) fn circuit(t: Tex) -> Art {
    let echo = matches!(t, Tex::EchoTop | Tex::EchoTopOn);
    let on = matches!(t, Tex::LogicTopOn | Tex::EchoTopOn);
    let line = match (echo, on) {
        (false, false) => 0xCD6738,
        (false, true) => 0xFFDD63,
        (true, false) => 0x3788A6,
        (true, true) => 0x70FFF9,
    };
    // Only the raised terminal rotates with facing. Keep tracks visible
    // around the coloured 8x8 gate body, symmetric in all four directions.
    detail(|sx, sy| {
        let (x, y) = (sx / 2, sy / 2);
        let (u, v) = (edge(x), edge(y));
        let (a, b) = (u.min(v), u.max(v));
        let trace =
            if echo { matches!((a, b), (1, 6..=7) | (2, 5) | (3, 4 | 6 | 7)) } else { b == 7 || (a == 2 && b >= 5) || (a == 3 && b == 5) };
        if trace {
            return metal(line).glow(if on { 0.87 } else { 0.0 });
        }
        match (a, b) {
            (1, 1) => stud(&IRON, sx, sy),
            (0, _) | (3, _) => recess(IRON[0]),
            (1..=2, 4..) => ink(IRON[1]),
            _ => ink(IRON[2]),
        }
    })
}

pub(super) fn pusher(t: Tex) -> Art {
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let d = u.min(v);
        let lit = x + y < 31;
        let i = match d {
            0 => {
                if lit {
                    4
                } else {
                    1
                }
            }
            1 if u == v => {
                if lit {
                    5
                } else {
                    3
                }
            }
            1 => 2,
            2 => 0,
            _ if t == Tex::PusherFace => {
                return match y % 8 {
                    0 => ink(OAK[5]),
                    7 => recess(OAK[1]),
                    _ => sawn(x, y, 4),
                };
            }
            _ if t == Tex::PusherBack => {
                let r = u + v;
                if (9..=11).contains(&r) {
                    return finish(BRASS[if lit { 3 } else { 2 }], 0.57, 0.63);
                }
                if r > 11 { 0 } else { 2 }
            }
            _ if v == 3 => return metal(BRASS[2]),
            _ if u >= 5 => [0, 3, 5, 3, 2, 0][(x / 2 - 5) as usize],
            _ => 2,
        };
        finish(IRON[i], [0.19, 0.35, 0.44, 0.52, 0.54, 0.59][i], 0.36 + i as f32 * 0.06)
    })
}

pub(super) fn chime() -> Art {
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let d = edge(u).min(edge(v));
        if d == 0 {
            return ink(0x482743);
        }
        if d == 1 {
            return metal(BRASS[if x + y < 31 { 3 } else { 1 }]);
        }
        // Five tuned brass tubes hung on cords over a duskwood case.
        let len = 25 - (x - 4) / 5 * 2;
        let k = (x - 4) % 5;
        match (k, y) {
            (1, 4..=6) => ink(0xCAA280),
            (0..=2, 7..) if y < len => {
                let i = if y == len - 2 { 2 } else { [5, 3, 2][k as usize] };
                finish(BRASS[i], if k == 1 { 0.66 } else { 0.51 }, 0.67)
            }
            (0..=2, _) if y == len => recess(BRASS[0]),
            (3, 8..) if y <= len + 1 => recess(0x37203C),
            _ => ink(if y % 8 == 6 { 0x522B53 } else { 0x69406A }),
        }
    })
}
