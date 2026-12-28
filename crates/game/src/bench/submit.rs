//! Isolate CPU submission from pipelined offscreen throughput.

use super::{Report, Scene, Studio, check_geometry, checked_frame, median, secs};
use fellspar_core::sim::DAY_SECONDS;
use glam::DVec3;

const SAMPLES: usize = 200;
const WARMUP: usize = 8;

// Keep the overlook in one streaming cell. Moving the eye invalidates the
// visibility cache. Clock and daylight advance independently of host speed.
fn moving_view(base: Scene, frame: usize) -> Scene {
    let seconds = frame as f64 / 120.0;
    Scene {
        eye: base.eye + DVec3::new(4.0, 0.0, 2.0) * seconds,
        yaw: base.yaw + frame as f32 * 0.002,
        clock: base.clock + seconds as f32,
        days: base.days + seconds / DAY_SECONDS,
        ..base
    }
}

pub(super) fn measure(r: &mut Report, st: &mut Studio, mode: &str, base: Scene) {
    println!("   CPU submit: {SAMPLES} samples per view, GPU wait after each sample excluded. Moving at a fixed 120 Hz.");
    st.settle(&base);
    for (moving, label) in [(false, "cached, frozen view and clock"), (true, "moving view, advancing clock")] {
        // Preserve the release's 200 frozen samples, including the first
        // upload. The extra 208 frames leave the following flight at the
        // same phase of the 16-frame jitter and 8-frame shadow schedules.
        if moving {
            for i in 1..=WARMUP {
                checked_frame(st, &moving_view(base, i), label);
            }
            st.wait();
        }
        let mut frame = WARMUP;
        let mut shadow_frames = 0;
        let mut frame_ms = Vec::with_capacity(SAMPLES);
        let cpu = median(SAMPLES, || {
            frame += 1;
            let scene = if moving { moving_view(base, frame) } else { base };
            let began = std::time::Instant::now();
            let elapsed = secs(|| st.frame(&scene));
            st.wait();
            frame_ms.push(began.elapsed().as_secs_f64()*1000.0);
            check_geometry(&st.renderer.terrain.stats, label);
            // Count frames with nonempty terrain shadow draws. The public
            // stats do not expose individual cascades or actor-only passes.
            shadow_frames += usize::from(st.renderer.terrain.stats.quads_shadow > 0);
            elapsed
        });
        // A fenced sample is wall time until scene work has completed, not
        // display present latency. Keep quantiles and tail mean outside the loop.
        frame_ms.sort_by(f64::total_cmp);
        for (label_q, rank) in [("p50", 50), ("p95", 95), ("p99", 99)] {
            r.add(&format!("{mode}: fenced frame {label_q} ({label})"),
                  frame_ms[(rank*SAMPLES).div_ceil(100) - 1], "ms");
        }
        let worst = &frame_ms[SAMPLES-SAMPLES.div_ceil(100)..];
        r.add(&format!("{mode}: fenced slowest 1% mean ({label})"),
              1000.0*worst.len() as f64 / worst.iter().sum::<f64>(), "frames/s");
        let stats = &st.renderer.terrain.stats;
        r.add(&format!("{mode}: CPU submit median ({label})"), cpu * 1e3, "ms");
        r.add(&format!("{mode}: terrain shadow frames per {SAMPLES} ({label})"), shadow_frames as f64, "frames");
        println!("   {} sections, {:.2} M quads on the GPU, {:.2} M drawn", stats.sections, stats.quads_total as f64 / 1e6, stats.quads_drawn as f64 / 1e6);
        println!("   {:?}", st.renderer.times);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Quality;
    use fellspar_core::stream::StreamConfig;

    #[test]
    fn movement_advances_every_frame_without_replanning_stream() {
        let base = Scene { eye: DVec3::new(1280.5, 300.0, -511.5), yaw: 1.0, clock: 5.0, days: 0.40, ..Default::default() };
        let mut last = base;
        for i in 1..=WARMUP + SAMPLES {
            let scene = moving_view(base, i);
            assert_ne!(scene.eye, last.eye);
            assert!(scene.yaw > last.yaw && scene.clock > last.clock && scene.days > last.days);
            assert_eq!((scene.eye / 16.0).floor(), (base.eye / 16.0).floor());
            last = scene;
        }
    }

    #[test]
    #[ignore = "requires a wgpu adapter"]
    fn moving_view_draws_more_terrain_shadows_than_cached_view() {
        let config = StreamConfig { detail: 3.0, horizon: 256.0, workers: 2 };
        let mut st = Studio::new(2026, 320, 180, config, Quality { shadow_size: 512, ..Quality::default() });
        let base = Scene { eye: DVec3::new(1280.5, 300.0, -511.5), yaw: 1.0, pitch: -0.22, clock: 5.0, days: 0.40, horizon: 256.0, ..Default::default() };
        let mut r = Report(Vec::new());
        measure(&mut r, &mut st, "test", base);
        let draws: Vec<_> = r.0.iter().filter(|row| row.2 == "frames").map(|row| row.1).collect();
        assert_eq!(draws.len(), 2);
        assert!(draws[0] < draws[1] && draws[1] <= SAMPLES as f64, "{draws:?}");
    }
}
