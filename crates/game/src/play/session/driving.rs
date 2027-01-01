//! Player-facing vehicle state. Placement, input latches and the camera
//! are deliberately transient, independent of the saved vehicle motion.

mod draw;
mod effects;

use super::*;
use fellspar_core::physics::solid_ray;
use fellspar_core::vehicle::{Controls, Effect, Placement, Vehicle, VehicleKind::*};
use glam::dvec3;

#[derive(Default)]
pub struct Driving {
    pub plan: Option<Placement>,
    pub controls: Controls,
    pub trigger: [bool; 3],
    pub nose: bool,
    pub direct: bool,
    pub orbit: Vec2,
    pub hold: f32,
    pub hit: f32,
    pub blast: (u16, f32),
    puffs: f32,
}

impl Driving {
    pub fn release(&mut self) {
        self.controls = Controls::default();
        self.trigger = [false; 3];
        self.plan = None;
    }
}

pub(super) struct View {
    pub eye: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    hide_model: bool,
}

impl View {
    fn direction(&self) -> DVec3 {
        let (sy, cy) = (self.yaw as f64).sin_cos();
        let (sp, cp) = (self.pitch as f64).sin_cos();
        dvec3(sy * cp, sp, -cy * cp)
    }
}

impl Session {
    pub(in crate::play) fn vehicle_focus(&self) -> bool {
        self.ride.plan.is_some() || self.sim.fleet.current().is_some() || self.sim.vehicle_target().is_some()
    }

    /// Inscribe the acquisition cone in the projected HUD after zoom.
    /// This also holds with the Falcon banked and in narrow windows.
    pub(in crate::play) fn sight_limit(&self, set: &Settings, size: Vec2) -> f64 {
        let fov = self.zoom.fov((set.fov * self.lens).to_radians(), set.magnification);
        let span = ((size.min_element() - 2.0 * 35.0) / size.y).max(0.0);
        let slope = f64::from((0.5 * fov).tan() * span);
        (1.0 + slope * slope).sqrt().recip()
    }

    pub(super) fn pilot_step(&mut self) {
        let mut c = self.ride.controls;
        let [primary, secondary, horn] = std::mem::take(&mut self.ride.trigger);
        c.primary |= primary;
        c.secondary |= secondary;
        c.horn |= horn;
        if let Some(view) = self.vehicle_camera(1.0) {
            c.aim = Some((view.eye, view.direction()));
        }
        self.sim.drive(c, MOVE_DT);
    }

    pub(super) fn vehicle_camera(&self, k: f64) -> Option<View> {
        let v = self.sim.fleet.current()?;
        let p = &self.sim.player;
        let pose = v.pose(k);
        let (height, distance, lift) = match v.kind {
            Roadster => (0.92, 7.30, 1.33),
            Rover => (1.25, 8.15, 1.48),
            Falcon => (1.26, 13.25, 3.65),
            Kestrel => (1.48, 12.35, 3.35),
        };
        let mut view = View {
            eye: pose.point(dvec3(0.0, height, 0.0)),
            yaw: pose.yaw as f32,
            pitch: pose.pitch as f32,
            roll: 0.0,
            hide_model: self.ride.nose,
        };
        if v.kind.aircraft() {
            if v.kind == Kestrel {
                view.yaw = p.yaw;
                view.pitch = p.pitch;
            } else {
                view.roll = -pose.bank as f32 * 0.20;
            }
        } else {
            view.yaw += self.ride.orbit.x;
            view.pitch = self.ride.orbit.y;
        }
        if self.ride.nose {
            // Look over the actual bonnet or radome. The helicopter's
            // gimballed sight can look straight down past its nose.
            let (y, z) = match v.kind {
                Roadster => (1.24, -0.98),
                Rover => (1.78, -1.12),
                Falcon => (2.12, -3.02),
                Kestrel => (1.72, -3.24),
            };
            if v.kind == Falcon {
                view.roll = -pose.bank as f32 * 0.92;
            }
            let at = pose.point(dvec3(0.0, y, z));
            view.eye = boom(&self.sim.world, view.eye, at - view.eye);
            view.hide_model =
                v.kind == Kestrel || view.eye.distance_squared(at) > 0.001 || self.ride.orbit.x.abs() > 1.1 || self.ride.orbit.y < -0.30;
            return Some(view);
        }

        view.pitch -= match v.kind {
            Falcon => 0.085,
            Kestrel => 0.145,
            _ => 0.14,
        };
        let forward = view.direction();
        let up = forward.cross(DVec3::Y).normalize_or_zero().cross(forward);
        let arm = -forward * distance + up * lift;
        let near = boom(&self.sim.world, view.eye, arm);
        // If a wall forces the eye into the cabin, switch to the unobstructed
        // forward view instead of showing the inside of a tyre or helmet.
        view.hide_model = near.distance(view.eye) < v.kind.size().z * 0.56 + 0.8;
        view.eye = near;
        Some(view)
    }
}

/// Keep a little room for the near plane at the end of the chase boom.
fn boom(w: &World, from: DVec3, arm: DVec3) -> DVec3 {
    let len = arm.length();
    if len < 0.001 {
        return from;
    }
    let dir = arm / len;
    let side = dir.cross(DVec3::Y).normalize_or_zero() * 0.14;
    let up = side.cross(dir);
    let mut distance = len;
    for offset in [DVec3::ZERO, side, -side, up, -up] {
        if let Some(h) = solid_ray(w, from + offset, dir, distance) {
            distance = (h.distance - 0.20).max(0.0);
        }
    }
    from + dir * distance
}
