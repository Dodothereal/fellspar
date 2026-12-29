//! A single bay, from the water's edge to the reef and back.
use super::*;
use fellspar_core::creature::{Creature, Mood};

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Keep the game tracking immersion and ambient audio between frames.
// Relocating every frame would clear the player's water contact.
fn view(t: &mut Tester, eye: DVec3, yaw: f64, pitch: f64) {
    let p = &mut t.game.session.sim.player;
    p.pos = eye - DVec3::Y * p.eye_height();
    p.last = p.pos;
    p.yaw = yaw.to_radians() as f32;
    p.pitch = pitch.to_radians() as f32;
}

fn settle(t: &mut Tester) {
    t.game.renderer.cut();
    t.frames(3);
    assert!(t.until(8000, |g| g.session.stream.settled()));
    t.frames(32);
    assert_eq!(t.game.screen, Screen::Play);
}

#[test]
#[ignore = "requires a GPU and exercises handheld gear, wildlife, water and stereo audio"]
fn through_the_shallows() {
    let (root, mut w) = prepare();
    // Dive in the channel west of the raised reef. Leave room for the
    // player's feet below the camera at the bottom of the descent.
    let bay = DVec3::new(-329.5, 0.0, -895.5);
    let center = sandbar(&mut w, bay);
    reef(&mut w, bay, center);
    surface(&mut w, center);
    assert!((22 * 60..=30 * 60).contains(&(w.samples.len() / 1600)));
    w.finish(&root, "Fellspar-shallows.mp4");
    std::fs::remove_dir_all(&root).unwrap();
}

