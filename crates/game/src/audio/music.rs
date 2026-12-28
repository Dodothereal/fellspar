//! The Fell's own music, composed as you play.
//!
//! A slow bed of chords drifts through a mode chosen by where you are. Over it
//! a small motif is invented, repeated, varied and forgotten. Every piece ends
//! and leaves a stretch of quiet before the next one begins.

use fellspar_core::worldgen::Dimension;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Day,
    Night,
    Deep,
    Danger,
}

/// Semitones of each mode.
fn mode(m: Mood) -> [i32; 7] {
    match m {
        Mood::Day => [0, 2, 4, 6, 7, 9, 11],
        Mood::Night => [0, 2, 3, 5, 7, 9, 10],
        Mood::Deep => [0, 1, 3, 5, 7, 8, 10],
        Mood::Danger => [0, 1, 3, 6, 7, 8, 11],
    }
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.f() * n as f32) as usize % n
    }
}

// Bake the original partials once, including the three harmonics of each pad
// oscillator. Linear interpolation keeps the upper notes free of table steps.
const SIZE: usize = 1024;
struct Wave(Vec<f32>);

impl Wave {
    fn new(shape: impl Fn(f32) -> f32) -> Self {
        let mut table: Vec<_> = (0..SIZE).map(|i| shape(i as f32 * TAU / SIZE as f32)).collect();
        table.push(table[0]);
        Self(table)
    }

    #[inline]
    fn read(&self, phase: f32) -> f32 {
        let pos = phase * SIZE as f32;
        let i = pos as usize;
        let a = self.0[i];
        a + (self.0[i + 1] - a) * (pos - i as f32)
    }
}

struct Waves {
    pad: Wave,
    bass: Wave,
    sine: Wave,
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Pad,
    Bass,
    Glass,
    Hollow,
}

/// One sounding note. Time is counted in sample frames throughout.
#[derive(Clone, Copy)]
struct Note {
    phase: [f32; 3],
    step: [f32; 3],
    age: u32,
    attack: u32,
    sustain: u32,
    end: u32,
    left: f32,
    right: f32,
    kind: Tone,
    overtone: f32,
    decay: f32,
}

impl Note {
    fn sample(&mut self, waves: &Waves) -> f32 {
        self.age += 1;
        let e = if self.age < self.attack {
            let k = self.age as f32 / self.attack as f32;
            k * k * (3.0 - 2.0 * k)
        } else if self.age < self.sustain {
            1.0
        } else {
            let k = (self.end - self.age) as f32 / (self.end - self.sustain) as f32;
            match self.kind {
                // Close the last 2% of the pluck all the way to silence.
                Tone::Glass | Tone::Hollow => (4.6 * (k - 1.0)).exp() * (50.0 * k).min(1.0),
                _ => k * k,
            }
        };
        let advance = |phase: &mut f32, step: f32| {
            *phase += step;
            if *phase >= 1.0 {
                *phase -= 1.0;
            }
            *phase
        };
        let s = match self.kind {
            Tone::Pad => {
                let mut s = 0.0;
                for (p, step) in self.phase.iter_mut().zip(self.step) {
                    s += waves.pad.read(advance(p, step));
                }
                s * 0.33
            }
            Tone::Bass => waves.bass.read(advance(&mut self.phase[0], self.step[0])),
            Tone::Glass => {
                self.overtone *= self.decay;
                waves.sine.read(advance(&mut self.phase[0], self.step[0])) + self.overtone * waves.sine.read(advance(&mut self.phase[1], self.step[1]))
            }
            Tone::Hollow => {
                self.overtone *= self.decay;
                let vibrato = waves.sine.read(advance(&mut self.phase[1], self.step[1]));
                let p = advance(&mut self.phase[0], self.step[0] * (1.0 + 0.003 * vibrato));
                let x = waves.sine.read(p);
                x * (0.8 + self.overtone * (3.0 - 4.0 * x * x))
            }
        };
        s * e
    }
}

pub struct Composer {
    sr: f32,
    r: Rng,
    mood: Mood,
    dimension: Dimension,
    root: f32,
    waves: Waves,
    notes: Vec<Note>,
    /// Frames until the next beat (carry fractional beat lengths forward).
    beat: f32,
    count: u32,
    /// Bars left in this piece; when zero, rest.
    bars: i32,
    rest: u32,
    degree: i32,
    motif: Vec<(i32, u32)>,
    step: usize,
    wait: u32,
}

const BEAT: f32 = 1.12;

