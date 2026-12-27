//! Local steering at the boundaries between air, land and water.

use super::{Creature, DVec3, Kind, Mood, Scene, World, angle, heading, id, reg};
use crate::{chunk::{Y_MAX, Y_MIN}, mesh::fluid_in, physics::fluid_top};

fn water(w: &World, p: DVec3) -> bool {
    let c = p.floor().as_ivec3();
    fluid_top(w, c.x, c.y, c.z).is_some_and(|(f, top)| f == id::WATER && top > p.y)
}

/// Look along eight short spokes, nearest cells first. Only used when a
/// swimmer is stranded or a land animal finds itself in water.
fn refuge(w: &World, p: DVec3, aquatic: bool) -> Option<DVec3> {
    let c = p.floor().as_ivec3();
    for r in 1..=6 {
        for (dx, dz) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, r), (r, -r), (-r, -r)] {
            let (x, z) = (c.x + dx, c.z + dz);
            if !w.ready(x, z) {
                continue;
            }
            let safe = if aquatic {
                (0..=2).any(|d| fluid_in(w.get(x, c.y - d, z)) == Some(id::WATER))
            } else {
                (0..=1).any(|d| {
                    let feet = w.get(x, c.y + d, z);
                    reg().solid(w.get(x, c.y + d - 1, z)) && !reg().solid(feet) && fluid_in(feet).is_none()
                        && !reg().solid(w.get(x, c.y + d + 1, z))
                })
            };
            if safe {
                return Some(DVec3::new(x as f64 + 0.5 - p.x, 0.0, z as f64 + 0.5 - p.z).normalize_or_zero());
            }
        }
    }
    None
}

impl Creature {
    pub(super) fn seek_bank(&mut self, w: &World, dir: DVec3, phase: u64, depth: f64) -> DVec3 {
        if dir != DVec3::ZERO && !phase.is_multiple_of(8) {
            return dir;
        }
        let surface = self.pos.with_y((self.pos.y + depth).ceil());
        let course = refuge(w, surface, false).unwrap_or_else(|| if dir == DVec3::ZERO { heading(self.yaw) } else { dir });
        if !matches!(self.mood, Mood::Panic { .. }) {
            self.mood = Mood::Roam { heading: angle(course.x as f32, -course.z as f32) };
            self.mull = 1.25;
        }
        course
    }

    pub(super) fn swim(&mut self, s: &Scene, mut dir: DVec3, pace: f64, wet: Option<(u16, f64)>, shove: DVec3) {
        let w = s.world;
        if !matches!(wet, Some((id::WATER, _))) {
            // Fall normally. A stranded fish can flop back into a nearby pool,
            // but never propels itself through the air looking for one.
            if self.contact.floor {
                self.vel = DVec3::ZERO;
                if s.tick.wrapping_add(self.appearance as u64).is_multiple_of(8)
                    && let Some(d) = refuge(w, self.pos, true)
                {
                    self.vel = d * 2.8 + DVec3::Y * 4.6;
                }
            }
            self.vel.y -= 18.0 * s.dt;
            return;
        }

        let ray = self.kind == Kind::Ribbonray;
        let reach = (pace * 0.5).max(if ray { 1.2 } else { 0.8 });
        // Generated water can extend into the unlit streaming border, where
        // creatures stop ticking. Treat it as a bank until the column is ready.
        let open = |p: DVec3| w.ready(p.x.floor() as i32, p.z.floor() as i32) && water(w, p);
        let clear = |d: DVec3| open(self.pos + d * reach + DVec3::Y * 0.12);
        if dir != DVec3::ZERO && (!clear(dir) || self.contact.wall) {
            let side = DVec3::new(-dir.z, 0.0, dir.x) * if self.appearance & 2 == 0 { 1.0 } else { -1.0 };
            dir = [side, -side, -dir].into_iter().find(|&d| clear(d)).unwrap_or(DVec3::ZERO);
            if dir != DVec3::ZERO && !matches!(self.mood, Mood::Panic { .. }) {
                self.mood = Mood::Roam { heading: angle(dir.x as f32, -dir.z as f32) };
            }
        }
        // Rays skim the bed. Fins can weave up through the whole water column.
        let mut rise = if ray { 0.32 * (self.clock() * 0.9).sin() as f64 } else { 0.55 * (self.clock() * 1.8).sin() as f64 };
        let crown = self.kind.traits().body.height + 0.16;
        if !water(w, self.pos + DVec3::Y * crown) {
            rise = -0.65;
        } else if !water(w, self.pos - DVec3::Y * if ray { 0.45 } else { 0.2 }) {
            rise = 0.55;
        } else if ray && water(w, self.pos - DVec3::Y * 1.5) {
            rise -= 0.65;
        }
        let goal = (dir * pace).with_y(rise);
        let response = if ray { 2.4 } else { 4.8 };
        self.vel += (goal - self.vel) * (response * s.dt).min(1.0) + shove * s.dt * 6.0;

        // A tight turn, a shove or knockback can outrun the look-ahead. Also
        // guard the actual step, including an oblique crossing of a bank.
        let next = self.pos + self.vel * s.dt;
        if !open(next.with_y(self.pos.y)) {
            self.vel.x = 0.0;
            self.vel.z = 0.0;
        }
        if self.vel.y > 0.0 && !water(w, self.pos + self.vel * s.dt + DVec3::Y * 0.3) {
            self.vel.y = 0.0;
        }
    }