fn sandbar(w: &mut Walk<impl FnMut(&mut [f32])>, bay: DVec3) -> DVec3 {
    w.t.game.settings.show_fps = false;
    w.t.game.create("Shoals", "2026", Mode::Wander).unwrap();
    assert!(w.t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let sim = &mut w.t.game.session.sim;
    sim.rules.spawns = false;
    sim.creatures.clear();
    sim.days = 0.38;
    sim.player.mode = Mode::Shape;
    sim.player.flying = true;
    sim.player.relocate(bay + DVec3::Y * 4.0);
    settle(&mut w.t);
    let s = &mut w.t.game.session.sim;
    let center = boathouse::build(&mut s.world);
    // Expose a seam on the sandbar, with the pier across the water.
    let (x, z) = (-287, -861);
    for (dx, dz, b) in
        [(-1, -2, id::FELLSTONE), (0, -2, id::FELLSPAR_SEAM), (1, -2, id::DARKFELL), (1, -1, id::FELLSTONE)]
    {
        s.world.set(x + dx, 0, z + dz, b).unwrap();
    }
    let p = &mut s.player;
    p.mode = Mode::Wander;
    p.flying = false;
    p.relocate(DVec3::new(x as f64 + 0.5, 0.0, z as f64 + 0.5));
    p.yaw = -25.0_f32.to_radians();
    p.pitch = -5.0_f32.to_radians();
    for (slot, item) in [it::IRON_PICK, it::IRON_BLADE, it::BOW, it::ARROW].into_iter().enumerate() {
        p.pack.slots[slot] = Stack::new(item, if item == it::ARROW { 8 } else { 1 });
    }
    settle(&mut w.t);
    w.t.game.session.place = None;
    w.t.game.session.note = None;
    w.frames(32);
    w.t.shot("01-pick");
    let turn = 1.0_f32.to_radians() / (0.0021 * w.t.game.settings.sensitivity);
    w.look(25.0 * turn, 24.0 * turn, 61);
    w.frames(12);
    w.t.game.input.button(0, true);
    w.frames(8);
    w.t.shot("02-mining");
    w.frames(24);
    w.t.shot("02-chip");
    w.frames(6);
    w.t.game.input.button(0, false);
    assert_eq!(w.t.game.session.sim.world.get(x, 0, z - 2), id::AIR);
    w.frames(26);
    w.t.shot("02-broken");

    // Walk through the opening, change tools and take two practice swings.
    w.t.game.input.key(K::KeyW, true);
    w.key(K::Digit2);
    w.look(0.0, -19.0 * turn, 26);
    w.t.game.input.key(K::KeyW, false);
    w.look(-34.0 * turn, -8.0 * turn, 46);
    assert!(w.t.game.session.sim.player.pack.count(it::FELLSPAR) > 0);
    w.frames(15);
    w.t.shot("03-sword");
    for i in 0..2 {
        w.t.game.input.button(0, true);
        w.frames(8);
        w.t.shot(&format!("03-slash-{i}"));
        w.t.game.input.button(0, false);
        w.look(9.0 * turn, if i == 0 { -18.0 } else { 23.0 }, 31);
    }

    w.key(K::Digit3);
    w.look(24.0 * turn, -3.0 * turn, 49);
    w.t.shot("04-bow");
    w.t.game.input.button(1, true);
    w.look(43.0, 28.0, 56);
    w.frames(22);
    assert_eq!(w.t.game.session.sim.draw, 1.0);
    w.t.shot("04-draw");
    w.t.game.input.button(1, false);
    w.frames(5);
    w.t.shot("04-release");
    assert!(w.t.game.session.sim.creatures.iter().any(|c| c.kind == Kind::Arrow));
    w.frames(48);
    assert_eq!(w.t.game.session.sim.player.pack.count(it::ARROW), 7);
    w.look(-28.0, 172.0, 43);
    center
}

fn pier(center: DVec3, angle: f64, radius: f64, height: f64) -> DVec3 {
    let a = angle.to_radians();
    center.with_y(height) + DVec3::new(-a.sin(), 0.0, a.cos()) * radius
}

fn reef(w: &mut Walk<impl FnMut(&mut [f32])>, bay: DVec3, center: DVec3) {
    // Descend alongside the school. Start the fish on a crossing course
    // and leave their movement, flocking and avoidance to the simulation.
    w.t.game.hud = false;
    let s = &mut w.t.game.session.sim;
    s.days = 0.375;
    s.creatures.clear();
    let dive = bay + DVec3::new(-4.5, 2.7, -2.0);
    s.player.mode = Mode::Shape;
    s.player.flying = true;
    s.player.relocate(dive - DVec3::Y * 1.62);
    view(&mut w.t, dive, 104.0, -21.0);
    settle(&mut w.t);
    for (i, (x, y, z)) in [
        (1.0, -2.0, -2.2),
        (2.7, -2.8, -3.8),
        (3.4, -2.2, -2.6),
        (3.3, -1.8, -0.6),
        (3.7, -1.1, 0.1),
        (2.7, -1.6, 0.6),
        (3.4, -2.3, 1.1),
        (2.9, -1.2, 1.4),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = if i < 3 { Kind::Ribbonray } else { Kind::Glimmerfin };
        let mut c = Creature::new(kind, bay + DVec3::new(x, y, z), 121 + i as u32 * 15);
        c.yaw = 3.1;
        c.mood = Mood::Roam { heading: c.yaw };
        c.mull = 6.0;
        w.t.game.session.sim.creatures.push(c);
    }
    let approach = pier(center, 33.0, 13.0, -2.2);
    let mut submerged = false;
    for i in 0..737 {
        let sink = ease(i as f64 / 249.0);
        let drift = ease(i as f64 / 357.0);
        let tilt = ease((i as f64 - 282.0) / 190.0);
        let eye = dive + DVec3::new(4.5 * drift, -7.3 * sink, 2.0 * drift);
        let yaw = 104.0 + 26.0 * ease(i as f64 / 310.0) - 17.0 * tilt;
        let pitch = -21.0 + 16.0 * sink + 58.0 * tilt;
        let pan = ease((i as f64 - 538.0) / 198.0);
        view(&mut w.t, eye.lerp(approach, pan), yaw - 80.0 * pan, pitch - 5.0 * pan);
        w.frames(1);
        let g = &w.t.game;
        let scene = g.session.camera(0.0, &g.settings);
        if scene.submerged == 1 {
            assert!(i > 0);
            submerged = true;
        } else {
            assert!(!submerged, "left the water during the dive");
        }
        if i == 155 {
            let sim = &g.session.sim;
            for kind in [Kind::Ribbonray, Kind::Glimmerfin] {
                assert!(
                    sim.creatures.iter().any(|c| {
                        let delta = c.pos - scene.eye;
                        c.kind == kind
                            && !c.dead
                            && delta.length() < 10.0
                            && delta.normalize_or_zero().dot(sim.player.look()) > 0.85
                    }),
                    "lost sight of {kind:?}"
                );
            }
        }
        if i == 500 {
            assert!(submerged && scene.pitch > 0.85);
            assert!(scene.eye.distance(bay.with_y(-4.6)) < 0.01);
        }
        if [0, 105, 155, 190, 224, 287, 368, 450, 500, 630, 678, 730].contains(&i) {
            w.t.shot(&format!("05-dive-{i:03}"));
        }
    }
}

fn surface(w: &mut Walk<impl FnMut(&mut [f32])>, center: DVec3) {
    // Look up through the moving water at the gable, then surface and
    // drift toward the pier in one take, preserving reflection history.
    let mut surfaced = false;
    for i in 0..416 {
        let frame = i as f64;
        let lift = ease((frame - 76.0) / 209.0);
        let arc = ease(frame / 415.0);
        let angle = 33.0 - 22.0 * arc;
        let radius = 13.0 + 9.0 * lift - 4.0 * ease((frame - 241.0) / 174.0);
        let eye = pier(center, angle, radius, -2.2 + 6.7 * lift);
        view(&mut w.t, eye, angle, 48.0 - 49.0 * ease((frame - 83.0) / 192.0));
        w.frames(1);
        let g = &w.t.game;
        let under = g.session.camera(0.0, &g.settings).submerged == 1;
        if !under && !surfaced {
            assert!(i > 76);
            w.t.shot("06-surface");
            surfaced = true;
        }
        assert!(!surfaced || !under);
        if [0, 120, 160, 225, 281, 415].contains(&i) {
            w.t.shot(&format!("06-rise-{i:03}"));
        }
    }
    assert!(surfaced);
}
