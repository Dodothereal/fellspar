//! Plaster, fired clay, stone and glazing for the house blocks.

use super::*;

/// A broad lime wash, pulled upwards with a trowel. The same patches
/// show through the open triangles of the timber frames.
pub(super) fn plaster(x: i32, y: i32) -> Px {
    const LIME: [&[u8; 16]; 16] = [
        b"......+++++++...",
        b".....+++++++....",
        b"....+++++.......",
        b"....++..........",
        b".............--.",
        b"..........-----.",
        b"........------..",
        b".......----.....",
        b"......---.......",
        b"++.............+",
        b".........+++++++",
        b".........+++....",
        b"..---...........",
        b".---............",
        b"--.......+++++.-",
        b".......+++++....",
    ];
    let (c, h) = match (x, y) {
        (17..=22, 12) | (14..=17, 13) | (13..=14, 14) => (0x908168, 0.375),
        (16..=21, 11) | (13..=16, 12) | (3..=8, 24) => (0xB1A483, 0.46),
        _ => match LIME[y as usize / 2][x as usize / 2] {
            b'+' => (0xADA186, 0.455),
            b'-' => (0x998A70, 0.39),
            _ => (0xA59578, 0.425),
        },
    };
    finish(c, h, 0.025)
}

/// Clay pans with a stepped arch at the open end. Three folds fit
/// across the block. The middle one spreads a little wider at the lip.
pub(super) fn pantiles(x: i32, y: i32) -> Px {
    const CLAY: [u32; 7] = [0x663B33, 0x7C4234, 0x8D4D3C, 0x9E5943, 0xB0684D, 0xBD7856, 0xC98C68];
    let (col, u) = match x {
        0..10 => (0, x),
        10..22 => (1, x - 10 - (x - 13).clamp(0, 2)),
        _ => (2, x - 22),
    };
    let u = u as usize;
    let arch = [0, 0, 1, 2, 2, 2, 2, 1, 1, 0][u];
    let depth = (y - arch) & 31;
    let (row, v) = (depth / 16, depth % 16);
    let warm = (col, row) == (0, 1) || (col, row) == (1, 0);
    let shade = [2usize, 3, 4, 4, 4, 3, 3, 3, 2, 2][u];
    let h = [0.35, 0.39, 0.45, 0.51, 0.54, 0.54, 0.49, 0.44, 0.38, 0.35][u];
    let (i, height) = match v {
        0 => (usize::from(!(2..=6).contains(&u)), 0.23),
        1..=2 => (shade - 1, h - 0.075),
        14..=15 if matches!((x, row), (14..=16, 0) | (28..=29, 1)) => (2, h - 0.045),
        15 if (1..=4).contains(&u) => (shade + 1, h + 0.025),
        15 => (shade, h),
        6..=11 if (2..=3).contains(&u) && warm => (5, h + 0.02),
        3..=5 if x == 24 && row == 0 => (6, h + 0.025),
        _ if warm && (4..=6).contains(&u) => (4, h),
        _ => (shade, h),
    };
    finish(CLAY[i], height, if i >= 4 { 0.11 } else { 0.065 })
}

/// Interleaving scallops. The overlap continues from the bottom of the
/// texture to the top. Only the broken lips show fresh blue slate.
pub(super) fn slate(x: i32, y: i32) -> Px {
    const SLATE: [u32; 6] = [0x303C43, 0x3B4B53, 0x465964, 0x516671, 0x60757D, 0x75868A];
    let toe = |u: i32| [0, 1, 2, 2, 3, 4, 4, 4][u.min(15 - u) as usize];
    let mut row = y / 8;
    let mut v = y % 8;
    if v < toe((x + row * 8 + 8) & 15) {
        row = (row + 3) % 4;
        v += 8;
    }
    let across = (x + (row % 2) * 8) & 31;
    let u = across % 16;
    let foot = 7 + toe(u) - v;
    let id = (row * 2 + across / 16) as usize;
    let shade = [3usize, 3, 4, 3, 3, 2, 3, 4][id];
    match (u, foot) {
        (0, _) | (1..=2, 0) | (12..=15, 0) => finish(SLATE[0], 0.28, 0.055),
        (_, 0) => finish(SLATE[1], 0.32, 0.07),
        (5..=8, 1) if id == 0 || id == 6 => finish(SLATE[5], 0.495, 0.18),
        (3..=4, 1) | (5..=9, 2) if id == 3 => finish(SLATE[2], 0.405, 0.08),
        (2..=4, 1) if id != 3 => finish(SLATE[shade + 1], 0.485, 0.16),
        _ if v <= toe((u + 8) % 16) + 1 => finish(SLATE[shade - 1], 0.38, 0.09),
        _ => finish(SLATE[shade], 0.45, 0.13),
    }
}

