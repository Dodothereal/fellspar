//! Built from the simulation's locked lines and radii. These temporary
//! lights are drawn after terrain and creatures, outside the shadow pass.
//! The hot edge is always the outside of the danger area.

use super::*;
use fellspar_core::{creature::vigil::{Attack, Beat, Duel, Mark}, worldgen::ruins::Ruin};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod kilnheart;
mod siege;
#[cfg(test)]
mod tests;

const HOT: u32 = 0xFFE992;
const PEARL: u32 = 0xFFF9E5;

fn ember(s: &mut Stage, c: Vec3, size: Vec3, color: u32) {
    s.lamp(c, size, skin_layer(Skin::Plain), rgb(color), 1.0);
}

fn soot(s: &mut Stage, at: Vec3, span: Vec3) {
    s.push(at, span, all_faces(skin_layer(Skin::Plain)), rgb(0x26162B), Vec4::ZERO, UNLIT);
}

// Preserve a dark keyline on snow, sunlit brass and emissive mosaics.
// Never use the daylight multiplier for the border.
fn trace(s: &mut Stage, at: Vec3, span: Vec3, color: u32) {
    let edge = span + vec3(0.14, 0.0, 0.14);
    soot(s, at - Vec3::Y * 0.014, edge);
    ember(s, at, span, color);
}

struct Pattern {
    color: u32,
    highlight: u32,
    live: bool,
    t: f32,
    attack: Attack,
}

impl Pattern {
    fn new(d: &Duel, alpha: f32) -> Self {
        let live = d.beat == Beat::Strike;
        let t = d.fraction(alpha);
        let color = match d.attack {
            Attack::Fork | Attack::Dive | Attack::Squall => 0x518FFF,
            Attack::Starfall | Attack::Eclipse => 0xA256FF,
            Attack::Bellfire | Attack::Slag | Attack::Bellows => 0xFF7027,
            Attack::Chains | Attack::Forge => 0x0CD7C5,
            Attack::Undertow | Attack::Drift => 0x17D5EF,
            Attack::Briars | Attack::Spores | Attack::Bloom => 0xF32C89,
            Attack::Shards | Attack::Scissors => 0xD750FF,
            Attack::Sting | Attack::Sundial | Attack::Pincers => 0xFA2C25,
            _ => 0xFF4324,
        };
        let highlight = if live || t > 0.78 { PEARL } else { HOT };
        Self { color, highlight, live, t, attack: d.attack }
    }

    fn ring(&self, s: &mut Stage, inner: f32, outer: f32) {
        let wave = self.attack.is_wave();
        let count = (outer * 6.0).ceil().clamp(16.0, 84.0) as usize;
        let theta = TAU / count as f32;
        let height = if self.live && wave { 0.28 } else { 0.042 };
        let stroke = if self.live { 0.16 } else { 0.095 };
        for i in 0..count {
            let a = theta * i as f32;
            s.joint(Vec3::ZERO, Quat::from_rotation_y(a), |s| {
                let size = |radius: f32| vec3(radius * theta * 1.04, height, stroke);
                let pt = |r| vec3(0.0, height * 0.5, r);
                trace(s, pt(outer - 0.04), size(outer), self.color);
                if inner > 0.12 { trace(s, pt(inner + 0.04), size(inner), self.color); }
                if i % 2 == 0 {
                    let span = outer - inner;
                    let mark = if wave || self.live { 0.74 } else { 0.18 + self.t * 0.62 };
                    let r = outer - span * mark * 0.5;
                    ember(s, vec3(0.0, height + 0.015, r), vec3(0.058, 0.032, span * mark), self.highlight);
                }
                // During impact, teeth erupt only on the hazardous side.
                if self.live && !wave && !matches!(self.attack, Attack::Forge | Attack::Slag) && i % 3 == 0 {
                    let burst = (self.t * PI).sin().max(0.1);
                    let h = burst * if self.attack == Attack::Briars { 1.6 } else { 0.78 };
                    ember(s, vec3(0.0, h * 0.5, outer - 0.32), vec3(0.15, h, 0.15), self.color);
                    ember(s, vec3(0.0, h, outer - 0.32), Vec3::splat(0.095), PEARL);
                }
            });
        }
        if inner <= 0.12 {
            for a in [0.0, FRAC_PI_2] {
                s.joint(Vec3::ZERO, Quat::from_rotation_y(a), |s| {
                    ember(s, vec3(0.0, 0.082, 0.0), vec3(0.08, 0.03, outer * 0.45), self.highlight);
                });
            }
            if self.attack == Attack::Bellfire {
                // A shrinking cage of sparks remains visible from inside
                // the mark even on the edge of a one-block pillar.
                for i in 0..8 {
                    let a = TAU * (i as f32 / 8.0 + self.t * 0.18);
                    let radius = outer * if self.live { 1.0 - self.t } else { 1.0 };
                    let h = if self.live { 3.4 * (1.0 - self.t) } else { 1.85 - self.t };
                    let base = vec3(a.sin(), 0.0, a.cos()) * radius;
                    ember(s, base + Vec3::Y * h, vec3(0.13, 0.19, 0.13), self.highlight);
                    let stem = if self.live { h } else { 0.4 };
                    ember(s, base + Vec3::Y * (h - stem * 0.5), vec3(0.09, stem, 0.09), self.color);
                }
            }
            if self.attack == Attack::Slag { self.slag(s, outer); }
            if self.attack == Attack::Forge { self.hammer(s, 0.0, outer); }
            if self.attack == Attack::Starfall {
                let h = if self.live { 0.2 } else { 0.2 + 11.5 * (1.0 - self.t.powi(3)) };
                s.joint(vec3(0.0, h, 0.0), Quat::from_rotation_y(self.t * TAU), |s| {
                    let size = if self.live { (1.0 - self.t) * 0.88 } else { 0.38 };
                    ember(s, Vec3::ZERO, Vec3::splat(size), PEARL);
                    for i in 1..=7 {
                        let t = i as f32 * 0.135;
                        let p = if self.live { Vec3::Y * 2.1 * t * self.t } else { vec3(0.0, t * 2.4, t * 0.36) };
                        ember(s, p, Vec3::splat(size * (1.0 - t)), self.color);
                    }
                });
            }
            if self.live && self.attack == Attack::Fork {
                // Three branching steps, from cloud to ground.
                for k in 0..9 {
                    let x = if k % 2 == 0 { 0.0 } else { 0.46 };
                    let y = k as f32 * 0.98;
                    ember(s, vec3(x, y + 0.5, 0.0), vec3(0.17, 1.1, 0.17), PEARL);
                    ember(s, vec3(0.23, y + 1.0, 0.0), vec3(0.56, 0.17, 0.17), self.color);
                }
            }
        }
    }

