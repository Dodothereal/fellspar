//! Cutout canopies and field flowers. The leaves wrap on both axes.
//! Crossed plants keep the empty space around each stem and root at y=31.

use super::*;

pub(super) fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        BlossomLeaf => blossom(),
        GoldLeaf => gold(),
        WillowLeaf => willow(),
        SilverLeaf => silver(),
        PlumLeaf => plum(),
        Heather => heather(),
        Fireweed => fireweed(),
        CottonGrass => cotton_grass(),
        Starflower => starflower(),
        Agave => agave(),
        _ => return None,
    })
}

/// Overlap a shaded spray with a sunlit one. Offset the two ranks to
/// leave small windows of sky between clusters, including at the seam.
fn canopy(p: &Palette, spray: &[&str], leaf: &[&str]) -> Art {
    let mut a = Art::blank();
    a.relief = 0.18;
    let shadow = [p[0], p[0], p[1], p[2], p[2], p[3], p[4]];
    for (x, y) in [
        (2, 1), (12, 4), (19, 0), (27, 4),
        (6, 9), (15, 11), (23, 8), (31, 11),
        (3, 17), (11, 20), (19, 16), (26, 19),
        (30, 25), (7, 26), (16, 27), (24, 25),
    ] {
        fine(&mut a, &shadow, x, y, spray);
    }
    for (x, y) in [
        (30, 30), (8, 0), (17, 4), (24, 30),
        (3, 7), (11, 10), (23, 8), (30, 12),
        (7, 16), (16, 14), (22, 18), (0, 21),
        (9, 24), (16, 23), (25, 26),
    ] {
        fine(&mut a, p, x, y, leaf);
    }
    a
}

fn blossom() -> Art {
    let p = palette([0x6C214D, 0xA53561, 0xCF4B7C, 0xED6999, 0xFC91B2, 0xFFB7CF, 0xFFE1E3]);
    let mut a = canopy(&p,
        &["...55", ".44543", "53343255", "44432343", ".232123", "..1211", ".1...2"],
        &["...65", "..6543.5", "554343554", "643323442", ".4321343", "..453452", "..543432", "...2..1"],
    );
    // Smaller side-facing blooms catch more sky than the open rosettes.
    for (x, y) in [(7, 4), (18, 1), (25, 12), (1, 17), (13, 19), (20, 27), (30, 27)] {
        fine(&mut a, &p, x, y, &[".65.6", "65454", "4432", ".21"]);
    }
    let pollen = Px::new(hex(0xFFD87A), 0.41);
    dots(&mut a, pollen, &[(2, 2), (12, 4), (21, 8), (28, 2), (7, 11), (15, 14), (27, 12),
                           (2, 16), (11, 20), (20, 18), (26, 22), (4, 25), (13, 28), (20, 27), (29, 30)]);
    a
}

fn gold() -> Art {
    let p = palette([0x65262E, 0x983722, 0xC15A17, 0xE98A16, 0xFFB51D, 0xFFDA48, 0xFFF19A]);
    let mut a = canopy(&p,
        &["...45...5", "5.543..54", "34433443", ".4333223", ".2232211", "3..11", "...1"],
        &["....6", ".5..54..4", ".54454354", "34445344", ".34343333", "..334322", ".3223212", "....2", "....1"],
    );
    // Papery copper tips breaking up the larger lobed leaves.
    for (x, y) in [(1, 6), (15, 4), (22, 10), (8, 13), (28, 19), (10, 25), (22, 28)] {
        fine(&mut a, &p, x, y, &["..54", ".443", "533", "321", "1"]);
    }
    a
}

fn willow() -> Art {
    let p = palette([0x254828, 0x37662A, 0x568F2E, 0x83B932, 0xACD838, 0xD5ED60, 0xF5FFA0]);
    let mut a = Art::blank();
    a.relief = 0.16;
    // Long, pendent pairs of blades, narrowing to fine hooks. Offset the
    // starts to avoid a straight horizontal break across the tree.
    let shadow = [p[0], p[0], p[1], p[2], p[2], p[3], p[4]];
    for (x, y) in [(0, 2), (5, 6), (11, 0), (18, 8), (24, 4), (29, 11), (1, 18), (8, 21), (15, 16), (22, 25), (26, 19)] {
        fine(&mut a, &shadow, x, y, &[
            "..5", ".44", ".344", "33.4", "32.44", "2..43", "1..43", "...32", "..32", "..32", "..2", ".2", ".1",
        ]);
    }
    for (x, y) in [
        (2, 31), (9, 5), (15, 29), (21, 3), (27, 31),
        (31, 11), (6, 16), (13, 10), (19, 15), (25, 10),
        (2, 22), (11, 24), (17, 22), (25, 23),
    ] {
        fine(&mut a, &p, x, y, &[
            "..5", "..54", ".5443", ".5433", "543.4", "43..43", "43..43", "32..32", "32..32", "2...2", "2..2", "1..1",
        ]);
    }
    for (x, y) in [(5, 7), (17, 6), (29, 15), (10, 17), (21, 20), (1, 27), (14, 29)] {
        fine(&mut a, &p, x, y, &[".6", "54", "54", "43", "3", "2"]);
    }
    a
}

