//! Forged and stitched equipment.

use super::*;

pub(super) fn paint(id: u16) -> Art {
    match id {
        it::FLINT_PICK..=it::STARSTEEL_SICKLE => {
            let k = (id - it::FLINT_PICK) as usize;
            tool(k % 5, k / 5)
        }
        it::HIDE_HOOD..=it::STARSTEEL_BOOTS => {
            let k = (id - it::HIDE_HOOD) as usize;
            armor(k % 3, k / 3)
        }
        it::BOW => bow(),
        it::ARROW => arrow(),
        it::PAIL => pail(ramp([0x222334, 0x313247, 0x43485D, 0x535A6C, 0x636A78, 0x717887])),
        it::PAIL_WATER => pail(ramp([0x1D3253, 0x164E93, 0x157ECD, 0x19B9DD, 0x6CEBF4, 0xC0FFF9]).finish(0.65, 0.0)),
        it::PAIL_EMBER => pail(EMBER),
        _ => unreachable!(),
    }
}

#[rustfmt::skip]
fn tool(kind: usize, tier: usize) -> Art {
    // All five heads sit on the same axis. The wrap is centred at (4, 12)
    // so switching tools doesn't move the grip in first person.
    let mut grid = Grid::new();
    let haft = &[
        ".........ECB",
        "........ECB",
        ".......ECB",
        "......DCB",
        ".....DCB",
        "....ECB",
        "...edb",
        "..ECB",
        ".edb",
        "DCB",
        "CB",
    ];
    let skip = if kind >= 3 { 5 } else { 0 };
    grid.draw(1, 4 + skip, &haft[skip..]);
    let metal = [FLINT, COPPER, IRON, SPAR, STAR][tier];
    let bindings = [IVORY, TEAL, GOLD, GOLD, SPAR][tier];
    match kind {
        // Arched mattock, bright cutting edge and a punched eye.
        0 => grid.draw(3, 1, &[
            "........EC",
            "5433322.DC",
            "..1234432",
            ".....13431",
            "......2e031",
            "......013431",
            "........1231",
            ".........132",
            "..........22",
            "..........13",
            "...........2",
        ]),
        // Bearded axe with a stepped shoulder and a square poll.
        1 => grid.draw(1, 1, &[
            "....554....EC",
            "..554443333DC",
            ".54433333231",
            "5443222221e1",
            "5433221103221",
            "43321....#131",
            "432",
            ".32",
        ]),
        // Pointed spade, folded socket and raised central rib.
        2 => grid.draw(7, 1, &[
            "....4554",
            "..544432",
            ".5433322",
            "54324321",
            "43243221",
            "3233221",
            ".d0321",
            "..b01",
        ]),
        // Long lozenge blade with an inlaid, upswept guard.
        3 => grid.draw(3, 1, &[
            "..........45",
            "........5443",
            ".......5432",
            "......54321",
            ".....54321",
            "....54321",
            "...54321",
            "ee54321",
            "cd4321",
            ".ce31..d",
            "..d5c.ed",
            "...bcdb",
        ]),
        // Sickle. The inner edge returns almost to the socket.
        _ => grid.draw(4, 1, &[
            "...455443",
            "..54332331",
            ".5431...231",
            "543......21",
            "431.......1",
            "32........2",
            "232......3",
            ".1322",
            "..ec1",
            "...b",
        ]),
    }
    // The highest tiers have a matching metal ferrule and a cut jewel
    // set into the head instead of a plain rivet.
    if tier >= 3 {
        grid.draw(1, 13, &["43", "21"]);
        let (x, y) = [(9, 4), (9, 3), (9, 5), (5, 9), (5, 8)][kind];
        grid.draw(x, y, &[".f", "ec"]);
    }
    grid.render(&[metal, WOOD, bindings], true)
}

