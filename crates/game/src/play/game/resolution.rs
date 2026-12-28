//! Adapt just the 3D buffers to sustained changes in frame time. Menus and
//! text are always drawn at the window's native resolution.

use super::Settings;

pub(super) fn target(settings: &Settings, refresh_hz: Option<f32>) -> f32 {
    let mut fps = settings.auto_fps as f32;
    if settings.frame_limit > 0 { fps = fps.min(settings.frame_limit as f32); }
    if let Some(hz) = refresh_hz { fps = fps.min(hz); }
    fps
}

#[derive(Default)]
pub(super) struct Adaptive {
    goal: f32,
    elapsed: f32,
    load: f32,
    count: u32,
    // Seconds of headroom accumulated since the last slow interval.
    recovery: f32,
}

impl Adaptive {
    /// 'dt' spans presents, including any deliberate waits for vsync or the
    /// frame cap. Exclude menu time, resource reallocation and isolated hitches.
    pub fn sample(&mut self, dt: f32, prepared_ms: f32, fps: f32, current: f32, ceiling: f32) -> Option<f32> {
        if fps <= 0.0 || fps != self.goal || !dt.is_finite() || dt <= 0.0 {
            *self = Self { goal: fps, ..Self::default() };
            return None;
        }
        let cost = (dt * fps).min(2.0);
        self.elapsed += cost / fps;
        // Check before averaging. A streaming burst can occupy only half a
        // sample window and still dominate the frame-time average.
        self.load += if prepared_ms * fps >= 950.0 { cost.min(1.0) } else { cost };
        self.count += 1;
        if self.elapsed < 0.75 || self.count < 12 { return None; }

        // CPU-bound frames are neutral for downscaling, but are still
        // late and must not earn an increase in render resolution.
        let load = self.load / self.count as f32;
        let actual = self.elapsed * fps / self.count as f32;
        // A capped client cannot report spare frame time. Try a small step
        // after a longer stable period, then back off if frames start slipping.
        let recovery = match actual {
            x if x < 0.84 => self.recovery + self.elapsed * 3.0,
            x if x < 1.035 => self.recovery + self.elapsed,
            _ => 0.0,
        };
        *self = Self { goal: fps, recovery, ..Self::default() };
        let scale = if load > 1.10 {
            // Shading cost roughly follows pixel count. Limit a single step,
            // since a portion of the frame is independent of resolution.
            current * (0.96 / load).sqrt().clamp(0.8, 0.94)
        } else if recovery >= 7.5 && current < ceiling {
            current + if actual < 0.84 { 0.1 } else { 0.05 }
        } else {
            return None;
        };
        let scale = ((scale * 20.0).round() / 20.0).clamp(0.5_f32.min(ceiling), ceiling);
        if (scale - current).abs() < 0.001 { return None; }
        *self = Self::default();
        Some(scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_respect_actual_presentation_and_manual_cap() {
        let mut settings = Settings::default();
        assert_eq!(target(&settings, Some(60.0)), 0.0);
        settings.auto_fps = 144;
        assert_eq!(target(&settings, None), 144.0);
        assert_eq!(target(&settings, Some(59.94)), 59.94);
        settings.frame_limit = 45;
        assert_eq!(target(&settings, Some(120.0)), 45.0);
        assert_eq!(target(&settings, Some(30.0)), 30.0);
    }

    #[test]
    fn sustained_load_lowers_scale_then_recovers_to_exact_user_limit() {
        let mut a = Adaptive::default();
        let mut scale = 1.13;
        for _ in 0..180 {
            scale = a.sample(1.0 / 32.0, 3.0, 60.0, scale, 1.13).unwrap_or(scale);
        }
        assert_eq!(scale, 0.5);
        for _ in 0..3000 {
            scale = a.sample(1.0 / 100.0, 3.0, 60.0, scale, 1.13).unwrap_or(scale);
            assert!((0.5..=1.13).contains(&scale));
        }
        assert_eq!(scale, 1.13);
        for _ in 0..200 {
            assert!(a.sample(1.0 / 25.0, 2.0, 60.0, 0.4, 0.4).is_none());
        }
    }

    #[test]
    fn keeps_detail_through_cpu_load_and_occasional_stutters() {
        let mut a = Adaptive::default();
        for i in 0..1200 {
            let dt = if i % 71 == 0 { 0.206 } else { 1.0 / 60.0 };
            assert!(a.sample(dt, 2.0, 60.0, 1.0, 1.0).is_none());
        }
        for _ in 0..600 {
            assert!(a.sample(1.0 / 30.0, 28.0, 60.0, 0.75, 1.0).is_none());
        }
    }

    #[test]
    fn short_bursts_separated_by_menu_time_do_not_accumulate() {
        let mut a = Adaptive::default();
        for _ in 0..10 {
            for _ in 0..9 {
                assert!(a.sample(1.0 / 30.0, 3.0, 60.0, 1.0, 1.0).is_none());
            }
            assert!(a.sample(0.1, 2.0, 0.0, 1.0, 1.0).is_none());
        }
    }

    #[test]
    fn persistent_frames_at_the_simulation_clamp_can_still_reduce_scale() {
        let mut a = Adaptive::default();
        let mut scale = 1.0;
        for _ in 0..60 {
            scale = a.sample(0.25, 4.0, 60.0, scale, 1.0).unwrap_or(scale);
        }
        assert!(scale < 0.8);
    }

    #[test]
    fn steady_vsync_can_slowly_regain_lost_detail() {
        let mut a = Adaptive::default();
        for _ in 0..350 {
            assert!(a.sample(1.0 / 60.0, 4.0, 60.0, 0.75, 1.0).is_none());
        }
        assert_eq!((0..250).find_map(|_| a.sample(1.0 / 60.0, 4.0, 60.0, 0.75, 1.0)), Some(0.8));
    }
}
