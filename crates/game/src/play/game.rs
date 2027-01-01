//! The whole game without a window: input goes in, frames come out.

mod locate;
mod records;
mod resolution;
mod worlds;
mod vehicles;
use worlds::WorldIndex;

use super::hud;
use super::input::Input;
use super::screens::{self, Atlas, Bag, BagEvent, BagLayout, Form, Pick, Travel};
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
use fellspar_core::save;
use fellspar_core::sim::Machine;
use fellspar_core::worldgen::Dimension;
use glam::{DVec3, vec2};
use std::path::PathBuf;
use winit::keyboard::KeyCode as K;

/// Count completed frame intervals. Keep the text still long enough to read,
/// without sorting the diagnostic history or allocating on every frame.
#[derive(Default)]
struct FpsCounter {
    seconds: f32,
    count: u32,
    label: String,
}

impl FpsCounter {
    fn sample(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.seconds += dt;
        self.count += 1;
        if self.seconds >= 0.33 || self.label.is_empty() {
            use std::fmt::Write;
            self.label.clear();
            let _ = write!(self.label, "{:.0} FPS", self.count as f32 / self.seconds);
            if self.seconds >= 0.33 {
                self.seconds = 0.0;
                self.count = 0;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Title,
    Worlds,
    NewWorld,
    /// Settings, and whether they were opened from inside a world.
    Settings(bool),
    Arriving,
    ReadFailure,
    Play,
    Pause,
    /// True if the guide was opened from the pause menu.
    Guide(bool),
    Journal(bool),
    Records(Pos),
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
    list: WorldIndex,
    archive: Option<WorldIndex>,
    scroll: f32,
    doomed: Option<usize>,
    atlas: Atlas,
    guide_page: usize,
    adventures: screens::AdventureBook,
    line: String,
    past: Vec<String>,
    history: Option<usize>,
    draft: String,
    error: Option<(String, f32)>,
    figures: bool,
    figure_lines: Vec<String>,
    figure_time: f32,
    pub hud: bool,
    applied: Settings,
    pub(crate) refresh_hz: Option<f32>,
    adaptive: resolution::Adaptive,
    /// Recent frame times in milliseconds.
    pace: [f32; 120],
    at: usize,
    counter: FpsCounter,
    wheel_steps: f32,
    pub cpu_ms: f32,
    /// Time before the final queue submission, separate from driver backpressure.
    pub(crate) prepared_ms: f32,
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
            list: WorldIndex::default(),
            archive: None,
            scroll: 0.0,
            doomed: None,
            atlas: Atlas::default(),
            guide_page: 0,
            adventures: screens::AdventureBook::default(),
            line: String::new(),
            past: Vec::new(),
            history: None,
            draft: String::new(),
            error: None,
            figures: false,
            figure_lines: Vec::new(),
            figure_time: -1.0,
            hud: true,
            applied: settings.clone(),
            refresh_hz: None,
            adaptive: resolution::Adaptive::default(),
            settings,
            pace: [16.0; 120],
            at: 0,
            counter: FpsCounter::default(),
            wheel_steps: 0.0,
            cpu_ms: 0.0,
            prepared_ms: 0.0,
            jump_gap: 1.0,
            look_down: 0.0,
        };
        g.refresh();
        g
    }

    fn worlds_dir(&self) -> PathBuf {
        self.root.join("worlds")
    }

    /// Whether the pointer should be free to move over the interface.
    pub fn wants_pointer(&self) -> bool {
        !matches!(self.screen, Screen::Play | Screen::Arriving)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) != self.size && w > 0 && h > 0 {
            self.size = (w, h);
            self.adaptive = resolution::Adaptive::default();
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
        let dir = self.worlds_dir().join(format!("{}-{now:x}", slug.trim_matches('-')));
        std::fs::create_dir_all(self.worlds_dir()).map_err(|e| e.to_string())?;
        // Never start a new game inside an existing world, even on a collision.
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        self.enter(Session::create(&dir, name, seed, mode, &self.settings).map_err(|e| e.to_string())?);
        Ok(())
    }

    fn open(&mut self, i: usize) {
        let Some(dir) = self.list.folders.get(i) else { return };
        match Session::open(dir, &self.settings) {
            Ok(s) => self.enter(s),
            Err(e) => self.report(format!("Could not open this world. {e}")),
        }
    }

    fn report(&mut self, message: String) {
        eprintln!("{message}");
        self.error = Some((message, self.clock + 6.0));
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.root) {
            self.report(format!("Could not save settings. {e}"));
        }
    }

    fn enter(&mut self, s: Session) {
        self.error = None;
        self.session = s;
        self.screen = Screen::Arriving;
        self.bag = Bag::default();
        self.wheel_steps = 0.0;
        self.jump_gap = 1.0;
        self.input.release_all();
        let p = self.session.sim.player.pos;
        self.atlas = Atlas::at(vec2(p.x as f32, p.z as f32));
        self.renderer.forget();
    }

    /// Save and return to the title.
    pub fn leave(&mut self) {
        self.return_held();
        if let Err(e) = self.session.save() {
            // Stay in the world rather than lose it.
            self.report(format!("Could not save. World kept open. {e}"));
            self.screen = Screen::Pause;
            return;
        }
        let seed = self.session.seed;
        self.session = Session::backdrop(seed, &self.settings);
        self.look_down = 0.0;
        self.renderer.forget();
        self.screen = Screen::Title;
        self.refresh();
    }

