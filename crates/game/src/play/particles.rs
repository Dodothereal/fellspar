//! Debris, dust, sparks, leaves and weather.

mod air;
mod blast;
mod draw;

use crate::paint::{items::Skin, skin_layer};
use crate::render::actors::{CARD, Stage, WHOLE, all_faces, light, rgb};
use fellspar_core::block::{self, Shape, State, id, id_of, reg};
use fellspar_core::noise::{mix, unit};
use fellspar_core::world::World;
use fellspar_core::worldgen::Dimension;
use glam::{DVec3, Mat4, Quat, Vec3, Vec4, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
enum Form {
    Chip { layer: u32, u: f32, v: f32 },
    Leaf { layer: u32, u: f32, v: f32 },
    Dust,
    Plume,
    Fire,
    Spark,
    Shard,
    Drop,
    Ember,
    Mote,
}

#[derive(Clone, Copy)]
struct Speck {
    pos: DVec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
    tint: u32,
    gravity: f32,
    drag: f32,
    spin: f32,
    form: Form,
}

impl Speck {
    fn new(form: Form, pos: DVec3, vel: Vec3, life: f32, size: f32) -> Self {
        Self { form, pos, vel, life, size, age: 0.0, tint: !0, gravity: 0.0, drag: 0.0, spin: 0.0 }
    }
}

pub struct Particles {
    list: Vec<Speck>,
    seed: u32,
    probes: f32,
    density: f32,
}

const MOST: usize = 5000;

impl Default for Particles {
    fn default() -> Self {
        Particles { list: Vec::new(), seed: 0xACE1, probes: 0.0, density: 1.0 }
    }
}

impl Particles {
    pub fn set_density(&mut self, density: f32) {
        self.density = density.clamp(0.0, 1.0);
        if self.density == 0.0 {
            self.list.clear();
            self.probes = 0.0;
        }
    }

    fn count(&self, n: usize) -> usize {
        // A single ambient speck is already throttled by the probe rate.
        ((n as f32 * self.density).ceil() as usize).min(MOST - self.len())
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    fn f(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        unit(self.seed.wrapping_mul(0x9E37_79B1))
    }

    fn n(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }

    fn crumb(&mut self, pos: DVec3, vel: Vec3, layer: u32, size: f32) {
        let form = Form::Chip { layer, u: self.f() * 0.8 + 0.1, v: self.f() * 0.8 + 0.1 };
        let life = 0.45 + self.f() * 0.55;
        let spin = self.f() * TAU;
        self.list.push(Speck { gravity: 17.0, drag: 0.6, spin, ..Speck::new(form, pos, vel, life, size) });
    }

    /// Pieces fly out from the block centre, carrying flecks of the broken surface.
    pub fn burst(&mut self, p: [i32; 3], s: State) {
        let count = match reg().def(s).shape {
            Shape::Air | Shape::Fluid => return,
            Shape::Cross | Shape::Pad => 9,
            _ => 22,
        };
        let centre = DVec3::from_array(p.map(f64::from)) + 0.5;
        for i in 0..self.count(count) {
            let o = vec3(self.n(), self.n(), self.n());
            let v = o * (1.1 + self.f() * 1.3) + Vec3::Y * 1.6;
            let size = 0.045 + self.f() * 0.075;
            self.crumb(centre + o.as_dvec3() * 0.43, v, reg().face_tex(s, i % 6) as u32, size);
        }
    }

    /// Chips from the face being dug.
    pub fn chips(&mut self, p: [i32; 3], face: usize, s: State, n: usize) {
        let normal = Vec3::from_array(block::FACE_DIR[face].map(|v| v as f32));
        let layer = reg().face_tex(s, face) as u32;
        let centre = DVec3::from_array(p.map(f64::from)) + 0.5;
        for _ in 0..self.count(n) {
            let mut o = vec3(self.n(), self.n(), self.n()) * 0.42;
            o[face / 2] = normal[face / 2] * 0.54;
            let v = normal * (1.2 + self.f()) + vec3(self.n(), self.f() * 1.1, self.n());
            let size = 0.035 + self.f() * 0.05;
            self.crumb(centre + o.as_dvec3(), v, layer, size);
        }
    }

    pub fn dust(&mut self, at: DVec3, n: usize, spread: f32, c: u32) {
        for _ in 0..self.count(n) {
            let vel = vec3(self.n(), self.f() * 0.6, self.n()) * spread;
            let o = vec3(self.n() * 0.3, self.f() * 0.2, self.n() * 0.3);
            let mut s = Speck::new(Form::Dust, at + o.as_dvec3(), vel, 0.35 + self.f() * 0.5, 0.12 + self.f() * 0.19);
            s.spin = self.f() * TAU;
            s.tint = rgb(c);
            s.gravity = -0.4;
            s.drag = 2.6;
            self.list.push(s);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sparks(&mut self, at: DVec3, n: usize, speed: f32, up: f32, c: u32, life: f32, size: f32, gravity: f32) {
        // Dense sprays (waystone travel) open in a loose ring. A tangential
        // kick curls the fragments away from the eye as they rise.
        let ring = n >= 16;
        let n = self.count(n);
        for i in 0..n {
            let mut s = if ring {
                let angle = (i as f32 + self.f()) * TAU / n as f32;
                let (x, z) = angle.sin_cos();
                let radial = vec3(x, 0.0, z);
                let offset = radial * (0.52 + self.f() * 0.42) + Vec3::Y * (0.14 + self.n() * 0.58);
                let vel = radial * (0.52 + self.f() * 0.52) + vec3(z * 0.46, self.f() * 0.94, -x * 0.46);
                let life = life * (0.67 + self.f() * 0.33);
                let size = size * (0.32 + self.f() * 0.31);
                Speck::new(Form::Shard, at + offset.as_dvec3(), vel * speed + Vec3::Y * up, life, size)
            } else {
                let vel = vec3(self.n() * speed, self.f() * speed + up, self.n() * speed);
                Speck::new(Form::Spark, at, vel, life * (0.6 + self.f() * 0.8), size * (0.55 + self.f() * 0.52))
            };
            s.spin = self.f() * TAU;
            s.tint = rgb(c);
            s.gravity = gravity;
            s.drag = 1.4;
            self.list.push(s);
        }
    }

    pub fn splash(&mut self, at: DVec3, n: usize) {
        for _ in 0..self.count(n) {
            let vel = vec3(self.n() * 2.2, 1.6 + self.f() * 3.4, self.n() * 2.2);
            let mut s = Speck::new(Form::Drop, at, vel, 0.4 + self.f() * 0.5, 0.03 + self.f() * 0.045);
            s.tint = rgb(if self.f() < 0.5 { 0x9DDEF2 } else { 0x68B9E0 });
            s.gravity = 15.0;
            s.drag = 0.4;
            self.list.push(s);
        }
    }

    pub fn update(&mut self, w: &World, dt: f32) {
        self.list.retain_mut(|s| {
            s.age += dt;
            if s.age >= s.life {
                return false;
            }
            let solid = matches!(s.form, Form::Chip { .. } | Form::Leaf { .. });
            if solid && s.gravity == 0.0 {
                return true; // Resting on the ground.
            }
            if solid {
                s.spin += dt * if matches!(s.form, Form::Chip { .. }) { 8.0 } else { 1.4 };
            }
            s.vel.y -= s.gravity * dt;
            s.vel *= 1.0 - (s.drag * dt).min(0.9);
            let next = s.pos + (s.vel * dt).as_dvec3();
            if solid {
                let c = next.floor().as_ivec3();
                let prev = s.pos.floor().as_ivec3();
                if c != prev && reg().solid(w.get(c.x, c.y, c.z)) {
                    if c.y < prev.y {
                        // One small bounce for hard impacts. Stop light debris.
                        s.pos.y = prev.y as f64 + (s.size * 0.35) as f64;
                        if s.vel.y < -2.0 {
                            s.vel *= vec3(0.54, -0.18, 0.54);
                        } else {
                            s.vel = Vec3::ZERO;
                            s.gravity = 0.0;
                        }
                    } else {
                        if c.x != prev.x { s.vel.x *= -0.2; }
                        if c.z != prev.z { s.vel.z *= -0.2; }
                        if c.y > prev.y { s.vel.y *= -0.2; }
                    }
                    return true;
                }
            }
            s.pos = next;
            true
        });
    }
}

#[cfg(test)]
mod tests;
