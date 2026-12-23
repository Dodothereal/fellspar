//! How each creature is put together and how it moves.
//!
//! Bodies face -Z with the origin at their feet, in blocks.

use crate::paint::{items::Skin, skin_layer};
use crate::render::actors::{Stage, rgb};
use fellspar_core::creature::{Creature, Kind, Mood};
use fellspar_core::tex::Tex;
use glam::{Quat, Vec2, Vec3, vec2, vec3};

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
pub struct Pose {
    /// Seconds alive, for breathing and fidgets.
    pub age: f32,
    /// Distance walked, for the gait.
    pub stride: f32,
    /// 0 standing, 1 at full speed.
    pub pace: f32,
    pub pitch: f32,
    pub hunting: bool,
    /// 1 just after striking, easing to 0.
    pub lunge: f32,
    pub seed: u32,
}

impl Pose {
    pub fn of(c: &Creature, alpha: f32) -> Pose {
        let t = c.kind.traits();
        let v = vec2(c.vel.x as f32, c.vel.z as f32).length();
        Pose {
            age: c.age + alpha * 0.05,
            stride: c.stride + v * alpha * 0.05,
            pace: (v / t.speed.max(0.1) as f32).clamp(0.0, 1.3),
            pitch: c.pitch,
            hunting: c.mood == Mood::Hunt,
            lunge: ((c.cooldown - 0.6) / 0.35).clamp(0.0, 1.0),
            seed: c.seed,
        }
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
        Kind::Arrow | Kind::Barb => missile(s, k, p),
        Kind::Drop | Kind::Falling => {}
    }
}

fn eyes(s: &mut Stage, at: Vec3, gap: f32, size: Vec2, c: u32, glow: f32) {
    for x in [-gap, gap] {
        s.lamp(at + vec3(x, 0.0, 0.0), vec3(size.x, size.y, 0.03), sk(Skin::Plain), rgb(c), glow);
    }
}

fn mossback(s: &mut Stage, p: &Pose) {
    let hide = rgb(0x7E8060);
    let pale = rgb(0xB5B08A);
    let swing = |ph: f32| (p.stride * 4.2 + ph).sin() * 0.42 * p.pace.min(1.0);
    let breath = (p.age * 1.4).sin() * 0.012;
    for (x, z, ph) in [(-0.42, -0.46, 0.0), (0.42, -0.46, std::f32::consts::PI), (-0.42, 0.50, std::f32::consts::PI), (0.42, 0.50, 0.0)] {
        s.joint(vec3(x, 0.46, z), rx(swing(ph)), |s| {
            s.cube(vec3(0.0, -0.22, 0.0), vec3(0.30, 0.48, 0.32), sk(Skin::Pelt), hide);
            s.cube(vec3(0.0, -0.42, -0.06), vec3(0.32, 0.09, 0.36), sk(Skin::Plain), rgb(0x4B4A3C));
        });
    }
    let roll = rz((p.stride * 4.2).sin() * 0.03 * p.pace);
    s.joint(vec3(0.0, 0.58 + breath, 0.0), roll, |s| {
        s.cube(vec3(0.0, 0.0, 0.0), vec3(1.14, 0.36, 1.50), sk(Skin::Pelt), hide);
        // Stacked shell plates under a living garden
        s.cube(vec3(0.0, 0.26, 0.04), vec3(1.34, 0.30, 1.66), sk(Skin::Shell), !0);
        s.cube(vec3(0.0, 0.50, 0.06), vec3(1.10, 0.26, 1.36), sk(Skin::Shell), !0);
        s.cube(vec3(0.0, 0.67, 0.08), vec3(0.84, 0.14, 1.04), tx(Tex::TealSward), !0);
        s.cube(vec3(0.30, 0.42, -0.52), vec3(0.34, 0.12, 0.30), tx(Tex::TealSward), !0);
        let bloom = [Tex::Skyflax, Tex::Sunbell, Tex::Moonthistle, Tex::EmberPoppy][(p.seed >> 5 & 3) as usize];
        for (x, z, a, t) in [(-0.18, -0.14, 0.5, Tex::TealGrass), (0.20, 0.22, 1.9, Tex::TealGrass), (0.05, 0.42, 2.6, bloom), (-0.22, 0.30, 0.1, Tex::CaveFern)] {
            for q in [0.0, 1.571] {
                s.joint(vec3(x, 0.98, z), ry(a + q), |s| s.card(O, vec2(0.52, 0.52), tx(t), !0));
            }
        }
        s.joint(vec3(0.0, 0.02, 0.78), rx(-0.5 + (p.age * 2.1).sin() * 0.1), |s| s.cube(vec3(0.0, -0.05, 0.12), vec3(0.18, 0.14, 0.34), sk(Skin::Pelt), hide));
        // Head sways as if always listening
        let nod = (p.age * 0.9).sin() * 0.10 + (p.stride * 4.2).sin() * 0.05;
        s.joint(vec3(0.0, 0.06, -0.78), ry((p.age * 0.53).sin() * 0.22) * rx(nod), |s| {
            s.cube(vec3(0.0, 0.0, -0.10), vec3(0.34, 0.32, 0.36), sk(Skin::Pelt), hide);
            s.cube(vec3(0.0, 0.0, -0.40), vec3(0.50, 0.44, 0.42), sk(Skin::Pelt), pale);
            s.cube(vec3(0.0, -0.10, -0.64), vec3(0.38, 0.22, 0.14), sk(Skin::Pelt), rgb(0x8F8A68));
            eyes(s, vec3(0.0, 0.08, -0.62), 0.18, vec2(0.07, 0.10), 0x20180F, 0.0);
            for x in [-0.22, 0.22f32] {
                s.joint(vec3(x, 0.20, -0.34), rz(-x * 2.6) * rx(0.3), |s| {
                    s.cube(vec3(0.0, 0.10, 0.0), vec3(0.10, 0.24, 0.10), tx(Tex::LanternBark), !0);
                    s.cube(vec3(0.0, 0.26, 0.03), vec3(0.06, 0.16, 0.06), tx(Tex::LanternBark), !0);
                });
            }
        });
    });
}

