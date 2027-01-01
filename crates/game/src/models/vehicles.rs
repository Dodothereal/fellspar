//! Vehicles face -Z. The origin is at ground level between the axles.
use super::{O, Quat, Skin, Stage, Vec3, rgb, rx, ry, rz, sk, vec3};
use crate::render::actors::{WHOLE, all_faces};
use fellspar_core::{tex::Tex, vehicle::VehicleKind};
use glam::{Vec4, vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod armament;
mod falcon;
mod flight;
mod kestrel;
mod roadster;
mod rover;
mod wheel;

#[cfg(test)]
mod tests;

/// Angles are in radians. A default pose is parked, with the gear down.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub steer: f32,
    pub roll: f32,
    pub rotor: f32,
    pub power: f32,
    pub brake: bool,
    pub gear: f32,
    pub firing: f32,
    pub occupied: bool,
}

impl Default for Pose {
    fn default() -> Self {
        Self { steer: 0.0, roll: 0.0, rotor: 0.0, power: 0.0, brake: false, gear: 1.0, firing: 0.0, occupied: false }
    }
}

/// Local -Z outlet shared with the simulation. Port is -1, starboard is +1.
pub fn launch_port(kind: VehicleKind, side: f32) -> Vec3 {
    kind.launch_port(side as f64).as_vec3()
}

/// Kestrel uses one chin mount. The other three have paired muzzles.
pub fn cannon_port(kind: VehicleKind, side: f32) -> Vec3 {
    kind.cannon_port(side as f64).as_vec3()
}

#[derive(Clone, Copy)]
struct Detail {
    close: bool,
    near: bool,
    far: bool,
}

pub fn draw(s: &mut Stage, kind: VehicleKind, pose: &Pose) {
    // All parts use the same eye-relative distance, including the rotor tips.
    let d2 = s.distance_squared();
    let detail = Detail { close: d2 < 18.0 * 18.0, near: d2 < 32.0 * 32.0, far: d2 > 76.0 * 76.0 };
    match kind {
        VehicleKind::Roadster => roadster::draw(s, pose, detail),
        VehicleKind::Rover => rover::draw(s, pose, detail),
        VehicleKind::Falcon => falcon::draw(s, pose, detail),
        VehicleKind::Kestrel => kestrel::draw(s, pose, detail),
    }
}

// Shared workshop colours. Keep tints as RGB until they reach Stage.
const INK: u32 = 0x171C2C;
const GRAPHITE: u32 = 0x30394D;
const STEEL: u32 = 0x667990;
const ALLOY: u32 = 0xABBFD0;
const ICE: u32 = 0xD5F9FF;
const AMBER: u32 = 0xFFB343;
const SIDES: [f32; 2] = [-1.0, 1.0];

fn part(s: &mut Stage, c: Vec3, size: Vec3, colour: u32) {
    s.cube(c, size, sk(Skin::Plain), rgb(colour));
}

// Grilles, glass and dials use one complete tile, cut to the part.
// Long, narrow carbon members use world-scale weave instead.
fn panel(s: &mut Stage, c: Vec3, size: Vec3, skin: Skin, colour: u32) {
    s.push(c, size, all_faces(sk(skin)), rgb(colour), Vec4::new(0.0, 0.0, 1.0, 1.0), WHOLE);
}

// Bodywork keeps the same bevel, rivets and grain on a wing root as on a
// wing mirror. The tile is framed by the face instead of stretched to it.
const TEXELS: f32 = 1.5;

fn framed(s: &mut Stage, c: Vec3, size: Vec3, skin: Skin, colour: u32) {
    s.panel(c, size, sk(skin), rgb(colour), TEXELS, 0.0);
}

fn enamel(s: &mut Stage, c: Vec3, size: Vec3, colour: u32) {
    framed(s, c, size, Skin::Enamel, colour);
}

fn airframe(s: &mut Stage, c: Vec3, size: Vec3, colour: u32) {
    framed(s, c, size, Skin::Airframe, colour);
}

