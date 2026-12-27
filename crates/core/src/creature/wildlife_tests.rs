use super::tests::scene;
use super::*;
use crate::physics::tests::stage;

const FAR: DVec3 = DVec3::new(50.0, 0.0, 0.0);

fn pond() -> World {
    let mut w = stage(0);
    for x in 10..20 {
        for z in 10..20 {
            for y in -4..0 {
                w.set(x, y, z, id::WATER);
            }
        }
    }
    w
}

#[test]
fn old_ids_and_new_bodies_and_spoils() {
    assert_eq!([Kind::Drop, Kind::Arrow, Kind::Barb, Kind::Falling].map(|k| k as u8), [10, 11, 12, 13]);
    for k in Kind::LIVING {
        assert!(k.is_living());
        assert_eq!(k.traits().name, format!("{k:?}"));
    }
    for (kind, half, height, drop) in [
        (Kind::Bramblehart, 0.50, 2.45, it::HIDE),
        (Kind::Frostfox, 0.35, 0.82, it::HIDE),
        (Kind::Sailwing, 0.32, 0.58, it::DOWN),
        (Kind::Ribbonray, 0.55, 0.38, it::RAW_FIN),
    ] {
        let t = kind.traits();
        assert!(Kind::LIVING.contains(&kind) && !t.hostile);
        assert_eq!((t.body.half, t.body.height), (half, height));
        assert!(Creature::new(kind, DVec3::ZERO, 53).spoils().iter().any(|s| s.id == drop && s.n > 0));
        assert_eq!(serde_json::from_str::<Kind>(&serde_json::to_string(&kind).unwrap()).unwrap(), kind);
    }
}

#[test]
fn visible_visitor_gets_a_look_then_a_flight_response() {
    let mut w = stage(0);
    let flow = FlowField::default();
    let p = DVec3::new(10.5, 0.0, 15.5);
    for kind in [Kind::Bramblehart, Kind::Frostfox, Kind::Tuftling, Kind::Stiltstrider, Kind::Mossback] {
        let mut all = vec![Creature::new(kind, p, 11)];
        let range = if kind == Kind::Bramblehart { 8.0 } else { 4.5 };
        for tick in 0..10 {
            step_all(&mut all, &scene(&w, p + DVec3::X * range, &flow, tick));
        }
        let c = &all[0];
        assert!(c.alert > 0.0 && heading(c.yaw).x > 0.95 && c.pos == p, "{kind:?} {c:?}");
        for tick in 10..30 {
            step_all(&mut all, &scene(&w, p + DVec3::X, &flow, tick));
        }
        assert!(matches!(all[0].mood, Mood::Panic { .. }) && all[0].pos.x < p.x - 1.5, "{kind:?} {:?}", all[0]);
    }

    for y in 0..4 {
        w.set(12, y, 15, id::BASALT);
    }
    let mut all = vec![Creature { mull: 5.0, ..Creature::new(Kind::Bramblehart, p, 47) }];
    for tick in 0..20 {
        step_all(&mut all, &scene(&w, p + DVec3::X * 4.0, &flow, tick));
    }
    assert!(all[0].alert == 0.0 && all[0].mood == Mood::Idle);
}

#[test]
fn a_startled_herd_runs_together_then_settles() {
    let w = stage(1);
    let flow = FlowField::default();
    let p = DVec3::new(10.5, 0.0, 15.5);
    let mut all = vec![Creature::new(Kind::Bramblehart, p, 12), Creature::new(Kind::Bramblehart, p + DVec3::Z * 3.0, 43)];
    all[0].yaw = -std::f32::consts::FRAC_PI_2;
    all[1].alert = 0.4;
    all[0].harm(1.0, DVec3::ZERO, p - DVec3::X * 4.0);
    // The second deer checks its neighbours before the first has turned.
    for tick in 7..27 {
        step_all(&mut all, &scene(&w, FAR, &flow, tick));
        if tick == 7 {
            assert!(all[1].alert == 0.0 && all[1].vel.x > 0.0);
        }
    }
    assert!(all.iter().all(|c| matches!(c.mood, Mood::Panic { .. }) && c.pos.x > p.x + 2.0), "{all:?}");
    for tick in 27..147 {
        step_all(&mut all, &scene(&w, FAR.with_y(20.0), &flow, tick));
    }
    assert!(all.iter().all(|c| !matches!(c.mood, Mood::Panic { .. })));
}

