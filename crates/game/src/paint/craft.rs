//! Worked surfaces. The main silhouettes are drawn on a 16-square grid.
//! Mortar, end grain, cut edges and other thin details use half steps.

use super::brush::{Art, Px, hex};
use fellspar_core::tex::Tex;

mod courts;
mod finishes;
mod gramophone;
mod joinery;
mod materials;
mod resonance;
mod stone;
mod waystone;
mod workshop;

pub fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        Rubble => stone::rubble(),
        FellBrick | DarkBrick | ChalkBrick | OchreBrick | BasaltBrick | CinderBrick | MossyBrick | KilnSide => stone::bricks(t),
        FellTile => stone::tiles(),
        FellCarved => stone::carved(),
        BasaltPillar => stone::pillar(),
        BasaltPillarEnd => stone::capital(),
        MarbleTile | MarblePolished => stone::marble(t == MarbleTile),

        LimePlaster => detail(finishes::plaster),
        ClayRoof => detail(finishes::pantiles),
        SlateShingle => detail(finishes::slate),
        RiverPaving => detail(finishes::paving),
        SunbellMosaic => detail(finishes::mosaic),
        LatticeGlass => detail(finishes::glass),
        TimberFrame => detail(joinery::frame),
        Joinery => detail(joinery::panel),
        BoundBeam => detail(joinery::beam),
        BeamAcross => detail(|x, y| joinery::beam(y, x)),
        BeamEnd => detail(joinery::end_grain),
        Parquet => detail(joinery::parquet),
        WovenRushes => detail(joinery::rushes),
        Wicklight => detail(joinery::wicklight),
        Bookshelf => detail(joinery::books),
        AzureTile => detail(finishes::azure_tile),
        RoseBrick => detail(finishes::rose_brick),
        Bell | Reliquary | ThornCrest | GlassCrest | ChimeCrest | BloomCrest | SunCrest | StormCrest | MoonCrest | KilnCrest |
        NoteAmber | NoteCyan | NoteRose | NoteGreen | StarDark | StarLit => detail(|x, y| courts::face(t, x, y)),

        LanternPlank | DuskPlank | CinderPlank | RimePlank | FenPlank => materials::planks(t),
        Glass => materials::glass(0xB6E9F0, 0x5790AA, 0.10),
        GlassAmber => materials::glass(0xF5A331, 0xB35619, 0.50),
        GlassTeal => materials::glass(0x1AB4AD, 0x156182, 0.50),
        GlassRose => materials::glass(0xEC6896, 0x963D72, 0.50),
        Thatch => materials::thatch(),
        CopperPlate | CopperPatina | IronPlate | SunmetalPlate | StarsteelPlate => materials::plate(t),
        FeltWhite => materials::felt(0xEEE9DC),
        FeltGrey => materials::felt(0x9698A5),
        FeltInk => materials::felt(0x323346),
        FeltRed => materials::felt(0xC44349),
        FeltOchre => materials::felt(0xE39B3F),
        FeltMoss => materials::felt(0x789641),
        FeltTeal => materials::felt(0x31998F),
        FeltIndigo => materials::felt(0x5555AC),

        BenchTop => workshop::bench_top(),
        BenchSide => workshop::bench_side(),
        KilnTop => workshop::kiln_top(),
        KilnFront | KilnFrontLit => workshop::kiln_front(t == KilnFrontLit),
        AnvilTop | AnvilSide => workshop::anvil(t == AnvilTop),
        CofferSide | CofferFront | CofferTop => workshop::coffer(t),
        BedrollTop | BedrollSide => workshop::bedroll(t == BedrollTop),
        LoomSide => workshop::loom(),
        WickBody => workshop::wick(),
        LanternWarm => workshop::lantern(0xD94B1A, 0xFFAE32, 0xFFF4BB),
        LanternCyan => workshop::lantern(0x1957A2, 0x29CAE8, 0xDCFFFF),
        LanternRose => workshop::lantern(0x962A63, 0xFF5799, 0xFFEBDE),
        LanternGreen => workshop::lantern(0x167353, 0x7CE755, 0xF0FFCA),
        LanternCap => workshop::cap(),
        DoorLantern | DoorIron | HatchWood => workshop::door(t),
        Ladder => workshop::ladder(),

        WaystoneBase => waystone::base(),
        WaystoneRune => waystone::rune(),
        WaystoneCrown => waystone::crown(),
        FilamentOff | FilamentOn => resonance::filament(t == FilamentOn),
        CellTop => resonance::cell(),
        SwitchBase | SwitchArm | Treadle => resonance::switch(t),
        LampOff | LampOn => resonance::lamp(t == LampOn),
        LogicTop | LogicTopOn | EchoTop | EchoTopOn => resonance::circuit(t),
        LogicSide => resonance::rim(),
        PusherSide | PusherFace | PusherBack => resonance::pusher(t),
        ChimeSide => resonance::chime(),
        GramophoneCase | GramophoneFront | GramophoneDeck | GramophoneBrass | GramophoneMouth |
        GramophoneEdge | GramophoneDisc | GramophoneDiscEast | GramophoneDiscNorth | GramophoneDiscWest |
        GramophoneArm | GramophonePickup | GramophoneGrip | GramophoneFlute => detail(|x, y| gramophone::face(t, x, y)),
        Crack0 | Crack1 | Crack2 | Crack3 | Crack4 | Crack5 | Crack6 | Crack7 => crack(t as u8 - Crack0 as u8),
        _ => return None,
    })
}

