use super::*;
use crate::physics::tests::stage;
use crate::save::Vault;
use serde_json::{Value, json};
use std::fs;

fn wildlife() -> Sim {
    let p = DVec3::new(6.5, 0.0, 6.5);
    let mut sim = Sim::new(World::new(1), Player::new(p + DVec3::X * 8.0, Mode::Wander));
    sim.creatures = vec![
        Creature {
            alert: 0.35, attention: 0.4, mull: 0.5, age: 0.75, stride: 7.25,
            yaw: std::f32::consts::TAU - 0.1, seed: 82, summoned: true,
            ..Creature::new(Kind::Bramblehart, p, 17)
        },
        Creature {
            mood: Mood::Panic { from: p }, mull: 1.75, hurt: 0.35,
            vel: DVec3::Z, stride: 4.5, yaw: 3.0,
            ..Creature::new(Kind::Frostfox, p + DVec3::Z * 7.0, 23)
        },
        Creature {
            mood: Mood::Roam { heading: 0.8 }, yaw: 0.6, mull: 2.0, age: 8.0,
            vel: DVec3::new(3.0, 0.25, -3.0), stride: 38.25,
            ..Creature::new(Kind::Sailwing, p + DVec3::Y * 8.0, 36)
        },
        Creature {
            mood: Mood::Roam { heading: -1.2 }, yaw: -1.0, mull: 2.5, age: 6.0,
            vel: DVec3::new(-1.0, -0.125, -0.5), in_fluid: true, stride: 9.5,
            ..Creature::new(Kind::Ribbonray, DVec3::new(20.5, -1.5, 20.5), 43)
        },
        Creature {
            mood: Mood::Hunt, mull: 3.0, cooldown: 0.8, attack_age: 0.15,
            ..Creature::new(Kind::Cinderhound, p + DVec3::X * 9.0, 57)
        },
        Creature::drop(Stack::new(it::COAL, 4), p, DVec3::Y, 62),
    ];
    for c in &mut sim.creatures {
        c.contact.floor = c.kind.is_living() && c.pos.y == 0.0;
    }
    sim
}

fn check_residents(expected: &Sim, actual: &Sim) {
    assert_eq!(expected.creatures.len(), actual.creatures.len());
    for (a, b) in expected.creatures.iter().zip(&actual.creatures) {
        assert_eq!((a.kind, a.seed, a.appearance, a.summoned), (b.kind, b.seed, b.appearance, b.summoned));
        assert_eq!((a.pos, a.vel, a.yaw, a.age, a.item), (b.pos, b.vel, b.yaw, b.age, b.item));
        assert_eq!((b.last, b.last_vel, b.last_yaw), (b.pos, b.vel.as_vec3(), b.yaw));
        if a.kind.is_living() {
            assert_eq!((a.mood, a.mull, a.alert, a.attention), (b.mood, b.mull, b.alert, b.attention));
            assert_eq!((a.hurt, a.cooldown, a.attack_age), (b.hurt, b.cooldown, b.attack_age));
            assert_eq!((a.stride, a.in_fluid), (b.stride, b.in_fluid));
            let contact = |c: &Creature| (c.contact.floor, c.contact.wall, c.contact.ceiling);
            assert_eq!(contact(a), contact(b));
        }
    }
}

#[test]
fn active_and_sleeping_wildlife_round_trip_through_world_json() {
    let dir = std::env::temp_dir().join(format!("fellspar-wildlife-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let v = Vault::open(&dir).unwrap();
    let mut home = wildlife();
    home.creatures[2].contact.ceiling = true;
    home.creatures[3].contact.wall = true;
    v.save("Wildlife", 1, &mut home).unwrap();
    let json: Value = serde_json::from_slice(&fs::read(dir.join("world.json")).unwrap()).unwrap();
    let drop = json["residents"].as_array().unwrap().last().unwrap();
    assert_eq!(drop["kind"], "Drop");
    assert!(drop.get("behavior").is_none());
    let loaded = Vault::restore(Vault::header(&dir).unwrap());
    check_residents(&home, &loaded);

    let mut away = loaded.crossing(1, Dimension::Aether).unwrap();
    away.landing = false;
    v.other(Dimension::Aether).unwrap().save("Wildlife", 1, &mut away).unwrap();
    let away = Vault::restore(Vault::header(&dir).unwrap());
    check_residents(&home, &away.crossing(1, Dimension::Surface).unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn returning_mid_turn_matches_uninterrupted_motion_as_player_approaches() {
    let mut home = wildlife();
    let mut away = home.crossing(1, Dimension::Cinder).unwrap();
    away.landing = false;
    let mut back = away.crossing(1, Dimension::Surface).unwrap();
    check_residents(&home, &back);
    let mut world = stage(0);
    for x in 16..25 {
        for z in 16..25 {
            for y in -4..0 { world.set(x, y, z, id::WATER); }
        }
    }
    let flow = FlowField::default();
    for tick in 1..=8 {
        let player = home.player.pos - DVec3::X * (tick as f64 * 0.75);
        let scene = Scene { world: &world, player, prey: true, flow: &flow, night: true, dt: DT, tick };
        step_all(&mut home.creatures, &scene);
        step_all(&mut back.creatures, &scene);
        for (a, b) in home.creatures.iter().zip(&back.creatures) {
            assert_eq!((a.pos, a.vel, a.yaw, a.stride, a.mood), (b.pos, b.vel, b.yaw, b.stride, b.mood));
            assert!((b.yaw - b.last_yaw).abs() < std::f32::consts::PI);
        }
        let hart = &back.creatures[0];
        if tick == 1 {
            assert!(hart.attention > 0.4 && hart.yaw > 0.0 && hart.yaw < 1.0);
        }
    }
    assert!(matches!(back.creatures[0].mood, Mood::Panic { .. }));
    assert!(back.creatures[0].vel.x < 0.0);
}

#[test]
fn older_residents_keep_constructor_defaults_but_roam_along_saved_yaw() {
    for kind in [Kind::Lanternmoth, Kind::Glimmerfin, Kind::Sailwing, Kind::Ribbonray, Kind::Mossback] {
        let mut old = json!({
            "kind": kind, "pos": [1, 2, 3], "velocity": [0, 0, -1], "yaw": -0.75,
            "age": 12, "health": 3, "item": Stack::EMPTY, "seed": 42
        });
        for appearance in [None, Some(93)] {
            if appearance.is_some() { old["appearance"] = json!(appearance); }
            let c = serde_json::from_value::<Resident>(old.clone()).unwrap().resume();
            let initial = Creature::new(kind, c.pos, 42);
            assert_eq!((c.seed, c.appearance, c.summoned, c.lost), (42, appearance.unwrap_or(42), false, false));
            assert_eq!((c.yaw, c.last_yaw), (-0.75, -0.75));
            assert_eq!(c.mood, if kind == Kind::Mossback { Mood::Idle } else { Mood::Roam { heading: c.yaw } });
            assert_eq!((c.mull, c.attack_age, c.stride), (initial.mull, initial.attack_age, 0.0));
        }
    }
}
