//! Independent court survey. A court may be larger than an inn. We reserve
//! both older grids before touching the ground so no buildings can overlap.
use super::{Generator, Ruin, Site, district, playhouses};
use crate::block::id;
use crate::creature::Kind;
use crate::noise::mix;
use crate::resonance::Pos;
use crate::worldgen::{Dimension, surface::Biome};

pub(super) const CELL: i32 = 120;
pub(super) const BLEND: i32 = 29;

impl Ruin {
    /// Journal order is also the save-stable order of the completion bits.
    pub const COURTS: [Self; 9] = [
        Self::BriarRing, Self::MirrorCloister, Self::ChimeGate,
        Self::Heartroot, Self::BrassMeridian, Self::TempestRoost,
        Self::Songwell, Self::LanternAscent, Self::StarLoom,
    ];

    /// Only the first six entries grant the seals and encore guard.
    pub const ADVENTURES: [Self; 11] = [
        Self::BriarRing, Self::MirrorCloister, Self::ChimeGate,
        Self::Heartroot, Self::BrassMeridian, Self::TempestRoost,
        Self::Songwell, Self::LanternAscent, Self::StarLoom, Self::StarfallPalace, Self::Ironworks,
    ];

    pub fn keeper(self) -> Option<Kind> {
        Some(match self {
            Self::BriarRing => Kind::Thornback,
            Self::MirrorCloister => Kind::Glasswing,
            Self::ChimeGate => Kind::Bellkeeper,
            Self::Heartroot => Kind::Elderbloom,
            Self::BrassMeridian => Kind::Sunspindle,
            Self::TempestRoost => Kind::Stormcrown,
            Self::StarfallPalace => Kind::Moonwake,
            Self::Ironworks => Kind::Kilnheart,
            _ => return None,
        })
    }

    pub fn court(self) -> bool {
        Self::ADVENTURES.contains(&self)
    }

    pub fn prerequisite(self) -> Option<Self> {
        Some(match self {
            Self::Heartroot => Self::BriarRing,
            Self::BrassMeridian => Self::MirrorCloister,
            Self::TempestRoost => Self::ChimeGate,
            _ => return None,
        })
    }

    pub fn radius(self) -> i32 {
        if self == Self::Ironworks { return 22; }
        if self == Self::StarfallPalace || self.prerequisite().is_some() { 18 } else if self.court() { 14 } else { 12 }
    }

    pub fn instrument(self, index: usize) -> u16 {
        match self {
            Self::Songwell => [id::NOTE_AMBER, id::NOTE_CYAN, id::NOTE_ROSE, id::NOTE_GREEN][index],
            Self::LanternAscent => id::NOTE_AMBER,
            Self::StarLoom => id::STAR_DARK,
            _ => unreachable!("not a playhouse"),
        }
    }
}

impl Site {
    pub fn bell(self) -> Option<Pos> {
        if self.kind == Ruin::StarfallPalace { return Some(self.project((13, 0, 0))); }
        if self.kind == Ruin::Ironworks { return Some(self.project((14, 0, 0))); }
        self.kind.court().then(|| self.project((0, 0, if self.kind.radius() == 18 { -11 } else { -8 })))
    }

    pub fn secret(self) -> Option<Pos> {
        if matches!(self.kind, Ruin::StarfallPalace | Ruin::Ironworks) { return None; }
        let local = if self.kind.keeper()?.sovereign() {
            super::citadels::secret(self.kind)
        } else {
            super::wards::secret(self.kind)
        };
        Some(self.project(local))
    }

    pub fn keys(self) -> impl Iterator<Item = Pos> {
        let local = match self.kind {
            Ruin::Songwell | Ruin::StarLoom | Ruin::LanternAscent => playhouses::keys(self.kind),
            _ => &[],
        };
        local.iter().map(move |&p| self.project(p))
    }
}

/// No adjacent cell can reach the same spot. All sockets still have to match
/// their actual position, so moving a block can't clone a challenge or cache.
pub fn court_at(g: &Generator, x: i32, z: i32) -> Option<Site> {
    if g.dimension != Dimension::Surface {
        return g.starfall().or_else(|| g.ironworks()).filter(|s| (s.x - x).abs().max((s.z - z).abs()) <= s.kind.radius());
    }
    if !g.has_vigils() || g.dimension != Dimension::Surface { return None; }
    site(g, x.div_euclid(CELL), z.div_euclid(CELL))
        .filter(|s| (s.x - x).abs().max((s.z - z).abs()) <= s.kind.radius())
}

