//! Resonance hardware. Amber indicates driven copper. Blue light marks
//! crystal sources and echoes. A dark housing keeps both visible at noon.

use super::*;
use workshop::sawn;

pub(super) fn filament(on: bool) -> Art {
    // All four arms are cut from the same crossing. A running copper wire
    // meets a crimp at the centre, with a second view on the low side wall.
    let p = if on {
        [0x7F432B, 0xB36133, 0xD98A42, 0xE9B15C, 0xF5D388]
    } else {
        [0x58372D, 0x794634, 0x985740, 0xB46B47, 0xCE8859]
    };
    detail(|x, y| {
        let (u, v) = (x.min(31 - x), y.min(31 - y));
        let (a, b) = (u.min(v), u.max(v));
        let i = match (a, b) {
            (14.., _) => 4,
            (12.., _) => 2,
            (10..=11, _) => 1,
            (_, 14..) => 3,
            (_, 13) => 2,
            (_, 12) => 0,
            _ if y == 31 || y == 27 => 1,
            _ if y >= 20 => 3,
            _ => 2,
        };
        finish(p[i], [0.35, 0.39, 0.44, 0.48, 0.52][i], 0.32).glow(if on { [0.18, 0.37, 0.56, 0.77, 0.91][i] } else { 0.0 })
    })
}

pub(super) fn cell() -> Art {
    // The side window is 16 by 20 pixels between the two copper plates.
    // A band of milky quartz sits off-centre in the blue crystal.
    const CORE: [&[u8; 8]; 10] = [
        b"01122110",
        b"01233210",
        b"12343210",
        b"12443221",
        b"13454321",
        b"13454321",
        b"12344321",
        b"01233211",
        b"01122110",
        b"00111100",
    ];
    const P: [u32; 6] = [0x253F50, 0x305B73, 0x3D7E97, 0x5FA8B7, 0x8ECBBF, 0xD2EAD7];
    tile(|x, y| {
        if (4..12).contains(&x) && (4..14).contains(&y) {
            let i = (CORE[(y - 4) as usize][(x - 4) as usize] - b'0') as usize;
            finish(P[i], 0.37 + 0.033 * i as f32, 0.34).glow([0.06, 0.16, 0.29, 0.48, 0.65, 0.87][i])
        } else {
            finish(BRASS[if y == 3 || y == 14 { 1 } else { 2 }], 0.42, 0.26)
        }
    })
}

pub(super) fn switch(t: Tex) -> Art {
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let d = u.min(v);
        match t {
            // The centre is the button top. The handle shifts left and
            // right by eight pixels, so each position keeps a brass end.
            Tex::SwitchArm if d >= 6 => match (u, v) {
                (7, 7) => finish(BRASS[4], 0.52, 0.37),
                _ => finish(BRASS[3], 0.49, 0.31),
            },
            Tex::SwitchArm => match y {
                16..=17 | 24..=25 => finish(BRASS[3], 0.50, 0.34),
                18 | 26 => finish(BRASS[1], 0.42, 0.29),
                27 | 31 => finish(IRON[1], 0.38, 0.20),
                _ => sawn(y, x, if (x % 8) < 3 { 3 } else { 2 }),
            },
            Tex::SwitchBase => match (u, v) {
                (4, 4) => finish(BRASS[3], 0.49, 0.30),
                (5.., 6..) => finish(IRON[0], 0.31, 0.16),
                (6.., 5) => finish(BRASS[2], 0.46, 0.31),
                _ if d == 4 && x + y < 31 => finish(IRON[3], 0.47, 0.28),
                _ if y == 31 || d == 4 => finish(IRON[1], 0.39, 0.22),
                _ => finish(IRON[2], 0.43, 0.27),
            },
            _ => match (u, v) {
                (3, 3) => finish(BRASS[3], 0.50, 0.31),
                (4.., 4 | 7) => finish(IRON[3], 0.49, 0.30),
                (3, 5..) => finish(IRON[1], 0.37, 0.21),
                _ if d == 2 || y == 31 => finish(IRON[1], 0.35, 0.22),
                _ if d == 3 && x + y < 31 => finish(IRON[3], 0.46, 0.30),
                _ => finish(IRON[2], 0.43, 0.22),
            },
        }
    })
}

pub(super) fn lamp(on: bool) -> Art {
    // The amber lens has the same pressed star and cast frame in both
    // states. Keep an unlit band around it even in full sun.
    let p = if on {
        [0x7B3E29, 0xA65932, 0xCD803F, 0xE9AF56, 0xF5D98E]
    } else {
        [0x4C3330, 0x634039, 0x814F37, 0xA26943, 0xBD8958]
    };
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let (a, b) = (u.min(v), u.max(v));
        match (a, b) {
            (0, _) => finish(IRON[1], 0.39, 0.21),
            (1, 1) => finish(BRASS[3], 0.53, 0.32),
            (1, _) | (2, 2..=3) => finish(BRASS[if x + y < 31 { 2 } else { 1 }], 0.48, 0.28),
            (2, _) | (3, 3) => finish(IRON[0], 0.34, 0.20),
            _ => {
                let i = match (a, b) {
                    (6.., _) | (5, 7) => 4,
                    (_, 7) | (5, 6) => 3,
                    (4, 6) | (5, 5) => 2,
                    (4, 4..=5) | (3, 6) => 1,
                    _ => 0,
                };
                finish(p[i], 0.37 + 0.037 * i as f32, 0.36).glow(if on { [0.18, 0.38, 0.55, 0.74, 0.92][i] } else { 0.0 })
            }
        }
    })
}

