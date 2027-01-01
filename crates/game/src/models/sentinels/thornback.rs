//! Thornback carries a hedge like a raised hackle. The heavy cheek
//! tusks swing with the skull while the briars hinge off the shoulders.
use super::*;

pub(super) const HOOF: u32 = 0x321D24;
const RUSSET: u32 = 0xAA4827;
const OCHRE: u32 = 0xF5A83C;
const BARK: u32 = 0x51272A;
const MOSS: u32 = 0x52632D;
const BONE: u32 = 0xFFF0BE;
pub(super) const SEED: u32 = 0xE2FF79;
pub(super) const SNOUT: u32 = 0xD97650;

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    let gait = Gait::new(p, 1.64, 0.57);
    let run = ease(p.pace);
    let breath = (p.age * 2.45).sin();
    let brace = windup(p);
    let root = p.rest() * (1.0 - brace) * pulse(p.age % 6.7 - 2.1, 0.49, 1.43, 2.09);
    let heave = 0.081 * gait.rise + 0.019 * breath - 0.11 * brace - 0.045 * p.lunge;
    let center = vec3(-0.049 * gait.sway, 1.01 + heave, 0.084 + 0.108 * brace - 0.124 * p.lunge + 0.064 * p.recoil);
    let pitch = 0.045 * gait.drive - 0.18 * brace - 0.068 * run - 0.064 * root + 0.13 * p.recoil + p.air * p.pitch * 0.6;
    let back = rz(0.072 * gait.sway) * rx(pitch);
    // Rake one forefoot backwards before charging. A planted diagonal
    // remains even if the warning starts on the last running step.
    let rake = brace * (1.0 - ease(p.pace * 3.0)) * (1.0 - p.air);
    let scrape = (p.age * 12.0).sin_cos();
    for (side, phase) in [(-1.0, 0.0), (1.0, 0.5)] {
        for fore in [true, false] {
            let z = if fore { -0.433 } else { 0.564 };
            let x = if fore { 0.492 } else { 0.424 };
            let advance = if fore { 0.0 } else { 0.105 * (1.0 - run) };
            let (mut step, toe) = gait.timed_foot(phase + if fore { 0.0 } else { 0.5 }, 0.156 + run * 0.094, advance);
            step.x = (step.x * side).max(-0.24) * side;
            if fore && side < 0.0 {
                step += vec3(0.03 * side, 0.132 * (0.5 + 0.5 * scrape.1), -0.215 * scrape.0) * rake;
            }
            let hip = center + back * vec3(x * side, -0.019, z - 0.084);
            let ankle = vec3((x + 0.044) * side, 0.146, z) + step
                + vec3(0.0, if fore { 0.205 } else { 0.144 }, p.pitch * 0.65 + z * 0.24) * p.air;
            let fold = if fore { 0.091 + step.y * 0.32 } else { -0.15 - step.y * 0.21 };
            let knee = hip.lerp(ankle, 0.53) + vec3(0.039 * side, 0.014, fold);
            HAIR.limb(s, hip, knee, if fore { 0.375 } else { 0.333 }, 0.40, RUSSET);
            HAIR.limb(s, knee, ankle, 0.219, 0.221, 0x743328);
            if !d.far {
                HAIR.block(s, knee, vec3(0.302, 0.218, 0.307), 0xCC692D);
            }
            s.joint(ankle, rx(0.66 * toe - 0.23 * p.air), |s| {
                if d.near {
                    block(s, vec3(0.0, 0.002, 0.008), vec3(0.249, 0.114, 0.246), 0x51272B);
                    for i in [-1.0, 1.0] {
                        s.joint(vec3(i * 0.083, -0.061, -0.047), ry(-i * 0.087), |s| {
                            block(s, O, vec3(0.133, 0.17, 0.344), HOOF);
                        });
                    }
                } else {
                    block(s, vec3(0.0, -0.051, -0.047), vec3(0.29, 0.19, 0.344), HOOF);
                }
            });
        }
    }
    s.joint(center, back, |s| {
        HAIR.block(s, vec3(0.0, 0.004, 0.038), vec3(1.218, 0.92, 1.313), 0x8B3824);
        HAIR.block(s, vec3(0.0, 0.067, -0.196), vec3(1.452, 1.091, 0.746), RUSSET);
        HAIR.block(s, vec3(0.0, 0.076, 0.509), vec3(1.129, 0.829, 0.702), 0xC75E25);
        if !d.far {
            HAIR.block(s, vec3(0.0, -0.357, 0.02), vec3(0.953, 0.302, 1.23), 0x61292A);
            // The hooked tail straightens behind a running boar.
            let flag = run.max(brace).max(p.lunge);
            for side in [-1.0, 1.0] {
                s.joint(vec3(0.38 * side, -0.02, 0.716), rz(-0.22 * side), |s| {
                    HAIR.block(s, O, vec3(0.392, 0.751, 0.324), 0xA94422);
                    if d.near {
                        block(s, vec3(0.0, 0.192, 0.16), vec3(0.316, 0.131, 0.068), 0xD97D2D);
                        block(s, vec3(0.0, 0.069, 0.157), vec3(0.189, 0.063, 0.048), OCHRE);
                    }
                });
            }
            s.joint(vec3(0.0, 0.25, 0.816), ry(0.34 + 0.33 * breath + gait.drive * 0.23) * rx(-0.68 + flag * 0.71), |s| {
                block(s, vec3(0.0, 0.0, 0.125), vec3(0.087, 0.088, 0.31), BARK);
                s.joint(vec3(0.0, 0.0, 0.26), ry(0.76 - flag * 0.58) * rx(1.88 - flag * 1.1), |s| {
                    block(s, vec3(0.0, 0.0, 0.075), vec3(0.14, 0.141, 0.211), 0x502332);
                    if d.near {
                        block(s, vec3(0.0, -0.03, 0.201), vec3(0.084, 0.087, 0.106), OCHRE);
                    }
                });
            });
        }
        briars(s, p, d, brace, gait.drive);
    });

    // A ground-relative skull leaves room for the jaw even with the
    // forequarters compressed. The release scoops up under the target.
    let sniff = root * (p.age * 10.1).sin();
    let dip = (0.355 * brace + 0.336 * root + 0.076 * run).min(0.419);
    let toss = 0.227 * p.lunge + 0.119 * p.follow + 0.224 * p.recoil;
    let nod = -0.084 - dip + toss + 0.045 * breath + 0.055 * sniff - 0.053 * gait.rise;
    let look = 0.144 * root * (p.age * 3.4).sin() + 0.176 * p.recoil - 0.05 * gait.sway;
    let skull = center + vec3(0.0, 0.051 - 0.45 * dip + 0.13 * toss, -0.481 + 0.141 * dip - 0.173 * p.lunge);
    s.joint(skull, ry(look) * rz(0.038 * gait.sway) * rx(nod), |s| head(s, p, d, brace, breath));
}

