//! Contact tests along a move. All entry times are fractions of the segment.

use super::{Creature, Crowd, DVec3, Deed, Scene, World};
use crate::physics;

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
pub(super) fn can_strike(w: &World, from: DVec3, to: DVec3) -> bool {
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
    let c = r.x * r.x + r.z * r.z - 0.45 * 0.45;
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
    pub(super) fn fly(&mut self, s: &Scene, crowd: &Crowd, deeds: &mut Vec<Deed>) {
        if self.contact.floor {
            return;
        }
        self.vel.y -= 14.0 * s.dt;
        self.vel *= 1.0 - 0.12 * s.dt;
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
