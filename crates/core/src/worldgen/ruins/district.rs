//! Regional works use an independent, denser grid. Decide on a site from a
//! fixed survey, never from the resolution or boundaries of the caller's tile.
use super::{Generator, Ruin, Site, Surface};
use crate::noise::{mix, smooth};
use crate::worldgen::surface::Biome;

pub(super) const CELL: i32 = 152;
pub(super) const BLEND: i32 = 21;

/// Common landmarks share a climate with rarer neighbours.
fn choose(b: Biome, roll: u32) -> Ruin {
    use Biome::*;
    use Ruin::*;
    let choices = match b {
        BlossomVale => [OrchardInn, Glasshouse, MoonShrine, Windmill],
        Amberwood | Emberfall => [OrchardInn, Archive, Windmill, Caravanserai],
        WillowMarsh | Mirefen => [Apothecary, Glasshouse, Bathhouse, MoonShrine],
        HeatherMoors | Highlands => [Abbey, Windmill, Lodge, Beacon],
        CloudForest | MossKarst => [Glasshouse, Apothecary, Archive, Bathhouse],
        Duskwood => [Archive, Apothecary, MoonShrine, Lodge],
        MoonGrove => [MoonShrine, Archive, Apothecary, Abbey],
        Sunsteppe | OchreDunes => [Caravanserai, SunTemple, Bathhouse, Windmill],
        RedCanyon | Stairlands => [SunTemple, Caravanserai, Beacon, Bathhouse],
        GlassDesert | Saltpans => [Bathhouse, Caravanserai, SunTemple, Beacon],
        AshBarrens => [Beacon, SunTemple, Caravanserai, Abbey],
        SilverTaiga | Frostfell => [Lodge, Beacon, Abbey, Archive],
        GlacierBasin | Whitecrown | Crags => [Beacon, Lodge, Abbey, MoonShrine],
        ChalkDowns | Beach => [Windmill, Abbey, Glasshouse, OrchardInn],
        Sunmead => [Windmill, OrchardInn, Glasshouse, Abbey],
        River | Shelf | Abyss | Shoals | KelpForest | PrismReef => unreachable!("marine site"),
    };
    choices[match roll & 7 {
        0..=2 => 0,
        3..=4 => 1,
        5..=6 => 2,
        _ => 3,
    }]
}

pub(super) fn center(g: &Generator, cx: i32, cz: i32) -> (i32, i32, u32) {
    let h = mix(cx, 629, cz, g.seed);
    let at = |v, r: u32| v * CELL + BLEND + 3 + (r % (CELL - 2 * BLEND - 6) as u32) as i32;
    (
        at(cx, h & 0xffff),
        at(cz, h >> 16),
        mix(cx, 631, cz, g.seed),
    )
}

fn survey(g: &Generator, x: i32, z: i32, hash: u32) -> Option<Site> {
    // Even an unsuitable older ruin reserves its plot. This keeps both grids
    // independent and avoids a second terrain survey for the exclusion test.
    let gap = BLEND + super::REACH + 3;
    for cz in (z - gap).div_euclid(super::CELL)..=(z + gap).div_euclid(super::CELL) {
        for cx in (x - gap).div_euclid(super::CELL)..=(x + gap).div_euclid(super::CELL) {
            if let Some((rx, rz, _)) = super::center(g, cx, cz)
                && (x - rx).abs().max((z - rz).abs()) <= gap
            {
                return None;
            }
        }
    }
    let s = g.surface(x as f64 - 15.5, z as f64 - 15.5, 4.0, 9);
    if s.max_rough > 0.0 || s.has_isles {
        return None;
    }
    let (lo, hi) =
        s.h.iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let mid = s.at(4, 4);
    let b = Biome::from_u8(s.biome[mid]);
    let elevation = s.h[mid].floor() as i32;
    let (kind, y) = if b.is_water() {
        if b == Biome::River || hi > -1.5 || hi - lo > 15.0 || s.heat.iter().any(|&v| v < -0.2) {
            return None;
        }
        match elevation {
            -12..=-4 if hash & 3 != 0 => (Ruin::Lighthouse, 0),
            -34..=-14 if hash & 1 == 0 => {
                let temple = if matches!(b, Biome::PrismReef | Biome::Shoals) {
                    hash & 6 != 0
                } else {
                    hash & 6 == 0
                };
                (
                    if temple {
                        Ruin::TideTemple
                    } else {
                        Ruin::Shipwreck
                    },
                    elevation,
                )
            }
            _ => return None,
        }
    } else {
        if lo < 1.0 || hi - lo > 6.5 || hi > 410.0 {
            return None;
        }
        (choose(b, hash >> 8), elevation)
    };
    Some(Site {
        x,
        y,
        z,
        kind,
        hash,
    })
}

