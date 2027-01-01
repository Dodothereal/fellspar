//! Wind, growth and erosion. The carpet on a shallow step is the same art
//! as the top. A cut bank exposes the actual Loam painting below its roots.

use super::*;

pub(super) fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        Loam => loam(),
        // Keep the middle of adjoining carpets close in value. The cool
        // side of each ramp belongs to the ground, its warm tip to the sun.
        SunSward | SunSwardSide => turf(SunSward, t != SunSward, [0x304638, 0x3A553C, 0x466640, 0x547448, 0x638251, 0x75935A, 0x8CA868]),
        DuskSward | DuskSwardSide => turf(DuskSward, t != DuskSward, [0x3A3B47, 0x474E50, 0x535D55, 0x616A59, 0x6E7863, 0x818B73, 0x98A087]),
        EmberSward | EmberSwardSide => turf(EmberSward, t != EmberSward, [0x51412F, 0x5B5037, 0x695F3E, 0x796F48, 0x887C51, 0x9C915E, 0xB6AB72]),
        MireSward | MireSwardSide => turf(MireSward, t != MireSward, [0x373F31, 0x414C34, 0x4A5A3A, 0x55653F, 0x646F46, 0x757F4D, 0x8A955B]),
        TealSward | TealSwardSide => turf(TealSward, t != TealSward, [0x303F3C, 0x355047, 0x3B5D51, 0x456B5B, 0x557760, 0x68896E, 0x809F7D]),
        HeatherSward | HeatherSwardSide => turf(HeatherSward, t != HeatherSward, [0x4B414E, 0x564B58, 0x605464, 0x705E6F, 0x806E79, 0x937C86, 0xAA9193]),
        SageSward | SageSwardSide => turf(SageSward, t != SageSward, [0x4A553F, 0x565F45, 0x67724F, 0x747F55, 0x828E5E, 0x959B68, 0xACA977]),
        RoseSward | RoseSwardSide => turf(RoseSward, t != RoseSward, [0x364F3A, 0x436141, 0x507149, 0x5E8051, 0x6D8B5C, 0x809767, 0x9BAB7C]),
        MossSward | MossSwardSide => turf(MossSward, t != MossSward, [0x40492F, 0x4E5736, 0x5C653C, 0x697646, 0x76864C, 0x879256, 0xA2A766]),
        AmberSward | AmberSwardSide => turf(AmberSward, t != AmberSward, [0x5D452F, 0x705638, 0x7C623D, 0x8C7047, 0x9D7E50, 0xAE915D, 0xC4AB70]),
        AshSward | AshSwardSide => turf(AshSward, t != AshSward, [0x444440, 0x515048, 0x5E5D53, 0x6A6B5E, 0x767869, 0x888776, 0xA29D86]),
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
    // Rounded clods with a dry shoulder and narrow spaces under the lip.
    // The flint is a little cooler than the earth, never a white fleck.
    let p = palette([0x403329, 0x523D30, 0x604637, 0x6C523D, 0x7B604A, 0x8A7057, 0x9D8269])
        .map(|px| px.gloss(0.055));
    let mut a = tile(&p, [
        "3333322233443333",
        "3444333323333233",
        "4443322222332223",
        "3333211233333223",
        "2233322334444332",
        "2223333444333222",
        "3233433332222233",
        "3333332222122344",
        "4332212333333444",
        "3322223344433333",
        "2333333444333222",
        "2344333333322222",
        "3344322222233323",
        "3333222332344433",
        "3222233443333333",
        "3332233333333223",
    ]);
    a.relief = 0.21;
    let flint = palette([0x4D4138, 0x594C40, 0x675A4D, 0x796B5D, 0x8B7D6E, 0xA08E79, 0xB4A58E]);
    fine(&mut a, &flint, 13, 6, &[".44", "44332", "33222", ".111"]);
    fine(&mut a, &flint, 24, 23, &[".44", "432", "211"]);
    fine(&mut a, &flint, 5, 15, &["43", ".2"]);
    fine(&mut a, &p, 2, 2, &["..44", "45543", "443.", "32"]);
    fine(&mut a, &p, 7, 6, &["21", "1.22", "2..1"]);
    fine(&mut a, &p, 17, 15, &[".2..22", "11221", "..1"]);
    fine(&mut a, &p, 21, 10, &["...45", "44554", "..443"]);
    fine(&mut a, &p, 28, 12, &["22", "11.2", "..2"]);
    fine(&mut a, &p, 9, 21, &[".444", "44332", "..22"]);
    fine(&mut a, &p, 15, 25, &["..1", "0112", ".22"]);
    fine(&mut a, &p, 2, 26, &["33", ".21", "..22"]);
    fine(&mut a, &p, 21, 29, &["453", ".33"]);
    a
}

