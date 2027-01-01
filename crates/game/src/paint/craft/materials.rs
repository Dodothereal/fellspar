//! Sawn boards, roof bundles, woven felt, glazing and forged plate.

use super::super::brush::blend;
use super::*;
use crate::paint::pigments;

pub(super) fn planks(t: Tex) -> Art {
    use Tex::*;
    // The broad board carries the identifying cut. Each step is two pixels
    // along the grain but only one across it. The narrower boards have ends.
    let (p, start, split, end, grain) = match t {
        // A fork in the dark heartwood.
        DuskPlank => (
            pigments::DUSK,
            10, 8, 24,
            [
                b"...........-----",
                b"....----.--.....",
                b"----...-........",
                b"...++...--......",
                b"++++.....-xx--..",
                b"..........++++..",
            ],
        ),
        // Narrow red checks with a flame of pale sapwood.
        CinderPlank => (
            pigments::CINDER,
            22, 10, 22,
            [
                b"......++++++....",
                b"....+++....+++++",
                b"++++....----....",
                b"..---xxx-.......",
                b"--..............",
                b".............---",
            ],
        ),
        // A small pine knot and close, straight grain.
        RimePlank => (
            pigments::RIME,
            6, 9, 21,
            [
                b"...........+++++",
                b"...---..........",
                b"---...-----.....",
                b"...-x-..........",
                b"..+++++.........",
                b".......++++.....",
            ],
        ),
        // The olive-brown latewood opens out into a wide fan.
        FenPlank => (
            pigments::FEN,
            0, 7, 22,
            [
                b"......----......",
                b"....--....---...",
                b"...-..+++...----",
                b".--..++..++++...",
                b"-..+++..........",
                b"..+......----...",
            ],
        ),
        // Lantern oak, a long eye surrounded by honey-coloured rays.
        _ => (
            pigments::LANTERN,
            0, 10, 23,
            [
                b"......-----.....",
                b"....--.....--...",
                b"----...--....---",
                b"......-xx--.....",
                b"....++----++....",
                b"......++++++....",
            ],
        ),
    };
    detail(|x, y| {
        let y = (y + start) & 31;
        let (u, v, h, field) = if y < split {
            ((x + end) & 31, y, split, 4)
        } else if y < end {
            ((x + start + 28) & 31, y - split, end - split, 3)
        } else {
            ((x + split - 3) & 31, y - end, 32 - end, 3)
        };
        let wide = h >= 12;
        if v == h - 1 {
            // Let the joint close up away from the butt end.
            return match u {
                0..=2 | 29..=31 if !wide => finish(p[0], 0.26, 0.06),
                8..=13 | 20..=23 => finish(p[2], 0.37, 0.10),
                _ => finish(p[1], 0.31, 0.07),
            };
        }
        if !wide {
            match (u, v) {
                (0, 0..=2) => return finish(p[1], 0.31, 0.07),
                (0, _) => return finish(p[if v < h - 3 { 2 } else { 1 }], 0.33, 0.08),
                (26..=31, 3) | (22..=25, 4) if y < split => return finish(p[2], 0.39, 0.10),
                (3..=11, 2..=3) | (12..=16, 2) if y < split => return finish(p[5], 0.48, 0.16),
                (1..=4, 4) | (5..=8, 5) | (18..=25, 2..=3) if y >= end => return finish(p[2], 0.40, 0.09),
                (12..=17, 4) | (18..=22, 5) if y >= end => return finish(p[4], 0.47, 0.15),
                _ => {}
            }
        } else if (3..9).contains(&v) {
            match grain[v as usize - 3][u as usize / 2] {
                b'x' => return finish(p[0], 0.32, 0.09),
                b'-' => return finish(p[2], 0.40, 0.11),
                b'+' => return finish(p[4], 0.48, 0.16),
                _ => {}
            }
        }
        match (u, v) {
            (2..=9 | 25..=28, 0) => finish(p[field + 1], 0.46, 0.17),
            (13..=27, _) if v == h - 2 => finish(p[field - 1], 0.40, 0.10),
            _ => finish(p[field], 0.44, 0.13),
        }
    })
}

