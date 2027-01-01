//! Under the weaver's stars. An indigo hanging on a brass roller,
//! with one ochre and one indigo length of cloth out to dry.

use super::Canvas;

const INK: u32 = 0x141331;
const WOOD: u32 = 0x472443;
const COPPER: u32 = 0xc16243;
const AMBER: u32 = 0xffb33e;
const LIGHT: u32 = 0xffed9a;
const PEARL: u32 = 0xf5bd84;
const THREAD: u32 = 0x484090;
const MID: i32 = 88;

pub(super) fn landscape(c: &mut Canvas) {
    night(c);
    // Lit underside of the open gable, with its leaded diamond light.
    for i in 0..=23 {
        c.bar(MID - i, 3 + i, 2 * i + 1, if i < 9 { 0x9d4544 } else { WOOD });
    }
    c.rect(MID - 21, 21, 43, 19, INK);
    for s in [-1, 1] {
        wing(c, s);
    }
    for i in 0..=23 {
        let y = 2 + i * 2 / 3;
        for s in [-1, 1] {
            let x = MID + i * s;
            c.rect(x, y, 1, 6, INK);
            c.dot(x, y, if s == 1 { 0x93c6ec } else { 0x7771bd });
            c.rect(x, y + 1, 1, 2, if s == 1 { 0x475698 } else { 0x3d367a });
            c.dot(x, y + 4, if i % 6 == 0 { LIGHT } else { COPPER });
            if i % 6 == 3 {
                c.dot(x, y + 1, 0x9a77ac);
            }
        }
    }
    c.sprite(MID - 4, 5, &[WOOD, COPPER, AMBER, LIGHT], &[
        "....1....", "...121...", "..10201..", ".1023201.", "122333221",
        ".1023201.", "..10201..", "...121...", "....1....",
    ]);
    spindle(c);
    shore(c);
}

fn night(c: &mut Canvas) {
    c.bands(&[
        (0, 0x111233), (4, 0x1e1b4e), (9, 0x302a69), (14, 0x54408b),
        (18, 0x7758a6), (22, 0xb07db8), (26, 0xf0afba),
    ]);
    // Star threads float above the roof and the dark mountain lake.
    let stars = [(19, 10), (28, 6), (37, 10), (49, 5), (53, 12), (43, 15), (37, 10)];
    for pair in stars.windows(2) {
        let (x, y) = pair[0];
        let (u, v) = pair[1];
        let n = i32::abs(x - u).max(i32::abs(y - v));
        for i in 0..n {
            c.dot(x + (u - x) * i / n, y + (v - y) * i / n, 0x6462a3);
        }
    }
    for (x, y) in stars {
        c.glint(x, y, 0xaca5f2, 0xfffedd);
    }
    for (x, y) in [(12, 4), (19, 2), (25, 16), (34, 3), (37, 15), (45, 10), (51, 2),
        (57, 8), (62, 12), (67, 3), (78, 5), (96, 2), (101, 5), (113, 9), (114, 3),
        (121, 13), (128, 7), (134, 2), (139, 12), (158, 4), (161, 15), (169, 10),
        (172, 2), (177, 6), (184, 3)] {
        c.dot(x, y, 0xb5c9f8);
    }
    for (x, y) in [(62, 6), (108, 6), (125, 3), (135, 14), (166, 6)] {
        c.glint(x, y, 0x89bfe6, 0xf8f8ff);
    }
    c.sprite(142, 3, &[0xc8e6ff, 0xfff7ce, 0x8586cf], &[
        ".....2000....", "...200.......", "..201........", ".201.........",
        ".011.........", "2011.........", "0111.........", "01110........",
        "201110.......", ".0111102....2", ".201111100002", "..2011111102.",
        "...2200002...", ".....222.....",
    ]);
    for (x, y, w) in [(115, 17, 18), (130, 16, 11), (152, 15, 15), (143, 17, 19),
        (19, 20, 17), (56, 16, 9), (31, 19, 11)] {
        c.bar(x, y, w, 0x997abc);
    }
    c.ridge(0x504585, &[
        (0, 17), (19, 21), (30, 18), (43, 25), (56, 21), (67, 25),
        (119, 26), (128, 21), (139, 25), (148, 21), (153, 22), (165, 16), (190, 22),
    ]);
    c.ridge(0x303367, &[
        (0, 15), (23, 24), (28, 23), (36, 27), (48, 25), (71, 20),
        (132, 25), (147, 29), (162, 25), (176, 20), (190, 20),
    ]);
    for (x, h) in [(11, 14), (18, 9), (24, 8), (30, 6), (41, 5), (51, 7),
        (129, 10), (135, 6), (139, 7), (158, 4), (164, 8), (169, 6), (175, 12)] {
        c.fir(x, 30, h, 0x272450);
    }
    c.bands(&[(30, 0x9175b4), (31, 0x4766a3), (34, 0x2d437d), (38, 0x252658)]);
    for (x, y, w) in [(12, 33, 17), (22, 35, 18), (26, 31, 16), (125, 33, 11),
        (137, 36, 8), (156, 31, 21), (159, 34, 11), (152, 38, 12)] {
        c.bar(x, y, w, 0x6880b8);
    }
    for (i, w) in [13, 9, 5, 6, 3, 5, 2, 3, 1].into_iter().enumerate() {
        c.bar(147 - w / 2 + i as i32 % 2, 30 + i as i32, w,
            if i % 2 == 0 { 0xa2ccf7 } else { 0x88a3dd });
    }
    c.ridge(INK, &[
        (0, 26), (15, 31), (20, 37), (38, 38), (49, 34),
        (122, 34), (132, 38), (154, 41), (175, 36), (190, 25),
    ]);
}