// Gently compressed blades, hummocks and windrows have different silhouettes
// even without their pigments. Reserve the 32-pixel grid for the turned tips.
const LAWN: [&str; 16] = [
    "3333223333444333",
    "3343322233344333",
    "3444332333333332",
    "3333323334433222",
    "2332223344332222",
    "2223333333223333",
    "3333344332233344",
    "3443443333333443",
    "3333332223333333",
    "3322222233343333",
    "3233233344443322",
    "2333443333333222",
    "3344433322223332",
    "3343333222333443",
    "3333323333333433",
    "2333223334433332",
];

const HUMMOCKS: [&str; 16] = [
    "3323333333322333",
    "3223344333223333",
    "2223444433223343",
    "2333444333223443",
    "3333333322233333",
    "3443322223332223",
    "4443322334433223",
    "3433323444443323",
    "3333223344433333",
    "2222333333332233",
    "3323443322222222",
    "3334444322233332",
    "2333443333344433",
    "2233333223444333",
    "2233222223333322",
    "3332223333332223",
];

const WINDROWS: [&str; 16] = [
    "3333332233333443",
    "3344333333444433",
    "4433322333333334",
    "3332223333322333",
    "3222233344322233",
    "2333444443323332",
    "3344433333333222",
    "3333332222344333",
    "4422223334444334",
    "3322334443333344",
    "2233444333233332",
    "2333333222223322",
    "3333322223333333",
    "3333333344433222",
    "2223344443333322",
    "3333343333322333",
];

