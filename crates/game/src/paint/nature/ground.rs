//! Cut banks, turf and loose ground. Every bank starts with the same loam
//! that will be exposed by digging away its neighbours.

use super::*;

pub(super) fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        Loam => loam(),
        SunSward | SunSwardSide => meadow(t, [0x1C4E36, 0x2D7337, 0x478F3A, 0x60A738, 0x78BA3B, 0x9BD14D, 0xC6E977]),
        DuskSward | DuskSwardSide => meadow(t, [0x262646, 0x393D6A, 0x47508A, 0x6066A8, 0x797DC4, 0x9A9DDB, 0xC9BEEE]),
        EmberSward | EmberSwardSide => meadow(t, [0x5D2635, 0x883530, 0xAC4A2D, 0xC76632, 0xDF833B, 0xF2AA55, 0xFFDC76]),
        MireSward | MireSwardSide => meadow(t, [0x254437, 0x3E603B, 0x53743A, 0x668639, 0x809B42, 0xA1B457, 0xC5D264]),
        TealSward | TealSwardSide => meadow(t, [0x19434C, 0x1A5F5E, 0x237B6A, 0x36967B, 0x53AD85, 0x79C897, 0xA9E9B3]),
        HeatherSward | HeatherSwardSide => turf(HeatherSward, t != HeatherSward, [0x3B2955, 0x563476, 0x784D9C, 0x9861BA, 0xB87ED1, 0xDA9CF0, 0xFBD3FF]),
        SageSward | SageSwardSide => turf(SageSward, t != SageSward, [0x304735, 0x4A6243, 0x68805A, 0x8B9F6A, 0xA5B87D, 0xC6D28E, 0xEEECB0]),
        RoseSward | RoseSwardSide => turf(RoseSward, t != RoseSward, [0x17513A, 0x22713F, 0x349549, 0x58B853, 0x7ACE5B, 0xA7E778, 0xD5F79A]),
        MossSward | MossSwardSide => turf(MossSward, t != MossSward, [0x32451A, 0x4E691C, 0x739421, 0x98B92A, 0xB3D534, 0xD6EE54, 0xF6FC8A]),
        AmberSward | AmberSwardSide => turf(AmberSward, t != AmberSward, [0x693828, 0x94551F, 0xB97B21, 0xDFA32B, 0xF0BE38, 0xFFDB62, 0xFFF39A]),
        AshSward | AshSwardSide => turf(AshSward, t != AshSward, [0x39413F, 0x555D51, 0x6E7865, 0x90967C, 0xABB093, 0xCED0AD, 0xF2EECF]),
        TilledTop | TilledWet => field(t == TilledWet),
        Sand | OchreSand => drifts(t == OchreSand),
        Snow | SnowSide => snow(t == SnowSide),
        Ice | DeepIce => ice(t == Ice),
        Salt => salt(),
        Mud => mud(),
        Clay => clay(),
        Scree => scree(),
        _ => return None,
    })
}

fn loam() -> Art {
    // The broken faces of the larger clods catch the light. Leave room
    // between them for the much smaller crumbs and embedded flints.
    let p = palette([0x532D2C, 0x663B36, 0x7B4837, 0x92583C, 0xA96D46, 0xC08353, 0xDFA468]);
    let mut a = tile(&p, [
        "2333223343223332",
        "3344322233213443",
        "3444321133323443",
        "2233323344323332",
        "2332233444321123",
        "3432133432223333",
        "3332212322134433",
        "2323332322134322",
        "2223444333233312",
        "3344333223332233",
        "3332212323442333",
        "3222333223432223",
        "2344333113332343",
        "2343323444321333",
        "2233223443223223",
        "3332233322333433",
    ]);
    a.relief = 0.32;
    // Cool flint against ochre clay. Keep bright chips clear of the
    // borders so mirrored banks never join them into larger stones.
    let flint = palette([0x543039, 0x6C433E, 0x725046, 0x886454, 0x98725B, 0xAF8A66, 0xD6B892]);
    fine(&mut a, &flint, 14, 4, &[".44", "5443", "33322", ".221"]);
    fine(&mut a, &flint, 7, 12, &["44", "433", "321", ".1"]);
    fine(&mut a, &flint, 20, 23, &[".44", "44333", "33221", "..1"]);
    fine(&mut a, &flint, 8, 21, &["44", "433", "32", ".2"]);
    fine(&mut a, &flint, 24, 9, &["44", ".32", ".2"]);
    fine(&mut a, &flint, 13, 17, &[".54", "433", ".21"]);
    fine(&mut a, &p, 5, 3, &["445", "4332", ".321", "..2"]);
    fine(&mut a, &p, 21, 17, &["54", "4432", "332", ".21"]);
    fine(&mut a, &p, 30, 8, &[".3", "24", "2..2", "3"]);
    fine(&mut a, &p, 1, 21, &["43", "322", ".1"]);
    fine(&mut a, &p, 17, 10, &["21", ".112", "..54", "...3"]);
    fine(&mut a, &p, 10, 25, &["..21", "211", ".454", "..3"]);
    fine(&mut a, &p, 18, 28, &[".321", "344", ".332"]);
    fine(&mut a, &p, 27, 12, &[".12", "212", ".44"]);
    for (x, y) in [(11, 2), (25, 4), (3, 10), (12, 15), (6, 18), (3, 24), (7, 27), (18, 28), (28, 24)] {
        fine(&mut a, &p, x, y, &["54", "3"]);
    }
    dots(&mut a, p[1], &[(2, 2), (9, 4), (20, 7), (30, 10), (27, 16), (5, 21), (15, 24), (20, 29)]);
    dots(&mut a, p[5], &[(15, 2), (25, 7), (3, 10), (16, 20), (3, 21), (10, 23), (27, 28)]);
    a
}

