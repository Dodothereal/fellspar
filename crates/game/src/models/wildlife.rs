//! Small shared pieces of the land animals' gait. Local forward is -Z.
use super::{O, Pose, Stage, TAU, Vec3, vec3};
use glam::Mat4;

pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth rise, a brief hold, then a slower release.
pub(super) fn pulse(t: f32, up: f32, hold: f32, end: f32) -> f32 {
    if t >= end || t <= 0.0 { return 0.0 }
    ease(t / up) * ease((end - t) / (end - hold))
}

pub(super) struct Gait {
    phase: f32,
    travel: Vec3,
    stance: f32,
    weight: f32,
    /// Shift over the supporting leg, then pass the pelvis over that foot.
    pub sway: f32,
    pub drive: f32,
    pub rise: f32,
}

impl Gait {
    /// Stance is the fraction of a cycle spent bearing weight. Keeping the
    /// period in blocks lets the pace change without rephasing the feet.
    pub fn new(p: &Pose, length: f32, stance: f32) -> Self {
        let cycles = p.stride / length + (p.seed >> 16) as f32 / 65536.0;
        let phase = cycles - cycles.floor();
        let weight = ease(p.pace * 3.0) * (1.0 - p.air);
        let axis = if p.track == glam::Vec2::ZERO { Vec3::Z } else { vec3(p.track.x, 0.0, p.track.y) };
        let (sway, drive) = ((phase + 0.25 - stance * 0.5) * TAU).sin_cos();
        Self { phase, stance, weight, travel: axis * length, sway: sway * weight, drive: drive * weight, rise: sway * sway * weight }
    }

    /// The planted foot moves back one block per block travelled. The
    /// return arc matches that velocity at both ends. Roll the toe down
    /// just after lift, then up on approach, always flat during support.
    pub fn foot(&self, offset: f32, lift: f32) -> (Vec3, f32) {
        self.timed_foot(offset, lift, 0.0)
    }

    pub fn timed_foot(&self, offset: f32, lift: f32, advance: f32) -> (Vec3, f32) {
        let t = (self.phase + offset + advance).fract();
        let u = ((t - self.stance) / (1.0 - self.stance)).max(0.0);
        let arch = 4.0 * u * (1.0 - u);
        let swing = arch * arch * self.weight;
        // Advance the return, not the planted point. Otherwise a hound
        // changing pace slides a rear paw while it's bearing weight.
        let sweep = t - advance - self.stance * 0.5 - u * u * (3.0 - 2.0 * u);
        let d = self.travel * (sweep * self.weight) + Vec3::Y * (lift * swing);
        (d, (2.0 * u - 1.0) * swing)
    }

    pub fn step(&self, offset: f32, lift: f32) -> Vec3 {
        self.foot(offset, lift).0
    }

    pub fn three_beats(&self) -> f32 {
        (self.phase * TAU * 3.0).sin() * self.weight
    }
}

/// Knee of two equal-length segments. The offset is perpendicular to
/// the hip-ankle line even during a sidestep or a shift of the pelvis.
pub(super) fn bend(hip: Vec3, ankle: Vec3, reach: f32) -> Vec3 {
    let d = hip - ankle;
    let offset = ((reach * reach - 0.25 * d.length_squared()).max(0.0) / (d.y * d.y + d.z * d.z)).sqrt();
    (hip + ankle) * 0.5 + vec3(0.0, -d.z, d.y) * offset.copysign(reach)
}

/// Span two moving joints with a single box.
pub(super) fn limb(s: &mut Stage, a: Vec3, b: Vec3, width: f32, depth: f32, layer: u32, tint: u32) {
    span(s, a, b, width, depth, |s, size| s.cube(O, size, layer, tint));
}

/// The frame of a limb, for a caller with its own surface.
pub(super) fn span(s: &mut Stage, a: Vec3, b: Vec3, width: f32, depth: f32, part: impl FnOnce(&mut Stage, Vec3)) {
    let v = a - b;
    let mut length = v.length();
    // Shortest rotation from +Y, written directly as box axes.
    let d = v / length;
    let (x, z) = if d.x == 0.0 {
        (Vec3::X, vec3(0.0, -d.z, d.y))
    } else {
        let k = 1.0 / (1.0 + d.y);
        let cross = -d.x * d.z * k;
        (vec3(1.0 - d.x * d.x * k, -d.x, cross), vec3(cross, -d.z, 1.0 - d.z * d.z * k))
    };
    // At full compression a broad, tilted shin can protrude below the
    // sole. Shorten it along its own axis, keeping the knee end fixed.
    let below = (d.x.abs() * width + d.z.abs() * depth) * 0.5 - b.y;
    if below > 0.0 && d.y > 0.0 {
        length -= below / d.y;
    }
    let parent = s.at;
    s.at = parent * Mat4::from_cols(x.extend(0.0), d.extend(0.0), z.extend(0.0), (a - d * (0.5 * length)).extend(1.0));
    part(s, vec3(width, length, depth));
    s.at = parent;
}

/// Trim a tilted square shank along its axis so its lowest corner, rather
/// than the middle of the end face, touches the ground.
pub(super) fn point(s: &mut Stage, knee: Vec3, tip: Vec3, width: f32, layer: u32, tint: u32) {
    let d = knee - tip;
    let trim = width * 0.5 * (d.x.abs() + d.z.abs()) / d.y;
    limb(s, knee, tip + d.normalize() * trim, width, width, layer, tint);
}

#[cfg(test)]
mod review;
#[cfg(test)]
mod tests;
