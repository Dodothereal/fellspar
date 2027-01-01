use super::*;
mod machinery;
mod weapons;
use crate::{
    block::id,
    creature::{Creature, Kind},
    physics::tests::stage,
    sim::Realm,
    worldgen::Dimension,
};

const HZ: f64 = 120.0;
const GO: Controls = Controls {
    throttle: 1.0,
    steering: 0.0,
    up: false,
    down: false,
    boost: false,
    primary: false,
    secondary: false,
    horn: false,
    direct: false,
    aim: None,
    min_alignment: 0.0,
};

fn field() -> Sim {
    let mut p = Player::new(dvec3(0.5, 0.0, 0.5), Mode::Shape);
    p.yaw = 0.0;
    p.pitch = 0.0;
    let mut s = Sim::new(stage(5), p);
    s.rules.spawns = false;
    s
}

fn plan(kind: VehicleKind) -> Placement {
    Placement { kind, turns: 0 }
}

fn mount(kind: VehicleKind) -> Sim {
    let mut s = field();
    s.deploy_vehicle(plan(kind), true).unwrap();
    s
}

fn drive(s: &mut Sim, seconds: f64, controls: Controls) -> Vehicle {
    for _ in 0..(seconds * HZ).round() as usize {
        s.drive(controls, HZ.recip());
    }
    let v = *s.fleet.current().unwrap();
    assert!(v.at.pos.is_finite() && v.vel.is_finite());
    assert_eq!(v.at.pos, s.player.pos);
    assert!(v.clear(&s.world, &s.fleet, s.fleet.seat.unwrap()), "{v:?}");
    v
}

#[test]
fn no_creative_access_through_inventories_or_old_previews() {
    let mut s = field();
    for kind in VehicleKind::ALL {
        let p = plan(kind);
        assert!(s.preview_vehicle(p).issue.is_none());
        s.player.mode = Mode::Wander;
        assert!(s.deploy_vehicle(p, true).is_err());
        assert!(s.fleet.is_empty());
        assert!(crate::item::item_by_key(kind.name()).is_none());
        s.player.mode = Mode::Shape;
    }
    let p = plan(Rover);
    s.deploy_vehicle(p, false).unwrap();
    assert!(s.deploy_vehicle(p, false).is_err(), "overlap");
    assert_eq!(s.fleet.vehicles().len(), 1);
    s.player.mode = Mode::Wander;
    assert!(s.board_vehicle(true).is_err());
    s.board_vehicle(false).unwrap();
    assert_eq!(s.fleet.current().unwrap().kind, Rover);
    assert!(s.crossing(1, Dimension::Aether).is_none());
    s.leave_vehicle().unwrap();
    assert!(!s.fleet.intersects(BODY.bounds(s.player.pos)));
    s.player.mode = Mode::Shape;
    s.board_vehicle(true).unwrap();
    assert!(s.fleet.is_empty());
}

#[test]
fn placing_a_machine_checks_clearance_walls_occupants_water_and_columns() {
    let mut s = field();
    let p = plan(Falcon);
    let at = s.preview_vehicle(p).vehicle.at.pos;
    let q = at.floor().as_ivec3();
    for (x, y, z, id) in [(3, 1, 1, id::GLASS), (0, 0, 0, id::WATER), (0, 1, 7, id::MARBLE)] {
        s.world.set(q.x + x, y, q.z + z, id);
        assert!(s.deploy_vehicle(p, false).is_err(), "{x} {y} {z}");
        s.world.set(q.x + x, y, q.z + z, id::AIR);
    }
    s.creatures.push(Creature::new(Kind::Gloam, at, 3));
    assert!(s.deploy_vehicle(p, false).is_err());
    s.creatures.clear();
    s.world.columns.clear();
    assert!(s.deploy_vehicle(p, true).is_err());
    assert!(s.fleet.is_empty());
}

