//! Enamel on hammered metal. Each half face mirrors across the vertical
//! centre seam, so the crest can be read on a wall from either direction.

use super::{BRASS, IRON, Px, Tex, finish, hex, metal, stud};
use crate::paint::brush::{blend, tone};

// Ten half-rows. The cut jewellery is set in smaller, single pixel bezels.
type Seal = [&'static [u8; 5]; 10];
const TUSKS: Seal = [
    b"....+", b"X...X", b".XXXX", b".+X+X", b"..XXX",
    b"+..+X", b"X..XX", b"X+X.+", b".XX.+", b"...XX",
];
const MANTIS: Seal = [
    b"+....", b".X.X.", b"XXX.X", b".XXXX", b"..+X+",
    b"X...X", b".XX.+", b".+X.X", b".X.X.", b"...+.",
];
const BELL: Seal = [
    b"....+", b"...XX", b"..X..", b"..X+X", b".XX.X",
    b".XX.X", b".X.XX", b"XXXXX", b"+...+", b"....X",
];
const ORCHID: Seal = [
    b"....X", b".+.XX", b".XX.X", b"..XX+", b"XX.X.",
    b".X+.+", b"..X.X", b".X.X.", b".+..X", b"....+",
];
const SUN: Seal = [
    b"....+", b".X..X", b"..+XX", b"..X..", b"+XX.+",
    b"..X.+", b"..X..", b"..+XX", b".X..X", b"....+",
];
const OWL: Seal = [
    b"+....", b"XX..+", b".XXXX", b"X...X", b"X.+.X",
    b".XXX+", b"..X.X", b".X.X.", b"...XX", b"....+",
];
const ECLIPSE: Seal = [
    b"....+", b"..+..", b"....X", b"X..+X", b"X....",
    b"XX..+", b".XX..", b".+XXX", b"...XX", b"....+",
];
const CRUCIBLE: Seal = [
    b"X..+.", b"X.XX.", b".XXX+", b"X...X", b"X.+..",
    b"XXX.X", b".X+XX", b"..X..", b".+XXX", b"X...+",
];
const KEY: Seal = [
    b"....+", b"...XX", b"..X.+", b".X.X.", b"X.+.X",
    b".X.X.", b"..X.+", b"...XX", b"....+", b".....",
];

fn style(t: Tex) -> (u32, u32, &'static Seal) {
    use Tex::*;
    match t {
        ThornCrest => (0x293F32, 0xC2EE69, &TUSKS),
        GlassCrest => (0x37275B, 0xFF91D6, &MANTIS),
        ChimeCrest => (0x552032, 0xFFB05D, &BELL),
        BloomCrest => (0x163D42, 0x56FFC1, &ORCHID),
        SunCrest => (0x243363, 0xFFCE49, &SUN),
        StormCrest => (0x1C2855, 0x77CEFF, &OWL),
        MoonCrest => (0x201948, 0xC19BFF, &ECLIPSE),
        KilnCrest => (0x113839, 0xFF9235, &CRUCIBLE),
        Reliquary => (0x102F43, 0x67FFDB, &KEY),
        NoteAmber => (0x833B13, 0xFFBB35, &KEY),
        NoteCyan => (0x145276, 0x32E9FF, &KEY),
        NoteRose => (0x782444, 0xFF529B, &KEY),
        NoteGreen => (0x27532E, 0x85F34D, &KEY),
        StarLit => (0x513524, 0xFFE880, &KEY),
        StarDark => (0x16233C, 0x445C81, &KEY),
        _ => unreachable!(),
    }
}

pub(super) fn face(t: Tex, x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let e = a.min(b);
    let shine = usize::from(x + y < 31);
    if t == Tex::Bell {
        // A wide band remains visible on the lip, where UVs are cropped.
        let u = (x + 2).rem_euclid(8);
        let shade = [1, 2, 3, 5, 4, 3, 3, 2][u as usize];
        return match y {
            0 | 7 | 17 | 22 | 30 => finish(BRASS[1], 0.18, 0.35),
            1 | 8 | 18 | 23 | 29 => metal(BRASS[4]),
            10..=15 if (u - 3).abs() + (y - 13).abs() < 3 => metal(0xFFF9BD).glow(0.9),
            11..=15 if u == 0 => metal(0x8D3829),
            24..=28 => metal(BRASS[shade]).glow(0.32),
            _ => metal(BRASS[shade.clamp(2, 4)]),
        };
    }
    let (dark, color, seal) = style(t);
    let bright = hex(color);
    let base = hex(dark);
    let muted = t == Tex::StarDark;
    let frame = if muted { &IRON } else { &BRASS };
    if e == 0 { return finish(0x201B29, 0.12, 0.13); }
    if (2..4).contains(&a) && (2..4).contains(&b) { return stud(frame, a, b); }
    if e == 1 || a + b < 7 { return metal(frame[2 + shine]); }
    if e == 4 && (a + b <= 12 || a.max(b) >= 14) || e == 2 && a.max(b) >= 5 {
        return metal(frame[3 + shine]);
    }
    if matches!(t, Tex::NoteAmber | Tex::NoteCyan | Tex::NoteRose | Tex::NoteGreen) {
        // One through four bars also distinguish pitches without colour.
        let n = 1 + (t as i32 - Tex::NoteAmber as i32);
        let start = 16 - (n * 5 - 2) / 2;
        let dx = x - start;
        if dx >= 0 && dx < 5 * n - 2 && dx % 5 <= 2 && (9..=22).contains(&y) {
            return if y == 22 || dx % 5 == 2 { metal(frame[2]) } else { metal(0xFFFFED).glow(0.95) };
        }
        let facet = ((a + 2 * b) as f32 / 45.0).clamp(0.1, 1.0);
        return Px::new(blend(base, bright, 0.5 + 0.5 * facet), 0.38 + 0.17 * facet).gloss(0.62).glow(0.48);
    }
    if matches!(t, Tex::StarDark | Tex::StarLit) {
        let (u, v) = (15 - a, 15 - b);
        if u * v <= 5 && u.max(v) <= 10 || u + v <= 6 {
            return Px::new(bright, 0.64).gloss(0.75).glow(if muted { 0.0 } else { 1.0 });
        }
        if u == v && (5..=7).contains(&v) { return metal(frame[3]); }
    } else if a >= 6 && (6..26).contains(&y) {
        let code = seal[(y as usize - 6) / 2][(a as usize - 6) / 2];
        if code != b'.' {
            let shine = if code == b'+' { 0.85 } else if y % 2 == 0 { 0.28 } else { 0.03 };
            return Px::new(blend(bright, hex(0xFFFEED), shine), 0.64).gloss(0.72).glow(0.72);
        }
    }
    let edging = e == 3 || a + b == 9;
    let factor = if edging { 0.5 } else { 0.87 + ((x * 7 + y * 13) % 9) as f32 * 0.028 };
    Px::new(tone(base, factor), if edging { 0.14 } else { 0.3 }).gloss(0.4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn enamel_is_opaque_and_each_sigil_reads_differently() {
        let mut designs = HashSet::new();
        for &t in &Tex::ALL[Tex::Bell as usize..=Tex::StarLit as usize] {
            let art = super::super::paint(t).unwrap();
            assert!(art.alpha.iter().all(|&a| a == 1.0));
            assert!(designs.insert(art.bake().0), "{t:?}");
            assert_eq!(art.glow.iter().any(|&v| v > 0.4), t != Tex::StarDark);
        }
    }
}
