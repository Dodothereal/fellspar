//! The crests change how a player fights. All effects go through ordinary
//! contact, wear, defence and death handling. Secondary attacks never hit
//! wildlife, or reach a creature on the other side of a wall.

mod drill;

use super::*;
use crate::{creature::combat, player::MAX_HEALTH, worldgen::ruins::Ruin};

impl Sim {
    pub(super) fn melee_limit(&self, block: Option<&Hit>) -> f64 {
        let reach: f64 = if self.player.holding().id == it::SOLAR_LANCE { 7.0 } else { 4.2 };
        if let Some(h) = block { return reach.min(h.distance); }
        // The extra length of a lance applies only to creatures. Extending
        // target() itself would also extend building, mining and looting.
        if reach > REACH && self.player.mode == Mode::Wander {
            let p = &self.player;
            return physics::raycast(&self.world, p.eye(), p.look(), reach, false)
                .map_or(reach, |h| h.distance);
        }
        reach
    }

    pub(super) fn melee(&mut self, i: usize, target: Option<&Hit>, power: f32, push: DVec3) {
        let held = self.player.holding().id;
        let pos = self.player.pos;
        let victim = &self.creatures[i];
        if victim.hurt > 0.25 { return; }
        let centre = victim.pos + DVec3::Y * victim.kind.traits().body.height.min(2.4) * 0.5;
        let hostile = victim.kind.traits().hostile;
        let mut killed = self.apply_wound(i, power, push, pos);
        match held {
            it::BLOOM_REAPER if hostile => {
                if self.player.health < MAX_HEALTH {
                    self.player.health = (self.player.health + 1.0).min(MAX_HEALTH);
                    self.events.push(Event::Chime { at: pos.floor().as_ivec3().into(), note: 18, wood: id::LANTERN_LOG });
                }
            }
            it::BRIAR_CLEAVER | it::CHIME_MAUL | it::SOLAR_LANCE => {
                let eye = self.player.eye();
                let look = self.player.look();
                let reach = self.melee_limit(target);
                if held == it::CHIME_MAUL { self.events.push(Event::Slam { at: centre }); }
                for j in 0..self.creatures.len() {
                    let c = &self.creatures[j];
                    if j == i || c.dead || !c.kind.traits().hostile || c.hurt > 0.25 { continue; }
                    let to = c.pos + DVec3::Y * c.kind.traits().body.height.min(2.4) * 0.5;
                    let delta = to - eye;
                    let (origin, factor, thrust) = match held {
                        it::CHIME_MAUL if centre.distance_squared(to) <= 3.8 * 3.8 =>
                            (centre, 0.48, (to - centre).with_y(0.0).normalize_or_zero() * 12.0 + DVec3::Y * 5.0),
                        it::BRIAR_CLEAVER if delta.length_squared() <= 4.5 * 4.5 && delta.normalize_or_zero().dot(look) >= 0.42 =>
                            (eye, 0.78, push),
                        it::SOLAR_LANCE if c.melee_entry(&self.world, eye, look * reach).is_some() =>
                            (eye, 0.82, push),
                        _ => continue,
                    };
                    if combat::can_strike(&self.world, origin, to) {
                        killed |= self.apply_wound(j, power * factor, thrust, pos);
                    }
                }
            }
            _ => {}
        }
        // Creature indices stay stable until all contacts have resolved.
        if killed { self.reap(); }
    }

    pub(super) fn take_arrow(&mut self) -> bool {
        if self.player.mode == Mode::Shape { return true; }
        if self.player.pack.count(it::ARROW) == 0 { return false; }
        let journal = &mut self.player.journal;
        if journal.cleared(Ruin::StarLoom) {
            journal.arrows = (journal.arrows % 3 + 1) % 3;
            if journal.arrows == 0 { return true; }
        }
        self.player.pack.remove(it::ARROW, 1) == 1
    }

    pub(super) fn shoot(&mut self, at: DVec3, vel: DVec3) {
        // The renderer can see the arrow before its first physics tick.
        // Its first two poses must start along the shot, not a random yaw.
        let yaw = vel.x.atan2(-vel.z) as f32;
        let pitch = vel.y.atan2(vel.x.hypot(vel.z)) as f32;
        self.creatures.push(Creature {
            vel, last_vel: vel.as_vec3(), yaw, last_yaw: yaw, pitch, friendly: true,
            ..Creature::new(Kind::Arrow, at, birth_seed(at, self.tick))
        });
    }
}
