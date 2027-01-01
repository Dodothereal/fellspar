use super::*;
use crate::audio::VehicleSound as Fx;

impl Session {
    pub(in crate::play::session) fn vehicle_effect(&mut self, e: Effect, play: &mut impl FnMut(Cue, Option<DVec3>, f32, f32)) {
        match e {
            Effect::Door { kind, entering } => {
                let latch = if kind.aircraft() { Fx::Canopy } else { Fx::Door };
                play(Cue::Vehicle(latch), None, if entering { 0.32 } else { 0.46 }, if entering { 1.0 } else { 1.17 });
                if entering {
                    play(Cue::Vehicle(Fx::Starter(kind)), None, 0.79, 1.0);
                }
            }
            Effect::Reload => play(Cue::Vehicle(Fx::Reload), None, 0.50, 1.0),
            Effect::Horn => {
                let truck = self.sim.fleet.current().is_some_and(|v| v.kind == Rover);
                play(Cue::Vehicle(if truck { Fx::TruckHorn } else { Fx::Horn }), None, 0.66, 1.0);
            }
            Effect::Locked => play(Cue::Vehicle(Fx::Lock), None, 0.56, 1.0),
            Effect::Deploy(at) => {
                self.particles.sparks(at + DVec3::Y * 0.1, 21, 2.8, 0.7, 0x7FEFDB, 0.48, 0.115, 0.55);
                // Boarding already plays a latch and starter over the deployment.
                let gain = if self.sim.fleet.current().is_some() { 0.21 } else { 0.47 };
                play(Cue::Vehicle(Fx::Deploy), Some(at), gain, 1.0);
            }
            Effect::Bump { at, strength } => {
                self.shake = self.shake.max(strength * 0.46);
                self.particles.dust(at + DVec3::Y * 0.1, 14, 3.2, 0xD5C9B4);
                play(Cue::Vehicle(Fx::Crash), None, strength, 1.12 - 0.23 * strength);
            }
            Effect::Fire { at, rocket } => {
                let pitch = match self.sim.fleet.current().map(|v| v.kind) {
                    Some(Rover) => 0.88,
                    Some(Falcon) => 1.08,
                    Some(Kestrel) => 0.94,
                    _ => 1.0,
                };
                if rocket {
                    play(Cue::Vehicle(Fx::Rocket), None, 0.95, pitch);
                } else {
                    play(Cue::Vehicle(Fx::Cannon), None, 0.86, pitch);
                }
                if rocket {
                    self.particles.sparks(at, 11, 0.7, 0.1, 0xFFBD54, 0.18, 0.06, 0.0);
                }
            }
            Effect::Impact { at, rocket, hit, removed, material } => {
                if hit {
                    self.ride.hit = 0.24;
                }
                if rocket {
                    if removed > 1 {
                        self.ride.blast = (removed, 1.65);
                    }
                    self.particles.explosion(at, material);
                    let near = (1.0 - at.distance(self.sim.player.pos) / 65.0).max(0.0) as f32;
                    self.shake = self.shake.max(near * 0.78);
                    play(Cue::Vehicle(Fx::Blast), Some(at), 1.24, 0.94 + near * 0.06);
                    if removed > 10 {
                        play(Cue::Break(Sound::Stone), Some(at), 0.72, 0.79);
                    }
                } else {
                    if removed != 0 {
                        self.particles.burst(at.floor().as_ivec3().to_array(), material);
                    }
                    self.particles.sparks(at, 7, 2.7, 0.9, 0xFFCA68, 0.25, 0.11, 6.0);
                    play(Cue::Vehicle(Fx::Impact), Some(at), 0.75, 1.0);
                }
            }
        }
    }

    pub(in crate::play::session) fn vehicle_effects(&mut self, dt: f32) {
        self.ride.hit = (self.ride.hit - dt).max(0.0);
        self.ride.blast.1 = (self.ride.blast.1 - dt).max(0.0);
        self.ride.puffs += dt * 30.0;
        if self.ride.puffs < 1.0 {
            return;
        }
        let seconds = self.ride.puffs.floor().min(3.0) as f64 / 30.0;
        self.ride.puffs = self.ride.puffs.fract();
        let k = (self.tick_left / DT).clamp(0.0, 1.0);
        for shot in self.sim.fleet.shots().iter().filter(|s| s.rocket) {
            let at = shot.last.lerp(shot.pos, k) - shot.velocity.normalize_or_zero() * 1.55;
            self.particles.rocket_trail(at, shot.velocity * seconds);
        }
        let Some(v) = self.sim.fleet.current() else { return };
        match v.kind {
            Roadster | Rover if v.grounded && v.vel.length_squared() > 25.0 => {
                let skid = v.slip() > 2.0 || v.brake;
                let top = (v.at.pos - DVec3::Y * 0.06).floor().as_ivec3();
                let surface = reg().def(self.sim.world.get(top.x, top.y, top.z)).sound;
                let loose = matches!(surface, Sound::Sand | Sound::Sward | Sound::Soil | Sound::Snow);
                if !loose && !skid {
                    return;
                }
                let tire = if v.kind == Rover { 1.48 } else { 1.34 };
                for side in [-0.88, 0.88] {
                    let at = v.at.point(dvec3(side, 0.09, tire));
                    self.particles.dust(at, if skid { 3 } else { 1 }, 1.24, if loose { 0xBAA080 } else { 0xBCBCC6 });
                }
            }
            Falcon if v.boost && v.power > 0.75 => {
                for side in [-0.56, 0.56] {
                    let at = v.at.point(dvec3(side, 1.18, 5.67));
                    self.particles.sparks(at, 2, 0.24, 0.0, 0x86D9FF, 0.12, 0.07, 0.0);
                }
            }
            Kestrel if v.power > 0.4 => {
                if let Some(h) = solid_ray(&self.sim.world, v.at.pos + DVec3::Y, DVec3::NEG_Y, 5.0) {
                    self.particles.dust(h.point + DVec3::Y * 0.15, 3, 8.25, 0xC4B499);
                }
            }
            _ => {}
        }
    }
}
