use super::{Point, Ruin, build, coffer, keys};
use crate::block::{Model, Shape, id, reg};
use crate::chunk::{ColPos, section_of, vi};
use crate::noise::mix;
use crate::physics::{raycast, tests::stage};
use crate::player::{Intent, Mode, Player, REACH};
use crate::world::World;
use glam::DVec3;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

const KINDS: [Ruin; 3] = [Ruin::Songwell, Ruin::LanternAscent, Ruin::StarLoom];
const BELL: Point = (0, 0, -8);
const DT: f64 = 1.0 / 120.0;

fn plan(kind: Ruin, hash: u32) -> FxHashMap<Point, u16> {
    let mut blocks = FxHashMap::default();
    build(kind, hash, &mut |x, y, z, b| {
        assert!(
            x.abs().max(z.abs()) <= 14 && (-8..=29).contains(&y),
            "{kind:?} at {x},{y},{z}"
        );
        assert!(b != id::AIR && b <= 255 && usize::from(b) < reg().defs.len());
        blocks.insert((x, y, z), b);
    });
    for (p, b) in [(BELL, id::VIGIL_BELL), (coffer(kind), id::COFFER)]
        .into_iter()
        .chain(
            keys(kind)
                .iter()
                .enumerate()
                .map(|(i, &p)| (p, kind.instrument(i))),
        )
    {
        assert!(
            blocks.insert(p, b).is_none(),
            "{kind:?} occupied socket {p:?}"
        );
    }
    blocks
}

#[test]
fn plans_have_distinct_silhouettes_and_supported_fixtures() {
    for kind in KINDS {
        let mut shapes = FxHashSet::default();
        for n in 0..12 {
            let hash = mix(n, 87, 5, 2026) & 0x3fff_ffff;
            let blocks = plan(kind, hash);
            let mut shape = 0;
            let mut palette = FxHashSet::default();
            for (&(x, y, z), &b) in &blocks {
                palette.insert(b);
                if y >= 7 {
                    shape ^= mix(x, y, z, 17);
                }
                let def = reg().def(b);
                if def.needs_floor || def.falls || matches!(def.shape, Shape::Model(Model::Lantern))
                {
                    assert!(
                        reg().solid(blocks[&(x, y - 1, z)]),
                        "{kind:?} floating {} at {x},{y},{z}",
                        def.key
                    );
                }
            }
            shapes.insert(shape);
            assert!(palette.len() >= 10);
            for &(x, y, z) in keys(kind).iter().chain(&[coffer(kind), BELL]) {
                assert!(
                    reg().opaque(blocks[&(x, y - 1, z)]),
                    "{kind:?} no plinth at {x},{y},{z}"
                );
            }
            for z in -14..=-8 {
                for x in -2..=2 {
                    assert!(reg().opaque(blocks[&(x, -1, z)]));
                    assert!((x, 0, z) == BELL || !blocks.contains_key(&(x, 0, z)));
                    assert!(!blocks.contains_key(&(x, 1, z)));
                }
            }
        }
        assert!(shapes.len() >= 3, "{kind:?} only {} shapes", shapes.len());
    }
}

// Fill the collision stage before the player arrives. Lighting and dirty
// mesh bookkeeping from thousands of individual edits are unnecessary here.
fn world(kind: Ruin, hash: u32) -> World {
    let mut w = stage(1);
    for ((x, y, z), b) in plan(kind, hash) {
        let column = w.columns.get_mut(&ColPos::of_block(x, z)).unwrap();
        let section = &mut Arc::make_mut(&mut column.col).blocks[section_of(y).unwrap()];
        Arc::make_mut(section).set(
            vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize),
            b,
        );
    }
    w
}

fn feet((x, y, z): Point) -> DVec3 {
    DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5)
}

fn aim(w: &World, p: &Player, key: Point, reach: f64) {
    let dir = feet(key) + 0.5 * DVec3::Y - p.eye();
    let hit = raycast(w, p.eye(), dir, reach, false);
    assert_eq!(
        hit.map(|hit| hit.block),
        Some(key.into()),
        "from {} towards {key:?}",
        p.eye()
    );
}

#[test]
fn play_from_one_mark_and_see_the_first_lamp() {
    for kind in KINDS {
        let w = world(kind, 1);
        let start = Player::new(feet((0, 0, -11)), Mode::Wander);
        aim(&w, &start, BELL, REACH);
        aim(&w, &start, coffer(kind), REACH);
        if kind == Ruin::LanternAscent {
            aim(&w, &start, keys(kind)[0], 10.0);
            for &(_, y, _) in &keys(kind)[1..] {
                assert!(y as f64 > start.eye_height() + REACH);
            }
        } else {
            let spot = Player::new(feet((0, 0, -6)), Mode::Wander);
            assert!(spot.body().has_floor(&w, spot.pos) && !spot.body().stuck(&w, spot.pos));
            aim(&w, &spot, BELL, 4.0);
            for &key in keys(kind) {
                aim(&w, &spot, key, 4.0);
            }
            for pair in keys(kind).windows(2) {
                let [(x, y, z), (u, v, w)] = pair else {
                    unreachable!()
                };
                assert!(w == z && (y > v || (v == y && x > u)));
            }
        }
    }
}

