//! Block registry.
//!
//! A block in the world is a [`State`]: ten bits of block id and six bits of
//! per-block metadata (facing, growth, fluid level and so on). Every block the
//! terrain generator emits has an id below 256 and zero metadata, so untouched
//! terrain is stored as one byte per voxel with no palette to decode.

use crate::tex::Tex;
use std::sync::LazyLock;

mod gramophone;

pub type State = u16;
pub const ID_BITS: u16 = 10;
pub const ID_MASK: u16 = (1 << ID_BITS) - 1;
pub const MAX_BLOCKS: usize = 1 << ID_BITS;

#[inline(always)]
pub const fn id_of(s: State) -> u16 {
    s & ID_MASK
}
#[inline(always)]
pub const fn meta_of(s: State) -> u16 {
    s >> ID_BITS
}
#[inline(always)]
pub const fn with_meta(id: u16, meta: u16) -> State {
    (id & ID_MASK) | (meta << ID_BITS)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Air,
    /// Opaque full cube.
    Cube,
    /// Full cube with holes: light passes, faces between identical blocks are dropped.
    Leaves,
    /// Alpha-blended full cube.
    Glass,
    Fluid,
    /// Two crossed upright quads.
    Cross,
    /// One horizontal quad just above the floor.
    Pad,
    Slab,
    Stair,
    Fence,
    Model(Model),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Model {
    SnowCover,
    Wick,
    Lantern,
    Door,
    Hatch,
    Ladder,
    Coffer,
    Bench,
    Anvil,
    Bedroll,
    WaystoneBase,
    WaystoneTop,
    Treadle,
    Switch,
    Button,
    Filament,
    Logic,
    PusherHead,
    Cell,
    Bell,
    Reliquary,
    Gramophone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tool {
    None,
    Pick,
    Axe,
    Spade,
    Blade,
    Sickle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Sound {
    Stone,
    Soil,
    Sward,
    Sand,
    Wood,
    Leaf,
    Glass,
    Metal,
    Snow,
    Cloth,
    Crystal,
    Fluid,
}

#[derive(Clone, Debug)]
pub struct BlockDef {
    /// Stable identifier written to save files.
    pub key: String,
    pub name: String,
    pub shape: Shape,
    /// +X, -X, +Y, -Y, +Z, -Z
    pub tex: [Tex; 6],
    /// Light colour, 0..=15 per channel.
    pub emit: [u8; 3],
    /// How much light is lost entering this block, 15 blocks it entirely.
    pub absorb: u8,
    /// Seconds to break by hand. Negative means unbreakable.
    pub hardness: f32,
    pub tool: Tool,
    /// Minimum tool tier that yields a drop.
    pub tier: u8,
    pub sound: Sound,
    pub solid: bool,
    /// Can be overwritten by placing another block.
    pub replaceable: bool,
    /// Falls when unsupported.
    pub falls: bool,
    /// Must stand on a solid block.
    pub needs_floor: bool,
    /// Side textures rotate with metadata bits 0..=1.
    pub faces_player: bool,
    /// Log-like block whose axis is stored in metadata.
    pub axis: bool,
    pub climbable: bool,
    /// Base block for slabs, stairs and fences.
    pub base: u16,
    /// Hidden from the creative inventory.
    pub hidden: bool,
}

impl BlockDef {
    fn new(name: &str, shape: Shape, tex: Tex) -> Self {
        let opaque = matches!(shape, Shape::Cube);
        BlockDef {
            key: String::new(),
            name: name.into(),
            shape,
            tex: [tex; 6],
            emit: [0; 3],
            absorb: if opaque { 15 } else { 0 },
            hardness: 1.0,
            tool: Tool::None,
            tier: 0,
            sound: Sound::Stone,
            solid: !matches!(shape, Shape::Air | Shape::Fluid | Shape::Cross | Shape::Pad),
            replaceable: false,
            falls: false,
            needs_floor: false,
            faces_player: false,
            axis: false,
            climbable: false,
            base: 0,
            hidden: false,
        }
    }
    fn top(mut self, t: Tex) -> Self {
        self.tex[2] = t;
        self
    }
    fn bottom(mut self, t: Tex) -> Self {
        self.tex[3] = t;
        self
    }
    fn ends(self, t: Tex) -> Self {
        self.top(t).bottom(t)
    }
    /// Facing blocks keep their front on the +Z slot; see [`face_tex`].
    fn front(mut self, t: Tex) -> Self {
        self.tex[4] = t;
        self.faces_player = true;
        self
    }
    fn emit(mut self, r: u8, g: u8, b: u8) -> Self {
        self.emit = [r, g, b];
        self
    }
    fn absorb(mut self, a: u8) -> Self {
        self.absorb = a;
        self
    }
    fn hard(mut self, h: f32) -> Self {
        self.hardness = h;
        self
    }
    fn tool(mut self, t: Tool, tier: u8) -> Self {
        self.tool = t;
        self.tier = tier;
        self
    }
    fn sound(mut self, s: Sound) -> Self {
        self.sound = s;
        self
    }
    fn falls(mut self) -> Self {
        self.falls = true;
        self
    }
    fn passable(mut self) -> Self {
        self.solid = false;
        self
    }
    fn replaceable(mut self) -> Self {
        self.replaceable = true;
        self
    }
    fn floor(mut self) -> Self {
        self.needs_floor = true;
        self
    }
    fn axis(mut self) -> Self {
        self.axis = true;
        self
    }
    fn climb(mut self) -> Self {
        self.climbable = true;
        self
    }
    fn facing(mut self) -> Self {
        self.faces_player = true;
        self
    }
    fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }
}

fn rock(n: &str, t: Tex, h: f32, tier: u8) -> BlockDef {
    BlockDef::new(n, Shape::Cube, t).hard(h).tool(Tool::Pick, tier)
}
fn soil(n: &str, t: Tex, h: f32) -> BlockDef {
    BlockDef::new(n, Shape::Cube, t).hard(h).tool(Tool::Spade, 0).sound(Sound::Soil)
}
fn sward(n: &str, top: Tex, side: Tex) -> BlockDef {
    soil(n, side, 0.7).top(top).bottom(Tex::Loam).sound(Sound::Sward)
}
fn log(n: &str, bark: Tex, ring: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Cube, bark).ends(ring).hard(2.0).tool(Tool::Axe, 0).sound(Sound::Wood).axis()
}
fn wood(n: &str, t: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Cube, t).hard(1.8).tool(Tool::Axe, 0).sound(Sound::Wood)
}
fn leaf(n: &str, t: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Leaves, t).hard(0.25).tool(Tool::Sickle, 0).sound(Sound::Leaf).absorb(1)
}
fn plant(n: &str, t: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Cross, t).hard(0.0).tool(Tool::Sickle, 0).sound(Sound::Leaf).floor()
}
fn glass(n: &str, t: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Glass, t).hard(0.4).sound(Sound::Glass)
}
fn felt(n: &str, t: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Cube, t).hard(0.8).tool(Tool::Blade, 0).sound(Sound::Cloth)
}
fn metal(n: &str, t: Tex, h: f32, tier: u8) -> BlockDef {
    BlockDef::new(n, Shape::Cube, t).hard(h).tool(Tool::Pick, tier).sound(Sound::Metal)
}
fn model(n: &str, m: Model, t: Tex) -> BlockDef {
    BlockDef::new(n, Shape::Model(m), t)
}

