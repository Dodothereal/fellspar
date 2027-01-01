//! Audio output: a voice mixer, ambience and music on one stream.

mod ambience;
mod engine;
pub use engine::VehicleSound;
mod foley;
pub mod music;
mod keepers;
pub mod records;
mod patches;
pub mod synth;

use ambience::Ambience;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use fellspar_core::{creature::Kind, worldgen::Dimension};
use music::{Composer, MixerRoom, Mood, Room};
use rustc_hash::FxHashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
pub use synth::{Adventure, Cue};

type Bank = FxHashMap<Cue, OnceLock<Vec<Arc<[f32]>>>>;
const VOICES: usize = 56;
const TAILS: usize = 8;
const PENDING: usize = 64;
const BLOCK: usize = 128;

// Each cue has its own shuffle bag, so interleaved steps and tool strikes
// don't reset one another. Bit positions refer to the immutable bank.
#[derive(Default)]
struct Shuffle {
    remaining: u16,
    last: u16,
}

impl Shuffle {
    fn draw(&mut self, len: usize, roll: u32) -> usize {
        debug_assert!((1..=16).contains(&len));
        let mut choices = self.remaining;
        if choices == 0 {
            self.remaining = u16::MAX >> (16 - len);
            choices = if len > 1 { self.remaining & !self.last } else { self.remaining };
        }
        let skip = ((roll >> 16) * choices.count_ones()) >> 16;
        for _ in 0..skip {
            choices &= choices - 1;
        }
        let index = choices.trailing_zeros() as usize;
        self.last = 1 << index;
        self.remaining &= !self.last;
        index
    }
}

// The adventure pack is mastered at 32 kHz. Keep those clips at that rate
// on larger devices and let the existing pitched voice do the interpolation.
fn adventure_rate(c: Cue, sr: f32) -> Option<f32> {
    match c {
        Cue::Adventure(_) => Some(sr.min(32_000.0)),
        Cue::Voice(k) | Cue::Slain(k) if k.keeper() => Some(sr.min(32_000.0)),
        _ => None,
    }
}

fn load_takes(c: Cue, sr: f32) -> Vec<Arc<[f32]>> {
    let sr = adventure_rate(c, sr).unwrap_or(sr);
    (0..synth::takes(c)).map(|k| synth::render(c, k, sr).into()).collect()
}

struct Voice {
    data: Arc<[f32]>,
    at: f32,
    rate: f32,
    left: f32,
    right: f32,
    /// Frames remaining when giving way to a new sound.
    fade: Option<u32>,
}

impl Voice {
    fn mix(&mut self, out: &mut [[f32; 2]], fade_frames: u32) -> bool {
        // Avoid interpolation when a take plays at its native rate.
        if self.rate == 1.0 && self.fade.is_none() {
            let from = self.at as usize;
            let source = &self.data[from..];
            for (frame, &s) in out.iter_mut().zip(source) {
                frame[0] += s * self.left;
                frame[1] += s * self.right;
            }
            self.at += out.len() as f32;
            return source.len() > out.len();
        }
        for frame in out {
            let i = self.at as usize;
            if i + 1 >= self.data.len() {
                return false;
            }
            let mut s = self.data[i] + (self.data[i + 1] - self.data[i]) * (self.at - i as f32);
            if let Some(left) = &mut self.fade {
                if *left == 0 {
                    return false;
                }
                s *= *left as f32 / fade_frames as f32;
                *left -= 1;
            }
            frame[0] += s * self.left;
            frame[1] += s * self.right;
            self.at += self.rate;
        }
        true
    }
}

