use super::tests::scene;
use super::*;
use crate::block::with_meta;
use crate::physics::tests::stage;

fn shot(kind: Kind, pos: DVec3, vel: DVec3) -> Creature {
    Creature { vel, friendly: kind == Kind::Arrow, ..Creature::new(kind, pos, 37) }
}

fn hunter(kind: Kind, pos: DVec3) -> Creature {
    Creature { mood: Mood::Hunt, mull: 10.0, ..Creature::new(kind, pos, 7) }
}

fn attack(deed: &Deed) -> bool {
    matches!(deed, Deed::Pierce { .. } | Deed::Strike { .. } | Deed::Slam { .. } | Deed::Throw { .. })
}

#[test]
fn bramblehart_arrows_use_facing_and_seeded_grazing_across_cells() {
    let w = stage(0);
    let flow = FlowField::default();
    let feet = DVec3::new(9.95, 0.0, 8.5);
    let mut hart = Creature::new(Kind::Bramblehart, feet, 0);
    hart.contact.floor = true;
    hart.yaw = std::f32::consts::FRAC_PI_2;
    // The alarm points towards -X, but the animal still faces +X.
    hart.mood = Mood::Panic { from: feet + DVec3::X };
    hart.mull = 2.0;
    let hits = |hart: &Creature, forward: f64, height: f64| {
        // Force hashed lookup. With the old half-width the nose and the
        // entire padded arrow sweep were in the next cell along X.
        let mut all: Vec<_> = (0..12).map(|i| Creature::new(Kind::Tuftling, DVec3::new(2.5, 0.0, 2.5), i)).collect();
        all.push(hart.clone());
        let start = feet + DVec3::new(forward, height, 1.0);
        all.push(shot(Kind::Arrow, start, DVec3::new(0.0, 0.7, -40.0)));
        let deeds = step_all(&mut all, &scene(&w, DVec3::ZERO, &flow, 0));
        deeds.iter().any(|d| matches!(d, Deed::Pierce { target: 12, .. }))
    };
    assert!(hits(&hart, 1.10, 1.65));
    assert!(!hits(&hart, -1.10, 1.65));
    assert!(!hits(&hart, 0.70, 2.20));
    assert!(!hits(&hart, 1.19, 0.10));

    hart.mood = Mood::Idle;
    hart.appearance = 1 << 31; // 5.5 seconds into the animation at birth
    assert!(!hits(&hart, 1.10, 1.65));
    assert!(hits(&hart, 1.19, 0.10));
    hart.attention = 1.0;
    hart.alert = 0.3;
    assert!(!hits(&hart, 1.19, 0.10));
    assert!(hits(&hart, 0.95, 1.75));
}

#[test]
fn glass_stops_arrows_and_barbs_before_their_targets() {
    let mut w = stage(0);
    w.set(4, 0, 3, id::GLASS);
    let flow = FlowField::default();
    let target = DVec3::new(5.35, 0.0, 3.5);
    for kind in [Kind::Arrow, Kind::Barb] {
        let mut all = vec![shot(kind, DVec3::new(3.75, 0.8, 3.5), DVec3::X * 40.0), Creature::new(Kind::Stiltstrider, target, 11)];
        let deeds = step_all(&mut all, &scene(&w, target, &flow, 1));
        assert!(!deeds.iter().any(attack), "{kind:?} went through glass");
        assert!(all[0].contact.floor && all[0].pos.x < 4.0);
        assert_eq!(all[0].dead, kind == Kind::Barb);
    }
}

#[test]
fn closest_target_wins_even_beyond_the_shove_sample() {
    let w = stage(0);
    let p = DVec3::new(4.6, 0.0, 3.5);
    let mut all: Vec<_> = (0..16).map(|i| Creature::new(Kind::Tuftling, p + DVec3::Y * 5.0, i)).collect();
    all.push(Creature::new(Kind::Drop, p, 99));
    all.push(Creature { dead: true, ..Creature::new(Kind::Gloam, p - DVec3::X, 99) });
    all.push(Creature::new(Kind::Tuftling, p + DVec3::X * 0.03, 30));
    all.push(Creature::new(Kind::Tuftling, p, 32));
    all.push(shot(Kind::Arrow, DVec3::new(3.0, 0.25, 3.5), DVec3::X * 40.0));
    let deeds = step_all(&mut all, &scene(&w, DVec3::ZERO, &FlowField::default(), 0));
    assert!(deeds.iter().any(|d| matches!(d, Deed::Pierce { target: 19, .. })), "{deeds:?}");
}