#[test]
fn fence_extensions_are_solid_to_cameras_and_weapons() {
    let mut s = field();
    let rail = crate::block::reg().fence_of(id::RUBBLE).unwrap();
    s.world.set(0, 0, -3, rail);
    let from = dvec3(0.5, 1.25, 0.5);
    let h = physics::solid_ray(&s.world, from, DVec3::NEG_Z, 5.0).unwrap();
    assert_eq!(h.block, [0, 0, -3]);
    assert!(physics::solid_ray(&s.world, from + DVec3::Y * 0.3, DVec3::NEG_Z, 5.0).is_none());
}

#[test]
fn a_bumper_nudges_at_walking_pace_and_strikes_at_speed() {
    for (gap, time, hard) in [(2.95, 0.45, false), (14.0, 1.94, true)] {
        let mut s = mount(Rover);
        let from = s.player.pos - DVec3::Z * gap;
        s.creatures.push(Creature::new(Kind::Gloam, from, 42));
        drive(&mut s, time, GO);
        assert_eq!(s.events.iter().any(|e| matches!(e, Event::Wounded { .. })), hard);
        if !hard {
            assert!(s.creatures[0].pos.z < from.z);
            assert_eq!(s.creatures[0].health, Kind::Gloam.traits().health);
        }
    }
}

#[test]
fn car_gearing_steering_handbrake_and_reverse_are_independent() {
    let mut s = mount(Roadster);
    let mut r = mount(Rover);
    let sport = drive(&mut s, 2.45, GO);
    let heavy = drive(&mut r, 2.45, GO);
    assert!(sport.forward_speed() > heavy.forward_speed() + 8.0);
    let turn = drive(&mut s, 0.38, Controls { steering: 1.0, up: true, ..GO });
    assert!(turn.at.yaw > 0.25 && turn.steer < 0.0 && turn.slip() > 5.0 && turn.brake);
    let stop = drive(&mut s, 2.0, Controls { up: true, ..Default::default() });
    assert!(stop.vel.length() < 1.0, "{stop:?}");
    let reverse = drive(&mut s, 1.0, Controls { throttle: -1.0, steering: 1.0, ..GO });
    assert!(reverse.forward_speed() < -5.0 && reverse.at.yaw < stop.at.yaw);
}

#[test]
fn rover_climbs_a_full_step_from_rest_and_a_roadster_needs_a_run_up() {
    for (kind, allowed) in [(Rover, true), (Roadster, false)] {
        let mut s = mount(kind);
        for x in -2..=2 {
            for z in -19..=-9 {
                s.world.set(x, 0, z, id::FELL_BRICK);
            }
        }
        let v = drive(&mut s, 1.15, GO);
        assert_eq!(v.at.pos.y > 0.9, allowed, "{v:?}");
    }
}

#[test]
fn obstacles_stop_boosted_and_oblique_travel() {
    let mut s = mount(Roadster);
    for x in -5..=5 {
        for y in 0..3 {
            s.world.set(x, y, -37, id::GLASS);
        }
    }
    let v = drive(&mut s, 3.0, Controls { boost: true, ..GO });
    assert!(v.at.pos.z >= -33.80001 && v.vel.length() < 0.01, "{v:?}");
    assert!(s.events.iter().any(|e| matches!(e, Event::Vehicle(Effect::Bump { .. }))));
    let mut s = mount(Falcon);
    s.world.set(4, 1, -24, id::MARBLE);
    let v = *s.fleet.current().unwrap();
    let h = v.sweep(&s.world, &s.fleet, 0, dvec3(0.5, 0.0, -42.0)).unwrap();
    assert!((0.2..0.4).contains(&h.fraction) && h.normal.z > 0.9);
}

