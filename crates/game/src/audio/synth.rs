//! Sound effects built from recorded Foley, noise, resonators and envelopes.

mod adventure;
mod encounters;
pub use adventure::Adventure;

use super::patches;
use fellspar_core::block::Sound;
use fellspar_core::creature::Kind;
use std::f32::consts::{PI, TAU};

/// A sound the game can ask for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cue {
    Break(Sound),
    Place(Sound),
    Dig(Sound),
    Step(Sound),
    Land,
    Hurt,
    Fall,
    Eat,
    Drink,
    Pick,
    Snap,
    Voice(Kind),
    Adventure(Adventure),
    Wound(Kind),
    Slain(Kind),
    Fade,
    Slam,
    Chime(u8),
    Click,
    Hinge,
    Splash,
    Dive,
    Surface,
    Swim,
    Equip,
    Draw,
    Swing,
    Shot,
    Quench,
    Thunder,
    Warp,
    Vehicle(super::VehicleSound),
    Tap,
    Satchel,
    Slash,
    Craft,
}

pub const SOUNDS: [Sound; 12] = [
    Sound::Stone,
    Sound::Soil,
    Sound::Sward,
    Sound::Sand,
    Sound::Wood,
    Sound::Leaf,
    Sound::Glass,
    Sound::Metal,
    Sound::Snow,
    Sound::Cloth,
    Sound::Crystal,
    Sound::Fluid,
];

/// Timbres for chimes, chosen by the block underneath.
pub const CHIME_VOICES: u8 = 6;

pub fn every_cue() -> Vec<Cue> {
    let mut v: Vec<Cue> = SOUNDS.iter().flat_map(|&s| [Cue::Break(s), Cue::Place(s), Cue::Dig(s), Cue::Step(s)]).collect();
    v.extend(Kind::LIVING.iter().flat_map(|&k| [Cue::Voice(k), Cue::Wound(k), Cue::Slain(k)]));
    v.extend(Adventure::ALL.map(Cue::Adventure));
    v.extend((0..CHIME_VOICES).map(Cue::Chime));
    v.extend(super::VehicleSound::all().map(Cue::Vehicle));
    v.extend([
        Cue::Land,
        Cue::Hurt,
        Cue::Fall,
        Cue::Eat,
        Cue::Drink,
        Cue::Pick,
        Cue::Snap,
        Cue::Fade,
        Cue::Slam,
        Cue::Click,
        Cue::Hinge,
        Cue::Splash,
        Cue::Swing,
        Cue::Shot,
        Cue::Quench,
        Cue::Thunder,
        Cue::Warp,
        Cue::Tap,
        Cue::Satchel,
        Cue::Slash,
        Cue::Craft,
        Cue::Dive,
        Cue::Surface,
        Cue::Swim,
        Cue::Equip,
        Cue::Draw,
    ]);
    v
}

