//! Flowing water and emberflow.
//!
//! A fluid cell is either a source or a distance from one. Each update asks a
//! single question: given my neighbours, what should I be?

use crate::block::{State, id, id_of, meta_of, reg, resonant, with_meta};
use crate::chunk::CS;
use crate::mesh::{fluid_in, submerged};
use crate::world::World;

const FALLING: u16 = 8;
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Ticks between updates.
pub fn pace(fluid: u16) -> u64 {
    if fluid == id::WATER { 4 } else { 14 }
}

/// How far a fluid spreads from its source.
fn reach(fluid: u16) -> u16 {
    if fluid == id::WATER { 7 } else { 4 }
}

/// Whether a dry block can be replaced by flow. Non-solid devices also
/// have their own timers, so they must not be queued as wash-away targets.
pub(crate) fn floods(s: State) -> bool {
    let r = reg();
    let i = id_of(s);
    // Filament is passable and breaks instantly, just like grass.
    i == id::AIR || (!r.solid(s) && fluid_in(s).is_none() && !resonant(i) && (r.def(s).replaceable || r.def(s).hardness == 0.0))
}

/// Distance supplied to the next cell along the bed.
fn next_distance(s: State) -> u16 {
    let m = meta_of(s);
    if m & FALLING != 0 || submerged(id_of(s)) { 1 } else { (m & 7) + 1 }
}

/// The falling column beneath a spring isn't a floor: it must not restart
/// flow over an open drain.
fn supported(s: State, fluid: u16, under: State) -> bool {
    if reg().solid(under) {
        true
    } else if meta_of(s) != 0 {
        false
    } else if let Some(f) = fluid_in(under) {
        f == fluid && meta_of(under) == 0
    } else {
        !floods(under)
    }
}

/// All samples for one cell, including the beds beneath its side feeds,
/// are within one horizontal step. Share a column lookup away from seams.
fn reader(w: &World, x: i32, y: i32, z: i32) -> impl Fn(i32, i32, i32) -> State + Copy + '_ {
    let (lx, lz) = (x as usize & (CS - 1), z as usize & (CS - 1));
    let local = if (1..CS - 1).contains(&lx) && (1..CS - 1).contains(&lz) { w.column(x, z) } else { None };
    move |dx, dy, dz| match local {
        Some(c) => c.col.get((lx as i32 + dx) as usize, y + dy, (lz as i32 + dz) as usize),
        None => w.get(x + dx, y + dy, z + dz),
    }
}

fn target(read: &impl Fn(i32, i32, i32) -> State, s: State, sides: [State; 4]) -> State {
    if s == id::WATER || submerged(id_of(s)) {
        return s;
    }

    // Water meeting emberflow turns to stone.
    let here = fluid_in(s);
    let above = fluid_in(read(0, 1, 0));
    if here == Some(id::EMBERFLOW) {
        let wet = above == Some(id::WATER)
            || sides.iter().any(|&n| fluid_in(n) == Some(id::WATER))
            || fluid_in(read(0, -1, 0)) == Some(id::WATER);
        if wet {
            return if meta_of(s) == 0 { id::BASALT } else { id::CINDERROCK };
        }
        if s == id::EMBERFLOW {
            return s;
        }
    }

    for fluid in [id::WATER, id::EMBERFLOW] {
        if here.is_some_and(|h| h != fluid) {
            continue;
        }
        if above == Some(fluid) {
            return with_meta(fluid, FALLING);
        }
        let mut best = reach(fluid) + 1;
        let mut sources = 0;
        for ((dx, dz), n) in SIDES.into_iter().zip(sides) {
            if fluid_in(n) != Some(fluid) {
                continue;
            }
            if n == id::WATER {
                sources += 1;
            }
            // Only a stronger feed can matter. Still count all the sources
            // for pond formation, even after finding a level-one feed.
            let distance = next_distance(n);
            if distance < best && supported(n, fluid, read(dx, -1, dz)) {
                best = distance;
            }
        }
        // Two water sources over a firm bed make a third: ponds refill.
        if sources >= 2 {
            let bed = read(0, -1, 0);
            if reg().solid(bed) || bed == id::WATER {
                return id::WATER;
            }
        }
        if best <= reach(fluid) {
            return with_meta(fluid, best);
        }
    }
    if here.is_some() { id::AIR } else { s }
}

