use super::*;
use crate::{
    creature::vigil::Beat,
    item::Slot,
    physics::tests::stage,
    player::{Intent, MAX_BREATH, MAX_HEALTH},
    worldgen::{column::generate, ruins::{nearest, routes}},
};
use std::sync::Arc;

fn flat() -> Sim {
    let p = Player::new(DVec3::new(0.5, 0.0, 0.5), Mode::Wander);
    let mut sim = Sim::new(stage(1), p);
    sim.player.contact.floor = true;
    sim.player.yaw = 0.0;
    sim.player.pitch = 0.0;
    sim.rules.spawns = false;
    sim.rules.weather = false;
    sim
}

/// Use real generated socket positions and columns, including the turns
/// where the player and the bell stand on opposite sides of a column edge.
fn court(kind: Ruin) -> (Sim, Site) {
    let mut s = flat();
    let w = &mut s.world;
    if kind == Ruin::StarfallPalace {
        w.generator = Arc::new(crate::worldgen::Generator::in_dimension(2026, Dimension::Aether));
    }
    if kind == Ruin::Ironworks {
        w.generator = Arc::new(crate::worldgen::Generator::in_dimension(2026, Dimension::Cinder));
    }
    let site = nearest(&w.generator, kind, 0, 0).unwrap();
    let base = ColPos::of_block(site.x, site.z);
    let old = std::mem::take(&mut w.columns);
    for (delta, mut col) in old {
        let p = ColPos::new(base.x + delta.x, base.z + delta.z);
        col.col = Arc::new(generate(&w.generator, p));
        w.columns.insert(p, col);
    }
    let bell = site.bell().unwrap();
    let dir = (middle(bell) - middle((site.x, site.y, site.z))).normalize();
    s.player.relocate(middle(bell) + dir * 2.0);
    (s, site)
}

fn click(s: &mut Sim, p: Pos) {
    let dir = middle(p) + DVec3::Y * 0.48 - s.player.eye();
    s.player.yaw = dir.x.atan2(-dir.z) as f32;
    s.player.pitch = (dir.y / dir.length()).asin() as f32;
    assert_eq!(s.target().map(|h| h.block), Some([p.0,p.1,p.2]));
    s.busy = 0.0;
    s.interact();
}

fn defeat(s: &mut Sim) {
    let i = s.creatures.iter().position(|c| c.vigil.as_ref().is_some_and(|d| d.bound)).unwrap();
    s.wound(i, 3000.0, DVec3::ZERO, s.player.pos);
}

#[test]
fn three_pairs_unlock_independently_and_clears_do_not_consume_the_crest() {
    let mut book = Journal::default();
    for i in [2, 0, 1] {
        let minor = Ruin::COURTS[i];
        let major = Ruin::COURTS[i+3];
        let (mut b, high) = court(major);
        b.player.journal = book;
        click(&mut b, high.bell().unwrap());
        assert!(b.keeper().is_none(), "{major:?} opened too early");
        let (mut a, low) = court(minor);
        let mut progress = b.player.journal.clone();
        for (s, site) in [(&mut a, low), (&mut b, high)] {
            s.player.journal = progress.clone();
            let kind = site.kind.keeper().unwrap();
            let bell = site.bell().unwrap();
            s.pin = Some((bell.0,bell.2));
            click(s, bell);
            assert_eq!(s.pin, None);
            assert_eq!(s.keeper().unwrap().kind, kind);
            click(s, bell);
            assert_eq!(s.creatures.len(), 1);
            defeat(s);
            let crest = kind.crest().unwrap();
            let haul = |s: &Sim| s.creatures.iter().filter(|c| c.item.id == crest).map(|c| c.item.n).sum::<u16>();
            assert_eq!(haul(s), 2);
            assert_eq!(s.player.journal.wins(site.kind), 1);
            assert!(!s.player.journal.encore(site.kind));
            s.player.pack.slots[0] = Stack::new(crest, 1);
            click(s, bell);
            assert!(s.keeper().unwrap().vigil.as_ref().unwrap().encore);
            defeat(s);
            assert_eq!(s.player.holding(), Stack::new(crest, 1));
            assert_eq!(haul(s), 6);
            assert_eq!(s.player.journal.wins(site.kind), 2);
            assert!(s.player.journal.encore(site.kind));
            progress = s.player.journal.clone();
        }
        book = progress;
    }
    assert!(book.mastered());
    let mut s = flat();
    s.player.journal = book;
    assert_eq!(s.player.guard(), 0.10);
}