pub(super) fn thatch() -> Art {
    // Combed sheaves, the tips from one course curling down over the
    // next. Keep reeds together in fans, with just a few split ends.
    const STRAW: [u32; 7] = [0x574331, 0x695335, 0x7F633E, 0x90744A, 0xA18655, 0xB49962, 0xCCAF72];
    const TIPS: [i32; 16] = [1, 1, 2, 4, 4, 5, 3, 2, 2, 0, 0, 1, 3, 4, 2, 2];
    let edge = |u: i32| TIPS[(u / 2) as usize];
    detail(|x, y| {
        let row = y / 16;
        let above = (x + (1 - row) * 13) & 31;
        let (u, v) = if y % 16 < edge(above) { (above, 16 + y % 16) } else { ((x + row * 13) & 31, y % 16) };
        let tip = 15 + edge(u) - v;
        let root = v - edge(above);
        let shade = [3, 3, 4, 4, 4, 3, 2, 3, 3, 4, 4, 3, 4, 4, 3, 3][u as usize / 2];
        match (u, tip) {
            _ if root == 0 => finish(STRAW[usize::from(u > 8 && u < 18)], 0.26, 0.04),
            _ if root <= 3 => finish(STRAW[shade - if root == 1 { 2 } else { 1 }], 0.35, 0.055),
            (5 | 12 | 23, 0..=4) | (17, 0..=2) => finish(STRAW[1], 0.37, 0.055),
            (8..=9, 1..=6) | (18..=19, 3..=7) | (26, 0..=4) => finish(STRAW[5], 0.54, 0.095),
            (6..=8, 0) | (25..=27, 1) => finish(STRAW[6], 0.56, 0.10),
            (1..=3, 3..=6) | (13..=14, 5..=7) | (27..=29, 5..=9) => finish(STRAW[shade + 1], 0.49, 0.08),
            _ => finish(STRAW[shade], if tip < 3 { 0.51 } else { 0.44 }, 0.07),
        }
    })
}

pub(super) fn felt(c: u32) -> Art {
    // Turn the nap in small sloping runs. The pale fibres sit on one
    // shoulder of the folds, with long stretches of unbroken dyed wool.
    const NAP: [&[u8; 16]; 16] = [
        b".......---......",
        b"......---.......",
        b"....----........",
        b"....--.....+++..",
        b"..........++++..",
        b"...++....+++....",
        b"..+++....+......",
        b".+++............",
        b".+............--",
        b"...........-----",
        b"......+....--...",
        b"....+++.........",
        b"....+++.........",
        b"..+++..........+",
        b"+++.......-....+",
        b".........--.....",
    ];
    let dye = hex(c);
    let shadow = blend(dye, hex(0x342634), 0.075);
    let fibre = blend(dye, hex(0xF5E7CF), 0.042);
    detail(|x, y| {
        // Oppose the nap on the cool bolts. Red and indigo in particular
        // have close values on the small cloth pads of the logic blocks.
        let x = if dye[2] > dye[0] { 31 - x } else { x };
        let (pigment, h) = match (x, y) {
            (5..=7, 12) | (4..=6, 13) | (24..=26, 7) | (10..=12, 23) => (blend(fibre, hex(0xF8EFDC), 0.034), 0.47),
            (8..=10, 14) | (7..=9, 15) | (13..=15, 25) => (shadow, 0.38),
            _ => match NAP[y as usize / 2][x as usize / 2] {
                b'+' => (fibre, 0.455),
                b'-' => (shadow, 0.39),
                _ => (dye, 0.42),
            },
        };
        Px::new(pigment, h).gloss(0.025)
    })
}