/// The game publishes continuous levels and the mixer reports its clock.
#[derive(Default)]
pub struct Dials {
    /// Output clock for spacing calls, including during offscreen playback.
    frames: AtomicU32,
    volume: AtomicU32,
    music: AtomicU32,
    effects: AtomicU32,
    motor: AtomicU64,
    ambience: AtomicU32,
    title: AtomicU32,
    cold: AtomicU32,
    wind: AtomicU32,
    rain: AtomicU32,
    shore: AtomicU32,
    forest: AtomicU32,
    /// Echoing dark, 0 in the open to 1 deep underground.
    cave: AtomicU32,
    /// 1 with ears under water.
    under: AtomicU32,
    /// Insects on warm nights.
    crickets: AtomicU32,
    mood: AtomicU32,
    /// One-based slot in the encounter repertoire. Zero leaves the score alone.
    encounter: AtomicU32,
    record: AtomicU32,
    dimension: AtomicU32,
    /// Everything pauses with the game.
    hush: AtomicU32,
}

impl Dials {
    fn new() -> Self {
        Self {
            effects: AtomicU32::new(1.0f32.to_bits()),
            ambience: AtomicU32::new(1.0f32.to_bits()),
            ..Self::default()
        }
    }
}

fn set(a: &AtomicU32, v: f32) {
    let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    a.store(v.to_bits(), Ordering::Relaxed);
}
fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// What the surroundings sound like.
#[derive(Clone, Copy, Debug, Default)]
pub struct Air {
    pub wind: f32,
    pub rain: f32,
    pub shore: f32,
    pub forest: f32,
    pub cave: f32,
    pub under: f32,
    pub crickets: f32,
}

pub struct Audio {
    _stream: Option<cpal::Stream>,
    send: SyncSender<Voice>,
    bank: Arc<Bank>,
    dials: Arc<Dials>,
    roll: u32,
    shuffles: FxHashMap<Cue, Shuffle>,
    foot: f32,
    rate: f32,
    sample_rate: f32,
    last_call: Option<u32>,
    last_drill: Option<u32>,
}

impl Audio {
    /// Open the default output. Returns None when there is none.
    pub fn open() -> Option<Audio> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let config = supported.config();
        let sr = config.sample_rate as f32;
        if sr < 8_000.0 || config.channels == 0 {
            return None;
        }
        // Stay silent until the game publishes the player's saved levels.
        let dials = Arc::new(Dials::new());
        let (send, recv) = sync_channel(PENDING);
        let mixer = Mixer::new(sr, recv, dials.clone());
        let stream = match supported.sample_format() {
            SampleFormat::F32 => output::<f32>,
            SampleFormat::F64 => output::<f64>,
            SampleFormat::I8 => output::<i8>,
            SampleFormat::I16 => output::<i16>,
            SampleFormat::I24 => output::<cpal::I24>,
            SampleFormat::I32 => output::<i32>,
            SampleFormat::I64 => output::<i64>,
            SampleFormat::U8 => output::<u8>,
            SampleFormat::U16 => output::<u16>,
            SampleFormat::U24 => output::<cpal::U24>,
            SampleFormat::U32 => output::<u32>,
            SampleFormat::U64 => output::<u64>,
            _ => return None,
        };
        let stream = stream(&device, config, mixer).ok()?;
        stream.play().ok()?;

