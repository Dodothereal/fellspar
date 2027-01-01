//! Exercise the real book, mouse buttons, pilot controls, renderer and saves.
//! Run with FELLSPAR_STILLS set to a folder to also keep the rendered frames.
use super::*;
use fellspar_core::vehicle::{
    Placement, Vehicle,
    VehicleKind::{self, *},
};
use glam::dvec3;

pub(super) fn driver(t: &Tester) -> Vehicle {
    *t.game.session.sim.fleet.current().expect("boarded through the game")
}

pub(super) fn button(t: &mut Tester, button: usize) {
    t.game.input.button(button, true);
    t.frames(1);
    t.game.input.button(button, false);
    t.frames(1);
}

pub(super) fn choose(t: &mut Tester, kind: VehicleKind, capture: bool) {
    t.press(K::KeyE);
    assert_eq!(t.game.screen, Screen::Satchel);
    let book = BagLayout::new(t.game.ui.size);
    let tab = book.vehicles().mid();
    if capture {
        t.shot("01-shape");
    }
    t.click(tab.x, tab.y);
    let row = VehicleKind::ALL.iter().position(|k| *k == kind).unwrap();
    let at = book.vehicle(row).mid();
    if capture {
        t.game.input.cursor = book.vehicle(2).mid() * t.game.ui.scale;
        t.frames(2);
        t.shot("02-vehicles");
    }
    t.click(at.x, at.y);
    assert_eq!(t.game.screen, Screen::Play);
}

pub(super) fn move_to(t: &mut Tester, at: DVec3) {
    let p = &mut t.game.session.sim.player;
    p.relocate(at);
    p.flying = false;
    p.yaw = 0.0;
    p.pitch = 0.0;
    t.frames(3);
}

/// A marked runway over the normal Surface. All vehicle creation goes
/// through the book, including the three parked at the sides of the strip.
pub(super) fn runway(t: &mut Tester) -> DVec3 {
    let s = &mut t.game.session.sim;
    let c = s.player.pos.floor().as_ivec3();
    let w = &mut s.world;
    let y = (-18..=18).flat_map(|x| (-79..=17).map(move |z| (x, z))).map(|(x, z)| w.sky_at(c.x + x, c.z + z)).max().unwrap() + 1;
    for z in -79i32..=17 {
        for x in -18i32..=18 {
            if z < -9 && x.abs() > 7 {
                continue;
            }
            let tile = match x.abs() {
                7 if z % 8 == 0 => id::MARBLE_POLISHED,
                7 | 18 => id::OCHRE_BRICK,
                6 => id::MARBLE_TILE,
                0 if z < -5 && (-z % 8) < 4 => id::MARBLE_POLISHED,
                0..=5 => id::BASALT_BRICK,
                _ => id::FELL_TILE,
            };
            assert!(w.set(c.x + x, y, c.z + z, tile).is_some());
        }
    }
    dvec3(c.x as f64 + 0.5, y as f64 + 1.0, c.z as f64 + 0.5)
}

