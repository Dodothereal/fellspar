//! Player vehicles are permanent residents of a dimension. They are never
//! creature spawns, item stacks, recipes or drops.

mod combat;
mod demolition;
mod hull;
mod motion;
mod placement;
mod targeting;
#[cfg(test)]
mod tests;

use crate::physics;
use crate::player::{BODY, Mode, Player};
use crate::sim::{DT, Event, Sim};
use crate::world::World;
use glam::{DQuat, DVec3, dvec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

pub use combat::{Projectile, RELOAD, ROCKET_DELAY};
pub use placement::{Placement, Preview};
pub use targeting::Track;

/// Bound the cost of collision checks, even for an entire airfield.
pub const CAPACITY: usize = 64;
pub const ROTATION_SPEED: f64 = 15.0;
pub const STALL_SPEED: f64 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum VehicleKind {
    Roadster,
    Rover,
    Falcon,
    Kestrel,
}
use VehicleKind::*;

impl VehicleKind {
    pub const ALL: [Self; 4] = [Roadster, Rover, Falcon, Kestrel];

    pub fn name(self) -> &'static str {
        match self {
            Roadster => "Roadster",
            Rover => "Rover",
            Falcon => "Falcon",
            Kestrel => "Kestrel",
        }
    }

    pub fn aircraft(self) -> bool {
        matches!(self, Falcon | Kestrel)
    }

    pub fn rack(self) -> u8 {
        match self {
            Roadster => 2,
            Rover | Kestrel => 4,
            Falcon => 6,
        }
    }

    /// Local hardpoints shared by the voxel models and projectile sweeps.
    pub fn launch_port(self, side: f64) -> DVec3 {
        match self {
            Roadster => dvec3(0.78 * side, 0.97, -2.12),
            Rover => dvec3(0.77 * side, 1.44, -2.24),
            Falcon => dvec3(2.28 * side, 0.84, -1.28),
            Kestrel => dvec3(1.30 * side, 1.05, -2.0),
        }
    }

    pub fn cannon_port(self, side: f64) -> DVec3 {
        match self {
            Roadster => dvec3(0.715 * side, 0.385, -2.19),
            Rover => dvec3(0.72 * side, 0.55, -2.39),
            Falcon => dvec3(0.525 * side, 1.036, -3.087),
            Kestrel => dvec3(0.0, 0.91, -3.8),
        }
    }

    pub fn size(self) -> DVec3 {
        match self {
            Roadster => dvec3(2.2, 1.45, 4.4),
            Rover => dvec3(2.4, 2.15, 4.8),
            Falcon => dvec3(8.0, 2.8, 10.0),
            Kestrel => dvec3(3.0, 3.3, 7.6),
        }
    }

    pub fn top_speed(self) -> f64 {
        match self {
            Roadster => 32.0,
            Rover => 20.0,
            Falcon => 54.0,
            Kestrel => 26.0,
        }
    }

    fn tyre(self) -> f64 {
        match self {
            Roadster => 0.35,
            Rover => 0.50,
            _ => 0.28,
        }
    }

    /// Keep a full column guard around the longest overhang and rotor arc.
    fn ready(self, w: &World, p: DVec3) -> bool {
        let r = if self.aircraft() { 7 } else { 4 };
        let q = p.floor().as_ivec3();
        [-r, r].into_iter().all(|i| [-r, r].into_iter().all(|j| w.ready(q.x + i, q.z + j)))
    }
}

/// All control demands are held until the next movement step. Mouse
/// displacement is integrated separately so it is never scaled by frame time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub throttle: f64,
    pub steering: f64,
    pub up: bool,
    pub down: bool,
    pub boost: bool,
    pub primary: bool,
    pub secondary: bool,
    pub horn: bool,
    /// Bypass the seeker, even with a target under the crosshair.
    pub direct: bool,
    /// Eye and sight line of the active camera. Allows a raised chase view
    /// and a nose view to use the same weapon convergence.
    pub aim: Option<(DVec3, DVec3)>,
    /// Cosine of the largest cone visible inside the active zoom and HUD.
    pub min_alignment: f64,
}

