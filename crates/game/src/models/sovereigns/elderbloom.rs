//! A walking rhizome. The side flowers cast a beat after the central one,
//! then the two thorn whips rake the ground under the spent volley.
use super::*;

const BARK: u32 = 0x372039;
const SHADE: u32 = 0x103739;
const JADE: u32 = 0x128269;
const MINT: u32 = 0x63D994;
const BERRY: u32 = 0x8B164E;
const ROSE: u32 = 0xF33187;
const POLLEN: u32 = 0xFFDE60;
pub(super) const HEART: u32 = 0xFFF9A2;

struct Orchid<'a> {
    p: &'a Pose,
    detail: Detail,
    gait: Gait,
    bulb: Vec3,
    charge: f32,
}

pub(super) fn draw(s: &mut Stage, p: &Pose, detail: Detail) {
    let gait = Gait::new(p, 1.52, 0.69);
    let breath = (p.age * 1.83).sin();
    let charge = windup(p);
    let bulb = vec3(
        -0.10 * gait.sway,
        1.36 + 0.06 * breath + 0.10 * gait.rise - 0.16 * charge - 0.11 * p.follow,
        0.15 * charge - 0.21 * p.lunge + 0.13 * p.recoil,
    );
    let plant = Orchid { p, detail, gait, bulb, charge };
    plant.roots(s);
    s.joint(bulb, rz(0.055 * plant.gait.sway) * rx(0.08 * p.recoil - 0.07 * p.lunge), |s| plant.rosette(s));
    for side in [-1.0, 1.0] {
        plant.whip(s, side);
        plant.stalk(s, side);
    }
    plant.stalk(s, 0.0);
}

