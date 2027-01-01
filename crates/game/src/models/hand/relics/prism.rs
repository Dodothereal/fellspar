//! A glass mantis bow. Each pair of hooked vanes folds with its stave.
use super::{PX, Stage, Vec3, facet, it, part, relic_colors, rx, vec3};
use crate::models::hand::{bow, ease, ry};
use glam::Quat;
use std::f32::consts::PI;

const ARROW_REST: f32 = 1.5;

pub fn prism_bow(s: &mut Stage, draw: f32) {
    let [glass, rose, ivory] = relic_colors(it::PRISM_BOW);
    part(s, [-2, -8, -2], [4, 19, 4], glass[0]);
    for y in [-8, 8] {
        part(s, [-3, y, -3], [6, 2, 6], rose[2]);
        part(s, [-3, y + 2, -3], [6, 1, 6], ivory[4]);
    }

    let enter = ease(draw / 0.14);
    let bend = ease((draw - 0.14) / 0.86);
    let mut joint = vec3(0.0, 8.5, 0.0);
    // Lengths stay fixed. Only the hinge angles and the two glass
    // barbs change as the outer limbs take the strain.
    for (i, (angle, flex, length, width)) in [
        (-0.08, 0.22, 8.0, 4.5),
        (0.26, 0.35, 9.0, 3.5),
        (0.78, 0.45, 10.0, 3.8),
        (0.35, 0.44, 5.0, 2.4),
        (-0.33, 0.15, 3.75, 2.0),
    ].into_iter().enumerate() {
        let tilt = angle + flex * bend;
        let (dz, dy) = tilt.sin_cos();
        for side in [-1.0, 1.0] {
            let at = vec3(0.0, ARROW_REST + side * joint.y, joint.z);
            s.joint(at * PX, rx(if side > 0.0 { tilt } else { PI - tilt }), |s| {
                let center = Vec3::Y * (0.5 * length);
                let pane = if i % 2 == 0 { glass } else { rose };
                facet(s, center, vec3(width, length + 0.4, width), glass[1], 0.0);
                facet(s, center, vec3(width + 0.4, length - 0.8, width - 0.9), pane[3], 0.18 + 0.17 * bend);
                let rim = Vec3::Z * (side * width * 0.5);
                facet(s, center + rim, vec3(width + 0.2, length, 0.8), pane[4], 0.27);
                if i < 3 {
                    s.joint(center * PX, rx(side * 0.45), |s| {
                        facet(s, Vec3::ZERO, vec3(width + 0.6, 0.8, width - 0.6), pane[5], 0.32);
                    });
                }
                if i == 1 || i == 2 {
                    // Opposed points, each with a rose window at the hinge.
                    let hinge = Vec3::Y * (length - 1.0);
                    let rake = if i == 1 { -2.15 } else { -1.60 };
                    s.joint(hinge * PX, rx(side * (rake + 0.28 * bend)), |s| {
                        facet(s, Vec3::Y * 4.0, vec3(2.2, 8.0, 3.4), pane[2], 0.14);
                        facet(s, Vec3::Y * 6.0, vec3(2.8, 6.0, 1.8), pane[4], 0.29);
                        facet(s, Vec3::Y * 10.0, vec3(1.6, 2.0, 1.6), pane[5], 0.50);
                    });
                    facet(s, hinge, vec3(5.5, 3.8, 3.8), glass[0], 0.0);
                    facet(s, hinge, vec3(6.0, 2.4, 2.4), rose[4], 0.34 + 0.35 * bend);
                }
            });
        }
        joint += vec3(0.0, dy, dz) * length;
    }

    // Slide the arrow shelf out as the fan widens so the innermost shaft
    // clears the grip. The nock follows it, keeping both strings taut.
    let offset = 3.5 + 6.0 * bend;
    let shelf = vec3(-offset, ARROW_REST - 1.3, 0.0);
    facet(s, shelf.with_x(-offset * 0.5), vec3(offset, 1.2, 1.8), glass[2], 0.10);
    facet(s, shelf, vec3(1.8, 1.4, 2.2), rose[4], 0.20);
    let pull = (40.8_f32.powi(2) - joint.y.powi(2) - offset.powi(2)).max(0.0).sqrt();
    let nock = vec3(-offset * enter, ARROW_REST, joint.z + enter * pull);
    for side in [-1.0, 1.0] {
        let tip = vec3(0.0, ARROW_REST + side * joint.y, joint.z);
        facet(s, tip, Vec3::splat(3.0), rose[3], 0.25);
        let string = nock - tip;
        let turn = Quat::from_rotation_arc(Vec3::Y, string.normalize());
        s.joint((tip + nock) * (0.5 * PX), turn, |s| {
            facet(s, Vec3::ZERO, vec3(0.38, string.length() + 0.4, 0.38), ivory[5], 0.24);
        });
    }
    if draw > 0.0 {
        let outside = 9.0 * ease((1.0 - enter) / 0.20);
        let feed = vec3(-offset - outside, ARROW_REST - 48.0 * (1.0 - enter), nock.z);
        s.joint(feed * PX, Quat::IDENTITY, bow::arrow);
        // A single real arrow refracts into a three-shot fan. All three
        // shafts share the nock and disappear together on release.
        for (side, pane) in [(-1.0, glass), (1.0, rose)] {
            // At full draw the spread matches the shot's lateral velocity.
            s.joint(feed * PX, ry(side * (0.06 + 0.106 * bend)), |s| {
                facet(s, -Vec3::Z * 24.0, vec3(0.84, 0.84, 48.0), pane[3], 0.30);
                facet(s, -Vec3::Z * 49.5, vec3(2.7, 2.7, 3.0), pane[4], 0.46);
                facet(s, -Vec3::Z * 52.0, vec3(1.4, 1.4, 2.0), pane[5], 0.58);
            });
        }
    }
}
