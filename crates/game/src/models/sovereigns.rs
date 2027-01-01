//! The three great guardians. Geometry is in blocks, facing -Z. Decide
//! detail at the root so both sides of a moving creature change together.
use super::*;

mod elderbloom;
mod stormcrown;
mod sunspindle;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
struct Detail {
    near: bool,
    far: bool,
}

pub(super) fn draw(s: &mut Stage, k: Kind, p: &Pose) {
    let detail = Detail { near: close(s), far: s.distance_squared() >= 64.0 * 64.0 };
    match k {
        Kind::Elderbloom => elderbloom::draw(s, p, detail),
        Kind::Sunspindle => sunspindle::draw(s, p, detail),
        Kind::Stormcrown => stormcrown::draw(s, p, detail),
        _ => unreachable!("only sovereigns have this rig"),
    }
}

// The duel clock resets windup on the first strike tick. Carry the last
// brace into the rising lunge, then let the trailing motion take over.
fn windup(p: &Pose) -> f32 {
    let brace = if p.lunge > p.follow { p.ready } else { 0.0 };
    (p.windup * (1.0 - p.lunge)).max(brace.min(1.0 - p.lunge))
}

const HIDE: Cladding = Cladding::husk(1.25);
const BRASSWORK: Cladding = Cladding::plate(1.25);

fn block(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    HIDE.block(s, at, size, color);
}

fn lit(s: &mut Stage, at: Vec3, size: Vec3, color: u32, light: f32) {
    HIDE.lit(s, at, size, color, light);
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let start = ((a >> shift) & 255) as f32;
        let end = ((b >> shift) & 255) as f32;
        ((start + (end - start) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}