    fn lane(&self, s: &mut Stage, length: f32, half: f32) {
        let narrow = self.attack.is_volley();
        let width = if self.live { 0.16 } else { 0.085 };
        if !narrow {
            let edge = half - width * 0.5;
            for sign in [-1.0, 1.0] {
                trace(s, vec3(sign * edge, 0.027, length * 0.5), vec3(width, 0.046, length), self.color);
            }
            for (end, sign) in [(0.0, -1.0), (length, 1.0)] {
                for j in 0..9 {
                    let a = (j as f32 - 4.0) * PI / 9.0;
                    let p = vec3(a.sin() * edge, 0.027, end + sign * edge * a.cos());
                    s.joint(p, Quat::from_rotation_y(a * sign), |s| {
                        trace(s, Vec3::ZERO, vec3(half * 0.36, 0.046, width), self.color);
                    });
                }
            }
        }
        match self.attack {
            Attack::Chains => return self.chain(s, length, half),
            Attack::Bellows => return self.bellows(s, length, half),
            Attack::Forge => return self.hammer(s, length, half),
            _ => {}
        }
        let count = (length / 1.2).ceil().max(1.0) as usize;
        for i in 0..count {
            let z = (i as f32 + 0.5) * length / count as f32;
            let col = if z < self.t * length || self.live { self.highlight } else { self.color };
            if narrow {
                trace(s, vec3(0.0, 0.04, z), vec3(0.09, 0.04, 0.52), col);
            } else {
                for sign in [-1.0, 1.0] {
                    let r = half.min(1.24);
                    s.joint(vec3(sign * 0.36 * r, 0.065, z), Quat::from_rotation_y(0.46 * sign), |s| {
                        trace(s, Vec3::ZERO, vec3(0.83 * r, 0.036, 0.08), col);
                    });
                }
                if self.live && !self.attack.is_charge() {
                    let h = 0.16 + 0.62 * (PI * self.t).sin();
                    ember(s, vec3(0.0, h * 0.5, z), vec3(0.19, h, 0.19), self.color);
                    ember(s, vec3(0.0, h, z), Vec3::splat(0.12), PEARL);
                }
            }
        }
    }
}

