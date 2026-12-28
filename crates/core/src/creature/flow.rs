//! Reverse walking routes shared by all hunters. A local column fits in
//! one bit per height, so each piece of terrain need only be read once.

use super::{DVec3, World, id, reg};
use crate::block::{Model, Shape, State, id_of};
use crate::chunk::{Blocks, CS, CS2, ColPos, Column, section_of, vi};
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock, Weak};

const SIDE: i32 = 64;
const HEIGHT: i32 = 24;
const AREA: usize = (SIDE * SIDE) as usize;
// A 64-block window spans two or three columns depending on alignment.
const SPAN: usize = (SIDE as usize - 1).div_ceil(CS) + 1;
const INPUTS: usize = SPAN * SPAN;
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

    #[cfg(test)]
    fn read(w: &World, x: i32, base: i32, z: i32) -> Self {
        TerrainMask::read::<HEIGHT>(w, x, base, z).profile(0)
    }
}

/// The unchanged terrain itself, not any route's visited bits. Hold eight
/// extra height layers so ordinary jumps and stair climbs can keep cached
/// masks, rather than resampling the entire navigation footprint.
const WINDOW: i32 = 32;
const EXTRA_BELOW: i32 = (WINDOW - HEIGHT) / 2;

#[derive(Clone, Copy)]
struct TerrainMask {
    blocked: u32,
    support: u32,
}

impl TerrainMask {
    const UNKNOWN: Self = Self { blocked: 0, support: u32::MAX };

    fn profile(self, shift: i32) -> Profile {
        let blocked = (self.blocked >> shift) & ((1 << HEIGHT) - 1);
        let support = self.support >> shift;
        let available = (support << 1) & !(blocked | (blocked >> 1)) & ((1 << (HEIGHT - 2)) - 1);
        Profile { blocked, available }
    }

    fn read<const N: i32>(w: &World, x: i32, base: i32, z: i32) -> Self {
        let Some(col) = w.column(x, z).filter(|c| c.light.is_some()) else {
            // Missing terrain is never a floor. Same result as the old
            // blocked-all-ones sentinel, without risking a seed or arrival.
            return Self { blocked: u32::MAX, support: 0 };
        };
        // All rules here depend only on block ID, not metadata. Cache the
        // exact two bit classifications, including water plants and doors.
        static CLASS: OnceLock<[u8; crate::block::MAX_BLOCKS]> = OnceLock::new();
        let class = CLASS.get_or_init(|| {
            let r = reg();
            std::array::from_fn(|i| {
                let s = i as State;
                if r.solid(s) {
                    if matches!(r.def(s).shape, Shape::Fence | Shape::Model(Model::Door)) { 1 } else { 3 }
                } else if s == id::EMBERFLOW { 1 }
                else if crate::mesh::fluid_in(s) == Some(id::WATER) { 3 }
                else { 0 }
            })
        });
        let mut blocked = 0;
        let mut support = 0;
        let mut classify = |state: State, mask: u32| {
            let bits = class[id_of(state) as usize] as u32;
            blocked |= mask & 0u32.wrapping_sub(bits & 1);
            support |= mask & 0u32.wrapping_sub(bits >> 1);
        };
        let (lx, lz) = (x as usize & (CS - 1), z as usize & (CS - 1));
        let mut y = 0;
        while y < N {
            let ly = (base + y) as usize & (CS - 1);
            let count = (N - y).min((CS - ly) as i32);
            let mask = (u32::MAX >> (32 - count)) << y;
            match section_of(base + y).map(|s| col.col.blocks[s].as_ref()) {
                Some(Blocks::Uniform(state)) => classify(*state, mask),
                Some(Blocks::Byte(blocks)) => {
                    let start = vi(lx, ly, lz);
                    for (i,&state) in blocks[start..].iter().step_by(CS2).take(count as usize).enumerate() {
                        classify(state as State, 1 << (y + i as i32));
                    }
                }
                Some(Blocks::Wide(blocks)) => {
                    let start = vi(lx, ly, lz);
                    for (i,&state) in blocks[start..].iter().step_by(CS2).take(count as usize).enumerate() {
                        classify(state, 1 << (y + i as i32));
                    }
                }
                None => classify(col.col.get(lx, base + y, lz), mask),
            }
            y += count;
        }
        Self { blocked, support }
    }

