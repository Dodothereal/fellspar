use super::build;
use crate::block::{Shape, id, id_of, meta_of, reg};
use crate::chunk::{ColPos, section_of, vi};
use crate::physics::{raycast, tests::stage};
use crate::player::{Intent, Mode, Player, REACH};
use crate::sim::Sim;
use crate::world::World;
use glam::DVec3;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

type Point = (i32, i32, i32);
const BELL: Point = (13, 0, 0);
const COFFER: Point = (14, 0, 4);
const ANVIL: Point = (16, 0, 4);

#[test]
fn palace_stays_grounded_and_keeps_the_court_and_crossings_open() {
    let mut profiles = FxHashSet::default();
    for hash in 0..12 {
        let mut plan = FxHashMap::default();
        let mut skyline = [0; 37];
        build(hash, &mut |x, y, z, b| {
            assert!(x.abs().max(z.abs()) <= 18 && (-5..=42).contains(&y));
            assert!(b != id::AIR && b <= 255 && usize::from(b) < reg().defs.len());
            assert!(
                plan.insert((x, y, z), b).is_none(),
                "overlap at {x},{y},{z}"
            );
            let peak = &mut skyline[(x + 18) as usize];
            *peak = y.max(*peak);
        });
        profiles.insert(skyline);
        for (pos, b) in [
            (BELL, id::VIGIL_BELL),
            (COFFER, id::COFFER),
            (ANVIL, id::ANVIL),
        ] {
            let (x, y, z) = pos;
            assert_eq!(plan[&pos], b);
            assert_eq!(plan.values().filter(|&&id| id == b).count(), 1);
            assert!(reg().opaque(plan[&(x, y - 1, z)]));
            assert!((1..=3).all(|dy| !plan.contains_key(&(x, y + dy, z))));
        }
        let mut stack = Vec::new();
        for x in -18i32..=18 {
            for z in -18i32..=18 {
                assert!(reg().solid(plan[&(x, -1, z)]));
                stack.push((x, -1, z));
                let arena = x * x + z * z <= 121;
                if arena || x.abs().min(z.abs()) <= 2 {
                    assert_eq!(reg().def(plan[&(x, -1, z)]).shape, Shape::Cube);
                    for y in 0..=if arena { 11 } else { 4 } {
                        assert!(
                            (x, y, z) == BELL || !plan.contains_key(&(x, y, z)),
                            "obstacle {x},{y},{z}"
                        );
                    }
                }
            }
        }
        for (&(x, y, z), &b) in &plan {
            if b == id::HANGING_VINE {
                let above = plan[&(x, y + 1, z)];
                assert!(above == b || reg().solid(above));
            } else if reg().def(b).needs_floor || reg().def(b).falls {
                assert!(reg().solid(plan[&(x, y - 1, z)]));
            }
        }
        // Every finial, chain and crescent tip must touch the structure by
        // a face, even when it is on a different column from the footing.
        while let Some((x, y, z)) = stack.pop() {
            if plan.remove(&(x, y, z)).is_some() {
                stack.extend([
                    (x + 1, y, z),
                    (x - 1, y, z),
                    (x, y + 1, z),
                    (x, y - 1, z),
                    (x, y, z + 1),
                    (x, y, z - 1),
                ]);
            }
        }
        assert!(plan.is_empty(), "detached block {:?}", plan.keys().next());
    }
    assert!(profiles.len() >= 3);
}

#[test]
fn skyreach_lights_the_whole_court_even_without_daylight() {
    use crate::light::light_column;
    use crate::worldgen::{Dimension, Generator, column::generate};

    let g = Generator::in_dimension(2026, Dimension::Aether);
    let s = g.starfall().unwrap();
    let mut columns = FxHashMap::default();
    let mut lit = FxHashMap::default();
    for dx in -11..=11 {
        for dz in -11..=11 {
            if dx * dx + dz * dz > 121 {
                continue;
            }
            let (x, y, z) = (s.x + dx, s.y, s.z + dz);
            let pos = ColPos::of_block(x, z);
            let light = lit.entry(pos).or_insert_with(|| {
                let area = std::array::from_fn(|i| pos.offset(i as i32 % 3 - 1, i as i32 / 3 - 1));
                for p in area {
                    columns.entry(p).or_insert_with(|| generate(&g, p));
                }
                light_column(&area.map(|p| &columns[&p]))
            });
            let (lx, lz) = ((x & 31) as usize, (z & 31) as usize);
            let column = &columns[&pos];
            assert_eq!(column.get(lx, y - 1, lz), super::pavement(dx, dz));
            assert_eq!(column.sky[lz * 32 + lx] as i32, y);
            let glow = light[section_of(y).unwrap()].get(vi(lx, (y & 31) as usize, lz));
            assert!(glow & 0xfff0 != 0, "dark floor at {dx},{dz}");
        }
    }
}

