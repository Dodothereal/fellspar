//! A continuous sampled engine on the Effects bus. One phase per stem, even
//! during a gear change. The callback never decodes, locks or allocates.
mod actions;
mod drive;
pub(super) mod score;

use super::{Audio, Cue, foley::fleet};
pub use actions::VehicleSound;
use drive::Drive;
use fellspar_core::vehicle::VehicleKind;
use std::sync::OnceLock;

const RATE: f32 = 32000.0;
const N: usize = 16;

// Closely miked engines stay centred. The mechanical and road layers sit
// a little to either side. The negative and positive pans sum in mono.
const STEMS: [(&str, f32); N] = [
    ("roadster-idle", -0.035),
    ("roadster-mid", 0.045),
    ("roadster-high", -0.04),
    ("rover-idle", -0.035),
    ("rover-load", 0.045),
    ("rover-high", -0.04),
    ("falcon-idle", -0.12),
    ("falcon-thrust", 0.12),
    ("falcon-burner", -0.04),
    ("kestrel-rotor", -0.08),
    ("kestrel-turbine", 0.19),
    ("downwash", -0.18),
    ("rubber", -0.21),
    ("gravel", 0.12),
    ("skid", 0.16),
    ("wind", -0.12),
];

#[derive(Default, Clone, Copy)]
struct Target {
    level: f32,
    pitch: f32,
}

fn mix_targets(s: Drive) -> [Target; N] {
    use VehicleKind::*;
    let mut layers = [Target::default(); N];
    let mut set = |index: usize, level: f32, pitch: f32| {
        layers[index] = Target { level, pitch };
    };
    let k = s.revs;
    let load = s.power;
    let speed = s.speed;
    let boost = if s.boost { 1.0 } else { 0.0 };
    match s.kind {
        Roadster | Rover => {
            // Tune each bed to the same firing frequency through the overlap.
            // These are the measured low harmonics of the three recordings.
            let (base, hz, bands) = if s.kind == Roadster {
                (0, 76.0 + 181.0 * k, [83.0, 134.0, 204.0])
            } else {
                (3, 42.0 + 111.0 * k, [44.0, 69.0, 137.0])
            };
            let high = ((k - 0.33) / 0.40).clamp(0.0, 1.0);
            let idle = (1.0 - k / 0.38).clamp(0.0, 1.0);
            let body = (1.0 - idle - high).max(0.0);
            let gain = 0.29 + load * 0.20 + boost * 0.045 + 0.075 * k;
            for (i, weight) in [idle, body, high].into_iter().enumerate() {
                set(base + i, weight.sqrt() * gain, (hz / bands[i]).clamp(0.65, 1.72));
            }
            let road = speed.sqrt() * s.contact;
            set(12, road * (0.25 - s.loose * 0.18), 0.72 + speed * 0.63);
            set(13, road * s.loose * (0.32 + s.slide * 0.22), 0.71 + speed * 0.49);
            set(14, s.slide * s.contact * (0.37 - 0.29 * s.loose), 0.80 + speed * 0.29);
            set(15, 0.17 * speed * speed, 0.78 + speed * 0.34);
        }
        Falcon => {
            // Keep the compressor audible through the roar of hot exhaust.
            set(6, 0.22 + 0.058 * k, 0.76 + 0.52 * k);
            set(7, 0.375 * k.sqrt(), 0.78 + 0.28 * k);
            set(8, (0.16 * k + boost * 0.32) * k, 0.83 + k * 0.15);
            set(12, 0.23 * speed * s.contact, 0.80 + speed);
            set(15, 0.295 * speed, 0.73 + 0.37 * speed);
        }
        Kestrel => {
            // Rotor speed, engine whine and ground effect are independent.
            // A raised collective adds blade slap even in a stationary climb.
            set(9, 0.56 * k.sqrt(), 0.42 + k * 0.80);
            set(10, 0.07 + 0.23 * k, 0.69 + k * 0.44);
            set(11, s.contact * 0.30 * k, 0.72 + k * 0.31);
            set(15, 0.23 * speed, 0.87 + speed * 0.28);
        }
    }
    layers
}

