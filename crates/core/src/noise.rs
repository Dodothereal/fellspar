//! Gradient noise evaluated in batches.
//!
//! The kernels are branch-free loops over fixed-size arrays, which LLVM turns
//! into NEON or AVX2 without any intrinsics. Coordinates are split into an
//! integer lattice cell and a small local offset before the `f32` maths, so
//! precision does not degrade far from the origin.

/// Samples processed per kernel call.
pub const LANES: usize = 16;

#[inline(always)]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline(always)]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline(always)]
fn hash2(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

#[inline(always)]
fn hash3(x: u32, y: u32, z: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ z.wrapping_mul(0xC2B2_AE3D) ^ seed;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// General-purpose integer hash for placement decisions.
#[inline(always)]
pub fn mix(a: i32, b: i32, c: i32, seed: u32) -> u32 {
    let h = hash3(a as u32, b as u32, c as u32, seed ^ 0x5bd1_e995);
    let h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 16)
}

/// Uniform float in 0..1 from a hash.
#[inline(always)]
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline(always)]
fn grad2(h: u32, x: f32, y: f32) -> f32 {
    let gx = ((h & 0xFFFF) as i32 - 0x8000) as f32;
    let gy = ((h >> 16) as i32 - 0x8000) as f32;
    (gx * x + gy * y) * (1.0 / 32768.0)
}

#[inline(always)]
fn grad3(h: u32, x: f32, y: f32, z: f32) -> f32 {
    let gx = ((h & 0x7FF) as i32 - 0x400) as f32;
    let gy = ((h >> 11 & 0x7FF) as i32 - 0x400) as f32;
    let gz = ((h >> 22) as i32 - 0x200) as f32 * 2.0;
    (gx * x + gy * y + gz * z) * (1.0 / 1024.0)
}

/// Normalises each kernel to roughly -1..1.
const AMP2: f32 = 1.9;
const AMP3: f32 = 1.75;

/// One octave of 2D noise. `cx`/`cy` are integer cell offsets shared by the batch.
#[inline]
pub fn perlin2(seed: u32, cx: i32, cy: i32, x: &[f32; LANES], y: &[f32; LANES], out: &mut [f32; LANES]) {
    for i in 0..LANES {
        let (fx, fy) = (x[i].floor(), y[i].floor());
        let xi = (cx.wrapping_add(fx as i32)) as u32;
        let yi = (cy.wrapping_add(fy as i32)) as u32;
        let (dx, dy) = (x[i] - fx, y[i] - fy);
        let (u, v) = (fade(dx), fade(dy));
        let a = grad2(hash2(xi, yi, seed), dx, dy);
        let b = grad2(hash2(xi.wrapping_add(1), yi, seed), dx - 1.0, dy);
        let c = grad2(hash2(xi, yi.wrapping_add(1), seed), dx, dy - 1.0);
        let d = grad2(hash2(xi.wrapping_add(1), yi.wrapping_add(1), seed), dx - 1.0, dy - 1.0);
        out[i] = lerp(lerp(a, b, u), lerp(c, d, u), v) * AMP2;
    }
}

/// One octave of 3D noise.
#[inline]
pub fn perlin3(
    seed: u32,
    cell: [i32; 3],
    x: &[f32; LANES],
    y: &[f32; LANES],
    z: &[f32; LANES],
    out: &mut [f32; LANES],
) {
    for i in 0..LANES {
        let (fx, fy, fz) = (x[i].floor(), y[i].floor(), z[i].floor());
        let xi = (cell[0].wrapping_add(fx as i32)) as u32;
        let yi = (cell[1].wrapping_add(fy as i32)) as u32;
        let zi = (cell[2].wrapping_add(fz as i32)) as u32;
        let (dx, dy, dz) = (x[i] - fx, y[i] - fy, z[i] - fz);
        let (u, v, w) = (fade(dx), fade(dy), fade(dz));
        let (x1, y1, z1) = (xi.wrapping_add(1), yi.wrapping_add(1), zi.wrapping_add(1));
        let a = grad3(hash3(xi, yi, zi, seed), dx, dy, dz);
        let b = grad3(hash3(x1, yi, zi, seed), dx - 1.0, dy, dz);
        let c = grad3(hash3(xi, y1, zi, seed), dx, dy - 1.0, dz);
        let d = grad3(hash3(x1, y1, zi, seed), dx - 1.0, dy - 1.0, dz);
        let e = grad3(hash3(xi, yi, z1, seed), dx, dy, dz - 1.0);
        let f = grad3(hash3(x1, yi, z1, seed), dx - 1.0, dy, dz - 1.0);
        let g = grad3(hash3(xi, y1, z1, seed), dx, dy - 1.0, dz - 1.0);
        let h = grad3(hash3(x1, y1, z1, seed), dx - 1.0, dy - 1.0, dz - 1.0);
        let lo = lerp(lerp(a, b, u), lerp(c, d, u), v);
        let hi = lerp(lerp(e, f, u), lerp(g, h, u), v);
        out[i] = lerp(lo, hi, w) * AMP3;
    }
}

