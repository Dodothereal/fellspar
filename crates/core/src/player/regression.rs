use super::*;
use crate::block::{reg, with_meta};
use crate::physics::tests::stage;

const DT: f64 = 1.0 / 120.0;
const IDLE: Intent = Intent { forward: 0.0, strafe: 0.0, jump: false, sneak: false, sprint: false };
const JUMP: Intent = Intent { jump: true, ..IDLE };
const SNEAK: Intent = Intent { sneak: true, ..IDLE };

fn tick(w: &World, p: &mut Player, want: Intent, n: usize) {
    for _ in 0..n {
        p.travel(w, want, DT);
        assert!(!p.body().stuck(w, p.pos), "embedded at {}", p.pos);
    }
}

#[test]
fn late_jump_works_once_and_only_just_after_walking_off() {
    let mut w = stage(0);
    w.set(5, 5, 5, id::MARBLE);
    let mut p = Player::new(DVec3::new(6.0 + BODY.half - 0.02, 6.0, 5.5), Mode::Wander);
    p.yaw = 0.0;
    tick(&w, &mut p, IDLE, 2);
    tick(&w, &mut p, Intent { strafe: 1.0, ..IDLE }, 8);
    assert!(!p.contact.floor);
    let mut late = p.clone();
    tick(&w, &mut p, JUMP, 1);
    assert!(p.vel.y > 8.0);
    tick(&w, &mut p, IDLE, 2);
    let rising = p.vel.y;
    tick(&w, &mut p, JUMP, 1);
    assert!(p.vel.y < rising, "double jump");
    tick(&w, &mut late, IDLE, 18);
    tick(&w, &mut late, JUMP, 1);
    assert!(late.vel.y < 0.0);
}

#[test]
fn buffered_tap_survives_landing_but_expires_and_clears_on_relocation() {
    let w = stage(0);
    let mut p = Player::new(DVec3::new(5.5, 0.2, 5.5), Mode::Wander);
    p.vel.y = -4.0;
    let saved = serde_json::to_string(&p).unwrap();
    tick(&w, &mut p, JUMP, 1);
    let mut moved = p.clone();
    moved.relocate(DVec3::new(6.5, 0.0, 5.5));
    tick(&w, &mut moved, IDLE, 12);
    assert!(moved.contact.floor && moved.pos.y == 0.0);
    let mut loaded: Player = serde_json::from_str(&saved).unwrap();
    loaded.wake();
    assert_eq!(serde_json::to_string(&loaded).unwrap(), saved);
    tick(&w, &mut p, IDLE, 9);
    assert!(p.vel.y > 6.0 && !p.contact.floor);
    tick(&w, &mut p, JUMP, 1);
    tick(&w, &mut p, IDLE, 100);
    assert!(p.contact.floor, "an old press was replayed on landing");
    tick(&w, &mut p, JUMP, 90);
    assert!(p.pos.y > 0.3, "held jump stopped repeating");
}

#[test]
fn sneaking_slides_along_the_edge_and_stops_pushing_when_pinned() {
    let mut w = stage(0);
    for z in 2..12 {
        w.set(5, 4, z, id::MARBLE);
    }
    let mut p = Player::new(DVec3::new(6.299, 5.0, 9.5), Mode::Wander);
    p.yaw = 0.0;
    tick(&w, &mut p, SNEAK, 2);
    tick(&w, &mut p, Intent { strafe: 1.0, forward: 1.0, ..SNEAK }, 240);
    assert!(p.pos.z < 7.6 && p.pos.x < 6.3 && p.contact.floor, "{}", p.pos);
    tick(&w, &mut p, Intent { strafe: 1.0, ..SNEAK }, 120);
    assert!(p.vel.x.abs() < 1e-5 && p.vel.z.abs() < 1e-5, "pushing at {}", p.vel);
    assert!(!p.contact.wall, "an edge is not a climbable wall");
}

#[test]
fn sneaking_checks_the_actual_path_across_gaps_and_down_half_steps() {
    let mut w = stage(0);
    w.set(4, 3, 5, id::MARBLE);
    w.set(6, 3, 5, id::MARBLE);
    let mut p = Player::new(DVec3::new(4.5, 4.0, 5.5), Mode::Wander);
    tick(&w, &mut p, SNEAK, 2);
    p.vel.x = 270.0;
    tick(&w, &mut p, SNEAK, 1);
    assert!(p.pos.x < 5.3 && p.contact.floor, "skipped over a gap to {}", p.pos);

    w.set(5, 3, 5, reg().slab_of(id::RUBBLE).unwrap());
    w.set(6, 3, 5, id::AIR);
    p.yaw = 0.0;
    tick(&w, &mut p, Intent { strafe: 1.0, ..SNEAK }, 180);
    assert!(p.pos.x > 6.2 && p.pos.x < 6.3 && p.pos.y == 3.5 && p.contact.floor, "{}", p.pos);
}

