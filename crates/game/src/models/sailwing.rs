//! Canopy soarer. The elbow folds aft while the wrist comes forward,
//! leaving the long, slotted primaries free to trail on the return stroke.
use super::{O, Pose, Quat, Skin, Stage, close, ease, pulse, rgb, rx, ry, rz, sk, vec3};

const INK: u32 = 0x20243E;
const SLATE: u32 = 0x354968;
const IVORY: u32 = 0xFFF0C9;
const GOLD: u32 = 0xFFBB47;

struct Flight {
    bank: f32,
    pitch: f32,
    stroke: f32,
    recovery: f32,
    tuck: f32,
    slow: f32,
}

impl Flight {
    fn new(p: &Pose) -> Self {
        let slow = 1.0 - ease(p.pace * 2.3);
        // Long, still sails punctuated by a few beats. Climbing and
        // braking need lift even during the quiet part of the cycle.
        let sail = ease(0.82 + 1.55 * (p.age * 1.13 - 1.28).sin());
        let power = 1.0 - sail * (1.0 - slow) * (1.0 - ease(p.pitch * 3.6)) * (1.0 - p.recoil);
        let rate = 10.8 + (p.seed & 15) as f32 * 0.065;
        let (up, rising) = (p.age * rate + p.stride * 0.37).sin_cos();
        let stroke = power * up;
        let recovery = power * rising;
        let tuck = power * (0.5 + 0.5 * rising).powi(2) + (1.0 - power) * ease(-p.pitch * 3.2) * 0.72;
        // Match the circling direction in Creature::roam. Track measures
        // ground motion, so a right turn lowers the +X wing.
        let orbit = if p.seed & 2 == 0 { 1.0 } else { -1.0 };
        let turn = orbit * (0.13 + 0.058 * (p.age * 0.94).sin()) + (4.7 * p.track.x).clamp(-0.45, 0.45);
        let bank = turn * (1.0 - slow) + p.recoil * 0.24;
        let pitch = p.pitch * 0.84 + 0.034 + slow * 0.16 - 0.036 * recovery + p.recoil * 0.15;
        Self { bank, pitch, stroke, recovery, tuck, slow }
    }
}

pub(super) fn draw(s: &mut Stage, p: &Pose) {
    let details = close(s);
    let far = s.distance_squared() > 64.0 * 64.0;
    let f = Flight::new(p);
    let (blue, copper) = [
        (0x329CAA, 0xF08742), (0x498CC3, 0xFFAB54), (0x48B8AD, 0xDE6039), (0x577DB5, 0xEA7848),
    ][(p.seed >> 6 & 3) as usize];
    let down = sk(Skin::Feather);
    let rise = 0.29 - f.stroke * 0.027 + (p.age * 2.1).sin() * 0.009;
    let body = rx(f.pitch) * rz(f.bank);
    s.joint(vec3(0.0, rise, 0.0), body, |s| {
        // Deep keel and a narrowing saddle, with feet drawn up into the down.
        s.cube(vec3(0.0, -0.024, -0.045), vec3(0.342, 0.272, 0.50), down, rgb(IVORY));
        s.cube(vec3(0.0, 0.081, -0.025), vec3(0.354, 0.151, 0.507), down, rgb(SLATE));
        s.cube(vec3(0.0, 0.009, 0.217), vec3(0.267, 0.211, 0.322), down, rgb(IVORY));
        s.cube(vec3(0.0, 0.014, -0.286), vec3(0.255, 0.252, 0.211), down, rgb(copper));
        if !far {
            s.cube(vec3(0.0, -0.121, -0.098), vec3(0.239, 0.135, 0.324), down, rgb(IVORY));
            s.cube(vec3(0.0, 0.086, 0.213), vec3(0.241, 0.096, 0.26), down, rgb(blue));
        }
        if details {
            for x in [-1.0, 1.0] {
                s.joint(vec3(0.075 * x, -0.106, 0.135), rx(0.055 + f.slow * 0.29), |s| {
                    s.cube(O, vec3(0.105, 0.121, 0.18), down, rgb(0xE2B37B));
                    s.cube(vec3(0.0, -0.028, 0.123), vec3(0.049, 0.05, 0.127), sk(Skin::Plain), rgb(GOLD));
                    s.cube(vec3(0.0, -0.021, 0.18), vec3(0.037, 0.047, 0.059), sk(Skin::Plain), rgb(INK));
                });
                s.joint(vec3(0.074 * x, -0.181, -0.184), ry(-x * 0.47), |s| {
                    s.cube(O, vec3(0.032, 0.026, 0.12), down, rgb(copper));
                });
                s.joint(vec3(0.119 * x, 0.145, 0.047), ry(-x * 0.31), |s| {
                    s.cube(O, vec3(0.05, 0.038, 0.31), down, rgb(blue));
                });
            }
        }
        head(s, p, &f, body, copper, details);
        tail(s, &f, copper, details, far);
        for x in [-1.0, 1.0] {
            let lift = 0.17 + 0.66 * f.stroke + x * 0.12 * f.bank;
            let turn = rx(0.066 - 0.14 * f.recovery) * rz(x * lift);
            s.joint(vec3(x * 0.13, 0.076, -0.102), turn, |s| {
                wing(s, &f, x, blue, copper, details, far);
            });
        }
    });
}

