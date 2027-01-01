//! A continuous, phase-coherent motor on the Effects bus. A single atomic
//! word publishes the vehicle, power and tyre slip to the audio callback.

use super::smooth;
use fellspar_core::vehicle::Vehicle;
use std::f32::consts::TAU;

pub(super) fn settings(v: &Vehicle) -> u32 {
    let slip = ((v.slip() - 1.8) / 5.0).clamp(0.0, 1.0);
    let load = v.power;
    let rpm = if v.kind.aircraft() {
        load
    } else {
        // Each upshift drops the pitch while road speed keeps rising.
        let speed = v.forward_speed().abs() / v.kind.top_speed();
        let gear = (speed * 4.0).floor().min(3.0);
        let revs = (speed * 4.0 - gear) * 0.38 + gear * 0.15;
        revs * 0.76 + load * 0.24
    };
    (1 + v.kind as u32) | ((rpm.clamp(0.0, 1.0) * 255.0) as u32) << 8 | ((slip * 255.0) as u32) << 16 | ((load * 255.0) as u32) << 24
}

#[derive(Default)]
pub(super) struct Motor {
    kind: u32,
    level: f32,
    rpm: f32,
    power: f32,
    skid: f32,
    phase: f32,
    overtone: f32,
    random: u32,
    rumble: f32,
    air: f32,
}

impl Motor {
    pub(super) fn mix(&mut self, frames: &mut [[f32; 2]], sr: f32, settings: u32) {
        let kind = settings & 255;
        if kind == 0 && self.level == 0.0 {
            return;
        }
        let take = |shift: u32| ((settings >> shift) & 255) as f32 / 255.0;
        let dt = sr.recip();
        for f in frames {
            if self.level == 0.0 {
                self.kind = kind;
            }
            let running = kind != 0 && self.kind == kind;
            self.level = if running { (self.level + dt * 9.0).min(1.0) } else { (self.level - dt * 16.0).max(0.0) };
            smooth(&mut self.rpm, take(8), dt * 14.0);
            smooth(&mut self.skid, take(16), dt * 19.0);
            smooth(&mut self.power, take(24), dt * 10.0);
            let k = self.rpm;
            let load = self.power;
            let (hz, high) = match self.kind {
                1 => (38.0 + 124.0 * k, 87.0 + 230.0 * k),
                2 => (28.0 + 71.0 * k, 58.0 + 145.0 * k),
                3 => (48.0 + 76.0 * k, 340.0 + 845.0 * k),
                _ => (4.0 * 36.0 * k / TAU, 78.0 + 186.0 * k),
            };
            self.phase = (self.phase + hz * dt).fract();
            self.overtone = (self.overtone + high * dt).fract();
            self.random = self.random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (self.random as i32 as f32) / 2_147_483_648.0;
            smooth(&mut self.rumble, noise, 1050.0 * dt);
            smooth(&mut self.air, noise, (9600.0 * dt).min(1.0));
            let ph = self.phase * TAU;
            let h = (self.overtone * TAU).sin();
            let tone = match self.kind {
                1 | 2 => {
                    let chambers = ph.sin() + 0.36 * (2.0 * ph).sin() + 0.17 * (4.0 * ph).sin();
                    (chambers + h * 0.23 + self.rumble * 1.55) * (0.034 + load * 0.045) + self.skid * (noise * 0.047 + self.air * 0.11)
                }
                3 => {
                    let thrust = self.rumble * 0.76 + self.air * 0.22 + ph.sin() * 0.071 + h * 0.042;
                    thrust * (0.24 + load * 0.68)
                }
                _ => {
                    let blade = (0.5 + 0.5 * ph.cos()).powi(5);
                    let pulse = (h * 0.08 + self.rumble * 0.88 + self.air * 0.15) * (0.24 + blade);
                    (pulse + (4.0 * ph).sin() * 0.068) * load
                }
            };
            f[0] += tone * self.level;
            f[1] += (tone + (self.air - self.rumble) * 0.017 * load) * self.level;
        }
    }
}

#[test]
fn continuous_motors_crossfade_and_stop_at_every_output_rate() {
    for rate in [8000, 44100, 48000, 96000] {
        let mut engine = Motor::default();
        for kind in 1..=4 {
            let mut out = vec![[0.0; 2]; rate / 3];
            engine.mix(&mut out, rate as f32, 0xD000_C000 | kind);
            assert!(out.iter().flatten().all(|v| v.is_finite() && v.abs() < 1.0));
            assert!(out.iter().flatten().any(|v| v.abs() > 0.03));
        }
        let mut silence = vec![[0.0; 2]; rate / 4];
        engine.mix(&mut silence, rate as f32, 0);
        assert!(silence[rate / 8..].iter().flatten().all(|&v| v == 0.0));
    }
}
