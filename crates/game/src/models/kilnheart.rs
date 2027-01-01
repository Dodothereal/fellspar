//! Kilnheart, the walking furnace of the Ember Siege. The shell rocks
//! between planted crab legs. Both hammer shoes have their own floor
//! contacts, independent of the pitch and roll of the boiler.
use super::*;

mod body;
mod hammers;
mod legs;
mod stacks;
#[cfg(test)]
mod preview;
#[cfg(test)]
mod tests;

const SOOT: u32 = 0x191521;
const IRON: u32 = 0x322936;
const STEEL: u32 = 0x514555;
const OXIDE: u32 = 0x743228;
const COPPER: u32 = 0xBE673E;
const BRONZE: u32 = 0xCE8E4B;
const GOLD: u32 = 0xFFD383;
const GLAZE: u32 = 0x236C61;
const JADE: u32 = 0x4BAF90;
const MINT: u32 = 0x90FFE2;
const COAL: u32 = 0xE53B16;
const LAVA: u32 = 0xFF7913;
const HONEY: u32 = 0xFFBA24;

struct Kiln<'a> {
    p: &'a Pose,
    gait: Gait,
    near: bool,
    far: bool,
    raise: f32,
    hit: f32,
    fury: f32,
    heat: f32,
    draft: f32,
}

pub(super) fn draw(s: &mut Stage, p: &Pose) {
    // When the tell is over, ready still describes the raised part of
    // the stroke. Don't let it wind the arms up a second time on recovery.
    let hit = p.lunge;
    let cocked = if hit > p.follow { p.ready } else { 0.0 };
    let raise = p.windup.max(cocked).min(1.0 - hit);
    let fury = ease(p.fury);
    let draft = (p.age * 2.14).sin();
    let heat = 0.33 + 0.086 * draft + 0.303 * fury + 0.384 * raise + 0.247 * p.follow;
    let kiln = Kiln {
        p, gait: Gait::new(p, 2.286, 0.643),
        near: close(s), far: s.distance_squared() >= 64.0 * 64.0,
        raise, hit, fury, heat, draft,
    };
    let g = &kiln.gait;
    let heave = 0.104 * g.rise + 0.038 * draft + 0.154 * raise - 0.263 * hit - 0.093 * p.follow;
    let center = vec3(-0.109 * g.sway, 2.338 + heave, 0.088 * raise - 0.237 * hit + 0.094 * p.recoil);
    let pitch = 0.038 * g.drive + 0.121 * raise - 0.157 * hit + 0.093 * p.recoil;
    let turn = ry(0.082 * g.sway - 0.096 * raise + 0.144 * (hit - p.follow)) * rz(0.049 * g.sway) * rx(pitch);
    kiln.legs(s, center, turn);
    s.joint(center, turn, |s| {
        kiln.shell(s);
        kiln.furnace(s);
    });
    for side in [-1.0, 1.0] {
        let shoulder = center + turn * vec3(1.468 * side, 0.338, -0.398);
        kiln.arm(s, shoulder, side);
    }
    // Draw the loose cinders last, beyond all the rigid pieces.
    s.joint(center, turn, |s| kiln.stacks(s));
}

const FORGED: Cladding = Cladding::plate(1.0);
const HORN: Cladding = Cladding::husk(1.0);

fn block(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    FORGED.block(s, at, size, color);
}

fn lit(s: &mut Stage, at: Vec3, size: Vec3, color: u32, light: f32) {
    FORGED.lit(s, at, size, color, light);
}
