//! Explosions have a short luminous core, a fast ground wave and a
//! slower column of smoke. Fragments carry the local block's texture.
use super::*;

impl Particles {
    pub fn rocket_trail(&mut self, at: DVec3, stride: DVec3) {
        let n = self.count((stride.length() / 0.62).ceil() as usize);
        for i in 0..n {
            let at = at - stride * (i as f64 / n as f64);
            let wind = vec3(self.n(), self.f(), self.n()) * 0.62;
            let mut s = Speck::new(Form::Plume, at, wind, 0.42 + self.f() * 0.33, 0.40 + self.f() * 0.34);
            s.spin = self.f() * TAU;
            s.tint = rgb(if i % 2 == 0 { 0xFCEDD1 } else { 0xACB7BA });
            s.gravity = -1.6;
            self.list.push(s);
        }
    }

    pub fn explosion(&mut self, at: DVec3, state: State) {
        for i in 0..self.count(88) {
            let side = vec3(self.n(), self.n() * 0.82, self.n()).normalize_or_zero();
            let speed = 5.0 + self.f() * 19.0;
            let velocity = side * speed + Vec3::Y * 4.0;
            let mut s = Speck::new(Form::Fire, at, velocity, 0.32 + self.f() * 0.38, 0.57 + self.f() * 1.6);
            s.spin = self.f() * TAU;
            s.tint = rgb([0xFF6928, 0xFF9922, 0xFFE88E][i % 3]);
            s.drag = 2.9;
            self.list.push(s);
        }
        let count = self.count(65);
        for i in 0..count {
            let a = (i as f32 * 0.618_034).fract() * TAU;
            let edge = i % 2 == 0;
            let speed = if edge { 20.0 + self.f() * 6.0 } else { 3.0 + self.f() * 7.0 };
            let rise = if edge { self.f() * 2.0 } else { 6.0 + self.f() * 12.0 };
            let velocity = vec3(a.sin() * speed, rise, a.cos() * speed);
            let mut s = Speck::new(Form::Plume, at, velocity, if edge { 0.8 } else { 1.6 + self.f() }, 1.1 + self.f() * 2.5);
            s.spin = self.f() * TAU;
            s.tint = rgb(if edge {
                0xD5C9B2
            } else if i % 3 == 0 {
                0x3A3033
            } else {
                0x756D67
            });
            s.drag = if edge { 1.85 } else { 1.34 };
            s.gravity = -1.8;
            self.list.push(s);
        }
        for i in 0..self.count(88) {
            let velocity = vec3(self.n(), self.f() * 1.2, self.n()) * (8.0 + self.f() * 15.0);
            let size = 0.10 + self.f() * 0.43;
            if state != id::AIR && i % 2 == 0 {
                self.crumb(at, velocity, reg().face_tex(state, i % 6) as u32, size);
            } else {
                let mut s = Speck::new(Form::Spark, at, velocity, 0.8 + self.f() * 0.5, size * 0.60);
                s.tint = rgb(0xFFA935);
                s.gravity = 18.0;
                s.drag = 1.36;
                self.list.push(s);
            }
        }
    }
}