        // Bound memory even on studio-rate outputs. Publish one cue at a time
        // without competing for the terrain worker pool during world load.
        let bank_sr = sr.min(48_000.0);
        let mut cues = synth::every_cue();
        cues.sort_by_key(|c| match c {
            Cue::Tap => 0,
            Cue::Pick | Cue::Warp | Cue::Step(_) | Cue::Equip | Cue::Dive | Cue::Swim | Cue::Surface => 1,
            _ => 2,
        });
        let bank: Arc<Bank> = Arc::new(cues.iter().map(|&c| (c, OnceLock::new())).collect());
        let loading = bank.clone();
        std::thread::Builder::new()
            .name("sound bank".into())
            .spawn(move || {
                for c in cues {
                    let _ = loading[&c].set(load_takes(c, bank_sr));
                }
            })
            .ok()?;
        Some(Audio {
            shuffles: FxHashMap::with_capacity_and_hasher(bank.len(), Default::default()),
            _stream: Some(stream),
            send,
            bank,
            dials,
            roll: 0x5EED,
            foot: 1.0,
            rate: bank_sr / sr,
            sample_rate: sr,
            last_call: None,
            last_drill: None,
        })
    }

    /// Play a sound. Pan runs -1..1 and pitch multiplies speed.
    pub fn play(&mut self, c: Cue, gain: f32, pan: f32, pitch: f32) {
        if gain < 0.004 || !gain.is_finite() || !pan.is_finite() || !pitch.is_finite() {
            return;
        }
        let Some(takes) = self.bank.get(&c).and_then(OnceLock::get) else { return };
        // A quick face cut can begin, chip and break in a single callback.
        // Gate only the motor, leaving other tool and combat sounds alone.
        let drill = if c == Cue::Adventure(Adventure::Drill) {
            let now = self.dials.frames.load(Ordering::Relaxed);
            if self.last_drill.is_some_and(|last| now.wrapping_sub(last) < (0.36 * self.sample_rate) as u32) {
                return;
            }
            Some(now)
        } else {
            None
        };
        // Share one gap across peaceful species before they can fill the
        // queue. Distant calls leave more space for nearby ones. Enemy
        // warnings and the feedback from a strike always pass through.
        let call = if matches!(c, Cue::Voice(k) if !k.traits().hostile) {
            let now = self.dials.frames.load(Ordering::Relaxed);
            let gap = if gain < 0.1 { 2.4 } else { 1.1 };
            if gain < 0.015 || self.last_call.is_some_and(|last| now.wrapping_sub(last) < (gap * self.sample_rate) as u32) {
                return;
            }
            Some(now)
        } else {
            None
        };
        self.roll = self.roll.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let index = self.shuffles.entry(c).or_default().draw(takes.len(), self.roll);
        // A little variation in pressure and speed on repeated physical
        // actions. Keep pitched instruments and stacked pickups exact.
        let spread = match c {
            Cue::Step(_) | Cue::Swim | Cue::Swing | Cue::Slash | Cue::Dig(_) => 0.055,
            Cue::Break(_) | Cue::Place(_) | Cue::Equip | Cue::Draw | Cue::Shot | Cue::Splash | Cue::Voice(_) => 0.035,
            Cue::Vehicle(effect) => effect.spread(),
            _ => 0.0,
        };
        let pitch = pitch * (1.0 + spread * (((self.roll >> 8) & 255) as f32 / 127.5 - 1.0));
        let gain = gain * (1.0 + spread * ((self.roll & 255) as f32 / 127.5 - 1.0));
        let pan = if matches!(c, Cue::Step(_)) {
            self.foot = -self.foot;
            pan + self.foot * 0.09
        } else {
            pan
        };
        let pan = pan.clamp(-1.0, 1.0) * 0.8;
        let gain = gain.min(2.0);
        let rate = adventure_rate(c, self.sample_rate).map_or(self.rate, |sr| sr / self.sample_rate);
        let voice = Voice {
            data: takes[index].clone(),
            at: 0.0,
            rate: rate * pitch.clamp(0.25, 4.0),
            left: gain * (0.5 - pan * 0.5).sqrt(),
            right: gain * (0.5 + pan * 0.5).sqrt(),
            fade: None,
        };
        if self.send.try_send(voice).is_ok() {
            if call.is_some() { self.last_call = call; }
            if drill.is_some() { self.last_drill = drill; }
        }
    }

    pub fn levels(&self, volume: f32, music: f32, hush: bool) {
        set(&self.dials.volume, volume);
        set(&self.dials.music, music);
        set(&self.dials.hush, hush as u8 as f32);
    }

    pub fn mix_levels(&self, volume: f32, music: f32, effects: f32, ambience: f32, hush: bool) {
        set(&self.dials.effects, effects);
        set(&self.dials.ambience, ambience);
        self.levels(volume, music, hush);
    }

    /// Safe to call every frame. Repeated values leave the fade and score alone.
    pub fn setting(&self, title: bool, cold: bool) {
        self.dials.title.store(title as u32, Ordering::Relaxed);
        self.dials.cold.store(cold as u32, Ordering::Relaxed);
    }

    pub fn dimension(&self, dimension: Dimension) {
        let dial = &self.dials.dimension;
        if dial.load(Ordering::Relaxed) != dimension as u32 {
            dial.store(dimension as u32, Ordering::Relaxed);
        }
    }

    /// Follow the active keeper through all phases of its battle. Safe to send
    /// each frame. None or an ordinary creature restores the mood from air().
    pub fn encounter(&mut self, keeper: Option<Kind>) {
        let slot = keeper.and_then(|k| synth::ENCOUNTERS.iter().position(|&v| v == k));
        self.dials.encounter.store(slot.map_or(0, |i| i as u32 + 1), Ordering::Relaxed);
    }

    pub fn air(&self, a: Air, mood: Mood) {
        let d = &self.dials;
        set(&d.wind, a.wind);
        set(&d.rain, a.rain);
        set(&d.shore, a.shore);
        set(&d.forest, a.forest);
        set(&d.cave, a.cave);
        set(&d.under, a.under);
        set(&d.crickets, a.crickets);
        d.mood.store(mood as u32, Ordering::Relaxed);
    }
}