#[rustfmt::skip]
fn armor(slot: usize, tier: usize) -> Art {
    // Leather has soft ears, a turned collar and folded cuffs. The metal
    // sets instead have cheek guards, a split breastplate and sabatons.
    if tier == 0 {
        return match slot {
            0 => icon(&[HIDE, IVORY], &[
                ".....4321",
                "...54433211",
                "..5433233321",
                ".543322133221",
                ".43221ED12321",
                ".332ED11DC221",
                ".32D0....0C21",
                ".2D0......0C1",
                ".2D0......0C1",
                ".3C1......1B1",
                "..2D1....1C1",
                "...1......1",
            ]),
            1 => icon(&[HIDE, IVORY, GOLD], &[
                "...54....33",
                ".54EE4102DC32",
                "5433DE22DC3321",
                "43221DEDC12321",
                "33231.DC.21221",
                "221431B0321111",
                "ED1323B01210CB",
                "...322B0221",
                "...001ed000",
                "...220ba211",
                "...43201221",
                "..4322102211",
                "..3121111111",
            ]),
            _ => icon(&[HIDE, IVORY], &[
                ".......54332",
                ".54332.4EDC2",
                ".4EDC2.32211",
                ".32211.31D21",
                ".31D21.32C11",
                ".32C11.22321",
                ".22321.1323321",
                ".1323311443321",
                ".4433321000000",
                ".000000",
            ]),
        };
    }
    let inks = [[COPPER, IRON, STAR][tier - 1], HIDE, [TEAL, GOLD, SPAR][tier - 1]];
    match slot {
        0 => icon(&inks, &[
            ".....4dc2",
            "...544ec332",
            "..5443dc2331",
            ".54332dc12321",
            ".43332dc12221",
            ".344554443321",
            ".21##1dc0##12",
            ".43...bb...32",
            ".32........21",
            ".231......121",
            ".131......121",
            "..21......11",
        ]),
        1 => icon(&inks, &[
            "...43....32",
            ".554310012432",
            "54332dccdc3332",
            "433143dd321221",
            "33254433433221",
            "21.44322331.01",
            "...33312121",
            "...12222211",
            "...BBAedABB",
            "...CCAdbACB",
            "...43211221",
            "..4321001221",
            "..2210000111",
        ]),
        _ => icon(&inks, &[
            ".......54332",
            "54332..34421",
            "34421..1dccb",
            "1dccb..43231",
            "43231..43221",
            "43221..33211",
            "33211..211321",
            "211321.1544321",
            "1544321.222111",
            ".222111.000000",
            ".000000",
        ]),
    }
}

#[rustfmt::skip]
fn bow() -> Art {
    icon(&[WOOD, IVORY, TEAL], &[
        "..E",
        ".4dE",
        ".43.E",
        "431..E",
        "42....E",
        "41.....E",
        "32......D",
        "dc.......D",
        ".edb......D",
        "..dcb......D",
        "...dc1......D",
        "....1433334dcE",
        ".....14432221",
    ])
}

#[rustfmt::skip]
fn arrow() -> Art {
    icon(&[FLINT, WOOD, IVORY], &[
        "..........4455",
        "........554432",
        ".........43221",
        "..........3211",
        ".........DB.1",
        "........DB..1",
        ".......DB",
        "......DB",
        ".ff..DB",
        "fed.DB",
        "ec.DBc",
        "..DBde",
        ".DBded",
        "CB.dc",
    ])
}

#[rustfmt::skip]
fn pail(fill: Ramp) -> Art {
    icon(&[IRON, fill, WOOD], &[
        "....edddcc",
        "...4......3",
        "..4........2",
        ".354444444432",
        "43BCBCCCBBBC32",
        "4CEFECCCCDDDC2",
        "544DDCCDDCC332",
        ".345554444321",
        ".1e43233312c1",
        ".134432332211",
        "..3432332211",
        "..3432332211",
        "..1443333221",
        "...12222111",
    ])
}