fn wing(c: &mut Canvas, s: i32) {
    let cx = MID + s * 30;
    c.rect(cx - 10, 25, 21, 13, WOOD);
    // High amber windows between the two pitches, with half-timber bays.
    for i in 0..=19 {
        let x = MID + s * (21 + i);
        let y = 20 + i / 3;
        if i < 3 {
            c.rect(x, 17, 1, 4, AMBER);
        }
        c.rect(x, y, 1, 4, INK);
        c.dot(x, y, if s == 1 { 0x909ce6 } else { 0x7176bf });
        c.dot(x, y + 1, 0x3f4a8f);
        c.dot(x, y + 3, COPPER);
    }
    for x in [cx - 6, cx, cx + 6] {
        c.rect(x - 2, 30, 5, 5, 0xb04b3d);
        c.rect(x - 1, 30, 3, 4, AMBER);
        c.dot(x, 31, LIGHT);
        c.bar(x - 1, 32, 3, COPPER);
    }
    let post = MID + s * 20;
    c.rect(post - 1, 19, 3, 19, INK);
    c.rect(post, 21, 1, 16, COPPER);
    for y in [22, 29] {
        c.glint(post, y, AMBER, LIGHT);
    }
    let window = MID + s * 17;
    c.rect(window - 1, 23, 3, 10, 0x813944);
    c.rect(window, 24, 1, 8, 0xf8823b);
    c.bar(window - 1, 27, 3, WOOD);
    c.rect(window - 1, 35, 3, 5, WOOD);
    c.bar(window - 1, 36, 3, COPPER);
    // A drying frame, washing trough and coloured light under the water.
    let dye = if s == 1 { 0x6358cd } else { 0xf09a39 };
    c.rect(cx - 10, 32, 21, 2, INK);
    c.bar(cx - 9, 32, 19, COPPER);
    for x in [cx - 9, cx + 9] {
        c.rect(x, 31, 2, 10, WOOD);
        c.bar(x, 31, 2, AMBER);
    }
    for i in [-1, 0, 1] {
        let x = cx + 4 * s + 3 * i;
        c.rect(x - 1, 33, 3, 5, dye);
        c.rect(x + 1, 33, 1, 5, if s == 1 { THREAD } else { COPPER });
        if i != 0 { c.bar(x - 1, 35, 3, 0xffdab2); }
    }
    let water = if s == 1 { 0x2fb8d7 } else { 0xd7458b };
    c.rect(cx - 11, 39, 23, 4, 0x674672);
    c.bar(cx - 10, 39, 21, 0xf1a69a);
    c.rect(cx - 9, 40, 19, 2, water);
    c.bar(cx - 5, 40, 9, if s == 1 { 0x97fffb } else { 0xff9ecb });
    c.bar(cx + 2, 41, 4, LIGHT);
    c.glint(cx - 6, 40, if s == 1 { 0x7ff3f1 } else { 0xff8cbd }, 0xffecdf);
}