fn output<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: cpal::StreamConfig, mut mixer: Mixer) -> Result<cpal::Stream, cpal::Error> {
    let channels = config.channels as usize;
    device.build_output_stream::<T, _, _>(
        config,
        move |out, _| mixer.fill(out, channels),
        |e| {
            if !matches!(e.kind(), cpal::ErrorKind::Xrun) {
                eprintln!("audio: {e}");
            }
        },
        None,
    )
}

// Flush inaudible tails before they get stuck in subnormal arithmetic
// on hosts that retain denormals in the audio callback.
fn smooth(level: &mut f32, target: f32, amount: f32) {
    *level += (target - *level) * amount;
    if level.abs() < 1e-16 {
        *level = 0.0;
    }
}

// A room per source lets the same fader silence both the sound and its
// reflections, without cutting off echoes from the other sources.
struct Bus {
    lp: [f32; 2],
    gain: f32,
}

impl Bus {
    fn new() -> Self {
        Self { lp: [0.0; 2], gain: 0.0 }
    }

    fn filter(&mut self, l: f32, r: f32, cutoff: f32) -> (f32, f32) {
        smooth(&mut self.lp[0], l, cutoff);
        smooth(&mut self.lp[1], r, cutoff);
        (self.lp[0] * self.gain, self.lp[1] * self.gain)
    }
}

pub struct Mixer {
    sr: f32,
    recv: Receiver<Voice>,
    dials: Arc<Dials>,
    voices: Vec<Voice>,
    composer: Composer,
    ambience: Ambience,
    engine: engine::Motor,
    volume: f32,
    room: MixerRoom,
    music: Bus,
    effects: Bus,
    environment: Bus,
    duck: f32,
    water: f32,
    direct: [f32; 2],
}

impl Mixer {
    fn new(sr: f32, recv: Receiver<Voice>, dials: Arc<Dials>) -> Mixer {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
        Mixer {
            sr,
            recv,
            dials,
            voices: Vec::with_capacity(VOICES + TAILS),
            composer: Composer::new(sr, seed),
            ambience: Ambience::new(sr),
            engine: engine::Motor::default(),
            volume: 0.0,
            room: MixerRoom::new(sr),
            music: Bus::new(),
            effects: Bus::new(),
            environment: Bus::new(),
            duck: 1.0,
            water: 0.94_f32.powf(44_100.0 / sr),
            direct: [0.0; 2],
        }
    }

