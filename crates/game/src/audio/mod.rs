//! Audio output: a voice mixer, ambience and music on one stream.

pub mod music;
pub mod synth;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use music::{Composer, Mood, Room};
use rustc_hash::FxHashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
pub use synth::Cue;

type Bank = FxHashMap<Cue, Vec<Arc<[f32]>>>;

struct Voice {
    data: Arc<[f32]>,
    at: f32,
    rate: f32,
    left: f32,
    right: f32,
}

/// Continuous levels, set by the game and read by the audio thread.
#[derive(Default)]
pub struct Dials {
    volume: AtomicU32,
    music: AtomicU32,
    wind: AtomicU32,
    rain: AtomicU32,
    /// Echoing dark, 0 in the open to 1 deep underground.
    cave: AtomicU32,
    /// 1 with ears under water.
    under: AtomicU32,
    /// Insects on warm nights.
    crickets: AtomicU32,
    mood: AtomicU32,
    /// Everything pauses with the game.
    hush: AtomicU32,
}

fn set(a: &AtomicU32, v: f32) {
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
    pub cave: f32,
    pub under: f32,
    pub crickets: f32,
}

pub struct Audio {
    _stream: cpal::Stream,
    send: Sender<Voice>,
    bank: Arc<OnceLock<Bank>>,
    dials: Arc<Dials>,
    roll: u32,
}

impl Audio {
    /// Open the default output. Returns `None` when there is none; the game
    /// simply plays silently.
    pub fn open() -> Option<Audio> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?.config();
        let sr = config.sample_rate as f32;
        let channels = config.channels as usize;
        let dials = Arc::new(Dials::default());
        set(&dials.volume, 0.8);
        set(&dials.music, 0.6);
        let bank: Arc<OnceLock<Bank>> = Arc::default();
        {
            // A few hundred short takes; ready long before the first footstep.
            let bank = bank.clone();
            std::thread::spawn(move || {
                let _ = bank.set(build(sr));
            });
        }
        let (send, recv) = channel();
        let mut mixer = Mixer::new(sr, recv, dials.clone());
        let stream = device
            .build_output_stream::<f32, _, _>(
                config,
                move |out, _| mixer.fill(out, channels),
                |e| {
                    // A late buffer while land loads is a tick of silence, not news.
                    if !matches!(e.kind(), cpal::ErrorKind::Xrun) {
                        eprintln!("audio: {e}");
                    }
                },
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(Audio { _stream: stream, send, bank, dials, roll: 0x5EED })
    }

    /// Play a sound. `pan` runs -1..1, `pitch` multiplies speed.
    pub fn play(&mut self, c: Cue, gain: f32, pan: f32, pitch: f32) {
        if gain < 0.004 {
            return;
        }
        let Some(takes) = self.bank.get().and_then(|b| b.get(&c)) else { return };
        self.roll = self.roll.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let data = takes[(self.roll >> 16) as usize % takes.len()].clone();
        let pan = pan.clamp(-1.0, 1.0) * 0.8;
        let _ = self.send.send(Voice { data, at: 0.0, rate: pitch.clamp(0.25, 4.0), left: gain * (0.5 - pan * 0.5).sqrt(), right: gain * (0.5 + pan * 0.5).sqrt() });
    }

    pub fn levels(&self, volume: f32, music: f32, hush: bool) {
        set(&self.dials.volume, volume);
        set(&self.dials.music, music);
        set(&self.dials.hush, hush as u8 as f32);
    }

    pub fn air(&self, a: Air, mood: Mood) {
        let d = &self.dials;
        set(&d.wind, a.wind);
        set(&d.rain, a.rain);
        set(&d.cave, a.cave);
        set(&d.under, a.under);
        set(&d.crickets, a.crickets);
        d.mood.store(mood as u32, Ordering::Relaxed);
    }
}

fn build(sr: f32) -> Bank {
    use rayon::prelude::*;
    synth::every_cue().into_par_iter().map(|c| (c, (0..synth::takes(c)).map(|k| Arc::from(synth::render(c, k, sr))).collect())).collect::<Vec<_>>().into_iter().collect()
}

pub struct Mixer {
    sr: f32,
    recv: Receiver<Voice>,
    dials: Arc<Dials>,
    voices: Vec<Voice>,
    composer: Composer,
    room: Room,
    noise: u32,
    /// Smoothed copies of the dials.
    wind: f32,
    rain: f32,
    cave: f32,
    under: f32,
    crickets: f32,
    duck: f32,
    lp: [f32; 2],
    w: [f32; 3],
    r: [f32; 2],
    time: f32,
}

