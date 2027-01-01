use super::*;
use crate::{block::with_meta, chunk::ColPos, sim::Machine};

fn door(s: &mut Sim, z: i32, kind: u16, meta: u16) {
    s.world.set(0, 0, z, with_meta(kind, meta));
    s.world.set(0, 1, z, with_meta(kind, meta | 8));
}

fn assert_door(s: &Sim, z: i32, kind: u16, meta: u16) {
    assert_eq!(s.world.get(0, 0, z), with_meta(kind, meta));
    assert_eq!(s.world.get(0, 1, z), with_meta(kind, meta | 8));
    assert!(s.fleet.vehicles[0].clear(&s.world, &s.fleet, 0));
}

#[test]
fn quenching_waits_for_the_bumper_to_clear_then_retries_on_its_own() {
    let pace = crate::fluid::pace(id::EMBERFLOW);
    for (hot, stone) in [(id::EMBERFLOW, id::BASALT), (with_meta(id::EMBERFLOW, 2), id::CINDERROCK)] {
        let mut s = mount(Roadster);
        let p = (0, 0, -4);
        assert!(s.fleet.blocks(p, stone));
        // Contain the spring so no spreading water can wake the blocked
        // cell. Driving away must be enough for the scheduled retry.
        for (x, z) in [(-1, -3), (1, -3), (0, -2)] {
            s.world.set(x, 0, z, id::FELLSTONE);
        }
        s.world.set(p.0, p.1, p.2, hot);
        s.world.set(0, 0, -3, id::WATER);
        let quenches = |s: &Sim| s.events.iter().filter(|e| matches!(e, Event::Quench { at } if *at == p)).count();
        for _ in 0..=2 * pace {
            s.step();
            assert_eq!(s.world.get(p.0, p.1, p.2), hot);
        }
        assert_eq!(quenches(&s), 0);
        assert!(s.world.changed.is_empty());
        drive(&mut s, 0.8, GO);
        assert!(!s.fleet.blocks(p, stone));
        for _ in 0..=pace {
            s.step();
        }
        assert_eq!(s.world.get(p.0, p.1, p.2), stone);
        assert_eq!(quenches(&s), 1);
        assert!(s.fleet.current().unwrap().clear(&s.world, &s.fleet, 0));
    }
}

#[test]
fn deferred_quench_rechecks_water_and_allows_drainage_inside_a_parked_hull() {
    let mut s = field();
    s.deploy_vehicle(plan(Rover), false).unwrap();
    assert!(s.fleet.blocks((0, 0, -6), id::CINDERROCK));
    // A spring below the stream touches its bottom face without spreading
    // over the rest of the test floor.
    let stream = with_meta(id::EMBERFLOW, 2);
    s.world.set(0, -1, -6, id::WATER);
    s.world.set(0, 0, -6, stream);
    for _ in 0..=crate::fluid::pace(id::EMBERFLOW) {
        s.step();
    }
    assert_eq!(s.world.get(0, 0, -6), stream);
    s.world.set(0, -1, -6, id::FELLSTONE);
    for _ in 0..=crate::fluid::pace(id::EMBERFLOW) {
        s.step();
    }
    assert!(s.fleet.blocks((0, 0, -6), id::CINDERROCK));
    assert_eq!(s.world.get(0, 0, -6), id::AIR);
    assert!(!s.events.iter().any(|e| matches!(e, Event::Quench { .. })));
}

#[test]
fn powered_door_waits_in_both_directions_and_the_driver_can_leave() {
    // At the rear bumper, the door along the far edge is clear. Either
    // direction of swing onto a side edge would catch the chassis.
    for (meta, power) in [(2, id::CELL), (1 | 4, id::AIR)] {
        let mut s = mount(Roadster);
        door(&mut s, -4, id::DOOR_IRON, meta);
        s.world.set(1, 1, -4, power);
        assert_door(&s, -4, id::DOOR_IRON, meta);
        for _ in 0..10 {
            s.step();
            assert_door(&s, -4, id::DOOR_IRON, meta);
        }
        assert!(!s.events.iter().any(|e| matches!(e, Event::Click { .. })));
        assert!(drive(&mut s, 0.8, GO).forward_speed() > 5.0);
        for _ in 0..8 {
            s.step();
        }
        assert_door(&s, -4, id::DOOR_IRON, meta ^ 4);
        assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Click { .. })).count(), 1);
    }
}

