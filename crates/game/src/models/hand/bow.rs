//! A bent stave with swept tips. The string and arrow meet at the same nock.
use super::{PX, Skin, Stage, ease, part, rgb, rz, sk};
use crate::paint::items::{BRASS, HIDE, IRON, IVORY, WOOD};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

fn beam(s: &mut Stage, a: Vec3, b: Vec3, width: f32, depth: f32, color: u32) {
    let v = b - a;
    let q = Quat::from_rotation_arc(Vec3::Y, v.normalize());
    s.joint((a + b) * (0.5 * PX), q, |s| {
        s.cube(Vec3::ZERO, vec3(width, v.length() + 0.4, depth) * PX, sk(Skin::Plain), rgb(color));
    });
}

pub(super) fn bow(s: &mut Stage, draw: f32) {
    part(s, [-2, -12, -2], [4, 23, 4], HIDE.colors[1]);
    for y in [-12, 9] {
        part(s, [-3, y, -3], [6, 2, 6], BRASS.colors[3]);
    }

    // Bend each rigid length further back under load, then let the very
    // ends turn forwards again. Keep the two halves of the string taut.
    let enter = ease(draw / 0.14);
    let bend = ease((draw - 0.14) / 0.86);
    let mut joint = vec3(0.0, 7.5, 0.0);
    for (angle, flex, length, width) in [
        (0.04, 0.26, 10.5, 4.0),
        (0.25, 0.40, 6.0, 3.7),
        (0.55, 0.46, 6.0, 3.4),
        (0.82, 0.40, 5.0, 3.0),
        (0.63, 0.38, 4.0, 2.5),
        (0.18, 0.35, 3.5, 2.0),
        (-0.26, 0.30, 2.5, 1.8),
    ] {
        let (dz, dy) = (angle + flex * bend).sin_cos();
        let next = joint + vec3(0.0, dy, dz) * length;
        for side in [1.0, -1.0] {
            let end = |v: Vec3| vec3(0.0, 2.5 + side * v.y, v.z);
            let (a, b) = (end(joint), end(next));
            beam(s, a, b, width, width, WOOD.colors[2]);
            let belly = vec3(0.0, -side * dz, dy) * (width * 0.42);
            beam(s, a + belly, b + belly, width + 0.1, 0.85, WOOD.colors[4]);
        }
        joint = next;
    }
    let pull = (41.6_f32.powi(2) - joint.y * joint.y - 2.8_f32.powi(2)).max(0.0).sqrt();
    let nock = vec3(-2.8 * enter, 2.5, joint.z + enter * pull);
    for side in [1.0, -1.0] {
        let tip = vec3(0.0, 2.5 + side * joint.y, joint.z);
        s.cube(tip * PX, vec3(2.6, 2.5, 2.8) * PX, sk(Skin::Plain), rgb(WOOD.colors[1]));
        beam(s, tip, nock, 0.36, 0.36, IVORY.colors[5]);
    }
    if draw > 0.0 {
        // Lift the arrow into the string before the limbs start to bend.
        let outside = 9.0 * ease((1.0 - enter) / 0.20);
        let feed = vec3(-2.8 - outside, 2.5 - 48.0 * (1.0 - enter), nock.z);
        s.joint(feed * PX, Quat::IDENTITY, arrow);
    }
}

pub(super) fn arrow(s: &mut Stage) {
    s.cube(vec3(0.0, 0.0, -24.0) * PX, vec3(1.2, 1.2, 48.0) * PX, sk(Skin::Plain), rgb(WOOD.colors[3]));
    part(s, [-1, -1, -50], [2, 2, 2], WOOD.colors[1]);
    part(s, [-2, -2, -52], [4, 4, 2], IRON.colors[2]);
    part(s, [-1, -1, -54], [2, 2, 2], IRON.colors[5]);
    for roll in [0.0, FRAC_PI_2] {
        s.joint(Vec3::ZERO, rz(roll), |s| {
            part(s, [0, -2, -13], [1, 4, 5], IVORY.colors[3]);
            part(s, [0, -3, -8], [1, 6, 3], IVORY.colors[5]);
        });
    }
}