fn silver() -> Art {
    let p = palette([0x253F67, 0x385F86, 0x5084A8, 0x71A9CD, 0x93CEE6, 0xBFF0FA, 0xF3FFFF]);
    let mut a = canopy(&p,
        &[".....45", "...4355", "..4343", "44324354", "3233432", "..322", "..21", ".1"],
        &[".....65", "...5.54", "..45.43.5", "..3443454", "54.34432", "343432", ".343455", "..323332", ".21..2"],
    );
    // Frosted pairs on the outer ends of the sprays.
    for (x, y) in [(4, 3), (14, 3), (26, 6), (5, 14), (22, 12), (11, 19), (29, 19), (3, 26), (17, 26)] {
        fine(&mut a, &p, x, y, &["...6", "5.65", "4543", ".43", ".2"]);
    }
    a
}

fn plum() -> Art {
    let p = palette([0x281638, 0x462157, 0x692C7A, 0x883695, 0xAB50AC, 0xD270C7, 0xF6A2D8]);
    let mut a = canopy(&p,
        &["54", "5554", ".54443", ".433332", "..34322", "...32211", ".....21"],
        &["......55", "....5544", "..454443", ".5443542", ".443432", "3443321", "233221", "121"],
    );
    // Pale central veins on alternating, broad, wine-dark leaves.
    for (x, y) in [(5, 3), (20, 1), (1, 9), (15, 12), (27, 15), (10, 20), (21, 24), (1, 28)] {
        fine(&mut a, &p, x, y, &["65", "5453", ".4342", ".24331", "..1221", "....1"]);
    }
    a
}

fn heather() -> Art {
    let p = palette([0x222944, 0x32403C, 0x476449, 0x658553, 0x84A263, 0xACC878, 0xE2E9A6]);
    let q = palette([0x4D245C, 0x74358C, 0x9141BD, 0xAE63E0, 0xCB84F9, 0xE7A8FF, 0xFFDCFF]);
    let mut a = sprite(&p, &q, &[
        ".......f",
        "...e..ed...f",
        "...df..df..de",
        "..fd..ed..fd",
        ".f.cd..ce..c..e",
        ".ed.c.4c.d.3.de",
        ".de.3.2.ed.2.cd",
        "..b.24.2cd23.b",
        "4.3.324.334.24",
        ".324.32.23243.5",
        "..233232321234",
        "...1212212132",
        "....11101101",
    ]);
    for (x, y) in [(5, 9), (13, 7), (21, 9), (2, 15), (15, 17), (25, 16)] {
        fine(&mut a, &q, x, y, &["..6", ".54", "643", "32", ".5", ".43"]);
    }
    for (x, y) in [(5, 20), (10, 17), (19, 21), (23, 24), (11, 25)] {
        fine(&mut a, &p, x, y, &["4..5", "34.4", ".323", "..2"]);
    }
    a
}

fn fireweed() -> Art {
    let p = palette([0x253137, 0x1D483D, 0x29684B, 0x419459, 0x78BA58, 0xB4D961, 0xE6ED85]);
    let q = palette([0x70223D, 0xA62348, 0xD42C4C, 0xF44457, 0xFF695E, 0xFF9861, 0xFFE78D]);
    let mut a = sprite(&p, &q, &[
        "........e",
        ".......cd",
        "........de",
        ".......ec...e",
        "....e..cde.cd",
        "...ed.fdce..de",
        "....cd.cc..ec",
        "...dc..23d..2",
        "....24..2.432",
        "..54.24.2..2.54",
        "....32..23432",
        ".....2442.23",
        "...54421234.45",
        "......212233",
        "....4321221",
        "......1011",
    ]);
    // Hot yellow stamens stand out against the scarlet lower petals.
    for (x, y) in [(15, 5), (17, 8), (12, 10), (7, 11), (22, 12), (16, 13)] {
        fine(&mut a, &q, x, y, &[".54", "4365", ".321", "..1"]);
    }
    fine(&mut a, &p, 15, 16, &[".34", ".32", ".32", ".32", ".32", ".32", ".32", "32", "32", "22"]);
    for (x, y) in [(3, 17), (10, 20), (6, 24)] {
        fine(&mut a, &p, x, y, &["54", ".443", "..432", "....21"]);
    }
    fine(&mut a, &p, 18, 19, &["........5", "......54", "...4443", ".3322", "21"]);
    a
}

