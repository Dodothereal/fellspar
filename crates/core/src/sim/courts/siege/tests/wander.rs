//! The traveller brings iron and cord. Use the actual coffer, anvil,
//! bell, collision, picking, attack cooldowns, drops and healing.

use super::*;
use crate::{creature::vigil::Beat, light::light_column, recipe::RECIPES, world::Loaded, worldgen::column::generate};
use std::sync::Arc;

fn ironworks() -> (Sim, Site) {
    let mut w = World::in_dimension(SEED, Dimension::Cinder);
    let site = w.generator.ironworks().unwrap();
    let base = ColPos::of_block(site.x, site.z);
    for z in -2..=2 {
        for x in -2..=2 {
            let at = base.offset(x, z);
            w.columns.insert(
                at,
                Loaded {
                    col: Arc::new(generate(&w.generator, at)),
                    light: None,
                    rev: 0,
                    edited: 0,
                    unsaved: false,
                    shown: 0,
                },
            );
        }
    }
    for z in -1..=1 {
        for x in -1..=1 {
            let at = base.offset(x, z);
            let area = std::array::from_fn(|i| &*w.columns[&at.offset(i as i32 % 3 - 1, i as i32 / 3 - 1)].col);
            let light = light_column(&area);
            w.columns.get_mut(&at).unwrap().light = Some(Arc::new(light));
        }
    }
    let player = Player::new(middle(site.project((22, 0, 0))), Mode::Wander);
    (Sim::new(w, player), site)
}

fn walk(s: &mut Sim, goal: DVec3) {
    for _ in 0..180 {
        let d = (goal - s.player.pos).with_y(0.0);
        if d.length() < 0.25 {
            return;
        }
        face(s, goal);
        tick(s, Intent { forward: 1.0, jump: s.player.contact.wall, ..Default::default() });
    }
    panic!("stopped at {} on the way to {goal}", s.player.pos);
}

fn hold(s: &mut Sim, item: u16) {
    let p = &mut s.player;
    let slot = p.pack.slots.iter().position(|v| v.id == item && !v.is_empty()).unwrap();
    // Collected supplies can fill the belt before the crest is picked up.
    if slot >= crate::inventory::BELT {
        p.pack.slots.swap(slot, 0);
        p.held = 0;
    } else {
        p.held = slot;
    }
}

fn craft(s: &mut Sim, item: u16) {
    let recipe = RECIPES.iter().find(|r| r.out.id == item).unwrap();
    assert!(s.craft(recipe), "could not craft {}", recipe.out.def().name);
}

fn prepare(s: &mut Sim, site: Site) {
    s.player.pack.add(Stack::new(it::IRON_BAR, 20));
    s.player.pack.add(Stack::new(it::CORD, 6));
    walk(s, middle(site.project((16, 0, 2))));
    let coffer = site.project((16, 0, 5));
    assert_eq!(press(s, coffer), Some(coffer));
    let Machine::Coffer(kit) = s.machines.get_mut(&coffer).unwrap() else { panic!() };
    for i in 0..kit.slots.len() {
        kit.send(i, &mut s.player.pack);
    }
    for item in [it::IRON_HOOD, it::IRON_COAT, it::IRON_BOOTS] {
        craft(s, item);
        hold(s, item);
        while s.busy > 0.0 {
            tick(s, Intent::default());
        }
        s.player.pitch = 0.45;
        s.interact();
        assert!(s.player.holding().is_empty());
    }
    hold(s, it::IRON_BLADE);
}

