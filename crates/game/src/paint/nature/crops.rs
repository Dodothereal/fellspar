//! Bottom-aligned crop stages. The harvestable stage changes the
//! silhouette as well as the colour of the grain, roots or pods.

use super::*;

pub(super) fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        Barley0 => shoots(),
        Barley1 => young_barley(),
        Barley2 | Barley3 => barley(t == Barley3),
        Emberroot0 | Emberroot1 | Emberroot2 | Emberroot3 => emberroot(t),
        Bluebean0 | Bluebean1 | Bluebean2 | Bluebean3 => bluebean(t),
        _ => return None,
    })
}

fn shoots() -> Art {
    let p = palette([0x36592B, 0x507D30, 0x719A30, 0x8CB638, 0xAFD04F, 0xC2E263, 0xE2F687]);
    sprite(&p, &p, &[
        "......5.....5",
        ".5..5.4.5.5.4",
        "..434.3.4.344.5",
        "..32..323.23.43",
        "...2...2...2.2",
    ])
}

fn young_barley() -> Art {
    let p = palette([0x395A2B, 0x536F2D, 0x648C2F, 0x7DA832, 0x97BE39, 0xBAD955, 0xD6EB71]);
    sprite(&p, &p, &[
        ".......5...5",
        "..5....4..54..5",
        "..4.5.54.54.5.4",
        ".53.4.44.34.4.3",
        ".4324.34.23.34",
        "5.323.23423524",
        ".432.423322432",
        ".3223222132312",
        "..21.211.12121",
    ])
}

fn barley(ripe: bool) -> Art {
    if !ripe {
        let p = palette([0x445025, 0x627129, 0x7D8B2D, 0x97A631, 0xB4C140, 0xD1DC63, 0xEBEE8A]);
        let q = palette([0x725926, 0x8C8724, 0xA8A62A, 0xC2BF38, 0xD8CF4A, 0xECDC69, 0xFFF194]);
        return sprite(&p, &q, &[
            ".......f",
            "......fe.....e",
            "..e...ed..e..fd",
            "..fd..dc..de.dc",
            "..ed...4..dc..4",
            "..dc.e.4...3.54",
            ".5.3.de.35.3.43",
            ".4.3.dc.34.3.33",
            ".434.3.53432532",
            ".2333343243232",
            ".3222323222322",
            "..122322132211",
            "..112121.11211",
        ]);
    }
    let p = palette([0x695127, 0x956523, 0xB68328, 0xD69D2B, 0xEBBC39, 0xFED563, 0xFFEB91]);
    let q = palette([0x7D4921, 0xAD6521, 0xDE8B20, 0xF5AF20, 0xFFD348, 0xFFE779, 0xFFF7BE]);
    let mut a = sprite(&p, &q, &[
        "........f....g",
        "..e....fe....fe",
        "..fe..ged..f.ed",
        ".fed..fee..eefc",
        ".efd.ecdc..dc.e",
        ".ded.g.bc..dc.d",
        ".dc.fed.3..c..4",
        "..4.edc.4.54.54",
        "..3.dc..4.33.34",
        "5.3..3.53.43.43",
        "432.53.44.23.33",
        ".33532.33.42532",
        ".2333243243232",
        ".3222323222322",
        "..122322132211",
        "..112121.11211",
    ]);
    for (x, y) in [(3, 1), (12, 1), (19, 3), (29, 1)] {
        fine(&mut a, &q, x, y, &["5", "5", ".4", ".4", ".4"]);
    }
    stamp(&mut a, &q, 9, 2, &[".f", "fed", "edc", "dbc"]);
    a
}