fn head(s: &mut Stage, p: &Pose, f: &Flight, body: Quat, copper: u32, details: bool) {
    // Fix on a point below, hold, then look ahead again. Cancel the
    // torso's roll at the neck, so the gaze stays level through a bank.
    let t = p.age % 6.7;
    let scan = pulse(t, 0.23, 1.18, 1.63) - pulse(t - 3.69, 0.15, 0.83, 1.19);
    let look = 0.46 * scan + 0.54 * f.bank;
    let nod = -0.076 - 0.33 * scan.abs() + 0.26 * p.pitch + 0.16 * p.recoil;
    let aim = ry(look) * rx(nod) * rz(0.12 * scan + 0.09 * f.bank);
    // Reach out of the collar before turning so the bill clears the
    // high shoulder, even with the body pitched up and the gaze down.
    let reach = 0.393 + 0.05 * scan.abs() + 0.07 * f.bank.abs() + 0.06 * f.pitch.abs() - 0.016 * p.recoil;
    let neck = vec3(0.0, 0.052 + 0.014 * f.stroke, -reach);
    let down = sk(Skin::Feather);
    let plain = sk(Skin::Plain);
    s.joint(neck, body.inverse() * aim, |s| {
        s.cube(vec3(0.0, -0.006, -0.057), vec3(0.263, 0.221, 0.236), down, rgb(IVORY));
        s.cube(vec3(0.0, 0.086, -0.048), vec3(0.268, 0.105, 0.248), down, rgb(INK));
        s.cube(vec3(0.0, -0.017, -0.219), vec3(0.115, 0.086, 0.122), plain, rgb(GOLD));
        if !details { return }
        // Cere, lower mandible and hooked dark tip.
        s.cube(vec3(0.0, -0.058, -0.209), vec3(0.092, 0.049, 0.116), plain, rgb(0xD97236));
        s.joint(vec3(0.0, -0.006, -0.266), rx(-0.77), |s| {
            s.cube(vec3(0.0, -0.012, -0.022), vec3(0.069, 0.056, 0.092), plain, rgb(INK));
        });
        s.joint(vec3(0.0, 0.12, -0.014), rx(-0.11 + 0.076 * f.recovery), |s| {
            s.cube(vec3(0.0, 0.0, 0.052), vec3(0.073, 0.051, 0.241), down, rgb(copper));
        });
        let open = 1.0 - 0.94 * pulse((p.age + 0.71) % 3.86, 0.049, 0.072, 0.148);
        for x in [-1.0, 1.0] {
            s.cube(vec3(x * 0.056, -0.001, -0.217), vec3(0.013, 0.017, 0.031), plain, rgb(0x7E422C));
            s.joint(vec3(x * 0.118, 0.027, -0.05), rx(-0.18), |s| {
                s.cube(O, vec3(0.05, 0.057, 0.22), down, rgb(INK));
                s.cube(vec3(0.0, 0.013, 0.111), vec3(0.039, 0.046, 0.118), down, rgb(copper));
            });
            // The mask wraps around the front corners. Sink each iris
            // into it so both eyes read in profile and head-on.
            s.joint(vec3(x * 0.116, 0.024, -0.151), ry(-x * 0.81), |s| {
                s.cube(O, vec3(0.112, 0.099, 0.061), down, rgb(INK));
                s.cube(vec3(0.0, 0.0, -0.03), vec3(0.068, 0.07 * open, 0.014), plain, rgb(GOLD));
                s.cube(vec3(-x * 0.005, 0.0, -0.036), vec3(0.043, 0.053 * open, 0.012), plain, rgb(0x120E21));
                s.cube(vec3(-x * 0.013, 0.014 * open, -0.042), vec3(0.016, 0.015 * open, 0.006), plain, !0);
                s.joint(vec3(0.0, 0.05, -0.023), rz(x * 0.18), |s| {
                    s.cube(O, vec3(0.127, 0.024, 0.028), down, rgb(IVORY));
                });
            });
        }
    });
    s.cube(vec3(0.0, 0.033, -(0.33 + reach) * 0.5), vec3(0.207, 0.187, reach - 0.28), down, rgb(IVORY));
}