    pub(super) fn flight(&mut self, s: &Scene, mut dir: DVec3, pace: f64, shove: DVec3) {
        let w = s.world;
        let bird = self.kind == Kind::Sailwing;
        let here = self.pos.floor().as_ivec3();
        let ahead = (self.pos + dir * if bird { 4.0 } else { 1.0 }).floor().as_ivec3();
        if self.contact.wall || !w.ready(ahead.x, ahead.z) {
            let h = self.yaw + if self.appearance & 2 == 0 { 2.1 } else { -2.1 };
            dir = heading(h);
            if !matches!(self.mood, Mood::Panic { .. }) {
                self.mood = Mood::Roam { heading: h };
            }
        }
        let mut rise = if bird {
            // Start climbing before the ridge, then glide down the far side.
            // Over the void between islands hold altitude.
            let sky = w.sky_at(here.x, here.z).max(w.sky_at(ahead.x, ahead.z));
            if sky <= Y_MIN + 1 {
                0.0
            } else {
                let target = sky as f64 + 8.0 + 2.6 * (self.clock() * 0.42).sin() as f64;
                ((target.min((Y_MAX - 2) as f64) - self.pos.y) * 0.9).clamp(-2.2, 3.5)
            }
        } else {
            // A moth stays below a canopy. Water and foliage count as floor.
            let low = (1..=2).any(|d| {
                let block = w.get(here.x, here.y - d, here.z);
                reg().solid(block) || fluid_in(block).is_some()
            });
            let lift = if low { 0.72 } else if w.sky_at(here.x, here.z) <= Y_MIN + 1 { 0.0 } else { -0.62 };
            lift + 0.55 * (self.clock() * 2.6).sin() as f64
        };
        if self.in_fluid || self.contact.floor || self.contact.wall || matches!(self.mood, Mood::Panic { .. }) {
            rise = rise.max(if bird { 3.5 } else { 1.6 });
        }
        if self.contact.ceiling || self.pos.y > (Y_MAX - 2) as f64 {
            rise = -1.1;
        }
        let goal = (dir * pace).with_y(rise);
        self.vel += (goal - self.vel) * ((if bird { 2.1 } else { 4.0 }) * s.dt).min(1.0) + shove * s.dt * 6.0;
        // Even after beginning the turn, inertia can carry a flyer across
        // the streaming edge. Brake horizontally and finish the turn here.
        let next = (self.pos + self.vel * s.dt).floor().as_ivec3();
        if !w.ready(next.x, next.z) {
            self.vel.x = 0.0;
            self.vel.z = 0.0;
        }
    }
}
