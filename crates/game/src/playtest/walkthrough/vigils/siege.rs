//! Ember Siege. Keep the bell, summons, attack locks and impacts on the game
//! clock. Only the guard kills and the damage between attacks are abbreviated.
use super::*;
use fellspar_core::creature::vigil::{Attack, Beat};
use fellspar_core::sim::Sim;

// Run the intermissions without sending a burst of old impacts to the next
// frame. The same stereo mixer carries the music and existing tails across.
fn advance(sim: &mut Sim, ready: impl Fn(&Sim) -> bool) {
    for _ in 0..80 {
        if ready(sim) {
            return;
        }
        sim.step();
        sim.events.clear();
    }
    panic!("siege stalled at {:?}", sim.siege);
}

fn hounds(w: &mut Walk<impl FnMut(&mut [f32])>, home: DVec3) {
    let sim = &mut w.t.game.session.sim;
    assert_eq!(sim.siege.unwrap().round, 1);
    advance(sim, |s| s.siege.unwrap().wait <= 34);
    w.t.game.hud = true;
    w.t.game.renderer.cut();

    // Start across the diagonal between the gates. Drop to eye level and
    // swing toward the nearer hound as the two pennants appear. Keep it
    // just left of the crosshair so the target label doesn't cover its face.
    let wide = home + DVec3::new(1.0, 1.2, 1.0);
    let mut lead = wide;
    for frame in 0..168 {
        let v = ease(frame as f64 / 150.0);
        let turn = ease((frame as f64 - 102.0) / 52.0);
        let feet = DVec3::new(10.5, 6.8, -7.5).lerp(DVec3::new(10.4, 0.08, -0.85), v);
        if let Some(hound) = w.t.game.session.sim.raiders().find(|c| c.pos.z > home.z) {
            lead = lead.lerp(hound.pos + DVec3::new(-0.9, 0.6, -0.5), 0.3);
        }
        camera(&mut w.t, home + feet, wide.lerp(lead, turn));
        w.frames(1);
        if frame == 90 {
            assert!(w.t.game.session.sim.siege.unwrap().wait > 0);
            w.t.shot("Ironworks-gates");
        }
        if frame == 114 {
            assert_eq!(w.t.game.session.sim.raiders().count(), 2);
            w.t.shot("Ironworks-arrival");
        }
    }
    w.t.shot("Ironworks-hounds");
    w.t.game.hud = false;
}

fn clear_waves(sim: &mut Sim) {
    for (wave, count) in [2, 3, 4].into_iter().enumerate() {
        advance(sim, |s| s.raiders().next().is_some());
        assert_eq!(sim.siege.unwrap().round as usize, wave + 1);
        assert_eq!(sim.raiders().count(), count);
        for _ in 0..count {
            let i = sim
                .creatures
                .iter()
                .position(|c| c.raider && !c.dead)
                .unwrap();
            sim.wound(i, 3000.0, DVec3::ZERO, sim.player.pos);
        }
        assert_eq!(sim.raiders().count(), 0);
    }
    advance(sim, |s| {
        s.siege.is_some_and(|b| b.round == 4 && b.wait == 16)
    });
}

fn slag_rain(w: &mut Walk<impl FnMut(&mut [f32])>, home: DVec3) {
    w.t.game.renderer.cut();
    let mut focus = home + DVec3::Y * 2.4;
    let mut struck = false;
    for frame in 0..234 {
        // Meet the emerging furnace head on. Once the rain locks on the
        // lens, crane out over its shoulder to see the craters land.
        let push = ease(frame as f64 / 120.0);
        let lift = ease((frame as f64 - 118.0) / 92.0);
        let arc = (lift * std::f64::consts::PI).sin();
        let feet = DVec3::new(10.5, 1.6, -3.4)
            .lerp(DVec3::new(9.6, 0.08, 0.6), push)
            .lerp(DVec3::new(6.3, 7.0, 10.1), lift)
            + DVec3::new(1.7, 0.7, 0.8) * arc;
        if let Some(boss) = w.t.game.session.sim.keeper() {
            assert_eq!(boss.kind, Kind::Kilnheart);
            let d = boss.vigil.as_ref().unwrap();
            struck |= d.beat == Beat::Strike && d.attack == Attack::Slag;
            let aim = boss.pos + DVec3::new(3.6 * lift, 2.4 - lift + 0.55 * arc, 0.0);
            focus = focus.lerp(aim, 0.16);
        }
        camera(&mut w.t, home + feet, focus);
        w.frames(1);
        match frame {
            36 => w.t.shot("Ironworks-grate"),
            115 => w.t.shot("Kilnheart-emerging"),
            168 => w.t.shot("Kilnheart-rain"),
            194 => w.t.shot("Kilnheart-slag"),
            _ => {}
        }
    }
    assert!(struck, "missed Kilnheart's slag rain");
}

fn hammers(w: &mut Walk<impl FnMut(&mut [f32])>, home: DVec3) {
    // Drop below half health in the opening after Slag. Let the next
    // natural wind-up open the grate and lift both hammers in the shot.
    let sim = &mut w.t.game.session.sim;
    let i = sim
        .creatures
        .iter()
        .position(|c| c.kind == Kind::Kilnheart)
        .unwrap();
    assert_eq!(sim.creatures[i].vigil.as_ref().unwrap().beat, Beat::Recover);
    sim.wound(
        i,
        Kind::Kilnheart.traits().health * 0.42,
        DVec3::ZERO,
        sim.player.pos,
    );
    advance(sim, |s| {
        s.keeper().unwrap().vigil.as_ref().unwrap().beat == Beat::Stalk
    });
    w.t.game.renderer.cut();
    let mut struck = false;
    let mut focus = sim.keeper().unwrap().pos + DVec3::Y * 2.3;
    for frame in 0..172 {
        let boss = w.t.game.session.sim.keeper().unwrap();
        let d = boss.vigil.as_ref().unwrap();
        struck |= d.beat == Beat::Strike && d.attack == Attack::Forge && d.fury() == 1.0;
        let v = ease(frame as f64 / 171.0);
        let feet = DVec3::new(10.6, 0.1, -3.8).lerp(DVec3::new(12.1, 2.5, 2.4), v);
        focus = focus.lerp(boss.pos + DVec3::Y * (2.3 - 0.4 * v), 0.16);
        camera(&mut w.t, home + feet, focus);
        w.frames(1);
        match frame {
            101 => w.t.shot("Kilnheart-open"),
            128 => w.t.shot("Kilnheart-hammers"),
            _ => {}
        }
    }
    assert!(struck, "missed Kilnheart's twin hammers");
}

pub(super) fn film(w: &mut Walk<impl FnMut(&mut [f32])>) {
    let sim = &w.t.game.session.sim;
    let home = sim.siege.expect("the bell started the siege").home;
    hounds(w, home);
    clear_waves(&mut w.t.game.session.sim);
    slag_rain(w, home);
    hammers(w, home);
}
