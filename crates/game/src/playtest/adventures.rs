//! Survey actual generated worlds. Input, picking, HUD, combat, and
//! snapshots use the game path. Only the journeys between sites are skipped.

pub(super) mod records;

use super::*;
use fellspar_core::{
    creature::vigil::Beat,
    worldgen::ruins::{Ruin, Site, routes},
};

const PAGES: [K; 11] = [
    K::Digit1, K::Digit2, K::Digit3, K::Digit4, K::Digit5, K::Digit6,
    K::Digit7, K::Digit8, K::Digit9, K::Digit0, K::KeyK,
];

pub(super) fn point((x, y, z): (i32, i32, i32)) -> DVec3 {
    DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5)
}

fn stand(t: &mut Tester, feet: DVec3, look: DVec3, fly: bool) {
    let p = &mut t.game.session.sim.player;
    p.relocate(feet);
    p.flying = fly;
    t.aim(look);
    t.frames(3);
}

pub(super) fn use_block(t: &mut Tester, p: (i32, i32, i32)) {
    assert!(t.until(60, |g| g.session.sim.busy <= 0.0));
    t.aim(point(p) + DVec3::Y * 0.48);
    t.frames(2);
    let hit = t.game.session.sim.target();
    assert_eq!(hit.map(|h| h.block), Some([p.0, p.1, p.2]), "looking from {:?}", t.game.session.sim.player.eye());
    t.game.input.button(1, true);
    t.frames(2);
    t.game.input.button(1, false);
    t.frames(1);
}

