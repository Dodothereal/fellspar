use super::*;
use crate::{block::reg, chunk::ColPos, worldgen::column::generate};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
struct Plan(FxHashMap<(i32, i32, i32), u16>);

impl Canvas for Plan {
    fn put(&mut self, x: i32, y: i32, z: i32, block: u16, soft: bool) {
        assert!(!soft);
        assert!(usize::from(block) < reg().defs.len() && block <= 255);
        self.0.insert((x, y, z), block);
    }
}

#[test]
fn regional_plans_fit_their_clearing_and_vary_in_place() {
    for kind in Ruin::ALL.into_iter().filter(|k| k.regional()) {
        let mut variants = FxHashSet::default();
        for n in 0..24 {
            // Hold rotation constant to distinguish architecture from orientation.
            let site = Site {
                kind,
                x: 0,
                y: 0,
                z: 0,
                hash: mix(n, 87, 5, 2026) & 0x3fff_ffff,
            };
            let mut plan = Plan::default();
            build(&site, &mut plan);
            let mut palette = FxHashSet::default();
            let mut signature = 0;
            for (&(x, y, z), &b) in &plan.0 {
                assert!(
                    x.abs().max(z.abs()) <= kind.radius() && (-8..=if kind.court() { 29 } else { 27 }).contains(&y),
                    "{kind:?} at {x},{y},{z}"
                );
                if b != id::AIR {
                    palette.insert(b);
                    signature ^= mix(x, y, z, u32::from(b));
                }
            }
            assert!(
                palette.len() >= 10,
                "{kind:?} only {} materials",
                palette.len()
            );
            assert!(
                palette.iter().any(|&b| reg().emitted(b) != 0),
                "{kind:?} has no light"
            );
            assert_eq!(plan.0.get(&coffer(&site)), Some(&id::COFFER));
            variants.insert(signature);
        }
        assert!(variants.len() >= 3, "{kind:?} insufficient variation");
    }
}

#[test]
fn neighbouring_columns_reproduce_the_whole_site() {
    let g = Generator::new(2026);
    let mut split = 0;
    for kind in Ruin::ALL.into_iter().filter(|k| k.regional()) {
        let site = nearest(&g, kind, 0, 0).unwrap();
        let mut plan = Plan::default();
        build(&site, &mut plan);
        let mut columns = FxHashMap::default();
        for (&(x, y, z), &b) in &plan.0 {
            let pos = ColPos::of_block(x, z);
            let c = columns.entry(pos).or_insert_with(|| generate(&g, pos));
            let actual = c.get((x & 31) as usize, y, (z & 31) as usize);
            if b != id::AIR {
                assert_eq!(actual, b, "{kind:?} at {x},{y},{z}");
            }
        }
        split += usize::from(columns.len() > 1);
    }
    assert!(split >= 8);
}

#[test]
fn legacy_worlds_exclude_new_sites_and_keep_original_names() {
    let mut g = Generator::new(2026);
    g.expanded = false;
    assert!(nearest(&g, Ruin::Abbey, 0, 0).is_none());
    let mut count = 0;
    g.landmarks(-1500, -1500, 3000, |_, _, name| {
        assert!(Ruin::ALL[..4].iter().any(|k| k.name() == name));
        count += 1;
    });
    assert!(count > 0);
}