fn tuftling(s: &mut Stage, p: &Pose) {
    let c = [0xF4EDE2, 0xE7C9A8, 0xC9D3E6, 0xEBB9B4][(p.seed >> 7 & 3) as usize];
    let coat = rgb(c);
    let hop = (p.stride * 5.0).sin().abs() * 0.10 * p.pace.min(1.0);
    let squash = 1.0 + (p.age * 2.4).sin() * 0.025 - hop * 0.6;
    for x in [-0.10, 0.10] {
        s.cube(vec3(x, 0.05, -0.02 + (p.stride * 5.0).cos() * 0.05 * p.pace), vec3(0.09, 0.10, 0.18), sk(Skin::Plain), rgb(0xE08A4A));
    }
    s.joint(vec3(0.0, 0.32 + hop, 0.0), rx(-hop * 1.6), |s| {
        s.cube(O, vec3(0.50 / squash, 0.44 * squash, 0.52), sk(Skin::Fluff), coat);
        s.cube(vec3(0.0, 0.0, 0.0), vec3(0.42, 0.52 * squash, 0.42), sk(Skin::Fluff), coat);
        s.cube(vec3(0.0, 0.0, 0.0), vec3(0.42, 0.34, 0.60), sk(Skin::Fluff), coat);
        s.cube(vec3(0.0, 0.10, 0.33), vec3(0.18, 0.18, 0.14), sk(Skin::Fluff), !0);
        s.cube(vec3(0.0, 0.0, -0.33), vec3(0.09, 0.07, 0.09), sk(Skin::Plain), rgb(0xE08A4A));
        eyes(s, vec3(0.0, 0.08, -0.29), 0.14, vec2(0.07, 0.09), 0x1A1420, 0.0);
        // Long feathered ears trail behind each hop
        for x in [-1.0, 1.0f32] {
            let flop = -0.5 - hop * 5.0 + (p.age * 1.7 + x).sin() * 0.10;
            s.joint(vec3(x * 0.15, 0.24, 0.02), rx(flop) * rz(-x * 0.35), |s| {
                s.cube(vec3(0.0, 0.15, 0.0), vec3(0.11, 0.32, 0.05), sk(Skin::Feather), coat);
                s.cube(vec3(0.0, 0.33, 0.0), vec3(0.07, 0.10, 0.04), sk(Skin::Feather), rgb(0x6A5A78));
            });
        }
    });
}

