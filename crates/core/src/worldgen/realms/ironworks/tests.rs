use super::build;
use crate::block::{Model, Shape, id, reg};
use crate::chunk::{ColPos, section_of, vi};
use crate::creature::Kind;
use crate::physics::{raycast, tests::stage};
use crate::player::{Intent, Mode, Player, REACH};
use crate::world::World;
use glam::DVec3;
use std::collections::HashMap;
use std::sync::Arc;

type Pos = (i32, i32, i32);
type Plan = HashMap<Pos, u16>;

fn plan(hash: u32) -> Plan {
    let mut blocks = Plan::new();
    build(hash, &mut |x, y, z, b| {
        assert!(
            x.abs().max(z.abs()) <= 22 && y >= -1,
            "outside footprint at {x},{y},{z}"
        );
        assert!(b != id::AIR && b <= 255 && usize::from(b) < reg().defs.len());
        assert!(!matches!(b, id::EMBERFLOW | id::WATER | id::BRAMBLEBERRY));
        assert!(
            x * x + z * z > 144 || !(0..=9).contains(&y),
            "blocked at {x},{y},{z}"
        );
        if x >= 12 && z.abs() <= 2 && y >= 0 {
            assert_eq!((x, y, z, b), (14, 0, 0, id::VIGIL_BELL));
        }
        blocks.insert((x, y, z), b);
    });
    blocks
}

#[test]
fn the_road_and_ring_stay_open_and_the_supplies_are_unique() {
    for h in (0..12).chain([u32::MAX]) {
        let p = plan(h);
        for x in -22..=22 {
            for z in -22..=22 {
                assert!(reg().opaque(p[&(x, -1, z)]));
            }
        }
        for (&(x, y, z), &b) in &p {
            let def = reg().def(b);
            if def.needs_floor
                || def.falls
                || matches!(def.shape, Shape::Model(Model::Wick | Model::Lantern))
            {
                assert!(
                    p.get(&(x, y - 1, z)).is_some_and(|&v| reg().solid(v)),
                    "unsupported {} at {x},{y},{z}",
                    def.key
                );
            }
        }
        for (x, z, b) in [
            (14, 0, id::VIGIL_BELL),
            (16, 5, id::COFFER),
            (18, 5, id::ANVIL),
        ] {
            assert_eq!(p[&(x, 0, z)], b);
            assert!((1..=2).all(|y| !p.contains_key(&(x, y, z))));
            if b != id::ANVIL {
                assert_eq!(p.values().filter(|&&v| v == b).count(), 1);
            }
        }
    }
}

// Install the generated cells directly, as terrain generation does. No
// individual edit marks or lighting jobs are needed for collision tests.
fn world(hash: u32) -> World {
    let mut w = stage(1);
    for ((x, y, z), b) in plan(hash) {
        let col = w.columns.get_mut(&ColPos::of_block(x, z)).unwrap();
        let section = &mut Arc::make_mut(&mut col.col).blocks[section_of(y).unwrap()];
        Arc::make_mut(section).set(
            vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize),
            b,
        );
    }
    w
}

fn walk(w: &World, p: &mut Player, x: i32, z: i32, y: i32) {
    for _ in 0..1600 {
        let dx = f64::from(x) + 0.5 - p.pos.x;
        let dz = f64::from(z) + 0.5 - p.pos.z;
        if dx.hypot(dz) < 0.09 && p.contact.floor {
            assert!(
                (p.pos.y - f64::from(y)).abs() < 0.01,
                "wrong level at {}",
                p.pos
            );
            return;
        }
        let intent = Intent {
            forward: -dz,
            strafe: dx,
            ..Default::default()
        };
        let fall = p.travel(w, intent, 1.0 / 120.0);
        assert!(
            p.pos.distance(DVec3::new(0.5, 0.0, 0.5)) <= 26.0,
            "left siege at {}",
            p.pos
        );
        assert!(fall.is_none_or(|drop| drop <= 1.0), "fell at {}", p.pos);
    }
    panic!("stopped at {} on the way to {x},{y},{z}", p.pos);
}

fn aim(w: &World, p: &Player, (x, y, z): Pos) {
    let target = DVec3::new(f64::from(x), f64::from(y), f64::from(z)) + 0.5;
    let hit = raycast(w, p.eye(), target - p.eye(), REACH, false);
    assert_eq!(hit.map(|h| h.block), Some([x, y, z]), "from {}", p.pos);
}