impl Orchid<'_> {
    fn roots(&self, s: &mut Stage) {
        // Two tripods. Broad cut ends sit flat even as the heel arches up.
        for i in 0..6 {
            let turn = ry((i as f32 + 0.5) * TAU / 6.0);
            let out = turn * Vec3::NEG_Z;
            let step = self.gait.step((i % 2) as f32 * 0.5, 0.28);
            let heel = out * 1.38 + Vec3::Y * (0.17 + 0.17 * self.p.air) + step;
            let hip = self.bulb + out * 0.62 - Vec3::Y * 0.06;
            let arch = hip.lerp(heel, 0.53) + out * 0.33 + Vec3::Y * (0.18 + step.y * 0.43);
            HIDE.limb(s, hip, arch - Vec3::Y * 0.08, 0.52, 0.55, JADE);
            HIDE.limb(s, arch + Vec3::Y * 0.09, heel, 0.38, 0.39, 0x64334A);
            s.joint(heel, turn, |s| {
                block(s, vec3(0.0, 0.0, -0.12), vec3(0.43, 0.34, 0.63), BARK);
                if self.detail.near {
                    block(s, vec3(0.0, -0.046, -0.45), vec3(0.24, 0.18, 0.24), 0xBF7A62);
                }
            });
            if !self.detail.far {
                s.joint(arch, turn * rx(-0.74), |s| {
                    block(s, Vec3::Y * 0.17, vec3(0.29, 0.52, 0.26), MINT);
                });
            }
        }
    }

    fn rosette(&self, s: &mut Stage) {
        let p = self.p;
        block(s, O, vec3(1.86, 1.51, 1.69), SHADE);
        block(s, vec3(0.0, -0.42, 0.0), vec3(1.58, 0.92, 1.47), 0x205054);
        // Long, ribbed leaves wrap around the back. The two in front split
        // apart to uncover a luminous seed deep in the calyx.
        for i in -3..=3 {
            let angle = i as f32 * 0.75;
            let fold = 0.49 + 0.16 * (p.age * 1.72 + angle).sin() + 0.39 * self.charge + 0.26 * p.fury;
            let base = ry(angle) * vec3(0.0, -0.62, 0.59);
            s.joint(base, ry(angle) * rx(fold), |s| {
                let length = 1.54 - 0.14 * angle.abs();
                block(s, vec3(0.0, length * 0.46, 0.0), vec3(0.75, length, 0.36), JADE);
                if !self.detail.far {
                    block(s, vec3(0.0, length, 0.0), vec3(0.44, 0.53, 0.24), MINT);
                }
                if self.detail.near {
                    block(s, vec3(0.0, length * 0.53, 0.185), vec3(0.095, length * 0.84, 0.065), 0xAAE673);
                }
            });
        }
        let beat = 0.5 + 0.5 * (3.4 * p.age).sin();
        let size = 0.46 + beat * 0.04 + p.fury * 0.07 + self.charge * 0.06;
        for side in [-1.0, 1.0] {
            let spread = 0.35 + p.fury * 0.24 + self.charge * 0.38;
            s.joint(vec3(side * 0.24, -0.49, -0.83), rz(-side * spread) * rx(-0.18), |s| {
                block(s, Vec3::Y * 0.60, vec3(0.43, 1.29, 0.42), BERRY);
                block(s, vec3(0.0, 0.78, -0.20), vec3(0.21, 0.86, 0.14), ROSE);
                if !self.detail.far {
                    block(s, Vec3::Y * 1.28, vec3(0.24, 0.38, 0.28), 0xFFB2A8);
                }
            });
        }
        s.joint(vec3(0.0, 0.16, -0.96), rz(0.055 * self.gait.sway), |s| {
            block(s, O, vec3(0.98, 1.03, 0.34), BARK);
            for side in [-1.0, 1.0] {
                s.joint(vec3(side * 0.16, 0.03, -0.16 + side * 0.008), rz(-side * 0.48), |s| {
                    lit(s, O, vec3(size * 0.71, size * 1.51, 0.22), 0xFF7C39, 0.54 + 0.4 * self.charge);
                });
            }
            lit(s, Vec3::NEG_Z * 0.29, vec3(size * 0.74, size * 1.16, 0.19), HEART, 0.78 + 0.22 * beat);
            if !self.detail.far {
                lit(s, vec3(0.0, -0.26, -0.26), vec3(0.17, 0.31, 0.16), POLLEN, 0.91);
                lit(s, vec3(0.0, 0.10, -0.39), vec3(0.12, 0.26, 0.07), 0xFFFCE5, 1.0);
            }
        });
    }

    fn whip(&self, s: &mut Stage, side: f32) {
        let p = self.p;
        let wave = (p.age * 1.56 + side).sin();
        let lash = if side < 0.0 { p.lunge } else { p.follow };
        let pull = self.charge;
        let at = |x, y, z| vec3(side * x, y, z);
        let points = [
            self.bulb + at(0.80, 0.06, 0.12),
            at(1.72 + pull * 0.25, 1.16 + 0.12 * wave, -0.17 - lash * 0.92 + pull * 0.64),
            at(2.46 + 0.49 * pull - 0.35 * lash, 0.83 + 0.45 * pull - lash * 0.23, -0.38 + pull * 0.53 - lash * 1.67),
            at(2.98 + pull * 0.32 - lash * 1.67, 1.17 + 0.25 * wave + pull * 0.71 - lash * 0.56, -0.88 - 1.72 * lash),
            at(2.84 + pull * 0.53 - 2.46 * lash, 1.66 + 0.23 * wave + pull * 0.62 - lash * 0.98, -1.24 - lash * 1.58),
        ];
        for (i, pair) in points.windows(2).enumerate() {
            let a = pair[0];
            let b = pair[1];
            let w = 0.31 - 0.052 * i as f32;
            let axis = (b - a).normalize();
            let turn = Quat::from_rotation_arc(Vec3::Y, axis);
            s.joint((a + b) * 0.5, turn, |s| {
                block(s, O, vec3(w, a.distance(b) + 0.11, w), if i == 3 { ROSE } else { JADE });
                if !self.detail.far {
                    s.joint(O, rx(-1.11), |s| {
                        block(s, Vec3::Y * w, vec3(w * 0.62, w * 1.85, w * 0.55), if i % 2 == 0 { BERRY } else { MINT });
                    });
                }
            });
            if self.detail.near {
                block(s, b, Vec3::splat(w * 1.11), if i == 3 { POLLEN } else { SHADE });
            }
        }
    }

    fn stalk(&self, s: &mut Stage, side: f32) {
        let p = self.p;
        let main = side == 0.0;
        let scale = if main { 1.08 } else { 0.87 };
        let fire = if main { p.lunge } else { p.follow };
        let wave = p.age * if main { 1.35 } else { 1.74 } + side * 2.10;
        let (sway, nod) = wave.sin_cos();
        let spread = 1.81 + 0.38 * self.charge + 0.22 * p.fury - 0.29 * fire;
        let height = if main { 4.25 } else { 3.19 + side * 0.10 };
        let head = vec3(
            side * spread + sway * 0.14 - 0.12 * self.gait.sway,
            height + nod * 0.12 + 0.32 * self.charge - fire * 0.59 + 0.12 * p.recoil + self.gait.rise * 0.075,
            (if main { -0.69 } else { -0.35 }) + 0.11 * sway + 0.43 * self.charge - 1.13 * fire + 0.32 * p.recoil,
        );
        let root = self.bulb + vec3(0.53 * side, 0.35, 0.15);
        let bow = vec3(side * 0.28 + 0.10 * nod, 0.12, 0.58);
        let nodes = [root, root.lerp(head, 0.33) + bow, root.lerp(head, 0.72) + bow * 0.94, head];
        for (i, pair) in nodes.windows(2).enumerate() {
            let w = (0.67 - i as f32 * 0.092) * scale;
            let d = pair[1] - pair[0];
            s.joint(pair[0], Quat::from_rotation_arc(Vec3::Y, d.normalize()), |s| {
                let at = Vec3::Y * (0.5 * d.length());
                block(s, at, vec3(w, d.length() + 0.20, w), JADE);
                if !self.detail.far {
                    block(s, Vec3::Y * 0.09, vec3(w * 1.14, 0.18, w * 1.14), SHADE);
                    block(s, at - Vec3::Z * w * 0.49, vec3(w * 0.55, d.length() + 0.046, w * 0.13), MINT);
                }
                if self.detail.near || i == 1 {
                    let spur = if main { 1.0 - 2.0 * (i % 2) as f32 } else { side };
                    s.joint(at + Vec3::X * (w * 0.40 * spur), rz(-spur * 1.08) * rx(0.42), |s| {
                        block(s, Vec3::Y * 0.16, vec3(0.16, 0.52, 0.18), 0xE37283);
                    });
                }
            });
        }
        let turn = ry((0.18 * sway - 0.23 * side) * (1.0 - fire - self.charge) + 0.12 * side * fire);
        let pitch = -0.14 + 0.09 * nod + 0.34 * self.charge - 0.22 * fire + 0.27 * p.recoil;
        s.joint(head, turn * rx(pitch) * rz(0.09 * sway + 0.16 * side * p.recoil), |s| {
            self.flower(s, scale, wave, fire);
        });
    }

    fn flower(&self, s: &mut Stage, k: f32, wave: f32, fire: f32) {
        let p = self.p;
        let open = 0.54 * p.fury + 0.78 * self.charge + 0.34 * fire;
        let flush = mix(0xFF84B4, 0xFFF1B2, p.fury);
        // Paired wings and two trailing sepals around one tall dorsal petal.
        for a in [-2.40_f32, -1.21, 0.0, 1.21, 2.40] {
            let tall = a == 0.0;
            let breadth = if tall { 0.61 } else if a.abs() > 2.0 { 0.49 } else { 0.81 };
            let length = (if tall { 1.15 } else if a.abs() > 2.0 { 0.89 } else { 1.09 }) + 0.14 * open;
            let cup = -0.51 + 0.55 * open + 0.10 * (wave * 1.6 + a).sin() + 0.15 * p.recoil;
            s.joint(vec3(0.0, 0.0, if tall { 0.21 } else { 0.14 }) * k, rz(a) * rx(cup), |s| {
                let mid = length * 0.61;
                block(s, vec3(0.0, mid, 0.0) * k, vec3(breadth, length * 0.63, 0.22) * k, if a.abs() > 2.0 { 0xE72470 } else { ROSE });
                s.joint(vec3(0.0, length * 0.86, 0.018) * k, rx(0.46) * rz(a * 0.115), |s| {
                    lit(s, vec3(0.0, 0.112, 0.0) * k, vec3(breadth * 0.67, 0.32, 0.16) * k, flush, 0.16 + 0.51 * open);
                });
                if !self.detail.far {
                    block(s, vec3(0.0, mid, -0.104) * k, vec3(breadth * 0.54, length * 0.49, 0.09) * k, BERRY);
                }
                if self.detail.near {
                    lit(s, vec3(0.0, length * 0.717, -0.15) * k, vec3(0.10, 0.15, 0.047) * k, POLLEN, 0.36 + 0.4 * open);
                }
            });
        }

        // A hinged orchid lip is also the lower jaw. A hot pollen sac
        // becomes visible between the fangs as the head winds up.
        block(s, vec3(0.0, 0.015, -0.10) * k, vec3(0.94, 0.75, 0.75) * k, SHADE);
        block(s, vec3(0.0, -0.14, -0.51) * k, vec3(0.78, 0.36, 0.41) * k, BARK);
        let gape = 0.14 + 0.10 * (wave * 1.6).sin() + 0.57 * self.charge + 0.85 * fire;
        s.joint(vec3(0.0, -0.22, -0.30) * k, rx(-gape), |s| {
            block(s, vec3(0.0, -0.065, -0.32) * k, vec3(0.80, 0.19, 0.69) * k, BERRY);
            block(s, vec3(0.0, 0.0, -0.61) * k, vec3(0.49, 0.16, 0.29) * k, 0xFF6D88);
        });
        lit(s, vec3(0.0, -0.15, -0.724) * k, vec3(0.27, 0.16 + 0.14 * self.charge, 0.15) * k, POLLEN, 0.55 + 0.44 * self.charge);
        block(s, vec3(0.0, 0.056, -0.57) * k, vec3(0.68, 0.16, 0.49) * k, JADE);
        for side in [-1.0, 1.0] {
            s.joint(vec3(0.309 * side, 0.226, -0.539) * k, ry(-side * 0.39) * rz(side * 0.31), |s| {
                lit(s, O, vec3(0.31, 0.19, 0.14) * k, 0xFFF675, 0.96);
                if !self.detail.far {
                    block(s, vec3(0.0, 0.142, -0.014) * k, vec3(0.46, 0.106, 0.21) * k, MINT);
                    block(s, vec3(-0.035 * side, 0.0, -0.072) * k, vec3(0.055, 0.17, 0.045) * k, BARK);
                }
            });
            s.joint(vec3(0.284 * side, -0.11, -0.788) * k, rz(-side * 0.18), |s| {
                block(s, O, vec3(0.108, 0.24, 0.12) * k, 0xFFF2C8);
            });
        }
    }
}