macro_rules! blocks {
    ($group:ident, $first:literal; $($ID:ident => $def:expr),* $(,)?) => {
        mod $group {
            use super::*;
            #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
            #[repr(u16)]
            enum Index { $($ID),* }
            $(pub const $ID: u16 = $first + Index::$ID as u16;)*
            pub(super) fn defs() -> Vec<BlockDef> {
                vec![$({ let mut d: BlockDef = $def; d.key = stringify!($ID).to_ascii_lowercase(); d }),*]
            }
        }
    };
}

use Tex as T;

blocks! {
    original, 0;
    AIR => BlockDef::new("Air", Shape::Air, T::Missing).replaceable().hidden(),

    // Bedded rock
    FELLSTONE => rock("Fellstone", T::Fellstone, 2.2, 0),
    DARKFELL => rock("Darkfell", T::Darkfell, 3.4, 1),
    CHALK => rock("Chalk", T::Chalk, 1.5, 0),
    OCHRESTONE => rock("Ochrestone", T::Ochrestone, 1.6, 0),
    BASALT => rock("Basalt", T::Basalt, 2.8, 0),
    MARBLE => rock("Marble", T::Marble, 2.4, 0),
    UNDERBONE => rock("Underbone", T::Underbone, -1.0, 9),
    CINDERROCK => rock("Cinderrock", T::Cinderrock, 1.4, 0).emit(6, 2, 0),

    // Soils and loose ground
    LOAM => soil("Loam", T::Loam, 0.6),
    SUN_SWARD => sward("Sunmead Sward", T::SunSward, T::SunSwardSide),
    DUSK_SWARD => sward("Duskwood Sward", T::DuskSward, T::DuskSwardSide),
    EMBER_SWARD => sward("Emberfall Sward", T::EmberSward, T::EmberSwardSide),
    MIRE_SWARD => sward("Mire Sward", T::MireSward, T::MireSwardSide),
    TEAL_SWARD => sward("Highland Sward", T::TealSward, T::TealSwardSide),
    SNOW_SWARD => sward("Snowbound Loam", T::Snow, T::SnowSide).sound(Sound::Snow),
    SAND => soil("Sand", T::Sand, 0.6).sound(Sound::Sand).falls(),
    OCHRE_SAND => soil("Ochre Sand", T::OchreSand, 0.6).sound(Sound::Sand).falls(),
    SALT => soil("Saltpan", T::Salt, 0.9).sound(Sound::Sand),
    SCREE => soil("Scree", T::Scree, 0.7).sound(Sound::Soil).falls(),
    CLAY => soil("Clay", T::Clay, 0.7),
    MUD => soil("Mire Mud", T::Mud, 0.6),
    SNOW => soil("Packed Snow", T::Snow, 0.4).sound(Sound::Snow),
    ICE => BlockDef::new("Ice", Shape::Glass, T::Ice).hard(0.6).tool(Tool::Pick, 0).sound(Sound::Glass).absorb(1),
    DEEP_ICE => rock("Glacier Ice", T::DeepIce, 1.2, 0).sound(Sound::Glass),

    // Seams
    COAL_SEAM => rock("Coal Seam", T::CoalSeam, 2.6, 0),
    COPPER_SEAM => rock("Copper Seam", T::CopperSeam, 3.0, 1),
    IRON_SEAM => rock("Iron Seam", T::IronSeam, 3.4, 2),
    SUNMETAL_SEAM => rock("Sunmetal Seam", T::SunmetalSeam, 3.4, 3),
    FELLSPAR_SEAM => rock("Fellspar Seam", T::FellsparSeam, 4.0, 3).emit(3, 5, 8),
    STARSTEEL_SEAM => rock("Starsteel Seam", T::StarsteelSeam, 6.0, 4),

    // Growth in the deep
    GLOWMOSS => soil("Glowmoss", T::GlowmossSide, 0.7).top(T::Glowmoss).bottom(T::Darkfell).sound(Sound::Sward).emit(1, 5, 4),
    LUMEN_STEM => wood("Lumen Stem", T::LumenStem).hard(0.8),
    LUMEN_CAP => wood("Lumen Cap", T::LumenCap).bottom(T::LumenGill).hard(0.6).emit(4, 11, 12),
    CRYSTAL_CYAN => rock("Tidecrystal", T::CrystalCyan, 1.8, 1).sound(Sound::Crystal).emit(3, 9, 12),
    CRYSTAL_ROSE => rock("Rosecrystal", T::CrystalRose, 1.8, 1).sound(Sound::Crystal).emit(12, 4, 9),

    // Fluids. Metadata: 0 is a source, 1..=7 is distance from it, bit 3 is falling.
    WATER => BlockDef::new("Water", Shape::Fluid, T::Water).replaceable().absorb(1).hard(-1.0).sound(Sound::Fluid).hidden(),
    EMBERFLOW => BlockDef::new("Emberflow", Shape::Fluid, T::Emberflow).replaceable().emit(15, 7, 1).absorb(4).hard(-1.0).sound(Sound::Fluid).hidden(),

    // Timber
    LANTERN_LOG => log("Lanternwood Log", T::LanternBark, T::LanternRing),
    DUSK_LOG => log("Duskwood Log", T::DuskBark, T::DuskRing),
    CINDER_LOG => log("Cinderleaf Log", T::CinderBark, T::CinderRing),
    RIME_LOG => log("Rimepine Log", T::RimeBark, T::RimeRing),
    FEN_LOG => log("Fenroot Log", T::FenBark, T::FenRing),
    DUSK_ROOT => wood("Duskwood Root", T::DuskBark),
    FEN_ROOT => wood("Fenroot Root", T::FenBark),
    LANTERN_LEAF => leaf("Lanternwood Leaves", T::LanternLeaf),
    DUSK_LEAF => leaf("Duskwood Leaves", T::DuskLeaf),
    CINDER_LEAF => leaf("Cinderleaf Leaves", T::CinderLeaf),
    RIME_LEAF => leaf("Rimepine Needles", T::RimeLeaf),
    FEN_LEAF => leaf("Fenroot Leaves", T::FenLeaf),
    LANTERN_PLANK => wood("Lanternwood Planks", T::LanternPlank),
    DUSK_PLANK => wood("Duskwood Planks", T::DuskPlank),
    CINDER_PLANK => wood("Cinderleaf Planks", T::CinderPlank),
    RIME_PLANK => wood("Rimepine Planks", T::RimePlank),
    FEN_PLANK => wood("Fenroot Planks", T::FenPlank),

    // Small plants
    SUN_GRASS => plant("Meadow Grass", T::SunGrass).replaceable(),
    DUSK_GRASS => plant("Dusk Grass", T::DuskGrass).replaceable(),
    EMBER_GRASS => plant("Ember Grass", T::EmberGrass).replaceable(),
    TEAL_GRASS => plant("Highland Grass", T::TealGrass).replaceable(),
    FROST_TUFT => plant("Frost Tuft", T::FrostTuft).replaceable(),
    REED => plant("Reed", T::Reed),
    SUNBELL => plant("Sunbell", T::Sunbell),
    DUSKBELL => plant("Duskbell", T::Duskbell).emit(5, 3, 9),
    EMBER_POPPY => plant("Ember Poppy", T::EmberPoppy),
    SKYFLAX => plant("Skyflax", T::Skyflax),
    MOONTHISTLE => plant("Moonthistle", T::Moonthistle),
    GLOWCAP => plant("Glowcap", T::Glowcap).emit(2, 8, 7),
    CAVE_FERN => plant("Cave Fern", T::CaveFern).replaceable(),
    DRY_SHRUB => plant("Dry Shrub", T::DryShrub).replaceable(),
    SEA_RIBBON => plant("Sea Ribbon", T::SeaRibbon),
    FAN_CORAL => plant("Fan Coral", T::FanCoral).emit(4, 1, 3),
    MIREPAD => BlockDef::new("Mirepad", Shape::Pad, T::Mirepad).hard(0.0).sound(Sound::Leaf),
    HANGING_VINE => plant("Lumen Vine", T::HangingVine).emit(2, 6, 5).climb(),
    BRAMBLEBERRY => plant("Brambleberry Bush", T::Brambleberry).hard(0.3),
    CRYSTAL_SPRIG => plant("Crystal Sprig", T::CrystalSprig).emit(4, 8, 12).sound(Sound::Crystal),
    SNOW_COVER => model("Snow Cover", Model::SnowCover, T::Snow).hard(0.1).tool(Tool::Spade, 0).sound(Sound::Snow).passable().replaceable().floor(),

    // Worked stone
    RUBBLE => rock("Rubble", T::Rubble, 2.0, 0),
    FELL_BRICK => rock("Fellstone Brick", T::FellBrick, 2.4, 0),
    FELL_TILE => rock("Fellstone Tile", T::FellTile, 2.4, 0),
    FELL_CARVED => rock("Carved Fellstone", T::FellCarved, 2.4, 0),
    DARK_BRICK => rock("Darkfell Brick", T::DarkBrick, 3.4, 1),
    CHALK_BRICK => rock("Chalk Brick", T::ChalkBrick, 1.8, 0),
    OCHRE_BRICK => rock("Ochrestone Brick", T::OchreBrick, 1.8, 0),
    BASALT_BRICK => rock("Basalt Brick", T::BasaltBrick, 2.9, 0),
    BASALT_PILLAR => rock("Basalt Pillar", T::BasaltPillar, 2.9, 0).ends(T::BasaltPillarEnd).axis(),
    MARBLE_TILE => rock("Marble Tile", T::MarbleTile, 2.4, 0),
    MARBLE_POLISHED => rock("Polished Marble", T::MarblePolished, 2.4, 0),
    MOSSY_BRICK => rock("Mossgrown Brick", T::MossyBrick, 2.4, 0),
    CINDER_BRICK => rock("Cinder Brick", T::CinderBrick, 2.2, 0),

    // Worked material
    GLASS => glass("Glass", T::Glass),
    GLASS_AMBER => glass("Amber Glass", T::GlassAmber),
    GLASS_TEAL => glass("Teal Glass", T::GlassTeal),
    GLASS_ROSE => glass("Rose Glass", T::GlassRose),
    THATCH => BlockDef::new("Thatch", Shape::Cube, T::Thatch).hard(0.6).tool(Tool::Sickle, 0).sound(Sound::Sward),
    COPPER_PLATE => metal("Copper Plate", T::CopperPlate, 3.4, 1),
    COPPER_PATINA => metal("Weathered Copper", T::CopperPatina, 3.4, 1),
    IRON_PLATE => metal("Iron Plate", T::IronPlate, 4.4, 1),
    SUNMETAL_PLATE => metal("Sunmetal Plate", T::SunmetalPlate, 3.4, 2),
    STARSTEEL_PLATE => metal("Starsteel Plate", T::StarsteelPlate, 8.0, 3).emit(1, 1, 3),
    FELT_WHITE => felt("White Felt", T::FeltWhite),
    FELT_GREY => felt("Grey Felt", T::FeltGrey),
    FELT_INK => felt("Ink Felt", T::FeltInk),
    FELT_RED => felt("Red Felt", T::FeltRed),
    FELT_OCHRE => felt("Ochre Felt", T::FeltOchre),
    FELT_MOSS => felt("Moss Felt", T::FeltMoss),
    FELT_TEAL => felt("Teal Felt", T::FeltTeal),
    FELT_INDIGO => felt("Indigo Felt", T::FeltIndigo),

    // Furniture
    WORKBENCH => model("Workbench", Model::Bench, T::BenchSide).top(T::BenchTop).hard(1.8).tool(Tool::Axe, 0).sound(Sound::Wood),
    KILN => BlockDef::new("Kiln", Shape::Cube, T::KilnSide).ends(T::KilnTop).front(T::KilnFront).hard(2.6).tool(Tool::Pick, 0),
    KILN_LIT => BlockDef::new("Burning Kiln", Shape::Cube, T::KilnSide).ends(T::KilnTop).front(T::KilnFrontLit).hard(2.6).tool(Tool::Pick, 0).emit(13, 8, 3).hidden(),
    ANVIL => model("Anvil", Model::Anvil, T::AnvilSide).top(T::AnvilTop).hard(4.0).tool(Tool::Pick, 1).sound(Sound::Metal).facing(),
    LOOM => BlockDef::new("Loom", Shape::Cube, T::LoomSide).ends(T::LanternPlank).hard(1.6).tool(Tool::Axe, 0).sound(Sound::Wood),
    COFFER => model("Coffer", Model::Coffer, T::CofferSide).ends(T::CofferTop).front(T::CofferFront).hard(2.0).tool(Tool::Axe, 0).sound(Sound::Wood),
    BEDROLL => model("Bedroll", Model::Bedroll, T::BedrollSide).top(T::BedrollTop).hard(0.4).sound(Sound::Cloth).facing().floor(),
    WICK => model("Wick", Model::Wick, T::WickBody).hard(0.0).sound(Sound::Wood).passable().emit(14, 10, 5),
    LANTERN_WARM => model("Amber Lantern", Model::Lantern, T::LanternWarm).ends(T::LanternCap).hard(0.6).sound(Sound::Metal).emit(15, 11, 6),
    LANTERN_CYAN => model("Tide Lantern", Model::Lantern, T::LanternCyan).ends(T::LanternCap).hard(0.6).sound(Sound::Metal).emit(5, 13, 15),
    LANTERN_ROSE => model("Rose Lantern", Model::Lantern, T::LanternRose).ends(T::LanternCap).hard(0.6).sound(Sound::Metal).emit(15, 5, 10),
    LANTERN_GREEN => model("Fen Lantern", Model::Lantern, T::LanternGreen).ends(T::LanternCap).hard(0.6).sound(Sound::Metal).emit(6, 15, 6),
    DOOR => model("Timber Door", Model::Door, T::DoorLantern).hard(1.6).tool(Tool::Axe, 0).sound(Sound::Wood).facing(),
    DOOR_IRON => model("Iron Door", Model::Door, T::DoorIron).hard(4.0).tool(Tool::Pick, 1).sound(Sound::Metal).facing(),
    HATCH => model("Hatch", Model::Hatch, T::HatchWood).hard(1.4).tool(Tool::Axe, 0).sound(Sound::Wood).facing(),
    LADDER => model("Ladder", Model::Ladder, T::Ladder).hard(0.5).tool(Tool::Axe, 0).sound(Sound::Wood).passable().climb().facing(),
    WAYSTONE => model("Waystone", Model::WaystoneBase, T::WaystoneRune).ends(T::WaystoneBase).hard(5.0).tool(Tool::Pick, 1).emit(3, 8, 11),
    WAYSTONE_TOP => model("Waystone Crown", Model::WaystoneTop, T::WaystoneCrown).hard(5.0).tool(Tool::Pick, 1).emit(6, 12, 15).hidden(),

    // Farming. Metadata is growth, 0..=7.
    TILLED => soil("Tilled Loam", T::Loam, 0.6).top(T::TilledTop),
    TILLED_WET => soil("Watered Loam", T::Loam, 0.6).top(T::TilledWet).hidden(),
    BARLEY => plant("Gold Barley", T::Barley0).hidden(),
    EMBERROOT => plant("Emberroot", T::Emberroot0).hidden(),
    BLUEBEAN => plant("Bluebean", T::Bluebean0).hidden(),

    // Resonance. Metadata bit 0 is "ringing" unless noted.
    FILAMENT => model("Copper Filament", Model::Filament, T::FilamentOff).hard(0.0).passable().sound(Sound::Metal).floor(),
    CELL => model("Fellspar Cell", Model::Cell, T::CellTop).hard(0.8).sound(Sound::Crystal).emit(5, 9, 13),
    SWITCH => model("Switch", Model::Switch, T::SwitchBase).hard(0.4).passable().sound(Sound::Wood).floor(),
    BUTTON => model("Striker", Model::Button, T::SwitchArm).hard(0.4).passable().sound(Sound::Stone).floor(),
    TREADLE => model("Treadle", Model::Treadle, T::Treadle).hard(0.5).passable().sound(Sound::Stone).floor(),
    LAMP => BlockDef::new("Resonant Lamp", Shape::Cube, T::LampOff).hard(0.6).sound(Sound::Glass),
    LAMP_ON => BlockDef::new("Ringing Lamp", Shape::Cube, T::LampOn).hard(0.6).sound(Sound::Glass).emit(15, 13, 9).hidden(),
    LOGIC_ANY => model("Any Gate", Model::Logic, T::LogicSide).top(T::LogicTop).hard(0.4).passable().facing().floor(),
    LOGIC_ALL => model("All Gate", Model::Logic, T::LogicSide).top(T::LogicTop).hard(0.4).passable().facing().floor(),
    LOGIC_NOT => model("Hush Gate", Model::Logic, T::LogicSide).top(T::LogicTop).hard(0.4).passable().facing().floor(),
    LOGIC_ODD => model("Odd Gate", Model::Logic, T::LogicSide).top(T::LogicTop).hard(0.4).passable().facing().floor(),
    ECHO => model("Echo", Model::Logic, T::LogicSide).top(T::EchoTop).hard(0.4).passable().facing().floor(),
    PUSHER => BlockDef::new("Pusher", Shape::Cube, T::PusherSide).hard(1.6).tool(Tool::Pick, 0),
    PUSHER_HEAD => model("Pusher Head", Model::PusherHead, T::PusherFace).hard(1.6).tool(Tool::Pick, 0).hidden(),
    CHIME => BlockDef::new("Chime", Shape::Cube, T::ChimeSide).hard(1.0).tool(Tool::Axe, 0).sound(Sound::Wood),
}

