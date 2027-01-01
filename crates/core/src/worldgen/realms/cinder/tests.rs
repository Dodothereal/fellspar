use super::{EAST, LANDING, ROAD_Z, WEST, WORKS_X};
use crate::block::{id, reg};
use crate::chunk::{CS, ColPos, Light};
use crate::item::{Stack, it};
use crate::physics::raycast;
use crate::player::{Intent, Mode, Player, REACH};
use crate::world::{Loaded, World};
use crate::worldgen::{Dimension, Generator, column::generate, far, realms, ruins};
use glam::DVec3;
use std::sync::Arc;

#[test]
fn ironworks_map_and_kit_belong_only_to_vigils_in_cinderdeep() {
    let mut g = Generator::in_dimension(2026, Dimension::Cinder);
    let s = g.ironworks().unwrap();
    assert_eq!((s.x, s.y, s.z, s.turn()), (-84, 18, 8, 0));
    assert_eq!(s.bell(), Some((-70, 18, 8)));
    assert_eq!(ruins::nearest(&g, s.kind, 0, 0), Some(s));
    let names = |g: &Generator| {
        let mut points = Vec::new();
        g.landmarks(-84, 8, 0, |x, z, name| points.push((x, z, name)));
        points
    };
    assert_eq!(names(&g), [(s.x, s.z, s.kind.name())]);
    let kit = ruins::loot(&g, -68, 18, 13).unwrap();
    for (item, count) in [
        (it::TONIC, 2),
        (it::ROAST_HAUNCH, 8),
        (it::ARROW, 8),
        (it::IRON_BLADE, 1),
        (it::COPPER_BAR, 2),
    ] {
        assert!(kit.contains(&Stack::new(item, count)));
    }
    assert!(ruins::loot(&g, -68, 18, 12).is_none());
    for d in [Dimension::Surface, Dimension::Aether] {
        assert!(Generator::in_dimension(2026, d).ironworks().is_none());
    }
    for (expanded, vigils) in [(true, false), (false, true)] {
        g.expanded = expanded;
        g.vigils = vigils;
        assert!(g.ironworks().is_none() && names(&g).is_empty());
        assert!(ruins::loot(&g, -68, 18, 13).is_none());
        assert!(ruins::nearest(&g, s.kind, 0, 0).is_none());
        assert!(realms::sample(&g, -34, ROAD_Z).bridge.is_none());
        let c = generate(&g, ColPos::of_block(-70, 8));
        assert_ne!(c.get((-70 & 31) as usize, 18, 8), id::VIGIL_BELL);
    }
}

#[test]
fn ironworks_has_a_dry_foundation_and_a_level_road_on_every_shelf() {
    for seed in 0..64 {
        let g = Generator::in_dimension(seed, Dimension::Cinder);
        for x in WORKS_X - 22..=WORKS_X + 22 {
            for z in ROAD_Z - 22..=ROAD_Z + 22 {
                let p = realms::sample(&g, x, z);
                assert!(p.top == LANDING && p.bridge.is_none());
                let mut footing = [id::AIR; 6];
                p.paint(&g, x, z, 1, |y, block| {
                    assert!(y < LANDING, "obstruction at {x},{y},{z} on seed {seed}");
                    if y >= LANDING - 6 {
                        footing[(LANDING - 1 - y) as usize] = block;
                    }
                });
                assert!(footing.into_iter().all(|b| reg().opaque(b)));
            }
        }
        for x in WORKS_X + 23..=2 {
            for z in ROAD_Z - 2..=ROAD_Z + 2 {
                assert_eq!(realms::sample(&g, x, z).height(), LANDING);
            }
        }
    }
}

