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
        it::PAIL | it::PAIL_WATER | it::PAIL_EMBER => pail(id),
        _ => unreachable!(),
    }
}

#[rustfmt::skip]
fn tool(kind: usize, tier: usize) -> Art {
    // All five heads sit on the same axis. The wrap is centred at (4, 12)
    // so switching tools doesn't move the grip in first person.
    let mut grid = Grid::new();
    let haft = &[
        ".........DCB",
        "........DCB",
        ".......DCB",
        "......EDB",
        ".....EDB",
        "....EDB",
        "...EDB",
        "..DCB",
        ".DCB",
        "DCB",
        "CB",
    ];
    let skip = if kind >= 3 { 5 } else { 0 };
    grid.draw(1, 4 + skip, &haft[skip..]);
    let metal = TOOL_METALS[tier];
    let bindings = TOOL_BINDINGS[tier];
    match kind {
        // A deep arch with the two ends drawn out into narrow points.
        0 => grid.draw(2, 1, &[
            "....444...DC",
            "5433444433DC",
            "..223333332",
            ".....1223321",
            ".......2ed32",
            "........12342",
            ".........1233",
            "..........123",
            "...........23",
            "............2",
            "............2",
        ]),
        // Bearded axe with a stepped shoulder and a square poll.
        1 => grid.draw(1, 1, &[
            "....443....DC",
            "..444433333DC",
            ".54333333332",
            ".54333222ed2",
            "4433321112322",
            "43322.....122",
            "4322",
            "432",
            ".32",
        ]),
        // Pointed spade, two swept shoulders and a folded socket.
        2 => grid.draw(7, 1, &[
            "......45",
            "...54443",
            ".5544432",
            "44334322",
            "43343222",
            "33432221",
            "2332221",
            ".ed211",
            "..b1",
        ]),
        // The highlight only travels partway down the long ridge.
        3 => grid.draw(3, 1, &[
            "...........5",
            ".........454",
            "........5443",
            ".......54322",
            "......44322",
            ".....44322",
            "....43322",
            "ed.43322",
            "ce43322",
            ".2ed22.d",
            "..ce22dd",
            "...b321",
        ]),
        // Keep the inside of the hook open, well clear of the grip.
        _ => grid.draw(4, 1, &[
            "...444433",
            "..54433332",
            ".5432...232",
            "443......32",
            "432.......2",
            "332.......2",
            "233......3",
            ".2332",
            "..ed1",
            "...b",
        ]),
    }
    // Read the tiers by their bindings as well as by colour. Linen,
    // a patinated cuff, twin brass bands, a jewel, then a forked cap.
    match tier {
        0 => {
            // Scalloped fractures interrupt the edge of knapped flint.
            match kind {
                0 => grid.draw(6, 2, &["4322", ".211"]),
                1 => grid.draw(2, 4, &["4322", "3221", "21"]),
                2 => grid.draw(9, 3, &[".432", "4321", "32"]),
                3 => grid.draw(8, 5, &[".432", "432", "21"]),
                _ => grid.draw(6, 2, &["4322", "21"]),
            }
            grid.draw(2, 11, &[".edb", "dcb"]);
        }
        1 => grid.draw(1, 12, &[".edc", "fedc", "dcb"]),
        2 => grid.draw(2, 10, &["..feb", ".CBB", "feb"]),
        _ => {
            if tier == 3 {
                grid.draw(1, 12, &[".edb", "443", "22"]);
            } else {
                grid.draw(1, 11, &["..edb", ".4dc", "432", "2.3"]);
            }
            let (x, y) = [(9, 4), (9, 3), (8, 7), (5, 9), (5, 8)][kind];
            grid.draw(x, y, &[".e", "fd"]);
        }
    }
    grid.render(&[metal, WOOD, bindings])
}

