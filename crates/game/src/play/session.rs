//! A world being played: the simulation plus everything needed to show it.

mod courts;
mod motion;
mod soundscape;
mod driving;

use super::particles::Particles;
use super::settings::Settings;
use crate::audio::{Adventure, Air, Audio, Cue, music::Mood};
use crate::models::{self, HandPose, Pose};
use crate::paint::{items::Skin, skin_layer};
use crate::render::Scene;
use crate::render::actors::{Stage, UNLIT, WHOLE, all_faces, light, rgb};
use fellspar_core::block::{self, Sound, id, id_of, reg};
use fellspar_core::creature::{Creature, Kind};
use fellspar_core::item::{Stack, Use, it};
use fellspar_core::player::{Intent, Mode, Player};
use fellspar_core::save::{SaveTask, Vault, WorldLock};
use fellspar_core::sim::{DT, Event, Machine, Sim};
use fellspar_core::stream::{CheckedEditSource, StreamConfig, Streamer};
use fellspar_core::tex::Tex;
use fellspar_core::world::World;
use fellspar_core::chunk::ColPos;
use fellspar_core::worldgen::{Dimension, Generator};
use fellspar_core::worldgen::far::Skyline;
use fellspar_core::worldgen::surface::Biome;
use glam::{DVec3, Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use std::io;
use std::path::Path;
use std::sync::Arc;

/// Movement runs at a fixed rate so it behaves the same at any frame rate.
const MOVE_DT: f64 = 1.0 / 120.0;
const VOID_LEVEL: f64 = -32.0;

pub struct Session {
    pub sim: Sim,
    pub stream: Streamer,
    pub(crate) played: bool,
    vault: Option<Arc<Vault>>,
    pub name: String,
    pub seed: u64,
    pub particles: Particles,
    pub(super) ride: driving::Driving,
    move_left: f64,
    pub(super) jump_queued: bool,
    /// Only a live session has a needle on a record.
    pub(crate) disc: usize,
    pub(crate) playing: Option<(fellspar_core::resonance::Pos, usize)>,
    tick_left: f64,
    hands: motion::Hands,
    motion: motion::Motion,
    sounds: soundscape::Soundscape,
    shake: f32,
    exposure: f32,
    lens: f32,
    zoom: motion::Zoom,
    wash: [f32; 4],
    /// One line of text and the seconds it has left.
    pub note: Option<(String, f32)>,
    pub feed: Vec<(Stack, f32)>,
    pub place: Option<(Biome, f32)>,
    here: Option<Biome>,
    pub named: f32,
    since_save: f32,
    saving: Option<SaveTask>,
    save_error: Option<io::Error>,
    flash: f32,
    /// Seconds since anything hostile was hunting nearby.
    calm: f32,
    last_chart_cell: Option<(i32, i32)>,
    /// Saved construction arriving from a background thread.
    built: Option<std::sync::mpsc::Receiver<(ColPos, Skyline)>>,
    // Drop after the streamer and the last asynchronous writer.
    world_lock: Option<Arc<WorldLock>>,
}

fn dry_floor(w: &World, x: i32, y: i32, z: i32) -> bool {
    safe_stance(w, DVec3::new(x as f64 + 0.5, y as f64 + 0.02, z as f64 + 0.5))
}

fn safe_stance(w: &World, p: DVec3) -> bool {
    use fellspar_core::player::BODY;
    let [x, y, z] = p.floor().as_ivec3().to_array();
    let sky = w.generator.dimension == Dimension::Aether;
    if y <= fellspar_core::chunk::Y_MIN + 1 || (sky && p.y <= VOID_LEVEL) { return false; }
    if !reg().solid(w.get(x, y - 1, z)) && !reg().solid(w.get(x, y, z)) { return false; }
    if BODY.stuck(w, p) || BODY.fluid(w, p).is_some() { return false; }
    // An open hatch has collision at the edge, but the centre can be a
    // shaft. Use the same downward collision as walking over the block.
    let (ground, hit) = BODY.slide(w, p, DVec3::NEG_Y * 1.05, false, &mut Vec::new());
    hit.floor && (!sky || ground.y > VOID_LEVEL) && BODY.fluid(w, ground).is_none()
}

/// A pleasant dry spot near the middle of the world.
fn find_start(g: &Generator) -> DVec3 {
    let mut fallback = None;
    for i in 0..3000 {
        // Golden-angle spiral outward.
        let (a, r) = (i as f64 * 2.399_963, 14.0 * (i as f64).sqrt());
        let (x, z) = ((a.cos() * r * 2.0).floor(), (a.sin() * r * 2.0).floor());
        let s = g.surface(x + 0.5, z + 0.5, 1.0, 5);
        let b = Biome::from_u8(s.biome[0]);
        let flat = s.h.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        if matches!(b, Biome::Sunmead | Biome::Emberfall | Biome::Duskwood | Biome::Highlands) && s.h[0] > 4.0 && flat.1 - flat.0 < 2.5 {
            fallback = Some(DVec3::new(x + 0.5, s.h[0] as f64 + 1.0, z + 0.5));
            if b == Biome::Sunmead || i > 900 {
                break;
            }
        }
    }
    fallback.unwrap_or_else(|| g.arrival())
}

impl Session {
    fn assemble(mut sim: Sim, vault: Option<Arc<Vault>>, name: String, seed: u64, set: &Settings, landing: bool) -> Session {
        sim.landing |= landing;
        sim.rules.crowd = set.wildlife as usize;
        let source: CheckedEditSource = match &vault {
            Some(v) => {
                let v = v.clone();
                Arc::new(move |c| v.try_apply(c))
            }
            None => Arc::new(|_| Ok(0)),
        };
        let config = StreamConfig { detail: set.detail, horizon: set.horizon, ..Default::default() };
        let stream = Streamer::checked(config, sim.world.generator.clone(), source);
        let in_hand = sim.player.holding();
        Session {
            sim,
            stream,
            played: false,
            vault,
            name,
            seed,
            particles: Particles::default(),
            ride: driving::Driving::default(),
            move_left: 0.0,
            jump_queued: false,
            disc: 0,
            playing: None,
            tick_left: 0.0,
            hands: motion::Hands::new(in_hand),
            motion: motion::Motion::default(),
            sounds: soundscape::Soundscape::default(),
            shake: 0.0,
            exposure: 1.0,
            lens: 1.0,
            zoom: motion::Zoom::default(),
            wash: [0.0; 4],
            note: None,
            feed: Vec::new(),
            place: None,
            here: None,
            named: 0.0,
            since_save: 0.0,
            saving: None,
            save_error: None,
            flash: 0.0,
            calm: 30.0,
            last_chart_cell: None,
            built: None,
            world_lock: None,
        }
    }

    pub fn create(dir: &Path, name: &str, seed: u64, mode: Mode, set: &Settings) -> io::Result<Session> {
        std::fs::create_dir_all(dir)?;
        let guard = Arc::new(WorldLock::acquire(dir)?);
        if dir.join("world.json").try_exists()? { return Err(io::Error::other("A world already exists here.")); }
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
        s.world_lock = Some(guard);
        s.save()?;
        Ok(s)
    }

    pub fn open(dir: &Path, set: &Settings) -> io::Result<Session> {
        let (guard, h, vault) = Vault::open_world(dir)?;
        let backup = h.backup_version();
        let vault = Arc::new(vault);
        let (name, seed) = (h.name.clone(), h.seed);
        let mut s = Self::assemble(Vault::restore(h), Some(vault.clone()), name, seed, set, false);
        s.world_lock = Some(Arc::new(guard));
        if let Some(version) = backup { s.say(format!("A {version} backup is in your world folder.")); }
        s.index_land(vault);
        Ok(s)
    }

    /// The current session stays playable if opening or saving the destination fails.
    pub fn cross(&mut self, to: Dimension, set: &Settings) -> io::Result<Session> {
        let home = self.vault.as_ref().ok_or_else(|| io::Error::other("Open a world first"))?;
        let vault = Arc::new(home.other(to)?);
        self.save()?;
        let sim = self.sim.crossing(self.seed, to).ok_or_else(|| io::Error::other("No crossing available"))?;
        let pos = sim.player.pos.floor();
        // Include both children of split nodes and the lighting border.
        vault.check_arrival(ColPos::of_block(pos.x as i32, pos.z as i32), set.detail.ceil() as u8 + 3)?;
        let mut next = Self::assemble(sim, Some(vault.clone()), self.name.clone(), self.seed, set, false);
        next.world_lock.clone_from(&self.world_lock);
        next.save()?;
        next.index_land(vault);
        next.say(format!("{}    /    M opens the atlas", to.name()));
        Ok(next)
    }

    fn index_land(&mut self, vault: Arc<Vault>) {
        // Rebuild the outlines of everything built here, nearest first, so it
        // appears on the horizon.
        // Limit the backlog on large saves when a frame is busy or paused.
        let (send, recv) = std::sync::mpsc::sync_channel(64);
        let g = self.sim.world.generator.clone();
        let at = ColPos::of_block(self.sim.player.pos.x as i32, self.sim.player.pos.z as i32);
        std::thread::spawn(move || {
            let mut list = vault.edited_columns();
            list.sort_by_key(|p| ((p.x - at.x) as i64).pow(2) + ((p.z - at.z) as i64).pow(2));
            for p in list {
                if let Ok(Some(k)) = Skyline::from_saved(&g, p, |c| vault.try_apply(c)) {
                    // The world was closed: stop quietly.
                    if send.send((p, k)).is_err() {
                        return;
                    }
                }
            }
        });
        self.built = Some(recv);
    }

    /// Scenery behind the title screen.
    pub fn backdrop(seed: u64, set: &Settings) -> Session {
        let world = World::new(seed);
        let start = find_start(&world.generator);
        let mut sim = Sim::new(world, Player::new(start, Mode::Shape));
        sim.days = 0.36;
        Session::assemble(sim, None, String::new(), seed, set, true)
    }

    pub(super) fn cold(&self) -> bool {
        self.here.is_some_and(|b| b.cold())
    }

    pub fn is_backdrop(&self) -> bool {
        self.vault.is_none()
    }

    /// Closing and crossing are explicit checkpoints. Retry an earlier
    /// failure with the latest state instead of leaving a stale save behind.
    pub fn save(&mut self) -> io::Result<()> {
        self.finish_autosave();
        // A world that never opened must keep its original checkpoint.
        if self.stream.read_error.is_some() && !self.played { return Ok(()); }
        self.save_error = None;
        if let Some(v) = &self.vault && let Err(e) = v.save(&self.name, self.seed, &mut self.sim) {
            // Retry in ten seconds. Do not retry every frame on a full disk.
            self.since_save = 50.0;
            return Err(e);
        }
        self.since_save = 0.0;
        Ok(())
    }

    pub fn start_autosave(&mut self) {
        if let Some(v) = &self.vault && self.saving.is_none() {
            match v.autosave(&self.name, self.seed, &mut self.sim) {
                Ok(task) => {
                    self.saving = Some(task);
                    self.since_save = 0.0;
                }
                Err(e) => {
                    self.save_error = Some(e);
                    self.since_save = 50.0;
                }
            }
        }
    }

    pub(crate) fn finish_autosave(&mut self) {
        if let Some(task) = self.saving.take() && let Err(e) = task.finish() {
            // A retry can reconstruct even a checkpoint interrupted before
            // compression. Edits queued in the region cache are retained too.
            for l in self.sim.world.columns.values_mut() { l.unsaved |= l.edited != 0; }
            self.save_error = Some(e);
            self.since_save = 50.0;
        }
    }

    pub fn poll_autosave(&mut self) -> io::Result<()> {
        if self.saving.as_ref().is_some_and(SaveTask::finished) { self.finish_autosave(); }
        self.save_error.take().map_or(Ok(()), Err)
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), 4.5));
    }

    /// Ready to be shown: the ground around the player exists.
    pub fn arrived(&self) -> bool {
        self.stream.read_error.is_none() && !self.sim.landing && !self.sim.check_landing
            && self.sim.world.ready(self.sim.player.pos.x.floor() as i32, self.sim.player.pos.z.floor() as i32) && self.stream.progress() > 0.90
    }

    pub fn retry_reads(&mut self) {
        if let Some(v) = &self.vault { v.retry_reads(); }
        self.stream.retry_reads();
    }

    /// Stream land around a point.
    pub fn stream_at(&mut self, p: DVec3) {
        if let Some(r) = &self.built {
            // A few per frame; each may redraw a piece of the distance.
            for (p, k) in r.try_iter().take(16) {
                self.stream.show_changes(p, k);
            }
        }
        self.stream.update(&mut self.sim.world, p.x, p.z);
        // An edited column leaving memory may be requested again next
        // frame. Its base must include all work from an older checkpoint.
        if self.saving.is_some() && self.stream.unloaded.iter().any(|(_, l)| l.edited != 0) {
            self.finish_autosave();
        }
        for (_, l) in std::mem::take(&mut self.stream.unloaded) {
            if let (Some(v), true) = (&self.vault, l.unsaved) {
                v.store(&l.col, l.edited);
            }
        }
        if self.stream.read_error.is_none() && (self.sim.landing || self.sim.check_landing) && !self.is_backdrop() {
            self.finish_landing();
        }
    }

    /// A known bed or waystone might since have been walled in. Try the
    /// nearest dry, walkable position before handing control to the player.
    fn finish_landing(&mut self) {
        let p = self.sim.player.pos;
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        let w = &self.sim.world;
        if ![-4, 4].iter().all(|i| [-4, 4].iter().all(|j| w.ready(x + i, z + j))) {
            return;
        }
        let first = self.sim.landing;
        let ground = |x, z| w.ground(x, z).filter(|&y| y > fellspar_core::chunk::Y_MIN + 1);
        let mut home = p;
        let mut best = f64::INFINITY;
        let flying = self.sim.player.flying && self.sim.player.mode == Mode::Shape;
        if !first && self.sim.fleet.room_to_land(p) && (if flying { !fellspar_core::player::BODY.stuck(w, p) } else { safe_stance(w, p) }) {
            best = 0.0;
        }
        for r in 0i32..=4 {
            if best <= (r * r) as f64 { break; }
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dz.abs()) != r { continue; }
                    let (u, v) = (x + dx, z + dz);
                    let top = ground(u, v);
                    let y = if first { top.unwrap_or(p.y.floor() as i32) } else { p.y.floor() as i32 };
                    for feet in [Some(y), Some(y + 1), Some(y - 1), Some(y + 2), Some(y - 2), top].into_iter().flatten() {
                        if !dry_floor(w, u, feet, v) { continue; }
                        let q = DVec3::new(u as f64 + 0.5, feet as f64 + 0.02, v as f64 + 0.5);
                        let d = q.distance_squared(p);
                        if d < best && self.sim.fleet.room_to_land(q) {
                            home = q;
                            best = d;
                        }
                    }
                }
            }
        }
        if !best.is_finite() && !first && p.distance_squared(self.sim.player.spawn) > 1.0 {
            self.sim.player.relocate(self.sim.player.spawn);
            return;
        }
        if !best.is_finite() {
            // A player can mine away an entire island or flood the last
            // bed. Try dry ground farther out before adding a safety ledge.
            home = self.emergency_landing(p);
        }
        self.sim.player.relocate(home);
        self.sim.check_landing = false;
        self.sim.landing = false;
        if first {
            self.sim.player.spawn = home;
            if self.sim.dimension() != Dimension::Surface {
                // Both outlying landing platforms reserve a socket two steps east.
                let at = (x + 2, home.y.floor() as i32, z);
                let world = &mut self.sim.world;
                if dry_floor(world, at.0, at.1, at.2)
                    && [at.1, at.1 + 1].iter().all(|&y| reg().def(world.get(at.0, y, at.2)).replaceable) {
                    world.set(at.0, at.1, at.2, id::WAYSTONE);
                    world.set(at.0, at.1 + 1, at.2, id::WAYSTONE_TOP);
                    self.sim.machines.insert(at, Machine::Waystone("Crossing".into()));
                }
            } else {
                self.say("J  Adventures     E  Crafting     M  Atlas     H  Field guide");
            }
        }
    }

    fn emergency_landing(&mut self, p: DVec3) -> DVec3 {
        use fellspar_core::chunk::{Y_MAX, Y_MIN};
        let sky = self.sim.dimension() == Dimension::Aether;
        let w = &mut self.sim.world;
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        let point = |x: i32, y: i32, z: i32| DVec3::new(x as f64 + 0.5, y as f64 + 0.02, z as f64 + 0.5);
        for r in 5i32..=24 {
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dz.abs()) != r { continue; }
                    let (u, v) = (x + dx, z + dz);
                    if w.ready(u, v) && let Some(y) = w.ground(u, v) && dry_floor(w, u, y, v)
                        && self.sim.fleet.room_to_land(point(u, y, v)) {
                        self.say("Your landing was blocked. Found dry ground nearby.");
                        return point(u, y, v);
                    }
                }
            }
        }
        // Only use empty air. Never carve through an existing build or
        // overwrite a container to restore the way home.
        let base = (p.y.floor() as i32 - 1).clamp(if sky { 0 } else { Y_MIN + 2 }, Y_MAX - 1);
        for y in (base..Y_MAX).chain(((if sky { 0 } else { Y_MIN + 2 })..base).rev()) {
            if !self.sim.fleet.room_for_ledge(DVec3::new(x as f64, y as f64, z as f64)) { continue; }
            if !(-1..=1).all(|dx| (-1..=1).all(|dz|
                (0..=2).all(|dy| w.get(x + dx, y + dy, z + dz) == id::AIR))) { continue; }
            for dx in -1..=1 {
                for dz in -1..=1 {
                    w.set(x + dx, y, z + dz, id::FELL_BRICK);
                }
            }
            self.say("The old landing was gone. A new ledge caught you.");
            return point(x, y + 1, z);
        }
        point(x, Y_MAX, z)
    }

    pub fn check_arrival(&mut self) {
        self.sim.fleet.abandon();
        self.ride = driving::Driving::default();
        self.sounds = soundscape::Soundscape::default();
        self.sim.check_landing = true;
        self.sim.rest();
        self.sim.draw = 0.0;
        self.move_left = 0.0;
        self.jump_queued = false;
    }

    /// Below the lowest island there is nothing to land on. A gust
    /// returns wanderers to the last safe bed with their equipment intact.
    pub fn rescue_from_void(&mut self) -> bool {
        if self.sim.dimension() != Dimension::Aether { return false; }
        let p = &mut self.sim.player;
        if p.dead || p.pos.y > VOID_LEVEL || (p.mode == Mode::Shape && p.flying) { return false; }
        self.sim.fleet.abandon();
        p.relocate(p.spawn);
        if p.mode == Mode::Wander {
            p.exhaust(3.0);
        }
        self.sim.events.push(Event::Teleported);
        self.say("An updraft carried you home.");
        true
    }

    pub fn autosave_due(&self) -> bool {
        self.since_save > 60.0 && self.saving.is_none()
    }

    /// Advance the world by one frame.
    pub fn update(&mut self, dt: f64, want: Intent, audio: &mut Option<Audio>, set: &Settings) {
        self.sim.rules.crowd = set.wildlife as usize;
        self.particles.set_density(set.particles);
        let mut footstep = false;
        let mut travel_time = 0.0;
        let p = &mut self.sim.player;
        if !p.dead {
            // At high refresh rates a whole tap can occur between physics ticks.
            self.jump_queued |= want.jump;
            self.move_left += dt.min(0.1);
            while self.move_left >= MOVE_DT {
                self.move_left -= MOVE_DT;
                if self.sim.fleet.current().is_some() {
                    self.pilot_step();
                    continue;
                }
                travel_time += MOVE_DT;
                let movement = Intent { jump: want.jump | std::mem::take(&mut self.jump_queued), ..want };
                let before = self.sim.player.stride;
                let drop = self.sim.player.travel_among(&self.sim.world, &self.sim.fleet, movement, MOVE_DT);
                if let Some(drop) = drop {
                    self.sim.landed(drop);
                }
                let p = &self.sim.player;
                footstep |= self.motion.travel((p.stride - before) as f32, p.sprinting);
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
        // Fluid contacts are refreshed by travel. A render-only frame right
        // after relocation still has the player's cleared contact flags.
        if audio.is_none() {
            self.sounds = soundscape::Soundscape::default();
        } else if self.sim.player.dead {
            self.sounds.fallen(&self.sim.player);
        } else if self.sim.fleet.current().is_some() {
            self.sounds.seated(&self.sim.player);
        } else if let Some(a) = audio
            && travel_time > 0.0
            && let Some((cue, gain, pan)) = self.sounds.travel(&self.sim.player, travel_time as f32)
        {
            a.play(cue, gain, pan, 1.0);
        }
        if footstep { self.walk_sounds(audio); }
        self.present(dt as f32, audio, set);

        self.since_save += dt as f32;
    }

    fn walk_sounds(&mut self, audio: &mut Option<Audio>) {
        let p = &self.sim.player;
        let c = p.pos.floor().as_ivec3();
        // Thin covers sound like themselves, not like what is under them.
        let on = self.sim.world.get(c.x, c.y, c.z);
        let under = if reg().solid(on) || id_of(on) == id::SNOW_COVER { on } else { self.sim.world.get(c.x, (p.pos.y - 0.2).floor() as i32, c.z) };
        if let Some(a) = audio {
            let g = if p.sneaking { 0.25 } else if p.sprinting { 1.0 } else { 0.7 };
            if p.wading.is_some() {
                if p.wading != Some(id::WATER) || self.sounds.wade() {
                    a.play(Cue::Step(Sound::Fluid), g, 0.0, 1.0);
                }
            } else if under != id::AIR {
                a.play(Cue::Step(reg().def(under).sound), g, 0.0, 1.0);
            }
        }
        if self.sim.player.sprinting && under != id::AIR {
            let at = self.sim.player.pos;
            self.particles.chips([at.x.floor() as i32, (at.y - 0.2).floor() as i32, at.z.floor() as i32], 2, under, 3);
        }
    }

    /// Turn simulation events into sound, particles and messages.
    fn hear(&mut self, audio: &mut Option<Audio>) {
        if self.sim.events.is_empty() { return; }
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
                    let (near, far) = if c == Cue::Vehicle(crate::audio::VehicleSound::Blast) { (54.0, 220.0) } else { (7.0, 64.0) };
                    let fall = (1.0 / (1.0 + (l / near).powi(2))) as f32 * (1.0 - (l / far).min(1.0)) as f32;
                    let pan = (d.dot(right) / l.max(1.5)) as f32;
                    a.play(c, gain * fall, pan, pitch);
                }
            }
        };
        let mid = |p: (i32, i32, i32)| DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.5, p.2 as f64 + 0.5);
        let mut events = std::mem::take(&mut self.sim.events);
        let mut drill = None;
        for e in events.drain(..) {
            match e {
                Event::Drill { at } => {
                    drill = Some(at);
                    play(Cue::Adventure(Adventure::Drill), Some(mid(at)), 0.94, 1.0);
                }
                Event::Broke { at, state } => {
                    // The cut has one material impact, but all nine faces shed chips.
                    let cut = drill.filter(|p| p.0.abs_diff(at.0) <= 1 && p.1.abs_diff(at.1) <= 1 && p.2.abs_diff(at.2) <= 1);
                    if cut.is_none_or(|p| p == at) {
                        play(Cue::Break(reg().def(state).sound), Some(mid(at)), if cut.is_some() { 0.48 } else { 1.0 }, 1.0);
                    }
                    self.particles.burst([at.0, at.1, at.2], state);
                }
                Event::Placed { at, state } => {
                    play(Cue::Place(reg().def(state).sound), Some(mid(at)), 1.0, 1.0);
                    self.hands.swing = Some(0.0);
                }
                Event::Dug { at, face, state } => {
                    if drill != Some(at) {
                        play(Cue::Dig(reg().def(state).sound), Some(mid(at)), 1.0, 1.0);
                    }
                    self.particles.chips([at.0, at.1, at.2], face, state, 4);
                }
                Event::Step { .. } => {}
                Event::Landed { drop } => {
                    self.motion.land(drop as f32);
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
                    self.sim.fleet.abandon();
                    self.ride = driving::Driving::default();
                    play(Cue::Fall, None, 1.0, 1.0);
                    self.sim.fall_apart();
                }
                Event::Ate(food) | Event::Drank(food) => {
                    let sound = if matches!(e, Event::Drank(_)) { Cue::Drink } else { Cue::Eat };
                    play(sound, None, 1.0, 1.0);
                    self.hands.consume = Some((food, 0.0));
                    self.hands.swing = None;
                }
                Event::Picked(s) => {
                    self.sounds.picked();
                    play(Cue::Pick, None, 0.8, 1.0);
                    match self.feed.iter_mut().find(|f| f.0.id == s.id) {
                        Some(f) => {
                            f.0.n = f.0.n.saturating_add(s.n);
                            f.1 = 3.0;
                        }
                        None => self.feed.push((s, 3.0)),
                    }
                }
                Event::ToolBroke => {
                    play(Cue::Snap, None, 1.0, 1.0);
                    self.note = Some(("Your tool gave out.".into(), 3.0));
                }
                Event::Voice { kind, at } => {
                    // Let the warning carry across a court without losing its direction.
                    let source = if kind.keeper() { at.lerp(eye, 0.26) } else { at };
                    play(Cue::Voice(kind), Some(source), 1.0, 1.0);
                }
                Event::Wounded { kind, at } => {
                    play(Cue::Wound(kind), Some(at), 1.0, 1.0);
                    let p = at + DVec3::Y * kind.traits().body.height * 0.6;
                    self.particles.sparks(p, 7, 2.2, 0.8, 0xFFE0C0, 0.35, 0.07, 6.0);
                }
                Event::Slain { kind, at } => {
                    play(Cue::Slain(kind), Some(at), 1.0, 1.0);
                    self.particles.dust(at + DVec3::Y * 0.4, 16, 1.3, 0xD8D4E0);
                    if let Some(crest) = kind.crest() {
                        self.shake = self.shake.max(0.35);
                        self.particles.sparks(at + DVec3::Y, 38, 4.8, 2.6, 0xFFCC64, 1.1, 0.12, 4.5);
                        self.particles.sparks(at + DVec3::Y, 20, 2.8, 4.5, 0x71FFE6, 1.35, 0.14, 3.0);
                        let victory = self.sim.creatures.iter().any(|c| c.kind == Kind::Drop && c.item.id == crest && c.pos.distance_squared(at) < 4.0);
                        if victory {
                            play(Cue::Adventure(Adventure::Crest), None, 0.92, 1.0);
                            let finale = fellspar_core::worldgen::ruins::Ruin::StarfallPalace;
                            let journal = &self.sim.player.journal;
                            let msg = if kind == Kind::Moonwake {
                                "Moonwake dives into the stars. Forge a Star Mantle with its crest at the anvil.".into()
                            } else if kind == Kind::Kilnheart {
                                "Kilnheart fell. Forge an Ember Drill at an anvil with its crest, 5 Iron Bars and 2 Ember Hearts.".into()
                            } else if journal.prerequisite(finale).is_none() && !journal.cleared(finale) {
                                if self.sim.world.generator.has_vigils() {
                                    "Six keepers defeated. Moonwake calls from Skyreach. Press J for the route.".into()
                                } else {
                                    "Six keepers defeated. Select Moonwake with J and ring your crafted bell.".into()
                                }
                            } else {
                                format!("{} defeated. Play its record on a Gramophone. Press J to continue.", kind.traits().name)
                            };
                            self.note = Some((msg, 6.0));
                        }
                    } else if kind == Kind::Colossus {
                        self.note = Some(("The Colossus comes to rest.".into(), 6.0));
                        self.shake = 0.6;
                    }
                }
                Event::Faded { at } => {
                    play(Cue::Fade, Some(at), 1.0, 1.0);
                    self.particles.dust(at + DVec3::Y, 14, 0.8, 0xC4D6E6);
                }
                Event::Slam { at } | Event::VigilStrike { at, .. } | Event::VigilBell { at } => {
                    if let Event::VigilStrike { attack, .. } = e && let Some(effect) = Adventure::attack(attack) {
                        play(Cue::Adventure(effect), Some(at), 1.15, 1.0);
                        if attack.is_volley() { continue; }
                    } else if matches!(e, Event::VigilBell { .. }) {
                        // The player rings the bell. The dust rises at the centre.
                        let bell = match self.sim.dimension() {
                            Dimension::Surface => Adventure::Bell,
                            _ => Adventure::DeepBell,
                        };
                        let pitch = if self.sim.keeper().is_some_and(|c| c.kind.sovereign()) { 0.84 } else { 1.0 };
                        play(Cue::Adventure(bell), None, 0.80, pitch);
                    } else {
                        play(Cue::Slam, Some(at), 1.6, 1.0);
                    }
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
                    let level = if self.sim.trial.is_some() { 0.85 } else { 1.5 };
                    play(Cue::Chime(voice), Some(mid(at)), level, 2f32.powf((note as f32 - 12.0) / 12.0));
                    let hue = [0xFF7A6A, 0xFFC25A, 0xB8F06A, 0x6AF0D0, 0x7AB0FF, 0xD890FF][note as usize % 6];
                    self.particles.sparks(mid(at) + DVec3::Y * 0.7, 2, 0.2, 1.1, hue, 0.8, 0.09, 0.0);
                }
                Event::Click { at } => play(Cue::Click, Some(mid(at)), 1.0, 1.0),
                Event::Opened { at } => play(Cue::Hinge, Some(mid(at)), 1.0, 1.0),
                Event::Splash { at } => {
                    self.sounds.splashed();
                    play(Cue::Splash, Some(at), 1.0, 1.0);
                    self.particles.splash(at, 14);
                }
                Event::Swung => {
                    self.hands.consume = None;
                    let slash = matches!(self.sim.player.holding().def().does,
                        Use::Tool { tool: block::Tool::Blade | block::Tool::Sickle, .. });
                    play(if slash { Cue::Slash } else { Cue::Swing }, None, 1.0, 1.0);
                    self.hands.swing = Some(0.0);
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
                    self.sounds = soundscape::Soundscape::default();
                    self.motion = motion::Motion::default();
                    play(Cue::Warp, None, 1.0, 1.0);
                    let at = self.sim.player.pos + DVec3::Y;
                    self.particles.sparks(at, 40, 2.4, 0.6, 0x8CF2FF, 1.2, 0.08, -0.4);
                }
                Event::Vehicle(effect) => self.vehicle_effect(effect, &mut play),
                Event::Say(s) => self.note = Some((s.into(), 4.5)),
            }
        }
        // Effects like death can enqueue fresh events for the next tick.
        if self.sim.events.is_empty() { self.sim.events = events; }
    }

    /// Smooth values that only matter to the eye and ear.
    fn present(&mut self, dt: f32, audio: &mut Option<Audio>, set: &Settings) {
        self.vehicle_effects(dt);
        let sim = &mut self.sim;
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
                if sim.dimension() == Dimension::Surface && !matches!(b, Biome::River | Biome::Beach) && self.here.is_some() {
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
        if self.last_chart_cell != Some(cell) {
            self.last_chart_cell = Some(cell);
            for dz in -7i32..=7 {
                for dx in -7i32..=7 {
                    if dx * dx + dz * dz <= 52 {
                        sim.chart_seen.insert((cell.0 + dx, cell.1 + dz));
                    }
                }
            }
        }

        let drawing = sim.draw > 0.0;
        let equipped = self.hands.update(dt, p.holding(), drawing);
        if equipped {
            self.named = 2.2;
        }
        self.motion.update(dt, p, set.bob, drawing);
        let lens = if p.sprinting && !p.flying { 1.09 } else if p.flying && p.sprinting { 1.14 } else { 1.0 } - sim.draw * 0.16;
        let lens = sim.fleet.current().map_or(lens, |v| 1.0 + (v.vel.length() / 460.0).min(0.13) as f32);
        self.lens += (lens - self.lens) * (1.0 - (-9.0 * dt).exp());

        self.particles.ambient(&sim.world, eye, sim.night(), dt);
        self.particles.update(&sim.world, dt);

        let keeper = sim.keeper().map(|c| c.kind).or_else(|| sim.siege.as_ref().map(|_| Kind::Kilnheart));
        let hunted = keeper.is_some() || sim.creatures.iter().any(|c| c.kind.traits().hostile && c.mood == fellspar_core::creature::Mood::Hunt && c.pos.distance(p.pos) < 22.0);
        self.calm = if hunted { 0.0 } else { self.calm + dt };
        if let Some(a) = audio {
            a.encounter(keeper);
            let deep = 1.0 - sky;
            let high = ((p.pos.y - 60.0) / 180.0).clamp(0.0, 1.0) as f32;
            let warm = !self.here.is_some_and(|b| b.cold() || b.arid() || b.is_water());
            let night = sim.night();
            let lift = equipped && !self.hands.held.is_empty() && self.hands.swing.is_none();
            if let Some(cue) = self.sounds.hands(dt, lift, sim.draw) {
                a.play(cue, if cue == Cue::Draw { 0.9 } else { 0.65 }, 0.12, 1.0);
            }
            let (shore, forest) = self.sounds.outdoors(&sim.world, eye, dt, sky, night);
            a.air(
                Air {
                    shore,
                    forest,
                    wind: (0.16 + high * 0.6 + sim.weather.storm * 0.5) * (1.0 - deep * 0.95),
                    rain: if sim.weather.storm > 0.12 { sim.weather.storm * (0.15 + 0.85 * sky) } else { 0.0 },
                    cave: (deep * 1.3 - 0.3).clamp(0.0, 1.0) * if (p.pos.y as i32) < sim.world.sky_at(c.x, c.z) - 6 { 1.0 } else { 0.2 },
                    under: self.sounds.under() as u8 as f32,
                    crickets: if night && warm && sim.weather.storm < 0.2 { sky } else { 0.0 },
                },
                if self.calm < 5.0 { Mood::Danger } else if deep > 0.75 { Mood::Deep } else if night { Mood::Night } else { Mood::Day },
            );
        }
    }

    /// Let the hand lag behind quick turns.
    pub fn nudge(&mut self, radians: Vec2) {
        self.motion.turn(radians);
    }

    /// Fast picks can break a succession of blocks before any of them
    /// emits the first chip sound. Continue the stroke while the tool
    /// is working, including instant harvests. A held miss stays still.
    pub fn strike(&mut self, dt: f32, fresh: bool) {
        let start = self.sim.events.len();
        self.sim.strike(dt, fresh);
        if !fresh && self.sim.player.mode == Mode::Wander && self.hands.swing.is_none_or(|s| s >= 0.8)
            && (self.sim.mining.is_some() || self.sim.events[start..].iter().any(|e| matches!(e, Event::Broke { .. })))
        {
            self.hands.swing = Some(0.0);
        }
    }

    pub fn zoom(&mut self, held: bool, dt: f32, power: f32) -> f32 {
        self.zoom.advance(held, dt);
        self.zoom.scale(power)
    }

    pub fn release_zoom(&mut self) {
        self.zoom = motion::Zoom::default();
    }

    pub fn camera(&self, clock: f32, set: &Settings) -> Scene {
        let p = &self.sim.player;
        let k = (self.move_left / MOVE_DT).clamp(0.0, 1.0);
        let mut eye = p.last.lerp(p.pos, k) + DVec3::Y * p.eye_height();
        let mut roll = 0.0;
        let (mut yaw, mut pitch) = (p.yaw, p.pitch);
        if let Some(view) = self.vehicle_camera(k) {
            (eye, yaw, pitch, roll) = (view.eye, view.yaw, view.pitch, view.roll);
        } else if set.bob && !p.flying {
            let shift = self.motion.eye(k as f32) * self.zoom.scale(set.magnification);
            let right = DVec3::new((p.yaw as f64).cos(), 0.0, (p.yaw as f64).sin());
            eye += right * shift.x as f64 + DVec3::Y * shift.y as f64;
            roll += shift.x * 0.076;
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
            dimension: self.sim.world.generator.dimension,
            eye,
            yaw,
            pitch,
            roll,
            fov_y: self.zoom.fov((set.fov * self.lens).to_radians(), set.magnification),
            clock,
            days: self.sim.days,
            wind: w.wind,
            clouds: w.cloud,
            rain: if cold { 0.0 } else { wet },
            snow: if cold { wet } else { 0.0 },
            flash: self.flash * self.flash,
            exposure: self.exposure * set.brightness,
            night_fill: set.night_fill,
            horizon: set.horizon as f32,
            wash,
            ..Default::default()
        }.in_world(&self.sim.world)
    }

    /// Everything that is not terrain.
    pub fn populate(&self, stage: &mut Stage, scene: &Scene, aspect: f32, show_hand: bool, hit: Option<fellspar_core::physics::Hit>, settings: &Settings) {
        stage.clear();
        stage.lens_scale2 = ((scene.fov_y * 0.5).tan() / 37.0_f32.to_radians().tan()).min(1.0).powi(2);
        let w = &self.sim.world;
        let eye = scene.eye;
        let frustum = scene.frustum(aspect);
        let mirror = (settings.reflections == 2 && scene.submerged != 2).then(|| scene.water_frustum(aspect));
        let alpha = (self.tick_left / DT).clamp(0.0, 1.0);
        let cam = Quat::from_rotation_y(-scene.yaw) * Quat::from_rotation_x(scene.pitch);

        for c in &self.sim.creatures {
            let pos = c.last.lerp(c.pos, alpha);
            let rel = (pos - eye).as_vec3();
            let far2 = rel.length_squared();
            if far2 > 150.0 * 150.0 || (!c.kind.is_living() && far2 > 70.0 * 70.0) {
                continue;
            }
            // Keep nearby shadow casters, including just behind the eye.
            // At a distance skip all the joints outside the view. Allow
            // for the widest wingbeat, antlers, tails and projectile trails.
            let height = c.kind.traits().body.height;
            let centre = rel + Vec3::Y * height as f32 * 0.5;
            let half = if c.kind == Kind::Moonwake { 10.5 } else if c.kind.keeper() { 8.0 } else { 2.4 + height as f32 * 0.5 };
            if far2 > 18.0 * 18.0 && !frustum.touches(centre, half)
                && !mirror.is_some_and(|f| f.can_reflect(centre, half, scene.submerged == 1)) {
                continue;
            }
            let at = (pos + DVec3::Y * height * 0.6).floor().as_ivec3();
            stage.light = light(w.light_at(at.x, at.y, at.z));
            self.draw_creature(stage, c, rel, alpha as f32, settings.shadows > 0);
        }
        self.draw_vehicles(stage, scene, aspect, alpha, settings.shadows > 0);
        stage.world_end = stage.list.len() as u32;
        stage.flags = 0;
        stage.at = Mat4::IDENTITY;
        courts::draw(stage, &self.sim, scene, alpha as f32);
        self.particles.draw(stage, w, eye, cam);
        self.particles.weather(stage, w, eye, scene.clock, [scene.rain, scene.snow], cam);
        if show_hand && self.ride.plan.is_some() {
            self.draw_placement(stage, eye);
        } else if show_hand && self.sim.fleet.current().is_none() {
            if let Some(h) = hit { self.draw_target(stage, eye, h); }
            self.draw_hand(stage, scene, settings.hand_motion);
        }
    }

    fn draw_creature(&self, s: &mut Stage, c: &Creature, rel: Vec3, alpha: f32, shadows: bool) {
        let turn = |a: f32, b: f32| a + ((b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * alpha;
        if let Some(owner) = c.volley {
            courts::missile(s, c, rel, owner);
            return;
        }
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
                let rotation = Quat::from_rotation_y(-yaw);
                let m = if c.kind == Kind::Arrow && c.friendly {
                    // The shot starts 0.4 blocks ahead. Its fletching extends
                    // 0.51 blocks back, through the eye. Ease the flight model
                    // in as it clears the bow, limiting its apparent size even
                    // through the zoom lens. Keep the physics path untouched.
                    let centre = rel + Vec3::Y * 0.08;
                    let distance = centre.length();
                    let mut scale = ((distance - 0.6) * s.lens_scale2.sqrt() / 1.6).clamp(0.0, 1.0);
                    if c.contact.floor && scale < 1.0 {
                        // Impact resets age. Interpolate through the first
                        // three ticks instead of snapping to full size once
                        // the arrow stops. Keep the tail out of the eye if
                        // the player walks through the embedded arrow.
                        let age = c.age - (1.0 - alpha) * DT as f32;
                        let t = (age / 0.15).clamp(0.0, 1.0);
                        let resting = ((distance - 0.3) / 0.9).clamp(0.0, 1.0);
                        scale += (resting - scale) * t * t * (3.0 - 2.0 * t);
                    }
                    if scale <= 0.0 { return; }
                    Mat4::from_scale_rotation_translation(Vec3::splat(scale), rotation, centre - Vec3::Y * (0.08 * scale))
                } else {
                    Mat4::from_rotation_translation(rotation, rel)
                };
                if c.hurt > 0.0 {
                    s.flags = ((c.hurt / 0.45).min(1.0) * 255.0) as u32 * 0x1_0000;
                }
                s.at = m;
                let first = s.list.len();
                models::draw(s, c.kind, &Pose::of(c, alpha));
                if shadows { s.ground_shade(c.kind, rel, yaw, first); }
                s.flags = 0;
            }
        }
    }

    /// Outline of the block in reach, and cracks while mining it.
    fn draw_target(&self, s: &mut Stage, eye: DVec3, h: fellspar_core::physics::Hit) {
        let b = h.block;
        let state = self.sim.world.get(b[0], b[1], b[2]);
        let rel = (DVec3::new(b[0] as f64, b[1] as f64, b[2] as f64) - eye).as_vec3();
        let joins = fellspar_core::physics::joins(&self.sim.world, b[0], b[1], b[2], state);
        let shape = block::cuboids(state, joins);
        let boxes = || shape.as_slice().iter().map(|c| {
            let point = |p: [i8; 3]| Vec3::from_array(p.map(|v| v as f32 / 8.0));
            (point(c.min), point(c.max))
        }).chain(shape.as_slice().is_empty().then_some((vec3(0.15, 0.0, 0.15), vec3(0.85, 0.85, 0.85))));
        let (lo, hi) = boxes().fold((Vec3::ONE, Vec3::ZERO), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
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
            for (l, h) in boxes() {
                s.push((l + h) * 0.5, (h - l) + 0.006, all_faces(Tex::Crack0 as u32 + stage), !0, Vec4::new(0.0, 0.0, 1.0, 1.0), WHOLE);
            }
        }
        s.at = Mat4::IDENTITY;
    }

    fn draw_hand(&self, s: &mut Stage, scene: &Scene, hand_motion: f32) {
        let p = &self.sim.player;
        if p.dead || (self.hands.held.is_empty() && !p.holding().is_empty()) {
            return;
        }
        let c = scene.eye.floor().as_ivec3();
        let mut l = light(self.sim.world.light_at(c.x, c.y, c.z));
        // Carried light falls on the carrier.
        let e = if self.hands.held.is_empty() || self.hands.held.id >= 1024 { 0 } else { reg().emitted(self.hands.held.id) };
        l = l.max(light(e));
        s.light = l;
        s.flags = crate::render::actors::HAND;
        s.at = Mat4::IDENTITY;
        let k = (self.move_left / MOVE_DT).clamp(0.0, 1.0) as f32;
        let mut pose = self.hands.pose(&self.motion, k, self.sim.draw);
        // Keep the bow in sight through the shot and its follow-through.
        let aim = if self.hands.held.def().does == Use::Bow { pose.draw.max(pose.follow) } else { 0.0 };
        pose.raise *= 1.0 - self.zoom.amount() * (1.0 - (aim * 3.0).min(1.0));
        pose.sway *= hand_motion;
        pose.bob *= hand_motion;
        models::hand(s, self.hands.held.id, !self.hands.held.is_empty(), &pose);
        s.flags = 0;
    }

    /// Draw or loose the bow. Returns whether a bow is being drawn.
    pub fn bow(&mut self, held: bool, fresh: bool, dt: f32) -> bool {
        let bow = matches!(self.sim.player.holding().def().does, Use::Bow) && !self.sim.player.holding().is_empty();
        let ready = !bow || self.sim.player.mode == Mode::Shape || self.sim.player.pack.count(it::ARROW) > 0;
        if !ready && fresh {
            self.say("No arrows left.");
        }
        if bow && held && ready {
            self.sim.draw = (self.sim.draw + dt / 0.85).min(1.0);
            return true;
        }
        if self.sim.draw > 0.0 {
            if bow && !held {
                let pull = self.sim.draw;
                self.sim.loose(pull);
                self.motion.release(pull);
            }
            self.sim.draw = 0.0;
        }
        bow
    }
}

#[cfg(test)]
mod tests;
