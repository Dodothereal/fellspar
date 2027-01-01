//! Glasswing. A four-legged orchid mantis with paired folding sickles.
//! The dark seams of the wings frame solid panes on both faces.
use super::*;

const INK: u32 = 0x251A40;
const PLUM: u32 = 0x762653;
const PETAL: u32 = 0xFFD8E1;
const ROSE: u32 = 0xD76082;
const LAGOON: u32 = 0x326573;
const JADE: u32 = 0x57CAB2;
pub(super) const ICE: u32 = 0xBFFFF1;
pub(super) const POLLEN: u32 = 0xFFDE56;
pub(super) const CLAW: u32 = 0x70418C;

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    let gait = Gait::new(p, 1.24, 0.55);
    let wave = (p.age * 3.26).sin();
    let open = windup(p);
    let bank = p.track.x * (0.214 * p.air + 0.09 * p.pace);
    let land = 4.0 * p.air * (1.0 - p.air);
    let y = 0.934 + 0.032 * wave + 0.084 * gait.rise - 0.145 * open - 0.086 * land;
    let hip = vec3(-0.078 * gait.sway, y, 0.064 + 0.137 * open - 0.128 * p.lunge);
    let roll = 0.103 * gait.sway + bank - 0.172 * p.recoil;
    let pitch = -0.162 + 0.153 * open - 0.276 * p.lunge + p.pitch * p.air * 0.51 + 0.191 * p.recoil;
    let turn = rz(roll) * ry(-0.122 * gait.drive) * rx(pitch);

    // High knees spring out to the sides. On a leap the leading pair
    // reaches for the landing and the trailing pair folds under the tail.
    for (side, phase) in [(-1.0, 0.0), (1.0, 0.5)] {
        for fore in [true, false] {
            let z = if fore { -0.431 } else { 0.548 };
            let step = gait.step(phase + if fore { 0.0 } else { 0.5 }, if fore { 0.287 } else { 0.212 });
            let tuck = vec3(0.13 * p.track.x - 0.108 * side, 0.237 + 0.093 * side * p.track.x, 0.42 * p.pitch - 0.247 * z);
            let foot = vec3(side * if fore { 0.506 } else { 0.824 }, 0.045, z) + step + tuck * p.air;
            let root = hip + turn * vec3(0.174 * side, 0.025, 0.387 * z);
            let spread = if fore { 0.731 } else { 0.942 };
            let knee = vec3(side * (spread + 0.158 * open), y + 0.091 + 0.142 * z + 0.071 * side * gait.drive, 0.791 * z + hip.z)
                + step * 0.568 + tuck * (p.air * 0.64);
            let heel = knee.lerp(foot, 0.783) + vec3(0.147 * side, 0.0, 0.154);
            HORN.limb(s, knee, root, 0.123, 0.153, if fore { ROSE } else { LAGOON });
            HORN.limb(s, knee, heel, 0.091, 0.087, if fore { 0x693365 } else { 0x3D407D });
            HORN.limb(s, heel, foot, 0.059, 0.06, LAGOON);
            block(s, foot, vec3(0.117, 0.09, 0.21), CLAW);
            if !d.far {
                block(s, heel, vec3(0.114, 0.123, 0.118), if fore { ROSE } else { JADE });
                s.joint(knee, rz(side * 0.547) * rx(0.683), |s| {
                    block(s, O, vec3(0.163, 0.262, 0.162), if fore { PETAL } else { JADE });
                    if d.near {
                        block(s, vec3(0.0, 0.173, 0.016), vec3(0.083, 0.135, 0.077), if fore { ROSE } else { ICE });
                    }
                });
            }
        }
    }

    s.joint(hip, turn, |s| {
        // The narrow wasp waist leads into an upswept, banded abdomen.
        block(s, O, vec3(0.465, 0.317, 0.522), INK);
        s.joint(vec3(0.0, 0.0, 0.187), rx(-0.112 - 0.108 * wave + 0.387 * p.lunge + 0.338 * p.air), |s| {
            block(s, vec3(0.0, 0.0, 0.268), vec3(0.515, 0.411, 0.539), LAGOON);
            block(s, vec3(0.0, 0.021, 0.564), vec3(0.35, 0.281, 0.239), ROSE);
            if !d.far {
                block(s, vec3(0.0, 0.006, 0.177), vec3(0.537, 0.436, 0.079), JADE);
                block(s, vec3(0.0, 0.016, 0.399), vec3(0.531, 0.421, 0.069), PETAL);
                block(s, vec3(0.0, 0.024, 0.727), vec3(0.143, 0.148, 0.189), PLUM);
            }
        });
        block(s, vec3(0.0, 0.274, 0.0), vec3(0.221, 0.458, 0.272), LAGOON);
        block(s, vec3(0.0, 0.584, 0.0), vec3(0.508, 0.481, 0.405), INK);
        block(s, vec3(0.0, 0.858, 0.017), vec3(0.237, 0.374, 0.236), ROSE);
        if !d.far {
            block(s, vec3(0.0, 0.237, -0.02), vec3(0.257, 0.089, 0.263), JADE);
            block(s, vec3(0.0, 0.631, 0.212), vec3(0.269, 0.382, 0.071), PLUM);
        }
        // Petals peel away from the luminous pollen sac on release.
        let pulse = 0.81 + 0.103 * wave + 0.21 * open;
        block(s, vec3(0.0, 0.58, -0.211), vec3(0.261, 0.459, 0.142), 0xCD4B3B);
        glow(s, vec3(0.0, 0.59, -0.268), vec3(0.192, 0.35, 0.122), POLLEN, pulse);
        if d.near {
            glow(s, vec3(0.0, 0.628, -0.327), vec3(0.074, 0.189, 0.044), 0xFFF9BD, pulse);
        }
        for side in [-1.0, 1.0] {
            let split = 0.341 + 0.298 * open + 0.264 * p.fury;
            s.joint(vec3(side * 0.095, 0.365, -0.221), rz(-side * split) * rx(0.157), |s| {
                block(s, Vec3::Y * 0.22, vec3(0.124, 0.499, 0.162), PETAL);
                if !d.far {
                    block(s, vec3(side * 0.029, 0.464, 0.008), vec3(0.084, 0.189, 0.129), ROSE);
                }
            });
            // Fold the low lobe up into the bank during a sideways leap.
            let lift = 0.82 * (-side * roll).max(0.0) + 0.58 * pitch.max(0.0);
            wings(s, p, d, side, open, lift);
            sickle(s, p, d, side, open, gait.drive);
        }
        // A mantis looks first. Counter the bank while the thorax tilts.
        let scan = p.rest() * (1.0 - open) * (p.age * 1.43).sin();
        let cock = 0.255 * scan - 0.529 * roll + 0.106 * p.follow;
        let nod = -pitch * 0.71 - 0.099 + 0.071 * wave - 0.204 * open;
        s.joint(vec3(0.0, 1.16, -0.081), rz(cock) * ry(0.37 * scan) * rx(nod), |s| face(s, p, d, open));
    });
}