fn briars(s: &mut Stage, p: &Pose, d: Detail, brace: f32, drive: f32) {
    let flare = 0.63 * p.fury + 0.42 * brace;
    let tip = blend(0xF4C14B, 0xFF5729, p.fury);
    let leaf = blend(0xA8BE36, 0xFDA22D, p.fury);
    // Overlapping mantles step down towards the rump. The ridge springs
    // upright first, then the outer barbs roll out to expose the red bark.
    for (i, (z, y, w)) in [(-0.406, 0.576, 1.305), (0.009, 0.526, 1.253), (0.423, 0.446, 1.096)].into_iter().enumerate() {
        let h = 0.392 - 0.065 * i as f32 + 0.202 * flare;
        s.joint(vec3(0.0, y, z), rx(0.17), |s| {
            HAIR.block(s, O, vec3(w, 0.206, 0.511), [MOSS, 0x74822D, 0x626925][i]);
        });
        s.joint(vec3(0.0, y + 0.035, z), rx(0.72 - flare * 0.68 + 0.07 * drive), |s| {
            block(s, Vec3::Y * (h * 0.34), vec3(0.224, h * 0.88, 0.246), BARK);
            s.joint(Vec3::Y * (h * 0.69), rx(0.414), |s| {
                glow(s, Vec3::Y * (h * 0.154), vec3(0.121, h * 0.44, 0.129), tip, 0.54 * p.fury);
                if d.near {
                    glow(s, vec3(0.0, h * 0.439, 0.032), vec3(0.064, h * 0.216, 0.074), tip, 0.46 * p.fury);
                }
            });
        });
    }
    for side in [-1.0, 1.0] {
        let at = |x, y, z| vec3(x * side, y, z);
        for (i, (x, y, z, size)) in [(0.577, 0.428, -0.356, 1.0), (0.555, 0.377, 0.046, 0.86), (0.488, 0.288, 0.44, 0.78)].into_iter().enumerate() {
            if d.far && i == 1 { continue }
            let spread = 0.48 + 0.24 * i as f32 + 0.52 * flare;
            s.joint(at(x, y, z), rz(-side * spread) * rx(0.54 - 0.42 * flare), |s| {
                let h = size * (0.493 + 0.203 * flare);
                block(s, Vec3::Y * (h * 0.224), vec3(0.249, h * 0.86, 0.268), BARK);
                s.joint(Vec3::Y * (h * 0.58), rx(0.357) * rz(side * 0.317), |s| {
                    glow(s, Vec3::Y * (h * 0.199), vec3(0.135, h * 0.461, 0.148), tip, p.fury * 0.54);
                    if d.near {
                        glow(s, at(-0.03, h * 0.495, 0.036), vec3(0.062, h * 0.212, 0.075), tip, p.fury * 0.41);
                    }
                });
                if d.near {
                    s.joint(Vec3::Y * (h * 0.396), rx(-1.044), |s| {
                        block(s, Vec3::Y * 0.119, vec3(0.086, 0.288, 0.124), leaf);
                    });
                }
            });
        }
        // A winding vine binds the projecting spines to a scalloped
        // shoulder guard. Let the armoured edge lift in the second phase.
        s.joint(at(0.633, 0.49, -0.277), rz(side * (0.308 + 0.44 * flare)) * rx(-0.33), |s| {
            HAIR.block(s, vec3(0.0, -0.255, 0.0), vec3(0.246, 0.657, 0.655), MOSS);
            if !d.far {
                block(s, at(0.076, -0.111, 0.0), vec3(0.165, 0.263, 0.696), 0x87992F);
                block(s, at(0.035, -0.522, -0.028), vec3(0.194, 0.192, 0.49), BARK);
                s.joint(at(0.144, -0.289, 0.0), rx(0.872), |s| {
                    block(s, O, vec3(0.11, 0.827, 0.115), 0x622E24);
                    if d.near {
                        for i in [-1.0, 1.0] {
                            s.joint(at(0.02, 0.21 * i, 0.0), rz(-side * 1.03), |s| {
                                block(s, Vec3::Y * 0.09, vec3(0.073, 0.226, 0.087), OCHRE);
                            });
                        }
                        block(s, at(0.063, 0.042, -0.047), Vec3::splat(0.125), 0xDF3926);
                        block(s, at(0.061, -0.076, 0.049), Vec3::splat(0.096), 0xFF7740);
                    }
                });
            }
        });
        if d.near {
            for (z, h) in [(0.179, 0.282), (0.381, 0.224), (0.579, 0.176)] {
                s.joint(at(0.599, 0.118, z), rx(0.487), |s| {
                    HAIR.block(s, O, vec3(0.069, h, 0.089), OCHRE);
                });
            }
        }
    }
}