fn stiltstrider(s: &mut Stage, p: &Pose) {
    let leg = rgb(0xC9714E);
    let down = rgb(0xE9E2D2);
    let ink = rgb(0x3E4A66);
    let g = p.stride * 2.4;
    for (x, ph) in [(-0.14, 0.0), (0.14, std::f32::consts::PI)] {
        let a = (g + ph).sin() * 0.55 * p.pace.min(1.0);
        let lift = ((g + ph).cos() * 0.9 * p.pace.min(1.0)).max(0.0);
        s.joint(vec3(x, 1.46, 0.06), rx(a), |s| {
            s.cube(vec3(0.0, -0.34, 0.0), vec3(0.09, 0.72, 0.09), sk(Skin::Plain), leg);
            s.joint(vec3(0.0, -0.70, 0.0), rx(-lift), |s| {
                s.cube(O, vec3(0.12, 0.12, 0.12), sk(Skin::Plain), rgb(0xA9573A));
                s.cube(vec3(0.0, -0.36, 0.0), vec3(0.06, 0.74, 0.06), sk(Skin::Plain), leg);
                s.cube(vec3(0.0, -0.73, -0.07), vec3(0.20, 0.04, 0.26), sk(Skin::Plain), leg);
            });
        });
    }
    let bob = (g * 2.0).sin() * 0.04 * p.pace;
    s.joint(vec3(0.0, 1.66 + bob, 0.0), rx(0.12), |s| {
        s.cube(O, vec3(0.44, 0.42, 0.78), sk(Skin::Feather), down);
        s.cube(vec3(0.0, 0.05, 0.10), vec3(0.50, 0.28, 0.70), sk(Skin::Feather), ink);
        for (i, a) in [(-1.0f32, 0.25f32), (0.0, 0.0), (1.0, -0.25)] {
            s.joint(vec3(i * 0.10, 0.06, 0.40), ry(a) * rx(-0.35), |s| s.cube(vec3(0.0, 0.0, 0.26), vec3(0.12, 0.04, 0.54), sk(Skin::Feather), ink));
        }
        let dip = if p.pace < 0.1 { ((p.age * 0.35 + (p.seed & 7) as f32).sin() - 0.72).max(0.0) * 6.5 } else { 0.0 };
        s.joint(vec3(0.0, 0.12, -0.34), rx(-0.35 - dip * 0.9), |s| {
            s.cube(vec3(0.0, 0.30, 0.0), vec3(0.15, 0.66, 0.15), sk(Skin::Feather), down);
            s.joint(vec3(0.0, 0.64, 0.0), rx(0.25 - dip * 0.3), |s| {
                s.cube(vec3(0.0, 0.05, -0.05), vec3(0.22, 0.22, 0.30), sk(Skin::Feather), down);
                s.cube(vec3(0.0, 0.0, -0.40), vec3(0.08, 0.07, 0.44), sk(Skin::Plain), rgb(0x2B2F40));
                s.cube(vec3(0.0, 0.0, -0.60), vec3(0.07, 0.06, 0.08), sk(Skin::Plain), leg);
                eyes(s, vec3(0.0, 0.08, -0.13), 0.115, vec2(0.03, 0.06), 0xF2BE4E, 0.2);
                for a in [-0.4, 0.0, 0.4f32] {
                    s.joint(vec3(0.0, 0.16, 0.06), rx(-0.7) * rz(a), |s| s.cube(vec3(0.0, 0.14, 0.0), vec3(0.03, 0.30, 0.03), sk(Skin::Plain), rgb(0xD9485A)));
                }
            });
        });
    });
}

fn glimmerfin(s: &mut Stage, p: &Pose) {
    let c = rgb([0x5FB0CE, 0x7C8FE0, 0x4FBE9E, 0xE08AA0][(p.seed >> 9 & 3) as usize]);
    let w = p.age * 9.0;
    s.joint(vec3(0.0, 0.18, 0.0), ry(w.sin() * 0.10) * rx(p.pitch), |s| {
        s.cube(vec3(0.0, 0.0, -0.08), vec3(0.13, 0.26, 0.34), sk(Skin::Scales), c);
        s.cube(vec3(0.0, -0.01, -0.29), vec3(0.10, 0.18, 0.12), sk(Skin::Scales), c);
        s.lamp(vec3(0.0, 0.03, -0.06), vec3(0.145, 0.035, 0.42), sk(Skin::Plain), rgb(0xD8FFF6), 0.8);
        eyes(s, vec3(0.0, 0.04, -0.28), 0.055, vec2(0.02, 0.05), 0x101018, 0.0);
        s.joint(vec3(0.0, 0.0, 0.10), ry((w - 0.9).sin() * 0.45), |s| {
            s.cube(vec3(0.0, 0.0, 0.08), vec3(0.09, 0.18, 0.18), sk(Skin::Scales), c);
            s.joint(vec3(0.0, 0.0, 0.17), ry((w - 1.8).sin() * 0.55), |s| {
                for a in [0.6, -0.6] {
                    s.joint(O, rx(a), |s| s.cube(vec3(0.0, 0.0, 0.10), vec3(0.02, 0.10, 0.22), sk(Skin::Scales), c));
                }
            });
        });
        s.cube(vec3(0.0, 0.17, -0.02), vec3(0.02, 0.10, 0.18), sk(Skin::Scales), c);
    });
}

