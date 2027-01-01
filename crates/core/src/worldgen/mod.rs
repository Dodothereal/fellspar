//! Deterministic terrain generation.

pub mod column;
pub mod far;
pub mod flora;
mod realms;
pub mod ruins;
pub mod surface;

use crate::block::id;
use crate::noise::mix;
use surface::Biome;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Dimension {
    // These values also select the atmospheric model in sky.wgsl.
    #[default]
    Surface = 0,
    Cinder = 1,
    Aether = 2,
}

impl Dimension {
    pub const ALL: [Self; 3] = [Self::Surface, Self::Cinder, Self::Aether];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Surface => "Surface",
            Self::Cinder => "Cinderdeep",
            Self::Aether => "Skyreach",
        }
    }

    /// Shared biome codes describe similar geography in different dimensions.
    pub fn biome_name(self, biome: Biome) -> &'static str {
        match (self, biome) {
            (Self::Cinder, Biome::River) => "Lava sea",
            (Self::Cinder, Biome::Stairlands) => "Basalt shelves",
            (Self::Cinder, Biome::Crags) => "Volcanic crags",
            (Self::Cinder, Biome::Emberfall) => "Ember groves",
            (Self::Aether, Biome::Abyss) => "Open sky",
            (Self::Aether, Biome::Highlands) => "Hanging gardens",
            (Self::Aether, Biome::Frostfell) => "Frost spires",
            (Self::Aether, Biome::Duskwood) => "Sky orchards",
            _ => biome.name(),
        }
    }
}

/// Immutable generator state, shared by every worker.
#[derive(Clone, Debug)]
pub struct Generator {
    pub dimension: Dimension,
    pub seed: u32,
    /// Existing saves regenerate their original unedited sections, even after travel.
    pub expanded: bool,
    /// The independent bell court survey also changes the grade under each site.
    pub vigils: bool,
    /// Coloured rock layers of the Stairlands, indexed by height.
    pub bands: [u16; 64],
}

impl Generator {
    pub fn new(seed: u64) -> Generator {
        Self::in_dimension(seed, Dimension::Surface)
    }

    pub fn in_dimension(seed: u64, dimension: Dimension) -> Generator {
        let salt = match dimension {
            Dimension::Surface => 0x5EED_F311,
            Dimension::Cinder => 0xC17D_37A5,
            Dimension::Aether => 0xAE72_E90B,
        };
        let seed = (seed ^ (seed >> 32)) as u32 ^ salt;
        let mut bands = [id::OCHRESTONE; 64];
        let mut y = 0;
        while y < 64 {
            let h = mix(y as i32, 3, 9, seed);
            let run = 1 + (h & 3) as usize;
            let b = match h >> 8 & 15 {
                0..=2 => id::CHALK,
                3 | 4 => id::CLAY,
                5 => id::BASALT,
                6 => id::MARBLE,
                _ => id::OCHRESTONE,
            };
            for v in bands.iter_mut().skip(y).take(run) {
                *v = b;
            }
            y += run;
        }
        Generator { dimension, seed, bands, expanded: true, vigils: true }
    }

    pub fn has_vigils(&self) -> bool {
        self.expanded && self.vigils
    }

    /// Atlas samples. Negative heights denote water, emberflow or open void.
    pub fn surface(&self, x0: f64, z0: f64, step: f64, n: usize) -> surface::Surface {
        match self.dimension {
            Dimension::Surface => surface::sample(self.seed, x0, z0, step, n, self.expanded),
            _ => realms::surface(self, x0, z0, step, n),
        }
    }

    /// Feet position. In either outlying realm the return stone fits two cells east.
    pub fn arrival(&self) -> glam::DVec3 {
        match self.dimension {
            Dimension::Surface => realms::surface_arrival(self),
            _ => glam::DVec3::new(0.5, realms::sample(self, 0, 0).height() as f64, 0.5),
        }
    }
}

/// Byte that varies in soft-edged patches rather than per block.
#[inline(always)]
pub fn blotch(patch: f32, hash: u32) -> u32 {
    ((patch * 0.9 + 0.5) * 255.0 + (hash & 63) as f32 - 32.0).clamp(0.0, 255.0) as u32
}

/// How sharply the ground must rise, in blocks over two, to shed its cover.
#[inline(always)]
pub fn cliff_at(b: Biome) -> f32 {
    match b {
        Biome::Whitecrown => 4.4,
        Biome::Frostfell | Biome::SilverTaiga => 3.4,
        Biome::MossKarst | Biome::RedCanyon | Biome::GlacierBasin => 1.8,
        _ if b.arid() || b == Biome::Beach => 3.4,
        _ => 2.7,
    }
}

