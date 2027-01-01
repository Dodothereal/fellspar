//! Weather and distant, unlocalized sounds. All sources are continuous or
//! have their own envelopes, including when a portal crossing is reversed.
mod layer;

use super::{Air, smooth};
use fellspar_core::worldgen::Dimension;
use layer::Layer;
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
    submerged: Layer,
    shore: Layer,
    forest: Layer,
    rainfall: Layer,
    gusts: Layer,
    night: Layer,
    cavern: Layer,
    cinders: Layer,
    aerie: Layer,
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
            submerged: Layer::load("submerged", sr, 17),
            shore: Layer::load("drift", sr, 931),
            forest: Layer::load("canopy", sr, 3061),
            rainfall: Layer::load("rain", sr, 741),
            gusts: Layer::load("wind", sr, 5333),
            night: Layer::load("night", sr, 6473),
            cavern: Layer::load("cave", sr, 2179),
            cinders: Layer::load("cinders", sr, 8741),
            aerie: Layer::load("aerie", sr, 509),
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
        smooth(&mut air.shore, target.shore, ease);
        smooth(&mut air.forest, target.forest, ease * 0.65);
        smooth(&mut air.cave, target.cave, ease);
        smooth(&mut air.under, target.under, ease * 6.0);
        smooth(&mut air.crickets, target.crickets, ease);

        let fade = 1.0 / (1.8 * self.sr);
        self.cinder = if dimension == Dimension::Cinder { (self.cinder + fade).min(1.0) } else { (self.cinder - fade).max(0.0) };
        self.sky = if dimension == Dimension::Aether { (self.sky + fade).min(1.0) } else { (self.sky - fade).max(0.0) };
        let surface = (1.0 - self.cinder - self.sky).max(0.0);
        // The mixer filters the entire scene underwater. Also let the current
        // replace distant outdoor sounds, keeping just a hint of rain overhead.
        let above = 1.0 - air.under;
        let open = surface * above * (1.0 - air.cave);
        let rain = air.rain * (1.0 - air.under * 0.82);
        let insects = open * air.crickets * (1.0 - air.rain);

        let n = noise(&mut self.seed);
        let side = noise(&mut self.seed);
        let cut = (0.012 + 0.030 * gust * air.wind) * self.rate;
        self.wind[0] += (n - self.wind[0]) * cut;
        self.wind[1] += (self.wind[0] - self.wind[1]) * cut;
        self.wind[2] += (side - self.wind[2]) * self.low;
        // Wind at island height catches the high hollows. Leave the low
        // gusts to the Surface and the volcanic valleys.
        let wind_gain = if self.gusts.available() { 0.35 } else { 1.5 };
        let breeze = self.wind[1] * air.wind * gust * (wind_gain * open + 0.5 * self.cinder + 0.14 * self.sky);
        self.rain[0] += (n - self.rain[0]) * self.hiss;
        self.rain[1] += (self.rain[0] - self.rain[1]) * self.low;
        let hiss = self.rain[0] - self.rain[1];
        let rain_gain = if self.rainfall.available() { 0.14 } else { 1.0 };
        let drops = (hiss * 0.10 + self.rain[1] * 0.22) * rain * (rain_gain * surface + self.sky);
        let chirp = if !self.night.available() && insects > 0.0001 {
            tone(&mut self.phase[0], (26_300.0 / self.sr).min(2.7)) * cricket * insects * 0.010
        } else {
            0.0
        };
        let drone = if air.cave > 0.0001 {
            let a = tone(&mut self.phase[1], TAU * 41.2 / self.sr);
            let b = tone(&mut self.phase[2], TAU * 61.9 / self.sr);
            let depth = if self.cavern.available() { 1.0 - surface * 0.55 } else { 1.0 };
            (a + 0.6 * b) * air.cave * 0.018 * swell * depth
        } else {
            0.0
        };
        let mut l = breeze + drops + chirp + drone;
        let mut r = breeze * 0.86 + drops * 0.94 + chirp * 0.6 + drone;

        let shore = air.shore * open;
        let leaves = air.forest * open; // the forest probe already accounts for night and storms
        let water = air.under * surface;
        self.shore.mix(shore * (0.125 + 0.040 * drift), &mut l, &mut r);
        self.forest.mix(leaves * (0.070 + 0.035 * gust), &mut l, &mut r);
        self.submerged.mix(water * (0.21 + 0.045 * swell), &mut l, &mut r);
        self.gusts.mix(air.wind * open * (0.11 + 0.14 * gust), &mut l, &mut r);
        self.rainfall.mix(rain * surface * 0.19, &mut l, &mut r);
        self.night.mix(insects * (0.048 + 0.018 * drift), &mut l, &mut r);
        self.cavern.mix(air.cave * surface * above * 0.115, &mut l, &mut r);

        // Keep the new environments audible in builds with incomplete banks.
        let wash = if self.shore.available() { 0.0 } else { shore * (0.035 + 0.070 * drift) };
        let rustle = if self.forest.available() { 0.0 } else { leaves * (0.012 + 0.032 * gust) };
        let current = if self.submerged.available() { 0.0 } else { water * (0.19 + 0.16 * swell) };
        l += self.wind[1] * current + self.rain[1] * wash + self.wind[2] * rustle;
        r += self.wind[1] * current + self.wind[2] * wash + self.rain[1] * rustle;

        if self.cinder > 0.0 {
            self.cinders.mix(self.cinder * (0.067 + 0.034 * swell) * above, &mut l, &mut r);
            let bed = self.rumble.run(n) * (0.007 + 0.006 * swell) + 0.002 * hiss;
            let (a, b) = self.bubble.next(self.sr, &mut self.seed, hiss);
            let steam = self.wind[2] * (0.018 + 0.018 * drift);
            l += self.cinder * (bed + steam + a);
            r += self.cinder * (bed - steam * 0.45 + b);
        }
        if self.sky > 0.0 {
            let a = self.flutes[0].run(n) * (0.002 + 0.006 * drift);
            let b = self.flutes[1].run(side) * (0.007 - 0.006 * drift);
            let lift = self.sky * (1.0 - air.cave * 0.70) * (0.55 + 0.45 * gust) * (1.0 + 0.62 * air.wind);
            self.aerie.mix(lift * 0.095 * above, &mut l, &mut r);
            let airiness = 0.004 * air.wind * hiss;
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
    fn recorded_environments_have_width_and_leave_room_for_the_score() {
        let mut a = Ambience::new(48_000.0);
        let quiet = Air::default();
        assert!(a.cinders.available() && a.aerie.available());
        for (name, available, air) in [
            ("submerged", a.submerged.available(), Air { under: 1.0, ..quiet }),
            ("drift", a.shore.available(), Air { shore: 1.0, ..quiet }),
            ("canopy", a.forest.available(), Air { forest: 1.0, ..quiet }),
            ("rain", a.rainfall.available(), Air { rain: 1.0, ..quiet }),
            ("wind", a.gusts.available(), Air { wind: 1.0, ..quiet }),
            ("night", a.night.available(), Air { crickets: 1.0, ..quiet }),
            ("cave", a.cavern.available(), Air { cave: 1.0, ..quiet }),
            ("cinders", a.cinders.available(), quiet),
            ("aerie", a.aerie.available(), quiet),
        ] {
            let dimension = match name {
                "cinders" => Dimension::Cinder,
                "aerie" => Dimension::Aether,
                _ => Dimension::Surface,
            };
            if !available {
                continue;
            }
            a.air = air;
            let (mut center, mut side, mut peak) = (0.0, 0.0, 0.0_f32);
            let frames = 48_000 * 24;
            for _ in 0..frames {
                let (l, r) = a.next(&air, dimension);
                center += ((l + r) * 0.5).powi(2);
                side += ((l - r) * 0.5).powi(2);
                peak = peak.max(l.abs()).max(r.abs());
            }
            let rms = (center / frames as f32).sqrt();
            eprintln!("{name}: RMS {rms:.4}, peak {peak:.4}, side power {:.3}", side / center);
            assert!((0.002..0.04).contains(&rms) && peak < 0.28, "{name}");
            assert!(side > center * 0.005, "{name}");
        }
    }

    #[test]
    fn dives_and_reversed_portals_fade_out_surface_layers() {
        let mut a = Ambience::new(8_000.0);
        let mut reference = Ambience::new(8_000.0);
        let shore = Air { shore: 0.9, forest: 0.5, ..Air::default() };
        let dive = Air { under: 1.0, ..shore };
        for (air, realm, frames) in [
            (shore, Dimension::Surface, 16_000),
            (dive, Dimension::Surface, 6_000),
            (shore, Dimension::Cinder, 5_000),
            (shore, Dimension::Surface, 2_000),
            (dive, Dimension::Aether, 24_000),
            (shore, Dimension::Cinder, 24_000),
        ] {
            let mut energy = 0.0;
            for i in 0..frames {
                let (l, r) = a.next(&air, realm);
                // Keep immersion identical. Only the shore and forest probes
                // should become irrelevant on the far side of the portal.
                let (x, y) = reference.next(&Air { under: air.under, ..Air::default() }, realm);
                if i < 4_000 {
                    energy += (l - x).powi(2) + (r - y).powi(2);
                }
                if i >= 16_000 {
                    assert_eq!((l, r), (x, y));
                }
            }
            if realm == Dimension::Surface {
                assert!(energy > 0.001);
            }
        }
    }

    #[test]
    fn insects_still_pulse_after_a_long_expedition() {
        let mut a = Ambience::new(96_000.0);
        a.night = Layer::default(); // Exercise the oscillator even with recordings installed.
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
