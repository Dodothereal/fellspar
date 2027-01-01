//! The Six Vigils. The haft of each close-range weapon passes through
//! (4, 12) on the same diagonal as the smith's tools.
use super::{Art, BRASS, GOLD, IVORY, LEAF, Ramp, icon, it, ramp};

const RUSSET: Ramp = ramp([0x362329, 0x643728, 0x89422E, 0xB15B34, 0xD7864E, 0xE9B56F]).finish(0.12, 0.0);
const GLASS: Ramp = ramp([0x1B2A38, 0x284456, 0x386C78, 0x469B9B, 0x7CC7BA, 0xC2E8CF]).finish(0.42, 0.2);
const ROSE: Ramp = ramp([0x392239, 0x66324E, 0x984665, 0xC46183, 0xD989A0, 0xEEC1B9]).finish(0.14, 0.11);
const LACQUER: Ramp = ramp([0x35212A, 0x5F2931, 0x8B3234, 0xAE4238, 0xCF6747, 0xE59668]).finish(0.32, 0.0);
const JADE: Ramp = ramp([0x1B2D31, 0x28483F, 0x346955, 0x45916D, 0x71BA8F, 0xB9DEAC]).finish(0.27, 0.12);
const LAPIS: Ramp = ramp([0x22243D, 0x303864, 0x394F85, 0x466EA2, 0x729FCA, 0xAED1DD]).finish(0.32, 0.12);
const NIGHT: Ramp = ramp([0x211E30, 0x332D4D, 0x4C3D6B, 0x6E5489, 0x9775AA, 0xC6A7CE]).finish(0.045, 0.0);
const SILVER: Ramp = ramp([0x252A3D, 0x435474, 0x637E9B, 0x8BA7BA, 0xB7CCCE, 0xDFE8DA]).finish(0.18, 0.05);

fn inks(id: u16) -> [Ramp; 3] {
    match id {
        it::BRIAR_CLEAVER => [RUSSET, IVORY, LEAF],
        it::PRISM_BOW => [GLASS, ROSE, IVORY],
        it::CHIME_MAUL => [LACQUER, BRASS, IVORY],
        it::BLOOM_REAPER => [JADE, ROSE, GOLD],
        it::SOLAR_LANCE => [GOLD, LAPIS, IVORY],
        it::GALE_BOOTS => [LAPIS, SILVER, GOLD],
        it::STAR_MANTLE => [NIGHT, GLASS, GOLD],
        _ => unreachable!(),
    }
}

/// Keep the cut glass, petals and metalwork the same colour in first person.
pub(crate) fn relic_colors(id: u16) -> [[u32; 6]; 3] {
    inks(id).map(|ink| ink.colors)
}

#[rustfmt::skip]
pub(super) fn paint(id: u16) -> Art {
    let rows: &[&str] = match id {
        // A tusk curls around the beard. A second one sweeps up from the poll.
        it::BRIAR_CLEAVER => &[
            "....FF...ed",
            "...FEE4..ddb.E",
            "..FE4433dc21.E",
            ".EE43333233CED",
            ".E4333dec22CB",
            "ED332ddbc21",
            "DD32cb..331",
            "DC2....431",
            "DC....edb",
            ".DD..431",
            "....321",
            "...edb",
            "..431",
            ".DC1",
        ],
        // Two pieces of rose glass clasp the swept, blue-green limbs.
        it::PRISM_BOW => &[
            "...4E",
            "..45De",
            "ED43..e",
            "DC343..e",
            ".C443...e",
            ".2432....e",
            "..2C......e",
            "..1ed......e",
            "...1dc......e",
            "....14323333.e",
            ".....24ED434ED",
            "......22.23DD2",
            "..........D4",
            "..........E",
        ],
        // A tilted bell with a deep open mouth and an ivory-tipped clapper.
        it::CHIME_MAUL => &[
            "....FE",
            "...FE4343",
            "..FE443333D",
            ".ED4433EE3CD",
            ".DC333ED22C22",
            ".D23332212221C",
            "DC222211.12DC",
            "C0011.ED..DC",
            ".0d0.DC1..D",
            ".fe.431",
            "...EDB",
            "..321",
            ".43B",
            "DCB",
        ],
        // A jade crescent grows out of an orchid with a pollen-gold throat.
        it::BLOOM_REAPER => &[
            "....44443.DD",
            "..5543332.EEC",
            ".54322..DDDC.E",
            ".432.....EfeDD",
            "432.....DDecC",
            "32.....32.CDC",
            "3.....431..B",
            "2....431",
            "....EDB",
            "...431",
            "..321",
            ".EDB",
            "431",
            "21",
        ],
        // Paired scorpion claws close around the lapis sun wheel.
        it::SOLAR_LANCE => &[
            ".............f",
            "...........f54",
            "......54..e443",
            ".....43..e4D2",
            ".....3..54D22",
            ".....4344D22.4",
            "......4FD2..43",
            ".....44ED3332",
            "....ED23222",
            "...EDC",
            "..43C",
            ".DCB",
            "EDB",
            "32",
        ],
        // A crescent clasp and torn hem frame two long, quiet folds.
        it::STAR_MANTLE => &[
            "....43..34",
            "..ED432234DE",
            ".DEED3ff3DEED",
            "DC33Dee22D33CD",
            "C2332dfed2332C",
            ".23332dd23332",
            ".233221122332",
            ".432231132234",
            ".432231132234",
            "43213322331234",
            "332132..231233",
            "32.3ed..de3.23",
            "ed.3......3.de",
            ".d..........d",
        ],
        // Frost feathers flare back from the two gold clasps.
        it::GALE_BOOTS => &[
            "......F",
            "......EE...EF",
            "F......EE.E43",
            "EE...EF.DEdc",
            ".EE.E43.Dd32",
            "E.DEdc...432",
            ".DDd32...332ED",
            "..C432...2EEDD",
            "...332ED.1CCCB",
            "...2EEDD..111",
            "...1CCCB",
            "....111",
        ],
        _ => unreachable!(),
    };
    icon(&inks(id), rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{bake, items};
    use std::collections::HashSet;

    #[test]
    fn signatures_are_distinct_even_as_small_silhouettes() {
        let silhouette = |id| {
            let layer = bake(&items::paint(id));
            // Each 2x2 ink cell contributes to exactly one texel at this level.
            layer.color[1].as_chunks::<4>().0.iter().map(|p| p[3] != 0).collect::<Vec<_>>()
        };
        let mut masks = [it::FELLSPAR_AXE, it::BOW, it::FELLSPAR_PICK, it::STARSTEEL_SICKLE, it::STARSTEEL_BLADE, it::STARSTEEL_BOOTS]
            .map(silhouette)
            .into_iter()
            .collect::<HashSet<_>>();
        for id in it::BRIAR_CLEAVER..=it::STAR_MANTLE {
            let mask = silhouette(id);
            assert!(mask.contains(&true) && mask.contains(&false));
            assert!(masks.insert(mask), "repeated silhouette for {id}");
        }
    }
}
