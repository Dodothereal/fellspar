//! Moving boxes through the block world, and looking at it.

use crate::block::{self, Model, Shape, State, id, id_of, meta_of, reg};
use crate::chunk::{ColPos, Y_MAX};
use crate::world::World;
use glam::DVec3;

mod motion;

/// An upright box: `half` is half its width, feet at the origin.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub half: f64,
    pub height: f64,
    /// Ledges up to this high are climbed without jumping.
    pub step: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Contact {
    pub floor: bool,
    pub ceiling: bool,
    pub wall: bool,
}

/// Solid parts of a block in world space.
pub fn solid_boxes(w: &World, x: i32, y: i32, z: i32, mut f: impl FnMut(DVec3, DVec3)) {
    state_boxes(w, x, y, z, w.get(x, y, z), &mut f);
}

fn state_boxes(w: &World, x: i32, y: i32, z: i32, s: State, f: &mut impl FnMut(DVec3, DVec3)) {
    let r = reg();
    if !r.solid(s) {
        return;
    }
    let base = DVec3::new(x as f64, y as f64, z as f64);
    match r.def(s).shape {
        Shape::Cube | Shape::Leaves | Shape::Glass => f(base, base + 1.0),
        Shape::Air | Shape::Fluid | Shape::Cross | Shape::Pad => {}
        shape => {
            let joins = joins(w, x, y, z, s);
            for c in block::cuboids(s, joins).as_slice() {
                let lo = DVec3::from_array(c.min.map(|v| v as f64 / 8.0));
                let mut hi = DVec3::from_array(c.max.map(|v| v as f64 / 8.0));
                // Rails cannot be hopped over.
                if shape == Shape::Fence {
                    hi.y = 1.5;
                }
                f(base + lo, base + hi);
            }
        }
    }
}

/// Which neighbours a rail or filament connects to.
pub fn joins(w: &World, x: i32, y: i32, z: i32, s: State) -> u8 {
    if !matches!(reg().def(s).shape, Shape::Fence | Shape::Model(Model::Filament)) {
        return 0;
    }
    let mut j = 0;
    for f in [0usize, 1, 4, 5] {
        let d = block::FACE_DIR[f];
        j |= (block::joins_with(s, w.get(x + d[0], y + d[1], z + d[2])) as u8) << f;
    }
    j
}

pub(crate) fn visit_solids(w: &World, lo: DVec3, hi: DVec3, mut visit: impl FnMut(DVec3, DVec3)) {
    let (a, b) = (lo.floor().as_ivec3(), hi.floor().as_ivec3());
    let r = reg();
    let mut at = ColPos::new(i32::MIN, 0);
    let mut col = None;
    for z in a.z..=b.z {
        for x in a.x..=b.x {
            // Neighbouring blocks nearly always share a column.
            let p = ColPos::of_block(x, z);
            if p != at {
                at = p;
                col = w.columns.get(&p);
            }
            // Rails are taller than their cell, so look one block lower.
            for y in a.y.saturating_sub(1)..=b.y.min(Y_MAX - 1) {
                let s = match col {
                    Some(c) => c.col.get((x & 31) as usize, y, (z & 31) as usize),
                    None => id::UNDERBONE,
                };
                let f = r.flags(s);
                if f & block::F_SOLID == 0 || (y < a.y && r.def(s).shape != Shape::Fence) {
                    continue;
                }
                if f & (block::F_OPAQUE | block::F_LEAVES | block::F_GLASS) != 0 {
                    let l = DVec3::new(x as f64, y as f64, z as f64);
                    visit(l, l + 1.0);
                } else {
                    state_boxes(w, x, y, z, s, &mut visit);
                }
            }
        }
    }
}

impl Body {
    pub fn bounds(&self, p: DVec3) -> (DVec3, DVec3) {
        (p - DVec3::new(self.half, 0.0, self.half), p + DVec3::new(self.half, self.height, self.half))
    }

