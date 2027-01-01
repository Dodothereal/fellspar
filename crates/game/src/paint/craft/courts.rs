//! Enamel on hammered metal. A mirrored silhouette identifies each seal
//! even when the colour of the inlay is lost in the light of a court.

use super::{BRASS, IRON, Px, Tex, finish};

// X is the body of the inlay, x a turned-under facet and + the bright stone.
type Seal = [&'static [u8; 6]; 12];
const TUSKS: Seal = [
    b"......", b".X....", b".XXX.X", b"..XXXX", b"..X.XX", b"..X.XX",
    b"X..XX.", b"X..XXX", b"+X.X..", b".xXXXX", b"....xx", b"......",
];
const MANTIS: Seal = [
    b"..X...", b"...X..", b"X...XX", b"XXX.X+", b".XXXX.", b"..x.XX",
    b"....XX", b".XXX.X", b".XX.XX", b".x..X.", b"....x.", b"......",
];
const BELL: Seal = [
    b".....+", b"....XX", b"...XX.", b"..+X..", b"..X...", b"..X...",
    b"..X...", b".XX...", b".XXXXX", b"....xx", b".....+", b"......",
];
const ORCHID: Seal = [
    b"......", b".....X", b"....XX", b".X..X.", b".XX.X.", b"..XXX.",
    b"XX..X+", b".XX..X", b"..xXXX", b".....X", b"...xx.", b"......",
];
const SUN: Seal = [
    b".....X", b".....X", b"..X.XX", b"...XX.", b"..XX..", b"XXX..+",
    b"XXX..+", b"..XX..", b"...XX.", b"..X.XX", b".....X", b".....X",
];
const OWL: Seal = [
    b"......", b"XX....", b".XXXXX", b"..X..X", b".X...X", b".X.+.X",
    b"..XXX+", b"...X.X", b"...XX.", b"....XX", b".....x", b"......",
];
const ECLIPSE: Seal = [
    b"......", b".....+", b".....X", b"....XX", b".X...X", b".X...+",
    b".XX...", b"..XX..", b"..XXXX", b"...xXX", b".....x", b"......",
];
const CRUCIBLE: Seal = [
    b"......", b".....X", b"....XX", b"..X.XX", b"..XX.+", b"...xXX",
    b".XXXXX", b".X.X..", b"..XX..", b"...XXX", b"....x.", b"...XXX",
];
const KEY: Seal = [
    b"......", b"....XX", b"...X..", b"..X..+", b"..X..+", b"...X..",
    b"....XX", b".....X", b"....XX", b"......", b"......", b"......",
];

fn bell(x: i32, y: i32) -> Px {
    // The bell's waist exposes x=4..28 and y=8..20. One lozenge, flanked
    // by chased leaves, sits just above the four-pixel rolled skirt.
    let a = x.min(31 - x);
    let b = (y - 13).abs();
    let i = match (a, y) {
        (_, 8 | 18 | 23) => 1,
        (_, 9 | 19) => 3,
        (8..=13, 20..=21) => 4,
        (_, 20..=22) => 3,
        (_, 10..=17) if a - b >= 12 => {
            if a - b >= 14 {
                return finish(BRASS[5], 0.53, 0.31).glow(0.82);
            }
            return finish(BRASS[4], 0.51, 0.33).glow(0.47);
        }
        (7..=8, 12..=13) | (9..=10, 14..=15) | (11..=12, 16) => 4,
        (11..=12, 11..=13) | (13..=14, 16..=17) => 1,
        (4..=5, _) | (11.., _) => 2,
        (_, 0..=7 | 24..) => 2,
        _ => 3,
    };
    finish(BRASS[i], if y == 18 || y == 23 { 0.37 } else { 0.48 }, 0.35)
}

fn songstone(t: Tex, x: i32, y: i32) -> Px {
    // Centres chosen for the reduced icon. The pitch stays countable
    // without colour, with a shorter outer pair on the higher notes.
    let (starts, glaze): (&[i32], _) = match t {
        Tex::NoteAmber => (&[14], [0x663B29, 0x985732, 0xBC7942]),
        Tex::NoteCyan => (&[8, 20], [0x284753, 0x356E7B, 0x5298A2]),
        Tex::NoteRose => (&[6, 14, 22], [0x603042, 0x8B4459, 0xB45E76]),
        Tex::NoteGreen => (&[4, 10, 18, 24], [0x354A37, 0x547347, 0x7F9D56]),
        _ => unreachable!(),
    };
    for &start in starts {
        let top = if (start - 14).abs() >= 8 { 11 } else { 8 };
        if (start..start + 4).contains(&x) && (top..24).contains(&y) {
            return match y - top {
                _ if y == 23 || x - start == 3 => finish(0xBB8C56, 0.49, 0.22).glow(0.22),
                0..=2 => finish(0xF5DCA3, 0.54, 0.26).glow(0.72),
                _ => finish(0xE2C58C, 0.53, 0.26).glow(0.58),
            };
        }
    }
    let (u, v) = (x.min(31 - x), y.min(31 - y));
    let i = if u + v < 11 || v < 4 {
        0
    } else if (5..=8).contains(&y) || (x <= 7 && y < 15) || (21..=25).contains(&y) && x >= 18 {
        2
    } else {
        1
    };
    finish(glaze[i], 0.41, 0.23).glow([0.06, 0.18, 0.25][i])
}

fn star(lit: bool, a: i32, b: i32) -> Px {
    let (u, v) = (15 - a, 15 - b);
    let (short, long) = (u.min(v), u.max(v));
    let i = match (short, long) {
        _ if u + v < 4 => 3,
        (0, 0..=11) | (1, 0..=7) => 2,
        _ if u + v < 7 => 2,
        (5..=6, 6..=7) | (1, 8..=9) => 1,
        _ => 0,
    };
    let p = if lit { [0x69402D, 0xB07643, 0xDFAE62, 0xF7DA98] } else { [0x2D303D, 0x49505B, 0x656F7B, 0x848D91] };
    finish(p[i], if i > 0 { 0.51 } else { 0.39 }, 0.23).glow(if lit { [0.07, 0.28, 0.64, 0.91][i] } else { 0.0 })
}

pub(super) fn face(t: Tex, x: i32, y: i32) -> Px {
    use Tex::*;
    if t == Bell {
        return bell(x, y);
    }
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let edge = a.min(b);
    // One cast rail and folded corner shoes leave a broad bed of enamel.
    let rim = if t == StarDark { IRON } else { BRASS };
    if edge == 0 {
        return finish(0x392D30, 0.32, 0.13);
    }
    if edge <= 2 || a + b < 8 {
        let i = match (a, b) {
            (2..=3, 2..=3) => 4,
            _ if x + y < 31 => 3,
            _ => 2,
        };
        return finish(rim[i], 0.50, 0.32);
    }
    if matches!(t, NoteAmber | NoteCyan | NoteRose | NoteGreen) {
        return songstone(t, x, y);
    }
    if matches!(t, StarLit | StarDark) {
        return star(t == StarLit, a, b);
    }
    let (seal, ground, inlay) = match t {
        ThornCrest => (&TUSKS, 0x364437, [0x829454, 0xAABE6C, 0xE2CC86]),
        GlassCrest => (&MANTIS, 0x473047, [0xA25B77, 0xCB849F, 0xECC5AE]),
        ChimeCrest => (&BELL, 0x523037, [0xA76743, 0xCD9056, 0xF1C378]),
        BloomCrest => (&ORCHID, 0x284440, [0x568770, 0x84B997, 0xE1C685]),
        SunCrest => (&SUN, 0x3D4051, [0xAD7840, 0xD5A452, 0xF1D28B]),
        StormCrest => (&OWL, 0x293A4A, [0x577F99, 0x82ABC0, 0xD4D3B4]),
        MoonCrest => (&ECLIPSE, 0x373047, [0x7F6B96, 0xAC94C3, 0xE0BEB6]),
        KilnCrest => (&CRUCIBLE, 0x3B3536, [0xAB5540, 0xD17B46, 0xE9BA68]),
        Reliquary => (&KEY, 0x273F43, [0x4C8A82, 0x71B9A6, 0xEACA83]),
        _ => unreachable!(),
    };
    // The reliquary truncates the slab at y=20. Lift the key to fit.
    let top = if t == Reliquary { 2 } else { 4 };
    if a >= 4 && (top..top + 24).contains(&y) {
        let code = seal[((y - top) / 2) as usize][((a - 4) / 2) as usize];
        match code {
            b'+' => return finish(inlay[2], 0.55, 0.33).glow(0.65),
            b'X' => return finish(inlay[1], 0.50, 0.26).glow(0.43),
            b'x' => return finish(inlay[0], 0.47, 0.21).glow(0.28),
            _ => {}
        }
    }
    finish(ground, if edge == 3 { 0.32 } else { 0.39 }, 0.18)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn enamel_is_opaque_and_each_sigil_reads_differently() {
        let mut designs = HashSet::new();
        for &t in &Tex::ALL[Tex::Bell as usize..=Tex::KilnCrest as usize] {
            let art = super::super::paint(t).unwrap();
            assert!(art.alpha.iter().all(|&a| a == 1.0));
            assert!(designs.insert(art.bake().0), "{t:?}");
            assert_eq!(art.glow.iter().any(|&v| v > 0.4), t != Tex::StarDark);
        }
    }

    #[test]
    fn pitch_bars_are_countable_in_grayscale_at_sixteen_pixels() {
        use Tex::*;
        for (i, t) in [NoteAmber, NoteCyan, NoteRose, NoteGreen].into_iter().enumerate() {
            let layer = crate::paint::bake(&crate::paint::paint(t));
            let row = &layer.color[1][8 * 16 * 4..9 * 16 * 4];
            let mut last = false;
            let mut bars = 0;
            for &[r, g, b, _] in row.as_chunks::<4>().0 {
                let bright = 2 * r as u16 + 7 * g as u16 + b as u16 > 1600;
                bars += usize::from(bright && !last);
                last = bright;
            }
            assert_eq!(bars, i + 1, "{t:?}");
        }
    }
}
