//! Flowing water and emberflow.
//!
//! A fluid cell is either a source or a distance from one. Each update asks a
//! single question: given my neighbours, what should I be?

use crate::block::{State, id, id_of, meta_of, reg, with_meta};
use crate::mesh::{fluid_in, submerged};
use crate::world::World;

const FALLING: u16 = 8;

/// Ticks between updates.
pub fn pace(fluid: u16) -> u64 {
    if fluid == id::WATER { 4 } else { 14 }
}

/// How far a fluid spreads from its source.
fn reach(fluid: u16) -> u16 {
    if fluid == id::WATER { 7 } else { 4 }
}

fn floods(s: State) -> bool {
    let r = reg();
    let i = id_of(s);
    i == id::AIR || (r.def(s).replaceable && !r.fluid(s)) || (!r.solid(s) && !r.fluid(s) && r.def(s).hardness == 0.0 && !submerged(i))
}

/// Level of a cell as seen by the one next to it: 0 is full.
fn level(s: State, fluid: u16) -> Option<u16> {
    let i = id_of(s);
    if i != fluid {
        return submerged(i).then_some(0).filter(|_| fluid == id::WATER);
    }
    let m = meta_of(s);
    Some(if m & FALLING != 0 { 0 } else { m & 7 })
}

/// Settle one cell. Returns `true` if it changed.
pub fn update(w: &mut World, x: i32, y: i32, z: i32) -> bool {
    let s = w.get(x, y, z);
    let here = fluid_in(s);
    if submerged(id_of(s)) {
        return false;
    }
    if here.is_none() && !floods(s) {
        return false;
    }
    let side = [(1, 0), (-1, 0), (0, 1), (0, -1)];

    // Water meeting emberflow turns to stone.
    if here == Some(id::EMBERFLOW) {
        let wet = side.iter().any(|&(dx, dz)| fluid_in(w.get(x + dx, y, z + dz)) == Some(id::WATER)) || fluid_in(w.get(x, y + 1, z)) == Some(id::WATER);
        if wet {
            w.set(x, y, z, if meta_of(s) == 0 { id::BASALT } else { id::CINDERROCK });
            return true;
        }
    }

    // A source stays until something removes it.
    if here.is_some() && meta_of(s) == 0 {
        return false;
    }

    let mut want: Option<State> = None;
    for fluid in [id::WATER, id::EMBERFLOW] {
        if here.is_some_and(|h| h != fluid) {
            continue;
        }
        if fluid_in(w.get(x, y + 1, z)) == Some(fluid) {
            want = Some(with_meta(fluid, FALLING));
            break;
        }
        let mut best = u16::MAX;
        let mut sources = 0;
        for (dx, dz) in side {
            let n = w.get(x + dx, y, z + dz);
            let Some(l) = level(n, fluid) else { continue };
            if id_of(n) == fluid && meta_of(n) == 0 {
                sources += 1;
            }
            // Fluid only spreads sideways when it is resting on something.
            let under = w.get(x + dx, y - 1, z + dz);
            let resting = reg().solid(under) || (fluid_in(under) == Some(fluid) && meta_of(under) == 0 && meta_of(n) == 0);
            if resting || meta_of(n) == 0 && !floods(under) {
                best = best.min(l + 1);
            }
        }
        // Two water sources over a firm bed make a third: ponds refill.
        let bed = w.get(x, y - 1, z);
        if fluid == id::WATER && sources >= 2 && (reg().solid(bed) || (id_of(bed) == id::WATER && meta_of(bed) == 0)) {
            want = Some(fluid);
            break;
        }
        if best <= reach(fluid) {
            want = Some(with_meta(fluid, best));
            break;
        }
    }
    let target = want.unwrap_or(if here.is_some() { id::AIR } else { s });
    if target == s {
        return false;
    }
    w.set(x, y, z, target);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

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
    }
}
