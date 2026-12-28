//! Offscreen frame throughput at Coral Shoals, including the final GPU wait.
use super::*;

#[test]
#[ignore = "requires a GPU, run alone with --nocapture"]
fn rotating_water_views() {
    const WARMUP: i32 = 64;
    const FRAMES: i32 = 192;
    const SURFACE: f64 = -0.125;
    let (w, h) = (1920, 1080);
    let mut st = Studio::new(2026, w, h, StreamConfig::default(), Quality::default());
    let kelp = Scene {
        eye: DVec3::new(-319.5, -4.6, -895.5),
        yaw: 113.0_f32.to_radians(),
        pitch: 35.0_f32.to_radians(),
        days: 0.38,
        clock: 40.0,
        ..Scene::default()
    };
    // Streaming depends only on x and z, shared by every view.
    st.settle(&kelp);
    println!("{w}x{h} on {}, {WARMUP} warmup + {FRAMES} measured frames per case", st.renderer.gpu.name);
    for (mode, reflections, sunbeams) in [("high/world", 2, true), ("no-shafts", 2, false), ("sky", 0, true)] {
        st.renderer.set_quality(Quality { reflections, sunbeams, ..Quality::default() }, w, h);
        for (name, y, pitch) in [
            ("above", 4.0, -8.0_f32.to_radians()),
            ("kelp", kelp.eye.y, kelp.pitch),
            ("surface", SURFACE - 0.01, 89.9_f32.to_radians()),
            ("up", SURFACE - 2.5, 53.0_f32.to_radians()),
            ("level", kelp.eye.y, 0.0),
        ] {
            let view = Scene { eye: kelp.eye.with_y(y), pitch, ..kelp }.in_world(&st.world);
            assert_eq!(view.submerged, u8::from(y < SURFACE), "{name}");
            // Pan continuously through the reference yaw at the midpoint.
            let frame = |st: &mut Studio, i: i32| {
                let offset = (i - FRAMES / 2) as f32;
                st.frame(&Scene {
                    yaw: view.yaw + offset * 0.002,
                    clock: view.clock + offset / 120.0,
                    ..view
                });
                assert!(!st.renderer.terrain.stats.clipped, "{name}");
            };
            st.renderer.cut();
            for i in -WARMUP..0 {
                frame(&mut st, i);
            }
            st.wait();
            let start = Instant::now();
            for i in 0..FRAMES {
                frame(&mut st, i);
            }
            st.wait();
            let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
            println!("{mode:10} {name:7} depth={:.3}  {ms:.3} ms/frame  {:.1} fps", view.immersion, 1000.0 / ms);
        }
    }
}