#[test]
fn parked_vehicles_stop_walking_building_and_driving_but_can_fall() {
    let mut s = field();
    s.deploy_vehicle(plan(Rover), false).unwrap();
    let v = s.fleet.vehicles[0];
    assert!(s.fleet.blocks((0, 1, -6), id::MARBLE));
    s.player.pos = s.fleet.guard_walk(&s.world, BODY, s.player.pos, s.player.pos - DVec3::Z * 6.0, &mut s.player.contact);
    assert!(s.player.pos.z > -3.0 && !s.fleet.intersects(BODY.bounds(s.player.pos)));
    let behind = Vehicle::parked(Roadster, v.at.pos + DVec3::Z * 10.0, 0.0);
    let h = behind.sweep(&s.world, &s.fleet, 1, DVec3::NEG_Z * 40.0).unwrap();
    assert!(h.parked && h.fraction < 0.15);
    for x in -3..=3 {
        for z in -10..=-2 {
            s.world.set(x, -1, z, id::AIR);
        }
    }
    for _ in 0..14 {
        s.tick_fleet();
    }
    assert!((s.fleet.vehicles[0].at.pos.y + 1.0).abs() < 1e-8);
}

#[test]
fn runway_to_banked_flight_to_stall_and_landing() {
    let mut s = mount(Falcon);
    let taxi = drive(&mut s, 0.52, Controls { up: true, ..GO });
    assert!(taxi.grounded && taxi.at.pos.y == 0.0, "{taxi:?}");
    let flying = drive(&mut s, 2.1, Controls { up: true, ..GO });
    assert!(!flying.grounded && flying.at.pos.y > 13.0 && flying.gear < 0.1, "{flying:?}");
    let bank = drive(&mut s, 0.8, Controls { steering: 1.0, ..Default::default() });
    assert!(bank.at.bank < -0.3 && bank.at.yaw > 0.55 && bank.vel.x > 10.0);
    let stopped = drive(&mut s, 5.0, Controls { throttle: -1.0, ..GO });
    assert!(stopped.grounded && stopped.at.pos.y < 0.01 && stopped.gear == 1.0, "{stopped:?}");
    s.leave_vehicle().unwrap();
    assert!(!s.player.flying);
}

#[test]
fn helicopter_can_climb_hover_strafe_and_touch_down_vertically() {
    let mut s = mount(Kestrel);
    let rise = drive(&mut s, 2.5, Controls { up: true, ..Default::default() });
    assert!(rise.at.pos.y > 17.0 && rise.vel.y > 10.0 && rise.forward_speed().abs() < 0.01);
    let hover = drive(&mut s, 2.2, Controls::default());
    assert!(hover.vel.length() < 0.03 && hover.at.pos.y > rise.at.pos.y);
    let sideways = drive(&mut s, 0.7, Controls { steering: 1.0, ..Default::default() });
    assert!(sideways.vel.x > 10.0 && sideways.at.yaw == 0.0 && sideways.at.bank < -0.1);
    let down = drive(&mut s, 4.0, Controls { down: true, ..Default::default() });
    assert!(down.grounded && down.at.pos.y.abs() < 0.001 && down.at.bank.abs() < 0.01);
}

#[test]
fn airborne_launch_requires_pilot_and_unready_columns_pause_movement() {
    let mut s = field();
    s.player.relocate(dvec3(0.5, 80.0, 0.5));
    s.player.flying = true;
    for kind in [Roadster, Rover, Falcon, Kestrel] {
        assert!(s.deploy_vehicle(plan(kind), false).is_err());
    }
    s.deploy_vehicle(plan(Falcon), true).unwrap();
    let start = s.player.pos;
    let saved = std::mem::take(&mut s.world.columns);
    s.drive(GO, HZ.recip());
    assert!(s.fleet.current().unwrap().waiting && s.player.pos == start);
    s.world.columns = saved;
    assert!(!drive(&mut s, 0.25, GO).waiting && s.player.pos.z < start.z - 7.0);
    s.leave_vehicle().unwrap();
    assert!(s.player.flying && !s.fleet.intersects(BODY.bounds(s.player.pos)));
}

