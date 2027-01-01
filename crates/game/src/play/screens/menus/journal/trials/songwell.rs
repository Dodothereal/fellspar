//! First light on the spring. The pipes and the gallery roofs are the
//! red-velvet, clay-tile variant, seen from the conductor's approach.

use super::Canvas;

const SHADOW: u32 = 0x392745;
const ROSE: u32 = 0xba5462;
const BRICK: u32 = 0x863e52;
const PEACH: u32 = 0xf59a73;
const GOLD: u32 = 0xffc15c;
const IVORY: u32 = 0xffefbf;

pub(super) fn landscape(c: &mut Canvas) {
    morning(c);
    // The concert platform projects over the lake.
    c.rect(43, 33, 110, 7, 0x36445d);
    c.rect(46, 32, 104, 3, 0xb86964);
    c.bar(42, 34, 112, IVORY);
    c.bar(44, 37, 108, 0x756076);
    organ(c);
    for s in [-1, 1] {
        arcade(c, s);
        harp(c, s);
    }
    spring(c);
    blossoms(c);
}

fn morning(c: &mut Canvas) {
    c.bands(&[
        (0, 0x488dc1), (3, 0x63acce), (7, 0x8dd3db), (11, 0xbde8df),
        (15, 0xffedc4), (19, 0xffcf9e),
    ]);
    c.disc(37, 13, 8, 0xffda91);
    c.disc(37, 13, 6, 0xfff8d4);
    // Thin morning cloud cuts the lower edge of the disc.
    for (x, y, w) in [(12, 12, 22), (21, 11, 8), (31, 16, 24), (45, 15, 6),
        (57, 6, 14), (62, 5, 6), (72, 8, 5), (109, 4, 17), (119, 3, 5),
        (137, 10, 31), (143, 9, 15), (150, 8, 4), (165, 12, 9)] {
        c.bar(x, y, w, 0xfff6d4);
    }
    c.ridge(0xb28995, &[
        (0, 16), (20, 20), (26, 17), (37, 22), (47, 19), (54, 13), (64, 18),
        (82, 16), (132, 20), (145, 15), (154, 19), (165, 13), (180, 17), (190, 11),
    ]);
    c.ridge(0x567d92, &[
        (0, 15), (12, 18), (18, 17), (31, 24), (43, 24), (53, 20), (62, 20),
        (74, 16), (135, 23), (157, 21), (166, 17), (177, 19), (190, 12),
    ]);
    for (x, y, w) in [(13, 23, 16), (22, 24, 21), (38, 22, 14), (152, 20, 14), (142, 23, 22)] {
        c.bar(x, y, w, 0xffdbaf);
    }
    c.ridge(0x275873, &[
        (0, 18), (13, 22), (21, 25), (39, 27), (48, 23), (80, 26),
        (141, 22), (159, 26), (171, 23), (178, 19), (190, 18),
    ]);
    for (x, y, h) in [(11, 24, 8), (15, 26, 7), (20, 27, 8), (23, 27, 5),
        (45, 27, 6), (158, 28, 8), (163, 26, 6), (167, 25, 8), (176, 21, 6)] {
        c.fir(x, y, h, 0x275873);
    }
    c.bands(&[(27, 0xffdeb0), (28, 0x76cecb), (30, 0x44a9bd), (34, 0x297995), (39, 0x225472)]);
    for (x, y, w) in [(11, 30, 14), (18, 33, 7), (27, 31, 6), (18, 36, 16),
        (30, 39, 11), (152, 30, 6), (148, 32, 17), (155, 35, 7), (163, 37, 9), (159, 28, 14)] {
        c.bar(x, y, w, 0x96eddf);
    }
    for (i, w) in [15, 8, 10, 6, 5, 8, 3, 5, 2, 4].into_iter().enumerate() {
        c.bar(37 - w / 2 + i as i32 % 2, 27 + i as i32, w, if i % 2 == 0 { IVORY } else { 0xffab77 });
    }
    for (x, y) in [(49, 8), (55, 10), (139, 6), (146, 4)] {
        c.sprite(x, y, &[0x385278], &["0...0", ".000."]);
    }
}