/// Takes of each cue, so repeats do not sound mechanical.
pub fn takes(c: Cue) -> u32 {
    if let Some(count) = adventure::takes(c) {
        return count;
    }
    let fallback = match c {
        Cue::Step(_) | Cue::Dig(_) | Cue::Swim => 5,
        Cue::Wound(k) if ENCOUNTERS.contains(&k) => 4,
        Cue::Break(_) | Cue::Place(_) | Cue::Voice(_) | Cue::Equip | Cue::Draw | Cue::Dive | Cue::Surface => 3,
        Cue::Chime(_) | Cue::Warp => 1,
        Cue::Vehicle(effect) => return effect.takes(),
        _ => 2,
    };
    patches::takes(c, fallback)
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn n(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// State-variable filter: low, band and high outputs.
#[derive(Default, Clone, Copy)]
struct Svf {
    a: f32,
    b: f32,
}
impl Svf {
    fn run(&mut self, x: f32, hz: f32, q: f32, sr: f32) -> (f32, f32, f32) {
        let g = (std::f32::consts::PI * (hz / sr).min(0.36)).tan();
        let k = 1.0 / q;
        let h = 1.0 / (1.0 + g * (g + k));
        let v1 = h * (self.a + g * (x - self.b));
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1, x - k * v1 - v2)
    }
}

struct Take {
    out: Vec<f32>,
    sr: f32,
    r: Rng,
}

impl Take {
    fn new(secs: f32, sr: f32, seed: u32) -> Take {
        Take { out: vec![0.0; (secs * sr) as usize], sr, r: Rng(seed | 1) }
    }

    fn add(&mut self, at: f32, len: f32, mut f: impl FnMut(f32, &mut Rng) -> f32) {
        let (a, n) = ((at * self.sr) as usize, (len * self.sr) as usize);
        for i in 0..n {
            let Some(o) = self.out.get_mut(a + i) else { break };
            *o += f(i as f32 / self.sr, &mut self.r);
        }
    }

    /// Filtered noise with a quick attack and exponential tail.
    #[expect(clippy::too_many_arguments, reason = "sound patches specify envelope and filter values together")]
    fn puff(&mut self, at: f32, gain: f32, attack: f32, decay: f32, hz: f32, q: f32, band: u8) {
        let sr = self.sr;
        let mut f = Svf::default();
        let fall = (-1.0 / (sr * decay)).exp();
        let mut tail = 1.0;
        self.add(at, attack + decay * 6.0, |t, r| {
            let e = if t < attack {
                t / attack
            } else {
                tail *= fall;
                tail
            };
            let (l, b, h) = f.run(r.n(), hz, q, sr);
            gain * e * [l, b, h][band as usize]
        });
    }

    /// A struck body: decaying partials.
    fn strike(&mut self, at: f32, gain: f32, base: f32, partials: &[(f32, f32, f32)]) {
        for &(ratio, g, decay) in partials {
            let det = 1.0 + self.r.n() * 0.012;
            let ph = self.r.f() * TAU;
            let hz = base * ratio * det;
            if hz >= self.sr * 0.46 {
                continue;
            }
            let fall = (-1.0 / (self.sr * decay)).exp();
            let mut env = gain * g;
            self.add(at, decay * 7.0, |t, _| {
                env *= fall;
                env * (t * 900.0).min(1.0) * (TAU * hz * t + ph).sin()
            });
        }
    }

    /// A tone sliding between two pitches.
    #[allow(clippy::too_many_arguments)]
    fn slide(&mut self, at: f32, len: f32, gain: f32, from: f32, to: f32, wobble: f32, rate: f32, shape: impl Fn(f32) -> f32) {
        let sr = self.sr;
        let mut ph = 0.0;
        self.add(at, len, |t, _| {
            let k = t / len;
            let hz = (from + (to - from) * k) * (1.0 + wobble * (TAU * rate * t).sin());
            ph += hz / sr;
            let e = (std::f32::consts::PI * k).sin().powf(0.6);
            gain * e * shape(ph.fract())
        });
    }

    fn done(mut self, peak: f32) -> Vec<f32> {
        // Drop unused tail space before storing the takes and mixing them.
        let last = self.out.iter().rposition(|v| v.abs() > 1e-4).unwrap_or(0);
        self.out.truncate(last + (self.sr * 0.012) as usize + 1);
        // Remove offset, even out loudness and fade the end.
        let n = self.out.len().max(1);
        let mean = self.out.iter().sum::<f32>() / n as f32;
        let top = self.out.iter().fold(1e-6f32, |m, v| m.max((v - mean).abs()));
        let fade = (self.sr * 0.012).max(1.0);
        for (i, v) in self.out.iter_mut().enumerate() {
            let e = ((n - 1 - i) as f32 / fade).min(1.0) * (i as f32 / (self.sr * 0.0008)).min(1.0);
            *v = (*v - mean) / top * peak * e;
        }
        self.out
    }
}

fn sine(p: f32) -> f32 {
    (p * TAU).sin()
}
fn saw(p: f32) -> f32 {
    2.0 * p - 1.0
}
fn soft_saw(p: f32) -> f32 {
    // A few harmonics only, so low growls stay dark.
    (1..6).map(|k| (p * TAU * k as f32).sin() / k as f32).sum::<f32>() * 0.6
}

/// One contact with a material. `force` 0..1.
fn contact(t: &mut Take, at: f32, s: Sound, force: f32) {
    let f = force;
    let j = t.r.range(0.9, 1.12);
    match s {
        Sound::Stone => {
            t.puff(at, 0.9 * f, 0.001, 0.016 + 0.014 * f, 1900.0 * j, 1.4, 1);
            t.puff(at + 0.004, 0.5 * f, 0.002, 0.045, 640.0 * j, 0.9, 1);
            t.strike(at, 0.7 * f, 118.0 * j, &[(1.0, 1.0, 0.028), (2.7, 0.4, 0.014)]);
        }
        Sound::Soil => {
            t.puff(at, 1.2 * f, 0.003, 0.040, 620.0 * j, 0.8, 0);
            t.puff(at + 0.012, 0.35 * f, 0.004, 0.030, 2100.0 * j, 0.7, 1);
            t.strike(at, 0.6 * f, 82.0 * j, &[(1.0, 1.0, 0.034)]);
        }
        Sound::Sward => {
            for k in 0..3 {
                let d = at + k as f32 * t.r.range(0.010, 0.024);
                let hz = t.r.range(2600.0, 4600.0);
                t.puff(d, 0.42 * f, 0.005, 0.022, hz, 0.9, 1);
            }
            t.puff(at, 0.8 * f, 0.003, 0.036, 480.0 * j, 0.8, 0);
        }
        Sound::Sand => {
            t.puff(at, 0.8 * f, 0.014, 0.050, 3400.0 * j, 0.6, 1);
            t.puff(at, 0.5 * f, 0.008, 0.036, 900.0 * j, 0.7, 0);
        }
        Sound::Wood => {
            t.strike(at, 0.9 * f, 205.0 * j, &[(1.0, 1.0, 0.040), (2.14, 0.7, 0.026), (3.61, 0.45, 0.016), (5.9, 0.25, 0.009)]);
            t.puff(at, 0.45 * f, 0.001, 0.010, 2300.0 * j, 1.0, 1);
        }
        Sound::Leaf => {
            // Stems flex beneath a scattering of fine, dry rustles.
            t.puff(at, 0.60 * f, 0.003, 0.042, 780.0 * j, 1.1, 1);
            for _ in 0..5 {
                let d = at + t.r.f() * 0.07;
                let hz = t.r.range(1900.0, 4600.0);
                t.puff(d, 0.32 * f, 0.003, 0.014, hz, 1.1, 1);
            }
        }
        Sound::Glass => {
            t.strike(at, 0.6 * f, 1980.0 * j, &[(1.0, 1.0, 0.070), (1.83, 0.7, 0.050), (2.71, 0.5, 0.036), (4.05, 0.3, 0.020)]);
            t.puff(at, 0.4 * f, 0.001, 0.008, 6000.0, 0.8, 2);
        }
        Sound::Metal => {
            t.strike(at, 0.6 * f, 386.0 * j, &[(1.0, 0.8, 0.16), (2.76, 0.7, 0.11), (4.52, 0.5, 0.07), (7.13, 0.3, 0.04)]);
            t.puff(at, 0.35 * f, 0.001, 0.008, 3800.0, 1.0, 1);
        }
        Sound::Snow => {
            for k in 0..7 {
                let d = at + k as f32 * 0.011 + t.r.f() * 0.006;
                let hz = t.r.range(900.0, 2100.0);
                t.puff(d, 0.55 * f, 0.002, 0.007, hz, 1.6, 1);
            }
            t.puff(at, 0.5 * f, 0.012, 0.040, 420.0, 0.8, 0);
        }
        Sound::Cloth => t.puff(at, 0.9 * f, 0.008, 0.040, 760.0 * j, 0.6, 0),
        Sound::Crystal => {
            let base = [1046.5, 1174.7, 1318.5, 1568.0][(t.r.f() * 4.0) as usize % 4];
            t.strike(at, 0.5 * f, base, &[(1.0, 1.0, 0.30), (2.01, 0.45, 0.20), (3.03, 0.30, 0.13), (5.4, 0.18, 0.06)]);
            t.puff(at, 0.25 * f, 0.001, 0.007, 5200.0, 0.9, 2);
        }
        Sound::Fluid => {
            for _ in 0..4 {
                let (d, a) = (at + t.r.f() * 0.10, t.r.range(280.0, 620.0));
                t.slide(d, 0.045, 0.4 * f, a, a * 2.3, 0.0, 0.0, sine);
            }
            t.puff(at, 0.5 * f, 0.010, 0.060, 1100.0, 0.7, 1);
        }
    }
}

/// Shorten the ringing of a struck surface under a boot or a tool.
fn damp(t: &mut Take, length: f32) {
    let fall = (-1.0 / (length * t.sr)).exp();
    let mut gain = 1.0;
    for v in &mut t.out {
        *v *= gain;
        gain *= fall;
    }
}

fn step(s: Sound, sr: f32, seed: u32) -> Vec<f32> {
    let mut t = Take::new(0.32, sr, seed);
    let hard = matches!(s, Sound::Stone | Sound::Wood | Sound::Metal | Sound::Glass | Sound::Crystal);
    let toe = t.r.range(0.046, 0.083);
    let weight = t.r.range(0.22, 0.34);
    contact(&mut t, 0.0, s, 0.52);
    contact(&mut t, toe, s, weight);
    if hard {
        damp(&mut t, 0.093);
        t.puff(toe + 0.012, 0.19, 0.004, 0.017, 1560.0, 0.85, 1);
    }
    if s != Sound::Fluid {
        // Low heel pressure under the material, with a much lighter toe.
        let sole = t.r.range(88.0, 113.0);
        let body = if hard { 0.30 } else { 0.14 };
        t.strike(0.002, body, sole, &[(1.0, 1.0, 0.024), (1.84, 0.39, 0.012)]);
        t.puff(toe, body, 0.003, 0.022, 400.0, 1.0, 0);
    }
    t.done(0.24)
}

/// Render one take of a cue at a sample rate.
pub fn render(c: Cue, take: u32, sr: f32) -> Vec<f32> {
    let bed = procedural(c, take, sr);
    match c {
        Cue::Voice(k) | Cue::Slain(k) if ENCOUNTERS.contains(&k) => adventure::voice(k, matches!(c, Cue::Slain(_)), take, sr, bed),
        _ => patches::layer(c, take, sr, bed),
    }
}

fn procedural(c: Cue, take: u32, sr: f32) -> Vec<f32> {
    let seed = {
        let s = format!("{c:?}/{take}");
        s.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
    };
    match c {
        Cue::Vehicle(effect) => effect.render(take, sr),
        Cue::Break(s) => {
            let mut t = Take::new(0.75, sr, seed);
            contact(&mut t, 0.0, s, 1.0);
            if matches!(s, Sound::Stone | Sound::Wood | Sound::Crystal) {
                // A short split before the pieces tumble.
                t.puff(0.008, 0.48, 0.0006, 0.008, 3710.0, 1.4, 1);
                t.strike(0.013, 0.46, 159.0, &[(1.0, 1.0, 0.035), (2.31, 0.51, 0.019)]);
            }
            // Pieces settling
            let mut at = 0.03;
            for k in 0..6 {
                at += t.r.range(0.012, 0.045);
                contact(&mut t, at, s, 0.55 * 0.78f32.powi(k));
            }
            let peak = match s {
                Sound::Leaf | Sound::Sand | Sound::Sward | Sound::Snow | Sound::Cloth => 0.57,
                Sound::Glass | Sound::Crystal => 0.66,
                _ => 0.80,
            };
            t.done(peak)
        }
        Cue::Place(s) => {
            let mut t = Take::new(0.45, sr, seed);
            contact(&mut t, 0.0, s, 1.0);
            let d = t.r.range(0.018, 0.030);
            contact(&mut t, d, s, 0.30);
            if !matches!(s, Sound::Leaf | Sound::Fluid | Sound::Cloth) {
                let hz = t.r.range(103.0, 126.0);
                t.strike(d * 0.5, 0.38, hz, &[(1.0, 1.0, 0.035), (1.95, 0.42, 0.019)]);
            }
            t.done(0.62)
        }
        Cue::Dig(s) => {
            let mut t = Take::new(0.35, sr, seed);
            contact(&mut t, 0.0, s, 0.8);
            damp(&mut t, 0.084);
            let hz = t.r.range(150.0, 195.0);
            t.strike(0.001, 0.18, hz, &[(1.0, 1.0, 0.023), (2.71, 0.57, 0.013)]);
            let grit = t.r.range(1200.0, 2600.0);
            t.puff(0.023, 0.19, 0.010, 0.021, grit, 1.25, 1);
            t.done(0.40)
        }
        Cue::Step(s) => step(s, sr, seed),
        Cue::Land => {
            let mut t = Take::new(0.4, sr, seed);
            t.strike(0.0, 1.0, 64.0, &[(1.0, 1.0, 0.060), (2.15, 0.58, 0.037), (3.55, 0.22, 0.021)]);
            t.puff(0.0, 0.9, 0.002, 0.050, 520.0, 0.8, 0);
            t.puff(0.041, 0.54, 0.004, 0.029, 1280.0, 1.1, 1);
            t.done(0.65)
        }
        Cue::Hurt => {
            let mut t = Take::new(0.42, sr, seed);
            t.slide(0.0, 0.24, 0.8, 300.0, 170.0, 0.02, 24.0, soft_saw);
            t.puff(0.0, 0.5, 0.004, 0.050, 900.0, 0.9, 1);
            t.done(0.55)
        }
        Cue::Fall => {
            let mut t = Take::new(2.4, sr, seed);
            for (i, hz) in [220.0, 164.8, 130.8, 98.0].iter().enumerate() {
                t.strike(i as f32 * 0.24, 0.7, *hz, &[(1.0, 1.0, 0.42), (2.0, 0.3, 0.24), (3.0, 0.15, 0.12)]);
            }
            t.done(0.6)
        }
        Cue::Eat => {
            let mut t = Take::new(0.62, sr, seed);
            for k in 0..4 {
                let d = k as f32 * 0.13 + t.r.f() * 0.02;
                let hz = t.r.range(900.0, 1500.0);
                t.puff(d, 1.0, 0.004, 0.020, hz, 1.3, 1);
                t.puff(d + 0.02, 0.7, 0.003, 0.016, 420.0, 1.0, 0);
            }
            t.done(0.42)
        }
        Cue::Drink => {
            let mut t = Take::new(0.8, sr, seed);
            let mut at = 0.0;
            for k in 0..4 {
                let hz = t.r.range(222.0, 270.0);
                t.slide(at, 0.11, 0.8, hz, hz * 2.1 + k as f32 * 40.0, 0.05, 30.0, sine);
                at += t.r.range(0.142, 0.194);
            }
            t.done(0.42)
        }
        Cue::Pick => {
            let mut t = Take::new(0.21, sr, seed);
            let up = t.r.range(0.985, 1.015);
            t.strike(0.0, 0.84, 524.0 * up, &[(1.0, 1.0, 0.021), (2.21, 0.22, 0.009)]);
            t.strike(0.034, 0.52, 784.0 * up, &[(1.0, 1.0, 0.036), (2.01, 0.15, 0.023)]);
            t.puff(0.0, 0.22, 0.001, 0.010, 1800.0, 0.8, 1);
            t.done(0.23)
        }
        Cue::Snap => {
            let mut t = Take::new(0.5, sr, seed);
            contact(&mut t, 0.0, Sound::Wood, 1.0);
            contact(&mut t, 0.03, Sound::Metal, 0.7);
            contact(&mut t, 0.09, Sound::Metal, 0.4);
            t.done(0.65)
        }
        Cue::Voice(k) => voice(k, Cry::Call, seed, sr),
        Cue::Adventure(effect) => adventure::effect(effect, take, seed, sr),
        Cue::Wound(k) => voice(k, Cry::Wound, seed, sr),
        Cue::Slain(k) => voice(k, Cry::Slain, seed, sr),
        Cue::Fade => {
            let mut t = Take::new(1.4, sr, seed);
            let mut f = Svf::default();
            t.add(0.0, 1.4, |x, r| {
                let e = (x / 0.15).min(1.0) * (-x / 0.42).exp();
                f.run(r.n(), 500.0 + 2600.0 * x, 3.0, sr).1 * e
            });
            t.done(0.4)
        }
        Cue::Slam => {
            let mut t = Take::new(1.6, sr, seed);
            t.slide(0.0, 0.7, 1.0, 74.0, 30.0, 0.0, 0.0, sine);
            t.puff(0.0, 1.1, 0.003, 0.17, 240.0, 0.7, 0);
            for k in 0..9 {
                let d = 0.05 + k as f32 * 0.06 + t.r.f() * 0.05;
                contact(&mut t, d, Sound::Stone, 0.5 * 0.86f32.powi(k));
            }
            t.done(0.95)
        }
        Cue::Chime(v) => {
            // Rendered at A3; the mixer repitches.
            let mut t = Take::new(1.8, sr, seed);
            let p: &[(f32, f32, f32)] = match v {
                0 => &[(1.0, 1.0, 0.42), (2.0, 0.35, 0.22), (3.0, 0.12, 0.10)],
                1 => &[(1.0, 1.0, 0.15), (3.93, 0.45, 0.06), (9.2, 0.15, 0.02)],
                2 => &[(1.0, 0.8, 0.70), (2.76, 0.5, 0.42), (5.40, 0.30, 0.25), (8.93, 0.15, 0.12)],
                3 => &[(1.0, 1.0, 0.50), (2.0, 0.6, 0.36), (4.0, 0.35, 0.24), (6.0, 0.18, 0.14)],
                4 => &[(0.5, 1.0, 0.32), (1.0, 0.55, 0.20), (1.5, 0.22, 0.12)],
                _ => &[(1.0, 0.7, 0.34), (1.006, 0.7, 0.34), (2.01, 0.4, 0.26), (3.02, 0.3, 0.18)],
            };
            t.r = Rng(7);
            for &(ratio, g, d) in p {
                let w = TAU * 220.0 * ratio;
                t.add(0.0, 1.8, |x, _| g * (-x / d).exp() * (x * 500.0).min(1.0) * (w * x).sin());
            }
            t.done(0.6)
        }
        Cue::Click => {
            let mut t = Take::new(0.12, sr, seed);
            t.strike(0.0, 0.8, 940.0, &[(1.0, 1.0, 0.008), (2.3, 0.5, 0.005)]);
            t.puff(0.0, 0.5, 0.0008, 0.005, 3000.0, 1.0, 1);
            t.done(0.32)
        }
        Cue::Hinge => {
            let mut t = Take::new(0.55, sr, seed);
            let a = t.r.range(210.0, 260.0);
            t.slide(0.0, 0.26, 0.5, a, a * 1.45, 0.05, 37.0, soft_saw);
            contact(&mut t, 0.27, Sound::Wood, 0.9);
            t.done(0.42)
        }
        Cue::Dive => {
            // The water closes over the ears, then trapped air lifts away.
            let mut t = Take::new(1.12, sr, seed);
            let base = t.r.range(103.0, 136.0);
            t.slide(0.0, 0.26, 0.58, base, 43.0, 0.035, 9.0, sine);
            t.puff(0.0, 1.05, 0.017, 0.086, 1160.0, 0.72, 1);
            t.puff(0.025, 2.8, 0.047, 0.164, 285.0, 1.3, 0);
            for i in 0..12 {
                let at = 0.11 + i as f32 * t.r.range(0.041, 0.073);
                let hz = t.r.range(107.0, 285.0);
                t.slide(at, 11.0 / hz, 0.18 * (1.0 - at), hz, hz * 1.68, 0.045, 19.0, sine);
            }
            t.done(0.59)
        }
        Cue::Surface => {
            // Air returns in a widening spray, then a few stray droplets.
            let mut t = Take::new(0.90, sr, seed);
            let mut f = Svf::default();
            t.add(0.0, 0.39, |x, r| {
                let u = (x / 0.39 * PI).sin();
                f.run(r.n(), 290.0 + 9600.0 * x, 0.88, sr).1 * u * u
            });
            t.puff(0.0, 1.6, 0.018, 0.063, 380.0, 1.0, 0);
            for _ in 0..6 {
                let at = t.r.range(0.16, 0.69);
                let hz = t.r.range(580.0, 1350.0);
                t.slide(at, 0.023, 0.067, hz, hz * 1.38, 0.0, 0.0, sine);
            }
            t.done(0.46)
        }
        Cue::Swim => {
            let mut t = Take::new(0.62, sr, seed);
            let pull = t.r.range(0.071, 0.128);
            let hz = t.r.range(220.0, 370.0);
            t.puff(0.0, 1.3, pull, 0.085, hz, 1.05, 0);
            t.puff(pull, 0.52, 0.047, 0.054, hz * 3.2, 0.75, 1);
            t.slide(0.012, pull * 2.2, 0.068, hz * 0.52, 61.0, 0.07, 8.0, sine);
            t.done(0.32)
        }
        Cue::Splash => {
            let mut t = Take::new(0.9, sr, seed);
            t.puff(0.0, 1.0, 0.006, 0.11, 1500.0, 0.6, 1);
            for _ in 0..9 {
                let (d, a) = (t.r.f() * 0.45, t.r.range(320.0, 900.0));
                t.slide(d, 0.05, 0.3, a, a * 2.0, 0.0, 0.0, sine);
            }
            t.done(0.5)
        }
        Cue::Equip | Cue::Satchel => {
            let mut t = Take::new(0.31, sr, seed);
            let clasp = t.r.range(0.047, 0.093);
            t.puff(0.0, 0.68, 0.027, 0.032, 960.0, 0.9, 1);
            t.strike(clasp, 0.31, 208.0, &[(1.0, 1.0, 0.019), (2.43, 0.52, 0.010)]);
            t.strike(clasp + 0.022, 0.10, 1680.0, &[(1.0, 1.0, 0.026), (1.8, 0.44, 0.013)]);
            t.done(0.24)
        }
        Cue::Draw => {
            // Fibres catching at increasing tension along the bow limb.
            let mut t = Take::new(0.74, sr, seed);
            t.puff(0.0, 0.29, 0.095, 0.14, 1480.0, 0.76, 1);
            let mut at = 0.017;
            while at < 0.58 {
                let hz = (134.0 + 185.0 * at) * t.r.range(0.94, 1.06);
                let gain = t.r.range(0.038, 0.095);
                t.strike(at, gain, hz, &[(1.0, 1.0, 0.019), (3.1, 0.35, 0.008)]);
                at += t.r.range(0.013, 0.053) * (1.0 - at);
            }
            t.done(0.28)
        }
        Cue::Swing | Cue::Slash => {
            let mut t = Take::new(0.24, sr, seed);
            let mut f = Svf::default();
            t.add(0.0, 0.2, |x, r| {
                let swell = (x / 0.2 * PI).sin();
                f.run(r.n(), 700.0 + 1700.0 * swell, 2.2, sr).1 * swell.powi(2)
            });
            t.done(0.20)
        }
        Cue::Shot => {
            let mut t = Take::new(0.4, sr, seed);
            t.slide(0.0, 0.16, 0.8, 190.0, 118.0, 0.08, 60.0, soft_saw);
            t.strike(0.002, 0.63, 326.0, &[(1.0, 1.0, 0.053), (2.07, 0.50, 0.024), (3.31, 0.28, 0.012)]);
            t.puff(0.01, 0.5, 0.004, 0.050, 2600.0, 1.0, 1);
            t.done(0.45)
        }
        Cue::Quench => {
            let mut t = Take::new(1.2, sr, seed);
            t.puff(0.0, 1.0, 0.01, 0.26, 5200.0, 0.6, 1);
            contact(&mut t, 0.02, Sound::Stone, 0.6);
            t.done(0.45)
        }
        Cue::Thunder => {
            let mut t = Take::new(5.0, sr, seed);
            let mut f = Svf::default();
            let rolls: [_; 9] = std::array::from_fn(|k| (k as f32 * 0.42 + t.r.f() * 0.3, 0.35 + t.r.f() * 0.65));
            let fall = (-1.0 / (0.55 * sr)).exp();
            let (mut next, mut energy, mut rumble) = (0, 0.0, 0.0);
            t.add(0.0, 5.0, |x, r| {
                if next < rolls.len() && x >= rolls[next].0 {
                    energy += rolls[next].1;
                    next += 1;
                }
                energy *= fall;
                rumble += (energy - rumble) / (0.012 * sr);
                f.run(r.n(), 130.0 + 90.0 * (x * 1.7).sin(), 0.8, sr).0 * rumble
            });
            t.puff(0.0, 0.5, 0.001, 0.05, 1800.0, 0.6, 1);
            t.done(0.95)
        }
        Cue::Warp => {
            let mut t = Take::new(2.2, sr, seed);
            for (i, r) in [1.0, 1.25, 1.5, 1.875, 2.25, 3.0].iter().enumerate() {
                let (d, hz) = (i as f32 * 0.09, 293.7 * r);
                t.slide(d, 1.7, 0.3, hz * 0.99, hz * 1.01, 0.006, 5.0, sine);
            }
            t.done(0.5)
        }
        Cue::Tap => {
            let mut t = Take::new(0.09, sr, seed);
            t.strike(0.0, 0.74, 461.0, &[(1.0, 1.0, 0.011), (2.29, 0.41, 0.005), (3.7, 0.16, 0.004)]);
            t.puff(0.0, 0.32, 0.0005, 0.004, 2100.0, 1.0, 1);
            t.strike(0.016, 0.27, 316.0, &[(1.0, 1.0, 0.008)]);
            t.done(0.19)
        }
        Cue::Craft => {
            let mut t = Take::new(0.7, sr, seed);
            contact(&mut t, 0.0, Sound::Wood, 0.8);
            contact(&mut t, 0.12, Sound::Metal, 0.5);
            t.strike(0.20, 0.35, 880.0, &[(1.0, 1.0, 0.12), (1.5, 0.6, 0.10)]);
            t.done(0.42)
        }
    }
}

#[derive(Clone, Copy)]
enum Cry {
    Call,
    Wound,
    Slain,
}

/// These creatures have both a synthesized combat voice and a scored part.
pub(super) const ENCOUNTERS: [Kind; 8] = [
    Kind::Thornback, Kind::Glasswing, Kind::Bellkeeper, Kind::Elderbloom, Kind::Sunspindle, Kind::Stormcrown, Kind::Moonwake, Kind::Kilnheart,
];

fn voice(k: Kind, cry: Cry, seed: u32, sr: f32) -> Vec<f32> {
    let (lift, peak) = match cry {
        Cry::Call => (1.0, 0.5),
        Cry::Wound => (1.35, 0.55),
        Cry::Slain => (0.72, 0.6),
    };
    let seconds = match k {
        Kind::Moonwake | Kind::Kilnheart if matches!(cry, Cry::Call) => 0.86,
        // Even a slightly down-pitched toll must clear the hammer strike.
        // The faster rush, sting and shard warnings end earlier on their own.
        k if ENCOUNTERS.contains(&k) => match cry {
            Cry::Call => 0.72,
            Cry::Wound => 0.23,
            Cry::Slain => 1.7,
        },
        Kind::Bramblehart | Kind::Frostfox | Kind::Sailwing | Kind::Ribbonray => 0.9,
        _ => 1.7,
    };
    let mut t = Take::new(seconds, sr, seed);
    let tuning = t.r.range(0.92, 1.1);
    let j = tuning * lift;
    match k {
        Kind::Thornback => return encounters::thornback(t, cry, tuning),
        Kind::Glasswing => return encounters::glasswing(t, cry, tuning),
        Kind::Bellkeeper => return encounters::bellkeeper(t, cry, tuning),
        Kind::Elderbloom => return encounters::elderbloom(t, cry, tuning),
        Kind::Sunspindle => return encounters::sunspindle(t, cry, tuning),
        Kind::Stormcrown => return encounters::stormcrown(t, cry, tuning),
        Kind::Moonwake => return encounters::moonwake(t, cry, tuning),
        Kind::Kilnheart => return encounters::kilnheart(t, cry, tuning),
        // A fatal strike also plays the wound. Leave the first instant
        // of each final cry clear for that short, sharper sound.
        Kind::Bramblehart => {
            // A breath through the nose, then a reedy, tremulous bleat.
            let (at, len, from, to, level) = match cry {
                Cry::Call => (0.055, 0.46, 185.0, 145.0, 0.29),
                Cry::Wound => (0.0, 0.15, 320.0, 180.0, 0.48),
                Cry::Slain => (0.10, 0.55, 190.0, 78.0, 0.39),
            };
            let breath = if matches!(cry, Cry::Call) { 0.0 } else { at };
            t.puff(breath, 0.68, 0.013, 0.042, 1250.0 * tuning, 1.2, 1);
            let mut phase = 0.0;
            let flutter = t.r.range(7.0, 10.0);
            t.add(at, len, |x, _| {
                let u = x / len;
                let pulse = sine(x * flutter);
                let arch = (PI * u).sin();
                let hz = (from + (to - from) * u + 36.0 * arch + 5.0 * pulse) * tuning;
                phase += hz / sr;
                let reed = sine(phase) + 0.56 * sine(phase * 2.0) + arch * 0.38 * sine(phase * 4.0);
                reed * (0.78 + 0.19 * pulse) * arch * (1.0 - 0.55 * u)
            });
            return t.done(level);
        }
        Kind::Frostfox => {
            // A clipped double bark, with a much softer answering yip.
            let (at, len, from, to, level) = match cry {
                Cry::Call => (0.0, 0.14, 760.0, 435.0, 0.23),
                Cry::Wound => (0.0, 0.10, 1010.0, 590.0, 0.37),
                Cry::Slain => (0.075, 0.42, 670.0, 240.0, 0.32),
            };
            let bark = |p| sine(p) + 0.48 * sine(2.0 * p) + 0.21 * sine(3.0 * p);
            t.puff(at, 0.74, 0.004, 0.021, 1760.0 * tuning, 1.2, 1);
            t.slide(at, len, 0.78, from * tuning, to * tuning, 0.047, 23.0, bark);
            if matches!(cry, Cry::Call) {
                let reply = t.r.range(0.20, 0.31);
                t.slide(reply, 0.095, 0.41, 630.0 * tuning, 515.0 * tuning, 0.034, 17.0, bark);
            }
            return t.done(level);
        }
        Kind::Sailwing => {
            // An upward grace note opens into a long falling whistle.
            let (at, len, from, to, level) = match cry {
                Cry::Call => {
                    t.slide(0.0, 0.098, 0.48, 1320.0 * tuning, 1880.0 * tuning, 0.009, 18.0, sine);
                    (t.r.range(0.13, 0.18), 0.38, 1960.0, 1190.0, 0.15)
                }
                Cry::Wound => (0.0, 0.12, 2160.0, 1350.0, 0.26),
                Cry::Slain => (0.09, 0.48, 1530.0, 545.0, 0.23),
            };
            t.slide(at, len, 0.72, from * tuning, to * tuning, 0.025, 14.0, sine);
            t.puff(at, 0.28, 0.014, 0.041, 2450.0, 1.0, 1);
            return t.done(level);
        }
        Kind::Ribbonray => {
            // Two slow, overlapping resonances and a bubble breaking free.
            let (at, len, from, to, level) = match cry {
                Cry::Call => (0.0, 0.69, 135.0, 202.0, 0.23),
                Cry::Wound => (0.0, 0.17, 375.0, 155.0, 0.41),
                Cry::Slain => (0.11, 0.72, 189.0, 74.0, 0.34),
            };
            t.slide(at, len, 0.72, from * tuning, to * tuning, 0.043, 2.4, sine);
            t.slide(at + len * 0.18, len * 0.86, 0.31, from * tuning * 2.02, to * tuning * 1.95, 0.032, 3.2, sine);
            t.slide(at + len * 0.65, 0.058, 0.18, 310.0 * tuning, 735.0 * tuning, 0.0, 0.0, sine);
            t.puff(at, 0.61, 0.032, len * 0.12, 490.0, 1.3, 0);
            return t.done(level);
        }
        Kind::Mossback => {
            t.slide(0.0, 0.85, 0.8, 92.0 * j, 66.0 * j, 0.03, 5.5, soft_saw);
            t.slide(0.02, 0.80, 0.3, 184.0 * j, 140.0 * j, 0.03, 5.5, sine);
        }
        Kind::Tuftling => {
            let mut at = 0.0;
            for i in 0..3 {
                let a = (980.0 + 190.0 * i as f32) * j;
                t.slide(at, 0.075, 0.6, a, a * 1.32, 0.05, 46.0, sine);
                at += t.r.range(0.085, 0.12);
            }
        }
        Kind::Stiltstrider => {
            t.slide(0.0, 0.30, 0.6, 356.0 * j, 338.0 * j, 0.012, 7.0, sine);
            t.slide(0.34, 0.52, 0.6, 452.0 * j, 398.0 * j, 0.012, 7.0, sine);
            t.slide(0.34, 0.52, 0.15, 904.0 * j, 796.0 * j, 0.012, 7.0, sine);
        }
        Kind::Glimmerfin => {
            for i in 0..3 {
                t.slide(i as f32 * 0.07, 0.05, 0.5, 420.0 * j, 980.0 * j, 0.0, 0.0, sine);
            }
        }
        Kind::Lanternmoth => {
            for i in 0..14 {
                let hz = t.r.range(2300.0, 3600.0) * j;
                t.strike(i as f32 * 0.045, 0.3, hz, &[(1.0, 1.0, 0.018)]);
            }
        }
        Kind::Gloam => {
            let mut f = Svf::default();
            let ph = t.r.f() * 6.0;
            t.add(0.0, 1.5, |x, r| {
                let e = (x * 2.1).sin().max(0.0).powf(1.4);
                f.run(r.n(), (620.0 + 420.0 * (x * 5.0 + ph).sin()) * j, 7.0, sr).1 * e * 0.9
            });
            for d in [0.0, 4.3, -3.1] {
                t.slide(0.0, 1.45, 0.16, (311.0 + d) * j, (262.0 + d) * j, 0.01, 3.0, sine);
            }
        }
        Kind::Shardback => {
            let mut at = 0.0;
            for _ in 0..11 {
                let hz = t.r.range(1500.0, 2900.0) * j;
                t.strike(at, 0.5, hz, &[(1.0, 1.0, 0.012), (2.4, 0.5, 0.007)]);
                at += t.r.range(0.022, 0.065);
            }
        }
        Kind::Thornling => {
            let mut p = 0.0f32;
            let mut hz = 74.0 * j;
            let mut f = Svf::default();
            t.add(0.0, 0.75, |x, r| {
                hz = (hz + r.n() * 0.9).clamp(48.0, 118.0);
                p = (p + hz / sr).fract();
                let click = if p < 0.12 { 1.0 - p / 0.12 } else { 0.0 };
                f.run(click, (760.0 + 500.0 * x) * j, 5.0, sr).1 * (PI * x / 0.75).sin()
            });
        }
        Kind::Cinderhound => {
            let mut p = 0.0f32;
            let mut f = Svf::default();
            t.add(0.0, 0.9, |x, r| {
                let hz = (66.0 + 26.0 * (x * 3.4).sin()) * j;
                p = (p + hz / sr).fract();
                let am = 0.55 + 0.45 * (TAU * 27.0 * x).sin();
                let e = (PI * x / 0.9).sin().max(0.0).sqrt();
                (f.run(saw(p) + r.n() * 0.5, 520.0 * j, 1.8, sr).0) * am * e
            });
        }
        _ => {
            t.slide(0.0, 1.4, 0.9, 46.0 * j, 33.0 * j, 0.05, 4.0, soft_saw);
            for i in 0..8 {
                let d = i as f32 * 0.14;
                contact(&mut t, d, Sound::Stone, 0.35);
            }
        }
    }
    t.done(peak)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt()
    }

    fn register_hz(samples: &[f32], sr: f32) -> f32 {
        let slope = samples.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
        (slope / samples.iter().map(|x| x * x).sum::<f32>()).sqrt() * sr / TAU
    }

    #[test]
    fn keeper_warnings_keep_their_gestures_and_finish_before_the_blow() {
        let bank = every_cue();
        for sr in [8_000.0, 32_000.0, 48_000.0] {
            for kind in ENCOUNTERS {
                let cue = Cue::Voice(kind);
                assert!(kind.keeper() && kind.traits().hostile && bank.contains(&cue));
                // Minimum encore wind-up, allowing for the mixer's pitch spread.
                let lead = match kind {
                    Kind::Thornback | Kind::Sunspindle => 0.65,
                    Kind::Glasswing => 0.70,
                    Kind::Bellkeeper => 0.75,
                    Kind::Stormcrown => 0.80,
                    Kind::Elderbloom => 0.85,
                    Kind::Moonwake | Kind::Kilnheart => 0.95,
                    _ => unreachable!(),
                };
                let check = |wave: &[f32], take| {
                    assert!(wave.len() as f32 / (sr * 0.965) < lead, "{cue:?} take {take} overruns its tell");
                    assert!(rms(&wave[..(0.025 * sr) as usize]) > 0.04 && (0.06..0.19).contains(&rms(wave)), "{cue:?} take {take} at {sr}");
                };
                for take in 0..takes(cue) {
                    check(&render(cue, take, sr), take);
                }
                // Exercise all three original procedural variations, independently
                // of the number of performances in the installed adventure pack.
                for take in 0..3 {
                    let wave = procedural(cue, take, sr);
                    check(&wave, take);
                    let ms = |at: usize| sr as usize * at / 1000;
                    let level = |a, b| rms(&wave[ms(a)..ms(b)]);
                    let register = |a, b| register_hz(&wave[ms(a)..ms(b)], sr);
                    let opening = register(0, 80);
                    let body = register(250, 345);
                    let signature = match kind {
                        Kind::Thornback => level(115, 149) < 0.012 && level(220, 290) > 0.08 && body < 650.0,
                        Kind::Glasswing => opening > 1500.0 && body > 1200.0 && register(350, 390) > register(160, 200),
                        Kind::Bellkeeper => body < 340.0 && level(110, 150) > 1.5 * level(250, 345),
                        Kind::Elderbloom => opening < 500.0 && register(350, 420) > opening * 1.25 && level(250, 345) > 0.1,
                        Kind::Sunspindle => opening > 690.0 && level(38, 70) < 0.055 && register(350, 420) > 850.0,
                        Kind::Stormcrown => level(160, 185) < 0.01 && level(510, 590) > 0.06 && body < 600.0,
                        Kind::Moonwake => opening < 260.0 && register(625, 695) > 1.65 * opening && level(625, 695) > 0.045,
                        Kind::Kilnheart => {
                            let gap = level(75, 107);
                            level(0, 48) > 2.0 * gap && level(133, 170) > 2.0 * gap
                                && register(520, 624) > 1.12 * register(395, 470) && level(520, 624) > 0.09
                        }
                        _ => unreachable!(),
                    };
                    assert!(signature, "{cue:?} take {take} at {sr}, opening {opening} Hz, body {body} Hz");
                }
            }
        }
    }

    #[test]
    fn moonwake_cries_out_high_then_leaves_a_fading_whistle_on_defeat() {
        for rate in [8_000, 44_100, 48_000] {
            let sr = rate as f32;
            let hit = Cue::Wound(Kind::Moonwake);
            for i in 0..takes(hit) {
                let wave = render(hit, i, sr);
                assert!(register_hz(&wave[..rate / 10], sr) > 440.0);
            }
            let kill = Cue::Slain(Kind::Moonwake);
            for i in 0..takes(kill) {
                let wave = render(kill, i, sr);
                let chest = &wave[rate / 5..rate / 3];
                let whistle = &wave[rate * 7 / 5..rate * 3 / 2];
                assert!(register_hz(chest, sr) < 260.0 && register_hz(whistle, sr) > 680.0, "take {i} at {rate} Hz");
                assert!((0.02..0.4 * rms(chest)).contains(&rms(whistle)), "take {i} lost the fading whistle at {rate} Hz");
            }
        }
    }

    #[test]
    fn kilnheart_hits_cut_short_and_the_shell_falls_before_the_last_sparks() {
        for rate in [8_000, 44_100, 48_000] {
            let sr = rate as f32;
            let hit = Cue::Wound(Kind::Kilnheart);
            for i in 0..takes(hit) {
                let wave = render(hit, i, sr);
                let (dent, vent) = wave.split_at(rate / 10);
                assert!(register_hz(dent, sr) > 550.0 && rms(dent) > 3.0 * rms(vent), "hit {i} at {rate} Hz");
            }
            let kill = Cue::Slain(Kind::Kilnheart);
            for i in 0..takes(kill) {
                let wave = render(kill, i, sr);
                let impact = &wave[rate * 98 / 100..rate * 11 / 10];
                let sparks = &wave[rate * 132 / 100..rate * 15 / 10];
                assert!(rms(impact) > 0.09 && (0.005..0.25 * rms(impact)).contains(&rms(sparks)), "fall {i} at {rate} Hz");
                assert!(register_hz(sparks, sr) > 1.5 * register_hz(impact, sr), "sparks {i} at {rate} Hz");
            }
        }
    }

    #[test]
    fn keeper_finishes_leave_room_for_every_hit() {
        let bank = every_cue();
        for sr in [8_000.0, 48_000.0] {
            for kind in ENCOUNTERS {
                let (hit, kill) = (Cue::Wound(kind), Cue::Slain(kind));
                assert!(bank.contains(&hit) && bank.contains(&kill));
                assert!(takes(hit) >= 4 && takes(kill) >= 2);
                let hits: Vec<_> = (0..takes(hit)).map(|i| render(hit, i, sr)).collect();
                for wound in &hits {
                    assert!(wound.len() as f32 <= sr * 0.24 && rms(&wound[..(sr * 0.02) as usize]) > 0.07, "{hit:?} at {sr}");
                }
                for i in 0..takes(kill) {
                    let end = render(kill, i, sr);
                    assert!((0.75..1.8).contains(&(end.len() as f32 / sr)), "{kill:?} take {i} at {sr}");
                    assert!(end[..(sr * 0.1) as usize].iter().all(|s| s.abs() < 0.001), "{kill:?} masks the strike");
                    let body = &end[(sr * 0.32) as usize..(sr * 0.6) as usize];
                    assert!((0.04..0.17).contains(&rms(&end)) && rms(body) > 0.045, "{kill:?} take {i} at {sr} lost its body");
                    for wound in &hits {
                        assert!(wound.iter().zip(&end).all(|(a, b)| (a + b).abs() < 0.85), "{kill:?} take {i} at {sr} has no headroom");
                    }
                }
            }
        }
    }

    #[test]
    fn procedural_wildlife_calls_have_separate_registers_and_short_hit_responses() {
        let bank = every_cue();
        for sr in [8_000.0, 48_000.0] {
            for (kind, range) in [
                (Kind::Ribbonray, 130.0..280.0),
                (Kind::Bramblehart, 280.0..600.0),
                (Kind::Frostfox, 600.0..1150.0),
                (Kind::Sailwing, 1150.0..2200.0),
            ] {
                for cue in [Cue::Voice(kind), Cue::Wound(kind), Cue::Slain(kind)] {
                    assert!(bank.contains(&cue));
                    for take in 0..takes(cue) {
                        // Check the fallback's exact tuned harmonics even when
                        // a recording with its own register is installed.
                        let samples = procedural(cue, take, sr);
                        let energy = samples.iter().map(|s| s * s).sum::<f32>();
                        let rms = (energy / samples.len() as f32).sqrt();
                        assert!((0.025..0.22).contains(&rms), "{cue:?} RMS {rms}");
                        let duration = samples.len() as f32 / sr;
                        match cue {
                            Cue::Voice(_) => {
                                // RMS slope relative to amplitude estimates the register
                                // without an FFT, including the brighter upper harmonics.
                                let slope = samples.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
                                let hz = (slope / energy).sqrt() * sr / TAU;
                                assert!(range.contains(&hz), "{kind:?} at {sr} Hz, register {hz}");
                                assert!(rms < 0.13 && duration < 0.9);
                            }
                            Cue::Wound(_) => assert!(duration < 0.3),
                            Cue::Slain(_) => {
                                assert!((0.4..0.9).contains(&duration));
                                assert!(samples[..(sr * 0.06) as usize].iter().all(|x| x.abs() < 0.001));
                            }
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_sound_is_audible_and_never_clips() {
        for c in every_cue() {
            for k in 0..takes(c) {
                let v = render(c, k, 44_100.0);
                let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(v.iter().all(|x| x.is_finite()), "{c:?} has invalid samples");
                assert!((0.1..=1.0).contains(&peak), "{c:?} peaks at {peak}");
                assert!(v[0] == 0.0 && v[v.len() - 1] == 0.0, "{c:?} would click");
            }
        }
    }
}
