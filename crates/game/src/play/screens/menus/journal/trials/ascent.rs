//! A festival in the high passes. The spiral doubles back behind the
//! lantern, carrying six gold lamps up to the open viewing platform.

use super::Canvas;

const INK: u32 = 0x251a37;
const DARK: u32 = 0x45223e;
const TUSSOCK: u32 = 0x80405a;
const RED: u32 = 0xbc3640;
const FIRE: u32 = 0xfa6533;
const GOLD: u32 = 0xffb52f;
const LIGHT: u32 = 0xfff2ac;
const PEACH: u32 = 0xffbd76;
const VERDIGRIS: u32 = 0x287074;
const JADE: u32 = 0x57b19a;
const MID: i32 = 107;

pub(super) fn landscape(c: &mut Canvas) {
    sunset(c);
    // The surveyor's court, perched on a spur above the sea of clouds.
    c.ridge(INK, &[
        (45, 47), (55, 42), (73, 40), (75, 38), (138, 38),
        (145, 41), (157, 41), (167, 47),
    ]);
    for (x, y, w) in [(71, 39, 72), (77, 41, 58), (87, 43, 42), (98, 45, 21)] {
        c.bar(x, y, w, TUSSOCK);
    }
    for s in [-1, 1] {
        beacon(c, MID + 32 * s, 18, 40);
    }
    lightwell(c);
    flights(c);
    for s in [-1, 1] {
        beacon(c, MID + 26 * s, 33, 43);
    }
    foreground(c);
}

fn sunset(c: &mut Canvas) {
    c.bands(&[
        (0, 0x664489), (3, 0x955187), (6, 0xc66080), (9, 0xe87673),
        (13, 0xff9868), (17, 0xffba70), (20, 0xffd681), (24, 0xffedb5),
    ]);
    c.disc(48, 17, 12, 0xffab5d);
    c.disc(48, 17, 10, 0xffd677);
    c.disc(48, 17, 9, 0xfff4bd);
    for (x, y, w) in [(11, 6, 26), (22, 5, 10), (28, 8, 18),
        (49, 4, 24), (54, 3, 14), (67, 7, 12), (121, 3, 17),
        (133, 6, 39), (145, 5, 21), (158, 4, 10), (170, 9, 15)] {
        c.bar(x, y, w, 0xf78671);
    }
    for (x, y, w) in [(20, 15, 17), (31, 16, 14), (51, 19, 24), (59, 18, 12),
        (52, 21, 33), (123, 16, 18), (135, 14, 23), (156, 13, 12)] {
        c.bar(x, y, w, 0xffcf80);
    }
    // Successive mountain faces vanish in layers of illuminated mist.
    c.ridge(0xec866b, &[
        (0, 15), (16, 20), (22, 16), (39, 25), (45, 23), (51, 26), (63, 22),
        (69, 16), (74, 19), (83, 13), (101, 22), (134, 20), (142, 17),
        (150, 21), (159, 16), (171, 19), (190, 12),
    ]);
    c.ridge(0xbb5970, &[
        (0, 18), (20, 24), (27, 21), (34, 24), (37, 23), (48, 29),
        (65, 24), (70, 21), (77, 24), (86, 20), (122, 18), (135, 25),
        (153, 27), (165, 21), (175, 15), (190, 15),
    ]);
    for (x, y, w) in [(12, 25, 16), (24, 26, 18), (31, 28, 34), (55, 27, 29),
        (123, 27, 31), (137, 26, 23), (146, 25, 22)] {
        c.bar(x, y, w, 0xffbb79);
    }
    c.ridge(0x75406a, &[
        (0, 12), (10, 17), (18, 25), (24, 26), (37, 32), (58, 31), (67, 26),
        (82, 25), (115, 19), (132, 28), (143, 30), (163, 26), (169, 21),
        (178, 23), (190, 14),
    ]);
    c.bands(&[(30, 0xf5987e), (32, 0xce6b80), (36, 0x94517d), (40, 0x653d6d)]);
    for (x, y, w) in [(10, 35, 38), (27, 34, 16), (33, 37, 31), (51, 36, 22),
        (42, 41, 13), (147, 34, 28), (151, 33, 9), (133, 37, 26)] {
        c.bar(x, y, w, 0xffaf88);
    }
    // The airborne paper lights are tiny and capless. The posted ones
    // flanking the stair have patinated caps and long red silk skirts.
    for (x, y) in [(28, 8), (34, 12), (25, 18), (60, 7), (69, 3),
        (79, 10), (130, 9), (149, 3), (153, 12), (164, 8), (160, 18)] {
        c.sprite(x, y, &[RED, GOLD, LIGHT], &[".1.", "121", ".0."]);
    }
    for (x, y) in [(19, 10), (29, 15), (43, 4), (63, 13), (74, 8),
        (133, 4), (143, 11), (152, 19), (159, 7), (169, 12)] {
        c.dot(x, y, LIGHT);
    }
    for (x, y) in [(35, 18), (40, 20), (55, 12)] {
        c.sprite(x, y, &[TUSSOCK], &["0..0", ".00."]);
    }
}