fn turf(kind: Tex, side: bool, colors: [u32; 7]) -> Art {
    use Tex::*;
    let p = palette(colors).map(|px| px.gloss(0.04));
    let bed = match kind {
        MossSward | MireSward | HeatherSward => HUMMOCKS,
        EmberSward | AmberSward | SageSward | AshSward => WINDROWS,
        _ => LAWN,
    };
    let mut a = if side { bank(&p) } else { tile(&p, bed) };
    // Small paired brushstrokes turn back into the larger forms. Do not
    // sprinkle highlights evenly over the tile or along its boundaries.
    let blades: &[&str] = match kind {
        SunSward => &["....5", "4..54", ".444", ".32", "..2"],
        DuskSward => &[".....5", "...44", ".4432", "332", "21"],
        EmberSward => &[".54", "..44..4", "4..443", ".3322", "..12"],
        MireSward => &["..44.", ".54434", "43332", "..21"],
        TealSward => &[".5...4", "..4.43", "..443", "332", ".2"],
        HeatherSward => &[".5..4", ".44.5", "..344", ".332", "...2"],
        SageSward => &[".....5", "...44", "4443", ".32"],
        RoseSward => &[".4....5", "..4.54", ".3433", "..22"],
        MossSward => &["..55", ".4444", "43343", ".332", "..2"],
        AmberSward => &["......5", "..4544", "44332", ".21"],
        AshSward => &["4..54", ".443", "332", ".21"],
        _ => unreachable!(),
    };
    if side {
        fine(&mut a, &p, 3, 1, blades);
        fine(&mut a, &p, 21, 2, blades);
        return a;
    }
    a.relief = 0.13;
    for (x, y) in [(3, 3), (19, 8), (9, 14), (22, 19), (6, 24), (28, 27)] {
        fine(&mut a, &p, x, y, blades);
    }
    // Rotate the cut of the secondary shoots. Thin gaps separate clumps.
    fine(&mut a, &p, 12, 4, &["..4", "343", "22"]);
    fine(&mut a, &p, 29, 11, &[".4.4", "433", ".2"]);
    fine(&mut a, &p, 4, 12, &[".43", "43", "2"]);
    fine(&mut a, &p, 17, 22, &["4..4", ".43", ".32"]);
    fine(&mut a, &p, 14, 29, &["..4", "443", "32"]);
    match kind {
        RoseSward => {
            let petals = palette([0x775455, 0x905E5A, 0xAE7369, 0xC68A7D, 0xD8A398, 0xE2B6A3, 0xEAC8B2]);
            fine(&mut a, &petals, 16, 5, &[".44", "432", ".2"]);
            fine(&mut a, &petals, 27, 21, &["34", "23"]);
        }
        HeatherSward => {
            fine(&mut a, &p, 9, 11, &[".5", "64", "3"]);
            fine(&mut a, &p, 3, 22, &["5.", "45", ".4"]);
        }
        SageSward | AmberSward => {
            fine(&mut a, &p, 16, 8, &["..5", "543", "2"]);
            fine(&mut a, &p, 2, 19, &["..55", "443"]);
        }
        _ => {}
    }
    a
}

fn bank(p: &Palette) -> Art {
    let mut a = loam();
    let roots = palette([0x483833, 0x544035, 0x6A513A, 0x806444, 0x927756, 0xA68D64, 0xB39D70]);
    stamp(&mut a, &roots, 0, 3, &[
        "1110002111100001",
        ".111011.1210011.",
        "...21......11...",
    ]);
    // Two roots fork at different depths and taper out into intact earth.
    fine(&mut a, &roots, 7, 10, &[".3", ".43", "..3", "..4", ".3.3", ".3..3", "2...3", "....2"]);
    fine(&mut a, &roots, 24, 9, &["..3", "..4", ".3", ".43", "3..3", "3..2", "2"]);
    stamp(&mut a, p, 0, 0, &[
        "3333444333344433",
        "3444333323444333",
        "2333432223334322",
        ".22332..23.332..",
        "...23......22...",
        "....1.......1...",
    ]);
    fine(&mut a, p, 12, 4, &["44", "33", ".2", ".1"]);
    fine(&mut a, p, 18, 5, &["4", "43", "3", "2", "1"]);
    fine(&mut a, p, 26, 4, &[".43", "433", "..2", "..22", "...1"]);
    a
}

fn field(wet: bool) -> Art {
    let p = if wet {
        palette([0x362D29, 0x40342D, 0x503E32, 0x5E4939, 0x6E5540, 0x826550, 0x906F56])
    } else {
        palette([0x513E31, 0x5D4736, 0x6B523F, 0x7C6046, 0x8B6E50, 0x9D7F5E, 0xB0946F])
    };
    // Broken ridges leave a distinct rake in silhouette at half size.
    let mut a = tile(&p, [
        "4443445544444344",
        "3333333443333333",
        "2223322222233322",
        "1111110011122111",
        "3444454444344443",
        "3333343333333433",
        "2222222332222222",
        "1100011111110011",
        "5544443344455444",
        "3433333333334333",
        "2222233322222232",
        "2111111110011112",
        "4445544443344444",
        "3334433333333443",
        "2222222332222222",
        "1110011111111101",
    ]);
    a.relief = 0.30;
    if wet {
        let water = palette([0x38302D, 0x453A35, 0x60534A, 0x786859, 0x8D8072, 0xA29683, 0xB4AB97])
            .map(|px| px.gloss(0.52));
        for (x, y) in [(12, 6), (4, 14), (26, 14), (18, 22), (6, 30)] {
            fine(&mut a, &water, x, y, &[".32110", "10000"]);
        }
    }
    a
}

