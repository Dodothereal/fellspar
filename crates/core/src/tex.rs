//! Names of every surface texture. The simulation only needs the layer index;
//! the renderer paints each one procedurally at start-up.

macro_rules! textures {
    ($($n:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
        #[repr(u16)]
        pub enum Tex { $($n),* }
        impl Tex {
            pub const ALL: &'static [Tex] = &[$(Tex::$n),*];
            pub const COUNT: usize = Self::ALL.len();
            pub fn name(self) -> &'static str {
                match self { $(Tex::$n => stringify!($n)),* }
            }
        }
    };
}

textures! {
    Missing,
    // Rock
    Fellstone, Darkfell, Chalk, Ochrestone, Basalt, Marble, Underbone, Cinderrock,
    // Soils
    Loam, SunSward, SunSwardSide, DuskSward, DuskSwardSide, EmberSward, EmberSwardSide,
    MireSward, MireSwardSide, TealSward, TealSwardSide, SnowSide,
    Sand, OchreSand, Salt, Scree, Clay, Mud, Snow, Ice, DeepIce,
    // Seams
    CoalSeam, CopperSeam, IronSeam, FellsparSeam, StarsteelSeam, SunmetalSeam,
    // Deep growth
    Glowmoss, GlowmossSide, LumenStem, LumenCap, LumenGill, CrystalCyan, CrystalRose,
    // Fluids
    Water, Emberflow,
    // Trees
    LanternBark, LanternRing, LanternLeaf, LanternPlank,
    DuskBark, DuskRing, DuskLeaf, DuskPlank,
    CinderBark, CinderRing, CinderLeaf, CinderPlank,
    RimeBark, RimeRing, RimeLeaf, RimePlank,
    FenBark, FenRing, FenLeaf, FenPlank,
    // Small plants
    SunGrass, DuskGrass, EmberGrass, TealGrass, FrostTuft, Reed, Sunbell, Duskbell, EmberPoppy,
    Skyflax, Moonthistle, Glowcap, CaveFern, DryShrub, SeaRibbon, FanCoral, Mirepad, HangingVine,
    Brambleberry, CrystalSprig,
    // Crops, four growth pictures each
    Barley0, Barley1, Barley2, Barley3,
    Emberroot0, Emberroot1, Emberroot2, Emberroot3,
    Bluebean0, Bluebean1, Bluebean2, Bluebean3,
    TilledTop, TilledWet,
    // Worked stone
    Rubble, FellBrick, FellTile, FellCarved, DarkBrick, ChalkBrick, OchreBrick, BasaltBrick, BasaltPillar,
    BasaltPillarEnd, MarbleTile, MarblePolished, MossyBrick, CinderBrick,
    // Worked material
    Glass, GlassAmber, GlassTeal, GlassRose, Thatch, CopperPlate, CopperPatina, IronPlate, StarsteelPlate, SunmetalPlate,
    FeltWhite, FeltGrey, FeltInk, FeltRed, FeltOchre, FeltMoss, FeltTeal, FeltIndigo,
    // Furniture and machines
    BenchTop, BenchSide, KilnSide, KilnFront, KilnFrontLit, KilnTop, AnvilTop, AnvilSide,
    CofferTop, CofferSide, CofferFront, BedrollTop, BedrollSide, LoomSide,
    WickBody, LanternWarm, LanternCyan, LanternRose, LanternGreen, LanternCap,
    DoorLantern, DoorIron, Ladder, HatchWood, WaystoneBase, WaystoneRune, WaystoneCrown,
    // Resonance machines
    FilamentOff, FilamentOn, CellTop, SwitchBase, SwitchArm, Treadle, LampOff, LampOn,
    LogicTop, LogicTopOn, LogicSide, PusherSide, PusherFace, PusherBack, ChimeSide, EchoTop, EchoTopOn,
    // Damage overlay stages
    Crack0, Crack1, Crack2, Crack3, Crack4, Crack5, Crack6, Crack7,
    // House walls, roofing, paving and fittings
    LimePlaster, TimberFrame, Joinery, BoundBeam, BeamAcross, BeamEnd, ClayRoof, SlateShingle,
    RiverPaving, SunbellMosaic, Parquet, WovenRushes, LatticeGlass, Wicklight, Bookshelf,
    // Wilds and their worked finishes
    HeatherSward, HeatherSwardSide, SageSward, SageSwardSide, RoseSward, RoseSwardSide,
    MossSward, MossSwardSide, AmberSward, AmberSwardSide, AshSward, AshSwardSide,
    Rosestone, Verdigris, Pumice, Shale, Travertine, Jasper,
    BlossomLeaf, GoldLeaf, WillowLeaf, SilverLeaf, PlumLeaf,
    Heather, Fireweed, CottonGrass, Starflower, Agave,
    AzureTile, RoseBrick,
    Bell, Reliquary, ThornCrest, GlassCrest, ChimeCrest, BloomCrest, SunCrest, StormCrest,
    NoteAmber, NoteCyan, NoteRose, NoteGreen, StarDark, StarLit, MoonCrest, KilnCrest,
    GramophoneCase, GramophoneFront, GramophoneDeck, GramophoneBrass, GramophoneMouth,
    GramophoneEdge, GramophoneDisc, GramophoneDiscEast, GramophoneDiscNorth, GramophoneDiscWest,
    GramophoneArm, GramophonePickup, GramophoneGrip, GramophoneFlute,
}