    /// Called when the window closes.
    pub fn shut_down(&mut self) -> bool {
        if !self.session.is_backdrop() {
            self.return_held();
            if let Err(e) = self.session.save() {
                self.quit = false;
                self.lost_focus();
                self.report(format!("Could not save. World kept open. {e}"));
                return false;
            }
        }
        self.save_settings();
        true
    }

    fn return_held(&mut self) {
        let held = std::mem::take(&mut self.bag.held);
        self.session.sim.give(held);
    }

    fn close_bag(&mut self) {
        self.return_held();
        self.bag.clear_search();
        self.screen = Screen::Play;
        self.input.release_all();
    }

    fn begin_arrival(&mut self) {
        self.screen = Screen::Arriving;
        self.session.check_arrival();
        self.input.release_all();
        self.renderer.cut();
    }

    fn cross(&mut self, to: Dimension) -> Result<(), String> {
        if self.session.sim.dimension() == to {
            return Err(format!("Already in {}.", to.name()));
        }
        self.return_held();
        let next = self.session.cross(to, &self.settings).map_err(|e| format!("Could not enter {}. {e}", to.name()))?;
        self.enter(next);
        Ok(())
    }

    // Hover a slot and press a belt number to swap the two stacks. No
    // inventory insertion is involved, so a full pack cannot lose an item.
    fn swap_belt(&mut self, layout: BagLayout) -> bool {
        let Some(to) = self.input.digit() else { return false };
        if !self.bag.held.is_empty() || self.ui.mouse.pressed || self.ui.mouse.alt_pressed {
            return false;
        }
        let slots = &mut self.session.sim.player.pack.slots;
        let Some(from) = (0..slots.len()).find(|&i| self.ui.hover(layout.slot(i))) else { return false };
        slots.swap(from, to);
        self.tap();
        true
    }

    pub fn lost_focus(&mut self) {
        self.input.release_all();
        self.session.release_zoom();
        self.input.end_frame();
        self.wheel_steps = 0.0;
        self.session.jump_queued = false;
        self.session.ride.release();
        // An occluded window can lose its redraws indefinitely. Publish the
        // stop here so the mixer never holds the last throttle during pause.
        if let Some(a) = &mut self.audio {
            a.engine(None, false, 0.0);
            a.levels(self.settings.volume, self.settings.music, true);
        }
        self.counter = FpsCounter::default();
        if matches!(self.screen, Screen::Satchel | Screen::Machine(_)) {
            self.close_bag();
        }
        if matches!(self.screen, Screen::Play | Screen::Console | Screen::Records(_) | Screen::Waystones(_) | Screen::Atlas) {
            self.screen = Screen::Pause;
            self.session.sim.rest();
            self.session.sim.draw = 0.0;
        }
    }

