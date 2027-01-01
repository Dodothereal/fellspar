//! A great horned owl with the keel, hind legs and streaming tail of
//! a drake. The wing wrists lag the shoulders through each downstroke.
use super::*;

const NIGHT: u32 = 0x182444;
const NAVY: u32 = 0x243E76;
const STORM: u32 = 0x3764B4;
const BLUE: u32 = 0x569FEC;
const ICE: u32 = 0x7FE7FF;
const SNOW: u32 = 0xECFAFF;
const RIME: u32 = 0xB2D7FF;
const GOLD: u32 = 0xFFA32D;
pub(super) const STAR: u32 = 0xD5FFFF;

const DOWN: Cladding = Cladding { skin: Skin::Plume, density: 1.25 };

struct Raptor<'a> {
    p: &'a Pose,
    detail: Detail,
    gait: Gait,
    wind: f32,
    beat: f32,
    breath: f32,
}

pub(super) fn draw(s: &mut Stage, p: &Pose, detail: Detail) {
    let wind = windup(p);
    let beat = p.age * 4.9;
    let breath = (p.age * 1.63).sin();
    let gait = Gait::new(p, 1.93, 0.61);
    let dive = p.lunge * 0.46 + p.air * (0.25 - p.pitch * 0.53) + 0.10 * p.pace.min(1.0);
    let pitch = 0.13 * wind + 0.16 * p.recoil - dive;
    let torso = rz(gait.sway * 0.062) * rx(pitch);
    let y = 2.07 + 0.10 * gait.rise + 0.055 * breath - 0.18 * wind - 0.24 * p.lunge - 0.095 * p.air * beat.cos();
    let center = vec3(-0.15 * gait.sway, y, 0.15 * wind - 0.39 * p.lunge + 0.17 * p.recoil);
    let owl = Raptor { p, detail, gait, wind, beat, breath };
    for side in [-1.0, 1.0] {
        let hip = center + torso * vec3(0.52 * side, -0.51, 0.14);
        owl.leg(s, hip, side);
        let shoulder = center + torso * vec3(0.86 * side, 0.61, 0.22);
        owl.wing(s, shoulder, side);
    }
    s.joint(center, torso, |s| owl.breast(s));
    owl.tail(s, center + torso * vec3(0.0, -0.42, 0.67));
    let skull = center + torso * vec3(0.0, 1.48, -0.43);
    // Keep the horizon steady through a wingbeat. An idle owl snaps
    // its gaze to the side and holds it there before turning back.
    let scan = pulse(p.age % 8.6 - 0.76, 0.28, 1.93, 2.55) - pulse(p.age % 8.6 - 4.9, 0.23, 1.17, 1.52);
    let look = scan * p.rest() * (1.0 - wind) * (1.0 - p.lunge);
    let tilt = -0.09 + 0.046 * breath + 0.28 * wind - 0.20 * p.lunge + 0.24 * p.recoil + 0.47 * p.air * p.pitch;
    s.joint(skull, ry(0.64 * look) * rx(tilt) * rz(0.15 * look - 0.13 * p.recoil), |s| owl.mask(s));
}