impl Mixer {
    fn new(sr: f32, recv: Receiver<Voice>, dials: Arc<Dials>) -> Mixer {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
        Mixer {
            sr,
            recv,
            dials,
            voices: Vec::with_capacity(64),
            composer: Composer::new(sr, seed),
            room: Room::new(sr),
            noise: 0x1234_5678,
            wind: 0.0,
            rain: 0.0,
            cave: 0.0,
            under: 0.0,
            crickets: 0.0,
            duck: 1.0,
            lp: [0.0; 2],
            w: [0.0; 3],
            r: [0.0; 2],
            time: 0.0,
        }
    }

    fn fill(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(v) = self.recv.try_recv() {
            // Plenty for any scene; the oldest give way first.
            if self.voices.len() >= 56 {
                self.voices.remove(0);
            }
            self.voices.push(v);
        }
        let d = &self.dials;
        let (volume, music) = (get(&d.volume), get(&d.music));
        let (wind, rain, cave, under, crickets) = (get(&d.wind), get(&d.rain), get(&d.cave), get(&d.under), get(&d.crickets));
        let hush = get(&d.hush);
        self.composer.set_mood([Mood::Day, Mood::Night, Mood::Deep, Mood::Danger][d.mood.load(Ordering::Relaxed) as usize & 3]);
        let ease = 1.0 / (self.sr * 0.7);
        for frame in out.chunks_mut(channels.max(1)) {
            self.wind += (wind - self.wind) * ease;
            self.rain += (rain - self.rain) * ease;
            self.cave += (cave - self.cave) * ease;
            self.under += (under - self.under) * ease * 6.0;
            self.crickets += (crickets - self.crickets) * ease;
            self.duck += (1.0 - hush - self.duck) * ease * 6.0;
            self.time += 1.0 / self.sr;

            let (mut l, mut r) = (0.0f32, 0.0f32);
            for v in &mut self.voices {
                let i = v.at as usize;
                if i + 1 < v.data.len() {
                    let f = v.at - i as f32;
                    let s = v.data[i] + (v.data[i + 1] - v.data[i]) * f;
                    l += s * v.left;
                    r += s * v.right;
                }
                v.at += v.rate;
            }

            // Ambience: slow gusts, rain hiss, insects.
            self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (self.noise >> 8) as f32 / 8_388_608.0 - 1.0;
            let gust = 0.55 + 0.30 * (self.time * 0.31).sin() + 0.15 * (self.time * 0.83 + 1.0).sin();
            let cut = 0.012 + 0.030 * gust * self.wind;
            self.w[0] += (n - self.w[0]) * cut;
            self.w[1] += (self.w[0] - self.w[1]) * cut;
            let breeze = self.w[1] * self.wind * gust * 1.5;
            self.r[0] += (n - self.r[0]) * 0.55;
            self.r[1] += (self.r[0] - self.r[1]) * 0.08;
            let drops = (self.r[0] - self.r[1]) * self.rain * 0.10 + self.r[1] * self.rain * 0.22;
            let chirp = {
                let a = (self.time * 2.1).sin().max(0.0) * ((self.time * 34.0).sin() * 0.5 + 0.5);
                (self.time * 26_300.0).sin() * a * self.crickets * 0.010
            };
            let drone = ((self.time * 41.2 * 6.283).sin() + 0.6 * (self.time * 61.9 * 6.283).sin()) * self.cave * 0.018 * (0.7 + 0.3 * (self.time * 0.17).sin());
            l += breeze + drops + chirp + drone;
            r += breeze * 0.86 + drops * 0.94 + chirp * 0.6 + drone;

            let (ml, mr) = self.composer.next();
            let send = 0.10 + self.cave * 0.40;
            let (wl, wr) = self.room.run(l * send + ml * music * 0.9, r * send + mr * music * 0.9, 0.80 + 0.08 * self.cave);
            l = l * self.duck + ml * music + wl * 0.6;
            r = r * self.duck + mr * music + wr * 0.6;

            // Water muffles everything above a murmur.
            let k = 1.0 - self.under * 0.94;
            self.lp[0] += (l - self.lp[0]) * k;
            self.lp[1] += (r - self.lp[1]) * k;
            // Gentle limiter instead of hard clipping.
            let shape = |x: f32| {
                let x = x * volume;
                x / (1.0 + x.abs().powi(3)).cbrt()
            };
            let (l, r) = (shape(self.lp[0]), shape(self.lp[1]));
            match frame {
                [a] => *a = (l + r) * 0.5,
                [a, b, rest @ ..] => {
                    *a = l;
                    *b = r;
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
        self.voices.retain(|v| (v.at as usize) + 1 < v.data.len());
        if self.time > 3600.0 {
            self.time -= 3600.0;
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
        c.set_mood(mood);
        let mut room = Room::new(sr);
        let mut out = Vec::new();
        for _ in 0..(sr * 75.0) as usize {
            let (l, r) = c.next();
            let (a, b) = room.run(l * 0.9, r * 0.9, 0.80);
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
