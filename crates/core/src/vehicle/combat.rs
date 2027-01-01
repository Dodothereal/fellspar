//! Both weapons converge on the active camera. Their actual path starts
//! at the model hardpoint and sweeps through the world at 20 Hz.
use super::*;

pub const ROCKET_DELAY: f64 = 0.78;
pub const RELOAD: f64 = 3.2;
const RANGE: f64 = 180.0;
const ROCKET_SPEED: f64 = 95.0;

#[derive(Clone, Copy, Debug)]
pub struct Projectile {
    pub last: DVec3,
    pub pos: DVec3,
    pub velocity: DVec3,
    pub rocket: bool,
    pub tracking: Option<Track>,
    pub(super) owner: u64,
    remaining: f64,
}

#[derive(Clone, Copy)]
pub(super) enum Impact {
    Terrain([i32; 3]),
    Creature(usize),
    Vehicle(u64),
}

impl Projectile {
    fn steer(&mut self, sim: &Sim) {
        self.tracking = self.tracking.and_then(|t| t.refresh(sim));
        let Some(t) = self.tracking else { return };
        let delta = t.centre - self.pos;
        let look = (delta.length() / ROCKET_SPEED).min(0.38);
        let aim = (delta + t.velocity * look).normalize_or_zero();
        let forward = self.velocity.normalize_or_zero();
        if aim.dot(forward) < -0.3 {
            self.tracking = None;
            return;
        }
        let blend = if delta.length() < 12.0 { 1.0 } else { 0.52 };
        self.velocity = forward.lerp(aim, blend).normalize_or(forward) * ROCKET_SPEED;
    }
}

impl Vehicle {
    pub(super) fn cool_weapons(&mut self, dt: f64) {
        self.reload = (self.reload - dt).max(0.0);
        if self.rockets == 0 && self.reload == 0.0 {
            self.rockets = self.kind.rack();
        }
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.horn = (self.horn - dt).max(0.0);
        self.firing = (self.firing - dt * 13.0).max(0.0);
        self.heat = (self.heat - dt * if self.overheated { 0.53 } else { 0.32 }).max(0.0);
        self.overheated &= self.heat > 0.15;
    }
}

impl Sim {
    pub(super) fn drive_weapons(&mut self, v: &mut Vehicle, c: Controls, dt: f64) {
        let empty = v.rockets == 0;
        v.cool_weapons(dt);
        if empty && v.rockets > 0 {
            self.events.push(Event::Vehicle(Effect::Reload));
        }
        if !v.kind.aircraft() && c.horn && v.horn == 0.0 {
            v.horn = 0.64;
            self.events.push(Event::Vehicle(Effect::Horn));
        }
        let (eye, bore) = c.aim.unwrap_or((self.player.eye(), self.player.look()));
        let bore = bore.normalize_or(v.at.nose());
        if c.direct {
            self.fleet.track = None;
        } else {
            self.acquire(v, eye, bore, c.min_alignment, dt);
        }
        let rocket = c.secondary && v.reload == 0.0 && v.rockets > 0;
        if !rocket && (!c.primary || v.cooldown > 0.0 || v.overheated) {
            return;
        }
        if rocket {
            v.rockets -= 1;
            v.reload = if v.rockets == 0 { RELOAD } else { ROCKET_DELAY };
        } else {
            v.cooldown = match v.kind {
                Falcon => 0.095,
                Kestrel => 0.135,
                _ => 0.15,
            };
            v.heat = (v.heat + 0.115).min(1.0);
            v.overheated = v.heat >= 1.0;
        }
        v.firing = 1.0;
        let side = if v.starboard { 1.0 } else { -1.0 };
        v.starboard = !v.starboard;
        let mount = if rocket { v.kind.launch_port(side) } else { v.kind.cannon_port(side) };
        let start = v.at.point(mount);
        let tracking = self.fleet.track.filter(|t| rocket && t.locked());
        let target = if let Some(t) = tracking {
            t.centre
        } else {
            let distance = self.line_hit(eye, bore * RANGE, v.serial).map_or(RANGE, |(t, _)| t * RANGE);
            eye + bore * distance
        };
        let to = target - start;
        let dir = if to.dot(bore) > 0.1 { to.normalize_or(bore) } else { bore };
        let velocity = dir * if rocket { ROCKET_SPEED } else { 178.0 };
        self.fleet.shots.push(Projectile { pos: start, last: start, velocity, rocket, remaining: RANGE, tracking, owner: v.serial });
        self.events.push(Event::Vehicle(Effect::Fire { at: start, rocket }));
    }

    fn line_hit(&self, from: DVec3, d: DVec3, owner: u64) -> Option<(f64, Impact)> {
        let length = d.length();
        let mut hit = physics::solid_ray(&self.world, from, d, length).map(|h| (h.distance / length, Impact::Terrain(h.block)));
        for v in self.fleet.vehicles.iter().filter(|v| v.serial != owner) {
            if let Some(t) = v.ray(from, d)
                && hit.is_none_or(|(best, _)| t < best)
            {
                hit = Some((t, Impact::Vehicle(v.serial)));
            }
        }
        for (i, c) in self.creatures.iter().enumerate() {
            if c.dead || !c.kind.is_living() {
                continue;
            }
            if let Some(t) = c.melee_entry(&self.world, from, d)
                && hit.is_none_or(|(best, _)| t < best)
            {
                // A generous hit box may stick through a glass pane or door.
                let at = from + d * t;
                let (lo, hi) = c.kind.traits().body.bounds(c.pos);
                let inside = at.clamp(lo + 1e-5, hi - 1e-5) - at;
                if inside.length_squared() < 1e-12 || physics::solid_ray(&self.world, at, inside, inside.length()).is_none() {
                    hit = Some((t, Impact::Creature(i)));
                }
            }
        }
        hit
    }

    pub(super) fn advance_shots(&mut self) {
        if self.fleet.shots.is_empty() {
            return;
        }
        let mut shots = std::mem::take(&mut self.fleet.shots);
        shots.retain_mut(|shot| {
            shot.last = shot.pos;
            if shot.tracking.is_some() {
                shot.steer(self);
            }
            let d = (shot.velocity * DT).clamp_length_max(shot.remaining);
            if let Some((t, victim)) = self.line_hit(shot.pos, d, shot.owner) {
                let at = shot.pos + d * t;
                let tile = (at + d.normalize_or_zero() * 0.001).floor().as_ivec3();
                // Unloaded columns are opaque to ray casts. Never carve the
                // edge of a loaded world in response to that dummy wall.
                if self.world.ready(tile.x, tile.z) {
                    self.impact(shot, at, victim);
                }
                return false;
            }
            shot.pos += d;
            shot.remaining -= d.length();
            shot.remaining > 1e-5
        });
        self.fleet.shots = shots;
    }
}