fn meadow(t: Tex, colors: [u32; 7]) -> Art {
    use Tex::*;
    let p = palette(colors).map(|px| px.gloss(0.055));
    if matches!(t, SunSwardSide | DuskSwardSide | EmberSwardSide | MireSwardSide | TealSwardSide) {
        return bank(&p);
    }

    // Large, overlapping tufts. The same carpet bends over one-block
    // steps, so the patches need to work as both a floor and a bank.
    let mut a = tile(&p, [
        "3233443223443323",
        "2234433233443232",
        "3323332223332234",
        "4432223433223344",
        "4323344443234333",
        "3233443333334223",
        "2233322234322322",
        "3432322334432243",
        "4433344323332344",
        "3323444322223334",
        "2223333223443323",
        "3432323344432233",
        "3443322343322232",
        "2334432333223343",
        "3323334432234443",
        "4322234332333323",
    ]);
    a.relief = 0.28;
    // Below each turned tip is its short, cool cast shadow. The light
    // colours are kept in pairs so the folds also read at half scale.
    for (x, y) in [(5, 2), (27, 6), (11, 8), (31, 13), (15, 15), (23, 19), (7, 23), (19, 27), (1, 30)] {
        fine(&mut a, &p, x, y, &["...4", "5.54", "4443", ".321", "..2"]);
    }
    for (x, y) in [(21, 1), (2, 7), (19, 11), (6, 15), (29, 18), (14, 23), (25, 26), (10, 29)] {
        fine(&mut a, &p, x, y, &[".54", "43", "32", "1"]);
    }
    let blades: &[&str] = match t {
        DuskSward => &["....55", "..454", ".543", "4332", ".21"],
        EmberSward => &[".5", ".44..5", "..4354", "4.443", ".332", "..21"],
        MireSward => &["...54", "44.43", "34432", ".221"],
        TealSward => &["54..5", ".4344", ".3432", "..22", "..1"],
        _ => &[".5..54", ".4553", "4.43", ".332", "..21"],
    };
    for (x, y) in [(14, 3), (25, 11), (9, 17), (31, 24)] {
        fine(&mut a, &p, x, y, blades);
    }
    dots(&mut a, p[5], &[(8, 0), (12, 6), (30, 8), (17, 10), (4, 12), (2, 17), (22, 21), (17, 24), (6, 28), (27, 30)]);
    a
}

