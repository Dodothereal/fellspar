//! Summons resolve on the simulation clock, including after a checkpoint.
//! The gate positions are provisional. A blocked gate can reroute a guard,
//! so after arrival the pennants follow the actual, interpolated creatures.

use super::*;
use fellspar_core::{player::BODY, sim::courts::Siege};

const COAL: u32 = 0xFF5818;
const BRASS: u32 = 0xFFAD29;
const JADE: u32 = 0x20F0C1;

fn upright(s: &mut Stage, at: Vec3, span: Vec3, color: u32) {
    let rim = span.y.min(0.07);
    soot(s, at, span.with_z(span.z * 0.72) + vec3(rim, rim, 0.0));
    ember(s, at, span, color);
}

pub(super) fn draw(s: &mut Stage, sim: &Sim, battle: &Siege, eye: DVec3, alpha: f32) {
    let time = ((battle.ticks % 1200) as f32 + alpha) * DT as f32;
    if battle.wait > 0 {
        let charge = (1.0 - (battle.wait as f32 - alpha) * DT as f32).clamp(0.0, 1.0);
        if battle.round == 4 {
            s.at = Mat4::from_translation((battle.home - eye).as_vec3());
            gate(s, Kind::Kilnheart, time, charge);
        } else {
            for (at, kind) in battle.gates() {
                let dir = battle.home - at;
                let face = Quat::from_rotation_y(dir.x.atan2(dir.z) as f32);
                s.at = Mat4::from_rotation_translation(face, (at - eye).as_vec3());
                gate(s, kind, time, charge);
            }
        }
    } else if battle.round < 4 {
        for guard in sim.raiders() {
            let rel = (guard.last.lerp(guard.pos, f64::from(alpha)) - eye).as_vec3();
            let tip = rel + Vec3::Y * (guard.kind.traits().body.height as f32 + 0.4);
            // Hold the apparent size through a melee approach or a zoom.
            let scale = (tip.length() * s.lens_scale2.sqrt() * 0.022).clamp(0.022, 0.38);
            let bob = (time * TAU).sin() * (scale * 0.4).min(0.055);
            let face = Quat::from_rotation_y(rel.x.atan2(rel.z));
            s.at = Mat4::from_rotation_translation(face, tip + Vec3::Y * bob);
            for i in 0..3 {
                let p = Vec3::Y * (i as f32 * 0.34 * scale);
                let size = vec3(0.56 + i as f32 * 0.66, 0.36, 0.26) * scale;
                upright(s, p, size, if i == 0 { PEARL } else { BRASS });
            }
        }
    }
}

fn gate(s: &mut Stage, kind: Kind, time: f32, charge: f32) {
    let boss = kind == Kind::Kilnheart;
    let body = kind.traits().body;
    // On the last intermission the ring outlines the area to vacate.
    let radius = if boss { body.half as f32 + 0.75 } else { 1.05 };
    let accent = if boss { JADE } else { BRASS };
    let n = if boss { 24 } else { 12 };
    let step = TAU / n as f32;
    for i in 0..n {
        let phase = (time * 1.5 + i as f32 * 0.38).fract();
        s.joint(Vec3::ZERO, Quat::from_rotation_y(step * i as f32), |s| {
            trace(s, vec3(0.0, 0.042, radius - 0.06), vec3(radius * step * 0.94, 0.06, 0.12), COAL);
            let length = 0.17 + charge * 0.34;
            ember(s, vec3(0.0, 0.09, radius - length * 0.5), vec3(0.11, 0.05, length), accent);
            let rise = phase * (if boss { 3.2 } else { 1.6 } + charge);
            let p = vec3(0.0, 0.13 + rise, radius * (0.95 - phase * 0.24));
            ember(s, p, vec3(0.07, 0.17 + charge * 0.24, 0.07), if i % 3 == 0 { HOT } else { accent });
        });
    }

    let h = body.height as f32 * 0.65 + 1.35;
    let w = radius * 0.79;
    arch(s, w, h, charge, accent);
    if boss {
        // The grate is fixed to the world. Cover both approaches and
        // mark the corners where the two bodies can overlap past the rim.
        s.joint(Vec3::ZERO, Quat::from_rotation_y(FRAC_PI_2), |s| arch(s, w, h, charge, accent));
        let side = (body.half + BODY.half) as f32;
        let arm = side - (radius * radius - side * side).sqrt();
        for i in 0..4 {
            s.joint(Vec3::ZERO, Quat::from_rotation_y(i as f32 * FRAC_PI_2), |s| {
                let p = vec3(side - 0.05, 0.054, side - arm * 0.5);
                trace(s, p, vec3(0.1, 0.06, arm), accent);
                trace(s, vec3(p.z, p.y, p.x), vec3(arm, 0.06, 0.1), accent);
            });
        }
    }
    let y = h + 0.32 + (time * TAU).sin() * 0.08;
    let turn = if boss { time * FRAC_PI_2 } else { 0.0 };
    s.joint(Vec3::Y * y, Quat::from_rotation_y(turn) * Quat::from_rotation_z(PI * 0.25), |s| {
        let d = if boss { 0.68 } else { 0.32 };
        ember(s, Vec3::ZERO, vec3(d, d, 0.22), accent);
        ember(s, Vec3::ZERO, vec3(d * 0.5, d * 0.5, 0.26), PEARL);
    });
}

// Keep the opening transparent, even viewed through another gate.
fn arch(s: &mut Stage, w: f32, h: f32, charge: f32, accent: u32) {
    for sign in [-1.0, 1.0] {
        let x = w * sign;
        let post = vec3(x, h * 0.5, 0.0);
        upright(s, post, vec3(0.11, h, 0.11), COAL);
        ember(s, post - Vec3::Y * (h * 0.5 - h * charge * 0.45), vec3(0.15, 0.1 + h * charge * 0.9, 0.15), HOT);
        for i in 0..3 {
            let p = vec3(x * (1.0 - i as f32 * 0.24), h + i as f32 * 0.16, 0.0);
            upright(s, p, vec3(w * 0.31, 0.16, 0.18), accent);
        }
    }
}
