use super::*;
use crate::physics::tests::stage;
use crate::player::{MAX_HEALTH, MAX_HUNGER};

fn holding(id: u16, count: u16, hunger: f32) -> Sim {
    let mut p = Player::new(DVec3::new(10.5, 0.0, 25.5), Mode::Wander);
    p.yaw = 0.0;
    p.pitch = 0.0;
    p.contact.floor = true;
    p.pack.slots[0] = Stack::new(id, count);
    p.hunger = hunger;
    let mut s = Sim::new(stage(0), p);
    s.rules.spawns = false;
    s
}

fn hold(s: &mut Sim, ticks: usize) {
    for _ in 0..ticks {
        // The game can check the secondary button many times per tick.
        for _ in 0..6 {
            s.interact();
        }
        s.step();
    }
}

#[test]
fn holding_eats_one_serving_at_a_time_until_the_row_is_full() {
    let mut s = holding(it::BRAMBLEBERRIES, 5, 14.0);
    s.interact();
    let bite = Stack::new(it::BRAMBLEBERRIES, 1);
    assert!(matches!(s.events.as_slice(), [Event::Ate(one)] if *one == bite));
    assert_eq!((s.player.holding().n, s.player.hunger), (4, 16.0));
    hold(&mut s, 10);
    assert_eq!(s.player.holding().n, 4);
    hold(&mut s, 80);
    assert_eq!((s.player.holding().n, s.player.hunger, s.player.saturation), (2, MAX_HUNGER, 0.75));
    assert_eq!(s.events.len(), 3);
    assert!(s.events.iter().all(|e| matches!(e, Event::Ate(one) if *one == bite)));
}

#[test]
fn last_bite_is_visible_and_reserve_survives_crossing() {
    let mut s = holding(it::ROAST_HAUNCH, 1, 8.0);
    s.player.health = 10.0;
    s.interact();
    assert_eq!(s.player.holding(), Stack::EMPTY);
    assert_eq!((s.player.health, s.player.hunger, s.player.saturation), (11.0, 16.0, 4.0));
    assert!(matches!(s.events.as_slice(), [Event::Ate(Stack { id: it::ROAST_HAUNCH, n: 1, .. })]));
    let mut next = s.crossing(1, Dimension::Aether).unwrap();
    next.interact();
    assert_eq!((next.player.health, next.player.hunger, next.player.saturation), (11.0, 16.0, 4.0));
    next.player.exhaust(4.5);
    assert_eq!((next.player.hunger, next.player.saturation), (15.5, 0.0));
}

#[test]
fn a_wound_does_not_allow_full_players_to_spam_healing_meals() {
    let mut s = holding(it::STEW, 3, 19.5);
    s.player.health = 4.0;
    for _ in 0..100 {
        s.interact();
    }
    assert_eq!((s.player.health, s.player.hunger, s.player.holding().n), (4.0, 19.5, 3));
    assert!(matches!(s.events.as_slice(), [Event::Say(_)]));
    assert_eq!(s.busy, 0.0);
    s.player.exhaust(0.5);
    s.events.clear();
    s.interact();
    assert_eq!((s.player.health, s.player.hunger, s.player.saturation), (8.0, 20.0, 6.0));
    assert!(matches!(s.events.as_slice(), [Event::Drank(Stack { id: it::STEW, n: 1, .. })]));
    hold(&mut s, 30);
    assert_eq!((s.player.health, s.player.holding().n), (8.0, 2));
}

#[test]
fn tonic_is_medicine_even_on_a_full_stomach_and_costs_one_per_drink() {
    let mut s = holding(it::TONIC, 4, MAX_HUNGER);
    s.player.health = 4.0;
    hold(&mut s, 20);
    assert_eq!((s.player.health, s.player.holding().n), (14.0, 3));
    hold(&mut s, 70);
    assert_eq!((s.player.health, s.player.holding().n), (MAX_HEALTH, 2));
    assert_eq!(s.events.len(), 2);
    assert!(s.events.iter().all(|e| matches!(e, Event::Drank(Stack { id: it::TONIC, n: 1, .. }))));
    s.player.exhaust(12.0);
    s.interact();
    assert_eq!((s.player.hunger, s.player.saturation, s.player.holding().n), (8.0, 0.0, 2));
}