fn palace(hash: u32) -> World {
    let mut w = stage(1);
    build(hash, &mut |x, y, z, b| {
        let column = w.columns.get_mut(&ColPos::of_block(x, z)).unwrap();
        let section = &mut Arc::make_mut(&mut column.col).blocks[section_of(y).unwrap()];
        Arc::make_mut(section).set(
            vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize),
            b,
        );
    });
    w
}

fn feet((x, y, z): Point) -> DVec3 {
    DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5)
}

fn walk(w: &World, p: &mut Player, target: Point) {
    let goal = feet(target);
    p.yaw = 0.0;
    for _ in 0..1440 {
        let d = goal - p.pos;
        let intent = Intent {
            forward: (-d.z).clamp(-1.0, 1.0),
            strafe: d.x.clamp(-1.0, 1.0),
            ..Default::default()
        };
        p.travel(w, intent, 1.0 / 120.0);
        if p.contact.floor && p.pos.distance(goal) < 0.04 {
            return;
        }
    }
    panic!("stopped at {} on the way to {target:?}", p.pos);
}

fn aim(w: &World, p: &Player, target: Point) {
    let dir = feet(target) + 0.5 * DVec3::Y - p.eye();
    let hit = raycast(w, p.eye(), dir, REACH, false);
    assert_eq!(
        hit.map(|hit| hit.block),
        Some(target.into()),
        "from {} towards {target:?}",
        p.eye()
    );
}

#[test]
fn wander_crosses_both_axes_and_walks_the_high_loop_and_workshop() {
    for hash in [0, 2, 3] {
        let w = palace(hash);
        let mut p = Player::new(feet((18, 0, 0)), Mode::Wander);
        walk(&w, &mut p, (16, 0, 0));
        for target in [BELL, COFFER, ANVIL] {
            aim(&w, &p, target);
        }
        for point in [
            (16, 0, 1),
            (-18, 0, 1),
            (0, 0, 1),
            (0, 0, -18),
            (0, 0, 18),
            (0, 0, 1),
            (18, 0, 1),
        ] {
            walk(&w, &mut p, point);
        }
        for point in [
            (18, 0, 13),
            (0, 6, 13),
            (0, 6, 17),
            (-16, 6, 17),
            (-16, 6, 15),
        ] {
            walk(&w, &mut p, point);
        }
        for z in 14..=16 {
            aim(&w, &p, (-17, 6, z));
        }
        for point in [
            (-16, 6, 17),
            (0, 6, 17),
            (0, 6, 13),
            (-17, 12, 13),
            (-17, 12, -13),
            (0, 6, -13),
            (0, 6, -17),
            (-16, 6, -17),
            (-16, 6, -15),
            (-16, 6, -17),
            (0, 6, -17),
            (0, 6, -13),
            (18, 0, -13),
            (18, 0, 0),
        ] {
            walk(&w, &mut p, point);
        }
    }
}

#[test]
fn harps_and_hidden_thresholds_ring_and_light() {
    let mut sim = Sim::new(palace(0), Player::new(feet((0, 0, 0)), Mode::Wander));
    sim.rules.spawns = false;
    for side in [-1, 1] {
        let keys = [5, 7, 9].map(|z| ((-15, 0, z * side), (-16, 0, z * side), (-14, 0, z * side)));
        for (key, chime, lamp) in keys.into_iter().chain([(
            (-10, 6, 17 * side),
            (-10, 6, 16 * side),
            (-10, 6, 18 * side),
        )]) {
            sim.player.relocate(feet(key));
            for _ in 0..6 {
                sim.step();
            }
            let tone = sim.world.get(chime.0, chime.1, chime.2);
            assert_eq!(
                (id_of(tone), meta_of(tone)),
                (id::CHIME, 1),
                "silent at {key:?}"
            );
            assert_eq!(sim.world.get(lamp.0, lamp.1, lamp.2), id::LAMP_ON);
        }
    }
}
