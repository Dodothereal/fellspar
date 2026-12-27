//! A winter coat with a blue saddle, a snow blaze and a ring before the white brush tip.
use super::{Gait, O, Pose, Skin, Stage, Vec3, bend, close, ease, limb, pulse, rgb, rx, ry, rz, sk, vec3};
use std::f32::consts::FRAC_PI_4;

struct Coat {
    guard: u32,
    saddle: u32,
    ink: u32,
    snow: u32,
    detail: bool,
    fine: bool,
}

pub(super) fn draw(s: &mut Stage, p: &Pose) {
    let (guard, saddle) = [(0xC6E3FF, 0x779BC9), (0xD5DAFF, 0x8B8DC0), (0xBCE7EF, 0x689DAE), (0xE2ECFF, 0x94ACD6)][(p.seed >> 6 & 3) as usize];
    let coat = Coat {
        guard: rgb(guard), saddle: rgb(saddle), ink: rgb(0x334362), snow: rgb(0xFFFAED),
        detail: close(s), fine: s.distance_squared() < 14.0 * 14.0,
    };
    let gait = Gait::new(p, 0.78, 0.52);
    let run = ease((p.pace - 0.44) * 1.65);
    let breath = (p.age * 2.85).sin();
    // Stop, prick one ear, then drop the shoulders to nose at the snow.
    let time = p.age.rem_euclid(9.6);
    let listen = p.attention + p.rest() * pulse(time - 0.65, 0.46, 1.26, 2.03);
    let low = p.rest() * pulse(time - 4.12, 0.74, 1.83, 2.64);
    let land = 4.0 * p.air * (1.0 - p.air);
    let height = 0.373 + 0.006 * breath + (0.019 + 0.019 * run) * gait.rise
        - 0.021 * run - 0.068 * low - 0.031 * p.recoil - 0.023 * land;
    let center = vec3(-0.014 * gait.sway, height, 0.029 * p.recoil - 0.022 * low);
    let pitch = 0.70 * p.pitch * p.air - 0.126 * low - 0.038 * run + 0.054 * p.recoil;
    let back = rx(pitch) * rz(gait.sway * 0.042);

    // At speed each rear paw lands with the opposite forepaw. Advance
    // only its return arc, leaving the planted part locked to world space.
    for side in [-1.0, 1.0] {
        for front in [true, false] {
            let socket = if front { vec3(0.109 * side, 0.0, -0.220) } else { vec3(0.115 * side, 0.014, 0.220) };
            let phase = if (side > 0.0) == front { 0.5 } else { 0.0 };
            // Drop the extra rear reach when backing up into the forefeet.
            let delay = if front { 0.0 } else { 0.064 * (1.0 + p.track.y.min(0.0)) };
            let step = gait.timed_foot(phase + delay, 0.083 + 0.046 * run, -delay * run);
            leg(s, p, &coat, center + back * socket, side, front, step);
        }
    }
    brush(s, p, &coat, &gait, center + back * vec3(0.0, 0.089, 0.341), low);
    s.joint(center, back, |s| {
        let fur = sk(Skin::Fluff);
        // High waist between the deeper rib cage and the rounded haunches.
        s.cube(vec3(0.0, 0.031, 0.029), vec3(0.249, 0.205, 0.417), fur, coat.guard);
        s.cube(vec3(0.0, 0.001, -0.162), vec3(0.31 + breath * 0.009, 0.276 + breath * 0.011, 0.281), fur, coat.guard);
        s.cube(vec3(0.0, 0.013, 0.213), vec3(0.312, 0.266, 0.237), fur, coat.guard);
        s.cube(vec3(0.0, 0.122, 0.018), vec3(0.18, 0.068, 0.502), sk(Skin::Pelt), coat.saddle);
        if coat.detail {
            s.cube(vec3(0.0, -0.102, -0.146), vec3(0.241, 0.094, 0.268), fur, coat.snow);
            for side in [-1.0, 1.0] {
                s.joint(vec3(side * 0.114, 0.113, -0.123), rx(0.29) * rz(-side * 0.33), |s| {
                    s.cube(O, vec3(0.091, 0.081, 0.19), sk(Skin::Pelt), coat.saddle);
                    if coat.fine {
                        s.cube(vec3(0.03 * side, -0.046, 0.008), vec3(0.067, 0.066, 0.092), sk(Skin::Pelt), coat.saddle);
                    }
                });
                s.joint(vec3(side * 0.123, 0.032, -0.262), rx(0.46) * ry(side * 0.29), |s| {
                    s.cube(O, vec3(0.093, 0.172, 0.146), fur, coat.snow);
                });
            }
        }

        let dip = -0.62 * low - 0.33 * run + 0.10 * listen + 0.11 * p.recoil - 0.032 * gait.rise;
        s.joint(vec3(0.0, 0.041, -0.231), rx(dip), |s| {
            s.cube(vec3(0.0, 0.036, -0.064), vec3(0.298, 0.221, 0.207), fur, coat.guard);
            s.joint(vec3(0.0, 0.009, -0.138), rx(-0.39), |s| {
                s.cube(O, vec3(0.233 + breath * 0.01, 0.224, 0.128), fur, coat.snow);
                if coat.detail {
                    s.cube(vec3(0.0, -0.087, -0.004), vec3(0.14, 0.113, 0.092), fur, coat.snow);
                }
            });
            let look = (p.age * 0.92).sin() * (0.047 + 0.19 * p.rest()) + 0.22 * listen;
            let nod = 0.025 * breath + 0.10 * listen + low * (-0.52 + 0.048 * (p.age * 13.0).sin())
                - 0.052 * gait.rise + 0.16 * p.recoil;
            let turn = rx(-dip - 0.72 * pitch) * ry(look) * rx(nod) * rz(-0.24 * listen);
            s.joint(vec3(0.0, 0.126, -0.137), turn, |s| head(s, p, &coat, run, listen));
        });
    });
}

