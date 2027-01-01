//! A squat riveted boiler. The doors fold out from the two jambs of
//! the octagonal firebox, keeping all the moving teeth on their hinges.
use super::*;

pub(super) const HEART: u32 = 0xFFF9B2;
pub(super) const FANG: u32 = 0x463744;
pub(super) const IVORY: u32 = 0xFFF1C8;

impl Kiln<'_> {
    pub(super) fn shell(&self, s: &mut Stage) {
        block(s, vec3(0.0, -0.026, 0.066), vec3(3.109, 2.118, 2.758), STEEL);
        block(s, vec3(0.0, 0.044, 0.171), vec3(3.466, 1.352, 2.289), IRON);
        block(s, vec3(0.0, -0.923, 0.103), vec3(3.268, 0.377, 2.44), IRON);
        block(s, vec3(0.0, 0.916, 0.042), vec3(2.777, 0.463, 2.586), IRON);
        block(s, vec3(0.0, 1.153, 0.086), vec3(2.151, 0.336, 1.882), STEEL);
        if !self.far {
            block(s, vec3(0.0, -0.676, 0.152), vec3(3.363, 0.146, 2.478), COPPER);
            block(s, vec3(0.0, -1.047, 0.075), vec3(2.551, 0.301, 1.911), SOOT);
        }
        // Each side has a corrugated fire channel under an enamel hood.
        for side in [-1.0, 1.0] {
            let at = |x, y, z| vec3(x * side, y, z);
            s.joint(at(1.38, 0.754, 0.039), rz(-side * 0.328), |s| {
                block(s, O, vec3(0.784, 0.532, 2.219), GLAZE);
                block(s, vec3(0.0, 0.246, 0.001), vec3(0.628, 0.176, 2.108), JADE);
                if !self.far {
                    block(s, at(0.033, -0.191, 0.0), vec3(0.801, 0.127, 2.264), BRONZE);
                    if self.near {
                        for z in [-0.704, 0.706] {
                            block(s, vec3(0.0, 0.173, z), vec3(0.732, 0.361, 0.137), OXIDE);
                            block(s, at(0.11, 0.353, z), vec3(0.106, 0.076, 0.118), GOLD);
                        }
                    }
                }
            });
            lit(s, at(1.719, -0.139, 0.464), vec3(0.142, 0.936, 1.286), LAVA, self.heat);
            let slats = if self.near { 4 } else if self.far { 2 } else { 3 };
            for i in 0..slats {
                let t = (i as f32 + 0.5) / slats as f32;
                s.joint(at(1.764, -0.122, -0.178 + 1.282 * t), rx(-0.19), |s| {
                    block(s, O, vec3(0.187, 1.106, 0.693 / slats as f32), IRON);
                });
            }
            if !self.far {
                // A copper return line passes behind the leg sockets and
                // elbows up into the back of each stack.
                block(s, at(1.783, -0.603, 0.291), vec3(0.198, 0.212, 1.974), COPPER);
                block(s, at(1.775, 0.141, 1.244), vec3(0.204, 1.643, 0.217), COPPER);
                block(s, at(1.447, 0.908, 1.242), vec3(0.82, 0.205, 0.223), COPPER);
                if self.near {
                    for y in [-0.561, 0.054, 0.863] {
                        block(s, at(1.777, y, 1.249), vec3(0.306, 0.189, 0.308), BRONZE);
                    }
                    block(s, at(1.784, -0.601, 0.079), vec3(0.286, 0.282, 0.167), BRONZE);
                }
            }
        }
        if self.near { self.damper(s); }
        self.makers_mark(s);
    }

    fn damper(&self, s: &mut Stage) {
        // Four vanes lift with the furnace draught. The copper rails
        // continue into the flared bases of the stacks behind them.
        block(s, vec3(0.0, 1.292, -0.216), vec3(1.217, 0.162, 1.19), SOOT);
        lit(s, vec3(0.0, 1.342, -0.218), vec3(0.941, 0.089, 1.041), COAL, self.heat);
        for side in [-1.0, 1.0] {
            block(s, vec3(0.675 * side, 1.318, -0.185), vec3(0.191, 0.196, 1.483), COPPER);
            for z in [-0.77, 0.201] {
                block(s, vec3(0.669 * side, 1.323, z), vec3(0.264, 0.243, 0.137), BRONZE);
            }
        }
        let open = 0.165 + 0.541 * self.fury + 0.46 * self.raise + 0.103 * self.draft;
        for i in 0..4 {
            s.joint(vec3(0.0, 1.381, i as f32 * 0.264 - 0.512), rx(open), |s| {
                block(s, Vec3::NEG_Z * 0.083, vec3(1.091, 0.093, 0.225), IRON);
            });
        }
    }

    fn makers_mark(&self, s: &mut Stage) {
        // The crossed hammers of the ironworks, framed by the rear vents.
        s.joint(vec3(0.0, 0.025, 1.446), rz(PI * 0.25), |s| {
            block(s, O, vec3(1.338, 1.338, 0.236), OXIDE);
            block(s, Vec3::Z * 0.085, vec3(1.174, 1.174, 0.202), GLAZE);
        });
        for side in [-1.0, 1.0] {
            s.joint(vec3(0.0, -0.031, 1.656 + 0.022 * side), rz(-side * 0.781), |s| {
                block(s, O, vec3(0.112, 0.933, 0.113), BRONZE);
                block(s, Vec3::Y * 0.398, vec3(0.411, 0.193, 0.156), GOLD);
            });
            if !self.far {
                block(s, vec3(1.131 * side, 0.014, 1.448), vec3(0.631, 1.39, 0.209), IRON);
                for i in -1..=1 {
                    if !self.near && i == 0 { continue; }
                    lit(s, vec3(1.141 * side, 0.324 * i as f32, 1.537), vec3(0.414, 0.132, 0.075), COAL, self.heat);
                }
            }
        }
        if self.near {
            for y in [-0.719, 0.773] {
                block(s, vec3(0.0, y, 1.629), Vec3::splat(0.129), GOLD);
            }
        }
    }
}

