//! The floor outline comes from Duel::marks. These moving parts sit inside
//! it, in the local coordinates of each individual arm, jet or impact.

use super::*;

impl Pattern {
    /// Alternate upright and flat links. The simulation already rotates the
    /// whole arm, so no presentation-side guess at sweep direction is needed.
    pub(super) fn chain(&self, s: &mut Stage, length: f32, half: f32) {
        let links = (length / 0.74).round().max(1.0) as usize;
        let pitch = length / links as f32;
        let height = if self.live { 0.72 } else { 0.32 + self.t * 0.4 };
        for i in 0..links {
            let u = (i as f32 + 0.5) / links as f32;
            let col = if u < self.t || self.live { self.highlight } else { self.color };
            let roll = (i % 2) as f32 * FRAC_PI_2 + (self.t * TAU + u * PI).sin() * 0.27;
            s.joint(vec3(0.0, height, u * length), Quat::from_rotation_z(roll), |s| {
                for sign in [-1.0, 1.0] {
                    ember(s, Vec3::X * (sign * 0.19), vec3(0.095, 0.095, pitch * 1.17), self.color);
                    ember(s, Vec3::Z * (sign * pitch * 0.59), vec3(0.46, 0.095, 0.095), col);
                }
            });
        }
        // The spinning weight only reaches the outside of the end cap.
        let tip = vec3(0.0, height, length);
        s.joint(tip, Quat::from_rotation_z(self.t * TAU), |s| {
            soot(s, Vec3::ZERO, Vec3::splat(half * 0.97));
            for i in 0..4 {
                s.joint(Vec3::ZERO, Quat::from_rotation_z(i as f32 * FRAC_PI_2), |s| {
                    ember(s, Vec3::Y * half * 0.48, vec3(0.31, 0.11, 0.68), self.color);
                    ember(s, Vec3::Y * half * 0.72, vec3(0.14, half * 0.43, 0.14), self.highlight);
                });
            }
        });
    }

    /// A fan of distinct jets. The entire length ignites at once, with
    /// short tongues streaming along it so the gaps stay easy to see.
    pub(super) fn bellows(&self, s: &mut Stage, length: f32, half: f32) {
        let n = (length / 1.1).ceil() as usize;
        let step = length / n as f32;
        for i in 0..n {
            let u = (i as f32 + 0.5) / n as f32;
            let z = u * length;
            let phase = (self.t * 3.0 - u * 2.0).rem_euclid(1.0);
            let flare = (phase * PI).sin();
            if !self.live {
                let col = if u < self.t { self.highlight } else { self.color };
                trace(s, vec3(0.0, 0.075, z), vec3(half * (0.25 + flare * 0.52), 0.04, 0.12), col);
                ember(s, vec3(0.0, 0.09, z), vec3(0.08, 0.035, step * 0.68), col);
                if i % 2 == 0 {
                    let spark = vec3(0.0, 0.21 + flare * 0.36, z + step * (phase - 0.5));
                    ember(s, spark, vec3(0.08, 0.12, 0.19), col);
                }
                continue;
            }
            let h = (0.28 + 0.78 * flare) * (1.3 - u * 0.55);
            ember(s, vec3(0.0, 0.11, z), vec3(half * 0.64, 0.16, step), 0xEB3D12);
            let at = vec3(0.0, 0.08, z - 0.28);
            s.joint(at, Quat::from_rotation_x(0.61), |s| {
                ember(s, Vec3::Y * (h * 0.5), vec3(0.34, h, 0.34), self.color);
                ember(s, Vec3::Y * (h * 0.29), vec3(0.19, h * 0.58, 0.39), HOT);
            });
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let p = vec3(side * half * 0.52, h + 0.23, z + step * (phase - 0.5));
            ember(s, p, vec3(0.075, 0.11, 0.19), PEARL);
        }
    }

