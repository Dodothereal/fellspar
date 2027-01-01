//! The three lesser guardians. Choose detail at the root so a weapon
//! swinging across a distance threshold can't change the rest of the rig.
use super::*;

mod bellkeeper;
mod glasswing;
mod thornback;

#[derive(Clone, Copy)]
struct Detail {
    near: bool,
    far: bool,
}

pub(super) fn draw(s: &mut Stage, k: Kind, p: &Pose) {
    let detail = Detail { near: close(s), far: s.distance_squared() >= 60.0 * 60.0 };
    match k {
        Kind::Thornback => thornback::draw(s, p, detail),
        Kind::Glasswing => glasswing::draw(s, p, detail),
        Kind::Bellkeeper => bellkeeper::draw(s, p, detail),
        _ => unreachable!("not a sentinel"),
    }
}

// The guards share one scale. Only the Bellkeeper wears forged armour.
const HORN: Cladding = Cladding::husk(1.5);
const HAIR: Cladding = Cladding { skin: Skin::Coat, density: 1.5 };
const ARMOUR: Cladding = Cladding::plate(1.5);

fn block(s: &mut Stage, center: Vec3, size: Vec3, color: u32) {
    HORN.block(s, center, size, color);
}

fn glow(s: &mut Stage, center: Vec3, size: Vec3, color: u32, strength: f32) {
    HORN.lit(s, center, size, color, strength);
}

// The tell clock clears on the first frame of the strike. Carry the
// cocked pose through the upswing until the delayed follow-through.
fn windup(p: &Pose) -> f32 {
    let release = if p.lunge > p.follow { p.ready } else { 0.0 };
    p.windup.max(release).min(1.0 - p.lunge)
}

// Palette entries are RGB, before packing for the actor shader.
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let start = ((a >> shift) & 255) as f32;
        let end = ((b >> shift) & 255) as f32;
        ((start + (end - start) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[cfg(test)]
mod tests;
