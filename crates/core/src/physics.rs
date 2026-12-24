//! Moving boxes through the block world, and looking at it.

use crate::block::{self, Model, Shape, State, id, id_of, meta_of, reg};
use crate::chunk::{ColPos, Y_MAX};
use crate::world::World;
use glam::DVec3;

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
    let s = w.get(x, y, z);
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

fn gather(w: &World, lo: DVec3, hi: DVec3, out: &mut Vec<(DVec3, DVec3)>) {
    out.clear();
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
            for y in a.y - 1..=b.y {
                let s = match col {
                    Some(c) if y < Y_MAX => c.col.get((x & 31) as usize, y, (z & 31) as usize),
                    _ => w.get(x, y, z),
                };
                let f = r.flags(s);
                if f & block::F_SOLID == 0 {
                    continue;
                }
                if f & (block::F_OPAQUE | block::F_LEAVES | block::F_GLASS) != 0 {
                    let l = DVec3::new(x as f64, y as f64, z as f64);
                    out.push((l, l + 1.0));
                } else {
                    solid_boxes(w, x, y, z, |l, h| out.push((l, h)));
                }
            }
        }
    }
}

/// Shorten a move along one axis so the box does not enter anything.
fn clip(boxes: &[(DVec3, DVec3)], lo: DVec3, hi: DVec3, axis: usize, mut d: f64) -> f64 {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    const SKIN: f64 = 1e-7;
    for (l, h) in boxes {
        if hi[u] <= l[u] + SKIN || lo[u] >= h[u] - SKIN || hi[v] <= l[v] + SKIN || lo[v] >= h[v] - SKIN {
            continue;
        }
        if d > 0.0 && hi[axis] <= l[axis] + SKIN {
            d = d.min((l[axis] - hi[axis]).max(0.0));
        } else if d < 0.0 && lo[axis] >= h[axis] - SKIN {
            d = d.max((h[axis] - lo[axis]).min(0.0));
        }
    }
    d
}

impl Body {
    pub fn bounds(&self, p: DVec3) -> (DVec3, DVec3) {
        (p - DVec3::new(self.half, 0.0, self.half), p + DVec3::new(self.half, self.height, self.half))
    }

    /// Whether the box overlaps anything solid.
    pub fn stuck(&self, w: &World, p: DVec3) -> bool {
        let (lo, hi) = self.bounds(p);
        let mut b = Vec::new();
        gather(w, lo, hi, &mut b);
        b.iter().any(|(l, h)| (0..3).all(|a| lo[a] < h[a] - 1e-6 && hi[a] > l[a] + 1e-6))
    }

    /// Slide by `d`, stepping up small ledges when grounded.
    pub fn slide(&self, w: &World, p: DVec3, d: DVec3, grounded: bool, scratch: &mut Vec<(DVec3, DVec3)>) -> (DVec3, Contact) {
        let (lo, hi) = self.bounds(p);
        let reach_up = if grounded { self.step } else { 0.0 };
        gather(w, lo + d.min(DVec3::ZERO) - 0.01, hi + d.max(DVec3::ZERO) + DVec3::new(0.01, reach_up + 0.01, 0.01), scratch);
        let go = |lo: DVec3, hi: DVec3, d: DVec3| {
            let mut m = DVec3::ZERO;
            m.y = clip(scratch, lo, hi, 1, d.y);
            let (lo, hi) = (lo + DVec3::Y * m.y, hi + DVec3::Y * m.y);
            // Resolve the longer horizontal axis first to slide along corners.
            let order = if d.x.abs() > d.z.abs() { [0, 2] } else { [2, 0] };
            let (mut lo, mut hi) = (lo, hi);
            for a in order {
                let k = clip(scratch, lo, hi, a, d[a]);
                m[a] = k;
                lo[a] += k;
                hi[a] += k;
            }
            m
        };
        let mut m = go(lo, hi, d);
        let blocked = |m: DVec3| (m.x - d.x).abs() > 1e-9 || (m.z - d.z).abs() > 1e-9;
        if reach_up > 0.0 && blocked(m) {
            // Try again from a little higher, then settle back down.
            let up = clip(scratch, lo, hi, 1, reach_up);
            let lift = DVec3::Y * up;
            let mut s = go(lo + lift, hi + lift, DVec3::new(d.x, 0.0, d.z));
            let down = clip(scratch, lo + lift + s, hi + lift + s, 1, -up);
            s.y = up + down;
            if s.x * s.x + s.z * s.z > m.x * m.x + m.z * m.z + 1e-9 {
                m = s;
            }
        }
        let c = Contact { floor: d.y < 0.0 && m.y > d.y + 1e-9, ceiling: d.y > 0.0 && m.y < d.y - 1e-9, wall: blocked(m) };
        (p + m, c)
    }