fn lanternmoth(s: &mut Stage, p: &Pose) {
    let beat = (p.age * 15.0).sin();
    s.joint(vec3(0.0, 0.18, 0.0), rx(0.25), |s| {
        s.cube(vec3(0.0, 0.02, -0.08), vec3(0.11, 0.11, 0.14), sk(Skin::Fluff), rgb(0x8A78C0));
        s.cube(vec3(0.0, 0.0, 0.06), vec3(0.09, 0.09, 0.16), sk(Skin::Fluff), rgb(0x5C4C94));
        let pulse = 0.75 + 0.25 * (p.age * 2.3).sin();
        s.lamp(vec3(0.0, -0.02, 0.21), vec3(0.12, 0.12, 0.16), sk(Skin::Plain), rgb(0xFFD98A), pulse);
        for x in [-1.0, 1.0f32] {
            s.joint(vec3(x * 0.03, 0.09, -0.12), rx(0.7) * rz(-x * 0.5), |s| s.cube(vec3(0.0, 0.08, 0.0), vec3(0.012, 0.18, 0.05), sk(Skin::Feather), rgb(0xD8C8F0)));
            // Wings lie flat, hinged at the shoulder
            s.joint(vec3(x * 0.05, 0.05, 0.0), rz(x * (0.25 + beat * 0.75)), |s| {
                s.joint(vec3(x * 0.24, 0.0, 0.02), rx(1.571) * ry(if x > 0.0 { 0.0 } else { std::f32::consts::PI }), |s| s.card(O, vec2(0.48, 0.52), sk(Skin::Wing), !0));
            });
        }
    });
}

fn gloam(s: &mut Stage, p: &Pose) {
    let w = p.age * 1.7;
    let mist = sk(Skin::Smoke);
    let lean = p.pace.min(1.0) * 0.30;
    let hover = 0.22 + (w * 0.9).sin() * 0.06;
    // A torn hem of mist that narrows to nothing: it never touches the ground
    for i in 0..7 {
        let k = i as f32 / 6.0;
        let size = 0.10 + 0.44 * (k * 1.15).min(1.0).powf(0.8);
        let trail = (1.0 - k) * (0.18 + lean * 1.4);
        let off = vec3((w * 1.3 + k * 4.0).sin() * 0.09 * (1.1 - k), 0.0, trail + (w + k * 3.0).cos() * 0.05 * (1.1 - k));
        s.joint(vec3(0.0, hover + k * 0.92, 0.0) + off, ry(w * 0.25 * (1.0 - k) + k * 0.8), |s| s.cube(O, vec3(size, 0.19, size * 0.82), mist, !0));
    }
    s.joint(vec3(0.0, hover + 1.12, -lean * 0.35), rx(lean * 0.5) * rz((w * 0.7).sin() * 0.07), |s| {
        // Mantle, and an ember where a chest would be
        s.cube(vec3(0.0, 0.0, 0.0), vec3(0.76, 0.24, 0.42), mist, !0);
        s.cube(vec3(0.0, 0.14, 0.02), vec3(0.52, 0.14, 0.36), mist, rgb(0xDCE8F4));
        let c = if p.hunting { 0xFF8A4A } else { 0x9CF0E0 };
        let beat = 0.7 + 0.3 * (p.age * if p.hunting { 7.0 } else { 2.0 }).sin();
        s.lamp(vec3(0.0, -0.06, -0.20), vec3(0.12, 0.12, 0.08), sk(Skin::Plain), rgb(c), beat);
        // No face: a tall slit of light under a crescent moon of horn
        s.joint(vec3(0.0, 0.40, -0.04), ry((w * 0.5).sin() * 0.18), |s| {
            s.cube(O, vec3(0.26, 0.38, 0.26), mist, rgb(0xE8F2FA));
            s.lamp(vec3(0.0, 0.0, -0.14), vec3(0.035, 0.24, 0.02), sk(Skin::Plain), rgb(c), 1.0);
            for i in 0..9 {
                let a = (i as f32 / 8.0 - 0.5) * 3.7;
                let thick = 0.105 - (a * 0.048).abs();
                s.joint(vec3(a.sin() * 0.34, 0.10 - a.cos() * 0.34 + 0.36, 0.06), rz(a), |s| s.cube(O, vec3(0.15, thick, thick * 0.8), sk(Skin::Plain), rgb(0xF2EBD6)));
            }
        });
    });
    for x in [-1.0, 1.0f32] {
        let reach = if p.hunting { 1.05 + p.lunge * 0.7 } else { 0.35 } + (w * 1.2 + x).sin() * 0.14;
        s.joint(vec3(x * 0.40, hover + 1.10, -lean * 0.3), rx(reach) * rz(x * 0.42), |s| {
            // Sleeves that thin into ribbons instead of hands
            for i in 0..4 {
                let k = i as f32 / 3.0;
                let curl = (w * 1.9 + k * 2.6 + x).sin() * 0.05 * k;
                s.cube(vec3(curl, -0.10 - k * 0.52, 0.0), vec3(0.19 - k * 0.13, 0.22, 0.13 - k * 0.08), mist, !0);
            }
        });
    }
}