fn bank(p: &Palette) -> Art {
    let mut a = loam();
    // A recessed, ragged lip under the sod. The roots split only once
    // they emerge from that shadow and merge back into undisturbed loam.
    let roots = palette([0x432831, 0x553030, 0x703E2D, 0x975C39, 0xB77B45, 0xD39551, 0xE7AA60]);
    stamp(&mut a, &roots, 0, 3, &[
        "0000000000000000",
        "1100001010000110",
        "..110011.1001..1",
        "....11....11....",
    ]);
    fine(&mut a, &roots, 7, 10, &["..2", "..3", "..4", ".44", ".3.4", "3..4", "3...3", "....3", ".....2"]);
    fine(&mut a, &roots, 20, 11, &[".3", ".4", ".4", "..3", ".43", "3..3", "....2"]);
    fine(&mut a, &roots, 28, 7, &[".4", "3", "33", "..4", "...3"]);
    stamp(&mut a, p, 0, 0, &[
        "3434554334453434",
        "4334432323442454",
        "3234322134333433",
        "2123421.232321.2",
        "..1132..12121..1",
        "....1.....1.....",
    ]);
    fine(&mut a, p, 2, 1, &["..55", "..43", ".43", "42", "3", "2"]);
    fine(&mut a, p, 7, 3, &[".54", "44", "43", ".3", ".3", "..2", "..1", "..1"]);
    fine(&mut a, p, 16, 1, &["..4", "354", "43", "3", ".2"]);
    fine(&mut a, p, 22, 4, &["...4", "..54", ".43", "33", "2", "2", "1"]);
    fine(&mut a, p, 29, 1, &[".54", "44", "32", ".2"]);
    dots(&mut a, p[5], &[(4, 0), (13, 1), (20, 2), (28, 1)]);
    a
}

/// Carry the characteristic tufts of each carpet over the lip of the
/// exposed bank. On top, scatter them across larger patches of shade.
fn turf(kind: Tex, side: bool, colors: [u32; 7]) -> Art {
    use Tex::*;
    let p = palette(colors).map(|px| px.gloss(0.06));
    let mut a = if side {
        bank(&p)
    } else {
        tile(&p, [
            "3322334443233343",
            "4332234343233444",
            "4433222333334433",
            "3323443223443322",
            "2233443234443232",
            "2333332323322333",
            "3443223443233344",
            "4433223443322344",
            "4323443334333332",
            "2334432233234422",
            "2233322332344432",
            "3343323443323323",
            "3444233443222333",
            "2333223332334432",
            "2323343223444322",
            "3333443233322333",
        ])
    };
    a.relief = 0.30;
    let tuft: &[&str] = match kind {
        HeatherSward => &["..5", ".643.5", "..4354", ".5443", "..32", "..1"],
        SageSward => &["....55", "5..543", "45432", ".432", "..21"],
        RoseSward => &["...54", "4..43", "4543.5", ".3434", "..221"],
        MossSward => &["..554", ".54443", "443432", "33222", ".211"],
        AmberSward => &["....6", "..554", "5.43.5", ".5434", ".432", ".21"],
        AshSward => &["54.4", ".4354", "5.343", ".43322", "..21"],
        _ => unreachable!(),
    };
    let fringe: &[&str] = match kind {
        HeatherSward => &["544.4", "43443", "323.2", ".23", "..2", "..1"],
        SageSward => &[".54", "543.4", "43.32", "3..2", "2"],
        RoseSward => &["..5", "4544", ".343", "..22", "...2"],
        MossSward => &["45444", "344433", ".32332", ".3221", "..21", "..2", "..1"],
        AmberSward => &[".54.5", "43343", ".232.3", ".2..2", "1...2", "....1"],
        AshSward => &[".54", "44334", ".3323", "2.21", "1..2"],
        _ => unreachable!(),
    };
    if side {
        for (x, y) in [(1, 2), (7, 5), (15, 3), (21, 5), (29, 2)] {
            fine(&mut a, &p, x, y, fringe);
        }
    } else {
        for (x, y) in [(31, 1), (12, 2), (23, 5), (5, 7), (15, 11), (27, 14), (3, 17), (11, 20), (22, 23), (6, 27), (18, 30)] {
            fine(&mut a, &p, x, y, tuft);
        }
        let tips: &[&str] = match kind {
            MossSward => &[".54", "443", "32"],
            SageSward | AmberSward => &["...5", "..4", ".43", "32"],
            AshSward => &["65", ".44", "..2"],
            _ => &[".54", "43", "2"],
        };
        for (x, y) in [(8, 1), (19, 3), (1, 8), (12, 9), (30, 7), (23, 13), (9, 15), (16, 18), (30, 23), (1, 26), (14, 28), (25, 30)] {
            fine(&mut a, &p, x, y, tips);
        }
    }

    // Two-tone fallen petals, dry seed husks, or specks of pale lichen.
    let accent = match kind {
        RoseSward => palette([0x8F244A, 0xBA3764, 0xDC4D76, 0xF96B93, 0xFF9AAF, 0xFFC7CD, 0xFFF0E6]),
        SageSward => palette([0x674D32, 0x967446, 0xAF8F54, 0xCDA461, 0xDFBC73, 0xF4D691, 0xFFEDB6]),
        _ => p,
    };
    let fleck: &[&str] = match kind {
        RoseSward => &[".65", "543", "32"],
        HeatherSward => &[".6", "54", ".3"],
        SageSward | AmberSward => &["..5", "54", "3"],
        MossSward => &["55", "4.6"],
        AshSward => &[".65", "54.4", "..3"],
        _ => unreachable!(),
    };
    let points: &[(usize, usize)] = if side {
        &[(4, 1), (12, 3), (23, 1), (29, 4)]
    } else {
        &[(4, 4), (18, 7), (26, 3), (6, 13), (24, 17), (2, 22), (15, 24), (27, 28)]
    };
    for (i, &(x, y)) in points.iter().enumerate() {
        let detail = match (kind, i % 4) {
            (RoseSward, 1) => &["54", ".42"] as &[&str],
            (RoseSward, 2) => &["..6", ".54", "53", "3"],
            (RoseSward, 3) if !side => &["5..54", "43..2"],
            _ => fleck,
        };
        fine(&mut a, &accent, x, y, detail);
    }
    a
}

