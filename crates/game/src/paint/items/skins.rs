mod motor;

/// Surfaces for creatures, effects and vehicles, painted after the item icons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Skin {
    /// Flat white, tinted by whoever uses it.
    Plain,
    Fluff,
    Pelt,
    Shell,
    Smoke,
    Chitin,
    /// Framed surfaces for the keepers: bolted armour, horn, live coals,
    /// guard hair and feathers.
    Plate,
    Husk,
    Ember,
    Coat,
    Plume,
    Wing,
    Scales,
    Feather,
    Charcoal,
    Sleeve,
    Spark,
    Puff,
    Enamel,
    Airframe,
    Machined,
    Carbon,
    Tread,
    Radiator,
    Upholstery,
    Canopy,
    Lens,
    Console,
    Chevron,
    Roundel,
}

impl Skin {
    pub const ALL: &'static [Skin] = &[
        Skin::Plain,
        Skin::Fluff,
        Skin::Pelt,
        Skin::Shell,
        Skin::Smoke,
        Skin::Chitin,
        Skin::Plate,
        Skin::Husk,
        Skin::Ember,
        Skin::Coat,
        Skin::Plume,
        Skin::Wing,
        Skin::Scales,
        Skin::Feather,
        Skin::Charcoal,
        Skin::Sleeve,
        Skin::Spark,
        Skin::Puff,
        Skin::Enamel,
        Skin::Airframe,
        Skin::Machined,
        Skin::Carbon,
        Skin::Tread,
        Skin::Radiator,
        Skin::Upholstery,
        Skin::Canopy,
        Skin::Lens,
        Skin::Console,
        Skin::Chevron,
        Skin::Roundel,
    ];
}

use super::{Art, Px, Ramp, hex, ink, ramp};

mod keeper;

fn pigment(color: u32, height: f32, gloss: f32) -> Px {
    Px::new(hex(color), height).gloss(gloss)
}

fn inset(x: i32, y: i32) -> i32 {
    x.min(31 - x).min(y.min(31 - y))
}

// A small limb can sample just two or three marks from the middle of
// the tile. The same patches must also join across a broad back.
fn tile(relief: f32, inks: &[Ramp], rows: &[&[u8; 16]]) -> Art {
    Art::fill(relief, |u, v| {
        let x = (u * 16.0) as usize;
        let y = (v * 16.0) as usize % rows.len();
        ink(rows[y][x], inks)
    })
}

// Neutral grounds for the model's coat colours. Down catches warm light,
// short hair is a step darker, and fish have a cool nacreous edge.
const DOWN: Ramp = ramp([0xA9A5AD, 0xBBB8BC, 0xCECBCD, 0xDEDCD9, 0xEAE7E1, 0xF5F1E8]).finish(0.03, 0.0);
const NAP: Ramp = ramp([0xA8A4A6, 0xB7B3B5, 0xC6C3C2, 0xD1CECB, 0xDEDAD4, 0xE8E4DA]).finish(0.04, 0.0);
const QUILL: Ramp = ramp([0xB1AEB9, 0xBFBDC5, 0xCECDD0, 0xDCDCD9, 0xE7E6E0, 0xF1EFE6]).finish(0.08, 0.0);
const PEARL: Ramp = ramp([0xAAA9B7, 0xB7BAC7, 0xC9CED3, 0xD9DDDC, 0xE1E9E6, 0xF0F3EB]).finish(0.24, 0.0);

const MOSS: Ramp = ramp([0x484839, 0x5C5D42, 0x73764D, 0x878855, 0xA19C61, 0xBDB574]).finish(0.09, 0.0);
const MIST: Ramp = ramp([0x514761, 0x655B79, 0x776F8F, 0x898AA6, 0xA0A9BF, 0xBFC9D1]).finish(0.02, 0.12);
const BEETLE: Ramp = ramp([0x262335, 0x322F45, 0x3D4057, 0x494F67, 0x536880, 0x719398]).finish(0.25, 0.0);
const SILK: Ramp = ramp([0x36253E, 0x533754, 0x735173, 0x95688A, 0xBB819C, 0xDFA3AE]).finish(0.11, 0.0);
const HONEY: Ramp = ramp([0x4C303D, 0x7E4643, 0xAB6042, 0xD58B49, 0xEBB860, 0xF7DA98]).finish(0.16, 0.24);
const OPAL: Ramp = ramp([0x293142, 0x344658, 0x476879, 0x648C94, 0x89B4AD, 0xAED5C5]).finish(0.14, 0.12);
const SOOT: Ramp = ramp([0x211E29, 0x2D2730, 0x393036, 0x47383B, 0x5E4140, 0x75463E]).finish(0.04, 0.0);
const CINDER: Ramp = ramp([0x60353A, 0x8B4340, 0xAE5139, 0xD4723D, 0xEF9B52, 0xF7C47E]).finish(0.06, 0.52);
const BUCKSKIN: Ramp = ramp([0x563A3C, 0x6B4541, 0x825448, 0x945F4B, 0xAD7959, 0xC59066]).finish(0.08, 0.0);
const LINEN: Ramp = ramp([0x9E857C, 0xBDA59A, 0xD0BEB2, 0xDFD2C2, 0xECE2CE, 0xF7EDD6]).finish(0.02, 0.0);
const FLASH: Ramp = ramp([0x85848F, 0x96939F, 0xAAA8B1, 0xBEBDC0, 0xDAD9D7, 0xFFFFFF]).finish(0.0, 0.72);

