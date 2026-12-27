//! First-person motion. The feet follow actual ground travel, not the keyboard
//! or frame clock. The camera and carried model use the same sub-tick phase.
use super::{HandPose, Player, Stack, Vec2, vec2};
use std::f32::consts::PI;

#[derive(Default)]
pub(super) struct Motion {
    steps: f32,
    advance: f32,
    weight: f32,
    dip: f32,
    velocity: f32,
    vertical_lag: f32,
    turn: Vec2,
    pub sway: Vec2,
    follow: f32,
    release_age: f32,
}

impl Motion {
    /// Retain the fraction of this step when changing gait. Wrap every
    /// two steps to keep interpolation precise even after a long journey.
    pub fn travel(&mut self, distance: f32, sprinting: bool) -> bool {
        let pace = if sprinting { 2.55 } else { 2.05 };
        self.advance = distance.clamp(0.0, 0.5) / pace;
        let next = self.steps + self.advance;
        let strike = next.floor() != self.steps.floor();
        self.steps = next % 2.0;
        strike
    }

    pub fn turn(&mut self, radians: Vec2) {
        self.turn += radians;
    }

    pub fn land(&mut self, drop: f32) {
        self.velocity = (self.velocity - 1.65 * drop.sqrt()).max(-3.5);
    }

    pub fn release(&mut self, pull: f32) {
        self.follow = pull;
        self.release_age = 0.0;
    }

    pub fn update(&mut self, dt: f32, p: &Player, enabled: bool, drawing: bool) {
        self.release_age += dt;
        if drawing || self.release_age >= 0.24 {
            self.follow = 0.0;
        }
        let turn = std::mem::take(&mut self.turn);
        let target = (turn * vec2(-0.013, 0.013) / dt.max(0.0001))
            .clamp(Vec2::splat(-0.066), Vec2::splat(0.066));
        self.sway = self.sway.lerp(target, 1.0 - (-14.0 * dt).exp());

        if !enabled || p.flying {
            self.dip = 0.0;
            self.velocity = 0.0;
            self.weight = 0.0;
            self.vertical_lag = 0.0;
            return;
        }

        // Closed-form critically damped spring. Landings have the same
        // travel and recovery at 30 Hz as at 144 Hz, even after a stall.
        let rate = 18.0;
        let impulse = self.velocity + rate * self.dip;
        let decay = (-rate * dt).exp();
        self.dip = ((self.dip + dt * impulse) * decay).clamp(-0.08, 0.0);
        self.velocity = (self.velocity - rate * dt * impulse) * decay;
        let speed = p.vel.x.hypot(p.vel.z) as f32;
        let target = if p.contact.floor {
            (speed * 0.22).min(1.12)
        } else {
            0.0
        };
        self.weight += (target - self.weight) * (1.0 - (-10.0 * dt).exp());
        let lag = (-0.005 * p.vel.y as f32).clamp(-0.046, 0.046);
        self.vertical_lag += (lag - self.vertical_lag) * (1.0 - (-15.0 * dt).exp());
    }

    fn step(&self, k: f32) -> Vec2 {
        let phase = (self.steps - self.advance * (1.0 - k)) * PI;
        let (s, c) = phase.sin_cos();
        vec2(s, 0.5 - c * c) * self.weight
    }

    pub fn eye(&self, k: f32) -> Vec2 {
        let step = self.step(k);
        vec2(0.030 * step.x, 0.037 * step.y + self.dip)
    }

    pub fn hand(&self, k: f32) -> Vec2 {
        let step = self.step(k);
        vec2(
            0.038 * step.x,
            0.047 * step.y + self.vertical_lag + self.dip * 0.66,
        )
    }

    pub fn follow(&self) -> f32 {
        // Let the string snap back immediately, then lower the empty bow.
        self.follow * (1.0 - ((self.release_age - 0.035) / 0.205).clamp(0.0, 1.0))
    }
}

pub(super) struct Hands {
    pub held: Stack,
    pub swing: Option<f32>,
    pub consume: Option<(Stack, f32)>,
    raise: f32,
}

impl Hands {
    pub fn new(held: Stack) -> Self {
        Self {
            held,
            swing: None,
            consume: None,
            raise: 1.0,
        }
    }

