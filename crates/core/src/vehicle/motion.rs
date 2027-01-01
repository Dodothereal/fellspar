//! Road tyres, thrust and a collective. Driving uses the same fixed 120 Hz
//! steps as walking. Parked vehicles only need gravity at the world tick rate.

use super::*;
use crate::chunk::Y_MAX;
use crate::worldgen::Dimension;

fn approach(x: f64, goal: f64, by: f64) -> f64 {
    x + (goal - x).clamp(-by, by)
}

impl Vehicle {
    pub(super) fn advance(&mut self, w: &World, fleet: &Fleet, i: usize, p: &mut Player, c: Controls, dt: f64) -> f64 {
        let old = self.at;
        let wet = BODY.fluid(w, old.pos).map_or(0.0, |(_, depth)| depth);
        let mut step = 0.0;
        self.boost = c.boost && c.throttle > 0.0 && wet < 0.3;
        if self.kind.aircraft() {
            // Level the wings for touchdown and leave a few metres for
            // the tail to clear the ground before pitching up in flight.
            let clearance = if self.grounded { 0.0 } else { self.sweep(w, fleet, i, DVec3::NEG_Y * 5.0).map_or(5.0, |h| h.fraction * 5.0) };
            let freedom = ((clearance - 0.18) / 3.8).clamp(0.0, 1.0);
            if self.kind == Falcon {
                self.jet(c, p, freedom, dt);
                self.gear =
                    approach(self.gear, if clearance < 4.5 || self.brake || self.vel.length() < 18.0 { 1.0 } else { 0.0 }, dt * 2.8);
                step = 0.55;
            } else {
                self.helicopter(c, p, freedom, dt);
            }
        } else {
            step = self.car(c, wet, dt);
        }
        // A steering change must fit before the sweep, even at zero speed.
        if self.at.rotation() != old.rotation() && !self.clear(w, fleet, i) {
            self.at = old;
        }
        if !self.kind.aircraft() {
            p.yaw = self.at.yaw as f32;
        }
        if wet > 0.1 {
            let drag = (1.0 - dt * wet.min(1.0) * 3.5).max(0.0);
            self.vel.x *= drag;
            self.vel.z *= drag;
            self.vel.y = self.vel.y.max(((wet - 0.35) * 6.0).clamp(-1.0, 4.0));
        }

        let impact = self.move_hull(w, fleet, i, dt, step);
        if impact > 5.0 && self.kind == Falcon && self.vel.length() < STALL_SPEED {
            self.power = 0.0;
        }
        self.roll = (self.roll - (self.at.pos - old.pos).dot(horizontal(self.at.yaw)) / self.kind.tyre()).rem_euclid(TAU);
        impact
    }

    fn car(&mut self, c: Controls, wet: f64, dt: f64) -> f64 {
        let truck = self.kind == Rover;
        let mut speed = self.forward_speed();
        let ahead = horizontal(self.at.yaw);
        let side = ahead.cross(DVec3::Y);
        let mut slide = self.vel.dot(side);
        let handbrake = c.up || c.down;
        self.brake = handbrake || c.throttle * speed < -0.5;
        let traction = self.grounded || wet > 0.15;
        if traction {
            // Wheel angle is narrower at speed. Reversing flips the steering
            // response, and a locked rear axle keeps its lateral momentum.
            let limit = if truck { 0.64 } else { 0.55 };
            let steer = -c.steering * limit / (1.0 + speed.abs() * 0.068);
            self.steer += (steer - self.steer) * (1.0 - (-10.0 * dt).exp());
            let wheelbase = if truck { 3.1 } else { 2.64 };
            let rate = (-speed * self.steer.tan() / wheelbase).clamp(-1.56, 1.56);
            let yaw = rate * if handbrake { 1.32 } else { 1.0 } * dt;
            self.at.yaw = angle(self.at.yaw + yaw);

            let vmax = self.kind.top_speed() * if self.boost { 1.35 } else { 1.0 };
            let goal = if handbrake { 0.0 } else { c.throttle * if c.throttle < 0.0 { 7.0 } else { vmax } };
            let accel = if handbrake {
                18.0
            } else if self.brake {
                22.0
            } else if goal == 0.0 {
                2.1 + speed.abs() * 0.09
            } else if self.boost {
                18.0
            } else if truck {
                8.3
            } else {
                12.5
            };
            speed = approach(speed, goal, accel * dt);
            slide -= speed * yaw;
            let drifting = handbrake && speed.abs() > 5.0;
            slide *= (-(if drifting {
                1.6
            } else if truck {
                16.0
            } else {
                11.0
            }) * dt)
                .exp();
            speed *= 1.0 - (slide.abs() * dt * 0.036).min(1.0);
            let forward = horizontal(self.at.yaw);
            self.vel = (forward * speed + forward.cross(DVec3::Y) * slide).with_y(self.vel.y);
        }
        let revs = (speed.abs() / self.kind.top_speed() + c.throttle.abs() * 0.16).clamp(0.055, 1.0);
        self.power = approach(self.power, revs, 2.0 * dt);
        self.vel.y = (self.vel.y - 28.0 * dt).max(-60.0);
        if truck {
            1.52
        } else if speed.abs() >= 7.0 {
            1.02
        } else {
            0.63
        }
    }