fn tile(f: impl Fn(i32, i32) -> Px) -> Art {
    Art::fill(0.30, |u, v| f((u * 16.0) as i32, (v * 16.0) as i32))
}

fn detail(f: impl Fn(i32, i32) -> Px) -> Art {
    Art::fill(0.26, |u, v| f((u * 32.0) as i32, (v * 32.0) as i32))
}

fn edge(x: i32) -> i32 {
    x.min(15 - x)
}

// Keep pigment separate from depth. A bright cut can be below the face,
// and a dark rivet or weathered patch can stand proud of it.
fn finish(c: u32, height: f32, gloss: f32) -> Px {
    Px::new(hex(c), height).gloss(gloss)
}

fn ink(c: u32) -> Px {
    finish(c, 0.44, 0.12)
}

fn recess(c: u32) -> Px {
    finish(c, 0.22, 0.12)
}

fn metal(c: u32) -> Px {
    finish(c, 0.58, 0.63)
}

// Shared hardware on the workshop, waystone mounts and resonance machines.
const IRON: [u32; 6] = [0x20202F, 0x353544, 0x515466, 0x798398, 0xB1BFCA, 0xEDF1E4];
const BRASS: [u32; 6] = [0x502C2A, 0x854031, 0xBB6936, 0xEBA044, 0xFFDA74, 0xFFF5BD];
const OAK: [u32; 6] = [0x482328, 0x71372B, 0xA15530, 0xC87D3E, 0xEBA851, 0xFFD58A];

/// A pair of lit facets and a dark foot on a two-pixel fastener.
fn stud(p: &[u32; 6], x: i32, y: i32) -> Px {
    let i = (x % 2 + 2 * (y % 2)) as usize;
    finish(p[[5, 4, 3, 1][i]], [0.65, 0.63, 0.63, 0.53][i], 0.71)
}

/// Each digit marks the first stage of a fracture. The broken lip is only a
/// half step wide so that the dark branching silhouette stays legible.
fn crack(stage: u8) -> Art {
    const BREAKS: [&[u8; 16]; 16] = [
        b".....7......7...",
        b".....6..7...6..7",
        b".76...5.6..5..6.",
        b"...5..4.5.4.55..",
        b"...4..344.3....7",
        b"...3...2.2....6.",
        b"75432..11...45..",
        b".....10.0123..67",
        b"....2.00...3....",
        b"..43.2..1...4...",
        b"65..3....2..45..",
        b"...4.4..433...6.",
        b"..5..5.5...4...7",
        b".6..6.6...5.56..",
        b".7..7.7...6..7..",
        b".........7......",
    ];
    let open = |x: i32, y: i32| {
        (0..32).contains(&x) && (0..32).contains(&y) && (b'0'..=b'0' + stage).contains(&BREAKS[(y / 2) as usize][(x / 2) as usize])
    };
    let mut art = detail(|x, y| {
        if open(x, y) {
            recess(0x100E1C).alpha(0.89)
        } else if open(x, y - 1) || open(x - 1, y) {
            ink(0x988D81).alpha(0.55)
        } else {
            ink(0x100E1C).alpha(0.0)
        }
    });
    art.relief = 0.0;
    art
}

#[cfg(test)]
mod tests {
    use super::super::{bake, brush::SIZE};
    use super::*;
    use Tex::*;

    #[test]
    fn cutouts_and_glazing_keep_their_alpha() {
        for t in [Ladder, DoorIron] {
            let a = paint(t).unwrap().alpha;
            assert!(a.contains(&0.0) && a.contains(&1.0), "{t:?}");
        }
        for t in [Glass, GlassAmber, GlassTeal, GlassRose, LatticeGlass] {
            let a = paint(t).unwrap().alpha;
            assert!(a.iter().all(|&v| v > 0.0 && v < 1.0), "{t:?}");
        }
    }

    #[test]
    fn house_finishes_have_distinct_layers_and_materials() {
        // Quads and actors both store texture layers in ten bits.
        assert!(super::super::layer_count() <= 1024);
        let mut images = std::collections::HashSet::new();
        for &t in Tex::ALL[LimePlaster as usize..=Bookshelf as usize].iter().chain(&[AzureTile, RoseBrick]) {
            let a = paint(t).unwrap();
            assert!(images.insert(a.bake().0), "duplicate {t:?}");
            if t != LatticeGlass {
                assert!(a.alpha.iter().all(|&v| v == 1.0), "hole in {t:?}");
            }
            assert_eq!(a.glow.iter().any(|&v| v > 0.0), t == Wicklight, "{t:?}");
        }
        let light = paint(Wicklight).unwrap();
        assert!(light.glow[SIZE / 2 * SIZE + SIZE / 2] > 0.9);
        assert!(light.glow[..SIZE].iter().all(|&v| v == 0.0));
        let glass = paint(LatticeGlass).unwrap();
        assert!(glass.alpha.iter().any(|&v| v < 0.3) && glass.alpha.iter().any(|&v| v > 0.9));
    }

