//! The two outlying realms share a vertical profile sampler. A survey pixel,
//! a full column and a distant voxel all ask about the same world coordinates.
//! No generation decisions depend on a neighbour being resident.

mod aether;
mod cinder;
mod ironworks;
mod monuments;
mod starfall;

pub(super) use cinder::STRATA_BASE;

use super::flora::{self, Canvas};
use super::surface::{Biome, Surface};
use super::{Dimension, Generator};
use crate::block::{id, reg};
use crate::chunk::ColPos;
use crate::item::{Stack, it};
use crate::noise::{mix, smooth, unit};
use glam::DVec3;

/// Solid ground is [bottom, top). An empty interval is genuine open sky.
/// A crossing can have a lava channel or empty space underneath it.
#[derive(Clone, Copy)]
pub(super) struct Profile {
    pub top: i32,
    pub bottom: i32,
    pub biome: Biome,
    cap: u16,
    strata: i32,
    bridge: Option<Bridge>,
}

#[derive(Clone, Copy)]
struct Bridge {
    from: i32,
    to: i32,
    side: i32,
    along: i32,
    length: i32,
    sag: i32,
}

impl Bridge {
    fn deck(self, offset: i32) -> i32 {
        let length = self.length;
        let t = (self.along + offset).clamp(0, length);
        let h = self.from * (length - t) + self.to * t;
        let sag = 4 * self.sag * t * (length - t);
        (h * length - sag + length * length / 2) / (length * length)
    }
}

impl Profile {
    pub fn height(self) -> i32 {
        self.bridge.map_or(self.top, |b| b.deck(0))
    }

    #[inline]
    pub fn paint(self, g: &Generator, x: i32, z: i32, step: i32, put: impl FnMut(i32, u16)) {
        if g.dimension == Dimension::Cinder {
            cinder::paint(self, g, x, z, step, put);
        } else {
            aether::paint(self, g.seed, x, z, step, put);
        }
    }
}

pub(super) fn sample(g: &Generator, x: i32, z: i32) -> Profile {
    coarse(g, x, z, 1)
}

pub(super) fn coarse(g: &Generator, x: i32, z: i32, step: i32) -> Profile {
    match g.dimension {
        Dimension::Aether => aether::sample(g.seed, x, z, step, g.has_vigils()),
        Dimension::Cinder => cinder::sample(g.seed, x, z, step, g.has_vigils()),
        Dimension::Surface => unreachable!(),
    }
}

/// Smooth signed value noise. Keep the lattice coordinates integral even at
/// the outer edges of a world, and evaluate only the local offset in f32.
#[inline]
fn noise(seed: u32, x: i32, z: i32, size: i32) -> f32 {
    let (a, b) = (x.div_euclid(size), z.div_euclid(size));
    let ease = |q: i32| smooth(0.0, size as f32, q.rem_euclid(size) as f32);
    let (u, v) = (ease(x), ease(z));
    let row = |j| {
        let l = unit(mix(a, size, j, seed));
        l + u * (unit(mix(a + 1, size, j, seed)) - l)
    };
    let lo = row(b);
    2.0 * (lo + v * (row(b + 1) - lo)) - 1.0
}

pub(super) fn surface(g: &Generator, x0: f64, z0: f64, step: f64, n: usize) -> Surface {
    let m = n * n;
    let sky = g.dimension == Dimension::Aether;
    let mut s = Surface {
        x0,
        z0,
        n,
        step,
        h: Vec::with_capacity(m),
        biome: Vec::with_capacity(m),
        rough: vec![0.0; m],
        grove: vec![0.0; m],
        patch: vec![0.0; m],
        mouth: vec![0.0; m],
        isle_top: Vec::new(),
        isle_bottom: Vec::new(),
        has_isles: false,
        heat: vec![if sky { -0.08 } else { 0.6 }; m],
        max_rough: 0.0,
    };
    for iz in 0..n {
        let z = (z0 + iz as f64 * step).floor() as i32;
        for ix in 0..n {
            let x = (x0 + ix as f64 * step).floor() as i32;
            let p = sample(g, x, z);
            s.h.push(p.height() as f32);
            s.biome.push(p.biome as u8);
            if sky {
                s.isle_top.push(p.top as f32);
                s.isle_bottom.push(p.bottom as f32);
                s.has_isles |= p.top > p.bottom;
            }
        }
    }
    s
}