fn lightwell(c: &mut Canvas) {
    // Warm stained paper panels, each with a little amber sun.
    c.rect(MID - 11, 8, 23, 32, INK);
    for y in [13, 24, 35] {
        c.rect(MID - 8, y - 4, 17, 10, 0xdd5736);
        c.rect(MID - 6, y - 4, 13, 9, 0xff9f40);
        for i in -4i32..=4 {
            let w = 5 - i.abs();
            c.bar(MID - w, y + i, 2 * w + 1, if i.abs() == 4 { FIRE } else { 0xffcf52 });
            for s in [-1, 1] {
                c.dot(MID + (w + 1) * s, y + i, 0xb5382d);
            }
        }
        c.rect(MID, y - 4, 1, 9, GOLD);
        c.bar(MID - 5, y, 11, GOLD);
        c.glint(MID, y, 0xffeb89, 0xffffe2);
        for s in [-1, 1] {
            c.rect(MID + s * 7, y - 4, 1, 10, DARK);
            c.rect(MID + s * 9, y - 4, 1, 9, 0x85353c);
            c.glint(MID + s * 9, y, GOLD, LIGHT);
        }
        c.bar(MID - 10, y + 5, 21, DARK);
        c.bar(MID - 6, y + 5, 13, 0xaf4b2d);
    }
    // The open summit and octagonal green bell cap.
    c.rect(MID - 14, 9, 29, 2, INK);
    c.bar(MID - 14, 9, 29, 0xd2753c);
    for x in [-10, -5, 5, 10] {
        c.rect(MID + x, 5, 1, 4, INK);
    }
    c.rect(MID - 3, 5, 7, 4, RED);
    c.rect(MID - 2, 5, 5, 3, GOLD);
    c.rect(MID - 1, 6, 3, 2, LIGHT);
    for i in 0..4 {
        let w = 6 + 3 * i;
        c.bar(MID - w, 1 + i, 2 * w + 1, [JADE, VERDIGRIS, 0x225063, INK][i as usize]);
        for s in [-1, 1] {
            c.bar(MID - 1 + 3 * i * s, 1 + i, 3, if i == 0 { LIGHT } else { 0xbb6740 });
        }
    }
    c.bar(MID - 15, 5, 31, INK);
    for s in [-1, 1] {
        c.dot(MID + s * 7, 8, 0x77f9ed);
        c.bar(MID + 14 * s - 1, 3, 3, VERDIGRIS);
        c.dot(MID + 15 * s, 2, GOLD);
        c.rect(MID + 12 * s - 1, 6, 3, 2, RED);
        c.dot(MID + 12 * s, 6, GOLD);
    }
}

fn flights(c: &mut Canvas) {
    // Project the turns as a series of stepped, cantilevered galleries.
    // The back two flights show at the sides of the lightwell.
    for (left, y, w, slope) in [
        (86, 34, 23, 1), (86, 32, 12, -1), (117, 29, 11, -1),
        (116, 22, 12, 1), (86, 14, 41, 1), (86, 13, 11, -1),
    ] {
        for i in 0..w {
            let d = if slope > 0 { i } else { w - 1 - i };
            let h = y + d / 6;
            let x = left + i;
            // A short plank break, pale safety net and glazed inner edge.
            if w > 30 && (18..=22).contains(&i) {
                c.bar(x, h + 2, 1, 0xffbb52);
                continue;
            }
            c.rect(x, h, 1, 3, INK);
            c.dot(x, h, JADE);
            c.dot(x, h + 1, VERDIGRIS);
            c.dot(x, h - 1, DARK);
            if i % 4 == 0 {
                c.rect(x, h - 2, 1, 2, INK);
            }
            if i % 3 == 0 { c.dot(x, h + 2, 0xd96635); }
        }
    }
    // Brackets descend towards the wall. A swallow-tailed page of silk
    // hangs under each of the outer landings.
    for (x, y, s) in [(87, 16, 1), (121, 22, -1), (120, 31, -1), (89, 36, 1)] {
        for i in 0..5 {
            c.rect(x + s * i + 2, y + 1, 1, 1 + i, DARK);
        }
        c.sprite(x, y + 1, &[RED, FIRE, LIGHT], &["11111", "00100", "01210", "00100", ".000.", "..0.."]);
    }
    // Let the sky through the top pane silhouette the jumper and scarf.
    c.rect(MID - 4, 10, 9, 6, 0xffe682);
    c.sprite(100, 10, &[0x11112a, 0xce2444, 0xfd8233], &[
        "......000..", ".....0002..", "11....002.0", "..11111100.",
        "....0000...", ".....00000.", "....00...0.", "...00......",
    ]);
    // Keep the six lamps on their own dark, brass-footed sockets.
    for (x, y) in [(105, 36), (88, 30), (125, 27), (124, 19), (89, 12), (94, 7)] {
        c.rect(x - 2, y - 2, 5, 5, DARK);
        c.bar(x - 1, y + 2, 3, FIRE);
        c.rect(x - 1, y - 1, 3, 3, GOLD);
        c.glint(x, y, 0xffdc54, 0xfffee4);
    }
}