fn visit(t: &mut Tester, s: Site) {
    let name = s.kind.name().replace(' ', "-");
    let centre = point(s.project((0, 0, 0)));
    let bell = s.bell().unwrap();
    let depth = if s.kind.radius() == 18 { 11 } else { 8 };
    let palace = s.kind == Ruin::StarfallPalace;
    let forge = s.kind == Ruin::Ironworks;
    let foot = point(s.project(match s.kind {
        Ruin::StarfallPalace => (15, 0, 0),
        Ruin::Ironworks => (16, 0, 0),
        _ => (0, 0, -depth - 2),
    }));
    println!("Visiting {name}   {s:?}");
    t.game.command(&format!("/go {} {} {}", foot.x, foot.y, foot.z));
    assert!(t.until(5000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let sim = &mut t.game.session.sim;
    sim.player.mode = Mode::Shape;
    sim.player.pack.slots[0] = Stack::EMPTY;
    sim.player.held = 0;
    sim.days = if palace { 0.395 } else { 0.43 };
    for (n, item) in [it::BRIAR_CLEAVER, it::PRISM_BOW, it::CHIME_MAUL, it::BLOOM_REAPER,
        it::SOLAR_LANCE, it::GALE_BOOTS, it::TONIC, it::ARROW].into_iter().enumerate() {
        sim.player.pack.slots[1 + n] = Stack::new(item, if item == it::ARROW { 36 } else { 1 });
    }
    if t.out.is_some() {
        let (camera, look) = match s.kind {
            Ruin::LanternAscent => ((16, 20, -34), 9.0),
            Ruin::MirrorCloister => ((13, 19, -27), 5.0),
            Ruin::StarfallPalace => ((39, 21, 21), 9.0),
            Ruin::Ironworks => ((42, 23, 18), 9.0),
            _ => ((16, 15, -34), 5.0),
        };
        stand(t, point(s.project(camera)), centre + DVec3::Y * look, true);
        t.press(K::F1);
        t.frames(15);
        t.shot(&format!("{name}-skyline"));
        t.press(K::F1);
    }
    stand(t, foot, point(bell), false);
    assert_eq!(id_of(t.game.session.sim.world.get(bell.0, bell.1, bell.2)), id::VIGIL_BELL);
    use_block(t, bell);
    if let Some(kind) = s.kind.keeper() {
        if forge {
            assert_eq!(t.game.session.sim.siege.unwrap().round, 1);
            stand(t, point(s.project((10, 0, 0))), centre + DVec3::Y * 1.4, false);
            t.frames(53);
            t.shot("Ironworks-gates");
            for (wave, count) in [2, 3, 4].into_iter().enumerate() {
                assert!(t.until(300, |g| g.session.sim.raiders().count() == count));
                assert_eq!(t.game.session.sim.siege.unwrap().round as usize, wave + 1);
                t.frames(45);
                t.shot(&format!("Ironworks-wave-{}", wave + 1));
                let sim = &mut t.game.session.sim;
                // The Wander siege suite fights all three waves in real time.
                for _ in 0..count {
                    let i = sim.creatures.iter().position(|c| c.raider).unwrap();
                    sim.wound(i, 3000.0, DVec3::ZERO, sim.player.pos);
                }
                assert_eq!(sim.raiders().count(), 0);
            }
            assert!(t.until(300, |g| g.session.sim.keeper().is_some()));
        }
        assert_eq!(t.game.session.sim.keeper().map(|c| c.kind), Some(kind));
        let height = kind.traits().body.height;
        let view = point(s.project(if palace || forge { (11, 0, -1) } else { (1, 0, 1 - depth) }));
        t.game.session.sim.player.held = if kind.sovereign() { 5 } else { 1 };
        stand(t, view, centre + DVec3::Y * height * 0.48, false);
        assert!(t.until(180, |g| g.session.sim.keeper().is_some_and(|c| c.vigil.as_ref().is_some_and(|d| d.windup(0.0) > 0.55))));
        let aim = |t: &mut Tester| {
            let at = t.game.session.sim.keeper().unwrap().pos + DVec3::Y * height * 0.48;
            t.aim(at);
            t.frames(2);
        };
        aim(t);
        t.shot(&format!("{name}-tell"));
        if t.out.is_some() {
            t.press(K::F1);
            if palace || forge {
                // Capture the flank and tail while the attack still faces
                // the original aim point. Restore the gameplay view after.
                let at = t.game.session.sim.keeper().unwrap().pos + DVec3::Y * 1.95;
                for (n, camera) in [(7, 3, -9), (4, 4, 11), (8, 2, 8)].into_iter().enumerate() {
                    stand(t, point(s.project(camera)), at, true);
                    t.shot(&format!("{name}-flank-{n}"));
                }
                stand(t, view, at, false);
            }
            t.shot(&format!("{name}-keeper"));
            t.press(K::F1);
        }
        assert!(t.until(180, |g| g.session.sim.keeper().is_some_and(|c| c.vigil.as_ref().is_some_and(|d| d.beat == Beat::Recover))));
        // Shorten the health grind here. The core suite exercises real
        // melee, projectile, damage and save mechanics separately.
        let sim = &mut t.game.session.sim;
        let i = sim.creatures.iter().position(|c| c.kind == kind).unwrap();
        sim.wound(i, kind.traits().health * 0.42, DVec3::ZERO, view);
        assert!(t.until(360, |g| g.session.sim.keeper().is_some_and(|c| c.vigil.as_ref()
            .is_some_and(|d| d.fury() == 1.0 && d.windup(0.0) > 0.55))));
        aim(t);
        t.shot(&format!("{name}-fury"));
        let sim = &mut t.game.session.sim;
        let i = sim.creatures.iter().position(|c| c.kind == kind).unwrap();
        sim.wound(i, 3000.0, DVec3::ZERO, view);
        assert!(sim.player.journal.cleared(s.kind));
        sim.player.mode = Mode::Wander;
        let disc = crate::audio::records::DISCS.iter().find(|d| d.gate == Some(s.kind)).unwrap();
        assert!(disc.unlocked(sim), "Victory did not unlock {}", disc.title);
        sim.player.mode = Mode::Shape;
        assert!(sim.creatures.iter().any(|c| c.kind == Kind::Drop && Some(c.item.id) == kind.crest() && c.item.n == 2));
        t.frames(3);
    } else {
        assert_eq!(t.game.session.sim.trial.as_ref().map(|u| u.site), Some(s));
        let keys: Vec<_> = s.keys().collect();
        stand(t, point(s.project((0, 0, -6))), centre + DVec3::Y * 1.8, false);
        if s.kind == Ruin::Songwell {
            assert!(t.until(110, |g| g.session.sim.trial.as_ref().unwrap().playing().is_some()));
        }
        t.shot(&format!("{name}-trial"));
        if s.kind == Ruin::Songwell {
            assert!(t.until(320, |g| !g.session.sim.trial.as_ref().unwrap().listening()));
            let melody = t.game.session.sim.trial.as_ref().unwrap().notes().to_vec();
            for index in melody { use_block(t, keys[index as usize]); }
            assert!(t.game.session.sim.player.journal.cleared(s.kind));
        } else if s.kind == Ruin::StarLoom {
            // Chase the rows. Try the eight possible choices in the top row,
            // then use each successive row to light the stars directly above.
            let initial = t.game.session.sim.trial.as_ref().unwrap().lights;
            let moves = (0..8).find_map(|first| {
                let mut lights = initial;
                let mut moves = Vec::new();
                for i in 0..9 {
                    let press = if i < 3 { first & (1 << i) != 0 } else { lights & (1 << (i - 3)) == 0 };
                    if !press { continue; }
                    moves.push(i);
                    for j in 0..9usize {
                        if (j % 3).abs_diff(i % 3) + (j / 3).abs_diff(i / 3) <= 1 { lights ^= 1 << j; }
                    }
                }
                (lights == 511).then_some(moves)
            }).unwrap();
            for i in moves { use_block(t, keys[i]); }
            assert!(t.game.session.sim.player.journal.cleared(s.kind));
        } else {
            // The core movement test climbs the whole tower in Wander.
            use_block(t, keys[0]);
            assert_eq!(t.game.session.sim.trial.as_ref().unwrap().progress, 1);
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn journal_routes_bells_and_battles() {
    let root = std::env::temp_dir().join(format!("fellspar-adventures-{}", std::process::id()));
    std::fs::create_dir(&root).expect("fresh world");
    let out = std::env::var_os("FELLSPAR_ADVENTURE_SHOTS").map(PathBuf::from);
    let settings = Settings { detail: 5.0, horizon: 1536.0, wildlife: 0, show_fps: false, ..Settings::default() };
    let mut t = Tester::new(&root, out, (1600, 900), settings);
    t.game.create("Headwaters", "2026", Mode::Wander).unwrap();
    t.game.session.sim.rules.spawns = false;
    assert!(t.until(5000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let sim = &t.game.session.sim;
    let pos = sim.player.pos.floor().as_ivec3();
    let sites = routes(&sim.world.generator, pos.x, pos.z).map(Option::unwrap);
    t.press(K::KeyJ);
    assert_eq!(t.game.screen, Screen::Journal(false));
    let tick = t.game.session.sim.tick;
    for (i, page) in PAGES.iter().enumerate() {
        t.press(*page);
        t.shot(&format!("journal-{}", i + 1));
    }
    assert_eq!(t.game.session.sim.tick, tick);
    t.press(K::Digit4);
    t.press(K::Enter);
    let (x, _, z) = sites[0].bell().unwrap();
    assert_eq!(t.game.session.sim.pin, Some((x, z)), "prerequisite route");
    assert_eq!(t.game.screen, Screen::Play);
    for s in sites { visit(&mut t, s); }
    t.press(K::KeyJ);
    t.press(K::Digit5);
    t.shot("journal-wins");
    t.press(K::Digit0);
    let old_pin = t.game.session.sim.pin;
    t.press(K::Enter);
    // Shape can cross anywhere. Keep the existing pin for the return.
    assert_eq!(t.game.session.sim.pin, old_pin);
    assert_eq!(t.game.command("/dimension skyreach"), "Welcome to Skyreach.");
    assert!(t.until(5000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let palace = t.game.session.sim.world.generator.starfall().unwrap();
    let (x, _, z) = palace.bell().unwrap();
    t.press(K::KeyJ);
    t.press(K::Digit0);
    t.shot("journal-finale");
    t.press(K::Enter);
    assert_eq!(t.game.session.sim.pin, Some((x, z)));
    visit(&mut t, palace);
    assert!(t.game.session.sim.player.journal.cleared(Ruin::StarfallPalace));
    assert_eq!(t.game.command("/dimension cinderdeep"), "Welcome to Cinderdeep.");
    assert!(t.until(5000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let works = t.game.session.sim.world.generator.ironworks().unwrap();
    let (x, _, z) = works.bell().unwrap();
    t.press(K::KeyJ);
    t.press(K::KeyK);
    t.shot("journal-siege");
    t.press(K::Enter);
    assert_eq!(t.game.session.sim.pin, Some((x, z)));
    visit(&mut t, works);
    let journal = &t.game.session.sim.player.journal;
    assert!(journal.cleared(Ruin::Ironworks));
    assert!(journal.siege_best.is_some());
    t.press(K::KeyJ);
    t.press(K::KeyK);
    t.shot("journal-siege-won");
    drop(t);
    std::fs::remove_dir_all(&root).unwrap();
}

/// Architecture only, without a session. SITE=Songwell limits it to one.
#[test]
#[ignore = "requires a wgpu adapter"]
fn site_stills() {
    use crate::headless::Studio;
    use crate::render::{Quality, Scene};
    use fellspar_core::stream::StreamConfig;
    let Some(out) = std::env::var_os("FELLSPAR_ADVENTURE_SHOTS").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&out).unwrap();
    let only = std::env::var("SITE").ok();
    for dimension in [Dimension::Surface, Dimension::Aether, Dimension::Cinder] {
        let config = StreamConfig { detail: 2.5, horizon: 768.0, workers: 3 };
        let build = || Studio::in_dimension(2026, dimension, 1280, 720, config, Quality::default());
        let world = fellspar_core::world::World::in_dimension(2026, dimension);
        let sites: Vec<_> = match dimension {
            Dimension::Surface => routes(&world.generator, 0, 0).into_iter().flatten().collect(),
            _ => world.generator.starfall().or_else(|| world.generator.ironworks()).into_iter().collect(),
        };
        let wanted = |s: &Site| only.as_ref().is_none_or(|n| s.kind.name().replace(' ', "-") == *n);
        let sites: Vec<_> = sites.into_iter().filter(wanted).collect();
        if sites.is_empty() { continue; }
        let mut st = build();
        for s in sites {
            let name = s.kind.name().replace(' ', "-");
            let far = if s.kind.radius() == 18 { 25 } else { 20 };
            let views = match s.kind {
                Ruin::StarfallPalace | Ruin::Ironworks => [((31, 19, 17), (0, 7, 0)), ((11, 3, 0), (-10, 8, 0)), ((-2, 9, 8), (4, 5, -12))],
                _ => [((far / 2, 13, -far), (0, 7, 2)), ((0, 2, -7), (0, 7, 11)), ((3, 8, 5), (-4, 4, -12))],
            };
            // VIEW=ex,ey,ez,lx,ly,lz adds one framing in local coordinates.
            let extra = std::env::var("VIEW").ok().map(|v| {
                let n: Vec<i32> = v.split(',').map(|n| n.trim().parse().expect("six integers")).collect();
                ((n[0], n[1], n[2]), (n[3], n[4], n[5]))
            });
            for (view, (eye, look)) in ["front", "court", "return", "view"].into_iter().zip(views.into_iter().chain(extra)) {
                let eye = point(s.project(eye));
                let d = point(s.project(look)) - eye;
                let scene = Scene {
                    dimension, eye, yaw: d.x.atan2(-d.z) as f32, pitch: (d.y / d.x.hypot(d.z)).atan() as f32,
                    days: 0.42, horizon: config.horizon as f32, ..Default::default()
                };
                st.shoot(&scene, out.join(format!("{name}-{view}.png")).to_str().unwrap());
            }
        }
    }
}
