//! Drawing tools for the texture painter. Everything tiles.

#[cfg(test)]
use fellspar_core::noise::{mix, unit};

pub const SIZE: usize = 32;
pub type Rgb = [f32; 3];

/// A surface being painted: colour, opacity, relief, polish and glow.
#[derive(Clone)]
pub struct Art {
    pub rgb: Vec<Rgb>,
    pub alpha: Vec<f32>,
    pub height: Vec<f32>,
    pub gloss: Vec<f32>,
    pub glow: Vec<f32>,
    /// How strongly `height` bends the normal.
    pub relief: f32,
}

pub fn hex(c: u32) -> Rgb {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
#[inline]
pub fn tone(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}
/// Tiling gradient noise, about -1..1. `n` is the number of cells per tile.
#[cfg(test)]
pub fn noise(u: f32, v: f32, n: i32, seed: u32) -> f32 {
    let (x, y) = (u * n as f32, v * n as f32);
    let (x0, y0) = (x.floor(), y.floor());
    let (dx, dy) = (x - x0, y - y0);
    let g = |ix: i32, iy: i32, fx: f32, fy: f32| {
        let h = mix(ix.rem_euclid(n), 1, iy.rem_euclid(n), seed);
        let a = unit(h) * std::f32::consts::TAU;
        a.cos() * fx + a.sin() * fy
    };
    let (ix, iy) = (x0 as i32, y0 as i32);
    let f = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (su, sv) = (f(dx), f(dy));
    let a = lerp(g(ix, iy, dx, dy), g(ix + 1, iy, dx - 1.0, dy), su);
    let b = lerp(g(ix, iy + 1, dx, dy - 1.0), g(ix + 1, iy + 1, dx - 1.0, dy - 1.0), su);
    lerp(a, b, sv) * 1.5
}

#[cfg(test)]
pub fn fbm(u: f32, v: f32, n: i32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut a, mut t, mut f) = (0.0, 1.0, 0.0, n);
    for o in 0..oct {
        s += noise(u, v, f, seed + o * 131) * a;
        t += a;
        a *= 0.5;
        f *= 2;
    }
    s / t
}

/// Everything one pixel of a texture is made of.
#[derive(Clone, Copy)]
pub struct Px {
    pub c: Rgb,
    pub a: f32,
    pub h: f32,
    pub gloss: f32,
    pub glow: f32,
}
impl Px {
    pub fn new(c: Rgb, h: f32) -> Px {
        Px { c, a: 1.0, h, gloss: 0.12, glow: 0.0 }
    }
    pub fn gloss(mut self, g: f32) -> Px {
        self.gloss = g;
        self
    }
    pub fn glow(mut self, g: f32) -> Px {
        self.glow = g;
        self
    }
    pub fn alpha(mut self, a: f32) -> Px {
        self.a = a;
        self
    }
}

impl Art {
    pub fn blank() -> Art {
        let n = SIZE * SIZE;
        Art { rgb: vec![[0.0; 3]; n], alpha: vec![0.0; n], height: vec![0.0; n], gloss: vec![0.1; n], glow: vec![0.0; n], relief: 1.0 }
    }

    /// Paint every pixel from its (u, v); v grows downward.
    pub fn fill(relief: f32, f: impl Fn(f32, f32) -> Px) -> Art {
        let mut a = Art::blank();
        a.relief = relief;
        a.each(|_, u, v| f(u, v));
        a
    }

    pub fn each(&mut self, f: impl Fn(Px, f32, f32) -> Px) {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let i = y * SIZE + x;
                let old = Px { c: self.rgb[i], a: self.alpha[i], h: self.height[i], gloss: self.gloss[i], glow: self.glow[i] };
                let p = f(old, (x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32);
                self.rgb[i] = p.c;
                self.alpha[i] = p.a;
                self.height[i] = p.h;
                self.gloss[i] = p.gloss;
                self.glow[i] = p.glow;
            }
        }
    }

    /// Light trapped by higher neighbors. Bake the short-range component
    /// into solid materials so mortar, wood joints and rock clefts retain
    /// their depth in the shade without any per-frame shadow samples.
    pub(super) fn contact_shade(&mut self) {
        let scale = self.relief.min(1.0);
        let ring = |x: usize, y: usize, d: usize| {
            let at = |u: usize, v: usize| self.height[(v % SIZE) * SIZE + u % SIZE];
            (at(x + d, y) + at(x + SIZE - d, y) + at(x, y + d) + at(x, y + SIZE - d)) * 0.25
        };
        for (i, c) in self.rgb.iter_mut().enumerate() {
            let (x, y) = (i % SIZE, i / SIZE);
            let center = self.height[i];
            let fine = ring(x, y, 1);
            let wide = ring(x, y, 3);
            // Compare against a wider ring as well as neighboring pixels.
            // Suppress isolated noise and leave emissive paint untouched.
            let step = (center * 0.60 + fine * 0.40 - wide) * scale;
            let gain = (step * 0.36).clamp(-0.075, 0.035) * (1.0 - self.glow[i].min(1.0));
            *c = tone(*c, 1.0 + gain);
        }
    }

    /// RGBA8 colour (sRGB) and surface map (normal x, normal y, gloss, glow).
    pub fn bake(&self) -> (Vec<u8>, Vec<u8>) {
        let n = SIZE * SIZE;
        let (mut col, mut sur) = (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4));
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let i = y * SIZE + x;
                let c = self.rgb[i];
                col.extend_from_slice(&[q(c[0]), q(c[1]), q(c[2]), q(self.alpha[i])]);
                let at = |x: usize, y: usize| self.height[(y % SIZE) * SIZE + x % SIZE];
                let dx = at(x + SIZE - 1, y) - at(x + 1, y);
                let dy = at(x, y + SIZE - 1) - at(x, y + 1);
                let k = self.relief * 3.2;
                let (nx, ny) = (dx * k, -dy * k);
                let l = (nx * nx + ny * ny + 1.0).sqrt();
                sur.extend_from_slice(&[q(nx / l * 0.5 + 0.5), q(ny / l * 0.5 + 0.5), q(self.gloss[i]), q(self.glow[i])]);
            }
        }
        (col, sur)
    }
}