// Exercise the actual wanderer's controller. Steer at walking speed with
// one jump per full rise or gap. Never teleport, sprint or edit the course.
// Return whether a jump was required.
fn walk(w: &World, p: &mut Player, target: Point, gap: bool) -> bool {
    let end = feet(target);
    let mut jumped = false;
    p.yaw = 0.0;
    for _ in 0..600 {
        let delta = end - p.pos;
        let dir = delta.with_y(0.0);
        if p.contact.floor && delta.length() < 0.1 && p.vel.length() < 0.8 {
            assert!(!gap || jumped);
            return jumped;
        }
        let jump = !jumped
            && p.contact.floor
            && if gap {
                dir.length() < 3.1
            } else {
                delta.y > 0.6 && (dir.length() < 1.6 || p.contact.wall)
            };
        jumped |= jump;
        let step = (dir * 1.5).clamp_length_max(1.0);
        let input = Intent {
            strafe: step.x,
            forward: -step.z,
            jump,
            ..Intent::default()
        };
        p.travel(w, input, DT);
        assert!(
            !p.contact.ceiling && !p.body().stuck(w, p.pos),
            "obstruction at {}",
            p.pos
        );
        if gap {
            assert!(p.pos.y >= end.y, "missed {target:?} at {}", p.pos);
        }
    }
    panic!("cannot reach {target:?}, stopped at {}", p.pos);
}

#[test]
fn galleries_loft_and_cutting_room_are_walkable() {
    // The alternate stairs enter the same spaces from different sides.
    for hash in 0..6 {
        let w = world(Ruin::Songwell, hash);
        for s in [-1, 1] {
            let mut p = Player::new(feet((s, 0, -14)), Mode::Wander);
            for at in [
                (s, 0, -6),
                (0, 0, -6),
                (4 * s, 0, -6),
                (4 * s, 0, 0),
                (13 * s, 4, 0),
                (13 * s, 4, -5),
                (13 * s, 0, -14),
            ] {
                assert!(
                    !walk(&w, &mut p, at, false),
                    "Songwell needs a jump to {at:?}"
                );
            }
        }
        let w = world(Ruin::StarLoom, hash);
        let s = if w.get(8, 0, -2) == id::LOOM { -1 } else { 1 };
        let mut p = Player::new(feet((s, 0, -14)), Mode::Wander);
        for at in [
            (s, 0, -6),
            (0, 0, -6),
            (0, 0, -5),
            (8 * s, 0, -5),
            (8 * s, 5, 10),
            (0, 5, 10),
            (8 * s, 5, 10),
            (8 * s, 0, -5),
            (-11 * s, 0, -5),
            (-11 * s, 0, 4),
            (-4 * s, 0, 4),
            (-4 * s, 0, 9),
            (0, 0, 9),
            (0, 0, 14),
        ] {
            assert!(
                !walk(&w, &mut p, at, false),
                "Star Loom needs a jump to {at:?}"
            );
        }
    }
}

// Start corner of each face and the ascent direction. These waypoints
// are independent of the builder's stair and platform placement.
const FACES: [(i32, i32, i32, i32); 5] = [
    (7, -5, 0, 1),
    (7, 9, -1, 0),
    (-7, 9, 0, -1),
    (-7, -5, 1, 0),
    (7, -5, 0, 1),
];

#[test]
fn climb_all_six_lamps_and_return_through_the_well() {
    let kind = Ruin::LanternAscent;
    for hash in 0..6 {
        let w = world(kind, hash);
        let mut p = Player::new(feet((1, 0, -14)), Mode::Wander);
        walk(&w, &mut p, (1, 0, -9), false);
        aim(&w, &p, BELL, REACH);
        walk(&w, &mut p, (1, 1, -5), false);
        aim(&w, &p, keys(kind)[0], REACH);
        walk(&w, &mut p, (3, 2, -5), false);
        walk(&w, &mut p, (7, 3, -5), false);
        for (i, (x, z, dx, dz)) in FACES.into_iter().enumerate() {
            let base = 3 + 4 * i as i32;
            for (step, rise) in [(4, 1), (5, 2), (9, 2), (11, 3), (14, 4)] {
                walk(
                    &w,
                    &mut p,
                    (x + step * dx, base + rise, z + step * dz),
                    step == 9,
                );
            }
            aim(&w, &p, keys(kind)[i + 1], REACH);
        }
        walk(&w, &mut p, (0, 23, 9), false);
        // Follow the blue strip off the edge, hit water and swim out the
        // rear door. Any hard landing here would inflict fall damage.
        let mut wet = false;
        for _ in 0..900 {
            let input = Intent {
                forward: if wet { -1.0 } else { 1.0 },
                jump: wet,
                ..Intent::default()
            };
            let drop = p.travel(&w, input, DT);
            assert!(drop.is_none_or(|d| d < 3.6), "hard landing at {}", p.pos);
            wet |= p.wading == Some(id::WATER);
            if wet && p.pos.z > 7.5 && p.pos.y >= 0.0 {
                break;
            }
        }
        assert!(
            wet && p.pos.z > 7.5 && p.pos.y >= 0.0,
            "trapped in shaft at {}",
            p.pos
        );
    }
}

#[test]
fn every_missed_jump_has_a_way_back_onto_the_route() {
    let w = world(Ruin::LanternAscent, 3);
    for (i, (x, z, dx, dz)) in FACES.into_iter().enumerate() {
        let y = 3 + 4 * i as i32;
        let (u, v) = (x + 7 * dx, z + 7 * dz);
        let mut p = Player::new(feet((u, y + 2, v)), Mode::Wander);
        for _ in 0..90 {
            p.travel(&w, Intent::default(), DT);
        }
        assert!(p.contact.floor && p.pos.y == f64::from(y));
        assert_eq!(w.get(u, y - 1, v), id::THATCH);
        let (a, b) = (u - 2 * dz, v + 2 * dx);
        walk(&w, &mut p, (a, y + 1, b), false);
        walk(&w, &mut p, (a + dx, y + 2, b + dz), false);
        walk(&w, &mut p, (u + dx, y + 2, v + dz), false);
    }
}