/// Splits a world coordinate times frequency into lattice cell and offset.
#[inline(always)]
fn split(v: f64) -> (i32, f32) {
    let c = v.floor();
    (c as i64 as i32, (v - c) as f32)
}

/// How octaves are combined.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Plain fractal sum.
    Fbm,
    /// Sharp crests: each octave is `1 - |n|`, weighted by the one before.
    Ridged,
    /// Rounded pillows: `|n|`.
    Billow,
}

/// A regular grid of 2D sample positions, row-major with x fastest.
#[derive(Clone, Copy, Debug)]
pub struct Grid2 {
    pub x0: f64,
    pub z0: f64,
    pub step: f64,
    pub nx: usize,
    pub nz: usize,
}

/// Parameters for a fractal field.
#[derive(Clone, Copy, Debug)]
pub struct Fractal {
    pub seed: u32,
    /// Size of the largest features, in blocks.
    pub wavelength: f64,
    pub octaves: u32,
    pub gain: f32,
    pub lacunarity: f64,
    pub kind: Kind,
}

impl Fractal {
    pub const fn new(seed: u32, wavelength: f64, octaves: u32) -> Self {
        Fractal { seed, wavelength, octaves, gain: 0.5, lacunarity: 2.03, kind: Kind::Fbm }
    }
    pub const fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    pub const fn gain(mut self, g: f32) -> Self {
        self.gain = g;
        self
    }

    /// Fill `out` with the field. Octaves finer than two samples are skipped,
    /// which is what makes distant terrain cheap. `warp` displaces the sample
    /// positions, in blocks.
    pub fn grid(&self, world_seed: u32, g: &Grid2, warp: Option<(&[f32], &[f32])>, out: &mut [f32]) {
        let n = g.nx * g.nz;
        debug_assert!(out.len() >= n);
        out[..n].fill(0.0);
        let mut freq = 1.0 / self.wavelength;
        let mut amp = 1.0f32;
        let mut norm = 0.0f32;
        let mut weight = [1.0f32; 4096];
        let ridged = self.kind == Kind::Ridged;
        debug_assert!(!ridged || n <= 4096);
        for o in 0..self.octaves {
            // Drop octaves the grid cannot represent, but keep the first.
            if o > 0 && 1.0 / freq < g.step * 2.0 {
                break;
            }
            let seed = world_seed ^ self.seed.wrapping_add(o.wrapping_mul(0x6C07_8965));
            let (cx, ox) = split(g.x0 * freq);
            let step = (g.step * freq) as f32;
            let fq = freq as f32;
            for iz in 0..g.nz {
                let (cz, oz) = split((g.z0 + iz as f64 * g.step) * freq);
                let row = iz * g.nx;
                let mut ix = 0;
                while ix < g.nx {
                    let m = LANES.min(g.nx - ix);
                    let mut xs = [0.0f32; LANES];
                    let mut zs = [oz; LANES];
                    for i in 0..LANES {
                        xs[i] = ox + (ix + i) as f32 * step;
                    }
                    if let Some((wx, wz)) = warp {
                        for i in 0..m {
                            xs[i] += wx[row + ix + i] * fq;
                            zs[i] += wz[row + ix + i] * fq;
                        }
                    }
                    let mut v = [0.0f32; LANES];
                    perlin2(seed, cx, cz, &xs, &zs, &mut v);
                    let dst = &mut out[row + ix..row + ix + m];
                    match self.kind {
                        Kind::Fbm => {
                            for i in 0..m {
                                dst[i] += v[i] * amp;
                            }
                        }
                        Kind::Billow => {
                            for i in 0..m {
                                dst[i] += v[i].abs() * amp;
                            }
                        }
                        Kind::Ridged => {
                            let w = &mut weight[row + ix..row + ix + m];
                            for i in 0..m {
                                let r = 1.0 - v[i].abs().min(1.0);
                                let r = r * r * w[i];
                                w[i] = (r * 1.8).clamp(0.0, 1.0);
                                dst[i] += r * amp;
                            }
                        }
                    }
                    ix += m;
                }
            }
            norm += amp;
            amp *= self.gain;
            freq *= self.lacunarity;
        }
        let s = 1.0 / norm;
        for v in &mut out[..n] {
            *v *= s;
        }
    }

    /// Single 2D sample, for placement tests that need only a few points.
    pub fn at(&self, world_seed: u32, x: f64, z: f64) -> f32 {
        let mut out = [0.0f32; 1];
        self.grid(world_seed, &Grid2 { x0: x, z0: z, step: 1.0, nx: 1, nz: 1 }, None, &mut out);
        out[0]
    }
}

