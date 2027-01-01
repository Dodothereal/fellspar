//! Checkpoints and combat regression cases for the Ironworks.

use super::*;
use crate::{player::Intent, save::Vault};

mod wander;

const SEED: u64 = 2026;

fn tick(s: &mut Sim, input: Intent) {
    // Match the client's 120 Hz movement and 20 Hz simulation clocks.
    for _ in 0..6 {
        if let Some(drop) = s.player.travel(&s.world, input, DT / 6.0) {
            s.landed(drop);
        }
    }
    s.step();
}

fn face(s: &mut Sim, at: DVec3) {
    let d = at - s.player.eye();
    s.player.yaw = d.x.atan2(-d.z) as f32;
    s.player.pitch = d.y.atan2(d.x.hypot(d.z)) as f32;
}

fn press(s: &mut Sim, p: Pos) -> Option<Pos> {
    while s.busy > 0.0 {
        tick(s, Intent::default());
    }
    face(s, middle(p) + DVec3::Y * 0.5);
    assert_eq!(s.target().map(|h| h.block), Some(p.into()));
    s.interact()
}

fn checkpoint(s: &mut Sim, name: &str) -> Sim {
    let path = std::env::temp_dir().join(format!("fellspar-siege-{name}-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let v = Vault::open(&path).unwrap().other(s.dimension()).unwrap();
    v.save("Ironworks", SEED, s).unwrap();
    let mut back = Vault::restore(Vault::header(&path).unwrap());
    drop(v);
    std::fs::remove_dir_all(path).unwrap();
    back.rules = s.rules;
    back
}

fn intermission(round: u8) -> Sim {
    let home = middle((0, 0, 0));
    let player = Player::new(home + DVec3::X * 12.0, Mode::Wander);
    let mut s = Sim::new(crate::physics::tests::stage(1), player);
    s.rules.spawns = false;
    s.siege = Some(Siege { round, wait: 1, ..Siege::new(home, false) });
    s
}

#[test]
fn narrow_gates_can_leave_the_only_wide_entrance_for_the_shardback() {
    let mut s = intermission(2);
    let b = s.siege.unwrap();
    // Two one-block slots and a single wide one, originally marked for
    // the first Thornling. A greedy assignment would cancel this wave.
    for scale in [1.0, 0.62, 0.31] {
        for i in 0..GATES.len() {
            let at = b.gate(i, scale).floor().as_ivec3();
            if scale == 1.0 && i == 2 {
                continue;
            }
            let wall = i32::from(scale == 1.0 && (i == 5 || i == 7));
            s.world.set(at.x + wall, at.y, at.z, id::GLASS);
        }
    }
    // With only two free gates the attempt must fail atomically. Clear
    // the obstruction, then retry with all three entrances available.
    let at = b.gate(2, 1.0).floor().as_ivec3();
    s.world.set(at.x, at.y, at.z, id::GLASS);
    s.advance_courts();
    no_attempt(&s);
    assert_eq!(s.world.get(at.x, at.y, at.z), id::GLASS);
    s.world.set(at.x, at.y, at.z, id::AIR);
    s.siege = Some(b);
    s.advance_courts();
    assert_eq!(s.raiders().count(), 3);
    let wide = s.raiders().find(|c| c.kind == Kind::Shardback).unwrap();
    assert_eq!(wide.pos, b.gate(2, 1.0));
    for c in s.raiders() {
        assert!(!c.kind.traits().body.stuck(&s.world, c.pos));
        assert_eq!(s.raiders().filter(|other| other.pos == c.pos).count(), 1);
    }
}

#[test]
fn kilnheart_waits_until_the_player_is_clear_of_the_whole_grate() {
    let mut s = intermission(4);
    let home = s.siege.unwrap().home;
    // Outside a centre-distance check but still within the corner of
    // Kilnheart's square footprint.
    s.player.relocate(home + DVec3::new(2.1, 0.0, 2.1));
    s.advance_courts();
    assert!(s.keeper().is_none());
    assert!(matches!(s.events.last(), Some(Event::Say(_))));
    s.player.yaw = 0.0;
    for _ in 0..20 {
        tick(&mut s, Intent { strafe: 1.0, ..Default::default() });
    }
    assert_eq!(s.keeper().unwrap().kind, Kind::Kilnheart);
    assert_eq!(s.siege.unwrap().wait, 0);
    s.travel_to((60, 0, 0));
    s.advance_courts();
    no_attempt(&s);
}

fn launched_wave() -> Sim {
    let mut s = intermission(2);
    for _ in 0..40 {
        tick(&mut s, Intent::default());
        if s.creatures.iter().any(|c| c.volley == Some(Kind::Kilnheart)) {
            assert_eq!(s.raiders().count(), 3);
            return s;
        }
    }
    panic!("Thornlings never fired");
}

fn no_attempt(s: &Sim) {
    assert!(s.siege.is_none() && s.keeper().is_none() && s.raiders().next().is_none());
    assert!(s.creatures.iter().all(|c| c.volley.is_none() && c.item.id != id::KILN_CREST));
    assert_eq!(s.player.journal.wins(Ruin::Ironworks), 0);
    assert_eq!(s.player.journal.siege_best, None);
}

#[test]
fn withdrawal_clears_the_wave_and_its_shots_even_if_the_arena_unloaded() {
    let mut s = launched_wave();
    // An ordinary roaming hunter and a loose barb do not belong to the bell.
    for k in [Kind::Gloam, Kind::Barb] {
        s.creatures.push(Creature::new(k, DVec3::X * 5.0, 7));
    }
    s.travel_to((60, 0, 0));
    s.world.columns.clear();
    s.advance_courts();
    no_attempt(&s);
    assert_eq!(s.creatures.iter().map(|c| c.kind).collect::<Vec<_>>(), [Kind::Gloam, Kind::Barb]);
    assert!(matches!(s.events.last(), Some(Event::Say(_))));
    // The bell also explains a withdrawal during the last countdown,
    // before there is a bound keeper to report it.
    let mut s = intermission(4);
    s.travel_to((60, 0, 0));
    s.advance_courts();
    no_attempt(&s);
    assert!(matches!(s.events.last(), Some(Event::Say(_))));
}

#[test]
fn a_lethal_wave_ends_before_the_death_screen_and_cannot_resume_on_disk() {
    let mut s = launched_wave();
    s.player.pack.add(Stack::new(it::IRON_BLADE, 1));
    for _ in 0..600 {
        tick(&mut s, Intent::default());
        if s.player.dead {
            break;
        }
    }
    assert!(s.player.dead);
    assert!(s.events.iter().any(|e| matches!(e, Event::Died)));
    no_attempt(&s);
    s.fall_apart();
    let back = checkpoint(&mut s, "death");
    no_attempt(&back);
    assert!(!back.player.dead && back.check_landing);
    assert_eq!(back.lost_pack().unwrap().item.id, it::IRON_BLADE);
}

#[test]
fn portals_and_checkpoints_keep_the_exact_wave_and_flying_barbs() {
    let mut s = launched_wave();
    let direct = checkpoint(&mut s, "wave");
    let mut away = s.crossing(SEED, Dimension::Aether).unwrap();
    no_attempt(&away);
    away.landing = false;
    for _ in 0..60 {
        away.step();
    }
    let away = checkpoint(&mut away, "away");
    no_attempt(&away);
    let returned = away.crossing(SEED, Dimension::Surface).unwrap();
    for mut back in [direct, returned] {
        assert_eq!(back.tick, s.tick);
        assert_eq!(back.raiders().count(), 3);
        assert_eq!(serde_json::to_value(back.siege).unwrap(), serde_json::to_value(s.siege).unwrap());
        assert_eq!(back.creatures.len(), s.creatures.len());
        for (c, a) in back.creatures.iter().zip(&s.creatures) {
            assert_eq!(
                (c.kind, c.raider, c.volley, c.health, c.cooldown, c.seed),
                (a.kind, a.raider, a.volley, a.health, a.cooldown, a.seed)
            );
            assert!(c.pos.distance(a.pos) < 1e-10 && c.vel.distance(a.vel) < 1e-10);
        }
        back.world = crate::physics::tests::stage(1);
        back.check_landing = false;
        tick(&mut back, Intent::default());
        assert_eq!(back.siege.unwrap().ticks, s.siege.unwrap().ticks + 1);
        assert_eq!(back.raiders().count(), 3);
    }
}

#[test]
fn the_last_countdown_tick_waits_for_every_gate_to_stream_in() {
    let mut s = intermission(3);
    let mut back = checkpoint(&mut s, "wait");
    let west = ColPos::new(-1, 0);
    let mut column = s.world.columns.remove(&west).unwrap();
    let light = column.light.take();
    back.world = s.world;
    for _ in 0..40 {
        back.step();
    }
    back.world.columns.insert(west, column);
    for _ in 0..40 {
        back.step();
    }
    let b = back.siege.unwrap();
    assert_eq!((b.round, b.wait, b.ticks), (3, 1, 0));
    assert!(back.raiders().next().is_none());
    back.world.columns.get_mut(&west).unwrap().light = light;
    back.step();
    assert_eq!(back.siege.unwrap().ticks, 1);
    assert_eq!(back.raiders().count(), 4);
    for ((gate, kind), c) in b.gates().zip(back.raiders()) {
        assert_eq!((gate, kind), (c.last, c.kind));
    }
}

#[test]
fn active_guard_and_barb_time_matches_the_siege_clock_while_columns_load() {
    let mut s = launched_wave();
    let before = s.siege.unwrap().ticks;
    let actors = |s: &Sim| s.creatures.iter().map(|c| (c.kind, c.pos, c.age, c.cooldown)).collect::<Vec<_>>();
    let frozen = actors(&s);
    let far = ColPos::new(-1, -1);
    let light = s.world.columns.get_mut(&far).unwrap().light.take();
    s.step();
    assert_eq!(s.siege.unwrap().ticks, before);
    assert_eq!(actors(&s), frozen);
    s.player.pack.add(Stack::new(it::BOW, 1));
    s.player.pack.add(Stack::new(it::ARROW, 2));
    s.loose(1.0);
    assert_eq!(s.player.pack.count(it::ARROW), 2);
    assert_eq!(s.player.holding().wear, 0);
    s.world.columns.get_mut(&far).unwrap().light = light;
    s.step();
    assert_eq!(s.siege.unwrap().ticks, before + 1);
    assert_ne!(actors(&s), frozen);
}

#[test]
fn the_keepers_attack_and_the_players_blade_resume_together() {
    let mut s = intermission(4);
    s.player.relocate(s.siege.unwrap().home + DVec3::X * 5.0);
    s.player.pack.add(Stack::new(it::IRON_BLADE, 1));
    for _ in 0..28 {
        tick(&mut s, Intent::default());
    }
    let duel = |sim: &Sim| {
        let c = sim.keeper().unwrap();
        let d = c.vigil.as_ref().unwrap();
        (d.beat, d.attack, d.fraction(0.0), c.health)
    };
    let before = duel(&s);
    assert_eq!(before.0, crate::creature::vigil::Beat::Tell);
    let mut back = checkpoint(&mut s, "duel");
    back.world = s.world;
    let far = ColPos::new(-1, -1);
    let light = back.world.columns.get_mut(&far).unwrap().light.take();
    let target = back.keeper().unwrap().pos + DVec3::Y * 2.0;
    face(&mut back, target);
    assert!(back.target_creature().is_some());
    back.strike(0.01, true);
    for _ in 0..40 {
        back.step();
    }
    assert_eq!(duel(&back), before);
    assert_eq!(back.siege.unwrap().ticks, 28);
    assert_eq!(back.player.holding().wear, 0);
    back.world.columns.get_mut(&far).unwrap().light = light;
    back.strike(0.01, true);
    back.step();
    assert_eq!(back.player.holding().wear, 1);
    assert!(duel(&back).3 < before.3 && duel(&back).2 > before.2);
}

#[test]
fn a_fallen_wave_cannot_lock_the_next_one_or_award_free_drops() {
    let mut s = intermission(1);
    s.advance_courts();
    assert_eq!(s.raiders().count(), 2);
    for c in &s.creatures {
        let p = c.pos.floor().as_ivec3();
        for x in p.x - 1..=p.x + 1 {
            for z in p.z - 1..=p.z + 1 {
                for y in -7..0 {
                    s.world.set(x, y, z, id::AIR);
                }
            }
        }
    }
    s.creatures.push(Creature::new(Kind::Cinderhound, DVec3::X * 20.0, 7));
    for _ in 0..35 {
        s.step();
    }
    assert_eq!(s.siege.unwrap().round, 2);
    assert_eq!(s.raiders().count(), 0);
    assert_eq!(s.creatures.len(), 1);
    assert_eq!(s.creatures[0].kind, Kind::Cinderhound);
    assert!(!s.events.iter().any(|e| matches!(e, Event::Slain { .. })));
}