#[test]
fn vertical_arrow_crosses_small_target_between_samples_before_ground() {
    let w = stage(0);
    let pos = DVec3::new(3.5, 0.43, 3.5);
    let mut all = vec![Creature::new(Kind::Glimmerfin, pos, 13), shot(Kind::Arrow, pos.with_y(1.65), DVec3::NEG_Y * 40.0)];
    let deeds = step_all(&mut all, &scene(&w, DVec3::ZERO, &FlowField::default(), 0));
    assert!(deeds.iter().any(|d| matches!(d, Deed::Pierce { target: 0, .. })));
}

#[test]
fn barb_hits_player_before_a_wall_and_ignores_non_prey() {
    let mut w = stage(0);
    w.set(5, 0, 3, id::BASALT);
    let player = DVec3::new(4.5, 0.0, 3.5);
    let flow = FlowField::default();
    for prey in [false, true] {
        let mut all = vec![shot(Kind::Barb, DVec3::new(3.25, 0.55, 3.5), DVec3::X * 40.0)];
        let mut s = scene(&w, player, &flow, 1);
        s.prey = prey;
        assert_eq!(step_all(&mut all, &s).iter().any(attack), prey);
        assert!(all[0].dead);
    }
}

#[test]
fn no_repeated_impact_or_attack_after_death() {
    let mut w = stage(0);
    let p = DVec3::new(3.5, 0.0, 3.5);
    let flow = FlowField::default();
    let mut slain = hunter(Kind::Gloam, p);
    slain.harm(100.0, DVec3::X, p);
    let mut all = vec![slain, Creature::new(Kind::Falling, p, 5)];
    let s = scene(&w, p, &flow, 0);
    let first = step_all(&mut all, &s);
    assert!(matches!(first.as_slice(), [Deed::Land { .. }]));
    assert!(step_all(&mut all, &s).is_empty());
    assert_eq!(all[0].pos, p);

    w.set(3, 0, 3, id::EMBERFLOW);
    for kind in [Kind::Gloam, Kind::Thornling] {
        let mut all = vec![Creature { health: 1.0, ..hunter(kind, p) }];
        let deeds = step_all(&mut all, &scene(&w, p + DVec3::X, &flow, 1));
        assert!(all[0].dead && !deeds.iter().any(attack), "{kind:?} {deeds:?}");
    }
}

#[test]
fn closed_door_blocks_a_blow_without_burning_cooldown() {
    let mut w = stage(0);
    let flow = FlowField::default();
    let player = DVec3::new(3.5, 0.0, 4.6);
    let mut all = vec![hunter(Kind::Gloam, DVec3::new(3.5, 0.0, 3.5))];
    for m in [0, 4] {
        w.set(3, 0, 4, with_meta(id::DOOR_IRON, m));
        w.set(3, 1, 4, with_meta(id::DOOR_IRON, m | 8));
        let deeds = step_all(&mut all, &scene(&w, player, &flow, m as u64));
        assert_eq!(deeds.iter().any(attack), m == 4);
        assert_eq!(all[0].cooldown > 0.0, m == 4);
    }
}

#[test]
fn colossus_keeps_a_target_inside_its_sight_range() {
    let w = stage(1);
    let mut all = vec![Creature::new(Kind::Colossus, DVec3::ZERO, 7)];
    let player = DVec3::X * 46.0;
    let flow = FlowField::default();
    for tick in 0..10 {
        step_all(&mut all, &scene(&w, player, &flow, tick));
        assert_eq!(all[0].mood, Mood::Hunt);
    }
    assert!(all[0].vel.x > 0.0 && all[0].mull < 9.7);
}

#[test]
fn resting_drops_wake_for_pickups_fluid_and_editing() {
    let mut w = stage(0);
    let flow = FlowField::default();
    let p = DVec3::new(8.5, 0.0, 8.5);
    let mut all = vec![Creature::drop(Stack::new(id::BASALT, 1), p, DVec3::ZERO, 4)];
    for tick in 0..20 {
        step_all(&mut all, &scene(&w, DVec3::ZERO, &flow, tick));
    }
    assert_eq!(all[0].pos, p);
    let mut pickup = all.clone();
    step_all(&mut pickup, &scene(&w, p + DVec3::X * 1.5, &flow, 21));
    assert!(pickup[0].vel.x > 0.0);
    w.set(8, -1, 8, id::AIR);
    let mut falling = all.clone();
    step_all(&mut falling, &scene(&w, DVec3::ZERO, &flow, 21));
    assert!(falling[0].pos.y < 0.0);
    w.set(8, 0, 8, id::EMBERFLOW);
    step_all(&mut all, &scene(&w, DVec3::ZERO, &flow, 21));
    assert!(all[0].dead);
}