#[test]
fn camera_stays_below_low_ceiling_on_release_flight_and_reload() {
    let mut w = stage(0);
    w.set(5, 1, 5, with_meta(reg().slab_of(id::RUBBLE).unwrap(), 1));
    let mut p = Player::new(DVec3::new(5.5, 0.0, 5.5), Mode::Shape);
    tick(&w, &mut p, SNEAK, 2);
    tick(&w, &mut p, IDLE, 2);
    assert!(p.eye().y < 1.5);
    let mut loaded: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    loaded.wake();
    let mut held = loaded.clone();
    tick(&w, &mut held, JUMP, 3);
    assert!(held.contact.floor && held.pos == p.pos && held.eye().y < 1.5);
    tick(&w, &mut loaded, IDLE, 1);
    assert!(loaded.eye().y < 1.5);
    p.flying = true;
    p.yaw = 0.0;
    tick(&w, &mut p, JUMP, 1);
    assert!(p.flying && p.eye().y < 1.5);
    tick(&w, &mut p, Intent { strafe: 1.0, ..IDLE }, 30);
    assert!(p.flying && p.pos.x > 6.3 && p.eye_height() == 1.62);
    tick(&w, &mut p, SNEAK, 1);
    assert!(!p.flying && p.contact.floor);
}

#[test]
fn closing_a_door_at_eye_level_moves_the_view_to_the_nearest_clear_side() {
    let mut w = stage(0);
    let mut p = Player::new(DVec3::new(5.5, 0.0, 5.08), Mode::Wander);
    tick(&w, &mut p, IDLE, 3);
    w.set(5, 0, 5, id::DOOR);
    w.set(5, 1, 5, with_meta(id::DOOR, 8));
    tick(&w, &mut p, IDLE, 1);
    assert!((p.eye().z - 5.425).abs() < 1e-8 && p.contact.floor);
    assert_eq!(p.last, p.pos, "camera must not interpolate through the door");
    assert_eq!(p.stride, 0.0);
}

#[test]
fn first_tick_jump_and_loss_of_support_while_sneaking() {
    let mut w = stage(0);
    w.set(5, 3, 5, id::MARBLE);
    let mut p = Player::new(DVec3::new(5.5, 4.0, 5.5), Mode::Wander);
    tick(&w, &mut p, JUMP, 1);
    assert!(p.vel.y > 8.0 && p.pos.y > 4.0);
    p.relocate(p.spawn);
    tick(&w, &mut p, SNEAK, 2);
    w.set(5, 3, 5, id::AIR);
    tick(&w, &mut p, SNEAK, 6);
    assert!(!p.contact.floor && p.pos.y < 4.0);
}

#[test]
fn flight_and_swimming_do_not_carry_a_ground_jump_into_midair() {
    let mut w = stage(0);
    let mut p = Player::new(DVec3::new(5.5, 0.0, 5.5), Mode::Shape);
    tick(&w, &mut p, IDLE, 3);
    p.flying = true;
    tick(&w, &mut p, JUMP, 2);
    p.flying = false;
    p.vel.y = 0.0;
    tick(&w, &mut p, JUMP, 1);
    assert!(p.vel.y < 0.0);

    p.relocate(DVec3::new(5.5, 0.22, 5.5));
    w.set(5, 0, 5, id::WATER);
    w.set(5, 1, 5, id::WATER);
    p.vel.y = 3.0;
    tick(&w, &mut p, JUMP, 1);
    assert!(p.eyes_in == Some(id::WATER) && p.vel.y < 4.0);
    tick(&w, &mut p, JUMP, 1);
    assert!(p.eye().y > 1.875 && p.eyes_in.is_none() && p.wading == Some(id::WATER));
    w.set(5, 0, 5, id::AIR);
    w.set(5, 1, 5, id::AIR);
    tick(&w, &mut p, IDLE, 40);
    assert!(p.contact.floor);
}