fn organ(c: &mut Canvas) {
    // Three echo chambers under the soundboard.
    c.rect(70, 23, 57, 11, SHADOW);
    for x in [81, 98, 115] {
        c.rect(x - 5, 27, 11, 6, BRICK);
        c.rect(x - 4, 28, 9, 5, SHADOW);
        c.bar(x - 3, 27, 7, SHADOW);
        c.bar(x - 2, 26, 5, SHADOW);
        c.bar(x - 1, 26, 3, GOLD);
        c.rect(x - 2, 29, 5, 4, 0xd46451);
        c.rect(x - 1, 28, 3, 5, GOLD);
        c.rect(x, 29, 1, 3, IVORY);
        for s in [-1, 1] {
            c.rect(x + s * 6, 26, 2, 7, 0x76637c);
            c.bar(x + s * 6, 26, 2, GOLD);
        }
    }

    // Eleven rolled mouths. Copper catches the sun on the left, while
    // the alternating marble and iron pipes fall into violet shadow.
    let tops = [3, 6, 10, 14, 11, 8];
    for i in -5i32..=5 {
        let x = 98 + 5 * i;
        let y = tops[i.unsigned_abs() as usize];
        if i < 5 {
            let y = y.max(tops[(i + 1).unsigned_abs() as usize]) + 1;
            c.rect(x + 2, y, 2, 24 - y, 0x9b344b);
            c.rect(x + 2, y, 1, 23 - y, 0xe75d4e);
            c.bar(x + 2, y, 2, GOLD);
            c.dot(x + 2, y + 1, IVORY);
            c.dot(x + 2, 21, GOLD);
        }
        let marble = i % 2 == 0;
        c.rect(x - 2, y, 4, 24 - y, SHADOW);
        c.rect(x - 2, y + 3, 1, 17 - y, if marble { 0xe99d71 } else { 0x8d7180 });
        c.rect(x - 1, y + 3, 1, 17 - y, if marble { 0xfff8cf } else { 0xdbe5e1 });
        c.rect(x, y + 3, 1, 17 - y, if marble { 0xffce88 } else { 0x889eb3 });
        c.bar(x - 2, y - 1, 4, BRICK);
        c.bar(x - 2, y, 4, GOLD);
        c.bar(x - 1, y, 2, IVORY);
        c.bar(x - 2, y + 2, 4, 0xdf8050);
        c.bar(x - 2, 20, 4, PEACH);
        c.bar(x - 1, 20, 2, IVORY);
        c.bar(x - 2, 22, 4, 0xcd6645);
        c.dot(x - 1, 22, GOLD);
    }
    c.bar(69, 23, 59, GOLD);
    c.bar(69, 24, 59, BRICK);
    c.bar(70, 25, 57, 0x60405c);
    for x in [74, 89, 106, 121] {
        c.bar(x, 24, 2, IVORY);
    }
    c.glint(97, 3, 0xffe883, 0xffffe8);
}

fn arcade(c: &mut Canvas, s: i32) {
    let cx = 98 + s * 39;
    c.rect(cx - 13, 20, 27, 14, BRICK);
    for i in [-9, -3, 3, 9] {
        let x = cx + i;
        c.rect(x - 2, 21, 5, 12, SHADOW);
        c.rect(x - 1, 20, 3, 4, SHADOW);
        c.rect(x - 1, 23, 3, 3, ROSE);
        c.rect(x, 23, 1, 3, GOLD);
        c.bar(x - 2, 27, 5, PEACH);
        c.dot(x, 31, GOLD);
    }
    for i in [-12, -6, 0, 6, 12] {
        let x = cx + i;
        c.rect(x - 1, 20, 2, 14, 0xd4806b);
        c.rect(x - 1, 21, 1, 12, IVORY);
        for y in [20, 26, 28, 33] {
            c.bar(x - 1, y, 3, if y == 28 { BRICK } else { PEACH });
        }
    }
    for i in 0..5 {
        c.bar(cx - 6 - 2 * i, 14 + i, 13 + 4 * i, if i % 2 == 0 { 0xe57350 } else { ROSE });
        c.dot(cx - 6 - 2 * i, 14 + i, GOLD);
    }
    c.bar(cx - 15, 19, 31, SHADOW);
    c.bar(cx - 13, 18, 27, PEACH);
    c.bar(cx - 6, 13, 13, BRICK);
    for x in [cx - 6, cx + 6] {
        c.rect(x, 11, 1, 3, BRICK);
        c.dot(x, 11, GOLD);
    }
    // Red box seats and a pale gallery stair in foreshortening.
    for i in 0..4 {
        let x = 98 + s * (45 + i);
        c.bar(x - 4, 34 + i, 9, IVORY);
        let x = 98 + s * (24 - 2 * i);
        c.rect(x - 6, 32 + 2 * i, 13, 2, BRICK);
        c.bar(x - 5, 32 + 2 * i, 11, 0xf26253);
    }
}

fn harp(c: &mut Canvas, s: i32) {
    for i in 0..=10 {
        let x = 98 + s * (25 + i);
        let y = 33 - i;
        c.rect(x, y, 1, 38 - y, if i % 2 == 0 { GOLD } else { SHADOW });
        c.rect(x, y - 1, 1, 2, 0xbd5c37);
        c.dot(x, y - 1, IVORY);
    }
    let post = 98 + s * 36;
    c.rect(post - 1, 22, 3, 17, SHADOW);
    c.rect(post, 23, 1, 15, PEACH);
    c.glint(post, 22, GOLD, 0xffffed);
    c.bar(98 + s * 31 - 7, 38, 15, GOLD);
}

