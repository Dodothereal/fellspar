use super::*;
use crate::block::id;
use crate::physics::tests::stage;
use crate::player::Intent;
use crate::sim::DT;
use glam::DVec3;

const MOVE: f64 = 1.0 / 120.0;

fn wanderer() -> Player {
    let mut p = Player::new(DVec3::new(10.5, 0.0, 25.5), Mode::Wander);
    p.yaw = 0.0;
    p.contact.floor = true;
    p
}

fn wait(p: &mut Player, ticks: usize) {
    for _ in 0..ticks {
        assert!(!p.endure(DT as f32));
    }
}

fn reload(p: &Player) -> Player {
    let mut loaded: Player = serde_json::from_slice(&serde_json::to_vec(p).unwrap()).unwrap();
    loaded.wake();
    loaded
}

#[test]
fn travel_costs_distance_and_sprinting_stops_at_two_marks() {
    let mut w = stage(0);
    let run = Intent { forward: 1.0, sprint: true, ..Default::default() };
    for sprint in [false, true] {
        let mut p = wanderer();
        for _ in 0..360 {
            p.travel(&w, Intent { sprint, ..run }, MOVE);
        }
        let metres = p.pos.distance(p.spawn) as f32;
        let rate = if sprint { 0.009 } else { 0.002 };
        assert!(metres > 12.0);
        assert!((MAX_HUNGER - p.hunger - metres * rate).abs() < 0.001);
    }
    let mut p = wanderer();
    p.hunger = 4.001;
    for _ in 0..120 {
        p.travel(&w, run, MOVE);
    }
    assert!(!p.sprinting && p.vel.z.abs() < 4.41);
    assert!(p.pos.distance(p.spawn) > 4.0);
    p.pack.slots[0] = Stack::new(it::BRAMBLEBERRIES, 1);
    assert!(p.eat().is_some());
    p.travel(&w, run, MOVE);
    assert!(p.sprinting);

    w.set(10, 0, 18, id::MARBLE);
    w.set(10, 1, 18, id::MARBLE);
    for _ in 0..120 {
        p.travel(&w, run, MOVE);
    }
    assert!(p.contact.wall);
    let before = (p.hunger, p.saturation);
    for _ in 0..240 {
        p.travel(&w, run, MOVE);
    }
    wait(&mut p, 20 * 60);
    assert_eq!((p.hunger, p.saturation), before);
}

#[test]
fn repeated_jump_attempts_under_a_flush_ceiling_are_free() {
    let mut w = stage(0);
    let slab = crate::block::reg().slab_of(id::RUBBLE).unwrap();
    w.set(10, 1, 25, crate::block::with_meta(slab, 1));
    let mut p = wanderer();
    let jump = Intent { jump: true, ..Default::default() };
    for _ in 0..120 {
        p.travel(&w, jump, MOVE);
    }
    assert!(p.contact.floor && p.contact.ceiling);
    assert_eq!(p.pos, p.spawn);
    assert_eq!(p.hunger, MAX_HUNGER);
}

#[test]
fn one_charge_per_takeoff_and_upward_travel_in_water_or_on_ladders() {
    let mut w = stage(0);
    let jump = Intent { jump: true, ..Default::default() };
    let mut p = wanderer();
    for _ in 0..50 {
        p.travel(&w, jump, MOVE);
    }
    assert!(p.pos.y > 0.0);
    assert_eq!(p.hunger, MAX_HUNGER - 0.025);
    for block in [id::WATER, id::LADDER] {
        let mut p = wanderer();
        for y in 0..4 {
            w.set(10, y, 25, block);
        }
        for _ in 0..45 {
            p.travel(&w, jump, MOVE);
        }
        assert!(p.pos.y > 0.5);
        assert!((MAX_HUNGER - p.hunger - p.pos.y as f32 * 0.008).abs() < 0.0001);
    }
}

#[test]
fn each_food_delivers_its_listed_effect_and_cooking_extends_the_reserve() {
    for id in item::catalogue() {
        let Use::Food { hunger, heal } = item::item(id).does else { continue };
        let mut p = wanderer();
        p.health = 1.0;
        p.hunger = 0.0;
        p.pack.slots[0] = Stack::new(id, 1);
        assert_eq!(p.eat(), Some(Stack::new(id, 1)));
        assert_eq!((p.hunger, p.health), (hunger, 1.0 + heal));
        assert_eq!(p.eat(), None);
        assert_eq!(p.saturation, item::saturation(id));
        if id != it::TONIC {
            assert!(p.saturation > 0.0);
        }
        if let Some((cooked, _)) = crate::recipe::smelt(id) {
            assert!(item::saturation(cooked) > p.saturation);
        }
    }
}