    /// Advance and draw one frame.
    pub fn frame(&mut self, dt: f32, out: &wgpu::TextureView) {
        let t0 = std::time::Instant::now();
        self.counter.sample(dt);
        self.pace[self.at % 120] = dt * 1000.0;
        self.at += 1;
        let dt = dt.clamp(0.0, 0.25);
        self.clock += dt;
        if self.settings != self.applied {
            let old = std::mem::replace(&mut self.applied, self.settings.clone());
            if old.quality() != self.settings.quality() || old.auto_fps != self.settings.auto_fps {
                self.renderer.set_quality(self.settings.quality(), self.size.0, self.size.1);
                self.adaptive = resolution::Adaptive::default();
            }
            if old.detail != self.settings.detail || old.horizon != self.settings.horizon {
                self.session.stream.configure(self.settings.detail, self.settings.horizon);
            }
        }
        self.pointer();
        self.ui.begin(vec2(self.size.0 as f32, self.size.1 as f32), self.settings.zoom, self.clock);
        self.ui.mouse.at = self.input.cursor / self.ui.scale;

        let was_playing = self.screen == Screen::Play;
        let want = self.controls(dt);
        if self.settings.auto_fps > 0 {
            let target = if was_playing && self.screen == Screen::Play {
                resolution::target(&self.settings, self.refresh_hz)
            } else { 0.0 };
            if let Some(scale) = self.adaptive.sample(dt, self.prepared_ms, target, self.renderer.quality.scale, self.settings.scale) {
                self.renderer.set_scale(scale, self.size.0, self.size.1);
            }
        }
        if was_playing && self.screen != Screen::Play {
            self.session.release_zoom();
            self.session.jump_queued = false;
            self.session.ride.release();
            self.session.sim.rest();
            self.session.sim.draw = 0.0;
            self.input.release_all();
        }
        let scene = match self.screen {
            Screen::Title | Screen::Worlds | Screen::NewWorld | Screen::Settings(false) => self.panorama(dt),
            Screen::Arriving => {
                let eye = self.session.sim.player.eye();
                self.session.stream_at(eye);
                if self.session.arrived() {
                    self.session.played = true;
                    self.screen = Screen::Play;
                    self.renderer.cut();
                }
                self.session.camera(self.clock, &self.settings)
            }
            // Give players time to study the map and choose a destination.
            Screen::Pause | Screen::ReadFailure | Screen::Guide(_) | Screen::Journal(_) | Screen::Records(_) | Screen::Settings(true) | Screen::Atlas | Screen::Waystones(_) | Screen::Fallen => {
                let eye = self.session.sim.player.eye();
                self.session.stream_at(eye);
                self.session.camera(self.clock, &self.settings)
            }
            _ => {
                self.session.update(dt as f64, want, &mut self.audio, &self.settings);
                if self.session.rescue_from_void() {
                    self.return_held();
                    self.begin_arrival();
                }
                if self.session.sim.player.dead && self.screen != Screen::Fallen {
                    let held = std::mem::take(&mut self.bag.held);
                    self.session.sim.lose(held);
                    self.bag.clear_search();
                    self.screen = Screen::Fallen;
                    self.session.release_zoom();
                    self.input.release_all();
                }
                // A pointer stack belongs to the current UI. Saving it while
                // detached from the inventory would lose it on a crash.
                if self.session.stream.read_error.is_none() && self.session.autosave_due() && self.bag.held.is_empty() {
                    self.session.start_autosave();
                }
                self.session.camera(self.clock, &self.settings)
            }
        };
        if self.session.stream.read_error.is_some() && self.screen != Screen::ReadFailure {
            self.return_held();
            self.bag.clear_search();
            self.input.release_all();
            self.ui.mouse.pressed = false;
            self.screen = Screen::ReadFailure;
        }
        if let Err(e) = self.session.poll_autosave() {
            self.report(format!("Autosave failed. Retrying in ten seconds. {e}"));
        }
        self.update_record(dt);
        if let Some(a) = &self.audio {
            let hush = matches!(self.screen, Screen::Pause | Screen::ReadFailure | Screen::Guide(_) | Screen::Journal(_) | Screen::Settings(true));
            a.dimension(self.session.sim.dimension());
            a.setting(self.session.is_backdrop(), self.session.cold());
            a.mix_levels(self.settings.volume, self.settings.music, self.settings.effects, self.settings.ambience, hush);
        }

        if let Some(a) = &mut self.audio {
            let driving = (self.screen == Screen::Play).then_some(&self.session.sim);
            a.engine(driving, self.session.ride.nose, self.session.ride.controls.throttle);
        }
        let playing = !self.session.is_backdrop();
        self.renderer.measure = self.figures && self.hud && self.screen == Screen::Play;
        let events = std::mem::take(&mut self.session.stream.events);
        // A pick belongs to the post-update world and player pose. Rendering
        // does not mutate either; the outline and HUD can share this exact hit.
        let pick = (self.hud && self.screen == Screen::Play && !self.session.vehicle_focus()).then(|| self.session.sim.target()).flatten();
        let mut frame = if matches!(self.screen, Screen::Arriving | Screen::ReadFailure) {
            // Upload terrain while it streams in, without shading an entire
            // hidden frame behind the opaque arrival screen.
            self.renderer.terrain.apply(&self.renderer.gpu, events);
            self.renderer.overlay_only()
        } else {
            let aspect = self.size.0 as f32 / self.size.1 as f32;
            self.session.populate(&mut self.stage, &scene, aspect, playing && self.hud && self.screen == Screen::Play, pick, &self.settings);
            self.renderer.render(&scene, &self.session.stream, events, &self.stage, out)
        };

        self.interface(pick, &scene);
        self.ui.finish(&self.renderer.gpu, &mut frame.encoder, out);
        self.prepared_ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.renderer.submit(frame);
        self.input.end_frame();
        self.cpu_ms += (t0.elapsed().as_secs_f32() * 1000.0 - self.cpu_ms) * 0.06;
    }

    fn pointer(&mut self) {
        let m = &mut self.ui.mouse;
        let free = !matches!(self.screen, Screen::Play | Screen::Arriving);
        m.down = free && self.input.buttons[0];
        m.alt_down = free && self.input.buttons[1];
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
        let radius = 145.0;
        let at = DVec3::new(home.x + t.cos() * radius, 0.0, home.z + t.sin() * radius);
        s.stream_at(at);
        // Look partly inwards, over the playable valley. Sample a fan in
        // front of the camera as well as the next few steps of its orbit.
        // Never ease up through the side of a hill as detail streams in.
        let yaw = t + std::f64::consts::PI + 0.72;
        let world = &s.sim.world;
        let height = |x: f64, z: f64| world.sky_at(x.floor() as i32, z.floor() as i32).max(0) as f64;
        let ground = height(at.x, at.z);
        let mut top = ground;
        for i in 1..=5 {
            let a = t + i as f64 * 0.05;
            top = top.max(height(home.x + a.cos() * radius, home.z + a.sin() * radius));
        }
        let mut near = ground;
        for angle in [yaw - 0.51, yaw, yaw + 0.51] {
            let (dx, dz) = angle.sin_cos();
            for distance in [9.0, 20.0, 40.0, 70.0, 105.0] {
                let v = height(at.x + dx * distance, at.z - dz * distance);
                if distance <= 20.0 { near = near.max(v); }
                top = top.max(v - 0.22 * distance);
            }
        }
        let goal = top + 36.0;
        let y = if self.look_down == 0.0 {
            let map = world.generator.surface(at.x - 32.0, at.z - 32.0, 16.0, 5);
            (map.h.iter().copied().fold(0.0, f32::max) as f64 + 36.0).max(goal)
        } else {
            let old = self.look_down as f64;
            let rate = if goal > old { 1.1 } else { 0.28 };
            (old + (goal - old) * (1.0 - (-rate * dt as f64).exp())).max(near + 13.0)
        };
        self.look_down = y as f32;
        Scene {
            eye: DVec3::new(at.x, y, at.z),
            yaw: yaw as f32,
            pitch: -0.21,
            fov_y: 62f32.to_radians(),
            clock: self.clock,
            days: s.sim.days,
            clouds: 0.44,
            horizon: self.settings.horizon as f32,
            ..Default::default()
        }
    }