    /// Fluid at the body: the block id and how deep the feet are.
    pub fn fluid(&self, w: &World, p: DVec3) -> Option<(u16, f64)> {
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        let col = &w.column(x, z)?.col;
        let get = |y| col.get((x & 31) as usize, y, (z & 31) as usize);
        // The highest wet cell determines depth. Stay in the same column.
        for y in (p.y.floor() as i32..(p.y + self.height).ceil() as i32).rev() {
            let s = get(y);
            if let Some(f) = crate::mesh::fluid_in(s) {
                let top = y as f64 + surface_height(s, f, get(y + 1));
                return (top > p.y).then_some((f, top - p.y));
            }
        }
        None
    }
}

fn surface_height(s: State, f: u16, above: State) -> f64 {
    if id_of(s) != f || crate::mesh::fluid_in(above) == Some(f) { 1.0 } else { crate::mesh::fluid_height(s) as f64 / 8.0 }
}

/// Fluid in a cell and the height of its surface.
pub fn fluid_top(w: &World, x: i32, y: i32, z: i32) -> Option<(u16, f64)> {
    let s = w.get(x, y, z);
    let f = crate::mesh::fluid_in(s)?;
    let h = surface_height(s, f, w.get(x, y + 1, z));
    Some((f, y as f64 + h))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub block: [i32; 3],
    /// Face index as in [`block::FACE_DIR`].
    pub face: usize,
    pub point: DVec3,
    pub distance: f64,
}

/// First block along a ray. `fluids` also selects collectible fluid sources.
pub fn raycast(w: &World, from: DVec3, dir: DVec3, reach: f64, fluids: bool) -> Option<Hit> {
    cast(w, from, dir, reach, Ray::Pick { fluids })
}

/// Boom cameras, vehicle placement and weapons stop at physical obstacles,
/// including glass, but can pass through grass and other cutout plants.
pub fn solid_ray(w: &World, from: DVec3, dir: DVec3, reach: f64) -> Option<Hit> {
    cast(w, from, dir, reach, Ray::Solid)
}

#[derive(Clone, Copy)]
enum Ray {
    Pick { fluids: bool },
    Solid,
    Sight,
    PlayerSight { underwater: bool },
}

