//! Bellkeeper. The iron soles and the striking face use world-space
//! contacts. Only the cuirass, helmet and pauldrons ride the torso.
use super::*;

const IRON: u32 = 0x251A2B;
const WINE: u32 = 0x532432;
const RED: u32 = 0x98323D;
const VERMILION: u32 = 0xC65142;
const BRONZE: u32 = 0x7F4930;
const BRASS: u32 = 0xC48442;
const GOLD: u32 = 0xFFD379;
pub(super) const SOLE: u32 = 0x231C29;
pub(super) const STRIKER: u32 = 0xFFE59B;
pub(super) const HEART: u32 = 0x63FFDF;
pub(super) const LIP: u32 = 0xFFBC4B;
const IMPACT_HEIGHT: f32 = 0.428;

fn block(s: &mut Stage, center: Vec3, size: Vec3, color: u32) {
    ARMOUR.block(s, center, size, color);
}

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    let gait = Gait::new(p, 1.74, 0.63);
    let breath = (p.age * 1.87).sin();
    let raise = windup(p);
    let slam = p.lunge;
    let sink = 0.25 * slam + 0.063 * p.follow + 0.073 * p.recoil;
    let height = 1.136 + 0.072 * gait.rise + 0.013 * breath + 0.094 * raise - sink;
    let waist = vec3(-0.107 * gait.sway - 0.086 * raise, height, 0.029 + 0.069 * raise - 0.104 * slam);
    let lean = 0.144 * raise - 0.527 * slam + 0.139 * p.recoil + 0.46 * p.pitch * p.air;
    let twist = 0.128 * gait.drive - 0.298 * raise + 0.319 * slam - 0.156 * p.recoil;
    let roll = 0.063 * gait.sway + 0.113 * raise - 0.124 * slam;
    let chest = ry(twist) * rz(roll) * rx(lean);

    for (side, phase) in [(-1.0, 0.0), (1.0, 0.5)] {
        let hip = waist + chest * vec3(0.274 * side, 0.02, 0.0);
        let (mut step, toe) = gait.foot(phase, 0.244);
        step.x = (step.x * side).max(-0.15) * side;
        let ankle = vec3(0.367 * side, 0.225, -0.084 * side) + step
            + vec3(0.0, 0.151 + 0.064 * side, 0.957 * p.pitch) * p.air;
        let knee = bend(hip, ankle, -0.496) + Vec3::X * (0.068 * side);
        ARMOUR.limb(s, hip, knee, 0.339, 0.34, WINE);
        ARMOUR.limb(s, knee, ankle, 0.324, 0.359, IRON);
        block(s, knee, vec3(0.379, 0.314, 0.422), RED);
        if !d.far {
            s.joint(knee - Vec3::Z * 0.195, rz(PI * 0.25), |s| {
                block(s, O, vec3(0.215, 0.215, 0.089), BRASS);
                if d.near {
                    block(s, vec3(0.0, 0.0, -0.047), vec3(0.121, 0.121, 0.064), BRONZE);
                }
            });
        }
        s.joint(ankle, ry(-0.133 * side) * rx(0.48 * toe), |s| {
            block(s, vec3(0.0, -0.164, -0.083), vec3(0.428, 0.122, 0.631), SOLE);
            block(s, vec3(0.0, -0.043, -0.05), vec3(0.391, 0.228, 0.524), WINE);
            if !d.far {
                block(s, vec3(0.0, -0.054, -0.273), vec3(0.417, 0.139, 0.231), BRASS);
                if d.near {
                    block(s, vec3(0.0, 0.063, -0.016), vec3(0.367, 0.086, 0.429), BRONZE);
                }
            }
        });
        // Each tasset hangs from the belt, riding up as its knee advances.
        let kick = ((waist.z - knee.z) * 0.93).clamp(-0.223, 0.842);
        s.joint(hip + vec3(0.135 * side, 0.16, -0.175), rz(side * 0.216) * rx(0.28 + kick), |s| {
            block(s, vec3(0.0, -0.196, 0.0), vec3(0.391, 0.476, 0.273), RED);
            if !d.far {
                block(s, vec3(0.0, -0.394, -0.026), vec3(0.41, 0.081, 0.302), BRASS);
                if d.near {
                    block(s, vec3(0.0, -0.198, -0.024), vec3(0.401, 0.076, 0.289), WINE);
                }
            }
        });
    }

    s.joint(waist, chest, |s| {
        cuirass(s, p, d, raise, breath);
        let glance = 0.292 * (p.age * 0.83).sin() * p.rest() * (1.0 - raise);
        let bow = 0.061 * breath - 0.216 * raise - 0.544 * lean - 0.144 * p.follow;
        s.joint(vec3(0.0, 1.408, -0.043), ry(glance - twist * 0.74) * rz(-roll * 0.78) * rx(bow), |s| {
            helmet(s, p, d, raise);
        });
    });

    let left = waist + chest * vec3(-0.653, 1.003, 0.0);
    let right = waist + chest * vec3(0.653, 1.003, 0.0);
    // Raise the bell as a counterweight, then throw it out behind the
    // body. The clapper trails by a fraction of a beat.
    let carry = vec3(-1.139, 1.513 + 0.044 * breath, -0.389 + 0.199 * gait.drive);
    let grip = carry + vec3(-0.115, 0.391, -0.199) * raise + vec3(-0.156, 0.202, 0.867) * slam;
    let elbow = left.lerp(grip, 0.54) + vec3(-0.104, -0.214, 0.171);
    arm(s, left, elbow, grip, d);
    let arc = 0.187 * breath - 0.367 * gait.drive + 0.758 * raise - 1.252 * slam + 0.28 * p.follow;
    s.joint(grip, rz(-0.113 - 0.204 * raise - 0.288 * slam) * rx(arc), |s| bell(s, p, d, raise, arc));

    // At full extension the shaft lies horizontal, with the entire
    // rectangular striking face on the ground, independent of body roll.
    let rest = vec3(1.038, 1.373 + 0.057 * breath + 0.069 * gait.rise, -0.463 - 0.229 * gait.drive);
    let high = vec3(0.982, 2.869, -0.059);
    let hit = vec3(0.399, IMPACT_HEIGHT, -1.087);
    let hand = rest + (high - rest) * raise + (hit - rest) * slam;
    let elbow = right.lerp(hand, 0.486) + vec3(0.187 + 0.071 * raise, -0.09, 0.198 - 0.426 * raise);
    arm(s, right, elbow, hand, d);
    let angle = 0.542 + 0.091 * breath + 0.132 * gait.drive;
    let swing = angle + (-0.732 - angle) * raise + (FRAC_PI_2 - angle) * slam;
    let out = (0.426 + 0.176 * p.recoil) * (1.0 - slam);
    s.joint(hand, ry(-0.81 * (1.0 - slam - raise)) * rz(-out) * rx(-swing), |s| hammer(s, p, d, raise));
}