fn leg(s: &mut Stage, p: &Pose, c: &Coat, hip: Vec3, side: f32, front: bool, (step, toe): (Vec3, f32)) {
    let tuck = if front { vec3(0.0, 0.093, -0.044) } else { vec3(0.0, 0.061, 0.043) };
    let mut paw = vec3(side * if front { 0.11 } else { 0.123 }, 0.05, if front { -0.258 } else { 0.258 })
        + step + p.air * (tuck + Vec3::Z * (0.41 * p.pitch));
    // Widen the stance through a sharp turn without shortening the
    // planted stride or pulling the paws through one another.
    paw.x += side * 0.14 * p.track.x * p.track.x * ease(p.pace * 3.0) * (1.0 - p.air);
    let fur = sk(Skin::Fluff);
    let sock = sk(Skin::Pelt);
    if front {
        let elbow = bend(hip, paw, 0.171);
        limb(s, hip, elbow, 0.100, 0.112, fur, c.guard);
        limb(s, elbow, paw, 0.06, 0.066, sock, c.ink);
    } else {
        // Digitigrade hind leg. The stifle leads and the heel sits high
        // behind the toes, folding up under the belly in flight.
        let heel = paw + vec3(0.0, 0.101 - 0.023 * p.air - 0.21 * step.y, 0.046 - 0.34 * step.z);
        let mut knee = bend(hip, heel, -0.151);
        knee.z = knee.z.min(0.243 + 0.18 * step.z);
        knee.y = knee.y.max(heel.y + 0.031);
        limb(s, hip, knee, 0.126, 0.155, fur, c.guard);
        limb(s, knee, heel, 0.078, 0.085, sock, c.saddle);
        limb(s, heel, paw, 0.057, 0.06, sock, c.ink);
    }
    s.joint(paw, rx(0.81 * toe - 0.32 * p.air), |s| {
        s.cube(vec3(0.0, -0.023, -0.016), vec3(0.082, 0.054, 0.095), sk(Skin::Plain), c.ink);
        if c.fine {
            s.cube(vec3(0.0, -0.03, -0.055), vec3(0.07, 0.035, 0.034), fur, c.snow);
        }
    });
}