fn wings(s: &mut Stage, p: &Pose, d: Detail, side: f32, open: f32, lift: f32) {
    // Separate strokes at a common hinge. Fold back edge-on through
    // the volley, then let the short lower lobes catch up.
    let beat = (p.age * 4.93 + side * 0.083).sin();
    let flutter = (p.age * 24.0).sin() * p.air;
    let sweep = 0.733 + 0.139 * beat + 0.195 * flutter - 0.451 * open - 0.292 * p.fury + 0.76 * p.lunge;
    let spread = 0.954 + 0.07 * beat + 0.158 * open - 0.228 * p.fury - 0.137 * p.air;
    let flare = 0.103 + 0.26 * open + 0.121 * p.fury;
    let upper = ry(-side * sweep) * rz(-side * spread);
    s.joint(vec3(side * 0.167, 0.737, 0.134), upper, |s| {
        let scale = 1.0 + 0.116 * p.fury;
        let y = |v| Vec3::Y * (v * scale);
        // Dark leading, coloured panes and a white reflected slash. Each
        // inset protrudes through both sides, including the rear view.
        block(s, y(0.661), vec3(0.304, 1.343 * scale, 0.091), INK);
        block(s, y(0.91), vec3(0.513, 0.579 * scale, 0.096), INK);
        glow(s, y(0.291), vec3(0.208, 0.487 * scale, 0.11), 0x7262CE, flare);
        glow(s, y(0.736), vec3(0.424, 0.264 * scale, 0.113), 0x159FB2, flare);
        glow(s, y(1.043), vec3(0.42, 0.264 * scale, 0.118), JADE, flare);
        glow(s, y(1.319), vec3(0.214, 0.231 * scale, 0.108), ICE, flare);
        if !d.far {
            s.joint(y(0.9), rz(PI * 0.25), |s| {
                block(s, O, vec3(0.261, 0.261, 0.135), INK);
                glow(s, O, vec3(0.187, 0.187, 0.151), ROSE, flare);
                if d.near {
                    glow(s, O, vec3(0.082, 0.082, 0.17), PETAL, 0.43 + flare);
                }
            });
            block(s, y(1.486), vec3(0.105, 0.148 * scale, 0.075), LAGOON);
            if d.near {
                let glint = 0.37 + 0.26 * beat + 0.32 * open;
                s.joint(y(1.102) + Vec3::X * (side * 0.14), rz(-side * 0.442), |s| {
                    glow(s, O, vec3(0.051, 0.217, 0.147), ICE, glint);
                });
                block(s, y(0.344) - Vec3::X * (side * 0.052), vec3(0.049, 0.332, 0.132), 0xB8B8FF);
            }
        }
        // A second needle swings clear of each leading edge in fury.
        let split = 0.091 + 0.305 * p.fury;
        s.joint(y(0.27) + vec3(-side * 0.117, 0.0, 0.081), rz(side * split), |s| {
            let length = 0.576 + 0.561 * p.fury;
            block(s, Vec3::Y * (length * 0.48), vec3(0.089, length, 0.086), PLUM);
            glow(s, Vec3::Y * length, vec3(0.073, 0.216, 0.076), ROSE, flare);
        });
    });
    let lower = ry(-side * (sweep * 0.76 + 0.161 + 0.324 * p.follow)) * rz(-side * (1.846 + 0.22 * open + 0.182 * p.fury - lift));
    s.joint(vec3(side * 0.177, 0.564, 0.164), lower, |s| {
        block(s, Vec3::Y * 0.48, vec3(0.314, 1.013, 0.084), INK);
        glow(s, Vec3::Y * 0.324, vec3(0.232, 0.483, 0.11), 0xB43687, flare);
        glow(s, Vec3::Y * 0.782, vec3(0.239, 0.336, 0.116), ROSE, flare);
        s.joint(Vec3::Y * 0.952, rz(-side * 0.357), |s| {
            glow(s, Vec3::Y * 0.122, vec3(0.134, 0.311, 0.081), PETAL, flare);
            if !d.far {
                block(s, Vec3::Y * 0.317, vec3(0.079, 0.167, 0.067), PLUM);
            }
        });
        if d.near {
            s.joint(Vec3::Y * 0.614, rz(PI * 0.25), |s| {
                block(s, O, vec3(0.176, 0.176, 0.136), PLUM);
                glow(s, O, vec3(0.105, 0.105, 0.149), JADE, flare);
            });
        }
    });
}