#[rustfmt::skip]
fn armor(slot: usize, tier: usize) -> Art {
    // Folded suede, fleece lining and wide turned cuffs.
    if tier == 0 {
        return match slot {
            0 => icon(&[HIDE, IVORY], &[
                ".....4333",
                "...44433332",
                "..4433333322",
                ".443333322222",
                ".433334422222",
                ".333EEDDDC222",
                ".33E1....1C22",
                ".3D1......1C2",
                ".3D1......1C2",
                ".3D2......2C2",
                "..231....122",
                "..21......11",
            ]),
            1 => icon(&[HIDE, IVORY, BRASS], &[
                "...ED....DC",
                ".44EE3002DD32",
                "4433DE22DD3322",
                "43332DEDD23322",
                "33323.CC.32222",
                "332433C1222211",
                "ED1333C12221DC",
                "...333C1222",
                "...111ed111",
                "...222cb222",
                "...43321222",
                "..4333212221",
                "..32221.2211",
            ]),
            _ => icon(&[HIDE, IVORY], &[
                ".......EDDDD",
                ".EEDDD.DDDCC",
                ".DDDCC.33221",
                ".33221.33321",
                ".33321.33221",
                ".33221.32221",
                ".32221.322332",
                ".322332.343332",
                ".3433332.22221",
                "..222221.11111",
                "..111111",
            ]),
        };
    }
    let inks = [[COPPER, IRON, STAR][tier - 1], HIDE, [TEAL, BRASS, SPAR][tier - 1]];
    let mut grid = Grid::new();
    match slot {
        0 => {
            grid.draw(1, 2, &[
                ".....4332",
                "...44443332",
                "..5444333322",
                ".544333333222",
                ".443333332222",
                ".333444443332",
                ".22##1ed1##12",
                ".43...cb...32",
                ".43........32",
                ".33........22",
                ".232......221",
                "..21......11",
            ]);
            match tier {
                1 => grid.draw(7, 3, &["ed", "ed", "dc", "dc"]),
                2 => grid.draw(5, 7, &[".deed", "..dc", "..dc", "..cb"]),
                _ => grid.draw(4, 1, &["4......3", "43.43.32", ".43ed32", "..3dc2", "...cb"]),
            }
        }
        1 => {
            grid.draw(1, 1, &[
                "...44....33",
                ".444320012332",
                "54443322333322",
                "44323333332222",
                "33244333333222",
                "22.44333322.11",
                "...33322322",
                "...22222221",
                "...BBBedABB",
                "...CCCdbBCB",
                "...33322221",
                "..4333212221",
                "..32221.2211",
            ]);
            match tier {
                1 => grid.draw(5, 3, &["ed..ed", ".eddd", "..dc"]),
                2 => grid.draw(6, 3, &["deed", ".dc", ".cb", ".21"]),
                _ => grid.draw(4, 3, &["4..dd..4", ".4effe4", "..3ed3", "...dc", "...12"]),
            }
        }
        _ => {
            grid.draw(1, 2, &[
                ".......44332",
                "54432..44332",
                "44332..1eedc",
                "1eedc..43322",
                "43322..43322",
                "43322..33221",
                "33221..232332",
                "232332.1444332",
                "1444332.332221",
                ".332221.111111",
                ".111111",
            ]);
            if tier == 3 {
                // Raised, split cuffs over the starsteel greaves.
                grid.draw(1, 1, &[".......4...3", "4...3..44.32", "44.32..3eed2", "3eed2..2dc21", "2dc21"]);
            }
        }
    }
    grid.render(&inks)
}

#[rustfmt::skip]
fn bow() -> Art {
    icon(&[WOOD, IVORY, BRASS], &[
        "..d",
        ".43D",
        ".43.D",
        "432..D",
        "43....D",
        "43.....D",
        "32......D",
        "ed.......D",
        ".212......D",
        "..212......D",
        "...dc1......D",
        "....24433333dD",
        ".....23333322",
        "........11",
    ])
}

#[rustfmt::skip]
fn arrow() -> Art {
    icon(&[IRON, WOOD, IVORY], &[
        "............45",
        ".........55443",
        "........443332",
        "..........3222",
        ".........DC.21",
        "........DC...1",
        ".......DC",
        "......DC",
        ".ee..DC",
        "fee.DC",
        "ed.DCc",
        "..DCde",
        ".DCdee",
        "CB.dd",
    ])
}

#[rustfmt::skip]
fn pail(id: u16) -> Art {
    let mut grid = Grid::new();
    grid.draw(1, 1, &[
        "....edddcc",
        "...4......3",
        "..4........2",
        ".344444333332",
        "43AAAAAAAAAA32",
        "4AAAAAAAAAAAA2",
        "43AAAAAAAAAA32",
        ".345444433332",
        ".1d2222222c11",
        ".234433332221",
        "..3443332221",
        "..3443332221",
        "..2333332221",
        "...22222111",
    ]);
    // A hollow mouth, a level water line or a crest of molten rock.
    let fill = match id {
        it::PAIL => {
            grid.draw(3, 5, &["BBBBBBBBBB", "BB......BB", "B........B"]);
            IRON
        }
        it::PAIL_WATER => {
            grid.draw(2, 5, &[".BBBBBBBBBB", "CCDDEEDDDCCC", ".FEEDDDDDDC"]);
            ramp([0x233145, 0x254967, 0x356A8A, 0x488FAC, 0x78BBC6, 0xADD5CD]).finish(0.31, 0.0)
        }
        _ => {
            grid.draw(2, 4, &[".......D", ".CCCDDDEECC", "CDEEFEEEDDDC", ".DDDCCCCDDD"]);
            EMBER
        }
    };
    grid.render(&[IRON, fill, WOOD])
}