fn fight(s: &mut Sim, site: Site, encore: bool) {
    let bell = site.bell().unwrap();
    s.pin = Some((bell.0, bell.2));
    press(s, bell);
    assert_eq!(s.pin, None);
    assert_eq!(s.siege.unwrap().encore, encore);
    hold(s, it::IRON_BLADE);
    let start = s.tick;
    let wear = s.player.holding().wear;
    let mut waves = [0; 3];
    let mut tells = 0;
    let mut kills = 0;
    let best = s.player.journal.siege_best;
    for _ in 0..3000 {
        let Some(b) = s.siege else { break };
        assert_eq!(u64::from(b.ticks), s.tick - start);
        let mut input = Intent { sprint: true, jump: s.player.contact.wall, ..Default::default() };
        if s.busy == 0.0 && s.player.health < 10.0 && s.player.pack.count(it::TONIC) > 0 {
            hold(s, it::TONIC);
            s.interact();
            hold(s, it::IRON_BLADE);
        }
        if let Some(enemy) = s.keeper().or_else(|| {
            s.raiders().min_by(|a, b| {
                let d = |c: &Creature| s.player.pos.distance_squared(c.pos);
                d(a).total_cmp(&d(b))
            })
        }) {
            let body = enemy.kind.traits().body;
            let target = enemy.pos + DVec3::Y * body.height * 0.5;
            let gap = (enemy.pos - s.player.pos).with_y(0.0).length() - body.half;
            if let Some(d) = &enemy.vigil {
                assert_eq!((b.round, enemy.kind, d.encore), (4, Kind::Kilnheart, encore));
                if d.beat == Beat::Tell {
                    tells += 1;
                }
                if d.evade(s.player.pos).is_some() {
                    input.strafe = 1.0;
                }
            } else {
                let n = &mut waves[b.round as usize - 1];
                *n = (*n).max(s.raiders().count());
            }
            input.forward = if gap > 2.8 {
                1.0
            } else if gap < 1.7 {
                -1.0
            } else {
                0.0
            };
            face(s, target);
            if s.busy == 0.0 && s.target_creature().is_some() {
                s.strike(DT as f32 / 6.0, true);
            }
        } else {
            let goal = b.home + DVec3::X * 4.0;
            face(s, goal);
            if s.player.pos.distance(goal) > 0.6 {
                input.forward = 1.0;
            }
        }
        kills += s.events.drain(..).filter(|e| matches!(e, Event::Slain { .. })).count();
        if s.siege.is_none() {
            break;
        }
        tick(s, input);
    }
    println!(
        "encore={encore}, {waves:?} in {} ticks, strikes {}, HP {:.1}, hunger {:.1}, tonics {}",
        s.tick - start,
        s.player.holding().wear - wear,
        s.player.health,
        s.player.hunger,
        s.player.pack.count(it::TONIC)
    );
    assert!(
        !s.player.dead && s.siege.is_none(),
        "player {}, siege {:?}, foes {:?}",
        s.player.pos,
        s.siege,
        s.creatures.iter().filter(|c| c.kind.is_living()).map(|c| (c.kind, c.pos, c.health)).collect::<Vec<_>>()
    );
    assert_eq!(waves, if encore { [3, 4, 5] } else { [2, 3, 4] });
    assert_eq!(kills, waves.iter().sum::<usize>() + 1);
    assert!(tells > 0 && s.player.holding().wear > wear);
    assert_eq!(s.player.mode, Mode::Wander);
    assert!(!s.player.flying);
    assert_eq!(s.player.journal.encore(site.kind), encore);
    let elapsed = (s.tick - start) as u32;
    assert_eq!(s.player.journal.siege_best, Some(best.map_or(elapsed, |t| t.min(elapsed))));
    assert_eq!(s.player.journal.wins(site.kind), if encore { 2 } else { 1 });
    assert!(s.keeper().is_none() && s.raiders().next().is_none());
    assert_eq!(s.creatures.iter().find(|c| c.item.id == id::KILN_CREST).unwrap().item.n, if encore { 4 } else { 2 });
}

#[test]
fn wander_beats_the_generated_siege_and_its_encore_with_the_ironworks_kit() {
    let (mut s, site) = ironworks();
    prepare(&mut s, site);
    fight(&mut s, site, false);
    // Save between the winning swing and the next simulation tick.
    // The uncollected crests must already exist and the siege must be over.
    let mut back = checkpoint(&mut s, "normal");
    assert!(back.siege.is_none() && back.keeper().is_none());
    assert_eq!(back.player.journal.siege_best, s.player.journal.siege_best);
    assert_eq!(back.player.journal.wins(site.kind), 1);
    // The same unedited columns have now streamed back in.
    back.world.columns = s.world.columns;
    let mut s = back;
    let loot = s.creatures.iter().find(|c| c.item.id == id::KILN_CREST).unwrap().pos;
    walk(&mut s, loot);
    for _ in 0..40 {
        tick(&mut s, Intent::default());
    }
    assert_eq!(s.player.pack.count(id::KILN_CREST), 2);
    walk(&mut s, middle(site.project((16, 0, 2))));
    craft(&mut s, it::EMBER_DRILL);
    hold(&mut s, id::KILN_CREST);
    fight(&mut s, site, true);
    assert_eq!(s.player.pack.count(id::KILN_CREST), 1);
    let back = checkpoint(&mut s, "wins");
    assert_eq!(back.player.journal.wins(site.kind), 2);
    assert!(back.player.journal.encore(site.kind));
    assert_eq!(back.player.journal.siege_best, s.player.journal.siege_best);
    assert_eq!(back.player.pack.count(it::EMBER_DRILL), 1);
}