    /// Two long dies descend into the lanes. In fury, a third square
    /// die lands inside the round mark behind the keeper (length zero).
    pub(super) fn hammer(&self, s: &mut Stage, length: f32, half: f32) {
        let lift = if self.live { 0.0 } else { 2.65 * (1.0 - self.t.powi(3)) };
        let half_x = half * 0.62;
        let half_z = length * 0.5 + half * 0.55;
        let count = (half_z * 2.0).ceil() as usize;
        s.joint(Vec3::Z * (length * 0.5), Quat::IDENTITY, |s| {
            // Thin the bars of a frame that passes close to the eye.
            let gauge = |s: &Stage, at: Vec3| (s.at.transform_point3(at).length() * 0.25).clamp(0.3, 1.0);
            // Slotted plates leave the player a clear line of sight
            // through the falling frame during the wind-up.
            for sign in [-1.0, 1.0] {
                let end = vec3(0.0, lift + 0.21, sign * half_z);
                let k = gauge(s, end);
                ember(s, end, vec3(half_x * 2.0, 0.15 * k, 0.12 * k), self.color);
                for i in 0..count {
                    let z = half_z * ((2 * i + 1) as f32 / count as f32 - 1.0);
                    // Dashes, so a rail passing beside the eye never turns
                    // into a solid band across the view.
                    let at = vec3(sign * half_x, lift + 0.21, z);
                    let k = gauge(s, at);
                    ember(s, at, vec3(0.11 * k, 0.13 * k, half_z * 1.12 / count as f32), self.color);
                    let p = vec3(sign * half_x * 0.76, 0.08, z);
                    trace(s, p, vec3(half_x * 0.72, 0.06, 0.17), self.highlight);
                    if self.live {
                        let h = 0.09 + (self.t * PI).sin() * (0.42 + 0.11 * (i % 4) as f32);
                        let base = p.with_x(sign * half_x * 1.26);
                        ember(s, base + Vec3::Y * (h * 0.5), vec3(0.14, h, 0.14), self.color);
                        ember(s, base + Vec3::Y * h, Vec3::splat(0.11), PEARL);
                    }
                }
            }
            for i in -1..=1 {
                let p = vec3(0.0, lift + 0.22, half_z * 0.68 * i as f32);
                let k = gauge(s, p);
                ember(s, p, vec3(half_x * 2.0, 0.09 * k, 0.12 * k), self.highlight);
            }
        });
    }

    pub(super) fn slag(&self, s: &mut Stage, radius: f32) {
        // A crusted lump, then a short ballistic spray. The small sparks
        // sink to the rim before impact so the tell is visible at eye level.
        if !self.live {
            let h = 0.48 + 8.0 * (1.0 - self.t.powi(3));
            let spin = Quat::from_rotation_y(self.t * TAU) * Quat::from_rotation_x(self.t * PI);
            let crust = skin_layer(Skin::Charcoal);
            s.joint(Vec3::Y * h, spin, |s| {
                // Three knobs of clinker at odd angles around a live seam.
                ember(s, Vec3::ZERO, vec3(0.57, 0.17, 0.6), self.color);
                ember(s, Vec3::ZERO, vec3(0.19, 0.59, 0.62), HOT);
                for (at, span, tilt) in [
                    (vec3(0.05, 0.2, -0.03), vec3(0.63, 0.3, 0.55), 0.31),
                    (vec3(-0.09, -0.19, 0.05), vec3(0.52, 0.33, 0.67), -0.42),
                    (vec3(0.2, -0.04, 0.06), vec3(0.34, 0.49, 0.44), 0.87),
                ] {
                    s.joint(at, Quat::from_rotation_z(tilt) * Quat::from_rotation_y(tilt * 1.7), |s| {
                        s.cube(Vec3::ZERO, span, crust, !0);
                    });
                }
            });
            // The trail thins and cools behind the fall.
            for i in 0..5 {
                let u = i as f32;
                let sway = (self.t * 21.0 + u * 2.1).sin() * 0.07 * u;
                let size = vec3(0.27 - u * 0.045, 0.36, 0.27 - u * 0.045);
                ember(s, vec3(sway, h + 0.43 + u * 0.36, -sway * 0.6), size, if i < 2 { HOT } else { self.color });
            }
        } else {
            let d = radius * (0.32 + 0.58 * (1.0 - self.t));
            ember(s, Vec3::Y * 0.12, vec3(d, 0.14, d), self.color);
        }
        for i in 0..8 {
            let a = i as f32 * TAU / 8.0;
            let (r, h) = if self.live {
                let peak = 1.1 + (i % 3) as f32 * 0.37;
                (radius * (0.1 + self.t * 0.77), 0.21 + peak * 4.0 * self.t * (1.0 - self.t))
            } else {
                (radius * 0.87, 0.22 + 1.68 * (1.0 - self.t))
            };
            let p = vec3(a.sin() * r, h, a.cos() * r);
            ember(s, p, vec3(0.1, 0.23, 0.1), self.color);
            ember(s, p + Vec3::Y * 0.12, Vec3::splat(0.085), self.highlight);
        }
    }
}