#[test]
fn empty_stacks_shape_and_death_cannot_grant_a_serving() {
    let mut s = holding(it::TONIC, 0, 12.0);
    s.player.health = 3.0;
    s.interact();
    s.player.pack.slots[0] = Stack::new(it::TONIC, 1);
    s.player.mode = Mode::Shape;
    s.interact();
    s.player.mode = Mode::Wander;
    s.player.dead = true;
    s.interact();
    assert_eq!((s.player.health, s.player.hunger, s.player.holding().n), (3.0, 12.0, 1));
    assert!(s.events.is_empty());
}

#[test]
fn touching_machines_and_harvesting_take_priority_unless_sneaking() {
    let mut s = holding(it::BARLEY_LOAF, 2, 10.0);
    s.world.set(10, 1, 23, id::KILN);
    assert_eq!(s.interact(), Some((10, 1, 23)));
    s.busy = 0.0;
    s.world.set(10, 1, 23, id::BRAMBLEBERRY);
    s.interact();
    assert_eq!(s.player.pack.count(it::BRAMBLEBERRIES), 2);
    assert_eq!((s.player.hunger, s.player.holding().n), (10.0, 2));
    s.busy = 0.0;
    s.world.set(10, 1, 23, id::KILN);
    s.player.sneaking = true;
    assert_eq!(s.interact(), None);
    assert_eq!((s.player.hunger, s.player.holding().n), (16.0, 1));
}

#[test]
fn digging_charges_real_work_and_not_misses_or_extra_frame_time() {
    let mut s = holding(it::FLINT_PICK, 1, MAX_HUNGER);
    s.strike(0.1, true);
    assert_eq!(s.player.hunger, MAX_HUNGER);
    s.world.set(10, 1, 23, id::FELLSTONE);
    let seconds = item::break_time(id::FELLSTONE, &s.player.holding()).unwrap();
    s.strike(0.1, true);
    assert!(s.mining.is_some() && s.player.hunger < MAX_HUNGER);
    s.strike(10.0, false);
    let paid = MAX_HUNGER - s.player.hunger;
    assert!((paid - (0.02 * seconds + 0.01)).abs() < 0.00001);
    s.world.set(10, 1, 23, id::SUN_GRASS);
    s.strike(0.1, true);
    assert_eq!(s.world.get(10, 1, 23), id::AIR);
    assert_eq!(MAX_HUNGER - s.player.hunger, paid);
}

#[test]
fn tilling_costs_food_only_when_soil_changes() {
    let mut s = holding(it::FLINT_SICKLE, 1, MAX_HUNGER);
    s.world.set(10, 0, 23, id::LOAM);
    s.player.pitch = -0.5;
    s.interact();
    assert_eq!(s.world.get(10, 0, 23), id::TILLED);
    assert_eq!(s.player.hunger, MAX_HUNGER - 0.02);
    s.busy = 0.0;
    s.interact();
    assert_eq!(s.player.hunger, MAX_HUNGER - 0.02);
}

#[test]
fn only_actual_attacks_and_loosed_arrows_spend_the_reserve() {
    let mut s = holding(it::BOW, 1, MAX_HUNGER);
    s.player.saturation = 1.0;
    s.loose(1.0);
    s.give(Stack::new(it::ARROW, 1));
    s.loose(0.1);
    assert_eq!(s.player.saturation, 1.0);
    s.loose(1.0);
    assert_eq!(s.player.saturation, 0.96);
    s.player.pitch = -0.3;
    s.creatures.push(Creature::new(Kind::Mossback, DVec3::new(10.5, 0.0, 23.5), 14));
    s.strike(0.01, true);
    s.strike(0.01, false);
    assert!(s.events.iter().any(|e| matches!(e, Event::Wounded { .. })));
    assert!((s.player.saturation - 0.91).abs() < 0.00001);
    assert_eq!(s.player.hunger, MAX_HUNGER);
}