    fn enqueue(&mut self, voice: Voice) {
        // A pile of identical simultaneous pickups should sound like one.
        if let Some(same) = self.voices.iter_mut().find(|v| v.at == 0.0 && v.fade.is_none() && v.rate == voice.rate && Arc::ptr_eq(&v.data, &voice.data)) {
            same.left = same.left.max(voice.left);
            same.right = same.right.max(voice.right);
            return;
        }
        if self.voices.len() >= VOICES {
            if self.voices.len() == VOICES + TAILS {
                return;
            }
            // Prefer a quiet or nearly finished sound. Leave it a few ms to
            // fade, even when a cascade of falling blocks fills the queue.
            let weight = |v: &Voice| v.left.max(v.right) * (1.0 - v.at / v.data.len() as f32);
            let Some(old) = self.voices.iter_mut().filter(|v| v.fade.is_none()).min_by(|a, b| weight(a).total_cmp(&weight(b))) else { return };
            if weight(old) > weight(&voice) {
                return;
            }
            old.fade = Some((self.sr * 0.004) as u32);
        }
        self.voices.push(voice);
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        for _ in 0..PENDING {
            let Ok(v) = self.recv.try_recv() else { break };
            self.enqueue(v);
        }
        self.composer.journey = engine::score::theme(self.dials.motor.load(Ordering::Relaxed));
        let d = &self.dials;
        let mood = [Mood::Day, Mood::Night, Mood::Deep, Mood::Danger][d.mood.load(Ordering::Relaxed) as usize & 3];
        let keeper = d.encounter.load(Ordering::Relaxed).checked_sub(1).map(|i| synth::ENCOUNTERS[i as usize]);
        self.composer.encounter = keeper.and_then(keepers::theme);
        self.composer.record = records::signal(d.record.load(Ordering::Relaxed));
        let dimension = match d.dimension.load(Ordering::Relaxed) {
            v if v == Dimension::Cinder as u32 => Dimension::Cinder,
            v if v == Dimension::Aether as u32 => Dimension::Aether,
            _ => Dimension::Surface,
        };
        let air =
            Air { wind: get(&d.wind), rain: get(&d.rain), shore: get(&d.shore), forest: get(&d.forest), cave: get(&d.cave), under: get(&d.under), crickets: get(&d.crickets) };
        self.composer.listen(mood, dimension, air, d.title.load(Ordering::Relaxed) != 0, d.cold.load(Ordering::Relaxed) != 0);
        let levels = [get(&d.volume), get(&d.music), get(&d.effects), get(&d.ambience), 1.0 - get(&d.hush)];
        let channels = channels.max(1);
        d.frames.fetch_add(out.len().div_ceil(channels) as u32, Ordering::Relaxed);
        for block in out.chunks_mut(BLOCK * channels) {
            let mut buffer = [[0.0; 2]; BLOCK];
            let frames = &mut buffer[..block.len().div_ceil(channels)];
            self.mix(frames, &air, dimension, levels);
            for (frame, &[l, r]) in block.chunks_mut(channels).zip(frames.iter()) {
                match frame {
                    [a] => *a = T::from_sample((l + r) * 0.5),
                    [a, b, rest @ ..] => {
                        *a = T::from_sample(l);
                        *b = T::from_sample(r);
                        rest.fill(T::EQUILIBRIUM);
                    }
                    [] => {}
                }
            }
        }
    }