/// A regular 3D lattice, ordered y slowest, then z, then x fastest.
#[derive(Clone, Copy, Debug)]
pub struct Grid3 {
    pub origin: [f64; 3],
    pub step: [f64; 3],
    pub n: [usize; 3],
}

/// Accumulate fractal 3D noise. `wavelength` may differ per axis to squash caves.
pub fn grid3(seed: u32, g: &Grid3, wavelength: [f64; 3], octaves: u32, gain: f32, out: &mut [f32]) {
    let [nx, ny, nz] = g.n;
    let plane = nx * nz;
    let total = plane * ny;
    out[..total].fill(0.0);
    let mut k = 1.0f64;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    // Offsets for one horizontal plane, padded to whole batches.
    let mut px = [0.0f32; 256];
    let mut pz = [0.0f32; 256];
    debug_assert!(plane <= 256);
    for o in 0..octaves {
        let s = seed.wrapping_add(o.wrapping_mul(0x6C07_8965));
        let f = [k / wavelength[0], k / wavelength[1], k / wavelength[2]];
        let (cx, ox) = split(g.origin[0] * f[0]);
        let (cz, oz) = split(g.origin[2] * f[2]);
        let (sx, sz) = ((g.step[0] * f[0]) as f32, (g.step[2] * f[2]) as f32);
        for iz in 0..nz {
            for ix in 0..nx {
                px[iz * nx + ix] = ox + ix as f32 * sx;
                pz[iz * nx + ix] = oz + iz as f32 * sz;
            }
        }
        for iy in 0..ny {
            let (cy, oy) = split((g.origin[1] + iy as f64 * g.step[1]) * f[1]);
            let dst = &mut out[iy * plane..(iy + 1) * plane];
            let mut at = 0;
            while at < plane {
                let m = LANES.min(plane - at);
                let mut xs = [0.0f32; LANES];
                let mut zs = [0.0f32; LANES];
                xs[..m].copy_from_slice(&px[at..at + m]);
                zs[..m].copy_from_slice(&pz[at..at + m]);
                let mut v = [0.0f32; LANES];
                perlin3(s, [cx, cy, cz], &xs, &[oy; LANES], &zs, &mut v);
                for i in 0..m {
                    dst[at + i] += v[i] * amp;
                }
                at += m;
            }
        }
        norm += amp;
        amp *= gain;
        k *= 2.03;
    }
    let s = 1.0 / norm;
    for v in &mut out[..total] {
        *v *= s;
    }
}

/// Smooth ramp from 0 at `a` to 1 at `b`; works with `a > b` too.
#[inline(always)]
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Piecewise-linear curve through sorted `(x, y)` points with eased segments.
#[inline]
pub fn curve(points: &[(f32, f32)], x: f32) -> f32 {
    let mut prev = points[0];
    if x <= prev.0 {
        return prev.1;
    }
    for &p in &points[1..] {
        if x < p.0 {
            let t = (x - prev.0) / (p.0 - prev.0);
            // Half linear, half smooth: soft joins without flat spots.
            let s = t * t * (3.0 - 2.0 * t);
            return prev.1 + (p.1 - prev.1) * (0.5 * t + 0.5 * s);
        }
        prev = p;
    }
    prev.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_matches_single_samples_and_is_offset_invariant() {
        let f = Fractal::new(7, 80.0, 4);
        let g = Grid2 { x0: -1000.0, z0: 250.0, step: 1.0, nx: 40, nz: 24 };
        let mut a = vec![0.0; 40 * 24];
        f.grid(99, &g, None, &mut a);
        for &(ix, iz) in &[(0, 0), (39, 23), (17, 5), (31, 12)] {
            let single = f.at(99, g.x0 + ix as f64, g.z0 + iz as f64);
            assert!((single - a[iz * 40 + ix]).abs() < 1e-4);
        }
    }

    #[test]
    fn range_is_sane() {
        let g = Grid2 { x0: 0.0, z0: 0.0, step: 7.3, nx: 64, nz: 64 };
        for kind in [Kind::Fbm, Kind::Ridged, Kind::Billow] {
            let mut a = vec![0.0; 4096];
            Fractal::new(3, 300.0, 5).kind(kind).grid(1, &g, None, &mut a);
            let (lo, hi) = a.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
            assert!(lo >= -1.3 && hi <= 1.3 && hi - lo > 0.4, "{kind:?} {lo} {hi}");
        }
    }

    #[test]
    fn precision_holds_far_out() {
        let f = Fractal::new(5, 40.0, 3);
        let far = 20_000_000.0;
        let a = f.at(1, far, far);
        let b = f.at(1, far + 1.0, far);
        assert!((a - b).abs() < 0.2 && a != b);
    }
}