fn field(wet: bool) -> Art {
    let p = if wet {
        palette([0x34212A, 0x442A28, 0x59352D, 0x70402F, 0x854B34, 0x995A3E, 0xAF7850])
    } else {
        palette([0x523228, 0x683F2B, 0x804F30, 0x965B38, 0xAB7041, 0xBD824F, 0xD29762])
    };
    let mut a = tile(&p, [
        "5544455455554454",
        "3334434343344544",
        "2223322223233232",
        "1001110011001101",
        "2444555445444355",
        "4534433443444433",
        "3322322222332222",
        "1011000111111011",
        "4555444455544554",
        "3343444543434444",
        "2322223332223233",
        "1100111101100111",
        "5544545544455445",
        "3434433344433344",
        "2222322223232223",
        "0101100111000011",
    ]);
    if wet {
        let pool = palette([0x352A30, 0x544143, 0x715355, 0x907171, 0xAE9190, 0xCEABA0, 0xEBC6BE]).map(|px| px.gloss(0.7));
        for (x, y) in [(2, 6), (16, 6), (8, 14), (27, 14), (3, 22), (20, 22), (13, 30)] {
            fine(&mut a, &pool, x, y, &["23001", ".000"]);
        }
    }
    a
}

fn drifts(ochre: bool) -> Art {
    // Compressed sand is rose-brown in the lee of a ripple. A wider, pale
    // windward slope falls away from each narrow, interrupted crest.
    let p = if ochre {
        palette([0x864032, 0xA85832, 0xC77537, 0xDB8B44, 0xEDA352, 0xF9BC70, 0xFFDC97])
    } else {
        palette([0x855444, 0xA2704C, 0xBA8E5C, 0xD4AC72, 0xE2C286, 0xF2D79F, 0xFEEAC2])
    };
    let mut a = tile(&p, [
        "3334444333322233",
        "3344433322233443",
        "4433322233444544",
        "3332223334444333",
        "2233344443333322",
        "3444555433322233",
        "4433333332344444",
        "3322223333445433",
        "2233344433333322",
        "3444455443222333",
        "4443333333244444",
        "3332222333444443",
        "2233344433333222",
        "3344454443322333",
        "4444333333444444",
        "3333322233444333",
    ]);
    a.relief = 0.26;
    // Notches in the ridges and small streamers of blown sand.
    fine(&mut a, &p, 30, 2, &["..5443", "445432", "..3322", "...21"]);
    fine(&mut a, &p, 15, 5, &["....44", "..55433", "44332", "322"]);
    fine(&mut a, &p, 24, 11, &["54433", "..4432", "...322", "....2"]);
    fine(&mut a, &p, 1, 16, &["..444", "...55443", "....332", ".....22"]);
    fine(&mut a, &p, 18, 19, &[".....444", "...45533", "4554322", "3332"]);
    fine(&mut a, &p, 9, 24, &["..444", "....543", ".....32", "......2"]);
    fine(&mut a, &p, 24, 27, &["..55444", "443332", ".32"]);
    if ochre {
        // Heavy red grains, gathered on the uphill side of the pockets.
        for (x, y) in [(7, 4), (29, 8), (9, 13), (15, 20), (2, 27)] {
            fine(&mut a, &p, x, y, &[".54", "21.2", ".2"]);
        }
        fine(&mut a, &p, 20, 1, &["54.4", "321", ".12"]);
        fine(&mut a, &p, 29, 18, &[".5", "432", "212"]);
        fine(&mut a, &p, 15, 29, &[".54", "4322", ".21"]);
    } else {
        // A few very pale splinters of shell on the Strand.
        fine(&mut a, &p, 21, 1, &[".65", "543", ".21"]);
        fine(&mut a, &p, 9, 12, &["..5", "5643", "3321"]);
        fine(&mut a, &p, 27, 21, &[".65", "432", ".22"]);
        fine(&mut a, &p, 3, 26, &["55", "32", ".1"]);
        for (x, y) in [(4, 6), (27, 7), (15, 16), (8, 21), (19, 26)] {
            fine(&mut a, &p, x, y, &[".5", "22.2"]);
        }
    }
    dots(&mut a, p[5], &[(14, 1), (12, 4), (6, 9), (22, 12), (1, 13), (10, 18), (30, 23), (22, 25), (2, 30)]);
    a
}

