//! The wanderer: movement, senses and survival.

use crate::block::id;
use crate::inventory::Inventory;
use crate::item::{Stack, Use};
use crate::physics::{self, Body, Contact};
use crate::world::World;
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub const BODY: Body = Body { half: 0.3, height: 1.8, step: 0.6 };
const CROUCH: Body = Body { half: 0.3, height: 1.5, step: 0.6 };
pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_VIGOR: f32 = 20.0;
pub const MAX_BREATH: f32 = 14.0;
pub const REACH: f64 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    /// Gather, craft and survive.
    Wander,
    /// Build freely.
    Shape,
}

/// What the person at the keyboard wants this instant.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    pub forward: f64,
    pub strafe: f64,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub pos: DVec3,
    #[serde(skip)]
    pub last: DVec3,
    #[serde(skip)]
    pub vel: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub vigor: f32,
    #[serde(skip)]
    pub breath: f32,
    pub pack: Inventory,
    pub gear: [Stack; 3],
    pub held: usize,
    pub mode: Mode,
    pub flying: bool,
    pub spawn: DVec3,
    #[serde(skip)]
    pub contact: Contact,
    #[serde(skip)]
    pub sneaking: bool,
    #[serde(skip)]
    pub sprinting: bool,
    /// Fluid around the body and around the eyes.
    #[serde(skip)]
    pub wading: Option<u16>,
    #[serde(skip)]
    pub eyes_in: Option<u16>,
    #[serde(skip)]
    pub peak: f64,
    /// Seconds of red vignette left.
    #[serde(skip)]
    pub hurt: f32,
    #[serde(skip)]
    pub dead: bool,
    /// Metres walked, for footsteps and view bob.
    #[serde(skip)]
    pub stride: f32,
    #[serde(skip)]
    heal: f32,
    #[serde(skip)]
    scratch: Vec<(DVec3, DVec3)>,
}

impl Player {
    pub fn new(pos: DVec3, mode: Mode) -> Player {
        Player {
            pos,
            last: pos,
            vel: DVec3::ZERO,
            yaw: 0.6,
            pitch: -0.08,
            health: MAX_HEALTH,
            vigor: MAX_VIGOR,
            breath: MAX_BREATH,
            pack: Inventory::default(),
            gear: [Stack::EMPTY; 3],
            held: 0,
            mode,
            flying: false,
            spawn: pos,
            contact: Contact::default(),
            sneaking: false,
            sprinting: false,
            wading: None,
            eyes_in: None,
            peak: pos.y,
            hurt: 0.0,
            dead: false,
            stride: 0.0,
            heal: 0.0,
            scratch: Vec::new(),
        }
    }

    pub fn body(&self) -> Body {
        if self.sneaking && !self.flying { CROUCH } else { BODY }
    }
    pub fn eye_height(&self) -> f64 {
        if self.sneaking && !self.flying { 1.32 } else { 1.62 }
    }
    pub fn eye(&self) -> DVec3 {
        self.pos + DVec3::Y * self.eye_height()
    }
    pub fn look(&self) -> DVec3 {
        let (sy, cy) = (self.yaw as f64).sin_cos();
        let (sp, cp) = (self.pitch as f64).sin_cos();
        DVec3::new(sy * cp, sp, -cy * cp)
    }
    pub fn holding(&self) -> Stack {
        self.pack.slots[self.held]
    }

    /// Share of damage that gear turns aside.
    pub fn guard(&self) -> f32 {
        self.gear.iter().filter(|s| !s.is_empty()).map(|s| if let Use::Wear { guard, .. } = s.def().does { guard } else { 0.0 }).fold(0.0, |a, g| a + g).min(0.8)
    }

    /// Lose health. Returns `true` if the blow landed.
    pub fn harm(&mut self, power: f32, armoured: bool) -> bool {
        if self.mode == Mode::Shape || self.dead || self.hurt > 0.3 {
            return false;
        }
        let cut = if armoured { 1.0 - self.guard() } else { 1.0 };
        self.health -= power * cut;
        self.hurt = 0.6;
        if armoured {
            for g in &mut self.gear {
                if !g.is_empty() {
                    g.wear += 1;
                    if g.wear >= g.def().wear {
                        *g = Stack::EMPTY;
                    }
                }
            }
        }
        if self.health <= 0.0 {
            self.health = 0.0;
            self.dead = true;
        }
        true
    }

