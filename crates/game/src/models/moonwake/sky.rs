//! A crescent grown into the brow, framing a captive star. In the
//! eclipse the dark nucleus expands to swallow the star, ray by ray.
use super::*;

pub(super) const NUCLEUS: u32 = 0x100C27;
pub(super) const MOON: u32 = 0xFFF0B7;

impl Whale<'_> {
    pub(super) fn crown(&self, s: &mut Stage) {
        let arc = 0.398 + 0.053 * self.p.fury;
        let tilt = 0.286 + 0.081 * self.wind;
        s.joint(vec3(0.0, 1.058, -1.773), rx(tilt), |s| {
            for i in -5..=5 {
                let t = i as f32 * arc;
                let u = (i as f32 * 0.2).abs();
                let (x, y) = t.sin_cos();
                let girth = 0.086 + 0.369 * (1.0 - u * u);
                let width = 1.271 * arc + 0.069;
                let depth = 0.148 + 0.344 * (1.0 - u);
                let color = mix(GOLD, LEMON, u * u);
                s.joint(vec3(1.271 * x, 1.271 * (1.0 - y), 0.0), rz(t), |s| {
                    lit(s, O, vec3(width, girth, depth), color, 0.142 + 0.258 * u + 0.265 * self.wind);
                    if self.near && i % 2 == 0 {
                        block(s, vec3(0.0, -0.216 * girth, -0.491 * depth), vec3(width * 0.843, girth * 0.308, 0.06), AMBER);
                    }
                });
            }
        });
    }

    pub(super) fn orrery(&self, s: &mut Stage, root: Vec3) {
        let p = self.p;
        let flare = 0.474 * self.wind + 0.131 * p.fury;
        let lift = 1.225 + 0.096 * self.breath + flare - 0.121 * self.dive;
        let center = root + Vec3::Y * lift.min(5.279 - root.y);
        let turn = p.age * 0.526 + p.stride * 0.098;
        // A saddle of gold prongs cradles the freely precessing rings.
        if !self.far {
            for side in [-1.0, 1.0] {
                s.joint(root + Vec3::X * (side * 0.599), rz(-side * 0.81), |s| {
                    block(s, Vec3::Y * 0.342, vec3(0.233, 0.993, 0.648), AMBER);
                    lit(s, Vec3::Y * 0.802, vec3(0.147, 0.473, 0.28), GOLD, 0.358);
                });
            }
        }
        let precess = ry(0.319 * turn.cos()) * rx(0.236 * turn.sin());
        s.joint(center, precess, |s| {
            let r = 0.398 + 0.414 * p.fury;
            let sun = 0.445 + 0.284 * self.wind + 0.219 * p.fury;
            // A stepped black sphere grows through the spinning star.
            // End faces stay inset from the moving rings even at totality.
            s.joint(O, ry(-turn * 0.63), |s| {
                block(s, O, vec3(1.946, 1.253, 1.34) * r, NUCLEUS);
                block(s, O, vec3(1.34, 1.904, 1.282) * r, NUCLEUS);
                block(s, O, vec3(1.273, 1.321, 1.956) * r, NUCLEUS);
            });
            s.joint(O, ry(0.351 * turn) * rz(0.18 * turn.sin()), |s| {
                let length = 1.73 + 0.162 * self.wind - 0.824 * p.fury;
                lit(s, O, vec3(0.194, length, 0.196), SNOW, 0.913);
                lit(s, O, vec3(length * 0.901, 0.171, 0.166), SNOW, 0.927);
                lit(s, O, vec3(0.163, 0.159, length * 0.871), SNOW, 0.91);
                for a in [0.0, FRAC_PI_2] {
                    s.joint(O, ry(a) * rz(PI * 0.25), |s| {
                        lit(s, O, vec3(0.416, 0.416, 1.017 - 0.244 * p.fury), self.ice, 0.953);
                    });
                }
            });
            // The outermost edge becomes a hot corona, with alternating
            // rays projecting beyond it as the interior darkens.
            let n = if self.near { 14 } else if self.far { 10 } else { 12 };
            let radius = 0.97 + 0.097 * p.fury;
            let arc = TAU / n as f32;
            let rim = mix(GOLD, 0xFF8438, p.fury);
            s.joint(O, rz(turn), |s| {
                for i in 0..n {
                    let a = i as f32 * arc;
                    let at = vec3(-a.sin(), a.cos(), 0.0) * radius;
                    let w = 0.095 + p.fury * 0.09;
                    s.joint(at, rz(a), |s| {
                        let depth = if i % 2 == 0 { 0.138 } else { 0.123 };
                        lit(s, O, vec3(radius * arc + 0.062, w, depth), rim, sun);
                        if !self.far && i % 2 == 0 {
                            let h = 0.126 + 0.357 * p.fury + 0.093 * self.wind;
                            lit(s, Vec3::Y * (0.432 * h), vec3(0.083, h, 0.164), LEMON, 0.791);
                        }
                    });
                }
                lit(s, Vec3::Y * radius, Vec3::splat(0.276), MOON, 0.94);
            });
        });
        // A counter-rotating blue ecliptic, visible side-on from the ground.
        let orbit = rz(0.509 + 0.224 * (turn * 0.863).cos()) * rx(1.143 + 0.136 * turn.sin()) * rz(-turn * 1.179);
        s.joint(center, orbit, |s| {
            let radius = 1.367;
            if !self.far {
                let n = if self.near { 14 } else { 8 };
                let chord = 2.0 * radius * (PI / n as f32).tan() + 0.031;
                for i in 0..n {
                    let a = i as f32 * TAU / n as f32;
                    let at = vec3(-a.sin(), a.cos(), 0.0) * radius;
                    s.joint(at, rz(a), |s| {
                        let depth = if i % 2 == 0 { 0.061 } else { 0.049 };
                        lit(s, O, vec3(chord, 0.057, depth), self.ice, 0.491);
                    });
                }
            }
            lit(s, Vec3::X * radius, Vec3::splat(0.224), self.ice, 0.937);
            if !self.far {
                lit(s, Vec3::NEG_X * radius, Vec3::splat(0.171), SNOW, 0.931);
            }
        });
    }
}
