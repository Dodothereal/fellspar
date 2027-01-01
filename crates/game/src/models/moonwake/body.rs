//! Blunt stepped rostrum, pleated throat and a star chart on each flank.
use super::*;

pub(super) const CHIN: u32 = 0xD4F5FF;
pub(super) const BALEEN: u32 = 0x9DFFFF;

impl Whale<'_> {
    pub(super) fn chest(&self, s: &mut Stage) {
        let rib = 0.044 * self.breath + 0.079 * self.wind;
        let width = 4.119 + rib;
        block(s, vec3(0.0, 0.084, 0.218), vec3(3.746, 2.393, 3.117), self.back);
        block(s, vec3(0.0, 0.205, 0.183), vec3(width, 1.746, 2.695), self.flank);
        block(s, vec3(0.0, 1.139, 0.408), vec3(2.897, 0.716, 2.966), self.back);
        block(s, vec3(0.0, 1.391, 0.667), vec3(2.035, 0.469, 2.249), DEEP);
        block(s, vec3(0.0, -0.842, 0.362), vec3(3.521, 0.654, 2.908), self.belly);
        block(s, vec3(0.0, -1.124, 0.38), vec3(2.733, 0.54, 2.889), self.belly);
        block(s, vec3(0.0, -0.568, 0.218), vec3(width + 0.026, 0.283, 2.621), self.violet);
        lit(s, vec3(0.0, -0.446, 0.193), vec3(width + 0.071, 0.071, 2.507), self.ice, 0.46 + 0.29 * self.call);
        // Light falls across two separate terraces of ventral folds.
        // These are visible from the courtyard under a banking turn.
        for i in -2..=2 {
            if self.far && i % 2 != 0 { continue }
            let x = i as f32 * 0.57;
            let w = if self.far { 0.149 } else { 0.082 + 0.024 * self.breath };
            s.joint(vec3(x, -1.378, 0.359), ry(-x * 0.098), |s| {
                block(s, O, vec3(w, 0.057, 2.774 - x.abs() * 0.237), self.back);
                if self.near {
                    lit(s, vec3(0.0, -0.029, -0.274), vec3(w * 0.47, 0.047, 1.832 - x.abs() * 0.226), self.ice, 0.4 + 0.38 * self.call);
                }
            });
        }
        if !self.far {
            for side in [-1.0, 1.0] {
                s.joint(vec3(1.626 * side, -1.109, 0.464), rz(side * 0.564), |s| {
                    block(s, O, vec3(0.386, 0.141, 2.504), self.belly);
                    if self.near {
                        block(s, -Vec3::Y * 0.075, vec3(0.086, 0.061, 2.297), SNOW);
                    }
                });
                // Breathing ports, just ahead of the orrery's cradle.
                s.joint(vec3(side * 0.35, 1.508, -0.641), ry(-side * 0.385), |s| {
                    block(s, O, vec3(0.243, 0.076, 0.461), NIGHT);
                    if self.near {
                        lit(s, Vec3::Y * 0.039, vec3(0.086 + 0.061 * self.call, 0.049, 0.293), self.ice, 0.37 + 0.59 * self.call);
                    }
                });
            }
        }
        self.chart(s, width);
    }

    fn chart(&self, s: &mut Stage, width: f32) {
        // The two flanks share one drawing through the hide. A pulse
        // travels along the chain of stars from the eye towards the tail.
        let points = [
            (-0.999, 0.489), (-0.728, 0.788), (-0.315, 0.642), (0.008, 0.897),
            (0.348, 0.357), (0.807, 0.171), (1.312, 0.672),
        ];
        let mut previous = None;
        for (i, &(z, y)) in points.iter().enumerate() {
            let at = vec3(0.0, y, z);
            let star = matches!(i, 1 | 4 | 6);
            if self.far && !star { continue }
            let pulse = (self.beat * 1.43 - 0.846 * i as f32).sin();
            let size = if star { 0.161 } else { 0.098 };
            let light = 0.798 + 0.144 * pulse + self.wind * 0.245;
            if let Some(from) = previous {
                let line: Vec3 = at - from;
                s.joint(at - line * 0.5, rx(-line.y.atan2(line.z)), |s| {
                    let stroke = if self.far { 0.079 } else { 0.043 };
                    lit(s, O, vec3(width + 0.041, stroke, line.length() - 0.049), self.fire, 0.441 + 0.38 * self.p.fury);
                });
            }
            previous = Some(at);
            s.joint(at, rx(if star { PI * 0.25 } else { 0.0 }), |s| {
                lit(s, O, vec3(width + 0.075, size, size), if star { LEMON } else { SNOW }, light);
            });
            if star && self.near {
                lit(s, at, vec3(width + 0.083, 0.326 + 0.049 * pulse, 0.041), SNOW, light);
                lit(s, at, vec3(width + 0.086, 0.038, 0.254), SNOW, light);
            }
        }
        if self.near {
            for (z, y, r) in [
                (-1.005, 0.834, 0.055), (-0.889, 0.118, 0.076), (-0.643, 0.207, 0.043),
                (-0.541, 0.283, 0.092), (-0.351, 0.059, 0.054), (-0.201, 0.331, 0.071),
                (-0.119, -0.147, 0.053), (0.056, 0.204, 0.073), (0.167, 0.042, 0.037),
                (0.376, 0.856, 0.087), (0.636, 0.699, 0.051), (0.772, 0.566, 0.088),
                (0.863, 0.795, 0.045), (1.089, -0.149, 0.091), (1.198, 0.043, 0.077),
                (1.306, 0.247, 0.048), (1.401, 0.924, 0.053),
            ] {
                block(s, vec3(0.0, y, z), vec3(width + 0.046, r, r), SNOW);
            }
        }
    }
}

