//! Local steering also runs when the shared route is missing or out of date.

use super::{Creature, DVec3, Deed, Kind, LAND_GRAVITY, Mood, Scene, World, id, reg};
use crate::{mesh::fluid_in, physics};

impl Creature {
    pub(super) fn hunt(&mut self, s: &Scene, flat: DVec3, dist2: f64, deeds: &mut Vec<Deed>) -> DVec3 {
        let pursue = |p| s.flow.toward(p).unwrap_or_else(|| flat.normalize_or_zero());
        if self.kind != Kind::Thornling {
            return pursue(self.pos);
        }
        // Seek a clear line of fire instead of waiting indefinitely at the
        // preferred distance behind a wall. Use the same blockers as a barb.
        if s.prey && self.cooldown <= 0.0 && dist2 < 18.0 * 18.0 {
            let from = self.pos + DVec3::Y * 0.95;
            let aim = s.player + DVec3::Y * 1.1 - from;
            let distance = aim.length();
            if distance > 1e-6 && physics::raycast(s.world, from, aim, distance, false).is_some() {
                return pursue(self.pos);
            }
            let time = distance / 17.0;
            self.attack_age = 0.0;
            deeds.push(Deed::Throw { from, vel: aim / time.max(0.05) + DVec3::Y * 7.0 * time });
            self.cooldown = 1.7 + self.roll();
        }
        if dist2 < 6.0 * 6.0 {
            -flat.normalize_or_zero()
        } else if dist2 > 13.0 * 13.0 {
            pursue(self.pos)
        } else {
            DVec3::ZERO
        }
    }

    /// Check the next column, including fluid at foot height and all the way
    /// down to the deepest landing a hunter (three) or grazer (two) accepts.
    fn safe_ground(&self, w: &World, p: DVec3) -> bool {
        let c = p.floor().as_ivec3();
        let Some(col) = w.column(c.x, c.z).filter(|c| c.light.is_some()) else {
            return false;
        };
        let hunting = self.mood == Mood::Hunt;
        let water_ok = hunting || self.kind == Kind::Stiltstrider || self.in_fluid;
        let r = reg();
        for depth in 0..=if hunting { 4 } else { 3 } {
            let state = col.col.get((c.x & 31) as usize, c.y - depth, (c.z & 31) as usize);
            if let Some(fluid) = fluid_in(state) {
                return if fluid == id::EMBERFLOW { self.kind == Kind::Cinderhound } else { water_ok };
            }
            if r.solid(state) {
                return true;
            }
        }
        false
    }

    pub(super) fn steer(&mut self, w: &World, dir: DVec3, pace: f64, hop: f64) -> DVec3 {
        // A fleeing tuftling recomputes its heading from the threat even
        // in midair. Keep guiding it until the escape hop has landed.
        let fleeing_hop = self.kind == Kind::Tuftling && matches!(self.mood, Mood::Panic { .. });
        if dir == DVec3::ZERO || (!self.contact.floor && !fleeing_hop) {
            return dir;
        }
        // Probe at every takeoff, not on a tick modulus that can miss all
        // of a tuftling's ground contacts. Include its projected hop.
        let lead = if self.mood == Mood::Hunt { (pace * 0.13).max(0.35) } else { self.kind.traits().body.half + 0.7 };
        let look = lead.max(2.0 * hop / LAND_GRAVITY * pace);
        let mut ahead = look.min(0.7);
        loop {
            if !self.safe_ground(w, self.pos + dir * ahead) {
                if let Mood::Roam { heading } = self.mood {
                    self.mood = Mood::Roam { heading: heading + 1.6 + self.roll() };
                } else if matches!(self.mood, Mood::Panic { .. }) {
                    // Flee along the edge without cancelling the panic.
                    let side = DVec3::new(-dir.z, 0.0, dir.x);
                    for escape in [side, -side] {
                        if self.safe_ground(w, self.pos + escape * look) {
                            return escape;
                        }
                    }
                }
                return DVec3::ZERO;
            }
            if ahead >= look {
                return dir;
            }
            ahead = (ahead + 0.7).min(look);
        }
    }
}
