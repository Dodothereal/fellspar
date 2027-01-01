//! Walnut, spun brass and a turquoise shellac label.
//! The model crops these 32px sheets at four pixels per eighth-block.

use super::{BRASS, IRON, Px, Tex, finish, metal, stud};

const WALNUT: [u32; 6] = [0x382629, 0x50302B, 0x663B30, 0x794836, 0x89553C, 0xA56C48];
const ENAMEL: [u32; 4] = [0x254244, 0x346767, 0x58A69A, 0x99D4B5];

fn spun(i: usize) -> Px {
    finish(BRASS[i], 0.49 + 0.014 * i as f32, 0.42)
}

pub(super) fn face(t: Tex, x: i32, y: i32) -> Px {
    use Tex::*;
    match t {
        GramophoneCase | GramophoneFront => cabinet(x, y, t == GramophoneFront),
        GramophoneDeck => deck(x, y),
        GramophoneBrass => brass(x, y),
        GramophoneFlute => {
            // The backs of the petals catch a broad light between two folds.
            let u = x.min(31 - x);
            let i = match (u, y) {
                (_, 0..=1) | (4..=5, 4..=15) => 4,
                (_, 18..=19) | (7, 5..=15) => 1,
                (8..=10, 4..=16) | (13.., 2..=6) => 3,
                (11..=12, 4..=13) => 4,
                _ => 2,
            };
            spun(i)
        }
        GramophoneMouth => bell(x, y),
        GramophoneEdge => match y {
            20 => finish(0x443C48, 0.51, 0.37),
            22 => spun(if (8..=13).contains(&x) { 4 } else { 3 }),
            _ => finish(0x251E29, 0.45, 0.27),
        },
        GramophoneDisc => disc(x, y),
        GramophoneDiscEast => disc(31 - y, x),
        GramophoneDiscNorth => disc(31 - x, 31 - y),
        GramophoneDiscWest => disc(y, 31 - x),
        GramophoneArm => {
            let i = match y {
                16 => 4,
                17..=18 => 3,
                19 => 1,
                _ => 2,
            };
            finish(IRON[i], 0.49, 0.38)
        }
        // Both the knob and the stylus are just one model unit wide. The
        // four-pixel setting must land on the head in every orientation.
        GramophonePickup => match (x % 4, y % 4) {
            (1 | 2, 1..=2) => finish(ENAMEL[(4 - y % 4) as usize], 0.54, 0.32),
            (_, 0) => metal(BRASS[3]).gloss(0.38),
            (_, 3) => finish(IRON[1], 0.39, 0.31),
            _ => spun(1),
        },
        GramophoneGrip if y == 19 => spun(3),
        GramophoneGrip => finish([0x3B2828, 0x704739, 0x55352E, 0x312326][(x % 4) as usize], 0.48, 0.21),
        _ => unreachable!(),
    }
}

fn walnut(x: i32, y: i32) -> Px {
    let i = match (x, y) {
        (4..=12, 9..=10) | (10..=16, 8) | (20..=25, 16) | (14..=20, 17) | (4..=9, 27) | (17..=26, 28) => 4,
        (8..=11, 12) | (12..=19, 11) | (2..=12, 18..=19) | (22..=29, 25..=26) | (9..=14, 29) => 2,
        _ => 3,
    };
    finish(WALNUT[i], 0.43, 0.19)
}

fn cabinet(x: i32, y: i32, front: bool) -> Px {
    // Only the bottom eight rows wrap the case. The inner pair of brass
    // corners sits at the ends of the narrower, 24-pixel front.
    let u = x.min(31 - x);
    match (u, y) {
        (_, 24) => return finish(WALNUT[5], 0.52, 0.20),
        (_, 30) => return finish(WALNUT[2], 0.47, 0.18),
        (_, 31) => return finish(WALNUT[0], 0.36, 0.11),
        (0..=1 | 4..=5, 25..=29) => return spun(if y < 27 { 3 } else { 2 }),
        (_, 25) => return finish(WALNUT[1], 0.36, 0.13),
        _ => {}
    }
    if front {
        // Swept wings meet a lozenge of the label's turquoise enamel.
        match (u, y) {
            (14.., 26) | (13, 27..=28) => return spun(4),
            (14.., 27) => return finish(ENAMEL[3], 0.55, 0.36),
            (14.., 28) => return finish(ENAMEL[2], 0.52, 0.32),
            (14.., 29) => return spun(2),
            (7..=10, 26) | (10..=12, 27) => return spun(3),
            (11..=12, 28) => return spun(2),
            _ => {}
        }
    } else if matches!(u, 10 | 11 | 14) && (26..=28).contains(&y) {
        return finish(WALNUT[0], 0.31, 0.09);
    }
    walnut(x, y)
}

