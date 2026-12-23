//! The whole game without a window: input goes in, frames come out.

use super::hud;
use super::input::Input;
use super::screens::{self, Atlas, Bag, BagEvent, Form, Pick};
use super::session::Session;
use super::settings::Settings;
use crate::audio::{Audio, Cue};
use crate::render::actors::Stage;
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Rect, Ui, ink};
use crate::render::{Renderer, Scene};
use fellspar_core::block::{id_of, reg};
use fellspar_core::creature::{Creature, Kind};
use fellspar_core::inventory::BELT;
use fellspar_core::item::{Stack, item_by_key};
use fellspar_core::player::{Intent, Mode};
use fellspar_core::resonance::Pos;
use fellspar_core::save::{self, Header};
use fellspar_core::sim::Machine;
use glam::{DVec3, Vec2, vec2};
use std::path::PathBuf;
use winit::keyboard::KeyCode as K;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Title,
    Worlds,
    NewWorld,
    /// Settings, and whether they were opened from inside a world.
    Settings(bool),
    Arriving,
    Play,
    Pause,
    Satchel,
    Machine(Pos),
    Waystones(Pos),
    Atlas,
    Console,
    Fallen,
}

pub struct Game {
    pub renderer: Renderer,
    pub ui: Ui,
    pub settings: Settings,
    pub input: Input,
    pub session: Session,
    pub screen: Screen,
    pub audio: Option<Audio>,
    pub quit: bool,
    pub root: PathBuf,
    size: (u32, u32),
    stage: Stage,
    clock: f32,
    bag: Bag,
    form: Form,
    list: Vec<(PathBuf, Header)>,
    scroll: f32,
    doomed: Option<usize>,
    atlas: Atlas,
    line: String,
    past: Vec<String>,
    figures: bool,
    pub hud: bool,
    applied: Settings,
    /// Recent frame times in milliseconds.
    pace: [f32; 120],
    at: usize,
    pub cpu_ms: f32,
    jump_gap: f32,
    look_down: f32,
}