// Each group starts after the preceding group's generated shapes. IDs
// 145..=193 are already in use by the original slabs, stairs and rails.
blocks! {
    houses, 194;
    LIME_PLASTER => rock("Lime Plaster", T::LimePlaster, 1.2, 0),
    TIMBER_FRAME => wood("Timber Frame", T::TimberFrame).ends(T::Joinery),
    BOUND_BEAM => log("Copperbound Beam", T::BoundBeam, T::BeamEnd),
    CLAY_ROOF => rock("Clay Roof Tile", T::ClayRoof, 1.6, 0),
    SLATE_SHINGLE => rock("Slate Shingle", T::SlateShingle, 2.0, 0),
    RIVER_PAVING => rock("River Paving", T::RiverPaving, 1.8, 0),
    SUNBELL_MOSAIC => rock("Sunbell Mosaic", T::SunbellMosaic, 1.6, 0),
    PARQUET => wood("Herringbone Parquet", T::Parquet),
    WOVEN_RUSHES => BlockDef::new("Woven Rushes", Shape::Cube, T::WovenRushes).hard(0.6).tool(Tool::Sickle, 0).sound(Sound::Sward),
    LATTICE_GLASS => glass("Lattice Glass", T::LatticeGlass),
    WICKLIGHT => wood("Wicklight Panel", T::Wicklight).hard(0.8).emit(12, 8, 4),
    BOOKSHELF => wood("Bookshelf", T::Joinery).front(T::Bookshelf),
}

