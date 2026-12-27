//! A second camera route through a temporary world. Start with naturally
//! spawned animals, then place a small cast in known habitats. Only initial
//! conditions are staged. All subsequent poses and motions belong to the game.
mod boathouse;

use super::*;
use fellspar_core::creature::{Creature, Mood};
use fellspar_core::worldgen::surface::{Biome, find_biome};

impl<F: FnMut(&mut [f32])> Walk<F> {
    /// Start a shot in Shape mode, letting streaming and exposure settle
    /// before recording. Skipped loading frames stay out of both tracks.
    fn vantage(&mut self, eye: DVec3, yaw: f32, pitch: f32, days: f64) {
        let g = &mut self.t.game;
        g.hud = false;
        g.session.release_zoom();
        g.session.sim.creatures.clear();
        g.session.sim.days = days;
        let p = &mut g.session.sim.player;
        p.mode = Mode::Shape;
        p.flying = true;
        p.relocate(eye - DVec3::Y * 1.62);
        p.yaw = yaw.to_radians();
        p.pitch = pitch.to_radians();
        g.renderer.cut();
        self.t.frames(2);
        assert!(self.t.until(5000, |g| g.session.stream.settled()));
        self.t.frames(25);
        assert_eq!(self.t.game.screen, Screen::Play);
    }

    fn introduce(&mut self, kind: Kind, pos: DVec3, heading: f32, seed: u32) {
        let mut c = Creature::new(kind, pos, seed);
        c.yaw = heading;
        c.mull = 5.0;
        if c.kind.traits().flies || c.kind.traits().swims {
            c.mood = Mood::Roam { heading };
        }
        self.t.game.session.sim.creatures.push(c);
    }

    /// Keep a moving subject in the frame with a damped pan. Allow
    /// headroom for wings and ears and remain continuous across north.
    fn follow(&mut self, kind: Kind, height: f64, n: usize, label: &str) {
        use std::f32::consts::{PI, TAU};
        let mut start = None;
        for i in 0..n {
            let sim = &mut self.t.game.session.sim;
            let c = sim.creatures.iter().find(|c| c.kind == kind && !c.dead).unwrap();
            let origin = *start.get_or_insert(c.pos);
            let d = c.pos + DVec3::Y * height - sim.player.eye();
            let p = &mut sim.player;
            let k = if i == 0 && kind != Kind::Bramblehart { 1.0 } else { 0.095 };
            p.yaw += ((d.x.atan2(-d.z) as f32 - p.yaw + PI).rem_euclid(TAU) - PI) * k;
            p.pitch += ((d.y / d.length()).asin() as f32 - p.pitch) * k;
            if i + 1 == n && (kind.traits().flies || kind.traits().swims) {
                assert!(origin.distance(c.pos) > 0.75, "{kind:?} never moved");
            }
            self.frames(1);
            if [16, n / 2, n - 1].contains(&i) { self.t.shot(&format!("{label}-{i:03}")); }
        }
    }
}

