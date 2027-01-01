//! Contact tests along a move. All entry times are fractions of the segment.

use super::{Creature, Crowd, DVec3, Deed, Kind, Scene, World};
use crate::noise::smooth;
use crate::physics;
use glam::{Quat, Vec3, dvec3, vec3};

pub(super) const PROJECTILE_GRAVITY: f64 = 14.0;
pub(super) const PROJECTILE_DRAG: f64 = 0.12;
pub(super) const PLAYER_HIT_RADIUS: f64 = 0.45;

pub(super) fn box_entry(p: DVec3, d: DVec3, lo: DVec3, hi: DVec3) -> Option<f64> {
    let (mut near, mut far) = (0.0f64, 1.0f64);
    for a in 0..3 {
        if d[a] == 0.0 {
            if p[a] < lo[a] || p[a] > hi[a] {
                return None;
            }
        } else {
            let t0 = (lo[a] - p[a]) / d[a];
            let t1 = (hi[a] - p[a]) / d[a];
            near = near.max(t0.min(t1));
            far = far.min(t0.max(t1));
            if near > far {
                return None;
            }
        }
    }
    Some(near)
}

/// A short strike must pass through real gaps. A selection ray would also
/// stop at non-solid grass, and a visibility test lets blows through glass.
pub(crate) fn can_strike(w: &World, from: DVec3, to: DVec3) -> bool {
    let lo = from.min(to).floor().as_ivec3();
    let hi = from.max(to).floor().as_ivec3();
    for z in lo.z..=hi.z {
        for x in lo.x..=hi.x {
            // Fence collision extends half a block into the cell above.
            for y in lo.y - 1..=hi.y {
                let mut blocked = false;
                physics::solid_boxes(w, x, y, z, |a, b| {
                    blocked |= box_entry(from, to - from, a, b).is_some();
                });
                if blocked {
                    return false;
                }
            }
        }
    }
    true
}

/// A hit margin can extend through a thin door. Check the last few
/// centimetres from the padded intersection to the actual body as well.
pub(super) fn padding_clear(w: &World, hit: DVec3, (lo, hi): (DVec3, DVec3)) -> bool {
    let inside = hit.clamp(lo + 1e-5, hi - 1e-5);
    hit == inside || can_strike(w, hit, inside)
}

// Snapshot only the inputs needed to locate a hart's joints. The crowd's
// steering yaw can already point away from danger while the head still turns.
pub(super) struct HartPose {
    yaw: f32,
    age: f32,
    stride: f32,
    phase: f32,
    velocity: Vec3,
    air: bool,
    attention: f32,
    hurt: f32,
}

impl HartPose {
    // Shoulder offset, extended neck, muzzle and hit margin in any bearing.
    pub(super) const REACH: f64 = 1.85;
    const NECK: f32 = 0.82;

    pub(super) fn new(c: &Creature) -> Self {
        Self {
            yaw: c.yaw,
            age: c.age,
            stride: c.stride,
            phase: (c.appearance >> 16) as f32 / 65536.0,
            velocity: c.vel.as_vec3(),
            air: !c.contact.floor && (c.age > 0.0 || c.vel.y != 0.0),
            attention: c.attention_at(crate::sim::DT as f32),
            hurt: c.hurt,
        }
    }

    // Match Pose::of at the simulation tick and the pivots in
    // models/bramblehart.rs. The neck box spans the two curved sections.
    fn joints(&self) -> (Vec3, Quat, Quat) {
        let pulse = |t, up, hold, end| smooth(0.0, up, t) * smooth(end, hold, t);
        let age = self.age + 11.0 * self.phase;
        let pace = self.velocity.with_y(0.0).length() / Kind::Bramblehart.traits().speed as f32;
        let run = smooth(0.44, 0.94, pace);
        let weight = if self.air { 0.0 } else { smooth(0.0, 1.0, pace * 3.0) };
        let pitch = if self.air { (self.velocity.y * 0.045).clamp(-0.25, 0.25) } else { 0.0 };
        let recoil = pulse(0.45 - self.hurt + crate::sim::DT as f32, 0.065, 0.085, 0.37);
        let attention = smooth(0.0, 1.0, self.attention);
        let rest = if self.air { 0.0 } else { (1.0 - weight) * (1.0 - recoil) * (1.0 - attention) };
        let graze = rest * pulse(age % 11.7 - 3.2, 1.35, 3.82, 4.77);
        let listen = attention + rest * pulse(age % 11.7 - 8.05, 0.28, 1.63, 2.48);
        let look = (age * 0.84).sin() * (0.18 * rest + 0.025) * (1.0 - 0.65 * graze) + 0.14 * listen;
        let breath = (age * 2.1).sin();
        let phase = (self.stride / 1.52 + self.phase).fract();
        let (sway, drive) = ((phase - 0.015) * std::f32::consts::TAU).sin_cos();
        let rise = sway * sway * weight;
        let height = 0.902 + breath * 0.007 + rise * 0.065 - 0.036 * graze;
        let center = vec3(-0.022 * sway * weight, height, 0.052 * recoil - 0.023 * graze);
        let back = pitch * 0.8 - 0.082 * graze + 0.069 * recoil + drive * weight * 0.021;
        let root = center + Quat::from_rotation_x(back) * vec3(0.0, 0.119, -0.43);
        let mut tilt = -0.46 - 0.29 * run - rise * 0.086 + 0.1 * listen + 0.14 * recoil;
        if graze > 0.0 {
            let bite = 0.407 + 0.012 * (age * 8.5).sin();
            let low = -((bite - root.y) / Self::NECK).clamp(-1.0, 1.0).acos();
            tilt += (low - tilt) * graze;
        }
        let neck = Quat::from_rotation_y(look * 0.37) * Quat::from_rotation_x(tilt);
        let nod = -0.16 + 0.029 * breath - 0.066 * rise + 0.16 * listen + 0.21 * recoil;
        let head = Quat::from_rotation_y(look) * Quat::from_rotation_x(nod + (-1.02 - nod) * graze + pitch * 0.7);
        (root, neck, head)
    }

