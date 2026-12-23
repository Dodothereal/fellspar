//! Drawing tools for the texture painter. Everything tiles.

use fellspar_core::noise::{mix, unit};

pub const SIZE: usize = 128;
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
#[inline]
pub fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Three-stop ramp: dark at 0, mid at 0.5, light at 1.
pub fn ramp(p: &[Rgb; 3], t: f32) -> Rgb {
    if t < 0.5 { blend(p[0], p[1], t * 2.0) } else { blend(p[1], p[2], t * 2.0 - 1.0) }
}
pub fn pal(d: u32, m: u32, l: u32) -> [Rgb; 3] {
    [hex(d), hex(m), hex(l)]
}
#[inline]
pub fn rnd(a: i32, b: i32, s: u32) -> f32 {
    unit(mix(a, 0, b, s))
}

/// Tiling gradient noise, about -1..1. `n` is the number of cells per tile.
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

/// Nearest point of a tiling jittered grid.
#[derive(Clone, Copy)]
pub struct Cell {
    /// Distance to the nearest and second nearest points, in cells.
    pub f1: f32,
    pub f2: f32,
    pub id: u32,
    /// Offset from the nearest point.
    pub dx: f32,
    pub dy: f32,
}
pub fn cells(u: f32, v: f32, nx: i32, ny: i32, jitter: f32, seed: u32) -> Cell {
    let (x, y) = (u * nx as f32, v * ny as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let mut c = Cell { f1: 9.0, f2: 9.0, id: 0, dx: 0.0, dy: 0.0 };
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (gx, gy) = (ix + ox, iy + oy);
            let h = mix(gx.rem_euclid(nx), 2, gy.rem_euclid(ny), seed);
            let px = gx as f32 + 0.5 + (unit(h) - 0.5) * jitter;
            let py = gy as f32 + 0.5 + (unit(h.wrapping_mul(0x9E37_79B1)) - 0.5) * jitter;
            let (dx, dy) = (x - px, y - py);
            let d = (dx * dx + dy * dy).sqrt();
            if d < c.f1 {
                c = Cell { f1: d, f2: c.f1, id: h, dx, dy };
            } else if d < c.f2 {
                c.f2 = d;
            }
        }
    }
    c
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

    /// Stamp a shape around (cx, cy). `f` gets offsets in tile units and
    /// returns coverage and paint, or `None` outside. Wraps when `tile`.
    pub fn stamp(&mut self, cx: f32, cy: f32, r: f32, tile: bool, f: impl Fn(f32, f32) -> Option<(f32, Px)>) {
        let s = SIZE as f32;
        let (x0, x1) = (((cx - r) * s).floor() as i32, ((cx + r) * s).ceil() as i32);
        let (y0, y1) = (((cy - r) * s).floor() as i32, ((cy + r) * s).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (tx, ty) = if tile {
                    (x.rem_euclid(SIZE as i32), y.rem_euclid(SIZE as i32))
                } else if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
                    continue;
                } else {
                    (x, y)
                };
                let (dx, dy) = ((x as f32 + 0.5) / s - cx, (y as f32 + 0.5) / s - cy);
                if let Some((k, p)) = f(dx, dy) {
                    let i = ty as usize * SIZE + tx as usize;
                    let k = k.clamp(0.0, 1.0);
                    let under = self.alpha[i];
                    // Colour spreads fully where nothing is painted yet, so
                    // filtered edges never pick up black.
                    let kc = if under < 0.01 { 1.0 } else { k };
                    self.rgb[i] = blend(self.rgb[i], p.c, kc);
                    self.alpha[i] = under + (p.a - under) * k;
                    self.height[i] = lerp(self.height[i], p.h, k);
                    self.gloss[i] = lerp(self.gloss[i], p.gloss, k);
                    self.glow[i] = lerp(self.glow[i], p.glow, k);
                }
            }
        }
    }

    /// Soft-edged curved stroke from `a` to `b`, tapering from `w0` to `w1`.
    #[allow(clippy::too_many_arguments)]
    pub fn stroke(&mut self, a: [f32; 2], b: [f32; 2], bend: f32, w0: f32, w1: f32, tile: bool, paint: impl Fn(f32, f32) -> Px) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-4);
        let (nx, ny) = (-dy / len, dx / len);
        let steps = (len * SIZE as f32 * 1.2).ceil() as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let k = bend * (t * (1.0 - t)) * 4.0 * len;
            let (px, py) = (a[0] + dx * t + nx * k, a[1] + dy * t + ny * k);
            let w = lerp(w0, w1, t).max(0.3 / SIZE as f32);
            self.stamp(px, py, w + 1.0 / SIZE as f32, tile, |ox, oy| {
                let d = (ox * ox + oy * oy).sqrt();
                let cov = ((w - d) * SIZE as f32 + 0.5).clamp(0.0, 1.0);
                let side = (ox * nx + oy * ny) / w;
                (cov > 0.0).then(|| (cov, paint(t, side)))
            });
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

/// Small deterministic generator for scattering shapes.
pub struct Dice(pub u32);
impl Dice {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        unit(self.0.wrapping_mul(0x9E37_79B1))
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}