fn snow(side: bool) -> Art {
    let p = palette([0x84A5C3, 0xA5C4DE, 0xC4DEF2, 0xD6EAF7, 0xE4F2FB, 0xF0F9FF, 0xFFFEF7]).map(|px| px.gloss(0.21));
    if side {
        let mut a = loam();
        stamp(&mut a, &palette([0x513638; 7]), 0, 4, &["0000.0000..00000", "..000......000.."]);
        stamp(&mut a, &p, 0, 0, &[
            "5566655555555665",
            "4455555444555554",
            "3444554433344454",
            "2233443212234443",
            "1.12221...122221",
            "...11......111..",
        ]);
        return a;
    }
    let mut a = tile(&p, [
        "4455554443344455",
        "5555543444444555",
        "5544444555566555",
        "4433345555555444",
        "4444555544444433",
        "5555554443344445",
        "6554444344445555",
        "5443344455555555",
        "4444444555544444",
        "5555545554443344",
        "5555444444444555",
        "5544433445555555",
        "4443344555565544",
        "4444555555554443",
        "5555554444444334",
        "5555444334444455",
    ]);
    dots(&mut a, p[6].gloss(0.65), &[(1, 4), (27, 6), (15, 10), (20, 16), (7, 18), (28, 23), (10, 28)]);
    a
}

fn ice(clear: bool) -> Art {
    let p = if clear {
        palette([0x5494C1, 0x6DADCF, 0x83C4E4, 0x99D4EC, 0xB4E2F3, 0xD3F2FC, 0xF2FDFF]).map(|px| px.alpha(0.62 + px.h * 0.6).gloss(0.84))
    } else {
        palette([0x27558C, 0x306FA6, 0x478BC2, 0x5EABD7, 0x76C8E4, 0x96E4F2, 0xC5FBFF]).map(|px| px.gloss(0.67))
    };
    let mut a = tile(&p, [
        "3334442322333343",
        "3344423223333423",
        "3445233233354223",
        "3452333444442223",
        "4523334444422333",
        "5233344433223334",
        "2333343322233345",
        "3333433223333452",
        "4334332233334533",
        "3343222334455333",
        "3432223344553334",
        "4322333445533344",
        "3223334445333444",
        "2233344433334443",
        "2333344333344432",
        "3334443233344322",
    ]);
    if clear {
        for (x, y) in [(8, 4), (17, 18), (25, 26)] {
            fine(&mut a, &p, x, y, &["...6", "..6", ".6.5", "6.5"]);
        }
    } else {
        stamp(&mut a, &p, 0, 0, &[
            "1...........1..2",
            ".1.........0..2.",
            "..1......11.....",
            "...122211.......",
            "......0.........",
            ".......1.......1",
            ".....2.1......1.",
            "...22...1....1..",
            "221.....1..11..2",
            "..1......11...2.",
            "...1.....0...2..",
            "...0......1.....",
            "..1........1....",
            "11........1.1111",
            "........11..1...",
            "..222211....1...",
        ]);
    }
    a
}

fn salt() -> Art {
    let p = palette([0xAF8A84, 0xC4A69E, 0xD5BEB4, 0xE8D5C9, 0xF2E5D8, 0xFAF3E9, 0xFFFDF6]).map(|px| px.gloss(0.31));
    tile(&p, [
        "3346255433445633",
        "4462333333456244",
        "6663333345563466",
        "2346234435626623",
        "3344666556234533",
        "3435623663334523",
        "3456233443345623",
        "4556333333456266",
        "6625633344562334",
        "3345665556623445",
        "3456236663563355",
        "3563336233465566",
        "6623346234456632",
        "4455566334556233",
        "3356624555623433",
        "3356233666233433",
    ])
}

