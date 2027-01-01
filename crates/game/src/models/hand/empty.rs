//! The unarmed model is only used when the selected slot is empty.
use super::{PX, Skin, Stage, rgb, rx, rz, sk};
use crate::paint::items::{BRASS, HIDE};
use glam::{Quat, Vec3, vec3};

const SKIN: u32 = 0xEFA27D;
const LIGHT: u32 = 0xFFBD91;
const SHADE: u32 = 0xC4785C;

fn piece(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    s.cube(at * PX, size * PX, sk(Skin::Plain), rgb(color));
}

fn sleeve(s: &mut Stage, wrist: Vec3, roll: f32) {
    // Let the elbow trail the wrist. The cuff stays square to the sleeve
    // through the punch and recovery.
    let arm = vec3(71.0, -51.0, -24.0) - wrist;
    let turn = Quat::from_rotation_arc(Vec3::Z, arm.normalize()) * rz(roll);
    s.joint(wrist * PX, turn, |s| {
        piece(s, vec3(0.0, 0.0, 2.4), vec3(7.7, 7.7, 7.9), SKIN);
        // Rolled cloth, a dark leather binding and its brass clasp.
        let len = arm.length();
        s.cube(vec3(0.0, 0.0, (len + 7.0) * 0.5) * PX, vec3(11.0, 11.0, len - 7.0) * PX, sk(Skin::Pelt), rgb(0x39747B));
        piece(s, vec3(0.0, 0.0, 7.8), vec3(11.6, 11.6, 5.4), HIDE.colors[1]);
        piece(s, vec3(0.0, 0.0, 7.5), vec3(11.8, 11.8, 3.0), HIDE.colors[3]);
        piece(s, vec3(0.0, 6.0, 7.5), vec3(2.6, 0.75, 2.6), BRASS.colors[3]);
        piece(s, vec3(0.0, 6.4, 7.5), vec3(1.4, 0.30, 1.4), BRASS.colors[4]);
        piece(s, vec3(-6.0, 0.0, 7.5), vec3(0.6, 3.0, 3.0), BRASS.colors[3]);
        piece(s, vec3(-6.4, 0.0, 7.5), vec3(0.3, 1.3, 1.3), BRASS.colors[5]);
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
