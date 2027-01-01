use super::*;
use crate::{block::with_meta, inventory::Inventory, item::Stack, sim::Machine};

fn fire(s: &mut Sim) {
    drive(s, HZ.recip(), Controls { secondary: true, ..Default::default() });
    assert_eq!(s.fleet.shots.len(), 1);
}

#[test]
fn every_model_has_both_weapons_and_a_finite_self_reloading_rack() {
    for kind in VehicleKind::ALL {
        let mut s = mount(kind);
        let held = Controls { secondary: true, ..Default::default() };
        let rack = kind.rack();
        let initial = s.player.pack.clone();
        let empty = drive(&mut s, ROCKET_DELAY * (rack - 1) as f64 + 0.15, held);
        assert!(empty.reload > 2.90 && empty.rockets == 0);
        assert_eq!(s.fleet.shots().len(), rack as usize, "{kind:?}");
        assert!(s.fleet.shots().iter().all(|p| p.rocket && p.tracking.is_none()));
        let independent = drive(&mut s, 0.6, Controls { primary: true, ..held });
        assert!(independent.heat > 0.0 && independent.rockets == 0);
        assert!(s.fleet.shots().iter().any(|p| !p.rocket));
        let full = drive(&mut s, 3.0, Controls::default());
        assert_eq!(full.rockets, rack);
        assert_eq!(full.reload, 0.0);
        assert_eq!(s.player.pack, initial);
    }
}

#[test]
fn lock_guides_around_motion_but_direct_fire_holds_its_line() {
    for direct in [true, false] {
        let mut s = mount(Rover);
        let pos = s.player.pos + dvec3(2.5, 0.0, -68.0);
        s.creatures.push(Creature::new(Kind::Tuftling, pos + DVec3::X * 30.0, 90));
        let mut target = Creature::new(Kind::Gloam, pos, 27);
        target.vel.x = 12.0;
        s.creatures.push(target);
        drive(&mut s, 0.18, Controls::default());
        assert!(!s.fleet.track().unwrap().locked());
        drive(&mut s, 0.21, Controls::default());
        assert!(s.fleet.track().unwrap().locked());
        assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Vehicle(Effect::Locked))).count(), 1);
        drive(&mut s, HZ.recip(), Controls { direct, secondary: true, ..Default::default() });
        let missile = s.fleet.shots[0];
        assert_eq!(missile.tracking.is_none(), direct);
        s.creatures.remove(0); // target moves to a different index
        let mut turn = false;
        for _ in 0..21 {
            if let Some(c) = s.creatures.iter_mut().find(|c| c.kind == Kind::Gloam) {
                c.pos += c.vel * DT;
            }
            s.tick_fleet();
            turn |= s.fleet.shots.first().is_some_and(|p| p.velocity.distance(missile.velocity) > 5.0);
        }
        assert_eq!(turn, !direct);
        assert_eq!(s.creatures.iter().any(|c| c.kind == Kind::Gloam), direct, "{direct}");
    }
}

#[test]
fn crossing_back_in_memory_does_not_restore_live_ammunition() {
    let mut s = mount(Rover);
    fire(&mut s);
    s.leave_vehicle().unwrap();
    assert_eq!(s.fleet.shots().len(), 1);
    let mut away = s.crossing(1, Dimension::Aether).unwrap();
    assert!(away.fleet.is_empty());
    away.landing = false;
    let home = away.crossing(1, s.dimension()).unwrap();
    assert_eq!(home.fleet.vehicles().len(), 1);
    assert!(home.fleet.shots().is_empty() && home.fleet.track().is_none());
    assert_eq!(home.fleet.vehicles()[0].rockets, Rover.rack() - 1);
}

#[test]
fn zooming_past_a_target_releases_it_before_firing() {
    let mut s = mount(Roadster);
    let at = s.player.eye() + dvec3(0.0, 60.0 * 5.0_f64.to_radians().tan() - 0.96, -60.0);
    s.creatures.push(Creature::new(Kind::Gloam, at, 58));
    drive(&mut s, 0.5, Controls::default());
    assert!(s.fleet.track().is_some_and(Track::locked));
    let zoom = Controls { min_alignment: 3.34_f64.to_radians().cos(), ..Default::default() };
    drive(&mut s, HZ.recip(), Controls { secondary: true, ..zoom });
    assert!(s.fleet.track().is_none() && s.fleet.shots[0].tracking.is_none());
    drive(&mut s, 0.5, zoom);
    assert!(s.fleet.track().is_none());
    s.creatures[0].pos = s.player.pos + DVec3::NEG_Z * 60.0;
    drive(&mut s, 0.5, zoom);
    assert!(s.fleet.track().is_some_and(Track::locked));
}

