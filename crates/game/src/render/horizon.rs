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
    /// Directions of wedge edges.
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
    /// Nearest and furthest distance from the eye.
    #[inline]
    pub fn span(&self) -> (f32, f32) {
        let near = Vec2::ZERO.clamp(self.lo, self.hi).length();
        let far = self.lo.abs().max(self.hi.abs()).length();
        (near, far)
    }

    /// First wedge and number of wedges covered, rounded outward.
    #[inline]
    fn wedges(&self) -> (usize, usize) {
        let c = [self.lo, Vec2::new(self.hi.x, self.lo.y), self.hi, Vec2::new(self.lo.x, self.hi.y)];
        let mid = bearing((self.lo + self.hi) * 0.5);
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for p in c {
            // Offsets from the middle, so wrapping past zero is harmless.
            let d = (bearing(p) - mid + 6.0).rem_euclid(4.0) - 2.0;
            a = a.min(d);
            b = b.max(d);
        }
        let k = WEDGES as f32 / 4.0;
        let first = ((mid + a) * k).floor();
        let last = ((mid + b) * k).floor();
        (first.rem_euclid(WEDGES as f32) as usize % WEDGES, (last - first) as usize + 1)
    }

    /// Where a ray from the eye enters and leaves.
    #[inline(always)]
    fn cross(&self, d: Vec2) -> Option<(f32, f32)> {
        let inv = Vec2::new(1.0 / d.x, 1.0 / d.y);
        let (a, b) = (self.lo * inv, self.hi * inv);
        let near = a.min(b).max_element();
        let far = a.max(b).min_element();
        (near < far && near > 0.0).then_some((near, far))
    }
}

impl Horizon {
    pub fn new() -> Horizon {
        Horizon { blocked: [f32::NEG_INFINITY; WEDGES], edges: (0..=WEDGES).map(|i| heading(i as f32 * 4.0 / WEDGES as f32)).collect() }
    }

    pub fn reset(&mut self) {
        self.blocked = [f32::NEG_INFINITY; WEDGES];
    }

    /// Could something on this plot reaching `top` above the eye be seen?
    pub fn shows(&self, p: &Plot, top: f32) -> bool {
        let (near, far) = p.span();
        if near < 1.0 {
            return true;
        }
        // The best sight line touches the top where it looks highest.
        let slope = if top > 0.0 { top / near } else { top / far };
        let (first, n) = p.wedges();
        (0..n.min(WEDGES)).any(|i| slope > self.blocked[(first + i) % WEDGES])
    }

    /// Everything on this plot below `wall` (relative to the eye) is solid.
    pub fn block(&mut self, p: &Plot, wall: f32) {
        if p.span().0 < 1.0 {
            return;
        }
        let (first, n) = p.wedges();
        let mut last: Option<(f32, f32)> = None;
        for i in 0..=n.min(WEDGES) {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            order.sort_by(|a, b| plot(a.0, a.1).span().0.total_cmp(&plot(b.0, b.1).span().0));
            let mut h = Horizon::new();
            let mut seen = vec![false; (N * N) as usize];
            for &(x, z) in &order {
                let (p, t) = (plot(x, z), heights[(z * N + x) as usize] - up);
                seen[(z * N + x) as usize] = h.shows(&p, t);
                h.block(&p, t);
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