#[derive(Default, Clone, Copy)]
struct Cursor {
    phase: f64,
    level: f32,
    pitch: f32,
}

impl Cursor {
    fn play(&mut self, data: &[f32], target: Target, pan: f32, out: &mut [[f32; 2]], dt: f32, stop: bool) {
        if self.level == 0.0 {
            if target.level == 0.0 {
                return;
            }
            self.pitch = target.pitch;
        }
        let rate = RATE * dt;
        let slew = (if stop {
            108.0
        } else if target.level > self.level {
            21.0
        } else {
            14.0
        }) * dt;
        let gliss = 22.0 * dt;
        let len = data.len();
        for f in out {
            self.level += (target.level - self.level) * slew;
            if target.level == 0.0 && self.level < 0.00001 {
                self.level = 0.0;
                break;
            }
            if target.level > 0.0 {
                self.pitch += (target.pitch - self.pitch) * gliss;
            }
            let i = self.phase as usize;
            let t = (self.phase - i as f64) as f32;
            let next = if i + 1 == len { 0 } else { i + 1 };
            let x = (data[i] + (data[next] - data[i]) * t) * self.level;
            f[0] += x * (1.0 - pan);
            f[1] += x * (1.0 + pan);
            self.phase += (self.pitch * rate) as f64;
            if self.phase >= len as f64 {
                self.phase -= len as f64;
            }
        }
    }
}

pub(super) struct Motor {
    tracks: &'static [Box<[f32]>; N],
    cursors: [Cursor; N],
    cabin: f32,
    filter: [f32; 2],
}

impl Default for Motor {
    fn default() -> Self {
        static LOOPS: OnceLock<[Box<[f32]>; N]> = OnceLock::new();
        // Initialize before opening the CPAL stream. Every Mixer can then
        // read these immutable 32 kHz buffers, including offscreen playback.
        let tracks = LOOPS.get_or_init(|| {
            STEMS.map(|(key, _)| {
                assert_eq!(fleet::count(key), 1);
                fleet::samples(key, 0, RATE)
                    .expect("checked motor recording")
                    .into_boxed_slice()
            })
        });
        Self {
            tracks,
            cursors: [Cursor::default(); N],
            cabin: 0.0,
            filter: [0.0; 2],
        }
    }
}

impl Motor {
    pub(super) fn mix(&mut self, frames: &mut [[f32; 2]], sr: f32, bits: u64) {
        let drive = Drive::unpack(bits);
        if drive.is_none() && self.cursors.iter().all(|c| c.level == 0.0) {
            return;
        }
        let targets = drive.map_or_else(|| [Target::default(); N], mix_targets);
        let inside = drive.is_some_and(|s| s.inside) as u8 as f32;
        let dt = 1.0 / sr;
        let lowpass = 1.0 - (-std::f32::consts::TAU * 2200.0 * dt).exp();
        for block in frames.chunks_mut(super::BLOCK) {
            let mut work = [[0.0; 2]; super::BLOCK];
            let work = &mut work[..block.len()];
            for (i, cursor) in self.cursors.iter_mut().enumerate() {
                cursor.play(&self.tracks[i], targets[i], STEMS[i].1, work, dt, drive.is_none());
            }
            // Only the engine is muffled from the cockpit. Weapons, UI,
            // dialogue-free warning sounds and the score retain their clarity.
            for (frame, x) in block.iter_mut().zip(work) {
                super::smooth(&mut self.cabin, inside, dt * 30.0);
                for ear in 0..2 {
                    super::smooth(&mut self.filter[ear], x[ear], lowpass);
                    frame[ear] += x[ear] + self.cabin * (0.75 * self.filter[ear] - x[ear]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