/// Broad water-worn faces in small clusters of river grey, green schist
/// and warm sandstone. Gravel only shows where three stones meet.
pub(super) fn paving(x: i32, y: i32) -> Px {
    const STONES: [&[u8; 16]; 16] = [
        b"aaabbbbbccccccaa",
        b"aaabbbbbccccccaa",
        b"aaabbbbbbccccddd",
        b"eeebbbbbbfffdddd",
        b"eeeeegggfffffddd",
        b"eeeeegggfffffddd",
        b"eeeegggggffffhhe",
        b"iieegggggjjjhhhi",
        b"iiiiggggjjjjhhhi",
        b"iiiiikkkjjjjjhhi",
        b"iiiiikkkkjjjjlli",
        b"mmmmkkkkknnnllll",
        b"mmmmkkkkknnnllll",
        b"mmmmmpppnnnnnllm",
        b"aammpppppnnnnnaa",
        b"aaappppppcccnnaa",
    ];
    // Each pigment has its own cool wet foot and dry crown.
    const RIVER: [[u32; 3]; 5] = [
        [0x6C6C66, 0x86867A, 0x959385],
        [0x69625E, 0x8B7D70, 0x9E8D79],
        [0x646A65, 0x7A847A, 0x899387],
        [0x716C63, 0x978B79, 0xA79C86],
        [0x585E5E, 0x6E7878, 0x808886],
    ];
    let at = |x: i32, y: i32| STONES[((y & 31) / 2) as usize][((x & 31) / 2) as usize];
    let stone = at(x, y);
    let p = RIVER[match stone {
        b'b' | b'l' | b'j' => 1,
        b'c' | b'i' | b'h' => 2,
        b'd' | b'g' | b'm' => 3,
        b'e' | b'n' | b'p' => 4,
        _ => 0,
    }];
    let right = at(x + 1, y);
    let down = at(x, y + 1);
    let top = at(x, y - 2) != stone;
    let left = at(x - 2, y) != stone;
    match (right != stone, down != stone) {
        (true, true) if right != down => finish(0x57534F, 0.245, 0.055),
        (true, _) | (_, true) => finish(p[0], 0.33, 0.085),
        _ if top && left || at(x + 1, y + 1) != stone => finish(p[0], 0.38, 0.085),
        _ if at(x + 2, y + 2) != stone => finish(p[1], 0.415, 0.11),
        _ if at(x - 3, y - 3) != stone && !left => finish(p[2], 0.485, 0.155),
        _ => finish(p[1], 0.47, 0.125),
    }
}

/// Four sunbells opening outwards, with sage slip leaves filling the
/// corners. Their long stems enclose a small russet seed.
pub(super) fn mosaic(x: i32, y: i32) -> Px {
    const BLOOM: [&[u8; 8]; 8] = [
        b"......oo",
        b".....ggg",
        b"..ll.gyy",
        b"..Lll.oy",
        b"...lll.o",
        b".gg..l.s",
        b"ogyo..ss",
        b"ogyyosst",
    ];
    let (a, b) = (edge(x / 2) as usize, edge(y / 2) as usize);
    let (c, h) = match BLOOM[b][a] {
        b'y' => (0xAC793E, 0.445),
        b'g' => (0xC9984D, 0.46),
        b'o' => (0x925838, 0.41),
        b't' => (0x7C4234, 0.415),
        b'l' => (0x618076, 0.43),
        b'L' => (0x7D9480, 0.455),
        b's' => (0xBBA676, 0.45),
        _ => (0x3E5756, 0.39),
    };
    match (x, y) {
        (12..=16, 2) | (10..=11, 3) | (3, 12..=15) => finish(0xE5C47E, 0.465, 0.36),
        (12..=13, 9) | (9, 12..=13) => finish(0xAE8349, 0.42, 0.215),
        _ => finish(c, h, 0.235),
    }
}