#[test]
fn seeker_drops_a_hidden_lock_and_guides_to_the_front_creature() {
    let mut s = mount(Rover);
    let far = s.player.pos - DVec3::Z * 60.0;
    let eye = s.player.eye();
    let aim = Some((eye, far + DVec3::Y * (Kind::Gloam.traits().body.height * 0.52) - eye));
    let controls = Controls { aim, ..Default::default() };
    s.creatures.push(Creature::new(Kind::Gloam, far, 71));
    drive(&mut s, 0.4, controls);
    assert!(s.fleet.track().is_some_and(|t| t.locked() && t.name == "Gloam"));

    // The Gloam still has perfect alignment and the held-lock bonus.
    // The taller Colossus is slightly off centre but covers the entire ray.
    let near = s.player.pos + dvec3(0.7, 0.0, -22.0);
    s.creatures.push(Creature::new(Kind::Colossus, near, 71));
    drive(&mut s, HZ.recip(), controls);
    let next = s.fleet.track().unwrap();
    assert_eq!(next.name, "Colossus");
    assert!(!next.locked(), "a new target must earn its own lock");
    s.creatures.reverse();
    drive(&mut s, 0.4, controls);
    drive(&mut s, HZ.recip(), Controls { secondary: true, ..controls });
    assert_eq!(s.fleet.shots[0].tracking.unwrap().name, "Colossus");
    for _ in 0..7 {
        s.tick_fleet();
    }
    assert!(s.events.iter().any(|e| matches!(e, Event::Wounded { kind: Kind::Colossus, .. })));
    assert!(s.creatures.iter().any(|c| c.kind == Kind::Gloam && c.health == c.kind.traits().health));
}

#[test]
fn off_axis_living_hitbox_can_hide_a_parked_vehicle() {
    let mut s = field();
    s.deploy_vehicle(plan(Rover), false).unwrap();
    s.player.relocate(s.player.pos + DVec3::Z * 40.0);
    s.deploy_vehicle(plan(Roadster), true).unwrap();
    let centre = s.player.pos - DVec3::Z * 9.0;
    drive(&mut s, 0.4, Controls::default());
    assert!(s.fleet.track().is_some_and(|t| t.locked() && t.name == "Rover"));
    // The edge of the projectile hitbox crosses the ray, but the centre
    // is outside the seeker cone. It steps in on the launch frame.
    s.creatures.push(Creature::new(Kind::Colossus, centre + DVec3::X * 1.31, 23));
    fire(&mut s);
    assert!(s.fleet.track().is_none());
    assert!(s.fleet.shots[0].tracking.is_none());
    drive(&mut s, 0.4, Controls::default());
    assert!(s.fleet.track().is_none());

    // Dead bodies, loose items and live creatures beyond the target
    // cannot block the segment to the parked hull.
    s.creatures[0].dead = true;
    s.creatures.push(Creature::new(Kind::Falling, centre + DVec3::Y, 24));
    s.creatures.push(Creature::new(Kind::Colossus, centre - DVec3::Z * 58.0, 25));
    drive(&mut s, 0.4, Controls::default());
    assert!(s.fleet.track().is_some_and(|t| t.locked() && t.name == "Rover"));
}

#[test]
fn glass_and_underbone_block_acquisition_and_protected_cover_survives() {
    let mut s = mount(Falcon);
    let at = s.player.pos + DVec3::NEG_Z * 24.0;
    s.creatures.push(Creature::new(Kind::Gloam, at, 8));
    for material in [id::GLASS, id::UNDERBONE] {
        for x in -5..=5 {
            for y in 0..4 {
                s.world.set(x, y, -31, material);
            }
        }
        drive(&mut s, 0.5, Controls::default());
        assert!(s.fleet.track().is_none());
    }
    fire(&mut s);
    for _ in 0..6 {
        s.tick_fleet();
    }
    assert!(s.fleet.shots().is_empty());
    assert_eq!(s.world.get(0, 1, -31), id::UNDERBONE);
    assert_eq!(s.creatures[0].health, Kind::Gloam.traits().health);
}

#[test]
fn destroying_a_parked_vehicle_preserves_a_later_occupied_seat() {
    let mut s = field();
    s.deploy_vehicle(plan(Rover), false).unwrap();
    s.player.relocate(s.player.pos + DVec3::Z * 40.0);
    s.deploy_vehicle(plan(Falcon), true).unwrap();
    drive(&mut s, 0.5, Controls::default());
    assert_eq!(s.fleet.track().unwrap().name, "Rover");
    fire(&mut s);
    for _ in 0..12 {
        s.tick_fleet();
    }
    assert_eq!(s.fleet.vehicles().len(), 1);
    assert_eq!(s.fleet.current().unwrap().kind, Falcon);
    assert!(drive(&mut s, 0.5, GO).forward_speed() > 5.0);
}

