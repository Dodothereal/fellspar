//! Lacquered walnut, spun brass and a turquoise shellac label.
//! The model crops these 32px sheets at four pixels per eighth-block.

use super::{BRASS, IRON, Px, Tex, finish, hex, metal, stud};
use crate::paint::brush::{blend, tone};

pub(super) fn face(t: Tex, x: i32, y: i32) -> Px {
    use Tex::*;
    match t {
        GramophoneCase | GramophoneFront => cabinet(x, y, t == GramophoneFront),
        GramophoneDeck => deck(x, y),
        GramophoneBrass => brass(x, y),
        GramophoneFlute => {
            let u = x.min(31 - x);
            let sheen = [1, 2, 3, 3, 4, 5, 4, 3, 2, 3, 4, 3, 2, 3, 4, 5][u as usize];
            let band = [0.88, 1.0, 1.07, 0.96, 0.88, 0.79, 0.92, 1.06][(y % 8) as usize];
            Px::new(tone(hex(BRASS[sheen]), band), 0.51 + 0.02 * sheen as f32).gloss(0.69)
        }
        GramophoneMouth => bell(x, y),
        GramophoneEdge => match y % 4 {
            0 => finish(0x282435, 0.63, 0.74),
            1 => finish(0x0F0B1C, 0.48, 0.43),
            2 => metal(BRASS[if (x + 1) % 8 < 3 { 4 } else { 3 }]),
            _ => finish(0x47202A, 0.36, 0.27),
        },
        GramophoneDisc => disc(x, y),
        GramophoneDiscEast => disc(31 - y, x),
        GramophoneDiscNorth => disc(31 - x, 31 - y),
        GramophoneDiscWest => disc(y, 31 - x),
        GramophoneArm => metal(IRON[[3, 5, 4, 1][(y % 4) as usize]]),
        GramophonePickup => match (x % 4, y % 4) {
            (1 | 2, 1 | 2) => finish(if y % 4 == 1 { 0x78F7D9 } else { 0x158488 }, 0.63, 0.76),
            (_, 0) => metal(BRASS[4]),
            (_, 3) => metal(IRON[1]),
            _ => metal(BRASS[2]),
        },
        GramophoneGrip => match y % 4 {
            3 => metal(BRASS[3]),
            _ => finish(
                [0x201422, 0x916050, 0x512A29, 0x211323][(x % 4) as usize],
                0.55,
                0.55,
            ),
        },
        _ => unreachable!(),
    }
}

fn walnut(x: i32, y: i32) -> Px {
    let wave = ((x + 3 * y) % 13 - 6).abs();
    let grain = (y * 7 + wave / 3 + x / 11) % 9;
    let c = blend(hex(0x68262B), hex(0xDA783E), grain as f32 * 0.11);
    Px::new(c, 0.41 + 0.009 * grain as f32).gloss(0.39)
}

fn cabinet(x: i32, y: i32, front: bool) -> Px {
    let u = x.min(31 - x);
    let v = y % 8;
    let glint = usize::from(matches!(u, 1 | 5 | 6 | 14));
    match v {
        0 => return finish(BRASS[3 + glint], 0.65, 0.58),
        1 => return finish(0x59212A, 0.36, 0.27),
        6 => return finish(0xC56437, 0.59, 0.42),
        7 => return finish(0x391926, 0.41, 0.26),
        _ => {}
    }
    // Corner straps and a brass wing either side of the enamel lock.
    if u < 2 || (4..=5).contains(&u) {
        return if v == 2 || v == 5 {
            metal(BRASS[2 + glint])
        } else {
            stud(&BRASS, u, v - 3)
        };
    }
    if front {
        return match (u, v) {
            (14.., 2 | 5) | (13, 3 | 4) => metal(BRASS[if v < 4 { 5 } else { 3 }]),
            (14.., 3) => finish(if u == 14 { 0x94FFE0 } else { 0x2BBFB4 }, 0.59, 0.68),
            (14.., 4) => finish(0x126074, 0.48, 0.58),
            (7..=9, 2) | (10..=12, 3) | (11..=12, 4) => metal(BRASS[if v == 4 { 2 } else { 4 }]),
            (8..=10, 4) | (10..=13, 5) => finish(0x59212A, 0.34, 0.23),
            _ => walnut(x, y),
        };
    }
    if u >= 10 && v < 5 && u % 2 == 0 {
        return finish(0x361825, 0.26, 0.16);
    }
    walnut(x, y)
}

fn deck(x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let (edge, end) = (a.min(b), a.max(b));
    match (edge, end) {
        (0, _) => metal(BRASS[3]),
        (1, _) | (4, 4..) => finish(0x56202A, 0.37, 0.26),
        (2..=3, 6..=7) | (6..=7, 6..=7) => stud(&BRASS, x, y),
        (5, 5..) => metal(BRASS[2]),
        _ => walnut(x, y),
    }
}

// Four pixels across each turn of the crook, with a bright edge, a
// shaded return, and a patinated ferrule where it enters the case.
fn brass(x: i32, y: i32) -> Px {
    let u = (x % 4) as usize;
    match y {
        19 | 23 => metal(BRASS[2]),
        20 => metal(BRASS[4]),
        21..=22 => finish([0x15404B, 0x41C5AF, 0x207E7D, 0x123447][u], 0.49, 0.51),
        8..=11 | 24..=27 => metal(BRASS[[3, 5, 4, 2][(y % 4) as usize]]),
        _ => metal(BRASS[[3, 5, 4, 2][u]]),
    }
}

