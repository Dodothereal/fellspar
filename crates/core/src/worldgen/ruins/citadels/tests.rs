use super::{Ruin, build, coffer, secret};
use crate::block::{Model, Shape, id, reg};
use crate::chunk::{ColPos, section_of, vi};
use crate::physics::{raycast, tests::stage};
use crate::player::{Intent, Mode, Player, REACH};
use crate::world::World;
use glam::DVec3;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

type Pos = (i32, i32, i32);
type Plan = HashMap<Pos, u16>;

const KINDS: [Ruin; 3] = [Ruin::Heartroot, Ruin::BrassMeridian, Ruin::TempestRoost];

fn plan(kind: Ruin, hash: u32) -> Plan {
    let mut p = Plan::new();
    build(kind, hash, &mut |x, y, z, b| {
        assert!(x.abs().max(z.abs()) <= 18 && (-8..=29).contains(&y));
        assert!(b != id::AIR && b <= 255 && usize::from(b) < reg().defs.len());
        assert!(
            x * x + z * z > 100 || !(0..=8).contains(&y),
            "{kind:?} obstructed at {x},{y},{z}"
        );
        p.insert((x, y, z), b);
    });
    for ((x, y, z), b) in [
        (coffer(kind), id::COFFER),
        ((0, 0, -11), id::VIGIL_BELL),
        (secret(kind), id::RELIQUARY),
    ] {
        assert!(reg().opaque(p[&(x, y - 1, z)]));
        for dy in 0..=2 {
            assert!(
                !p.contains_key(&(x, y + dy, z)),
                "{kind:?} blocked {x},{y},{z}"
            );
        }
        p.insert((x, y, z), b);
    }
    p
}

// Trace from the approach at standing eye height to the centre of the
// item. Only an opaque voxel counts as concealment, never glass or leaves.
fn concealed(p: &Plan, (x, y, z): Pos) -> bool {
    (1..256).any(|i| {
        let t = f64::from(i) / 256.0;
        let at = |from: f64, to: i32| (from + (f64::from(to) + 0.5 - from) * t).floor() as i32;
        let cell = (at(0.5, x), at(1.6, y), at(-17.5, z));
        p.get(&cell).is_some_and(|&b| reg().opaque(b))
    })
}

#[test]
fn courts_and_sightlines() {
    for kind in KINDS {
        let mut silhouettes = HashSet::new();
        for seed in 0..12 {
            let p = plan(kind, seed);
            let mut skyline = [0; 37];
            for z in -18..=10 {
                for x in -10..=10 {
                    if x * x + z * z <= 100 || z < -10 && (-2..=2).contains(&x) {
                        assert!(reg().opaque(p[&(x, -1, z)]));
                        if z < -10 && (x, z) != (0, -11) {
                            assert!((0..=2).all(|y| !p.contains_key(&(x, y, z))));
                        }
                    }
                }
            }
            assert!(concealed(&p, secret(kind)), "{kind:?} exposed secret");
            assert!(!concealed(&p, coffer(kind)), "{kind:?} hidden supplies");
            for (&(x, y, z), &b) in &p {
                let column = &mut skyline[(x + 18) as usize];
                *column = (*column).max(y);
                let def = reg().def(b);
                if def.needs_floor || def.falls || matches!(def.shape, Shape::Model(Model::Lantern))
                {
                    assert!(reg().solid(p[&(x, y - 1, z)]));
                }
            }
            silhouettes.insert(skyline);
        }
        assert!(silhouettes.len() >= 3, "{kind:?} identical profiles");
    }
}

// Set the terrain directly so this test only needs collision and picking,
// without relighting the court after every individual block.
fn stage_plan(kind: Ruin, seed: u32) -> World {
    let mut w = stage(1);
    for ((x, y, z), b) in plan(kind, seed) {
        let c = w.columns.get_mut(&ColPos::of_block(x, z)).unwrap();
        let section = &mut Arc::make_mut(&mut c.col).blocks[section_of(y).unwrap()];
        let index = vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize);
        Arc::make_mut(section).set(index, b);
    }
    w
}

