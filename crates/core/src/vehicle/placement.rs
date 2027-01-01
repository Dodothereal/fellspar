//! Catalogue placement is a one-shot action, not an item. Every commit
//! repeats the mode, sight and clearance checks used for its preview.

use super::*;
use crate::block::id;
use crate::chunk::{Y_MAX, Y_MIN};
use crate::worldgen::Dimension;

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub kind: VehicleKind,
    /// Eighth turns relative to the direction of view.
    pub turns: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Preview {
    pub vehicle: Vehicle,
    pub issue: Option<&'static str>,
}

impl Sim {
    pub fn preview_vehicle(&self, plan: Placement) -> Preview {
        let p = &self.player;
        let kind = plan.kind;
        let yaw = p.yaw as f64;
        let facing = angle(yaw + plan.turns as f64 * PI * 0.25);
        let eye = p.eye();
        let ahead = horizontal(yaw);
        let hit = physics::solid_ray(&self.world, eye, p.look(), 22.0);
        let reach = if kind.aircraft() { 10.0 } else { 6.0 };
        let target = hit.filter(|h| h.face == 2).map_or(eye + ahead * reach, |h| h.point);
        let floor = physics::solid_ray(&self.world, target + DVec3::Y * 0.1, DVec3::NEG_Y, 8.0);
        let airborne = kind.aircraft() && p.flying && hit.is_none() && floor.is_none();
        let mut v = Vehicle::parked(kind, floor.map_or(target, |h| h.point), facing);
        if airborne {
            v.grounded = false;
            v.power = 0.64;
            if kind == Falcon {
                v.vel = horizontal(facing) * 32.0;
                v.gear = 0.0;
            }
        }
        let issue = if p.mode != Mode::Shape || p.dead || self.fleet.current().is_some() {
            Some("Choose vehicles on foot in Shape mode.")
        } else if self.fleet.vehicles.len() >= CAPACITY {
            Some("Fleet full. Point at a parked vehicle and press Shift + V to remove it.")
        } else if !kind.ready(&self.world, v.at.pos) {
            Some("Waiting for the ground to load.")
        } else if v.at.pos.y <= (Y_MIN + 2) as f64
            || v.at.pos.y > (Y_MAX - 6) as f64
            || (self.dimension() == Dimension::Aether && v.at.pos.y <= -30.0)
        {
            Some("Outside the flight area.")
        } else if floor.is_none() && !airborne {
            Some("Aim at dry ground within 22 blocks.")
        } else if v.overlaps(p.body().bounds(p.pos)) {
            Some("Aim a little farther away.")
        } else if !v.clear(&self.world, &self.fleet, usize::MAX) {
            Some("Leave room on all sides or rotate with Q.")
        } else if self.creatures.iter().any(|c| {
            !c.dead && c.kind.is_living() && c.pos.distance_squared(v.at.pos) < 100.0 && v.overlaps(c.kind.traits().body.bounds(c.pos))
        }) {
            Some("A creature is in the way.")
        } else if BODY.fluid(&self.world, v.at.pos).is_some() {
            Some("Choose a dry landing spot.")
        } else if !airborne && !v.stable(&self.world) {
            Some("Find a more level patch of ground.")
        } else if !visible(&self.world, eye, v.at.pos + DVec3::Y * 0.85) {
            Some("Choose a spot you can see.")
        } else {
            None
        };
        Preview { vehicle: v, issue }
    }