fn drifts(ochre: bool) -> Art {
    // Broad, nearly flat tails and short, sharper leading edges. Vary
    // their pitch and spacing so the mirrored faces don't form chevrons.
    let p = if ochre {
        palette([0x724E3C, 0x825B43, 0x91694C, 0xA17855, 0xAE8761, 0xC09B73, 0xD5AE81])
    } else {
        palette([0x695746, 0x7D6953, 0x8F7C63, 0x9D8D70, 0xA9977A, 0xB8A787, 0xCFBE9D])
    }.map(|px| px.gloss(0.055));
    let mut a = tile(&p, [
        "3333333332233333",
        "3344333333333343",
        "3334444433333443",
        "3333344444333333",
        "3322223333333333",
        "3333222233332223",
        "4333333333222334",
        "4433333333333444",
        "3333333344444433",
        "2223333443333332",
        "3333333332222233",
        "3333333333332233",
        "3444333333333333",
        "3334444333344433",
        "3333333333443333",
        "3333222223333333",
    ]);
    a.relief = 0.11;
    fine(&mut a, &p, 4, 3, &["4444", "..45544", "....4444443", ".........443"]);
    fine(&mut a, &p, 16, 8, &["44443", ".33332", "22233"]);
    fine(&mut a, &p, 22, 14, &["......44", "..444543", "444333", "3322"]);
    fine(&mut a, &p, 12, 17, &[".....45", "..44543", "44333", "332"]);
    fine(&mut a, &p, 6, 25, &["4444", "..554444", "....43333"]);
    if ochre {
        // Heavy grains accumulate together in wind shadows.
        fine(&mut a, &p, 2, 18, &[".32", "21.22", ".2"]);
        fine(&mut a, &p, 21, 20, &[".32", "2212"]);
        fine(&mut a, &p, 24, 4, &["..2", "22"]);
    } else {
        // A turned shell and two fragments.
        fine(&mut a, &p, 10, 15, &[".55", "654", ".21"]);
        fine(&mut a, &p, 23, 25, &[".54", "32"]);
        fine(&mut a, &p, 20, 2, &["54", ".3"]);
    }
    a
}

fn snow(side: bool) -> Art {
    // Blue in compression, warm white at the top. Leave headroom for sun.
    let p = palette([0x667987, 0x768996, 0x8293A1, 0x8FA0AB, 0x9EADB5, 0xABBBBF, 0xC3D0D0])
        .map(|px| px.gloss(0.09));
    if side {
        let mut a = loam();
        stamp(&mut a, &palette([0x56493F; 7]), 0, 4, &["000000000..00000", "..000......000.."]);
        stamp(&mut a, &p, 0, 0, &[
            "4455555444444554",
            "4444554444455554",
            "3334444433444433",
            "2233443212234432",
            "1.12221...122221",
            "...11......111..",
        ]);
        return a;
    }
    let mut a = tile(&p, [
        "4444433333444444",
        "4555444444444444",
        "5555554444444334",
        "4444444444333344",
        "3333444333333443",
        "3344443333444443",
        "4444444444555544",
        "4444555555554444",
        "4455544455555544",
        "4444444444444555",
        "4444333344444444",
        "4433333333444444",
        "3333444433333333",
        "3444444444433333",
        "4444555544444444",
        "4444444433444444",
    ]);
    a.relief = 0.09;
    fine(&mut a, &p, 14, 8, &["...33", "3322", "433"]);
    fine(&mut a, &p, 11, 25, &["...55", "5665", "554"]);
    a
}

