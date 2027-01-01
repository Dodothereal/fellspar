//! Moonwake, the celestial whale of Starfall Palace. Only the head and
//! rib cage ride the root rotation. The long extremities follow in world
//! space, so pitching into a dive can't drive a fluke through the floor.
use super::*;

mod body;
mod fins;
mod sky;
#[cfg(test)]
mod tests;

const NIGHT: u32 = 0x141439;
const DEEP: u32 = 0x29216A;
const GOLD: u32 = 0xFFB32C;
const AMBER: u32 = 0xB75A22;
const LEMON: u32 = 0xFFE694;
const SNOW: u32 = 0xF5FDFF;
const POLARIS: u32 = 0xDEFFFF;

struct Whale<'a> {
    p: &'a Pose,
    near: bool,
    far: bool,
    beat: f32,
    breath: f32,
    wind: f32,
    dive: f32,
    release: f32,
    call: f32,
    roll: f32,
    pitch: f32,
    // Midnight spreads through the hide as the star is eclipsed.
    back: u32,
    flank: u32,
    violet: u32,
    belly: u32,
    ice: u32,
    fire: u32,
}

pub(super) fn draw(s: &mut Stage, p: &Pose) {
    // The tell expires as the attack clock starts. Keep the last intake
    // through the rising lunge, never replay it during the recovery.
    let brace = if p.lunge > p.follow { p.ready } else { 0.0 };
    let wind = ease(p.windup.max(brace).min(1.0 - p.lunge));
    let dive = p.lunge;
    let release = (p.follow - dive).max(0.0);
    let beat = p.age * 1.68 + p.stride * 0.285;
    let breath = (p.age * 1.354).sin();
    let glide = (beat - 0.67).sin();
    let roll = (0.058 * (beat * 0.51).sin() + 0.111 * p.track.x * p.pace - 0.077 * p.recoil).clamp(-0.15, 0.15);
    let pitch = (p.pitch * 0.42 + 0.043 * beat.cos() + 0.203 * wind - 0.255 * dive
        + 0.263 * release + 0.078 * p.recoil).clamp(-0.266, 0.254);
    let heave = 0.081 * glide + 0.121 * wind + 0.052 * breath + 0.076 * ease((pitch.abs() - 0.122) * 7.5);
    let center = vec3(0.0, 2.101 + heave, 0.118 * wind - 0.456 * dive + 0.094 * p.recoil);
    let frame = rz(roll) * rx(pitch);
    let song = pulse(p.age % 12.6 - 4.7, 0.83, 1.23, 2.52) * (1.0 - p.pace.min(1.0));
    let whale = Whale {
        p,
        near: close(s),
        far: s.distance_squared() >= 64.0 * 64.0,
        beat, breath, wind, dive, release, roll, pitch,
        call: (0.48 * song).max(wind).max(0.69 * p.follow),
        back: mix(0x2D4274, 0x171339, p.fury),
        flank: mix(0x3D5489, 0x251354, p.fury),
        violet: mix(0x8266AF, 0xAC439A, p.fury),
        belly: mix(0xB2D7DE, 0x9B8AD7, p.fury),
        ice: mix(0x40EFEE, 0xFFA6E4, p.fury),
        fire: mix(0x62CDFF, 0xFF782B, p.fury),
    };
    s.joint(center, frame, |s| {
        whale.chest(s);
        whale.head(s);
        whale.crown(s);
    });
    for side in [-1.0, 1.0] {
        let shoulder = center + frame * vec3(1.735 * side, -0.164, -0.327);
        whale.pectoral(s, shoulder, side);
    }
    whale.tail(s, center + frame * vec3(0.0, 0.033, 1.618));
    whale.orrery(s, center + frame * vec3(0.0, 1.421, 0.795));
}

const HIDE: Cladding = Cladding::husk(1.0);

fn block(s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
    HIDE.block(s, at, size, color);
}

fn lit(s: &mut Stage, at: Vec3, size: Vec3, color: u32, strength: f32) {
    HIDE.lit(s, at, size, color, strength);
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        ((x + (y - x) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}
