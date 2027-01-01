//! The Six Vigils. The haft of each close-range weapon passes through
//! (4, 12) on the same diagonal as the smith's tools.
use super::{Art, GOLD, IVORY, LEAF, Ramp, icon, it, ramp};

const RUSSET: Ramp = ramp([0x401F2D, 0x712B27, 0xA64024, 0xDC6330, 0xFC9E4B, 0xFFE599]).finish(0.39, 0.0);
const GLASS: Ramp = ramp([0x20234C, 0x14426E, 0x087F90, 0x10CBBD, 0x6EFFF1, 0xEBFFFF]).finish(0.91, 0.38);
const ROSE: Ramp = ramp([0x451B4A, 0x891C61, 0xC52779, 0xF04CA4, 0xFF91CD, 0xFFE3F4]).finish(0.64, 0.29);
const LACQUER: Ramp = ramp([0x321727, 0x5C1429, 0x932033, 0xC73336, 0xF96746, 0xFFC391]).finish(0.64, 0.0);
const JADE: Ramp = ramp([0x142D3B, 0x115152, 0x137D68, 0x21BC82, 0x6EF6B4, 0xDCFFCC]).finish(0.65, 0.19);
const LAPIS: Ramp = ramp([0x1E1A3F, 0x2D2A6A, 0x3547AB, 0x386CE4, 0x63C4FF, 0xD4FBFF]).finish(0.72, 0.24);
const NIGHT: Ramp = ramp([0x181434, 0x261E51, 0x392475, 0x5D36A9, 0x9752E2, 0xD6AEFF]).finish(0.39, 0.05);
const SILVER: Ramp = ramp([0x252A50, 0x465581, 0x688CBB, 0x99C8ED, 0xC7F1FF, 0xFFFFFF]).finish(0.78, 0.13);

fn inks(id: u16) -> [Ramp; 3] {
    match id {
        it::BRIAR_CLEAVER => [RUSSET, IVORY, LEAF],
        it::PRISM_BOW => [GLASS, ROSE, IVORY],
        it::CHIME_MAUL => [LACQUER, GOLD, IVORY],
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
            ".....F....ed",
            "...FFED..ecb.F",
            "..FE4334dc21.E",
            ".FE43322b4DCED",
            ".ED32ceeb21CB",
            "FD321db1ed1",
            "ED21cb..421",
            "DC1....421",
            "DC....edb",
            ".CD..421",
            "....321",
            "...edb",
            "..421",
            ".DC1",
        ],
        // The glint on the string passes through the open glass limbs.
        it::PRISM_BOW => &[
            "...4F",
            "..43Be",
            "E432..e",
            "DE1.E..e",
            ".C3D2...e",
            ".1451....e",
            "..3B......e",
            "..1ed......e",
            "...1ec......e",
            "....14321..4.f",
            ".....15DE432EF",
            "......22.1BED3",
            "..........D4",
            "..........E",
        ],
        // Flared brass lip, red enamel body and a hanging clapper.
        it::CHIME_MAUL => &[
            "....FE",
            ".F.FECD33..ED",
            ".DCE42332DDC1",
            ".FE432EDC242B",
            "..D32EFC13221B",
            "..B2DCC11321DC",
            "...DC1121B2DC",
            "......EC..DC",
            ".....B21...B",
            "....421",
            "...EDB",
            "..321",
            ".32B",
            "EDB",
        ],
        // A jade crescent grows out of an orchid with a pollen-gold throat.
        it::BLOOM_REAPER => &[
            "....45543..FE",
            "..4533221.EEC",
            ".4421...EDDC.E",
            ".32......EfeDC",
            "42......CDedB",
            "3......32.CDC",
            "2.....421..B",
            "1....421",
            "....EDB",
            "...421",
            "..321",
            ".EDB",
            "431",
            "21",
        ],
        // Paired scorpion claws close around the lapis sun wheel.
        it::SOLAR_LANCE => &[
            ".............5",
            "...........554",
            "......54..54E3",
            ".....43..54D2",
            ".....3..54C1",
            ".....435421.4",
            "......5EC2.43",
            ".....43DA332",
            "....DC232",
            "...432",
            "..DCB",
            ".432",
            "EDB",
            "32",
        ],
        // A moon brooch above two trailing star-spun wings.
        it::STAR_MANTLE => &[
            "...ED....DE",
            "..EF432234FE",
            ".ED3CEDDEC3DE",
            "DB24EC55CE42BD",
            "A1234dfed4321A",
            ".e320DeeD023e",
            ".d4131DC1314d",
            ".c3142002413c",
            "d21d31..13d12d",
            "c1252c..c2521c",
            "d2132e..e2312d",
            "e434d....d434e",
            ".eef......fee",
            "..f........f",
        ],
        // Frost feathers sweep back from each cuff. Gold catches separate
        // the wings from the blue greaves, even in a small quick slot.
        it::GALE_BOOTS => &[
            "......F",
            "......EF..EF",
            "F......DEF43",
            "EF..EFD.Efe1",
            ".DEF431.Dc32",
            "E.Efe21..241",
            ".DDc32...132ED",
            "..B241...1EDDC",
            "...132ED.0BCCB",
            "...1EDDC..001",
            "...0BCCB",
            "....001",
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