fn ice(clear: bool) -> Art {
    let p = if clear {
        palette([0x718D96, 0x849FA9, 0x97B4BE, 0xA0BCC3, 0xA9C3C9, 0xB6CFD3, 0xCADCDD])
            .map(|px| px.alpha(0.70 + px.h * 0.3).gloss(0.74))
    } else {
        palette([0x35586B, 0x476E80, 0x537E8E, 0x618C9B, 0x739AA5, 0x8AB1BA, 0xAECFCF])
            .map(|px| px.gloss(0.58))
    };
    // Rounded pockets under the surface. Keep their edges as broken
    // arcs so they do not chain into stripes across a frozen lake.
    let mut a = tile(&p, [
        "3333222233333443",
        "4333333222333444",
        "4433333333333334",
        "3334443333333333",
        "3333444333322233",
        "2233344333222222",
        "2223333333332222",
        "3333333334333323",
        "3333223344433333",
        "4332223334444334",
        "4332223333344334",
        "3332233333333333",
        "3333333332223333",
        "3344333322223333",
        "3344333322233333",
        "3333322333333433",
    ]);
    a.relief = 0.065;
    if clear {
        // Slender splits in the crust and two trapped air bubbles.
        fine(&mut a, &p, 2, 4, &[
            "...........44", ".........445", "........45", ".....4455",
            "....43", "....4", "..44", "44",
        ]);
        fine(&mut a, &p, 15, 17, &[".......44", "....4454", "..454", "34", "4"]);
        fine(&mut a, &p, 24, 10, &[".54", "53", "3"]);
        fine(&mut a, &p, 12, 24, &["44..5", "3"]);
        fine(&mut a, &p, 18, 27, &["...2", "..22", "222"]);
    } else {
        // A sliver of air just under a fracture. Let both ends dissolve
        // into the blue instead of outlining the full length of the split.
        fine(&mut a, &p, 3, 5, &[
            "......................22",
            "....................224",
            "...................2144",
            "...............2221145",
            "............22114444",
            "..........2214554.22",
            "..........145......22",
            ".........214.........2",
            "......22214",
            "....221144",
            ".222144",
            "2344",
        ]);
        fine(&mut a, &p, 13, 21, &["44", ".4554", "..2444", "...224444", ".....224", ".......23"]);
        fine(&mut a, &p, 26, 19, &[".44", "443", "23"]);
        fine(&mut a, &p, 1, 23, &[".44", "443", ".3", "...44", "...3"]);
    }
    a
}

fn salt() -> Art {
    // Mineral rims build up around flat pans. Interrupt them where the
    // crust has crumbled so a salt flat does not read as paving stones.
    let p = palette([0x685F5A, 0x796E68, 0x897F78, 0x998F85, 0xA89E93, 0xB8AEA5, 0xC9C1BA])
        .map(|px| px.gloss(0.20));
    let mut a = tile(&p, [
        "3333443333334433",
        "3334433333333443",
        "3345333333333354",
        "4435222333333344",
        "3334532223333443",
        "3333444333455433",
        "3333333444443333",
        "3333333443233333",
        "4333334433223333",
        "3333354322223334",
        "2233443333333334",
        "2345533333333343",
        "4443443333333344",
        "4333243333333444",
        "3333344333344433",
        "3333343333334333",
    ]);
    fine(&mut a, &p, 19, 10, &["..54", "553", "43"]);
    fine(&mut a, &p, 6, 20, &["..45", "554", "32"]);
    a
}

fn clay() -> Art {
    // Compact alluvial layers, with flattened pools of cooler grey silt.
    let p = palette([0x706159, 0x836E64, 0x947D71, 0xA58E7F, 0xB39D8D, 0xC4AF9D, 0xD2BEA9])
        .map(|px| px.gloss(0.18));
    let mut a = tile(&p, [
        "3334444433333333",
        "3333333333333333",
        "3333322222233333",
        "4422222222233444",
        "4444433333444444",
        "3334444444433333",
        "3333333333332222",
        "2223333333222222",
        "2222222333333332",
        "3333333334444443",
        "3333344444444333",
        "3344444333333333",
        "3333333333222333",
        "3333322222222333",
        "3333333333333333",
        "4444433333333444",
    ]);
    a.relief = 0.11;
    let silt = palette([0x7C6960, 0x8B7770, 0x928079, 0xA3948D, 0xACA098, 0xBBB1A6, 0xC8BFB3]);
    fine(&mut a, &silt, 9, 7, &["11222233", "..33334444"]);
    fine(&mut a, &silt, 20, 15, &["...222211", "33333332"]);
    fine(&mut a, &p, 4, 22, &["....555443", "44444433"]);
    a
}