fn head(s: &mut Stage, p: &Pose, d: Detail, brace: f32, breath: f32) {
    HAIR.block(s, O, vec3(1.034, 0.825, 0.641), 0xB84C20);
    HAIR.block(s, vec3(0.0, 0.255, -0.053), vec3(0.924, 0.422, 0.626), OCHRE);
    HAIR.block(s, vec3(0.0, -0.095, -0.37), vec3(0.563, 0.38, 0.469), 0xD7762D);
    let jaw = 0.064 + 0.191 * p.lunge + 0.062 * brace + 0.037 * breath;
    s.joint(vec3(0.0, -0.236, -0.115), rx(-jaw), |s| {
        block(s, vec3(0.0, -0.05, -0.249), vec3(0.535, 0.208, 0.484), BARK);
        if !d.far {
            HAIR.block(s, vec3(0.0, -0.125, -0.266), vec3(0.479, 0.151, 0.492), 0xF8AB51);
        }
    });
    block(s, vec3(0.0, -0.114, -0.612), vec3(0.564, 0.31, 0.193), 0x632730);
    block(s, vec3(0.0, -0.08, -0.683), vec3(0.526, 0.259, 0.13), SNOUT);
    for side in [-1.0, 1.0] {
        let at = |x, y, z| vec3(x * side, y, z);
        block(s, at(0.126, -0.089, -0.749), vec3(0.099, 0.151 - 0.041 * brace, 0.029), HOOF);
        s.joint(at(0.423, 0.101, -0.32), ry(-side * 0.339) * rz(side * 0.287), |s| {
            block(s, O, vec3(0.316, 0.202, 0.151), 0x4C2123);
            glow(s, vec3(0.0, 0.001, -0.071), vec3(0.161, 0.081, 0.052), 0xFFB32E, 0.69 + 0.31 * brace);
            if !d.far {
                block(s, vec3(0.0, 0.129, -0.029), vec3(0.405, 0.128, 0.181), BARK);
                if d.near {
                    block(s, at(0.005, -0.003, -0.102), vec3(0.032, 0.065, 0.014), HOOF);
                }
            }
        });
        s.joint(at(0.463, -0.138, -0.192), rz(side * 0.253), |s| {
            HAIR.block(s, O, vec3(0.303, 0.383, 0.336), 0xE17B2C);
            if !d.far {
                HAIR.block(s, vec3(0.0, -0.2, 0.041), vec3(0.222, 0.234, 0.249), 0x813725);
            }
        });
        let flick = pulse((p.age + side + 1.0) % 4.7 - 0.6, 0.132, 0.163, 0.377);
        let fold = 0.257 + 0.484 * brace + 0.288 * p.lunge + 0.298 * flick;
        s.joint(at(0.433, 0.389, -0.163), ry(-side * fold) * rz(-side * (0.597 + 0.824 * brace)), |s| {
            block(s, Vec3::Y * 0.168, vec3(0.282, 0.425, 0.15), BARK);
            if !d.far {
                block(s, vec3(0.0, 0.18, -0.066), vec3(0.161, 0.267, 0.059), 0xED7951);
                block(s, vec3(0.0, 0.405, 0.014), vec3(0.158, 0.127, 0.105), BARK);
            }
        });
        // Three square cuts make a continuous, upturned ivory hook.
        s.joint(at(0.308, -0.236, -0.44), ry(side * 0.198) * rz(-side * 1.412), |s| {
            block(s, Vec3::Y * 0.166, vec3(0.212, 0.403, 0.238), 0xD99851);
            s.joint(Vec3::Y * 0.327, rz(side * 0.707) * rx(-0.343), |s| {
                block(s, Vec3::Y * 0.122, vec3(0.174, 0.354, 0.183), 0xF8CD85);
                s.joint(Vec3::Y * 0.268, rz(side * 0.821), |s| {
                    block(s, Vec3::Y * 0.132, vec3(0.112, 0.327, 0.127), BONE);
                    if d.near {
                        block(s, at(-0.031, 0.347, 0.0), vec3(0.069, 0.145, 0.073), BONE);
                    }
                });
            });
        });
    }
    // A luminous seed lodged between the brows. Two husk leaves part
    // as the charge builds, exposing the whole seed from the front.
    s.joint(vec3(0.0, 0.329, -0.385), rz(PI * 0.25), |s| {
        block(s, O, vec3(0.363, 0.363, 0.155), 0x382323);
        block(s, vec3(0.0, 0.0, -0.067), vec3(0.288, 0.288, 0.086), MOSS);
        glow(s, vec3(0.0, 0.0, -0.115), vec3(0.206, 0.206, 0.079), SEED, 0.74 + 0.1 * breath + 0.35 * brace);
    });
    if !d.far {
        for side in [-1.0, 1.0] {
            s.joint(vec3(side * 0.082, 0.162, -0.485), rz(-side * (0.488 + 0.613 * brace + 0.296 * p.fury)), |s| {
                block(s, Vec3::Y * 0.14, vec3(0.093, 0.314, 0.086), 0x98B52D);
            });
        }
    }
}