fn deck(x: i32, y: i32) -> Px {
    let (a, b) = (x.min(31 - x), y.min(31 - y));
    let (edge, end) = (a.min(b), a.max(b));
    match (edge, end) {
        (2..=5, 5..=6) => spun(3),
        (0 | 4, _) => finish(WALNUT[1], 0.39, 0.14),
        (1 | 5, 5..) => finish(WALNUT[5], 0.49, 0.21),
        _ => walnut(x, y),
    }
}

// Four pixels across each turn of the crook. Follow the horizontal bend
// with the highlight and sleeve the stem in verdigris at the pivot.
fn brass(x: i32, y: i32) -> Px {
    let u = (x % 4) as usize;
    match y {
        19 | 23 => spun(1),
        20 => spun(4),
        21..=22 => finish(ENAMEL[[1, 2, 1, 0][u]], 0.46, 0.23),
        8..=11 => spun([3, 4, 3, 2][(y - 8) as usize]),
        _ => spun([3, 4, 3, 2][u]),
    }
}

fn bell(x: i32, y: i32) -> Px {
    // Four projecting petals frame a recessed throat. The rolled lip
    // follows the four 4x4 cutouts in the corners of the silhouette.
    const FLARE: [&[u8; 24]; 20] = [
        b"....7777776666666666....",
        b"....6544433333444446....",
        b"....6655433333445556....",
        b"....6655443333445556....",
        b"777766554433334455666666",
        b"665545554322223445555446",
        b"654444553321112344444456",
        b"644433322110000112334446",
        b"644433321000000012223336",
        b"633332221000000012223336",
        b"633332221000000012223336",
        b"644443321100000012334446",
        b"655554432211111123455566",
        b"656655444332222345566666",
        b"656655443445554435566666",
        b"666665544455555444666666",
        b"....6544445566644555....",
        b"....6544455666664455....",
        b"....5444444555544445....",
        b"....6666666666665555....",
    ];
    const COPPER: [u32; 8] = [0x2C2022, 0x55332A, 0x76442B, 0x965A34, 0xB6733D, 0xCD914C, 0xE2B565, 0xF5D490];
    if !(4..28).contains(&x) || y >= 20 {
        return spun(2);
    }
    let code = FLARE[y as usize][(x - 4) as usize];
    if code == b'.' {
        return spun(2);
    }
    let i = (code - b'0') as usize;
    let h = [0.19, 0.27, 0.35, 0.42, 0.46, 0.51, 0.56, 0.58][i];
    finish(COPPER[i], h, if i < 2 { 0.13 } else { 0.41 })
}

fn disc(x: i32, y: i32) -> Px {
    // All three platter tops meet half a pixel either side of the spindle.
    // Two soft wedges of window light cross just the outer grooves.
    let (a, b) = (x as f32 - 13.5, y as f32 - 21.5);
    let r = a.hypot(b);
    if r < 1.0 {
        return stud(&BRASS, x - 13, y - 21).gloss(0.38);
    }
    if r < 3.2 {
        return finish(ENAMEL[if b < -0.5 { 3 } else { 2 }], 0.48, 0.12);
    }
    if r < 4.0 {
        return spun(3);
    }
    let slant = (a + b * 0.63).abs();
    let groove = (5.5..6.4).contains(&r) || (8.5..9.3).contains(&r);
    let c = if slant < 0.17 * r && r >= 5.0 {
        0x63606D
    } else if slant < 0.40 * r {
        0x464451
    } else if groove {
        0x332D39
    } else {
        0x211F29
    };
    finish(c, if groove { 0.45 } else { 0.48 }, 0.42)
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