    #[test]
    fn powered_surfaces_light_up() {
        for (off, on) in
            [(KilnFront, KilnFrontLit), (FilamentOff, FilamentOn), (LampOff, LampOn), (LogicTop, LogicTopOn), (EchoTop, EchoTopOn)]
        {
            let (a, b) = (paint(off).unwrap(), paint(on).unwrap());
            assert!(a.glow.iter().all(|&g| g == 0.0), "{off:?}");
            assert!(b.glow.iter().any(|&g| g > 0.5), "{on:?}");
            assert!(a.height == b.height && a.gloss == b.gloss && a.alpha == b.alpha, "{on:?} changed surface geometry");
        }
    }

    #[test]
    fn cinder_light_stays_inside_mortar() {
        let hot = paint(CinderBrick).unwrap();
        let cold = paint(FellBrick).unwrap();
        for (i, &glow) in hot.glow.iter().enumerate() {
            assert_eq!(glow > 0.0, cold.height[i] < 0.20, "joint at {},{}", i % SIZE, i / SIZE);
        }
    }

    #[test]
    fn plate_rivets_stand_above_the_face_and_sockets_sink_below_it() {
        for t in [CopperPlate, CopperPatina, IronPlate, SunmetalPlate, StarsteelPlate] {
            let a = paint(t).unwrap();
            let h = |x, y| a.height[y * SIZE + x];
            for x in [4usize, 26] {
                for y in [4usize, 26] {
                    assert!(h(x, y) > h(16, 16) && h(16, 16) > h(x, y - 1), "{t:?} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn building_faces_have_interior_relief_and_keep_contrast_at_eight_pixels() {
        let existing = [
            LanternPlank, DuskPlank, FellBrick, ChalkBrick, BasaltBrick, BasaltPillar, BasaltPillarEnd,
            CopperPatina, IronPlate, AzureTile, RoseBrick,
        ];
        let houses = &Tex::ALL[LimePlaster as usize..=Bookshelf as usize];
        for &t in existing.iter().chain(houses) {
            let a = paint(t).unwrap();
            let layer = bake(&a);
            // Exclude the perimeter. A flat face with a raised frame still
            // needs to fail, even though its outer normals vary strongly.
            let mut sloped = 0;
            for y in 4..SIZE - 4 {
                for x in 4..SIZE - 4 {
                    let i = (y * SIZE + x) * 4;
                    if layer.surface[0][i..i + 2].iter().any(|&n| n.abs_diff(128) > 3) {
                        sloped += 1;
                    }
                }
            }
            assert!(sloped > (SIZE - 8).pow(2) / 5, "{t:?} is flat inside the rim");
            let mip = &layer.color[2];
            assert_eq!(mip.len(), 8 * 8 * 4);
            let brightness = mip.as_chunks::<4>().0.iter().map(|p| (p[0] as u16 + p[1] as u16 + p[2] as u16) / 3);
            assert!(brightness.clone().max().unwrap() - brightness.min().unwrap() > 20, "{t:?} lost its larger forms");
        }
    }

    #[test]
    fn waystone_light_crosses_the_joint_and_reaches_the_crown() {
        let rune = paint(WaystoneRune).unwrap();
        let crown = paint(WaystoneCrown).unwrap();
        // The shared rune wraps from its bottom edge to its top edge.
        for x in [SIZE / 2 - 1, SIZE / 2] {
            assert!(rune.glow[x] > 0.5);
            assert_eq!(rune.glow[x], rune.glow[SIZE * (SIZE - 1) + x]);
        }
        // The narrow crown's exposed face should retain both a luminous
        // core and darker facets after the model crops the texture.
        for row in crown.glow.as_chunks::<SIZE>().0.iter().take(SIZE / 4) {
            let face = &row[3 * SIZE / 8..5 * SIZE / 8];
            assert!(face.iter().any(|&v| v > 0.75));
            assert!(face.iter().any(|&v| v > 0.0 && v < 0.3));
        }
    }

    #[test]
    fn mining_only_extends_existing_fractures() {
        let mut previous = Vec::new();
        let visible = |alpha: &[f32]| alpha.iter().filter(|&&v| v > 0.42).count();
        for &t in &Tex::ALL[Crack0 as usize..=Crack7 as usize] {
            let a = paint(t).unwrap().alpha;
            assert!(previous.iter().zip(&a).all(|(old, new)| old <= new), "{t:?}");
            assert!(visible(&a) > visible(&previous), "{t:?}");
            assert!(a.contains(&0.0));
            previous = a;
        }
    }
}