// 206..=213 are the slabs and stairs generated for the house blocks.
blocks! {
    wilds, 214;
    HEATHER_SWARD => sward("Heather Sward", T::HeatherSward, T::HeatherSwardSide),
    SAGE_SWARD => sward("Sage Sward", T::SageSward, T::SageSwardSide),
    ROSE_SWARD => sward("Rose Sward", T::RoseSward, T::RoseSwardSide),
    MOSS_SWARD => sward("Moss Sward", T::MossSward, T::MossSwardSide),
    AMBER_SWARD => sward("Amber Sward", T::AmberSward, T::AmberSwardSide),
    ASH_SWARD => sward("Ash Sward", T::AshSward, T::AshSwardSide),

    ROSESTONE => rock("Rosestone", T::Rosestone, 2.3, 0),
    VERDIGRIS => rock("Verdigris", T::Verdigris, 2.5, 0),
    PUMICE => rock("Pumice", T::Pumice, 1.1, 0),
    SHALE => rock("Shale", T::Shale, 1.7, 0),
    TRAVERTINE => rock("Travertine", T::Travertine, 1.8, 0),
    JASPER => rock("Jasper", T::Jasper, 2.8, 0),

    BLOSSOM_LEAF => leaf("Blossom Leaves", T::BlossomLeaf),
    GOLD_LEAF => leaf("Golden Leaves", T::GoldLeaf),
    WILLOW_LEAF => leaf("Willow Leaves", T::WillowLeaf),
    SILVER_LEAF => leaf("Silver Leaves", T::SilverLeaf),
    PLUM_LEAF => leaf("Plum Leaves", T::PlumLeaf),

    HEATHER => plant("Heather", T::Heather),
    FIREWEED => plant("Fireweed", T::Fireweed),
    COTTON_GRASS => plant("Cotton Grass", T::CottonGrass),
    STARFLOWER => plant("Starflower", T::Starflower),
    AGAVE => plant("Agave", T::Agave),

    AZURE_TILE => rock("Azure Tile", T::AzureTile, 1.6, 0),
    ROSE_BRICK => rock("Rose Brick", T::RoseBrick, 2.4, 0),
}