impl Whale<'_> {
    pub(super) fn head(&self, s: &mut Stage) {
        block(s, vec3(0.0, 0.414, -1.317), vec3(3.802, 1.214, 0.984), self.flank);
        block(s, vec3(0.0, 0.396, -1.821), vec3(3.213, 1.063, 0.684), self.back);
        block(s, vec3(0.0, 0.212, -2.098), vec3(2.423, 0.684, 0.607), self.flank);
        block(s, vec3(0.0, 0.959, -1.086), vec3(2.546, 0.486, 1.492), self.back);
        // Dark recess behind the comb, extending around the corners.
        block(s, vec3(0.0, -0.317, -1.503), vec3(3.446, 0.621, 0.749), NIGHT);
        block(s, vec3(0.0, -0.291, -1.944), vec3(2.641, 0.459, 0.612), NIGHT);
        block(s, vec3(0.0, -0.076, -2.342), vec3(2.527, 0.178, 0.218), DEEP);
        for side in [-1.0, 1.0] {
            self.eye(s, side);
            s.joint(vec3(side * 1.477, -0.068, -2.087), ry(-side * 0.762), |s| {
                block(s, O, vec3(0.912, 0.181, 0.224), DEEP);
                if !self.far {
                    lit(s, vec3(0.0, 0.074, -0.095), vec3(0.873, 0.072, 0.087), self.ice, 0.349);
                }
            });
            if !self.far {
                // Raised, white-capped tubercles across the broad nose.
                for (x, y, z) in [(0.402, 0.553, -2.289), (0.984, 0.534, -2.239), (1.262, 0.876, -1.994)] {
                    block(s, vec3(x * side, y, z), vec3(0.167, 0.132, 0.18), self.violet);
                    if self.near {
                        block(s, vec3(x * side, y + 0.064, z - 0.026), vec3(0.087, 0.064, 0.107), SNOW);
                    }
                }
            }
            if self.near {
                for (x, y, r) in [(0.447, 0.139, 0.069), (0.589, 0.243, 0.063), (0.707, 0.162, 0.104), (0.858, 0.377, 0.073), (1.097, 0.272, 0.09)] {
                    block(s, vec3(x * side, y, -2.406), vec3(r, r, 0.05), SNOW);
                }
            }
        }
        // A star in the forehead echoes the one the whale carries.
        s.joint(vec3(0.0, 0.758, -2.144), rz(PI * 0.25), |s| {
            block(s, O, vec3(0.549, 0.549, 0.194), NIGHT);
            block(s, Vec3::NEG_Z * 0.087, vec3(0.431, 0.431, 0.123), GOLD);
            lit(s, Vec3::NEG_Z * 0.153, vec3(0.294, 0.294, 0.087), POLARIS, 0.939 + self.breath * 0.056);
        });
        if !self.far {
            let shine = 0.166 * self.call;
            lit(s, vec3(0.0, 0.757, -2.347), vec3(0.086, 0.65 + shine, 0.062), SNOW, 1.0);
            lit(s, vec3(0.0, 0.757, -2.34), vec3(0.603 + shine, 0.072, 0.058), SNOW, 1.0);
        }
        self.mouth(s);
    }

    fn eye(&self, s: &mut Stage, side: f32) {
        let p = self.p;
        let blink = pulse(p.age % 7.61 - 2.707, 0.103, 0.142, 0.322).max(0.77 * p.recoil);
        let lid = 1.0 - 0.871 * blink;
        let gaze = 0.051 * (p.age * 0.829).sin() * (1.0 - self.wind);
        s.joint(vec3(side * 1.731, 0.294, -1.883), ry(-side * 0.824) * rz(side * (0.126 + 0.173 * self.wind + 0.183 * p.fury)), |s| {
            block(s, O, vec3(0.692, 0.488, 0.345), NIGHT);
            lit(s, Vec3::NEG_Z * 0.162, vec3(0.434, 0.293 * lid, 0.153), GOLD, 0.65 + 0.25 * self.wind);
            block(s, vec3(gaze - 0.04 * side, 0.0, -0.241), vec3(0.192, 0.219 * lid, 0.043), NIGHT);
            if !self.far {
                block(s, vec3(side * 0.021, 0.244, -0.047), vec3(0.837, 0.134, 0.205), self.violet);
                lit(s, vec3(gaze - 0.113 * side, lid * 0.066, -0.261), vec3(0.075, 0.069 * lid, 0.039), SNOW, 0.814);
                if self.near {
                    block(s, vec3(-0.02 * side, -0.193, -0.074), vec3(0.533, 0.076, 0.259), AMBER);
                    block(s, vec3(0.317 * side, -0.168, -0.113), vec3(0.177, 0.086, 0.148), GOLD);
                }
            }
        });
    }
}

