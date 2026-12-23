//! The Fell's own music, composed as you play.
//!
//! A slow bed of chords drifts through a mode chosen by where you are. Over it
//! a small motif is invented, repeated, varied and forgotten. Every piece ends
//! and leaves a stretch of quiet before the next one begins.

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

/// One sounding note.
#[derive(Clone, Copy)]
struct Note {
    hz: f32,
    phase: [f32; 3],
    age: f32,
    /// Seconds to swell, hold and fade.
    attack: f32,
    hold: f32,
    release: f32,
    gain: f32,
    pan: f32,
    kind: u8,
}

pub struct Composer {
    sr: f32,
    r: Rng,
    mood: Mood,
    root: f32,
    notes: Vec<Note>,
    /// Seconds until the next beat.
    beat: f32,
    count: u32,
    /// Bars left in this piece; when zero, rest.
    bars: i32,
    rest: f32,
    degree: i32,
    motif: Vec<(i32, u32)>,
    step: usize,
    wait: u32,
}

const BEAT: f32 = 1.12;

impl Composer {
    pub fn new(sr: f32, seed: u32) -> Composer {
        Composer { sr, r: Rng(seed | 1), mood: Mood::Day, root: 146.83, notes: Vec::with_capacity(64), beat: 0.0, count: 0, bars: 0, rest: 5.0, degree: 0, motif: Vec::new(), step: 0, wait: 0 }
    }

    pub fn set_mood(&mut self, m: Mood) {
        if m != self.mood {
            self.mood = m;
            // Danger does not wait for the silence to finish.
            if m == Mood::Danger {
                self.rest = self.rest.min(0.5);
            }
        }
    }

    fn pitch(&self, degree: i32) -> f32 {
        let m = mode(self.mood);
        let oct = degree.div_euclid(7);
        let semi = m[degree.rem_euclid(7) as usize] + oct * 12;
        self.root * 2f32.powf(semi as f32 / 12.0)
    }