impl Kiln<'_> {
    pub(super) fn furnace(&self, s: &mut Stage) {
        let p = self.p;
        let blaze = self.heat;
        let beat = 0.5 + 0.5 * (p.age * 4.7).sin();
        s.joint(vec3(0.0, -0.132, -1.353), Quat::IDENTITY, |s| {
            // The dark outer throat, a bank of red coals and a smaller
            // pool of white metal. Their different depths show in profile.
            block(s, O, vec3(2.083, 1.652, 0.364), SOOT);
            lit(s, Vec3::NEG_Z * 0.174, vec3(1.694, 1.148, 0.124), COAL, blaze);
            lit(s, Vec3::NEG_Z * 0.18, vec3(1.118, 1.69, 0.135), COAL, blaze);
            lit(s, vec3(0.0, -0.076, -0.225), vec3(1.342, 1.098, 0.126), LAVA, blaze);
            if !self.far {
                for i in -2..=2 {
                    if !self.near && i % 2 != 0 { continue; }
                    let k = i as f32;
                    let h = 0.336 + 0.111 * (p.age * 7.6 + k * 2.371).sin() + 0.214 * blaze;
                    s.joint(vec3(k * 0.236, 0.104 - 0.054 * k.abs(), -0.292), rz(-0.174 * k), |s| {
                        lit(s, Vec3::Y * (0.32 * h), vec3(0.154, h, 0.054), HONEY, 0.54 + 0.443 * blaze);
                    });
                }
            }
            s.joint(vec3(0.0, -0.08 + 0.024 * self.draft, -0.309), rz(PI * 0.25), |s| {
                let w = 0.712 + 0.158 * self.fury + 0.067 * beat;
                lit(s, O, vec3(w, w, 0.097), HONEY, 0.742 + 0.337 * blaze);
                lit(s, Vec3::NEG_Z * 0.046, vec3(w * 0.589, w * 0.589, 0.084), HEART, 0.856 + 0.144 * blaze);
            });
            for i in 0..8 {
                let angle = i as f32 * PI * 0.25;
                let at = vec3(-angle.sin() * 0.931, angle.cos() * 0.931, -0.255);
                let straight = i % 2 == 0;
                s.joint(at, rz(angle), |s| {
                    let size = vec3(0.857, 0.268, if straight { 0.422 } else { 0.377 });
                    block(s, O, size, if straight { STEEL } else { OXIDE });
                    if self.near || (!self.far && straight) {
                        block(s, vec3(0.0, 0.042, -0.487 * size.z), vec3(0.697, 0.102, 0.081), BRONZE);
                        if self.near && !straight {
                            for x in [-0.256, 0.256] {
                                block(s, vec3(x, 0.045, -0.243), Vec3::splat(0.111), GOLD);
                            }
                        }
                    }
                });
            }
            for side in [-1.0, 1.0] {
                self.door(s, side);
                self.cheek(s, side);
            }
            // Keystone and crown of the mask.
            s.joint(vec3(0.0, 1.167, -0.178), rz(PI * 0.25), |s| {
                block(s, O, vec3(0.34, 0.34, 0.357), BRONZE);
                block(s, Vec3::NEG_Z * 0.181, vec3(0.227, 0.227, 0.149), GLAZE);
                if self.near {
                    lit(s, Vec3::NEG_Z * 0.253, vec3(0.108, 0.108, 0.065), MINT, 0.553);
                }
            });
        });
    }

    fn door(&self, s: &mut Stage, side: f32) {
        // Each fang belongs to a door, including its root and incandescent
        // tip. The hinges turn ninety degrees as the firebox opens.
        let angle = 0.036 + 0.074 * self.raise + 1.464 * self.fury;
        let hinge = vec3(0.863 * side, 0.0, -0.528);
        block(s, hinge, vec3(0.156, 1.267, 0.179), OXIDE);
        if !self.far {
            for y in [-0.426, 0.426] {
                block(s, hinge + Vec3::Y * y, vec3(0.224, 0.242, 0.254), BRONZE);
            }
        }
        s.joint(hinge, ry(-side * angle), |s| {
            for y in [-0.627, 0.627] {
                block(s, vec3(-0.393 * side, y, 0.0), vec3(0.827, 0.151, 0.138), SOOT);
            }
            for (x, gap) in [(0.287, 0.055), (0.648, 0.221)] {
                let length = 0.684 - gap;
                for dir in [-1.0, 1.0] {
                    let at = vec3(-side * x, dir * (gap + length * 0.5) - 0.031, -0.014);
                    block(s, at, vec3(0.174, length, 0.179), FANG);
                    if self.near {
                        let tip = at - Vec3::Y * (dir * length * 0.5);
                        lit(s, tip, vec3(0.102, 0.104, 0.121), if x > 0.4 { LAVA } else { COPPER }, self.heat * 0.521);
                    }
                }
            }
        });
    }

    fn cheek(&self, s: &mut Stage, side: f32) {
        let at = |x, y, z| vec3(side * x, y, z);
        let flare = 0.191 * self.fury + 0.132 * self.raise;
        s.joint(at(1.233, -0.073, 0.135), rz(-side * flare), |s| {
            block(s, O, vec3(0.608, 1.467, 0.732), IRON);
            block(s, vec3(0.0, 0.096, -0.301), vec3(0.489, 1.163, 0.265), GLAZE);
            if self.near {
                block(s, at(0.223, 0.077, -0.289), vec3(0.103, 1.071, 0.32), JADE);
                for y in [-0.219, 0.097, 0.414] {
                    block(s, vec3(0.0, y, -0.429), vec3(0.25, 0.096, 0.078), SOOT);
                }
            }
        });
        // The entire brow rides the boiler. The eye narrows independently
        // on impact, framed by an overhanging slab of enamel.
        let squint = 1.0 - 0.653 * self.p.recoil - 0.154 * self.raise;
        let angle = 0.263 + 0.137 * self.raise + 0.139 * self.fury;
        s.joint(at(0.788, 0.992, -0.038), ry(-side * 0.121) * rz(side * angle), |s| {
            block(s, O, vec3(1.183, 0.497, 0.627), SOOT);
            lit(s, vec3(0.0, -0.021, -0.319), vec3(0.814, 0.213 * squint, 0.152), LAVA, self.heat + 0.288);
            lit(s, at(-0.067, -0.019, -0.377), vec3(0.468, 0.144 * squint, 0.084), 0xFFE880, 0.926);
            block(s, vec3(0.0, 0.234, 0.093), vec3(1.377, 0.284, 0.947), GLAZE);
            if !self.far {
                block(s, vec3(0.0, 0.151, -0.342), vec3(1.397, 0.106, 0.179), BRONZE);
                if self.near {
                    block(s, vec3(0.0, 0.353, -0.095), vec3(1.191, 0.119, 0.572), JADE);
                    block(s, at(0.486, 0.22, -0.378), Vec3::splat(0.178), GOLD);
                }
            }
        });
        // The sockets stay outside the opening doors. Follow the curve
        // of each horn from a warm ochre base to a cool ivory point.
        let socket = at(1.103, -0.636, -0.148);
        let heel = at(1.452, -0.759, -0.596);
        let crook = at(1.692, -0.394, -0.807);
        let point = at(1.67, 0.119, -0.904);
        let tusk = |s: &mut Stage, a: Vec3, b: Vec3, width: f32, color| {
            let beam = b - a;
            let turn = Quat::from_rotation_arc(Vec3::Y, beam.normalize());
            s.joint((a + b) * 0.5, turn, |s| {
                HORN.block(s, O, vec3(width, beam.length() + 0.096, width * 0.943), color);
            });
        };
        tusk(s, socket, heel, 0.373, BRONZE);
        tusk(s, heel, crook, 0.294, 0xF5C47F);
        tusk(s, crook, point, 0.218, IVORY);
        if !self.far {
            tusk(s, point, at(1.514, 0.397, -0.851), 0.126, IVORY);
        }
    }
}
