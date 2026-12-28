//! Hides land that lies behind nearer hills.
//!
//! The view is split into thin wedges. Walking outward, each wedge remembers
//! the steepest line of sight that solid ground has already blocked; anything
//! whose top stays below that line cannot be seen. It costs a few microseconds,
//! needs nothing from the GPU and is never a frame behind.

use glam::Vec2;

const WEDGES: usize = 256;

pub struct Horizon {
    /// Tangent of the highest blocked angle per wedge.
    blocked: [f32; WEDGES],
    /// Reciprocal directions of wedge edges for ray-box intersections.
    edges: Vec<Vec2>,
}

/// Position around the compass as 0..4, without trigonometry.
#[inline(always)]
fn bearing(v: Vec2) -> f32 {
    let p = v.y / (v.x.abs() + v.y.abs() + 1e-12);
    if v.x < 0.0 { 2.0 - p } else if v.y < 0.0 { 4.0 + p } else { p }
}

/// Unit-ish direction for a bearing.
fn heading(b: f32) -> Vec2 {
    let b = b.rem_euclid(4.0);
    let (q, f) = (b as u32, b.fract());
    match q {
        0 => Vec2::new(1.0 - f, f),
        1 => Vec2::new(-f, 1.0 - f),
        2 => Vec2::new(f - 1.0, -f),
        _ => Vec2::new(f, f - 1.0),
    }
    .normalize()
}

/// A square of ground relative to the eye.
#[derive(Clone, Copy)]
pub struct Plot {
    pub lo: Vec2,
    pub hi: Vec2,
}

impl Plot {
    #[inline]
    pub fn nearest_squared(&self) -> f32 {
        Vec2::ZERO.clamp(self.lo, self.hi).length_squared()
    }

    /// First wedge and number of wedges covered, rounded outward.
    #[inline]
    fn wedges(&self) -> (usize, usize) {
        // A rectangle outside the eye spans at most half a turn. In
        // each half-plane its extreme bearings are the two tangent
        // corners. On an axis crossing both are on the nearer edge.
        let (a, b) = (self.lo, self.hi);
        let (left, right) = if a.x >= 0.0 {
            (Vec2::new(if a.y < 0.0 { a.x } else { b.x }, a.y),
             Vec2::new(if b.y < 0.0 { b.x } else { a.x }, b.y))
        } else if b.x <= 0.0 {
            (Vec2::new(if b.y < 0.0 { a.x } else { b.x }, b.y),
             Vec2::new(if a.y < 0.0 { b.x } else { a.x }, a.y))
        } else if a.y >= 0.0 {
            (Vec2::new(b.x, a.y), a)
        } else {
            (Vec2::new(a.x, b.y), b)
        };
        let bin = |point| (bearing(point) * (WEDGES as f32 * 0.25)) as usize % WEDGES;
        let first = bin(left);
        let last = bin(right);
        (first, (last + WEDGES - first) % WEDGES + 1)
    }

    /// Where a ray from the eye enters and leaves.
    #[inline(always)]
    fn cross(&self, inv: Vec2) -> Option<(f32, f32)> {
        let (a, b) = (self.lo * inv, self.hi * inv);
        let near = a.min(b).max_element();
        let far = a.max(b).min_element();
        (near < far && near > 0.0).then_some((near, far))
    }
}

impl Horizon {
    pub fn new() -> Horizon {
        Horizon { blocked: [f32::NEG_INFINITY; WEDGES], edges: (0..WEDGES).map(|i| heading(i as f32 * 4.0 / WEDGES as f32).recip()).collect() }
    }

    pub fn reset(&mut self) {
        self.blocked = [f32::NEG_INFINITY; WEDGES];
    }