#[test]
fn cannon_and_rockets_have_independent_limits_and_real_hits() {
    let mut s = mount(Falcon);
    let enemy = s.player.pos + DVec3::NEG_Z * 26.0;
    s.creatures.push(Creature::new(Kind::Gloam, enemy, 1));
    drive(&mut s, 0.09, Controls { primary: true, ..Default::default() });
    assert_eq!(s.fleet.shots.len(), 1);
    for _ in 0..4 {
        s.tick_fleet();
    }
    assert_eq!(s.creatures[0].health, Kind::Gloam.traits().health - 9.0);
    s.creatures[0].hurt = 0.0;
    s.creatures.push(Creature::new(Kind::Gloam, enemy + DVec3::X, 2));
    drive(&mut s, 0.6, Controls { secondary: true, ..Default::default() });
    assert_eq!(s.fleet.shots.len(), 1);
    for _ in 0..8 {
        s.tick_fleet();
    }
    assert!(!s.creatures.iter().any(|c| c.kind.is_living()));
    assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Slain { .. })).count(), 2);
    let v = drive(&mut s, 1.35, Controls { primary: true, ..Default::default() });
    assert!(v.overheated && v.heat > 0.7 && v.reload == 0.0);
    let v = drive(&mut s, 2.5, Controls::default());
    assert!(!v.overheated && v.heat == 0.0);
}

#[test]
fn cannon_opens_a_hole_and_the_next_rocket_gets_through() {
    let mut s = mount(Kestrel);
    let target = s.player.pos + DVec3::NEG_Z * 11.0;
    s.creatures.push(Creature::new(Kind::Gloam, target, 1));
    for x in -3..=3 {
        for y in 0..4 {
            s.world.set(x, y, -20, id::GLASS);
        }
    }
    drive(&mut s, 0.04, Controls { primary: true, ..Default::default() });
    for _ in 0..5 {
        s.tick_fleet();
    }
    assert!(s.fleet.shots.is_empty());
    assert_eq!(s.creatures[0].health, Kind::Gloam.traits().health);
    assert_eq!(s.world.get(0, 1, -20), id::AIR);
    assert_eq!(s.world.get(1, 1, -20), id::GLASS);
    drive(&mut s, 0.04, Controls { secondary: true, ..Default::default() });
    for _ in 0..5 {
        s.tick_fleet();
    }
    assert!(!s.creatures.iter().any(|c| c.kind.is_living()));
    assert_eq!(s.world.get(1, 1, -20), id::AIR);
}

#[test]
fn old_realms_default_to_empty_and_flying_saves_restore_exactly_once() {
    let mut s = field();
    let old = serde_json::to_value(Realm::snapshot(&s, false)).unwrap();
    assert!(old.get("fleet").is_none());
    let realm: Realm = serde_json::from_value(old).unwrap();
    assert!(realm.resume(1, s.player.clone()).fleet.is_empty());
    s.deploy_vehicle(plan(Kestrel), true).unwrap();
    let v = drive(&mut s, 1.7, Controls { up: true, primary: true, ..GO });
    let text = serde_json::to_string(&Realm::snapshot(&s, false)).unwrap();
    let mut saved = serde_json::from_str::<Realm>(&text).unwrap().resume(1, s.player.clone());
    let after = saved.fleet.current().unwrap();
    assert!(after.at.pos.distance(v.at.pos) < 1e-8 && after.vel.distance(v.vel) < 1e-8);
    assert_eq!(after.pose(0.0).pos, after.at.pos);
    assert!(saved.fleet.shots().is_empty());
    saved.fleet.abandon();
    let away = saved.crossing(1, Dimension::Aether).unwrap();
    assert!(away.fleet.is_empty());
    let mut away = away;
    away.landing = false;
    let back = away.crossing(1, Dimension::Surface).unwrap();
    assert_eq!(back.fleet.vehicles.len(), 1);
    assert!(back.fleet.current().is_none());
}