#[derive(Clone, Copy, Debug)]
pub enum Effect {
    Deploy(DVec3),
    Door { kind: VehicleKind, entering: bool },
    Reload,
    Horn,
    Bump { at: DVec3, strength: f32 },
    Locked,
    Fire { at: DVec3, rocket: bool },
    Impact { at: DVec3, rocket: bool, hit: bool, removed: u16, material: crate::block::State },
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Transform {
    /// Origin is the point midway between the tyre or skid contact patches.
    pub pos: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    pub bank: f64,
}

impl Transform {
    pub fn rotation(self) -> DQuat {
        DQuat::from_rotation_y(-self.yaw) * DQuat::from_rotation_x(self.pitch) * DQuat::from_rotation_z(self.bank)
    }

    pub fn point(self, local: DVec3) -> DVec3 {
        self.pos + self.rotation() * local
    }

    pub fn nose(self) -> DVec3 {
        self.rotation() * DVec3::NEG_Z
    }
}

fn angle(d: f64) -> f64 {
    (d + PI).rem_euclid(TAU) - PI
}

fn horizontal(yaw: f64) -> DVec3 {
    let (s, c) = yaw.sin_cos();
    dvec3(s, 0.0, -c)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Vehicle {
    pub kind: VehicleKind,
    pub at: Transform,
    #[serde(skip)]
    last: Transform,
    pub vel: DVec3,
    pub grounded: bool,
    pub power: f64,
    pub steer: f64,
    pub roll: f64,
    pub rotor: f64,
    pub gear: f64,
    pub heat: f64,
    pub overheated: bool,
    pub reload: f64,
    pub rockets: u8,
    /// Stable while a shot is in the air, even after a swap-remove.
    #[serde(skip)]
    serial: u64,
    pub brake: bool,
    pub boost: bool,
    pub firing: f64,
    cooldown: f64,
    #[serde(skip)]
    horn: f64,
    starboard: bool,
    #[serde(skip)]
    bump_delay: f64,
    #[serde(skip)]
    pub waiting: bool,
}

impl Vehicle {
    fn parked(kind: VehicleKind, pos: DVec3, yaw: f64) -> Self {
        let at = Transform { pos, yaw, ..Default::default() };
        Self {
            kind,
            at,
            last: at,
            vel: DVec3::ZERO,
            grounded: true,
            power: 0.0,
            steer: 0.0,
            roll: 0.0,
            rotor: 0.0,
            gear: 1.0,
            heat: 0.0,
            overheated: false,
            reload: 0.0,
            rockets: kind.rack(),
            serial: 0,
            horn: 0.0,
            brake: false,
            boost: false,
            firing: 0.0,
            cooldown: 0.0,
            starboard: false,
            bump_delay: 0.0,
            waiting: false,
        }
    }

    pub fn pose(&self, t: f64) -> Transform {
        let a = self.last;
        let b = self.at;
        Transform {
            pos: a.pos.lerp(b.pos, t),
            yaw: a.yaw + angle(b.yaw - a.yaw) * t,
            pitch: a.pitch + (b.pitch - a.pitch) * t,
            bank: a.bank + (b.bank - a.bank) * t,
        }
    }

    pub fn forward_speed(&self) -> f64 {
        self.vel.dot(horizontal(self.at.yaw))
    }

    pub fn slip(&self) -> f64 {
        if self.grounded && !self.kind.aircraft() { self.vel.dot(horizontal(self.at.yaw).cross(DVec3::Y)).abs() } else { 0.0 }
    }

    fn stop(&mut self) {
        self.vel = DVec3::ZERO;
        self.brake = false;
        self.boost = false;
        self.steer = 0.0;
        self.power = 0.0;
        self.waiting = false;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fleet {
    vehicles: Vec<Vehicle>,
    seat: Option<usize>,
    /// Like arrows, rounds in flight expire at a world transition.
    #[serde(skip)]
    shots: Vec<Projectile>,
    #[serde(skip)]
    track: Option<Track>,
    #[serde(skip)]
    serial: u64,
}

impl Fleet {
    pub fn is_empty(&self) -> bool {
        self.vehicles.is_empty()
    }

    pub fn vehicles(&self) -> &[Vehicle] {
        &self.vehicles
    }

    /// A travelling player needs standing room even if their last arrival
    /// point has become a parking space in the meantime.
    pub fn room_to_land(&self, feet: DVec3) -> bool {
        !self.intersects(BODY.bounds(feet))
    }

    pub fn room_for_ledge(&self, floor: DVec3) -> bool {
        !self.intersects((floor - dvec3(1.0, 0.0, 1.0), floor + dvec3(2.0, 3.0, 2.0)))
    }

    pub fn shots(&self) -> &[Projectile] {
        &self.shots
    }

    pub fn track(&self) -> Option<Track> {
        self.track
    }

    pub fn occupied(&self, i: usize) -> bool {
        self.seat == Some(i)
    }

    pub fn current(&self) -> Option<&Vehicle> {
        self.vehicles.get(self.seat?)
    }

    /// Atlas crossings keep other realms in memory. Apply the same boundary
    /// as a save on disk so returning cannot resume a shot or target lock.
    pub(crate) fn snapshot(&self) -> Self {
        Self { vehicles: self.vehicles.clone(), seat: self.seat, ..Self::default() }
    }

    pub(crate) fn resume(&mut self, player: &Player) {
        // A dead player's save can restore at home instead of in the seat.
        if self.current().is_none_or(|v| v.at.pos.distance_squared(player.pos) > 0.01) {
            self.seat = None;
        }
        for v in &mut self.vehicles {
            self.serial += 1;
            v.serial = self.serial;
            v.last = v.at;
        }
    }

    pub fn abandon(&mut self) {
        self.track = None;
        if let Some(i) = self.seat.take() {
            self.vehicles[i].stop();
        }
    }
}

impl Sim {
    /// Fixed-rate movement, just like walking. The player supplies the aim
    /// and the vehicle supplies the actual position for streaming and saves.
    pub fn drive(&mut self, controls: Controls, dt: f64) {
        let Some(i) = self.fleet.seat else { return };
        if self.player.dead {
            self.fleet.abandon();
            return;
        }
        let mut v = self.fleet.vehicles[i];
        v.last = v.at;
        v.waiting = !v.kind.ready(&self.world, v.at.pos);
        if !v.waiting {
            let terrain = v.advance(&self.world, &self.fleet, i, &mut self.player, controls, dt);
            let impact = terrain.max(self.shunt_creatures(&v));
            if impact > 4.0 && v.bump_delay <= 0.0 {
                v.bump_delay = 0.42;
                self.events.push(Event::Vehicle(Effect::Bump { at: v.at.pos, strength: (impact / 22.0).min(1.0) as f32 }));
            }
            v.bump_delay -= dt;
            self.drive_weapons(&mut v, controls, dt);
        }
        self.fleet.vehicles[i] = v;
        let p = &mut self.player;
        p.last = v.last.pos;
        p.pos = v.at.pos;
        p.peak = p.pos.y;
        p.vel = v.vel;
        p.contact.floor = v.grounded;
        p.wading = BODY.fluid(&self.world, p.pos).map(|(f, _)| f);
        let eye = p.eye();
        let k = eye.floor().as_ivec3();
        p.eyes_in = physics::fluid_top(&self.world, k.x, k.y, k.z).filter(|(_, top)| *top > eye.y).map(|(f, _)| f);
    }

    pub(crate) fn tick_fleet(&mut self) {
        if self.player.dead {
            self.fleet.abandon();
        }
        self.parked_gravity();
        self.advance_shots();
    }
}
