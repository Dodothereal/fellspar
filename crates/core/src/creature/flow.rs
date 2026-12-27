//! Reverse walking routes shared by all hunters. A local column fits in
//! one bit per height, so each piece of terrain need only be read once.

use super::{DVec3, World, id, reg};
use crate::block::{Model, Shape, State, id_of};
use crate::chunk::{Blocks, CS, CS2, section_of, vi};
use std::collections::VecDeque;

const SIDE: i32 = 64;
const HEIGHT: i32 = 24;
const AREA: usize = (SIDE * SIDE) as usize;
const UNREACHED: u8 = 255;
const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Clone, Copy)]
struct Profile {
    blocked: u32,
    /// Walkable foot heights that have not yet been queued.
    available: u32,
}

impl Profile {
    const UNKNOWN: Self = Self { blocked: 0, available: u32::MAX };

    fn read(w: &World, x: i32, base: i32, z: i32) -> Self {
        let Some(col) = w.column(x, z).filter(|c| c.light.is_some()) else {
            return Self { blocked: u32::MAX, available: 0 };
        };
        let r = reg();
        let mut blocked = 0;
        let mut support = 0;
        let mut classify = |state: State, mask: u32| {
            if r.solid(state) {
                blocked |= mask;
                if !matches!(r.def(state).shape, Shape::Fence | Shape::Model(Model::Door)) {
                    support |= mask;
                }
            } else if id_of(state) == id::EMBERFLOW {
                // Heat blocks passage but is never a floor.
                blocked |= mask;
            } else if crate::mesh::fluid_in(state) == Some(id::WATER) {
                // Route along the surface, not through every layer of a lake.
                blocked |= mask;
                support |= mask;
            }
        };
        // Most columns cross only one or two sections. Classify a uniform
        // run in one operation, and index mixed sections without redoing
        // the section lookup for each height.
        let (lx, lz) = (x as usize & (CS - 1), z as usize & (CS - 1));
        let mut y = 0;
        while y < HEIGHT {
            let ly = (base + y) as usize & (CS - 1);
            let count = (HEIGHT - y).min((CS - ly) as i32);
            let mask = ((1 << count) - 1) << y;
            match section_of(base + y).map(|s| col.col.blocks[s].as_ref()) {
                Some(Blocks::Uniform(state)) => classify(*state, mask),
                Some(blocks) => {
                    let start = vi(lx, ly, lz);
                    for i in 0..count {
                        classify(blocks.get(start + i as usize * CS2), 1 << (y + i));
                    }
                }
                None => classify(col.col.get(lx, base + y, lz), mask),
            }
            y += count;
        }
        let available = (support << 1) & !(blocked | (blocked >> 1)) & ((1 << (HEIGHT - 2)) - 1);
        Self { blocked, available }
    }
}

/// Walking distances and first steps toward the player. A route byte holds
/// distance (0..=60) in its upper six bits and a cardinal direction below.
pub struct FlowField {
    origin: [i32; 3],
    routes: Vec<u8>,
    columns: Vec<Profile>,
    queue: VecDeque<(i32, i32, i32)>,
}

impl Default for FlowField {
    fn default() -> Self {
        Self { origin: [0; 3], routes: vec![UNREACHED; AREA * HEIGHT as usize], columns: vec![Profile::UNKNOWN; AREA], queue: VecDeque::new() }
    }
}

#[inline]
fn column(x: i32, z: i32) -> usize {
    (z * SIDE + x) as usize
}