fn sickle(s: &mut Stage, p: &Pose, d: Detail, side: f32, open: f32, drive: f32) {
    let at = |x, y, z| vec3(side * x, y, z);
    let sweep = 0.079 * drive * side + 0.043 * (p.age * 3.2 + side).sin();
    let snap = p.lunge;
    let shoulder = at(0.23, 0.694, -0.074);
    let elbow = at(0.535 + 0.163 * open, 0.249 + 0.269 * snap + sweep, -0.194 - 0.307 * snap);
    let wrist = at(0.914 + 0.076 * open - 0.438 * snap, 0.472 + 0.321 * open + 0.248 * snap + sweep, -0.556 - 0.427 * snap + 0.14 * open);
    HORN.limb(s, shoulder, elbow, 0.131, 0.144, LAGOON);
    HORN.limb(s, wrist, elbow, 0.153, 0.166, PLUM);
    block(s, elbow, Vec3::splat(0.176), JADE);
    if !d.far {
        block(s, shoulder, Vec3::splat(0.216), PLUM);
        block(s, wrist, Vec3::splat(0.196), INK);
    }
    // A thick pink back, turquoise cutting edge and hooked pearl point.
    // The wrists open apart, then the tips cross at the end of the cast.
    let spread = 0.352 + 0.729 * open - 0.58 * snap + 0.31 * p.recoil + sweep;
    let reach = -0.302 - 0.967 * snap - 0.215 * p.follow + 0.296 * open;
    let charge = 0.17 + 0.516 * open + 0.28 * snap;
    s.joint(wrist, rz(-side * spread) * rx(reach), |s| {
        block(s, vec3(0.0, 0.275, 0.0), vec3(0.213, 0.601, 0.151), ROSE);
        glow(s, at(0.101, 0.297, -0.027), vec3(0.063, 0.531, 0.145), PETAL, charge);
        glow(s, at(-0.109, 0.333, -0.009), vec3(0.078, 0.438, 0.166), JADE, charge);
        if d.near {
            for y in [0.18, 0.358] {
                s.joint(at(-0.129, y, 0.0), rz(side * 1.029), |s| {
                    block(s, Vec3::Y * 0.049, vec3(0.076, 0.168, 0.095), ICE);
                });
            }
        }
        let hook = 0.581 + 0.2 * p.follow;
        s.joint(Vec3::Y * 0.525, rz(side * hook), |s| {
            block(s, Vec3::Y * 0.127, vec3(0.174, 0.347, 0.137), ROSE);
            if !d.far {
                glow(s, at(-0.071, 0.149, 0.0), vec3(0.099, 0.293, 0.157), JADE, charge);
            }
            s.joint(Vec3::Y * 0.266, rz(side * 0.664), |s| {
                glow(s, Vec3::Y * 0.13, vec3(0.105, 0.316, 0.115), ICE, charge);
                if d.near {
                    glow(s, at(-0.028, 0.326, 0.0), vec3(0.054, 0.128, 0.062), ICE, charge);
                }
            });
        });
    });
}