#[test]
fn recall_waits_for_dismount_and_a_parked_car_blocks_a_keeper_spawn() {
    use crate::vehicle::{Placement, VehicleKind};
    let mut s = flat();
    s.player.mode = Mode::Shape;
    s.player.journal.caches = 63;
    s.player.spawn = DVec3::X * 8.0;
    s.deploy_vehicle(Placement { kind: VehicleKind::Roadster, turns: 0 }, true).unwrap();
    let seat = s.player.pos;
    assert!(!s.recall() && !s.check_landing);
    assert_eq!(s.player.pos, seat);
    s.fleet.abandon();
    s.player.relocate(DVec3::ZERO);
    s.call_keeper(Ruin::BriarRing, Kind::Thornback, seat);
    assert!(s.keeper().is_none());
    assert!(s.recall());
    assert_eq!(s.player.pos, s.player.spawn);
    assert_eq!(s.fleet.vehicles().len(), 1);
}

#[test]
fn only_real_reliquaries_grant_seals_and_return_home_waits_until_safe() {
    let mut s = flat();
    for k in Ruin::COURTS[..6].iter().copied() {
        let site = nearest(&s.world.generator, k, 0, 0).unwrap();
        let p = site.secret().unwrap();
        s.court_action((p.0 + 1, p.1, p.2), id::RELIQUARY);
        assert!(!s.player.journal.found(k));
        assert!(!s.recall());
        for _ in 0..2 { s.court_action(p, id::RELIQUARY); }
        assert!(s.player.journal.found(k));
    }
    assert_eq!(s.player.pack.count(it::STARSTEEL_BAR), 12);
    s.player.spawn = DVec3::X * 5.0;
    s.call_keeper(Ruin::BriarRing, Kind::Thornback, DVec3::Z * -8.0);
    assert!(s.keeper().is_some());
    assert!(!s.recall());
    s.player.relocate(DVec3::X * 72.0);
    s.advance_courts();
    assert!(s.creatures.is_empty());
    assert_eq!(s.player.journal.wins(Ruin::BriarRing), 0);
    assert!(s.recall());
    assert_eq!(s.player.pos, s.player.spawn);
    assert!(s.check_landing && !s.recall());
}

#[test]
fn portable_bells_can_introduce_a_keeper_in_an_old_world_only() {
    let mut s = flat();
    let p = (0,0,-2);
    s.world.set(p.0,p.1,p.2,id::VIGIL_BELL);
    let k = Ruin::BriarRing;
    s.player.journal.rehearsal = Some(k);
    click(&mut s,p);
    assert!(s.keeper().is_none());
    Arc::make_mut(&mut s.world.generator).vigils = false;
    click(&mut s,p);
    assert_eq!(s.keeper().unwrap().kind, Kind::Thornback);
    defeat(&mut s);
    Arc::make_mut(&mut s.world.generator).vigils = true;
    click(&mut s,p);
    assert!(s.keeper().is_some());
    s.player.dead = true;
    s.advance_courts();
    assert!(s.keeper().is_none());
    assert_eq!(s.player.journal.wins(k), 1);
}

#[test]
fn console_calls_never_farm_crest_or_progress() {
    let mut s = flat();
    for k in Ruin::COURTS[..6].iter().copied() {
        let kind = k.keeper().unwrap();
        s.creatures.push(Creature::new(kind, DVec3::X * 5.0, 42));
        s.wound(0, 999.0, DVec3::ZERO, s.player.pos);
        assert!(!s.player.journal.cleared(k));
        assert!(!s.creatures.iter().any(|c| Some(c.item.id) == kind.crest()));
        s.creatures.clear();
    }
}