#[rustfmt::skip]
pub fn paint_skin(s: Skin) -> Art {
    match s {
        Skin::Enamel | Skin::Airframe | Skin::Machined | Skin::Carbon |
        Skin::Tread | Skin::Radiator | Skin::Upholstery | Skin::Canopy |
        Skin::Lens | Skin::Console | Skin::Chevron | Skin::Roundel => motor::paint(s),
        Skin::Plain => Art::fill(0.0, |_, _| Px::new([1.0; 3], 0.0).gloss(0.03)),
        Skin::Fluff => tile(0.08, &[DOWN], &[
            b"3333333333333333",
            b"3333444433333223",
            b"3344555443332222",
            b"3444443333222333",
            b"3333333332233444",
            b"3333333223334443",
            b"2233322233333333",
            b"3222223333333333",
            b"3333333344433333",
            b"3333333445543332",
            b"4433333334443322",
            b"3443333333333223",
            b"3333333333222233",
            b"3333223332233333",
            b"3333322222333344",
            b"3333333333333443",
        ]),
        // Short, swept tufts also serve as folds on the player's teal sleeve.
        Skin::Pelt => tile(0.06, &[NAP], &[
            b"3333333333333333",
            b"3333444333333223",
            b"3334433333332233",
            b"3333333333222333",
            b"3333322333333333",
            b"3333223333333333",
            b"3322233333333443",
            b"3333333333344433",
            b"3333333333333333",
            b"4433333332233334",
            b"3333333322333333",
            b"3333332223333333",
            b"3333333333333333",
            b"2233333333444333",
            b"2333333334433332",
            b"3333333333333322",
        ]),
        // Worn crescents on the overlapping scutes below the moss garden.
        Skin::Shell => tile(0.17, &[MOSS], &[
            b"2222211033333333",
            b"2221100333333332",
            b"1100044333333322",
            b"0044554433332221",
            b"3444433333322110",
            b"3333333333210044",
            b"3333333332103444",
            b"2333333321033332",
            b"1223333221033322",
            b"0122222210333221",
            b"3011111103333222",
            b"3444000433333322",
            b"3333444333333333",
            b"3333332103333333",
            b"3333322103444333",
            b"3322221103444333",
        ]),
        // Keep the gaps in the Gloam's hem. The light pools on the upper
        // bends of two long, torn ribbons.
        Skin::Smoke => tile(0.03, &[MIST], &[
            b"2211122334443322",
            b"211..12233333322",
            b"221...1122233222",
            b"2222111..1222222",
            b"3322221..1112233",
            b"3333332111112333",
            b"3334443321122333",
            b"2334444332122222",
            b"223333322..11222",
            b".1222221...1122.",
            b"1111..111122221.",
            b"2221..1223333322",
            b"3322112233444333",
            b"333321.233443333",
            b"333321.233333333",
            b"3322222233333333",
        ]),
        Skin::Chitin => tile(0.15, &[BEETLE], &[
            b"2222222111112222",
            b"2222221100111222",
            b"2222110333333112",
            b"1110033444443331",
            b"0333334443333330",
            b"3333333333333322",
            b"3333333333322222",
            b"2223333332222112",
            b"2222222222111111",
            b"1112222111033333",
            b"3311111033344444",
            b"3333444555444333",
            b"3334444443333333",
            b"3333333333322222",
            b"2223333322222222",
            b"2222222222222222",
        ]),
        Skin::Plate | Skin::Husk | Skin::Ember | Skin::Coat | Skin::Plume => keeper::paint(s),
        // A honey eye on the broad leading vane, with a much smaller
        // blue-green echo on the trailing lobe. The hinge is on the left.
        Skin::Wing => tile(0.07, &[SILK, HONEY, OPAL], &[
            b"...........1110.",
            b"........11345540",
            b"......1134444331",
            b"....113431111321",
            b"...1343311EFED21",
            b"..1333221EFC0D21",
            b".12222211D00C121",
            b"012211111CDD112.",
            b"01222332211123..",
            b".122333444331...",
            b".0122211110.....",
            b".0121ed21.......",
            b"..121dc21.......",
            b"..123321........",
            b"...1330.........",
            b"....0...........",
        ]),
        Skin::Scales => tile(0.11, &[PEARL], &[
            b"3333333333333333",
            b"3333443323333333",
            b"3223344222333332",
            b"3322222333222223",
            b"3333333333333333",
            b"4433233333332333",
            b"3322233443322234",
            b"2233332222233332",
        ]),
        Skin::Feather => tile(0.07, &[QUILL], &[
            b"3333333333333333",
            b"3333344333333333",
            b"3333444433333322",
            b"3334433443333223",
            b"3344333332222333",
            b"3333322222333333",
            b"3333223333333333",
            b"3322233333334443",
            b"2233333333344433",
            b"3333333333443333",
            b"3333333334433333",
            b"3333323333333333",
            b"3333223333333333",
            b"3322233333333222",
            b"2223333333322233",
            b"3333333333223333",
        ]),
        Skin::Charcoal => tile(0.14, &[SOOT, CINDER], &[
            b"1222222111111221",
            b"1223311111233322",
            b"1223310012233222",
            b"1222110B12222221",
            b"111100BC22222211",
            b"01110CD111111100",
            b"30110B0011110033",
            b"3310012200033333",
            b"2211222220333222",
            b"2212222220122222",
            b"11022222100BB122",
            b"1101222110BC1111",
            b"2201111000B01112",
            b"2210000333011112",
            b"1222233322111122",
            b"1222222221111222",
        ]),
        Skin::Sleeve => tile(0.11, &[BUCKSKIN, LINEN], &[
            b"CCCCCCCCCCCCCCCC",
            b"DEEEEDDDDDDEEEED",
            b"DEEDDDDDDDDDEEDD",
            b"DDDDCCDDDDDDDDDD",
            b"CCCCCCCCCCCCCCCC",
            b"BBBBBBBBBBBBBBBB",
            b"1111111111111111",
            b"3333333333333333",
            b"2222221221222222",
            b"2222213443122222",
            b"2222214554122222",
            b"2222213443122222",
            b"2222221111222222",
            b"2222222222222222",
            b"2222222222222222",
            b"1111111111111111",
        ]),
        Skin::Spark => tile(0.0, &[FLASH], &[
            b"................",
            b".......22.......",
            b".......33.......",
            b"......3443......",
            b".....334433.....",
            b"....33455433....",
            b"...3345555433...",
            b".23445555554432.",
            b".23445555554432.",
            b"...3345555433...",
            b"....33455433....",
            b".....334433.....",
            b"......3443......",
            b".......33.......",
            b".......22.......",
            b"................",
        ]),
        Skin::Puff => tile(0.0, &[DOWN], &[
            b"................",
            b"................",
            b"......5555......",
            b".....5555544....",
            b"...4455555444...",
            b"..44555554444...",
            b"..445554444444..",
            b".44444444444333.",
            b".44444444443333.",
            b"..444443333333..",
            b"..34443333333...",
            b"...3333333322...",
            b".....3333222....",
            b".......222......",
            b"................",
            b"................",
        ]),
    }
}

#[test]
fn model_tints_have_a_white_base_and_neutral_materials() {
    use Skin::*;
    let plain = paint_skin(Plain);
    assert!(plain.rgb.iter().all(|&rgb| rgb == [1.0; 3]));
    assert!(plain.height.iter().chain(&plain.glow).all(|&v| v == 0.0));

    // Allow the warm lights and cool shadows without imposing a second
    // livery on the part. Lamps and keeper eyes take their glow from the rig.
    for skin in [
        Fluff, Pelt, Scales, Feather, Puff, Plate, Husk, Ember, Coat, Plume,
        Enamel, Airframe, Machined, Carbon, Tread, Radiator, Upholstery, Lens,
    ] {
        let art = paint_skin(skin);
        assert!(art.glow.iter().all(|&v| v == 0.0), "{skin:?} is self-lit");
        for (&[r, g, b], &alpha) in art.rgb.iter().zip(&art.alpha) {
            if alpha > 0.0 {
                assert!(r.max(g).max(b) - r.min(g).min(b) <= 0.065, "{skin:?} shifts the model tint");
            }
        }
    }
}
