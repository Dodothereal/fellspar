use super::*;
use crate::{creature::vigil::Attack, save::Vault};

/// Keep the test arena flat after a real disk checkpoint, exactly as if
/// these same columns had just streamed in from the world.
fn checkpoint(s: &mut Sim, tag: &str) -> Sim {
    let path = std::env::temp_dir().join(format!("fellspar-duel-{}-{}", tag, std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let v = Vault::open(&path).unwrap();
    v.other(s.dimension()).unwrap().save("The court", 1, s).unwrap();
    let mut back = Vault::restore(Vault::header(&path).unwrap());
    drop(v);
    std::fs::remove_dir_all(path).unwrap();
    if back.dimension() == Dimension::Surface {
        back.world = stage(1);
    }
    back.rules.spawns = false;
    back.rules.weather = false;
    back
}

fn start(s: &mut Sim, ruin: Ruin) {
    for &r in &Ruin::COURTS[..6] {
        if r != ruin {
            s.player.journal.complete(r, false);
        }
    }
    s.raise_keeper(ruin.keeper().unwrap(), DVec3::new(0.5, 0.0, 0.5), false);
    assert!(s.keeper().is_some());
}

#[test]
fn every_keeper_can_hurt_an_exposed_wander_archer_at_gallery_height() {
    for ruin in Ruin::ADVENTURES.into_iter().filter(|r| r.keeper().is_some()) {
        for (x, height) in [(7, 4), (13, 6), (18, 9)] {
            let mut s = flat();
            for y in 0..height {
                s.world.set(x, y, 0, id::FELLSTONE);
            }
            s.player.relocate(DVec3::new(x as f64 + 0.5, height as f64, 0.5));
            start(&mut s, ruin);
            let mut told = 0;
            for _ in 0..75 {
                s.step();
                let d = s.keeper().unwrap().vigil.as_ref().unwrap();
                if d.beat == Beat::Tell && d.attack == Attack::Bellfire {
                    assert!(d.evade(s.player.pos).is_some());
                    assert!(d.evade(s.player.pos.with_y(0.0)).is_none());
                    told += 1;
                }
                if s.player.health < MAX_HEALTH {
                    break;
                }
            }
            assert!(told >= 18, "{ruin:?} at {height} short warning");
            assert!(s.player.health < MAX_HEALTH, "{ruin:?} at {height}");
        }
    }
}

#[test]
fn a_locked_gallery_attack_can_be_dodged_or_blocked() {
    for tactic in 0..3 {
        let mut s = flat();
        s.player.relocate(DVec3::new(11.5, 6.0, 0.5));
        start(&mut s, Ruin::StarfallPalace);
        for _ in 0..30 {
            s.step();
        }
        let d = s.keeper().unwrap().vigil.as_ref().unwrap();
        assert_eq!((d.attack, d.beat), (Attack::Bellfire, Beat::Tell));
        match tactic {
            0 => s.player.pos.z += 3.0,
            1 => s.player.pos.y = 0.0,
            _ => {
                for y in 0..10 {
                    s.world.set(10, y, 0, id::GLASS);
                }
            }
        }
        for _ in 0..38 {
            s.step();
        }
        assert_eq!(s.player.health, MAX_HEALTH, "tactic {tactic}");
    }
}

#[test]
fn starfall_reaches_over_a_low_parapet_but_respects_full_cover() {
    for height in [1, 2] {
        let (mut s, site) = court(Ruin::StarfallPalace);
        for &r in &Ruin::COURTS[..6] {
            s.player.journal.complete(r, false);
        }
        click(&mut s, site.bell().unwrap());
        s.player.relocate(middle(site.project((17, 0, 0))));
        for y in 0..height {
            let (x, y, z) = site.project((16, y, 0));
            s.world.set(x, y, z, id::FELLSTONE);
        }
        let mut warned = false;
        for _ in 0..62 {
            s.step();
            let d = s.keeper().unwrap().vigil.as_ref().unwrap();
            if d.beat == Beat::Tell {
                assert_eq!(d.attack, Attack::Starfall);
                warned |= d.evade(s.player.pos) == Some("Dodge");
            }
        }
        assert!(warned);
        assert_eq!(s.player.health < MAX_HEALTH, height == 1, "parapet height {height}");
    }
}

#[test]
fn locked_volleys_reach_a_two_block_perch_and_the_far_edge_of_the_court() {
    for (ruin, attack) in [(Ruin::BriarRing, Attack::Quills), (Ruin::MirrorCloister, Attack::Shards)] {
        // Even a level shot falls short at the edge without drag compensation.
        for (x, height, dodge) in [(22, 2, false), (22, 2, true), (25, 0, false)] {
            let mut s = flat();
            for y in 0..height {
                for z in 0..=2 {
                    s.world.set(x, y, z, id::FELLSTONE);
                }
            }
            s.player.relocate(middle((x, height, 0)));
            start(&mut s, ruin);
            let mut warned = false;
            let mut fired = false;
            for _ in 0..85 {
                s.step();
                let d = s.keeper().unwrap().vigil.as_ref().unwrap();
                if d.beat == Beat::Tell && !warned {
                    assert_eq!(d.attack, attack);
                    assert_eq!(d.evade(s.player.pos), Some("Dodge"));
                    warned = true;
                    if dodge {
                        let clear = s.player.pos + DVec3::Z * 2.0;
                        assert_eq!(d.evade(clear), None);
                        s.player.pos = clear;
                    }
                }
                fired |= s.creatures.iter().any(|c| c.volley == ruin.keeper());
            }
            assert!(warned && fired);
            assert_eq!(s.player.health < MAX_HEALTH, !dodge, "{ruin:?} at {x}, dodge {dodge}");
        }
    }
}

#[test]
fn a_released_volley_survives_disk_and_dimension_round_trips() {
    let mut s = flat();
    s.player.relocate(DVec3::new(0.5, 0.0, 9.5));
    start(&mut s, Ruin::MirrorCloister);
    for _ in 0..60 {
        s.step();
        if s.creatures.iter().any(|c| c.volley.is_some()) {
            break;
        }
    }
    let missiles = |s: &Sim| {
        s.creatures
            .iter()
            .filter(|c| c.volley.is_some())
            .map(|c| (c.volley, c.pos, c.vel, c.age))
            .collect::<Vec<_>>()
    };
    assert!(missiles(&s).len() >= 3);
    let mut back = checkpoint(&mut s, "volley");
    let mut away = s.crossing(1, Dimension::Aether).unwrap();
    away.landing = false;
    let mut returned = checkpoint(&mut away, "away").crossing(1, Dimension::Surface).unwrap();
    returned.world = stage(1);
    returned.rules.spawns = false;
    returned.rules.weather = false;
    for _ in 0..25 {
        let shots = missiles(&s);
        for copy in [&back, &returned] {
            let saved = missiles(copy);
            assert_eq!(shots.len(), saved.len());
            for ((owner, pos, vel, age), (kind, point, motion, time)) in shots.iter().copied().zip(saved) {
                // A JSON round trip may change a coordinate by one ulp.
                assert_eq!((owner, age), (kind, time));
                assert!(pos.distance(point) < 1e-10 && vel.distance(motion) < 1e-10);
            }
        }
        for sim in [&mut s, &mut back, &mut returned] {
            sim.step();
        }
        assert_eq!(s.player.health, back.player.health);
        assert_eq!(s.player.health, returned.player.health);
    }
    assert!(s.player.health < MAX_HEALTH);
}

#[test]
fn death_ends_the_attempt_before_respawn_or_a_death_screen_save() {
    for ruin in [Ruin::MirrorCloister, Ruin::StarfallPalace, Ruin::LanternAscent] {
        let mut s = if ruin.keeper().is_some() {
            let mut s = flat();
            s.player.relocate(DVec3::new(0.5, 0.0, 8.5));
            start(&mut s, ruin);
            s.wound(0, 7.0, DVec3::ZERO, s.player.pos);
            s
        } else {
            let (mut s, site) = court(ruin);
            click(&mut s, site.bell().unwrap());
            assert!(s.trial.is_some());
            s
        };
        s.player.spawn = s.player.pos;
        s.player.pack.slots[2] = Stack::new(it::IRON_BLADE, 1);
        s.player.health = 0.25;
        if ruin.keeper().is_some() {
            for _ in 0..230 {
                s.step();
                if s.player.dead {
                    break;
                }
            }
        } else {
            s.landed(20.0);
        }
        assert!(s.player.dead, "{ruin:?}");
        let ended = |s: &Sim| {
            assert!(s.keeper().is_none() && s.trial.is_none());
            assert!(!s.creatures.iter().any(|c| c.volley.is_some()));
            assert!(!s.player.journal.cleared(ruin));
        };
        ended(&s);
        s.fall_apart();
        let back = checkpoint(&mut s, "death");
        s.player.revive();
        for saved in [&s, &back] {
            ended(saved);
            assert!(!saved.player.dead);
            assert!(saved.creatures.iter().any(|c| c.lost && c.item.id == it::IRON_BLADE));
        }
    }
}

/// Use only ordinary Wander input once the bell rings. In particular every
/// blow goes through picking, reach, cooldown, collision and durability.
#[test]
fn the_whole_chain_is_beatable_on_foot_with_craftable_gear() {
    let mut journal = Journal::default();
    for ruin in Ruin::ADVENTURES.into_iter().filter(|r| r.keeper().is_some() && *r != Ruin::Ironworks) {
        let kind = ruin.keeper().unwrap();
        let (mut s, site) = court(ruin);
        s.player.journal = journal;
        let major = kind.sovereign();
        let gear = if major {
            [it::STARSTEEL_HOOD, it::STARSTEEL_COAT, it::STARSTEEL_BOOTS]
        } else {
            [it::IRON_HOOD, it::IRON_COAT, it::IRON_BOOTS]
        };
        s.player.gear = gear.map(|id| Stack::new(id, 1));
        let blade = match kind {
            Kind::Moonwake => it::SOLAR_LANCE,
            _ if major => it::STARSTEEL_BLADE,
            _ => it::IRON_BLADE,
        };
        s.player.pack.slots[0] = Stack::new(blade, 1);
        click(&mut s, site.bell().unwrap());
        assert_eq!(s.keeper().unwrap().kind, kind);
        let mut tells = 0;
        for _ in 0..1800 {
            let Some(c) = s.keeper() else { break };
            let d = c.vigil.as_ref().unwrap();
            let delta = c.pos + DVec3::Y * kind.traits().body.height * 0.48 - s.player.eye();
            let distance = delta.with_y(0.0).length();
            let keep = kind.traits().body.half + 2.0;
            let warn = d.evade(s.player.pos);
            let jump = warn == Some("Jump") || s.player.contact.wall;
            let strafe = if s.tick < 11 || (warn.is_some() && !jump) {
                1.0
            } else {
                0.0
            };
            let forward = (distance - keep).clamp(-1.0, 1.0);
            let want = Intent {
                forward,
                strafe,
                jump,
                sprint: true,
                ..Default::default()
            };
            if d.beat == Beat::Tell {
                tells += 1;
            }
            s.player.yaw = delta.x.atan2(-delta.z) as f32;
            s.player.pitch = (delta.y / delta.length()).asin() as f32;
            if s.busy == 0.0 && s.target_creature().is_some() {
                s.strike(0.01, true);
            }
            for _ in 0..6 {
                if let Some(drop) = s.player.travel(&s.world, want, DT / 6.0) {
                    s.landed(drop);
                }
            }
            s.step();
        }
        let wear = s.player.holding().wear;
        println!(
            "{kind:?} in {} ticks, {wear} strikes, {:.1} HP left",
            s.tick, s.player.health
        );
        assert!(
            s.player.journal.cleared(ruin),
            "{kind:?} at {:?}, keeper {:?}",
            s.player.pos,
            s.keeper().map(|c| (c.pos, c.health))
        );
        assert!(s.player.health > 0.0 && wear > 1 && tells > 0);
        journal = s.player.journal;
    }
}