fn metal(s: &mut Stage, c: Vec3, size: Vec3, colour: u32) {
    framed(s, c, size, Skin::Machined, colour);
}

fn carbon(s: &mut Stage, c: Vec3, size: Vec3, colour: u32) {
    s.cube(c, size, sk(Skin::Carbon), rgb(colour));
}

fn vent(s: &mut Stage, c: Vec3, size: Vec3) {
    panel(s, c, size, Skin::Radiator, STEEL);
}

fn glass(s: &mut Stage, c: Vec3, size: Vec3) {
    // The glints on both sides of a thick box split apart at grazing
    // angles. Keep them on one thin sheet, with U along +Z on side glass.
    if size.x < size.z {
        decal(s, c, ry(-FRAC_PI_2), vec2(size.z, size.y), Skin::Canopy);
    } else {
        s.card(c, size.truncate(), sk(Skin::Canopy), !0);
    }
}

fn decal(s: &mut Stage, c: Vec3, turn: Quat, size: glam::Vec2, skin: Skin) {
    s.joint(c, turn, |s| s.card(O, size, sk(skin), !0));
}

fn console(s: &mut Stage, c: Vec3, size: Vec3) {
    panel(s, c, size, Skin::Console, 0xFFFFFF);
}

fn lens(s: &mut Stage, c: Vec3, size: Vec3, colour: u32, glow: f32) {
    s.push(c, size, all_faces(sk(Skin::Lens)), rgb(colour), Vec4::new(0.0, 0.0, 1.0, 1.0), WHOLE | ((glow * 255.0) as u32) << 8);
}

fn lamp(s: &mut Stage, c: Vec3, size: Vec3, colour: u32, glow: f32) {
    s.lamp(c, size, sk(Skin::Plain), rgb(colour), glow);
}

fn brake_light(s: &mut Stage, c: Vec3, size: Vec3, braking: bool) {
    let (colour, glow) = if braking { (0xFF4833, 1.0) } else { (0xC52039, 0.24) };
    lens(s, c, size, colour, glow);
}

fn plate(s: &mut Stage, c: Vec3, colour: u32, d: Detail) {
    part(s, c, vec3(0.393, 0.129, 0.039), colour);
    if d.near {
        part(s, c + vec3(-0.158, 0.0, 0.018), vec3(0.052, 0.121, 0.017), 0x386FAD);
        for x in [-0.078, -0.026, 0.063, 0.115] {
            part(s, c + vec3(x, 0.0, 0.018), vec3(0.029, 0.063, 0.018), GRAPHITE);
        }
    }
}

fn bar(s: &mut Stage, a: Vec3, b: Vec3, width: f32, colour: u32) {
    let d = b - a;
    s.joint((a + b) * 0.5, Quat::from_rotation_arc(Vec3::Y, d.normalize()), |s| {
        metal(s, O, vec3(width, d.length(), width), colour);
    });
}