/// Surface materials: top block, what lies under it and how deep that goes.
/// `j` comes from [`blotch`].
#[inline]
pub fn skin(g: &Generator, b: Biome, h: f32, steep: bool, j: u32) -> (u16, u16, i32) {
    match b {
        Biome::Abyss => (if j < 90 { id::BASALT } else { id::SCREE }, id::SCREE, 2),
        Biome::Shelf => (
            match j {
                0..=60 => id::SCREE,
                61..=85 => id::CLAY,
                _ => id::SAND,
            },
            id::SAND,
            3,
        ),
        Biome::Shoals => (id::SAND, id::SAND, 4),
        Biome::River => (
            match j {
                0..=70 => id::SCREE,
                71..=110 => id::CLAY,
                _ => id::SAND,
            },
            id::SAND,
            3,
        ),
        Biome::Beach => {
            if steep && h > 6.0 {
                (id::CHALK, id::CHALK, 20)
            } else {
                (id::SAND, id::SAND, 4)
            }
        }
        Biome::OchreDunes => (id::OCHRE_SAND, id::OCHRE_SAND, 6),
        Biome::Saltpans => (id::SALT, id::SALT, 3),
        Biome::Stairlands => {
            let y = h as i32;
            if steep {
                let band = g.bands[(y & 63) as usize];
                (band, band, 0)
            } else if h > 60.0 && j > 40 {
                (id::EMBER_SWARD, id::LOAM, 2)
            } else {
                (id::OCHRE_SAND, id::OCHRESTONE, 1)
            }
        }
        Biome::KelpForest => (
            match j { 0..=58 => id::SHALE, 59..=105 => id::SCREE, 106..=165 => id::SAND, _ => id::CLAY },
            id::SHALE, 3,
        ),
        Biome::PrismReef => (
            match j { 0..=53 => id::VERDIGRIS, 54..=95 => id::ROSESTONE, 96..=153 => id::SAND, _ => id::TRAVERTINE },
            id::CHALK, 5,
        ),
        Biome::GlacierBasin => {
            let cap = if steep || j < 108 { id::DEEP_ICE } else if j < 129 { id::ICE } else { id::SNOW };
            (cap, id::DEEP_ICE, 7)
        }
        Biome::RedCanyon | Biome::GlassDesert | Biome::AshBarrens if steep => {
            let band = stratum(g, b, h.floor() as i32 - 1, 0.0);
            (band, band, 0)
        }
        _ if steep => {
            let rock = match b {
                Biome::Emberfall => id::OCHRESTONE,
                Biome::Sunmead if h < 40.0 => id::CHALK,
                Biome::Whitecrown if j < 74 => id::DEEP_ICE,
                Biome::Crags if j < 40 => id::SCREE,
                Biome::ChalkDowns => id::CHALK,
                Biome::MossKarst => if j < 86 { id::CHALK } else { id::TRAVERTINE },
                Biome::CloudForest | Biome::HeatherMoors | Biome::SilverTaiga => id::SHALE,
                Biome::BlossomVale => id::ROSESTONE,
                Biome::MoonGrove => if j < 120 { id::BASALT } else { id::DARKFELL },
                Biome::Amberwood | Biome::Sunsteppe => id::OCHRESTONE,
                _ => id::FELLSTONE,
            };
            (rock, rock, 0)
        }
        Biome::Sunmead => (id::SUN_SWARD, id::LOAM, 4),
        Biome::Duskwood => (id::DUSK_SWARD, id::LOAM, 4),
        Biome::Emberfall => (id::EMBER_SWARD, id::LOAM, 4),
        Biome::Mirefen => (if h < 0.9 || j < 50 { id::MUD } else { id::MIRE_SWARD }, id::MUD, 4),
        Biome::Highlands => (id::TEAL_SWARD, id::LOAM, 3),
        Biome::Frostfell => (id::SNOW_SWARD, id::LOAM, 3),
        Biome::Crags => (if j < 105 { id::SCREE } else { id::TEAL_SWARD }, id::FELLSTONE, 1),
        Biome::Whitecrown => (id::SNOW, id::SNOW, 3),
        Biome::BlossomVale => (if j < 58 { id::SUN_SWARD } else { id::ROSE_SWARD }, id::LOAM, 4),
        Biome::Amberwood => (if j < 62 { id::EMBER_SWARD } else { id::AMBER_SWARD }, id::LOAM, 3),
        Biome::WillowMarsh => (
            if h < 1.0 || j < 52 { id::MUD } else if j < 135 { id::MIRE_SWARD } else { id::MOSS_SWARD },
            id::MUD, 4,
        ),
        Biome::HeatherMoors => (if j < 78 { id::SAGE_SWARD } else { id::HEATHER_SWARD }, id::LOAM, 2),
        Biome::CloudForest => (if j < 91 { id::TEAL_SWARD } else { id::MOSS_SWARD }, id::LOAM, 5),
        Biome::MoonGrove => (
            match j { 0..=28 => id::GLOWMOSS, 29..=79 => id::HEATHER_SWARD, _ => id::DUSK_SWARD },
            id::LOAM, 3,
        ),
        Biome::Sunsteppe => (
            match j { 0..=37 => id::OCHRE_SAND, 38..=80 => id::AMBER_SWARD, _ => id::SAGE_SWARD },
            id::LOAM, 2,
        ),
        Biome::RedCanyon => (
            match j { 0..=74 => id::JASPER, 75..=110 => id::ROSESTONE, 111..=198 => id::OCHRE_SAND, _ => id::CLAY },
            id::JASPER, 2,
        ),
        Biome::GlassDesert => (
            match j { 0..=44 => id::VERDIGRIS, 45..=78 => id::PUMICE, 79..=123 => id::SALT, _ => id::SAND },
            id::TRAVERTINE, 2,
        ),
        Biome::AshBarrens => (
            match j { 0..=62 => id::BASALT, 63..=105 => id::PUMICE, 106..=155 => id::SHALE, _ => id::ASH_SWARD },
            id::PUMICE, 2,
        ),
        Biome::SilverTaiga => (if j < 62 { id::ASH_SWARD } else { id::SNOW_SWARD }, id::LOAM, 3),
        Biome::ChalkDowns => (
            match j { 0..=29 => id::CHALK, 30..=82 => id::SUN_SWARD, _ => id::SAGE_SWARD },
            id::CHALK, 4,
        ),
        Biome::MossKarst => (if j < 49 { id::TRAVERTINE } else { id::MOSS_SWARD }, id::TRAVERTINE, 3),
    }
}

