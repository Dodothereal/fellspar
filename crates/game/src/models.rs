//! How each creature is put together and how it moves.
//!
//! Bodies face -Z with the origin at their feet, in blocks.

use crate::paint::{items::Skin, skin_layer};
use crate::render::actors::{Stage, rgb};
use cladding::Cladding;
use fellspar_core::creature::{Creature, Kind, Mood};
use fellspar_core::sim::DT;
use fellspar_core::tex::Tex;
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod cladding;
mod sentinels;
mod sovereigns;
mod moonwake;
mod kilnheart;
mod wildlife;
mod bramblehart;
mod frostfox;
mod sailwing;
mod ribbonray;
pub mod vehicles;
use wildlife::{Gait, bend, ease, limb, pulse};

fn sk(s: Skin) -> u32 {
    skin_layer(s)
}
fn tx(t: Tex) -> u32 {
    t as u32
}
fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
fn ry(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
fn rz(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}
const O: Vec3 = Vec3::ZERO;

/// Everything a pose depends on.
#[derive(Default)]
pub struct Pose {
    /// Animation clock, offset so a flock born together won't move in unison.
    pub age: f32,
    /// Horizontal distance walked, always increasing even when backing away.
    pub stride: f32,
    /// Direction the ground moves in local XZ. Zero defaults to straight ahead.
    pub track: Vec2,
    /// 0 standing, 1 at full speed.
    pub pace: f32,
    pub pitch: f32,
    /// Blend from a planted stance to flight over a takeoff or landing tick.
    pub air: f32,
    pub attention: f32,
    pub hunting: bool,
    /// Brace, strike, and delayed follow-through overlap at the joints.
    pub ready: f32,
    pub lunge: f32,
    pub follow: f32,
    pub recoil: f32,
    pub windup: f32,
    pub fury: f32,
    pub seed: u32,
}

impl Pose {
    pub fn of(c: &Creature, alpha: f32) -> Pose {
        // Phase follows the same segment as the rendered root, even if a
        // wall cut the step short. Only blend velocity for posture and bearing.
        let dt = DT as f32;
        let lag = (1.0 - alpha) * dt;
        let travel = (c.pos - c.last).with_y(0.0).length() as f32;
        let velocity = c.last_vel.lerp(c.vel.as_vec3(), alpha);
        let speed = velocity.with_y(0.0).length();
        let k = c.kind;
        let track = if speed > 0.001 && !matches!(k, Kind::Arrow | Kind::Barb | Kind::Glimmerfin | Kind::Lanternmoth | Kind::Gloam | Kind::Tuftling) {
            let delta = (c.yaw - c.last_yaw + PI).rem_euclid(TAU) - PI;
            let (sin, cos) = (c.last_yaw + delta * alpha).sin_cos();
            vec2(-velocity.x * cos - velocity.z * sin, velocity.x * sin - velocity.z * cos) / speed
        } else {
            Vec2::ZERO
        };
        let pitch = match k {
            Kind::Arrow | Kind::Barb => c.pitch,
            Kind::Glimmerfin | Kind::Ribbonray => (velocity.y * 0.42).clamp(-0.44, 0.44),
            Kind::Sailwing => (velocity.y * 0.18).clamp(-0.48, 0.46),
            Kind::Lanternmoth => (velocity.y * 0.23).clamp(-0.23, 0.23),
            // Hold the incoming angle through the landing tick. The air
            // blend releases it, so folding doesn't restart at touchdown.
            _ => {
                let rise = if c.contact.floor { c.last_vel.y } else { velocity.y };
                (rise * 0.045).clamp(-0.25, 0.25)
            }
        };
        // At the apex vertical velocity may be exactly zero for one tick.
        let air = if c.contact.floor {
            if c.last_vel.y < 0.0 { 1.0 - ease(alpha) } else { 0.0 }
        } else if c.last_vel.y == 0.0 && c.vel.y > 0.0 {
            ease(alpha)
        } else if c.age == 0.0 && velocity.y == 0.0 {
            0.0
        } else {
            1.0
        };
        let hunting = c.mood == Mood::Hunt;
        // The thrower's cooldown is random. The event clock starts on the
        // throw itself, just as it does on a bite, swipe or slam.
        let (hit, hold, end) = match k {
            Kind::Colossus | Kind::Bellkeeper | Kind::Sunspindle => (0.13, 0.21, 0.67),
            Kind::Elderbloom | Kind::Stormcrown => (0.15, 0.28, 0.78),
            Kind::Moonwake => (0.24, 0.43, 1.15),
            Kind::Kilnheart => (0.16, 0.36, 0.85),
            Kind::Thornback | Kind::Glasswing => (0.06, 0.16, 0.48),
            Kind::Thornling => (0.08, 0.12, 0.42),
            _ => (0.055, 0.09, 0.32),
        };
        let t = c.attack_age + alpha * dt;
        let ready = if !hunting {
            0.0
        } else if t < hit {
            1.0 - ease(t / hit)
        } else if c.cooldown > 0.0 {
            ease(1.0 - (c.cooldown + lag) / (end * 0.8))
        } else {
            1.0
        };
        let recoil = if c.hurt > 0.0 { pulse(0.45 - c.hurt + alpha * dt, 0.065, 0.085, 0.37) } else { 0.0 };
        let seed = if k.is_living() { c.appearance } else { 0 };
        Pose {
            age: (c.age - lag).max(0.0) + (seed >> 16) as f32 * (11.0 / 65536.0),
            stride: (c.stride - travel * (1.0 - alpha)).max(0.0),
            track,
            pace: (speed / (k.traits().speed as f32).max(0.1)).min(1.3),
            pitch,
            air,
            attention: ease(c.attention_at(alpha * dt)),
            hunting,
            ready,
            lunge: pulse(t, hit, hold, end),
            follow: pulse(t - hit * 0.45, hit * 1.18, hold, end),
            recoil,
            windup: c.vigil.as_deref().map_or(0.0, |d| d.windup(alpha)),
            fury: c.vigil.as_deref().map_or(0.0, |d| d.fury()),
            seed,
        }
    }

    fn rest(&self) -> f32 {
        (1.0 - ease(self.pace * 3.0)) * (1.0 - self.air) * (1.0 - self.recoil) * (1.0 - self.attention)
    }
}

pub fn draw(s: &mut Stage, k: Kind, p: &Pose) {
    match k {
        Kind::Mossback => mossback(s, p),
        Kind::Tuftling => tuftling(s, p),
        Kind::Stiltstrider => stiltstrider(s, p),
        Kind::Glimmerfin => glimmerfin(s, p),
        Kind::Lanternmoth => lanternmoth(s, p),
        Kind::Gloam => gloam(s, p),
        Kind::Shardback => shardback(s, p),
        Kind::Thornling => thornling(s, p),
        Kind::Cinderhound => cinderhound(s, p),
        Kind::Colossus => colossus(s, p),
        Kind::Bramblehart => bramblehart::draw(s, p),
        Kind::Frostfox => frostfox::draw(s, p),
        Kind::Sailwing => sailwing::draw(s, p),
        Kind::Ribbonray => ribbonray::draw(s, p),
        Kind::Thornback | Kind::Glasswing | Kind::Bellkeeper => sentinels::draw(s, k, p),
        Kind::Elderbloom | Kind::Sunspindle | Kind::Stormcrown => sovereigns::draw(s, k, p),
        Kind::Moonwake => moonwake::draw(s, p),
        Kind::Kilnheart => kilnheart::draw(s, p),
        Kind::Arrow | Kind::Barb => missile(s, k, p),
        Kind::Drop | Kind::Falling => {}
    }
}

// The stage is eye-relative. Omit small accents on distant flocks and
// schools, retaining the silhouettes, wing beats and luminous markings.
fn close(s: &Stage) -> bool {
    s.distance_squared() < 28.0 * 28.0
}

fn mossback(s: &mut Stage, p: &Pose) {
    let hide = rgb(0x809572);
    let pale = rgb(0xE2CC93);
    let gait = Gait::new(p, 1.04, 0.73);
    let breath = (p.age * 1.4).sin();
    let graze = p.rest() * ease(((p.age * 0.68).sin() - 0.42) / 0.58);
    // The shell tips towards the foot that just took the load. The neck
    // tucks under the front plate on a hit, away from a grazing pose.
    let height = 0.56 + breath * 0.012 + gait.rise * 0.026 - graze * 0.042 - p.recoil * 0.035;
    let center = vec3(-0.027 * gait.sway, height, 0.0);
    let tilt = p.pitch * p.air * 0.60 - graze * 0.067 + gait.drive * 0.034;
    let shell = rz(gait.sway * 0.048) * rx(tilt);
    for (x, z, phase) in [(-0.40, -0.46, 0.0), (0.40, -0.46, 0.5), (-0.40, 0.48, 0.25), (0.40, 0.48, 0.75)] {
        let (step, toe) = gait.foot(phase, 0.105);
        let ankle = vec3(x, 0.106, z) + step + vec3(0.0, 0.052, p.pitch * 0.47 - z * 0.14) * p.air;
        limb(s, center + shell * vec3(x, 0.0, z), ankle, 0.29, 0.28, sk(Skin::Pelt), hide);
        s.joint(ankle, rx(0.42 * toe), |s| {
            s.cube(vec3(0.0, -0.041, -0.03), vec3(0.32, 0.13, 0.36), sk(Skin::Plain), rgb(0x484035));
        });
    }
    s.joint(center, shell, |s| {
        s.cube(vec3(0.0, 0.0, 0.0), vec3(1.14, 0.36, 1.50), sk(Skin::Pelt), hide);
        // Stacked shell plates under a living garden
        s.cube(vec3(0.0, 0.26, 0.04), vec3(1.34, 0.30, 1.66), sk(Skin::Shell), !0);
        s.cube(vec3(0.0, 0.50, 0.06), vec3(1.10, 0.26, 1.36), sk(Skin::Shell), rgb(0xB4DDD0));
        s.cube(vec3(-0.06, 0.66, 0.12), vec3(0.88, 0.14, 1.02), tx(Tex::TealSward), rgb(0x99CEBC));
        let bloom = [Tex::Sunbell, Tex::Skyflax, Tex::Moonthistle, Tex::EmberPoppy][(p.seed >> 5 & 3) as usize];
        for (x, z, a, size, t) in [(-0.25, -0.20, 0.5, 0.54, bloom), (0.20, 0.10, 1.9, 0.41, Tex::EmberPoppy), (-0.13, 0.40, 0.1, 0.60, Tex::CaveFern)] {
            let lag = rz((gait.drive * 0.085 + p.recoil * 0.16) * size) * rx(-tilt * 0.52);
            for q in [0.0, FRAC_PI_2] {
                s.joint(vec3(x, 0.70, z), lag * ry(a + q), |s| s.card(Vec3::Y * (size * 0.5), Vec2::splat(size), tx(t), !0));
            }
        }
        s.joint(vec3(0.0, 0.02, 0.78), ry(-0.28 * gait.drive) * rx(-0.5 + breath * 0.10), |s| s.cube(vec3(0.0, -0.05, 0.12), vec3(0.18, 0.14, 0.34), sk(Skin::Pelt), hide));
        let nod = 0.055 * breath - 0.045 * gait.rise + p.recoil * 0.28 - graze * 0.33;
        let look = (p.age * 0.53).sin() * (0.10 + 0.16 * p.rest());
        s.joint(vec3(0.0, 0.06, -0.74 + 0.16 * p.recoil), ry(look) * rx(nod), |s| {
            s.cube(vec3(0.0, 0.0, -0.10), vec3(0.34, 0.32, 0.36), sk(Skin::Pelt), hide);
            s.cube(vec3(0.0, 0.0, -0.40), vec3(0.50, 0.44, 0.42), sk(Skin::Pelt), pale);
            s.cube(vec3(0.0, -0.10, -0.64), vec3(0.38, 0.22, 0.18), sk(Skin::Pelt), rgb(0xB58563));
            for x in [-1.0, 1.0f32] {
                s.cube(vec3(x * 0.10, -0.06, -0.73), vec3(0.055, 0.035, 0.02), sk(Skin::Plain), rgb(0x51352E));
                s.cube(vec3(x * 0.222, 0.07, -0.582), vec3(0.084, 0.10, 0.086), sk(Skin::Plain), rgb(0x251A23));
                s.joint(vec3(x * 0.19, 0.18, -0.34), rz(-x * 0.54) * rx(0.4), |s| {
                    s.cube(vec3(0.0, 0.10, 0.0), vec3(0.10, 0.24, 0.10), tx(Tex::LanternBark), !0);
                    s.cube(vec3(0.0, 0.26, 0.02), vec3(0.06, 0.16, 0.06), sk(Skin::Plain), rgb(0x503344));
                });
            }
        });
    });
}

fn tuftling(s: &mut Stage, p: &Pose) {
    let details = close(s);
    let coat = rgb([0xFFD8A5, 0xD6DBFA, 0xF5B6B6, 0xE2B789][(p.seed >> 7 & 3) as usize]);
    let down = sk(Skin::Fluff);
    let plum = rgb(0x664460);
    // Let the simulated hop carry the body. Feet trail the launch, fold
    // at the apex, then reach for the ground before the down compresses.
    let climb = (p.pitch * 4.2).clamp(-1.0, 1.0);
    let tuck = p.air * (1.0 - 0.83 * climb * climb);
    let land = 4.0 * p.air * (1.0 - p.air);
    let listen = p.rest() * ease(((p.age * 1.1).sin() - 0.69) / 0.31);
    let tilt = p.air * p.pitch + 0.14 * p.recoil - 0.13 * listen;
    let squash = (p.age * 2.4).sin() * 0.008 - land * 0.032 - tuck * 0.016;
    for x in [-0.105, 0.105] {
        let ankle = vec3(x, 0.057 + 0.026 * tuck + 0.013 * p.air, -0.07 + p.air * (0.14 * climb + 0.045 * tuck));
        s.joint(ankle, rx(-0.14 * climb * p.air), |s| s.cube(O, vec3(0.10, 0.114, 0.19), sk(Skin::Plain), rgb(0xD97841)));
    }
    s.joint(vec3(0.0, 0.313 + squash, 0.0), ry(listen * 0.28) * rx(tilt) * rz(listen * 0.11), |s| {
        s.cube(O, vec3(0.49 - squash, 0.40, 0.47), down, coat);
        s.cube(O, vec3(0.40, 0.49 + squash, 0.39), down, coat);
        s.cube(vec3(0.0, -0.018, -0.17), vec3(0.40, 0.36, 0.215), down, rgb(0xFFF4DC));
        s.cube(vec3(0.0, 0.08, 0.265), vec3(0.17, 0.17, 0.16), down, rgb(0xFFF4DC));
        s.cube(vec3(0.0, 0.0, -0.304), vec3(0.09, 0.065, 0.09), sk(Skin::Plain), rgb(0xF49839));
        for x in [-1.0, 1.0f32] {
            s.cube(vec3(x * 0.132, 0.055, -0.281), vec3(0.069, 0.089, 0.025), sk(Skin::Plain), rgb(0x281E31));
            if details {
                s.cube(vec3(x * 0.121, 0.079, -0.294), Vec3::splat(0.022), sk(Skin::Plain), !0);
                let spread = 0.18 + tuck * 0.47 + p.air * (0.24 - climb * 0.21) + 0.22 * p.recoil;
                s.joint(vec3(x * 0.229, 0.06, 0.0), rx(-0.41 + climb * p.air * 0.24) * rz(x * spread), |s| {
                    s.cube(vec3(0.0, -0.076, 0.0), vec3(0.073, 0.18, 0.18), sk(Skin::Feather), rgb(0xC88972));
                });
            }
            let flop = 0.16 + 0.39 * tuck + climb * p.air * 0.24 + 0.38 * p.recoil + (p.age * 2.7 + x).sin() * 0.065;
            s.joint(vec3(x * 0.123, 0.21, 0.02), rx(flop + listen * x * 0.22) * rz(-x * (0.32 + land * 0.17)), |s| {
                s.cube(vec3(0.0, 0.13, 0.0), vec3(0.11, 0.29, 0.076), sk(Skin::Feather), coat);
                s.cube(vec3(0.0, 0.30, 0.0), vec3(0.079, 0.092, 0.064), sk(Skin::Feather), plum);
            });
        }
    });
}

fn stiltstrider(s: &mut Stage, p: &Pose) {
    let leg = rgb(0xE7834E);
    let down = rgb(0xF9EEE1);
    let ink = rgb(0x344263);
    let gait = Gait::new(p, 1.98, 0.59);
    let dip = ease(((p.age * 0.63).sin() - 0.70) / 0.30) * p.rest();
    let breath = (p.age * 1.8).sin();
    let hip_y = 1.44 + gait.rise * 0.083 - dip * 0.175 - p.recoil * 0.074 + breath * 0.009;
    let roll = gait.sway * 0.049;
    let lean = 0.10 - dip * 0.37 + p.pitch * p.air * 0.55;
    for (x, phase) in [(-0.13, 0.0), (0.13, 0.5)] {
        let hip = vec3(x - roll, hip_y + roll * x, 0.045);
        let (step, toe) = gait.foot(phase, 0.29);
        let ankle = vec3(x, 0.052, 0.045) + step + vec3(0.0, 0.19 + x * 0.42, 0.14 + p.pitch * 1.65) * p.air;
        let hock = bend(hip, ankle, 0.785);
        limb(s, hip, hock, 0.088, 0.092, sk(Skin::Plain), leg);
        s.cube(hock, Vec3::splat(0.115), sk(Skin::Plain), rgb(0xA94C39));
        limb(s, hock, ankle, 0.059, 0.059, sk(Skin::Plain), leg);
        s.joint(ankle, rx(toe * 1.02 - p.air * 0.36), |s| s.cube(vec3(0.0, -0.02, -0.08), vec3(0.176, 0.064, 0.285), sk(Skin::Plain), leg));
    }
    s.joint(vec3(-roll, hip_y + 0.175, 0.0), rz(roll) * rx(lean), |s| {
        s.cube(O, vec3(0.45, 0.44, 0.79), sk(Skin::Feather), down);
        s.cube(vec3(0.0, 0.045, 0.125), vec3(0.53, 0.30, 0.68), sk(Skin::Feather), ink);
        for i in [-1.0f32, 0.0, 1.0] {
            s.joint(vec3(i * 0.075, 0.06, 0.37), ry(i * 0.22 + 0.07 * gait.drive) * rx(-0.33 + gait.rise * 0.10 - 0.18 * dip), |s| {
                s.cube(vec3(0.0, 0.0, 0.23), vec3(0.115, 0.053, 0.54 - i.abs() * 0.12), sk(Skin::Feather), ink);
            });
        }
        // Extend the neck as the body settles, but keep the beak level
        // through a step. Only the deliberate fishing dip aims it down.
        let nod = -0.37 - dip * 1.62 - gait.rise * 0.12 + p.recoil * 0.30 + breath * 0.037;
        s.joint(vec3(0.0, 0.11, -0.31), rx(nod), |s| {
            s.cube(vec3(0.0, 0.30, 0.0), vec3(0.158, 0.66, 0.158), sk(Skin::Feather), down);
            let look = (p.age * 0.99).sin() * 0.26 * (p.rest() - dip);
            s.joint(vec3(0.0, 0.64, 0.0), rx(-nod - lean - 0.04 - dip * 1.32 + p.recoil * 0.18) * rz(-roll) * ry(look), |s| {
                s.cube(vec3(0.0, 0.05, -0.05), vec3(0.24, 0.24, 0.32), sk(Skin::Feather), down);
                s.cube(vec3(0.0, 0.105, -0.10), vec3(0.25, 0.095, 0.235), sk(Skin::Feather), ink);
                s.cube(vec3(0.0, 0.0, -0.40), vec3(0.094, 0.08, 0.44), sk(Skin::Plain), rgb(0x2B2F40));
                s.cube(vec3(0.0, 0.0, -0.64), vec3(0.062, 0.056, 0.10), sk(Skin::Plain), leg);
                for x in [-1.0, 1.0] {
                    s.lamp(vec3(x * 0.12, 0.10, -0.19), vec3(0.042, 0.058, 0.073), sk(Skin::Plain), rgb(0xFFB32C), 0.18);
                }
                for a in [-0.4f32, 0.0, 0.4] {
                    s.joint(vec3(0.0, 0.15, 0.035), rx(0.83 + gait.rise * 0.10 + p.air * 0.29) * rz(a), |s| {
                        s.cube(vec3(0.0, 0.12, 0.0), vec3(0.046, 0.34 - a.abs() * 0.22, 0.045), sk(Skin::Feather), rgb(0xDA4154));
                    });
                }
            });
        });
    });
}

fn glimmerfin(s: &mut Stage, p: &Pose) {
    let details = close(s);
    let c = rgb([0x38AFC4, 0x7C8FE0, 0x4FBE9E, 0xE08AA0][(p.seed >> 9 & 3) as usize]);
    let fins = rgb(0xFFA965);
    let scale = sk(Skin::Scales);
    let w = p.age * 4.0 + p.stride * 3.2;
    // Alternate a tail-driven push with a glide. The pectoral fins fan
    // out to hold position as the travelling wave dies away.
    let glide = ease(((p.age * 2.2).sin() + 0.02) * 1.3);
    let sweep = (0.41 + 0.59 * p.pace.min(1.0)) * (1.0 - 0.54 * glide) + 0.21 * p.recoil;
    let (stroke, paddle) = w.sin_cos();
    let bank = paddle * 0.10 * sweep + p.recoil * 0.39;
    s.joint(vec3(0.0, 0.18, 0.0), ry(stroke * 0.12 * sweep) * rx(p.pitch) * rz(bank), |s| {
        s.cube(vec3(0.0, 0.0, -0.07), vec3(0.14, 0.245, 0.34), scale, c);
        s.cube(vec3(0.0, -0.01, -0.28), vec3(0.114, 0.18, 0.115), scale, c);
        s.lamp(vec3(0.0, 0.035, -0.065), vec3(0.152, 0.029, 0.351), sk(Skin::Plain), rgb(0xB1FFEA), 0.65);
        if details {
            for x in [-1.0, 1.0] {
                s.cube(vec3(x * 0.054, 0.028, -0.317), vec3(0.029, 0.054, 0.053), sk(Skin::Plain), rgb(0x15213C));
                let fan = 0.84 - 0.41 * p.pace + 0.21 * glide;
                s.joint(vec3(x * 0.058, -0.04, -0.142), ry(x * (fan + 0.19 * paddle)) * rx(0.31 + stroke * 0.18), |s| {
                    s.cube(vec3(0.0, 0.0, 0.057), vec3(0.018, 0.063, 0.14), scale, fins);
                });
            }
        }
        // The travelling wave grows towards the fork, lagging the spine.
        s.joint(vec3(0.0, 0.0, 0.09), ry((w - 1.1).sin() * 0.53 * sweep), |s| {
            s.cube(vec3(0.0, 0.0, 0.071), vec3(0.089, 0.15, 0.165), scale, c);
            s.joint(vec3(0.0, 0.0, 0.135), ry((w - 2.2).sin() * 0.66 * sweep), |s| {
                for a in [0.57, -0.57] {
                    s.joint(O, rx(a), |s| s.cube(vec3(0.0, 0.0, 0.086), vec3(0.03, 0.095, 0.19), scale, fins));
                }
            });
        });
        s.joint(vec3(0.0, 0.127, -0.02), rx(0.47), |s| s.cube(O, vec3(0.024, 0.105, 0.15), scale, rgb(0x27628B)));
    });
}

fn lanternmoth(s: &mut Stage, p: &Pose) {
    let details = close(s);
    let (beat, twist) = (p.age * 17.0 + p.stride * 1.5).sin_cos();
    let (bob, bank) = (p.age * 3.6).sin_cos();
    let hover = 0.19 + 0.016 * bob - beat * 0.012;
    let angle = 0.22 - 0.19 * p.pace + p.pitch + 0.047 * twist;
    s.joint(vec3(0.0, hover, 0.0), rx(angle) * rz(0.095 * bank + p.recoil * 0.42), |s| {
        s.cube(vec3(0.0, 0.02, -0.08), vec3(0.126, 0.12, 0.14), sk(Skin::Fluff), rgb(0xAE99DF));
        // The weight of the lamp trails the downstroke.
        let pulse = 0.67 + 0.30 * (p.age * 2.3).sin();
        s.joint(O, rx(0.11 * twist - 0.39 * p.pitch), |s| {
            s.cube(vec3(0.0, 0.0, 0.06), vec3(0.09, 0.09, 0.16), sk(Skin::Fluff), rgb(0x5C4C94));
            s.lamp(vec3(0.0, -0.015, 0.202), vec3(0.135, 0.135, 0.16), sk(Skin::Plain), rgb(0xFFBD5C), pulse);
        });
        for x in [-1.0, 1.0f32] {
            if details {
                s.cube(vec3(x * 0.049, 0.027, -0.142), vec3(0.043, 0.059, 0.042), sk(Skin::Plain), rgb(0x291937));
            }
            s.joint(vec3(x * 0.03, 0.07, -0.105), rx(-0.49 + 0.10 * beat) * rz(-x * 0.50), |s| {
                s.cube(vec3(0.0, 0.072, 0.0), vec3(0.021, 0.165, 0.029), sk(Skin::Feather), rgb(0xEBD6F9));
            });
            // Mirror across the hinge, broad eyespot leading and little lobe aft.
            let fold = 0.48 + 0.75 * beat - 0.11 * twist * twist + p.recoil * 0.17;
            let turn = rz(x * fold) * ry(-x * 0.17 * twist) * rx(-FRAC_PI_2 + twist * 0.26);
            let mirror = if x > 0.0 { Quat::IDENTITY } else { ry(PI) };
            s.joint(vec3(x * 0.045, 0.036, -0.014), turn * mirror, |s| {
                s.card(vec3(0.24, 0.0, 0.0), vec2(0.48, 0.52), sk(Skin::Wing), !0);
            });
        }
    });
}

fn gloam(s: &mut Stage, p: &Pose) {
    let w = p.age * 1.7;
    let mist = sk(Skin::Smoke);
    let lean = p.pace.min(1.0) * 0.24 + 0.44 * p.lunge - p.ready * 0.08 - p.recoil * 0.23;
    let hover = 0.24 + (w * 0.9).sin() * 0.06 + p.ready * 0.05 - p.follow * 0.048;
    let mantle = vec3(0.0, hover + 1.12, -lean * 0.43);
    let twist = p.ready * 0.20 - p.lunge * 0.32;
    let turn = ry(twist) * rx(-lean * 0.61) * rz((w * 0.7).sin() * 0.07 - p.recoil * 0.16);
    // A torn hem of mist that narrows to nothing: it never touches the ground
    for i in 0..6 {
        let k = i as f32 / 5.0;
        let size = 0.11 + 0.44 * k * (1.55 - 0.55 * k);
        let trail = (1.0 - k) * (0.18 + p.pace * 0.31 + p.follow * 0.42) - lean * 0.37 * k * k;
        let off = vec3((w * 1.3 + k * 4.0).sin() * 0.09 * (1.1 - k), 0.0, trail + (w + k * 3.0).cos() * 0.05 * (1.1 - k));
        s.joint(vec3(0.0, hover + k * 0.92, 0.0) + off, ry(w * 0.25 * (1.0 - k) + k * 0.8), |s| s.cube(O, vec3(size, 0.226, size * 0.82), mist, !0));
    }
    s.joint(mantle, turn, |s| {
        // Mantle, and an ember where a chest would be
        s.cube(vec3(0.0, 0.0, 0.0), vec3(0.76, 0.24, 0.42), mist, !0);
        s.cube(vec3(0.0, 0.14, 0.02), vec3(0.52, 0.14, 0.36), mist, rgb(0xDCE8F4));
        let c = if p.hunting { 0xFF8A4A } else { 0x9CF0E0 };
        let beat = 0.7 + 0.3 * (p.age * if p.hunting { 7.0 } else { 2.0 }).sin();
        s.lamp(vec3(0.0, -0.06, -0.20), vec3(0.12, 0.12, 0.08), sk(Skin::Plain), rgb(c), beat);
        // No face: a tall slit of light under a crescent moon of horn
        s.joint(vec3(0.0, 0.40, -0.04), ry((w * 0.5).sin() * 0.18 - twist) * rx(lean * 0.36), |s| {
            s.cube(O, vec3(0.29, 0.38, 0.26), sk(Skin::Pelt), rgb(0x443765));
            s.lamp(vec3(0.0, 0.0, -0.14), vec3(0.057, 0.25, 0.031), sk(Skin::Plain), rgb(c), 1.0);
            for i in -3..=3 {
                let a = i as f32 * 0.59;
                let thick = 0.118 - (a * 0.046).abs();
                s.joint(vec3(a.sin() * 0.32, 0.45 - a.cos() * 0.32, 0.06), rz(a), |s| {
                    s.lamp(O, vec3(0.208, thick, thick * 0.8), sk(Skin::Plain), rgb(0xE2DCF5), 0.16);
                });
            }
        });
    });
    for x in [-1.0, 1.0f32] {
        // One sleeve leads the sweep, the other follows across the chest.
        let sweep = if x < 0.0 { p.lunge } else { p.follow };
        let reach = if p.hunting { 0.90 + sweep * 0.78 } else { 0.35 } + (w * 1.2 + x).sin() * 0.14 - p.recoil * 0.33;
        let shoulder = mantle + turn * vec3(x * 0.38, -0.02, 0.0);
        s.joint(shoulder, rx(reach) * rz(x * (0.42 + p.ready * 0.26 - sweep * 0.66)), |s| {
            // Sleeves that thin into ribbons instead of hands
            for i in 0..3 {
                let k = i as f32 / 2.0;
                let curl = ((w * 1.9 + k * 2.6 + x).sin() * 0.05 + x * 0.13 * (p.lunge - p.follow)) * k;
                s.cube(vec3(curl, -0.10 - k * 0.50, 0.0), vec3(0.20 - k * 0.12, 0.29, 0.15 - k * 0.08), mist, !0);
            }
        });
    }
}

fn shardback(s: &mut Stage, p: &Pose) {
    let gait = Gait::new(p, 0.88, 0.56);
    let shell = sk(Skin::Chitin);
    let breath = (p.age * 2.3).sin();
    let height = 0.325 + gait.rise * 0.024 + 0.009 * breath - p.ready * 0.025 + p.lunge * 0.029 + p.recoil * 0.023;
    let center = vec3(-0.02 * gait.sway, height, 0.048 * p.ready - 0.122 * p.lunge + p.recoil * 0.061);
    let turn = rz(gait.sway * 0.037) * rx(p.pitch * p.air * 0.54 + p.ready * 0.084 - p.lunge * 0.12 + p.recoil * 0.16);
    // Alternating tripods. Keep the pointed ends planted as the body dips.
    for x in [-1.0, 1.0] {
        for i in [-1.0, 0.0, 1.0] {
            let phase = if (x > 0.0) == (i == 0.0) { 0.0 } else { 0.5 };
            let step = gait.step(phase, 0.115) + vec3(-x * 0.14, 0.108, p.pitch * 0.52) * p.air;
            let hip = center + turn * vec3(x * 0.33, 0.0, 0.12 + i * 0.257);
            let knee = vec3(x * 0.615, height + 0.16, 0.12 + i * 0.36) + step * 0.66 + vec3(0.0, 0.0, center.z * 0.35);
            let foot = vec3(x * 0.81, 0.0, 0.12 + i * 0.49) + step;
            limb(s, hip, knee, 0.098, 0.10, shell, !0);
            wildlife::point(s, knee, foot, 0.066, shell, rgb(0xB7C7F4));
        }
    }
    s.joint(center, turn, |s| {
        s.cube(vec3(0.0, 0.0, 0.12), vec3(0.78, 0.30, 0.86), shell, !0);
        s.cube(vec3(0.0, 0.10, 0.18), vec3(0.62, 0.24, 0.66), shell, rgb(0xB8C8F0));
        s.cube(vec3(0.0, -0.02, -0.435), vec3(0.49, 0.24, 0.34), shell, !0);
        for (x, z, h, a, b, t) in [
            (0.0, 0.06, 0.45, 0.0, 0.25, Tex::CrystalCyan), (-0.20, 0.03, 0.29, 0.45, 0.1, Tex::CrystalRose),
            (0.20, 0.08, 0.32, -0.42, 0.15, Tex::CrystalRose), (0.0, 0.37, 0.25, 0.0, 0.66, Tex::CrystalCyan),
        ] {
            s.joint(vec3(x, 0.18, z), rz(a) * rx(b) * ry(PI * 0.25), |s| {
                s.cube(vec3(0.0, h * 0.4, 0.0), vec3(0.135, h * 0.9, 0.135), tx(t), !0);
                s.cube(vec3(0.0, h * 0.9, 0.0), vec3(0.079, h * 0.3, 0.079), tx(t), !0);
            });
        }
        for (x, y) in [(-0.15, 0.025), (-0.05, 0.06), (0.05, 0.06), (0.15, 0.025)] {
            s.lamp(vec3(x, y, -0.605), vec3(0.06, 0.06, 0.029), sk(Skin::Plain), rgb(if p.hunting { 0xFFE28B } else { 0x8CF2FF }), 0.95);
        }
        for x in [-1.0, 1.0f32] {
            // Strike forwards, closing the crystal tips together.
            let snap = (0.19 + (p.age * 3.1 + x).sin() * 0.072 + p.ready * 0.23) * (1.0 - p.follow);
            let raise = if p.hunting { 0.40 } else { 0.15 } - p.lunge * 0.23 + p.recoil * 0.19;
            let spread = 0.72 + p.ready * 0.22 - 0.36 * p.lunge + p.recoil * 0.20;
            s.joint(vec3(x * 0.29, 0.02, -0.27), ry(-x * spread) * rx(raise), |s| {
                s.cube(vec3(0.0, 0.0, -0.16), vec3(0.145, 0.145, 0.38), shell, !0);
                s.joint(vec3(0.0, 0.0, -0.34), ry(x * 0.82) * rx(-raise * 0.8), |s| {
                    s.cube(vec3(0.0, 0.0, -0.09), vec3(0.22, 0.20, 0.24), shell, rgb(0xC8D8FF));
                    for a in [-1.0, 1.0f32] {
                        s.joint(vec3(0.0, a * 0.06, -0.19), rx(a * snap), |s| {
                            s.cube(vec3(0.0, 0.0, -0.119), vec3(0.144, 0.08, 0.258), shell, rgb(0xE8EEFF));
                            s.cube(vec3(0.0, -a * 0.03, -0.25), vec3(0.074, 0.06, 0.10), tx(Tex::CrystalCyan), !0);
                        });
                    }
                });
            });
        }
    });
}

fn thornling(s: &mut Stage, p: &Pose) {
    let bark = tx(Tex::CinderBark);
    let gait = Gait::new(p, 0.73, 0.69);
    let breath = (p.age * 1.6).sin();
    // With three roots there are three transfers of weight per cycle.
    let bounce = gait.three_beats();
    let height = 0.35 + bounce * 0.015 - p.ready * 0.035 + p.lunge * 0.023 + breath * 0.008;
    let sway = breath * 0.043 + gait.sway * 0.067 + p.ready * 0.083 - p.follow * 0.12;
    let twist = p.lunge * 0.42 - p.ready * 0.38;
    let lean = p.ready * 0.13 - p.lunge * 0.30 + p.recoil * 0.24 + p.air * p.pitch;
    let center = vec3(-0.02 * gait.sway, height, 0.0);
    let trunk = rz(sway) * rx(lean) * ry(twist);
    for (x, z, phase) in [(-0.21, -0.13, 0.0), (0.21, -0.13, 1.0 / 3.0), (0.0, 0.24, 2.0 / 3.0)] {
        let step = gait.step(phase, 0.086) + vec3(-x * 0.42, 0.075, p.pitch * 0.31) * p.air;
        let knee = vec3(x * 1.1, 0.135, z * 1.1) + step * 0.68;
        limb(s, center + trunk * vec3(x * 0.48, 0.055, z * 0.48), knee, 0.106, 0.106, bark, !0);
        wildlife::point(s, knee, vec3(x, 0.0, z) + step, 0.079, bark, rgb(0xD5B4B0));
    }
    s.joint(center, trunk, |s| {
        s.cube(vec3(0.0, 0.16, 0.0), vec3(0.32, 0.40, 0.30), bark, !0);
        s.joint(vec3(0.02, 0.36, 0.0), ry(-twist) * rz(-0.12 - 0.42 * sway) * rx(-lean * 0.72), |s| {
            s.cube(vec3(0.0, 0.14, 0.0), vec3(0.38, 0.32, 0.36), bark, !0);
            // One wide slit of an eye
            s.lamp(vec3(0.0, 0.16, -0.185), vec3(0.24, 0.05 + (p.age * 0.7).sin().abs() * 0.02, 0.03), sk(Skin::Plain), rgb(if p.hunting { 0xFF8A3C } else { 0xFFD27A }), 1.0);
            for (i, &(x, z, a, b)) in [(-0.13, -0.05, 0.5, 0.2), (0.12, -0.06, -0.55, 0.15), (0.0, 0.08, 0.05, -0.35), (-0.10, 0.12, 0.35, -0.6), (0.14, 0.10, -0.4, -0.5)].iter().enumerate() {
                let drag = (p.follow - p.lunge) * 0.22 + 0.056 * gait.drive;
                s.joint(vec3(x, 0.28, z), rz(a) * rx(b + drag), |s| {
                    let h = 0.24 + (i % 3) as f32 * 0.07;
                    s.cube(vec3(0.0, h * 0.5, 0.0), vec3(0.05, h, 0.05), bark, rgb(0xF0D0A8));
                    if i % 2 == 0 {
                        s.joint(vec3(0.0, h, 0.0), ry(i as f32 * 0.48 + sway), |s| s.card(O, vec2(0.26, 0.26), tx(Tex::CinderLeaf), !0));
                    }
                });
            }
        });
        for x in [-1.0, 1.0f32] {
            // Draw the casting arm high, turn the shoulder through release,
            // then let the wrist fall. The opposite arm points, then catches.
            let up = if x > 0.0 { p.ready * 2.83 + p.lunge * 1.67 } else { p.ready * 0.77 - p.follow * 0.66 };
            let swing = 0.30 + up + gait.drive * x * 0.36 * (1.0 - p.ready - p.lunge);
            s.joint(vec3(x * 0.17, 0.26, 0.0), rx(swing) * rz(x * (0.35 + 0.32 * p.recoil)), |s| {
                s.cube(vec3(0.0, -0.18, 0.0), vec3(0.08, 0.40, 0.08), bark, !0);
                let wrist = if x > 0.0 { (p.lunge - p.follow) * 0.78 } else { 0.0 };
                s.joint(vec3(0.0, -0.35, 0.0), rx(wrist), |s| s.cube(vec3(0.0, -0.05, 0.0), vec3(0.03, 0.14, 0.03), bark, rgb(0xF4D8B0)));
            });
        }
    });
}

fn cinderhound(s: &mut Stage, p: &Pose) {
    let gait = Gait::new(p, 1.50, 0.52);
    let coal = sk(Skin::Charcoal);
    let run = p.pace.min(1.0);
    let bite = p.lunge;
    let breath = (p.age * 3.2).sin();
    let scent = if p.hunting { 0.0 } else { p.rest() * ease(((p.age * 0.9).sin() - 0.50) * 2.0) };
    let height = 0.614 + gait.rise * 0.042 - bite * 0.046 - p.ready * 0.046 + breath * 0.009;
    let center = vec3(-0.021 * gait.sway, height, 0.036 * p.ready - 0.067 * bite + p.recoil * 0.043);
    let arch = 0.039 * (gait.rise - 0.5 * run) - 0.095 * bite - 0.09 * scent + p.recoil * 0.075 + p.pitch * p.air * 0.73;
    let back = rx(arch) * rz(gait.sway * 0.048);
    // A four-beat walk gathers into a diagonal trot at pursuit speed.
    let advance = 0.063 - 0.126 * ease((run - 0.53) * 2.5);
    // The forelegs fold back at the elbow, the haunches tuck forwards.
    for (x, z, phase) in [(-0.15, -0.37, 0.0), (0.15, -0.37, 0.5), (-0.15, 0.41, 0.62), (0.15, 0.41, 0.12)] {
        let front = z < 0.0;
        let hip = center + back * vec3(x, -0.04, z);
        let (step, toe) = gait.timed_foot(phase, 0.125 + 0.045 * run, if front { 0.0 } else { advance });
        let tuck = if front { vec3(0.0, 0.145, -0.064 + p.pitch * 0.69) } else { vec3(0.0, 0.091, 0.057 + p.pitch * 0.79) };
        let ankle = vec3(x, 0.065, z) + step + tuck * p.air;
        let joint = bend(hip, ankle, if front { 0.35 } else { -0.36 });
        limb(s, hip, joint, 0.145, if front { 0.15 } else { 0.21 }, coal, !0);
        limb(s, joint, ankle, 0.087, 0.102, coal, rgb(0xB992AC));
        s.joint(ankle, rx(0.87 * toe - 0.29 * p.air), |s| s.cube(vec3(0.0, -0.025, -0.053), vec3(0.128, 0.08, 0.20), sk(Skin::Plain), rgb(0x241A22)));
    }
    s.joint(center, back, |s| {
        s.cube(vec3(0.0, 0.02, -0.24), vec3(0.40, 0.44, 0.48), coal, !0);
        s.cube(vec3(0.0, 0.045, 0.18), vec3(0.28, 0.25, 0.50), coal, !0);
        s.cube(vec3(0.0, 0.02, 0.44), vec3(0.34, 0.34, 0.24), coal, !0);
        // Swept, overlapping embers rise highest at the scruff.
        for i in 0..4 {
            let k = i as f32;
            let h = 0.29 - k * 0.042 + (p.age * 7.0 - k).sin() * 0.025;
            s.joint(vec3(0.0, 0.17 - k * 0.018, -0.46 + k * 0.135), rx(0.68 + 0.26 * run), |s| {
                s.lamp(vec3(0.0, h * 0.5, 0.0), vec3(0.135 - k * 0.018, h, 0.088), sk(Skin::Plain), rgb([0xFF702B, 0xFFB343, 0xEF4A21, 0xFE7422][i]), 0.9);
            });
        }
        let flick = (p.age * 2.3).sin() * 0.18 - gait.drive * 0.21;
        s.joint(vec3(0.0, 0.11, 0.50), ry(flick) * rx(-0.68 + 0.58 * run + gait.rise * 0.16 + 0.38 * p.follow), |s| {
            s.cube(vec3(0.0, 0.0, 0.19), vec3(0.092, 0.092, 0.41), coal, !0);
            s.lamp(vec3(0.0, 0.0, 0.425), vec3(0.11, 0.11, 0.15), sk(Skin::Plain), rgb(0xFF902C), 1.0);
        });
        let snarl = 0.064 - 0.12 * run - bite * 0.084 + p.recoil * 0.29 - 0.68 * scent - gait.rise * 0.065;
        s.joint(vec3(0.0, 0.103, -0.43 - 0.105 * bite + 0.047 * p.recoil), rx(snarl) * ry(scent * 0.27), |s| {
            s.cube(vec3(0.0, 0.06, -0.074), vec3(0.26, 0.27, 0.31), coal, !0);
            s.cube(vec3(0.0, 0.10, -0.28), vec3(0.314, 0.27, 0.29), coal, !0);
            s.cube(vec3(0.0, 0.053, -0.51), vec3(0.19, 0.128, 0.265), coal, !0);
            s.cube(vec3(0.0, 0.09, -0.645), vec3(0.134, 0.072, 0.046), sk(Skin::Plain), rgb(0x180F1C));
            let gape = 0.046 + (0.076 * (breath + 1.0) + p.ready * 0.31 + bite * 0.52) * (1.0 - p.follow);
            s.joint(vec3(0.0, -0.003, -0.38), rx(-gape), |s| {
                s.cube(vec3(0.0, -0.032, -0.12), vec3(0.146, 0.064, 0.264), coal, !0);
            });
            for x in [-1.0, 1.0] {
                s.lamp(vec3(x * 0.126, 0.147, -0.40), vec3(0.077, 0.043, 0.075), sk(Skin::Plain), rgb(0xFFDD78), 1.0);
                s.lamp(vec3(x * 0.079, -0.029, -0.563), vec3(0.034, 0.063, 0.038), sk(Skin::Plain), rgb(0xF5C9A6), 0.16);
                let prick = if x > 0.0 { scent * 0.31 } else { -scent * 0.12 };
                s.joint(vec3(x * 0.105, 0.207, -0.21), rx(0.29 + run * 0.49 + p.follow * 0.47 + prick + p.recoil * 0.36) * rz(-x * 0.32), |s| {
                    s.cube(vec3(0.0, 0.081, 0.0), vec3(0.083, 0.213, 0.059), coal, !0);
                });
            }
        });
    });
}

fn colossus(s: &mut Stage, p: &Pose) {
    let stone = tx(Tex::FellTile);
    let gait = Gait::new(p, 2.08, 0.62);
    let slam = p.lunge;
    let heave = (p.age * 0.8).sin() * 0.025;
    let height = 1.69 + gait.rise * 0.076 + heave - slam * 0.32 - 0.06 * p.recoil;
    let center = vec3(-0.129 * gait.sway, height, 0.048 * p.ready);
    let lean = 0.079 * p.ready - slam * 0.53 + p.recoil * 0.087 + p.air * p.pitch * 0.43;
    let chest = rz(gait.sway * 0.052) * rx(lean);
    for (x, phase) in [(-0.61, 0.0), (0.61, 0.5)] {
        let hip = center + chest * vec3(x, 0.0, 0.0);
        let (step, toe) = gait.foot(phase, 0.215);
        let ankle = vec3(x, 0.29, 0.0) + step + vec3(0.0, 0.12 + x * 0.09, p.pitch * 1.24) * p.air;
        let knee = bend(hip, ankle, -0.814);
        limb(s, hip, knee, 0.615, 0.63, stone, !0);
        limb(s, knee, ankle, 0.735, 0.70, tx(Tex::MossyBrick), !0);
        s.joint(ankle, rx(0.31 * toe), |s| s.cube(vec3(0.0, -0.135, -0.10), vec3(0.86, 0.31, 1.04), stone, !0));
    }
    s.joint(center, chest, |s| {
        s.cube(vec3(0.0, 0.10, 0.0), vec3(1.50, 0.44, 0.92), stone, !0);
        s.cube(vec3(0.0, 0.98, 0.0), vec3(2.05, 1.42, 1.22), tx(Tex::FellCarved), !0);
        // The core burns behind a grille of stone
        let beat = 0.6 + 0.4 * (p.age * 2.2).sin();
        s.lamp(vec3(0.0, 0.98, -0.60), vec3(0.46, 0.46, 0.08), tx(Tex::WaystoneCrown), !0, beat);
        for x in [-0.14, 0.14] {
            s.cube(vec3(x, 0.98, -0.65), vec3(0.08, 0.54, 0.06), stone, !0);
        }
        s.cube(vec3(-0.40, 1.72, 0.10), vec3(0.90, 0.10, 0.80), tx(Tex::TealSward), !0);
        for (x, z, a) in [(-0.60, 0.0, 0.3), (-0.25, 0.25, 1.4)] {
            for q in [0.0, FRAC_PI_2] {
                s.joint(vec3(x, 2.05, z), ry(a + q), |s| s.card(O, vec2(0.6, 0.6), tx(Tex::TealGrass), !0));
            }
        }
        let look = (p.age * 0.4).sin() * 0.25 * (1.0 - slam - p.ready);
        s.joint(vec3(0.0, 1.80, -0.24), ry(look) * rx(p.follow * 0.19 - p.ready * 0.21), |s| {
            s.cube(vec3(0.0, 0.22, 0.0), vec3(0.84, 0.56, 0.74), stone, !0);
            s.cube(vec3(0.0, 0.54, 0.02), vec3(0.98, 0.14, 0.86), tx(Tex::DarkBrick), !0);
            s.cube(vec3(0.0, 0.24, -0.37), vec3(0.72, 0.225, 0.095), tx(Tex::DarkBrick), rgb(0x877F9C));
            s.lamp(vec3(0.0, 0.24, -0.42), vec3(0.51, 0.10, 0.043), sk(Skin::Plain), rgb(if p.hunting { 0xFF6A4A } else { 0x7FF0FF }), 1.0);
        });
    });
    for x in [-1.0, 1.0f32] {
        // The pauldrons float. Drop them with the fists so both knuckles
        // actually contact the ground even mid-step on a tilted torso.
        let drift = (p.age * 1.1 + x).sin() * 0.05 + p.ready * 0.18 - p.follow * 0.24;
        let mut shoulder = center + chest * vec3(x * 1.34, 1.20 + drift, -slam * 0.39);
        let swing = (gait.drive * 0.36 + gait.sway * 0.12) * x * (1.0 - slam - 0.7 * p.ready);
        let reach = swing + p.ready * (0.78 + x * 0.21 + slam * 2.4) + 0.54 * slam;
        let arm = rx(reach) * rz(x * (0.08 + p.ready * 0.24 - slam * 0.33));
        let fist = vec3(0.0, -1.62, -0.04);
        let size = vec3(0.80, 0.52, 0.80);
        if slam > 0.0 {
            let up = arm.inverse() * Vec3::Y;
            let contact = up.abs().dot(size) * 0.5 - up.dot(fist);
            shoulder.y = contact + (shoulder.y - contact).max(0.0) * (1.0 - slam);
        }
        s.joint(shoulder, chest, |s| s.cube(Vec3::Y * 0.32, vec3(0.72, 0.62, 0.86), tx(Tex::MossyBrick), !0));
        s.joint(shoulder, arm, |s| {
            s.cube(vec3(0.0, -0.40, 0.0), vec3(0.50, 0.80, 0.52), stone, !0);
            s.cube(vec3(0.0, -1.10, 0.0), vec3(0.62, 0.64, 0.64), tx(Tex::WaystoneRune), !0);
            s.cube(fist, size, tx(Tex::DarkBrick), !0);
        });
    }
}

fn missile(s: &mut Stage, k: Kind, p: &Pose) {
    s.joint(vec3(0.0, 0.08, 0.0), rx(p.pitch), |s| {
        if k == Kind::Arrow {
            s.cube(vec3(0.0, 0.0, 0.10), vec3(0.035, 0.035, 0.80), tx(Tex::LanternPlank), !0);
            s.cube(vec3(0.0, 0.0, -0.34), vec3(0.08, 0.08, 0.12), sk(Skin::Plain), rgb(0x6E7480));
            for a in [0.0, 1.571] {
                s.joint(vec3(0.0, 0.0, 0.42), rz(a), |s| s.cube(O, vec3(0.16, 0.01, 0.18), sk(Skin::Feather), rgb(0xE8E0F0)));
            }
        } else {
            s.joint(O, rz(p.age * 14.0), |s| {
                s.cube(O, vec3(0.07, 0.07, 0.36), tx(Tex::CinderBark), rgb(0xF4D8B0));
                s.cube(vec3(0.0, 0.0, -0.20), vec3(0.035, 0.035, 0.12), sk(Skin::Plain), rgb(0xFFB070));
            });
        }
    });
}

#[cfg(test)]
mod preview;

/// The wanderer's own arm and whatever it is holding, in view space.
pub struct HandPose {
    /// 0..1 through a swing, 0 at rest.
    pub swing: f32,
    /// From the grip to the mouth and back.
    pub consume: f32,
    /// 0 lowered while switching, 1 raised.
    pub raise: f32,
    pub bob: Vec2,
    /// How far a bow is drawn.
    pub draw: f32,
    /// Aim retained briefly after the arrow leaves the bow.
    pub follow: f32,
    pub sway: Vec2,
}

mod hand;
pub use hand::hand;
