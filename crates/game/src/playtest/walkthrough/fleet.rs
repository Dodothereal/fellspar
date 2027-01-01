//! Record real input and the stereo mix. Cuts skip world loading and walking
//! between takes. Like ordinary play, all four vehicles come from the book.
use super::*;
use crate::playtest::vehicles::{button, choose, driver, move_to, range, runway};
use fellspar_core::vehicle::{Placement, VehicleKind::*};
use glam::dvec3;

fn open(t: &mut Tester, name: &str) {
    t.game.create(name, "2026", Mode::Shape).unwrap();
    t.game.session.sim.rules.spawns = false;
    assert!(t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    t.game.session.sim.creatures.clear();
    t.game.command("time morning");
    t.game.command("sky clear");
}

#[test]
#[ignore = "requires a GPU, optional FELLSPAR_CAPTURE and FFmpeg for video"]
fn fleet_showcase() {
    let (root, mut w) = prepare();
    w.t.game.settings.show_fps = false;
    open(&mut w.t, "Ridge road");
    // Start in an untouched meadow. Find a heading with enough open ground.
    let sim = &mut w.t.game.session.sim;
    sim.player.pitch = 0.0;
    assert!((0..24).any(|i| {
        sim.player.yaw = i as f32 * std::f32::consts::TAU / 24.0;
        sim.preview_vehicle(Placement { kind: Rover, turns: 0 }).issue.is_none()
    }));
    w.t.frames(6);
    w.key(K::KeyE);
    let book = BagLayout::new(w.t.game.ui.size);
    w.click(book.vehicles(), 15);
    w.click(book.vehicle(1), 46);
    w.frames(45);
    w.t.game.input.button(1, true);
    w.frames(2);
    w.t.game.input.button(1, false);
    assert_eq!(driver(&w.t).kind, Rover);
    let start = driver(&w.t).at.pos;
    w.look(-570.0, 60.0, 104);
    w.key(K::KeyB);
    w.t.game.input.key(K::KeyW, true);
    w.frames(69);
    w.t.shot("drive-rover");
    w.frames(63);
    assert!(driver(&w.t).at.pos.distance(start) > 5.0);
    w.t.game.input.release_all();
    w.t.game.leave();

    open(&mut w.t, "Airfield");
    let base = runway(&mut w.t);
    move_to(&mut w.t, base + DVec3::Z * 9.0);
    assert!(w.t.until(4000, |g| g.session.stream.settled()));
    choose(&mut w.t, Roadster, false);
    button(&mut w.t, 1);
    w.look(680.0, 48.0, 102);
    w.t.game.input.key(K::KeyW, true);
    w.t.game.input.key(K::KeyR, true);
    w.frames(69);
    w.key(K::KeyC);
    w.frames(40);
    assert!(driver(&w.t).vel.length() > 25.0);
    w.key(K::KeyC);
    w.t.game.input.release_all();
    w.t.game.input.key(K::Space, true);
    w.t.game.input.key(K::KeyD, true);
    w.frames(26);
    w.t.shot("drive-drift");
    w.t.game.input.key(K::KeyD, false);
    w.frames(80);
    w.t.game.input.release_all();
    w.t.press(K::KeyV);
    w.t.game.input.key(K::ShiftLeft, true);
    w.t.press(K::KeyV);
    w.t.game.input.release_all();
    assert!(w.t.game.session.sim.fleet.is_empty());

    move_to(&mut w.t, base + dvec3(11.0, 0.0, 12.0));
    choose(&mut w.t, Kestrel, false);
    button(&mut w.t, 1);
    w.t.game.input.key(K::Space, true);
    w.frames(145);
    w.t.game.input.key(K::Space, false);
    w.t.game.input.key(K::KeyD, true);
    w.look(-200.0, 154.0, 42);
    w.t.game.input.key(K::KeyD, false);
    w.frames(74);
    assert!(driver(&w.t).at.pos.y > base.y + 8.0);
    w.t.game.input.button(0, true);
    w.frames(35);
    w.t.game.input.button(1, true);
    w.frames(10);
    w.t.game.input.release_all();
    w.t.shot("flight-kestrel");
    w.frames(74);
    w.t.press(K::KeyV);

    move_to(&mut w.t, base + DVec3::Z * 10.0);
    choose(&mut w.t, Falcon, false);
    button(&mut w.t, 1);
    w.t.game.input.key(K::KeyW, true);
    w.t.game.input.key(K::Space, true);
    w.frames(169);
    w.t.game.input.key(K::Space, false);
    w.t.game.input.key(K::KeyD, true);
    w.key(K::KeyX);
    w.frames(53);
    assert!(driver(&w.t).at.bank.abs() > 0.4 && driver(&w.t).gear < 0.1);
    w.t.shot("flight-falcon");
    w.t.game.input.key(K::KeyD, false);
    w.t.game.input.key(K::KeyR, true);
    w.frames(106);
    assert!(driver(&w.t).boost);
    w.t.game.input.release_all();
    w.key(K::KeyC);
    w.frames(54);
    w.key(K::KeyC);
    w.t.game.input.key(K::KeyA, true);
    w.frames(54);
    w.t.game.input.release_all();
    w.t.game.leave();

    // Approach a glass workshop with a parked truck in front of it.
    open(&mut w.t, "Firing range");
    let base = runway(&mut w.t);
    range(&mut w.t, base);
    move_to(&mut w.t, base - DVec3::Z * 32.0);
    choose(&mut w.t, Rover, false);
    button(&mut w.t, 0);
    move_to(&mut w.t, base + DVec3::Z * 6.0);
    choose(&mut w.t, Roadster, false);
    button(&mut w.t, 1);
    w.t.press(K::KeyG);
    w.look(0.0, -52.0, 32);
    w.key(K::KeyG);
    w.t.game.input.key(K::KeyZ, true);
    w.frames(48);
    assert!(w.t.game.session.sim.fleet.track().unwrap().locked());
    w.t.shot("range-guidance");
    w.t.game.input.button(1, true);
    w.frames(3);
    w.t.game.input.button(1, false);
    w.frames(30);
    w.t.shot("range-blast");
    w.frames(112);
    assert_eq!(w.t.game.session.sim.fleet.vehicles().len(), 1);
    w.t.game.input.release_all();
    w.t.press(K::KeyV);
    let p = &mut w.t.game.session.sim.player;
    p.relocate(base + dvec3(5.0, 8.0, -26.0));
    p.flying = true;
    w.t.aim(base + dvec3(0.0, 0.0, -37.0));
    w.t.press(K::F1);
    w.t.game.input.key(K::KeyA, true);
    w.look(290.0, 25.0, 65);
    w.t.game.input.release_all();
    w.frames(43);
    w.finish(&root, "fleet.mp4");
    std::fs::remove_dir_all(root).unwrap();
}
