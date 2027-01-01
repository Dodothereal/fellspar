//! An offline field guide generated from the same baked layers used in play.
//! The groups double as the scope of the art checks in review.rs.

use super::{Tex, brush::SIZE, items, layer_count, paint_all};
use fellspar_core::item::{FIRST_ITEM, item};
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Ground, Bank, Canopy, Cover, Timber, Masonry, Fabric, Glass, Metal, Furniture,
    Accent, Seam, Signal, Device, Overlay, Icon, Skin, Water, Diagnostic,
}

// Choose a visual role for each new face. Never let a new terrain block
// inherit the higher colour and edge budget of a small focal point.
pub(super) fn family(t: Tex) -> Family {
    use Tex::*;
    match t {
        Missing => Family::Diagnostic,
        Water => Family::Water,
        Fellstone | Darkfell | Chalk | Ochrestone | Basalt | Marble | Cinderrock | Loam
        | SunSward | DuskSward | EmberSward | MireSward | TealSward | Sand | OchreSand | Salt
        | Scree | Clay | Mud | Snow | Ice | DeepIce | HeatherSward | SageSward | RoseSward
        | MossSward | AmberSward | AshSward | Rosestone | Verdigris | Pumice | Shale
        | Travertine | Jasper => Family::Ground,
        SunSwardSide | DuskSwardSide | EmberSwardSide | MireSwardSide | TealSwardSide
        | SnowSide | HeatherSwardSide | SageSwardSide | RoseSwardSide | MossSwardSide
        | AmberSwardSide | AshSwardSide => Family::Bank,
        LanternLeaf | DuskLeaf | CinderLeaf | RimeLeaf | FenLeaf | BlossomLeaf | GoldLeaf
        | WillowLeaf | SilverLeaf | PlumLeaf => Family::Canopy,
        SunGrass | DuskGrass | EmberGrass | TealGrass | FrostTuft | Reed | CaveFern | DryShrub
        | SeaRibbon | Mirepad | HangingVine | Agave | TilledTop | TilledWet | Barley0 | Barley1
        | Barley2 | Barley3 | Emberroot0 | Emberroot1 | Emberroot2 | Emberroot3 | Bluebean0
        | Bluebean1 | Bluebean2 | Bluebean3 => Family::Cover,
        LanternBark | LanternRing | LanternPlank | DuskBark | DuskRing | DuskPlank | CinderBark
        | CinderRing | CinderPlank | RimeBark | RimeRing | RimePlank | FenBark | FenRing | FenPlank
        | Joinery | BoundBeam | BeamAcross | BeamEnd | Parquet => Family::Timber,
        Rubble | FellBrick | FellTile | FellCarved | DarkBrick | ChalkBrick | OchreBrick | BasaltBrick
        | BasaltPillar | BasaltPillarEnd | MarblePolished | MossyBrick | CinderBrick | LimePlaster
        | ClayRoof | SlateShingle | RiverPaving | RoseBrick => Family::Masonry,
        FeltWhite | FeltGrey | FeltInk | FeltRed | FeltOchre | FeltMoss | FeltTeal | FeltIndigo
        | WovenRushes | Thatch => Family::Fabric,
        Glass | GlassAmber | GlassTeal | GlassRose | LatticeGlass => Family::Glass,
        CopperPlate | CopperPatina | IronPlate | StarsteelPlate | SunmetalPlate => Family::Metal,
        BenchTop | BenchSide | KilnSide | KilnFront | KilnTop | AnvilTop | AnvilSide | CofferTop
        | CofferSide | CofferFront | BedrollTop | BedrollSide | LoomSide | DoorLantern | DoorIron
        | Ladder | HatchWood | Bookshelf | TimberFrame | LanternCap | WaystoneBase => Family::Furniture,
        Underbone | Glowmoss | GlowmossSide | LumenStem | LumenCap | LumenGill | CrystalCyan
        | CrystalRose | Sunbell | Duskbell | EmberPoppy | Skyflax | Moonthistle | Glowcap | FanCoral
        | Brambleberry | CrystalSprig | Heather | Fireweed | CottonGrass | Starflower | SunbellMosaic
        | MarbleTile | AzureTile => Family::Accent,
        CoalSeam | CopperSeam | IronSeam | FellsparSeam | SunmetalSeam | StarsteelSeam => Family::Seam,
        Emberflow | KilnFrontLit | WickBody | LanternWarm | LanternCyan | LanternRose | LanternGreen
        | WaystoneRune | WaystoneCrown | FilamentOn | LampOn | LogicTopOn | EchoTopOn | Wicklight
        | ThornCrest | GlassCrest | ChimeCrest | BloomCrest | SunCrest | StormCrest | NoteAmber
        | NoteCyan | NoteRose | NoteGreen | StarLit | MoonCrest | KilnCrest => Family::Signal,
        FilamentOff | CellTop | SwitchBase | SwitchArm | Treadle | LampOff | LogicTop | LogicSide
        | PusherSide | PusherFace | PusherBack | ChimeSide | EchoTop | Bell | Reliquary | StarDark
        | GramophoneCase | GramophoneFront | GramophoneDeck | GramophoneBrass | GramophoneMouth
        | GramophoneEdge | GramophoneDisc | GramophoneDiscEast | GramophoneDiscNorth | GramophoneDiscWest
        | GramophoneArm | GramophonePickup | GramophoneGrip | GramophoneFlute => Family::Device,
        Crack0 | Crack1 | Crack2 | Crack3 | Crack4 | Crack5 | Crack6 | Crack7 => Family::Overlay,
    }
}