/// Settle one cell. Returns `true` if it changed.
pub fn update(w: &mut World, x: i32, y: i32, z: i32) -> bool {
    let read = reader(w, x, y, z);
    let s = read(0, 0, 0);
    if fluid_in(s).is_none() && !floods(s) {
        return false;
    }
    // Setting the centre repairs light but doesn't change its neighbours.
    // Reuse the same four reads for both inflow and outgoing wakes.
    let sides = SIDES.map(|(dx, dz)| read(dx, 0, dz));
    let next = target(&read, s, sides);
    let under = read(0, -1, 0);
    let changed = next != s;
    if changed && w.set(x, y, z, next).is_none() {
        return false;
    }
    let Some(fluid) = fluid_in(next) else { return changed };

    // Sim schedules wet neighbours and newly opened gaps. Wake just the
    // reachable empty cells as gaps, keeping each hop on that same clock.
    if under == id::AIR {
        w.changed.push((x, y - 1, z));
    }
    let distance = next_distance(next);
    let flow = distance <= reach(fluid) && supported(next, fluid, under);
    // On a change World::set already wakes adjacent wet cells. An unchanged
    // cell can border a draining stream even at maximum reach.
    if changed && !flow {
        return changed;
    }
    for ((dx, dz), n) in SIDES.into_iter().zip(sides) {
        let (nx, nz) = (x + dx, z + dz);
        if n == id::AIR && flow {
            w.changed.push((nx, y, nz));
        } else if !changed && id_of(n) == fluid && (1..FALLING).contains(&meta_of(n)) {
            // Plugging a drain can improve this feed without changing the
            // water above it. On opening, check for alternate supplies.
            let needs_update = if flow {
                distance < meta_of(n)
            } else {
                let read = reader(w, nx, y, nz);
                target(&read, n, SIDES.map(|(dx, dz)| read(dx, 0, dz))) != n
            };
            if needs_update {
                w.changed.push((nx, y, nz));
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;
    use crate::player::{Mode, Player};
    use crate::sim::Sim;
    use glam::DVec3;

    fn simulation(w: World) -> Sim {
        let mut sim = Sim::new(w, Player::new(DVec3::new(1.5, 0.0, 1.5), Mode::Shape));
        sim.rules.spawns = false;
        sim.rules.weather = false;
        sim
    }

    fn advance(sim: &mut Sim, steps: usize) {
        for i in 0..steps {
            sim.step();
            if i + 16 >= steps {
                assert_eq!(sim.stats.updates, 0, "flow did not settle by tick {}", sim.tick);
            }
        }
    }

    #[test]
    fn a_placed_spring_spreads_and_drains_on_the_simulation_clock() {
        for (fluid, radius) in [(id::WATER, 7), (id::EMBERFLOW, 4)] {
            let mut sim = simulation(stage(0));
            sim.world.set(16, 3, 16, fluid);
            advance(&mut sim, 160);
            assert_eq!(sim.world.get(16, 0, 16), with_meta(fluid, FALLING));
            assert_eq!(sim.world.get(16 + radius, 0, 16), with_meta(fluid, radius as u16));
            assert_eq!(sim.world.get(17 + radius, 0, 16), id::AIR);
            assert_eq!(sim.world.get(17, 3, 16), id::AIR, "a waterfall should spread at its foot");
            sim.world.set(16, 3, 16, id::AIR);
            advance(&mut sim, 160);
            for x in 16 - radius..=16 + radius {
                assert_eq!(sim.world.get(x, 0, 16), id::AIR);
            }
        }
    }

    #[test]
    fn adjacent_waterfalls_meet_on_time_across_column_seams() {
        let mut sim = simulation(stage(1));
        for x in [-7, 7] {
            sim.world.set(x, 1, 0, id::WATER);
        }
        // The source wakes first. Each subsequent hop includes the tick
        // that consumes the gap notification, then the fluid's own delay.
        let hop = pace(id::WATER) + 1;
        for tick in 1..=9 * hop {
            sim.step();
            for x in -7i32..=7 {
                let d = 7 - x.abs();
                let level = if d == 0 { FALLING } else { d as u16 };
                let expected = if tick >= (2 + d as u64) * hop { with_meta(id::WATER, level) } else { id::AIR };
                assert_eq!(sim.world.get(x, 0, 0), expected, "tick {tick}, x={x}");
            }
        }
        advance(&mut sim, 40);
        for x in -15i32..=15 {
            for z in -8i32..=8 {
                let d = (x.abs() - 7).abs() + z.abs();
                let expected = match d {
                    0 => with_meta(id::WATER, FALLING),
                    1..=7 => with_meta(id::WATER, d as u16),
                    _ => id::AIR,
                };
                assert_eq!(sim.world.get(x, 0, z), expected, "x={x}, z={z}");
            }
        }
    }

    #[test]
    fn last_level_can_fall_and_still_wakes_a_draining_neighbour() {
        for fluid in [id::WATER, id::EMBERFLOW] {
            let mut w = stage(1);
            for i in 1..=2 {
                w.set(31 - i, 0, 0, id::FELLSTONE);
                w.set(31 - i, 1, 0, with_meta(fluid, reach(fluid) - i as u16));
            }
            w.set(31, 1, 0, with_meta(fluid, reach(fluid)));
            // An orphaned stream across the seam has no floor or supply.
            w.set(32, 1, 0, with_meta(fluid, 1));
            w.changed.clear();
            assert!(!update(&mut w, 31, 1, 0));
            assert_eq!(w.changed, [(31, 0, 0), (32, 1, 0)]);
            assert!(update(&mut w, 32, 1, 0));
            assert_eq!(w.get(32, 1, 0), id::AIR);
            assert!(update(&mut w, 31, 0, 0));
            assert_eq!(w.get(31, 0, 0), with_meta(fluid, FALLING));
        }
    }

    #[test]
    fn plugging_a_drain_strengthens_an_existing_side_feed() {
        for fluid in [id::WATER, id::EMBERFLOW] {
            let mut w = stage(1);
            w.set(1, 0, 0, id::FELLSTONE);
            w.set(1, 1, 0, with_meta(fluid, 2));
            w.set(-1, 1, 0, fluid);
            assert!(update(&mut w, 0, 1, 0));
            assert_eq!(w.get(0, 1, 0), with_meta(fluid, 3));
            w.set(-1, 0, 0, id::FELLSTONE);
            w.changed.clear();
            assert!(!update(&mut w, -1, 1, 0));
            assert!(w.changed.contains(&(0, 1, 0)));
            assert!(update(&mut w, 0, 1, 0));
            assert_eq!(w.get(0, 1, 0), with_meta(fluid, 1));
        }
    }

    #[test]
    fn water_wins_a_gap_but_a_submerged_plant_is_not_a_second_spring() {
        let mut w = stage(1);
        w.set(1, 0, 0, id::WATER);
        w.set(-1, 0, 0, id::FAN_CORAL);
        w.set(0, 1, 0, id::EMBERFLOW);
        assert!(update(&mut w, 0, 0, 0));
        assert_eq!(w.get(0, 0, 0), with_meta(id::WATER, 1));
        w.set(-1, 0, 0, id::WATER);
        assert!(update(&mut w, 0, 0, 0));
        assert_eq!(w.get(0, 0, 0), id::WATER);
    }

    #[test]
    fn flow_respects_missing_and_unlit_columns() {
        use crate::chunk::ColPos;

        let mut w = stage(0);
        w.set(0, 0, 5, id::WATER);
        w.changed.clear();
        assert!(!update(&mut w, 0, 0, 5));
        assert!(!w.changed.contains(&(-1, 0, 5)));
        assert!(!update(&mut w, -1, 0, 5));
        assert_eq!(w.get(-1, 0, 5), id::UNDERBONE);

        // A column awaiting light is readable, but edits must wait.
        w.set(10, 0, 5, id::WATER);
        w.changed.clear();
        let pos = ColPos::new(0, 0);
        let light = w.columns.get_mut(&pos).unwrap().light.take();
        assert!(!update(&mut w, 11, 0, 5));
        assert_eq!(w.get(11, 0, 5), id::AIR);
        assert!(w.changed.is_empty());
        w.columns.get_mut(&pos).unwrap().light = light;
        assert!(update(&mut w, 11, 0, 5));
        assert_eq!(w.get(11, 0, 5), with_meta(id::WATER, 1));
    }

    #[test]
    fn opening_and_plugging_a_drain_redirects_an_established_stream() {
        let mut w = stage(0);
        for x in 9..=15 {
            w.set(x, 0, 10, id::FELLSTONE);
            for z in [9, 11] {
                w.set(x, 1, z, id::FELLSTONE);
            }
        }
        for x in [9, 15] {
            w.set(x, 1, 10, id::FELLSTONE);
        }
        w.set(10, 1, 10, id::WATER);
        let mut sim = simulation(w);
        advance(&mut sim, 60);
        assert_eq!(sim.world.get(14, 1, 10), with_meta(id::WATER, 4));
        sim.world.set(12, 0, 10, id::AIR);
        advance(&mut sim, 100);
        assert_eq!(sim.world.get(12, 0, 10), with_meta(id::WATER, FALLING));
        assert_eq!(sim.world.get(13, 1, 10), id::AIR);
        assert_eq!(sim.world.get(14, 1, 10), id::AIR);
        sim.world.set(12, 0, 10, id::FELLSTONE);
        advance(&mut sim, 100);
        assert_eq!(sim.world.get(14, 1, 10), with_meta(id::WATER, 4));
    }

    #[test]
    fn a_flooded_circuit_still_switches_and_goes_idle() {
        let mut sim = simulation(stage(0));
        sim.world.set(12, 0, 16, with_meta(id::SWITCH, 1));
        for x in 13..19 {
            sim.world.set(x, 0, 16, id::FILAMENT);
        }
        sim.world.set(19, 0, 16, id::LAMP);
        sim.world.set(14, 0, 15, id::WATER);
        advance(&mut sim, 80);
        assert_eq!(sim.world.get(12, 0, 15), with_meta(id::WATER, 2));
        assert_eq!(sim.world.get(19, 0, 16), id::LAMP_ON);
        sim.world.set(12, 0, 16, id::SWITCH);
        advance(&mut sim, 40);
        assert_eq!(sim.world.get(19, 0, 16), id::LAMP);
        for x in 13..19 {
            assert_eq!(sim.world.get(x, 0, 16), id::FILAMENT);
        }
    }

    #[test]
    fn flow_spares_circuits_but_still_washes_away_grass() {
        for fluid in [id::WATER, id::EMBERFLOW] {
            let mut w = stage(0);
            w.set(10, 0, 10, fluid);
            for item in [id::FILAMENT, with_meta(id::FILAMENT, 1), id::SWITCH, id::LOGIC_ANY, id::ECHO, id::PUSHER, id::COFFER] {
                w.set(11, 0, 10, item);
                assert!(!update(&mut w, 11, 0, 10));
                assert_eq!(w.get(11, 0, 10), item);
            }
            w.set(11, 0, 10, id::SUN_GRASS);
            assert!(update(&mut w, 11, 0, 10));
            assert_eq!(w.get(11, 0, 10), with_meta(fluid, 1));
        }
    }

    fn settle(w: &mut World) -> usize {
        for round in 0..400 {
            let mut todo = std::mem::take(&mut w.changed);
            todo.sort();
            todo.dedup();
            let mut any = false;
            for (x, y, z) in todo {
                for (dx, dy, dz) in [(0, 0, 0), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                    any |= update(w, x + dx, y + dy, z + dz);
                }
            }
            if !any {
                return round;
            }
        }
        panic!("water never settled");
    }

    #[test]
    fn a_spring_spreads_seven_blocks_and_drains_when_removed() {
        let mut w = stage(1);
        w.set(16, 0, 16, id::WATER);
        settle(&mut w);
        let wet = |w: &World| (0..32).flat_map(|z| (0..32).map(move |x| (x, z))).filter(|&(x, z)| fluid_in(w.get(x, 0, z)).is_some()).count();
        // A diamond of radius 7.
        assert_eq!(wet(&w), 113);
        assert_eq!(meta_of(w.get(20, 0, 16)), 4);
        w.set(16, 0, 16, id::AIR);
        settle(&mut w);
        assert_eq!(wet(&w), 0);
    }

    #[test]
    fn water_falls_and_two_springs_make_a_pond() {
        let mut w = stage(1);
        for y in 0..5 {
            w.set(10, y, 10, id::FELLSTONE);
        }
        w.set(10, 5, 10, id::WATER);
        settle(&mut w);
        assert_eq!(meta_of(w.get(11, 2, 10)) & FALLING, FALLING);
        assert!(fluid_in(w.get(14, 0, 10)).is_some());

        let mut w = stage(1);
        for (x, z) in [(4, 5), (6, 5), (5, 4), (5, 6), (7, 6), (3, 5)] {
            w.set(x, 0, z, id::FELLSTONE);
        }
        w.set(4, 0, 5, id::WATER);
        w.set(6, 0, 5, id::WATER);
        settle(&mut w);
        assert_eq!(w.get(5, 0, 5), id::WATER);
    }

    #[test]
    fn water_quenches_emberflow() {
        let mut w = stage(1);
        w.set(10, 0, 10, id::EMBERFLOW);
        w.set(12, 0, 10, id::WATER);
        settle(&mut w);
        assert_eq!(w.get(10, 0, 10), id::BASALT);
        w.set(12, 1, 10, with_meta(id::EMBERFLOW, FALLING));
        assert!(update(&mut w, 12, 1, 10));
        assert_eq!(w.get(12, 1, 10), id::CINDERROCK);
    }

    #[test]
    fn quenching_checks_every_face_before_spreading() {
        let mut w = stage(0);
        for [dx, dy, dz] in crate::block::FACE_DIR {
            for (heat, wet, stone) in [
                (id::EMBERFLOW, with_meta(id::WATER, 2), id::BASALT),
                (with_meta(id::EMBERFLOW, 2), id::SEA_RIBBON, id::CINDERROCK),
            ] {
                w.set(16, 2, 16, heat);
                w.set(16 + dx, 2 + dy, 16 + dz, wet);
                w.changed.clear();
                assert!(update(&mut w, 16, 2, 16));
                assert_eq!(w.get(16, 2, 16), stone, "face {dx},{dy},{dz}");
                assert_eq!(w.changed, [(16, 2, 16)]);
                w.set(16 + dx, 2 + dy, 16 + dz, id::AIR);
            }
        }
    }
}