fn telegraph(s: &mut Stage, d: &Duel, eye: DVec3, alpha: f32) {
    let pattern = Pattern::new(d, alpha);
    // Volleys are live physical projectiles. Only the next salvo needs
    // floor markings, and only until the instant it leaves the creature.
    if pattern.live && d.attack.is_volley() &&
        (d.attack != Attack::Spores || pattern.t > 2.0 / 3.0) { return; }
    d.marks(alpha, |m| {
        let lift = Vec3::Y * 0.022;
        match m {
            Mark::Line { a, b, half } => {
                let delta = (b - a).as_vec3();
                let q = Quat::from_rotation_y(delta.x.atan2(delta.z));
                s.at = Mat4::from_rotation_translation(q, (a - eye).as_vec3() + lift);
                pattern.lane(s, delta.length(), half as f32);
            }
            Mark::Ring { at, inner, outer } => {
                s.at = Mat4::from_translation((at - eye).as_vec3() + lift);
                pattern.ring(s, inner as f32, outer as f32);
            }
        }
    });
}

/// Crystal knives, thorn darts and glowing spore clusters share a swept
/// projectile body but read differently in motion and against dark stone.
pub(super) fn missile(s: &mut Stage, c: &Creature, rel: Vec3, owner: Kind) {
    let dir = c.vel.as_vec3().normalize_or(Vec3::Z);
    s.at = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, dir), rel);
    let color = match owner {
        Kind::Glasswing => 0xFF62DE,
        Kind::Elderbloom => 0x8EFF4E,
        _ => 0xE08B37,
    };
    s.joint(Vec3::ZERO, Quat::from_rotation_z(c.age * 11.0), |s| {
        let bloom = owner == Kind::Elderbloom;
        ember(s, Vec3::ZERO, if bloom { Vec3::splat(0.23) } else { vec3(0.12, 0.12, 0.48) }, color);
        for i in 0..4 {
            s.joint(Vec3::ZERO, Quat::from_rotation_z(i as f32 * FRAC_PI_2), |s| {
                ember(s, vec3(0.12, 0.0, -0.07), vec3(0.08, 0.07, 0.19), PEARL);
            });
        }
    });
    for i in 1..=4 {
        let scale = 0.115 - i as f32 * 0.019;
        ember(s, Vec3::NEG_Z * (i as f32 * 0.22 + 0.15), Vec3::splat(scale), color);
    }
}


fn beacon(s: &mut Stage, rel: Vec3, color: u32, clock: f32, bars: usize) {
    let bob = (clock * 3.8).sin() * 0.075;
    let at = rel + Vec3::Y * (1.54 + bob);
    s.at = Mat4::from_rotation_translation(Quat::from_rotation_y(clock * 1.65), at);
    if bars == 0 {
        for i in 0..4 {
            s.joint(Vec3::ZERO, Quat::from_rotation_y(i as f32 * FRAC_PI_2), |s| {
                for j in 0..3 {
                    let k = j as f32 * 0.075;
                    ember(s, vec3(0.0, k, 0.11 + k), Vec3::splat(0.087), color);
                }
            });
        }
        ember(s, Vec3::Y * 0.12, Vec3::splat(0.13), PEARL);
    } else {
        s.at = Mat4::from_translation(at);
        for i in 0..bars {
            let h = 0.31 + (clock * 8.0 + i as f32).sin() * 0.09;
            let u = (i as f32 - (bars - 1) as f32 * 0.5) * 0.135;
            s.joint(Vec3::ZERO, Quat::from_rotation_y(rel.x.atan2(rel.z)), |s| {
                ember(s, vec3(u, h * 0.5, 0.0), vec3(0.085, h, 0.085), color);
                ember(s, vec3(u, h + 0.06, 0.0), Vec3::splat(0.077), PEARL);
            });
        }
    }
}

pub(super) fn draw(stage: &mut Stage, sim: &Sim, scene: &Scene, alpha: f32) {
    let relative = |(x, y, z): (i32, i32, i32)| (DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5) - scene.eye).as_vec3();
    stage.light = Vec4::ONE;
    if let Some(battle) = &sim.siege {
        siege::draw(stage, sim, battle, scene.eye, alpha);
    }
    for c in &sim.creatures {
        if let Some(d) = &c.vigil && !c.dead && d.home.distance_squared(scene.eye) < 70.0 * 70.0 {
            telegraph(stage, d, scene.eye, alpha);
        }
    }
    if let Some(t) = &sim.trial {
        if let Some(p) = t.next_lamp() { beacon(stage, relative(p), HOT, scene.clock, 0); }
        if t.site.kind == Ruin::Songwell && let Some(n) = t.playing() && let Some(p) = t.site.keys().nth(n) {
            let tint = [0xFFBB35, 0x32E9FF, 0xFF529B, 0x85F34D][n];
            beacon(stage, relative(p), tint, scene.clock, n + 1);
        }
    }
    stage.at = Mat4::IDENTITY;
    stage.flags = 0;
}