impl Composer {
    pub fn new(sr: f32, seed: u32) -> Composer {
        let waves = Waves {
            pad: Wave::new(|x| x.sin() + 0.22 * (2.0 * x).sin() + 0.08 * (3.0 * x).sin()),
            bass: Wave::new(|x| x.sin() + 0.18 * (2.0 * x).sin()),
            sine: Wave::new(f32::sin),
        };
        Composer {
            sr,
            r: Rng(seed | 1),
            mood: Mood::Day,
            dimension: Dimension::Surface,
            root: 146.83,
            waves,
            notes: Vec::with_capacity(48),
            beat: 0.0,
            count: 0,
            bars: 0,
            rest: (5.0 * sr) as u32,
            degree: 0,
            motif: Vec::with_capacity(7),
            step: 0,
            wait: 0,
        }
    }

    pub(super) fn set_dimension(&mut self, dimension: Dimension) {
        // Change the orchestration of future notes. Let the old ones ring out.
        self.dimension = dimension;
    }

    pub fn set_mood(&mut self, m: Mood) {
        if m != self.mood {
            self.mood = m;
            // Danger does not wait for the silence to finish.
            if m == Mood::Danger {
                self.rest = self.rest.min((self.sr * 0.5) as u32);
            }
        }
    }

    fn pitch(&self, degree: i32) -> f32 {
        let m = mode(self.mood);
        let oct = degree.div_euclid(7);
        let semi = m[degree.rem_euclid(7) as usize] + oct * 12;
        self.root * 2f32.powf(semi as f32 / 12.0)
    }

    fn play(&mut self, hz: f32, gain: f32, attack: f32, hold: f32, release: f32, kind: Tone) {
        if self.notes.len() < 48 {
            let pan = self.r.f() * 1.2 - 0.6;
            let mut phase = [self.r.f(), self.r.f(), self.r.f()];
            let pitch = (hz / self.sr).min(0.45);
            let (step, overtone, decay) = match kind {
                Tone::Pad => ([pitch * 0.9972, pitch, pitch * 1.0028], 0.0, 0.0),
                Tone::Bass => ([pitch, 0.0, 0.0], 0.0, 0.0),
                Tone::Glass => {
                    let upper = pitch * 2.756;
                    ([pitch, upper.min(0.45), 0.0], if upper < 0.45 { 0.30 } else { 0.0 }, (-9.0 / self.sr).exp())
                }
                Tone::Hollow => {
                    phase[1] = 0.0;
                    ([pitch, 30.0 / (TAU * self.sr), 0.0], if pitch < 0.15 { 0.25 } else { 0.0 }, (-3.0 / self.sr).exp())
                }
            };
            let attack = (attack * self.sr) as u32;
            let sustain = attack + (hold * self.sr) as u32;
            let end = sustain + ((release * self.sr) as u32).max(1);
            self.notes.push(Note {
                phase,
                step,
                age: 0,
                attack,
                sustain,
                end,
                kind,
                overtone,
                decay,
                left: gain * (0.5 - pan * 0.5).sqrt(),
                right: gain * (0.5 + pan * 0.5).sqrt(),
            });
        }
    }

    /// Invent a short singable shape: mostly steps, one leap.
    fn invent(&mut self) {
        let mut d = [0, 2, 4][self.r.below(3)];
        let n = 4 + self.r.below(4);
        let leap = 1 + self.r.below(n - 1);
        self.motif.clear();
        for i in 0..n {
            let len = [1, 1, 2, 2, 3][self.r.below(5)];
            self.motif.push((d, len));
            let dir = if self.r.f() < 0.5 { 1 } else { -1 };
            d += dir * if i + 1 == leap { 3 + self.r.below(2) as i32 } else { 1 };
            d = d.clamp(-2, 9);
        }
        self.step = 0;
        self.wait = 2 + self.r.below(4) as u32;
    }

