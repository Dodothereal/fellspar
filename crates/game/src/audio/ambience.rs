//! Weather and distant, unlocalized sounds. All sources are continuous or
//! have their own envelopes, including when a portal crossing is reversed.
use super::Air;
use fellspar_core::worldgen::Dimension;
use std::f32::consts::TAU;

fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / 8_388_608.0 - 1.0
}

fn tone(phase: &mut f32, step: f32) -> f32 {
    *phase += step;
    if *phase >= TAU {
        *phase -= TAU;
    }
    phase.sin()
}

fn smooth(level: &mut f32, target: f32, amount: f32) {
    *level += (target - *level) * amount;
    // A weather fade can otherwise spend hours in subnormal arithmetic.
    if level.abs() < 1e-16 {
        *level = 0.0;
    }
}

/// A narrow band of wind through a hollow. The noise excites the resonance
/// afresh each frame, so the pitch never settles into a steady whistle.
struct Hollow {
    x: f32,
    y: f32,
    c: f32,
    s: f32,
    gain: f32,
}

impl Hollow {
    fn new(hz: f32, width: f32, sr: f32) -> Self {
        let r = (-TAU * width / sr).exp();
        let (s, c) = (TAU * hz / sr).sin_cos();
        Self { x: 0.0, y: 0.0, c: c * r, s: s * r, gain: (2.0 * (1.0 - r * r)).sqrt() }
    }

    fn run(&mut self, n: f32) -> f32 {
        let x = self.x * self.c - self.y * self.s + self.gain * n;
        self.y = self.y * self.c + self.x * self.s;
        self.x = x;
        x
    }
}

#[derive(Default)]
struct Bubble {
    wait: u32,
    age: f32,
    step: f32,
    phase: f32,
    pitch: f32,
    pan: f32,
}

impl Bubble {
    fn next(&mut self, sr: f32, seed: &mut u32, hiss: f32) -> (f32, f32) {
        if self.wait > 0 {
            self.wait -= 1;
            return (0.0, 0.0);
        }
        if self.age == 0.0 {
            self.pitch = (108.0 + 43.0 * noise(seed)) * TAU / sr;
            self.step = 1.0 / (sr * (0.21 + 0.10 * noise(seed)));
            self.pan = noise(seed) * 0.48;
        }
        // Gas slipping through viscous lava. Rise in pitch, break and subside.
        let t = self.age;
        let ring = tone(&mut self.phase, self.pitch * (1.0 + 1.6 * t * t));
        let env = (1.0 - t).powi(2) * (t * 12.0).min(1.0);
        let x = (0.020 * ring + 0.012 * hiss) * env;
        self.age += self.step;
        if self.age >= 1.0 {
            self.wait = ((1.85 + noise(seed) * 1.7) * sr) as u32;
            self.age = 0.0;
        }
        (x * (1.0 - self.pan), x * (1.0 + self.pan))
    }
}

pub(super) struct Ambience {
    sr: f32,
    seed: u32,
    frames: u64,
    air: Air,
    cinder: f32,
    sky: f32,
    // Slow modulation at control rate, interpolated over 64 frames.
    level: [f32; 4],
    delta: [f32; 4],
    // Wind, rain, lava and high air filters.
    wind: [f32; 3],
    rain: [f32; 2],
    phase: [f32; 3],
    rate: f32,
    hiss: f32,
    low: f32,
    rumble: Hollow,
    bubble: Bubble,
    flutes: [Hollow; 2],
}

impl Ambience {
    pub(super) fn new(sr: f32) -> Self {
        let rate = 44_100.0 / sr;
        Self {
            sr,
            seed: 0x1234_5678,
            frames: 0,
            air: Air::default(),
            cinder: 0.0,
            sky: 0.0,
            level: [0.0; 4],
            delta: [0.0; 4],
            wind: [0.0; 3],
            rain: [0.0; 2],
            phase: [0.0; 3],
            rate,
            hiss: 1.0 - 0.45_f32.powf(rate),
            low: 1.0 - 0.92_f32.powf(rate),
            rumble: Hollow::new(84.0, 39.0, sr),
            bubble: Bubble { wait: (sr * 1.35) as u32, ..Bubble::default() },
            flutes: [Hollow::new(523.3, 10.0, sr), Hollow::new(784.0, 7.0, sr)],
        }
    }

    fn modulate(&mut self) {
        // Accumulating seconds in a single f32 used to freeze the breeze and
        // turn the cricket oscillator into a DC offset on long expeditions.
        let t = self.frames as f64 / self.sr as f64;
        let gust = 0.55 + 0.30 * (t * 0.31).sin() + 0.15 * (t * 0.83 + 1.0).sin();
        let cricket = (t * 2.1).sin().max(0.0) * (0.5 + 0.5 * (t * 34.0).sin());
        let swell = 0.7 + 0.3 * (t * 0.17).sin();
        let drift = 0.5 + 0.5 * (t * 0.43 + (t * 0.087).sin()).sin();
        let targets = [gust, cricket, swell, drift];
        for (i, target) in targets.into_iter().enumerate() {
            self.delta[i] = (target as f32 - self.level[i]) / 64.0;
        }
    }