/// Diamonds of hand-blown glass. Narrow leading passes behind a small
/// amber stud at every other crossing, leaving the view open between.
pub(super) fn glass(x: i32, y: i32) -> Px {
    let dx = ((x + 8) & 15) - 8;
    let dy = ((y + 8) & 15) - 8;
    let d = dx.abs() + dy.abs();
    let seam = (x - y) & 15;
    let cross = (x + y) & 15;
    match d {
        0..=2 => return finish(if dx + dy < 0 { 0xE7BA6E } else { 0xB67A40 }, 0.54, 0.45).alpha(0.86),
        3 => return finish(if dx + dy < 0 { 0x886141 } else { 0x574737 }, 0.48, 0.33).alpha(0.94),
        _ => {}
    }
    if seam == 0 || cross == 0 {
        return finish(0x38413F, 0.45, 0.18).alpha(0.925);
    }
    if cross == 15 || seam == 1 {
        return finish(if d >= 13 { 0x898876 } else { 0x697A71 }, 0.47, 0.29).alpha(0.78);
    }
    let warm = ((x + y) / 16 + (x - y).div_euclid(16)) & 1 == 0;
    match (cross, seam) {
        (11..=12, 4..=9) if !warm => finish(0xD0D9C6, 0.415, 0.62).alpha(0.40),
        (3..=4, 8..=12) if warm => finish(0xC5D0BA, 0.41, 0.56).alpha(0.30),
        _ if warm => finish(0x90A989, 0.395, 0.515).alpha(0.205),
        _ => finish(0x7BA1A0, 0.395, 0.515).alpha(0.225),
    }
}

/// Underglaze cobalt with four long petals and four shorter ones. A
/// second, smaller flower assembles from the corners of adjacent tiles.
pub(super) fn azure_tile(x: i32, y: i32) -> Px {
    let (a, b) = (15 - x.min(31 - x), 15 - y.min(31 - y));
    let (u, v) = (a.max(b), a.min(b));
    let corner = 30 - u - v;
    let (c, h) = match (u, v) {
        _ if corner <= 2 => (0xB88950, 0.435),
        _ if corner <= 5 && u > 13 => (0x70938E, 0.455),
        _ if (11..=13).contains(&u) && v >= 10 => (0x4C7487, 0.425),
        (0..=1, _) => (0xDCB86A, 0.47),
        (2, 0..=1) => (0xAB784B, 0.435),
        (3..=12, _) if v <= (12 - u).min(u - 2).min(3) => match (u, v) {
            (4..=8, 0) => (0x91B1AF, 0.48),
            (_, 0..=1) => (0x6595A3, 0.46),
            _ => (0x4C7E95, 0.435),
        },
        _ if (9..=17).contains(&(u + v)) && u - v <= 2 => {
            if u == v { (0xADBFAF, 0.47) } else { (0x718F92, 0.445) }
        }
        (12, 4..=5) | (11, 5..=6) => (0xBF985F, 0.435),
        (14..=15, 0..=3) => (0x395C74, 0.415),
        _ => (0x354A65, 0.385),
    };
    let glaze = if matches!((x, y), (14..=15, 6..=8) | (7..=8, 14) | (8..=9, 8)) { 0.44 } else { 0.27 };
    finish(c, h, glaze)
}

/// Dusty pink stone in low courses. Light lime pointing thins towards
/// the ends. A few cut faces expose curved bands of deeper iron red.
pub(super) fn rose_brick(x: i32, y: i32) -> Px {
    use crate::paint::pigments::ROSE;
    let row = y / 8;
    let across = (x + [0, 7, 2, 10][row as usize]) & 31;
    let (u, v) = (across % 16, y % 8);
    let id = (row * 2 + across / 16) as usize;
    let base = [3, 4, 3, 3, 2, 3, 4, 3][id];
    match (u, v) {
        (0, 0..=1 | 7) | (15, 0) => finish(ROSE[2], 0.26, 0.04),
        (0, _) | (_, 0) => finish(if (3..=9).contains(&u) { 0xBA8F7D } else { 0xAD826D }, 0.37, 0.035),
        (1..=4, 1) if id == 4 || id == 7 => finish(ROSE[base + 1], 0.46, 0.095),
        (5..=10, 4) | (9..=12, 3) | (3..=4, 5) if id == 0 || id == 5 => finish(ROSE[2], 0.415, 0.065),
        (8..=13, 2) | (5..=8, 3) if id == 5 => finish(ROSE[5], 0.48, 0.095),
        (1..=7, 5..=6) | (8..=11, 4..=5) if id == 1 => finish(ROSE[3], 0.425, 0.07),
        (5..=13, 7) if id == 2 || id == 6 => finish(ROSE[base - 1], 0.39, 0.055),
        (14..=15, 6..=7) if id == 4 => finish(ROSE[1], 0.335, 0.05),
        _ => finish(ROSE[base], 0.435, 0.075),
    }
}
