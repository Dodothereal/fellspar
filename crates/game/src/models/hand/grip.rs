//! The thumb is on the near side of a right-handed grip. Hand and load
//! share a pivot, while the forearm reaches back to the elbow independently.
use super::{PX, Skin, Stage, rgb, rx, ry, rz, sk};
use glam::{Quat, Vec3, vec3};

const SKIN: u32 = 0xEFA27D;
const LIGHT: u32 = 0xFFBD91;
const SHADE: u32 = 0xC4785C;

fn piece(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    s.cube(at * PX, size * PX, sk(Skin::Plain), rgb(color));
}

fn sleeve(s: &mut Stage, wrist: Vec3, roll: f32) {
    // Let the elbow trail the wrist. The cuff stays square to the sleeve
    // even when a tool turns through a large angle at impact.
    let arm = vec3(71.0, -51.0, -24.0) - wrist;
    let turn = Quat::from_rotation_arc(Vec3::Z, arm.normalize()) * rz(roll);
    s.joint(wrist * PX, turn, |s| {
        piece(s, vec3(0.0, 0.0, 2.4), vec3(7.7, 7.7, 7.9), SKIN);
        // Rolled cloth, a dark leather binding and its brass clasp.
        let len = arm.length();
        s.cube(vec3(0.0, 0.0, (len + 7.0) * 0.5) * PX, vec3(11.0, 11.0, len - 7.0) * PX, sk(Skin::Pelt), rgb(0x39747B));
        piece(s, vec3(0.0, 0.0, 7.8), vec3(11.6, 11.6, 5.4), 0x543039);
        piece(s, vec3(0.0, 0.0, 7.5), vec3(11.8, 11.8, 3.0), 0x955337);
        piece(s, vec3(0.0, 6.0, 7.5), vec3(2.6, 0.75, 2.6), 0xD18A45);
        piece(s, vec3(0.0, 6.4, 7.5), vec3(1.4, 0.30, 1.4), 0xFFCF75);
        piece(s, vec3(-6.0, 0.0, 7.5), vec3(0.6, 3.0, 3.0), 0xE7A54B);
        piece(s, vec3(-6.4, 0.0, 7.5), vec3(0.3, 1.3, 1.3), 0xFFE599);
    });
}

/// Knuckles lead a punch with the back of the hand facing up.
pub(super) fn punch(s: &mut Stage, grip: Vec3, turn: Quat, roll: f32) {
    s.held(0, grip * PX, turn, |s| {
        piece(s, vec3(0.0, 0.45, 0.25), vec3(10.0, 7.3, 9.0), SKIN);
        for (x, y, color) in [(-3.75, 0.0, 0xF9AC81), (-1.25, 0.3, LIGHT), (1.25, 0.0, 0xF9AC81), (3.75, -0.5, 0xE79770)] {
            piece(s, vec3(x, y, -3.6), vec3(2.46, 8.6, 4.3), color);
        }
        piece(s, vec3(-0.2, -3.5, -0.55), vec3(9.4, 2.4, 5.3), SHADE);
        s.joint(vec3(-4.7, -1.6, 0.2) * PX, rx(-0.36), |s| {
            piece(s, Vec3::ZERO, vec3(3.2, 4.2, 7.0), 0xF8A97F);
        });
    });
    sleeve(s, grip + turn * vec3(0.0, 0.0, 3.8), roll);
}

/// Close the fingers around the local Y axis of the haft or stave.
pub(super) fn fist(s: &mut Stage, grip: Vec3, turn: Quat, roll: f32) {
    s.joint(grip * PX, turn, |s| {
        piece(s, vec3(3.35, 0.0, 0.0), vec3(3.9, 10.1, 9.5), SKIN);
        piece(s, vec3(0.65, -0.3, 3.3), vec3(7.5, 9.1, 3.3), 0xE79770);
        // Offset the knuckles and shorten the little finger.
        for (y, x, color) in [(3.9, -3.4, LIGHT), (1.25, -3.65, 0xF5A97D), (-1.35, -3.5, SKIN), (-3.82, -2.95, 0xDA8B69)] {
            piece(s, vec3(0.6, y, -3.5), vec3(8.7, 2.6, 3.1), color);
            piece(s, vec3(x, y, -0.8), vec3(3.0, 2.56, 6.5), color);
        }
        // Oppose the thumb across the top two fingers.
        s.joint(vec3(-2.2, 2.35, 4.0) * PX, rz(0.30) * ry(-0.28), |s| {
            piece(s, Vec3::ZERO, vec3(6.2, 3.6, 3.7), LIGHT);
            piece(s, vec3(-3.2, -0.15, -1.3), vec3(3.4, 3.3, 4.7), 0xFFB387);
        });
    });
    sleeve(s, grip + turn * vec3(2.3, -1.0, 3.7), roll);
}

/// Present a block or an item on the palm. The object rests on Y=0, with
/// the fingers under the load and the thumb bracing its near edge.
pub(super) fn palm(s: &mut Stage, grip: Vec3, turn: Quat, edge: f32) {
    s.joint(grip * PX, turn, |s| {
        piece(s, vec3(2.1, -2.3, 0.1), vec3(8.2, 5.1, 10.0), SKIN);
        for (z, length) in [(-3.65, 6.6), (-1.2, 7.5), (1.25, 7.2), (3.7, 5.9)] {
            piece(s, vec3(-length * 0.5, -1.4, z), vec3(length, 3.0, 2.35), 0xFAAE81);
            piece(s, vec3(-length + 1.1, -3.0, z), vec3(2.2, 1.0, 2.25), SHADE);
        }
        s.joint(vec3(3.0, 0.0, edge) * PX, rx(-0.2) * rz(0.47), |s| {
            piece(s, vec3(0.0, 1.2, 0.0), vec3(3.5, 6.0, 3.4), LIGHT);
        });
    });
    sleeve(s, grip + turn * vec3(3.3, -3.7, 2.1), 0.22);
}
