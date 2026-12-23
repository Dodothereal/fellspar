//! Debris, dust, sparks, leaves and weather.

use crate::paint::{items::Skin, skin_layer};
use crate::render::actors::{CARD, Stage, WHOLE, all_faces, light, rgb};
use fellspar_core::block::{self, Shape, State, id, id_of, reg};
use fellspar_core::noise::{mix, unit};
use fellspar_core::tex::Tex;
use fellspar_core::world::World;
use glam::{DVec3, Mat4, Quat, Vec3, Vec4, vec3};

#[derive(Clone, Copy)]
struct Speck {
    pos: DVec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
    layer: u32,
    tint: u32,
    uv: Vec4,
    glow: f32,
    gravity: f32,
    drag: f32,
    /// Drawn as a camera-facing picture instead of a crumb.
    flat: bool,
    spin: f32,
    solid: bool,
}

pub struct Particles {
    list: Vec<Speck>,
    seed: u32,
}

const MOST: usize = 5000;

impl Default for Particles {
    fn default() -> Self {
        Particles { list: Vec::new(), seed: 0xACE1 }
    }
}

impl Particles {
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
    fn push(&mut self, s: Speck) {
        if self.list.len() < MOST {
            self.list.push(s);
        }
    }

    fn crumb(&mut self, at: DVec3, vel: Vec3, s: State, size: f32) {
        let r = reg();
        let layer = r.face_tex(s, 0) as u32;
        // Each crumb shows its own scrap of the block's surface.
        let uv = Vec4::new(self.f() * 0.8 + 0.1, self.f() * 0.8 + 0.1, 0.9, 0.9);
        let life = 0.5 + self.f() * 0.7;
        self.push(Speck { pos: at, vel, age: 0.0, life, size, layer, tint: !0, uv, glow: 0.0, gravity: 17.0, drag: 0.6, flat: false, spin: 0.0, solid: true });
    }