pub(super) fn glass(c: u32, rim: u32, body: f32) -> Art {
    // A single lead-free join per pane. Group the sky reflection into
    // one stepped brushstroke and the much fainter return below it.
    let tint = hex(c);
    let sky = hex(0xE2E9DA);
    let edge = hex(rim);
    detail(|x, y| {
        let (near, far) = (x.min(y), x.max(y));
        if far == 31 {
            return Px::new(edge, 0.35).gloss(0.37).alpha(if (5..=26).contains(&near) { 0.50 } else { 0.68 });
        }
        if near == 0 && matches!(far, 1..=10 | 24..=28) {
            return Px::new(blend(tint, sky, 0.49), 0.46).gloss(0.65).alpha(0.59);
        }
        if (far == 30 && (13..=23).contains(&near)) || (near == 0 && far > 10) {
            return Px::new(blend(tint, edge, 0.37), 0.43).gloss(0.55).alpha(body + 0.12);
        }
        // Teal and rose have almost the same value against stone. A steep
        // double fold and a low, broad reflection distinguish their cuts.
        let (light, alpha) = if body > 0.3 && tint[1] > tint[0] {
            match (x, y, 2 * x + y) {
                (5..=12, 4..=18, 25..=29) => (0.56, 0.30),
                (8..=12, 9..=18, 32..=34) => (0.38, 0.195),
                (21..=25, 16..=25, 65..=68) => (0.205, 0.115),
                (..=12, _, ..=24) => (0.12, 0.05),
                _ => (0.0, 0.0),
            }
        } else if body > 0.3 && tint[2] > tint[1] {
            match (x, y, x + 2 * y) {
                (5..=15, 5..=11, 23..=26) => (0.33, 0.16),
                (12..=26, 16..=25, 60..=65) => (0.55, 0.28),
                (19..=27, 19..=25, 66..=69) => (0.255, 0.145),
                _ => (0.0, 0.0),
            }
        } else {
            match (x, y, x + y) {
                (5..=13, 4..=12, 15..=17) => (0.62, 0.32),
                (3..=15, 3..=14, 15..=19) => (0.32, 0.16),
                (5..=9, 11..=15, 20..=21) if body > 0.3 => (0.44, 0.21),
                (19..=27, 18..=26, 44..=46) => (0.24, 0.12),
                (..=13, _, ..=14) => (0.15, 0.055),
                _ => (0.0, 0.0),
            }
        };
        Px::new(blend(tint, sky, light), 0.40 + 0.04 * light).gloss(0.61 + light * 0.25).alpha(body + alpha)
    })
}

