use super::*;
use crate::physics::tests::stage;

// Place the actual sockets across x = 0. The bell and first two controls
// are in the eastern column while the western column streams in.
fn split(kind: Ruin) -> (Sim, Site, ColPos) {
    let site = Site { kind, x: 0, y: 0, z: 12, hash: 0 };
    let mut world = stage(1);
    for (i, (x, y, z)) in site.keys().enumerate() {
        world.set(x, y, z, kind.instrument(i)).unwrap();
    }
    let player = Player::new(middle(site.project((0, 0, -6))), Mode::Wander);
    (Sim::new(world, player), site, ColPos::new(-1, 0))
}

#[test]
fn saved_climb_waits_for_the_neighbour_and_counts_only_playable_ticks() {
    let (mut original, site, west) = split(Ruin::LanternAscent);
    original.start_trial(site);
    original.play_key(site, 0);
    for _ in 0..17 { original.advance_courts(); }

    // The realm is restored before the lighting jobs finish.
    let saved = serde_json::to_vec(&Realm::snapshot(&original, false)).unwrap();
    let realm: Realm = serde_json::from_slice(&saved).unwrap();
    let mut sim = realm.resume(1, original.player);
    sim.world.columns = original.world.columns;
    let light = sim.world.columns.get_mut(&west).unwrap().light.take().unwrap();
    let next = site.keys().nth(1).unwrap();
    assert!(sim.world.ready(next.0, next.2));

    sim.play_key(site, 1);
    assert_eq!(sim.trial.as_ref().unwrap().progress, 1);
    assert_eq!(sim.world.get(next.0, next.1, next.2), id::NOTE_AMBER);
    sim.start_trial(site);
    for _ in 0..600 { sim.advance_courts(); }
    assert!(matches!(sim.events.as_slice(), [Event::Say(LOADING), Event::Say(LOADING)]));
    let trial = sim.trial.as_ref().unwrap();
    assert_eq!(trial.next_lamp(), Some(next));
    assert_eq!(trial.ticks, 17);
    assert_eq!(sim.player.journal.climb_best, None);

    sim.world.columns.get_mut(&west).unwrap().light = Some(light);
    for i in 1..6 {
        sim.advance_courts();
        sim.play_key(site, i);
    }
    assert!(sim.trial.is_none());
    assert!(site.keys().all(|(x, y, z)| sim.world.get(x, y, z) == id::NOTE_GREEN));
    assert_eq!(sim.player.journal.climb_best, Some(22));
    assert_eq!(sim.player.journal.wins(site.kind), 1);
    assert_eq!(sim.player.pack.count(it::DOWN), 8);
}

#[test]
fn an_absent_column_pauses_songwell_without_skipping_the_first_note() {
    let (mut sim, site, west) = split(Ruin::Songwell);
    sim.start_trial(site);
    for _ in 1..FIRST_NOTE { sim.advance_courts(); }
    let column = sim.world.columns.remove(&west).unwrap();
    sim.events.clear();
    for _ in 0..200 { sim.advance_courts(); }
    let trial = sim.trial.as_ref().unwrap();
    assert!(trial.listening());
    assert_eq!(trial.ticks, FIRST_NOTE - 1);
    assert!(sim.events.is_empty());

    let first = trial.notes()[0] as usize;
    sim.world.columns.insert(west, column);
    sim.advance_courts();
    assert_eq!(sim.trial.as_ref().unwrap().playing(), Some(first));
    assert!(matches!(sim.events.as_slice(), [Event::Chime { at, .. }] if Some(*at) == site.keys().nth(first)));
}

#[test]
fn a_broken_star_is_only_confirmed_once_all_columns_are_ready() {
    let (mut sim, site, west) = split(Ruin::StarLoom);
    sim.start_trial(site);
    sim.play_key(site, 1);
    let before = sim.trial.as_ref().unwrap().lights;
    // The modified socket comes before the unready one in traversal order.
    let (x, y, z) = site.keys().next().unwrap();
    sim.world.set(x, y, z, id::GLASS).unwrap();
    let column = sim.world.columns.remove(&west).unwrap();
    sim.play_key(site, 1);
    let trial = sim.trial.as_ref().unwrap();
    assert_eq!((trial.progress, trial.lights), (1, before));
    assert_eq!(sim.world.get(x, y, z), id::GLASS);

    sim.world.columns.insert(west, column);
    sim.play_key(site, 1);
    assert!(sim.trial.is_none());
    assert_eq!(sim.world.get(x, y, z), id::GLASS);
    assert!(!sim.player.journal.cleared(site.kind));
}

#[test]
fn loading_blocks_a_new_trial_but_does_not_prevent_withdrawal() {
    let (mut sim, site, west) = split(Ruin::LanternAscent);
    let column = sim.world.columns.remove(&west).unwrap();
    sim.start_trial(site);
    assert!(sim.trial.is_none());
    assert!(matches!(sim.events.as_slice(), [Event::Say(LOADING)]));

    sim.world.columns.insert(west, column);
    sim.start_trial(site);
    assert!(sim.trial.is_some());
    sim.world.columns.remove(&west);
    sim.player.pos.x += 26.0;
    sim.advance_courts();
    assert!(sim.trial.is_none());
}