    pub(super) fn cave(&self) -> f32 {
        self.air.cave
    }

    pub(super) fn under(&self) -> f32 {
        self.air.under
    }

    pub(super) fn next(&mut self, target: &Air, dimension: Dimension) -> (f32, f32) {
        if self.frames & 63 == 0 {
            self.modulate();
        }
        self.frames += 1;
        for (v, d) in self.level.iter_mut().zip(self.delta) {
            *v += d;
        }
        let [gust, cricket, swell, drift] = self.level;
        let ease = 1.0 / (0.7 * self.sr);
        let air = &mut self.air;
        smooth(&mut air.wind, target.wind, ease);
        smooth(&mut air.rain, target.rain, ease);
        smooth(&mut air.cave, target.cave, ease);
        smooth(&mut air.under, target.under, ease * 6.0);
        smooth(&mut air.crickets, target.crickets, ease);

        let fade = 1.0 / (1.8 * self.sr);
        self.cinder = if dimension == Dimension::Cinder { (self.cinder + fade).min(1.0) } else { (self.cinder - fade).max(0.0) };
        self.sky = if dimension == Dimension::Aether { (self.sky + fade).min(1.0) } else { (self.sky - fade).max(0.0) };
        let surface = (1.0 - self.cinder - self.sky).max(0.0);

        let n = noise(&mut self.seed);
        let side = noise(&mut self.seed);
        let cut = (0.012 + 0.030 * gust * air.wind) * self.rate;
        self.wind[0] += (n - self.wind[0]) * cut;
        self.wind[1] += (self.wind[0] - self.wind[1]) * cut;
        self.wind[2] += (side - self.wind[2]) * self.low;
        // Wind at island height catches the high hollows. Leave the low
        // gusts to the Surface and the volcanic valleys.
        let breeze = self.wind[1] * air.wind * gust * (1.5 - self.cinder - 1.36 * self.sky);
        self.rain[0] += (n - self.rain[0]) * self.hiss;
        self.rain[1] += (self.rain[0] - self.rain[1]) * self.low;
        let hiss = self.rain[0] - self.rain[1];
        let drops = (hiss * 0.10 + self.rain[1] * 0.22) * air.rain * (1.0 - self.cinder);
        let chirp =
            if air.crickets * surface > 0.0001 { tone(&mut self.phase[0], (26_300.0 / self.sr).min(2.7)) * cricket * air.crickets * surface * 0.010 } else { 0.0 };
        let drone = if air.cave > 0.0001 {
            let a = tone(&mut self.phase[1], TAU * 41.2 / self.sr);
            let b = tone(&mut self.phase[2], TAU * 61.9 / self.sr);
            (a + 0.6 * b) * air.cave * 0.018 * swell
        } else {
            0.0
        };
        let mut l = breeze + drops + chirp + drone;
        let mut r = breeze * 0.86 + drops * 0.94 + chirp * 0.6 + drone;

        if self.cinder > 0.0 {
            let bed = self.rumble.run(n) * (0.010 + 0.009 * swell) + 0.006 * hiss;
            let (a, b) = self.bubble.next(self.sr, &mut self.seed, hiss);
            let steam = self.wind[2] * (0.018 + 0.018 * drift);
            l += self.cinder * (bed + steam + a);
            r += self.cinder * (bed - steam * 0.45 + b);
        }
        if self.sky > 0.0 {
            let a = self.flutes[0].run(n) * (0.002 + 0.006 * drift);
            let b = self.flutes[1].run(side) * (0.007 - 0.006 * drift);
            let lift = self.sky * (1.0 - air.cave * 0.70) * (0.55 + 0.45 * gust) * (1.0 + 0.62 * air.wind);
            let airiness = 0.014 * air.wind * hiss;
            l += lift * (a + 0.32 * b + 0.070 * self.rain[1] + 0.025 * self.wind[2] + airiness);
            r += lift * (b + 0.32 * a + 0.040 * self.rain[1] - 0.062 * self.wind[2] + airiness);
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insects_still_pulse_after_a_long_expedition() {
        let mut a = Ambience::new(96_000.0);
        a.frames = 96_000 * 60 * 60 * 48;
        let air = Air { crickets: 1.0, ..Air::default() };
        a.air = air;
        let (mut loud, mut silent) = (0, 0);
        for _ in 0..96_000 * 4 {
            let (l, _) = a.next(&air, Dimension::Surface);
            loud += (l.abs() > 0.005) as u32;
            silent += (l.abs() < 0.00001) as u32;
        }
        assert!(loud > 5000 && silent > 96_000);
    }
}