// Bell courts. Keep the whole set byte-sized for generated columns.
blocks! {
    courts, 238;
    VIGIL_BELL => model("Vigil Bell", Model::Bell, T::Bell).hard(3.0).tool(Tool::Pick, 0).sound(Sound::Metal).emit(15, 10, 4),
    RELIQUARY => model("Hidden Reliquary", Model::Reliquary, T::Reliquary).hard(2.0).tool(Tool::Pick, 0).sound(Sound::Crystal).emit(7, 15, 13),

    THORN_CREST => crest("Thornback Crest", T::ThornCrest, [10, 14, 4]),
    GLASS_CREST => crest("Glasswing Crest", T::GlassCrest, [15, 6, 12]),
    CHIME_CREST => crest("Bellkeeper Crest", T::ChimeCrest, [15, 7, 2]),
    BLOOM_CREST => crest("Elderbloom Crest", T::BloomCrest, [8, 15, 10]),
    SUN_CREST => crest("Sunspindle Crest", T::SunCrest, [15, 13, 4]),
    STORM_CREST => crest("Stormcrown Crest", T::StormCrest, [5, 10, 15]),

    NOTE_AMBER => crest("Amber Songstone", T::NoteAmber, [15, 10, 1]),
    NOTE_CYAN => crest("Cyan Songstone", T::NoteCyan, [2, 13, 15]),
    NOTE_ROSE => crest("Rose Songstone", T::NoteRose, [15, 3, 10]),
    NOTE_GREEN => crest("Green Songstone", T::NoteGreen, [6, 15, 4]),
    STAR_DARK => crest("Unlit Star", T::StarDark, [1, 2, 4]),
    STAR_LIT => crest("Lit Star", T::StarLit, [14, 13, 8]),
    MOON_CREST => crest("Moonwake Crest", T::MoonCrest, [10, 7, 15]),
    KILN_CREST => crest("Kilnheart Crest", T::KilnCrest, [15, 7, 2]),
    GRAMOPHONE => model("Gramophone", Model::Gramophone, T::GramophoneCase).top(T::GramophoneDeck).front(T::GramophoneFront)
        .hard(1.8).tool(Tool::Axe, 0).sound(Sound::Wood).floor(),
}

fn crest(name: &str, face: Tex, [r, g, b]: [u8; 3]) -> BlockDef {
    rock(name, face, 1.8, 0).sound(Sound::Crystal).emit(r, g, b)
}

/// Numeric ids of the hand-written blocks.
pub mod id {
    pub use super::{courts::*, houses::*, original::*, wilds::*};
}

/// Turf blocks occur in two save-stable groups separated by the original shapes.
#[inline(always)]
pub const fn is_sward(b: u16) -> bool {
    matches!(b, id::SUN_SWARD..=id::SNOW_SWARD | id::HEATHER_SWARD..=id::ASH_SWARD)
}

/// Blocks that also come as slabs, stairs and rails.
const CARVABLE: &[(u16, bool)] = &[
    (id::FELLSTONE, false),
    (id::RUBBLE, true),
    (id::FELL_BRICK, true),
    (id::FELL_TILE, false),
    (id::DARK_BRICK, true),
    (id::CHALK_BRICK, true),
    (id::OCHRE_BRICK, true),
    (id::BASALT_BRICK, true),
    (id::MARBLE_TILE, true),
    (id::MOSSY_BRICK, true),
    (id::CINDER_BRICK, false),
    (id::LANTERN_PLANK, true),
    (id::DUSK_PLANK, true),
    (id::CINDER_PLANK, true),
    (id::RIME_PLANK, true),
    (id::FEN_PLANK, true),
    (id::THATCH, false),
    (id::COPPER_PLATE, false),
];

const HOUSE_CARVABLE: &[(u16, bool)] = &[
    (id::CLAY_ROOF, false),
    (id::SLATE_SHINGLE, false),
    (id::RIVER_PAVING, false),
    (id::PARQUET, false),
];

// Per-block flag bits for hot loops.
pub const F_OPAQUE: u8 = 1;
pub const F_SOLID: u8 = 2;
/// Darkens neighbouring corners.
pub const F_OCCLUDES: u8 = 4;
pub const F_FLUID: u8 = 8;
/// Emits geometry through the slow, per-block path.
pub const F_DETAIL: u8 = 16;
pub const F_LEAVES: u8 = 32;
pub const F_GLASS: u8 = 64;
pub const F_AIR: u8 = 128;

pub struct Registry {
    pub defs: Vec<BlockDef>,
    pub flags: Box<[u8; MAX_BLOCKS]>,
    pub absorb: Box<[u8; MAX_BLOCKS]>,
    /// Emitted light packed as `r << 4 | g << 8 | b << 12`, matching light cells.
    pub emit: Box<[u16; MAX_BLOCKS]>,
    pub tex: Box<[[u16; 6]; MAX_BLOCKS]>,
    slab: Box<[u16; MAX_BLOCKS]>,
    stair: Box<[u16; MAX_BLOCKS]>,
    fence: Box<[u16; MAX_BLOCKS]>,
}

pub static REG: LazyLock<Registry> = LazyLock::new(Registry::build);

/// Shorthand for the global registry.
#[inline(always)]
pub fn reg() -> &'static Registry {
    &REG
}

impl Registry {
    fn build() -> Registry {
        let mut defs = Vec::new();
        let mut slab = Box::new([0u16; MAX_BLOCKS]);
        let mut stair = Box::new([0u16; MAX_BLOCKS]);
        let mut fence = Box::new([0u16; MAX_BLOCKS]);
        let mut carve = |defs: &mut Vec<BlockDef>, (base, rail): (u16, bool)| {
            let b = defs[base as usize].clone();
            let short = b.name.replace(" Planks", "");
            let mut add = |suffix: &str, label: String, shape: Shape, table: &mut [u16; MAX_BLOCKS]| {
                let mut d = b.clone();
                d.key = format!("{}_{suffix}", b.key);
                d.name = label;
                d.shape = shape;
                d.absorb = 0;
                d.base = base;
                d.axis = false;
                table[base as usize] = defs.len() as u16;
                defs.push(d);
            };
            add("slab", format!("{short} Slab"), Shape::Slab, &mut slab);
            add("stair", format!("{short} Stairs"), Shape::Stair, &mut stair);
            if rail {
                add("rail", format!("{short} Rail"), Shape::Fence, &mut fence);
            }
        };
        for (first, group, carvings) in [
            (id::AIR, original::defs(), CARVABLE),
            (id::LIME_PLASTER, houses::defs(), HOUSE_CARVABLE),
            (id::HEATHER_SWARD, wilds::defs(), &[]),
            (id::VIGIL_BELL, courts::defs(), &[]),
        ] {
            assert_eq!(defs.len(), first as usize, "block group would renumber existing IDs");
            defs.extend(group);
            assert!(defs.len() <= 256, "hand-written blocks must stay byte sized");
            for &entry in carvings {
                carve(&mut defs, entry);
            }
        }
        assert!(defs.len() <= MAX_BLOCKS);

        let mut flags = Box::new([0u8; MAX_BLOCKS]);
        let mut absorb = Box::new([0u8; MAX_BLOCKS]);
        let mut emit = Box::new([0u16; MAX_BLOCKS]);
        let mut tex = Box::new([[0u16; 6]; MAX_BLOCKS]);
        for (i, d) in defs.iter().enumerate() {
            let mut f = 0;
            if d.solid {
                f |= F_SOLID;
            }
            match d.shape {
                Shape::Air => f |= F_AIR,
                Shape::Cube => f |= F_OPAQUE | F_OCCLUDES,
                Shape::Leaves => f |= F_LEAVES | F_OCCLUDES,
                Shape::Glass => f |= F_GLASS,
                Shape::Fluid => f |= F_FLUID,
                _ => f |= F_DETAIL,
            }
            flags[i] = f;
            absorb[i] = d.absorb;
            let [r, g, b] = d.emit.map(|c| c as u16);
            emit[i] = r << 4 | g << 8 | b << 12;
            tex[i] = d.tex.map(|t| t as u16);
        }
        // Unregistered ids behave like air instead of reading garbage.
        for f in flags.iter_mut().skip(defs.len()) {
            *f = F_AIR;
        }
        Registry { defs, flags, absorb, emit, tex, slab, stair, fence }
    }

