//! Swept, oriented boxes. For a fixed attitude each separating axis gives
//! a time interval. Intersect them to find the first contact, including
//! a diagonal wing tip crossing a narrow post between movement ticks.

use super::*;
use crate::block::{self, State, reg};
use crate::resonance::Pos;
use glam::DMat3;

const EPS: f64 = 1e-7;

#[derive(Clone, Copy)]
struct Part {
    centre: DVec3,
    half: DVec3,
}

const fn part(x: f64, y: f64, z: f64, width: f64, height: f64, length: f64) -> Part {
    Part { centre: dvec3(x, y, z), half: dvec3(width * 0.5, height * 0.5, length * 0.5) }
}

// Each aircraft has a narrow fuselage, leaving space underneath its wings
// or boom. Reserve the entire rotor disc while the blades are spinning.
const SPORT: [Part; 2] = [part(0.0, 0.43, 0.0, 2.2, 0.86, 4.4), part(0.0, 1.15, 0.18, 1.82, 0.6, 2.40)];
const TRUCK: [Part; 2] = [part(0.0, 0.60, 0.0, 2.4, 1.20, 4.8), part(0.0, 1.66, 0.32, 2.18, 0.98, 3.25)];
const JET: [Part; 5] = [
    part(0.0, 0.46, 0.0, 1.86, 0.92, 5.0),
    part(0.0, 1.30, 0.0, 1.56, 1.10, 10.0),
    part(0.0, 1.13, 0.88, 8.00, 0.54, 2.95),
    part(0.0, 1.85, 3.96, 3.80, 1.90, 2.08),
    part(0.0, 1.95, -1.72, 1.15, 0.62, 2.35),
];
const HELI: [Part; 5] = [
    part(0.0, 0.38, -0.95, 2.40, 0.76, 4.40),
    part(0.0, 1.57, -1.28, 3.00, 2.02, 5.04),
    part(0.0, 1.66, 2.36, 0.86, 1.00, 2.88),
    part(0.0, 2.24, 3.24, 1.52, 1.60, 1.12),
    part(0.0, 3.17, -0.92, 8.60, 0.26, 8.60),
];

#[derive(Clone, Copy)]
struct HullBox {
    centre: DVec3,
    half: DVec3,
    axes: DMat3,
    extent: DVec3,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Contact {
    pub fraction: f64,
    pub normal: DVec3,
    pub parked: bool,
}

impl HullBox {
    fn aligned(lo: DVec3, hi: DVec3) -> Self {
        let half = (hi - lo) * 0.5;
        Self { centre: (lo + hi) * 0.5, half, axes: DMat3::IDENTITY, extent: half }
    }

    fn reach(self, dir: DVec3) -> f64 {
        (self.axes.transpose() * dir).abs().dot(self.half)
    }

    fn sweep(self, other: Self, d: DVec3) -> Option<Contact> {
        let gap = other.centre - self.centre;
        if gap.abs().cmpgt(self.extent + other.extent + d.abs() + EPS).any() {
            return None;
        }

        let mut first: f64 = 0.0;
        let mut last: f64 = 1.0;
        let mut normal = DVec3::ZERO;
        let mut check = |axis: DVec3| {
            let square = axis.length_squared();
            if square < 1e-12 {
                return true;
            }
            let axis = axis / square.sqrt();
            let limit = self.reach(axis) + other.reach(axis);
            let delta = gap.dot(axis);
            let speed = d.dot(axis);
            if delta.abs() < limit - EPS {
                // Starting inside this slab. Only the time of exit matters.
                if speed.abs() > EPS {
                    last = last.min((delta + speed.signum() * limit) / speed);
                }
            } else {
                if delta * speed <= 0.0 || speed.abs() < EPS {
                    return false;
                }
                let near = ((delta.abs() - limit) / speed.abs()).max(0.0);
                if near >= first {
                    first = near;
                    normal = -axis * speed.signum();
                }
                last = last.min((delta.abs() + limit) / speed.abs());
            }
            first < last
        };
        let a = [self.axes.y_axis, self.axes.x_axis, self.axes.z_axis];
        let b = [other.axes.y_axis, other.axes.x_axis, other.axes.z_axis];
        for axis in a.into_iter().chain(b) {
            if !check(axis) {
                return None;
            }
        }
        // With two upright hulls the nine edge cross-products repeat axes.
        if a[0] != DVec3::Y || b[0] != DVec3::Y {
            for x in a {
                for y in b {
                    if !check(x.cross(y)) {
                        return None;
                    }
                }
            }
        }
        Some(Contact { fraction: first, normal, parked: false })
    }
}

impl Vehicle {
    fn hull(&self) -> impl Iterator<Item = HullBox> {
        let parts: &[Part] = match self.kind {
            Roadster => &SPORT,
            Rover => &TRUCK,
            Falcon => &JET,
            Kestrel => &HELI,
        };
        let axes = DMat3::from_quat(self.at.rotation());
        let pos = self.at.pos;
        parts.iter().map(move |part| HullBox { centre: pos + axes * part.centre, half: part.half, axes, extent: axes.abs() * part.half })
    }

    pub(super) fn overlaps(&self, (lo, hi): (DVec3, DVec3)) -> bool {
        let other = HullBox::aligned(lo, hi);
        self.hull().any(|b| b.sweep(other, DVec3::ZERO).is_some())
    }

