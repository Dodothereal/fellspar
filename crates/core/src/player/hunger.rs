use super::{MAX_HEALTH, MAX_HUNGER, Mode, Player, Stack, Use};
use crate::item::{self, it};

#[cfg(test)]
mod tests;

const MAX_SATURATION: f32 = 6.0;
const STARVE_SECONDS: f64 = 8.0;

impl Player {
    pub(super) fn can_sprint(&self) -> bool {
        self.mode == Mode::Shape || self.hunger > 4.0
    }

    /// Costs are in hunger points. A meal buffers ordinary exertion and
    /// healing alike, including the fraction left over from the last bite.
    pub fn exhaust(&mut self, cost: f32) {
        if self.mode == Mode::Shape || self.dead || cost <= 0.0 || !cost.is_finite() {
            return;
        }
        let buffered = self.saturation.min(cost);
        self.saturation -= buffered;
        self.hunger = (self.hunger - (cost - buffered)).max(0.0);
    }

    /// Pay and apply the effects together, even on the last item in a stack.
    /// The caller can replay the returned serving for the hand and sound.
    pub(crate) fn eat(&mut self) -> Option<Stack> {
        let slot = &mut self.pack.slots[self.held];
        if self.mode != Mode::Wander || self.dead || self.health <= 0.0 || slot.is_empty() {
            return None;
        }
        let Use::Food { hunger, heal } = slot.def().does else { return None };
        // Wait for a visible gap in the food row. Only medicine can be
        // taken on a full stomach, and never waste a tonic at full health.
        if slot.id == it::TONIC {
            if self.health >= MAX_HEALTH {
                return None;
            }
        } else if self.hunger > MAX_HUNGER - 1.0 {
            return None;
        }

        let serving = slot.take(1);
        self.hunger = (self.hunger + hunger).min(MAX_HUNGER);
        self.saturation = (self.saturation + item::saturation(serving.id)).min(MAX_SATURATION).min(self.hunger);
        self.health = (self.health + heal).min(MAX_HEALTH);
        self.starving = 0.0;
        if self.health == MAX_HEALTH {
            self.heal = 0.0;
        }
        Some(serving)
    }

    /// Only time spent injured and well fed counts towards the next heal.
    /// Starvation has its own clock so neither state can prime the other.
    pub(super) fn metabolize(&mut self, dt: f32) -> bool {
        // A direct penalty such as a void rescue can bypass exhaust().
        // Keep the live reserve bounded exactly as it is after a reload.
        self.saturation = self.saturation.min(self.hunger);
        if self.hunger > 15.0 && self.health < MAX_HEALTH {
            self.heal += f64::from(dt);
            let interval = if self.saturation > 0.0 { 2.0 } else { 3.0 };
            if self.heal >= interval {
                self.heal = 0.0;
                let gain = (MAX_HEALTH - self.health).min(1.0);
                self.health += gain;
                self.exhaust(gain * 0.5);
            }
        } else {
            self.heal = 0.0;
        }

        if self.hunger > 0.0 {
            self.starving = 0.0;
        } else {
            self.starving += f64::from(dt);
            if self.starving >= STARVE_SECONDS {
                self.starving = 0.0;
                // A fractional wound must not put the player below one HP.
                if self.health > 1.0 {
                    return self.harm((self.health - 1.0).min(1.0), false);
                }
            }
        }
        false
    }

    pub(super) fn reset_hunger(&mut self, hunger: f32) {
        self.hunger = hunger;
        self.saturation = 0.0;
        self.starving = 0.0;
        self.heal = 0.0;
    }

    pub(super) fn restore_hunger(&mut self) {
        self.hunger = self.hunger.clamp(0.0, MAX_HUNGER);
        self.saturation = self.saturation.clamp(0.0, MAX_SATURATION.min(self.hunger));
        self.starving = if self.hunger > 0.0 { 0.0 } else { self.starving.clamp(0.0, STARVE_SECONDS) };
        self.heal = 0.0;
    }
}