fn beacon(c: &mut Canvas, x: i32, y: i32, base: i32) {
    let tall = base - y > 12;
    c.rect(x - 1, y + 4, 3, base - y - 3, INK);
    c.rect(x, y + 4, 1, base - y - 4, 0xa75248);
    c.bar(x - 3, base, 7, DARK);
    let r = if tall { 4 } else { 3 };
    let h = if tall { 8 } else { 5 };
    c.rect(x - r, y + 2, r * 2 + 1, h, INK);
    c.rect(x - r + 1, y + 3, r * 2 - 1, h - 2, RED);
    c.rect(x - r + 2, y + 4, r * 2 - 3, h - 3, FIRE);
    c.rect(x - 1, y + 4, 3, h - 3, GOLD);
    c.rect(x, y + 4, 1, h - 3, LIGHT);
    c.bar(x - r - 1, y + 2, r * 2 + 3, VERDIGRIS);
    c.bar(x - 2, y + 1, 5, INK);
    c.dot(x, y, GOLD);
    if tall {
        c.bar(x - 4, y + 6, 9, 0xb74838);
        c.bar(x - 2, y + 6, 5, PEACH);
        c.bar(x - 4, y + h + 1, 9, DARK);
        for s in [-1, 1] {
            c.rect(x + s * 3, y + h + 2, 1, 5, RED);
            c.dot(x + s * 3, y + h + 6, GOLD);
        }
    }
}

fn foreground(c: &mut Canvas) {
    c.rect(MID - 7, 40, 15, 7, DARK);
    c.rect(MID - 1, 40, 3, 7, VERDIGRIS);
    c.glint(MID, 43, GOLD, LIGHT);
    for s in [-1, 1] {
        for i in 0..=6 {
            let x = MID + s * (6 + i * 2);
            c.bar(x - 2, 40 + i, 5, if i % 2 == 0 { 0x59baca } else { VERDIGRIS });
            c.dot(x - s * 3, 40 + i, GOLD);
        }
    }
    c.ridge(INK, &[
        (0, 23), (21, 33), (25, 32), (33, 38), (49, 43), (59, 47),
        (151, 47), (166, 40), (174, 30), (190, 23),
    ]);
    for (x, y, h) in [(0, 31, 32), (8, 33, 26), (16, 35, 13), (24, 38, 12),
        (30, 41, 9), (42, 44, 8), (155, 44, 10), (166, 40, 16),
        (175, 37, 26), (181, 35, 15), (188, 31, 34)] {
        c.fir(x, y, h, INK);
    }
    for (x, y) in [(3, 27), (11, 32), (25, 36), (34, 41), (49, 43), (58, 40),
        (65, 42), (139, 43), (155, 41), (166, 37), (179, 30), (186, 27)] {
        c.sprite(x, y, &[0x542744, 0x9f414d, 0xdf6037, GOLD], &[
            "...2...3...", "12..1.21..2", ".010010.11.", "...000000..",
        ]);
    }
    // Last light breaking through the dark pine boughs.
    for (x, y) in [(5, 6), (9, 12), (13, 19), (14, 23), (25, 30), (163, 30),
        (173, 21), (179, 24), (183, 15), (185, 7)] {
        c.sprite(x, y, &[TUSSOCK, DARK, FIRE], &["..0..", ".101.", "11.12"]);
    }
}
