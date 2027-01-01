use super::{Ruin, build, coffer, secret};
use crate::block::{Shape, id, reg};
use std::collections::{HashMap, HashSet, VecDeque};

type Point = (i32, i32, i32);
type Plan = HashMap<Point, u16>;

const BELL: Point = (0, 0, -8);
const KINDS: [Ruin; 3] = [Ruin::BriarRing, Ruin::MirrorCloister, Ruin::ChimeGate];
const NEIGHBOURS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[test]
fn mirror_glade_follows_both_faces_of_the_window() {
    use crate::worldgen::ruins::Site;
    for turn in 0..4 {
        let site = Site {
            kind: Ruin::MirrorCloister,
            x: -72,
            y: 8,
            z: 31,
            hash: turn << 30,
        };
        let reserved = |x, z| {
            let (x, _, z) = site.project((x, 0, z));
            site.reserves(x, z)
        };
        for side in [-1, 1] {
            assert!(reserved(10, side * 20) && reserved(13, side * 27));
            assert!(!reserved(side * 19, 0) && !reserved(0, side * 30));
        }
    }
}

fn block(plan: &Plan, x: i32, y: i32, z: i32) -> u16 {
    plan.get(&(x, y, z)).copied().unwrap_or(id::AIR)
}

// Track foot height in half blocks. Only count reversible paths navigable
// on foot, on a full cube or a slab. Treat even little props as obstacles.
fn walk(plan: &Plan, start: Point) -> HashSet<Point> {
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, h, z)) = queue.pop_front() {
        for (dx, dz) in NEIGHBOURS {
            let (x, z) = (x + dx, z + dz);
            for next in (h - 1).max(start.1)..=h + 1 {
                if seen.contains(&(x, next, z)) {
                    continue;
                }
                let base = block(plan, x, (next - 1).div_euclid(2), z);
                let support = match reg().def(base).shape {
                    Shape::Cube | Shape::Glass => next % 2 == 0,
                    Shape::Slab => next % 2 == 1,
                    _ => false,
                };
                if support
                    && ((next + 1) / 2..=next / 2 + 2).all(|y| block(plan, x, y, z) == id::AIR)
                {
                    seen.insert((x, next, z));
                    queue.push_back((x, next, z));
                }
            }
        }
    }
    seen
}

fn hidden(plan: &Plan, start: i32, (x, y, z): Point) -> bool {
    // Sightline from standing eye height on the entrance to the relic.
    (1..128).any(|i| {
        let t = i as f32 / 128.0;
        let x = (start as f32 + 0.5 + (x - start) as f32 * t).floor() as i32;
        let y = (1.6 + (y as f32 - 1.1) * t).floor() as i32;
        let z = (-13.5 + (z + 14) as f32 * t).floor() as i32;
        reg().opaque(block(plan, x, y, z))
    })
}

#[test]
fn courts_and_rewards_survive_each_roofline() {
    for kind in KINDS {
        let mut silhouettes = HashSet::new();
        for hash in 0..6 {
            let mut plan = Plan::new();
            let mut skyline = [0; 29];
            build(kind, hash, &mut |x, y, z, b| {
                assert!(x.abs().max(z.abs()) <= 14 && (-8..=29).contains(&y));
                assert!(b != id::AIR && b <= 255 && usize::from(b) < reg().defs.len());
                let peak = &mut skyline[(x + 14) as usize];
                *peak = y.max(*peak);
                assert!(
                    plan.insert((x, y, z), b).is_none(),
                    "{kind:?} {hash} repeated write at {x},{y},{z}"
                );
            });
            silhouettes.insert(skyline);
            for (&(x, y, z), &b) in &plan {
                if b == id::HANGING_VINE {
                    let above = block(&plan, x, y + 1, z);
                    assert!(above == b || reg().solid(above));
                } else if reg().def(b).needs_floor {
                    assert!(reg().solid(block(&plan, x, y - 1, z)));
                }
            }
            for x in -7i32..=7 {
                for z in -14i32..=14 {
                    let court = x * x + z * z <= 49;
                    if court || x.abs() <= 1 || (x.abs() <= 2 && z <= -8) {
                        assert_eq!(reg().def(block(&plan, x, -1, z)).shape, Shape::Cube);
                        for y in 0..=if court { 8 } else { 2 } {
                            assert_eq!(
                                block(&plan, x, y, z),
                                id::AIR,
                                "{kind:?} {hash} at {x},{y},{z}"
                            );
                        }
                    }
                }
            }
            assert!(
                (-1..=1).all(|x| hidden(&plan, x, secret(kind))),
                "{kind:?} {hash}"
            );
            assert!(!hidden(&plan, 0, coffer(kind)), "{kind:?} supplies hidden");
            let sockets = [BELL, coffer(kind), secret(kind)];
            for ((x, y, z), b) in
                sockets
                    .into_iter()
                    .zip([id::VIGIL_BELL, id::COFFER, id::RELIQUARY])
            {
                assert_eq!(reg().def(block(&plan, x, y - 1, z)).shape, Shape::Cube);
                for dy in 0..=2 {
                    assert_eq!(
                        block(&plan, x, y + dy, z),
                        id::AIR,
                        "{kind:?} {hash} at {x},{y},{z}"
                    );
                }
                plan.insert((x, y, z), b);
            }
            let seen = walk(&plan, (0, 0, -14));
            assert!(seen.contains(&(0, 0, 0)) && seen.contains(&(0, 0, 14)));
            let (cx, _, cz) = coffer(kind);
            assert!(seen.contains(&(cx, 0, cz - 1)) && seen.contains(&(0, 0, -9)));
            let landings = match kind {
                Ruin::BriarRing => [(-10, 8, 4), (10, 8, 4), (0, 8, 9)],
                Ruin::MirrorCloister => [(-11, 14, -9), (11, 14, -9), (0, 14, -11)],
                Ruin::ChimeGate => [(10, 12, 6), (-10, 18, 1), (0, 12, 11)],
                _ => unreachable!(),
            };
            for pos in landings {
                assert!(
                    seen.contains(&pos),
                    "{kind:?} {hash} blocked landing {pos:?}"
                );
            }
            // Prove the upper route joins up without descending and
            // walking around to another stair from the arena floor.
            let gallery = walk(&plan, landings[0]);
            assert!(
                landings.iter().all(|pos| gallery.contains(pos)),
                "{kind:?} {hash} split gallery"
            );
            if kind == Ruin::ChimeGate {
                for x in [-5, -3, -1, 1, 3, 5] {
                    assert_eq!(block(&plan, x, 6, 12), id::CHIME);
                    assert!(seen.contains(&(x, 12, 11)));
                }
            }
            for (x, y, z) in sockets {
                assert!(
                    NEIGHBOURS
                        .iter()
                        .any(|&(dx, dz)| seen.contains(&(x + dx, 2 * y, z + dz))),
                    "{kind:?} {hash} cannot reach {x},{y},{z}"
                );
            }
        }
        assert!(silhouettes.len() >= 3, "{kind:?}");
    }
}

