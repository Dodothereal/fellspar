//! A record keeps playing while you build around its gramophone. The player
//! and the source both belong to the current session, even across a portal.
use super::{Game, K, Pos, Screen, screens::RecordAction};
use crate::audio::records::DISCS;
use fellspar_core::block::{id, id_of};
use glam::DVec3;

fn balance(offset: DVec3, look: DVec3) -> [f32; 2] {
    let distance = offset.length();
    let right = look.cross(DVec3::Y).normalize_or_zero();
    let pan = offset.dot(right) / distance.max(2.0);
    let gain = (1.0 - (distance - 6.0) / 26.0).clamp(0.0, 1.0);
    [pan, -pan].map(|p| (gain * (1.0 - 0.58 * p.max(0.0))) as f32)
}

impl Game {
    pub(super) fn record_input(&mut self, at: Pos, esc: bool) {
        use RecordAction::*;
        let input = &mut self.input;
        let action = if esc || input.take(K::KeyE) || input.take(K::Tab) {
            Close
        } else if input.take(K::Enter) || input.take(K::NumpadEnter) {
            Toggle
        } else if input.take(K::Space) {
            Stop
        } else {
            self.wheel_steps += input.wheel;
            let steps = self.wheel_steps.trunc().clamp(-1000.0, 1000.0) as i32;
            self.wheel_steps = self.wheel_steps.fract();
            let delta = if input.take(K::ArrowUp) || input.take(K::ArrowLeft) {
                -1
            } else if input.take(K::ArrowDown) || input.take(K::ArrowRight) {
                1
            } else {
                -steps
            };
            if delta == 0 {
                return;
            }
            Select((self.session.disc as i32 + delta).rem_euclid(DISCS.len() as i32) as usize)
        };
        self.record_action(at, action);
    }

    pub(super) fn record_action(&mut self, at: Pos, action: RecordAction) {
        let session = &mut self.session;
        match action {
            RecordAction::Select(i) if i < DISCS.len() => session.disc = i,
            RecordAction::Toggle => {
                let selection = Some((at, session.disc));
                if session.playing == selection {
                    session.playing = None;
                } else if DISCS[session.disc].unlocked(&session.sim) {
                    session.playing = selection;
                } else {
                    return;
                }
            }
            RecordAction::Stop => session.playing = None,
            RecordAction::Close => {
                self.screen = Screen::Play;
                self.wheel_steps = 0.0;
                self.input.release_all();
            }
            _ => return,
        }
        self.tap();
    }

    pub(super) fn update_record(&mut self, dt: f32) {
        let session = &mut self.session;
        let playback = session.playing.and_then(|((x, y, z), i)| {
            let at = DVec3::new(x as f64 + 0.5, y as f64 + 0.75, z as f64 + 0.5);
            let player = &session.sim.player;
            let offset = at - player.eye();
            if player.dead
                || offset.length_squared() >= 32.0 * 32.0
                || id_of(session.sim.world.get(x, y, z)) != id::GRAMOPHONE
                || !DISCS[i].unlocked(&session.sim)
            {
                return None;
            }
            if self.screen == Screen::Play && (self.clock * 2.0).fract() < dt * 2.0 {
                session.particles.sparks(at, 2, 0.32, 0.59, 0xffc15c, 1.1, 0.043, 0.08);
            }
            let stereo = if matches!(self.screen, Screen::Records(here) if here == (x,y,z)) {
                [1.0; 2]
            } else {
                balance(offset, player.look())
            };
            Some((i, stereo))
        });
        if playback.is_none() {
            session.playing = None;
        }
        if let Some(a) = &self.audio {
            a.record(playback);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gramophone_is_stereo_up_close_and_fades_without_inverting() {
        assert_eq!(balance(DVec3::ZERO, DVec3::Y), [1.0; 2]);
        let right = balance(DVec3::X * 5.0, -DVec3::Z);
        assert!(right[0] < 0.45 && right[1] == 1.0);
        let mut left = balance(DVec3::X * 5.0, DVec3::Z);
        left.reverse();
        assert_eq!(left, right);
        let near = balance(DVec3::X * 19.0, DVec3::Z);
        assert_eq!(near[0], 0.5);
        assert!(near[1] > 0.0 && near[1] < near[0]);
        assert_eq!(balance(DVec3::X * 32.0, DVec3::Z), [0.0; 2]);
    }
}