pub(super) fn rim() -> Art {
    // Only the last four rows of this plate are seen in profile.
    detail(|x, y| match (x, y) {
        (4..=6 | 25..=27, 28..=29) => finish(BRASS[2], 0.48, 0.28),
        (_, 28) => finish(IRON[2], 0.46, 0.25),
        (_, 31) => finish(IRON[0], 0.34, 0.18),
        _ => finish(IRON[1], 0.43, 0.20),
    })
}

pub(super) fn circuit(t: Tex) -> Art {
    let echo = matches!(t, Tex::EchoTop | Tex::EchoTopOn);
    let on = matches!(t, Tex::LogicTopOn | Tex::EchoTopOn);
    let trace = match (echo, on) {
        (false, false) => [0x985441, 0xBA734E],
        (false, true) => [0xD88C43, 0xF5C771],
        (true, false) => [0x3B6874, 0x578C98],
        (true, true) => [0x64B2B4, 0xA2DCCA],
    };
    // Only the raised terminal rotates. The four leads remain visible
    // around the 16-pixel body. Echoes use paired arcs instead of forks.
    tile(|x, y| {
        let (u, v) = (edge(x), edge(y));
        let (a, b) = (u.min(v), u.max(v));
        let line = if echo {
            matches!((a, b), (1, 5..=7) | (2, 4..=5) | (3, 4 | 6..=7))
        } else {
            b == 7 || a == 2 && b >= 5 || a == 3 && b == 5
        };
        if line {
            let i = usize::from(b >= 6 || a == 2);
            return finish(trace[i], 0.47, 0.31).glow(if on { [0.55, 0.79][i] } else { 0.0 });
        }
        match (a, b) {
            (1, 1) => finish(IRON[3], 0.48, 0.30),
            (0, _) | (3, _) => finish(IRON[0], 0.34, 0.17),
            (1..=2, 1..=3) => finish(IRON[2], 0.44, 0.24),
            _ => finish(IRON[1], 0.40, 0.16),
        }
    })
}

pub(super) fn pusher(t: Tex) -> Art {
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let d = u.min(v);
        let lit = x + y < 31;
        let i = match d {
            0 => if lit { 3 } else { 1 },
            1 if u == v => return finish(BRASS[2], 0.51, 0.33),
            1 => 2,
            2 => 0,
            _ if t == Tex::PusherFace => {
                // Three broad pieces of end-bound oak take the impact.
                return match y {
                    12 | 19 => finish(OAK[2], 0.38, 0.08),
                    6..=7 | 24..=25 if u <= 4 => finish(OAK[2], 0.43, 0.10),
                    13..=18 => sawn(x, y, 4),
                    _ => sawn(x, y, 3),
                };
            }
            _ if t == Tex::PusherBack => {
                // The stationary end terminates in an octagonal brass socket.
                if d >= 4 && u + v >= 9 {
                    if d >= 5 && u + v >= 11 {
                        return finish(IRON[0], 0.30, 0.13);
                    }
                    return finish(BRASS[if lit { 3 } else { 2 }], 0.48, 0.30);
                }
                2
            }
            _ if v == 3 && u >= 4 => return finish(BRASS[2], 0.49, 0.33),
            _ if u >= 5 => [1, 3, 4, 3, 2, 1][(x / 2 - 5) as usize],
            _ => 2,
        };
        finish(IRON[i], [0.30, 0.38, 0.44, 0.48, 0.50][i], 0.20 + i as f32 * 0.034)
    })
}

pub(super) fn chime() -> Art {
    // Five tuned brass tubes on linen ties. The duskwood back is left
    // plain so the descending outline is legible at a distance.
    detail(|x, y| {
        let d = edge(x / 2).min(edge(y / 2));
        if d == 0 {
            return finish(0x463037, 0.39, 0.12);
        }
        if d == 1 {
            return finish(if x + y < 31 { 0x855640 } else { 0x654033 }, 0.48, 0.15);
        }
        let end = 25 - (x - 4) / 5 * 2;
        let k = (x - 4) % 5;
        match (k, y) {
            (1, 4..=6) => finish(0xB99267, 0.46, 0.07),
            (0..=2, 7..) if y < end => {
                let i = if y == end - 1 { 2 } else if y <= 9 { 3 } else { [4, 3, 2][k as usize] };
                finish(BRASS[i], if k == 1 { 0.55 } else { 0.48 }, 0.38)
            }
            (0..=2, _) if y == end => finish(BRASS[0], 0.37, 0.14),
            (3, 9..) if y <= end => finish(0x392937, 0.36, 0.10),
            (_, 6) => finish(0x73443A, 0.45, 0.14),
            _ => finish(0x533847, 0.39, 0.11),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_reaches_the_exposed_leads_at_eight_pixels() {
        use Tex::*;
        // The middle four squares are covered by the gate body. Read the
        // two rows outside it on all four sides, before adding emission.
        let leads = |t| {
            let layer = crate::paint::bake(&crate::paint::paint(t));
            let light = |x: usize, y: usize| {
                let i = (8 * y + x) * 4;
                let p = &layer.color[2][i..i + 3];
                (2 * p[0] as i32 + 7 * p[1] as i32 + p[2] as i32) / 10
            };
            let mut sides = [0; 4];
            for x in 3..5 {
                for y in 0..2 {
                    sides[0] += light(x, y);
                    sides[1] += light(y, x);
                    sides[2] += light(x, 7 - y);
                    sides[3] += light(7 - y, x);
                }
            }
            sides.map(|sum| sum / 4)
        };
        for (off, on) in [(FilamentOff, FilamentOn), (LogicTop, LogicTopOn), (EchoTop, EchoTopOn)] {
            for (cold, hot) in leads(off).into_iter().zip(leads(on)) {
                assert!(hot - cold > 20, "{on:?} lead changed from {cold} to {hot}");
            }
        }
    }
}