fn label(index: usize) -> (String, Family) {
    if let Some(&t) = Tex::ALL.get(index) {
        (t.name().to_owned(), family(t))
    } else if index < Tex::COUNT + items::count() {
        (item(FIRST_ITEM + (index - Tex::COUNT) as u16).name.clone(), Family::Icon)
    } else {
        let skin = items::Skin::ALL[index - Tex::COUNT - items::count()];
        (format!("{skin:?}"), Family::Skin)
    }
}

/// Place all mip levels end to end. Store coverage and glow separately
/// so browser alpha premultiplication cannot erase the underlying maps.
pub fn write(path: &str) -> std::io::Result<()> {
    const COLS: usize = 8;
    const STRIP: usize = 2 * SIZE;
    let width = COLS * STRIP * 3;
    let height = layer_count().div_ceil(COLS) * SIZE;
    let mut atlas = vec![0u8; width * height * 3];
    let mut labels = Vec::new();
    for (i, layer) in paint_all().into_iter().enumerate() {
        let (name, family) = label(i);
        // A player may know "Meadow Grass" without knowing "SunGrass".
        // Include the block registry's face names as search aliases.
        let mut blocks = Vec::new();
        if let Some(t) = Tex::ALL.get(i) {
            for block in &fellspar_core::block::reg().defs {
                if !block.hidden && block.tex.contains(t) {
                    blocks.push(block.name.as_str());
                }
            }
        }
        labels.push((name, format!("{family:?}"), blocks));
        let mut left = i % COLS * STRIP * 3;
        let top = i / COLS * SIZE;
        for (mip, (color, surface)) in layer.color.iter().zip(&layer.surface).enumerate() {
            let side = SIZE >> mip;
            for k in 0..side * side {
                let at = ((top + k / side) * width + left + k % side) * 3;
                let data = &mut atlas[at..];
                data[..3].copy_from_slice(&color[k * 4..k * 4 + 3]);
                data[STRIP * 3..STRIP * 3 + 3].copy_from_slice(&surface[k * 4..k * 4 + 3]);
                data[STRIP * 6] = color[k * 4 + 3];
                data[STRIP * 6 + 1] = surface[k * 4 + 3];
            }
            left += side;
        }
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header()?.write_image_data(&atlas)?;
    let mut hex = String::with_capacity(png.len() * 2);
    for b in png {
        write!(hex, "{b:02x}").unwrap();
    }
    let meta = serde_json::json!({"size": SIZE, "columns": COLS, "layers": labels});
    let html = include_str!("book.html")
        .replace("%%ATLAS%%", &hex)
        .replace("%%META%%", &meta.to_string().replace('<', "\\u003c"));
    std::fs::write(path, html)
}
