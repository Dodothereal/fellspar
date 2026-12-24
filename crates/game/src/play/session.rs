//! A world being played: the simulation plus everything needed to show it.

use super::particles::Particles;
use super::settings::Settings;
use crate::audio::{Air, Audio, Cue, music::Mood};
use crate::models::{self, HandPose, Pose};
use crate::paint::{items::Skin, skin_layer};
use crate::render::Scene;
use crate::render::actors::{Stage, UNLIT, WHOLE, all_faces, light, rgb};
use fellspar_core::block::{self, Sound, id, id_of, reg};
use fellspar_core::creature::{Creature, Kind};
use fellspar_core::item::{Stack, Use, it};
use fellspar_core::player::{Intent, Mode, Player};
use fellspar_core::save::{Header, Vault};
use fellspar_core::sim::{DT, Event, Sim};
use fellspar_core::stream::{EditSource, StreamConfig, Streamer};
use fellspar_core::tex::Tex;
use fellspar_core::world::World;
use fellspar_core::chunk::ColPos;
use fellspar_core::worldgen::Generator;
use fellspar_core::worldgen::column::generate;
use fellspar_core::worldgen::far::Skyline;
use fellspar_core::worldgen::surface::{Biome, surface};
use glam::{DVec3, Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use std::io;
use std::path::Path;
use std::sync::Arc;

/// Movement runs at a fixed rate so it behaves the same at any frame rate.
const MOVE_DT: f64 = 1.0 / 120.0;

pub struct Session {
    pub sim: Sim,
    pub stream: Streamer,
    vault: Option<Arc<Vault>>,
    pub name: String,
    pub seed: u64,
    pub particles: Particles,
    move_left: f64,
    tick_left: f64,
    /// Put the player on the ground once it exists.
    landing: bool,
    swing: Option<f32>,
    raise: f32,
    in_hand: Stack,
    sway: Vec2,
    bob: f32,
    last_step: f32,
    shake: f32,
    exposure: f32,
    lens: f32,
    wash: [f32; 4],
    /// One line of text and the seconds it has left.
    pub note: Option<(String, f32)>,
    pub feed: Vec<(Stack, f32)>,
    pub place: Option<(Biome, f32)>,
    here: Option<Biome>,
    pub named: f32,
    since_save: f32,
    flash: f32,
    /// Seconds since anything hostile was hunting nearby.
    calm: f32,
    pub chart_seen: rustc_hash::FxHashSet<(i32, i32)>,
    /// Saved construction arriving from a background thread.
    built: Option<std::sync::mpsc::Receiver<(ColPos, Skyline)>>,
}

/// A pleasant dry spot near the middle of the world.
fn find_start(g: &Generator) -> DVec3 {
    let mut fallback = DVec3::new(0.5, 90.0, 0.5);
    for i in 0..3000 {
        // Golden-angle spiral outward.
        let (a, r) = (i as f64 * 2.399_963, 14.0 * (i as f64).sqrt());
        let (x, z) = ((a.cos() * r * 2.0).floor(), (a.sin() * r * 2.0).floor());
        let s = surface(g.seed, x + 0.5, z + 0.5, 1.0, 5);
        let b = Biome::from_u8(s.biome[0]);
        let flat = s.h.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        if matches!(b, Biome::Sunmead | Biome::Emberfall | Biome::Duskwood | Biome::Highlands) && s.h[0] > 4.0 && flat.1 - flat.0 < 2.5 {
            fallback = DVec3::new(x + 0.5, s.h[0] as f64 + 1.0, z + 0.5);
            if b == Biome::Sunmead || i > 900 {
                break;
            }
        }
    }
    fallback
}

impl Session {
    fn assemble(sim: Sim, vault: Option<Arc<Vault>>, name: String, seed: u64, set: &Settings, landing: bool) -> Session {
        let source: EditSource = match &vault {
            Some(v) => {
                let v = v.clone();
                Arc::new(move |c| v.apply(c))
            }
            None => Arc::new(|_| 0),
        };
        let config = StreamConfig { detail: set.detail, horizon: set.horizon, ..Default::default() };
        let stream = Streamer::new(config, sim.world.generator.clone(), source);
        Session {
            sim,
            stream,
            vault,
            name,
            seed,
            particles: Particles::default(),
            move_left: 0.0,
            tick_left: 0.0,
            landing,
            swing: None,
            raise: 1.0,
            in_hand: Stack::EMPTY,
            sway: Vec2::ZERO,
            bob: 0.0,
            last_step: 0.0,
            shake: 0.0,
            exposure: 1.0,
            lens: 1.0,
            wash: [0.0; 4],
            note: None,
            feed: Vec::new(),
            place: None,
            here: None,
            named: 0.0,
            since_save: 0.0,
            flash: 0.0,
            calm: 30.0,
            chart_seen: Default::default(),
            built: None,
        }
    }

    pub fn create(dir: &Path, name: &str, seed: u64, mode: Mode, set: &Settings) -> io::Result<Session> {
        let vault = Arc::new(Vault::open(dir)?);
        let world = World::new(seed);
        let start = find_start(&world.generator);
        let mut player = Player::new(start, mode);
        if mode == Mode::Shape {
            for (i, b) in [id::FELL_BRICK, id::LANTERN_PLANK, id::GLASS, id::THATCH, id::LANTERN_WARM, id::MARBLE_TILE].into_iter().enumerate() {
                player.pack.slots[i] = Stack::new(b, 99);
            }
        }
        let sim = Sim::new(world, player);
        let mut s = Session::assemble(sim, Some(vault), name.into(), seed, set, true);
        s.save()?;
        Ok(s)
    }

    pub fn open(dir: &Path, h: Header, set: &Settings) -> io::Result<Session> {
        let vault = Arc::new(Vault::open(dir)?);
        let (name, seed) = (h.name.clone(), h.seed);
        let mut s = Session::assemble(Vault::restore(h), Some(vault.clone()), name, seed, set, false);
        // Rebuild the outlines of everything built here, nearest first, so it
        // appears on the horizon.
        let (send, recv) = std::sync::mpsc::channel();
        let g = s.sim.world.generator.clone();
        let at = ColPos::of_block(s.sim.player.pos.x as i32, s.sim.player.pos.z as i32);
        std::thread::spawn(move || {
            let mut list = vault.edited_columns();
            list.sort_by_key(|p| ((p.x - at.x) as i64).pow(2) + ((p.z - at.z) as i64).pow(2));
            for p in list {
                let mut c = generate(&g, p);
                vault.apply(&mut c);
                if let Some(k) = Skyline::of(&g, &c) {
                    // The world was closed: stop quietly.
                    if send.send((p, k)).is_err() {
                        return;
                    }
                }
            }
        });
        s.built = Some(recv);
        Ok(s)
    }

    /// Scenery behind the title screen.
    pub fn backdrop(seed: u64, set: &Settings) -> Session {
        let world = World::new(seed);
        let start = find_start(&world.generator);
        let mut sim = Sim::new(world, Player::new(start, Mode::Shape));
        sim.days = 0.36;
        Session::assemble(sim, None, String::new(), seed, set, true)
    }

    pub fn is_backdrop(&self) -> bool {
        self.vault.is_none()
    }

    pub fn save(&mut self) -> io::Result<()> {
        self.since_save = 0.0;
        match self.vault.clone() {
            Some(v) => v.save(&self.name, self.seed, &mut self.sim),
            None => Ok(()),
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), 4.5));
    }

    /// Ready to be shown: the ground around the player exists.
    pub fn arrived(&self) -> bool {
        !self.landing && self.sim.world.ready(self.sim.player.pos.x.floor() as i32, self.sim.player.pos.z.floor() as i32) && self.stream.progress() > 0.90
    }

    /// Stream land around a point.
    pub fn stream_at(&mut self, p: DVec3) {
        if let Some(r) = &self.built {
            // A few per frame; each may redraw a piece of the distance.
            for (p, k) in r.try_iter().take(16).collect::<Vec<_>>() {
                self.stream.show_changes(p, k);
            }
        }
        self.stream.update(&mut self.sim.world, p.x, p.z);
        for (_, l) in std::mem::take(&mut self.stream.unloaded) {
            if let (Some(v), true) = (&self.vault, l.unsaved) {
                v.store(&l.col, l.edited);
            }
        }
        if self.landing {
            let p = self.sim.player.pos;
            let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
            if self.sim.world.ready(x, z) {
                if let Some(y) = self.sim.world.ground(x, z) {
                    let p = DVec3::new(p.x, y as f64 + 0.05, p.z);
                    self.sim.player.pos = p;
                    self.sim.player.last = p;
                    self.sim.player.spawn = p;
                    self.sim.player.peak = p.y;
                }
                self.landing = false;
            }
        }
    }

    /// Advance the world by one frame.
    pub fn update(&mut self, dt: f64, want: Intent, audio: &mut Option<Audio>, set: &Settings) {
        let p = &mut self.sim.player;
        if !p.dead {
            self.move_left += dt.min(0.1);
            while self.move_left >= MOVE_DT {
                self.move_left -= MOVE_DT;
                if let Some(drop) = self.sim.player.travel(&self.sim.world, want, MOVE_DT) {
                    self.sim.landed(drop);
                }
            }
        }
        self.tick_left += dt.min(0.25);
        while self.tick_left >= DT {
            self.tick_left -= DT;
            self.sim.step();
        }
        let eye = self.sim.player.eye();
        self.stream_at(eye);
        self.hear(audio);
        self.walk_sounds(audio);
        self.present(dt as f32, audio, set);

        self.since_save += dt as f32;
        if self.since_save > 60.0 {
            if let Err(e) = self.save() {
                self.say(format!("Could not save: {e}"));
            }
        }
    }

    fn walk_sounds(&mut self, audio: &mut Option<Audio>) {
        let p = &self.sim.player;
        let pace = if p.sprinting { 2.6 } else { 2.1 };
        if p.stride - self.last_step > pace {
            self.last_step = p.stride;
            let c = p.pos.floor().as_ivec3();
            // Thin covers sound like themselves, not like what is under them.
            let on = self.sim.world.get(c.x, c.y, c.z);
            let under = if reg().solid(on) || id_of(on) == id::SNOW_COVER { on } else { self.sim.world.get(c.x, (p.pos.y - 0.2).floor() as i32, c.z) };
            if let Some(a) = audio {
                let g = if p.sneaking { 0.25 } else if p.sprinting { 1.0 } else { 0.7 };
                if p.wading.is_some() {
                    a.play(Cue::Step(Sound::Fluid), g, 0.0, 1.0);
                } else if under != id::AIR {
                    a.play(Cue::Step(reg().def(under).sound), g, 0.0, 1.0);
                }
            }
            if self.sim.player.sprinting && under != id::AIR {
                let at = self.sim.player.pos;
                self.particles.chips([at.x.floor() as i32, (at.y - 0.2).floor() as i32, at.z.floor() as i32], 2, under, 3);
            }
        }
    }

    /// Turn simulation events into sound, particles and messages.
    fn hear(&mut self, audio: &mut Option<Audio>) {
        let eye = self.sim.player.eye();
        let right = {
            let y = self.sim.player.yaw as f64;
            DVec3::new(y.cos(), 0.0, y.sin())
        };
        let mut play = |c: Cue, at: Option<DVec3>, gain: f32, pitch: f32| {
            let Some(a) = audio else { return };
            match at {
                None => a.play(c, gain, 0.0, pitch),
                Some(p) => {
                    let d = p - eye;
                    let l = d.length();
                    let fall = (1.0 / (1.0 + (l / 7.0).powi(2))) as f32 * (1.0 - (l / 64.0).min(1.0)) as f32;
                    let pan = (d.dot(right) / l.max(1.5)) as f32;
                    a.play(c, gain * fall, pan, pitch);
                }
            }
        };
        let mid = |p: (i32, i32, i32)| DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.5, p.2 as f64 + 0.5);
        for e in std::mem::take(&mut self.sim.events) {
            match e {
                Event::Broke { at, state } => {
                    play(Cue::Break(reg().def(state).sound), Some(mid(at)), 1.0, 1.0);
                    self.particles.burst([at.0, at.1, at.2], state);
                }
                Event::Placed { at, state } => {
                    play(Cue::Place(reg().def(state).sound), Some(mid(at)), 1.0, 1.0);
                    self.swing = Some(0.0);
                }
                Event::Dug { at, face, state } => {
                    play(Cue::Dig(reg().def(state).sound), Some(mid(at)), 1.0, 1.0);
                    self.particles.chips([at.0, at.1, at.2], face, state, 4);
                    if self.swing.is_none_or(|s| s > 0.75) {
                        self.swing = Some(0.0);
                    }
                }
                Event::Step { .. } => {}
                Event::Landed { drop } => {
                    if drop > 1.4 {
                        play(Cue::Land, None, ((drop - 1.0) / 6.0).clamp(0.2, 1.0) as f32, 1.0);
                        self.particles.dust(self.sim.player.pos, (drop * 1.5) as usize, 1.6, 0xCFC4B0);
                        self.shake = self.shake.max((drop as f32 * 0.03).min(0.3));
                    }
                }
                Event::Hurt => {
                    play(Cue::Hurt, None, 0.9, 1.0);
                    self.wash = [0.75, 0.05, 0.04, 0.60];
                    self.shake = self.shake.max(0.22);
                }
                Event::Died => {
                    play(Cue::Fall, None, 1.0, 1.0);
                    self.sim.fall_apart();
                }
                Event::Ate => play(Cue::Eat, None, 1.0, 1.0),
                Event::Drank => play(Cue::Drink, None, 1.0, 1.0),
                Event::Picked(s) => {
                    play(Cue::Pick, None, 0.8, 1.0);
                    match self.feed.iter_mut().find(|f| f.0.id == s.id) {
                        Some(f) => {
                            f.0.n += s.n;
                            f.1 = 3.0;
                        }
                        None => self.feed.push((s, 3.0)),
                    }
                }
                Event::ToolBroke => {
                    play(Cue::Snap, None, 1.0, 1.0);
                    self.note = Some(("Your tool gave out.".into(), 3.0));
                }
                Event::Voice { kind, at } => play(Cue::Voice(kind), Some(at), 1.0, 1.0),
                Event::Wounded { kind, at } => {
                    play(Cue::Wound(kind), Some(at), 1.0, 1.0);
                    let p = at + DVec3::Y * kind.traits().body.height * 0.6;
                    self.particles.sparks(p, 7, 2.2, 0.8, 0xFFE0C0, 0.35, 0.07, 6.0);
                }
                Event::Slain { kind, at } => {
                    play(Cue::Slain(kind), Some(at), 1.0, 1.0);
                    self.particles.dust(at + DVec3::Y * 0.4, 16, 1.3, 0xD8D4E0);
                    if kind == Kind::Colossus {
                        self.note = Some(("The Colossus comes to rest.".into(), 6.0));
                        self.shake = 0.6;
                    }
                }
                Event::Faded { at } => {
                    play(Cue::Fade, Some(at), 1.0, 1.0);
                    self.particles.dust(at + DVec3::Y, 14, 0.8, 0xC4D6E6);
                }
                Event::Slam { at } => {
                    play(Cue::Slam, Some(at), 1.6, 1.0);
                    self.particles.dust(at, 26, 3.4, 0xB8B2A8);
                    let near = (1.0 - at.distance(eye) / 26.0).max(0.0) as f32;
                    self.shake = self.shake.max(near * 0.8);
                }
                Event::Chime { at, note, wood } => {
                    // The block below decides the timbre.
                    let voice = match reg().def(wood).sound {
                        Sound::Wood => 1,
                        Sound::Metal => 2,
                        Sound::Crystal | Sound::Glass => 3,
                        Sound::Soil | Sound::Sward | Sound::Sand => 4,
                        Sound::Cloth | Sound::Snow => 5,
                        _ => 0,
                    };
                    play(Cue::Chime(voice), Some(mid(at)), 1.5, 2f32.powf((note as f32 - 12.0) / 12.0));
                    let hue = [0xFF7A6A, 0xFFC25A, 0xB8F06A, 0x6AF0D0, 0x7AB0FF, 0xD890FF][note as usize % 6];
                    self.particles.sparks(mid(at) + DVec3::Y * 0.7, 2, 0.2, 1.1, hue, 0.8, 0.09, 0.0);
                }
                Event::Click { at } => play(Cue::Click, Some(mid(at)), 1.0, 1.0),
                Event::Opened { at } => play(Cue::Hinge, Some(mid(at)), 1.0, 1.0),
                Event::Splash { at } => {
                    play(Cue::Splash, Some(at), 1.0, 1.0);
                    self.particles.splash(at, 14);
                }
                Event::Swung => {
                    play(Cue::Swing, None, 1.0, 1.0);
                    self.swing = Some(0.0);
                }
                Event::Shot { at } => play(Cue::Shot, Some(at), 1.0, 1.0),
                Event::Quench { at } => {
                    play(Cue::Quench, Some(mid(at)), 1.0, 1.0);
                    self.particles.dust(mid(at) + DVec3::Y * 0.5, 10, 0.8, 0xE8E8E8);
                }
                Event::Thunder { at } => {
                    self.flash = 1.0;
                    // Sound trails the flash with distance.
                    let far = (at.distance(eye) / 300.0) as f32;
                    play(Cue::Thunder, None, 1.0 - far * 0.6, 1.05 - far * 0.25);
                }
                Event::Teleported => {
                    play(Cue::Warp, None, 1.0, 1.0);
                    let at = self.sim.player.pos + DVec3::Y;
                    self.particles.sparks(at, 40, 2.4, 0.6, 0x8CF2FF, 1.2, 0.08, -0.4);
                }
                Event::Say(s) => self.note = Some((s.into(), 4.5)),
            }
        }
    }

    /// Smooth values that only matter to the eye and ear.
    fn present(&mut self, dt: f32, audio: &mut Option<Audio>, _set: &Settings) {
        let sim = &self.sim;
        let p = &sim.player;
        let eye = p.eye();
        let c = eye.floor().as_ivec3();
        let l = sim.world.light_at(c.x, c.y, c.z);
        let sky = (l & 15) as f32 / 15.0;
        let glow = (l >> 4 & 15).max(l >> 8 & 15).max(l >> 12) as f32 / 15.0;
        let h = sim.days.fract();
        let day = if (0.24..0.76).contains(&h) { 1.0 } else { 0.42 };
        let bright = (sky * day).max(glow * 0.9);
        let goal = 1.0 + (1.0 - bright).powi(2) * 0.95;
        self.exposure += (goal - self.exposure) * (dt * 1.6).min(1.0);
        self.shake = (self.shake - dt * 1.4).max(0.0);
        self.flash = (self.flash - dt * 3.2).max(0.0);
        self.wash[3] = (self.wash[3] - dt * 1.3).max(0.0);
        self.named = (self.named - dt).max(0.0);
        if let Some(n) = &mut self.note {
            n.1 -= dt;
            if n.1 <= 0.0 {
                self.note = None;
            }
        }
        for f in &mut self.feed {
            f.1 -= dt;
        }
        self.feed.retain(|f| f.1 > 0.0);

        if sim.world.ready(c.x, c.z) {
            let b = sim.world.biome_at(c.x, c.z);
            if self.here != Some(b) {
                // Rivers and beaches are seams between places, not places.
                if !matches!(b, Biome::River | Biome::Beach) && self.here.is_some() {
                    self.place = Some((b, 5.0));
                }
                self.here = Some(b);
            }
        }
        if let Some(b) = &mut self.place {
            b.1 -= dt;
            if b.1 <= 0.0 {
                self.place = None;
            }
        }
        // Chart the country as it comes into view.
        let cell = ((p.pos.x / 64.0).floor() as i32, (p.pos.z / 64.0).floor() as i32);
        if !self.chart_seen.contains(&(cell.0 + 7, cell.1)) || !self.chart_seen.contains(&(cell.0 - 7, cell.1)) {
            for dz in -7i32..=7 {
                for dx in -7i32..=7 {
                    if dx * dx + dz * dz <= 52 {
                        self.chart_seen.insert((cell.0 + dx, cell.1 + dz));
                    }
                }
            }
        }

        // Hand.
        let held = p.holding();
        if held.id != self.in_hand.id || held.is_empty() != self.in_hand.is_empty() {
            self.raise -= dt * 7.0;
            if self.raise <= 0.0 {
                self.in_hand = held;
                self.raise = 0.0;
                self.named = 2.2;
            }
        } else {
            self.in_hand = held;
            self.raise = (self.raise + dt * 6.0).min(1.0);
        }
        if let Some(s) = &mut self.swing {
            *s += dt / 0.27;
            if *s >= 1.0 {
                self.swing = None;
            }
        }
        self.sway *= 1.0 - (dt * 9.0).min(1.0);
        let walking = p.contact.floor && p.vel.x.hypot(p.vel.z) > 0.6;
        self.bob += ((walking as i32 as f32) - self.bob) * (dt * 7.0).min(1.0);
        let lens = if p.sprinting && !p.flying { 1.09 } else if p.flying && p.sprinting { 1.14 } else { 1.0 } - sim.draw * 0.16;
        self.lens += (lens - self.lens) * (dt * 9.0).min(1.0);

        self.particles.ambient(&sim.world, eye, sim.night(), dt);
        self.particles.update(&sim.world, dt);

        let hunted = sim.creatures.iter().any(|c| c.kind.traits().hostile && c.mood == fellspar_core::creature::Mood::Hunt && c.pos.distance(p.pos) < 22.0);
        self.calm = if hunted { 0.0 } else { self.calm + dt };
        if let Some(a) = audio {
            let deep = 1.0 - sky;
            let high = ((p.pos.y - 60.0) / 180.0).clamp(0.0, 1.0) as f32;
            let warm = !self.here.is_some_and(|b| b.cold() || b.arid() || b.is_water());
            let night = sim.night();
            a.air(
                Air {
                    wind: (0.16 + high * 0.6 + sim.weather.storm * 0.5) * (1.0 - deep * 0.95),
                    rain: if sim.weather.storm > 0.12 { sim.weather.storm * (0.15 + 0.85 * sky) } else { 0.0 },
                    cave: (deep * 1.3 - 0.3).clamp(0.0, 1.0) * if (p.pos.y as i32) < sim.world.sky_at(c.x, c.z) - 6 { 1.0 } else { 0.2 },
                    under: (p.eyes_in.is_some()) as i32 as f32,
                    crickets: if night && warm && sim.weather.storm < 0.2 { sky } else { 0.0 },
                },
                if self.calm < 5.0 { Mood::Danger } else if deep > 0.75 { Mood::Deep } else if night { Mood::Night } else { Mood::Day },
            );
        }
    }

    /// Let the hand lag behind quick turns.
    pub fn nudge(&mut self, look: Vec2) {
        self.sway = (self.sway + look * vec2(-0.00028, 0.00028)).clamp(Vec2::splat(-0.07), Vec2::splat(0.07));
    }

    pub fn camera(&self, clock: f32, set: &Settings) -> Scene {
        let p = &self.sim.player;
        let k = (self.move_left / MOVE_DT).clamp(0.0, 1.0);
        let mut eye = p.last.lerp(p.pos, k) + DVec3::Y * p.eye_height();
        let mut roll = 0.0;
        let (mut yaw, mut pitch) = (p.yaw, p.pitch);
        if set.bob && !p.flying {
            let s = p.stride * 1.55;
            let right = DVec3::new((p.yaw as f64).cos(), 0.0, (p.yaw as f64).sin());
            eye += right * (s.sin() * 0.040 * self.bob) as f64 - DVec3::Y * (s.cos().abs() * 0.052 * self.bob) as f64;
            roll += s.sin() * 0.0028 * self.bob;
        }
        if self.shake > 0.0 {
            let a = self.shake * self.shake;
            yaw += (clock * 61.0).sin() * 0.05 * a;
            pitch += (clock * 53.0 + 1.0).sin() * 0.05 * a;
            roll += (clock * 47.0 + 2.0).sin() * 0.06 * a;
        }
        if p.hurt > 0.0 {
            roll += (p.hurt * 5.2).sin() * 0.05;
        }
        let w = &self.sim.weather;
        let c = eye.floor().as_ivec3();
        let b = self.sim.world.biome_at(c.x, c.z);
        let cold = b.cold() || eye.y > 190.0;
        let wet = if w.storm > 0.15 && !b.arid() { w.storm } else { 0.0 };
        let mut wash = self.wash;
        if p.dead {
            wash = [0.10, 0.01, 0.02, 0.72];
        } else if p.mode == Mode::Wander && p.health <= 5.0 {
            let beat = 0.22 + 0.12 * (clock * 5.0).sin();
            if beat > wash[3] {
                wash = [0.55, 0.03, 0.03, beat];
            }
        }
        Scene {
            eye,
            yaw,
            pitch,
            roll,
            fov_y: (set.fov * self.lens).to_radians(),
            clock,
            days: self.sim.days,
            wind: w.wind,
            clouds: w.cloud,
            rain: if cold { 0.0 } else { wet },
            snow: if cold { wet } else { 0.0 },
            flash: self.flash * self.flash,
            submerged: match p.eyes_in {
                Some(id::WATER) => 1,
                Some(id::EMBERFLOW) => 2,
                _ => 0,
            },
            exposure: self.exposure,
            horizon: set.horizon as f32,
            wash,
        }
    }

    /// Everything that is not terrain.
    pub fn populate(&self, stage: &mut Stage, scene: &Scene, show_hand: bool) {
        stage.clear();
        let w = &self.sim.world;
        let eye = scene.eye;
        let look = scene.forward();
        let alpha = (self.tick_left / DT).clamp(0.0, 1.0);
        let cam = Quat::from_rotation_y(-scene.yaw) * Quat::from_rotation_x(scene.pitch);

        for c in &self.sim.creatures {
            let pos = c.last.lerp(c.pos, alpha);
            let rel = (pos - eye).as_vec3();
            let size = c.kind.traits().body.height as f32 + 1.0;
            let far = rel.length();
            // Behind the camera or too small to matter
            if far > 150.0 || (far > size * 2.0 && rel.dot(look) < -size) || (!c.kind.is_living() && far > 70.0) {
                continue;
            }
            let at = (pos + DVec3::Y * c.kind.traits().body.height * 0.6).floor().as_ivec3();
            stage.light = light(w.light_at(at.x, at.y, at.z));
            self.draw_creature(stage, c, rel, alpha as f32);
        }
        stage.flags = 0;
        stage.at = Mat4::IDENTITY;
        self.particles.draw(stage, w, eye, cam);
        self.particles.weather(stage, w, eye, scene.clock, scene.rain, scene.snow, cam);
        if show_hand {
            self.draw_target(stage, eye);
            self.draw_hand(stage, scene);
        }
    }

    fn draw_creature(&self, s: &mut Stage, c: &Creature, rel: Vec3, alpha: f32) {
        let turn = |a: f32, b: f32| a + ((b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * alpha;
        let yaw = turn(c.last_yaw, c.yaw);
        match c.kind {
            Kind::Drop => {
                let t = c.age + alpha * 0.05 + (c.seed & 63) as f32;
                let lift = 0.24 + (t * 2.2).sin() * 0.05;
                s.at = Mat4::from_rotation_translation(Quat::from_rotation_y(t * 1.1), rel + vec3(0.0, lift, 0.0));
                let many = if c.item.n > 24 { 3 } else if c.item.n > 1 { 2 } else { 1 };
                for k in 0..many {
                    let o = k as f32 * 0.07;
                    s.joint(vec3(o, o * 0.6, o), Quat::IDENTITY, |s| s.thing(c.item.id, if c.item.id >= 1024 { 0.42 } else { 0.27 }));
                }
            }
            Kind::Falling => {
                s.at = Mat4::from_translation(rel + vec3(0.0, 0.5, 0.0));
                s.thing(c.item.id, 1.0);
            }
            _ => {
                let mut m = Mat4::from_rotation_translation(Quat::from_rotation_y(-yaw), rel);
                if c.hurt > 0.0 {
                    m = m * Mat4::from_rotation_z((c.hurt * 14.0).sin() * 0.10);
                    s.flags = ((c.hurt / 0.45).min(1.0) * 255.0) as u32 * 0x1_0000;
                }
                s.at = m;
                models::draw(s, c.kind, &Pose::of(c, alpha));
                s.flags = 0;
            }
        }
    }

    /// Outline of the block in reach, and cracks while mining it.
    fn draw_target(&self, s: &mut Stage, eye: DVec3) {
        let Some(h) = self.sim.target() else { return };
        let b = h.block;
        let state = self.sim.world.get(b[0], b[1], b[2]);
        let rel = (DVec3::new(b[0] as f64, b[1] as f64, b[2] as f64) - eye).as_vec3();
        let joins = fellspar_core::physics::joins(&self.sim.world, b[0], b[1], b[2], state);
        let mut boxes: Vec<(Vec3, Vec3)> = block::cuboids(state, joins).as_slice().iter().map(|c| (Vec3::from_array(c.min.map(|v| v as f32 / 8.0)), Vec3::from_array(c.max.map(|v| v as f32 / 8.0)))).collect();
        if boxes.is_empty() {
            boxes.push((vec3(0.15, 0.0, 0.15), vec3(0.85, 0.85, 0.85)));
        }
        let lo = boxes.iter().fold(Vec3::ONE, |a, b| a.min(b.0));
        let hi = boxes.iter().fold(Vec3::ZERO, |a, b| a.max(b.1));
        s.at = Mat4::from_translation(rel);
        let plain = skin_layer(Skin::Plain);
        let far = (rel + (lo + hi) * 0.5).length();
        let t = 0.003 + far * 0.0011;
        let (a, z) = (lo - 0.003, hi + 0.003);
        for (axis, u, v) in [(0, 1, 2), (1, 0, 2), (2, 0, 1)] {
            for k in 0..4 {
                let mut c = (a + z) * 0.5;
                c[u] = if k & 1 == 0 { a[u] } else { z[u] };
                c[v] = if k & 2 == 0 { a[v] } else { z[v] };
                let mut size = Vec3::splat(t);
                size[axis] = z[axis] - a[axis] + t;
                s.push(c, size, all_faces(plain), rgb(0x10131C), Vec4::ZERO, UNLIT);
            }
        }
        if let Some(m) = self.sim.mining.filter(|m| m.at == b) {
            let stage = ((m.done * 8.0) as u32).min(7);
            let w = &self.sim.world;
            let d = block::FACE_DIR[h.face];
            s.light = light(w.light_at(b[0] + d[0], b[1] + d[1], b[2] + d[2]));
            for (l, h) in boxes {
                s.push((l + h) * 0.5, (h - l) + 0.006, all_faces(Tex::Crack0 as u32 + stage), !0, Vec4::new(0.0, 0.0, 1.0, 1.0), WHOLE);
            }
        }
        s.at = Mat4::IDENTITY;
    }

    fn draw_hand(&self, s: &mut Stage, scene: &Scene) {
        let p = &self.sim.player;
        if p.dead {
            return;
        }
        let c = scene.eye.floor().as_ivec3();
        let mut l = light(self.sim.world.light_at(c.x, c.y, c.z));
        // Carried light falls on the carrier.
        let e = if self.in_hand.is_empty() || self.in_hand.id >= 1024 { 0 } else { reg().emitted(self.in_hand.id) };
        l = l.max(light(e));
        s.light = l;
        s.flags = crate::render::actors::HAND;
        s.at = Mat4::IDENTITY;
        let k = p.stride * 1.55;
        let bob = vec2(k.sin() * 0.030, -k.cos().abs() * 0.030) * self.bob;
        let pose = HandPose { swing: self.swing.unwrap_or(0.0), raise: self.raise, bob, draw: self.sim.draw, sway: self.sway };
        models::hand(s, self.in_hand.id, !self.in_hand.is_empty(), &pose);
        s.flags = 0;
    }

    /// Draw or loose the bow. Returns whether a bow is being drawn.
    pub fn bow(&mut self, held: bool, dt: f32) -> bool {
        let bow = matches!(self.sim.player.holding().def().does, Use::Bow) && !self.sim.player.holding().is_empty();
        let ready = self.sim.player.mode == Mode::Shape || self.sim.player.pack.count(it::ARROW) > 0;
        if bow && held && ready {
            self.sim.draw = (self.sim.draw + dt / 0.85).min(1.0);
            return true;
        }
        if self.sim.draw > 0.0 {
            if bow && !held {
                let pull = self.sim.draw;
                self.sim.loose(pull);
            }
            self.sim.draw = 0.0;
        }
        bow
    }
}
