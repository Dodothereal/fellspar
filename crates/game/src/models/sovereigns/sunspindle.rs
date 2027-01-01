//! A brass escapement carried on eight legs. The sun wheel drives
//! two smaller, counter-rotating gem settings on the pincers.
use super::*;

const IRON: u32 = 0x342239;
const COPPER: u32 = 0x88472F;
const BRONZE: u32 = 0xB67239;
const GOLD: u32 = 0xE7A748;
const GILT: u32 = 0xFADC96;
const INDIGO: u32 = 0x393282;
const GEM: u32 = 0x7263FF;
const FIRE: u32 = 0xFF6822;
pub(super) const LENS: u32 = 0xBFFAFF;

fn block(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    BRASSWORK.block(s, at, size, color);
}

struct Engine<'a> {
    p: &'a Pose,
    detail: Detail,
    gait: Gait,
    wind: f32,
    spin: f32,
}

pub(super) fn draw(s: &mut Stage, p: &Pose, detail: Detail) {
    let wind = windup(p);
    let spin = p.age * 0.81 + p.stride * 0.64 + wind * 1.05 - p.follow * 1.66;
    let gait = Gait::new(p, 1.27, 0.63);
    let y = 1.51 + 0.053 * (p.age * 2.6).sin() + 0.076 * gait.rise - 0.21 * wind - 0.085 * p.follow;
    let center = vec3(-0.063 * gait.sway, y, 0.18 * wind - 0.38 * p.lunge + 0.19 * p.recoil);
    let pitch = 0.09 * p.ready * (1.0 - p.lunge) + 0.14 * wind - 0.13 * p.lunge + 0.105 * p.recoil + 0.38 * p.pitch * p.air;
    let shell = rz(0.047 * gait.sway) * rx(pitch);
    let engine = Engine { p, detail, gait, wind, spin };
    for side in [-1.0, 1.0] {
        engine.legs(s, center, shell, side);
        engine.pincer(s, center, shell, side);
    }
    s.joint(center, shell, |s| engine.body(s));
    engine.tail(s, center + shell * vec3(0.0, 0.06, 1.12));
}

