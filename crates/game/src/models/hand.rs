//! First-person models. Only the empty slot draws an arm. Items animate
//! about their own pivot, with +Y along the haft and -Z forward.
use super::{HandPose, Skin, rx, ry, rz, sk};
use crate::render::actors::{Stage, rgb};
use fellspar_core::block::{Tool, id};
use fellspar_core::item::{Use, it, item};
use glam::{Vec3, vec3};

mod bow;
mod carry;
mod empty;
mod relics;
mod drill;
mod tools;

pub(super) const PX: f32 = 1.0 / 64.0;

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

    // The pivot leads the working end into the stroke.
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
        empty::punch(s, at + offset, turn, 0.28 - 0.30 * snap);
        return;
    }

    match kind {
        Use::Tool { tool, tier } => {
            // Stow the handle through the lower right edge with the tip
            // farther right. Start each stroke by pulling back, sweep in,
            // then dip the head slightly on the way out.
            let cut = matches!(tool, Tool::Blade | Tool::Sickle);
            let wind = pulse(t, 0.0, 0.115, 0.29);
            let drive = pulse(t, 0.035, 0.36, 0.75);
            let arc = pulse(t, 0.08, 0.30, 0.60);
            let dip = pulse(t, 0.29, 0.46, 0.715);
            let pivot = match tool {
                Tool::Blade => vec3(40.0, -34.5, -66.0),
                Tool::Pick => vec3(37.0, -29.0, -66.0),
                _ => vec3(40.0, -28.0, -66.0),
            };
            let rest = pivot + offset + vec3(1.0, 2.8, 1.0) * wind;
            let (at, turn) = if cut {
                let (sweep, drop, rake) = if tool == Tool::Sickle { (1.03, 2.4, 0.56) } else { (1.39, 6.5, 0.65) };
                let at = rest + vec3(-18.0, -drop, -2.0) * drive
                    + vec3(-3.0, 0.0, -5.0) * arc - Vec3::Y * (4.0 * dip + drop * pulse(t, 0.425, 0.52, 0.68));
                let bank = -0.51 + roll - 0.035 * wind + sweep * drive + 0.16 * dip;
                let tilt = 0.12 + pitch - 0.045 * wind + rake * arc + 0.12 * dip + 0.46 * lower;
                (at, rz(bank) * rx(-tilt) * ry(0.76 + 0.32 * drive))
            } else {
                let (thrust, sweep, rake) = match tool {
                    Tool::Spade => (10.0, 0.60, 0.71),
                    Tool::Axe => (5.0, 0.83, 0.51),
                    _ => (6.0, 0.73, 0.58),
                };
                let at = rest + vec3(-19.0, 0.0, -thrust) * drive
                    + vec3(-2.0, 1.2, 0.0) * arc - Vec3::Y * (3.4 * dip);
                let bank = -0.40 + roll - 0.025 * wind + sweep * drive + 0.11 * dip;
                let tilt = 0.10 + pitch - 0.10 * wind + rake * arc + 0.20 * drive + 0.46 * lower;
                (at, rz(bank) * rx(-tilt) * ry(0.68 + 0.24 * drive))
            };
            s.held(held, at * PX, turn, |s| match held {
                it::BRIAR_CLEAVER => relics::cleaver(s, t),
                it::CHIME_MAUL => relics::maul(s, t),
                it::BLOOM_REAPER => relics::reaper(s, t),
                it::SOLAR_LANCE => relics::lance(s, t),
                it::EMBER_DRILL => drill::draw(s, t),
                _ => tools::tool(s, tool, tier),
            });
        }
        Use::Bow => {
            let swing = 1.0 - aim;
            let at = vec3(43.0, -23.0, -70.0).lerp(vec3(13.5, -13.0, -77.0), aim) + offset
                + (vec3(1.0, 1.5, 1.0) * lift + vec3(-6.0, 1.0, -6.0) * reach - Vec3::Y * (1.8 * fall)) * swing;
            let turn = rz(-0.23 + roll + 0.17 * reach * swing + 0.055 * follow)
                * ry(-1.43 + 1.72 * aim - 0.19 * follow)
                * rx(0.02 + pitch + 0.12 * aim - 0.19 * reach * swing - 0.075 * follow);
            s.held(held, at * PX, turn, |s| match held {
                it::PRISM_BOW => relics::prism_bow(s, draw),
                _ => bow::bow(s, draw),
            });
        }
        _ if matches!(held, it::HAFT | it::ARROW | id::WICK) => {
            let at = vec3(42.0, -28.5, -66.0) + offset + vec3(1.0, 2.0, 2.0) * lift
                + vec3(-12.0, 2.0, -13.0) * reach - Vec3::Y * (3.0 * fall);
            let turn = rz(-0.35 + roll - 0.04 * lift + 0.80 * snap) * ry(0.50) * rx(-0.2 - pitch - 0.56 * snap);
            s.held(held, at * PX, turn, |s| match held {
                it::ARROW => s.joint(-Vec3::Y * (18.0 * PX), rx(std::f32::consts::FRAC_PI_2), bow::arrow),
                it::HAFT => tools::haft(s, 26),
                _ => {
                    tools::haft(s, 9);
                    s.joint(Vec3::Y * (25.0 * PX), glam::Quat::IDENTITY, |s| s.thing(held, 32.0 * PX));
                }
            });
        }
        _ => {
            let drink = matches!(held, it::STEW | it::TONIC);
            let chew = if drink { 0.0 } else { (p.consume * 24.0).sin() };
            let at = vec3(43.0, -36.0, -66.0) + offset
                + vec3(1.5, 0.5, 2.0) * lift + vec3(-15.5, 6.0, -16.0) * reach
                - Vec3::Y * (2.5 * fall) + vec3(-32.0, 4.0 + 1.4 * chew, 13.0) * bite;
            let tilt = if drink { 0.94 } else { 0.42 + 0.08 * chew };
            let turn = rz(0.065 + roll - 0.08 * lift + 0.13 * snap + tilt * bite)
                * rx(0.12 + pitch - 0.23 * reach + 0.12 * fall + 0.14 * bite);
            carry::object(s, held, at, turn);
        }
    }
}