#[test]
#[ignore = "requires a graphics adapter, optional FELLSPAR_STILLS"]
fn drive_fly_and_reopen() {
    let root = std::env::temp_dir().join(format!("fellspar-airfield-{}", std::process::id()));
    std::fs::create_dir(&root).expect("fresh private test world");
    let stills = std::env::var_os("FELLSPAR_STILLS").map(PathBuf::from);
    let settings = Settings { detail: 5.0, horizon: 2048.0, show_fps: false, ..Default::default() };
    let mut t = Tester::new(&root, stills, (1600, 900), settings);
    t.game.create("Airfield", "2026", Mode::Shape).unwrap();
    t.game.session.sim.rules.spawns = false;
    assert!(t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    t.game.session.sim.creatures.clear();
    t.game.command("time morning");
    t.game.command("sky clear");
    // Every model fits somewhere in the starting meadow without landscaping.
    let sim = &mut t.game.session.sim;
    sim.player.pitch = 0.0;
    for kind in VehicleKind::ALL {
        let valid = (0..24)
            .filter(|&i| {
                sim.player.yaw = i as f32 * std::f32::consts::TAU / 24.0;
                sim.preview_vehicle(Placement { kind, turns: 0 }).issue.is_none()
            })
            .count();
        println!("{kind:?} fits {valid} of 24 starting directions");
        assert!(valid > 0);
    }
    let base = runway(&mut t);
    move_to(&mut t, base + DVec3::Z * 9.0);
    assert!(t.until(4000, |g| g.session.stream.settled()));
    t.frames(20);

    // Normal items and the held cursor must survive selection unchanged.
    let items = t.game.session.sim.player.pack.slots.clone();
    choose(&mut t, Roadster, true);
    t.press(K::KeyQ);
    t.shot("03-preview");
    t.press(K::Escape);
    assert_eq!(t.game.screen, Screen::Play);
    assert!(t.game.session.sim.fleet.is_empty());
    choose(&mut t, Roadster, false);
    button(&mut t, 1);
    assert_eq!(driver(&t).kind, Roadster);
    assert_eq!(t.game.session.sim.player.pack.slots, items);
    t.game.input.key(K::KeyW, true);
    t.game.input.key(K::KeyR, true);
    t.frames(57);
    assert!(driver(&t).boost && driver(&t).forward_speed() > 15.0);
    t.shot("04-roadster");
    t.game.input.key(K::KeyD, true);
    t.frames(11);
    assert!(driver(&t).at.yaw > 0.02);
    t.press(K::KeyC);
    t.shot("05-nose");
    t.press(K::KeyC);
    let (audio, mut mix) = crate::audio::Audio::offscreen();
    t.game.audio = Some(audio);
    t.frames(1);
    let mut samples = vec![0.0; 24_000];
    mix(&mut samples);
    assert!(samples.iter().any(|s| s.abs() > 0.005));
    t.game.lost_focus();
    // A minimized window does not render a frame to turn the engine off.
    mix(&mut samples);
    assert!(samples[16_000..].iter().all(|&s| s == 0.0));
    t.game.audio = None;
    let stopped = driver(&t).at.pos;
    t.frames(4);
    assert_eq!(driver(&t).at.pos, stopped);
    t.press(K::Escape);
    t.game.input.key(K::Space, true);
    t.frames(90);
    t.game.input.key(K::Space, false);
    assert!(driver(&t).vel.length() < 0.5, "{:?}", driver(&t));
    t.press(K::KeyV);
    assert!(t.game.session.sim.vehicle_target().is_some());
    t.game.input.key(K::ShiftLeft, true);
    t.press(K::KeyV);
    t.game.input.key(K::ShiftLeft, false);
    assert!(t.game.session.sim.fleet.is_empty());

    for (x, z, kind, turns) in [(-14.0, 7.0, Rover, 3), (-9.0, 10.0, Roadster, 3), (11.0, 12.0, Kestrel, 0), (0.0, 10.0, Falcon, 0)] {
        move_to(&mut t, base + dvec3(x, 0.0, z));
        choose(&mut t, kind, false);
        for _ in 0..turns {
            t.press(K::KeyQ);
        }
        let placement = t.game.session.sim.preview_vehicle(Placement { kind, turns });
        assert_eq!(placement.issue, None, "{kind:?}");
        button(&mut t, 0);
        assert!(t.game.session.sim.fleet.current().is_none());
        assert_eq!(t.game.session.sim.fleet.vehicles().last().unwrap().kind, kind);
    }
    move_to(&mut t, base + dvec3(-5.0, 0.0, 16.0));
    t.press(K::KeyF);
    t.game.input.key(K::Space, true);
    t.frames(43);
    t.game.input.key(K::Space, false);
    t.aim(base + dvec3(-2.0, 0.0, 1.0));
    t.press(K::F1);
    t.frames(12);
    t.shot("06-airfield");
    t.press(K::F1);

    // Both parked and subsequently occupied vehicles must survive closing.
    move_to(&mut t, base + dvec3(11.0, 0.0, 8.0));
    t.aim(base + dvec3(11.0, 1.35, 2.0));
    button(&mut t, 1);
    assert_eq!(driver(&t).kind, Kestrel);
    t.game.input.key(K::Space, true);
    t.frames(105);
    t.game.input.key(K::Space, false);
    t.frames(45);
    assert!(driver(&t).at.pos.y > base.y + 7.0 && driver(&t).vel.y.abs() < 0.25, "{:?}", driver(&t));
    t.game.input.look = vec2(-85.0, 150.0);
    t.frames(9);
    t.game.input.button(0, true);
    button(&mut t, 1);
    t.frames(4);
    assert!(driver(&t).reload > 0.5 && driver(&t).heat > 0.0);
    assert!(t.game.session.sim.fleet.shots().iter().any(|shot| shot.rocket));
    t.shot("07-kestrel");
    t.game.input.button(0, false);
    t.game.input.key(K::ShiftLeft, true);
    assert!(t.until(260, |g| g.session.sim.fleet.current().unwrap().grounded));
    t.game.input.key(K::ShiftLeft, false);
    t.press(K::KeyV);
    assert!(t.game.session.sim.fleet.current().is_none());

    move_to(&mut t, base + DVec3::Z * 8.0);
    t.aim(base + DVec3::Y);
    t.press(K::KeyV);
    assert_eq!(driver(&t).kind, Falcon);
    t.shot("08-runway");
    t.game.input.key(K::KeyW, true);
    t.game.input.key(K::Space, true);
    t.frames(140);
    assert!(driver(&t).at.pos.y > base.y + 8.0 && driver(&t).gear < 0.3);
    t.game.input.key(K::Space, false);
    t.game.input.key(K::KeyA, true);
    t.press(K::KeyX);
    t.frames(35);
    t.game.input.button(0, true);
    t.game.input.button(1, true);
    t.frames(5);
    let jet = driver(&t);
    assert!(jet.at.bank.abs() > 0.4 && jet.vel.length() > 36.0 && jet.heat > 0.0 && jet.reload > 0.5);
    t.shot("09-falcon");
    t.game.input.release_all();
    t.press(K::KeyC);
    t.shot("09b-falcon-nose");
    t.press(K::KeyM);
    assert!(t.until(1000, Game::map_ready));
    t.shot("09c-parked");
    t.press(K::KeyM);
    let jet = driver(&t);
    t.game.leave();
    assert_eq!(t.game.screen, Screen::Title);
    t.press(K::Enter);
    assert!(t.until(8000, |g| g.screen == Screen::Play));
    assert_eq!(t.game.session.sim.fleet.vehicles().len(), 4);
    assert_eq!(driver(&t).kind, Falcon);
    assert!(driver(&t).at.pos.distance(jet.at.pos) < 3.0);
    t.frames(15);
    assert!(driver(&t).at.pos.distance(jet.at.pos) > 7.0);
    t.press(K::KeyV);
    assert!(t.game.session.sim.player.flying && t.game.session.sim.fleet.current().is_none());
    // A Shape pilot can launch from open sky even with no runway below.
    t.game.session.sim.player.pitch = 0.0;
    t.game.session.sim.player.yaw += std::f32::consts::PI;
    choose(&mut t, Kestrel, false);
    assert!(t.until(3000, |g| g.session.stream.settled()));
    t.shot("09d-launch");
    button(&mut t, 1);
    assert_eq!(driver(&t).kind, Kestrel);
    assert!(!driver(&t).grounded);
    drop(t);
    std::fs::remove_dir_all(root).unwrap();
}

/// A solid embankment and a glass-fronted workshop behind a parked target.
/// The central section crosses a column boundary on the fixed seed.
pub(super) fn range(t: &mut Tester, base: DVec3) {
    let c = base.floor().as_ivec3();
    let w = &mut t.game.session.sim.world;
    for z in -50..=-23 {
        for x in -12i32..=12 {
            for y in -7..=if x.abs() > 7 { -1 } else { -2 } {
                w.set(c.x + x, c.y + y, c.z + z, if y == -1 { id::FELL_TILE } else { id::FELLSTONE });
            }
        }
    }
    for x in -10i32..=10 {
        for y in 0..=7 {
            let state = match (x.abs(), y) {
                (_, 0 | 6) => id::MARBLE_TILE,
                (0 | 5 | 10, _) => id::BASALT_PILLAR,
                (_, 2..=4) => id::GLASS,
                (_, 7) => id::CLAY_ROOF,
                _ => id::OCHRE_BRICK,
            };
            w.set(c.x + x, c.y + y, c.z - 41, state);
        }
        for z in -46..=-40 {
            w.set(c.x + x, c.y + 7, c.z + z, id::CLAY_ROOF);
            if x.abs() == 10 && z != -41 {
                for y in 0..7 {
                    w.set(c.x + x, c.y + y, c.z + z, id::OCHRE_BRICK);
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a graphics adapter, optional FELLSPAR_STILLS"]
fn guided_rockets_destroy_builds_and_save_the_crater() {
    let root = std::env::temp_dir().join(format!("fellspar-range-{}", std::process::id()));
    std::fs::create_dir(&root).expect("fresh private test world");
    let stills = std::env::var_os("FELLSPAR_STILLS").map(PathBuf::from);
    let settings = Settings { detail: 5.0, horizon: 2048.0, show_fps: false, zoom: 1.5, ..Default::default() };
    let mut t = Tester::new(&root, stills, (1280, 720), settings);
    t.game.create("Target range", "2026", Mode::Shape).unwrap();
    t.game.session.sim.rules.spawns = false;
    assert!(t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    t.game.session.sim.creatures.clear();
    t.game.command("time morning");
    let base = runway(&mut t);
    range(&mut t, base);
    move_to(&mut t, base - DVec3::Z * 32.0);
    assert!(t.until(4000, |g| g.session.stream.settled()));
    choose(&mut t, Rover, false);
    button(&mut t, 0);
    assert_eq!(t.game.session.sim.fleet.vehicles().len(), 1);
    move_to(&mut t, base + DVec3::Z * 6.0);
    // Type-to-search must trigger the same one-shot placement.
    t.press(K::KeyE);
    t.game.input.text.push_str("roadster");
    t.frames(3);
    t.shot("10-vehicle-search");
    let row = BagLayout::new(t.game.ui.size).vehicle(0).mid();
    t.click(row.x, row.y);
    button(&mut t, 1);
    assert_eq!(driver(&t).kind, Roadster);
    assert_eq!(driver(&t).rockets, 2);
    t.press(K::KeyG);
    t.game.input.look = vec2(0.0, -52.0);
    t.frames(35);
    assert!(t.game.session.sim.fleet.track().is_none());
    t.press(K::KeyG);
    t.frames(5);
    assert!(!t.game.session.sim.fleet.track().expect("visible vehicle").locked());
    t.shot("11-tracking");
    t.game.input.key(K::KeyZ, true);
    t.frames(26);
    assert!(t.game.session.sim.fleet.track().unwrap().locked());
    t.shot("12-lock");
    let c = base.floor().as_ivec3();
    let centre = |g: &Game| g.session.sim.world.get(c.x, c.y - 2, c.z - 36);
    assert_eq!(centre(&t.game), id::FELLSTONE);
    // A very short click, even between two physics steps, fires once.
    t.game.input.button(1, true);
    t.frame(0.001);
    t.game.input.button(1, false);
    t.frames(13);
    assert_eq!(t.game.session.sim.fleet.shots().len(), 1);
    assert!(t.game.session.sim.fleet.shots()[0].tracking.is_some());
    t.shot("13-missile");
    assert!(t.until(45, |g| g.session.sim.fleet.vehicles().len() == 1));
    t.frames(8);
    assert_eq!(driver(&t).rockets, 1);
    assert_eq!(centre(&t.game), id::AIR);
    assert_eq!(t.game.session.sim.world.get(c.x, c.y + 2, c.z - 41), id::AIR);
    t.shot("14-blast");
    t.frames(42);
    t.shot("15-smoke");
    t.game.input.key(K::KeyZ, false);
    t.press(K::KeyV);
    let p = &mut t.game.session.sim.player;
    p.relocate(base + dvec3(5.0, 8.0, -26.0));
    p.flying = true;
    t.aim(base + dvec3(0.0, 0.0, -37.0));
    t.press(K::F1);
    assert!(t.until(5000, |g| g.session.stream.settled()));
    t.frames(120);
    t.shot("16-crater");
    t.press(K::F1);
    t.game.leave();
    assert_eq!(t.game.screen, Screen::Title);
    t.press(K::Enter);
    assert!(t.until(6000, |g| g.screen == Screen::Play));
    assert_eq!(centre(&t.game), id::AIR);
    assert_eq!(t.game.session.sim.world.get(c.x, c.y + 2, c.z - 41), id::AIR);
    assert_eq!(t.game.session.sim.world.get(c.x + 10, c.y + 2, c.z - 41), id::BASALT_PILLAR);
    assert_eq!(t.game.session.sim.fleet.vehicles().len(), 1);
    assert!(t.game.session.sim.fleet.shots().is_empty());
    t.game.command("mode wander");
    t.press(K::KeyE);
    let tab = BagLayout::new(t.game.ui.size).vehicles().mid();
    t.click(tab.x, tab.y);
    t.game.input.text.push_str("rocket");
    t.frames(3);
    t.shot("17-wander");
    assert_eq!(t.game.screen, Screen::Satchel);
    assert_eq!(t.game.session.sim.fleet.vehicles().len(), 1);
    drop(t);
    std::fs::remove_dir_all(root).unwrap();
}