#[test]
fn a_melody_can_be_heard_again_held_input_does_not_repeat_and_victory_is_permanent() {
    let (mut s, site) = court(Ruin::Songwell);
    let keys: Vec<_> = site.keys().collect();
    click(&mut s,site.bell().unwrap());
    assert!(s.trial.as_ref().unwrap().listening());
    for win in 0..3 {
        let melody = s.trial.as_ref().unwrap().notes().to_vec();
        assert_eq!(melody.len(), 4 + win);
        s.player.relocate(middle(site.project((0,0,-6))));
        let listen = |s: &mut Sim| {
            let mut shown = vec![];
            let mut previous = None;
            while s.trial.as_ref().unwrap().listening() {
                s.advance_courts();
                let note = s.trial.as_ref().unwrap().playing();
                if let Some(n) = note && note != previous { shown.push(n as u8); }
                previous = note;
            }
            shown
        };
        assert_eq!(listen(&mut s),melody);
        click(&mut s,keys[(melody[0] as usize + 1) % 4]);
        assert_eq!(listen(&mut s),melody);
        for (i,n) in melody.into_iter().enumerate() {
            click(&mut s,keys[n as usize]);
            s.busy = 0.0;
            s.use_button(false);
            if let Some(t) = &s.trial { assert_eq!(t.progress, i + 1); }
        }
        assert!(s.trial.is_none());
        assert_eq!(s.player.journal.wins(site.kind), win as u16 + 1);
        assert_eq!(s.player.pack.count(id::CRYSTAL_CYAN), 4);
        if win < 2 { click(&mut s,site.bell().unwrap()); }
    }
    s.player.eyes_in = Some(id::WATER);
    s.player.endure(2.0);
    assert_eq!(s.player.breath, MAX_BREATH - 1.0);
}

#[test]
fn tower_requires_the_order_and_keeps_only_the_fastest_time() {
    let (mut s, site) = court(Ruin::LanternAscent);
    for (time, best) in [(240,240), (286,240), (201,201)] {
        click(&mut s,site.bell().unwrap());
        s.play_key(site,1);
        assert_eq!(s.trial.as_ref().unwrap().progress,0);
        for (i,p) in site.keys().enumerate() {
            let t = s.trial.as_mut().unwrap();
            t.ticks = time;
            assert_eq!(t.next_lamp(),Some(p));
            s.play_key(site,i);
            assert_eq!(s.world.get(p.0,p.1,p.2),id::NOTE_GREEN);
        }
        assert!(s.trial.is_none());
        assert_eq!(s.player.journal.climb_best,Some(best));
    }
    assert_eq!(s.player.pack.count(it::DOWN),8);
}

#[test]
fn a_broken_board_does_not_write_over_the_players_blocks() {
    let (mut s, site) = court(Ruin::StarLoom);
    click(&mut s,site.bell().unwrap());
    let (x,y,z) = site.keys().nth(4).unwrap();
    s.world.set(x,y,z,id::GLASS);
    s.play_key(site,0);
    assert!(s.trial.is_none());
    assert_eq!(s.world.get(x,y,z),id::GLASS);
    assert!(!s.player.journal.cleared(site.kind));
    click(&mut s,site.bell().unwrap());
    assert!(s.trial.is_none());
    assert_eq!(s.world.get(x,y,z),id::GLASS);
    s.world.set(x,y,z,id::STAR_DARK);
    click(&mut s,site.bell().unwrap());
    assert!(s.trial.is_some());
}

#[test]
fn the_journal_surveys_all_routes_and_respects_the_terrain_version() {
    for (seed,x,z) in [(0,0,0), (2026,-77,23), (845,1024,-1479)] {
        let mut g = crate::worldgen::Generator::new(seed);
        let all = routes(&g,x,z);
        for (i,k) in Ruin::COURTS.into_iter().enumerate() {
            let at = all[i].expect("missing route");
            assert_eq!(nearest(&g,k,x,z),Some(at));
            let (a,_,b) = at.bell().unwrap();
            assert_eq!(court_at(&g,a,b),Some(at));
            assert_eq!(at.kind,k);
        }
        g.vigils = false;
        assert!(routes(&g,x,z).into_iter().all(|s| s.is_none()));
        assert!(nearest(&g,Ruin::Songwell,x,z).is_none());
        assert!(nearest(&g,Ruin::Abbey,x,z).is_some());
    }
}

