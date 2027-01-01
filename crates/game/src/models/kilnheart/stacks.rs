//! Twin flared exhausts and short-lived corkscrews of clinker.
use super::*;

pub(super) const CINDER: u32 = 0xFFC638;
pub(super) const FLUE: u32 = 0xFF5618;

impl Kiln<'_> {
    pub(super) fn stacks(&self, s: &mut Stage) {
        let flare = 0.174 + 0.164 * self.fury + 0.072 * self.p.recoil;
        let vents = [-1.0, 1.0].map(|side| {
            let at = vec3(side * 0.851, 1.058, 0.768);
            let turn = rz(-side * flare) * rx(0.127);
            s.joint(at, turn, |s| {
                block(s, Vec3::Y * 0.146, vec3(0.887, 0.483, 0.902), OXIDE);
                block(s, Vec3::Y * 0.387, vec3(0.823, 0.19, 0.835), BRONZE);
                block(s, Vec3::Y * 0.861, vec3(0.682, 1.248, 0.673), IRON);
                block(s, Vec3::Y * 1.386, vec3(0.776, 0.224, 0.751), GLAZE);
                block(s, Vec3::Y * 1.578, vec3(0.86, 0.267, 0.839), OXIDE);
                block(s, Vec3::Y * 1.734, vec3(0.906, 0.16, 0.882), BRONZE);
                lit(s, Vec3::Y * 1.807, vec3(0.642, 0.061, 0.66), FLUE, 0.693 + 0.308 * self.heat);
                if !self.far {
                    for i in [-1.0, 1.0] {
                        lit(s, vec3(i * 0.142, 0.965, 0.0), vec3(0.086, 0.393, 0.706), LAVA, self.heat);
                    }
                    if self.near {
                        block(s, Vec3::Y * 1.26, vec3(0.8, 0.076, 0.789), JADE);
                        block(s, Vec3::Y * 0.606, vec3(0.706, 0.128, 0.719), STEEL);
                        for i in [-1.0, 1.0] {
                            lit(s, vec3(0.0, 0.968, i * 0.136), vec3(0.728, 0.378, 0.091), COAL, self.heat);
                            block(s, vec3(0.0, 1.649, 0.428 * i), vec3(0.648, 0.078, 0.084), SOOT);
                        }
                        block(s, Vec3::Y * 1.786, vec3(0.768, 0.092, 0.758), SOOT);
                    }
                }
                let flame = 0.134 + 0.441 * self.fury + 0.289 * self.raise + 0.144 * self.p.follow;
                let flutter = (self.p.age * 11.7 + side).sin();
                let h = flame * (0.881 + 0.212 * flutter);
                lit(s, Vec3::Y * (1.793 + h * 0.5), vec3(0.375, h, 0.361), HONEY, 0.821);
                if !self.far {
                    lit(s, vec3(side * 0.085, 1.826 + h * 0.747, 0.048), vec3(0.184, h * 0.918, 0.159), LAVA, 0.876);
                }
            });
            (side, at + turn * Vec3::Y * 1.824)
        });
        // Keep the spark phase independent of the heat. Changing phase
        // changes the radius and lift of a plume without resetting it.
        for (side, vent) in vents {
            self.plume(s, side, vent);
        }
    }

    fn plume(&self, s: &mut Stage, side: f32, vent: Vec3) {
        let n = if self.near { 9 } else if self.far { 2 } else { 5 };
        for i in 0..n {
            let j = i as f32;
            let turn = self.p.age * (0.716 + 0.047 * (i % 3) as f32) + j * 0.618 + side * 0.176;
            let t = turn.rem_euclid(1.0);
            let life = (PI * t).sin();
            let angle = side * (t * 5.79 + j * 2.413 + self.p.age * 1.622);
            let radius = 0.123 + t * (0.261 + 0.128 * self.heat);
            let h = (0.894 + 1.194 * self.heat) * (t * (1.52 - t * 0.52));
            let size = 0.017 + life * (0.045 + 0.041 * self.heat);
            let at = vent + vec3(radius * angle.cos() + side * 0.174 * t, h, radius * angle.sin() + t * 0.221);
            s.joint(at, ry(angle) * rz(side * (0.293 + t * 0.508)), |s| {
                lit(s, O, vec3(size, size * (1.92 - t * 0.781), size), CINDER, 0.219 + 0.75 * life);
            });
        }
    }
}