    fn is_unknown(self) -> bool { self.support == u32::MAX && self.blocked == 0 }
}

/// Walking distances and first steps toward the player. A route byte holds
/// distance (0..=60) in its upper six bits and a cardinal direction below.
pub struct FlowField {
    origin: [i32; 3],
    routes: Vec<u8>,
    inputs: Option<[Option<Weak<Column>>; INPUTS]>,
    columns: Vec<Profile>,
    profiles: [Vec<TerrainMask>; 2],
    profile_base: i32,
    queue: VecDeque<u32>,
}

impl Default for FlowField {
    fn default() -> Self {
        Self { origin: [0; 3], inputs: None, routes: vec![UNREACHED; AREA * HEIGHT as usize], columns: vec![Profile::UNKNOWN; AREA], profiles: std::array::from_fn(|_| vec![TerrainMask::UNKNOWN; AREA]), profile_base: 0, queue: VecDeque::new() }
    }
}

#[inline]
fn column(x: i32, z: i32) -> usize {
    (z * SIDE + x) as usize
}

#[inline]
fn same_terrain(previous: Option<&Weak<Column>>, current: Option<&Arc<Column>>) -> bool {
    match (previous,current) {
        (Some(a),Some(b)) => a.as_ptr() == Arc::as_ptr(b),
        (None,None) => true,
        _ => false,
    }
}

impl FlowField {
    /// Called at the same tick cadence as a full rebuild. Routes depend only
    /// on the player's voxel and ready terrain in this footprint, not moving
    /// creatures, light values, weather, or the player's fractional position.
    /// A Weak owns no terrain and prevents address reuse; Arc::make_mut
    /// dissociates it on edits even when no other strong terrain reader exists.
    pub(crate) fn rebuild_if_changed(&mut self, w: &World, player: DVec3) -> bool {
        let c = player.floor().as_ivec3();
        let origin = [c.x - SIDE / 2, c.y - HEIGHT / 2, c.z - SIDE / 2];
        let lo = ColPos::of_block(origin[0], origin[2]);
        let hi = ColPos::of_block(origin[0] + SIDE - 1, origin[2] + SIDE - 1);
        let current: [Option<&Arc<Column>>; INPUTS] = std::array::from_fn(|i| {
            let pos = lo.offset((i % SPAN) as i32, (i / SPAN) as i32);
            if pos.x > hi.x || pos.z > hi.z { return None; }
            w.columns.get(&pos).filter(|c| c.light.is_some()).map(|c| &c.col)
        });
        if self.origin == origin && self.inputs.as_ref().is_some_and(|prev| {
            prev.iter().zip(current.iter()).all(|(a, b)| same_terrain(a.as_ref(), *b))
        }) { return false; }
        self.prepare_profiles(origin, &current);
        self.rebuild_impl::<true>(w, player);
        self.inputs = Some(current.map(|c| c.map(Arc::downgrade)));
        true
    }

    /// A moved player needs a fresh breadth-first route (including tie
    /// order). The unconsumed terrain masks underneath are independent of
    /// that route: slide just the unchanged overlapping parts into place.
    fn prepare_profiles(&mut self, origin: [i32; 3], current: &[Option<&Arc<Column>>; INPUTS]) {
        let [old, next] = &mut self.profiles;
        next.fill(TerrainMask::UNKNOWN);
        let [ox, _, oz] = self.origin;
        let [nx, ny, nz] = origin;
        if (0..=WINDOW - HEIGHT).contains(&(ny - self.profile_base)) && let Some(previous) = &self.inputs {
            let lo = ColPos::of_block(nx, nz);
            let old_lo = ColPos::of_block(ox, oz);
            for (i, col) in current.iter().enumerate() {
                let c = lo.offset((i % SPAN) as i32, (i / SPAN) as i32);
                let (dx, dz) = (c.x-old_lo.x, c.z-old_lo.z);
                if !(0..SPAN as i32).contains(&dx) || !(0..SPAN as i32).contains(&dz) { continue; }
                let j = dz as usize * SPAN + dx as usize;
                if !same_terrain(previous[j].as_ref(), *col) { continue; }
                let x0 = ox.max(nx).max(c.x * CS as i32);
                let x1 = (ox + SIDE).min(nx + SIDE).min((c.x+1)*CS as i32);
                if x0 >= x1 { continue; }
                let z0 = oz.max(nz).max(c.z * CS as i32);
                let z1 = (oz + SIDE).min(nz + SIDE).min((c.z+1)*CS as i32);
                let span = (x1-x0) as usize;
                for z in z0..z1 {
                    let j = column(x0-ox,z-oz);
                    let k = column(x0-nx,z-nz);
                    next[k..k+span].copy_from_slice(&old[j..j+span]);
                }
            }
        } else {
            self.profile_base = ny - EXTRA_BELOW;
        }
        std::mem::swap(old,next);
    }