    fn jet(&mut self, c: Controls, p: &mut Player, freedom: f64, dt: f64) {
        self.brake = c.throttle < 0.0;
        let speed = self.vel.length();
        let taxi = self.grounded && self.forward_speed() < ROTATION_SPEED;
        let steer = if taxi { (speed * 0.36).min(1.3) } else { 1.15 };
        p.yaw = angle(p.yaw as f64 + c.steering * steer * dt) as f32;
        let error = angle(p.yaw as f64 - self.at.yaw);
        let rate = (error * 5.8).clamp(-steer, steer);
        self.at.yaw = angle(self.at.yaw + rate * dt);
        self.steer = -rate * 0.34;
        let bank = -rate * 0.82;
        self.at.bank += (bank * freedom - self.at.bank) * (1.0 - (-4.2 * dt).exp());

        // Releasing W holds the throttle in flight. S bleeds speed until
        // lift gives out, then brakes on the ground. Reverse is for taxiing.
        let target = if self.brake || (self.grounded && c.throttle == 0.0) {
            0.0
        } else if c.throttle > 0.0 {
            1.0
        } else {
            self.power
        };
        self.power = approach(self.power, target, dt * if self.brake { 0.96 } else { 0.65 });
        let throttle_speed = self.kind.top_speed() * self.power * if self.boost { 1.38 } else { 1.0 };
        let reverse = self.brake && self.grounded && self.power == 0.0 && self.forward_speed() <= 0.0;
        let goal = if reverse { -4.5 } else { throttle_speed };
        let airspeed = self.forward_speed().max(0.0);
        let lift = ((airspeed - STALL_SPEED) / (ROTATION_SPEED - STALL_SPEED)).clamp(0.0, 1.0);
        if self.grounded && airspeed >= 21.0 && c.throttle > 0.0 && !c.down && !c.up {
            p.pitch = p.pitch.max(0.22);
        }
        let climb = if c.up {
            0.56
        } else if c.down {
            -0.50
        } else {
            p.pitch as f64
        };
        self.rotor = (self.rotor + dt * 38.0 * self.power).rem_euclid(TAU);
        let desired = if lift < 0.1 && !self.grounded { -0.18 } else { climb };
        self.at.pitch = approach(self.at.pitch, desired * freedom, 1.15 * dt);
        // Initial lift is independent of the attitude limiter, otherwise
        // the gear could never leave a flat runway.
        let movement = if climb > 0.0 && !self.brake { self.at.pitch.max(climb * (1.0 - freedom)) } else { self.at.pitch };
        let horizontal_speed = approach(self.forward_speed(), goal * movement.cos(), dt * if self.brake { 25.0 } else { 18.0 });
        let forward = horizontal(self.at.yaw);
        let mut rise = self.vel.y;
        let vertical = movement.sin() * horizontal_speed.max(0.0) * lift - (1.0 - lift) * 13.0;
        rise = approach(rise, vertical, dt * 30.0);
        self.vel = (forward * horizontal_speed).with_y(rise);
    }

    fn helicopter(&mut self, c: Controls, p: &mut Player, freedom: f64, dt: f64) {
        let rate = angle(p.yaw as f64 - self.at.yaw).clamp(-2.2 * dt, 2.2 * dt);
        self.at.yaw = angle(self.at.yaw + rate);
        let forward = horizontal(self.at.yaw);
        let right = forward.cross(DVec3::Y);
        let stick = (forward * c.throttle + right * c.steering).clamp_length_max(1.0);
        let up = c.up as i32 as f64 - c.down as i32 as f64;
        let demand = if self.grounded && up <= 0.0 {
            0.42
        } else {
            (0.63 + 0.16 * up + 0.17 * stick.length() + 0.12 * self.boost as i32 as f64).min(1.0)
        };
        self.power = approach(self.power, demand, dt * 0.84);
        self.rotor = (self.rotor + dt * 36.0 * self.power).rem_euclid(TAU);
        let lift = self.power >= 0.44 && (up > 0.0 || !self.grounded);
        let climb = up * if up > 0.0 { 14.0 } else { 10.0 };
        let speed = self.kind.top_speed() * if self.boost { 1.38 } else { 1.0 };
        let goal = if lift { (stick * speed).with_y(climb) } else { DVec3::NEG_Y * 3.0 };
        self.vel += (goal - self.vel) * (1.0 - (-3.15 * dt).exp());
        // Releasing the collective engages altitude hold. Arrest a full
        // climb within a couple of blocks so a pilot can hover over a pad.
        if lift && up == 0.0 {
            self.vel.y *= (-2.85 * dt).exp();
        }
        // Cyclic tilts the craft without tilting the sight. Releasing all
        // controls damps momentum to a stationary hover.
        let tilt = (1.0 - (-5.0 * dt).exp()) * freedom;
        self.at.pitch += (-c.throttle * 0.19 - self.at.pitch) * tilt;
        self.at.bank += (-c.steering * 0.26 - self.at.bank) * tilt;
        self.at.pitch *= freedom;
        self.at.bank *= freedom;
    }