fn tail(s: &mut Stage, f: &Flight, copper: u32, details: bool, far: bool) {
    let rudder = ry(-0.29 * f.bank) * rx(0.076 - f.pitch * 0.52 - f.stroke * 0.092 + f.slow * 0.26);
    let fan = 0.39 + 0.23 * f.bank.abs() + 0.16 * f.slow - 0.14 * f.tuck;
    let down = sk(Skin::Feather);
    let count = if details { 3 } else { 1 };
    s.joint(vec3(0.0, 0.025, 0.306), rudder, |s| {
        for i in -count..=count {
            let k = i as f32 / count as f32;
            let edge = k * k;
            let len = 0.453 + 0.119 * edge * edge;
            let width = if details { 0.112 - 0.02 * edge } else { 0.208 };
            s.joint(vec3(k * 0.061, -edge * 0.017, 0.0), ry(k * fan) * rx(0.053 * edge), |s| {
                s.cube(vec3(0.0, 0.0, len * 0.5), vec3(width, 0.034, len), down, rgb(INK));
                if !far {
                    s.cube(vec3(0.0, 0.0, len * 0.29), vec3(width + 0.004, 0.047, len * 0.59), down, rgb(copper));
                }
                if details {
                    s.cube(vec3(0.0, 0.0, len * 0.735), vec3(width - 0.003, 0.041, 0.047), down, rgb(IVORY));
                }
            });
        }
    });
}

