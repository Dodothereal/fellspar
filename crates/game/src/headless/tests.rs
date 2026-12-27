use super::*;
use glam::DVec3;

#[test]
#[ignore = "requires a GPU"]
fn still_view_without_temporal_smoothing_does_not_flicker() {
    let (w, h) = (960, 540);
    let raw = Quality {
        shadow_size: 0,
        taa: false,
        bloom: false,
        ..Quality::default()
    };
    let cfg = StreamConfig {
        detail: 4.0,
        horizon: 1024.0,
        ..Default::default()
    };
    let mut st = Studio::new(2026, w, h, cfg, raw);
    let scene = Scene {
        eye: DVec3::new(-50.0, 24.0, -20.0),
        yaw: 0.6,
        pitch: -0.10,
        clock: 5.0,
        days: 0.40,
        horizon: 1024.0,
        ..Scene::default()
    };
    st.settle(&scene);
    let mut grab = |name: &str, quality| {
        st.renderer.set_quality(quality, w, h);
        for _ in 0..12 {
            st.frame(&scene);
        }
        let first = read_pixels(&st.renderer.gpu, &st.target);
        st.frame(&scene);
        let next = read_pixels(&st.renderer.gpu, &st.target);
        if let Some(dir) = std::env::var_os("FELLSPAR_POST_SHOTS") {
            let path = std::path::Path::new(&dir).join(format!("{name}.png"));
            crate::save_png(path.to_str().unwrap(), w, h, &first);
        }
        let changed = first
            .as_chunks::<4>()
            .0
            .iter()
            .zip(next.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "{name}: {changed} of {} pixels changed at a fixed clock",
            w * h
        );
        (first, changed)
    };
    let (base, a) = grab("native", raw);
    let (bloom, b) = grab("bloom", Quality { bloom: true, ..raw });
    let (scaled, c) = grab("upscaled", Quality { scale: 0.71, ..raw });
    let _ = grab("smoothed", Quality { taa: true, ..raw });
    let (restored, d) = grab("restored", raw);
    assert_eq!([a, b, c, d], [0; 4]);
    assert!(base != bloom && base != scaled);
    assert!(
        base == restored,
        "history or bloom leaked across the setting change"
    );
}