#[test]
fn wander_can_climb_and_return_and_pick_each_socket() {
    use crate::chunk::{ColPos, section_of, vi};
    use crate::physics::{raycast, tests::stage};
    use crate::player::{Intent, Mode, Player, REACH};
    use glam::DVec3;
    use std::sync::Arc;

    let feet = |(x, y, z): Point| DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5);
    // Hashes 0, 1 and 2 select the three different structural plans.
    for (kind, hash) in KINDS.into_iter().flat_map(|k| (0..3).map(move |h| (k, h))) {
        let mut world = stage(1);
        // Load blocks directly. This stage only needs collision and picking.
        let mut put = |x, y: i32, z, b| {
            let column = world.columns.get_mut(&ColPos::of_block(x, z)).unwrap();
            let section = &mut Arc::make_mut(&mut column.col).blocks[section_of(y).unwrap()];
            Arc::make_mut(section).set(
                vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize),
                b,
            );
        };
        build(kind, hash, &mut put);
        let (cx, cy, cz) = coffer(kind);
        let (sx, sy, sz) = secret(kind);
        put(cx, cy, cz, id::COFFER);
        put(sx, sy, sz, id::RELIQUARY);
        put(BELL.0, BELL.1, BELL.2, id::VIGIL_BELL);
        for (from, target) in [
            ((0, 0, -11), BELL),
            ((cx, cy, cz - 1), coffer(kind)),
            ((sx + 1, sy, sz), secret(kind)),
        ] {
            let p = Player::new(feet(from), Mode::Wander);
            assert!(p.body().has_floor(&world, p.pos) && !p.body().stuck(&world, p.pos));
            let dir = feet(target) + 0.5 * DVec3::Y - p.eye();
            let hit = raycast(&world, p.eye(), dir, REACH, false);
            assert_eq!(
                hit.map(|hit| hit.block),
                Some(target.into()),
                "{kind:?} from {from:?}"
            );
        }
        let flights = match kind {
            Ruin::BriarRing => [((-10, 0, -6), (-10, 4, 4)), ((10, 0, -6), (10, 4, 4))],
            Ruin::MirrorCloister => [((-11, 0, 6), (-11, 7, -9)), ((11, 0, 6), (11, 7, -9))],
            Ruin::ChimeGate => [((10, 0, -8), (10, 6, 6)), ((-10, 6, 8), (-10, 9, 1))],
            _ => unreachable!(),
        };
        for (start, end) in flights {
            let mut p = Player::new(feet(start), Mode::Wander);
            p.yaw = 0.0;
            for goal in [feet(end), feet(start)] {
                for _ in 0..720 {
                    let forward = (p.pos.z - goal.z).clamp(-1.0, 1.0);
                    p.travel(
                        &world,
                        Intent {
                            forward,
                            ..Default::default()
                        },
                        1.0 / 120.0,
                    );
                    if p.contact.floor && p.pos.distance(goal) < 0.06 {
                        break;
                    }
                }
                assert!(
                    p.contact.floor && p.pos.distance(goal) < 0.06,
                    "{kind:?} stopped at {} going to {goal}",
                    p.pos
                );
            }
        }
    }
}
