//! Mineral faces. Work in whole texels so contours, pits and fracture
//! lines stay crisp against the larger beds of colour.

use super::*;
use fellspar_core::noise::mix;

pub(super) fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        Rosestone => rosestone(),
        Verdigris => verdigris(),
        Pumice => pumice(),
        Shale => shale(),
        Travertine => travertine(),
        Jasper => jasper(),
        _ => return None,
    })
}

/// Break up each bed with a few half-tone flakes. An entire two-pixel
/// flake takes the same shade, but its height follows the host stratum.
fn bed(p: &Palette, profile: impl Fn(i32, i32) -> usize) -> Art {
    Art::fill(0.35, |u, v| {
        let (x, y) = ((u * SIZE as f32) as i32, (v * SIZE as f32) as i32);
        let shade = profile(x, y);
        let grain = match mix(x / 2, 0, y / 2, 87) % 12 {
            0 => shade.saturating_sub(1),
            1 => (shade + 1).min(6),
            _ => shade,
        };
        Px { h: p[shade].h, ..p[grain] }
    })
}

fn rosestone() -> Art {
    let p = palette([0x71354A, 0x9E485D, 0xC06479, 0xDA8792, 0xEFA3A7, 0xFFC5BD, 0xFFE7D8]);
    // Clouded pink bands with a folded white vein and dark garnet chips.
    let mut a = bed(&p, |x, y| {
        let fold = [0, 0, 1, 2, 3, 5, 6, 6, 5, 4, 2, 1, 1, 2, 2, 1][x as usize / 2];
        let ripple = [0, 1, 2, 1, 0, -1, -2, -1][y as usize / 4];
        match (y + fold + ripple).rem_euclid(32) {
            0..=2 | 10..=12 | 24..=26 => 4,
            3 | 13 | 20 | 27 if x > 3 && x < 27 => 5,
            7..=8 | 16 | 22 | 30 => 2,
            17 => 1,
            18 => 6,
            19 => 5,
            _ => 3,
        }
    });
    for (x, y) in [(1, 5), (10, 23), (22, 12), (26, 28)] {
        fine(&mut a, &p, x, y, &["..21", ".1102", "3225", ".55"]);
    }
    fine(&mut a, &p, 28, 19, &["....65", "..65", "55", "4"]);
    fine(&mut a, &p, 10, 14, &[".65", "..54", "....54", "......54"]);
    dots(&mut a, p[6].gloss(0.38), &[(4, 2), (23, 8), (9, 20), (17, 26), (31, 31)]);
    a
}

fn verdigris() -> Art {
    let p = palette([0x12313E, 0x15505B, 0x157578, 0x169890, 0x38B6A2, 0x6CDBBE, 0xACF5D7]);
    // Uneven, interlocking turquoise rosettes with dark inclusions. The
    // mineral grows out from several centres, including across tile edges.
    let mut a = bed(&p, |x, y| {
        let mut nearest = i32::MAX;
        for (cx, cy) in [(3, 3), (16, 8), (26, 1), (6, 18), (20, 24), (29, 15)] {
            let dx = ((x - cx + 16).rem_euclid(32) - 16).abs();
            let dy = ((y - cy + 16).rem_euclid(32) - 16).abs();
            nearest = nearest.min(2 * dx.max(dy) + dx.min(dy));
        }
        match nearest {
            0..=2 | 17 => 1,
            3..=4 | 12 | 18.. => 2,
            5 | 10..=11 | 16 => 3,
            7..=8 | 15 => 5,
            _ => 4,
        }
    });
    let host = palette([0x213040, 0x344354, 0x47535D, 0x5D6A6A, 0x8B8A72, 0xC29B61, 0xECD28A]);
    fine(&mut a, &host, 26, 6, &["..32", ".2310", "1210", "20", "1"]);
    fine(&mut a, &host, 8, 24, &["..21", "43212", ".2110", "...10", ".....0"]);
    fine(&mut a, &host, 18, 15, &[".42", "3100", "..1"]);
    for (x, y) in [(1, 5), (10, 7), (22, 3), (3, 14), (26, 18), (15, 23), (29, 30)] {
        fine(&mut a, &p, x, y, &["..6", ".54", "543", "32"]);
    }
    a
}