fn choose(b: Biome, roll: u32) -> Ruin {
    use Ruin::*;
    // Use local materials as a preference, not a hard restriction that could
    // require a new player to cross an ocean before finding a first opponent.
    let pair = if b.cold() || matches!(b, Biome::Highlands | Biome::Crags | Biome::HeatherMoors) {
        [ChimeGate, TempestRoost]
    } else if b.arid() || matches!(b, Biome::Stairlands | Biome::AshBarrens | Biome::ChalkDowns) {
        [MirrorCloister, BrassMeridian]
    } else {
        [BriarRing, Heartroot]
    };
    match roll % 16 {
        0..=2 => pair[0],
        3..=4 => pair[1],
        5..=6 => Ruin::COURTS[((roll >> 6) % 3) as usize],
        _ => Ruin::COURTS[((roll >> 8) % 9) as usize],
    }
}

fn reserved(g: &Generator, x: i32, z: i32) -> bool {
    let old = BLEND + super::REACH + 2;
    for j in (z - old).div_euclid(super::CELL)..=(z + old).div_euclid(super::CELL) {
        for i in (x - old).div_euclid(super::CELL)..=(x + old).div_euclid(super::CELL) {
            if let Some((u, v, _)) = super::center(g, i, j)
                && (x - u).abs().max((z - v).abs()) <= old
            { return true; }
        }
    }
    let gap = BLEND + district::BLEND + 2;
    for j in (z - gap).div_euclid(district::CELL)..=(z + gap).div_euclid(district::CELL) {
        for i in (x - gap).div_euclid(district::CELL)..=(x + gap).div_euclid(district::CELL) {
            let (u, v, _) = district::center(g, i, j);
            if (x - u).abs().max((z - v).abs()) <= gap { return true; }
        }
    }
    false
}

fn center(g: &Generator, i: i32, j: i32) -> Option<(i32, i32)> {
    // Try a second independent patch within this cell if the first one was
    // reserved. No terrain samples are needed for these exclusion tests.
    let at = |v, roll: u32| v * CELL + BLEND + 1 + (roll % (CELL - 2 * BLEND - 2) as u32) as i32;
    for salt in [823, 829, 839] {
        let h = mix(i, salt, j, g.seed);
        let (x, z) = (at(i, h & 0xFFFF), at(j, h >> 16));
        if !reserved(g, x, z) { return Some((x, z)); }
    }
    None
}

fn survey(g: &Generator, x: i32, z: i32) -> Option<Site> {
    let s = g.surface(x as f64 - 19.5, z as f64 - 19.5, 4.0, 11);
    if s.max_rough > 0.0 || s.has_isles { return None; }
    let mid = s.at(5, 5);
    let b = Biome::from_u8(s.biome[mid]);
    let y = s.h[mid].floor() as i32;
    if b.is_water() || !(2..=400).contains(&y)
        || s.h.iter().any(|&v| v < 1.0 || (v - y as f32).abs() > 7.0)
    { return None; }
    let kind = choose(b, mix(x, 853, z, g.seed));
    Some(Site { x, z, y, kind, hash: mix(x, 857, z, g.seed) })
}

pub(super) fn site(g: &Generator, i: i32, j: i32) -> Option<Site> {
    let (x, z) = center(g, i, j)?;
    survey(g, x, z)
}

pub(super) fn near(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, mut visit: impl FnMut(Site)) {
    if !g.has_vigils() { return; }
    // A graded bank stays strictly inside its own cell.
    for j in z0.div_euclid(CELL)..=z1.div_euclid(CELL) {
        for i in x0.div_euclid(CELL)..=x1.div_euclid(CELL) {
            if let Some((x, z)) = center(g, i, j)
                && x + BLEND >= x0 && x - BLEND <= x1 && z + BLEND >= z0 && z - BLEND <= z1
                && let Some(s) = survey(g, x, z)
            { visit(s); }
        }
    }
}

/// Nearest of every kind in a single expanding survey, for the travel journal.
/// Once an entire cell lies outside the longest current route it cannot win.
pub fn routes(g: &Generator, x: i32, z: i32) -> [Option<Site>; Ruin::COURTS.len()] {
    let mut best = [None; Ruin::COURTS.len()];
    if !g.has_vigils() || g.dimension != Dimension::Surface { return best }
    let mut lengths = [i64::MAX; Ruin::COURTS.len()];
    let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    for r in 0..=6400 / CELL {
        for j in -r..=r {
            for i in -r..=r {
                if i.abs().max(j.abs()) != r { continue; }
                let Some(s) = site(g, cx + i, cz + j) else { continue };
                let k = Ruin::COURTS.iter().position(|&t| t == s.kind).unwrap();
                let d = i64::from(s.x - x).pow(2) + i64::from(s.z - z).pow(2);
                if d < lengths[k] {
                    lengths[k] = d;
                    best[k] = Some(s);
                }
            }
        }
        let edge = i64::from(r * CELL).pow(2);
        if lengths.iter().all(|d| *d <= edge) { break }
    }
    best
}
