use super::*;
use crate::models::{draw, ry};
use crate::render::actors::Actor;
use fellspar_core::creature::{Creature, Kind, Mood};
use fellspar_core::sim::DT;
use glam::{DVec3, Vec2};

fn bottom(a: &Actor) -> f32 {
    let y = a.rows[1];
    y.w - 0.5 * y.truncate().abs().element_sum()
}

#[test]
fn planted_feet_follow_the_interpolated_root() {
    // Include a retreat and a diagonal sidestep with the actor turned.
    for (yaw, velocity) in [(0.0, Vec3::NEG_Z), (0.0, Vec3::Z), (1.3, vec3(0.6, 0.0, 0.8))] {
        let mut c = Creature::new(Kind::Thornling, DVec3::ZERO, 11);
        c.last = -velocity.as_dvec3() * DT;
        c.last_yaw = yaw;
        c.yaw = yaw;
        c.last_vel = velocity;
        c.vel = velocity.as_dvec3();
        c.contact.floor = true;
        c.stride = 0.20;
        let mut anchor = None;
        for alpha in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let pose = Pose::of(&c, alpha);
            let root = c.last.lerp(c.pos, alpha as f64).as_vec3();
            let foot = Gait::new(&pose, 0.73, 0.69).step(0.0, 0.086);
            let at = root + ry(-yaw) * foot;
            assert!(at.distance(*anchor.get_or_insert(at)) < 1e-5);
            assert_eq!(foot.y, 0.0);
        }
    }
}

#[test]
fn accelerating_hound_keeps_a_supporting_paw_still() {
    let mut s = Stage::default();
    let mut anchor = None;
    for i in 0..=32 {
        let t = i as f32 / 32.0;
        let p = Pose { stride: 0.07 + 0.19 * t, pace: 0.55 + t * 0.45, ..Default::default() };
        s.clear();
        draw(&mut s, Kind::Cinderhound, &p);
        // Right hind paw. Measure the actual box relative to a moving root.
        let paw = &s.list[11];
        let at = paw.rows[2].w - p.stride;
        assert!(bottom(paw).abs() < 1e-5);
        assert!((at - *anchor.get_or_insert(at)).abs() < 1e-5);
    }
}

#[test]
fn walkers_keep_ground_contact_through_steps_and_strikes() {
    let mut s = Stage::default();
    for kind in Kind::LIVING {
        if kind.traits().flies || kind.traits().swims || kind == Kind::Gloam { continue }
        for i in 0..360 {
            let t = i as f32;
            for (pace, track) in [(0.0, Vec2::ZERO), (0.6, Vec2::Y), (1.0, Vec2::X), (1.3, Vec2::new(-0.6, -0.8))] {
                let mut p = Pose { pace, track, stride: t * 0.024, age: t * 0.11, ..Default::default() };
                if i >= 180 {
                    p.recoil = (t * 0.09).sin().max(0.0);
                    if kind.traits().hostile {
                        p.hunting = true;
                        p.lunge = (t * 0.14).sin().clamp(0.0, 0.8) * 1.25;
                        p.follow = (t * 0.14 - 0.4).sin().max(0.0);
                        p.ready = 1.0 - p.lunge;
                    }
                }
                s.clear();
                draw(&mut s, kind, &p);
                assert_eq!(s.at, Mat4::IDENTITY);
                assert!(s.list.iter().all(|a| a.rows.iter().all(|r| r.is_finite())));
                let lowest = s.list.iter().map(bottom).fold(f32::INFINITY, f32::min);
                assert!(lowest.abs() < 1e-4, "{kind:?} step {i}, pace {pace}, bottom {lowest}");
            }
        }
    }
}