/// A fallback for callers returning without an existing Surface spawn. Check
/// actual blocks, since a promising patch on a map can be under a tree.
pub(super) fn surface_arrival(g: &Generator) -> DVec3 {
    for k in 0..4096 {
        // Widen the search quickly once beyond the starting coastline.
        let a = k as f64 * 2.399_963;
        let r = 28.0 * (k as f64).sqrt() + (k - 512).max(0) as f64 * 64.0;
        let (x, z) = ((a.cos() * r).floor() as i32, (a.sin() * r).floor() as i32);
        let s = g.surface(x as f64 + 0.5, z as f64 + 0.5, 1.0, 5);
        let y = s.h[0].floor() as i32;
        if y < 4 || s.h.iter().any(|h| (h - s.h[0]).abs() > 2.5) {
            continue;
        }
        let c = super::column::generate(g, ColPos::of_block(x, z));
        let (u, v) = ((x & 31) as usize, (z & 31) as usize);
        if reg().opaque(c.get(u, y - 1, v)) && (y..=y + 2).all(|j| c.get(u, j, v) == id::AIR) {
            return DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5);
        }
    }
    let origin = super::column::generate(g, ColPos::new(0, 0));
    DVec3::new(0.5, origin.sky[0] as f64, 0.5)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Landmark {
    Observatory,
    Carillon,
    Foundry,
    Kilns,
    Mine,
}

/// Centre of a work of architecture with a level court.
#[derive(Clone, Copy)]
struct Site {
    kind: Landmark,
    x: i32,
    y: i32,
    z: i32,
    hash: u32,
}

impl Site {
    fn coffer(self) -> (i32, i32, i32) {
        (self.x + 3, self.y, self.z + 2)
    }
}

fn sites(g: &Generator, x: i32, z: i32, extent: i32, mut visit: impl FnMut(Site)) {
    let overlaps = |s: Site| (x - 16..=x + extent + 16).contains(&s.x) && (z - 16..=z + extent + 16).contains(&s.z);
    if g.dimension == Dimension::Cinder && overlaps(cinder::MINE) {
        visit(cinder::MINE);
    }
    type Locate = fn(u32, i32, i32) -> Option<Site>;
    let (w, offset, site): (i32, i32, Locate) = match g.dimension {
        Dimension::Aether => (aether::CELL, aether::OFFSET, aether::site),
        Dimension::Cinder => (cinder::CELL, cinder::OFFSET, cinder::site),
        Dimension::Surface => unreachable!(),
    };
    for j in (z - offset - w / 2).div_euclid(w)..=(z + extent - offset + w / 2).div_euclid(w) {
        for i in (x - w / 2).div_euclid(w)..=(x + extent + w / 2).div_euclid(w) {
            if g.dimension == Dimension::Aether && g.has_vigils() && (i, j) == (-1, 0) {
                continue;
            }
            if let Some(s) = site(g.seed, i, j)
                && overlaps(s)
            {
                visit(s);
            }
        }
    }
}

impl Generator {
    /// The western crossing runs on every seed, straight from the landing.
    pub fn starfall(&self) -> Option<super::ruins::Site> {
        (self.dimension == Dimension::Aether && self.has_vigils()).then(|| aether::palace(self.seed))
    }

    /// The other end of the crystal mine road, west of the Cinderdeep landing.
    pub fn ironworks(&self) -> Option<super::ruins::Site> {
        (self.dimension == Dimension::Cinder && self.has_vigils()).then(|| cinder::ironworks(self.seed))
    }

    fn realm_court(&self) -> Option<super::ruins::Site> {
        self.starfall().or_else(|| self.ironworks())
    }

    fn court_near(&self, x: i32, z: i32, extent: i32) -> Option<super::ruins::Site> {
        self.realm_court().filter(|s| {
            let r = s.kind.radius();
            (x - r..=x + extent + r).contains(&s.x) && (z - r..=z + extent + r).contains(&s.z)
        })
    }

