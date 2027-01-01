//! Capture motion, load and the material at the wheels on the game thread.
//! A single atomic snapshot crosses to the mixer. No world access from the callback.
use super::{Audio, Cue, VehicleKind, VehicleSound};
use fellspar_core::{
    block::{Sound, reg},
    physics::solid_ray,
    sim::Sim,
    vehicle::Vehicle,
};
use glam::DVec3;
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, Debug)]
pub(super) struct Drive {
    pub kind: VehicleKind,
    pub gear: u8,
    pub boost: bool,
    pub inside: bool,
    pub revs: f32,
    pub power: f32,
    pub speed: f32,
    pub slide: f32,
    pub contact: f32,
    pub loose: f32,
}

impl Drive {
    fn observe(sim: &Sim, v: &Vehicle, inside: bool, throttle: f64, old: Option<Self>) -> Self {
        let kind = v.kind;
        let forward = (v.forward_speed().abs() / kind.top_speed()) as f32;
        let speed = (v.vel.with_y(0.0).length() / kind.top_speed()) as f32;
        let previous = old.filter(|s| s.kind == kind);
        let gear = if kind.aircraft() {
            0
        } else {
            gear(forward, previous.map_or(0, |s| s.gear))
        };
        let boost = v.boost && !v.brake;
        let power = v.power as f32;
        let (revs, power) = if kind.aircraft() {
            (power, power)
        } else {
            // Each shift starts partway up the following gear. Let the
            // engine overrun with the accelerator released.
            let gas = if v.brake { 0.0 } else { throttle.abs() as f32 };
            let start = [0.0, 0.43, 0.50, 0.55][gear as usize];
            let t = (forward * 4.0 - gear as f32).clamp(0.0, 1.0);
            let peak = if gear < 3 {
                0.80
            } else {
                0.85 + (forward - 1.0).clamp(0.0, 0.35) * 0.25
            };
            let rpm = start + t * (peak - start) + gas * 0.084;
            (rpm.min(1.0), (0.32 * power + 0.68 * gas).min(1.0))
        };
        let slide = if v.grounded && !kind.aircraft() {
            let skid = ((v.slip() - 1.6) / 5.2).clamp(0.0, 1.0);
            let brake = if v.brake {
                ((v.forward_speed().abs() - 3.5) / 10.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            skid.max(brake) as f32
        } else {
            0.0
        };
        let contact = if v.grounded {
            1.0
        } else if kind == VehicleKind::Kestrel {
            // Rotor wash swells on approach and fades as the ground recedes.
            solid_ray(&sim.world, v.at.pos, DVec3::NEG_Y, 7.0)
                .map_or(0.0, |hit| (1.0 - hit.distance as f32 / 7.0).clamp(0.0, 1.0))
        } else {
            0.0
        };
        let loose = if v.grounded && !kind.aircraft() {
            let wheel = (v.at.pos - DVec3::Y * 0.07).floor().as_ivec3();
            match reg().def(sim.world.get(wheel.x, wheel.y, wheel.z)).sound {
                Sound::Soil | Sound::Sand => 1.0,
                Sound::Snow | Sound::Sward | Sound::Leaf => 0.66,
                _ => 0.0,
            }
        } else {
            0.0
        };
        Self {
            kind,
            gear,
            boost,
            inside,
            revs,
            power,
            speed: (speed / 1.38).min(1.0),
            slide,
            contact,
            loose,
        }
    }

    pub(super) fn pack(self) -> u64 {
        let mut flags = 1 + self.kind as u8;
        flags |= self.gear << 3 | (self.boost as u8) << 5 | (self.inside as u8) << 6;
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        u64::from_le_bytes([
            flags,
            q(self.revs),
            q(self.power),
            q(self.speed),
            q(self.slide),
            q(self.contact),
            q(self.loose),
            0,
        ])
    }

    pub(super) fn unpack(bits: u64) -> Option<Self> {
        let [flags, revs, power, speed, slide, contact, loose, _] = bits.to_le_bytes();
        let kind = *VehicleKind::ALL.get((flags & 7).checked_sub(1)? as usize)?;
        let norm = |v: u8| v as f32 / 255.0;
        Some(Self {
            kind,
            gear: (flags >> 3) & 3,
            boost: flags & 32 != 0,
            inside: flags & 64 != 0,
            revs: norm(revs),
            power: norm(power),
            speed: norm(speed),
            slide: norm(slide),
            contact: norm(contact),
            loose: norm(loose),
        })
    }
}

// Hysteresis prevents repeated shifts when the car hovers near a boundary.
fn gear(speed: f32, mut current: u8) -> u8 {
    while current < 3 && speed > (current + 1) as f32 * 0.25 {
        current += 1;
    }
    while current > 0 && speed < current as f32 * 0.25 - 0.045 {
        current -= 1;
    }
    current
}

impl Audio {
    pub fn engine(&mut self, sim: Option<&Sim>, inside: bool, throttle: f64) {
        let Some((sim, v)) = sim.and_then(|s| s.fleet.current().map(|v| (s, v))) else {
            self.dials.motor.store(0, Ordering::Relaxed);
            return;
        };
        let prev = Drive::unpack(self.dials.motor.load(Ordering::Relaxed));
        let next = Drive::observe(sim, v, inside, throttle, prev);
        self.dials.motor.store(next.pack(), Ordering::Relaxed);
        let Some(prev) = prev.filter(|p| p.kind == next.kind) else {
            return;
        };
        if !v.kind.aircraft() && prev.gear != next.gear {
            let rising = next.gear > prev.gear;
            self.play(
                Cue::Vehicle(VehicleSound::Shift),
                if rising { 0.43 } else { 0.26 },
                -0.15,
                if rising { 1.0 } else { 0.86 },
            );
        }
        if next.kind == VehicleKind::Falcon && next.boost && !prev.boost {
            self.play(Cue::Vehicle(VehicleSound::Afterburn), 0.66, 0.0, 1.0);
        } else if !v.kind.aircraft() && prev.boost && !next.boost && prev.speed > 0.18 {
            self.play(Cue::Vehicle(VehicleSound::Blowoff), 0.31, 0.17, 0.95);
        }
    }
}

#[test]
fn gearbox_has_four_registers_and_hysteresis() {
    assert_eq!(gear(0.30, 0), 1);
    assert_eq!(gear(0.235, 1), 1);
    assert_eq!(gear(0.235, 0), 0);
    assert_eq!(gear(1.36, 0), 3);
    assert_eq!(gear(0.0, 3), 0);
}