    pub(super) fn entry(&self, w: &World, feet: DVec3, p: DVec3, d: DVec3) -> Option<f64> {
        let r = Self::REACH;
        box_entry(p - feet, d, dvec3(-r, -0.1, -r), dvec3(r, 2.4, r))?;
        let (root, neck, head) = self.joints();
        let skull = root + neck * Vec3::Y * Self::NECK;

        // Intersect in each joint's local frame. Clamp there too, then check
        // the margin in world space so a thin door still shields the muzzle.
        let facing = Quat::from_rotation_y(-self.yaw);
        let mut best = None;
        let mut part = |pivot: Vec3, turn: Quat, lo: DVec3, hi: DVec3| {
            let at = feet + (facing * pivot).as_dvec3();
            let rot = (facing * turn).as_dquat();
            let start = rot.conjugate() * (p - at);
            let step = rot.conjugate() * d;
            let Some(t) = box_entry(start, step, lo - 0.07, hi + 0.07) else { return };
            if best.is_some_and(|b| t >= b) { return; }
            let hit = start + step * t;
            let inside = hit.clamp(lo + 1e-5, hi - 1e-5);
            if hit == inside || can_strike(w, p + d * t, at + rot * inside) {
                best = Some(t);
            }
        };
        // The tall movement box reserves clearance for antlers. Only the
        // legs, rib cage, neck and face take damage.
        part(Vec3::ZERO, Quat::IDENTITY, dvec3(-0.23, 0.0, -0.55), dvec3(0.23, 1.17, 0.57));
        part(root, neck, dvec3(-0.15, 0.0, -0.16), dvec3(0.15, Self::NECK as f64, 0.16));
        part(skull, head, dvec3(-0.13, -0.116, -0.172), dvec3(0.13, 0.134, 0.115));
        part(skull, head, dvec3(-0.09, -0.13, -0.367), dvec3(0.09, 0.045, -0.12));
        best
    }
}

/// Intersect the existing player hit cylinder, including vertical throws.
/// The closest point to its centre need not be inside the cylinder even
/// when part of an oblique segment passes through it.
fn player_entry(p: DVec3, d: DVec3, player: DVec3) -> Option<f64> {
    let r = p - player - DVec3::Y * 0.9;
    let (mut near, mut far) = (0.0f64, 1.0f64);
    if d.y == 0.0 {
        if r.y.abs() > 1.0 {
            return None;
        }
    } else {
        let t0 = (-1.0 - r.y) / d.y;
        let t1 = (1.0 - r.y) / d.y;
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    let a = d.x * d.x + d.z * d.z;
    let c = r.x * r.x + r.z * r.z - PLAYER_HIT_RADIUS * PLAYER_HIT_RADIUS;
    if a == 0.0 {
        if c > 0.0 {
            return None;
        }
    } else {
        let b = r.x * d.x + r.z * d.z;
        let disc = b * b - a * c;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        near = near.max((-b - root) / a);
        far = far.min((-b + root) / a);
    }
    (near <= far).then_some(near)
}

impl Creature {
    #[inline]
    pub(crate) fn melee_entry(&self, w: &World, p: DVec3, d: DVec3) -> Option<f64> {
        if self.kind == Kind::Bramblehart {
            return HartPose::new(self).entry(w, self.pos, p, d);
        }
        let (lo, hi) = self.kind.traits().body.bounds(self.pos);
        box_entry(p, d, lo - 0.12, hi + 0.12)
    }

    pub(super) fn fly(&mut self, s: &Scene, crowd: &Crowd, deeds: &mut Vec<Deed>) {
        if self.contact.floor {
            return;
        }
        self.vel.y -= PROJECTILE_GRAVITY * s.dt;
        self.vel *= 1.0 - PROJECTILE_DRAG * s.dt;
        let d = self.vel * s.dt;
        let len = d.length();
        if len < 1e-9 {
            // At the apex of a vertical shot the ray has no direction.
            return;
        }
        self.yaw = d.x.atan2(-d.z) as f32;
        self.pitch = (d.y / len).clamp(-1.0, 1.0).asin() as f32;
        let power = self.kind.traits().power * (self.vel.length() as f32 / 26.0).clamp(0.4, 1.4);
        let wall = physics::raycast(s.world, self.pos, d, len, false);
        let before_wall = |t: f64| wall.is_none_or(|h| t * len < h.distance);
        if self.friendly {
            if let Some((t, target)) = crowd.hit(s.world, self.pos, d)
                && before_wall(t)
            {
                deeds.push(Deed::Pierce { target, power: power * 2.2, push: d / len * 5.0 });
                self.dead = true;
                return;
            }
        } else if s.prey
            && let Some(t) = player_entry(self.pos, d, s.player)
            && before_wall(t)
            && padding_clear(s.world, self.pos + d * t, crate::player::BODY.bounds(s.player))
        {
            deeds.push(Deed::Strike { at: self.pos, power });
            self.dead = true;
            return;
        }
        if let Some(h) = wall {
            self.pos = h.point - d / len * 0.05;
            self.contact.floor = true;
            self.vel = DVec3::ZERO;
            self.age = 0.0;
            self.dead = !self.friendly;
        } else {
            self.pos += d;
        }
    }
}