    pub(super) fn ray(&self, from: DVec3, d: DVec3) -> Option<f64> {
        let eye = HullBox::aligned(from, from);
        self.hull().filter_map(|b| eye.sweep(b, d).map(|h| h.fraction)).min_by(f64::total_cmp)
    }

    pub(super) fn sweep(&self, w: &World, fleet: &Fleet, skip: usize, d: DVec3) -> Option<Contact> {
        let mut best = None;
        for a in self.hull() {
            let mut visit = |b: HullBox, parked: bool| {
                if let Some(h) = a.sweep(b, d)
                    && best.is_none_or(|old: Contact| h.fraction < old.fraction)
                {
                    best = Some(Contact { parked, ..h });
                }
            };
            let lo = a.centre - a.extent + d.min(DVec3::ZERO);
            let hi = a.centre + a.extent + d.max(DVec3::ZERO);
            physics::visit_solids(w, lo - EPS, hi + EPS, |l, h| visit(HullBox::aligned(l, h), false));
            for (i, v) in fleet.vehicles.iter().enumerate() {
                if i != skip && v.at.pos.distance_squared(self.at.pos) <= (15.0 + d.length()).powi(2) {
                    for b in v.hull() {
                        visit(b, true);
                    }
                }
            }
        }
        best
    }

    pub(super) fn clear(&self, w: &World, fleet: &Fleet, skip: usize) -> bool {
        self.sweep(w, fleet, skip, DVec3::ZERO).is_none()
    }
}

impl Fleet {
    pub(crate) fn blocks(&self, pos: Pos, state: State) -> bool {
        if self.is_empty() || !reg().solid(state) {
            return false;
        }
        let base = dvec3(pos.0 as f64, pos.1 as f64, pos.2 as f64);
        self.vehicles.iter().any(|v| {
            if v.at.pos.distance_squared(base) >= 100.0 {
                return false;
            }
            if reg().def(state).shape == block::Shape::Fence {
                // Include the rails that can join when the adjacent cell changes.
                return v.overlaps((base, base + dvec3(1.0, 1.5, 1.0)));
            }
            block::cuboids(state, 0).as_slice().iter().any(|c| {
                let p = |a: [i8; 3]| base + DVec3::from_array(a.map(|n| n as f64 / 8.0));
                v.overlaps((p(c.min), p(c.max)))
            })
        })
    }

    pub(crate) fn intersects(&self, bounds: (DVec3, DVec3)) -> bool {
        self.vehicles.iter().any(|v| v.at.pos.distance_squared(bounds.0) < 144.0 && v.overlaps(bounds))
    }

    /// Project each remaining move along the surface so that players can
    /// jump beside a door, walk along a roof, and slide around a bumper.
    pub(crate) fn guard_walk(&self, w: &World, body: physics::Body, from: DVec3, to: DVec3, contact: &mut physics::Contact) -> DVec3 {
        if self.is_empty() || from == to {
            return to;
        }
        let mut at = from;
        let mut d = to - from;
        for i in 0..3 {
            let (lo, hi) = body.bounds(at);
            let actor = HullBox::aligned(lo, hi);
            let near = self.vehicles.iter().filter(|v| v.at.pos.distance_squared(at) < 100.0);
            let hit = near
                .flat_map(|v| v.hull())
                .filter_map(|b| actor.sweep(b, d))
                .filter(|h| h.normal != DVec3::ZERO)
                .min_by(|a, b| a.fraction.total_cmp(&b.fraction));
            let Some(h) = hit else {
                if i == 0 {
                    return to;
                }
                at += d;
                break;
            };
            at += d * h.fraction;
            d *= 1.0 - h.fraction;
            d -= h.normal * d.dot(h.normal);
            contact.floor |= h.normal.y > 0.7;
            contact.ceiling |= h.normal.y < -0.7;
            contact.wall |= h.normal.y.abs() <= 0.7;
            if d.length_squared() < EPS * EPS {
                break;
            }
        }
        // An oblique hull can deflect the player into an adjacent wall.
        if body.stuck(w, at) { from } else { at }
    }
}

impl Sim {
    /// Walking into a parked hull is handled by guard_walk. Here the hull
    /// moves into a creature. Nudge it along with the bumper, respecting
    /// terrain, and use the relative speed for the impulse on a hard hit.
    pub(super) fn shunt_creatures(&mut self, v: &Vehicle) -> f64 {
        let travel = (v.at.pos - v.last.pos).with_y(0.0);
        let Some(direction) = travel.try_normalize() else { return 0.0 };
        let mut impact = 0.0_f64;
        let mut scratch = Vec::new();
        for i in (0..self.creatures.len()).rev() {
            let c = &mut self.creatures[i];
            if c.dead || c.pos.distance_squared(v.at.pos) > 100.0 || !c.kind.is_living() {
                continue;
            }
            let body = c.kind.traits().body;
            if !v.overlaps(body.bounds(c.pos)) {
                continue;
            }
            let speed = (v.vel - c.vel).dot(direction);
            if speed <= 0.0 {
                continue;
            }
            let (to, _) = body.slide(&self.world, c.pos, travel, false, &mut scratch);
            if !self.fleet.vehicles.iter().any(|other| other.serial != v.serial && other.overlaps(body.bounds(to))) {
                c.pos = to;
            }
            if speed > 8.0 && c.hurt <= 0.25 {
                impact = impact.max(speed * 0.55);
                let push = direction * speed.min(18.0) + DVec3::Y * 4.0;
                self.wound(i, (speed - 6.0) as f32, push, v.at.pos);
            }
        }
        impact
    }
}