    #[inline(always)]
    pub fn def(&self, s: State) -> &BlockDef {
        let i = id_of(s) as usize;
        if i < self.defs.len() { &self.defs[i] } else { &self.defs[0] }
    }
    #[inline(always)]
    pub fn flags(&self, s: State) -> u8 {
        self.flags[id_of(s) as usize]
    }
    #[inline(always)]
    pub fn opaque(&self, s: State) -> bool {
        self.flags(s) & F_OPAQUE != 0
    }
    #[inline(always)]
    pub fn solid(&self, s: State) -> bool {
        self.flags(s) & F_SOLID != 0
    }
    #[inline(always)]
    pub fn fluid(&self, s: State) -> bool {
        self.flags(s) & F_FLUID != 0
    }
    pub fn slab_of(&self, base: u16) -> Option<u16> {
        Some(self.slab[base as usize]).filter(|&v| v != 0)
    }
    pub fn stair_of(&self, base: u16) -> Option<u16> {
        Some(self.stair[base as usize]).filter(|&v| v != 0)
    }
    pub fn fence_of(&self, base: u16) -> Option<u16> {
        Some(self.fence[base as usize]).filter(|&v| v != 0)
    }
    pub fn by_key(&self, key: &str) -> Option<u16> {
        self.defs.iter().position(|d| d.key == key).map(|i| i as u16)
    }

    /// Texture layer of one face, honouring facing and axis metadata.
    #[inline]
    pub fn face_tex(&self, s: State, face: usize) -> u16 {
        let i = id_of(s) as usize;
        let m = meta_of(s);
        if m == 0 {
            return self.tex[i][face];
        }
        let d = self.def(s);
        if d.axis {
            // 1: lies along X, 2: lies along Z
            let end = match m {
                1 => face < 2,
                2 => face >= 4,
                _ => face == 2 || face == 3,
            };
            // Side UVs run up the wall, floor UVs run along Z. Turn the
            // copper straps with the beam so each band meets at the edge.
            if i == id::BOUND_BEAM as usize && !end && (m == 1 || (m == 2 && face < 2)) {
                return T::BeamAcross as u16;
            }
            return self.tex[i][if end { 2 } else { 0 }];
        }
        if d.faces_player && face != 2 && face != 3 {
            return self.tex[i][if face == FACING_FACE[(m & 3) as usize] { 4 } else { 0 }];
        }
        match i as u16 {
            id::BARLEY | id::EMBERROOT | id::BLUEBEAN => self.tex[i][face] + (m & 7) / 2,
            id::PUSHER => {
                let dir = (m & 7) as usize % 6;
                if face == dir {
                    T::PusherFace as u16
                } else if face == (dir ^ 1) {
                    T::PusherBack as u16
                } else {
                    T::PusherSide as u16
                }
            }
            _ => self.tex[i][face],
        }
    }

    /// Light emitted by a specific state.
    #[inline(always)]
    pub fn emitted(&self, s: State) -> u16 {
        let i = id_of(s) as usize;
        if i == id::FILAMENT as usize && meta_of(s) & 1 != 0 {
            return 6 << 4 | 3 << 8 | 1 << 12;
        }
        self.emit[i]
    }
}

/// Facing metadata (0..=3) to face index: +Z, +X, -Z, -X.
pub const FACING_FACE: [usize; 4] = [4, 0, 5, 1];
/// Unit step for each face index.
pub const FACE_DIR: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// A box inside a block, in eighths, with one texture per face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cuboid {
    pub min: [i8; 3],
    pub max: [i8; 3],
    pub tex: [u16; 6],
}

/// Ordinary models fit inline. Detailed furniture can borrow a complete
/// precomputed orientation without increasing the inline array or allocating.
#[derive(Clone, Copy)]
pub struct Cuboids(Parts);

