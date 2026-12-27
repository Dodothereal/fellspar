//! First-person models. Work in model pixels up to each joint so the load,
//! hand and sleeve can share landmarks. +Y follows a haft, -Z is forward.
use super::{HandPose, Skin, rx, ry, rz, sk};
use crate::render::actors::{Stage, rgb};
use fellspar_core::block::{Tool, id};
use fellspar_core::item::{Use, it, item};
use glam::{Vec3, vec3};

mod bow;
mod carry;
mod grip;
mod tools;

const PX: f32 = 1.0 / 64.0;

fn part(s: &mut Stage, at: [i32; 3], dims: [i32; 3], color: u32) {
    let v = |a: [i32; 3]| Vec3::from_array(a.map(|n| n as f32 * PX));
    let size = v(dims);
    s.cube(v(at) + size * 0.5, size, sk(Skin::Plain), rgb(color));
}

fn ease(t: f32) -> f32 {
    let a = t.clamp(0.0, 1.0);
    a * a * (3.0 - 2.0 * a)
}

fn pulse(t: f32, start: f32, peak: f32, end: f32) -> f32 {
    ease((t - start) / (peak - start)) * ease((end - t) / (end - peak))
}

pub fn hand(s: &mut Stage, held: u16, any: bool, p: &HandPose) {
    if p.raise <= 0.0 {
        return;
    }
    let kind = if any { item(held).does } else { Use::Material };
    let draw = if kind == Use::Bow { p.draw.clamp(0.0, 1.0) } else { 0.0 };
    let follow = if kind == Use::Bow { p.follow.clamp(0.0, 1.0) } else { 0.0 };
    let aim = ease(draw.max(follow) * 1.55);
    s.hand_aim = aim;

    // The wrist leads the head into the stroke, then comes back first.
    // Finish the return by the earliest possible repeated mining event.
    let t = p.swing;
    let lift = pulse(t, 0.0, 0.155, 0.335);
    let reach = pulse(t, 0.09, 0.355, 0.70);
    let snap = pulse(t, 0.175, 0.405, 0.735);
    let fall = pulse(t, 0.33, 0.50, 0.75);
    let bite = ease(p.consume / 0.34) * ease((1.0 - p.consume) / 0.36);
    let loose = (1.0 - aim) * (1.0 - 0.85 * bite) * (1.0 - 0.65 * reach);
    let drift = (p.bob * 0.70 + p.sway * 0.49) * loose;
    let roll = (p.bob.x * 0.90 + p.sway.x * 0.50) * loose;
    let pitch = (p.bob.y * 0.64 + p.sway.y * 0.48) * loose;
    let lower = 1.0 - ease(p.raise);
    let offset = drift.extend(0.0) / PX + vec3(4.0, -85.0, 6.0) * lower;

    if !any {
        let at = vec3(38.0, -22.0, -68.0) + vec3(1.7, 0.5, 3.0) * lift
            + vec3(-22.0, 12.0, -17.0) * reach + vec3(-1.0, -3.0, 0.0) * fall;
        let turn = ry(0.35 + 0.20 * reach) * rx(0.53 + pitch - 0.13 * reach) * rz(0.29 + roll - 0.30 * snap);
        grip::punch(s, at + offset, turn, 0.28 - 0.30 * snap);
        return;
    }

    match kind {
        Use::Tool { tool, tier } => {
            let rest = vec3(41.0, -24.0, -68.0) + offset + vec3(1.7, 3.0, 2.0) * lift;
            let (at, turn, twist) = if matches!(tool, Tool::Blade | Tool::Sickle) {
                // Roll the edge into the cut. Point forwards while passing
                // the sight line, then extend across the body and down.
                let cut = if tool == Tool::Sickle { 0.83 } else { 1.0 };
                let cross = 4.0 * snap * (1.0 - snap);
                let at = rest + vec3(-4.0, 0.0, -12.0) * reach
                    + vec3(-12.0, -1.0, 3.0) * snap + vec3(-3.0, -3.0, -1.0) * fall;
                let bank = 0.32 + roll - 0.24 * lift + 1.03 * cut * snap + 0.18 * fall;
                let tilt = 0.52 + pitch - 0.22 * lift + 0.54 * cross + 0.55 * lower;
                let turn = rz(bank) * rx(-tilt) * ry(0.52 + 0.53 * snap);
                (at, turn, 0.16 - 0.10 * snap)
            } else {
                // Lead with the point of the pick or the beard of the axe.
                // Keep the spade closer to the axis of the thrust.
                let (drive, rake, swing) = match tool {
                    Tool::Spade => (1.40, 0.42, 0.08),
                    Tool::Axe => (0.90, 0.30, 0.29),
                    _ => (1.0, 0.28, 0.23),
                };
                let at = rest + vec3(-13.0, 4.0, -10.0 * drive) * reach + vec3(3.0, -5.0, 0.0) * fall;
                let bank = 0.13 + roll - 0.12 * lift + 0.08 * snap;
                let tilt = rake + pitch - 0.31 * lift + 0.94 * snap - 0.09 * fall + 0.55 * lower;
                let turn = rz(bank) * ry(0.43 + swing * reach) * rx(-tilt);
                (at, turn, 0.21 - 0.16 * snap)
            };
            s.held(held, at * PX, turn * ry(twist), |s| tools::tool(s, tool, tier));
            grip::fist(s, at, turn * ry(0.27 * snap), 0.21 + 0.18 * snap);
        }
        Use::Bow => {
            let swing = 1.0 - aim;
            let at = vec3(40.0, -20.0, -73.0).lerp(vec3(13.5, -13.0, -77.0), aim) + offset
                + (vec3(1.0, 1.5, 1.0) * lift + vec3(-6.0, 1.0, -6.0) * reach - Vec3::Y * (1.8 * fall)) * swing;
            let turn = rz(0.26 + roll - 0.49 * aim + 0.17 * reach * swing + 0.055 * follow)
                * ry(-0.16 + 0.45 * aim - 0.19 * follow)
                * rx(0.02 + pitch + 0.12 * aim - 0.19 * reach * swing - 0.075 * follow);
            s.held(held, at * PX, turn, |s| bow::bow(s, draw));
            grip::fist(s, at - turn * Vec3::Y * 4.8, turn * ry(0.76 - 0.50 * aim + 0.19 * follow), 0.26);
        }
        _ if matches!(held, it::HAFT | it::ARROW | id::WICK) => {
            let at = vec3(40.0, -23.5, -68.0) + offset + vec3(1.0, 2.0, 2.0) * lift
                + vec3(-12.0, 2.0, -13.0) * reach - Vec3::Y * (3.0 * fall);
            let turn = rz(0.18 + roll - 0.09 * lift + 0.25 * snap) * ry(0.50) * rx(-0.2 - pitch - 0.56 * snap);
            s.held(held, at * PX, turn, |s| match held {
                it::ARROW => s.joint(-Vec3::Y * (18.0 * PX), rx(std::f32::consts::FRAC_PI_2), bow::arrow),
                it::HAFT => tools::haft(s, 26),
                _ => {
                    tools::haft(s, 9);
                    s.joint(Vec3::Y * (25.0 * PX), glam::Quat::IDENTITY, |s| s.thing(held, 32.0 * PX));
                }
            });
            grip::fist(s, at, turn, 0.21);
        }
        _ => {
            let drink = matches!(held, it::STEW | it::TONIC);
            let chew = if drink { 0.0 } else { (p.consume * 24.0).sin() };
            let at = vec3(39.0, -29.0, -68.0) + offset
                + vec3(1.5, 0.5, 2.0) * lift + vec3(-15.5, 6.0, -16.0) * reach
                - Vec3::Y * (2.5 * fall) + vec3(-28.0, -0.5 + 1.4 * chew, 13.0) * bite;
            let tilt = if drink { 0.94 } else { 0.42 + 0.08 * chew };
            let turn = rz(0.065 + roll - 0.08 * lift + 0.13 * snap + tilt * bite)
                * rx(0.12 + pitch - 0.23 * reach + 0.12 * fall + 0.14 * bite);
            carry::object(s, held, at, turn);
        }
    }
}