fn brush(s: &mut Stage, p: &Pose, c: &Coat, gait: &Gait, mut root: Vec3, low: f32) {
    // Each section starts at the end of the last. The guard hairs overlap
    // the joint while the swish travels out into the lighter, upturned tip.
    let lift = ease(2.65 * p.pace + p.air);
    for (i, (length, width, droop, color)) in [
        (0.124, 0.110, 0.56, c.saddle), (0.135, 0.182, 0.49, c.guard),
        (0.141, 0.237, 0.26, c.guard), (0.108, 0.211, -0.04, c.ink),
        (0.107, 0.171, -0.38, c.snow), (0.080, 0.098, -0.64, c.snow),
    ].into_iter().enumerate() {
        let k = i as f32;
        let wave = (p.age * 2.16 - 0.44 * k).sin();
        let yaw = (0.18 + 0.085 * k) * wave * (1.0 - 0.61 * lift) - 0.14 * gait.drive;
        let pitch = droop * (1.0 - 0.82 * lift) - 0.23 * low - 0.14 * gait.rise
            + 0.063 * (p.age * 2.81 - k * 0.55).cos() - 0.11 * p.recoil;
        let turn = ry(yaw) * rx(pitch);
        s.joint(root, turn, |s| {
            s.cube(vec3(0.0, 0.0, length * 0.5), vec3(width, width * 0.96, length + 0.058), sk(Skin::Fluff), color);
            if c.detail && (i == 1 || i == 2) {
                s.cube(vec3(0.0, -width * 0.36, length * 0.57), vec3(width * 0.81, width * 0.36, length + 0.066), sk(Skin::Fluff), c.snow);
            }
        });
        root += turn * (Vec3::Z * length);
    }
}