#[test]
#[ignore = "requires a GPU and exercises wildlife, zoom, handheld gear and water"]
fn along_the_tide() {
    let (root, mut w) = prepare();
    w.t.game.settings.show_fps = false;
    w.t.game.create("Whitewater", "2026", Mode::Wander).unwrap();
    assert!(w.t.until(8000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    w.t.frames(24);
    let s = &mut w.t.game.session.sim;
    s.rules.spawns = false;
    let p = &mut s.player;
    p.pack.slots[0] = Stack::EMPTY;
    for (i, id) in [it::IRON_BLADE, it::IRON_PICK, it::BOW, it::ARROW].into_iter().enumerate() {
        p.pack.slots[i + 1] = Stack::new(id, if id == it::ARROW { 8 } else { 1 });
    }
    assert!(s.creatures.iter().any(|c| c.kind == Kind::Bramblehart));
    w.frames(40);
    w.t.shot("01-meadow");
    w.t.game.input.key(K::KeyW, true);
    w.frames(89);
    w.t.game.input.key(K::KeyW, false);
    w.frames(13);
    w.t.game.input.key(K::KeyZ, true);
    w.follow(Kind::Bramblehart, 1.36, 174, "02-hart");
    w.t.game.input.key(K::KeyZ, false);
    w.frames(24);
    // Take the practice shot away from the animals.
    w.look(-287.0, -89.0, 52);
    for (key, name) in [(K::Digit2, "03-blade"), (K::Digit3, "04-pick")] {
        w.key(key);
        w.look(-55.0, 34.0, 41);
        w.t.shot(name);
        w.t.game.input.button(0, true);
        w.frames(8);
        w.t.shot(&format!("{name}-swing"));
        w.t.game.input.button(0, false);
        w.frames(36);
    }
    w.key(K::Digit4);
    w.look(68.0, -50.0, 38);
    w.t.game.input.button(1, true);
    w.frames(73);
    assert_eq!(w.t.game.session.sim.draw, 1.0);
    w.t.shot("05-bow");
    w.t.game.input.button(1, false);
    w.frames(37);
    assert_eq!(w.t.game.session.sim.player.pack.count(it::ARROW), 7);

    let (x, z) = find_biome(w.t.game.session.sim.world.generator.seed, Biome::Frostfell, 0, 0, 40000).unwrap();
    let snow = DVec3::new(x as f64 + 0.5, 170.0, z as f64 + 0.5);
    w.vantage(snow, 0.0, -60.0, 0.36);
    let land = &w.t.game.session.sim.world;
    let ground = |x, z| land.sky_at(x, z);
    let (x, z) = (-72..=72).flat_map(|k| (-72..=72).map(move |j| (x+j, z+k)))
        .filter(|&(x,z)| {
            let y = ground(x,z);
            matches!(id_of(land.get(x, y-1, z)), id::SNOW_SWARD | id::SNOW | id::SNOW_COVER) &&
                land.get(x,y,z) == id::AIR && (-1..=1).all(|dx| (-1..=5).all(|dz| ground(x+dx,z+dz) <= y))
        }).min_by_key(|&(u, v)| (u-x).pow(2) + (v-z).pow(2)).expect("snow clearing");
    let den = DVec3::new(x as f64 + 0.5, ground(x,z) as f64, z as f64 + 0.5);
    println!("fox clearing {den:?}");
    w.vantage(den + DVec3::new(0.0, 1.74, 4.65), 0.0, -15.0, 0.36);
    w.introduce(Kind::Frostfox, den, 2.30, 55);
    w.t.game.input.key(K::KeyZ, true);
    w.t.frames(18);
    w.follow(Kind::Frostfox, 0.42, 213, "06-fox");
    w.t.game.input.key(K::KeyZ, false);

    let bay = DVec3::new(-319.5, 4.0, -895.5);
    w.vantage(bay, -12.0, -8.0, 0.38);
    w.look(213.0, 47.0, 185);
    w.t.shot("07-island");
    w.vantage(bay, 0.0, 1.0, 0.38);
    w.introduce(Kind::Sailwing, bay + DVec3::new(-5.4, 0.8, -8.0), 1.72, 299);
    w.t.game.input.key(K::KeyZ, true);
    w.follow(Kind::Sailwing, 0.24, 199, "08-flight");
    w.t.game.input.key(K::KeyZ, false);

    let dive = bay.with_y(-1.3) + DVec3::new(4.0, 0.0, -4.0);
    w.vantage(dive, 0.0, -3.0, 0.38);
    for (i, (x, y, z)) in [(-1.4, -1.2, -2.8), (-3.3, -1.6, -4.5), (-4.2, -2.1, -3.1)].into_iter().enumerate() {
        w.introduce(Kind::Ribbonray, dive + DVec3::new(x, y, z), 1.55, 121 + i as u32 * 15);
    }
    w.t.game.settings.magnification = 2.5;
    w.t.game.input.key(K::KeyZ, true);
    w.follow(Kind::Ribbonray, 0.18, 188, "09-school");
    w.t.game.input.key(K::KeyZ, false);
    w.frames(15);
    let pitch = w.t.game.session.sim.player.pitch;
    w.look(-140.0, (pitch - 1.26) / 0.0021, 115);
    w.frames(41);
    let g = &w.t.game;
    let scene = g.session.camera(0.0, &g.settings);
    assert_eq!(scene.submerged, 1);
    assert!(scene.pitch > 0.8);
    w.t.shot("10-window");
    let center = boathouse::build(&mut w.t.game.session.sim.world);
    // See the gable through the surface, then rise past the waterline in
    // one take. Keep normal camera history and reflection caches running.
    let shore = 34.5f64.to_radians();
    let outward = DVec3::new(-shore.sin(), 0.0, shore.cos());
    w.vantage(center.with_y(-1.9) + outward * 12.5, 34.5, 52.0, 0.744);
    let mut crossed = false;
    for i in 0..156 {
        let t = i as f64 / 155.0;
        let rise = t * t * (3.0 - 2.0 * t);
        let pan = ((t - 0.17) / 0.83).clamp(0.0, 1.0);
        let eye = center.with_y(-1.9 + 4.9 * rise) + outward * (12.5 + 13.5 * rise);
        let p = &mut w.t.game.session.sim.player;
        p.relocate(eye - DVec3::Y * 1.62);
        p.flying = true;
        p.pitch = (52.0 - 54.2 * (pan * pan * (3.0 - 2.0 * pan))).to_radians() as f32;
        w.frames(1);
        let g = &w.t.game;
        let submerged = g.session.camera(0.0, &g.settings).submerged == 1;
        if i == 0 { assert!(submerged); }
        if !submerged && !crossed {
            w.t.shot("10-surface");
            crossed = true;
        } else if crossed {
            assert!(!submerged);
        }
        if [9, 48, 96, 150].contains(&i) { w.t.shot(&format!("10-rise-{i:03}")); }
    }
    assert!(crossed);
    for i in 0..210 {
        let t = i as f64 / 209.0;
        let a = (34.5 - 23.0 * t).to_radians();
        let radius = 26.0 - 10.0 * t;
        let p = &mut w.t.game.session.sim.player;
        let eye = center + DVec3::new(-radius * a.sin(), -1.5 + 3.8 * t, radius * a.cos());
        p.relocate(eye - DVec3::Y * 1.62);
        p.flying = true;
        p.yaw = a as f32;
        p.pitch = ((center.y - 2.5 * (1.0 - t) - eye.y) / radius).atan() as f32;
        w.frames(1);
        if [12, 100, 207].contains(&i) { w.t.shot(&format!("10-house-{i:03}")); }
    }
    w.vantage(bay + DVec3::Z * 7.0, -105.0, 12.0, 1.04);
    w.look(171.0, -79.0, 193);
    w.t.shot("11-moon");
    w.frames(33);
    w.finish(&root, "Fellspar-tide.mp4");
    std::fs::remove_dir_all(&root).unwrap();
}