fn wing(s: &mut Stage, f: &Flight, x: f32, blue: u32, copper: u32, details: bool, far: bool) {
    let down = sk(Skin::Feather);
    let arm = ry(-x * (0.16 + 0.60 * f.tuck));
    let forearm = ry(x * (0.32 + 0.5 * f.tuck));
    let elbow = arm * vec3(x * 0.28, 0.0, 0.0);
    let wrist = elbow + forearm * vec3(x * 0.36, 0.0, 0.0);
    s.joint(O, arm, |s| {
        s.cube(vec3(x * 0.131, 0.0, 0.012), vec3(0.357, 0.139, 0.285), down, rgb(copper));
    });
    s.joint(elbow, forearm, |s| {
        s.cube(vec3(x * 0.155, 0.0, 0.0), vec3(0.393, 0.102, 0.237), down, rgb(blue));
        if details {
            s.cube(vec3(x * 0.163, 0.0, -0.112), vec3(0.349, 0.082, 0.059), down, rgb(SLATE));
        }
    });
    // Secondaries slide over each other as the forearm closes. Their
    // roots stay on the two bones, their free ends trace a scalloped arc.
    let n = if details { 6 } else if far { 2 } else { 3 };
    let step = wrist.x / n as f32;
    for i in 0..n {
        let u = (i as f32 + 0.5) / n as f32;
        let at = wrist.x * u;
        let root = if at.abs() < elbow.x.abs() {
            elbow.z * (at / elbow.x)
        } else {
            wrist.z + (elbow.z - wrist.z) * ((wrist.x - at) / (wrist.x - elbow.x))
        };
        let end = 0.39 - 0.36 * (u - 0.56).powi(2);
        let width = step.abs() + 0.032;
        let y = 0.008 - u * 0.029;
        let plume = if i % 2 == 0 { SLATE } else { INK };
        s.cube(vec3(at, y, (root + end) * 0.5), vec3(width, 0.046, end - root), down, rgb(plume));
        if !far {
            let bar = 0.177 + 0.091 * (1.0 - u);
            s.cube(vec3(at, y, (root + bar) * 0.5), vec3(width + 0.004, 0.066, bar - root), down, rgb(blue));
            s.cube(vec3(at, y, bar), vec3(width - 0.003, 0.076, 0.049), down, rgb(IVORY));
        }
    }

    // On the upstroke the hand trails the rising elbow. Hold a shallow
    // gull bend on the glide and let the tips curl back under load.
    let flex = -0.23 - 0.51 * f.recovery + 0.086 * f.stroke + x * 0.14 * f.bank;
    let sweep = 0.08 + 0.67 * f.tuck;
    s.joint(wrist, rz(x * flex) * ry(-x * sweep) * rx(-0.23 * f.recovery), |s| {
        s.cube(vec3(x * 0.076, 0.0, 0.034), vec3(0.297, 0.116, 0.302), down, rgb(blue));
        // Long leading fingers, then shorter quills turning back toward
        // the trailing edge. Close the slots as the hand sweeps aft.
        let primaries = [
            (0.585, 0.005), (0.676, 0.15), (0.667, 0.315), (0.595, 0.49),
            (0.513, 0.69), (0.443, 0.92), (0.381, 1.17), (0.326, 1.43),
        ];
        for (i, (len, angle)) in primaries.into_iter().enumerate().step_by(if far { 2 } else { 1 }) {
            let k = i as f32;
            let len = len + if far { 0.042 } else { 0.0 };
            let angle = angle * (1.0 - 0.45 * f.tuck);
            let root = vec3(x * (0.152 - 0.023 * k), 0.012 - 0.004 * k, -0.047 + 0.028 * k);
            let curl = (0.13 - 0.16 * f.recovery) * (1.0 - k * 0.12);
            s.joint(root, ry(-x * angle) * rz(x * curl), |s| {
                let width = if far { 0.242 } else if details { 0.087 + 0.006 * k } else { 0.131 };
                s.cube(vec3(x * len * 0.5, 0.0, 0.0), vec3(len, 0.031, width), down, rgb(INK));
                let base = len * (0.61 + 0.017 * k);
                if details {
                    s.cube(vec3(x * base * 0.5, 0.0, 0.0), vec3(base, 0.045, 0.143), down, rgb(SLATE));
                }
                if !far {
                    s.cube(vec3(x * base * 0.62, 0.0, 0.0), vec3(0.079, 0.056, 0.141), down, rgb(IVORY));
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;

    #[test]
    fn glide_holds_between_beats_and_breaks_for_a_climb() {
        let mut p = Pose { pace: 0.9, ..Default::default() };
        let mut still = 0;
        let mut longest = 0;
        let mut tucked = false;
        let mut extended = false;
        for i in 0..360 {
            p.age = i as f32 / 60.0;
            p.stride = 4.68 * p.age;
            let f = Flight::new(&p);
            if f.stroke == 0.0 && f.recovery == 0.0 {
                still += 1;
                longest = longest.max(still);
                assert_eq!(f.tuck, 0.0);
                p.pitch = 0.4;
                let climb = Flight::new(&p);
                assert!(climb.stroke.hypot(climb.recovery) > 0.99);
                p.pitch = 0.0;
            } else {
                still = 0;
                tucked |= f.recovery > 0.9 && f.tuck > 0.85;
                extended |= f.recovery < -0.9 && f.tuck < 0.01;
            }
        }
        assert!(longest > 90 && tucked && extended);
    }

    #[test]
    fn distant_wings_keep_their_reach_through_the_stroke() {
        let mut s = Stage::default();
        for i in 0..120 {
            let age = i as f32 * 0.05;
            let p = Pose { age, pace: 0.9, stride: 4.68 * age, seed: 0x9E37, ..Default::default() };
            let mut span = None;
            let mut count = usize::MAX;
            for distance in [3.0, 40.0, 80.0] {
                let root = Mat4::from_translation(vec3(0.0, 0.0, -distance));
                s.clear();
                s.at = root;
                draw(&mut s, &p);
                assert_eq!(s.at, root);
                assert!(s.list.len() < count);
                count = s.list.len();
                let mut reach = [0.0f32; 2];
                for a in &s.list {
                    assert!(a.rows.iter().all(|r| r.is_finite()));
                    let x = a.rows[0];
                    let half = 0.5 * x.truncate().abs().element_sum();
                    reach[0] = reach[0].max(half - x.w);
                    reach[1] = reach[1].max(half + x.w);
                }
                let width = reach[0] + reach[1];
                assert!(width > 1.5 && (width - *span.get_or_insert(width)).abs() < 0.16, "{age} {distance} {width}");
            }
        }
    }
}
