//! The feet move on the ground plane. The high outboard knees ride
//! between the moving boiler and the ankles, like a crab's folded legs.
use super::*;

pub(super) const SOLE: u32 = 0x241B26;

impl Kiln<'_> {
    pub(super) fn legs(&self, s: &mut Stage, center: Vec3, frame: Quat) {
        for (side, phase) in [(-1.0, 0.0), (1.0, 0.5)] {
            for fore in [true, false] {
                let end = if fore { -1.0 } else { 1.0 };
                let (step, toe) = self.gait.foot(phase + if fore { 0.0 } else { 0.5 }, 0.398 + 0.073 * self.fury);
                // Rear legs splay a little wider. The opposite diagonal
                // stays flat through the lift, even on a lateral retreat.
                let ankle = vec3(side * (1.795 + 0.196 * end), 0.28125, 1.192 * end) + step;
                let hip = center + frame * vec3(1.142 * side, -0.75, 0.834 * end);
                let lean = 0.279 + 0.107 * self.hit + 0.14 * step.y;
                let knee = vec3(side * (2.193 + lean), hip.y - 0.169, 1.322 * end)
                    + step * 0.531 + Vec3::Z * (center.z * 0.37);
                FORGED.limb(s, hip, knee, 0.483, 0.537, IRON);
                FORGED.limb(s, knee, ankle, 0.388, 0.406, OXIDE);
                if !self.far {
                    FORGED.limb(s, knee.lerp(ankle, 0.21), knee.lerp(ankle, 0.73), 0.507, 0.552, IRON);
                    if self.near {
                        FORGED.limb(s, knee.lerp(ankle, 0.589), knee.lerp(ankle, 0.714), 0.542, 0.576, BRONZE);
                        FORGED.limb(s, hip.lerp(knee, 0.167), hip.lerp(knee, 0.621), 0.571, 0.623, STEEL);
                    }
                }
                // A ceramic boss on the outside of each knee and a
                // recessed, incandescent pin through the joint.
                let swivel = side * end * (0.532 + 0.151 * step.y);
                s.joint(knee, ry(-swivel) * rz(side * (0.196 + 0.346 * step.y)), |s| {
                    block(s, O, vec3(0.674, 0.626, 0.673), STEEL);
                    block(s, vec3(side * 0.233, 0.038, 0.0), vec3(0.337, 0.514, 0.657), GLAZE);
                    if !self.far {
                        s.joint(vec3(side * 0.393, 0.031, 0.0), rx(PI * 0.25), |s| {
                            block(s, O, vec3(0.121, 0.335, 0.335), BRONZE);
                            if self.near {
                                block(s, Vec3::X * (side * 0.047), vec3(0.108, 0.228, 0.228), SOOT);
                                lit(s, Vec3::X * (side * 0.106), vec3(0.063, 0.139, 0.139), LAVA, self.heat);
                            }
                        });
                    }
                });
                let angle = if fore { -0.603 } else { PI + 0.756 };
                s.joint(ankle, ry(side * angle) * rx(toe * 0.594), |s| {
                    // Binary fractions keep a planted sole exactly at y=0.
                    block(s, vec3(0.0, -0.15625, -0.051), vec3(0.605, 0.25, 0.759), SOLE);
                    block(s, vec3(0.0, -0.003, -0.018), vec3(0.59, 0.324, 0.63), STEEL);
                    if self.near {
                        block(s, vec3(0.0, 0.073, -0.065), vec3(0.642, 0.205, 0.453), IRON);
                        block(s, vec3(0.0, 0.165, -0.214), vec3(0.461, 0.117, 0.211), GLAZE);
                        // Two chisel claws taper out of the ankle armour.
                        for sign in [-1.0, 1.0] {
                            s.joint(vec3(sign * 0.161, -0.042, -0.382), ry(-sign * 0.109) * rx(-0.369), |s| {
                                block(s, O, vec3(0.257, 0.236, 0.427), BRONZE);
                                block(s, Vec3::NEG_Z * 0.256, vec3(0.159, 0.159, 0.269), 0xFFE5AB);
                            });
                        }
                    } else if !self.far {
                        s.joint(vec3(0.0, -0.059, -0.405), rx(-0.352), |s| {
                            block(s, O, vec3(0.53, 0.216, 0.527), BRONZE);
                        });
                    }
                });
            }
        }
    }
}
