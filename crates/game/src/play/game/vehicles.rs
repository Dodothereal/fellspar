//! Vehicle controls take priority over both hands, never over pause or help.

use super::*;
use fellspar_core::vehicle::{Controls, Placement, VehicleKind};

impl Game {
    pub(super) fn choose_vehicle(&mut self, kind: VehicleKind) {
        if self.screen != Screen::Satchel
            || self.session.sim.player.mode != Mode::Shape
            || self.session.sim.fleet.current().is_some()
            || !self.bag.held.is_empty()
        {
            return;
        }
        self.close_bag();
        self.tap();
        self.wheel_steps = 0.0;
        self.session.note = None;
        self.session.ride.plan = Some(Placement { kind, turns: 0 });
    }

    fn switched_seat(&mut self) {
        self.input.release_all();
        self.session.ride = Default::default();
        self.session.release_zoom();
        self.session.note = None;
        self.session.jump_queued = false;
        self.session.named = 0.0;
        self.jump_gap = 1.0;
        self.wheel_steps = 0.0;
        self.renderer.cut();
        if self.session.sim.fleet.current().is_some() {
            self.session.say("Cannon and rockets destroy blocks and buildings.");
        }
    }

    pub(super) fn vehicle_action(&mut self) -> bool {
        let s = &mut self.session;
        if let Some(mut plan) = s.ride.plan {
            if s.sim.player.mode != Mode::Shape {
                s.ride.plan = None;
                return true;
            }
            if self.input.take(K::KeyE) || self.input.take(K::Tab) {
                self.screen = Screen::Satchel;
                return true;
            }
            if self.input.take(K::KeyF) {
                s.sim.player.flying = !s.sim.player.flying;
                s.sim.player.vel.y = 0.0;
            }
            self.wheel_steps += self.input.wheel;
            let turn = self.wheel_steps.trunc().clamp(-8.0, 8.0) as i32;
            self.wheel_steps = self.wheel_steps.fract();
            plan.turns = (plan.turns + self.input.take(K::KeyQ) as i32 + turn).rem_euclid(8);
            s.ride.plan = Some(plan);
            if self.input.clicked[0] || self.input.clicked[1] {
                let board = self.input.clicked[1];
                match s.sim.deploy_vehicle(plan, board) {
                    Err(message) => {
                        if s.sim.preview_vehicle(plan).issue.is_none() {
                            s.say(message);
                        }
                    }
                    Ok(()) => {
                        self.switched_seat();
                        if !board {
                            self.session.say("V  Board      Shift + V  Remove");
                        }
                    }
                }
            }
            return true;
        }

        let board = self.input.take(K::KeyV);
        let clicking = self.input.clicked.iter().any(|&v| v) || self.input.buttons.iter().any(|&v| v);
        if !board && !(clicking && s.sim.vehicle_target().is_some()) {
            return false;
        }
        s.sim.rest();
        s.sim.draw = 0.0;
        if board || self.input.clicked[1] {
            let remove = board && (self.input.down(K::ShiftLeft) || self.input.down(K::ShiftRight));
            match s.sim.board_vehicle(remove) {
                Err(message) => s.say(message),
                Ok(()) => self.switched_seat(),
            }
        }
        true
    }

    pub(super) fn pilot(&mut self, dt: f32, sensitivity: f32) {
        if self.input.take(K::KeyV) {
            match self.session.sim.leave_vehicle() {
                Ok(()) => self.switched_seat(),
                Err(message) => {
                    self.session.ride.release();
                    self.session.say(message);
                }
            }
            return;
        }
        if self.input.take(K::KeyM) {
            let p = self.session.sim.player.pos;
            self.atlas.open(vec2(p.x as f32, p.z as f32));
            self.screen = Screen::Atlas;
            return;
        }
        let s = &mut self.session;
        let v = s.sim.fleet.current().unwrap();
        if self.input.take(K::KeyG) {
            s.ride.direct = !s.ride.direct;
        }
        if self.input.take(K::KeyC) {
            s.ride.nose = !s.ride.nose;
            s.ride.orbit = glam::Vec2::ZERO;
            self.renderer.cut();
        }
        if self.input.take(K::KeyE) || self.input.take(K::Tab) || self.input.take(K::Slash) || self.input.take(K::KeyT) {
            s.note = Some(("Press V to get out first.".into(), 2.0));
        }

        let mut look = self.input.look * sensitivity;
        if self.settings.invert {
            look.y *= -1.0;
        }
        let centre = self.input.take(K::KeyX);
        let p = &mut s.sim.player;
        if v.kind.aircraft() {
            p.yaw = (p.yaw + look.x).rem_euclid(std::f32::consts::TAU);
            p.pitch = if centre { 0.0 } else { (p.pitch - look.y).clamp(-1.16, 1.16) };
        } else {
            // Moving the mouse looks around the car. Re-centre gradually
            // when the driver starts moving, never while inspecting it.
            let r = &mut s.ride;
            if look != glam::Vec2::ZERO {
                r.orbit += vec2(look.x, -look.y);
                r.orbit.x = (r.orbit.x + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                r.orbit.y = r.orbit.y.clamp(-0.88, 0.58);
                r.hold = 0.85;
            }
            r.hold -= dt;
            if centre {
                r.orbit = glam::Vec2::ZERO;
            }
            if r.hold <= 0.0 && v.vel.length_squared() > 5.0 {
                r.orbit *= (-4.2 * dt).exp();
            }
        }

        let keys = self.walk_keys();
        let min_alignment = self.session.sight_limit(&self.settings, self.ui.size);
        let r = &mut self.session.ride;
        r.trigger[0] |= self.input.clicked[0];
        r.trigger[1] |= self.input.clicked[1];
        r.trigger[2] |= self.input.hit(K::KeyB);
        r.controls = Controls {
            throttle: keys.forward,
            steering: keys.strafe,
            up: keys.jump,
            down: keys.sneak,
            boost: keys.sprint,
            primary: self.input.buttons[0],
            secondary: self.input.buttons[1],
            horn: self.input.down(K::KeyB),
            direct: r.direct,
            aim: None,
            min_alignment,
        };
    }
}
