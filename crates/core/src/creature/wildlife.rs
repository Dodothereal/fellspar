//! Passive behaviour. Keep the slow decisions separate from physical motion.

use super::{Creature, Crowd, DVec3, Kind, Mood, Scene, World, angle, heading, unit};
use crate::physics::sight;

impl Creature {
    /// Lift the head quickly when disturbed, then settle more gradually.
    pub fn attention_at(&self, dt: f32) -> f32 {
        if self.alert > 0.0 { (self.attention + dt * 3.8).min(1.0) }
        else { (self.attention - dt * 1.8).max(0.0) }
    }

    // Use immutable variation for continuous movements. The roll state changes
    // every tick, which would turn a wingbeat or a swimming stroke into noise.
    pub(super) fn clock(&self) -> f32 {
        self.age + 13.0 * unit(self.appearance.wrapping_mul(0x9e37_79b9))
    }

    pub(super) fn wildlife(&mut self, s: &Scene, me: usize, crowd: &Crowd, phase: u64, dist2: f64) {
        self.alert = (self.alert - s.dt as f32).max(0.0);
        if matches!(self.mood, Mood::Panic { .. }) && self.mull > 0.0 {
            return;
        }
        if s.prey && dist2 < 13.0 * 13.0 && phase.is_multiple_of(5) {
            // An unhurried grazer can be approached much more closely than a
            // deer. Only watch a visitor we can actually see, even at arm's reach.
            let (watch, flee) = match self.kind {
                Kind::Bramblehart => (13.0, 5.5),
                Kind::Frostfox => (10.0, 4.0),
                Kind::Stiltstrider => (8.0, 3.2),
                Kind::Tuftling => (7.0, 2.7),
                Kind::Mossback => (5.5, 1.5),
                Kind::Sailwing => (5.0, 5.0),
                Kind::Lanternmoth => (1.4, 1.4),
                Kind::Ribbonray => (2.1, 2.1),
                _ => (2.8, 2.8),
            };
            let eye = self.pos + DVec3::Y * (self.kind.traits().body.height * 0.78);
            if dist2 < watch * watch && sight(s.world, eye, s.player + DVec3::Y * 1.4) {
                if dist2 < flee * flee {
                    self.mood = Mood::Panic { from: s.player };
                    self.mull = 2.0 + self.roll() * 0.7;
                    self.alert = 0.0;
                    return;
                }
                // Look up, then continue grazing if the visitor holds back.
                if !self.in_fluid && (self.age < 1.5 || self.clock() % 6.0 < 2.5) {
                    self.mood = Mood::Idle;
                    self.alert = 0.4;
                    self.mull = 0.5;
                }
            }
        }
        if self.alert <= 0.0 && self.mull <= 0.0 {
            self.forage(s);
        }
        // Only spend time sampling companions in the foreground. All animals
        // still run their normal locomotion and hazard checks farther away.
        if dist2 < 72.0 * 72.0 && phase.is_multiple_of(8) && self.kind != Kind::Lanternmoth {
            self.company(s.world, crowd, me);
        }
    }

    fn forage(&mut self, s: &Scene) {
        // Duration of a walk, a pause, and maximum change of bearing. Flyers
        // and swimmers keep their momentum between course corrections.
        let (walk, rest, turn) = match self.kind {
            Kind::Bramblehart => (3.4, 4.5, 1.3),
            Kind::Frostfox => (if s.night { 3.3 } else { 2.1 }, 1.5, 2.0),
            Kind::Tuftling => (1.6, 1.9, 2.2),
            Kind::Stiltstrider => (2.6, 3.3, 1.4),
            Kind::Mossback => (3.5, 5.3, 1.7),
            Kind::Sailwing => (6.0, 0.0, 0.35),
            Kind::Ribbonray => (4.4, 0.0, 0.65),
            Kind::Glimmerfin => (2.0, 0.0, 1.1),
            _ => (1.7, 0.0, 1.8),
        };
        let pause = rest > 0.0 && self.mood != Mood::Idle;
        self.mull = (if pause { rest } else { walk }) * (0.55 + self.roll() * 0.9);
        if pause {
            self.mood = Mood::Idle;
            return;
        }
        let mut h = self.yaw + (2.0 * self.roll() - 1.0) * turn;
        if self.kind == Kind::Lanternmoth {
            // Follow local coloured light, ignoring the daylight nibble.
            let p = self.pos.floor().as_ivec3();
            let glow = |x, z| {
                let v = s.world.light_at(x, p.y, z);
                (v >> 4 & 15).max(v >> 8 & 15).max(v >> 12) as f32
            };
            let dx = glow(p.x + 2, p.z) - glow(p.x - 2, p.z);
            let dz = glow(p.x, p.z + 2) - glow(p.x, p.z - 2);
            if dx != 0.0 || dz != 0.0 {
                h = angle(dx, -dz) + self.roll() - 0.5;
            }
        }
        self.mood = Mood::Roam { heading: h };
    }