#[test]
fn blocked_upper_half_rechecks_power_and_survives_reload_without_another_edit() {
    use crate::save::Vault;
    use std::{fs, sync::Arc};

    let mut s = field();
    s.deploy_vehicle(plan(Kestrel), false).unwrap();
    // The tail boom overhangs the upper half only.
    door(&mut s, -6, id::DOOR_IRON, 2);
    s.world.set(-1, 0, -6, id::CELL);
    assert!(!s.fleet.blocks((0, 0, -6), with_meta(id::DOOR_IRON, 6)));
    assert!(s.fleet.blocks((0, 1, -6), with_meta(id::DOOR_IRON, 14)));
    s.step();
    assert_door(&s, -6, id::DOOR_IRON, 2);
    s.world.set(-1, 0, -6, id::AIR);
    s.step();
    // Clear the obstruction after the pulse has ended. A pending action
    // must read the live feed instead of replaying the old request.
    let parked = s.fleet.vehicles.pop().unwrap();
    for _ in 0..8 {
        s.step();
    }
    assert_eq!(s.world.get(0, 0, -6), with_meta(id::DOOR_IRON, 2));
    s.fleet.vehicles.push(parked);
    s.world.set(-1, 0, -6, id::CELL);
    s.step();
    assert!(s.world.changed.is_empty());
    // Load both the saved tick and the two edited terrain columns from disk.
    let dir = std::env::temp_dir().join(format!("fellspar-door-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    Vault::open(&dir).unwrap().save("Hangar", 1, &mut s).unwrap();
    let mut loaded = Vault::restore(Vault::header(&dir).unwrap());
    let vault = Vault::open(&dir).unwrap();
    let mut columns = stage(1).columns;
    for x in [-1, 0] {
        let c = columns.get_mut(&ColPos::of_block(x, -6)).unwrap();
        c.edited = vault.apply(Arc::make_mut(&mut c.col));
        assert_ne!(c.edited, 0);
    }
    fs::remove_dir_all(dir).unwrap();
    loaded.rules = s.rules;
    // Simulate the pending tick coming due before terrain streams back in.
    for _ in 0..6 {
        loaded.step();
    }
    // The door's own column arrives before its power source.
    let feed = ColPos::of_block(-1, -6);
    let away = columns.remove(&feed).unwrap();
    loaded.world.columns = columns;
    for _ in 0..10 {
        loaded.step();
    }
    loaded.world.columns.insert(feed, away);
    for _ in 0..10 {
        loaded.step();
        assert_door(&loaded, -6, id::DOOR_IRON, 2);
    }
    loaded.fleet.vehicles.clear();
    for _ in 0..8 {
        loaded.step();
    }
    assert_eq!(loaded.world.get(0, 0, -6), with_meta(id::DOOR_IRON, 6));
    assert_eq!(loaded.world.get(0, 1, -6), with_meta(id::DOOR_IRON, 14));
}

#[test]
fn mining_cannot_drop_half_a_pusher_or_wear_the_tool_on_a_refused_edit() {
    use crate::item::{Stack, it};
    let mut s = field();
    s.player.mode = Mode::Wander;
    s.player.pack.slots[0] = Stack::new(it::FLINT_PICK, 1);
    s.player.relocate(dvec3(29.5, 0.0, 5.5));
    s.player.yaw = std::f32::consts::FRAC_PI_2;
    s.world.set(31, 1, 5, with_meta(id::PUSHER, 8));
    s.world.set(32, 1, 5, id::PUSHER_HEAD);
    let col = ColPos::new(1, 0);
    let away = s.world.columns.remove(&col).unwrap();
    s.world.changed.clear();
    assert_eq!(s.target().unwrap().block, [31, 1, 5]);
    s.strike(5.0, true);
    assert!(s.world.changed.is_empty() && s.creatures.is_empty());
    assert_eq!(s.player.holding().wear, 0);
    assert!(!s.events.iter().any(|e| matches!(e, Event::Broke { .. })));
    s.world.columns.insert(col, away);
    s.strike(5.0, true);
    assert_eq!(s.world.changed.len(), 2);
    assert_eq!(s.player.holding().wear, 1);
    assert_eq!(s.creatures.len(), 1);
    assert_eq!(s.creatures[0].item, Stack::new(id::PUSHER, 1));
}

#[test]
fn teardown_only_removes_the_matching_other_half() {
    let mut s = field();
    for (a, b) in [
        (with_meta(id::PUSHER, 8), with_meta(id::PUSHER_HEAD, 1)),
        (with_meta(id::PUSHER, 8), id::PUSHER),
        (id::PUSHER_HEAD, id::PUSHER),
    ] {
        let x = if a == id::PUSHER_HEAD { 30 } else { 32 };
        s.world.set(31, 0, 5, a);
        s.world.set(x, 0, 5, b);
        assert_eq!(s.remove_pair((31, 0, 5), a, false), 1);
        assert_eq!(s.world.get(x, 0, 5), b);
    }
}

#[test]
fn hand_operated_door_and_hatch_wait_for_a_clear_swing() {
    for (kind, meta, y) in [(id::DOOR, 2, 1.5), (id::HATCH, 2 | 4, 0.5)] {
        let mut s = field();
        s.deploy_vehicle(plan(Roadster), false).unwrap();
        if kind == id::DOOR {
            door(&mut s, -4, kind, meta);
        } else {
            s.world.set(0, 0, -4, with_meta(kind, meta));
        }
        let d = dvec3(0.5, y, -3.0) - s.player.eye();
        s.player.pitch = (d.y / d.length()).asin() as f32;
        assert_eq!(s.target().unwrap().block, [0, y as i32, -4]);
        s.interact();
        assert_eq!(s.world.get(0, 0, -4), with_meta(kind, meta));
        assert!(!s.events.iter().any(|e| matches!(e, Event::Opened { .. })));
        if kind == id::DOOR {
            assert_door(&s, -4, kind, meta);
        }
        s.busy = 0.0;
        s.fleet.vehicles.clear();
        s.interact();
        assert_eq!(s.world.get(0, 0, -4), with_meta(kind, meta ^ 4));
        assert!(s.events.iter().any(|e| matches!(e, Event::Opened { .. })));
    }
}

fn hit(s: &mut Sim, shot: &Projectile, block: [i32; 3]) -> u16 {
    let at = DVec3::from_array(block.map(f64::from)) + 0.5;
    s.impact(shot, at, combat::Impact::Terrain(block));
    let Some(Event::Vehicle(Effect::Impact { removed, .. })) = s.events.pop() else { panic!("missing impact") };
    removed
}

#[test]
fn weapons_never_split_an_extended_pusher_at_an_unready_column_boundary() {
    for rocket in [false, true] {
        let mut s = mount(Rover);
        drive(&mut s, HZ.recip(), Controls { primary: !rocket, secondary: rocket, ..Default::default() });
        let shot = s.fleet.shots.pop().unwrap();
        for x in [31, 32] {
            for unloaded in [false, true] {
                let base = with_meta(id::PUSHER, 8);
                s.world.set(31, 16, 5, base);
                s.world.set(32, 16, 5, id::PUSHER_HEAD);
                s.world.changed.clear();
                let col = ColPos::of_block(63 - x, 5);
                let away = unloaded.then(|| s.world.columns.remove(&col).unwrap());
                let light = s.world.columns.get_mut(&col).and_then(|c| c.light.take());
                assert_eq!(hit(&mut s, &shot, [x, 16, 5]), 0);
                assert!(s.world.changed.is_empty());
                if let Some(away) = away {
                    s.world.columns.insert(col, away);
                } else {
                    s.world.columns.get_mut(&col).unwrap().light = light;
                }
                assert_eq!(s.world.get(31, 16, 5), base);
                assert_eq!(s.world.get(32, 16, 5), id::PUSHER_HEAD);
                assert_eq!(hit(&mut s, &shot, [x, 16, 5]), 2);
                assert_eq!(s.world.changed.len(), 2);
                assert_eq!(s.world.get(31, 16, 5), id::AIR);
                assert_eq!(s.world.get(32, 16, 5), id::AIR);
            }
        }
    }
}

#[test]
fn paired_demolition_preserves_unready_doors_and_waystones_including_the_name() {
    let mut s = mount(Rover);
    drive(&mut s, HZ.recip(), Controls { secondary: true, ..Default::default() });
    let shot = s.fleet.shots.pop().unwrap();
    let base = (32, 16, 5);
    for kind in [id::DOOR, id::DOOR_IRON, id::WAYSTONE] {
        let top = if kind == id::WAYSTONE {
            s.machines.insert(base, Machine::Waystone("Summit".into()));
            id::WAYSTONE_TOP
        } else {
            with_meta(kind, 8)
        };
        s.world.set(32, 16, 5, kind);
        s.world.set(32, 17, 5, top);
        s.world.changed.clear();
        let col = ColPos::new(1, 0);
        let light = s.world.columns.get_mut(&col).unwrap().light.take();
        assert_eq!(hit(&mut s, &shot, [31, 17, 5]), 0);
        assert!(s.world.changed.is_empty());
        if kind == id::WAYSTONE {
            assert!(matches!(s.machines.get(&base), Some(Machine::Waystone(name)) if name == "Summit"));
        }
        s.world.columns.get_mut(&col).unwrap().light = light;
        assert_eq!(hit(&mut s, &shot, [31, 17, 5]), 2);
        assert_eq!(s.world.get(32, 16, 5), id::AIR);
        assert_eq!(s.world.get(32, 17, 5), id::AIR);
        assert!(!s.machines.contains_key(&base));
    }
}