    fn move_hull(&mut self, w: &World, fleet: &Fleet, i: usize, dt: f64, step: f64) -> f64 {
        let mut d = self.vel * dt;
        let cap = (Y_MAX - 6) as f64;
        if self.at.pos.y + d.y >= cap {
            d.y = cap - self.at.pos.y;
            self.vel.y = self.vel.y.min(0.0);
        }
        let mut impact = 0.0_f64;
        let mut floor = false;
        for _ in 0..3 {
            if d.length_squared() < 1e-16 {
                break;
            }
            let Some(h) = self.sweep(w, fleet, i, d) else {
                self.at.pos += d;
                break;
            };
            self.at.pos += d * h.fraction;
            d *= 1.0 - h.fraction;
            if h.normal == DVec3::ZERO {
                // A moving door or falling block has invalidated the pose.
                self.vel = DVec3::ZERO;
                break;
            }
            if h.normal.y.abs() < 0.01 && self.grounded && !h.parked && step > 0.0 && self.step_up(w, fleet, i, d.with_y(0.0), step) {
                floor = true;
                break;
            }
            floor |= h.normal.y > 0.7;
            let lost = -self.vel.dot(h.normal).min(0.0);
            impact = impact.max(lost);
            self.vel += h.normal * lost;
            d -= h.normal * d.dot(h.normal).min(0.0);
        }
        self.grounded = floor || (self.vel.y <= 0.0 && self.sweep(w, fleet, i, DVec3::NEG_Y * 0.002).is_some_and(|h| h.normal.y > 0.7));
        if self.grounded {
            self.vel.y = self.vel.y.max(0.0);
        }
        impact
    }

    fn step_up(&mut self, w: &World, fleet: &Fleet, i: usize, d: DVec3, height: f64) -> bool {
        let up = DVec3::Y * height;
        let lift = up * self.sweep(w, fleet, i, up).map_or(1.0, |h| h.fraction);
        let mut trial = *self;
        trial.at.pos += lift;
        if trial.sweep(w, fleet, i, d).is_some() {
            return false;
        }
        trial.at.pos += d;
        let drop = -lift - DVec3::Y * 0.005;
        let Some(h) = trial.sweep(w, fleet, i, drop) else { return false };
        if h.parked || h.normal.y < 0.7 {
            return false;
        }
        self.at.pos = trial.at.pos + drop * h.fraction;
        self.vel.y = 0.0;
        true
    }
}

impl Sim {
    pub(super) fn parked_gravity(&mut self) {
        for i in 0..self.fleet.vehicles.len() {
            if self.fleet.occupied(i) {
                continue;
            }
            let mut v = self.fleet.vehicles[i];
            if v.at.pos.distance_squared(self.player.pos) > 160.0 * 160.0 || !v.kind.ready(&self.world, v.at.pos) {
                continue;
            }
            v.last = v.at;
            v.cool_weapons(DT);
            v.gear = approach(v.gear, 1.0, DT * 3.0);
            v.vel.y = (v.vel.y - DT * 28.0).max(-40.0);
            if let Some((_, depth)) = BODY.fluid(&self.world, v.at.pos) {
                v.vel.y = v.vel.y.max(((depth - 0.35) * 5.0).clamp(-1.0, 4.0));
            }
            if !v.grounded && (v.at.bank != 0.0 || v.at.pitch != 0.0) {
                let mut level = v;
                level.at.bank = 0.0;
                level.at.pitch = 0.0;
                if level.clear(&self.world, &self.fleet, i) {
                    v = level;
                }
            }
            v.move_hull(&self.world, &self.fleet, i, DT, 0.0);
            if self.dimension() == Dimension::Aether && v.at.pos.y <= -32.0 {
                // The same updraft that catches a falling player holds an
                // abandoned machine until its owner retrieves it in Shape.
                v.at.pos.y = -31.9;
                v.vel = DVec3::ZERO;
            }
            self.fleet.vehicles[i] = v;
        }
    }
}
