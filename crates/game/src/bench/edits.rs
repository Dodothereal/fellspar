//! Edit a lit field without timing the construction of the field or edit list.

use super::{Report, field, median, secs};
use fellspar_core::block::{State, id};

const CALLS: usize = 4_000;

fn mixed_edits() -> Vec<(i32, i32, i32, State)> {
    let mut edits = Vec::with_capacity(CALLS);
    // Build 400 lamp posts from the ground up. Include column boundaries.
    for z in 0..20 {
        for x in 0..20 {
            for y in 0..5 {
                let block = if y == 4 { id::LANTERN_WARM } else { id::MARBLE };
                edits.push((x * 3 - 30, y, z * 3 - 30, block));
            }
        }
    }
    // A stride coprime to 2000 revisits every site once, in scattered order.
    // Move the lights down, cap the posts and remove the remaining stone.
    let sites = edits.len();
    for i in 0..sites {
        let (x, y, z, _) = edits[i * 137 % sites];
        let block = match y {
            2 => id::LANTERN_WARM,
            4 => id::MARBLE,
            _ => id::AIR,
        };
        edits.push((x, y, z, block));
    }
    edits
}

pub(super) fn measure(r: &mut Report, runs: usize) {
    // Original release trace. Coordinates repeat every 180 calls, in phase
    // with the material. Keep the denominator as attempts for comparisons.
    let mut world = field(3);
    let t = secs(|| {
        for i in 0..CALLS as i32 {
            let (x, z) = (i * 7 % 60 - 30, i * 13 % 60 - 30);
            world.set(x, i % 9, z, if i & 1 == 0 { id::LANTERN_WARM } else { id::MARBLE });
        }
    });
    assert_eq!(world.changed.len(), 180, "legacy edit trace changed");
    r.add("legacy set attempt (180 changes in 4000 calls)", t / CALLS as f64 * 1e6, "us");

    let edits = mixed_edits();
    assert_eq!(edits.len(), CALLS);
    let t = median(runs, || {
        let mut world = field(3);
        let t = secs(|| {
            for &(x, y, z, block) in &edits {
                world.set(x, y, z, block);
            }
        });
        // World::set returns Some even for identical blocks, but only real
        // mutations enter the simulation's change list.
        assert_eq!(world.changed.len(), CALLS, "mixed edit trace contains skipped or unchanged blocks");
        t / CALLS as f64
    });
    r.add("change one block and repair light (4000 mixed edits)", t * 1e6, "us");
}

#[cfg(test)]
mod tests {
    use super::*;
    use fellspar_core::block::reg;

    #[test]
    fn every_mixed_edit_changes_absorption_or_emission() {
        let mut world = field(3);
        let r = reg();
        let (mut placed, mut replaced, mut removed) = (0, 0, 0);
        for (x, y, z, block) in mixed_edits() {
            let old = world.set(x, y, z, block).expect("edit outside loaded field");
            assert!(r.def(old).absorb != r.def(block).absorb || r.emitted(old) != r.emitted(block));
            match (old, block) {
                (id::AIR, _) => placed += 1,
                (_, id::AIR) => removed += 1,
                _ => replaced += 1,
            }
        }
        assert_eq!(world.changed.len(), CALLS);
        assert_eq!((placed, replaced, removed), (2000, 800, 1200));
    }
}