fn cast(w: &World, from: DVec3, dir: DVec3, reach: f64, ray: Ray) -> Option<Hit> {
    if !from.is_finite() || !reach.is_finite() || reach < 0.0 {
        return None;
    }
    let dir = dir.try_normalize()?;
    let mut c = from.floor().as_ivec3();
    let step = dir.signum().as_ivec3();
    let inv = dir.recip();
    let mut t = DVec3::splat(f64::INFINITY);
    for a in 0..3 {
        if dir[a] != 0.0 {
            let edge = if dir[a] > 0.0 { c[a] as f64 + 1.0 - from[a] } else { from[a] - c[a] as f64 };
            t[a] = edge * inv[a].abs();
        }
    }
    let r = reg();
    let mut at = ColPos::of_block(c.x, c.z);
    let mut col = w.columns.get(&at);
    loop {
        let pos = ColPos::of_block(c.x, c.z);
        if at != pos {
            at = pos;
            col = w.columns.get(&pos);
        }
        let s = match col {
            Some(v) => v.col.get((c.x & 31) as usize, c.y, (c.z & 31) as usize),
            None if c.y >= Y_MAX => id::AIR,
            None => id::UNDERBONE,
        };
        let shape = r.def(s).shape;
        let mut best: Option<Hit> = None;
        let base = c.as_dvec3();
        let mut test = |lo: DVec3, hi: DVec3| {
            // Slab test, remembering which side the ray came in through.
            let (mut near, mut far, mut face) = (f64::NEG_INFINITY, f64::INFINITY, 0);
            for a in 0..3 {
                if dir[a] == 0.0 {
                    if from[a] < lo[a] || from[a] >= hi[a] {
                        return;
                    }
                    continue;
                }
                let (mut t0, mut t1) = ((lo[a] - from[a]) * inv[a], (hi[a] - from[a]) * inv[a]);
                if t0 > t1 {
                    std::mem::swap(&mut t0, &mut t1);
                }
                if t0 > near {
                    near = t0;
                    face = a * 2 + (dir[a] > 0.0) as usize;
                }
                far = far.min(t1);
            }
            // Exclude zero-length contacts with the block behind the origin
            // or a neighbour touched only at a grid corner.
            let d = near.max(0.0);
            if d < far && d <= reach && best.is_none_or(|b| d < b.distance) {
                let mut block = c.to_array();
                if matches!(ray, Ray::Solid) && lo.y < base.y { block[1] -= 1; }
                best = Some(Hit { block, face, point: from + dir * d, distance: d });
            }
        };
        // A fence projects half a block into the cell above. Test that
        // extension even when the ray never crosses the fence's own cell.
        if matches!(ray, Ray::Solid) && let Some(v) = col {
            let y = c.y.saturating_sub(1);
            let below = v.col.get((c.x & 31) as usize, y, (c.z & 31) as usize);
            if r.def(below).shape == Shape::Fence {
                state_boxes(w, c.x, y, c.z, below, &mut test);
            }
        }
        match shape {
            Shape::Air => {}
            _ if matches!(ray, Ray::Solid) => {
                state_boxes(w, c.x, c.y, c.z, s, &mut test);
            }
            Shape::Fluid => {
                let blocks = match ray {
                    Ray::Pick { fluids } => fluids && meta_of(s) == 0,
                    Ray::Solid | Ray::Sight => false,
                    Ray::PlayerSight { underwater } => !underwater || id_of(s) != id::WATER,
                };
                if blocks {
                    let height = surface_height(s, id_of(s), w.get(c.x, c.y + 1, c.z));
                    test(base, base + DVec3::new(1.0, height, 1.0));
                }
            }
            // Water plants occupy a full water cell even though the plant itself is a cutout.
            Shape::Cross if matches!(ray, Ray::PlayerSight { underwater: false }) && crate::mesh::submerged(id_of(s)) => {
                test(base, base + 1.0);
            }
            Shape::Leaves if matches!(ray, Ray::Sight) => {}
            _ if !matches!(ray, Ray::Pick { .. }) && (!r.solid(s) || shape == Shape::Glass) => {}
            Shape::Cube | Shape::Leaves | Shape::Glass => test(base, base + 1.0),
            Shape::Cross => test(base + DVec3::new(0.15, 0.0, 0.15), base + DVec3::new(0.85, 0.85, 0.85)),
            Shape::Pad => test(base, base + DVec3::new(1.0, 0.15, 1.0)),
            _ => {
                let j = joins(w, c.x, c.y, c.z, s);
                for k in block::cuboids(s, j).as_slice() {
                    test(base + DVec3::from_array(k.min.map(|v| v as f64 / 8.0)), base + DVec3::from_array(k.max.map(|v| v as f64 / 8.0)));
                }
            }
        }
        if best.is_some() {
            return best;
        }
        let next = t.min_element();
        if next > reach {
            return None;
        }
        for a in 0..3 {
            if t[a] == next {
                c[a] = c[a].checked_add(step[a])?;
                t[a] += inv[a].abs();
            }
        }
    }
}

/// Whether two points can see each other past solid blocks.
pub fn sight(w: &World, a: DVec3, b: DVec3) -> bool {
    let d = b - a;
    let len = d.length();
    len < 0.01 || cast(w, a, d, len, Ray::Sight).is_none()
}

/// Conservative visibility for wildlife surveys. Leaves obscure the view,
/// and water hides a school until the player's eyes are submerged.
pub fn player_sight(w: &World, eye: DVec3, target: DVec3) -> bool {
    let c = eye.floor().as_ivec3();
    let underwater = fluid_top(w, c.x, c.y, c.z).is_some_and(|(f, top)| f == id::WATER && eye.y < top);
    let d = target - eye;
    cast(w, eye, d, d.length(), Ray::PlayerSight { underwater }).is_none()
}

/// Something one can climb is touching the body.
pub fn climbable(w: &World, p: DVec3) -> bool {
    let c = (p + DVec3::Y * 0.3).floor().as_ivec3();
    let s = w.get(c.x, c.y, c.z);
    reg().def(s).climbable || id_of(s) == id::HANGING_VINE
}

