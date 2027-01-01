//! Drop the needle via the real use button. No menu or mixer state is
//! injected, even for the first locked sleeve or a silent audio device.
use super::*;
use crate::audio::{Audio, records::DISCS};

pub(crate) fn listening_room(t: &mut Tester) -> (i32, i32, i32) {
    let [x, y, z] = t.platform();
    let sim = &mut t.game.session.sim;
    let world = &mut sim.world;
    for dx in -6..=6 {
        for dz in -5..=4 {
            world.set(x + dx, y, z + dz, id::DUSK_PLANK);
        }
    }
    for dx in -4i32..=4 {
        let b = if dx.abs() == 3 { id::LANTERN_LOG } else { id::BOOKSHELF };
        world.set(x + dx, y + 1, z - 4, b);
        if dx.abs() == 3 {
            for dy in 2..6 {
                world.set(x + dx, y + dy, z - 4, id::LANTERN_LOG);
            }
        }
        world.set(x + dx, y + 6, z - 4, id::LANTERN_PLANK);
    }
    for dx in -2i32..=2 {
        world.set(
            x + dx,
            y + 1,
            z - 2,
            if dx.abs() == 2 {
                id::BOOKSHELF
            } else {
                id::LANTERN_PLANK
            },
        );
        if dx.abs() == 2 {
            world.set(x + dx, y + 2, z - 2, id::LANTERN_WARM);
        }
    }
    sim.days = 0.41;
    sim.player.held = 0;
    sim.player.pack.slots[0] = Stack::new(id::GRAMOPHONE, 1);
    let at = (x, y + 2, z - 2);
    t.aim(point(at));
    t.frames(10);
    t.game.input.button(1, true);
    t.frames(2);
    t.game.input.button(1, false);
    t.frames(15);
    assert_eq!(id_of(t.game.session.sim.world.get(at.0, at.1, at.2)), id::GRAMOPHONE);
    let player = &mut t.game.session.sim.player;
    player.pack.slots[0] = Stack::EMPTY;
    player.relocate(point((x, y + 1, z)) + DVec3::new(0.75, 0.0, -0.5));
    t.aim(point(at) + DVec3::Y * 0.43);
    t.frames(12);
    at
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn listening_at_home() {
    let root = std::env::temp_dir().join(format!("fellspar-records-{}", std::process::id()));
    std::fs::create_dir(&root).expect("fresh world");
    let out = std::env::var_os("FELLSPAR_ADVENTURE_SHOTS").map(PathBuf::from);
    let settings = Settings {
        detail: 4.0,
        wildlife: 0,
        show_fps: false,
        music: 1.0,
        volume: 1.0,
        effects: 0.0,
        ambience: 0.0,
        ..Settings::default()
    };
    let mut t = Tester::new(&root, out, (1600, 900), settings);
    t.game.create("Listening post", "2026", Mode::Wander).unwrap();
    t.game.session.sim.rules.spawns = false;
    assert!(t.until(5000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    let at = listening_room(&mut t);
    t.press(K::F1);
    t.frames(20);
    t.shot("gramophone");
    t.press(K::F1);
    let (audio, mut mix) = Audio::offscreen();
    t.game.audio = Some(audio);
    use_block(&mut t, at);
    assert_eq!(t.game.screen, Screen::Records(at));
    let tick = t.game.session.sim.tick;
    let locked = DISCS.iter().position(|d| d.gate == Some(Ruin::StarfallPalace)).unwrap();
    for _ in locked..DISCS.len() {
        t.press(K::ArrowUp);
    }
    assert_eq!(t.game.session.disc, locked);
    t.press(K::Enter);
    assert_eq!(t.game.session.playing, None);
    t.shot("gramophone-locked");
    t.game.input.wheel = -(DISCS.len() as f32 - locked as f32 + 1.0);
    t.frames(2);
    assert_eq!(t.game.session.disc, 1);
    t.press(K::Enter);
    assert_eq!(t.game.session.playing, Some((at, 1)));
    assert_eq!(t.game.session.sim.tick, tick);
    let mut music = vec![0.0; 2 * 48_000];
    mix(&mut music);
    assert!(music.iter().all(|v| v.is_finite()));
    assert!(music.iter().any(|v| v.abs() > 0.001));
    t.shot("gramophone-playing");
    t.press(K::ArrowDown);
    t.press(K::Escape);
    assert_eq!(t.game.session.playing, Some((at, 1)));
    t.frames(37);
    use_block(&mut t, at);
    assert_eq!(t.game.session.disc, 1);
    t.press(K::Space);
    assert!(t.game.session.playing.is_none());
    t.game.session.sim.player.mode = Mode::Shape;
    t.game.input.wheel = (1 + DISCS.len() - locked) as f32;
    t.frames(2);
    t.press(K::Enter);
    assert_eq!(t.game.session.playing, Some((at, locked)));
    t.shot("gramophone-collection");
    t.game.lost_focus();
    assert_eq!(t.game.screen, Screen::Pause);
    t.press(K::Escape);
    assert_eq!(t.game.screen, Screen::Play);
    t.game.session.sim.world.set(at.0, at.1, at.2, id::AIR);
    t.frames(2);
    assert!(t.game.session.playing.is_none());
    drop(t);
    std::fs::remove_dir_all(&root).unwrap();
}