pub(super) fn plate(t: Tex) -> Art {
    use Tex::*;
    // Socket, lip, shadow, satin face, two planes of reflection, and a
    // small burnish on the fasteners. The oxide is matte even on its ridges.
    let (p, gloss) = match t {
        CopperPlate => ([0x55302D, 0x704032, 0x85513A, 0x986045, 0xA97453, 0xC58F68, 0xEAB58A], 0.42),
        CopperPatina => ([0x384E49, 0x44615A, 0x53766B, 0x658B7C, 0x759B89, 0x8CAF9B, 0xB7C9AB], 0.17),
        SunmetalPlate => ([0x684329, 0x80562B, 0x926D34, 0xA5823F, 0xB49650, 0xDAAF64, 0xF6DB97], 0.51),
        StarsteelPlate => ([0x343448, 0x41445F, 0x515875, 0x606C8B, 0x7483A2, 0x91A7C2, 0xC4D8DD], 0.52),
        _ => ([0x46494B, 0x5C6265, 0x777F82, 0x899295, 0x9FA8A8, 0xB4BDB9, 0xD1D5C9], 0.44),
    };
    const FORGED: [&[u8; 16]; 16] = [
        b"3333344444333333",
        b"3333444443333333",
        b"3344444433333333",
        b"3444455333333333",
        b"3444553333333333",
        b"4444333333333444",
        b"4433333333344443",
        b"3333333334444433",
        b"3333333444443333",
        b"3333344443333332",
        b"3333444333333222",
        b"3334333333322222",
        b"3333333332222223",
        b"3333333222222333",
        b"3333322222333333",
        b"3333222333333333",
    ];
    // The iron has been drawn out in long passes, the softer sunmetal
    // beaten from the centre. Both keep the same mounting holes.
    const ROLLED: [&[u8; 16]; 16] = [
        b"3333333333333333",
        b"3333333333333333",
        b"3333333333444433",
        b"3333444444444433",
        b"3444444444433333",
        b"3444444333333333",
        b"3333333333333333",
        b"3333333333333333",
        b"3333333333444444",
        b"3333334444444444",
        b"3444444444333333",
        b"4444443333333333",
        b"3333333333222222",
        b"3333322222222223",
        b"3322222223333333",
        b"3333333333333333",
    ];
    const BEATEN: [&[u8; 16]; 16] = [
        b"3333333333333333",
        b"3333344444433333",
        b"3334444444443333",
        b"3344455544444333",
        b"3344554433344333",
        b"3444443333333333",
        b"3444433333333333",
        b"3444333333333333",
        b"3344333333332233",
        b"3343333333322233",
        b"3333333333222333",
        b"3333333322223333",
        b"3333322222233333",
        b"3333332223333333",
        b"3333333333333333",
        b"3333333333333333",
    ];
    const OXIDE: [&[u8; 16]; 16] = [
        b"3333333333322233",
        b"333333333222cc23",
        b"3333334422ccc223",
        b"333334442cc22333",
        b"3334444222233333",
        b"3344444333333333",
        b"3444433333333333",
        b"3333333333333444",
        b"3333333333334444",
        b"3333333333333443",
        b"3322223333333333",
        b"322cc22333333333",
        b"322ccc2333333333",
        b"3322c22333333333",
        b"3332223333333333",
        b"3333333333333333",
    ];
    detail(|x, y| {
        let (a, b) = (x.min(31 - x), y.min(31 - y));
        // Flush heads in shallow sockets. No outline round the plate.
        match (a, b) {
            (4..=5, 4..=5) => return finish(p[if y == 4 || y == 26 { 5 } else { 4 }], 0.55, 0.53),
            (4..=5, 3 | 6) | (3 | 6, 4..=5) => return finish(p[if y == 6 || y == 28 { 1 } else { 2 }], 0.35, gloss * 0.55),
            (0, 0..=6) | (1..=6, 0) if x == 31 || y == 31 => return finish(p[1], 0.37, 0.18),
            (0, 0..=9) | (0..=8, 0) if x == 0 || y == 0 => return finish(p[4], 0.45, gloss),
            _ if x == 31 || y == 31 => return finish(p[if a + b > 12 { 3 } else { 2 }], 0.40, gloss * 0.65),
            _ => {}
        }
        if t == StarsteelPlate {
            let (u, v) = ((x - 15).abs(), (y - 15).abs());
            if (u == 0 && v <= 5) || (v == 0 && u <= 4) || u + v <= 2 {
                return finish(p[6], 0.49, 0.58).glow(if u + v <= 1 { 0.57 } else { 0.29 });
            }
            if u + v <= 4 {
                return finish(p[4], 0.46, 0.49);
            }
        }
        let face = match t {
            CopperPatina => &OXIDE,
            IronPlate => &ROLLED,
            SunmetalPlate => &BEATEN,
            _ => &FORGED,
        };
        let mark = face[y as usize / 2][x as usize / 2];
        if mark == b'c' {
            let exposed = y % 2 == 0 && face[y as usize / 2 - 1][x as usize / 2] != b'c';
            return finish(if exposed { 0xC48A5F } else { 0xA3674C }, 0.40, 0.37);
        }
        match (t, x, y) {
            (IronPlate, 12..=17, 19) | (IronPlate, 18..=20, 18) => return finish(p[1], 0.37, 0.24),
            (IronPlate, 12..=16, 20) | (CopperPlate, 7..=10, 9) | (SunmetalPlate, 6..=7, 11..=14) => return finish(p[5], 0.46, 0.54),
            _ => {}
        }
        let i = (mark - b'0') as usize;
        finish(p[i], [0.0, 0.0, 0.40, 0.44, 0.48, 0.49][i], if i >= 4 { gloss + 0.06 } else { gloss })
    })
}