#[cfg(test)]
mod regression;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::chunk::*;
    use crate::world::Loaded;
    use std::sync::Arc;

    /// A flat, fully lit stage: rock below y = 0, air above.
    pub fn stage(columns: i32) -> World {
        let mut w = World::new(1);
        let rock = Arc::new(Blocks::Uniform(id::FELLSTONE));
        let air = Arc::new(Blocks::Uniform(id::AIR));
        let bright = Arc::new(Light::Uniform(15));
        let dark = Arc::new(Light::Uniform(0));
        for z in -columns..=columns {
            for x in -columns..=columns {
                let pos = ColPos::new(x, z);
                let below = |s: usize| (s as i32 + SY_MIN) < 0;
                let col = Column {
                    pos,
                    blocks: std::array::from_fn(|s| if below(s) { rock.clone() } else { air.clone() }),
                    sky: Arc::new([0; CS2]),
                    biome: Arc::new([5; CS2]),
                    glow: Arc::new(Vec::new()),
                    wall: 0,
                    shade: None,
                };
                let light = std::array::from_fn(|s| if below(s) { dark.clone() } else { bright.clone() });
                w.columns.insert(pos, Loaded { col: Arc::new(col), light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
            }
        }
        w
    }

    const MAN: Body = Body { half: 0.3, height: 1.8, step: 0.6 };

    #[test]
    fn falls_land_exactly_on_the_floor() {
        let w = stage(0);
        let mut b = vec![];
        let (p, c) = MAN.slide(&w, DVec3::new(4.5, 2.0, 4.5), DVec3::new(0.0, -5.0, 0.0), false, &mut b);
        assert!(p.y.abs() < 1e-9 && c.floor && !c.wall);
    }

    #[test]
    fn walls_stop_and_slabs_do_not() {
        let mut w = stage(0);
        w.set(8, 0, 4, id::MARBLE);
        w.set(8, 1, 4, id::MARBLE);
        let slab = reg().slab_of(id::FELL_BRICK).unwrap();
        w.set(8, 0, 10, slab);
        let mut b = vec![];
        let (p, c) = MAN.slide(&w, DVec3::new(7.0, 0.0, 4.5), DVec3::new(2.0, -0.01, 0.0), true, &mut b);
        assert!(c.wall && (p.x - 7.7).abs() < 1e-6, "{p}");
        let (p, c) = MAN.slide(&w, DVec3::new(7.0, 0.0, 10.5), DVec3::new(1.0, -0.01, 0.0), true, &mut b);
        assert!(!c.wall && (p.y - 0.5).abs() < 1e-6 && (p.x - 8.0).abs() < 1e-6, "{p}");
    }

    #[test]
    fn random_moves_never_end_inside_rock() {
        let mut w = stage(0);
        let mut h = 3u32;
        let mut next = || {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            h >> 8
        };
        for _ in 0..900 {
            let (x, y, z) = (next() as i32 % 30 + 1, next() as i32 % 6, next() as i32 % 30 + 1);
            let b = [id::MARBLE, reg().slab_of(id::RUBBLE).unwrap(), reg().stair_of(id::RUBBLE).unwrap(), reg().fence_of(id::RUBBLE).unwrap()][next() as usize % 4];
            w.set(x, y, z, b);
        }
        let mut buf = vec![];
        for _ in 0..3000 {
            let mut p = DVec3::new(2.0 + next() as f64 % 28.0, 1.0 + (next() % 600) as f64 / 100.0, 2.0 + next() as f64 % 28.0);
            if MAN.stuck(&w, p) {
                continue;
            }
            for _ in 0..12 {
                let r = |n: u32| (n % 2000) as f64 / 1000.0 - 1.0;
                let d = DVec3::new(r(next()), r(next()), r(next()));
                p = MAN.slide(&w, p, d, next() % 2 == 0, &mut buf).0;
                assert!(!MAN.stuck(&w, p), "stuck at {p}");
            }
        }
    }

    #[test]
    fn rays_report_block_and_face() {
        let mut w = stage(0);
        w.set(10, 3, 5, id::MARBLE);
        let h = raycast(&w, DVec3::new(5.5, 3.5, 5.5), DVec3::X, 10.0, false).unwrap();
        assert_eq!((h.block, h.face), ([10, 3, 5], 1));
        assert!((h.distance - 4.5).abs() < 1e-9);
        let h = raycast(&w, DVec3::new(5.2, 4.0, 5.7), DVec3::new(0.1, -1.0, 0.05), 10.0, false).unwrap();
        assert_eq!((h.block[1], h.face), (-1, 2));
        assert!(raycast(&w, DVec3::new(5.5, 3.5, 5.5), DVec3::Y, 10.0, false).is_none());
    }
}