impl Engine<'_> {
    fn legs(&self, s: &mut Stage, center: Vec3, shell: Quat, side: f32) {
        let p = self.p;
        for i in 0..4 {
            let rank = i as f32 - 1.5;
            let phase = (if side > 0.0 { 0.5 } else { 0.0 }) + i as f32 * 0.44;
            let step = self.gait.step(phase, 0.29);
            let hip = center + shell * vec3(side * 0.93, -0.36, rank * 0.57);
            let wide = 2.38 - rank.abs() * 0.24;
            let toe = vec3(side * wide, 0.13 + p.air * 0.23, rank * 1.05 + 0.29) + step;
            let knee = vec3(
                side * (wide - 0.22 + 0.17 * self.wind) + step.x * 0.4,
                1.26 + 0.15 * (1.5 - rank.abs()) + 0.62 * step.y - 0.22 * self.wind,
                rank * 0.90 + 0.27 + step.z * 0.50,
            );
            BRASSWORK.limb(s, hip, knee, 0.28, 0.28, COPPER);
            BRASSWORK.limb(s, knee, toe, 0.20, 0.22, IRON);
            if !self.detail.far {
                BRASSWORK.limb(s, knee.lerp(toe, 0.046), knee.lerp(toe, 0.55), 0.31, 0.33, GOLD);
                block(s, knee, Vec3::splat(0.36), BRONZE);
            }
            if self.detail.near {
                block(s, knee + Vec3::X * (side * 0.18), vec3(0.07, 0.21, 0.21), INDIGO);
            }
            block(s, toe, vec3(0.25, 0.26, 0.30), IRON);
        }
    }

    fn body(&self, s: &mut Stage) {
        let p = self.p;
        block(s, vec3(0.0, -0.14, 0.12), vec3(2.29, 1.05, 2.48), IRON);
        block(s, vec3(0.0, 0.20, -0.24), vec3(2.49, 1.25, 1.75), BRONZE);
        // A rib of brass on each belly segment remains visible when the
        // engine tilts back to fire.
        if !self.detail.far {
            for z in [-0.84, -0.22, 0.40, 1.02] {
                block(s, vec3(0.0, -0.66, z), vec3(1.75, 0.14, 0.41), COPPER);
                block(s, vec3(0.0, -0.71, z - 0.12), vec3(1.45, 0.11, 0.09), GOLD);
            }
        }
        // Graduated transverse plates with a bright lip above each seam.
        // On overheat the side louvres lift and expose the firebox.
        for i in 0..4 {
            let t = i as f32;
            let w = 2.35 - 0.18 * t;
            let h = 0.86 + 0.28 * t - 0.115 * t * t;
            let z = -0.79 + 0.65 * t;
            s.joint(vec3(0.0, h, z), rx(-0.22 + t * 0.16), |s| {
                block(s, O, vec3(w, 0.53, 0.74), GOLD);
                if !self.detail.far {
                    block(s, vec3(0.0, 0.035, -0.25), vec3(w + 0.07, 0.52, 0.13), COPPER);
                    block(s, vec3(0.0, 0.056, -0.29), vec3(w + 0.09, 0.53, 0.067), GILT);
                }
                let lift = 0.27 + 0.40 * p.fury + 0.22 * self.wind;
                s.joint(vec3(0.0, 0.21, 0.03), rx(0.54), |s| {
                    block(s, Vec3::Y * (0.50 * lift), vec3(0.48 - t * 0.042, lift + 0.14, 0.25), INDIGO);
                    if !self.detail.far {
                        lit(s, Vec3::Y * lift, vec3(0.33 - t * 0.04, 0.21, 0.21), GILT, 0.15 + p.fury * 0.52);
                    }
                });
            });
            for side in [-1.0, 1.0] {
                let vent = 0.37 + 0.48 * p.fury + 0.24 * self.wind;
                let hinge = vec3(side * (0.5 * w - 0.13), h - 0.04, z);
                s.joint(hinge, rz(side * vent), |s| {
                    block(s, vec3(0.0, -0.37, 0.02), vec3(0.34, 1.11, 0.66), if i % 2 == 0 { BRONZE } else { COPPER });
                    if !self.detail.far {
                        block(s, vec3(side * 0.10, -0.32, 0.0), vec3(0.20, 0.91, 0.54), GOLD);
                    }
                    if self.detail.near {
                        s.joint(vec3(side * 0.20, -0.49, 0.0), rx(PI * 0.25), |s| {
                            block(s, O, vec3(0.05, 0.29, 0.29), COPPER);
                            block(s, Vec3::X * (side * 0.035), vec3(0.052, 0.16, 0.16), GILT);
                        });
                    }
                });
            }
        }
        for side in [-1.0, 1.0] {
            lit(s, vec3(side * 1.16, -0.12, 0.05), vec3(0.24, 0.45, 2.24), mix(INDIGO, FIRE, p.fury), 0.16 + 0.71 * p.fury);
            s.joint(vec3(side * 0.96, 0.25, -1.08), ry(-side * 0.32) * rz(side * 0.22), |s| {
                block(s, O, vec3(0.70, 0.86, 0.58), COPPER);
                block(s, vec3(0.0, 0.04, -0.24), vec3(0.61, 0.49, 0.26), IRON);
                block(s, vec3(0.0, 0.36, -0.13), vec3(0.77, 0.23, 0.67), GOLD);
                lit(s, vec3(-side * 0.06, 0.078, -0.38), vec3(0.38, 0.14, 0.11), 0xFFF48E, 0.91);
                if !self.detail.far {
                    lit(s, vec3(side * 0.11, -0.097, -0.37), vec3(0.19, 0.11, 0.10), FIRE, 0.72);
                }
            });
            s.joint(vec3(side * 0.51, -0.31, -1.04), ry(-side * (0.31 + 0.28 * self.wind)) * rx(-0.47), |s| {
                block(s, Vec3::NEG_Z * 0.26, vec3(0.29, 0.34, 0.65), BRONZE);
                s.joint(Vec3::NEG_Z * 0.52, ry(side * 0.87) * rx(0.59), |s| {
                    block(s, Vec3::NEG_Z * 0.19, vec3(0.155, 0.23, 0.48), GILT);
                });
            });
        }
        s.joint(vec3(0.0, 0.25, -1.23), rz(self.spin), |s| self.dial(s));
    }

    fn dial(&self, s: &mut Stage) {
        let p = self.p;
        let heat = 0.58 * p.fury + 0.42 * self.wind;
        // The socket, gear teeth and gem each have a separate depth.
        block(s, O, vec3(1.25, 1.25, 0.38), IRON);
        s.joint(O, rz(PI * 0.25), |s| block(s, O, vec3(1.23, 1.23, 0.35), IRON));
        for n in 0..8 {
            let long = n % 2 == 0;
            let height = (if long { 0.34 } else { 0.22 }) + heat * 0.22;
            s.joint(O, rz(n as f32 * PI * 0.25), |s| {
                block(s, vec3(0.0, 0.42 + height * 0.5, -0.21), vec3(0.24, height, 0.16), if long { GOLD } else { BRONZE });
                if !self.detail.far {
                    lit(s, vec3(0.0, 0.41 + height, -0.218), vec3(0.139, 0.14, 0.18), mix(GILT, 0xFFF8B8, heat), heat * 0.82);
                }
            });
        }
        block(s, vec3(0.0, 0.0, -0.24), vec3(0.93, 0.93, 0.16), GILT);
        s.joint(Vec3::NEG_Z * 0.31, rz(PI * 0.25 - 2.0 * self.spin), |s| {
            block(s, O, vec3(0.82, 0.82, 0.16), INDIGO);
            lit(s, Vec3::NEG_Z * 0.105, vec3(0.60, 0.60, 0.12), GEM, 0.50 + 0.42 * heat);
            let size = 0.30 + heat * 0.11 + 0.039 * (p.age * 4.7).sin();
            lit(s, Vec3::NEG_Z * 0.16, vec3(size, size, 0.14), LENS, 0.98);
        });
    }

    fn pincer(&self, s: &mut Stage, center: Vec3, shell: Quat, side: f32) {
        let p = self.p;
        let snap = if side < 0.0 { p.lunge } else { p.follow };
        let bob = (p.age * 1.94 + side * 0.84).sin();
        let shoulder = center + shell * vec3(1.03 * side, -0.17, -0.67);
        let elbow = shoulder + vec3(side * (0.85 + 0.22 * self.wind), 0.26 - 0.15 * snap, -0.14 - 0.61 * snap);
        let wrist = vec3(
            side * (2.60 + 0.28 * self.wind - 0.48 * snap),
            1.64 + 0.15 * bob + 0.62 * self.wind - 0.27 * snap + 0.13 * side * self.gait.sway,
            -1.61 - 1.26 * snap + 0.43 * self.wind + 0.28 * p.recoil,
        );
        BRASSWORK.limb(s, elbow, shoulder, 0.53, 0.46, IRON);
        BRASSWORK.limb(s, elbow, wrist, 0.44, 0.52, BRONZE);
        block(s, elbow, Vec3::splat(0.61), GOLD);
        let turn = ry(side * (0.46 - self.wind * 0.16 - 0.06 * snap));
        let roll = rz(-side * (0.38 + 0.13 * bob + 0.28 * p.fury - 0.27 * self.wind));
        let tilt = rx(0.10 + 0.22 * self.wind - 0.15 * snap);
        s.joint(wrist, turn * tilt * roll, |s| {
            block(s, O, vec3(0.93, 0.96, 0.80), COPPER);
            block(s, vec3(0.0, 0.06, -0.17), vec3(1.02, 0.85, 0.77), GOLD);
            if !self.detail.far {
                s.joint(vec3(side * 0.48, 0.01, -0.17), rx(-side * self.spin * 1.58), |s| {
                    block(s, O, vec3(0.18, 0.59, 0.59), IRON);
                    block(s, Vec3::X * (side * 0.082), vec3(0.14, 0.45, 0.45), GILT);
                    lit(s, Vec3::X * (side * 0.16), vec3(0.12, 0.29, 0.29), GEM, 0.36 + 0.58 * self.wind);
                });
            }
            for jaw in [-1.0, 1.0] {
                let top = jaw > 0.0;
                let gap = 0.43 + 0.07 * bob + self.wind * 0.45 + p.ready * 0.09 * (1.0 - snap) - 0.32 * snap;
                let width = if top { 0.68 } else { 0.46 };
                s.joint(vec3(0.0, jaw * 0.27, -0.34), rx(jaw * gap), |s| {
                    block(s, vec3(0.0, 0.0, -0.36), vec3(width, 0.35, 0.89), if top { GOLD } else { BRONZE });
                    if !self.detail.far {
                        block(s, vec3(0.0, jaw * 0.165, -0.39), vec3(width * 0.65, 0.10, 0.74), GILT);
                    }
                    if self.detail.near {
                        for i in [0.39, 0.64] {
                            block(s, vec3(0.0, -jaw * 0.22, -i), vec3(width * 0.53, 0.17, 0.115), IRON);
                        }
                    }
                    s.joint(Vec3::NEG_Z * 0.73, rx(-jaw * 0.76), |s| {
                        block(s, Vec3::NEG_Z * 0.20, vec3(width * 0.61, 0.246, 0.58), COPPER);
                        lit(s, Vec3::NEG_Z * 0.51, vec3(width * 0.39, 0.15, 0.28), mix(GILT, 0xFF8637, p.fury), 0.15 + p.fury * 0.72);
                    });
                });
            }
        });
    }

    fn tail(&self, s: &mut Stage, root: Vec3) {
        let p = self.p;
        // The arc bows to one side so the counterweights never disappear
        // behind the dial when seen head-on. A strike uncoils from the base.
        let sway = 0.24 * (p.age * 1.48).sin();
        let cast = 0.69 * p.lunge + 0.31 * p.follow;
        let wind = self.wind;
        let hook = 1.0 + sway - 0.52 * cast;
        let nodes = [
            root,
            vec3(0.32 * hook, 1.89, 1.98 - 0.44 * cast),
            vec3(0.89 * hook, 2.48, 2.45 - 0.78 * cast),
            vec3(1.24 * hook, 3.35 + 0.18 * wind, 2.32 - 1.05 * cast),
            vec3(1.16 * hook, 4.12 + 0.40 * wind - 0.34 * cast, 1.74 - 1.32 * cast),
            vec3(0.72 * hook, 4.49 + 0.53 * wind - 0.73 * cast, 0.88 - 1.46 * cast),
            vec3(0.13 * hook, 4.55 + 0.62 * wind - 0.98 * cast, 0.07 - 1.62 * cast + 0.19 * wind),
            vec3(-0.49 * hook, 4.24 + 0.63 * wind - 1.13 * cast + 0.34 * sway, -0.58 - 1.86 * cast + 0.38 * wind),
        ];
        for (i, pair) in nodes.windows(2).enumerate() {
            let axis = pair[1] - pair[0];
            let w = 0.78 - i as f32 * 0.064;
            let turn = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
            s.joint(pair[0], turn, |s| {
                let length = axis.length();
                let mid = Vec3::Y * (0.50 * length);
                block(s, mid, vec3(w, length + 0.095, w), if i % 2 == 0 { BRONZE } else { GOLD });
                block(s, O, vec3(w * 1.04, 0.25, w * 1.04), IRON);
                if !self.detail.far {
                    block(s, Vec3::Y * 0.21, vec3(w * 1.09, 0.14, w * 1.09), GILT);
                    lit(s, mid + Vec3::Y * 0.07, vec3(w * 1.03, length * 0.31, w * 0.47), mix(INDIGO, FIRE, p.fury), 0.18 + 0.74 * p.fury);
                }
            });
        }
        let tip = nodes[7];
        let angle = -0.87 + 0.33 * cast + 0.41 * wind - 0.08 * sway;
        s.joint(tip, ry(0.22 * hook) * rx(angle), |s| {
            let heat = 0.28 * p.fury + 0.52 * wind + 0.14 * p.lunge;
            block(s, O, vec3(0.72, 0.72, 0.70), COPPER);
            block(s, vec3(0.0, 0.0, -0.14), vec3(0.82, 0.80, 0.29), GOLD);
            lit(s, Vec3::NEG_Z * 0.47, vec3(0.49, 0.52, 0.52), FIRE, 0.64 + heat);
            lit(s, Vec3::NEG_Z * 0.82, vec3(0.27, 0.31, 0.47), 0xFFBD3A, 0.76 + heat);
            lit(s, Vec3::NEG_Z * 1.14, vec3(0.14, 0.14, 0.36), 0xFFFBA5, 1.0);
            for side in [-1.0, 1.0] {
                s.joint(vec3(0.27 * side, 0.0, -0.25), ry(-side * (0.23 + heat * 0.68)), |s| {
                    block(s, Vec3::NEG_Z * 0.31, vec3(0.15, 0.29, 0.74), GILT);
                    if !self.detail.far {
                        lit(s, Vec3::NEG_Z * 0.71, vec3(0.095, 0.16, 0.30), FIRE, 0.40 + heat);
                    }
                });
            }
        });
    }
}