    /// Compute one sight line for the entire stack of sections, then
    /// let the plot's solid lower part hide the ground behind it.
    pub fn visit(&mut self, p: &Plot, nearest_squared: f32, wall: f32) -> Sight {
        if nearest_squared < 1.0 {
            return Sight { slope: f32::NEG_INFINITY, near: 1.0, far: 1.0 };
        }
        let (first, n) = p.wedges();
        let n = n.min(WEDGES);
        let mut slope = f32::INFINITY;
        for i in 0..n {
            slope = slope.min(self.blocked[(first + i) % WEDGES]);
        }
        let sight = Sight { slope, near: nearest_squared.sqrt(), far: p.lo.abs().max(p.hi.abs()).length() };
        if wall <= -1.0e8 { return sight; }
        let mut last: Option<(f32, f32)> = None;
        for i in 0..=n {
            let k = (first + i) % WEDGES;
            let now = p.cross(self.edges[k]);
            // A wedge is only sealed when both its edges pass through.
            if let (Some(a), Some(b)) = (last, now) {
                let slope = if wall > 0.0 { wall / a.0.max(b.0) } else { wall / a.1.min(b.1) };
                let w = &mut self.blocked[(first + i + WEDGES - 1) % WEDGES];
                *w = w.max(slope);
            }
            last = now;
        }
        sight
    }
}

pub struct Sight {
    slope: f32,
    near: f32,
    far: f32,
}

impl Sight {
    /// The best sight line touches the top where it looks highest.
    #[inline]
    pub fn shows(&self, top: f32) -> bool {
        top / if top > 0.0 { self.near } else { self.far } > self.slope
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tangent_corners_cover_the_plot_even_across_axis_crossings() {
        for size in [32.0, 64.0, 512.0, 8192.0] {
            for eye in [Vec2::ZERO, Vec2::new(0.13, 0.87), Vec2::new(0.98, 0.31), Vec2::splat(0.5)] {
                for x in -18..=18 {
                    for y in -18..=18 {
                        let lo = (Vec2::new(x as f32, y as f32) - eye) * size;
                        let p = Plot { lo, hi: lo + size };
                        if p.nearest_squared() < 1.0 { continue; }
                        let (first, count) = p.wedges();
                        assert!(count <= WEDGES / 2 + 1);
                        for ix in 0..=4 {
                            for iy in 0..=4 {
                                let v = lo + Vec2::new(ix as f32, iy as f32) * (size * 0.25);
                                let index = (bearing(v) * (WEDGES as f32 * 0.25)) as usize % WEDGES;
                                assert!((index + WEDGES - first) % WEDGES < count,
                                    "{v:?} in {lo:?} + {size}, wedge {index}, span {first} + {count}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// March a dense fan of rays and see what they really reach.
    #[test]
    fn never_hides_anything_a_ray_can_see() {
        let mut seed = 11u32;
        let mut f = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        let mut hidden = 0;
        for _ in 0..60 {
            const N: i32 = 24;
            let size = 32.0;
            let eye = Vec2::new(f() * size, f() * size);
            let up = f() * 40.0;
            let heights: Vec<f32> = (0..N * N).map(|_| f() * f() * 90.0 - 20.0).collect();
            let plot = |x: i32, z: i32| {
                let lo = Vec2::new((x - N / 2) as f32, (z - N / 2) as f32) * size - eye;
                Plot { lo, hi: lo + size }
            };
            let mut order: Vec<(i32, i32)> = (0..N * N).map(|i| (i % N, i / N)).collect();
            order.sort_by(|a, b| plot(a.0, a.1).nearest_squared().total_cmp(&plot(b.0, b.1).nearest_squared()));
            let mut h = Horizon::new();
            let mut seen = vec![false; (N * N) as usize];
            for &(x, z) in &order {
                let (p, t) = (plot(x, z), heights[(z * N + x) as usize] - up);
                seen[(z * N + x) as usize] = h.visit(&p, p.nearest_squared(), t).shows(t);
            }
            hidden += seen.iter().filter(|s| !**s).count();
            for a in 0..1500 {
                let d = Vec2::from_angle(a as f32 / 1500.0 * std::f32::consts::TAU);
                for e in 0..40 {
                    let slope = (e as f32 - 20.0) * 0.06;
                    let mut t = 0.0;
                    while t < 370.0 {
                        t += 0.7;
                        let q = d * t + eye;
                        let (x, z) = ((q.x / size).floor() as i32 + N / 2, (q.y / size).floor() as i32 + N / 2);
                        if !(0..N).contains(&x) || !(0..N).contains(&z) {
                            break;
                        }
                        if slope * t < heights[(z * N + x) as usize] - up {
                            assert!(seen[(z * N + x) as usize], "a visible plot was hidden");
                            break;
                        }
                    }
                }
            }
        }
        assert!(hidden > 4000, "only {hidden} plots hidden");
    }
}