#[test]
fn timed_entities_expire_in_streamed_out_columns() {
    let w = stage(0);
    let mut all: Vec<_> = [Kind::Drop, Kind::Arrow, Kind::Barb, Kind::Mossback]
        .into_iter()
        .map(|kind| Creature { age: 301.0, ..Creature::new(kind, DVec3::NEG_X, 3) })
        .collect();
    step_all(&mut all, &scene(&w, DVec3::ZERO, &FlowField::default(), 0));
    assert!(all[..3].iter().all(|c| c.dead));
    assert!(!all[3].dead);
}

#[test]
fn dangerous_steps_are_checked_even_when_the_field_is_stale() {
    let mut w = stage(0);
    let player = DVec3::new(14.5, 0.0, 7.5);
    let mut flow = FlowField::default();
    flow.rebuild(&w, player);
    let start = DVec3::new(7.5, 0.0, 7.5);
    assert_eq!(flow.toward(start), Some(DVec3::X));
    for z in 0..32 {
        for y in -6..0 {
            w.set(10, y, z, id::AIR);
        }
    }
    for kind in [Kind::Gloam, Kind::Cinderhound] {
        let mut all = vec![hunter(kind, start)];
        for tick in 0..80 {
            step_all(&mut all, &scene(&w, player, &flow, tick));
        }
        let p = all[0].pos;
        assert!(p.x > 8.0 && p.x < 10.0 && p.y == 0.0, "{kind:?} at {p}");
    }
    flow.rebuild(&w, player);
    assert!(flow.toward(start).is_none());
}

#[test]
fn hunters_take_the_cool_route_and_reach_the_player() {
    let mut w = stage(0);
    for z in 4..=12 {
        w.set(10, 0, z, with_meta(id::EMBERFLOW, 2));
        w.set(11, -1, z, id::EMBERFLOW);
    }
    let player = DVec3::new(16.5, 0.0, 8.5);
    let mut flow = FlowField::default();
    flow.rebuild(&w, player);
    let mut all = vec![hunter(Kind::Gloam, DVec3::new(6.5, 0.0, 8.5))];
    for tick in 0..200 {
        let deeds = step_all(&mut all, &scene(&w, player, &flow, tick));
        assert_eq!(all[0].health, Kind::Gloam.traits().health, "burned at {}", all[0].pos);
        if deeds.iter().any(attack) {
            return;
        }
    }
    panic!("hunter stalled at {}", all[0].pos);
}

#[test]
fn climb_requires_takeoff_headroom_and_falls_require_a_clear_shaft() {
    let mut w = stage(0);
    let mut flow = FlowField::default();
    let player = DVec3::new(7.5, 1.0, 7.5);
    for z in 0..32 {
        w.set(7, 0, z, id::BASALT);
        w.set(8, 2, z, id::BASALT);
    }
    let start = DVec3::new(10.5, 0.0, 7.5);
    flow.rebuild(&w, player);
    assert!(flow.toward(start).is_none(), "cannot jump under a two-block ceiling");
    w.set(8, 2, 7, id::AIR);
    flow.rebuild(&w, player);
    assert_eq!(flow.toward(start), Some(DVec3::NEG_X));

    // The upper shelf at x=8 has a lip above the landing at x=7.
    for z in 0..32 {
        w.set(7, 0, z, id::AIR);
        // Continue the roof to the map edge so there is no way round.
        for x in 0..=7 {
            w.set(x, 2, z, id::BASALT);
        }
        for y in 0..3 {
            w.set(8, y, z, id::BASALT);
            w.set(9, y, z, id::BASALT);
        }
    }
    let player = DVec3::new(6.5, 0.0, 7.5);
    let shelf = DVec3::new(9.5, 3.0, 7.5);
    flow.rebuild(&w, player);
    assert!(flow.toward(shelf).is_none(), "cannot drop through a solid lip");
    w.set(7, 2, 7, id::AIR);
    flow.rebuild(&w, player);
    assert_eq!(flow.toward(shelf), Some(DVec3::NEG_X));
}

#[test]
fn tuftlings_do_not_hop_into_the_void_while_fleeing() {
    let mut w = stage(0);
    for z in 0..32 {
        for y in -6..0 {
            w.set(10, y, z, id::AIR);
            w.set(11, y, z, id::AIR);
        }
    }
    let flow = FlowField::default();
    let threat = DVec3::new(5.5, 0.0, 15.5);
    for offset in [2.0, 3.5, 4.0] {
        let mut c = Creature::new(Kind::Tuftling, threat + DVec3::X * offset, 47);
        c.contact.floor = true;
        c.harm(1.0, DVec3::ZERO, threat);
        let mut all = vec![c];
        for tick in 0..55 {
            step_all(&mut all, &scene(&w, threat, &flow, tick));
            let p = all[0].pos;
            assert!(p.x < 10.0 && p.y >= 0.0, "jumped over the edge at {p}, tick {tick}, start {offset}");
            assert!(matches!(all[0].mood, Mood::Panic { .. }));
        }
        assert!((all[0].pos.z - threat.z).abs() > 2.0, "did not flee along edge");
    }
}