fn walk(w: &World, p: &mut Player, x: i32, z: i32) {
    for _ in 0..1200 {
        let dx = f64::from(x) + 0.5 - p.pos.x;
        let dz = f64::from(z) + 0.5 - p.pos.z;
        if dx.hypot(dz) < 0.09 && p.contact.floor {
            return;
        }
        let intent = Intent {
            forward: -dz,
            strafe: dx,
            ..Default::default()
        };
        let fall = p.travel(w, intent, 1.0 / 120.0);
        assert!(fall.is_none_or(|drop| drop <= 1.0), "fell at {}", p.pos);
    }
    panic!("stopped at {} on the way to {x},{z}", p.pos);
}

fn aim(w: &World, p: &Player, (x, y, z): Pos) {
    let target = DVec3::new(f64::from(x), f64::from(y), f64::from(z)) + 0.5;
    let hit = raycast(w, p.eye(), target - p.eye(), REACH, false);
    assert_eq!(
        hit.map(|h| h.block),
        Some((x, y, z).into()),
        "from {}",
        p.pos
    );
}

#[test]
fn wander_to_both_rewards_and_back_without_jumping() {
    for kind in KINDS {
        for seed in 0..3 {
            let w = stage_plan(kind, seed);
            for s in [-1, 1] {
                let mut p = Player::new(DVec3::new(0.5, 0.0, -17.5), Mode::Wander);
                p.yaw = 0.0;
                walk(&w, &mut p, 2 * coffer(kind).0.signum(), -16);
                aim(&w, &p, coffer(kind));
                walk(&w, &mut p, 0, -14);
                aim(&w, &p, (0, 0, -11));
                walk(&w, &mut p, s, -14);
                walk(&w, &mut p, s, -9);
                let path: &[(i32, i32)] = match kind {
                    Ruin::Heartroot => &[(13, -9), (13, 13), (1, 13)],
                    Ruin::BrassMeridian => &[(15, -9), (15, 15), (1, 15)],
                    Ruin::TempestRoost => {
                        &[(0, -9), (0, 11), (14, 11), (14, -10), (14, 15), (1, 15)]
                    }
                    _ => unreachable!(),
                };
                for &(x, z) in path {
                    walk(&w, &mut p, s * x, z);
                }
                assert_eq!(p.pos.y.round() as i32, secret(kind).1);
                aim(&w, &p, secret(kind));
                for &(x, z) in path.iter().rev().skip(1) {
                    walk(&w, &mut p, s * x, z);
                }
                walk(&w, &mut p, s, -9);
                walk(&w, &mut p, s, -18);
                assert!(p.pos.y.abs() < 0.01);
            }
        }
    }
}

#[test]
fn forge_and_gate_chimes_ring_and_watch_lamps_toggle() {
    use crate::block::with_meta;
    use crate::resonance::{Effect, update};

    for (kind, x, z) in [
        (Ruin::BrassMeridian, 0, 15),
        (Ruin::TempestRoost, -7, -13),
        (Ruin::TempestRoost, 7, -13),
    ] {
        let mut w = stage_plan(kind, 0);
        assert_eq!(w.get(x, 0, z), id::TREADLE);
        w.set(x, 0, z, with_meta(id::TREADLE, 1));
        let mut effects = Vec::new();
        update(&mut w, (x, 0, z), &mut effects);
        assert!(effects.contains(&Effect::Chime((x, 0, z + 1))));
    }

    let mut w = stage_plan(Ruin::TempestRoost, 0);
    for x in [-15, -13, 13, 15] {
        assert_eq!(w.get(x, 6, -12), id::SWITCH);
        for (on, lamp) in [(1, id::LAMP_ON), (0, id::LAMP)] {
            w.set(x, 6, -12, with_meta(id::SWITCH, on));
            update(&mut w, (x, 6, -12), &mut Vec::new());
            assert_eq!(w.get(x, 6, -13), lamp);
        }
    }
}