fn spring(c: &mut Canvas) {
    c.rect(81, 33, 35, 7, 0x775069);
    c.bar(84, 32, 29, 0xffc991);
    c.rect(85, 33, 27, 3, IVORY);
    c.bar(88, 33, 21, 0x2989b5);
    c.bar(86, 34, 25, 0x50e4df);
    c.bar(90, 35, 17, 0x277cb1);
    c.bar(96, 34, 5, 0xd6fff6);
    c.glint(101, 33, 0x84f9e3, 0xffffff);
    c.bar(78, 36, 41, IVORY);
    c.rect(70, 39, 57, 8, SHADOW);
    for i in 0..4 {
        c.bar(70 - i * 4, 41 + i * 2, 57 + 8 * i, 0xbf7064);
    }
    // Four resonators separated by a black rest, in the order played.
    let notes = [
        (83, 0xf48529, 0xffda45), (89, 0x0085b5, 0x3ceffa),
        (103, 0xeb316c, 0xff79ad), (109, 0x258762, 0x88fa72),
    ];
    c.rect(80, 36, 37, 6, SHADOW);
    for (x, edge, light) in notes {
        c.rect(x, 37, 5, 4, edge);
        c.rect(x + 1, 37, 3, 3, light);
        c.bar(x + 1, 37, 2, 0xfffee1);
        c.bar(x, 41, 5, PEACH);
        c.dot(x + 2, 39, 0xfffee1);
    }
    c.bar(97, 40, 3, 0x89536c);
    c.glint(91, 36, 0x89ffff, 0xffffff);
    for i in -5i32..=5 {
        let x = 97 + i * 3;
        c.rect(x, 43, 3, 4, IVORY);
        c.rect(x + 2, 43, 1, 4, 0xd39272);
        if matches!(i, -4 | -3 | -1 | 1 | 2 | 4) {
            c.rect(x + 1, 43, 2, 2, SHADOW);
        }
    }
}

fn blossoms(c: &mut Canvas) {
    let wood = 0x272540;
    for (x, y, w, h) in [
        (0, 0, 6, 41), (4, 6, 5, 13), (8, 8, 5, 6), (12, 7, 8, 3),
        (18, 5, 12, 3), (0, 21, 9, 17), (6, 26, 5, 13), (9, 30, 6, 12),
        (183, 15, 8, 27), (178, 22, 6, 12), (173, 20, 7, 4), (168, 18, 6, 3),
        (183, 6, 3, 13), (177, 10, 7, 3),
    ] {
        c.rect(x, y, w, h, wood);
    }
    for (x, y, w) in [(6, 8, 6), (5, 9, 2), (5, 10, 1), (10, 12, 3),
        (5, 19, 1), (7, 23, 2), (179, 24, 4), (180, 25, 3), (186, 22, 2)] {
        c.bar(x, y, w, 0x69364c);
    }
    c.ridge(wood, &[(0, 30), (13, 34), (20, 39), (46, 41), (61, 43), (81, 46),
        (98, 51), (117, 46), (135, 41), (166, 38), (180, 32), (190, 28)]);
    let leaves = [0x582e59, 0xa53f64, 0xea6175, 0xffa38e, 0xffdca6];
    for (x, y) in [(-6, -2), (6, 1), (12, -3), (21, 0), (28, -3), (-5, 14),
        (165, 14), (174, 7), (181, 2), (181, 13), (169, 30), (178, 27), (-1, 28)] {
        c.sprite(x, y, &leaves, &[
            "....43.333....",
            "...32233223.3.",
            ".3322222122332",
            "3212122131211.",
            ".2111101121100",
            "11.0001100.10.",
            ".0..00..0.....",
        ]);
    }
    for (x, y) in [(9, 42), (23, 39), (39, 42), (57, 43), (66, 45),
        (127, 44), (139, 41), (158, 39), (171, 40), (182, 36)] {
        c.sprite(x, y, &[0x2a5160, 0x3c8475, 0x8fbc73, GOLD, 0xff6849], &[
            "....3....42..", ".2.44..21.1.3", "..110.210..14", "11100011000..",
        ]);
    }
    for (x, y) in [(12, 18), (23, 10), (31, 7), (36, 3), (17, 28), (24, 34),
        (41, 37), (173, 25), (164, 23), (170, 12), (155, 11), (152, 37), (186, 23)] {
        c.bar(x, y, 2, leaves[3]);
        c.dot(x, y + 1, leaves[2]);
    }
}
