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

use super::*;

mod keeper;

// Body parts sample small, offset windows of a tile. Keep motifs compact
// enough for the few pixels across a leg, ear, fin or claw.
fn tile<const W: usize>(inks: &[Ramp], rows: &[&[u8; W]]) -> Art {
    let mut grid = Grid::new();
    for (y, row) in grid.0.iter_mut().enumerate() {
        for (x, mark) in row.iter_mut().enumerate() {
            *mark = rows[y % rows.len()][x % W];
        }
    }
    grid.render(inks, false)
}

const FUR: Ramp = ramp([0xA29FB1, 0xB9B7C3, 0xCDCBD3, 0xDFDFE1, 0xF1F1EF, 0xFFFFFF]);
const MOSS: Ramp = ramp([0x3B4137, 0x54583F, 0x74734D, 0x8E8958, 0xADAA6A, 0xCEC284]);
const MIST: Ramp = ramp([0x514985, 0x655E96, 0x787EB2, 0x98A6CE, 0xBCCDE7, 0xDCEEF6]).finish(0.06, 0.21);
const BEETLE: Ramp = ramp([0x181B35, 0x262946, 0x343960, 0x404E78, 0x516E90, 0x6593A7]).finish(0.58, 0.0);
const SOOT: Ramp = ramp([0x1B1820, 0x25212A, 0x34292F, 0x493237, 0x60403C, 0x82423A]);
const SLEEVE: Ramp = ramp([0x784D4C, 0x8B6261, 0x906968, 0xE6DFDA, 0xF6EFEB, 0xFFFFFF]).finish(0.0, 0.0);

#[rustfmt::skip]
pub fn paint_skin(s: Skin) -> Art {
    match s {
        Skin::Enamel | Skin::Airframe | Skin::Machined | Skin::Carbon |
        Skin::Tread | Skin::Radiator | Skin::Upholstery | Skin::Canopy |
        Skin::Lens | Skin::Console | Skin::Chevron | Skin::Roundel => motor::paint(s),
        Skin::Plain => Art::fill(0.0, |_, _| Px::new([1.0; 3], 0.0)),
        Skin::Fluff => tile(&[FUR], &[
            b"3433234443344333",
            b"4333345544333223",
            b"3332234443233444",
            b"3223433332344554",
            b"4455432233454443",
            b"3444332443333332",
            b"3333245544322323",
            b"3233344433234443",
            b"2344333323345443",
            b"3455432234344432",
            b"3344333455433323",
            b"2333323344322343",
            b"3322344333324554",
            b"4433454432333444",
            b"5433344323443334",
            b"4323333234443333",
        ]),
        Skin::Pelt => tile(&[FUR], &[
            b"2233222321122332",
            b"2322212221232222",
            b"3222122232222112",
            b"2221222322322122",
            b"2222322223222223",
            b"1123222122222232",
            b"1232221122332222",
            b"2222211223322112",
        ]),
        Skin::Shell => tile(&[MOSS], &[
            b"21003433",
            b"10453323",
            b"04333222",
            b"04321132",
            b"03212222",
            b"02232212",
            b"10122111",
            b"21001100",
        ]),
        Skin::Smoke => tile(&[MIST], &[
            b"3221112334544332",
            b"222..12334443333",
            b"332...1123322233",
            b"4332111..1222123",
            b"4322221..1233223",
            b"3323343212344333",
            b"2233443321234432",
            b"1234433221123322",
            b"123332211..11221",
            b".1221121...1221.",
            b"1121..122123321.",
            b"2221..1233343321",
            b"2332111233443322",
            b"344322.123332233",
            b"443321.123321234",
            b"4332211223332233",
        ]),
        Skin::Chitin => tile(&[BEETLE], &[
            b"10012221",
            b"34431001",
            b"45543333",
            b"22223442",
            b"22211001",
            b"10013443",
            b"33334543",
            b"24432222",
        ]),
        Skin::Plate | Skin::Husk | Skin::Ember | Skin::Coat | Skin::Plume => keeper::paint(s),
        // The wing uses the whole card. Its left edge meets the hinge.
        Skin::Wing => tile(&[STAR.finish(0.27, 0.06), GOLD.finish(0.3, 0.65), SPAR], &[
            b"...........0000.",
            b"........00034430",
            b"......0033441320",
            b"....003410003220",
            b"...032210EFD0120",
            b"..033210EFBD0320",
            b".0122210CDC01320",
            b"001111210001220.",
            b"01233321112230..",
            b".021112333300...",
            b".0132221000.....",
            b".0231e120.......",
            b"..021d120.......",
            b"..032230........",
            b"...0300.........",
            b"....0...........",
        ]),
        Skin::Scales => tile(&[FUR.finish(0.56, 0.0)], &[
            b"14321532",
            b"32123212",
            b"23143215",
            b"12321232",
        ]),
        Skin::Feather => tile(&[FUR], &[
            b"34322334",
            b"43433333",
            b"33343234",
            b"32332123",
            b"23343432",
            b"33334343",
            b"32343334",
            b"21233233",
        ]),
        Skin::Charcoal => tile(&[SOOT, EMBER], &[
            b"0222132122013221",
            b"0432110121032232",
            b"2031101001022221",
            b"21C0033220C11102",
            b"21DC042322BD0032",
            b"10B20332121C1021",
            b"0322112110121210",
            b"1222100100221103",
            b"211100C003101102",
            b"1000331D0220C011",
            b"0433322C010DC032",
            b"0322221100102332",
            b"1221110032102221",
            b"1010000322112111",
            b"0102230122200100",
            b"0332110232103332",
        ]),
        Skin::Sleeve => tile(&[SLEEVE], &[
            b"4444",
            b"3444",
            b"3445",
            b"4444",
            b"4434",
            b"4444",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
            b"1111",
        ]),
        Skin::Spark => tile(&[FUR.finish(0.0, 1.0)], &[
            b"................",
            b".......55.......",
            b".......55.......",
            b"......5555......",
            b".....555555.....",
            b"....55555555....",
            b"...5555555555...",
            b".55555555555555.",
            b".55555555555555.",
            b"...5555555555...",
            b"....55555555....",
            b".....555555.....",
            b"......5555......",
            b".......55.......",
            b".......55.......",
            b"................",
        ]),
        Skin::Puff => tile(&[FUR], &[
            b"................",
            b"................",
            b"......5555......",
            b".....5555544....",
            b"...5555555444...",
            b"..55555555544...",
            b"..555555555444..",
            b".55555555554444.",
            b".55555555544444.",
            b"..555555544444..",
            b"..45554444444...",
            b"...4444444444...",
            b".....4444444....",
            b".......444......",
            b"................",
            b"................",
        ]),
    }
}