    /// Move for `dt` seconds. Returns how far the player fell if they landed.
    pub fn travel(&mut self, w: &World, want: Intent, dt: f64) -> Option<f64> {
        self.last = self.pos;
        if !w.ready(self.pos.x.floor() as i32, self.pos.z.floor() as i32) {
            // Hold still until the ground exists.
            self.vel = DVec3::ZERO;
            return None;
        }
        if self.sneaking && !want.sneak {
            // Only stand up where there is headroom.
            self.sneaking = BODY.stuck(w, self.pos);
        } else {
            self.sneaking = want.sneak && !self.flying;
        }
        let body = self.body();
        let wet = body.fluid(w, self.pos);
        self.wading = wet.map(|f| f.0);
        let e = self.eye();
        self.eyes_in = physics::fluid_top(w, e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32).filter(|f| f.1 > e.y).map(|f| f.0);
        let climbing = !self.flying && physics::climbable(w, self.pos);

        let (sy, cy) = (self.yaw as f64).sin_cos();
        let ahead = DVec3::new(sy, 0.0, -cy);
        let right = DVec3::new(cy, 0.0, sy);
        let mut dir = ahead * want.forward + right * want.strafe;
        if dir.length_squared() > 1.0 {
            dir = dir.normalize();
        }
        self.sprinting = want.sprint && want.forward > 0.1 && !self.sneaking && (self.vigor > 3.0 || self.mode == Mode::Shape);

        if self.flying {
            let speed = if self.sprinting { 38.0 } else { 11.0 };
            let up = want.jump as i32 as f64 - want.sneak as i32 as f64;
            let goal = dir * speed + DVec3::Y * up * speed * 0.8;
            self.vel += (goal - self.vel) * (9.0 * dt).min(1.0);
            self.peak = self.pos.y;
        } else {
            let mut speed = if self.sneaking {
                1.5
            } else if self.sprinting {
                6.3
            } else {
                4.4
            };
            let grip;
            if let Some((f, depth)) = wet {
                let thick = if f == id::EMBERFLOW { 0.35 } else { 0.62 };
                speed *= thick;
                grip = 6.0;
                // Buoyancy: sink slowly, rise while jumping.
                let lift = if want.jump { if depth > 0.5 { 13.0 } else { 4.0 } } else { -7.0 };
                self.vel.y += lift * dt;
                self.vel.y *= 1.0 - (3.2 * dt).min(1.0);
                if want.jump && self.contact.wall && depth < 1.1 {
                    // Haul out over a bank.
                    self.vel.y = 6.2;
                }
                self.peak = self.pos.y;
            } else if climbing {
                grip = 12.0;
                let up = if want.jump || (want.forward > 0.1 && self.contact.wall) {
                    2.9
                } else if want.sneak {
                    0.0
                } else {
                    -2.6
                };
                self.vel.y += (up - self.vel.y) * (14.0 * dt).min(1.0);
                self.peak = self.pos.y;
            } else {
                self.vel.y -= 28.0 * dt;
                self.vel.y = self.vel.y.max(-70.0);
                if self.contact.floor {
                    grip = 14.0;
                    if want.jump {
                        self.vel.y = 8.5;
                        if self.sprinting {
                            self.vel += dir * 1.1;
                        }
                    }
                } else {
                    grip = 2.6;
                }
            }
            let goal = dir * speed;
            let k = (grip * dt).min(1.0);
            self.vel.x += (goal.x - self.vel.x) * k;
            self.vel.z += (goal.z - self.vel.z) * k;
        }

        let mut d = self.vel * dt;
        if self.sneaking && self.contact.floor && d.y <= 0.0 {
            d = self.keep_footing(w, body, d);
        }
        let mut buf = std::mem::take(&mut self.scratch);
        let grounded = self.contact.floor && self.vel.y <= 0.0;
        let (p, c) = body.slide(w, self.pos, d, grounded, &mut buf);
        self.scratch = buf;
        let moved = p - self.pos;
        self.pos = p;
        if c.wall {
            self.vel.x = moved.x / dt;
            self.vel.z = moved.z / dt;
        }
        let mut landed = None;
        if c.floor {
            if !self.contact.floor {
                let drop = self.peak - self.pos.y;
                if drop > 0.4 {
                    landed = Some(drop);
                }
            }
            self.vel.y = 0.0;
            self.peak = self.pos.y;
            if self.flying && !want.jump {
                self.flying = false;
            }
        } else {
            self.peak = self.peak.max(self.pos.y);
        }
        if c.ceiling {
            self.vel.y = self.vel.y.min(0.0);
        }
        self.contact = c;
        if c.floor {
            self.stride += moved.with_y(0.0).length() as f32;
        }
        landed
    }

    /// While sneaking, refuse to step where there is nothing to stand on.
    fn keep_footing(&mut self, w: &World, body: Body, mut d: DVec3) -> DVec3 {
        let mut buf = std::mem::take(&mut self.scratch);
        let mut holds = |d: DVec3| {
            let p = self.pos + DVec3::new(d.x, 0.0, d.z);
            body.slide(w, p, DVec3::new(0.0, -0.65, 0.0), false, &mut buf).1.floor
        };
        for _ in 0..8 {
            if holds(DVec3::new(d.x, 0.0, d.z)) {
                break;
            }
            if !holds(DVec3::new(d.x, 0.0, 0.0)) {
                d.x *= 0.5;
            }
            if !holds(DVec3::new(0.0, 0.0, d.z)) {
                d.z *= 0.5;
            } else {
                d.x *= 0.5;
            }
        }
        if !holds(DVec3::new(d.x, 0.0, d.z)) {
            d.x = 0.0;
            d.z = 0.0;
        }
        self.scratch = buf;
        d
    }