fn mud() -> Art {
    let mut p = palette([0x3D352E, 0x453A31, 0x504438, 0x5F4F40, 0x6E5B49, 0x816D55, 0x937E67]);
    p[0].gloss = 0.52;
    p[1].gloss = 0.42;
    let mut a = tile(&p, [
        "2333322222333332",
        "3443221112333443",
        "3432100001233343",
        "3322100011233333",
        "3322221122333222",
        "4333333333322112",
        "4433444333210001",
        "3333443332210011",
        "3322333322221123",
        "2211222333333333",
        "2100012333444332",
        "2210112333333322",
        "3222223332222223",
        "3333333321101123",
        "3334433321111233",
        "2233333222223332",
    ]);
    // Small reflections sit below the banks. Gloss carries the highlight
    // instead of a hard white line printed on top of a dry-looking bump.
    let film = palette([0x413931, 0x504840, 0x5B5147, 0x6F6358, 0x7B7061, 0x94826E, 0xA4927A])
        .map(|px| Px { h: 0.13, ..px.gloss(0.51) });
    fine(&mut a, &film, 9, 5, &[".232210", "1000"]);
    fine(&mut a, &film, 24, 13, &[".221", "10"]);
    fine(&mut a, &film, 5, 21, &["3210"]);
    a
}

fn scree() -> Art {
    // Angular fallen stone. The larger chips overlap the smaller gravel.
    let p = palette([0x514F49, 0x5F5E58, 0x6F6D65, 0x807E76, 0x918E84, 0xA29F93, 0xB2B0A3]);
    let mut a = tile(&p, [
        "3333222233322233",
        "3332211233333322",
        "2333212332233322",
        "3333333322222233",
        "2233222223344333",
        "1223322333333321",
        "2133433332222222",
        "2233332222112332",
        "3332212233333333",
        "4322222333332223",
        "3332233322233212",
        "2223332211233322",
        "1223322222233332",
        "2233333332222233",
        "3332234433322233",
        "3222223333212233",
    ]);
    a.relief = 0.22;
    let warm = palette([0x56493F, 0x63564B, 0x756657, 0x877967, 0x998D7A, 0xAFA28C, 0xBAAE9B]);
    let shard = &["...54", ".5444", "44333", ".3321", "..21"];
    let boulder = &["..5544", ".544443", "44433332", "43333321", "3322221", ".2111"];
    let chip = &[".44", "432", ".21"];
    fine(&mut a, &p, 5, 2, boulder);
    fine(&mut a, &p, 17, 30, shard);
    fine(&mut a, &p, 26, 4, &["...4", "5543", "43332", "..221"]);
    fine(&mut a, &warm, 15, 6, chip);
    fine(&mut a, &p, 8, 10, &["54", "443", "332", "21"]);
    fine(&mut a, &p, 31, 11, chip);
    fine(&mut a, &warm, 3, 17, shard);
    fine(&mut a, &p, 15, 12, boulder);
    fine(&mut a, &p, 24, 14, chip);
    fine(&mut a, &p, 24, 21, &[".554", "44433", "433322", "332211", ".21"]);
    fine(&mut a, &p, 14, 21, shard);
    fine(&mut a, &p, 6, 24, &[".544", "54443", "443332", ".3321", "..21"]);
    fine(&mut a, &warm, 20, 26, chip);
    a
}