fn shardback(s: &mut Stage, p: &Pose) {
    let g = p.stride * 6.5;
    s.joint(vec3(0.0, 0.36 + (g * 2.0).sin() * 0.015 * p.pace, 0.0), rx(-p.lunge * 0.25), |s| {
        s.cube(vec3(0.0, 0.0, 0.12), vec3(0.78, 0.30, 0.86), sk(Skin::Chitin), !0);
        s.cube(vec3(0.0, 0.10, 0.18), vec3(0.62, 0.24, 0.66), sk(Skin::Chitin), rgb(0xB8C8F0));
        s.cube(vec3(0.0, -0.02, -0.46), vec3(0.46, 0.24, 0.34), sk(Skin::Chitin), !0);
        // Crystals grown through the carapace
        for (i, &(x, z, h, a, b)) in [(0.0, 0.10, 0.46, 0.0, 0.25), (-0.22, 0.02, 0.32, 0.45, 0.1), (0.22, 0.06, 0.34, -0.42, 0.15), (-0.12, 0.38, 0.30, 0.28, 0.6), (0.14, 0.40, 0.26, -0.3, 0.65), (0.0, -0.20, 0.24, 0.1, -0.2)].iter().enumerate() {
            let t = if i % 2 == 0 { Tex::CrystalCyan } else { Tex::CrystalRose };
            s.joint(vec3(x, 0.18, z), rz(a) * rx(b) * ry(0.785), |s| {
                s.cube(vec3(0.0, h * 0.4, 0.0), vec3(0.13, h * 0.9, 0.13), tx(t), !0);
                s.cube(vec3(0.0, h * 0.9, 0.0), vec3(0.07, h * 0.3, 0.07), tx(t), !0);
            });
        }
        for (x, y) in [(-0.15, 0.06), (-0.05, 0.09), (0.05, 0.09), (0.15, 0.06)] {
            s.lamp(vec3(x, y, -0.635), vec3(0.05, 0.05, 0.02), sk(Skin::Plain), rgb(if p.hunting { 0xFFF2B0 } else { 0x8CF2FF }), 0.95);
        }
        for x in [-1.0, 1.0f32] {
            // Claws carried high, one always a little ahead of the other
            let snap = 0.16 + (p.age * 3.1 + x).sin().max(0.0) * 0.30 + p.lunge * 0.5;
            let raise = if p.hunting { 0.55 } else { 0.15 } + p.lunge * 0.5;
            s.joint(vec3(x * 0.34, 0.02, -0.42), ry(-x * 0.55) * rx(raise), |s| {
                s.cube(vec3(0.0, 0.0, -0.20), vec3(0.13, 0.13, 0.44), sk(Skin::Chitin), !0);
                s.joint(vec3(0.0, 0.02, -0.42), ry(x * 0.75) * rx(-raise * 0.8), |s| {
                    s.cube(vec3(0.0, 0.0, -0.12), vec3(0.24, 0.20, 0.28), sk(Skin::Chitin), rgb(0xC8D8FF));
                    for (y, a) in [(0.06, 1.0f32), (-0.06, -1.0)] {
                        s.joint(vec3(0.0, y, -0.24), rx(a * snap), |s| {
                            s.cube(vec3(0.0, 0.0, -0.15), vec3(0.15, 0.08, 0.32), sk(Skin::Chitin), rgb(0xE8EEFF));
                            s.cube(vec3(0.0, -a * 0.03, -0.32), vec3(0.07, 0.06, 0.10), tx(Tex::CrystalCyan), !0);
                        });
                    }
                });
            });
            for i in 0..3 {
                let ph = g + i as f32 * 2.094 + if x > 0.0 { std::f32::consts::PI } else { 0.0 };
                let step = ph.sin() * 0.32 * p.pace.min(1.0);
                let lift = ph.cos().max(0.0) * 0.35 * p.pace.min(1.0);
                let z = -0.14 + i as f32 * 0.28;
                s.joint(vec3(x * 0.36, 0.0, z), ry(x * (step + (i as f32 - 1.0) * -0.36)) * rz(x * (0.55 + lift)), |s| {
                    s.cube(vec3(x * 0.20, 0.0, 0.0), vec3(0.42, 0.09, 0.09), sk(Skin::Chitin), !0);
                    s.joint(vec3(x * 0.40, 0.0, 0.0), rz(x * -1.75), |s| s.cube(vec3(x * 0.26, 0.0, 0.0), vec3(0.54, 0.06, 0.06), sk(Skin::Chitin), rgb(0xC8D4F4)));
                });
            }
        }
    });
}