/// Bucket seat with its origin on the cushion. The crew wear matching
/// helmets and a dark wraparound visor, visible through the cutout glass.
fn seat(s: &mut Stage, at: Vec3, trim: u32, occupied: bool, p: &Pose, d: Detail) {
    s.joint(at, Quat::IDENTITY, |s| {
        carbon(s, vec3(0.0, 0.235, 0.18), vec3(0.46, 0.52, 0.13), GRAPHITE);
        panel(s, vec3(0.0, 0.545, 0.20), vec3(0.31, 0.18, 0.12), Skin::Upholstery, GRAPHITE);
        if d.near {
            panel(s, vec3(0.0, -0.05, -0.045), vec3(0.46, 0.11, 0.48), Skin::Upholstery, GRAPHITE);
            panel(s, vec3(0.0, 0.24, 0.107), vec3(0.30, 0.42, 0.041), Skin::Upholstery, trim);
            for x in SIDES {
                panel(s, vec3(x * 0.21, 0.225, 0.085), vec3(0.082, 0.41, 0.12), Skin::Upholstery, trim);
                if d.close {
                    part(s, vec3(x * 0.107, 0.418, 0.076), vec3(0.077, 0.048, 0.026), INK);
                    if !occupied {
                        carbon(s, vec3(x * 0.103, 0.216, 0.064), vec3(0.047, 0.394, 0.025), GRAPHITE);
                        metal(s, vec3(x * 0.103, 0.092, 0.052), vec3(0.059, 0.061, 0.022), ALLOY);
                    }
                }
            }
        }
        if !occupied {
            return;
        }
        part(s, vec3(0.0, 0.19, -0.032), vec3(0.345, 0.38, 0.235), 0x384E65);
        for x in SIDES {
            part(s, vec3(0.19 * x, 0.285, -0.16), vec3(0.10, 0.105, 0.32), GRAPHITE);
            if d.near {
                part(s, vec3(0.174 * x, 0.292, -0.34), Vec3::splat(0.108), INK);
                part(s, vec3(0.103 * x, 0.26, -0.154), vec3(0.052, 0.23, 0.027), AMBER);
            }
        }
        s.joint(vec3(0.0, 0.533, -0.045), ry(0.5 * p.steer), |s| {
            enamel(s, O, vec3(0.305, 0.297, 0.29), 0xF9EDD3);
            part(s, vec3(0.0, 0.005, -0.103), vec3(0.319, 0.126, 0.125), 0x11223C);
            if d.near {
                part(s, vec3(0.0, 0.145, 0.0), vec3(0.078, 0.022, 0.299), trim);
                part(s, vec3(-0.035, 0.034, -0.167), vec3(0.19, 0.026, 0.012), 0x71DAEF);
                for x in SIDES {
                    metal(s, vec3(0.157 * x, -0.004, 0.045), vec3(0.045, 0.122, 0.108), STEEL);
                }
            }
        });
    });
}

/// Dash, instrument cluster and a steering yoke in front of the left seat.
fn dashboard(s: &mut Stage, at: Vec3, p: &Pose, d: Detail) {
    s.joint(at, Quat::IDENTITY, |s| {
        carbon(s, vec3(0.0, -0.082, -0.185), vec3(1.48, 0.23, 0.28), INK);
        part(s, vec3(-0.36, 0.047, -0.143), vec3(0.43, 0.092, 0.19), GRAPHITE);
        console(s, vec3(0.0, -0.033, -0.039), vec3(0.226, 0.147, 0.025));
        console(s, vec3(-0.36, 0.043, -0.043), vec3(0.292, 0.084, 0.023));
        if d.close {
            for x in SIDES {
                vent(s, vec3(x * 0.598, -0.024, -0.042), vec3(0.164, 0.085, 0.023));
                metal(s, vec3(x * 0.151, -0.076, -0.033), vec3(0.043, 0.043, 0.042), ALLOY);
            }
            carbon(s, vec3(0.0, -0.171, 0.192), vec3(0.193, 0.151, 0.505), GRAPHITE);
            metal(s, vec3(0.0, -0.064, 0.152), vec3(0.028, 0.108, 0.029), ALLOY);
            carbon(s, vec3(0.0, -0.011, 0.152), vec3(0.068, 0.056, 0.071), INK);
        }
        part(s, vec3(-0.36, -0.018, 0.018), vec3(0.079, 0.073, 0.14), GRAPHITE);
        s.joint(vec3(-0.36, 0.0, 0.091), rx(-0.38) * rz(2.2 * p.steer), |s| {
            metal(s, O, vec3(0.36, 0.052, 0.042), STEEL);
            part(s, O, vec3(0.115, 0.094, 0.075), INK);
            for x in SIDES {
                carbon(s, vec3(0.164 * x, 0.0, 0.0), vec3(0.047, 0.19, 0.057), INK);
            }
        });
    });
}