impl FlowField {
    pub fn rebuild(&mut self, w: &World, player: DVec3) {
        let c = player.floor().as_ivec3();
        self.origin = [c.x - SIDE / 2, c.y - HEIGHT / 2, c.z - SIDE / 2];
        self.routes.fill(UNREACHED);
        self.columns.fill(Profile::UNKNOWN);
        self.queue.clear();
        let [ox, oy, oz] = self.origin;

        // Project a jumping player down to the first actual floor. Never
        // seed a route in mid-air or on the far side of a dangerous surface.
        let center = column(SIDE / 2, SIDE / 2);
        let mut start = Profile::read(w, c.x, oy, c.z);
        let floor = start.blocked & ((1 << (HEIGHT / 2 + 1)) - 1);
        let y = (u32::BITS - floor.leading_zeros()) as i32;
        if start.available & (1 << y) == 0 {
            return;
        }
        start.available &= !(1 << y);
        self.columns[center] = start;
        self.routes[center + y as usize * AREA] = 0;
        self.queue.push_back((SIDE / 2, y, SIDE / 2));
        while let Some((x, y, z)) = self.queue.pop_front() {
            let here = column(x, z);
            let d = self.routes[here + y as usize * AREA] >> 2;
            if d >= 60 {
                continue;
            }

            // In reverse, a hunter can arrive from one block lower, or
            // drop from up to three higher. Check the entire drop shaft.
            let overhead = (self.columns[here].blocked >> (y + 2)).trailing_zeros();
            let arrivals = ((1u32 << (2 + overhead.min(3))) - 1) << (y - 1);
            for (dir, (dx, dz)) in DIRS.into_iter().enumerate() {
                let (nx, nz) = (x - dx, z - dz);
                if !(0..SIDE).contains(&nx) || !(0..SIDE).contains(&nz) {
                    continue;
                }
                let index = column(nx, nz);
                let next = &mut self.columns[index];
                if next.available == Profile::UNKNOWN.available {
                    *next = Profile::read(w, ox + nx, oy, oz + nz);
                }
                let mut candidates = next.available & arrivals;
                // A step up needs room to jump on the takeoff side too.
                if next.blocked & (1 << (y + 1)) != 0 {
                    candidates &= !(1 << (y - 1));
                }
                next.available &= !candidates;
                while candidates != 0 {
                    let ny = candidates.trailing_zeros() as i32;
                    candidates &= candidates - 1;
                    self.routes[index + ny as usize * AREA] = ((d + 1) << 2) | dir as u8;
                    self.queue.push_back((nx, ny, nz));
                }
            }
        }
    }

    /// Unit step toward the player, or `None` off the map.
    pub fn toward(&self, p: DVec3) -> Option<DVec3> {
        let [ox, oy, oz] = self.origin;
        let c = p.floor().as_ivec3();
        let (x, y, z) = (c.x - ox, c.y - oy, c.z - oz);
        if !(1..SIDE - 1).contains(&x) || !(1..SIDE - 1).contains(&z) {
            return None;
        }
        let (layer, route) = [y, y + 1, y - 1, y - 2].into_iter().find_map(|h| {
            if !(0..HEIGHT).contains(&h) {
                return None;
            }
            let layer = h as usize * AREA;
            let route = self.routes[layer + column(x, z)];
            (route != UNREACHED).then_some((layer, route))
        })?;
        let distance = route >> 2;
        if distance <= 1 {
            return None;
        }
        // Keep the validated first step on slopes. On level ground, take
        // a diagonal only if both sides are open and it saves a full step.
        let (mut dx, mut dz) = DIRS[(route & 3) as usize];
        let at = |x, z| self.routes[layer + column(x, z)];
        for (u, v) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            if (at(x + u, z + v) >> 2) + 2 <= distance && at(x + u, z) != UNREACHED && at(x, z + v) != UNREACHED {
                (dx, dz) = (u, v);
                break;
            }
        }
        let goal = DVec3::new((c.x + dx) as f64 + 0.5 - p.x, 0.0, (c.z + dz) as f64 + 0.5 - p.z);
        Some(goal.normalize_or_zero())
    }
}

#[test]
fn profiles_match_individual_world_reads_across_sections() {
    use crate::block::with_meta;
    use crate::chunk::{ColPos, Y_MAX, Y_MIN};
    use crate::physics::tests::stage;
    use std::sync::Arc;

    let mut w = stage(1);
    let col = Arc::make_mut(&mut w.columns.get_mut(&ColPos::new(-1, -1)).unwrap().col);
    let states = [id::AIR, id::WATER, with_meta(id::EMBERFLOW, 2), id::BASALT, id::DOOR, id::GLASS, id::SEA_RIBBON];
    // Leave some sections uniform and force others to byte and wide storage.
    for y in Y_MIN..Y_MAX {
        let s = section_of(y).unwrap();
        let state = match s % 3 {
            0 => continue,
            1 => {
                if y & 3 == 0 {
                    id::AIR
                } else {
                    id::MARBLE
                }
            }
            _ => states[y.rem_euclid(states.len() as i32) as usize],
        };
        Arc::make_mut(&mut col.blocks[s]).set(vi(31, (y & 31) as usize, 29), state);
    }
    for base in Y_MIN - HEIGHT..=Y_MAX {
        let profile = Profile::read(&w, -1, base, -3);
        let at = |y| w.get(-1, base + y, -3);
        let blocked = |y| reg().solid(at(y)) || crate::mesh::fluid_in(at(y)).is_some();
        for y in 0..HEIGHT {
            let stand = (1..HEIGHT - 2).contains(&y)
                && blocked(y - 1)
                && !matches!(id_of(at(y - 1)), id::DOOR | id::EMBERFLOW)
                && !blocked(y)
                && !blocked(y + 1);
            assert_eq!(profile.blocked & (1 << y) != 0, blocked(y), "block at {base}+{y}");
            assert_eq!(profile.available & (1 << y) != 0, stand, "floor at {base}+{y}");
        }
    }
}