fn walk(w: &World, p: &mut Player, x: i32, z: i32) {
    let goal = DVec3::new(x as f64 + 0.5, LANDING as f64, z as f64 + 0.5);
    for _ in 0..2400 {
        let d = goal - p.pos;
        let intent = Intent {
            forward: (-d.z).clamp(-1.0, 1.0),
            strafe: d.x.clamp(-1.0, 1.0),
            ..Default::default()
        };
        p.travel(w, intent, 1.0 / 120.0);
        assert!(p.wading.is_none() && p.contact.floor && p.pos.y == goal.y);
        if p.pos.distance(goal) < 0.04 {
            return;
        }
    }
    panic!("stopped at {} on the way to {goal}", p.pos);
}

#[test]
fn wander_can_follow_the_beacons_and_reach_both_sockets() {
    for seed in [0, 1, 2026, 81329, u64::MAX - 42] {
        let mut w = World::in_dimension(seed, Dimension::Cinder);
        for cx in -3..=0 {
            let pos = ColPos::new(cx, 0);
            w.columns.insert(
                pos,
                Loaded {
                    col: Arc::new(generate(&w.generator, pos)),
                    light: Some(Arc::new(std::array::from_fn(|_| {
                        Arc::new(Light::Uniform(15))
                    }))),
                    rev: 0,
                    edited: 0,
                    unsaved: false,
                    shown: 0,
                },
            );
        }
        for x in WORKS_X + 23..=0 {
            for z in ROAD_Z - 2..=ROAD_Z + 2 {
                assert!(reg().opaque(w.get(x, LANDING - 1, z)));
                assert!((LANDING..LANDING + 6).all(|y| w.get(x, y, z) == id::AIR));
            }
        }
        for side in [-1, 1] {
            assert_eq!(w.get(-28, -1, ROAD_Z + side * 7), id::EMBERFLOW);
            for x in WEST..=EAST {
                assert!(reg().solid(w.get(x, LANDING, ROAD_Z + 3 * side)));
            }
            assert_eq!(
                w.get(EAST, LANDING + 5, ROAD_Z + 3 * side),
                id::LANTERN_WARM
            );
        }
        assert_eq!(w.get(-28, -1, ROAD_Z), id::EMBERFLOW);
        assert_eq!(w.get(-28, 8, ROAD_Z), id::AIR);
        let mut p = Player::new(w.generator.arrival(), Mode::Wander);
        p.yaw = 0.0;
        walk(&w, &mut p, 0, ROAD_Z);
        for ((x, y, z), block, approach) in [
            ((-70, 18, 8), id::VIGIL_BELL, 8),
            ((-68, 18, 13), id::COFFER, 10),
        ] {
            walk(&w, &mut p, -67, approach);
            assert_eq!(w.get(x, y, z), block);
            let aim = DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) - p.eye();
            let hit = raycast(&w, p.eye(), aim, REACH, false).unwrap();
            assert_eq!(hit.block, [x, y, z]);
        }
        walk(&w, &mut p, -67, ROAD_Z);
        walk(&w, &mut p, 0, ROAD_Z);
        walk(&w, &mut p, 0, 0);
    }
}

#[test]
fn distant_bridge_crosses_the_fault_at_all_building_scales() {
    let g = Generator::in_dimension(17, Dimension::Cinder);
    for level in 1..=3 {
        let step = 1 << level;
        let road = far::generate_far(&g, level, -1, 0, None);
        let at = |c: &far::FarColumn, x: i32, y: i32, z: i32| {
            let local = |v: i32| ((v >> level) & 31) as usize + 1;
            let ly = ((y >> c.layer_level) - c.sy0 * CS as i32 + 1) as usize;
            c.blocks[(ly * far::FW + local(z)) * far::FW + local(x)] as u16
        };
        for i in -32..0 {
            let x = i * step + step / 2;
            if (WORKS_X + 23..0).contains(&x) {
                assert!(
                    reg().opaque(at(&road, x, LANDING - 1, ROAD_Z)),
                    "gap at x={x}, level {level}"
                );
            }
        }
        let court = far::generate_far(&g, level, WORKS_X >> (level + 5), 0, None);
        assert!(reg().solid(at(&court, WORKS_X, LANDING - 1, ROAD_Z)));
    }
}
