//! Kilnheart's portable furnace. The hand supplies the pick stroke. Inside
//! its grip frame the cast jacket stands still and the auger turns on +Y.
use super::{PX, Skin, Stage, ease, part, pulse, rgb, rx, ry, rz, sk};
use crate::paint::items::drill::{BRASS, HEAT, IRON, JADE};
use glam::{Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

#[cfg(test)]
mod tests;

const CANT: f32 = 0.065;
const SIDES: [f32; 2] = [-1.0, 1.0];

fn block(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    s.cube(at * PX, size * PX, sk(Skin::Plain), rgb(color));
}

fn ember(s: &mut Stage, at: Vec3, size: Vec3, shade: usize, heat: f32) {
    s.lamp(at * PX, size * PX, sk(Skin::Plain), rgb(HEAT[shade]), heat);
}

// Stagger the top faces of the intersecting bars. The three widths give
// the casting a heavy stepped bevel, with room for recessed corner rods.
fn collar(s: &mut Stage, y: f32, width: f32, height: f32, color: u32) {
    let c = Vec3::Y * y;
    block(s, c, vec3(width, height, width * 0.56), color);
    block(s, c, vec3(width * 0.84, height + 0.08, width * 0.84), color);
    block(s, c, vec3(width * 0.56, height + 0.16, width), color);
}

pub(super) fn draw(s: &mut Stage, swing: f32) {
    let heat = pulse(swing, 0.01, 0.32, 0.73);
    let load = pulse(swing, 0.22, 0.371, 0.57);
    // Two full turns with a smooth run-up and coast. Reduce in turns
    // before converting to radians for an exact rest pose on a repeat.
    let turns = 2.0 * ease((swing - 0.015) / 0.705);
    s.joint(Vec3::ZERO, rx(CANT) * ry(-0.22), |s| {
        grip(s);
        jacket(s, heat);
        furnace(s, heat);
        crown(s, heat);
        s.joint(Vec3::Y * ((24.25 - 0.79 * load) * PX), ry(turns.fract() * TAU), auger);
    });
}

fn grip(s: &mut Stage) {
    // Wrapped leather inside a forged, open knuckle guard.
    part(s, [-2, -15, -2], [4, 20, 4], IRON[0]);
    block(s, vec3(0.0, -4.7, 0.0), vec3(4.7, 15.0, 4.9), BRASS[0]);
    for y in [-10.0, -7.0, -4.0, -1.0, 2.0] {
        s.joint(Vec3::Y * (y * PX), rx(-0.21), |s| {
            block(s, Vec3::ZERO, vec3(5.1, 1.97, 5.2), IRON[1]);
            block(s, vec3(0.0, 0.86, 0.0), vec3(5.19, 0.39, 5.27), IRON[3]);
        });
    }
    collar(s, -12.9, 7.3, 1.9, IRON[0]);
    collar(s, -11.85, 6.64, 0.88, BRASS[3]);
    part(s, [-2, -10, 2], [4, 2, 6], IRON[0]);
    part(s, [-2, -8, 7], [4, 12, 2], IRON[0]);
    block(s, vec3(0.0, -8.0, 7.0), vec3(4.09, 2.0, 2.0), IRON[1]);
    block(s, vec3(0.0, -3.0, 9.0), vec3(2.0, 10.0, 1.84), BRASS[2]);
    for x in SIDES {
        block(s, vec3(x * 2.04, -2.84, 7.85), vec3(0.39, 10.77, 1.06), BRASS[3]);
        block(s, vec3(x * 2.07, -8.94, 4.98), vec3(0.37, 1.18, 5.05), BRASS[2]);
    }
    // A riveted tension strap and two dents exposing the cold metal.
    part(s, [-2, -6, 9], [4, 2, 1], IRON[1]);
    block(s, vec3(0.0, -5.0, 10.02), vec3(1.42, 1.26, 0.37), BRASS[4]);
    for (x, y) in [(-0.62, -1.68), (0.25, -2.29)] {
        block(s, vec3(x, y, 10.02), vec3(0.79, 0.51, 0.23), IRON[3]);
    }
    part(s, [-2, 1, 3], [4, 3, 5], IRON[1]);
    part(s, [-1, -1, 3], [2, 3, 2], HEAT[2]);
    part(s, [-2, 1, -4], [4, 3, 2], JADE[2]);
}

fn jacket(s: &mut Stage, heat: f32) {
    collar(s, 3.64, 11.6, 2.13, IRON[0]);
    collar(s, 4.31, 12.2, 0.93, BRASS[2]);
    collar(s, 7.25, 13.42, 5.33, IRON[1]);
    collar(s, 7.35, 13.86, 4.11, JADE[2]);
    collar(s, 9.88, 14.33, 1.41, IRON[0]);
    collar(s, 10.56, 13.75, 0.64, BRASS[3]);
    // Raised enamel cheek plates, chipped corners and a square drive
    // pin set on the diagonal like the eye of the furnace.
    for side in SIDES {
        // Recessed copper return lines flank the operator's pressure dial.
        let x = 4.73 * side;
        block(s, vec3(x, 6.82, 5.81), vec3(1.73, 4.85, 0.63), IRON[0]);
        block(s, vec3(x, 6.8, 6.18), vec3(0.91, 4.54, 0.89), BRASS[2]);
        block(s, vec3(x - side * 0.17, 7.07, 6.61), vec3(0.31, 3.27, 0.15), BRASS[4]);
        for y in [5.08, 8.7] {
            block(s, vec3(x, y, 6.31), vec3(1.48, 0.91, 1.19), IRON[2]);
            block(s, vec3(x, y, 6.86), vec3(0.72, 0.59, 0.25), IRON[4]);
        }
        s.joint(Vec3::X * (side * 6.88 * PX), ry(side * FRAC_PI_2), |s| {
            block(s, vec3(0.0, 7.15, 0.0), vec3(10.27, 4.65, 0.77), JADE[1]);
            block(s, vec3(0.0, 7.39, 0.37), vec3(9.63, 3.75, 0.49), JADE[3]);
            block(s, vec3(0.0, 9.03, 0.58), vec3(8.67, 0.44, 0.27), JADE[4]);
            for x in SIDES {
                block(s, vec3(3.84 * x, 7.41, 0.61), vec3(1.05, 1.05, 0.36), IRON[1]);
                block(s, vec3(3.84 * x, 7.49, 0.81), vec3(0.66, 0.66, 0.22), BRASS[4]);
            }
            block(s, vec3(2.82, 6.17, 0.64), vec3(1.01, 0.39, 0.16), JADE[1]);
            block(s, vec3(-2.44, 8.94, 0.72), vec3(0.89, 0.65, 0.17), IRON[2]);
            block(s, vec3(-2.14, 8.59, 0.71), vec3(0.45, 0.31, 0.19), IRON[4]);
            block(s, vec3(-2.87, 5.82, 0.65), vec3(1.26, 0.46, 0.13), IRON[2]);
            block(s, vec3(2.94, 8.68, 0.71), vec3(0.72, 0.42, 0.13), JADE[5]);
            s.joint(vec3(0.0, 7.26, 0.52) * PX, rz(TAU / 8.0), |s| {
                block(s, Vec3::ZERO, vec3(4.27, 4.27, 0.68), IRON[0]);
                block(s, Vec3::Z * 0.4, vec3(3.48, 3.48, 0.49), BRASS[3]);
                block(s, Vec3::Z * 0.68, vec3(2.38, 2.38, 0.44), IRON[1]);
                ember(s, Vec3::Z * 0.9, vec3(1.57, 1.57, 0.23), 4, 0.45 + 0.54 * heat);
            });
        });
    }
    // A pressure dial on the end facing the operator.
    block(s, vec3(0.0, 7.21, 7.05), vec3(4.61, 4.3, 1.08), IRON[0]);
    block(s, vec3(0.0, 7.21, 7.63), vec3(3.99, 3.75, 0.52), BRASS[3]);
    block(s, vec3(0.0, 7.21, 7.92), vec3(3.22, 2.94, 0.46), BRASS[5]);
    for x in [-1.0f32, 0.0, 1.0] {
        block(s, vec3(x, 8.15 - x.abs() * 0.29, 8.17), vec3(0.43, 0.71, 0.14), if x > 0.0 { HEAT[2] } else { IRON[1] });
    }
    s.joint(vec3(0.0, 6.48, 8.28) * PX, rz(0.78 - heat * 1.48), |s| {
        block(s, Vec3::Y * 0.64, vec3(0.39, 1.81, 0.23), IRON[0]);
    });
    block(s, vec3(0.0, 6.48, 8.25), vec3(0.69, 0.66, 0.42), BRASS[1]);
}

fn furnace(s: &mut Stage, heat: f32) {
    // Dark crucible, orange shoulders and a yellow-white filament wound
    // twice around it. Each tangent climbs to meet the next octant.
    collar(s, 14.72, 6.52, 8.06, HEAT[0]);
    for i in 0..16 {
        let y = 10.98 + i as f32 * 0.497;
        let turn = ry(i as f32 * TAU / 8.0) * rz(0.145);
        s.joint(Vec3::Y * (y * PX), turn, |s| {
            ember(s, vec3(0.0, 0.0, 3.82), vec3(3.68, 2.26, 1.97), 2, 0.26 + heat * 0.54);
            ember(s, vec3(0.0, 0.18, 4.74), vec3(4.29, 1.34, 0.67), 3, 0.49 + heat * 0.45);
            ember(s, vec3(0.0, 0.38, 5.05), vec3(4.33, 0.57, 0.34), 5, 0.75 + heat * 0.25);
        });
    }
    for z in SIDES {
        block(s, vec3(0.0, 14.71, z * 6.11), vec3(5.01, 8.17, 1.72), IRON[0]);
        block(s, vec3(0.0, 14.71, z * 7.01), vec3(3.52, 8.27, 0.85), JADE[2]);
        for x in SIDES {
            let at = vec3(x * 3.61, 14.66, z * 5.3);
            block(s, at, vec3(1.52, 10.15, 1.47), BRASS[1]);
            block(s, at + vec3(x * 0.62, 0.0, z * 0.43), vec3(0.61, 9.39, 0.78), BRASS[3]);
            for y in [-3.34, 3.34] {
                block(s, at + Vec3::Y * y, vec3(2.02, 0.92, 1.95), IRON[2]);
            }
        }
        for y in [12.64, 14.57, 16.5] {
            block(s, vec3(0.0, y, z * 7.42), vec3(2.73, 1.18, 0.42), IRON[0]);
            ember(s, vec3(0.0, y, z * 7.61), vec3(1.93, 0.57, 0.28), 3, 0.27 + heat * 0.64);
        }
    }
}

fn crown(s: &mut Stage, heat: f32) {
    collar(s, 19.03, 14.13, 1.68, IRON[0]);
    collar(s, 19.41, 14.42, 0.61, BRASS[4]);
    collar(s, 20.86, 13.13, 2.79, IRON[1]);
    // A slotted brass heat shield. Leave the openings between the webs
    // physically recessed so the hot iron shows through at oblique angles.
    for i in 0..4 {
        s.joint(Vec3::ZERO, ry(i as f32 * FRAC_PI_2), |s| {
            block(s, vec3(0.0, 20.87, 6.49), vec3(8.56, 2.56, 0.57), BRASS[0]);
            for x in [-3.6, -1.2, 1.2, 3.6] {
                block(s, vec3(x, 20.87, 6.84), vec3(1.03, 2.57, 0.91), BRASS[3]);
            }
            for x in [-2.4, 0.0, 2.4] {
                ember(s, vec3(x, 20.79, 6.73), vec3(0.83, 1.42, 0.35), 2, 0.29 + heat * 0.59);
            }
            block(s, vec3(0.0, 21.97, 6.91), vec3(8.53, 0.54, 0.91), BRASS[4]);
            block(s, vec3(0.0, 19.78, 6.93), vec3(8.45, 0.55, 0.92), BRASS[2]);
            for x in SIDES {
                block(s, vec3(x * 3.62, 20.86, 7.31), vec3(0.68, 0.76, 0.23), BRASS[1]);
                block(s, vec3(x * 3.62, 21.01, 7.43), vec3(0.48, 0.48, 0.19), BRASS[5]);
            }
        });
    }
    collar(s, 22.56, 13.88, 0.97, IRON[0]);
    collar(s, 23.54, 12.62, 1.27, JADE[3]);
    collar(s, 24.17, 11.94, 0.47, JADE[4]);
    for x in SIDES {
        block(s, vec3(x * 6.29, 23.54, -0.5), vec3(0.37, 0.81, 3.62), JADE[1]);
        block(s, vec3(x * 6.48, 23.57, -1.28), vec3(0.19, 0.48, 1.54), JADE[5]);
        block(s, vec3(x * 6.51, 23.57, 0.29), vec3(0.18, 0.48, 0.44), JADE[4]);
    }
    // Two ivory prongs stand clear of the rotating chuck.
    for z in SIDES {
        block(s, vec3(0.0, 22.71, z * 6.94), vec3(4.16, 2.78, 2.42), JADE[1]);
        block(s, vec3(0.0, 24.22, z * 7.25), vec3(3.15, 1.27, 2.87), BRASS[2]);
        block(s, vec3(0.0, 25.69, z * 7.52), vec3(2.61, 2.02, 2.02), BRASS[5]);
        block(s, vec3(0.0, 27.1, z * 7.06), vec3(1.62, 1.67, 1.32), IRON[5]);
    }
}

fn auger(s: &mut Stage) {
    collar(s, 0.57, 10.31, 1.96, IRON[1]);
    collar(s, 1.54, 9.14, 0.82, BRASS[3]);
    collar(s, 2.24, 8.34, 0.93, IRON[2]);
    for i in 0..4 {
        s.joint(Vec3::ZERO, ry(i as f32 * FRAC_PI_2), |s| {
            block(s, vec3(0.0, 1.31, 4.61), vec3(1.58, 2.43, 1.32), IRON[3]);
        });
    }

    // One uninterrupted flight of carbide. Each tooth reaches the shaft,
    // with an undercut shadow and a narrow, freshly honed outer lip.
    for i in 0..3 {
        let w = 3.79 - i as f32 * 0.91;
        block(s, vec3(0.0, 5.02 + i as f32 * 4.43, 0.0), vec3(w, 4.83, w), IRON[1]);
    }
    for i in 0..19 {
        let t = i as f32 / 18.0;
        let radius = 5.15 - 3.51 * t;
        let y = 2.92 + t * 12.46;
        let tilt = (0.8 / radius).atan();
        s.joint(Vec3::Y * (y * PX), ry(i as f32 * TAU / 8.0) * rz(tilt), |s| {
            block(s, vec3(0.0, -0.35, 0.53 * radius), vec3(0.804 * radius, 1.79, radius), IRON[0]);
            block(s, vec3(0.0, 0.23, 0.55 * radius), vec3(0.858 * radius, 1.52, radius), IRON[3]);
            if i % 3 == 0 {
                block(s, vec3(0.08 * radius, 0.05, 1.04 * radius), vec3(0.44 * radius, 0.52, 0.09 * radius), IRON[2]);
                block(s, vec3(0.28 * radius, 0.57, 1.11 * radius), vec3(0.20 * radius, 0.39, 0.09 * radius), IRON[5]);
            }
            block(s, vec3(0.0, 0.69, radius), vec3(0.91 * radius, 0.67, 0.22 * radius), if i % 4 == 2 { IRON[5] } else { IRON[4] });
        });
    }
    block(s, Vec3::Y * 16.15, vec3(1.61, 1.43, 1.59), IRON[3]);
    block(s, Vec3::Y * 17.24, vec3(0.97, 1.21, 0.95), IRON[5]);
}