fn cuirass(s: &mut Stage, p: &Pose, d: Detail, raise: f32, breath: f32) {
    // Layered red lacquer over a blackened iron chassis. A pair of
    // sliding doors exposes the blue fire behind the breastplate.
    let open = 0.173 * p.fury + 0.099 * raise;
    block(s, Vec3::Y * 0.352, vec3(0.836, 0.783, 0.612), WINE);
    block(s, Vec3::Y * 0.797, vec3(1.012, 0.744, 0.687), RED);
    block(s, Vec3::Y * 1.157, vec3(0.86, 0.195, 0.741), IRON);
    block(s, Vec3::Y * 0.095, vec3(1.027, 0.178, 0.725), IRON);
    if !d.far {
        block(s, Vec3::Y * 0.231, vec3(0.942, 0.131, 0.687), BRONZE);
        block(s, vec3(0.0, 0.099, -0.371), vec3(0.325, 0.193, 0.092), BRASS);
        block(s, vec3(0.0, -0.151, -0.325), vec3(0.262, 0.478, 0.118), WINE);
        block(s, vec3(0.0, -0.348, -0.371), vec3(0.271, 0.064, 0.087), GOLD);
    }
    block(s, vec3(0.0, 0.771, -0.344), vec3(0.564, 0.624, 0.165), BRASS);
    block(s, vec3(0.0, 0.771, -0.399), vec3(0.468, 0.523, 0.136), IRON);
    let heat = 0.79 + 0.122 * breath + 0.31 * raise;
    glow(s, vec3(0.0, 0.769, -0.459), vec3(0.157 + open * 0.62, 0.381, 0.102), HEART, heat);
    glow(s, vec3(0.0, 0.679, -0.467), vec3(0.261 + open * 0.451, 0.095, 0.096), HEART, heat);
    for side in [-1.0, 1.0] {
        let at = |x, y, z| vec3(x * side, y, z);
        s.joint(at(0.329 + open * 0.358, 0.774, -0.326), ry(side * (0.413 + open)), |s| {
            block(s, O, vec3(0.306, 0.623, 0.174), WINE);
            if !d.far {
                block(s, vec3(0.0, 0.028, -0.077), vec3(0.218, 0.467, 0.115), RED);
                if d.near {
                    block(s, vec3(0.0, 0.126, -0.135), vec3(0.084, 0.196, 0.049), VERMILION);
                }
            }
        });
        s.joint(at(0.329, 1.064, -0.354), rz(side * 0.454), |s| {
            block(s, O, vec3(0.532, 0.121, 0.23), BRASS);
            if d.near {
                block(s, vec3(0.0, 0.064, -0.064), vec3(0.464, 0.038, 0.154), GOLD);
            }
        });
        // The pauldrons hinge up like the baffles on a pipe organ.
        let lift = 0.464 * p.fury + 0.226 * raise;
        s.joint(at(0.49, 1.072, 0.0), rz(side * (lift - 0.166)), |s| {
            block(s, at(0.244, -0.042, 0.004), vec3(0.598, 0.417, 0.737), WINE);
            block(s, at(0.258, 0.067, -0.006), vec3(0.526, 0.296, 0.782), RED);
            block(s, at(0.259, 0.174, -0.001), vec3(0.548, 0.091, 0.827), BRASS);
            if !d.far {
                block(s, at(0.275, -0.14, 0.011), vec3(0.595, 0.068, 0.779), BRONZE);
                if d.near {
                    s.joint(at(0.246, 0.014, -0.39), rz(PI * 0.25), |s| {
                        block(s, O, vec3(0.149, 0.149, 0.082), GOLD);
                    });
                }
            }
            // Stagger the lengths so the outline stays broken in profile.
            for (x, z, h) in [(0.117, 0.142, 0.608), (0.345, 0.105, 0.383)] {
                if d.far && x > 0.25 { continue }
                let length = 0.164 + h * p.fury;
                s.joint(at(x, 0.173, z), rz(-side * (0.487 + 0.324 * p.fury)) * rx(0.237), |s| {
                    block(s, Vec3::Y * (length * 0.48), vec3(0.147, length, 0.176), BRONZE);
                    block(s, Vec3::Y * length, vec3(0.188, 0.094, 0.224), BRASS);
                    if !d.far {
                        if d.near {
                            glow(s, Vec3::Y * (0.514 * length), vec3(0.064, 0.683 * length, 0.187), blend(WINE, HEART, p.fury), 0.531 * p.fury);
                        }
                        glow(s, vec3(0.0, length + 0.048, 0.0), vec3(0.128, 0.029, 0.15), blend(IRON, HEART, p.fury), 0.793 * p.fury);
                    }
                });
            }
        });
        // Two separate tails of the stole stream out behind the waist.
        let swing = 0.164 * (p.age * 2.4 + side).sin() + 0.42 * p.pace + 0.623 * p.follow;
        s.joint(at(0.246, 1.151, 0.317), rz(side * 0.111) * rx(-0.175 - swing * 0.44), |s| {
            HORN.block(s, vec3(0.0, -0.485, 0.0), vec3(0.325, 1.005, 0.109), WINE);
            s.joint(vec3(0.0, -0.944, 0.0), rx(-swing), |s| {
                HORN.block(s, vec3(0.0, -0.367, 0.0), vec3(0.316, 0.827, 0.101), RED);
                if !d.far {
                    block(s, vec3(0.0, -0.677, 0.0), vec3(0.323, 0.082, 0.127), BRASS);
                    if d.near {
                        block(s, vec3(0.0, -0.357, 0.061), vec3(0.086, 0.419, 0.033), BRONZE);
                    }
                }
            });
        });
    }
}

