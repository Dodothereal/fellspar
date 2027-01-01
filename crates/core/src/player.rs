//! The wanderer: movement, senses and survival.

mod hunger;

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
pub const MAX_HUNGER: f32 = 20.0;
pub const MAX_BREATH: f32 = 14.0;
pub const REACH: f64 = 5.0;
const COYOTE_TIME: f64 = 0.09;
const JUMP_BUFFER: f64 = 0.10;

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

/// One late takeoff after walking off, or a tap just before touching down.
/// Holding jump still repeats on landing, including after a long fall.
#[derive(Clone, Debug, Default)]
struct Jump {
    grace: f64,
    buffered: f64,
    held: bool,
    gliding: bool,
}

impl Jump {
    fn take(&mut self, held: bool, floor: bool, dt: f64) -> bool {
        self.grace = if floor { COYOTE_TIME } else { (self.grace - dt).max(0.0) };
        self.buffered = if held && !self.held { JUMP_BUFFER } else { (self.buffered - dt).max(0.0) };
        self.held = held;
        if self.grace > 0.0 && (held || self.buffered > 0.0) {
            self.grace = 0.0;
            self.buffered = 0.0;
            return true;
        }
        false
    }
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
    /// Food remaining. Each whole point fills half a mark on the belt.
    #[serde(alias = "vigor")]
    pub hunger: f32,
    /// A meal's reserve is spent before visible hunger.
    #[serde(default)]
    pub saturation: f32,
    #[serde(default)]
    starving: f64,
    #[serde(skip)]
    pub breath: f32,
    pub pack: Inventory,
    #[serde(default)]
    pub journal: crate::sim::courts::Journal,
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
    pub stride: f64,
    #[serde(skip)]
    heal: f64,
    /// The Gale Boots charge stays spent through reloads and streaming stalls.
    #[serde(default)]
    gale_spent: bool,
    #[serde(skip)]
    jump: Jump,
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
            hunger: MAX_HUNGER,
            saturation: 0.0,
            starving: 0.0,
            breath: MAX_BREATH,
            pack: Inventory::default(),
            journal: Default::default(),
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
            gale_spent: false,
            jump: Jump::default(),
            scratch: Vec::new(),
        }
    }

    pub fn body(&self) -> Body {
        if self.sneaking { CROUCH } else { BODY }
    }
    pub fn eye_height(&self) -> f64 {
        if self.sneaking { 1.32 } else { 1.62 }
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

    pub fn gale_boots(&self) -> bool {
        let boots = self.gear[crate::item::Slot::Boots as usize];
        !boots.is_empty() && boots.id == crate::item::it::GALE_BOOTS
    }

    pub fn gliding(&self) -> bool {
        self.jump.gliding && !self.contact.floor
    }

    /// Share of damage that gear turns aside.
    pub fn guard(&self) -> f32 {
        let bonus = if self.journal.mastered() { 0.10 } else { 0.0 };
        self.gear.iter().filter(|s| !s.is_empty()).map(|s| if let Use::Wear { guard, .. } = s.def().does { guard } else { 0.0 }).fold(bonus, |a, g| a + g).min(0.8)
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
        self.travel_among(w, &crate::vehicle::Fleet::default(), want, dt)
    }

    /// Resolve hulls before computing stride, headroom and the landing.
    pub fn travel_among(&mut self, w: &World, fleet: &crate::vehicle::Fleet, want: Intent, dt: f64) -> Option<f64> {
        if dt <= 0.0 || !dt.is_finite() {
            return None;
        }
        self.last = self.pos;
        self.jump.gliding = false;
        if !w.ready(self.pos.x.floor() as i32, self.pos.z.floor() as i32) {
            // Hold still until the ground exists.
            self.vel = DVec3::ZERO;
            self.jump = Jump::default();
            return None;
        }
        // Check headroom before standing, including a flight toggle or a
        // jump on the first tick of a save made under a low ceiling.
        let check_height = self.sneaking || (want.jump && self.vel.y == 0.0);
        self.sneaking = (want.sneak && !self.flying) || (check_height && (BODY.stuck(w, self.pos) || fleet.intersects(BODY.bounds(self.pos))));
        let body = self.body();
        let wet = body.fluid(w, self.pos);
        self.wading = wet.map(|f| f.0);
        let climbing = !self.flying && physics::climbable(w, self.pos);
        if self.flying || wet.is_some() || climbing {
            self.jump = Jump::default();
            self.gale_spent = false;
        }

        let (sy, cy) = (self.yaw as f64).sin_cos();
        let ahead = DVec3::new(sy, 0.0, -cy);
        let right = DVec3::new(cy, 0.0, sy);
        let mut dir = ahead * want.forward + right * want.strafe;
        if dir.length_squared() > 1.0 {
            dir = dir.normalize();
        }
        self.sprinting = want.sprint && want.forward > 0.1 && (self.flying || !self.sneaking) && self.can_sprint();

        let mut jumped = false;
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
                // A spawn or relocation starts with no contact history.
                let can_jump = self.contact.floor || (want.jump && self.vel.y == 0.0 && body.has_floor(w, self.pos));
                self.vel.y -= 28.0 * dt;
                self.vel.y = self.vel.y.max(-70.0);
                let gust = want.jump && !self.jump.held && !self.gale_spent && self.gale_boots();
                let takeoff = self.jump.take(want.jump, can_jump, dt);
                if takeoff || gust {
                    // A normal or coyote-time takeoff gets first priority.
                    self.gale_spent = !takeoff;
                    self.jump.buffered = 0.0;
                    jumped = true;
                    self.vel.y = 8.5;
                    if self.sprinting {
                        self.vel += dir * 1.1;
                    }
                }
                let mantle = self.gear[crate::item::Slot::Coat as usize];
                self.jump.gliding = want.jump && !self.sneaking && !can_jump && self.vel.y < 0.0
                    && !mantle.is_empty() && mantle.id == crate::item::it::STAR_MANTLE;
                if self.jump.gliding {
                    // Diving trades height for airspeed. Arrest a steep fall
                    // gradually so a last-frame tap cannot cancel the impact.
                    let dive = (-(self.pitch as f64).sin()).max(0.0);
                    let descent = 2.15 + dive * 3.8;
                    if self.vel.y < -descent {
                        self.vel.y = (self.vel.y + 68.0 * dt).min(-descent);
                    }
                    speed = if self.sprinting { 15.0 } else { 10.5 } + dive * 7.5;
                    grip = 3.6;
                    // Remaining fall damage follows the speed bled off under
                    // the sail. Releasing it starts a fresh ordinary fall.
                    self.peak = self.peak.min(self.pos.y + self.vel.y.powi(2) / 56.0);
                } else {
                    grip = if self.contact.floor { 14.0 } else { 2.6 };
                }
            }
            let goal = dir * speed;
            let k = (grip * dt).min(1.0);
            self.vel.x += (goal.x - self.vel.x) * k;
            self.vel.z += (goal.z - self.vel.z) * k;
        }

        let d = self.vel * dt;
        let grounded = self.contact.floor && self.vel.y <= 0.0;
        let (p, mut c) = if self.sneaking && !self.flying && d.y <= 0.0 {
            body.sneak(w, self.pos, d, &mut self.scratch)
        } else {
            body.slide(w, self.pos, d, grounded, &mut self.scratch)
        };
        let p = fleet.guard_walk(w, body, self.pos, p, &mut c);
        let moved = p - self.pos;
        let distance = moved.with_y(0.0).length() as f32;
        if !self.flying {
            // Count real travel, including a running leap. A blocked move,
            // knockback at rest or a correction out of a block costs nothing.
            if dir != DVec3::ZERO {
                let rate = if self.sprinting { 0.009 } else if wet.is_some() { 0.006 } else { 0.002 };
                self.exhaust(distance * rate);
            }
            if jumped && moved.y > 0.0 {
                self.exhaust(if self.sprinting { 0.05 } else { 0.025 });
            } else if (climbing || wet.is_some()) && moved.y > 0.0 && (want.jump || want.forward > 0.1) {
                self.exhaust(moved.y as f32 * 0.008);
            }
        }
        self.pos = p;
        // A saved crouch is transient. Restore a safe view under a low roof
        // on the first tick after loading or after the world changes overhead.
        if body.overlaps_at(p, &self.scratch) {
            if !self.sneaking && !CROUCH.overlaps_at(p, &self.scratch) {
                self.sneaking = true;
            } else if let Some(q) = body.clear_overlap(w, p, &self.scratch) {
                self.pos = q;
                self.last = q;
                c.floor = body.has_floor(w, q);
            }
        }
        let e = self.eye();
        self.eyes_in = physics::fluid_top(w, e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32).filter(|f| f.1 > e.y).map(|f| f.0);
        // Discard only the blocked component. Pushing against a ledge must
        // neither accumulate momentum nor keep the walking camera bobbing.
        if (moved.x - d.x).abs() > 1e-8 {
            self.vel.x = 0.0;
        }
        if (moved.z - d.z).abs() > 1e-8 {
            self.vel.z = 0.0;
        }
        let mut landed = None;
        if c.floor {
            self.gale_spent = false;
            if !self.contact.floor {
                let drop = self.peak - self.pos.y;
                if drop > 0.4 {
                    landed = Some(drop);
                }
            }
            self.vel.y = 0.0;
            self.peak = self.pos.y;
            // Hovering at floor level (e.g. under a hatch) is not a landing.
            if self.flying && d.y < 0.0 && !want.jump {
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
            self.stride += f64::from(distance);
        }
        landed
    }

    /// Hunger, breath and healing, once per simulation tick.
    pub fn endure(&mut self, dt: f32) -> bool {
        if dt <= 0.0 || !dt.is_finite() {
            return false;
        }
        self.hurt = (self.hurt - dt).max(0.0);
        if self.dead {
            return false;
        }
        if self.mode == Mode::Shape {
            self.health = MAX_HEALTH;
            self.reset_hunger(MAX_HUNGER);
            self.breath = MAX_BREATH;
            return false;
        }
        let mut hit = false;
        if self.eyes_in == Some(id::WATER) {
            let gift = self.journal.cleared(crate::worldgen::ruins::Ruin::Songwell);
            self.breath -= if gift { dt * 0.5 } else { dt };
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
        // Saves use zero health to distinguish a respawn from waking in place.
        if self.dead {
            return hit;
        }
        hit |= self.metabolize(dt);
        hit
    }

    /// Begin a fresh movement history at a portal, bed or safe landing.
    pub fn relocate(&mut self, pos: DVec3) {
        self.pos = pos;
        self.last = pos;
        self.vel = DVec3::ZERO;
        self.peak = pos.y;
        self.contact = Contact::default();
        self.jump = Jump::default();
        self.gale_spent = false;
        self.wading = None;
        self.eyes_in = None;
        self.sneaking = false;
        self.sprinting = false;
        self.breath = MAX_BREATH;
    }

    pub fn revive(&mut self) {
        self.relocate(self.spawn);
        self.health = MAX_HEALTH;
        self.reset_hunger(MAX_HUNGER * 0.7);
        self.dead = false;
        self.hurt = 0.0;
        self.flying = false;
    }

    /// Restore what is not saved after loading.
    pub fn wake(&mut self) {
        self.jump = Jump::default();
        self.restore_hunger();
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
mod gale;

#[cfg(test)]
mod regression;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

    #[test]
    fn lethal_exposure_cannot_heal_before_respawn() {
        let dt = crate::sim::DT as f32;
        for fluid in [id::WATER, id::EMBERFLOW] {
            let mut p = Player::new(DVec3::new(4.5, 6.0, 7.5), Mode::Wander);
            p.pos += DVec3::X * 10.0;
            p.health = 2.0;
            p.heal = 3.0;
            p.wading = Some(fluid);
            p.eyes_in = Some(fluid);
            p.breath = dt;
            assert!(p.endure(dt));
            assert!(p.dead);
            assert_eq!(p.health, 0.0, "fluid {fluid}");
            assert!(!p.endure(dt));

            let mut saved: Player = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
            assert_eq!(saved.health, 0.0);
            saved.wake();
            assert!(!saved.dead);
            assert_eq!(saved.pos, p.spawn);
            assert_eq!(saved.health, MAX_HEALTH);
        }
    }

    #[test]
    fn nonlethal_exposure_still_allows_scheduled_healing() {
        let mut p = Player::new(DVec3::ZERO, Mode::Wander);
        p.health = 5.0;
        p.heal = 3.0;
        p.wading = Some(id::EMBERFLOW);
        assert!(p.endure(crate::sim::DT as f32));
        assert!(!p.dead);
        assert_eq!(p.health, 2.0);
    }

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