#[test]
fn sleeping_courts_resume_the_exact_cue_and_position() {
    let (mut s,site) = court(Ruin::MirrorCloister);
    click(&mut s,site.bell().unwrap());
    for _ in 0..31 { s.step(); }
    let duel = s.keeper().unwrap().vigil.as_ref().unwrap();
    assert_eq!(duel.beat, Beat::Tell);
    let at = s.player.pos;
    let pending = serde_json::to_value(duel).unwrap();
    let mut away = s.crossing(1, Dimension::Aether).unwrap();
    away.landing = false;
    assert!(away.keeper().is_none());
    let back = away.crossing(1, Dimension::Surface).unwrap();
    assert_eq!(back.player.pos, at);
    assert_eq!(serde_json::to_value(back.keeper().unwrap().vigil.as_ref().unwrap()).unwrap(),pending);

    let (mut s,site) = court(Ruin::Songwell);
    click(&mut s,site.bell().unwrap());
    for _ in 0..30 { s.step(); }
    let cue = s.trial.as_ref().unwrap().playing().unwrap();
    let mut away = s.crossing(1, Dimension::Cinder).unwrap();
    away.landing = false;
    assert!(away.trial.is_none());
    let back = away.crossing(1, Dimension::Surface).unwrap();
    assert_eq!(back.trial.as_ref().unwrap().playing(),Some(cue));
}

fn target(s: &mut Sim, x: f64, z: f64) {
    s.creatures.push(Creature::new(Kind::Gloam,DVec3::new(x+0.5,0.0,0.5-z),77));
}

#[test]
fn relic_weapons_use_real_contact_and_do_not_cut_through_glass() {
    for weapon in [it::BRIAR_CLEAVER,it::CHIME_MAUL,it::SOLAR_LANCE] {
        let mut s = flat();
        s.player.pack.slots[0] = Stack::new(weapon,1);
        target(&mut s,0.0,2.4);
        target(&mut s,1.8,2.8);
        target(&mut s,0.0,6.6);
        target(&mut s,-2.2,2.5);
        for y in 0..=2 { s.world.set(-1,y,-2,id::GLASS); }
        s.strike(0.01,true);
        let hurt = |i: usize| s.creatures[i].health < Kind::Gloam.traits().health;
        assert!(hurt(0));
        assert_eq!(hurt(1),weapon != it::SOLAR_LANCE);
        assert_eq!(hurt(2),weapon == it::SOLAR_LANCE);
        assert!(!hurt(3),"{weapon} struck through glass");
        assert_eq!(s.player.holding().wear,1);
    }
    let mut s = flat();
    target(&mut s,0.0,6.85);
    assert!(s.target_creature().is_none());
    s.player.pack.slots[0] = Stack::new(it::SOLAR_LANCE,1);
    assert!(s.target_creature().is_some());
    s.world.set(0,1,-6,id::GLASS);
    assert!(s.target().is_none());
    assert!(s.target_creature().is_none());
}

#[test]
fn bloom_heals_on_successful_hostile_hits_only_and_never_overfills() {
    let mut s = flat();
    s.player.pack.slots[0] = Stack::new(it::BLOOM_REAPER,1);
    s.player.health = MAX_HEALTH - 2.0;
    target(&mut s,0.0,2.4);
    s.strike(0.01,true);
    assert_eq!(s.player.health,MAX_HEALTH-1.0);
    s.busy = 0.0;
    s.strike(0.01,true);
    assert_eq!(s.player.health,MAX_HEALTH-1.0);
    s.creatures[0].hurt = 0.0;
    s.player.health = MAX_HEALTH - 0.1;
    s.busy = 0.0;
    s.strike(0.01,true);
    assert_eq!(s.player.health,MAX_HEALTH);
}

#[test]
fn prism_uses_one_arrow_per_triple_and_star_loom_saves_every_third() {
    let mut s = flat();
    s.player.pack.slots[0] = Stack::new(it::PRISM_BOW,1);
    s.player.pack.slots[1] = Stack::new(it::ARROW,3);
    s.player.journal.complete(Ruin::StarLoom,false);
    for left in [2,1,1,0] {
        s.loose(1.0);
        assert_eq!(s.player.pack.count(it::ARROW),left);
    }
    assert_eq!(s.creatures.len(),12);
    assert!(s.creatures.iter().all(|c| c.kind == Kind::Arrow && c.friendly));
    assert!(s.creatures[0].vel.x == 0.0 && s.creatures[1].vel.x < 0.0 && s.creatures[2].vel.x > 0.0);
    s.loose(1.0);
    assert_eq!(s.creatures.len(),12);
    assert_eq!(s.player.holding().wear,4);
}