fn helmet(s: &mut Stage, p: &Pose, d: Detail, raise: f32) {
    // A hollow visor and the square suspension loop of a second bell.
    block(s, vec3(0.0, 0.016, 0.0), vec3(0.552, 0.512, 0.534), WINE);
    block(s, vec3(0.0, 0.211, 0.0), vec3(0.488, 0.246, 0.491), RED);
    block(s, vec3(0.0, 0.119, -0.048), vec3(0.656, 0.083, 0.641), BRASS);
    block(s, vec3(0.0, -0.031, -0.231), vec3(0.454, 0.275, 0.192), IRON);
    glow(s, vec3(0.0, 0.003, -0.332), vec3(0.349, 0.066, 0.03), 0xFFA442, 0.64 + 0.42 * raise);
    block(s, vec3(0.0, -0.038, -0.355), vec3(0.056, 0.276, 0.064), BRASS);
    for side in [-1.0, 1.0] {
        s.joint(vec3(side * 0.248, 0.062, -0.123), rz(side * (0.117 + p.fury * 0.357)), |s| {
            block(s, vec3(0.0, -0.118, 0.0), vec3(0.12, 0.351, 0.389), RED);
            if !d.far {
                block(s, vec3(0.0, -0.238, 0.0), vec3(0.134, 0.064, 0.412), BRASS);
            }
        });
        if !d.far {
            block(s, vec3(0.102 * side, 0.395, 0.0), vec3(0.068, 0.183, 0.092), BRASS);
        }
    }
    if d.far {
        block(s, vec3(0.0, 0.383, 0.0), vec3(0.212, 0.16, 0.099), BRASS);
    } else {
        block(s, vec3(0.0, 0.489, 0.0), vec3(0.261, 0.081, 0.098), GOLD);
        if d.near {
            s.joint(vec3(0.0, 0.193, -0.248), rz(PI * 0.25), |s| {
                block(s, O, vec3(0.122, 0.122, 0.048), GOLD);
            });
        }
    }
}