#[test]
fn both_fists_reach_the_ground_at_the_slam() {
    let mut s = Stage::default();
    for i in 0..80 {
        let mut c = Creature::new(Kind::Colossus, DVec3::ZERO, 7);
        c.contact.floor = true;
        c.mood = Mood::Hunt;
        c.attack_age = 0.15;
        c.cooldown = 1.75;
        c.stride = i as f32 * 0.026;
        c.vel.z = -2.2;
        c.last_vel = c.vel.as_vec3();
        s.clear();
        draw(&mut s, c.kind, &Pose::of(&c, 1.0));
        for fist in s.list.iter().rev().step_by(4).take(2) {
            assert!(bottom(fist).abs() < 1e-5, "phase {i}");
        }
    }
}

#[test]
fn airborne_feet_fold_and_reach_for_landing_without_a_second_hop() {
    for k in [Kind::Tuftling, Kind::Stiltstrider, Kind::Cinderhound, Kind::Mossback, Kind::Thornling, Kind::Shardback, Kind::Colossus] {
        let mut c = Creature::new(k, DVec3::ZERO, 0x9E37);
        c.age = 1.0;
        c.vel.y = 5.2;
        assert_eq!(Pose::of(&c, 0.0).air, 0.0);
        assert_eq!(Pose::of(&c, 1.0).air, 1.0);
        c.last_vel.y = 1.3;
        c.vel.y = 0.0;
        let apex = Pose::of(&c, 1.0);
        assert_eq!(apex.air, 1.0);
        let mut s = Stage::default();
        draw(&mut s, k, &apex);
        assert!(s.list.iter().all(|a| bottom(a) > 0.0), "{k:?}");
        c.last_vel.y = -4.7;
        c.contact.floor = true;
        let mut height = f32::INFINITY;
        for i in 0..=20 {
            let p = Pose::of(&c, i as f32 / 20.0);
            s.clear();
            draw(&mut s, k, &p);
            let lowest = s.list.iter().map(bottom).fold(f32::INFINITY, f32::min);
            assert!(lowest <= height + 1e-5, "{k:?} landing {i}: {lowest} after {height}");
            height = lowest;
        }
        assert!(height.abs() < 1e-5, "{k:?}");
    }
}

#[test]
fn release_and_recovery_follow_the_event_not_the_random_cooldown() {
    let mut c = Creature::new(Kind::Thornling, DVec3::ZERO, 1);
    c.mood = Mood::Hunt;
    c.contact.floor = true;
    for cooldown in [1.71, 2.67] {
        c.cooldown = cooldown;
        c.attack_age = 0.0;
        assert_eq!(Pose::of(&c, 0.0).ready, 1.0);
        let mid = Pose::of(&c, 1.0);
        assert!(mid.lunge > mid.follow && mid.lunge < 1.0);
        c.attack_age = DT as f32;
        let next = Pose::of(&c, 0.0);
        assert_eq!(next.lunge, mid.lunge);
        assert_eq!(next.ready, mid.ready);
        assert_eq!(Pose::of(&c, 1.0).lunge, 1.0);
        c.attack_age = 0.5;
        let resting = Pose::of(&c, 0.0);
        assert_eq!(resting.lunge + resting.ready + resting.follow, 0.0);
    }
    c.cooldown = 0.0;
    assert_eq!(Pose::of(&c, 0.0).ready, Pose::of(&c, 1.0).ready);
}

#[test]
fn flock_offsets_survive_ai_rolls_and_wounds_interpolate() {
    let mut c = Creature::new(Kind::Lanternmoth, DVec3::ZERO, 0xABCD_8989);
    c.age = 3.0;
    let before = Pose::of(&c, 0.5);
    c.seed ^= !0;
    let after = Pose::of(&c, 0.5);
    assert_eq!((after.age, after.seed), (before.age, before.seed));
    c.appearance = c.seed;
    assert_ne!(before.age, Pose::of(&c, 0.5).age);
    c.hurt = 0.45;
    assert_eq!(Pose::of(&c, 0.0).recoil, 0.0);
    let response = Pose::of(&c, 1.0).recoil;
    assert!(response > 0.5);
    c.hurt -= DT as f32;
    assert!((Pose::of(&c, 0.0).recoil - response).abs() < 1e-5);
    c.hurt = 0.01;
    assert_eq!(Pose::of(&c, 0.0).recoil, 0.0);
}