// Mouth covers x=4..27, y=0..19, with each 4x4 corner cut out. Follow
// those steps with a rolled edge, then taper twelve gores to the bore.
fn bell(x: i32, y: i32) -> Px {
    let (u, v) = (x.min(31 - x) - 4, y.min(19 - y));
    let lip = u.min(v).min((u - 4).max(v - 4));
    let (dx, dy) = ((x as f32 - 15.5) / 12.0, (y as f32 - 9.5) / 10.0);
    let r = dx.hypot(dy);
    let glint = (dx - 0.48 * dy).abs() < 0.36 || (dy + 0.34).abs() < 0.15;
    match lip {
        ..=0 => return finish(if glint { 0xFFFCE6 } else { 0xFFD96A }, 0.78, 0.75),
        1 => return finish(if glint { 0xFFBF42 } else { 0x9E4920 }, 0.47, 0.47),
        _ => {}
    }
    if r < 0.29 {
        return finish(if dy > 0.16 { 0x64261B } else { 0x190F1B }, 0.10, 0.09);
    }
    if r < 0.35 {
        return finish(if dy > 0.0 { 0xD17632 } else { 0x582222 }, 0.23, 0.44);
    }
    let turn = dy.atan2(dx) * (6.0 / std::f32::consts::PI) + 6.0;
    let k = turn.floor() as usize % 12;
    let light = [
        0.39, 0.81, 0.53, 0.74, 0.34, 0.73, 0.48, 0.94, 0.75, 1.0, 0.56, 0.96,
    ][k];
    let fold = turn.fract();
    let shine = if fold < 0.19 {
        0.22
    } else if fold > 0.79 {
        -0.15
    } else {
        0.0
    };
    let t = (r - 0.22) * 1.8;
    let c = blend(hex(0x70222A), hex(0xFFAB28), t * 1.48);
    let c = blend(c, hex(0xFFF6AB), t * (light + shine) - 0.15);
    let h = 0.15 + r * 0.5 + 0.23 * shine;
    Px::new(tone(c, 0.53 + 0.62 * light + shine), h).gloss(0.65)
}

fn disc(x: i32, y: i32) -> Px {
    // All three platter tops meet at the same centre, half a pixel
    // either side of the spindle. Two opposing glints cross the grooves.
    let (a, b) = (x as f32 - 13.5, y as f32 - 21.5);
    let r = a.hypot(b);
    if r < 1.0 {
        return stud(&BRASS, x - 13, y - 21);
    }
    if r < 3.2 {
        return finish(if b < 0.0 { 0x41DBC3 } else { 0x148898 }, 0.52, 0.28);
    }
    if r < 3.9 {
        return metal(BRASS[4]);
    }
    let groove = r as i32 % 2 == 0;
    let glint = (a + b * 0.63).abs() / r;
    let c = if glint < 0.12 {
        0x637296
    } else if glint < 0.34 {
        0x363D5D
    } else if groove {
        0x211B31
    } else {
        0x0D0B1A
    };
    finish(c, if groove { 0.54 } else { 0.47 }, 0.78)
}

#[cfg(test)]
mod tests {
    use super::Tex;
    use crate::paint::{bake, craft::paint};
    use fellspar_core::block::{cuboids, id, with_meta};

    #[test]
    fn platter_windows_turn_as_one_record() {
        let reference = paint(Tex::GramophoneDisc).unwrap();
        for m in 0..4 {
            let model = cuboids(with_meta(id::GRAMOPHONE, m), 0);
            let mut pixels = 0;
            for c in model
                .as_slice()
                .iter()
                .filter(|c| c.tex[3] == Tex::GramophoneEdge as u16)
            {
                let top = paint(Tex::ALL[c.tex[2] as usize]).unwrap();
                for z in c.min[2] as usize * 4..c.max[2] as usize * 4 {
                    for x in c.min[0] as usize * 4..c.max[0] as usize * 4 {
                        let (mut u, mut v) = (x, z);
                        for _ in 0..m {
                            (u, v) = (31 - v, u);
                        }
                        assert_eq!(top.rgb[z * 32 + x], reference.rgb[v * 32 + u]);
                        pixels += 1;
                    }
                }
            }
            assert_eq!(pixels, 20 * 20 - 4 * 4 * 4);
        }
    }

    #[test]
    fn horn_and_label_keep_their_contrast_at_eight_pixels() {
        let mip = |t| bake(&crate::paint::paint(t)).color[2].clone();
        let horn = mip(Tex::GramophoneMouth);
        let disc = mip(Tex::GramophoneDisc);
        let red = |x: usize, y: usize| horn[(y * 8 + x) * 4];
        let green = |x: usize, y: usize| disc[(y * 8 + x) * 4 + 1];
        assert!(red(3, 0).saturating_sub(red(3, 2)) > 60);
        assert!(green(3, 5).saturating_sub(green(2, 4)) > 60);
    }
}