fn emberroot(t: Tex) -> Art {
    use Tex::*;
    let p = palette([0x481C30, 0x722438, 0x993340, 0xC34844, 0xDE6754, 0xF18B68, 0xFFB36F]);
    let q = palette([0x85251F, 0xBA3418, 0xE44C13, 0xFF751B, 0xFFA52B, 0xFFCE55, 0xFFED9F]).map(|px| px.glow(px.h * 0.45));
    let rows: &[&str] = match t {
        Emberroot0 => &[
            "....54....45",
            "..5.43....34.5",
            "..432.54.5.234",
            "...2..432...2",
            "...1...2...1",
        ],
        Emberroot1 => &[
            "........5",
            "....54.54.45",
            ".5..43.434.3.5",
            ".43532.3233244",
            "..343.4.2.233",
            "...32.332431",
            "...12..22..1",
            "....1..1...1",
        ],
        Emberroot2 => &[
            ".....4....5",
            "..5..43.534...4",
            "..34.32.433.43",
            ".432.22.324.32",
            "..23532522343.5",
            "4..343.34231.43",
            "34.232423.2143",
            ".232.21322332",
            "...21..21121",
            "..dc..cdc..dd",
            ".dcbc.dcbc.dcb",
        ],
        _ => &[
            ".........5",
            "....4...54..5",
            "..5.43..43.54",
            ".54.42.43..43",
            ".43.32.32.43254",
            "..325333.542.43",
            ".54342.34321.32",
            "..2321.2321.32",
            "54.2134332.3245",
            ".43.22322.2332",
            "..321..22.21",
            "..ed..eed..ed",
            ".fedcgfedcfedc",
            ".edcbdedcbedcb",
            ".dcbadcdbbdcbb",
            "..ba..bbba.ba",
        ],
    };
    let mut a = sprite(&p, &q, rows);
    if t == Emberroot3 {
        for x in [3, 12, 21] {
            fine(&mut a, &q, x, 24, &[".66", "65", "5", "54", ".3"]);
        }
    }
    a
}

fn bluebean(t: Tex) -> Art {
    use Tex::*;
    let p = palette([0x174837, 0x236442, 0x39874C, 0x55A956, 0x75C76A, 0x9DE17D, 0xCDF28B]);
    let q = palette([0x193777, 0x2151B4, 0x3371DB, 0x448EF7, 0x69B7FF, 0xA3DFFF, 0xD6F6FF]).map(|px| px.gloss(0.39));
    let rows: &[&str] = match t {
        Bluebean0 => &[
            ".....54....54",
            "..54.43...543",
            "..4323..54.3",
            "....2...432.45",
            "....2.....23",
            "....1.....2",
        ],
        Bluebean1 => &[
            ".....54....54",
            "..54.43....43",
            "..4323..54.2",
            "...122..4322.54",
            "....2.45..2343",
            "...5423.543",
            "....32..432.54",
            ".....2....2343",
            ".....1.....2",
        ],
        Bluebean2 => &[
            "...........54",
            "....54..54.43",
            "..5432..4322",
            "..43.3.54..3.f",
            "..fg.2432.33ge",
            "..fe.32.5423.d",
            "....432.432.54",
            ".54.32.f..3432",
            ".4322.gge.2",
            "....3.54..2.54",
            "..54143...2343",
            "..432...542",
            "....2...432",
        ],
        _ => &[
            "...........54",
            "....54...5432",
            "..5432...432",
            "..4313.54..32e",
            "..fe.2432.3.ed",
            "..ed.3...54.ec",
            "..dc.354.43.dc",
            "...b.243..3.b",
            ".54.42.fe.254",
            ".43232.ed.3432",
            "...d.3.ed.2.fe",
            "..ec.2.dc.2.ed",
            "..dc.3.b.54.dc",
            "..b.42...43.b",
            "..432.54..2",
            "....1.43..2",
        ],
    };
    let mut a = sprite(&p, &q, rows);
    if t == Bluebean3 {
        for (x, y) in [(4, 8), (24, 8), (14, 16), (4, 22), (24, 22)] {
            fine(&mut a, &q, x, y, &[".54", "53", "3", "54", "3"]);
        }
    }
    a
}