    fn company(&mut self, w: &World, crowd: &Crowd, me: usize) {
        let kind = self.kind;
        let schooling = kind.traits().swims;
        let radius = if schooling || kind == Kind::Tuftling { 4.5 } else { 7.0 };
        let mut centre = DVec3::ZERO;
        let mut course = DVec3::ZERO;
        let mut spacing = DVec3::ZERO;
        let mut count = 0;
        let mut danger = None;
        let mut alarm = None;
        let mut quarry = None;
        crowd.nearby(self.pos, me, radius, |n, d| {
            let d2 = d.length_squared();
            if n.kind == kind && kind != Kind::Frostfox {
                count += 1;
                centre += d;
                if n.moving {
                    course += heading(n.yaw);
                }
                if n.alarm {
                    alarm = Some((d, n.yaw));
                }
                let space = 2.0 * kind.traits().body.half + 0.65;
                if d2 < space * space {
                    spacing -= d.with_y(0.0).normalize_or_zero();
                }
            } else if kind == Kind::Frostfox && n.kind == Kind::Tuftling {
                quarry = Some(d);
            } else if (n.alarm && n.kind.traits().hostile) || (kind == Kind::Tuftling && n.kind == Kind::Frostfox && d2 < 9.0) {
                danger = Some(d);
            }
        });
        let eye = self.pos + DVec3::Y * (kind.traits().body.height * 0.6);
        if let Some(d) = danger && sight(w, eye, eye + d) {
            self.mood = Mood::Panic { from: self.pos + d };
            self.mull = 2.2;
            self.alert = 0.0;
            return;
        }
        if let Some((d, yaw)) = alarm && sight(w, eye, eye + d) {
            self.mood = Mood::Panic { from: self.pos - heading(yaw) * 3.0 };
            self.mull = 1.35;
            self.alert = 0.0;
            return;
        }
        if self.alert > 0.0 {
            return;
        }
        // Stalk, spring and stop to listen. Foxes never deal combat damage.
        if let Some(d) = quarry && self.mood != Mood::Idle && sight(w, eye, eye + d) {
            self.mood = Mood::Roam { heading: angle(d.x as f32, -d.z as f32) };
            self.mull = self.mull.min(1.0);
            return;
        }
        if count == 0 {
            return;
        }
        centre = centre.with_y(0.0) / count as f64;
        let together = if schooling { 1.1 } else { 2.4 };
        let lagging = centre.length_squared() > together * together;
        if self.mood == Mood::Idle {
            if !lagging || course == DVec3::ZERO {
                return;
            }
            self.mull = 1.25;
        }
        let follow = if lagging { centre.normalize_or_zero() * 1.4 } else { DVec3::ZERO };
        let align = course.normalize_or_zero() * if schooling { 1.2 } else { 0.7 };
        let dir = heading(self.yaw) + follow + align + spacing * 1.6;
        if dir.length_squared() > 0.01 {
            self.mood = Mood::Roam { heading: angle(dir.x as f32, -dir.z as f32) };
        }
    }

    /// Speed as a fraction of a full run. Change course gradually between
    /// decisions so a soaring bird can describe a continuous circle.
    pub(super) fn roam(&mut self, s: &Scene, h: f32) -> f64 {
        let (speed, turn) = match self.kind {
            Kind::Bramblehart => return 0.38,
            Kind::Frostfox => return if self.mull < 0.65 { 0.94 } else { 0.46 },
            Kind::Stiltstrider => return 0.42,
            Kind::Sailwing => {
                let side = if self.appearance & 2 == 0 { -1.0 } else { 1.0 };
                (0.9, side * (0.36 + 0.18 * (self.clock() * 0.48).sin()))
            }
            Kind::Lanternmoth => (0.68, 1.6 * (self.clock() * 3.4).sin()),
            Kind::Glimmerfin => (0.55 + 0.15 * (self.clock() * 3.3).sin() as f64, 0.0),
            Kind::Ribbonray => (0.76, 0.42 * (self.clock() * 0.7).sin()),
            _ => return 0.6,
        };
        self.mood = Mood::Roam { heading: h + turn * s.dt as f32 };
        speed
    }

    pub(super) fn hop(&self) -> f64 {
        match self.kind {
            Kind::Tuftling => 5.2,
            Kind::Frostfox if self.mull < 0.36 && matches!(self.mood, Mood::Roam { .. }) => 5.8,
            Kind::Bramblehart if matches!(self.mood, Mood::Panic { .. }) && self.mull % 0.85 < 0.08 => 5.4,
            _ => 0.0,
        }
    }
}