#[test]
fn a_roof_supports_falls_walks_and_jumps_without_gluing_feet() {
    use crate::player::Intent;
    let mut s = mount(Rover);
    s.fleet.abandon();
    let at = s.fleet.vehicles[0].at.pos;
    let p = &mut s.player;
    p.relocate(at + DVec3::Y * 7.0);
    let mut fall = None;
    for _ in 0..100 {
        let landing = p.travel_among(&s.world, &s.fleet, Intent::default(), HZ.recip());
        fall = landing.or(fall);
    }
    assert!(p.contact.floor && (fall.unwrap() - 4.85).abs() < 1e-6);
    let height = p.pos.y;
    p.travel_among(&s.world, &s.fleet, Intent { jump: true, ..Default::default() }, HZ.recip());
    assert!(p.pos.y > height);
    for _ in 0..145 {
        p.travel_among(&s.world, &s.fleet, Intent { strafe: 1.0, ..Default::default() }, HZ.recip());
        assert!(!s.fleet.intersects(BODY.bounds(p.pos)));
    }
    assert!(p.pos.x > at.x + 2.5 && p.contact.floor && p.pos.y.abs() < 1e-6);

    // Keep the tangential component of a move into a parked vehicle.
    let from = at + DVec3::X * 1.5;
    let dest = from + dvec3(-0.2, 0.04, -0.5);
    let actual = s.fleet.guard_walk(&s.world, BODY, from, dest, &mut p.contact);
    assert!((actual - dest.with_x(from.x)).length() < 1e-6 && p.contact.wall);
}

#[test]
fn stop_in_deep_water_and_get_out_to_swim() {
    let mut s = mount(Roadster);
    s.player.mode = Mode::Wander;
    for x in -5..=5 {
        for z in -11..=0 {
            for y in -4..=0 {
                s.world.set(x, y, z, id::WATER);
            }
        }
    }
    let afloat = drive(&mut s, 2.0, Controls::default());
    assert!(!afloat.grounded && afloat.vel.length() < 0.1);
    s.leave_vehicle().unwrap();
    assert!(!s.player.flying && !s.fleet.intersects(BODY.bounds(s.player.pos)));
    assert_eq!(BODY.fluid(&s.world, s.player.pos).unwrap().0, id::WATER);
}

#[test]
fn a_tight_open_garage_has_an_exit_and_a_low_ceiling_is_respected() {
    let mut s = mount(Rover);
    let pos = s.player.pos.floor().as_ivec3();
    for x in -2i32..=2 {
        for z in -3i32..=3 {
            if x.abs() == 2 || z.abs() == 3 {
                for y in 0..4 {
                    s.world.set(pos.x + x, y, pos.z + z, id::FELL_BRICK);
                }
            }
        }
    }
    s.world.set(pos.x, 3, pos.z, id::GLASS);
    assert!(s.leave_vehicle().is_err() && s.fleet.current().is_some());
    s.world.set(pos.x, 3, pos.z, id::AIR);
    s.leave_vehicle().unwrap();
    assert!(s.player.pos.y >= 2.15 && !s.fleet.intersects(BODY.bounds(s.player.pos)));
}

#[test]
fn full_throttle_alone_can_launch_and_wander_must_land_to_disembark() {
    let mut s = mount(Falcon);
    s.player.mode = Mode::Wander;
    let flight = drive(&mut s, 2.85, GO);
    assert!(!flight.grounded && flight.at.pos.y > 6.0 && flight.gear < 0.3, "{flight:?}");
    assert!(s.leave_vehicle().is_err() && s.fleet.current().is_some());
    let landed = drive(&mut s, 4.0, Controls { throttle: -1.0, ..GO });
    assert!(landed.grounded && landed.vel.length() < 5.0, "{landed:?}");
    s.leave_vehicle().unwrap();
}