#[test]
fn a_dead_target_does_not_redirect_a_missile_to_the_next_creature() {
    let mut s = mount(Roadster);
    let at = s.player.pos + DVec3::NEG_Z * 41.0;
    s.creatures.push(Creature::new(Kind::Gloam, at, 71));
    drive(&mut s, 0.5, Controls::default());
    fire(&mut s);
    assert!(s.fleet.shots[0].tracking.is_some());
    // A second /call of the same creature reuses the appearance seed.
    s.creatures[0] = Creature::new(Kind::Gloam, at + DVec3::X * 2.0, 71);
    s.tick_fleet();
    assert!(s.fleet.shots[0].tracking.is_none());
}

#[test]
fn rockets_crater_terrain_and_teardown_machines_once_without_flooding_events() {
    let mut s = mount(Falcon);
    for x in -9..=9 {
        for y in 0..=7 {
            s.world.set(x, y, -40, id::FELL_BRICK);
        }
    }
    let mut coffer = Inventory::with_size(20);
    coffer.slots[2] = Stack::new(id::GLASS, 11);
    s.world.set(1, 0, -41, id::COFFER);
    s.machines.insert((1, 0, -41), Machine::Coffer(coffer));
    let mut kiln = Inventory::with_size(3);
    kiln.slots[0] = Stack::new(id::MARBLE, 7);
    s.world.set(-2, 0, -41, id::KILN_LIT);
    s.machines.insert((-2, 0, -41), Machine::Kiln { slots: kiln, burn: 2.0, burn_max: 3.0, done: 0.1 });
    s.world.set(-1, 0, -41, id::WAYSTONE);
    s.world.set(-1, 1, -41, id::WAYSTONE_TOP);
    s.machines.insert((-1, 0, -41), Machine::Waystone("Range".to_string()));
    s.world.set(3, 0, -41, id::DOOR);
    s.world.set(3, 1, -41, with_meta(id::DOOR, 8));
    s.world.set(0, -2, -41, id::UNDERBONE);
    s.world.set(-3, -1, -41, id::WATER);
    s.world.changed.clear();
    fire(&mut s);
    for _ in 0..9 {
        s.tick_fleet();
    }
    assert!(s.machines.is_empty());
    for x in [-1, 3] {
        for y in 0..=1 {
            assert_eq!(s.world.get(x, y, -41), id::AIR);
        }
    }
    assert_eq!(s.world.get(0, -2, -41), id::UNDERBONE);
    assert_eq!(s.world.get(-3, -1, -41), id::WATER);
    assert_eq!(s.world.get(0, -3, -41), id::AIR);
    assert_eq!(s.world.get(0, -7, -41), id::FELLSTONE);
    assert_eq!(s.world.get(9, 0, -40), id::FELL_BRICK);
    for (item, n) in [(id::GLASS, 11), (id::MARBLE, 7)] {
        assert_eq!(s.creatures.iter().filter(|c| c.item.id == item).map(|c| c.item.n).sum::<u16>(), n);
    }
    let count = s.world.changed.len();
    assert!((200..1600).contains(&count), "{count} edits");
    assert!(s.world.columns.values().any(|c| c.unsaved));
    assert!(s.events.iter().any(|e| matches!(e, Event::Vehicle(Effect::Impact { removed: 200.., rocket: true, .. }))));
    assert!(!s.events.iter().any(|e| matches!(e, Event::Broke { .. })));
}

#[test]
fn one_blast_resolves_the_whole_group_before_spilling_loot() {
    let mut s = mount(Falcon);
    for x in -6..=6 {
        for y in 0..=6 {
            s.world.set(x, y, -40, id::FELL_BRICK);
        }
    }
    for (i, x) in [-3.0, 0.0, 2.5].into_iter().enumerate() {
        let c = Creature::new(Kind::Thornling, dvec3(x, 0.0, -38.0), 120 + i as u32);
        s.creatures.push(c);
    }
    let distant = Creature::new(Kind::Thornling, dvec3(19.0, 0.0, -38.0), 155);
    let id = distant.instance;
    s.creatures.insert(1, distant);
    fire(&mut s);
    for _ in 0..12 { s.tick_fleet(); }
    let mut living = s.creatures.iter().filter(|c| c.kind.is_living());
    let last = living.next().unwrap();
    assert_eq!(last.instance, id);
    assert_eq!(last.health, Kind::Thornling.traits().health);
    assert!(living.next().is_none());
    assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Slain { kind: Kind::Thornling, .. })).count(), 3);
    let fibres = s.creatures.iter().filter(|c| c.kind == Kind::Drop && c.item.id == crate::item::it::FIBRE);
    assert_eq!(fibres.count(), 3);
}