    /// Survey the same sites the terrain builder uses, without loading columns.
    /// Callers handle map visibility and any fog of exploration.
    pub fn landmarks(&self, x: i32, z: i32, extent: i32, mut visit: impl FnMut(i32, i32, &'static str)) {
        if self.dimension == Dimension::Surface {
            super::ruins::near(self, x, z, x + extent, z + extent, |s| visit(s.x, s.z, s.kind.name()));
        } else {
            if let Some(s) = self.court_near(x, z, extent) { visit(s.x, s.z, s.kind.name()); }
            sites(self, x, z, extent, |s| {
                visit(s.x, s.z, match s.kind {
                    Landmark::Observatory => "Observatory",
                    Landmark::Carillon => "Carillon",
                    Landmark::Foundry => "Lost foundry",
                    Landmark::Kilns => "Kilns",
                    Landmark::Mine => "Crystal mine",
                });
            });
        }
    }
}

pub(super) fn loot(g: &Generator, x: i32, y: i32, z: i32) -> Option<Vec<Stack>> {
    if let Some(s) = g.ironworks() && s.project((16, 0, 5)) == (x, y, z) {
        return Some(vec![
            Stack::new(it::TONIC, 2), Stack::new(it::ROAST_HAUNCH, 8), Stack::new(it::ARROW, 8),
            Stack::new(it::IRON_BLADE, 1), Stack::new(it::COPPER_BAR, 2),
        ]);
    }
    if let Some(s) = g.starfall() && s.project((14, 0, 4)) == (x, y, z) {
        return Some(vec![
            Stack::new(it::DOWN, 6), Stack::new(it::TONIC, 4),
            Stack::new(it::ARROW, 36), Stack::new(it::BARLEY_LOAF, 4),
        ]);
    }
    let mut found = None;
    sites(g, x, z, 0, |s| {
        if s.coffer() != (x, y, z) {
            return;
        }
        let mut items = vec![Stack::new(it::BARLEY_LOAF, 2), Stack::new(it::FELLSPAR, 1 + (s.hash & 3) as u16)];
        if g.dimension == Dimension::Cinder {
            items.push(Stack::new(it::SUNMETAL_BAR, 2));
            items.push(Stack::new(it::TONIC, 1));
        } else {
            items.push(Stack::new(it::LUMEN_DUST, 5));
            items.push(Stack::new(id::LANTERN_CYAN, 2));
        }
        match s.kind {
            Landmark::Mine => items.push(Stack::new(it::IRON_PICK, 1)),
            Landmark::Carillon => items.push(Stack::new(id::CHIME, 1)),
            _ => {}
        }
        if s.hash >> 12 & 3 == 0 {
            items.push(Stack::new(it::STARSTEEL_BAR, 1));
        }
        found = Some(items);
    });
    found
}

/// Decorate from world-space origins, including neighbours reaching into this
/// square. At a distance stamps are clipped by the existing coarse canvas.
pub(super) fn stamp(g: &Generator, x: i32, z: i32, width: i32, level: u32, c: &mut impl Canvas) {
    let court = g.realm_court();
    if level <= 2 {
        const SPACING: i32 = 7;
        let cells = |v: i32| (v - flora::REACH).div_euclid(SPACING)..=(v + width + flora::REACH).div_euclid(SPACING);
        for j in cells(z) {
            for i in cells(x) {
                let h = mix(i, 391, j, g.seed);
                if h & 1 == 0 {
                    continue;
                }
                let (u, v) = (i * SPACING + (h >> 8) as i32 % SPACING, j * SPACING + (h >> 16) as i32 % SPACING);
                if court.is_some_and(|s| (u - s.x).abs().max((v - s.z).abs()) <= s.kind.radius() + flora::REACH) {
                    continue;
                }
                let p = sample(g, u, v);
                if p.bridge.is_some() || p.top <= 1 {
                    continue;
                }
                let t = if g.dimension == Dimension::Aether { aether::tree(g.seed, u, v, p, h) } else { cinder::tree(g, u, v, p, h) };
                if let Some(t) = t {
                    flora::grow(c, t, u, p.top, v, h);
                }
            }
        }
    }
    if level <= 3 {
        if x <= 5 && z <= 5 && x + width >= -5 && z + width >= -5 {
            monuments::landing(c, g.dimension == Dimension::Aether, sample(g, 0, 0).height());
        }
        sites(g, x, z, width, |s| monuments::build(c, s));
        if let Some(s) = g.court_near(x, z, width) {
            let mut place = |u, v, w, block| c.put(s.x + u, s.y + v, s.z + w, block, false);
            if g.dimension == Dimension::Cinder {
                ironworks::build(s.hash, &mut place);
            } else {
                starfall::build(s.hash, &mut place);
            }
        }
    }
}

#[cfg(test)]
mod tests;