    pub fn deploy_vehicle(&mut self, plan: Placement, board: bool) -> Result<(), &'static str> {
        let preview = self.preview_vehicle(plan);
        if let Some(reason) = preview.issue {
            return Err(reason);
        }
        let mut v = preview.vehicle;
        if !board && !v.grounded {
            return Err("Right-click to start in flight.");
        }
        self.fleet.serial += 1;
        v.serial = self.fleet.serial;
        let i = self.fleet.vehicles.len();
        self.fleet.vehicles.push(v);
        self.events.push(Event::Vehicle(Effect::Deploy(v.at.pos)));
        if board {
            self.take_seat(i);
        }
        Ok(())
    }

    /// The same occluded pick drives the boarding prompt and the action.
    pub fn vehicle_target(&self) -> Option<usize> {
        if self.fleet.is_empty() || self.fleet.seat.is_some() || self.player.dead {
            return None;
        }
        let p = &self.player;
        let reach = physics::solid_ray(&self.world, p.eye(), p.look(), 7.0).map_or(7.0, |h| h.distance);
        self.fleet
            .vehicles
            .iter()
            .enumerate()
            .filter(|(_, v)| v.at.pos.distance_squared(p.pos) < 15.0 * 15.0)
            .filter_map(|(i, v)| v.ray(p.eye(), p.look() * reach).map(|t| (i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub fn board_vehicle(&mut self, remove: bool) -> Result<(), &'static str> {
        let i = self.vehicle_target().ok_or("Point at a nearby vehicle.")?;
        if remove {
            if self.player.mode != Mode::Shape {
                return Err("Only Shape can remove vehicles.");
            }
            let kind = self.fleet.vehicles.swap_remove(i).kind;
            self.events.push(Event::Vehicle(Effect::Door { kind, entering: false }));
        } else {
            self.take_seat(i);
        }
        Ok(())
    }

    fn take_seat(&mut self, index: usize) {
        self.rest();
        self.draw = 0.0;
        self.fleet.seat = Some(index);
        let v = &self.fleet.vehicles[index];
        self.player.relocate(v.at.pos);
        self.player.yaw = v.at.yaw as f32;
        self.player.pitch = v.at.pitch as f32;
        self.player.flying = false;
        self.events.push(Event::Vehicle(Effect::Door { kind: v.kind, entering: true }));
    }

    pub fn leave_vehicle(&mut self) -> Result<(), &'static str> {
        let Some(v) = self.fleet.current().copied() else { return Ok(()) };
        let shape = self.player.mode == Mode::Shape;
        let afloat = BODY.fluid(&self.world, v.at.pos).is_some_and(|(f, _)| f == id::WATER);
        if !shape && ((!v.grounded && !afloat) || v.vel.length() > 5.0) {
            return Err("Land and slow down before getting out.");
        }
        let (pos, fly) = self.exit_spot(&v, shape).ok_or("Both exits are blocked. Move to a clear spot.")?;
        self.fleet.abandon();
        let p = &mut self.player;
        p.relocate(pos);
        p.flying = fly;
        // Look back at the door, ready to board again.
        let delta = v.at.pos + DVec3::Y * (v.kind.size().y * 0.48) - p.eye();
        p.yaw = delta.x.atan2(-delta.z) as f32;
        p.pitch = delta.y.atan2(delta.with_y(0.0).length()) as f32;
        self.events.push(Event::Vehicle(Effect::Door { kind: v.kind, entering: false }));
        Ok(())
    }

    fn exit_spot(&self, v: &Vehicle, shape: bool) -> Option<(DVec3, bool)> {
        let mut backup = None;
        let front = horizontal(v.at.yaw);
        let side = front.cross(DVec3::Y);
        let size = v.kind.size();
        let centre = v.at.pos + DVec3::Y * 1.1;
        let mut scratch = Vec::new();
        for (dir, distance) in [(-side, size.x / 2.0), (side, size.x / 2.0), (-front, size.z / 2.0), (front, size.z / 2.0)] {
            for gap in [0.94, 1.65] {
                let feet = v.at.pos + dir * (distance + gap);
                for lift in [0.0, 1.0] {
                    let at = feet + DVec3::Y * lift;
                    if !self.world.ready(at.x.floor() as i32, at.z.floor() as i32)
                        || BODY.stuck(&self.world, at)
                        || !visible(&self.world, centre, at + DVec3::Y * 1.1)
                    {
                        continue;
                    }
                    let (floor, hit) = BODY.slide(&self.world, at, DVec3::NEG_Y * 2.35, false, &mut scratch);
                    // A car floating in deep water has no dry floor nearby.
                    // Stay at the surface when stepping out to swim.
                    let swim = BODY.fluid(&self.world, at).is_some_and(|(f, _)| f == id::WATER);
                    let pos = if hit.floor && !swim { floor } else { at };
                    let bounds = BODY.bounds(pos);
                    if self.fleet.intersects(bounds)
                        || self.creatures.iter().any(|c| {
                            if !c.kind.is_living() || c.dead {
                                return false;
                            }
                            let (lo, hi) = c.kind.traits().body.bounds(c.pos);
                            lo.cmplt(bounds.1).all() && hi.cmpgt(bounds.0).all()
                        })
                    {
                        continue;
                    }
                    if hit.floor && BODY.fluid(&self.world, pos).is_none() {
                        return Some((pos, false));
                    }
                    if swim && backup.is_none() {
                        backup = Some((pos, false));
                    }
                    if shape && backup.is_none() {
                        backup = Some((pos, true));
                    }
                }
            }
        }
        // A narrow garage can leave all doors blocked. Try the roof last
        // when there is space overhead and no solid block in the way.
        let roof = v.at.pos + DVec3::Y * (size.y + 0.05);
        if backup.is_none()
            && v.grounded
            && !BODY.stuck(&self.world, roof)
            && !self.fleet.intersects(BODY.bounds(roof))
            && visible(&self.world, centre, roof + DVec3::Y)
        {
            return Some((roof, false));
        }
        backup
    }
}

fn visible(w: &World, from: DVec3, to: DVec3) -> bool {
    let d = to - from;
    physics::solid_ray(w, from, d, d.length()).is_none()
}

impl Vehicle {
    fn stable(&self, w: &World) -> bool {
        let size = self.kind.size();
        let width = if self.kind.aircraft() { 0.8 } else { size.x * 0.36 };
        let length = size.z * 0.26;
        let mut supported = 0;
        for x in [-width, width] {
            for z in [-length, length] {
                let p = self.at.point(dvec3(x, 0.25, z));
                if physics::solid_ray(w, p, DVec3::NEG_Y, 1.45).is_some() {
                    supported += 1;
                }
            }
        }
        supported >= 3
    }
}