fn thornling(s: &mut Stage, p: &Pose) {
    let bark = tx(Tex::CinderBark);
    let g = p.stride * 5.0;
    for i in 0..3 {
        let a = i as f32 * 2.094 + 0.5;
        let k = (g + i as f32 * 2.094).sin() * 0.35 * p.pace.min(1.0);
        s.joint(vec3(a.sin() * 0.12, 0.34, -a.cos() * 0.12), ry(-a) * rx(0.55 + k), |s| {
            s.cube(vec3(0.0, -0.14, 0.0), vec3(0.11, 0.34, 0.11), bark, !0);
            s.joint(vec3(0.0, -0.28, 0.0), rx(-0.75), |s| s.cube(vec3(0.0, -0.06, 0.0), vec3(0.08, 0.20, 0.08), bark, !0));
        });
    }
    let sway = (p.age * 1.6).sin() * 0.05;
    s.joint(vec3(0.0, 0.38, 0.0), rz(sway) * rx(-p.lunge * 0.5), |s| {
        s.cube(vec3(0.0, 0.16, 0.0), vec3(0.32, 0.40, 0.30), bark, !0);
        s.joint(vec3(0.02, 0.36, 0.0), rz(-0.12) * ry(0.3), |s| {
            s.cube(vec3(0.0, 0.14, 0.0), vec3(0.38, 0.32, 0.36), bark, !0);
            // One wide slit of an eye
            s.joint(O, ry(-0.3), |s| {
                s.lamp(vec3(0.0, 0.16, -0.205), vec3(0.22, 0.05 + (p.age * 0.7).sin().abs() * 0.02, 0.03), sk(Skin::Plain), rgb(if p.hunting { 0xFF8A3C } else { 0xFFD27A }), 1.0);
            });
            for (i, &(x, z, a, b)) in [(-0.13, -0.05, 0.5, 0.2), (0.12, -0.06, -0.55, 0.15), (0.0, 0.08, 0.05, -0.35), (-0.10, 0.12, 0.35, -0.6), (0.14, 0.10, -0.4, -0.5)].iter().enumerate() {
                s.joint(vec3(x, 0.28, z), rz(a) * rx(b), |s| {
                    let h = 0.24 + (i % 3) as f32 * 0.07;
                    s.cube(vec3(0.0, h * 0.5, 0.0), vec3(0.05, h, 0.05), bark, rgb(0xF0D0A8));
                    if i % 2 == 0 {
                        s.joint(vec3(0.0, h, 0.0), ry(p.seed as f32 % 3.0), |s| s.card(O, vec2(0.26, 0.26), tx(Tex::CinderLeaf), !0));
                    }
                });
            }
        });
        for x in [-1.0, 1.0f32] {
            let up = if x > 0.0 { p.lunge * 2.2 } else { 0.0 };
            s.joint(vec3(x * 0.17, 0.26, 0.0), rx(0.3 + up + (g + x).sin() * 0.3 * p.pace) * rz(x * 0.35), |s| {
                s.cube(vec3(0.0, -0.18, 0.0), vec3(0.08, 0.40, 0.08), bark, !0);
                s.cube(vec3(0.0, -0.40, 0.0), vec3(0.03, 0.14, 0.03), bark, rgb(0xF4D8B0));
            });
        }
    });
}