    fn on_beat(&mut self) {
        let danger = self.mood == Mood::Danger;
        if self.count.is_multiple_of(8) {
            // New chord: wander by thirds and fourths, come home often.
            self.degree = if self.count == 0 || self.r.f() < 0.28 { 0 } else { (self.degree + [2, 3, 4, 5][self.r.below(4)]).rem_euclid(7) };
            let g = if self.mood == Mood::Deep { 0.050 } else { 0.042 };
            let len = BEAT * 8.0 * if danger { 0.42 } else { 1.0 };
            for (i, k) in [0, 2, 4, 6].iter().enumerate() {
                if i == 3 && self.r.f() < 0.4 {
                    continue;
                }
                let lift = if i == 1 && self.r.f() < 0.5 { 7 } else { 0 };
                let hz = self.pitch(self.degree + k + lift);
                self.play(hz, g, len * 0.35, len * 0.45, len * 0.55, Tone::Pad);
            }
            let low = self.pitch(self.degree) * 0.5;
            let bass = if self.dimension == Dimension::Aether { 0.045 } else { 0.075 };
            self.play(low, bass, 1.5_f32.min(len * 0.18), len * 0.6, 3.0_f32.min(len * 0.35), Tone::Bass);
            self.bars -= 1;
            if self.bars == 0 {
                let seconds = if danger { 4.0 } else { 45.0 + self.r.f() * 80.0 };
                self.rest = (seconds * self.sr) as u32;
            }
            if self.r.f() < 0.30 {
                self.invent();
            }
        }
        if danger && self.count.is_multiple_of(2) {
            let hz = self.pitch(0) * 0.5;
            self.play(hz, 0.10, 0.005, 0.05, 0.40, Tone::Bass);
        }
        // The motif, sometimes shifted to sit on the current chord.
        if self.wait > 0 {
            self.wait -= 1;
        } else if let Some(&(d, len)) = self.motif.get(self.step) {
            let shift = if self.degree > 4 { self.degree - 7 } else { self.degree };
            let up = if self.mood == Mood::Deep || self.dimension == Dimension::Cinder { 7 } else { 14 };
            let hz = self.pitch(d + shift + up);
            let (kind, attack, gain) = match self.dimension {
                Dimension::Cinder => (Tone::Hollow, 0.028, 0.85),
                Dimension::Aether => (Tone::Glass, 0.042, 0.72),
                Dimension::Surface if self.mood == Mood::Day => (Tone::Glass, 0.006, 1.0),
                Dimension::Surface => (Tone::Hollow, 0.006, 1.0),
            };
            let g = (0.075 + self.r.f() * 0.02) * gain;
            self.play(hz, g, attack, 0.02, 2.2, kind);
            if self.r.f() < 0.22 {
                self.play(hz * 1.5, 0.022 * gain, attack.max(0.01), 0.02, 1.8, kind);
            }
            self.wait = len - 1;
            self.step += 1;
            if self.step >= self.motif.len() {
                self.step = 0;
                self.wait = 5 + self.r.below(9) as u32;
                // Remember it, mostly; change one note now and then.
                if self.r.f() < 0.45 {
                    let i = self.r.below(self.motif.len());
                    self.motif[i].0 += if self.r.f() < 0.5 { 1 } else { -1 };
                }
            }
        }
        self.count += 1;
    }

    /// Mix the next sample pair.
    pub fn next(&mut self) -> (f32, f32) {
        if self.rest > 0 {
            self.rest -= 1;
            if self.rest == 0 {
                self.bars = 9 + self.r.below(8) as i32;
                self.count = 0;
                self.beat = 0.0;
                self.root = [130.81, 146.83, 164.81, 110.0, 123.47][self.r.below(5)];
                self.invent();
            }
        } else {
            self.beat -= 1.0;
            if self.beat <= 0.0 {
                let pace = if self.mood == Mood::Danger { 0.42 } else { 1.0 };
                // Breathe a little: no two beats are quite equal.
                self.beat += self.sr * BEAT * pace * (0.97 + self.r.f() * 0.06);
                self.on_beat();
            }
        }
        let (mut l, mut r) = (0.0, 0.0);
        self.notes.retain_mut(|n| {
            let v = n.sample(&self.waves);
            l += v * n.left;
            r += v * n.right;
            n.age < n.end
        });
        (l, r)
    }
}

const ROOM_DELAYS_MS: [f32; 8] = [41.3, 47.9, 53.7, 61.1, 68.3, 74.9, 83.1, 91.7];

/// A feedback network of eight delays: a large, soft room.
pub struct Room {
    lines: [Vec<f32>; 8],
    at: [usize; 8],
    damp: [f32; 8],
    cutoff: f32,
}

impl Room {
    pub fn new(sr: f32) -> Room {
        Room { lines: ROOM_DELAYS_MS.map(|m| vec![0.0; (m * 0.001 * sr) as usize + 1]), at: [0; 8], damp: [0.0; 8], cutoff: 1.0 - 0.58_f32.powf(44_100.0 / sr) }
    }
    pub fn run(&mut self, l: f32, r: f32, decay: f32) -> (f32, f32) {
        let mut v = [0.0f32; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            let x = self.lines[i][self.at[i]];
            let y = self.damp[i] + (x - self.damp[i]) * self.cutoff;
            // Keep a long silent tail out of subnormal arithmetic.
            self.damp[i] = if y.abs() < 1e-20 { 0.0 } else { y };
            v[i] = self.damp[i];
            sum += v[i];
        }
        let sum = sum * 0.25;
        for i in 0..8 {
            // Householder mixing keeps energy constant before decay.
            let input = if i & 1 == 0 { l } else { r };
            let line = &mut self.lines[i];
            line[self.at[i]] = input * 0.5 + (v[i] - sum) * decay;
            self.at[i] += 1;
            if self.at[i] == line.len() {
                self.at[i] = 0;
            }
        }
        ((v[0] + v[2] - v[4] + v[6]) * 0.5, (v[1] + v[3] - v[5] + v[7]) * 0.5)
    }
}