#[derive(Clone, Copy)]
enum Parts {
    Inline { len: u8, items: [Cuboid; 8] },
    Fixed(&'static [Cuboid]),
}

impl Cuboids {
    const EMPTY: Cuboid = Cuboid { min: [0; 3], max: [0; 3], tex: [0; 6] };
    pub fn new() -> Self {
        Self(Parts::Inline { len: 0, items: [Self::EMPTY; 8] })
    }
    pub fn push(&mut self, min: [i8; 3], max: [i8; 3], tex: [u16; 6]) {
        if let Parts::Inline { len, items } = &mut self.0
            && let Some(part) = items.get_mut(*len as usize)
        {
            *part = Cuboid { min, max, tex };
            *len += 1;
        }
    }
    pub fn as_slice(&self) -> &[Cuboid] {
        match &self.0 {
            Parts::Inline { len, items } => &items[..*len as usize],
            Parts::Fixed(items) => items,
        }
    }
}

impl Default for Cuboids {
    fn default() -> Self {
        Self::new()
    }
}

/// Rotate a box authored facing +Z to the given facing.
fn rot(min: [i8; 3], max: [i8; 3], facing: u16) -> ([i8; 3], [i8; 3]) {
    let r = |p: [i8; 3]| -> [i8; 3] {
        match facing & 3 {
            0 => p,
            1 => [p[2], p[1], 8 - p[0]],
            2 => [8 - p[0], p[1], 8 - p[2]],
            _ => [8 - p[2], p[1], p[0]],
        }
    };
    let (a, b) = (r(min), r(max));
    (
        [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
        [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
    )
}

/// Rails and filaments join to neighbours; bit `f` of `joins` is set when the
/// block on face `f` connects.
pub fn joins_with(s: State, other: State) -> bool {
    let r = reg();
    match r.def(s).shape {
        Shape::Fence => matches!(r.def(other).shape, Shape::Fence) || r.opaque(other),
        Shape::Model(Model::Filament) => resonant(id_of(other)),
        _ => false,
    }
}

/// Blocks that take part in the resonance network.
pub fn resonant(i: u16) -> bool {
    matches!(
        i,
        id::FILAMENT
            | id::CELL
            | id::SWITCH
            | id::BUTTON
            | id::TREADLE
            | id::LAMP
            | id::LAMP_ON
            | id::LOGIC_ANY
            | id::LOGIC_ALL
            | id::LOGIC_NOT
            | id::LOGIC_ODD
            | id::ECHO
            | id::PUSHER
            | id::CHIME
            | id::DOOR_IRON
    )
}

/// Geometry of non-cube blocks. Also used for collision and selection.
pub fn cuboids(s: State, joins: u8) -> Cuboids {
    let r = reg();
    let d = r.def(s);
    let m = meta_of(s);
    let i = id_of(s) as usize;
    let t = r.tex[i];
    let all = |x: Tex| [x as u16; 6];
    let mut out = Cuboids::new();
    match d.shape {
        Shape::Slab => {
            let y = if m & 1 == 0 { 0 } else { 4 };
            out.push([0, y, 0], [8, y + 4, 8], t);
        }
        Shape::Stair => {
            let flip = m & 4 != 0;
            let (base, step) = if flip { (4, 0) } else { (0, 4) };
            out.push([0, base, 0], [8, base + 4, 8], t);
            let (a, b) = rot([0, step, 0], [8, step + 4, 4], m);
            out.push(a, b, t);
        }
        Shape::Fence => {
            out.push([3, 0, 3], [5, 8, 5], t);
            for (bit, a, b) in [(0, [5, 0, 3], [8, 0, 5]), (1, [0, 0, 3], [3, 0, 5]), (4, [3, 0, 5], [5, 0, 8]), (5, [3, 0, 0], [5, 0, 3])] {
                if joins >> bit & 1 != 0 {
                    let (mut a, mut b): ([i8; 3], [i8; 3]) = (a, b);
                    for (lo, hi) in [(2, 4), (5, 7)] {
                        a[1] = lo;
                        b[1] = hi;
                        out.push(a, b, t);
                    }
                }
            }
        }
        Shape::Model(kind) => match kind {
            Model::SnowCover => out.push([0, 0, 0], [8, 1, 8], t),
            Model::Wick => match m {
                1..=4 => {
                    let (a, b) = rot([3, 2, 0], [5, 7, 2], m - 1);
                    out.push(a, b, t);
                }
                _ => out.push([3, 0, 3], [5, 5, 5], t),
            },
            Model::Lantern => {
                let y = if m & 1 == 0 { 0 } else { 2 };
                out.push([2, y, 2], [6, y + 5, 6], t);
                let cap = all(Tex::LanternCap);
                out.push([3, y + 5, 3], [5, y + 6, 5], cap);
            }
            Model::Door => {
                let facing = if m & 4 != 0 { (m & 3) + 1 } else { m & 3 };
                let (a, b) = rot([0, 0, 0], [8, 8, 1], facing);
                out.push(a, b, t);
            }
            Model::Hatch => {
                if m & 4 != 0 {
                    let (a, b) = rot([0, 0, 0], [8, 8, 1], m);
                    out.push(a, b, t);
                } else {
                    out.push([0, 0, 0], [8, 1, 8], t);
                }
            }
            Model::Ladder => {
                let (a, b) = rot([0, 0, 0], [8, 8, 1], m);
                out.push(a, b, t);
            }
            Model::Coffer => {
                let mut tt = [t[0]; 6];
                tt[2] = t[2];
                tt[3] = t[3];
                tt[FACING_FACE[(m & 3) as usize]] = t[4];
                out.push([1, 0, 1], [7, 5, 7], tt);
                out.push([0, 5, 0], [8, 7, 8], all(Tex::CofferTop));
            }
            Model::Bench => {
                out.push([0, 6, 0], [8, 8, 8], t);
                let leg = all(Tex::BenchSide);
                for (x, z) in [(0, 0), (6, 0), (0, 6), (6, 6)] {
                    out.push([x, 0, z], [x + 2, 6, z + 2], leg);
                }
                out.push([1, 2, 1], [7, 3, 7], all(Tex::LanternPlank));
            }
            Model::Anvil => {
                let (a, b) = rot([1, 0, 1], [7, 2, 7], m);
                out.push(a, b, t);
                let (a, b) = rot([2, 2, 3], [6, 5, 5], m);
                out.push(a, b, t);
                let (a, b) = rot([0, 5, 2], [8, 8, 6], m);
                out.push(a, b, t);
            }
            Model::Bedroll => {
                let (a, b) = rot([1, 0, 0], [7, 2, 8], m);
                out.push(a, b, t);
                let (a, b) = rot([1, 2, 0], [7, 3, 2], m);
                out.push(a, b, all(Tex::FeltWhite));
            }
            Model::WaystoneBase => {
                out.push([0, 0, 0], [8, 2, 8], all(Tex::WaystoneBase));
                out.push([2, 2, 2], [6, 8, 6], t);
            }
            Model::WaystoneTop => {
                out.push([2, 0, 2], [6, 5, 6], all(Tex::WaystoneRune));
                out.push([3, 5, 3], [5, 8, 5], t);
            }
            Model::Treadle => out.push([1, 0, 1], [7, 1, 7], t),
            Model::Switch => {
                out.push([2, 0, 2], [6, 1, 6], t);
                let arm = all(Tex::SwitchArm);
                if m & 1 != 0 {
                    out.push([4, 1, 3], [6, 4, 5], arm);
                } else {
                    out.push([2, 1, 3], [4, 4, 5], arm);
                }
            }
            Model::Button => {
                let h = if m & 1 != 0 { 1 } else { 2 };
                out.push([3, 0, 3], [5, h, 5], t);
            }
            Model::Filament => {
                let tt = all(if m & 1 != 0 { Tex::FilamentOn } else { Tex::FilamentOff });
                out.push([3, 0, 3], [5, 1, 5], tt);
                for (bit, a, b) in [(0, [5, 0, 3], [8, 1, 5]), (1, [0, 0, 3], [3, 1, 5]), (4, [3, 0, 5], [5, 1, 8]), (5, [3, 0, 0], [5, 1, 3])] {
                    if joins >> bit & 1 != 0 {
                        out.push(a, b, tt);
                    }
                }
            }
            Model::Logic => {
                let on = m & 4 != 0;
                let mut tt = t;
                if on {
                    tt[2] = if i as u16 == id::ECHO { Tex::EchoTopOn } else { Tex::LogicTopOn } as u16;
                }
                out.push([0, 0, 0], [8, 1, 8], tt);
                let body = all(match i as u16 {
                    id::LOGIC_ANY => Tex::FeltTeal,
                    id::LOGIC_ALL => Tex::FeltOchre,
                    id::LOGIC_NOT => Tex::FeltRed,
                    id::LOGIC_ODD => Tex::FeltIndigo,
                    _ => Tex::CrystalCyan,
                });
                out.push([2, 1, 2], [6, 2, 6], body);
                let tip = all(if on { Tex::FilamentOn } else { Tex::FilamentOff });
                let (a, b) = rot([3, 1, 6], [5, 3, 8], m);
                out.push(a, b, tip);
            }
            Model::PusherHead => {
                let dir = (m & 7) as usize % 6;
                let (axis, pos) = (dir / 2, dir.is_multiple_of(2));
                let axis = [0usize, 1, 2][axis];
                let (mut a, mut b) = ([0i8; 3], [8i8; 3]);
                if pos {
                    a[axis] = 6;
                } else {
                    b[axis] = 2;
                }
                out.push(a, b, t);
                let (mut a, mut b) = ([3i8; 3], [5i8; 3]);
                if pos {
                    a[axis] = 0;
                    b[axis] = 6;
                } else {
                    a[axis] = 2;
                    b[axis] = 8;
                }
                out.push(a, b, all(Tex::IronPlate));
            }
            Model::Gramophone => return gramophone::model(m),
            Model::Bell => {
                let gold = all(Tex::SunmetalPlate);
                out.push([0, 0, 0], [8, 1, 8], all(Tex::BasaltPillarEnd));
                out.push([1, 1, 1], [7, 2, 7], gold);
                out.push([0, 2, 0], [8, 3, 8], t);
                out.push([1, 3, 1], [7, 6, 7], t);
                out.push([2, 6, 2], [6, 7, 6], gold);
                out.push([3, 7, 3], [5, 8, 5], all(Tex::LanternWarm));
            }
            Model::Reliquary => {
                let metal = all(Tex::CopperPatina);
                out.push([0, 0, 0], [8, 1, 8], metal);
                out.push([1, 1, 1], [7, 2, 7], all(Tex::WaystoneBase));
                out.push([2, 2, 2], [6, 3, 6], metal);
                out.push([1, 3, 1], [7, 7, 7], t);
                out.push([3, 7, 3], [5, 8, 5], all(Tex::CrystalCyan));
            }
            Model::Cell => {
                out.push([1, 0, 1], [7, 1, 7], all(Tex::CopperPlate));
                out.push([2, 1, 2], [6, 6, 6], t);
                out.push([1, 6, 1], [7, 7, 7], all(Tex::CopperPlate));
            }
        },
        Shape::Air | Shape::Fluid | Shape::Cross | Shape::Pad => {}
        Shape::Cube | Shape::Leaves | Shape::Glass => out.push([0; 3], [8; 3], t),
    }
    out
}

/// Whether the model's texture has transparent texels and needs alpha testing.
pub fn cutout_model(s: State) -> bool {
    matches!(reg().def(s).shape, Shape::Model(Model::Ladder | Model::Door | Model::Hatch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_save_ids_still_name_the_same_blocks() {
        let keys: Vec<String> = serde_json::from_str(include_str!("../tests/fixtures/v0.1.0/blocks.json")).unwrap();
        assert_eq!(keys.len(), id::LIME_PLASTER as usize);
        for (i, key) in keys.iter().enumerate() {
            assert_eq!(reg().def(i as u16).key, *key, "block {i}");
        }
    }

    #[test]
    fn house_and_wilds_save_ids_follow_the_original_shapes() {
        let keys = [
            "lime_plaster", "timber_frame", "bound_beam", "clay_roof", "slate_shingle", "river_paving",
            "sunbell_mosaic", "parquet", "woven_rushes", "lattice_glass", "wicklight", "bookshelf",
            "clay_roof_slab", "clay_roof_stair", "slate_shingle_slab", "slate_shingle_stair",
            "river_paving_slab", "river_paving_stair", "parquet_slab", "parquet_stair",
            "heather_sward", "sage_sward", "rose_sward", "moss_sward", "amber_sward", "ash_sward",
            "rosestone", "verdigris", "pumice", "shale", "travertine", "jasper",
            "blossom_leaf", "gold_leaf", "willow_leaf", "silver_leaf", "plum_leaf",
            "heather", "fireweed", "cotton_grass", "starflower", "agave", "azure_tile", "rose_brick",
        ];
        for (i, key) in (194u16..).zip(keys) {
            assert_eq!(reg().by_key(key), Some(i), "{key}");
            assert_eq!(reg().def(i).key, key);
        }
    }

    #[test]
    fn wilds_have_byte_ids_and_complete_faces() {
        use id::*;
        let mut faces = std::collections::BTreeSet::new();
        for i in HEATHER_SWARD..=ROSE_BRICK {
            let d = reg().def(i);
            assert!(u8::try_from(i).is_ok() && !d.hidden, "{}", d.key);
            match i {
                HEATHER_SWARD..=ASH_SWARD => {
                    let [side, _, top, _, _, _] = d.tex;
                    assert_ne!(top, side);
                    assert_eq!(d.tex, [side, side, top, T::Loam, side, side]);
                    assert_eq!((d.shape, d.tool, d.sound), (Shape::Cube, Tool::Spade, Sound::Sward));
                }
                BLOSSOM_LEAF..=PLUM_LEAF => {
                    assert_eq!((d.shape, d.absorb, d.tool), (Shape::Leaves, 1, Tool::Sickle));
                }
                HEATHER..=AGAVE => {
                    assert_eq!(d.shape, Shape::Cross);
                    assert!(d.needs_floor && !d.solid);
                }
                _ => assert_eq!((d.shape, d.tool, d.sound), (Shape::Cube, Tool::Pick, Sound::Stone)),
            }
            faces.extend(d.tex);
        }
        faces.remove(&T::Loam);
        assert!(faces.into_iter().eq(T::ALL[T::HeatherSward as usize..=T::RoseBrick as usize].iter().copied()));
    }

    #[test]
    fn beams_and_shelves_turn_with_placement() {
        let r = reg();
        for (axis, faces) in [
            (0, [T::BoundBeam, T::BeamEnd, T::BoundBeam]),
            (1, [T::BeamEnd, T::BeamAcross, T::BeamAcross]),
            (2, [T::BeamAcross, T::BoundBeam, T::BeamEnd]),
        ] {
            for f in 0..6 {
                assert_eq!(r.face_tex(with_meta(id::BOUND_BEAM, axis), f), faces[f / 2] as u16);
            }
        }
        for (m, front) in FACING_FACE.into_iter().enumerate() {
            for f in 0..6 {
                let expected = if f == front { T::Bookshelf } else { T::Joinery };
                assert_eq!(r.face_tex(with_meta(id::BOOKSHELF, m as u16), f), expected as u16);
            }
        }
    }

    #[test]
    fn keys_are_unique_and_ids_fit() {
        let r = reg();
        let mut keys: Vec<_> = r.defs.iter().map(|d| d.key.clone()).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
        assert!(n > 180, "registry has {n} blocks");
    }

    #[test]
    fn opaque_blocks_stop_light() {
        for (i, d) in reg().defs.iter().enumerate() {
            let opaque = reg().flags[i] & F_OPAQUE != 0;
            assert_eq!(opaque, d.absorb == 15, "{}", d.name);
        }
    }

    #[test]
    fn rotation_keeps_boxes_inside_the_cell() {
        for (i, _) in reg().defs.iter().enumerate() {
            for m in 0..16 {
                for c in cuboids(with_meta(i as u16, m), 0xFF).as_slice() {
                    for a in 0..3 {
                        assert!(c.min[a] >= 0 && c.max[a] <= 8 && c.min[a] < c.max[a]);
                    }
                }
            }
        }
    }
}