#[test]
fn fox_stalks_and_pounces_without_dealing_damage() {
    let w = stage(1);
    let flow = FlowField::default();
    let p = DVec3::new(10.5, 0.0, 15.5);
    let mut all = vec![
        Creature { mood: Mood::Roam { heading: 0.0 }, mull: 3.0, ..Creature::new(Kind::Frostfox, p, 12) },
        Creature { mull: 6.0, ..Creature::new(Kind::Tuftling, p + DVec3::X * 4.0, 20) },
    ];
    let mut sprang = false;
    for tick in 0..34 {
        let deeds = step_all(&mut all, &scene(&w, FAR, &flow, tick));
        assert!(!deeds.iter().any(|d| matches!(d, Deed::Strike { .. } | Deed::Throw { .. })));
        sprang |= all[0].pos.y > 0.35;
    }
    assert!(sprang && all[0].pos.x > p.x + 1.5 && matches!(all[1].mood, Mood::Panic { .. }), "{all:?}");
}

#[test]
fn bird_circles_well_above_moth_height() {
    let w = stage(2);
    let flow = FlowField::default();
    let p = DVec3::new(15.5, 0.0, 15.5);
    let mut all = vec![Creature::new(Kind::Sailwing, p, 3747), Creature::new(Kind::Lanternmoth, p + DVec3::X * 2.0, 15)];
    let mut turn = 0.0;
    for tick in 0..500 {
        step_all(&mut all, &scene(&w, FAR.with_y(20.0), &flow, tick));
        let bird = &all[0];
        assert!((bird.yaw - bird.last_yaw).abs() < 0.5, "turned abruptly at tick {tick}");
        turn += (bird.yaw - bird.last_yaw).abs();
        if tick > 100 {
            assert!((4.0..12.0).contains(&bird.pos.y) && bird.vel.with_y(0.0).length() > 3.0, "{bird:?}");
            assert!((1.0..4.5).contains(&all[1].pos.y), "{:?}", all[1]);
        }
    }
    assert!(turn > 5.0 && all[0].stride > 95.0);
}

#[test]
fn schooling_fins_turn_to_rejoin_a_departing_companion() {
    let w = pond();
    let flow = FlowField::default();
    let p = DVec3::new(13.5, -1.5, 14.5);
    let swimming = |pos, yaw| Creature {
        mood: Mood::Roam { heading: yaw }, mull: 5.0, yaw,
        ..Creature::new(Kind::Glimmerfin, pos, 74)
    };
    let bearing = std::f32::consts::FRAC_PI_2;
    let mut alone = vec![swimming(p, -bearing)];
    let mut school = vec![alone[0].clone(), swimming(p + DVec3::X * 2.5, bearing)];
    for tick in 0..7 {
        let s = scene(&w, FAR, &flow, tick);
        step_all(&mut alone, &s);
        step_all(&mut school, &s);
    }
    assert!(alone[0].pos.x < p.x && school[0].pos.x > p.x);
}

#[test]
fn fish_and_rays_remain_submerged_through_turns_and_fright() {
    let w = pond();
    let flow = FlowField::default();
    let start = DVec3::new(16.0, -0.75, 13.5);
    for kind in [Kind::Glimmerfin, Kind::Ribbonray] {
        let mut all: Vec<_> = (0..5).map(|i| Creature::new(kind, start + DVec3::Z * i as f64, 37 + i * 987)).collect();
        for tick in 0..360 {
            if tick == 70 {
                all[0].harm(1.0, DVec3::new(8.0, 8.0, 0.0), start - DVec3::X * 6.0);
            }
            step_all(&mut all, &scene(&w, FAR, &flow, tick));
            for c in &all {
                assert!(kind.traits().body.fluid(&w, c.pos).is_some_and(|(f, _)| f == id::WATER), "{tick} {c:?}");
            }
        }
        assert!(all.iter().all(|c| c.stride > 10.0), "{all:?}");
        if kind == Kind::Ribbonray {
            assert!(all.iter().all(|c| c.pos.y < -1.5), "{all:?}");
        }
    }
}