fn cinderhound(s: &mut Stage, p: &Pose) {
    let g = p.stride * 3.6;
    let coal = sk(Skin::Charcoal);
    let run = p.pace.min(1.0);
    for (x, z, ph) in [(-0.17, -0.36, 0.0), (0.17, -0.36, 2.6), (-0.17, 0.40, 3.5), (0.17, 0.40, 6.0)] {
        let a = (g + ph).sin() * 0.75 * run;
        s.joint(vec3(x, 0.58, z), rx(a), |s| {
            s.cube(vec3(0.0, -0.13, 0.0), vec3(0.14, 0.34, 0.19), coal, !0);
            s.joint(vec3(0.0, -0.28, 0.03), rx(-0.3 - (g + ph).cos().max(0.0) * 0.8 * run), |s| {
                s.cube(vec3(0.0, -0.14, 0.0), vec3(0.09, 0.30, 0.10), coal, !0);
                s.cube(vec3(0.0, -0.28, -0.05), vec3(0.11, 0.05, 0.18), sk(Skin::Plain), rgb(0x1E1819));
            });
        });
    }
    let arch = (g * 1.0).sin() * 0.10 * run;
    s.joint(vec3(0.0, 0.66, 0.0), rx(arch), |s| {
        s.cube(vec3(0.0, 0.02, -0.24), vec3(0.40, 0.40, 0.48), coal, !0);
        s.cube(vec3(0.0, 0.0, 0.18), vec3(0.28, 0.28, 0.50), coal, !0);
        s.cube(vec3(0.0, 0.02, 0.44), vec3(0.32, 0.32, 0.24), coal, !0);
        // A mane of live embers
        for i in 0..7 {
            let k = i as f32 / 6.0;
            let h = 0.13 + (p.age * 7.0 + i as f32 * 1.9).sin() * 0.04;
            s.joint(vec3(0.0, 0.20 - k * 0.05, -0.42 + k * 0.75), rx(-0.75) * rz((i as f32 * 2.4).sin() * 0.3), |s| {
                s.lamp(vec3(0.0, h * 0.5, 0.0), vec3(0.07, h, 0.05), sk(Skin::Plain), rgb([0xFF8A2A, 0xFFC25A, 0xF0502A][i % 3]), 1.0);
            });
        }
        s.joint(vec3(0.0, 0.12, 0.54), rx(-0.7 + (p.age * 3.0).sin() * 0.15), |s| {
            s.cube(vec3(0.0, 0.0, 0.18), vec3(0.08, 0.08, 0.38), coal, !0);
            s.lamp(vec3(0.0, 0.0, 0.40), vec3(0.11, 0.11, 0.14), sk(Skin::Plain), rgb(0xFF9A3C), 1.0);
        });
        s.joint(vec3(0.0, 0.14, -0.46), rx(-0.15 - p.lunge * 0.3), |s| {
            s.cube(vec3(0.0, 0.06, -0.10), vec3(0.22, 0.24, 0.26), coal, !0);
            s.cube(vec3(0.0, 0.10, -0.28), vec3(0.30, 0.26, 0.28), coal, !0);
            s.cube(vec3(0.0, 0.05, -0.52), vec3(0.17, 0.13, 0.28), coal, !0);
            s.joint(vec3(0.0, -0.01, -0.38), rx(0.12 + p.lunge * 0.6), |s| s.cube(vec3(0.0, -0.03, -0.12), vec3(0.14, 0.06, 0.26), coal, !0));
            eyes(s, vec3(0.0, 0.15, -0.425), 0.09, vec2(0.06, 0.045), 0xFFF0A0, 1.0);
            for x in [-0.11, 0.11f32] {
                s.joint(vec3(x, 0.22, -0.20), rx(0.5) * rz(-x * 2.0), |s| s.cube(vec3(0.0, 0.10, 0.0), vec3(0.07, 0.24, 0.04), coal, !0));
            }
        });
    });
}

fn colossus(s: &mut Stage, p: &Pose) {
    let stone = tx(Tex::FellTile);
    let g = p.stride * 1.5;
    let walk = p.pace.min(1.0);
    for (x, ph) in [(-0.62, 0.0), (0.62, std::f32::consts::PI)] {
        s.joint(vec3(x, 1.55, 0.0), rx((g + ph).sin() * 0.45 * walk), |s| {
            s.cube(vec3(0.0, -0.36, 0.0), vec3(0.62, 0.82, 0.66), stone, !0);
            s.cube(vec3(0.0, -1.02, 0.02), vec3(0.74, 0.62, 0.78), tx(Tex::MossyBrick), !0);
            s.cube(vec3(0.0, -1.44, -0.10), vec3(0.86, 0.24, 1.04), stone, !0);
        });
    }
    let heave = (p.age * 0.8).sin() * 0.03;
    s.joint(vec3(0.0, 1.75 + heave, 0.0), rz((g).sin() * 0.05 * walk) * rx(p.lunge * 0.25), |s| {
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
            for q in [0.0, 1.571] {
                s.joint(vec3(x, 2.05, z), ry(a + q), |s| s.card(O, vec2(0.6, 0.6), tx(Tex::TealGrass), !0));
            }
        }
        s.joint(vec3(0.0, 1.80, -0.24), ry((p.age * 0.4).sin() * 0.25), |s| {
            s.cube(vec3(0.0, 0.22, 0.0), vec3(0.84, 0.56, 0.74), stone, !0);
            s.cube(vec3(0.0, 0.54, 0.02), vec3(0.98, 0.14, 0.86), tx(Tex::DarkBrick), !0);
            s.lamp(vec3(0.0, 0.24, -0.38), vec3(0.50, 0.10, 0.04), sk(Skin::Plain), rgb(if p.hunting { 0xFF6A4A } else { 0x7FF0FF }), 1.0);
        });
        for x in [-1.0, 1.0f32] {
            // Shoulders float free of the body
            let drift = (p.age * 1.1 + x).sin() * 0.05;
            s.cube(vec3(x * 1.32, 1.52 + drift, 0.0), vec3(0.72, 0.62, 0.86), tx(Tex::MossyBrick), !0);
            let swing = -(g + if x > 0.0 { 0.0 } else { std::f32::consts::PI }).sin() * 0.35 * walk + p.lunge * 1.9;
            s.joint(vec3(x * 1.34, 1.20, 0.0), rx(swing) * rz(x * 0.08), |s| {
                s.cube(vec3(0.0, -0.40, 0.0), vec3(0.50, 0.80, 0.52), stone, !0);
                s.cube(vec3(0.0, -1.10, 0.0), vec3(0.62, 0.64, 0.64), tx(Tex::WaystoneRune), !0);
                s.cube(vec3(0.0, -1.62, -0.04), vec3(0.80, 0.52, 0.80), tx(Tex::DarkBrick), !0);
            });
        }
    });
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