#[test]
fn gale_boots_allow_one_more_press_not_infinite_flight() {
    let mut s = flat();
    let p = &mut s.player;
    p.gear[Slot::Boots as usize] = Stack::new(it::GALE_BOOTS,1);
    let dt = 1.0/120.0;
    let jump = Intent { jump:true, ..Intent::default() };
    p.travel(&s.world,jump,dt);
    assert!(p.vel.y > 8.0);
    for _ in 0..34 { p.travel(&s.world,Intent::default(),dt); }
    p.travel(&s.world,jump,dt);
    assert!(p.vel.y > 8.0);
    for _ in 0..34 { p.travel(&s.world,Intent::default(),dt); }
    p.travel(&s.world,jump,dt);
    assert!(p.vel.y < 1.0);
    for _ in 0..130 { p.travel(&s.world,Intent::default(),dt); }
    assert!(p.contact.floor);
    p.travel(&s.world,jump,dt);
    assert!(p.vel.y > 8.0);
}

#[test]
fn disk_checkpoints_resume_during_attacks_and_puzzles_and_preserve_gear() {
    use crate::save::Vault;
    for kind in [Ruin::BriarRing, Ruin::Songwell, Ruin::StarLoom, Ruin::LanternAscent] {
        let path = std::env::temp_dir().join(format!("fellspar-journal-{kind:?}-{}",std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let v = Vault::open(&path).unwrap();
        let (mut s,site) = court(kind);
        s.player.journal.complete(Ruin::MirrorCloister,true);
        s.player.journal.rehearsal = Some(Ruin::MirrorCloister);
        s.player.gear[Slot::Boots as usize] = Stack::new(it::GALE_BOOTS,1);
        s.player.pack.slots[2] = Stack::new(id::GLASS_CREST,2);
        click(&mut s,site.bell().unwrap());
        for _ in 0..31 { s.step(); }
        if kind == Ruin::LanternAscent || kind == Ruin::StarLoom { s.play_key(site,0); }
        v.save("Headwaters",1,&mut s).unwrap();
        let back = Vault::restore(Vault::header(&path).unwrap());
        assert_eq!(back.tick,s.tick);
        assert!(back.world.generator.has_vigils());
        assert!(back.player.gale_boots());
        assert_eq!(back.player.pack.count(id::GLASS_CREST),2);
        assert!(back.player.journal.encore(Ruin::MirrorCloister));
        assert_eq!(back.player.journal.rehearsal,Some(Ruin::MirrorCloister));
        if kind == Ruin::BriarRing {
            let d = back.keeper().unwrap().vigil.as_ref().unwrap();
            assert_eq!(d.beat, Beat::Tell);
            assert_eq!(d.attack,s.keeper().unwrap().vigil.as_ref().unwrap().attack);
            assert_eq!(d.fraction(0.0),s.keeper().unwrap().vigil.as_ref().unwrap().fraction(0.0));
        } else {
            assert!(back.trial.is_some());
            assert_eq!(serde_json::to_value(back.trial).unwrap(),serde_json::to_value(s.trial).unwrap());
        }
        drop(v);
        std::fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn the_six_vigils_unlock_the_western_bell_and_everything_to_make_the_mantle() {
    let (mut sim, site) = court(Ruin::StarfallPalace);
    assert_eq!(site.bell(), Some((site.x + 13, site.y, site.z)));
    assert_eq!(site.secret(), None);
    let bell = site.bell().unwrap();
    // Winning just the trials, repeating a fight or scoring an encore
    // cannot satisfy the six distinct keeper requirement.
    for &k in &Ruin::COURTS[6..] { sim.player.journal.complete(k, false); }
    for &k in &Ruin::COURTS[..6] {
        assert_eq!(sim.player.journal.prerequisite(site.kind), Some(k));
        click(&mut sim, bell);
        assert!(sim.keeper().is_none());
        sim.player.journal.complete(k, false);
        sim.player.journal.complete(k, true);
    }
    click(&mut sim, bell);
    assert_eq!(sim.keeper().unwrap().kind, Kind::Moonwake);
    defeat(&mut sim);
    assert!(sim.player.journal.cleared(site.kind));
    assert!(!sim.player.journal.encore(site.kind));
    for d in &sim.creatures {
        if d.kind == Kind::Drop { assert_eq!(sim.player.pack.add(d.item), 0); }
    }
    let (x, y, z) = site.project((14, 0, 4));
    assert_eq!(id_of(sim.world.get(x, y, z)), id::COFFER);
    for stack in crate::worldgen::ruins::loot(&sim.world.generator, x, y, z).unwrap() {
        assert_eq!(sim.player.pack.add(stack), 0);
    }
    sim.player.relocate(middle(site.project((15, 0, 4))));
    let r = crate::recipe::RECIPES.iter().find(|r| r.out.id == it::STAR_MANTLE).unwrap();
    assert!(sim.craft(r));
    assert_eq!(sim.player.pack.count(it::STAR_MANTLE), 1);
    assert_eq!(sim.player.pack.count(id::MOON_CREST), 1);
    assert_eq!(sim.player.journal.cache_count(), 0);
}

#[test]
fn star_mantle_glides_and_brakes_but_needs_air_to_arrest_a_fall() {
    let w = stage(3);
    let mut p = Player::new(DVec3::new(0.5, 16.0, 0.5), Mode::Wander);
    p.gear[Slot::Coat as usize] = Stack::new(it::STAR_MANTLE, 1);
    p.yaw = 0.0;
    p.pitch = 0.0;
    let glide = Intent { jump: true, forward: 1.0, ..Default::default() };
    let mut landing = None;
    for tick in 1..=960 {
        let drop = p.travel(&w, glide, 1.0 / 120.0);
        if p.contact.floor {
            // Falls shorter than a step never emit a landing event.
            landing = Some(drop.unwrap_or_default());
            break;
        }
        if tick == 360 {
            assert!(p.gliding() && !p.flying);
            assert!(p.pos.z < -27.0 && p.pos.y > 9.0, "{:?}", p.pos);
        }
    }
    assert!(landing.is_some_and(|d| d < 1.0) && !p.gliding(), "{landing:?} at {:?}", p.pos);
    assert!(p.pos.z < -65.0);
    p.relocate(DVec3::new(0.5, 25.0, 0.5));
    while p.pos.y > 0.4 { p.travel(&w, Intent::default(), 1.0 / 120.0); }
    let damage = (0..5).find_map(|_| p.travel(&w, glide, 1.0 / 120.0));
    assert!(damage.is_some_and(|d| d > 15.0), "{damage:?}");
}


mod survival;

#[test]
fn guided_rockets_can_finish_a_duel_and_a_mounted_save_keeps_the_crest() {
    use crate::vehicle::{Controls, Placement, VehicleKind};
    let mut sim = flat();
    sim.player.mode = Mode::Shape;
    let home = sim.player.pos - DVec3::Z * 26.0;
    sim.call_keeper(Ruin::BriarRing, Kind::Thornback, home);
    sim.deploy_vehicle(Placement { kind: VehicleKind::Rover, turns: 0 }, true).unwrap();
    let eye = sim.player.eye();
    let controls = Controls { aim: Some((eye, home + DVec3::Y - eye)), ..Default::default() };
    for _ in 0..50 { sim.drive(controls, 1.0 / 120.0); }
    assert!(sim.fleet.track().is_some_and(|t| t.locked() && t.name == "Thornback"));
    for _ in 0..3 {
        if sim.keeper().is_none() { break; }
        sim.drive(Controls { secondary: true, ..controls }, 1.0 / 120.0);
        assert_eq!(sim.fleet.shots().len(), 1);
        for _ in 0..18 {
            for _ in 0..6 { sim.drive(controls, 1.0 / 120.0); }
            sim.tick_fleet();
        }
    }
    assert_eq!(sim.player.journal.wins(Ruin::BriarRing), 1);
    let bytes = serde_json::to_vec(&Realm::snapshot(&sim, false)).unwrap();
    let saved = serde_json::from_slice::<Realm>(&bytes).unwrap().resume(1, sim.player);
    assert_eq!(saved.fleet.current().unwrap().kind, VehicleKind::Rover);
    assert!(saved.keeper().is_none() && saved.fleet.shots().is_empty());
    assert_eq!(saved.player.journal.wins(Ruin::BriarRing), 1);
    let trophies: u16 = saved.creatures.iter().filter(|c| c.kind == Kind::Drop && c.item.id == id::THORN_CREST)
        .map(|c| c.item.n).sum();
    assert_eq!(trophies, 2);
}