#[test]
fn recovery_requires_time_while_injured_and_spends_food_for_actual_health() {
    let mut p = wanderer();
    wait(&mut p, 1200);
    assert_eq!(p.hunger, MAX_HUNGER);
    assert!(p.harm(2.5, false));
    wait(&mut p, 59);
    assert_eq!(p.health, 17.5);
    wait(&mut p, 1);
    assert_eq!((p.health, p.hunger), (18.5, 19.5));
    p.saturation = 0.625;
    wait(&mut p, 39);
    assert_eq!(p.health, 18.5);
    wait(&mut p, 1);
    assert_eq!((p.health, p.hunger, p.saturation), (19.5, 19.5, 0.125));
    wait(&mut p, 40);
    assert_eq!((p.health, p.hunger, p.saturation), (20.0, 19.375, 0.0));

    p.health = 10.0;
    p.hunger = 15.0;
    wait(&mut p, 600);
    assert_eq!((p.health, p.hunger), (10.0, 15.0));
    p.pack.slots[0] = Stack::new(it::BARLEY_LOAF, 1);
    p.eat().unwrap();
    wait(&mut p, 39);
    assert_eq!(p.health, 10.0);
}

#[test]
fn starvation_survives_reload_stops_at_one_and_resets_after_eating() {
    let mut p = wanderer();
    p.health = 2.5;
    p.gear[0] = Stack::new(it::IRON_HOOD, 1);
    wait(&mut p, 55);
    p.exhaust(MAX_HUNGER);
    wait(&mut p, 159);
    let mut p = reload(&p);
    assert!(p.endure(DT as f32));
    assert_eq!(p.health, 1.5);
    wait(&mut p, 150);
    p.pack.slots[0] = Stack::new(it::BRAMBLEBERRIES, 1);
    p.eat().unwrap();
    p.exhaust(4.0);
    wait(&mut p, 159);
    assert!(p.endure(DT as f32));
    wait(&mut p, 400);
    assert_eq!((p.health, p.dead, p.gear[0].wear), (1.0, false, 0));
}

#[test]
fn old_fractional_food_and_new_reserves_round_trip_without_inventory_changes() {
    let mut p = wanderer();
    p.pack.slots[3] = Stack { id: it::COPPER_PICK, n: 1, wear: 42 };
    p.held = 3;
    let mut old = serde_json::to_value(&p).unwrap();
    let obj = old.as_object_mut().unwrap();
    for k in ["hunger", "saturation", "starving"] {
        obj.remove(k);
    }
    obj.insert("vigor".into(), 7.25.into());
    let mut loaded: Player = serde_json::from_value(old).unwrap();
    loaded.wake();
    assert_eq!((loaded.hunger, loaded.saturation), (7.25, 0.0));
    assert_eq!(loaded.holding(), p.holding());
    loaded.saturation = 2.5;
    let mut fresh = reload(&loaded);
    fresh.exhaust(3.0);
    assert_eq!((fresh.hunger, fresh.saturation), (6.75, 0.0));
    assert_eq!(fresh.pack, p.pack);
    assert!(serde_json::to_value(&fresh).unwrap().get("vigor").is_none());
}

#[test]
fn direct_hunger_penalties_cannot_leave_a_reserve_at_zero() {
    let mut p = wanderer();
    p.hunger = 3.0;
    p.saturation = 1.0;
    p.relocate(p.spawn);
    p.hunger -= 3.0;
    wait(&mut p, 1);
    assert_eq!(p.saturation, 0.0);
    assert_eq!(p.saturation, reload(&p).saturation);
    p.hunger = 22.0;
    p.saturation = 18.0;
    let p = reload(&p);
    assert_eq!((p.hunger, p.saturation), (MAX_HUNGER, MAX_SATURATION));
}

#[test]
fn respawn_and_shape_clear_survival_timers_and_reserves() {
    let mut p = wanderer();
    p.hunger = 0.0;
    wait(&mut p, 159);
    assert!(p.harm(MAX_HEALTH, false));
    let mut p = reload(&p);
    assert_eq!((p.health, p.hunger, p.starving), (MAX_HEALTH, 14.0, 0.0));
    p.saturation = 2.0;
    p.hunger = 3.0;
    p.mode = Mode::Shape;
    let run = Intent { jump: true, forward: 1.0, sprint: true, ..Default::default() };
    p.travel(&stage(0), run, MOVE);
    assert!(p.sprinting);
    assert_eq!((p.hunger, p.saturation), (3.0, 2.0));
    wait(&mut p, 1);
    assert_eq!((p.hunger, p.saturation, p.starving), (MAX_HUNGER, 0.0, 0.0));
}