/// Three independent rooms share a delay clock. Pack effects, environment
/// and score into SIMD lanes; there is no mixing between sources. The
/// fourth lane stays zero. Feedback sums retain the original tap order,
/// and each source still has exactly the same delay lengths and damping.
pub(super) struct MixerRoom {
    lines: [Vec<glam::Vec4>; 8],
    at: [usize; 8],
    damp: [glam::Vec4; 8],
    cutoff: f32,
}

impl MixerRoom {
    pub(super) fn new(sr: f32) -> Self {
        Self {
            lines: ROOM_DELAYS_MS.map(|m| vec![glam::Vec4::ZERO; (m * 0.001 * sr) as usize + 1]),
            at: [0; 8],
            damp: [glam::Vec4::ZERO; 8],
            cutoff: 1.0 - 0.58_f32.powf(44_100.0 / sr),
        }
    }

    pub(super) fn run(&mut self, l: glam::Vec4, r: glam::Vec4, decay: f32) -> (glam::Vec4, glam::Vec4) {
        use glam::Vec4;
        let mut sum = Vec4::ZERO;
        for i in 0..8 {
            let x = self.lines[i][self.at[i]];
            let y = self.damp[i] + (x - self.damp[i]) * self.cutoff;
            self.damp[i] = Vec4::select(y.abs().cmplt(Vec4::splat(1e-20)), Vec4::ZERO, y);
            sum += self.damp[i];
        }
        let sum = sum * 0.25;
        for i in 0..8 {
            let input = if i & 1 == 0 { l } else { r };
            let line = &mut self.lines[i];
            line[self.at[i]] = input * 0.5 + (self.damp[i] - sum) * decay;
            self.at[i] += 1;
            if self.at[i] == line.len() {
                self.at[i] = 0;
            }
        }
        let v = self.damp;
        ((v[0] + v[2] - v[4] + v[6]) * 0.5, (v[1] + v[3] - v[5] + v[7]) * 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_clock_rooms_match_three_independent_delay_networks_bit_for_bit() {
        use glam::Vec4;
        for sr in [8_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut reference = std::array::from_fn::<_, 3, _>(|_| Room::new(sr));
            let mut packed = MixerRoom::new(sr);
            let mut rng = Rng(5822);
            for i in 0..120_000 {
                let input = |rng: &mut Rng| if i < 30_000 || i % 3671 == 0 { rng.f() - 0.5 } else { 0.0 };
                let l = Vec4::new(input(&mut rng), input(&mut rng), input(&mut rng), 0.0);
                let r = Vec4::new(input(&mut rng), input(&mut rng), input(&mut rng), 0.0);
                let decay = 0.80 + 0.08 * rng.f();
                let (out_l, out_r) = packed.run(l, r, decay);
                for k in 0..3 {
                    let (a, b) = reference[k].run(l[k], r[k], decay);
                    assert_eq!((out_l[k].to_bits(), out_r[k].to_bits()), (a.to_bits(),b.to_bits()));
                }
                assert_eq!((out_l.w, out_r.w), (0.0,0.0));
            }
        }
    }

    #[test]
    fn long_rests_count_down_at_studio_rates() {
        let mut c = Composer::new(192_000.0, 77);
        c.rest = 120 * 192_000;
        for _ in 0..1024 {
            c.next();
        }
        assert_eq!(c.rest, 120 * 192_000 - 1024);
        c.set_mood(Mood::Danger);
        for _ in 0..96_001 {
            c.next();
        }
        assert!(!c.notes.is_empty());
    }

    #[test]
    fn plays_rests_and_stays_in_range() {
        let sr = 8000.0;
        for mood in [Mood::Day, Mood::Night, Mood::Deep, Mood::Danger] {
            let mut c = Composer::new(sr, 77);
            let mut room = Room::new(sr);
            c.set_mood(mood);
            let (mut peak, mut loud, mut quiet) = (0.0f32, 0, 0);
            for _ in 0..400 {
                let mut e = 0.0;
                for _ in 0..8000 {
                    let (l, r) = c.next();
                    let (a, b) = room.run(l, r, 0.86);
                    let (l, r) = (l + a * 0.5, r + b * 0.5);
                    peak = peak.max(l.abs()).max(r.abs());
                    e += l * l + r * r;
                }
                if e / 8000.0 > 1e-5 { loud += 1 } else { quiet += 1 }
            }
            assert!(peak.is_finite() && (0.05..0.95).contains(&peak), "{mood:?} peaks at {peak}");
            assert!(loud > 60, "{mood:?} plays only {loud}s");
            assert!(mood == Mood::Danger || quiet > 30, "{mood:?} never rests");
        }
    }
}