fn head(s: &mut Stage, p: &Pose, c: &Coat, run: f32, listen: f32) {
    let fur = sk(Skin::Fluff);
    let flat = sk(Skin::Plain);
    let dark = rgb(0x1C2136);
    let blink = pulse(p.age.rem_euclid(3.83) - 2.36, 0.065, 0.101, 0.21).max(p.recoil);
    s.cube(O, vec3(0.319, 0.213, 0.246), fur, c.guard);
    s.cube(vec3(0.0, 0.068, 0.006), vec3(0.258, 0.117, 0.21), fur, c.saddle);
    s.cube(vec3(0.0, -0.067, -0.076), vec3(0.303, 0.096, 0.145), fur, c.snow);
    // A stepped muzzle with a short dark nose and a narrow blaze above it.
    s.cube(vec3(0.0, -0.045, -0.162), vec3(0.151, 0.102, 0.08), fur, c.snow);
    s.cube(vec3(0.0, -0.048, -0.21), vec3(0.121, 0.074, 0.071), fur, c.snow);
    s.cube(vec3(0.0, -0.024, -0.242), vec3(0.071, 0.043, 0.042), flat, dark);
    if c.detail {
        s.cube(vec3(0.0, 0.043, -0.119), vec3(0.038, 0.123, 0.025), fur, c.snow);
        s.joint(vec3(0.0, 0.067, -0.127), rz(FRAC_PI_4), |s| s.cube(O, vec3(0.05, 0.05, 0.02), fur, c.snow));
    }
    if c.fine {
        s.cube(vec3(0.0, -0.052, -0.243), vec3(0.013, 0.029, 0.016), flat, c.ink);
        s.cube(vec3(0.0, -0.091, -0.185), vec3(0.103, 0.032, 0.094), fur, c.snow);
    }
    for side in [-1.0, 1.0] {
        // The swept cheek tufts frame a dark eye stripe that wraps round
        // the temple so the gaze stays legible in profile.
        s.joint(vec3(0.14 * side, -0.05, -0.049), ry(side * 0.31) * rz(side * 0.28), |s| {
            s.cube(O, vec3(0.093, 0.087, 0.173), fur, c.snow);
            if c.detail {
                s.cube(vec3(0.005 * side, -0.037, 0.05), vec3(0.073, 0.066, 0.156), fur, c.snow);
            }
        });
        if c.fine {
            s.joint(vec3(0.027 * side, -0.061, -0.242), rz(side * 0.24), |s| {
                s.cube(O, vec3(0.058, 0.011, 0.016), flat, c.ink);
            });
        }
        s.joint(vec3(0.117 * side, 0.021, -0.109), ry(-side * 0.34), |s| {
            s.cube(O, vec3(0.116, 0.079, 0.068), sk(Skin::Pelt), c.saddle);
            let h = 0.069 - 0.059 * blink;
            s.cube(vec3(-0.009 * side, -0.003 - blink * 0.009, -0.035), vec3(0.058, h, 0.024), flat, dark);
            if c.detail && blink < 0.7 {
                s.cube(vec3(-0.009 * side, -0.021, -0.047), vec3(0.046, 0.016 * (1.0 - blink), 0.009), flat, rgb(0xF5A541));
                s.cube(vec3(-0.021 * side, 0.011 - 0.026 * blink, -0.048), Vec3::splat(0.018), flat, !0);
            }
            if c.fine {
                s.joint(vec3(-0.011 * side, 0.048, -0.023), rz(-side * (0.18 + listen * 0.17)), |s| {
                    s.cube(O, vec3(0.053, 0.018, 0.035), fur, c.snow);
                });
            }
        });
        let flick = pulse((p.age + side * 0.38).rem_euclid(3.17), 0.09, 0.11, 0.34);
        let fold = 0.12 + 0.45 * run + 0.53 * p.recoil + 0.29 * flick + 0.18 * side * listen;
        let ear = ry(-side * (0.22 + 0.48 * flick)) * rz(-side * (0.24 + 0.18 * flick)) * rx(fold);
        s.joint(vec3(side * 0.102, 0.086, 0.013), ear, |s| {
            s.cube(vec3(0.0, 0.042, 0.0), vec3(0.122, 0.122, 0.08), fur, c.guard);
            s.cube(vec3(0.0, 0.122, 0.0), vec3(0.084, 0.068, 0.066), sk(Skin::Pelt), c.ink);
            if c.detail {
                s.cube(vec3(0.0, 0.164, 0.0), vec3(0.043, 0.043, 0.047), sk(Skin::Pelt), c.ink);
                s.cube(vec3(0.0, 0.063, -0.038), vec3(0.074, 0.08, 0.018), flat, rgb(0xE49B98));
                if c.fine {
                    s.cube(vec3(0.0, 0.111, -0.033), vec3(0.042, 0.04, 0.016), flat, rgb(0xC67580));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec2};

    #[test]
    fn planted_diagonal_stays_put_as_the_trot_quickens() {
        let mut s = Stage::default();
        for track in [Vec2::Y, Vec2::NEG_Y, Vec2::X, Vec2::new(-0.6, -0.8)] {
            let mut anchors = [None; 2];
            for i in 0..=32 {
                let t = i as f32 / 32.0;
                let p = Pose { track, stride: 0.04 + 0.28 * t, pace: 0.44 + 0.86 * t, ..Default::default() };
                s.clear();
                draw(&mut s, &p);
                let mut planted = [false; 2];
                for a in &s.list {
                    let y = a.rows[1];
                    if y.w - 0.5 * y.truncate().abs().element_sum() > 1e-5 { continue }
                    let at = Vec2::new(a.rows[0].w, a.rows[2].w) - track * p.stride;
                    let rear = (a.rows[2].w > 0.0) as usize;
                    assert!(at.distance(*anchors[rear].get_or_insert(at)) < 1e-5);
                    planted[rear] = true;
                }
                assert_eq!(planted, [true; 2]);
            }
        }
    }

    #[test]
    fn listening_crouching_and_jumping_keep_the_same_ground_plane_at_distance() {
        let mut s = Stage::default();
        for distance in [0.0, 18.0, 32.0] {
            let root = Mat4::from_translation(Vec3::Z * distance);
            s.at = root;
            let mut standing = 0.0;
            for (age, air) in [(0.0, 0.0), (1.7, 0.0), (5.25, 0.0), (5.25, 1.0)] {
                s.clear();
                draw(&mut s, &Pose { age, air, ..Default::default() });
                assert_eq!(s.at, root);
                let mut top = 0.0_f32;
                let mut contacts = 0;
                for a in &s.list {
                    let y = a.rows[1];
                    let half = 0.5 * y.truncate().abs().element_sum();
                    assert!(y.w - half >= -1e-5);
                    if y.w - half < 1e-5 { contacts += 1 }
                    top = top.max(y.w + half);
                }
                assert_eq!(contacts, if air == 0.0 { 4 } else { 0 });
                if age == 0.0 {
                    assert!((0.78..0.84).contains(&top));
                    standing = top;
                } else if age == 5.25 && air == 0.0 {
                    assert!(top < standing - 0.12);
                }
            }
        }
    }
}