fn cotton_grass() -> Art {
    let p = palette([0x34372D, 0x57562A, 0x7F7833, 0xA69B41, 0xCEBA57, 0xE5D878, 0xFFF4AE]);
    let q = palette([0x626183, 0x8586A1, 0xA7B3C1, 0xC8D6D8, 0xE7EDE7, 0xFAF8EB, 0xFFFFFE]);
    let mut a = sprite(&p, &q, &[
        "........f",
        ".......gfe",
        ".......fed",
        "...gf...c...ff",
        "..gfe...3..gfe",
        "..edc...3...dc",
        "...3....3...3",
        "....3...2..3",
        "....3...2..3",
        "..4..3.42..2.4",
        "...4.2.32.2.4",
        ".5.3.2.32.23..4",
        "..432.232.33.4",
        "...32222223.3",
        "....21112122",
        ".....101011",
    ]);
    for (x, y) in [(4, 6), (14, 0), (22, 6)] {
        fine(&mut a, &q, x, y, &["..56", ".6566", "656554", "5654545", "454343", ".3232", "..2"]);
    }
    for (x, y) in [(3, 19), (9, 16), (14, 18)] {
        fine(&mut a, &p, x, y, &["6", ".5", ".54", "..4", "..43", "...3", "...32", "....2"]);
    }
    fine(&mut a, &p, 19, 15, &[".......5", "......4", ".....43", "....43", "....3", "...3", "..32", "..2", ".2", "1"]);
    a
}

fn starflower() -> Art {
    let p = palette([0x15344A, 0x155051, 0x166C62, 0x269077, 0x48B782, 0x88DA91, 0xC6EE9F]);
    let q = palette([0x29256B, 0x3A46A4, 0x456CDF, 0x659CF8, 0x96C8FF, 0xCBEAFF, 0xF6FCFF]);
    let mut a = sprite(&p, &q, &[
        ".......g",
        ".....g.ef.g",
        "......fdde",
        ".....gedcef",
        "......deda",
        ".....g.3.e..g",
        "..g....3...ed",
        ".gedf..2..fede",
        "..deg.42...cb",
        "...2..32..32",
        ".54.2..2.34.55",
        "..432442.2443",
        "...332223332",
        ".....12121",
    ]);
    let heart = palette([0x873822, 0xC25724, 0xE79324, 0xF9BD31, 0xFFDB53, 0xFFF08A, 0xFFFFCD]);
    fine(&mut a, &q, 10, 4, &[
        ".....6", "....665", "....554", ".6..454..6", ".654343456", "..5432345",
        "65432223456", "..4332334", ".654343456", ".5..454..5", ".....4",
    ]);
    fine(&mut a, &heart, 14, 9, &[".5", "543", "21"]);
    fine(&mut a, &heart, 5, 18, &["53", "2"]);
    fine(&mut a, &heart, 23, 18, &["53", "2"]);
    fine(&mut a, &p, 4, 25, &["65", ".543", "..4432", "....322"]);
    fine(&mut a, &p, 19, 24, &[".....65", "...544", "..443", "332"]);
    a
}

fn agave() -> Art {
    let p = palette([0x103044, 0x175361, 0x23787A, 0x29978A, 0x50BA9D, 0x8DE0AD, 0xD4F6B9]);
    let q = palette([0x783834, 0xAC572D, 0xD5842B, 0xECB136, 0xFFD04B, 0xFFE378, 0xFFF3AF]);
    let mut a = sprite(&p, &q, &[
        "........e",
        "........5",
        "....e..54...e",
        "....54.53..54",
        "..e.43.43.54",
        "..5333.43.42..e",
        "..432434332.543",
        "e..4323432.543",
        "543.322332432",
        ".54322543221.54e",
        "..432154212543",
        "...3224312432",
        ".....212122",
        "......1011",
    ]);
    // The bright toothed rims follow the tall back blades all the way
    // down behind the shorter, folded blue-green blades of the rosette.
    fine(&mut a, &p, 14, 7, &["..6", ".54", ".543", ".543", "6543", "5432", "5432", "4432", "4322", "4321"]);
    for (x, y) in [(4, 14), (8, 10), (1, 20)] {
        fine(&mut a, &p, x, y, &["65", ".54", ".543", ".5432", "..5432", "..6432", "...432", "....32", ".....2"]);
    }
    for (x, y) in [(18, 11), (21, 16), (22, 22)] {
        fine(&mut a, &p, x, y, &["......6", ".....54", "....543", "...5432", "..5432", ".6432", ".432", "32"]);
    }
    fine(&mut a, &p, 12, 20, &["..6", "..54", ".6543", ".5432", "65432", ".4432", ".3321", "..221", "..21", "..1"]);
    dots(&mut a, q[5], &[(16, 4), (8, 8), (24, 8), (4, 12), (28, 14), (14, 19)]);
    a
}
