//! View-space models. The empty arm and each kind of equipment are separate
//! silhouettes. +Y runs from the bottom of the frame towards the working end.
use super::{HandPose, Skin, rx, ry, rz, sk};
use crate::render::actors::{Stage, WHOLE, faces, rgb};
use fellspar_core::block::Tool;
use fellspar_core::item::{Use, it, item};
use glam::{Vec3, vec3, vec4};

mod bow;
mod carry;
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

fn arm(s: &mut Stage) {
    // One prism with a four-pixel-wide swatch around the long faces.
    let side = sk(Skin::Sleeve);
    let end = sk(Skin::Plain);
    let uv = vec4(0.0, 0.0, 4.0, 16.0) / 16.0;
    s.push(-Vec3::Y * (27.0 * PX), vec3(13.5, 54.0, 13.5) * PX, faces([side, side, end, end, side, side]), rgb(0xEFA27D), uv, WHOLE);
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

    // Overlapping beats trace an arc instead of retracing the strike in
    // reverse. Leave the last quarter quiet for continuous mining restarts.
    let t = p.swing;
    let lift = pulse(t, 0.0, 0.16, 0.36);
    let reach = pulse(t, 0.10, 0.39, 0.75);
    let drop = pulse(t, 0.25, 0.47, 0.75);
    let bite = ease(p.consume / 0.34) * ease((1.0 - p.consume) / 0.36);
    let loose = (1.0 - aim) * (1.0 - 0.75 * bite) * (1.0 - 0.5 * reach);
    let drift = (p.bob * 0.70 + p.sway * 0.49) * loose;
    let roll = (p.bob.x * 1.1 + p.sway.x * 0.55) * loose;
    let lower = (1.0 - ease(p.raise)) * 1.32;
    let offset = vec3(drift.x, drift.y - lower, 0.0);
    let at = |base: Vec3, wind: Vec3, hit: Vec3, fall: f32| (base + wind * lift + hit * reach - Vec3::Y * (fall * drop)) * PX + offset;

    if !any {
        // Pivot at the far end. The near end stays below the frame, even
        // when punching forward, with the whole prism banking as one.
        let tip = at(vec3(39.2, -19.8, -70.0), vec3(1.7, 1.2, 2.5), vec3(-21.0, 10.0, -12.0), 2.0);
        let turn = ry(-0.31 + 0.64 * reach) * rx(-1.03 + 0.16 * reach) * ry(0.54 + roll - 0.31 * reach);
        s.joint(tip, turn, arm);
        return;
    }

    match kind {
        Use::Tool { tool, tier } => {
            let blade = tool == Tool::Blade;
            let hit = if blade { vec3(-8.0, -1.5, -4.0) } else { vec3(-10.0, 2.0, -4.0) };
            let grip = at(vec3(46.0, -29.0, -65.0), vec3(1.0, 3.0, 1.0), hit, 3.5);
            let sweep = if blade { 0.44 } else { 0.22 };
            let turn = rz(0.25 + roll - 0.14 * lift + sweep * reach) * ry(0.98 - 0.16 * reach) * rx(-0.14 + 0.12 * lift - 0.38 * reach - 0.18 * drop);
            s.joint(grip, turn, |s| tools::tool(s, tool, tier));
        }
        Use::Bow => {
            let rest = vec3(43.0, -23.0, -68.0).lerp(vec3(13.5, -13.0, -77.0), aim);
            let grip = at(rest, vec3(1.0, 1.5, 1.0), vec3(-6.0, 1.0, -6.0) * (1.0 - aim), 1.8);
            let turn = rz(0.20 + roll - 0.43 * aim + 0.17 * reach) * ry(-1.16 + 1.47 * aim) * rx(0.08 + 0.04 * aim - 0.19 * reach);
            s.joint(grip, turn, |s| bow::bow(s, draw));
        }
        _ => {
            let mut center = at(vec3(39.0, -26.0, -64.0), vec3(1.5, 1.0, 2.0), vec3(-15.0, 8.0, -12.0), 2.0);
            let drink = matches!(held, it::STEW | it::TONIC);
            let chew = if drink { 0.0 } else { (p.consume * 24.0).sin() };
            center += vec3(-31.0, -1.0 + 1.4 * chew, 15.0) * (bite * PX);
            let tilt = if drink { 0.85 } else { 0.36 + 0.08 * chew };
            let turn = rz(roll - 0.08 * lift + 0.17 * reach + tilt * bite) * rx(-0.20 * reach + 0.16 * drop + 0.27 * bite);
            s.joint(center, turn, |s| carry::object(s, held));
        }
    }
}