#[test]
fn stranded_swimmers_and_submerged_walkers_return_to_their_habitat() {
    let w = pond();
    let flow = FlowField::default();
    for kind in [Kind::Glimmerfin, Kind::Ribbonray, Kind::Mossback, Kind::Tuftling, Kind::Bramblehart, Kind::Frostfox, Kind::Stiltstrider] {
        let swimmer = kind.traits().swims;
        let p = if swimmer { DVec3::new(8.5, 0.0, 14.5) } else { DVec3::new(14.5, -3.8, 14.5) };
        let mut all = vec![Creature::new(kind, p, 43)];
        for tick in 0..280 {
            step_all(&mut all, &scene(&w, FAR, &flow, tick));
        }
        let c = &all[0];
        assert_eq!(kind.traits().body.fluid(&w, c.pos).is_some(), swimmer, "{kind:?} {c:?}");
    }
}

#[test]
fn moths_follow_lamps_and_bob_independently_of_ai_rolls() {
    let mut w = stage(0);
    w.set(15, 2, 10, id::LANTERN_CYAN);
    let flow = FlowField::default();
    let p = DVec3::new(10.5, 2.0, 10.5);
    let mut a = vec![Creature { mull: 0.0, ..Creature::new(Kind::Lanternmoth, p, 37) }];
    step_all(&mut a, &scene(&w, FAR, &flow, 0));
    assert!(a[0].vel.x > 0.0);
    let mut b = a.clone();
    b[0].seed ^= u32::MAX;
    for tick in 1..13 {
        let s = scene(&w, FAR, &flow, tick);
        step_all(&mut a, &s);
        step_all(&mut b, &s);
        assert_eq!(a[0].pos, b[0].pos);
    }
    assert!(a[0].pos.x > p.x + 0.3);
}

#[test]
fn a_wader_crosses_shallows_but_stops_before_the_drop() {
    let mut w = stage(0);
    for z in 0..32 {
        for x in 10..20 {
            w.set(x, -1, z, id::WATER);
            if x >= 14 {
                w.set(x, -2, z, id::WATER);
                w.set(x, -3, z, id::WATER);
            }
        }
    }
    let flow = FlowField::default();
    for kind in [Kind::Mossback, Kind::Stiltstrider, Kind::Bramblehart, Kind::Tuftling, Kind::Frostfox] {
        let p = DVec3::new(8.5, 0.0, 15.5);
        let mut all = vec![Creature {
            mood: Mood::Roam { heading: std::f32::consts::FRAC_PI_2 },
            mull: 15.0,
            ..Creature::new(kind, p, 37)
        }];
        let mut farthest = p.x;
        for tick in 0..180 {
            step_all(&mut all, &scene(&w, FAR, &flow, tick));
            farthest = farthest.max(all[0].pos.x);
        }
        let edge = if kind == Kind::Stiltstrider { 14.0 } else { 10.0 };
        assert!(farthest < edge, "{kind:?} crossed the edge at {farthest}");
        if kind == Kind::Stiltstrider {
            assert!(farthest > 12.0, "wader stopped at {farthest}");
        }
    }
}

#[test]
fn fleeing_deer_do_not_bound_off_a_cliff() {
    let mut w = stage(0);
    for z in 0..32 {
        for y in -6..0 {
            w.set(10, y, z, id::AIR);
            w.set(11, y, z, id::AIR);
        }
    }
    let flow = FlowField::default();
    let threat = DVec3::new(4.5, 0.0, 15.5);
    for offset in [1.0, 2.4, 3.1, 4.0, 5.0] {
        let mut deer = Creature::new(Kind::Bramblehart, threat + DVec3::X * offset, 47);
        deer.contact.floor = true;
        deer.harm(1.0, DVec3::ZERO, threat);
        let mut all = vec![deer];
        for tick in 0..45 {
            step_all(&mut all, &scene(&w, threat, &flow, tick));
            let p = all[0].pos;
            assert!(p.x < 10.0 && p.y >= 0.0, "crossed the cliff at {p}, tick {tick}, offset {offset}");
        }
        assert!((all[0].pos.z - threat.z).abs() > 2.0, "did not flee along edge");
    }
}