    /// Fluid at the body: the block id and how deep the feet are.
    pub fn fluid(&self, w: &World, p: DVec3) -> Option<(u16, f64)> {
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        let mut found = None;
        let col = &w.column(x, z)?.col;
        for y in p.y.floor() as i32..=(p.y + self.height).floor() as i32 {
            // Dry cells, the usual case, are settled without a second lookup.
            if crate::mesh::fluid_in(col.get((x & 31) as usize, y, (z & 31) as usize)).is_none() {
                continue;
            }
            if let Some((f, top)) = fluid_top(w, x, y, z) {
                if top > p.y {
                    found = Some((f, top - p.y));
                }
            }
        }
        found
    }
}

/// Fluid in a cell and the height of its surface.
pub fn fluid_top(w: &World, x: i32, y: i32, z: i32) -> Option<(u16, f64)> {
    let s = w.get(x, y, z);
    let f = crate::mesh::fluid_in(s)?;
    let covered = crate::mesh::fluid_in(w.get(x, y + 1, z)) == Some(f);
    let h = if covered || id_of(s) != f { 1.0 } else { crate::mesh::fluid_height(s) as f64 / 8.0 };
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

/// First block along a ray. `fluids` makes water count as solid.
pub fn raycast(w: &World, from: DVec3, dir: DVec3, reach: f64, fluids: bool) -> Option<Hit> {
    let dir = dir.normalize();
    let mut c = from.floor().as_ivec3();
    let step = dir.signum().as_ivec3();
    let inv = DVec3::new(1.0 / dir.x, 1.0 / dir.y, 1.0 / dir.z);
    let edge = |a: usize| if dir[a] > 0.0 { c[a] as f64 + 1.0 - from[a] } else { from[a] - c[a] as f64 };
    let mut t = DVec3::new(edge(0), edge(1), edge(2)) * inv.abs();
    for a in 0..3 {
        if dir[a] == 0.0 {
            t[a] = f64::INFINITY;
        }
    }
    let r = reg();
    loop {
        let s = w.get(c.x, c.y, c.z);
        let shape = r.def(s).shape;
        let whole = matches!(shape, Shape::Cube | Shape::Leaves | Shape::Glass) || (fluids && shape == Shape::Fluid && meta_of(s) == 0);
        let mut best: Option<Hit> = None;
        let base = c.as_dvec3();
        let mut test = |lo: DVec3, hi: DVec3| {
            // Slab test, remembering which side the ray came in through.
            let (mut near, mut far, mut face) = (f64::NEG_INFINITY, f64::INFINITY, 0);
            for a in 0..3 {
                let (mut t0, mut t1) = ((lo[a] - from[a]) * inv[a], (hi[a] - from[a]) * inv[a]);
                if dir[a] == 0.0 {
                    if from[a] < lo[a] || from[a] > hi[a] {
                        return;
                    }
                    continue;
                }
                if t0 > t1 {
                    std::mem::swap(&mut t0, &mut t1);
                }
                if t0 > near {
                    near = t0;
                    face = a * 2 + (dir[a] > 0.0) as usize;
                }
                far = far.min(t1);
            }
            if near <= far && far >= 0.0 && near.max(0.0) <= reach && best.is_none_or(|b| near < b.distance) {
                let d = near.max(0.0);
                best = Some(Hit { block: c.to_array(), face, point: from + dir * d, distance: d });
            }
        };
        if whole {
            test(base, base + 1.0);
        } else if !matches!(shape, Shape::Air | Shape::Fluid) {
            if matches!(shape, Shape::Cross) {
                test(base + DVec3::new(0.15, 0.0, 0.15), base + DVec3::new(0.85, 0.85, 0.85));
            } else if matches!(shape, Shape::Pad) {
                test(base, base + DVec3::new(1.0, 0.15, 1.0));
            } else {
                let j = joins(w, c.x, c.y, c.z, s);
                for k in block::cuboids(s, j).as_slice() {
                    test(base + DVec3::from_array(k.min.map(|v| v as f64 / 8.0)), base + DVec3::from_array(k.max.map(|v| v as f64 / 8.0)));
                }
            }
        }
        if best.is_some() {
            return best;
        }
        let a = if t.x < t.y && t.x < t.z { 0 } else if t.y < t.z { 1 } else { 2 };
        if t[a] > reach {
            return None;
        }
        c[a] += step[a];
        t[a] += inv[a].abs();
    }
}

/// Whether two points can see each other past solid blocks.
pub fn sight(w: &World, a: DVec3, b: DVec3) -> bool {
    let d = b - a;
    let len = d.length();
    len < 0.01 || raycast(w, a, d, len, false).is_none_or(|h| !reg().opaque(w.get(h.block[0], h.block[1], h.block[2])))
}

/// Something one can climb is touching the body.
pub fn climbable(w: &World, p: DVec3) -> bool {
    let c = (p + DVec3::Y * 0.3).floor().as_ivec3();
    let s = w.get(c.x, c.y, c.z);
    reg().def(s).climbable || id_of(s) == id::HANGING_VINE
}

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
