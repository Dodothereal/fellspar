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
        Generator { dimension, seed, bands }
    }

    /// Atlas samples. Negative heights denote water, emberflow or open void.
    pub fn surface(&self, x0: f64, z0: f64, step: f64, n: usize) -> surface::Surface {
        match self.dimension {
            Dimension::Surface => surface::surface(self.seed, x0, z0, step, n),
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
        Biome::Frostfell => 3.4,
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
        _ if steep => {
            let rock = match b {
                Biome::Emberfall => id::OCHRESTONE,
                Biome::Sunmead if h < 40.0 => id::CHALK,
                Biome::Whitecrown if j < 74 => id::DEEP_ICE,
                Biome::Crags if j < 40 => id::SCREE,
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
    }
}

/// Rock that later features may replace.
#[inline(always)]
pub fn is_rock(b: u16) -> bool {
    (id::FELLSTONE..=id::MARBLE).contains(&b)
}