#[test]
fn swimmers_and_flyers_turn_before_freezing_at_a_streaming_edge() {
    use crate::chunk::ColPos;

    let mut w = stage(1);
    // Terrain exists on both sides, but the next column isn't lit yet.
    for x in 20..40 {
        for z in 6..25 {
            for y in -4..0 {
                w.set(x, y, z, id::WATER);
            }
        }
    }
    let light = w.columns.get_mut(&ColPos::new(1, 0)).unwrap().light.take();
    let flow = FlowField::default();
    for kind in [Kind::Glimmerfin, Kind::Ribbonray, Kind::Sailwing, Kind::Lanternmoth] {
        let t = kind.traits();
        let p = DVec3::new(31.98, if t.swims { -1.5 } else { 6.5 }, 15.5);
        let yaw = std::f32::consts::FRAC_PI_2;
        for mood in [Mood::Roam { heading: yaw }, Mood::Panic { from: p - DVec3::X * 5.0 }] {
            // A change of direction cannot instantly cancel forward momentum.
            let mut all = vec![Creature { mood, yaw, vel: DVec3::X * t.speed, mull: 2.0, ..Creature::new(kind, p, 37) }];
            for tick in 0..80 {
                step_all(&mut all, &scene(&w, FAR, &flow, tick));
                let c = &all[0];
                assert!(w.ready(c.pos.x.floor() as i32, c.pos.z.floor() as i32), "{kind:?} {mood:?} at {}", c.pos);
                assert_eq!(t.body.fluid(&w, c.pos).is_some(), t.swims);
            }
            assert!(all[0].stride > 2.0, "{kind:?} {mood:?} stalled at {}", all[0].pos);
        }
    }

    // Once lit, the seam should be traversable without hesitation.
    w.columns.get_mut(&ColPos::new(1, 0)).unwrap().light = light;
    let p = DVec3::new(31.5, -1.5, 15.5);
    let mut all = vec![Creature {
        mood: Mood::Roam { heading: std::f32::consts::FRAC_PI_2 }, mull: 2.0, ..Creature::new(Kind::Ribbonray, p, 37)
    }];
    for tick in 0..30 {
        step_all(&mut all, &scene(&w, FAR, &flow, tick));
    }
    assert!(all[0].pos.x > 32.5);
}

#[test]
fn startled_animals_detour_around_high_walls_but_climb_steps() {
    let flow = FlowField::default();
    for (height, offset) in [(1, 0.0), (2, 0.0), (2, -3.0), (2, 3.0)] {
        let mut w = stage(1);
        for z in -20..50 {
            for y in 0..height {
                w.set(16, y, z, id::BASALT);
            }
        }
        let p = DVec3::new(14.0, 0.0, 15.5);
        for kind in [Kind::Bramblehart, Kind::Frostfox, Kind::Tuftling, Kind::Stiltstrider, Kind::Mossback] {
            let mut c = Creature::new(kind, p, 37);
            c.contact.floor = true;
            c.harm(1.0, DVec3::ZERO, p - DVec3::X * 6.0 + DVec3::Z * offset);
            let mut all = vec![c];
            let mut jumps = 0;
            for tick in 0..70 {
                let grounded = all[0].contact.floor;
                step_all(&mut all, &scene(&w, FAR, &flow, tick));
                jumps += usize::from(grounded && all[0].vel.y > 7.0);
                assert!(!kind.traits().body.stuck(&w, all[0].pos));
            }
            let end = all[0].pos;
            if height == 1 {
                assert!(end.x > 17.0, "{kind:?} wouldn't climb a step, ended at {end}");
            } else {
                assert!(end.x < 16.0 && (end.z - p.z).abs() > 3.0, "{kind:?} ran into a wall at {end}");
                assert!(jumps <= 2, "{kind:?} jumped at a wall {jumps} times");
            }
        }
    }
}