impl Raptor<'_> {
    fn leg(&self, s: &mut Stage, hip: Vec3, side: f32) {
        let p = self.p;
        let step = self.gait.step(if side > 0.0 { 0.5 } else { 0.0 }, 0.32);
        let rake = p.lunge * 0.68 + p.follow * 0.32;
        let tuck = vec3(0.12 * side, 0.51 - 0.21 * rake, 0.63 - 1.68 * rake) * p.air;
        let ankle = vec3(0.63 * side, 0.25, -0.085) + step + tuck;
        let knee = hip.lerp(ankle, 0.38) + vec3(0.078 * side, 0.03, -0.32);
        let hock = hip.lerp(ankle, 0.72) + vec3(0.0, 0.07, 0.16 + 0.12 * step.y);
        DOWN.limb(s, hip, knee, 0.60, 0.61, NAVY);
        HIDE.limb(s, hock, ankle, 0.24, 0.27, BLUE);
        DOWN.limb(s, knee, hock, 0.41, 0.42, RIME);
        block(s, knee, vec3(0.50, 0.45, 0.51), SNOW);
        if !self.detail.far {
            s.joint(knee, rx(0.42), |s| {
                block(s, vec3(0.0, -0.16, 0.18), vec3(0.35, 0.30, 0.55), STORM);
            });
        }
        let curl = p.air * (0.61 - 0.88 * rake);
        s.joint(ankle, ry(-side * 0.13) * rx(-curl), |s| {
            block(s, vec3(0.0, -0.07, 0.0), vec3(0.51, 0.32, 0.48), NAVY);
            for digit in [-1.0_f32, 0.0, 1.0] {
                let length = if digit == 0.0 { 0.65 } else { 0.51 };
                s.joint(vec3(digit * 0.18, digit.abs() * 0.017, 0.0), ry(-digit * (0.38 + 0.19 * p.air)), |s| {
                    block(s, vec3(0.0, -0.13, -0.30), vec3(0.175, 0.24, length), NIGHT);
                    if !self.detail.far {
                        block(s, vec3(0.0, -0.156, -length), vec3(0.127, 0.185, 0.21), ICE);
                    }
                });
            }
        });
    }

    fn breast(&self, s: &mut Stage) {
        let p = self.p;
        DOWN.block(s, O, vec3(1.88, 1.96, 1.55), NAVY);
        DOWN.block(s, vec3(0.0, 0.42, -0.03), vec3(2.18, 1.02, 1.52), STORM);
        DOWN.block(s, vec3(0.0, 0.98, -0.13), vec3(1.39, 0.91, 1.24), RIME);
        DOWN.block(s, vec3(0.0, -0.68, 0.08), vec3(1.56, 1.06, 1.33), NIGHT);
        for side in [-1.0, 1.0] {
            // Imbricated gorget. The top layer sweeps out past the
            // shoulder and the pointed lower layer follows the keel.
            for (i, color) in [STORM, RIME, SNOW].into_iter().enumerate() {
                let rank = i as f32;
                let width = 0.85 + rank * 0.21;
                let pos = vec3(side * (0.47 + rank * 0.09), -0.43 + rank * 0.39, -0.76 - rank * 0.05);
                s.joint(pos, rz(side * (0.77 - 0.09 * rank)) * ry(-side * 0.24), |s| {
                    DOWN.block(s, O, vec3(width, 0.42, 0.34), color);
                    if !self.detail.far {
                        block(s, vec3(side * width * 0.48, 0.0, 0.06), vec3(0.40, 0.24, 0.19), if i == 2 { ICE } else { BLUE });
                    }
                });
            }
            if !self.detail.far {
                s.joint(vec3(side * 0.82, -0.45, 0.31), rz(0.30 * side) * rx(-0.39), |s| {
                    DOWN.block(s, O, vec3(0.51, 1.39, 0.76), STORM);
                    block(s, vec3(0.0, -0.65, 0.0), vec3(0.36, 0.45, 0.53), RIME);
                });
            }
        }
        // A descending row of blue shield feathers carries the crown
        // motif down the nape, visible when the dragon banks away.
        if !self.detail.far {
            for i in 0..3 {
                let t = i as f32;
                let size = 0.98 - 0.16 * t;
                let y = 0.86 - 0.42 * t;
                let z = 0.79 - 0.063 * t;
                s.joint(vec3(0.0, y, z), rz(PI * 0.25), |s| {
                    block(s, O, vec3(size, size, 0.35), if i == 0 { RIME } else { BLUE });
                    block(s, Vec3::Z * 0.16, vec3(size * 0.79, size * 0.79, 0.15), if i == 0 { STORM } else { NAVY });
                });
            }
        }
        // A four-rayed ice star over a deep blue bezel.
        let flare = 0.18 * p.fury + 0.24 * self.wind + 0.035 * self.breath;
        s.joint(vec3(0.0, 0.065, -0.97), rz(PI * 0.25), |s| {
            block(s, O, vec3(0.84, 0.84, 0.27), NIGHT);
            lit(s, Vec3::NEG_Z * 0.15, vec3(0.61, 0.61, 0.17), 0x189ADD, 0.47 + flare);
            lit(s, Vec3::NEG_Z * 0.24, vec3(0.37, 0.37, 0.11), STAR, 1.0);
        });
        lit(s, vec3(0.0, 0.06, -1.24), vec3(0.126, 0.91 + flare, 0.079), ICE, 0.90);
        lit(s, vec3(0.0, 0.06, -1.24), vec3(0.72 + flare, 0.126, 0.066), ICE, 0.90);
    }

    fn mask(&self, s: &mut Stage) {
        let p = self.p;
        let blink = pulse(p.age % 5.79 - 3.27, 0.079, 0.10, 0.22).max(p.recoil * 0.8);
        let iris = mix(GOLD, 0x7FFFFF, p.fury);
        DOWN.block(s, O, vec3(1.82, 1.17, 1.37), NAVY);
        DOWN.block(s, vec3(0.0, 0.17, 0.02), vec3(1.48, 1.02, 1.49), RIME);
        for side in [-1.0, 1.0] {
            let cheek = vec3(0.48 * side, 0.01, -0.61);
            s.joint(cheek, ry(-side * 0.19), |s| {
                s.joint(O, rz(PI * 0.25), |s| {
                    block(s, O, vec3(0.88, 0.88, 0.39), SNOW);
                    block(s, Vec3::NEG_Z * 0.17, vec3(0.67, 0.67, 0.24), NIGHT);
                });
                let height = 0.39 - 0.34 * blink;
                lit(s, vec3(0.0, 0.0, -0.279), vec3(0.41, height, 0.125), iris, 0.90);
                block(s, vec3(-side * 0.032, 0.0, -0.34), vec3(0.17, height * 0.84, 0.083), 0x09142D);
                if self.detail.near {
                    block(s, vec3(-side * 0.096, height * 0.21, -0.38), Vec3::splat(0.075), SNOW);
                }
                // The brow ends in a long, upswept ear tuft.
                s.joint(vec3(side * 0.05, 0.28, -0.29), rz(side * (0.32 + 0.13 * p.fury)), |s| {
                    block(s, O, vec3(1.18, 0.203, 0.23), SNOW);
                    block(s, vec3(0.60 * side, 0.018, 0.064), vec3(0.39, 0.13, 0.16), ICE);
                });
                if !self.detail.far {
                    s.joint(vec3(side * 0.31, -0.35, -0.02), rz(side * 0.49), |s| {
                        block(s, O, vec3(0.33, 0.61, 0.28), RIME);
                    });
                }
            });
            if !self.detail.far {
                // Cold white cheek feathers sweep under the horns.
                for (i, tint) in [STORM, RIME, SNOW].into_iter().enumerate() {
                    let rank = i as f32;
                    let root = vec3(side * (0.78 + rank * 0.048), -0.43 + 0.24 * rank, -0.27);
                    s.joint(root, ry(0.24 * side) * rx(0.41 - 0.18 * rank), |s| {
                        DOWN.block(s, Vec3::Z * 0.41, vec3(0.29, 0.23, 1.02), tint);
                    });
                }
            }
            // Blue horn cores with a fluted ice extension. In the storm
            // phase the horns uncurl away from the crown.
            let spread = 0.48 + 0.39 * p.fury + 0.13 * self.wind;
            s.joint(vec3(side * 0.71, 0.32, 0.02), rz(-side * spread) * rx(0.52), |s| {
                block(s, vec3(0.0, 0.24, 0.0), vec3(0.42, 0.75, 0.43), NIGHT);
                block(s, vec3(0.0, 0.56, 0.0), vec3(0.36, 0.26, 0.45), BLUE);
                s.joint(Vec3::Y * 0.63, rz(side * 0.51) * rx(0.32), |s| {
                    let h = 0.45 + 0.37 * p.fury;
                    lit(s, Vec3::Y * h * 0.43, vec3(0.20, h, 0.26), ICE, 0.16 + 0.53 * p.fury);
                });
            });
        }
        // Hooked bill, with the bottom half opening on the call.
        let call = 0.08 + 0.72 * self.wind + 0.46 * p.lunge;
        s.joint(vec3(0.0, -0.32, -0.67), rx(-call), |s| {
            block(s, Vec3::NEG_Z * 0.24, vec3(0.31, 0.21, 0.57), NIGHT);
            lit(s, vec3(0.0, 0.10, -0.28), vec3(0.21, 0.085, 0.41), BLUE, self.wind * 0.90);
        });
        s.joint(vec3(0.0, -0.083, -0.91), rx(-0.41), |s| {
            block(s, O, vec3(0.37, 0.29, 0.66), 0x72A5D7);
            block(s, vec3(0.0, -0.126, -0.302), vec3(0.238, 0.425, 0.26), NIGHT);
        });
        for i in -2..=2 {
            let t = i as f32;
            let h = 0.82 - 0.17 * t.abs() + 0.39 * p.fury + 0.10 * self.wind;
            let spread = 0.17 + p.fury * 0.12;
            s.joint(vec3(0.21 * t, 0.44, -0.42 + 0.09 * t.abs()), rz(-t * spread) * rx(0.23), |s| {
                block(s, Vec3::Y * h * 0.30, vec3(0.235, h * 0.73, 0.25), if i == 0 { STORM } else { BLUE });
                lit(s, Vec3::Y * h * 0.74, vec3(0.14, h * 0.58, 0.157), ICE, 0.23 + 0.53 * p.fury);
                if self.detail.near {
                    lit(s, Vec3::Y * h, vec3(0.079, 0.15, 0.092), SNOW, 0.32 + 0.59 * self.wind);
                }
            });
        }
    }

    fn tail(&self, s: &mut Stage, root: Vec3) {
        let p = self.p;
        let swish = 0.19 * (p.age * 1.68).sin() + 0.24 * self.gait.sway;
        let droop = 0.24 - 0.25 * p.air - 0.34 * p.lunge + 0.09 * self.wind;
        s.joint(root, ry(swish) * rx(droop), |s| {
            DOWN.block(s, Vec3::Z * 0.50, vec3(0.84, 0.69, 1.45), NAVY);
            block(s, Vec3::Z * 1.17, vec3(0.64, 0.47, 0.79), STORM);
            for plume in [-1.0_f32, 0.0, 1.0] {
                let long = plume == 0.0;
                let fan = plume * (0.39 + 0.29 * p.fury + 0.16 * self.wind);
                let wave = 0.11 * (p.age * 2.71 + plume).sin();
                let pivot = vec3(plume * 0.24, if long { 0.12 } else { -0.04 }, 1.20);
                s.joint(pivot, ry(fan - 0.65 * swish) * rx(wave - 0.26 - 0.23 * p.follow), |s| {
                    let length = if long { 2.27 } else { 1.63 };
                    DOWN.block(s, Vec3::Z * (0.36 * length), vec3(0.45, 0.26, length * 0.86), BLUE);
                    lit(s, Vec3::Z * (0.77 * length), vec3(0.32, 0.20, length * 0.59), ICE, 0.16 + p.fury * 0.54);
                    if !self.detail.far {
                        block(s, vec3(0.0, 0.13, length * 0.49), vec3(0.16, 0.092, length * 0.78), NAVY);
                        block(s, Vec3::Z * length, vec3(0.14, 0.17, 0.57), SNOW);
                    }
                });
            }
        });
    }

    fn wing(&self, s: &mut Stage, shoulder: Vec3, side: f32) {
        let p = self.p;
        let flap = p.air * (1.0 - self.wind) * (1.0 - p.lunge);
        let rise = 0.44 + 0.095 * self.breath + 0.08 * self.gait.sway * side
            + 0.59 * self.wind + 0.58 * flap * self.beat.sin() - 0.52 * p.lunge;
        let sweep = 0.33 * (1.0 - p.air) + 0.47 * p.lunge - 0.24 * self.wind;
        let arm = rz(side * rise) * ry(-side * sweep);
        let wrist = shoulder + arm * (Vec3::X * (1.52 * side));
        s.joint(shoulder, arm, |s| {
            DOWN.block(s, vec3(side * 0.74, 0.0, 0.0), vec3(1.69, 0.65, 0.81), NAVY);
            block(s, vec3(side * 0.72, 0.29, -0.07), vec3(1.56, 0.25, 0.68), RIME);
            // Overlapping secondaries form a solid trailing edge up to the
            // wrist, with a shorter row of pale coverts above them.
            for i in 0..4 {
                let t = i as f32;
                let start = vec3(side * (0.28 + t * 0.36), -0.12, 0.08 + 0.053 * t);
                let angle = -0.22 + 0.15 * t - 0.16 * p.follow;
                s.joint(start, rz(side * angle) * rx(-0.43), |s| {
                    let len = 1.18 + 0.14 * t;
                    DOWN.block(s, Vec3::NEG_Y * (len * 0.46), vec3(0.52, len, 0.32), STORM);
                    if !self.detail.far {
                        block(s, Vec3::NEG_Y * len, vec3(0.31, 0.34, 0.26), BLUE);
                    }
                    DOWN.block(s, vec3(0.0, -0.26, -0.28), vec3(0.48, 0.88, 0.32), if i % 2 == 0 { SNOW } else { RIME });
                });
            }
        });

        let stroke = 0.09 + 0.13 * self.breath + 0.71 * flap * (self.beat - 0.84).sin()
            + 0.74 * self.wind - 0.37 * p.follow + 0.16 * p.recoil;
        let fold = 0.52 * (1.0 - p.air) - 0.22 * p.fury + 0.81 * p.lunge - 0.42 * self.wind;
        // Fold the long feathers together as the wrist approaches the floor.
        let clearance = ease((wrist.y - 1.53) * 1.12);
        s.joint(wrist, rz(side * stroke) * ry(-side * fold), |s| {
            // The six long primaries share a reinforced leading edge. Vary
            // depth as well as angle so the fan reads from above and below.
            for i in 0..6 {
                let t = i as f32;
                let angle = 0.12 - t * (0.13 + clearance * (0.04 + 0.035 * p.fury));
                let root = vec3(0.0, -0.114 * t, 0.104 * t);
                let length = [2.39, 2.27, 2.04, 1.95, 1.61, 1.34][i];
                let color = [RIME, BLUE, STORM, NAVY, STORM, NAVY][i];
                s.joint(root, rz(side * angle) * ry(-side * (0.054 * t)), |s| {
                    let along = Vec3::X * (side * length);
                    DOWN.block(s, along * 0.36, vec3(length * 0.84, 0.47, 0.32), color);
                    lit(s, along * 0.84, vec3(length * 0.33, 0.30, 0.25), if i % 2 == 0 { ICE } else { RIME }, 0.13 + p.fury * 0.49);
                    if !self.detail.far {
                        block(s, along * 0.60, vec3(0.21, 0.49, 0.35), if i % 2 == 0 { NAVY } else { BLUE });
                        block(s, along, vec3(0.21, 0.16, 0.18), SNOW);
                    }
                    if self.detail.near {
                        block(s, along * 0.33 - Vec3::Z * 0.16, vec3(length * 0.44, 0.083, 0.064), RIME);
                    }
                });
            }
            s.joint(O, rz(side * 0.57), |s| {
                block(s, O, vec3(0.80, 0.73, 0.86), STORM);
                block(s, Vec3::NEG_Z * 0.36, vec3(0.59, 0.55, 0.29), SNOW);
                lit(s, Vec3::NEG_Z * 0.53, vec3(0.30, 0.31, 0.14), BLUE, 0.18 + p.fury * 0.68);
                let spur = 0.35 + p.fury * 0.36;
                block(s, Vec3::Y * (0.24 + 0.50 * spur), vec3(0.23, spur, 0.30), ICE);
            });
        });
    }
}
