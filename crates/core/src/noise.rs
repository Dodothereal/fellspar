//! Gradient noise evaluated in batches.
//!
//! Inner loops over contiguous samples let LLVM generate NEON or AVX2
//! without intrinsics. Coordinates are split into an integer lattice cell
//! and a small local offset before the `f32` maths, so precision does not
//! degrade far from the origin.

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

/// The parts of the gradient dot product that are independent of y.
#[inline(always)]
fn gradient_terms(h: u32, dx: f32) -> (f32, f32) {
    let gx = ((h & 0xFFFF) as i32 - 0x8000) as f32;
    let gy = ((h >> 16) as i32 - 0x8000) as f32;
    (gx * dx, gy)
}

#[inline(always)]
fn dot2((gx_dx, gy): (f32, f32), dy: f32) -> f32 {
    (gx_dx + gy * dy) * (1.0 / 32768.0)
}

#[inline(always)]
fn grad2(h: u32, x: f32, y: f32) -> f32 {
    dot2(gradient_terms(h, x), y)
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

#[inline(always)]
fn sample2(seed: u32, cx: i32, cy: i32, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let xi = (cx.wrapping_add(fx as i32)) as u32;
    let yi = (cy.wrapping_add(fy as i32)) as u32;
    let (dx, dy) = (x - fx, y - fy);
    let (u, v) = (fade(dx), fade(dy));
    let a = grad2(hash2(xi, yi, seed), dx, dy);
    let b = grad2(hash2(xi.wrapping_add(1), yi, seed), dx - 1.0, dy);
    let c = grad2(hash2(xi, yi.wrapping_add(1), seed), dx, dy - 1.0);
    let d = grad2(hash2(xi.wrapping_add(1), yi.wrapping_add(1), seed), dx - 1.0, dy - 1.0);
    lerp(lerp(a, b, u), lerp(c, d, u), v) * AMP2
}

/// One octave of 2D noise. `cx`/`cy` are integer cell offsets shared by the batch.
#[inline]
pub fn perlin2(seed: u32, cx: i32, cy: i32, x: &[f32; LANES], y: &[f32; LANES], out: &mut [f32; LANES]) {
    for i in 0..LANES {
        out[i] = sample2(seed, cx, cy, x[i], y[i]);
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

// A surface fits in one strip. Wider grids still use bounded scratch space.
const STRIP: usize = 64;

/// One lattice row for an unwarped strip. At each sample x, cache the two
/// horizontal dot-product terms and their vertical gradient components.
struct LatticeRow {
    left_x: [f32; STRIP],
    left_z: [f32; STRIP],
    right_x: [f32; STRIP],
    right_z: [f32; STRIP],
}

impl LatticeRow {
    const EMPTY: Self = Self { left_x: [0.0; STRIP], left_z: [0.0; STRIP], right_x: [0.0; STRIP], right_z: [0.0; STRIP] };

    fn fill(&mut self, seed: u32, z: u32, x: &[u32; STRIP], dx: &[f32; STRIP], n: usize) {
        for i in 0..n {
            (self.left_x[i], self.left_z[i]) = gradient_terms(hash2(x[i], z, seed), dx[i]);
            (self.right_x[i], self.right_z[i]) = gradient_terms(hash2(x[i].wrapping_add(1), z, seed), dx[i] - 1.0);
        }
    }

    #[inline(always)]
    fn eval(&self, i: usize, u: f32, dz: f32) -> f32 {
        let a = dot2((self.left_x[i], self.left_z[i]), dz);
        let b = dot2((self.right_x[i], self.right_z[i]), dz);
        lerp(a, b, u)
    }
}

/// Add one unwarped fBm octave. All rows share x offsets and fades, and
/// all samples between the same two z lattice lines share their gradients.
fn add_unwarped_fbm(seed: u32, g: &Grid2, freq: f64, amp: f32, cx: i32, xs: &[f32], out: &mut [f32]) {
    let n = xs.len();
    let (mut x, mut dx, mut u) = ([0; STRIP], [0.0; STRIP], [0.0; STRIP]);
    for i in 0..n {
        let fx = xs[i].floor();
        x[i] = cx.wrapping_add(fx as i32) as u32;
        dx[i] = xs[i] - fx;
        u[i] = fade(dx[i]);
    }
    let (mut a, mut b) = (LatticeRow::EMPTY, LatticeRow::EMPTY);
    let (mut lo, mut hi) = (&mut a, &mut b);
    let mut prev = None;
    for iz in 0..g.nz {
        let (cz, oz) = split((g.z0 + iz as f64 * g.step) * freq);
        // split's f32 offset can round up to 1.0. Match sample2 at that edge.
        let fz = oz.floor();
        let z = cz.wrapping_add(fz as i32) as u32;
        let dz = oz - fz;
        if prev != Some(z) {
            if prev == Some(z.wrapping_sub(1)) {
                std::mem::swap(&mut lo, &mut hi);
            } else {
                lo.fill(seed, z, &x, &dx, n);
            }
            hi.fill(seed, z.wrapping_add(1), &x, &dx, n);
            prev = Some(z);
        }
        let v = fade(dz);
        let start = iz * g.nx;
        let row = &mut out[start..start + n];
        for i in 0..n {
            let a = lo.eval(i, u[i], dz);
            let b = hi.eval(i, u[i], dz - 1.0);
            row[i] += lerp(a, b, v) * AMP2 * amp;
        }
    }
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
        // Most fields never use ridge feedback. Avoid a 16 KiB fill for
        // every small climate grid and every individual placement query.
        let mut weight = if self.kind == Kind::Ridged { Some([1.0f32; 4096]) } else { None };
        debug_assert!(weight.is_none() || n <= 4096);
        for o in 0..self.octaves {
            // Drop octaves the grid would alias, but keep the first.
            if o > 0 && 1.0 / freq < g.step * 3.5 {
                break;
            }
            let seed = world_seed ^ self.seed.wrapping_add(o.wrapping_mul(0x6C07_8965));
            let (cx, ox) = split(g.x0 * freq);
            let step = (g.step * freq) as f32;
            let fq = freq as f32;

            for ix in (0..g.nx).step_by(STRIP) {
                let m = (g.nx - ix).min(STRIP);
                let mut xs = [0.0; STRIP];
                let xs = &mut xs[..m];
                for (i, x) in xs.iter_mut().enumerate() {
                    *x = ox + (ix + i) as f32 * step;
                }
                // Tiny placement queries cannot amortise setting up two rows.
                if warp.is_none() && self.kind == Kind::Fbm && m >= 8 && g.nz >= 8 {
                    add_unwarped_fbm(seed, g, freq, amp, cx, xs, &mut out[ix..]);
                    continue;
                }

                // Warped points can land in different cells. Evaluate just
                // the live samples, including the end of odd-width rows.
                let mut v = [0.0f32; STRIP];
                let v = &mut v[..m];
                for iz in 0..g.nz {
                    let (cz, oz) = split((g.z0 + iz as f64 * g.step) * freq);
                    let start = iz * g.nx + ix;
                    if let Some((wx, wz)) = warp {
                        let wx = &wx[start..start + m];
                        let wz = &wz[start..start + m];
                        for i in 0..m {
                            v[i] = sample2(seed, cx, cz, xs[i] + wx[i] * fq, oz + wz[i] * fq);
                        }
                    } else {
                        for i in 0..m {
                            v[i] = sample2(seed, cx, cz, xs[i], oz);
                        }
                    }
                    let dst = &mut out[start..start + m];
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
                            let w = &mut weight.as_mut().unwrap()[start..start + m];
                            for i in 0..m {
                                let r = 1.0 - v[i].abs().min(1.0);
                                let r = r * r * w[i];
                                w[i] = (r * 1.8).clamp(0.0, 1.0);
                                dst[i] += r * amp;
                            }
                        }
                    }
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

// Batch the same x/z positions through several heights. Cave samples have
// 4–8 blocks between them, but their gradients change on much larger lattice
// cells. Each corner keeps the x and z products separately: combining them
// first would change the floating-point order (and therefore old worlds).
#[derive(Clone, Copy, Default)]
struct Corner3 {
    x: [f32; LANES],
    gy: [f32; LANES],
    z: [f32; LANES],
}

impl Corner3 {
    #[inline(always)]
    fn dot(&self, lane: usize, dy: f32) -> f32 {
        (self.x[lane] + self.gy[lane] * dy + self.z[lane]) * (1.0 / 1024.0)
    }
}

/// Four corner gradients across the x/z footprint of a batch, at one y.
#[derive(Default)]
struct LatticePlane([Corner3; 4]);

struct GridStrip {
    x: [u32; LANES],
    z: [u32; LANES],
    dx: [f32; LANES],
    dz: [f32; LANES],
    u: [f32; LANES],
    w: [f32; LANES],
}

impl LatticePlane {
    fn fill(&mut self, seed: u32, y: u32, strip: &GridStrip) {
        for (c, corner) in self.0.iter_mut().enumerate() {
            let (east, south) = ((c & 1) as u32, (c >> 1) as u32);
            for i in 0..LANES {
                let h = hash3(strip.x[i].wrapping_add(east), y, strip.z[i].wrapping_add(south), seed);
                let gx = ((h & 0x7ff) as i32 - 0x400) as f32;
                let gy = ((h >> 11 & 0x7ff) as i32 - 0x400) as f32;
                let gz = ((h >> 22) as i32 - 0x200) as f32 * 2.0;
                corner.x[i] = gx * (strip.dx[i] - east as f32);
                corner.gy[i] = gy;
                corner.z[i] = gz * (strip.dz[i] - south as f32);
            }
        }
    }
}

/// Accumulate fractal 3D noise. `wavelength` may differ per axis to squash caves.
pub fn grid3(seed: u32, g: &Grid3, wavelength: [f64; 3], octaves: u32, gain: f32, out: &mut [f32]) {
    let [nx, ny, nz] = g.n;
    let plane = nx * nz;
    let total = plane * ny;
    out[..total].fill(0.0);
    if total == 0 {
        return;
    }
    let mut k = 1.0f64;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for o in 0..octaves {
        let seed = seed.wrapping_add(o.wrapping_mul(0x6C07_8965));
        let f = [k / wavelength[0], k / wavelength[1], k / wavelength[2]];
        let (cx, ox) = split(g.origin[0] * f[0]);
        let (cz, oz) = split(g.origin[2] * f[2]);
        let (sx, sz) = ((g.step[0] * f[0]) as f32, (g.step[2] * f[2]) as f32);
        for base in (0..plane).step_by(LANES) {
            let mut strip = GridStrip { x: [0; LANES], z: [0; LANES], dx: [0.0; LANES], dz: [0.0; LANES], u: [0.0; LANES], w: [0.0; LANES] };
            let n = (plane - base).min(LANES);
            for i in 0..n {
                let px = ox + ((base + i) % nx) as f32 * sx;
                let pz = oz + ((base + i) / nx) as f32 * sz;
                let (fx, fz) = (px.floor(), pz.floor());
                strip.x[i] = cx.wrapping_add(fx as i32) as u32;
                strip.z[i] = cz.wrapping_add(fz as i32) as u32;
                strip.dx[i] = px - fx;
                strip.dz[i] = pz - fz;
                strip.u[i] = fade(strip.dx[i]);
                strip.w[i] = fade(strip.dz[i]);
            }
            let (mut a, mut b) = (LatticePlane::default(), LatticePlane::default());
            let (mut lo, mut hi) = (&mut a, &mut b);
            let mut prev = None;
            for iy in 0..ny {
                let (cy, oy) = split((g.origin[1] + iy as f64 * g.step[1]) * f[1]);
                let fy = oy.floor(); // An f32 offset may round up to exactly 1.
                let y = cy.wrapping_add(fy as i32) as u32;
                let dy = oy - fy;
                if prev != Some(y) {
                    if prev == Some(y.wrapping_sub(1)) {
                        std::mem::swap(&mut lo, &mut hi);
                    } else {
                        lo.fill(seed, y, &strip);
                    }
                    hi.fill(seed, y.wrapping_add(1), &strip);
                    prev = Some(y);
                }
                let v = fade(dy);
                let dst = &mut out[iy * plane + base..][..n];
                let mut values = [0.0; LANES];
                for (i, value) in values.iter_mut().enumerate() {
                    let u = strip.u[i];
                    let layer = |z: usize| {
                        let l = lerp(lo.0[z].dot(i, dy), lo.0[z + 1].dot(i, dy), u);
                        let h = lerp(hi.0[z].dot(i, dy - 1.0), hi.0[z + 1].dot(i, dy - 1.0), u);
                        lerp(l, h, v)
                    };
                    *value = lerp(layer(0), layer(2), strip.w[i]) * AMP3;
                }
                for (d, value) in dst.iter_mut().zip(values) {
                    *d += value * amp;
                }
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
    fn cached_lattice_rows_match_pointwise_noise_exactly() {
        let f = Fractal::new(105, 128.0, 5);
        // Exercise both sides of a strip boundary, repeated lattice rows,
        // rounding up to the next cell, and steps spanning several cells.
        for (z0, step) in [(-1e-8, 2.0), (-253.5, 32.0), (20_000_000.5, 311.0)] {
            let g = Grid2 { x0: -20_000_000.5, z0, step, nx: 73, nz: 19 };
            let mut cached = vec![0.0; g.nx * g.nz];
            let mut direct = cached.clone();
            let zero = cached.clone();
            f.grid(2026, &g, None, &mut cached);
            f.grid(2026, &g, Some((&zero, &zero)), &mut direct);
            for (i, (a, b)) in cached.iter().zip(&direct).enumerate() {
                assert_eq!(a.to_bits(), b.to_bits(), "{g:?}, sample {i}");
            }
        }
    }


    #[test]
    fn cached_3d_gradients_match_legacy_voxels_bit_for_bit() {
        for seed in [0, 2026, u32::MAX] {
            for (origin, step, n, wl) in [
                ([0.0,-192.0,0.0],[4.0;3],[9,75,9],[78.0,47.0,78.0]),
                ([-1e-8;3],[8.0;3],[5,26,5],[64.0,19.5,35.0]),
                ([-20_000_000.5,191.75,55.25],[96.0,270.0,128.0],[4,7,5],[44.0,30.0,44.0]),
                ([9.5,-8.25,1.0],[1.0;3],[1,1,1],[9.0;3]),
            ] {
                let grid = Grid3 { origin, step, n };
                let mut actual = vec![0.0; n.iter().product()];
                grid3(seed, &grid, wl, 3, 0.42, &mut actual);
                let mut expected = vec![0.0f32; actual.len()];
                let (mut freq, mut amp, mut norm) = (1.0, 1.0, 0.0);
                for octave in 0u32..3 {
                    let seed = seed.wrapping_add(octave.wrapping_mul(0x6C07_8965));
                    let f = wl.map(|w| freq / w);
                    let (cx, ox) = split(origin[0] * f[0]);
                    let (cz, oz) = split(origin[2] * f[2]);
                    for y in 0..n[1] {
                        let (cy, oy) = split((origin[1] + y as f64 * step[1]) * f[1]);
                        for z in 0..n[2] {
                            for x in 0..n[0] {
                                let px = ox + x as f32 * (step[0] * f[0]) as f32;
                                let pz = oz + z as f32 * (step[2] * f[2]) as f32;
                                let mut values = [0.0; LANES];
                                perlin3(seed, [cx, cy, cz], &[px; LANES], &[oy; LANES], &[pz; LANES], &mut values);
                                expected[(y * n[2] + z) * n[0] + x] += values[0] * amp;
                            }
                        }
                    }
                    norm += amp;
                    amp *= 0.42;
                    freq *= 2.03;
                }
                for (i, (&value, expected)) in actual.iter().zip(expected).enumerate() {
                    assert_eq!(value.to_bits(), (expected * (1.0 / norm)).to_bits(), "seed {seed}, {grid:?}, sample {i}");
                }
            }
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