    /// Returns true on an equip. Keep the last bite even when the slot
    /// is emptied, but never let a newly used tool strike as the old one.
    pub fn update(&mut self, dt: f32, held: Stack, drawing: bool) -> bool {
        if let Some((food, t)) = &mut self.consume {
            *t += dt / 0.46;
            if *t >= 1.0 || (!held.is_empty() && held.id != food.id) || self.swing == Some(0.0) {
                self.consume = None;
            } else {
                self.held = *food;
                self.raise = 1.0;
                return false;
            }
        }
        let change = held.id != self.held.id || held.is_empty() != self.held.is_empty();
        let using = self.swing == Some(0.0) || drawing;
        let mut lift_time = dt;
        if change && !using {
            // Carry unused frame time across the fully-lowered point.
            lift_time -= self.raise * 0.105;
            if lift_time < 0.0 {
                self.raise = -lift_time / 0.105;
                return false;
            }
            self.raise = 0.0;
            self.swing = None;
        }
        self.held = held;
        if using {
            self.raise = 1.0;
        } else {
            self.raise = (self.raise + lift_time / 0.125).min(1.0);
        }
        if let Some(s) = &mut self.swing {
            *s += dt / 0.27;
            if *s >= 1.0 {
                self.swing = None;
            }
        }
        change
    }

    pub fn pose(&self, motion: &Motion, k: f32, draw: f32) -> HandPose {
        HandPose {
            swing: self.swing.unwrap_or(0.0),
            consume: self.consume.map_or(0.0, |(_, t)| t),
            raise: self.raise,
            bob: motion.hand(k),
            draw,
            follow: motion.follow(),
            sway: motion.sway,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fellspar_core::{item::it, player::Mode};
    use glam::DVec3;

    #[test]
    fn step_phase_crosses_sprint_changes_and_wraps_without_a_pop() {
        let mut motion = Motion {
            weight: 1.0,
            ..Motion::default()
        };
        let mut sounds = 0;
        for i in 0..2000 {
            let at = motion.eye(1.0);
            sounds += motion.travel(if i < 1000 { 0.041 } else { 0.051 }, i >= 1000) as i32;
            assert!(motion.eye(0.0).distance(at) < 0.00001);
        }
        // Allow one increment to cross the exact boundary.
        sounds += motion.travel(0.001, true) as i32;
        assert_eq!(sounds, 40);
    }

    #[test]
    fn aim_sway_landing_and_swaps_are_consistent_at_different_frame_rates() {
        let mut p = Player::new(DVec3::ZERO, Mode::Wander);
        p.contact.floor = true;
        p.vel.x = 3.2;
        let pick = Stack::new(it::IRON_PICK, 1);
        let sample = |hz: u32| {
            let mut m = Motion::default();
            m.land(2.0);
            m.release(1.0);
            let mut h = Hands::new(Stack::EMPTY);
            let dt = 1.0 / hz as f32;
            for _ in 0..hz / 6 {
                m.turn(vec2(-2.2, 0.5) * dt);
                m.update(dt, &p, true, false);
                h.update(dt, pick, false);
            }
            assert_eq!(h.held.id, pick.id);
            let a = m.eye(1.0);
            assert!(a.y > -0.08 && a.y < -0.01);
            (a, h.pose(&m, 1.0, 0.0))
        };
        let (base, h) = sample(30);
        for hz in [60, 120, 144, 240] {
            let (eye, pose) = sample(hz);
            assert!(eye.distance(base) < 1e-5);
            assert!(pose.sway.distance(h.sway) < 1e-5);
            assert!((pose.follow - h.follow).abs() < 1e-5);
            assert!((pose.raise - h.raise).abs() < 1e-5);
        }
    }

    #[test]
    fn motion_settles_and_disabling_bob_removes_landing_displacement() {
        let mut m = Motion::default();
        let p = Player::new(DVec3::ZERO, Mode::Wander);
        m.land(800.0);
        m.release(0.9);
        m.update(0.06, &p, true, false);
        assert!(m.dip < -0.01 && m.dip >= -0.08);
        assert!(m.follow() > 0.0);
        m.update(0.05, &p, false, false);
        assert_eq!(m.hand(1.0), Vec2::ZERO);
        assert_eq!(m.eye(1.0), Vec2::ZERO);
        m.land(2.0);
        m.update(1.2, &p, true, false);
        assert!(m.eye(1.0).length() < 1e-5);
        assert_eq!(m.follow(), 0.0);
    }

    #[test]
    fn using_new_tool_and_eating_last_serving_never_show_the_old_stack() {
        let pick = Stack::new(it::IRON_PICK, 1);
        let food = Stack::new(it::BARLEY_LOAF, 1);
        let mut h = Hands::new(food);
        h.consume = Some((food, 0.0));
        h.update(0.23, Stack::EMPTY, false);
        assert_eq!(h.held.id, food.id);
        assert!(!h.update(0.02, pick, false));
        h.swing = Some(0.0);
        h.update(0.01, pick, false);
        assert_eq!(h.held.id, pick.id);
        assert_eq!(h.raise, 1.0);
        assert!(h.consume.is_none());
        assert!(h.swing.is_some_and(|s| s > 0.0 && s < 0.1));
    }
}