fn face(s: &mut Stage, p: &Pose, d: Detail, open: f32) {
    block(s, O, vec3(0.543, 0.341, 0.408), PLUM);
    block(s, vec3(0.0, -0.026, -0.154), vec3(0.372, 0.351, 0.208), PETAL);
    block(s, vec3(0.0, -0.159, -0.162), vec3(0.219, 0.179, 0.251), 0xD94275);
    if !d.far {
        s.joint(vec3(0.0, 0.123, -0.26), rz(PI * 0.25), |s| {
            block(s, O, vec3(0.123, 0.123, 0.044), ROSE);
        });
    }
    for side in [-1.0, 1.0] {
        let at = |x, y, z| vec3(x * side, y, z);
        let fan = 0.877 + 0.265 * open - 0.37 * p.fury;
        s.joint(at(0.224, 0.048, 0.022), rz(-side * fan) * rx(0.39), |s| {
            block(s, Vec3::Y * 0.134, vec3(0.216, 0.362, 0.153), ROSE);
            if !d.far {
                block(s, vec3(0.0, 0.26, -0.031), vec3(0.135, 0.29, 0.137), PETAL);
            }
        });
        s.joint(at(0.245, 0.038, -0.156), ry(-side * 0.38) * rz(side * 0.49), |s| {
            block(s, O, vec3(0.303, 0.254, 0.233), INK);
            glow(s, vec3(0.0, 0.004, -0.052), vec3(0.269, 0.181, 0.214), JADE, 0.36 + 0.27 * open);
            if !d.far {
                block(s, at(-0.047, -0.009, -0.157), vec3(0.062, 0.141, 0.032), INK);
                if d.near {
                    glow(s, at(-0.012, 0.041, -0.177), vec3(0.047, 0.039, 0.015), ICE, 0.73);
                }
            }
        });
        if d.near {
            s.joint(at(0.111, -0.143, -0.266), rz(-side * (0.28 + 0.27 * open)), |s| {
                block(s, -Vec3::Y * 0.062, vec3(0.061, 0.154, 0.076), INK);
            });
        }
        let quiver = 0.105 * (p.age * 5.1 + side).sin();
        s.joint(at(0.086, 0.114, -0.009), rz(-side * (0.392 + 0.321 * open + quiver)) * rx(0.25 + 0.56 * p.lunge), |s| {
            block(s, Vec3::Y * 0.192, vec3(0.044, 0.409, 0.048), INK);
            s.joint(Vec3::Y * 0.373, rz(-side * (0.667 - quiver)) * rx(-0.456), |s| {
                if !d.far {
                    block(s, Vec3::Y * 0.091, vec3(0.039, 0.217, 0.04), PLUM);
                }
                glow(s, Vec3::Y * if d.far { 0.02 } else { 0.21 }, Vec3::splat(0.089), 0xFFA8A5, 0.56 + 0.38 * open);
            });
        });
    }
}