fn spindle(c: &mut Canvas) {
    // The tapestry is the exact indigo variant, mirrored from the
    // generator's five-row quadrant. Two pixels make one stitch.
    const STAR: [&[u8; 6]; 5] = [b"*++**.", b"+**..+", b"+*+...", b"*..*.+", b"*+..+*"];
    c.rect(MID - 14, 13, 29, 22, INK);
    for i in -5i32..=5 {
        let x = MID - 1 + 2 * i;
        c.rect(x, 14, 1, 2, 0xea9d63);
        for j in -4i32..=4 {
            let rgb = match STAR[j.unsigned_abs() as usize][i.unsigned_abs() as usize] {
                b'*' => 0xffebbe,
                b'+' => 0xf9a331,
                _ => THREAD,
            };
            c.rect(x, 24 - 2 * j, 2, 2, rgb);
        }
    }
    for y in [12, 34] {
        c.rect(MID - 16, y, 33, 2, WOOD);
        c.bar(MID - 15, y, 31, COPPER);
    }
    for s in [-1, 1] {
        let x = MID + s * 14;
        c.rect(x - 1, 12, 3, 27, WOOD);
        c.rect(x, 12, 1, 26, COPPER);
        for y in [12, 34] {
            c.rect(x - 1, y - 1, 3, 3, 0xa74c38);
            c.glint(x, y, AMBER, LIGHT);
        }
        for y in [16, 25] {
            c.rect(x - 1, y + 2, 3, 4, if y == 16 { THREAD } else { 0xe0932d });
            c.bar(x - 1, y + 3, 3, PEARL);
            c.glint(x, y, AMBER, LIGHT);
        }
    }
    // A runner unrolls past the nine star stones.
    for i in 0..7 {
        let w = 7 + i * 2;
        c.bar(MID - w - 1, 40 + i, 2 * w + 3, 0xa9624c);
        c.bar(MID - w + 1, 40 + i, 2 * w - 1, THREAD);
        c.bar(MID - 1, 40 + i, 3, AMBER);
    }
    c.rect(MID - 6, 33, 13, 13, INK);
    for i in 0..9 {
        let x = MID - 4 + 4 * (i % 3);
        let y = 35 + 4 * (i / 3);
        let lit = matches!(i, 0 | 2 | 4 | 5 | 7);
        c.rect(x - 1, y - 1, 3, 3, if lit { 0xb56239 } else { 0x362b64 });
        c.glint(x, y, if lit { AMBER } else { 0x4c5195 }, if lit { LIGHT } else { 0x9494cc });
    }
}

fn shore(c: &mut Canvas) {
    for (x, h) in [(1, 44), (8, 24), (16, 30), (23, 16), (33, 11), (133, 16),
        (141, 9), (164, 13), (172, 26), (179, 22), (187, 42)] {
        c.fir(x, 39, h, INK);
    }
    let grass = [0x28275c, 0x465898, 0x78b9cf, 0x7763bc, 0xe4baf7];
    for (x, y) in [(0, 33), (9, 39), (21, 37), (27, 42), (37, 40), (54, 43),
        (113, 44), (129, 39), (141, 42), (154, 40), (165, 40), (177, 36)] {
        c.sprite(x, y, &grass, &[
            "....4.....2.", "1...3...41..", ".21.0..132.1", "..1003110.1.", "...000.000..",
        ]);
    }
    for (x, y) in [(4, 18), (15, 29), (20, 35), (36, 26), (42, 33), (34, 40),
        (125, 28), (135, 35), (139, 27), (158, 39), (173, 25), (184, 30), (179, 18)] {
        c.dot(x, y, LIGHT);
    }
}