#[test]
fn thornling_repositions_for_a_shot_and_will_not_attack_a_builder() {
    let mut w = stage(0);
    for z in 6..10 {
        for y in 0..4 {
            w.set(9, y, z, id::GLASS);
        }
    }
    let player = DVec3::new(5.5, 0.0, 7.5);
    let mut flow = FlowField::default();
    flow.rebuild(&w, player);
    let mut all = vec![hunter(Kind::Thornling, DVec3::new(14.5, 0.0, 7.5))];
    let mut fired = false;
    for tick in 0..120 {
        let deeds = step_all(&mut all, &scene(&w, player, &flow, tick));
        if deeds.iter().any(|d| matches!(d, Deed::Throw { .. })) {
            assert!(tick > 0 && all[0].cooldown >= 1.7);
            fired = true;
            break;
        }
    }
    assert!(fired, "stalled at {}", all[0].pos);
    let mut s = scene(&w, player, &flow, 121);
    s.prey = false;
    all[0].cooldown = 0.0;
    assert!(!step_all(&mut all, &s).iter().any(attack));
}

#[test]
fn neighbours_on_separate_levels_do_not_shove_each_other() {
    let low = DVec3::new(1.0, 0.0, 1.0);
    let high = low.with_y(2.0);
    let all = vec![Creature::new(Kind::Tuftling, low, 19), Creature::new(Kind::Stiltstrider, high, 1)];
    let crowd = Crowd::new(&all);
    for (i, c) in all.iter().enumerate() {
        assert_eq!(crowd.shove(c.pos, c.kind.traits().body, i), DVec3::ZERO);
    }
}

#[test]
fn hit_padding_cannot_reach_through_a_thin_door() {
    let mut w = stage(0);
    w.set(3, 0, 4, id::DOOR);
    w.set(3, 1, 4, with_meta(id::DOOR, 8));
    let flow = FlowField::default();
    let player = DVec3::new(3.5, 0.0, 4.425);
    for kind in [Kind::Arrow, Kind::Barb] {
        let mut all = vec![shot(kind, DVec3::new(3.5, 0.7, 3.2), DVec3::Z * 20.0), Creature::new(Kind::Thornling, player, 7)];
        let deeds = step_all(&mut all, &scene(&w, player, &flow, 1));
        assert!(!deeds.iter().any(attack), "{kind:?} clipped through a door: {deeds:?}");
    }
}

#[test]
fn streamed_out_sand_does_not_land_in_midair_when_reloaded() {
    let flow = FlowField::default();
    let pos = DVec3::new(4.5, 10.0, 4.5);
    let mut all = vec![Creature { item: Stack::new(id::SAND, 1), ..Creature::new(Kind::Falling, pos, 1) }];
    let unloaded = World::new(1);
    for tick in 0..620 {
        assert!(step_all(&mut all, &scene(&unloaded, DVec3::ZERO, &flow, tick)).is_empty());
    }
    let w = stage(0);
    for tick in 620..660 {
        for deed in step_all(&mut all, &scene(&w, DVec3::ZERO, &flow, tick)) {
            if let Deed::Land { at, state } = deed {
                assert_eq!(state, id::SAND);
                assert_eq!(at, pos.with_y(0.0));
                return;
            }
        }
    }
    panic!("sand did not reach the ground");
}

#[test]
fn parallel_steps_preserve_original_target_indices_across_inert_items() {
    let w = stage(0);
    let drop = Creature::drop(Stack::new(id::SAND, 1), DVec3::new(4.5, 0.0, 3.5), DVec3::ZERO, 3);
    let mut all = vec![drop; 520];
    all[3] = shot(Kind::Arrow, DVec3::new(3.0, 0.7, 3.5), DVec3::X * 40.0);
    all[513] = Creature::new(Kind::Mossback, DVec3::new(4.5, 0.0, 3.5), 83);
    let deeds = step_all(&mut all, &scene(&w, DVec3::ZERO, &FlowField::default(), 0));
    assert!(all[3].dead);
    assert!(deeds.iter().any(|d| matches!(d, Deed::Pierce { target: 513, .. })));
}