impl Whale<'_> {
    fn mouth(&self, s: &mut Stage) {
        // The entire comb hangs from the upper lip. The darkest part of
        // the mouth only becomes visible as the mandible drops away.
        let n = if self.near { 17 } else if self.far { 7 } else { 11 };
        let spacing = 2.374 / n as f32;
        let light = 0.553 + 0.297 * self.call + 0.106 * self.p.fury;
        for i in 0..n {
            let u = (i as f32 + 0.5) * spacing;
            let x = u - 1.187;
            let ripple = (self.beat * 2.0 - 4.1 * x.abs()).sin();
            let length = 0.434 - 0.101 * x.abs() + 0.084 * self.call + 0.023 * ripple;
            let color = if i % 2 == 0 { BALEEN } else { self.ice };
            let at = vec3(x, -0.116 - length * 0.5, -2.332);
            lit(s, at, vec3(spacing * 0.687, length, 0.113), color, light + 0.106 * ripple);
            if self.near && i % 2 == 0 {
                lit(s, at - Vec3::Y * (length * 0.506), vec3(0.048, 0.126, 0.054), SNOW, light);
            }
        }
        let count = if self.far { 2 } else { 4 };
        for side in [-1.0, 1.0] {
            s.joint(vec3(side * 1.45, -0.098, -2.061), ry(-side * 0.762), |s| {
                for i in 0..count {
                    let u = (i as f32 + 0.5) / count as f32;
                    let h = 0.364 - 0.119 * u + 0.099 * self.call;
                    lit(s, vec3(side * (u - 0.5) * 0.766, -h * 0.5, -0.043), vec3(0.517 / count as f32, h, 0.109), self.ice, light);
                }
            });
        }
        // Open widest on the intake and the answering call. Fold the
        // chin back under the rostrum when the whale turns downwards.
        let fold = ease(-self.pitch * 3.9);
        let gape = 0.058 + 0.033 * self.breath + (0.413 * self.call + 0.143 * self.dive) * (1.0 - fold * 0.917);
        s.joint(vec3(0.0, -0.388, -0.865), rx(-gape), |s| {
            block(s, vec3(0.0, -0.272, -0.215), vec3(3.43, 0.482, 1.642), self.belly);
            block(s, vec3(0.0, -0.261, -0.941), vec3(2.979, 0.432, 0.86), self.belly);
            block(s, vec3(0.0, -0.296, -1.279), vec3(2.433, 0.367, 0.382), CHIN);
            block(s, vec3(0.0, -0.124, -1.429), vec3(2.457, 0.154, 0.226), self.violet);
            if !self.far {
                block(s, vec3(0.0, -0.054, -0.909), vec3(2.137, 0.173, 0.875), 0x592565);
                lit(s, vec3(0.0, 0.024, -1.093), vec3(1.524, 0.049, 0.202), self.fire, light);
                block(s, vec3(0.0, -0.482, -0.501), vec3(2.423, 0.277, 1.59), self.belly);
                for side in [-1.0, 1.0] {
                    s.joint(vec3(1.459 * side, -0.113, -1.193), ry(-side * 0.737), |s| {
                        block(s, O, vec3(0.813, 0.181, 0.247), self.violet);
                        if self.near {
                            lit(s, Vec3::NEG_Z * 0.126, vec3(0.666, 0.064, 0.065), self.ice, light);
                        }
                    });
                }
                if self.near {
                    for i in -3..=3 {
                        let x = i as f32 * 0.341;
                        s.joint(vec3(x, -0.619, -0.584), ry(x * 0.184), |s| {
                            block(s, O, vec3(0.081, 0.076, 1.312), self.flank);
                        });
                    }
                }
            }
        });
    }
}
