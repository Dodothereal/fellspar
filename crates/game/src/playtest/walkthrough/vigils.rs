//! A short in-engine tour with a moving camera. Each keeper is woken
//! through the actual bell, with the same music, marks and timing as play.
//! The separate Wander test fights the entire chain without cuts or cheats.

mod siege;

use super::super::adventures::{point, use_block};
use super::*;
use fellspar_core::worldgen::ruins::{Ruin, Site, routes};

fn ease(t: f64) -> f64 {
    let v = t.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

fn camera(t: &mut Tester, feet: DVec3, focus: DVec3) {
    let p = &mut t.game.session.sim.player;
    p.flying = true;
    p.pos = feet;
    p.last = feet;
    p.vel = DVec3::ZERO;
    t.aim(focus);
}

fn arrive(t: &mut Tester, s: Site) -> DVec3 {
    let landing = match s.kind {
        Ruin::Ironworks => (16, 0, 0),
        Ruin::StarfallPalace => (15, 0, 0),
        _ if s.kind.radius() == 18 => (0, 0, -13),
        _ => (0, 0, -10),
    };
    let p = point(s.project(landing));
    t.game.command(&format!("/go {} {} {}", p.x, p.y, p.z));
    assert!(t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let sim = &mut t.game.session.sim;
    sim.rules.spawns = false;
    sim.rules.weather = false;
    sim.player.mode = Mode::Shape;
    sim.player.pack.slots[0] = Stack::EMPTY;
    sim.player.held = 0;
    sim.days = match s.kind {
        Ruin::BrassMeridian => 0.39,
        Ruin::StarfallPalace => 0.405,
        Ruin::Heartroot => 0.59,
        _ => 0.45,
    };
    t.game.hud = false;
    p
}

fn approach(w: &mut Walk<impl FnMut(&mut [f32])>, site: Site) {
    let (a, b, focus, n) = match site.kind {
        Ruin::Ironworks => ((54, 30, -32), (40, 19, 0), 13.5, 144),
        Ruin::StarfallPalace => ((46, 26, 22), (31, 16, 11), 9.0, 116),
        Ruin::LanternAscent => ((18, 19, -36), (9, 25, -28), 10.0, 116),
        _ => ((20, 17, -34), (9, 12, -30), 5.0, 82),
    };
    let focus = point(site.project((0, 0, 0))) + DVec3::Y * focus;
    w.t.game.renderer.cut();
    for f in 0..n {
        let v = ease(f as f64 / n as f64);
        camera(&mut w.t, point(site.project(a)).lerp(point(site.project(b)), v), focus);
        if f == 0 {
            w.t.frames(9);
        }
        w.frames(1);
        if f == n / 2 {
            w.t.shot(&format!("{:?}-approach", site.kind));
        }
    }
    if site.kind == Ruin::Ironworks {
        w.t.shot("Ironworks-foundry");
    }
}

fn fight(w: &mut Walk<impl FnMut(&mut [f32])>, site: Site, kind: Kind) {
    let home = point(site.project((0, 0, 0)));
    let forward = (point(site.bell().unwrap()) - home).with_y(0.0).normalize();
    let right = DVec3::Y.cross(forward);
    let whale = kind == Kind::Moonwake;
    let radius = if whale {
        11.8
    } else if kind.sovereign() {
        9.4
    } else {
        7.0
    };
    let length = if whale {
        276
    } else if kind.sovereign() {
        218
    } else {
        178
    };
    w.t.game.hud = matches!(kind, Kind::Bellkeeper | Kind::Sunspindle);
    if w.t.game.hud {
        let sim = &mut w.t.game.session.sim;
        sim.player.pack.slots[1] = Stack::new(it::BRIAR_CLEAVER, 1);
        sim.player.held = 1;
    }
    let mut focus = home;
    let mut attack = false;
    w.t.game.renderer.cut();
    for frame in 0..length {
        let c = w.t.game.session.sim.keeper().expect("awake at its own bell");
        assert_eq!(c.kind, kind);
        let d = c.vigil.as_ref().unwrap();
        attack |= d.beat == fellspar_core::creature::vigil::Beat::Strike;
        let f = frame as f64 / length as f64;
        let aim = c.pos + DVec3::Y * c.kind.traits().body.height * 0.46;
        focus = focus.lerp(aim, if frame == 0 { 1.0 } else { 0.14 });
        // Arc across the locked path to show a dodge during the tell.
        let turn = ease((f - 0.12) / 0.71);
        let angle = if whale {
            -0.10 + 1.32 * turn
        } else {
            -0.34 + 0.92 * turn
        };
        let direction = forward * angle.cos() + right * angle.sin();
        let lift = if whale {
            1.5 + 1.7 * turn
        } else {
            0.35 + (f * std::f64::consts::PI).sin()
        };
        let feet = home + direction * radius * (1.0 - 0.10 * f) + DVec3::Y * lift;
        camera(&mut w.t, feet, focus);
        w.frames(1);
        if [60, 102, length - 25].contains(&frame) {
            w.t.shot(&format!("{kind:?}-{frame:03}"));
        }
    }
    assert!(attack, "{kind:?} never struck");
}

fn trial(w: &mut Walk<impl FnMut(&mut [f32])>, s: Site) {
    w.t.game.hud = true;
    let centre = point(s.project((0, 0, 0)));
    let feet = point(s.project((0, 0, -6)));
    let sim = &mut w.t.game.session.sim;
    sim.player.relocate(feet);
    sim.player.flying = false;
    w.t.aim(centre + DVec3::Y * 1.8);
    w.t.game.renderer.cut();
    let keys: Vec<_> = s.keys().collect();
    if s.kind == Ruin::Songwell {
        w.frames(126);
        w.t.shot("Songwell-echo");
        w.frames(124);
    } else {
        // Press laid-out stars through the same screen input as a player.
        w.frames(29);
        for i in [3, 4, 1] {
            if w.t.game.session.sim.trial.is_none() {
                break;
            }
            let target = point(keys[i]) + DVec3::Y * 0.48;
            let eye = w.t.game.session.sim.player.eye();
            let from = w.t.game.session.sim.player.look();
            for frame in 1..=16 {
                let aim = from.lerp((target - eye).normalize(), ease(frame as f64 / 16.0));
                w.t.aim(eye + aim);
                w.frames(1);
            }
            w.t.game.input.button(1, true);
            w.frames(3);
            w.t.game.input.button(1, false);
            w.frames(16);
        }
        let sim = &w.t.game.session.sim;
        assert!(sim.trial.as_ref().is_some_and(|trial| trial.progress > 0) || sim.player.journal.cleared(s.kind));
        w.t.shot("StarLoom-press");
    }
}

fn visit(w: &mut Walk<impl FnMut(&mut [f32])>, site: Site) {
    println!("Filming {:?}", site.kind);
    let foot = arrive(&mut w.t, site);
    if matches!(
        site.kind,
        Ruin::BrassMeridian | Ruin::LanternAscent | Ruin::Ironworks | Ruin::StarfallPalace
    ) {
        approach(w, site);
        if site.kind == Ruin::LanternAscent {
            return;
        }
    }
    let p = &mut w.t.game.session.sim.player;
    p.relocate(foot);
    p.flying = false;
    w.t.frames(3);
    use_block(&mut w.t, site.bell().unwrap());
    match site.kind.keeper() {
        Some(Kind::Kilnheart) => siege::film(w),
        Some(kind) => fight(w, site, kind),
        None => trial(w, site),
    }
}

#[test]
#[ignore = "requires a GPU and exercises all eleven sites with a stereo mix"]
fn across_the_vigils() {
    let (root, mut w) = prepare();
    w.t.game.settings.show_fps = false;
    w.t.game.settings.detail = 5.0;
    w.t.game.settings.wildlife = 0;
    w.frames(270);
    w.t.shot("vigils-title");
    w.t.game.create("Headwaters", "2026", Mode::Shape).unwrap();
    assert!(w.t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let sim = &w.t.game.session.sim;
    let p = sim.player.pos.floor().as_ivec3();
    let sites = routes(&sim.world.generator, p.x, p.z).map(Option::unwrap);
    w.t.press(K::KeyJ);
    w.t.press(K::Digit1);
    w.frames(82);
    w.key(K::Digit4);
    w.frames(68);
    w.t.press(K::Escape);

    let cabinet = super::super::adventures::records::listening_room(&mut w.t);
    w.t.game.hud = false;
    w.frames(90);
    use_block(&mut w.t, cabinet);
    assert_eq!(w.t.game.screen, Screen::Records(cabinet));
    w.key(K::ArrowDown);
    w.key(K::Enter);
    assert_eq!(w.t.game.session.playing, Some((cabinet, 1)));
    w.frames(93);
    w.t.shot("music-room");
    w.t.game.input.wheel = -10.0;
    w.frames(78);
    w.t.shot("music-realms");
    w.key(K::Escape);
    w.frames(95);
    w.t.game.hud = true;
    for i in [0, 1, 2, 6, 3, 4, 5, 7, 8] {
        visit(&mut w, sites[i]);
    }
    for realm in [Dimension::Cinder, Dimension::Aether] {
        w.t.game.command(&format!("/dimension {}", realm.name()));
        assert!(w.t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
        let sim = &w.t.game.session.sim;
        assert_eq!(sim.dimension(), realm);
        let generator = &sim.world.generator;
        let site = if realm == Dimension::Cinder {
            generator.ironworks()
        } else {
            generator.starfall()
        };
        visit(&mut w, site.unwrap());
    }
    w.finish(&root, "Fellspar-vigils.mp4");
    std::fs::remove_dir_all(&root).unwrap();
}