    #[inline]
    fn profile<const RETAIN: bool>(&mut self, w: &World, x: i32, z: i32) -> Profile {
        let [ox,oy,oz] = self.origin;
        if !RETAIN { return TerrainMask::read::<HEIGHT>(w, ox+x, oy, oz+z).profile(0); }
        let p = &mut self.profiles[0][column(x,z)];
        if p.is_unknown() { *p = TerrainMask::read::<WINDOW>(w, ox+x, self.profile_base, oz+z); }
        p.profile(oy - self.profile_base)
    }

    pub fn rebuild(&mut self, w: &World, player: DVec3) {
        self.inputs = None;
        self.rebuild_impl::<false>(w, player);
    }

    fn rebuild_impl<const RETAIN: bool>(&mut self, w: &World, player: DVec3) {
        let c = player.floor().as_ivec3();
        self.origin = [c.x - SIDE / 2, c.y - HEIGHT / 2, c.z - SIDE / 2];
        self.routes.fill(UNREACHED);
        self.columns.fill(Profile::UNKNOWN);
        self.queue.clear();

        // Project a jumping player down to the first actual floor. Never
        // seed a route in mid-air or on the far side of a dangerous surface.
        let center = column(SIDE / 2, SIDE / 2);
        let mut start = self.profile::<RETAIN>(w, SIDE/2, SIDE/2);
        let floor = start.blocked & ((1 << (HEIGHT / 2 + 1)) - 1);
        let y = (u32::BITS - floor.leading_zeros()) as i32;
        if start.available & (1 << y) == 0 {
            return;
        }
        start.available &= !(1 << y);
        self.columns[center] = start;
        self.routes[center + y as usize * AREA] = 0;
        self.queue.push_back((center + y as usize * AREA) as u32);
        // FIFO order already partitions the search into distance layers.
        // Consume one entire frontier in its unchanged order; a route
        // assigned in the current wave is not processed until the next.
        for d in 0u8..60 {
            let wave = self.queue.len();
            if wave == 0 { break; }
            for _ in 0..wave {
                let p = self.queue.pop_front().unwrap();
                let p = p as usize;
                let here = p & (AREA - 1);
                let y = (p / AREA) as i32;
                let x = (here % SIDE as usize) as i32;
                let z = (here / SIDE as usize) as i32;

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
                    if self.columns[index].available == Profile::UNKNOWN.available {
                        self.columns[index] = self.profile::<RETAIN>(w, nx, nz);
                    }
                    let next = &mut self.columns[index];
                    let mut candidates = next.available & arrivals;
                    if candidates == 0 { continue; }
                    // A step up needs room to jump on the takeoff side too.
                    if next.blocked & (1 << (y + 1)) != 0 {
                        candidates &= !(1 << (y - 1));
                    }
                    next.available &= !candidates;
                    while candidates != 0 {
                        let ny = candidates.trailing_zeros() as i32;
                        candidates &= candidates - 1;
                        let p = index + ny as usize * AREA;
                        self.routes[p] = ((d + 1) << 2) | dir as u8;
                        self.queue.push_back(p as u32);
                    }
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
        let old = Profile::read_v3(&w, -1, base, -3);
        assert_eq!((profile.blocked,profile.available),(old.blocked,old.available));
        let over = TerrainMask::read::<WINDOW>(&w,-1,base-4,-3).profile(4);
        assert_eq!((over.blocked,over.available),(old.blocked,old.available));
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

#[cfg(test)]
mod retained_tests {
    use super::*;
    use crate::physics::tests::stage;
    use crate::worldgen::Dimension;

    fn check(field: &mut FlowField, fresh: &mut FlowField, w: &World, p: DVec3, changed: bool) {
        assert_eq!(field.rebuild_if_changed(w, p), changed);
        fresh.rebuild_v3(w, p);
        assert_eq!(field.origin, fresh.origin);
        assert!(field.routes == fresh.routes, "every height and navigation byte must match a cold build");
    }

    #[test]
    fn edits_streaming_and_travel_preserve_every_route_byte() {
        let mut w = stage(2);
        let p = DVec3::new(0.1, 0.1, -0.1);
        let mut field = FlowField::default();
        let mut fresh = FlowField::default();
        check(&mut field, &mut fresh, &w, p, true);
        check(&mut field, &mut fresh, &w, p + DVec3::splat(0.04), false);
        // Width is aligned on x: column +1 is outside, the other three are in.
        w.set(33, 0, 0, id::GLASS);
        check(&mut field, &mut fresh, &w, p, false);
        let routes = field.routes.clone();
        for y in 0..4 { w.set(-3, y, -10, id::BASALT); }
        check(&mut field, &mut fresh, &w, p, true);
        assert!(field.routes != routes);
        let k = ColPos::of_block(-3, -10);
        let l = w.columns.get_mut(&k).unwrap().light.take();
        check(&mut field, &mut fresh, &w, p, true);
        let mut old = w.columns.remove(&k).unwrap();
        check(&mut field, &mut fresh, &w, p, false); // absent and unlit both block
        old.light = l;
        w.columns.insert(k, old);
        check(&mut field, &mut fresh, &w, p, true);
        // Replacement may have the same rev; identity, not rev, decides.
        let mut replacement = stage(2);
        w.columns.insert(k, replacement.columns.remove(&k).unwrap());
        check(&mut field, &mut fresh, &w, p, true);
        for shift in [DVec3::X, DVec3::Y, DVec3::NEG_Z, DVec3::new(-34.2, -1.0, 35.6)] {
            check(&mut field, &mut fresh, &w, p + shift, true);
            check(&mut field, &mut fresh, &w, p + shift, false);
        }
        let other = World::in_dimension(2026, Dimension::Cinder);
        check(&mut field, &mut fresh, &other, p, true);
        check(&mut field, &mut fresh, &other, p, false);
        check(&mut field, &mut fresh, &w, p, true);
        field.rebuild(&w, p + DVec3::X); // explicit uncached invocation
        check(&mut field, &mut fresh, &w, p, true);
    }

    #[test]
    fn moving_mask_cache_preserves_routes_through_many_edits() {
        let mut w = stage(3);
        let mut field = FlowField::default();
        let mut fresh = FlowField::default();
        for i in 0..192i32 {
            let x = i - 95;
            let z = i * 7 % 112 - 55;
            w.set(x,0,z,if i%3==0 {id::AIR} else {id::BASALT});
            // Some consecutive moves overlap almost completely; others
            // cross a column, change height, or start over an absent cell.
            let p = DVec3::new(x as f64 + 0.3, (i/20%3) as f64, z as f64 + 0.111);
            check(&mut field,&mut fresh,&w,p,true);
        }
    }

    #[test]
    fn retained_vertical_window_matches_legacy_through_terraces_and_jump_arcs() {
        let mut w=stage(2);
        // Uneven, mixed-section settlement terrain: bridges, terraces,
        // solid and non-supporting obstacles, water, metadata and open air.
        for z in -45i32..=45 {
            for x in -45i32..=45 {
                let col=Arc::make_mut(&mut w.columns.get_mut(&ColPos::of_block(x,z)).unwrap().col);
                let height=(x.div_euclid(9)+z.div_euclid(7)).rem_euclid(5);
                for y in 0..height {
                    Arc::make_mut(&mut col.blocks[section_of(y).unwrap()]).set(vi((x&31)as usize,(y&31)as usize,(z&31)as usize),id::CHALK_BRICK);
                }
                let choice=crate::noise::mix(x,height,z,98)%17;
                let state=match choice {
                    0=>id::WATER,
                    1=>id::SEA_RIBBON,
                    2=>crate::block::with_meta(id::EMBERFLOW,4),
                    3=>crate::block::with_meta(id::DOOR,4),
                    4=>id::GLASS,
                    5=>id::DUSK_LEAF,
                    _=>id::AIR
                };
                if state!=id::AIR {
                    Arc::make_mut(&mut col.blocks[section_of(height).unwrap()]).set(vi((x&31)as usize,(height&31)as usize,(z&31)as usize),state);
                }
            }
        }
        let mut retained=FlowField::default();
        let mut reference=FlowField::default();
        for i in 0..144i32 {
            let x=i%65-32;
            let z=32-i%59;
            let height=(x.div_euclid(9)+z.div_euclid(7)).rem_euclid(5);
            // Traversal both within and outside the overlapping vertical
            // window. Insert live edits across different cache identities.
            let p=DVec3::new(x as f64+0.3,(height+[0,1,2,3,2,1,0,9,-7][i as usize%9]) as f64+0.1,z as f64+0.4);
            if i%7==0 {w.set(x+4,height,z-4,id::LANTERN_PLANK);}
            check(&mut retained,&mut reference,&w,p,true);
        }
    }

    #[test]
    #[ignore = "isolated paired CPU measurement"]
    fn measure_route_updates() {
        let w = stage(2);
        let mut field = FlowField::default();
        let mut fresh = FlowField::default();
        for (scenario, stride) in [("stationary", 0), ("moving", 1), ("intermittent", 8)] {
            for i in 0..96 {
                let x = if stride == 0 { 0 } else { (i / stride) % 29 };
                let p = DVec3::new(x as f64 + (i % 5) as f64 * 0.12, 0.0, -0.3);
                field.rebuild_if_changed(&w, p);
                fresh.rebuild(&w, p);
                assert!(field.routes == fresh.routes);
            }
            for pass in 0..4 {
                for cached in if pass % 2 == 0 { [false, true] } else { [true, false] } {
                    let mut rebuilds = 0;
                    let mut elapsed = Vec::new();
                    for i in 0..256 {
                        let x = if stride == 0 { 0 } else { (i / stride) % 29 };
                        let p = DVec3::new(x as f64 + (i % 5) as f64 * 0.12, 0.0, -0.3);
                        let start = std::time::Instant::now();
                        if cached { rebuilds += usize::from(field.rebuild_if_changed(&w, p)); }
                        else { fresh.rebuild(&w, p); rebuilds += 1; }
                        std::hint::black_box(if cached { &field.routes } else { &fresh.routes });
                        elapsed.push(start.elapsed().as_nanos());
                    }
                    let mean = elapsed.iter().sum::<u128>() as f64 / (256.0 * 1000.0);
                    elapsed.sort_unstable();
                    println!("routes {scenario} pass={pass} cached={cached} rebuilds={rebuilds}/256 mean_us={mean:.3} p50_us={:.3} p99_us={:.3}", elapsed[128] as f64 / 1000.0, elapsed[253] as f64 / 1000.0);
                }
            }
        }
    }
}

#[cfg(test)]
impl Profile {
    fn read_v3(w: &World, x: i32, base: i32, z: i32) -> Self {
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

#[cfg(test)]
impl FlowField {
    fn rebuild_v3(&mut self, w: &World, player: DVec3) {
        let c = player.floor().as_ivec3();
        self.origin = [c.x - SIDE / 2, c.y - HEIGHT / 2, c.z - SIDE / 2];
        self.routes.fill(UNREACHED);
        self.columns.fill(Profile::UNKNOWN);
        let mut queue = VecDeque::new();

        // Project a jumping player down to the first actual floor. Never
        // seed a route in mid-air or on the far side of a dangerous surface.
        let center = column(SIDE / 2, SIDE / 2);
        let mut start = Profile::read_v3(w, self.origin[0]+SIDE/2, self.origin[1], self.origin[2]+SIDE/2);
        let floor = start.blocked & ((1 << (HEIGHT / 2 + 1)) - 1);
        let y = (u32::BITS - floor.leading_zeros()) as i32;
        if start.available & (1 << y) == 0 {
            return;
        }
        start.available &= !(1 << y);
        self.columns[center] = start;
        self.routes[center + y as usize * AREA] = 0;
        queue.push_back((SIDE / 2, y, SIDE / 2));
        while let Some((x, y, z)) = queue.pop_front() {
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
                if self.columns[index].available == Profile::UNKNOWN.available {
                    self.columns[index] = Profile::read_v3(w, self.origin[0]+nx, self.origin[1], self.origin[2]+nz);
                }
                let next = &mut self.columns[index];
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
                    queue.push_back((nx, ny, nz));
                }
            }
        }
    }

}