    /// A block bursting apart.
    pub fn burst(&mut self, p: [i32; 3], s: State) {
        if matches!(reg().def(s).shape, Shape::Air | Shape::Fluid) {
            return;
        }
        let n = if matches!(reg().def(s).shape, Shape::Cross | Shape::Pad) { 9 } else { 26 };
        for _ in 0..n {
            let o = DVec3::new(self.f() as f64, self.f() as f64, self.f() as f64);
            let v = vec3(self.n() * 1.9, self.f() * 3.2 + 0.4, self.n() * 1.9);
            let size = 0.05 + self.f() * 0.08;
            self.crumb(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64) + o, v, s, size);
        }
    }

    /// Chips from the face being dug.
    pub fn chips(&mut self, p: [i32; 3], face: usize, s: State, n: usize) {
        let d = block::FACE_DIR[face];
        for _ in 0..n {
            let mut o = Vec3::new(self.f(), self.f(), self.f());
            o[face / 2] = if face & 1 == 0 { 1.03 } else { -0.03 };
            let v = vec3(d[0] as f32, d[1] as f32, d[2] as f32) * 1.3 + vec3(self.n(), self.f() * 1.6, self.n());
            let size = 0.035 + self.f() * 0.05;
            self.crumb(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64) + o.as_dvec3(), v, s, size);
        }
    }

    pub fn dust(&mut self, at: DVec3, n: usize, spread: f32, c: u32) {
        for _ in 0..n {
            let vel = vec3(self.n() * spread, self.f() * spread * 0.6, self.n() * spread);
            let (life, size, spin) = (0.4 + self.f() * 0.6, 0.16 + self.f() * 0.22, self.f() * 6.0);
            let o = DVec3::new(self.n() as f64 * 0.3, self.f() as f64 * 0.2, self.n() as f64 * 0.3);
            self.push(Speck { pos: at + o, vel, age: 0.0, life, size, layer: skin_layer(Skin::Puff), tint: rgb(c), uv: Vec4::new(0.0, 0.0, 1.0, 1.0), glow: 0.0, gravity: -0.4, drag: 2.6, flat: true, spin, solid: false });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sparks(&mut self, at: DVec3, n: usize, speed: f32, up: f32, c: u32, life: f32, size: f32, gravity: f32) {
        for _ in 0..n {
            let vel = vec3(self.n() * speed, self.f() * speed + up, self.n() * speed);
            let life = life * (0.6 + self.f() * 0.8);
            let size = size * (0.6 + self.f() * 0.8);
            self.push(Speck { pos: at, vel, age: 0.0, life, size, layer: skin_layer(Skin::Spark), tint: rgb(c), uv: Vec4::new(0.0, 0.0, 1.0, 1.0), glow: 1.0, gravity, drag: 1.4, flat: true, spin: 0.0, solid: false });
        }
    }

    pub fn splash(&mut self, at: DVec3, n: usize) {
        for _ in 0..n {
            let vel = vec3(self.n() * 2.2, 1.6 + self.f() * 3.4, self.n() * 2.2);
            let (life, size) = (0.4 + self.f() * 0.5, 0.04 + self.f() * 0.06);
            self.push(Speck { pos: at, vel, age: 0.0, life, size, layer: skin_layer(Skin::Spark), tint: rgb(0xBFEAF2), uv: Vec4::new(0.0, 0.0, 1.0, 1.0), glow: 0.0, gravity: 15.0, drag: 0.4, flat: true, spin: 0.0, solid: false });
        }
    }

    /// Small life in the air: falling leaves, fireflies, flames and spores.
    pub fn ambient(&mut self, w: &World, eye: DVec3, night: bool, dt: f32) {
        // About five hundred looks a second, whatever the frame rate.
        let tries = (dt * 520.0 + self.f()) as usize;
        for _ in 0..tries.min(40) {
            let d = 13.0;
            let p = eye + DVec3::new((self.n() * d) as f64, (self.n() * d * 0.6) as f64, (self.n() * d) as f64);
            let c = p.floor().as_ivec3();
            let s = w.get(c.x, c.y, c.z);
            let mid = DVec3::new(c.x as f64 + 0.5, c.y as f64 + 0.5, c.z as f64 + 0.5);
            match id_of(s) {
                id::WICK => {
                    let tip = mid + DVec3::Y * 0.12;
                    self.sparks(tip, 1, 0.06, 0.35, 0xFFB04A, 0.6, 0.035, -0.6);
                }
                id::KILN_LIT if self.f() < 0.5 => self.sparks(mid + DVec3::Y * 0.6, 1, 0.12, 0.7, 0xFF8A3A, 1.1, 0.04, -0.4),
                id::EMBERFLOW if w.get(c.x, c.y + 1, c.z) == id::AIR && self.f() < 0.25 => {
                    self.sparks(mid + DVec3::Y * 0.4, 1, 0.5, 2.2, 0xFF9A3C, 1.6, 0.05, 2.0);
                }
                i @ (id::LANTERN_LEAF | id::DUSK_LEAF | id::CINDER_LEAF) if w.get(c.x, c.y - 1, c.z) == id::AIR && self.f() < 0.05 => {
                    let layer = reg().tex[i as usize][0] as u32;
                    let vel = vec3(self.n() * 0.5, -0.5, self.n() * 0.5);
                    let uv = Vec4::new(self.f() * 0.8, self.f() * 0.8, 0.16, 0.16);
                    let spin = self.f() * 6.0;
                    self.push(Speck { pos: mid - DVec3::Y * 0.55, vel, age: 0.0, life: 6.0, size: 0.13, layer, tint: !0, uv, glow: 0.0, gravity: 0.7, drag: 0.9, flat: true, spin, solid: true });
                }
                id::GLOWCAP | id::GLOWMOSS | id::HANGING_VINE | id::DUSKBELL if self.f() < 0.35 => {
                    self.sparks(mid + DVec3::Y * 0.3, 1, 0.12, 0.10, 0x7CF5DC, 3.2, 0.030, -0.03);
                }
                id::AIR if night && self.f() < 0.035 && c.y >= w.sky_at(c.x, c.z) - 1 && c.y < w.sky_at(c.x, c.z) + 4 && !w.biome_at(c.x, c.z).cold() && !w.biome_at(c.x, c.z).arid() => {
                    self.sparks(mid, 1, 0.35, 0.05, 0xE8FF9A, 4.0, 0.035, -0.02);
                }
                _ => {}
            }
        }
    }

    pub fn update(&mut self, w: &World, dt: f32) {
        for s in &mut self.list {
            s.age += dt;
            s.vel.y -= s.gravity * dt;
            s.vel *= 1.0 - (s.drag * dt).min(0.9);
            let next = s.pos + (s.vel * dt).as_dvec3();
            if s.solid {
                let c = next.floor().as_ivec3();
                if reg().solid(w.get(c.x, c.y, c.z)) {
                    // Come to rest on whatever is below; slide off walls.
                    let under = s.pos.floor().as_ivec3();
                    if c.y < under.y || s.vel.y < 0.0 {
                        s.vel = Vec3::ZERO;
                        s.gravity = 0.0;
                    } else {
                        s.vel.x *= -0.2;
                        s.vel.z *= -0.2;
                    }
                    continue;
                }
            }
            s.pos = next;
        }
        self.list.retain(|s| s.age < s.life);
    }

    /// Add everything to the stage. `face` turns pictures toward the camera.
    pub fn draw(&self, stage: &mut Stage, w: &World, eye: DVec3, face: Quat) {
        for s in &self.list {
            let c = s.pos.floor().as_ivec3();
            stage.light = light(w.light_at(c.x, c.y, c.z));
            let left = 1.0 - s.age / s.life;
            let size = s.size * if s.flat { (left * 3.0).min(1.0) } else { left.sqrt().min(1.0) };
            let rel = (s.pos - eye).as_vec3();
            if s.flat {
                let turn = face * Quat::from_rotation_z(s.spin + s.age * if s.uv.z < 0.5 { 1.4 } else { 0.0 });
                stage.at = Mat4::from_rotation_translation(turn, rel);
                stage.push(Vec3::ZERO, Vec3::new(size, size, 0.001), all_faces(s.layer), s.tint, s.uv, CARD | WHOLE | ((s.glow * 255.0) as u32) << 8);
            } else {
                stage.at = Mat4::from_translation(rel);
                stage.push(Vec3::ZERO, Vec3::splat(size), all_faces(s.layer), s.tint, s.uv, 0);
            }
        }
        stage.at = Mat4::IDENTITY;
    }

    /// Rain or snow around the camera. Stateless: each drop is a function of
    /// time, so nothing needs updating.
    pub fn weather(&self, stage: &mut Stage, w: &World, eye: DVec3, clock: f32, rain: f32, snow: f32, face: Quat) {
        let amount = rain.max(snow);
        if amount < 0.03 {
            return;
        }
        let count = (amount * if snow > rain { 900.0 } else { 800.0 }) as i32;
        let reach = 17.0f32;
        let plain = skin_layer(Skin::Plain);
        for i in 0..count {
            let h = mix(i, 11, 0, 0x5EA5);
            let (fx, fz) = (unit(h), unit(h.rotate_left(11)));
            let speed = if snow > rain { 1.6 + unit(h.rotate_left(5)) * 0.9 } else { 17.0 + unit(h.rotate_left(5)) * 5.0 };
            // Drops stay put in the world as the camera moves past them.
            let wrap = |v: f64, f: f32| {
                let span = reach as f64 * 2.0;
                let base = f as f64 * span;
                base + ((v - base) / span).round() * span
            };
            let drift = if snow > rain { (clock * 0.7 + i as f32).sin() as f64 * 0.8 } else { 0.0 };
            let (x, z) = (wrap(eye.x, fx) + drift, wrap(eye.z, fz) + drift * 0.6);
            let fall = (clock * speed + unit(h.rotate_left(19)) * 34.0) as f64;
            let y = eye.y + 13.0 - (fall + eye.y).rem_euclid(26.0);
            let top = w.sky_at(x.floor() as i32, z.floor() as i32) as f64;
            if y < top {
                continue;
            }
            let rel = Vec3::new((x - eye.x) as f32, (y - eye.y) as f32, (z - eye.z) as f32);
            stage.light = Vec4::new(1.0, 0.0, 0.0, 0.0);
            if snow > rain {
                stage.at = Mat4::from_rotation_translation(face, rel);
                stage.push(Vec3::ZERO, Vec3::new(0.055, 0.055, 0.001), all_faces(skin_layer(Skin::Spark)), !0, Vec4::new(0.0, 0.0, 1.0, 1.0), CARD | WHOLE);
            } else {
                stage.at = Mat4::from_translation(rel);
                stage.push(Vec3::ZERO, Vec3::new(0.012, 0.62, 0.012), all_faces(plain), rgb(0xA8C8DC), Vec4::ZERO, 0);
            }
        }
        stage.at = Mat4::IDENTITY;
        let _ = Tex::Water;
    }
}