    fn play(&mut self, hz: f32, gain: f32, attack: f32, hold: f32, release: f32, kind: u8) {
        if self.notes.len() < 48 {
            let pan = self.r.f() * 1.2 - 0.6;
            let phase = [self.r.f(), self.r.f(), self.r.f()];
            self.notes.push(Note { hz, phase, age: 0.0, attack, hold, release, gain, pan, kind });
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
        if self.count % 8 == 0 {
            // New chord: wander by thirds and fourths, come home often.
            self.degree = if self.count == 0 || self.r.f() < 0.28 { 0 } else { (self.degree + [2, 3, 4, 5][self.r.below(4)]).rem_euclid(7) };
            let g = if self.mood == Mood::Deep { 0.050 } else { 0.042 };
            let len = BEAT * 8.0;
            for (i, k) in [0, 2, 4, 6].iter().enumerate() {
                if i == 3 && self.r.f() < 0.4 {
                    continue;
                }
                let lift = if i == 1 && self.r.f() < 0.5 { 7 } else { 0 };
                let hz = self.pitch(self.degree + k + lift);
                self.play(hz, g, len * 0.35, len * 0.45, len * 0.55, 0);
            }
            let low = self.pitch(self.degree) * 0.5;
            self.play(low, 0.075, 1.5, len * 0.6, 3.0, 1);
            self.bars -= 1;
            if self.bars == 0 {
                self.rest = if danger { 4.0 } else { 45.0 + self.r.f() * 80.0 };
            }
            if self.r.f() < 0.30 {
                self.invent();
            }
        }
        if danger && self.count % 2 == 0 {
            let hz = self.pitch(0) * 0.5;
            self.play(hz, 0.10, 0.005, 0.05, 0.40, 1);
        }
        // The motif, sometimes shifted to sit on the current chord.
        if self.wait > 0 {
            self.wait -= 1;
        } else if let Some(&(d, len)) = self.motif.get(self.step) {
            let shift = if self.degree > 4 { self.degree - 7 } else { self.degree };
            let up = if self.mood == Mood::Deep { 7 } else { 14 };
            let hz = self.pitch(d + shift + up);
            let kind = if matches!(self.mood, Mood::Day) { 2 } else { 3 };
            let g = 0.075 + self.r.f() * 0.02;
            self.play(hz, g, 0.006, 0.02, 2.2, kind);
            if self.r.f() < 0.22 {
                self.play(hz * 1.5, 0.022, 0.01, 0.02, 1.8, kind);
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
        let dt = 1.0 / self.sr;
        if self.rest > 0.0 {
            self.rest -= dt;
            if self.rest <= 0.0 {
                self.bars = 9 + self.r.below(8) as i32;
                self.count = 0;
                self.beat = 0.0;
                self.root = [130.81, 146.83, 164.81, 110.0, 123.47][self.r.below(5)];
                self.invent();
            }
        } else {
            self.beat -= dt;
            if self.beat <= 0.0 {
                let pace = if self.mood == Mood::Danger { 0.42 } else { 1.0 };
                // Breathe a little: no two beats are quite equal.
                self.beat += BEAT * pace * (0.97 + self.r.f() * 0.06);
                self.on_beat();
            }
        }
        let (mut l, mut r) = (0.0, 0.0);
        for n in &mut self.notes {
            n.age += dt;
            let e = if n.age < n.attack {
                let k = n.age / n.attack;
                k * k * (3.0 - 2.0 * k)
            } else if n.age < n.attack + n.hold {
                1.0
            } else {
                let k = (n.age - n.attack - n.hold) / n.release;
                if n.kind >= 2 { (-k * 4.6).exp() } else { (1.0 - k).max(0.0).powi(2) }
            };
            let s = match n.kind {
                // Pad: three slightly detuned soft voices
                0 => {
                    let mut s = 0.0;
                    for (i, p) in n.phase.iter_mut().enumerate() {
                        *p = (*p + n.hz * (1.0 + (i as f32 - 1.0) * 0.0028) * dt).fract();
                        let x = (*p * TAU).sin();
                        s += x + 0.22 * (*p * TAU * 2.0).sin() + 0.08 * (*p * TAU * 3.0).sin();
                    }
                    s * 0.33
                }
                1 => {
                    n.phase[0] = (n.phase[0] + n.hz * dt).fract();
                    (n.phase[0] * TAU).sin() + 0.18 * (n.phase[0] * TAU * 2.0).sin()
                }
                // Plucked glass
                2 => {
                    n.phase[0] = (n.phase[0] + n.hz * dt).fract();
                    n.phase[1] = (n.phase[1] + n.hz * 2.756 * dt).fract();
                    (n.phase[0] * TAU).sin() + 0.30 * (-n.age * 9.0).exp() * (n.phase[1] * TAU).sin()
                }
                // Breath on a hollow stone
                _ => {
                    n.phase[0] = (n.phase[0] + n.hz * (1.0 + 0.003 * (n.age * 30.0).sin()) * dt).fract();
                    let p = n.phase[0];
                    (p * TAU).sin() * 0.8 + 0.25 * (p * TAU * 3.0).sin() * (-n.age * 3.0).exp()
                }
            };
            let v = s * e * n.gain;
            l += v * (0.5 - n.pan * 0.5).sqrt();
            r += v * (0.5 + n.pan * 0.5).sqrt();
        }
        self.notes.retain(|n| n.age < n.attack + n.hold + n.release);
        (l, r)
    }
}

/// A feedback network of eight delays: a large, soft room.
pub struct Room {
    lines: [Vec<f32>; 8],
    at: [usize; 8],
    damp: [f32; 8],
}

impl Room {
    pub fn new(sr: f32) -> Room {
        let ms = [41.3, 47.9, 53.7, 61.1, 68.3, 74.9, 83.1, 91.7];
        Room { lines: ms.map(|m| vec![0.0; (m * 0.001 * sr) as usize + 1]), at: [0; 8], damp: [0.0; 8] }
    }
    pub fn run(&mut self, l: f32, r: f32, decay: f32) -> (f32, f32) {
        let mut v = [0.0f32; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            let x = self.lines[i][self.at[i]];
            self.damp[i] += (x - self.damp[i]) * 0.42;
            v[i] = self.damp[i];
            sum += v[i];
        }
        let sum = sum * 0.25;
        for i in 0..8 {
            // Householder mixing keeps energy constant before decay.
            let input = if i & 1 == 0 { l } else { r };
            let line = &mut self.lines[i];
            line[self.at[i]] = input * 0.5 + (v[i] - sum) * decay;
            self.at[i] = (self.at[i] + 1) % line.len();
        }
        ((v[0] + v[2] - v[4] + v[6]) * 0.5, (v[1] + v[3] - v[5] + v[7]) * 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