    fn mix(&mut self, frames: &mut [[f32; 2]], air: &Air, dimension: Dimension, levels: [f32; 5]) {
        let fade_frames = (self.sr * 0.004) as u32;
        self.voices.retain_mut(|v| v.mix(frames, fade_frames));
        self.engine.mix(frames, self.sr, self.dials.motor.load(Ordering::Relaxed));
        let dt = 1.0 / self.sr;
        let [volume, music, effects, ambience, duck] = levels;
        // Start at the saved balance under the master fade, even if a
        // sound is already queued for the first callback.
        if self.volume == 0.0 {
            self.music.gain = music;
            self.effects.gain = effects;
            self.environment.gain = ambience;
        }
        for frame in frames {
            // Fixed-time ramps reach digital silence, even at high sample rates.
            self.volume += (volume - self.volume).clamp(-dt * 80.0, dt * 80.0);
            self.music.gain += (music - self.music.gain).clamp(-dt * 16.0, dt * 16.0);
            self.effects.gain += (effects - self.effects.gain).clamp(-dt * 80.0, dt * 80.0);
            self.environment.gain += (ambience - self.environment.gain).clamp(-dt * 16.0, dt * 16.0);
            self.duck += (duck - self.duck).clamp(-dt * 8.0, dt * 8.0);

            let (a, b) = self.ambience.next(air, dimension);
            // Pause the score once the short master ramp reaches silence.
            let (ml, mr) = if self.duck == 0.0 { (0.0, 0.0) } else { self.composer.next() };
            let cave = self.ambience.cave();
            let send = 0.10 + cave * 0.40;
            let decay = 0.80 + 0.08 * cave;
            let (room_l, room_r) = self.room.run(
                glam::Vec4::new(frame[0] * send, a * send, ml * 0.12, 0.0),
                glam::Vec4::new(frame[1] * send, b * send, mr * 0.12, 0.0),
                decay,
            );
            let (el, er) = (room_l.x, room_r.x);
            let (al, ar) = (room_l.y, room_r.y);
            let (wl, wr) = (room_l.z, room_r.z);
            // Below the surface, let direct strokes and impacts speak an
            // octave above the more distant score, weather and room (~435 Hz).
            let pole = self.ambience.under() * self.water;
            let direct = 1.0 - pole * self.water;
            smooth(&mut self.direct[0], frame[0], direct);
            smooth(&mut self.direct[1], frame[1], direct);
            let (el, er) = self.effects.filter(el * 0.6, er * 0.6, 1.0 - pole);
            let (al, ar) = self.environment.filter(a + al * 0.6, b + ar * 0.6, 1.0 - pole);
            let (ml, mr) = self.music.filter(ml + wl * 0.6, mr + wr * 0.6, 1.0 - pole);
            let l = self.direct[0] * self.effects.gain + el + al + ml;
            let r = self.direct[1] * self.effects.gain + er + ar + mr;

            // Stereo-linked soft knee. Preserve the image and leave a little
            // headroom even if many loud strikes align on a single sample.
            let mut gain = self.volume * self.duck;
            let peak = l.abs().max(r.abs()) * gain;
            if peak > 0.72 {
                let over = peak - 0.72;
                gain *= (0.72 + 0.25 * over / (0.25 + over)) / peak;
            }
            *frame = [l * gain, r * gain];
        }
    }
}

/// Render sounds and a stretch of music to WAV files for inspection.
pub fn export(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let sr = 44_100.0;
    for c in synth::every_cue() {
        let name = format!("{c:?}").replace(['(', ')'], "_");
        wav(&dir.join(format!("{name}.wav")), &synth::render(c, 0, sr), 1)?;
    }
    for mood in [Mood::Day, Mood::Night, Mood::Deep] {
        let mut c = Composer::new(sr, 4242);
        c.listen(mood, Dimension::Surface, Air::default(), false, false);
        let mut room = Room::new(sr);
        let mut out = Vec::new();
        for _ in 0..(sr * 75.0) as usize {
            let (l, r) = c.next();
            let (a, b) = room.run(l * 0.12, r * 0.12, 0.80);
            out.extend([l + a * 0.6, r + b * 0.6]);
        }
        wav(&dir.join(format!("music-{mood:?}.wav")), &out, 2)?;
    }
    Ok(())
}

fn wav(path: &std::path::Path, data: &[f32], channels: u16) -> std::io::Result<()> {
    let sr = 44_100u32;
    let bytes = data.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + bytes as usize);
    b.extend(b"RIFF");
    b.extend((36 + bytes).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(channels.to_le_bytes());
    b.extend(sr.to_le_bytes());
    b.extend((sr * channels as u32 * 2).to_le_bytes());
    b.extend((channels * 2).to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(bytes.to_le_bytes());
    for s in data {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b)
}

#[cfg(test)]
mod tests;