#[test]
fn arrival_rooms_and_a_complete_wander_circuit_without_jumping() {
    for h in 0..3 {
        let w = world(h);
        let mut p = Player::new(DVec3::new(22.5, 0.0, 0.5), Mode::Wander);
        p.yaw = 0.0;
        walk(&w, &mut p, 17, 0, 0);
        aim(&w, &p, (14, 0, 0));
        walk(&w, &mut p, 17, 3, 0);
        aim(&w, &p, (16, 0, 5));
        aim(&w, &p, (18, 0, 5));
        for s in [1, -1] {
            walk(&w, &mut p, 17, 2 * s, 0);
            walk(&w, &mut p, 12, 2 * s, 0);
            walk(&w, &mut p, 12, 12 * s, 0);
            walk(&w, &mut p, 17, 12 * s, 0);
            aim(&w, &p, if s > 0 { (17, 0, 10) } else { (17, 0, -11) });
            walk(&w, &mut p, 9, 12 * s, 0);
            walk(&w, &mut p, 9, 18 * s, 0);
            walk(&w, &mut p, -5, 18 * s, 6);
            walk(&w, &mut p, -5, 14 * s, 6);
            walk(&w, &mut p, 0, 14 * s, 6);
            walk(&w, &mut p, -5, 14 * s, 6);
            walk(&w, &mut p, -5, 18 * s, 6);
            walk(&w, &mut p, -14, 18 * s, 10);
            walk(&w, &mut p, -20, 12 * s, 10);
            walk(&w, &mut p, -20, 0, 10);
            walk(&w, &mut p, -15, 0, 10);
            let bell = DVec3::new(14.5, 0.5, 0.5);
            let hit = raycast(&w, p.eye(), bell - p.eye(), 32.0, false).unwrap();
            assert_eq!(hit.block, [14, 0, 0]);
            walk(&w, &mut p, -20, 0, 10);
            walk(&w, &mut p, -20, -12 * s, 10);
            walk(&w, &mut p, -14, -18 * s, 10);
            walk(&w, &mut p, 9, -18 * s, 0);
            walk(&w, &mut p, 9, -2 * s, 0);
            walk(&w, &mut p, 17, -2 * s, 0);
        }
        walk(&w, &mut p, 22, 0, 0);
    }
}

#[test]
fn kilnheart_can_turn_and_cross_the_ring() {
    let w = world(0);
    let body = Kind::Kilnheart.traits().body;
    for x in -10..=10 {
        for z in -10..=10 {
            if x * x + z * z > 100 {
                continue;
            }
            let at = DVec3::new(f64::from(x) + 0.5, 0.0, f64::from(z) + 0.5);
            assert!(
                body.has_floor(&w, at) && !body.stuck(&w, at),
                "blocked at {at}"
            );
        }
    }
}

// Rings, stepped stays and canted hammer heads must connect by faces.
// A diagonal corner touch alone leaves a piece floating in the skyline.
#[test]
fn the_cranes_and_chimneys_are_tied_into_the_building() {
    let mut profiles = std::collections::HashSet::new();
    for h in 0..12 {
        let mut p = plan(h);
        let mut tops = [0; 2];
        for &(x, y, z) in p.keys() {
            if x < -12 {
                let i = usize::from(z > 0);
                tops[i] = tops[i].max(y);
            }
        }
        profiles.insert(tops);
        let mut visit = vec![(0, -1, 0)];
        while let Some(at @ (x, y, z)) = visit.pop() {
            if p.remove(&at).is_some() {
                for [dx, dy, dz] in crate::block::FACE_DIR {
                    visit.push((x + dx, y + dy, z + dz));
                }
            }
        }
        assert!(p.is_empty(), "hash {h}: detached at {:?}", p.keys().next());
    }
    assert!(profiles.len() >= 3);
}

#[test]
fn the_generated_ring_is_lit_across_column_boundaries() {
    use crate::light::light_column;
    use crate::worldgen::{Dimension, Generator, column::generate};

    let generator = Generator::in_dimension(2026, Dimension::Cinder);
    let s = generator.ironworks().unwrap();
    let mut terrain = HashMap::new();
    let mut lighting = HashMap::new();
    for dx in -12..=12 {
        for dz in -12..=12 {
            if dx * dx + dz * dz > 144 {
                continue;
            }
            let (x, z) = (s.x + dx, s.z + dz);
            let col = ColPos::of_block(x, z);
            let light = lighting.entry(col).or_insert_with(|| {
                let area = std::array::from_fn(|i| col.offset(i as i32 % 3 - 1, i as i32 / 3 - 1));
                for p in area {
                    terrain.entry(p).or_insert_with(|| generate(&generator, p));
                }
                light_column(&area.map(|p| &terrain[&p]))
            });
            let (u, v) = ((x & 31) as usize, (z & 31) as usize);
            let column = &terrain[&col];
            assert_eq!(column.get(u, s.y - 1, v), super::paving(dx, dz, s.hash));
            assert!((s.y..s.y + 10).all(|y| column.get(u, y, v) == id::AIR));
            // Ignore the sunlight nibble. The inlays and lanterns should
            // reach both feet and eye level, even under the cranes.
            for y in [s.y, s.y + 1] {
                let cell = light[section_of(y).unwrap()].get(vi(u, (y & 31) as usize, v));
                assert_ne!(cell & 0xfff0, 0, "dark at {dx},{y},{dz}");
            }
        }
    }
}