    /// Hunger, breath and healing, once per simulation tick.
    pub fn endure(&mut self, dt: f32) -> bool {
        self.hurt = (self.hurt - dt).max(0.0);
        if self.dead {
            return false;
        }
        if self.mode == Mode::Shape {
            self.health = MAX_HEALTH;
            self.vigor = MAX_VIGOR;
            self.breath = MAX_BREATH;
            return false;
        }
        let mut hit = false;
        let moving = (self.vel.x.hypot(self.vel.z) > 0.5) as i32 as f32;
        let effort = 0.008 + moving * 0.006 + if self.sprinting { 0.05 } else { 0.0 };
        self.vigor = (self.vigor - effort * dt).max(0.0);
        if self.eyes_in == Some(id::WATER) {
            self.breath -= dt;
            if self.breath <= 0.0 {
                self.breath = 0.8;
                hit |= self.harm(2.0, false);
            }
        } else {
            self.breath = (self.breath + dt * 5.0).min(MAX_BREATH);
        }
        if self.wading == Some(id::EMBERFLOW) {
            hit |= self.harm(4.0, true);
        }
        // A well-fed body mends; an empty one fails.
        self.heal += dt;
        if self.vigor > 15.0 && self.health < MAX_HEALTH && self.heal > 3.0 {
            self.heal = 0.0;
            self.health = (self.health + 1.0).min(MAX_HEALTH);
            self.vigor -= 0.45;
        } else if self.vigor <= 0.0 && self.heal > 4.0 {
            self.heal = 0.0;
            if self.health > 1.0 {
                hit |= self.harm(1.0, false);
            }
        }
        hit
    }

    pub fn revive(&mut self) {
        self.pos = self.spawn;
        self.last = self.spawn;
        self.vel = DVec3::ZERO;
        self.health = MAX_HEALTH;
        self.vigor = MAX_VIGOR * 0.7;
        self.breath = MAX_BREATH;
        self.dead = false;
        self.hurt = 0.0;
        self.peak = self.spawn.y;
        self.flying = false;
    }

    /// Restore what is not saved after loading.
    pub fn wake(&mut self) {
        self.last = self.pos;
        self.breath = MAX_BREATH;
        self.peak = self.pos.y;
        self.pack.slots.resize(crate::inventory::BELT + crate::inventory::PACK, Stack::EMPTY);
        self.held = self.held.min(crate::inventory::BELT - 1);
        if self.health <= 0.0 {
            self.revive();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

    fn walk(p: &mut Player, w: &World, i: Intent, secs: f64) -> f64 {
        let mut worst: f64 = 0.0;
        for _ in 0..(secs * 120.0) as i32 {
            if let Some(f) = p.travel(w, i, 1.0 / 120.0) {
                worst = worst.max(f);
            }
        }
        worst
    }

    #[test]
    fn walking_speed_and_jump_height() {
        let w = stage(3);
        let mut p = Player::new(DVec3::new(5.0, 0.0, 5.0), Mode::Wander);
        p.yaw = std::f32::consts::FRAC_PI_2;
        walk(&mut p, &w, Intent::default(), 0.3);
        let x = p.pos.x;
        walk(&mut p, &w, Intent { forward: 1.0, ..Default::default() }, 5.0);
        let v = (p.pos.x - x) / 5.0;
        assert!((4.2..4.5).contains(&v), "walks at {v}");
        let mut top: f64 = 0.0;
        for i in 0..90 {
            p.travel(&w, Intent { jump: i == 0, ..Default::default() }, 1.0 / 120.0);
            top = top.max(p.pos.y);
        }
        assert!((1.15..1.4).contains(&top), "jumps {top}");
    }

    #[test]
    fn sneaking_never_falls_off_an_edge() {
        let mut w = stage(1);
        for x in 8..12 {
            for z in 8..12 {
                w.set(x, 3, z, id::MARBLE);
            }
        }
        for k in 0..16 {
            let mut p = Player::new(DVec3::new(10.0, 4.0, 10.0), Mode::Wander);
            p.yaw = k as f32 * 0.41;
            walk(&mut p, &w, Intent { sneak: true, ..Default::default() }, 0.3);
            walk(&mut p, &w, Intent { sneak: true, forward: 1.0, strafe: 0.3, ..Default::default() }, 6.0);
            assert!(p.pos.y > 3.9, "fell at yaw {}", p.yaw);
        }
    }

    #[test]
    fn falls_are_measured_from_the_highest_point() {
        let w = stage(1);
        let mut p = Player::new(DVec3::new(5.0, 9.0, 5.0), Mode::Wander);
        let f = walk(&mut p, &w, Intent::default(), 3.0);
        assert!((f - 9.0).abs() < 0.2, "fell {f}");
    }
}