fn arm(s: &mut Stage, shoulder: Vec3, elbow: Vec3, palm: Vec3, d: Detail) {
    ARMOUR.limb(s, shoulder, elbow, 0.286, 0.302, IRON);
    block(s, elbow, Vec3::splat(0.319), BRONZE);
    ARMOUR.limb(s, elbow, palm, 0.325, 0.323, RED);
    if !d.far {
        ARMOUR.limb(s, elbow.lerp(palm, 0.56), elbow.lerp(palm, 0.801), 0.358, 0.364, BRASS);
    }
    block(s, palm, vec3(0.335, 0.337, 0.357), IRON);
}

fn bell(s: &mut Stage, p: &Pose, d: Detail, raise: f32, arc: f32) {
    block(s, -Vec3::Y * 0.201, vec3(0.14, 0.391, 0.145), BRASS);
    block(s, -Vec3::Y * 0.369, vec3(0.426, 0.13, 0.389), BRONZE);
    block(s, -Vec3::Y * 0.573, vec3(0.56, 0.362, 0.543), BRASS);
    block(s, -Vec3::Y * 0.792, vec3(0.699, 0.332, 0.671), BRASS);
    block(s, -Vec3::Y * 0.964, vec3(0.86, 0.187, 0.824), BRONZE);
    glow(s, -Vec3::Y * 1.013, vec3(0.931, 0.098, 0.899), LIP, 0.041 + 0.431 * raise + 0.623 * p.follow);
    block(s, -Vec3::Y * 1.058, vec3(0.797, 0.043, 0.754), IRON);
    if !d.far {
        block(s, -Vec3::Y * 0.478, vec3(0.592, 0.068, 0.564), GOLD);
        block(s, -Vec3::Y * 0.692, vec3(0.723, 0.078, 0.704), BRONZE);
        glow(s, -Vec3::Y * 0.865, vec3(0.737, 0.081, 0.711), blend(GOLD, HEART, p.fury), 0.58 * p.fury);
        for a in [0.0, FRAC_PI_2] {
            s.joint(-Vec3::Y * 0.674, ry(a) * rz(PI * 0.25), |s| {
                block(s, O, vec3(0.213, 0.213, 0.752), WINE);
                if d.near {
                    block(s, O, vec3(0.109, 0.109, 0.799), GOLD);
                }
            });
        }
    }
    let ring = 0.249 * (p.age * 3.641).sin() - 0.539 * arc + 0.382 * (p.lunge - p.follow);
    s.joint(-Vec3::Y * 1.013, rx(ring), |s| {
        block(s, -Vec3::Y * 0.109, vec3(0.079, 0.232, 0.082), IRON);
        block(s, -Vec3::Y * 0.213, vec3(0.196, 0.187, 0.186), BRASS);
    });
}

fn hammer(s: &mut Stage, p: &Pose, d: Detail, raise: f32) {
    block(s, Vec3::Y * 0.302, vec3(0.132, 1.342, 0.136), BRONZE);
    block(s, -Vec3::Y * 0.383, vec3(0.218, 0.163, 0.211), BRASS);
    block(s, Vec3::Y * 0.942, vec3(0.501, 0.486, 0.597), IRON);
    block(s, Vec3::Y * 0.95, vec3(0.534, 0.521, 0.284), WINE);
    block(s, vec3(0.0, 0.941, 0.312), vec3(0.419, 0.418, 0.142), BRASS);
    block(s, vec3(0.0, 0.941, -0.301), vec3(0.613, 0.582, 0.121), BRONZE);
    ARMOUR.hot(s, vec3(0.0, 0.941, 0.045 - IMPACT_HEIGHT), vec3(0.565, 0.535, 0.09), STRIKER, 0.073 + 0.603 * raise + 0.32 * p.lunge);
    if !d.far {
        block(s, Vec3::Y * 0.571, vec3(0.186, 0.258, 0.19), BRASS);
        block(s, Vec3::Y * 0.932, vec3(0.558, 0.568, 0.113), BRASS);
        s.joint(Vec3::Y * 0.958, rx(PI * 0.25), |s| {
            block(s, O, vec3(0.605, 0.228, 0.228), IRON);
            glow(s, O, vec3(0.637, 0.137, 0.137), blend(GOLD, HEART, p.fury), 0.245 + 0.58 * raise);
        });
    }
}