/// The wanderer's own arm and whatever it is holding, in view space.
pub struct HandPose {
    /// 0..1 through a swing, 0 at rest.
    pub swing: f32,
    /// 0 lowered while switching, 1 raised.
    pub raise: f32,
    pub bob: Vec2,
    /// How far a bow is drawn.
    pub draw: f32,
    pub sway: Vec2,
}

pub fn hand(s: &mut Stage, held: u16, any: bool, p: &HandPose) {
    use fellspar_core::item::{FIRST_ITEM, Use, item};
    let arc = (p.swing * std::f32::consts::PI).sin();
    let whip = (p.swing.sqrt() * std::f32::consts::PI).sin();
    let base = vec3(0.52 + p.bob.x * 0.5 + p.sway.x - whip * 0.22, -0.50 + p.bob.y * 0.6 + p.sway.y - (1.0 - p.raise) * 0.7 + arc * 0.10, -0.86 - arc * 0.22);
    let turn = ry(0.10 + whip * 0.5) * rx(-whip * 0.95);
    if !any {
        // Bare forearm reaching in from the corner
        s.joint(base + vec3(0.08, -0.12, 0.16), turn * rx(1.02) * ry(-0.22) * rz(0.12), |s| {
            s.cube(vec3(0.0, -0.10, 0.0), vec3(0.17, 0.56, 0.17), sk(Skin::Sleeve), !0);
            s.cube(vec3(0.0, 0.24, 0.0), vec3(0.14, 0.18, 0.13), sk(Skin::Plain), rgb(0xC9916A));
        });
        return;
    }
    let flat = held >= FIRST_ITEM || matches!(fellspar_core::block::reg().def(held).shape, fellspar_core::block::Shape::Cross | fellspar_core::block::Shape::Pad);
    if flat {
        let does = item(held).does;
        let tool = matches!(does, Use::Tool { .. });
        if matches!(does, Use::Bow) {
            let k = p.draw;
            s.joint(base + vec3(-0.16 - k * 0.14, 0.12 + k * 0.08, 0.02), turn * ry(-1.25 + k * 0.1) * rz(-0.75), |s| s.slab_card(0.72, crate::paint::item_layer(held)));
            if k > 0.0 {
                s.joint(base + vec3(-0.30, 0.18, 0.10 + k * 0.28), rx(0.03), |s| missile(s, Kind::Arrow, &Pose { age: 0.0, stride: 0.0, pace: 0.0, pitch: 0.0, hunting: false, lunge: 0.0, seed: 0 }));
            }
            return;
        }
        let size = if tool { 0.78 } else { 0.42 };
        let lift = if tool { vec3(-0.02, 0.16, 0.0) } else { vec3(-0.02, 0.04, 0.0) };
        // Turned edge-on so the thickness shows
        let hold = if tool { ry(-1.15) * rz(0.12) } else { ry(-0.55) };
        s.joint(base + lift, turn * hold, |s| s.slab_card(size, if held >= FIRST_ITEM { crate::paint::item_layer(held) } else { fellspar_core::block::reg().tex[held as usize][0] as u32 }));
        s.joint(base + vec3(0.10, -0.22, 0.12), turn * rx(1.02) * ry(-0.22) * rz(0.12), |s| {
            s.cube(vec3(0.0, -0.10, 0.0), vec3(0.15, 0.50, 0.15), sk(Skin::Sleeve), !0);
            s.cube(vec3(0.0, 0.20, 0.0), vec3(0.13, 0.14, 0.12), sk(Skin::Plain), rgb(0xC9916A));
        });
    } else {
        s.joint(base + vec3(-0.02, 0.02, 0.0), turn * ry(0.72) * rx(0.06), |s| s.thing(held, 0.36));
    }
}