impl Game {
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, size: (u32, u32), settings: Settings, root: PathBuf, audio: Option<Audio>) -> Game {
        let renderer = Renderer::new(gpu, format, size.0, size.1, settings.quality());
        let ui = Ui::new(&renderer.gpu, format, &renderer.albedo);
        // A different view waits behind the title every day.
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs() / 86_400);
        let session = Session::backdrop(seed.wrapping_mul(2654435761), &settings);
        let mut g = Game {
            renderer,
            ui,
            input: Input::default(),
            session,
            screen: Screen::Title,
            audio,
            quit: false,
            root,
            size,
            stage: Stage::default(),
            clock: 0.0,
            bag: Bag::default(),
            form: Form::default(),
            list: Vec::new(),
            scroll: 0.0,
            doomed: None,
            atlas: Atlas::default(),
            line: String::new(),
            past: Vec::new(),
            figures: false,
            hud: true,
            applied: settings.clone(),
            settings,
            pace: [16.0; 120],
            at: 0,
            cpu_ms: 0.0,
            jump_gap: 1.0,
            look_down: 0.0,
        };
        g.refresh();
        g
    }

    fn worlds_dir(&self) -> PathBuf {
        self.root.join("worlds")
    }
    fn refresh(&mut self) {
        self.list = save::list(&self.worlds_dir());
        self.doomed = None;
    }

    /// Whether the pointer should be free to move over the interface.
    pub fn wants_pointer(&self) -> bool {
        !matches!(self.screen, Screen::Play | Screen::Arriving)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) != self.size && w > 0 && h > 0 {
            self.size = (w, h);
            self.renderer.resize(w, h);
        }
    }

    fn tap(&mut self) {
        if let Some(a) = &mut self.audio {
            a.play(Cue::Tap, 0.8, 0.0, 1.0);
        }
    }

    /// Start a new world and enter it.
    pub fn create(&mut self, name: &str, seed: &str, mode: Mode) -> Result<(), String> {
        let name = if name.trim().is_empty() { "Untitled country" } else { name.trim() };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let seed = match seed.trim() {
            "" => now,
            // Numbers are used as they are; words are hashed.
            t => t.parse::<i64>().map(|v| v as u64).unwrap_or_else(|_| t.bytes().fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3))),
        };
        let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        let dir = self.worlds_dir().join(format!("{}-{:x}", slug.trim_matches('-'), now & 0xFFFF_FFFF));
        self.enter(Session::create(&dir, name, seed, mode, &self.settings).map_err(|e| e.to_string())?);
        Ok(())
    }

    fn open(&mut self, i: usize) {
        let Some((dir, h)) = self.list.get(i).cloned() else { return };
        match Session::open(&dir, h, &self.settings) {
            Ok(s) => self.enter(s),
            Err(e) => self.session.say(format!("That world would not open: {e}")),
        }
    }

    fn enter(&mut self, s: Session) {
        self.session = s;
        self.screen = Screen::Arriving;
        self.bag = Bag::default();
        let p = self.session.sim.player.pos;
        self.atlas = Atlas::at(vec2(p.x as f32, p.z as f32));
        self.renderer.forget();
    }

    /// Save and return to the title.
    pub fn leave(&mut self) {
        if let Err(e) = self.session.save() {
            // Stay in the world rather than lose it.
            self.session.say(format!("Could not save: {e}"));
            self.screen = Screen::Play;
            return;
        }
        let seed = self.session.seed;
        self.session = Session::backdrop(seed, &self.settings);
        self.renderer.forget();
        self.screen = Screen::Title;
        self.refresh();
    }

    /// Called when the window closes.
    pub fn shut_down(&mut self) {
        if !self.session.is_backdrop() {
            if let Err(e) = self.session.save() {
                eprintln!("could not save: {e}");
            }
        }
        self.settings.save(&self.root);
    }

    fn close_bag(&mut self) {
        let held = std::mem::take(&mut self.bag.held);
        self.session.sim.give(held);
        self.bag.search.clear();
        self.screen = Screen::Play;
    }

    /// Advance and draw one frame.
    pub fn frame(&mut self, dt: f32, out: &wgpu::TextureView) {
        let t0 = std::time::Instant::now();
        self.clock += dt;
        self.pace[self.at % 120] = dt * 1000.0;
        self.at += 1;
        if self.settings != self.applied {
            let old = std::mem::replace(&mut self.applied, self.settings.clone());
            if old.quality() != self.settings.quality() {
                self.renderer.set_quality(self.settings.quality(), self.size.0, self.size.1);
            }
            if old.detail != self.settings.detail || old.horizon != self.settings.horizon {
                self.session.stream.configure(self.settings.detail, self.settings.horizon);
            }
        }
        self.pointer();
        self.ui.begin(vec2(self.size.0 as f32, self.size.1 as f32), self.settings.zoom, self.clock);
        self.ui.mouse.at = self.input.cursor / self.ui.scale;

        let want = self.controls(dt);
        let scene = match self.screen {
            Screen::Title | Screen::Worlds | Screen::NewWorld | Screen::Settings(false) => self.panorama(dt),
            Screen::Arriving => {
                let eye = self.session.sim.player.eye();
                self.session.stream_at(eye);
                if self.session.arrived() {
                    self.screen = Screen::Play;
                    self.renderer.cut();
                }
                self.session.camera(self.clock, &self.settings)
            }
            // The world holds its breath in the pause menu.
            Screen::Pause | Screen::Settings(true) => {
                let eye = self.session.sim.player.eye();
                self.session.stream_at(eye);
                self.session.camera(self.clock, &self.settings)
            }
            _ => {
                self.session.update(dt as f64, want, &mut self.audio, &self.settings);
                if self.session.sim.player.dead && self.screen != Screen::Fallen {
                    self.bag.held = Stack::EMPTY;
                    self.screen = Screen::Fallen;
                }
                self.session.camera(self.clock, &self.settings)
            }
        };
        if let Some(a) = &self.audio {
            let hush = matches!(self.screen, Screen::Pause | Screen::Settings(true));
            a.levels(self.settings.volume, self.settings.music, hush);
        }

        let playing = !self.session.is_backdrop();
        self.session.populate(&mut self.stage, &scene, playing && self.hud && self.screen != Screen::Arriving);
        let events = std::mem::take(&mut self.session.stream.events);
        self.renderer.render(&scene, &self.session.stream, events, &self.stage, out);

        self.interface();
        let mut enc = self.renderer.gpu.device.create_command_encoder(&Default::default());
        self.ui.finish(&self.renderer.gpu, &mut enc, out);
        self.renderer.gpu.queue.submit([enc.finish()]);
        self.input.end_frame();
        self.cpu_ms += (t0.elapsed().as_secs_f32() * 1000.0 - self.cpu_ms) * 0.06;
    }

    fn pointer(&mut self) {
        let m = &mut self.ui.mouse;
        let free = !matches!(self.screen, Screen::Play | Screen::Arriving);
        m.down = free && self.input.buttons[0];
        m.pressed = free && self.input.clicked[0];
        m.alt_pressed = free && self.input.clicked[1];
        m.wheel = if free { self.input.wheel } else { 0.0 };
        m.shift = self.input.down(K::ShiftLeft) || self.input.down(K::ShiftRight);
    }

    /// Slow flight over the land behind the title.
    fn panorama(&mut self, dt: f32) -> Scene {
        let s = &mut self.session;
        s.sim.days += dt as f64 / 420.0;
        let t = self.clock as f64 * 0.012;
        let home = s.sim.player.spawn;
        let at = DVec3::new(home.x + t.cos() * 230.0, 0.0, home.z + t.sin() * 230.0);
        s.stream_at(at);
        // Glide above whatever is below and a little ahead.
        let mut top = 0;
        for k in 0..6 {
            let a = t + k as f64 * 0.05;
            top = top.max(s.sim.world.sky_at((home.x + a.cos() * 230.0) as i32, (home.z + a.sin() * 230.0) as i32));
        }
        let goal = top.max(0) as f64 + 34.0;
        let y = if self.look_down == 0.0 { goal } else { self.look_down as f64 + (goal - self.look_down as f64) * (dt as f64 * 0.35).min(1.0) };
        self.look_down = y as f32;
        Scene {
            eye: DVec3::new(at.x, y, at.z),
            yaw: t as f32 + std::f32::consts::PI + 0.25,
            pitch: -0.11,
            fov_y: 62f32.to_radians(),
            clock: self.clock,
            days: s.sim.days,
            clouds: 0.44,
            horizon: self.settings.horizon as f32,
            ..Default::default()
        }
    }

    /// Keys and buttons that act on the world. Returns movement.
    fn controls(&mut self, dt: f32) -> Intent {
        if self.input.take(K::F3) {
            self.figures = !self.figures;
        }
        if self.input.take(K::F1) {
            self.hud = !self.hud;
        }
        let esc = self.input.take(K::Escape);
        let mut typed = std::mem::take(&mut self.input.text);
        typed.retain(|c| !c.is_control());
        match self.screen {
            Screen::Play => {}
            Screen::Console => {
                if esc {
                    self.screen = Screen::Play;
                } else {
                    self.console(&typed);
                }
                return Intent::default();
            }
            Screen::Satchel => {
                // Letters go to the search box, so only Escape and Tab close.
                if esc || self.input.take(K::Tab) || (self.bag.search.is_empty() && self.input.take(K::KeyE)) {
                    self.close_bag();
                } else {
                    if self.input.take(K::Backspace) {
                        self.bag.search.pop();
                        self.bag.scroll = 0.0;
                    }
                    if !typed.is_empty() && self.bag.search.len() < 24 {
                        self.bag.search.push_str(typed.trim_start());
                        self.bag.scroll = 0.0;
                    }
                }
                return Intent::default();
            }
            Screen::Machine(_) => {
                if esc || self.input.take(K::KeyE) || self.input.take(K::Tab) {
                    self.close_bag();
                }
                return Intent::default();
            }
            Screen::Waystones(_) | Screen::Atlas => {
                if esc || self.input.take(K::KeyM) || self.input.take(K::KeyE) {
                    self.screen = Screen::Play;
                }
                return Intent::default();
            }
            Screen::Pause => {
                if esc {
                    self.screen = Screen::Play;
                }
                return Intent::default();
            }
            Screen::Settings(inside) => {
                if esc {
                    self.settings.save(&self.root);
                    self.screen = if inside { Screen::Pause } else { Screen::Title };
                }
                return Intent::default();
            }
            Screen::NewWorld => {
                let f = if self.form.on_seed { &mut self.form.seed } else { &mut self.form.name };
                if self.input.take(K::Backspace) {
                    f.pop();
                }
                if f.chars().count() < 32 {
                    f.push_str(&typed);
                }
                if self.input.take(K::Tab) {
                    self.form.on_seed = !self.form.on_seed;
                }
                if esc {
                    self.screen = Screen::Title;
                }
                return Intent::default();
            }
            Screen::Worlds => {
                if esc {
                    self.screen = Screen::Title;
                }
                return Intent::default();
            }
            _ => return Intent::default(),
        }
        if esc {
            self.screen = Screen::Pause;
            return Intent::default();
        }

        // Looking.
        let s = &mut self.session;
        let look = self.input.look;
        let speed = 0.0021 * self.settings.sensitivity * (1.0 - s.sim.draw * 0.4);
        let p = &mut s.sim.player;
        p.yaw = (p.yaw + look.x * speed).rem_euclid(std::f32::consts::TAU);
        let dy = look.y * speed * if self.settings.invert { -1.0 } else { 1.0 };
        p.pitch = (p.pitch - dy).clamp(-1.553, 1.553);
        s.nudge(look);

        // Belt.
        let p = &mut s.sim.player;
        if let Some(i) = self.input.digit() {
            p.held = i;
        }
        if self.input.wheel.abs() >= 0.5 {
            let step = if self.input.wheel > 0.0 { BELT - 1 } else { 1 };
            p.held = (p.held + step) % BELT;
        }
        if self.input.hit(K::KeyQ) {
            let i = p.held;
            let all = self.input.down(K::ControlLeft) || self.input.down(K::SuperLeft);
            let st = &mut p.pack.slots[i];
            if !st.is_empty() {
                let n = if all { st.n } else { 1 };
                let gone = Stack { n, ..*st };
                st.n -= n;
                if st.n == 0 {
                    *st = Stack::EMPTY;
                }
                s.sim.toss(gone);
            }
        }

        // Flight: a key, or a quick double jump.
        self.jump_gap += dt;
        let p = &mut s.sim.player;
        if p.mode == Mode::Shape {
            let twice = self.input.hit(K::Space) && self.jump_gap < 0.28;
            if self.input.hit(K::KeyF) || twice {
                p.flying = !p.flying;
                p.vel.y = 0.0;
            }
        }
        if self.input.hit(K::Space) {
            self.jump_gap = 0.0;
        }

        // Hands.
        let [mine, act, pick] = self.input.buttons;
        let fresh = self.input.clicked[0];
        if mine {
            s.sim.strike(dt, fresh);
        } else {
            s.sim.rest();
        }
        let bow = s.bow(act, dt);
        let mut open = None;
        if act && !bow && (self.input.clicked[1] || s.sim.busy <= 0.0) {
            open = s.sim.interact();
        }
        if pick && self.input.clicked[2] {
            self.pick_block();
        }
        if let Some(at) = open {
            let b = id_of(self.session.sim.world.get(at.0, at.1, at.2));
            self.screen = match self.session.sim.machines.get(&at) {
                Some(Machine::Waystone(_)) => Screen::Waystones(at),
                Some(_) => Screen::Machine(at),
                // Benches open the satchel, where nearby stations count.
                None if b != 0 => Screen::Satchel,
                None => Screen::Play,
            };
            self.input.release_all();
            return Intent::default();
        }

        if self.input.take(K::KeyE) || self.input.take(K::Tab) {
            self.screen = Screen::Satchel;
            // The key that opened it must not land in the search box.
            self.input.release_all();
            return Intent::default();
        }
        if self.input.take(K::KeyM) {
            let p = &self.session.sim.player.pos;
            self.atlas.centre = vec2(p.x as f32, p.z as f32);
            self.screen = Screen::Atlas;
            return Intent::default();
        }
        if self.input.take(K::Slash) || self.input.take(K::KeyT) {
            self.line.clear();
            self.screen = Screen::Console;
            return Intent::default();
        }
        Intent {
            forward: self.input.axis(K::KeyS, K::KeyW),
            strafe: self.input.axis(K::KeyA, K::KeyD),
            jump: self.input.down(K::Space),
            sneak: self.input.down(K::ShiftLeft),
            sprint: self.input.down(K::ControlLeft) || self.input.down(K::KeyR),
        }
    }

    /// Bring the block in view to hand.
    fn pick_block(&mut self) {
        let sim = &mut self.session.sim;
        let Some(h) = sim.target() else { return };
        let b = id_of(sim.world.get(h.block[0], h.block[1], h.block[2]));
        let p = &mut sim.player;
        if let Some(i) = p.pack.slots.iter().position(|s| s.id == b && !s.is_empty()) {
            if i < BELT {
                p.held = i;
            } else {
                p.pack.slots.swap(i, p.held);
            }
        } else if p.mode == Mode::Shape && !reg().def(b).hidden {
            let i = p.pack.slots[..BELT].iter().position(|s| s.is_empty()).unwrap_or(p.held);
            p.pack.slots[i] = Stack::new(b, 99);
            p.held = i;
        }
    }

    fn console(&mut self, typed: &str) {
        self.line.push_str(typed);
        if self.line.len() > 90 {
            self.line.truncate(90);
        }
        if self.input.take(K::Backspace) {
            self.line.pop();
        }
        if self.input.take(K::ArrowUp) {
            if let Some(l) = self.past.last() {
                self.line = l.clone();
            }
        }
        if self.input.take(K::Enter) || self.input.take(K::NumpadEnter) {
            let l = std::mem::take(&mut self.line);
            if !l.trim().is_empty() {
                let answer = self.command(&l);
                self.past.push(l);
                self.session.say(answer);
            }
            self.screen = Screen::Play;
        }
    }

    /// Run a console line and describe the result.
    pub fn command(&mut self, line: &str) -> String {
        let w: Vec<&str> = line.trim().trim_start_matches('/').split_whitespace().collect();
        let sim = &mut self.session.sim;
        let num = |i: usize| w.get(i).and_then(|v| v.parse::<f64>().ok());
        match w.first().copied() {
            Some("time") => {
                let h = match w.get(1).copied() {
                    Some("dawn") => 0.25,
                    Some("day" | "morning") => 0.36,
                    Some("noon") => 0.5,
                    Some("dusk") => 0.755,
                    Some("night") => 0.86,
                    Some("midnight") => 1.0,
                    _ => match num(1) {
                        Some(h) => (h / 24.0).rem_euclid(1.0),
                        None => return "time dawn | noon | dusk | night | 0-24".into(),
                    },
                };
                sim.days = sim.days.floor() + h;
                format!("It is now {:02.0}:{:02.0}.", (h.fract() * 24.0).floor(), (h * 24.0).fract() * 60.0)
            }
            Some("give") => {
                let Some(i) = w.get(1).and_then(|k| item_by_key(k)) else { return "give <item> [count], such as give iron_pick".into() };
                let n = num(2).unwrap_or(1.0).clamp(1.0, 999.0) as u16;
                sim.give(Stack::new(i, n));
                format!("{n} {}", fellspar_core::item::item(i).name)
            }
            Some("go") => match (num(1), num(2), num(3)) {
                (Some(x), Some(y), Some(z)) => {
                    sim.player.pos = DVec3::new(x, y.clamp(-180.0, 440.0), z);
                    sim.player.last = sim.player.pos;
                    sim.player.vel = DVec3::ZERO;
                    sim.player.peak = y;
                    self.renderer.cut();
                    format!("Gone to {x:.0}, {y:.0}, {z:.0}.")
                }
                _ => "go <x> <y> <z>".into(),
            },
            Some("mode") => match w.get(1).copied() {
                Some("shape") => {
                    sim.player.mode = Mode::Shape;
                    "You may shape the land freely.".into()
                }
                Some("wander") => {
                    sim.player.mode = Mode::Wander;
                    sim.player.flying = false;
                    "You are a wanderer again.".into()
                }
                _ => "mode wander | shape".into(),
            },
            Some("sky") => {
                let g = match w.get(1).copied() {
                    Some("clear") => 0.0,
                    Some("rain") => 0.55,
                    Some("storm") => 1.0,
                    _ => return "sky clear | rain | storm".into(),
                };
                sim.weather.goal = g;
                sim.weather.storm = g;
                sim.weather.cloud = 0.38 + g * 0.55;
                sim.weather.until = 12_000;
                "The sky changes.".into()
            }
            Some("call") => {
                let Some(k) = w.get(1).and_then(|n| Kind::LIVING.into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(n))) else {
                    return "call <creature> [count]".into();
                };
                let n = num(2).unwrap_or(1.0).clamp(1.0, 5000.0) as u32;
                let base = sim.player.pos + sim.player.look().with_y(0.0).normalize_or_zero() * 6.0;
                for i in 0..n {
                    let (a, r) = (i as f64 * 2.4, 0.7 * (i as f64).sqrt());
                    let (x, z) = (base.x + a.cos() * r, base.z + a.sin() * r);
                    let y = sim.world.ground(x.floor() as i32, z.floor() as i32).map_or(base.y, |y| y as f64);
                    sim.creatures.push(Creature::new(k, DVec3::new(x, y + 0.05, z), i * 7919 + 13));
                }
                format!("{n} {}", k.traits().name)
            }
            Some("seed") => format!("Seed {}", self.session.seed as i64),
            Some("home") => {
                sim.player.pos = sim.player.spawn;
                sim.player.last = sim.player.pos;
                sim.player.vel = DVec3::ZERO;
                self.renderer.cut();
                "Home.".into()
            }
            _ => "time, give, go, mode, sky, call, home, seed".into(),
        }
    }

    /// Draw whichever windows are open and act on them.
    fn interface(&mut self) {
        let gpu = &self.renderer.gpu;
        let t = self.clock;
        let mut pick = Pick::None;
        let mut bag = BagEvent::None;
        match self.screen {
            Screen::Title => {
                let last = self.list.first().map(|w| w.1.name.clone());
                pick = screens::title_screen(&mut self.ui, gpu, last.as_deref(), t);
            }
            Screen::Worlds => {
                let rows: Vec<(String, String)> = self
                    .list
                    .iter()
                    .map(|(_, h)| (h.name.clone(), format!("{}, day {}, seed {}", if h.player.mode == Mode::Shape { "Shape" } else { "Wander" }, h.days.floor() as i64 + 1, h.seed as i64)))
                    .collect();
                pick = screens::worlds(&mut self.ui, gpu, &rows, &mut self.scroll, self.doomed);
            }
            Screen::NewWorld => pick = screens::new_world(&mut self.ui, gpu, &mut self.form),
            Screen::Settings(_) => {
                if screens::settings(&mut self.ui, gpu, &mut self.settings, &gpu.name) {
                    pick = Pick::Back;
                }
            }
            Screen::Arriving => {
                let s = self.ui.size;
                self.ui.rect(Rect::new(0.0, 0.0, s.x, s.y), ink::NIGHT);
                self.ui.text_mid(gpu, Face::Display, 44.0, vec2(s.x * 0.5, s.y * 0.44), ink::PAPER, &self.session.name.clone());
                let r = Rect::new(s.x * 0.5 - 180.0, s.y * 0.53, 360.0, 6.0);
                self.ui.boxed(r, ink::RAISED, ink::RAISED, 3.0, 0.0, crate::render::ui::Ink(0));
                let k = self.session.stream.progress();
                self.ui.boxed(Rect { w: r.w * k, ..r }, ink::BRASS, ink::BRASS, 3.0, 0.0, crate::render::ui::Ink(0));
            }
            Screen::Play => hud::draw(&mut self.ui, gpu, &self.session, self.hud, t),
            Screen::Pause => {
                hud::draw(&mut self.ui, gpu, &self.session, false, t);
                pick = screens::pause(&mut self.ui, gpu, &self.session.name.clone());
            }
            Screen::Satchel => bag = screens::satchel(&mut self.ui, gpu, &mut self.session, &mut self.bag),
            Screen::Machine(at) => bag = screens::machine(&mut self.ui, gpu, &mut self.session, &mut self.bag, at),
            Screen::Waystones(at) => {
                if let Some(to) = screens::waystones(&mut self.ui, gpu, &self.session, at) {
                    self.screen = Screen::Play;
                    if let Some(p) = to {
                        self.session.sim.travel_to(p);
                        self.renderer.cut();
                    }
                }
            }
            Screen::Atlas => {
                if screens::atlas(&mut self.ui, gpu, &self.session, &mut self.atlas) {
                    self.screen = Screen::Play;
                }
            }
            Screen::Console => {
                hud::draw(&mut self.ui, gpu, &self.session, self.hud, t);
                let r = Rect::new(24.0, self.ui.size.y - 140.0, 720.0, 44.0);
                self.ui.boxed(r, ink::NIGHT.a(0.86), ink::NIGHT.a(0.86), 8.0, 1.0, ink::BRASS.a(0.6));
                let w = self.ui.text(gpu, Face::Body, 21.0, vec2(r.x + 16.0, r.y + 11.0), ink::PAPER, &self.line);
                if (t * 2.0).fract() < 0.5 {
                    self.ui.rect(Rect::new(r.x + 18.0 + w, r.y + 10.0, 1.6, 24.0), ink::TIDE);
                }
                self.ui.text(gpu, Face::Body, 16.0, vec2(r.x + 4.0, r.y + 50.0), ink::MUTED, "time  give  go  mode  sky  call  home  seed");
            }
            Screen::Fallen => pick = screens::fallen(&mut self.ui, gpu),
        }
        if self.figures {
            self.show_figures();
        }

        match bag {
            BagEvent::None => {}
            BagEvent::Tap => self.tap(),
            BagEvent::Crafted => {
                if let Some(a) = &mut self.audio {
                    a.play(Cue::Craft, 0.9, 0.0, 1.0);
                }
            }
            BagEvent::Close => self.close_bag(),
        }
        if !matches!(pick, Pick::None) {
            self.tap();
        }
        match pick {
            Pick::None => {}
            Pick::Back => {
                self.settings.save(&self.root);
                self.screen = match self.screen {
                    Screen::Settings(true) => Screen::Pause,
                    Screen::Pause => Screen::Play,
                    _ => Screen::Title,
                };
            }
            Pick::Continue => self.open(0),
            Pick::Open(i) => self.open(i),
            Pick::New => {
                self.form = Form::default();
                self.screen = Screen::NewWorld;
            }
            Pick::Worlds => {
                self.refresh();
                self.scroll = 0.0;
                self.screen = Screen::Worlds;
            }
            Pick::Settings => self.screen = Screen::Settings(self.screen == Screen::Pause),
            Pick::Quit => self.quit = true,
            Pick::Leave => self.leave(),
            Pick::Create { name, seed, mode } => {
                if let Err(e) = self.create(&name, &seed, mode) {
                    eprintln!("could not create the world: {e}");
                    self.screen = Screen::Title;
                }
            }
            Pick::Delete(i) => {
                if self.doomed == Some(i) {
                    if let Some((dir, _)) = self.list.get(i) {
                        // Only ever remove folders that sit directly in ours.
                        if dir.parent() == Some(self.worlds_dir().as_path()) {
                            let _ = std::fs::remove_dir_all(dir);
                        }
                    }
                    self.refresh();
                } else {
                    self.doomed = Some(i);
                }
            }
            Pick::Wake => {
                self.session.sim.player.revive();
                self.renderer.cut();
                self.screen = Screen::Play;
            }
        }
    }

    pub fn fps(&self) -> (f32, f32) {
        let n = self.at.clamp(1, 120);
        let mean = self.pace[..n].iter().sum::<f32>() / n as f32;
        let mut v = self.pace[..n].to_vec();
        v.sort_by(|a, b| b.total_cmp(a));
        (1000.0 / mean.max(0.001), v[n / 50])
    }

    fn show_figures(&mut self) {
        let (fps, worst) = self.fps();
        let s = &self.session;
        let (p, t, g) = (&s.sim.player, &self.renderer.terrain.stats, &self.renderer.times);
        let (used, cap) = self.renderer.terrain.memory();
        let c = p.eye().floor().as_ivec3();
        let l = s.sim.world.light_at(c.x, c.y, c.z);
        let lines = [
            format!("{fps:.0} frames a second, slowest {worst:.1} ms"),
            format!("CPU {:.2} ms   GPU {:.2} ms  (shadow {:.2}, land {:.2}, water {:.2}, finish {:.2})", self.cpu_ms, g.total, g.shadow, g.opaque, g.blend, g.post),
            format!("{} of {} sections, {:.2} M of {:.2} M quads", t.sections_drawn, t.sections, t.quads_drawn as f32 / 1e6, t.quads_total as f32 / 1e6),
            format!("Land {} MB of {} MB on the GPU, {} MB of blocks", used >> 20, cap >> 20, s.sim.world.heap_bytes() >> 20),
            format!("{} columns, {} jobs waiting", s.sim.world.columns.len(), s.stream.in_flight),
            format!("{} creatures, {} specks, tick {:.2} ms", s.sim.creatures.len(), s.particles.len(), s.sim.stats.micros as f32 / 1000.0),
            format!("{:.1}, {:.1}, {:.1}   {}", p.pos.x, p.pos.y, p.pos.z, s.sim.world.biome_at(c.x, c.z).name()),
            format!("Light: sky {}, red {}, green {}, blue {}", l & 15, l >> 4 & 15, l >> 8 & 15, l >> 12),
        ];
        let gpu = &self.renderer.gpu;
        let h = lines.len() as f32 * 24.0 + 20.0;
        self.ui.boxed(Rect::new(14.0, 64.0, 640.0, h), ink::NIGHT.a(0.72), ink::NIGHT.a(0.72), 8.0, 1.0, ink::BRASS.a(0.3));
        for (i, s) in lines.iter().enumerate() {
            self.ui.text(gpu, Face::Body, 18.0, vec2(28.0, 74.0 + i as f32 * 24.0), ink::PAPER, s);
        }
        let _ = Vec2::ZERO;
    }
}