fn pumice() -> Art {
    let p = palette([0x71636B, 0x91848A, 0xACA3A2, 0xC5BCB4, 0xDBD4C5, 0xECE8D8, 0xFFFAE9]);
    let mut a = bed(&p, |x, y| {
        let drift = [1, 0, 2, 3, 5, 3, 2, 1][y as usize / 4];
        let patch = mix((x + drift) % 32 / 4, 0, y / 4, 37);
        [4, 5, 4, 3, 4, 4, 5, 4][patch as usize % 8]
    });
    // The lip nearest the viewer is bright. The opposite wall is in
    // shadow, recessed into the sponge rather than raised like gravel.
    for (x, y) in [(2, 1), (18, 4), (9, 11), (27, 16), (4, 23), (19, 26)] {
        fine(&mut a, &p, x, y, &[".211", "21002", "21223", ".335", "..65"]);
    }
    fine(&mut a, &p, 22, 14, &[".21", "103", "235", ".6"]);
    fine(&mut a, &p, 11, 24, &[".21112", "10223", "3356"]);
    for (x, y) in [(11, 3), (28, 2), (1, 8), (15, 7), (23, 10), (4, 15), (16, 17), (11, 22), (25, 24), (30, 28), (13, 30)] {
        fine(&mut a, &p, x, y, &[".21", "213", ".56"]);
    }
    for (x, y) in [(8, 1), (17, 1), (24, 5), (6, 8), (30, 10), (17, 12), (0, 13), (22, 16), (9, 18),
                   (14, 20), (2, 20), (21, 21), (16, 26), (10, 28), (3, 30), (26, 30)] {
        fine(&mut a, &p, x, y, &["2", "5"]);
    }
    a
}

fn shale() -> Art {
    let p = palette([0x131E32, 0x1B2A41, 0x293A53, 0x394E68, 0x50687F, 0x71879A, 0xA6BCCA]);
    let mut a = bed(&p, |x, y| {
        let fault = [0, 0, 0, 1, 1, 1, 2, 2, 2, 1, 0, 0, 0, -1, -1, 0][x as usize / 2];
        let layer = (y + fault).rem_euclid(32);
        match layer {
            0 | 8 | 13 | 22 | 27 => 1,
            1 | 14 | 23 if x < 24 => 5,
            2 | 5 | 9 | 15 | 18 | 24 | 28 => 4,
            6..=7 | 12 | 19..=21 | 26 | 30..=31 => 2,
            _ => 3,
        }
    });
    // Flakes split through several thin laminae in short irregular steps.
    fine(&mut a, &p, 4, 2, &["....32", "...210", "...10", "..10", "210", "554"]);
    fine(&mut a, &p, 21, 13, &[".12", "..02", "...12", "....10", "....21000", ".....5445"]);
    fine(&mut a, &p, 14, 25, &["...21", "..102", ".11", "00", "45"]);
    for (x, y) in [(19, 3), (30, 9), (8, 16), (26, 23), (1, 28)] {
        fine(&mut a, &p, x, y, &["..45554", "33222"]);
    }
    a
}

fn travertine() -> Art {
    let p = palette([0x8B5939, 0xB8814E, 0xD6A868, 0xE9C587, 0xF5DDA2, 0xFCEABD, 0xFFF9DE]);
    let mut a = bed(&p, |x, y| {
        let wave = [0, 0, 1, 1, 2, 2, 1, 0, 0, 0, -1, -1, 0, 1, 1, 0][x as usize / 2];
        match (y + wave).rem_euclid(32) {
            0..=3 | 9 | 17 | 22..=23 | 29 => 5,
            4 | 18 | 30 => 6,
            6 | 14 | 20 | 25..=26 => 3,
            7 | 15 | 27 => 2,
            _ => 4,
        }
    });
    // Thin open cavities run parallel to the limestone beds.
    for (x, y) in [(1, 6), (19, 8), (10, 13), (26, 15), (3, 21), (17, 26), (29, 27)] {
        fine(&mut a, &p, x, y, &["..32", "21122", ".654"]);
    }
    for (x, y) in [(14, 4), (26, 2), (6, 10), (18, 15), (12, 21), (23, 23), (6, 28)] {
        fine(&mut a, &p, x, y, &["22.3", "56"]);
    }
    a
}

fn jasper() -> Art {
    let p = palette([0x4F2031, 0x782C32, 0x9B392E, 0xB94F2D, 0xD76C34, 0xF49A46, 0xFFD689]).map(|px| px.gloss(0.26));
    let mut a = bed(&p, |x, y| {
        let bend = [0, -1, -3, -4, -4, -4, -3, -1, 1, 3, 4, 4, 3, 3, 2, 1][x as usize / 2];
        let fault = [0, 0, 1, 1, 0, -1, -1, 0][y as usize / 4];
        match (y + bend + fault).rem_euclid(32) {
            0..=2 | 7 | 14 | 20..=23 | 31 => 2,
            3 | 8 | 15..=16 | 27 => 1,
            4 | 11 | 18..=19 | 25 => 4,
            9 | 17 | 26 => 5,
            _ => 3,
        }
    });
    // Brecciated nodules with ochre rims interrupt the tilted red beds.
    for (x, y) in [(4, 2), (20, 5), (8, 19), (25, 24)] {
        fine(&mut a, &p, x, y, &[".455", "53215", "421105", ".42214", "..543", "...45"]);
    }
    fine(&mut a, &p, 16, 15, &["....12", "..21", ".114", "025", "5"]);
    fine(&mut a, &p, 29, 11, &[".64", "53", "3"]);
    dots(&mut a, p[6], &[(2, 4), (8, 9), (23, 11), (13, 14), (19, 28), (27, 20)]);
    a
}