    fn open_journal(&mut self) {
        self.adventures.open(&self.session.sim);
        self.screen = Screen::Journal(self.screen == Screen::Pause);
        self.input.release_all();
    }

    fn chart(&mut self) {
        if let Some(message) = self.adventures.chart(&mut self.session.sim) {
            self.session.say(message);
            self.screen = Screen::Play;
            self.input.release_all();
        }
    }

    fn open_guide(&mut self) {
        self.guide_page = screens::first_page(self.session.sim.dimension(), self.session.sim.player.mode);
        self.screen = Screen::Guide(self.screen == Screen::Pause);
        self.input.release_all();
    }

    /// Keys and buttons that act on the world. Returns movement.
    fn controls(&mut self, dt: f32) -> Intent {
        if self.input.take(K::F3) {
            self.figures = !self.figures;
            self.figure_time = -1.0;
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
                    self.input.release_all();
                } else {
                    self.console(&typed);
                }
                return Intent::default();
            }
            Screen::Satchel => {
                let typing = self.bag.search_focused;
                if esc || self.input.take(K::Tab) || (!typing && self.input.take(K::KeyE)) {
                    self.close_bag();
                } else if typing || !self.swap_belt(BagLayout::new(self.ui.size)) {
                    self.bag.edit_search(&typed, self.input.take(K::Backspace));
                }
                return Intent::default();
            }
            Screen::Machine(_) => {
                if esc || self.input.take(K::KeyE) || self.input.take(K::Tab) {
                    self.close_bag();
                } else {
                    self.swap_belt(BagLayout::machine(self.ui.size));
                }
                return Intent::default();
            }
            Screen::Waystones(_) | Screen::Atlas => {
                if esc || self.input.take(K::KeyM) || self.input.take(K::KeyE) {
                    self.input.release_all();
                    self.screen = Screen::Play;
                }
                return Intent::default();
            }
            Screen::Pause => {
                if esc {
                    self.input.release_all();
                    self.screen = Screen::Play;
                } else if self.input.take(K::KeyH) {
                    self.open_guide();
                } else if self.input.take(K::KeyJ) {
                    self.open_journal();
                }
                return Intent::default();
            }
            Screen::Records(at) => {
                self.record_input(at, esc);
                return Intent::default();
            }
            Screen::Journal(paused) => {
                let count = fellspar_core::worldgen::ruins::Ruin::ADVENTURES.len();
                if esc || self.input.take(K::KeyJ) {
                    self.screen = if paused { Screen::Pause } else { Screen::Play };
                    self.input.release_all();
                } else if self.input.take(K::Enter) || self.input.take(K::NumpadEnter) {
                    self.chart();
                } else if self.input.take(K::ArrowUp) || self.input.take(K::ArrowLeft) {
                    self.adventures.page = (self.adventures.page + count - 1) % count;
                } else if self.input.take(K::ArrowDown) || self.input.take(K::ArrowRight) {
                    self.adventures.page = (self.adventures.page + 1) % count;
                } else if self.input.take(K::KeyK) {
                    self.adventures.page = count - 1;
                } else if let Some(i) = self.input.digit() {
                    self.adventures.page = i;
                }
                return Intent::default();
            }
            Screen::Guide(paused) => {
                if esc || self.input.take(K::KeyH) || self.input.take(K::Enter) {
                    self.screen = if paused { Screen::Pause } else { Screen::Play };
                    self.input.release_all();
                } else if self.input.take(K::ArrowLeft) {
                    self.guide_page = screens::turn_page(self.guide_page, -1);
                } else if self.input.take(K::ArrowRight) {
                    self.guide_page = screens::turn_page(self.guide_page, 1);
                } else if let Some(i) = self.input.digit().filter(|&i| i < screens::GUIDE_PAGES) {
                    self.guide_page = i;
                }
                return Intent::default();
            }
            Screen::Fallen => {
                if self.input.take(K::Enter) || self.input.take(K::NumpadEnter) {
                    self.session.sim.player.revive();
                    self.begin_arrival();
                }
                return Intent::default();
            }
            Screen::Settings(inside) => {
                if esc {
                    self.save_settings();
                    self.screen = if inside { Screen::Pause } else { Screen::Title };
                }
                return Intent::default();
            }
            Screen::NewWorld => {
                let f = if self.form.on_seed { &mut self.form.seed } else { &mut self.form.name };
                if self.input.take(K::Backspace) {
                    f.pop();
                }
                f.extend(typed.chars().take(32usize.saturating_sub(f.chars().count())));
                if self.input.take(K::Tab) {
                    self.form.on_seed = !self.form.on_seed;
                }
                if esc {
                    self.screen = Screen::Title;
                } else if self.input.take(K::Enter) || self.input.take(K::NumpadEnter) {
                    let mode = if self.form.shape { Mode::Shape } else { Mode::Wander };
                    if let Err(e) = self.create(&self.form.name.clone(), &self.form.seed.clone(), mode) {
                        self.report(format!("Could not create this world. {e}"));
                    }
                }
                return Intent::default();
            }
            Screen::Title => {
                if self.input.take(K::Enter) || self.input.take(K::NumpadEnter) {
                    if self.list.rows.is_empty() {
                        self.form = Form::default();
                        self.screen = Screen::NewWorld;
                    } else {
                        self.open(0);
                    }
                }
                return Intent::default();
            }
            Screen::Worlds => {
                if esc && self.doomed.take().is_none() {
                    if self.archive.is_some() {
                        self.browse(false);
                    } else {
                        self.screen = Screen::Title;
                    }
                }
                return Intent::default();
            }
            _ => return Intent::default(),
        }
        if esc {
            if self.session.ride.plan.take().is_some() {
                self.input.release_all();
                return Intent::default();
            }
            self.screen = Screen::Pause;
            self.input.release_all();
            self.session.sim.rest();
            self.session.sim.draw = 0.0;
            return Intent::default();
        }

        if self.input.take(K::KeyJ) {
            self.open_journal();
            return Intent::default();
        }
        if self.input.take(K::KeyH) {
            self.open_guide();
            return Intent::default();
        }

        // Looking.
        let s = &mut self.session;
        let look = self.input.look;
        let scale = s.zoom(self.input.down(K::KeyZ), dt, self.settings.magnification);
        let speed = 0.0021 * self.settings.sensitivity * scale * (1.0 - s.sim.draw * 0.4);
        if s.sim.fleet.current().is_some() {
            self.pilot(dt, speed);
            return Intent::default();
        }
        let p = &mut s.sim.player;
        p.yaw = (p.yaw + look.x * speed).rem_euclid(std::f32::consts::TAU);
        let dy = look.y * speed * if self.settings.invert { -1.0 } else { 1.0 };
        p.pitch = (p.pitch - dy).clamp(-1.553, 1.553);
        s.nudge(vec2(look.x * speed, dy));

        if self.vehicle_action() { return self.walk_keys(); }
        let s = &mut self.session;

        // Belt.
        let p = &mut s.sim.player;
        if let Some(i) = self.input.digit() {
            p.held = i;
        }
        // A trackpad can send many tiny pixel deltas between rendered frames.
        if self.input.wheel != 0.0 {
            self.wheel_steps += self.input.wheel;
            let steps = self.wheel_steps.trunc().clamp(-1000.0, 1000.0) as i32;
            self.wheel_steps = self.wheel_steps.fract();
            p.held = (p.held as i32 - steps).rem_euclid(BELT as i32) as usize;
        }
        if self.input.hit(K::KeyQ) {
            let i = p.held;
            let all = self.input.down(K::ControlLeft) || self.input.down(K::ControlRight) || self.input.down(K::SuperLeft) || self.input.down(K::SuperRight);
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
        let [mine, act, _] = self.input.buttons;
        let fresh = self.input.clicked[0];
        if mine || fresh {
            s.strike(dt, fresh);
        } else {
            s.sim.rest();
        }
        let bow = s.bow(act, self.input.clicked[1], dt);
        let mut open = None;
        if !bow && (self.input.clicked[1] || act && s.sim.busy <= 0.0) {
            open = s.sim.use_button(self.input.clicked[1]);
        }
        if self.input.clicked[2] {
            self.pick_block();
        }
        if let Some(at) = open {
            let b = id_of(self.session.sim.world.get(at.0, at.1, at.2));
            let p = self.session.sim.player.pos;
            self.atlas.open(vec2(p.x as f32, p.z as f32));
            self.screen = match self.session.sim.machines.get(&at) {
                Some(Machine::Waystone(_)) => Screen::Waystones(at),
                Some(_) => Screen::Machine(at),
                None if b == fellspar_core::block::id::GRAMOPHONE => {
                    self.wheel_steps = 0.0;
                    if let Some((source, i)) = self.session.playing && source == at {
                        self.session.disc = i;
                    }
                    Screen::Records(at)
                }
                // Benches open the satchel, where nearby stations count.
                None if b != 0 => Screen::Satchel,
                None => Screen::Play,
            };
            self.input.release_all();
            return Intent::default();
        }

        if self.input.take(K::KeyE) || self.input.take(K::Tab) {
            self.screen = Screen::Satchel;
            if let Some(a) = &mut self.audio { a.play(Cue::Satchel, 0.8, 0.0, 1.0); }
            // The key that opened it must not land in the search box.
            self.input.release_all();
            return Intent::default();
        }
        if self.input.take(K::KeyM) {
            let p = &self.session.sim.player.pos;
            self.atlas.open(vec2(p.x as f32, p.z as f32));
            self.screen = Screen::Atlas;
            return Intent::default();
        }
        if self.input.take(K::Slash) || self.input.take(K::KeyT) {
            self.line.clear();
            self.history = None;
            self.screen = Screen::Console;
            return Intent::default();
        }
        self.walk_keys()
    }

    fn walk_keys(&self) -> Intent {
        Intent {
            forward: self.input.axis(K::KeyS, K::KeyW),
            strafe: self.input.axis(K::KeyA, K::KeyD),
            jump: self.input.down(K::Space) || self.input.hit(K::Space),
            sneak: self.input.down(K::ShiftLeft) || self.input.down(K::ShiftRight),
            sprint: self.input.down(K::ControlLeft) || self.input.down(K::ControlRight) || self.input.down(K::KeyR),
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
        self.line.extend(typed.chars().take(90usize.saturating_sub(self.line.chars().count())));
        if self.input.take(K::Backspace) {
            self.line.pop();
        }
        if self.input.take(K::ArrowUp) && !self.past.is_empty() {
            if self.history.is_none() {
                self.draft = self.line.clone();
            }
            let i = self.history.unwrap_or(self.past.len()).saturating_sub(1);
            self.line.clone_from(&self.past[i]);
            self.history = Some(i);
        }
        if self.input.take(K::ArrowDown)
            && let Some(i) = self.history {
            self.history = (i + 1 < self.past.len()).then_some(i + 1);
            self.line.clone_from(self.history.map_or(&self.draft, |k| &self.past[k]));
        }
        if self.input.take(K::Enter) || self.input.take(K::NumpadEnter) {
            let l = std::mem::take(&mut self.line);
            if !l.trim().is_empty() {
                let answer = self.command(&l);
                if self.past.last() != Some(&l) {
                    if self.past.len() == 64 { self.past.remove(0); }
                    self.past.push(l);
                }
                self.session.say(answer);
            }
            if self.screen == Screen::Console {
                self.screen = Screen::Play;
            }
            self.input.release_all();
        }
    }

    /// Run a console line and describe the result.
    pub fn command(&mut self, line: &str) -> String {
        if self.session.sim.fleet.current().is_some() {
            return "Press V to leave the vehicle first.".into();
        }
        self.session.ride.plan = None;
        let w: Vec<&str> = line.trim().trim_start_matches('/').split_whitespace().collect();
        let sim = &mut self.session.sim;
        let num = |i: usize| w.get(i).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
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
            Some("locate") => {
                let p = sim.player.pos.floor().as_ivec3();
                match locate::pin(&sim.world.generator, p.x, p.z, &w[1..].join(" ")) {
                    Ok((name, x, z)) => {
                        sim.pin = Some((x, z));
                        format!("{name} pinned at X {x}, Z {z}.")
                    }
                    Err(message) => message.into(),
                }
            }
            Some("go") => match (num(1), num(2), num(3)) {
                (Some(x), Some(y), Some(z)) => {
                    if x.abs().max(z.abs()) > 30_000_000.0 {
                        return "Coordinates must be within 30 million blocks.".into();
                    }
                    let y = y.clamp(-180.0, 440.0);
                    sim.player.relocate(DVec3::new(x, y, z));
                    // Finish loading the destination before gravity resumes.
                    // The same check as a waystone keeps a buried target safe.
                    self.begin_arrival();
                    format!("Travelling to {x:.0}, {y:.0}, {z:.0}.")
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
                if sim.dimension() == Dimension::Cinder && g > 0.0 {
                    return "Rain cannot reach Cinderdeep.".into();
                }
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
                    sim.creatures.push(Creature { summoned: true, ..Creature::new(k, DVec3::new(x, y + 0.05, z), i * 7919 + 13) });
                }
                format!("{n} {}", k.traits().name)
            }
            Some("seed") => format!("Seed {}", self.session.seed as i64),
            Some("home") => {
                sim.player.relocate(sim.player.spawn);
                self.begin_arrival();
                "Home.".into()
            }
            Some("dimension") => {
                let Some(to) = w.get(1).and_then(|v| crate::dimension_named(v)) else {
                    return "dimension surface | cinderdeep | skyreach".into();
                };
                match self.cross(to) {
                    Ok(()) => format!("Welcome to {}.", to.name()),
                    Err(reason) => reason,
                }
            }
            _ => "time, give, go, locate, mode, sky, call, home, seed, dimension".into(),
        }
    }

    /// Draw whichever windows are open and act on them.
    fn interface(&mut self, hit: Option<fellspar_core::physics::Hit>, scene: &Scene) {
        let gpu = &self.renderer.gpu;
        let t = self.clock;
        let mut pick = Pick::None;
        let mut bag = BagEvent::None;
        let mut travel = Travel::Stay;
        let mut record = screens::RecordAction::None;
        match self.screen {
            Screen::Title => {
                let last = self.list.rows.first().map(|w| w.0.as_str());
                pick = screens::title_screen(&mut self.ui, gpu, last, t);
            }
            Screen::Worlds => {
                let rows = &self.archive.as_ref().unwrap_or(&self.list).rows;
                pick = screens::worlds(&mut self.ui, gpu, rows, &mut self.scroll, self.doomed, self.archive.is_some());
            }
            Screen::NewWorld => pick = screens::new_world(&mut self.ui, gpu, &mut self.form),
            Screen::Settings(_) => {
                if screens::settings(&mut self.ui, gpu, &mut self.settings, &gpu.name) {
                    pick = Pick::Back;
                }
            }
            Screen::Arriving => screens::arriving(&mut self.ui, gpu, &self.session),
            Screen::ReadFailure => {
                let message = self.session.stream.read_error.as_deref().unwrap_or_default();
                pick = screens::read_failure(&mut self.ui, gpu, message, self.session.played);
            }
            Screen::Play => hud::draw(&mut self.ui, gpu, &self.session, self.hud, t, hit, scene),
            Screen::Pause => {
                pick = screens::pause(&mut self.ui, gpu, &self.session.name);
            }
            Screen::Records(at) => {
                let active = self.session.playing.filter(|&(source, _)| source == at).map(|(_, i)| i);
                record = screens::records(&mut self.ui, gpu, &self.session.sim, self.session.disc, active, t);
            }
            Screen::Journal(_) => pick = screens::journal(&mut self.ui, gpu, &self.session.sim, &mut self.adventures),
            Screen::Guide(_) => pick = screens::guide(&mut self.ui, gpu, &mut self.guide_page, self.session.sim.world.generator.has_vigils()),
            Screen::Satchel => bag = screens::satchel(&mut self.ui, gpu, &mut self.session, &mut self.bag),
            Screen::Machine(at) => bag = screens::machine(&mut self.ui, gpu, &mut self.session, &mut self.bag, at),
            Screen::Waystones(at) => travel = screens::travel(&mut self.ui, gpu, &self.session, &mut self.atlas, Some(at)),
            Screen::Atlas => travel = screens::travel(&mut self.ui, gpu, &self.session, &mut self.atlas, None),
            Screen::Console => screens::console(&mut self.ui, gpu, &self.line, t),
            Screen::Fallen => pick = screens::fallen(&mut self.ui, gpu, self.session.sim.lost_pack().is_some()),
        }
        if self.hud && self.settings.show_fps && !self.session.is_backdrop() && !matches!(self.screen, Screen::Arriving | Screen::ReadFailure) {
            let text = &self.counter.label;
            let w = self.ui.width(Face::Bold, 23.0, text);
            self.ui.rect(Rect::new(12.0, 12.0, w + 20.0, 35.0), ink::BLACK.a(0.6));
            self.ui.text(&self.renderer.gpu, Face::Bold, 23.0, vec2(22.0, 18.0), ink::WHITE, text);
        }
        if let Some((message, until)) = &self.error {
            if self.clock < *until {
                let r = Rect::new(24.0, self.ui.size.y - 78.0, self.ui.size.x - 48.0, 54.0);
                let width = self.ui.width(Face::Bold, 22.0, message);
                let size = (22.0 * (r.w - 24.0) / width.max(1.0)).clamp(12.0, 22.0);
                self.ui.bevel(r, ink::NIGHT, true);
                let clip = self.ui.push_clip(r.inset(6.0));
                self.ui.text_mid(&self.renderer.gpu, Face::Bold, size, r.mid(), ink::EMBER, message);
                self.ui.pop_clip(clip);
            } else {
                self.error = None;
            }
        }
        if self.figures && self.hud && self.screen == Screen::Play {
            self.show_figures();
        }

        if let Screen::Records(at) = self.screen {
            self.record_action(at, record);
        }
        if travel != Travel::Stay {
            self.tap();
            self.input.release_all();
            match travel {
                Travel::Close => self.screen = Screen::Play,
                Travel::Mark(pin) => self.session.sim.pin = pin,
                Travel::Waystone(p) => {
                    self.session.sim.travel_to(p);
                    self.begin_arrival();
                }
                Travel::Cross(d) => {
                    if let Err(e) = self.cross(d) { self.report(e); }
                }
                Travel::Stay => (),
            }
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
            BagEvent::Vehicle(kind) => self.choose_vehicle(kind),
        }
        if !matches!(pick, Pick::None) {
            self.tap();
            self.input.release_all();
        }
        match pick {
            Pick::None => {}
            Pick::Back => {
                if matches!(self.screen, Screen::Settings(_)) { self.save_settings(); }
                self.screen = match self.screen {
                    Screen::Settings(true) | Screen::Guide(true) | Screen::Journal(true) => Screen::Pause,
                    Screen::Pause | Screen::Guide(false) | Screen::Journal(false) => Screen::Play,
                    _ => Screen::Title,
                };
            }
            Pick::Continue => self.open(0),
            Pick::Open(i) => self.open(i),
            Pick::New => {
                self.form = Form::default();
                self.screen = Screen::NewWorld;
            }
            Pick::Worlds if self.screen == Screen::Worlds => self.doomed = None,
            Pick::Worlds => self.browse(false),
            Pick::Archive => self.browse(self.archive.is_none()),
            Pick::Restore(i) => {
                self.change_world(i, false);
                if self.archive.as_ref().is_some_and(|a| a.rows.is_empty()) { self.browse(false); }
            }
            Pick::Settings => self.screen = Screen::Settings(self.screen == Screen::Pause),
            Pick::Guide => self.open_guide(),
            Pick::Journal => self.open_journal(),
            Pick::Chart => self.chart(),
            Pick::Recall => {
                if self.session.sim.recall() { self.begin_arrival(); }
            }
            Pick::Retry => {
                self.session.retry_reads();
                self.screen = Screen::Arriving;
                self.renderer.cut();
            }
            Pick::Quit => self.quit = true,
            Pick::Leave => self.leave(),
            Pick::Create { name, seed, mode } => {
                if let Err(e) = self.create(&name, &seed, mode) {
                    self.report(format!("Could not create this world. {e}"));
                }
            }
            Pick::Remove(i) => {
                if self.doomed == Some(i) {
                    self.change_world(i, true);
                } else {
                    self.doomed = Some(i);
                }
            }
            Pick::Wake => {
                self.session.sim.player.revive();
                self.begin_arrival();
            }
        }
    }

    pub(crate) fn map_ready(&self) -> bool { self.atlas.ready() }

    pub(crate) fn guide_page(&self) -> Option<usize> {
        matches!(self.screen, Screen::Guide(_)).then_some(self.guide_page)
    }

    pub(crate) fn search_text(&self) -> &str { &self.bag.search }

    pub fn fps(&self) -> (f32, f32) {
        let n = self.at.clamp(1, 120);
        let mean = self.pace[..n].iter().sum::<f32>() / n as f32;
        let mut v = self.pace;
        let (_, p99, _) = v[..n].select_nth_unstable_by(n / 100, |a, b| b.total_cmp(a));
        (1000.0 / mean.max(0.001), *p99)
    }

    fn show_figures(&mut self) {
        // A heap census and text formatting on every frame would skew the
        // numbers this screen is meant to measure.
        if self.clock - self.figure_time >= 0.25 {
            self.figure_time = self.clock;
            let (fps, worst) = self.fps();
            let s = &self.session;
            let (p, t, g) = (&s.sim.player, &self.renderer.terrain.stats, &self.renderer.times);
            let (used, cap) = self.renderer.terrain.memory();
            let c = p.eye().floor().as_ivec3();
            let l = s.sim.world.light_at(c.x, c.y, c.z);
            let lines = &mut self.figure_lines;
            lines.clear();
            lines.push(format!("{}    {}", s.sim.dimension().name(), s.sim.dimension().biome_name(s.sim.world.biome_at(c.x, c.z))));
            lines.push(format!("X {:.1}   Y {:.1}   Z {:.1}", p.pos.x, p.pos.y, p.pos.z));
            lines.push(format!("Frame {:.1} ms   99th percentile {worst:.1} ms", 1000.0 / fps));
            if self.settings.auto_fps > 0 {
                let goal = resolution::target(&self.settings, self.refresh_hz);
                lines.push(format!("Scene {:.0}%   Auto target {goal:.0} FPS", self.renderer.quality.scale * 100.0));
            }
            if self.renderer.gpu.timestamps {
                lines.push(format!("CPU {:.2} ms   GPU {:.2} ms   Tick {:.2} ms", self.cpu_ms, g.total, s.sim.stats.micros as f32 / 1000.0));
                lines.push(format!("Shadow {:.2}   Land {:.2}   Water {:.2}   Post {:.2} ms", g.shadow, g.opaque, g.blend + g.mirror, g.post));
            } else {
                lines.push(format!("CPU {:.2} ms   GPU timings unavailable", self.cpu_ms));
            }
            lines.push(format!("{} / {} sections   {:.2} / {:.2} M quads", t.sections_drawn, t.sections, t.quads_drawn as f32 / 1e6, t.quads_total as f32 / 1e6));
            lines.push(format!("Land {} / {} MiB GPU   Blocks {} MiB", used >> 20, cap >> 20, s.sim.world.heap_bytes() >> 20));
            lines.push(format!("{} columns   {} jobs   {:.2} M peak quads", s.sim.world.columns.len(), s.stream.in_flight, t.peak_visible as f32 / 1e6));
            lines.push(format!("{} creatures   {} particles", s.sim.creatures.len(), s.particles.len()));
            lines.push(format!("Light   Sky {}   Red {}   Green {}   Blue {}", l & 15, l >> 4 & 15, l >> 8 & 15, l >> 12));
            if t.clipped { lines.push("Visible geometry reached the GPU limit".into()); }
        }
        let ui = &mut self.ui;
        let width = self.figure_lines.iter().map(|line| ui.width(Face::Body, 18.0, line)).fold(0.0, f32::max);
        let scale = ((ui.size.x * 0.475 - 40.0) / width.max(1.0)).min(1.0);
        let h = self.figure_lines.len() as f32 * 24.0 * scale + 20.0;
        ui.rect(Rect::new(12.0, 58.0, width * scale + 24.0, h), ink::NIGHT.a(0.80));
        for (i, line) in self.figure_lines.iter().enumerate() {
            ui.text(&self.renderer.gpu, Face::Body, 18.0 * scale, vec2(24.0, 68.0 + i as f32 * 24.0 * scale), if i == 0 { ink::TIDE } else { ink::PAPER }, line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_is_frames_per_elapsed_second_and_does_not_flicker() {
        let mut c = FpsCounter::default();
        for _ in 0..10 {
            c.sample(0.010);
            c.sample(0.025);
        }
        assert_eq!(c.label, "57 FPS");
        c.sample(0.001);
        assert_eq!(c.label, "57 FPS");
        c.sample(f32::NAN);
        c.sample(0.0);
        for _ in 0..85 { c.sample(1.0 / 120.0); }
        assert_eq!(c.label, "120 FPS");
    }
}