pub(super) fn site(g: &Generator, cx: i32, cz: i32) -> Option<Site> {
    let (x, z, hash) = center(g, cx, cz);
    let candidate = survey(g, x, z, hash)?;
    // Break up repeated skylines along a single coast or valley. Compare
    // raw candidates so the result is independent of generation order.
    for j in cz - 1..=cz + 1 {
        for i in cx - 1..=cx + 1 {
            let (u, v, priority) = center(g, i, j);
            if (priority, i, j) < (hash, cx, cz)
                && (x - u).pow(2) + (z - v).pow(2) < 198 * 198
                && survey(g, u, v, priority).is_some_and(|s| s.kind == candidate.kind)
            {
                return None;
            }
        }
    }
    Some(candidate)
}

pub(super) fn near(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, mut visit: impl FnMut(Site)) {
    if !g.expanded {
        return;
    }
    for cz in (z0 - BLEND).div_euclid(CELL)..=(z1 + BLEND).div_euclid(CELL) {
        for cx in (x0 - BLEND).div_euclid(CELL)..=(x1 + BLEND).div_euclid(CELL) {
            let (x, z, _) = center(g, cx, cz);
            if x + BLEND >= x0
                && x - BLEND <= x1
                && z + BLEND >= z0
                && z - BLEND <= z1
                && let Some(s) = site(g, cx, cz)
            {
                visit(s);
            }
        }
    }
}

impl Site {
    /// Project the courtyard and blend its banks back into the hillside.
    /// Keeping this ahead of caves, soil, water and trees avoids buried
    /// doorways, exposed square foundations and severed treetops.
    pub(super) fn grade(self, s: &mut Surface) {
        let blend = if self.kind.court() { super::courts::BLEND } else { BLEND };
        let target = if self.kind == Ruin::Lighthouse {
            -7
        } else {
            self.y
        };
        for iz in 0..s.n {
            let z = (s.z0 + iz as f64 * s.step).floor() as i32;
            if (z - self.z).abs() > blend {
                continue;
            }
            for ix in 0..s.n {
                let x = (s.x0 + ix as f64 * s.step).floor() as i32;
                let d = (x - self.x).abs().max((z - self.z).abs());
                if d > blend {
                    continue;
                }
                let i = s.at(ix, iz);
                let a = smooth(blend as f32, self.kind.radius() as f32, d as f32);
                // Bias into the middle of the voxel so rounding across
                // neighbouring columns cannot punch a hole in the yard.
                s.h[i] += (target as f32 + 0.45 - s.h[i]) * a;
                s.rough[i] *= 1.0 - a;
                // Suppress openings without creating new aquifers below the site.
                s.mouth[i] -= s.mouth[i].max(0.0) * a;
            }
        }
    }

    pub(super) fn reserves(self, x: i32, z: i32) -> bool {
        let (dx, dz) = ((x - self.x).abs(), (z - self.z).abs());
        let radius = self.kind.radius();
        if self.kind == Ruin::MirrorCloister {
            // Frame both faces of the great window with the aisle trees.
            // Taper the ends of the glade inside the existing survey bounds.
            let (across, along) = if self.turn() & 1 == 0 { (dx, dz) } else { (dz, dx) };
            let end = super::courts::BLEND;
            return across <= radius + 4 && along <= end && across + along <= end + radius;
        }
        dx.max(dz) <= radius + 4
    }

    /// Quarter-turn the plan, approach and loot together.
    pub fn project(self, (dx, dy, dz): (i32, i32, i32)) -> (i32, i32, i32) {
        let (u, v) = match self.turn() {
            0 => (dx, dz),
            1 => (-dz, dx),
            2 => (-dx, -dz),
            _ => (dz, -dx),
        };
        (self.x + u, self.y + dy, self.z + v)
    }

    pub fn turn(self) -> u32 {
        if self.kind.regional() {
            self.hash >> 30
        } else {
            0
        }
    }
}