fn clay() -> Art {
    let p = palette([0x655871, 0x7F7489, 0x938CA3, 0xABA4B7, 0xC0B9C9, 0xD1CCDA, 0xE3DEDE]).map(|px| px.gloss(0.32));
    tile(&p, [
        "3344444333222233",
        "2233333334433332",
        "3333222233444443",
        "4544332212233344",
        "3334443333222333",
        "3223334443333333",
        "4332223444554444",
        "4443332333444554",
        "3334433223333333",
        "2223444433222212",
        "4333445544333334",
        "4443333444444444",
        "3344433333344433",
        "2222333223333322",
        "3333233444432223",
        "4554333455444334",
    ])
}

fn mud() -> Art {
    let mut p = palette([0x33262A, 0x43332E, 0x523F34, 0x634B3A, 0x765840, 0x8F6B4E, 0xAF8B66]);
    p[0].gloss = 0.63;
    p[1].gloss = 0.53;
    let mut a = tile(&p, [
        "2323321112344322",
        "3433223432222234",
        "4321122334444333",
        "2100012223322332",
        "1000113332111111",
        "2212334431000012",
        "3344433321111123",
        "2322211233223344",
        "2211112233434433",
        "3110011223332233",
        "3211113343322234",
        "4323344432124433",
        "2224333321000122",
        "1322211231100011",
        "2343311122111123",
        "2344322333443332",
    ]);
    let sheen = palette([0x64493D, 0x866762, 0xA68772, 0xBC9381, 0xDAC1A4, 0xE4D8C6, 0xEFDFDD]).map(|px| px.gloss(0.72));
    for (x, y) in [(4, 6), (22, 10), (5, 18), (21, 25)] {
        fine(&mut a, &sheen, x, y, &["210..0"]);
    }
    a
}

fn scree() -> Art {
    // Smaller fractured chips sit under a loose layer of larger cobbles.
    // The few warmer stones echo the exposed flint in the banks.
    let p = palette([0x373341, 0x4C495B, 0x626173, 0x7B7B8A, 0x95969E, 0xAFB1B6, 0xD4CFC3]);
    let mut a = tile(&p, [
        "2332122234322233",
        "3222332123321323",
        "2234321123321432",
        "3233323212112322",
        "3322123432133223",
        "2124433332234321",
        "2313322121323223",
        "3321213432232133",
        "3223433231211222",
        "1123321123323343",
        "3322134213423322",
        "3342133222221123",
        "2211221133432233",
        "3422343212332443",
        "3332233212213322",
        "2123212133212212",
    ]);
    a.relief = 0.32;
    let warm = palette([0x49393A, 0x5D4746, 0x796059, 0x958074, 0xA79A8C, 0xBAB19C, 0xDACAB4]);
    let shard = &["..54", "55443", "443332", ".33221", "..210"];
    let block = &[".554", "544442", "4433332", "4333222", ".322210", "..110"];
    let chip = &[".54", "4332", "321", ".10"];
    fine(&mut a, &p, 4, 1, block);
    fine(&mut a, &p, 18, 30, shard);
    fine(&mut a, &p, 26, 3, &["554", "4433", "33222", ".2211"]);
    fine(&mut a, &warm, 15, 5, chip);
    fine(&mut a, &p, 22, 7, &[".54", "5432", "43332", ".3221", "..10"]);
    fine(&mut a, &p, 8, 9, &["54", "4433", "332", "321", ".1"]);
    fine(&mut a, &p, 31, 11, chip);
    fine(&mut a, &warm, 3, 15, &[".54", "54432", "43332", "33221", ".21"]);
    fine(&mut a, &p, 14, 12, block);
    fine(&mut a, &p, 24, 15, &[".554", "54443", "433332", "33222", ".210"]);
    fine(&mut a, &p, 10, 18, chip);
    fine(&mut a, &p, 26, 21, block);
    fine(&mut a, &p, 15, 20, shard);
    fine(&mut a, &p, 6, 23, &[".554", "54443", "443332", "43322", "321", ".1"]);
    fine(&mut a, &warm, 21, 26, chip);
    fine(&mut a, &p, 13, 28, chip);
    fine(&mut a, &p, 28, 29, chip);
    dots(&mut a, p[5], &[(2, 1), (12, 4), (22, 5), (5, 10), (28, 12), (21, 17), (4, 20), (14, 22), (26, 23), (7, 30)]);
    a
}