/// Depth of the exposed rock sequence below a region's soil.
#[inline]
fn strata_depth(b: Biome) -> i32 {
    match b {
        Biome::Stairlands | Biome::RedCanyon => 70,
        Biome::AshBarrens | Biome::GlassDesert | Biome::Emberfall | Biome::OchreDunes | Biome::Saltpans => 34,
        Biome::MossKarst | Biome::ChalkDowns => 28,
        Biome::Sunsteppe | Biome::HeatherMoors | Biome::SilverTaiga | Biome::CloudForest | Biome::BlossomVale => 12,
        _ => 0,
    }
}

/// Absolute-height bands run through adjacent hillsides. Bend them gently
/// with the same low-frequency field at full resolution and on the horizon.
#[inline]
fn stratum(g: &Generator, b: Biome, y: i32, grove: f32) -> u16 {
    let bed = y + (grove * 9.0) as i32;
    match b {
        Biome::Stairlands => g.bands[bed as usize & 63],
        Biome::RedCanyon => match bed.rem_euclid(23) {
            0 | 10 | 11 => id::TRAVERTINE,
            1..=4 | 17..=18 => id::ROSESTONE,
            5..=9 | 12..=14 => id::JASPER,
            20 => id::SHALE,
            _ => id::OCHRESTONE,
        },
        Biome::AshBarrens => match bed.rem_euclid(13) {
            0..=2 => id::PUMICE,
            3 | 9 => id::SHALE,
            _ => id::BASALT,
        },
        Biome::GlassDesert => if bed.rem_euclid(11) < 2 { id::VERDIGRIS } else { id::TRAVERTINE },
        Biome::MossKarst => if bed.rem_euclid(9) < 3 { id::CHALK } else { id::TRAVERTINE },
        Biome::ChalkDowns => id::CHALK,
        Biome::HeatherMoors | Biome::SilverTaiga | Biome::CloudForest => id::SHALE,
        Biome::BlossomVale => id::ROSESTONE,
        _ => id::OCHRESTONE,
    }
}

/// Rock that later features may replace.
#[inline(always)]
pub fn is_rock(b: u16) -> bool {
    (id::FELLSTONE..=id::MARBLE).contains(&b)
}
