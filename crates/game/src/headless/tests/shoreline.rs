//! The camera is jittered on every frame, so the waterline depends on
//! temporal smoothing to hold still.
use super::*;

/// Pixels that jump visibly from one frame of a frozen view to the next.
fn shimmer(eye: DVec3, pitch: f32) -> usize {
    let (w, h) = (960, 540);
    let config = StreamConfig::default();
    let mut st = Studio::new(2026, w, h, config, Quality::default());
    let scene = Scene { eye, pitch, days: 0.38, clock: 30.0, clouds: 0.42, horizon: config.horizon as f32, fov_y: 74f32.to_radians(), ..Default::default() };
    st.settle(&scene);
    for _ in 0..64 { st.frame(&scene); }
    let mut before = read_pixels(&st.renderer.gpu, &st.target);
    let mut loud = 0;
    for _ in 0..16 {
        st.frame(&scene);
        let now = read_pixels(&st.renderer.gpu, &st.target);
        for (a, b) in before.as_chunks::<4>().0.iter().zip(now.as_chunks::<4>().0) {
            let step = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap();
            loud += usize::from(step > 24);
        }
        before = now;
    }
    loud / 16
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn a_still_shoreline_does_not_shimmer() {
    // Without a stable waterline these views reach 274, 380 and 1594.
    for (name, eye, pitch, limit) in [
        ("shore", DVec3::new(-319.5, 1.55, -895.5), -0.19, 60),
        ("reef", DVec3::new(-319.5, 4.0, -895.5), -0.14, 60),
        ("bay", DVec3::new(0.5, 14.0, 0.5), -0.2, 500),
    ] {
        let loud = shimmer(eye, pitch);
        println!("{name}: {loud} shimmering pixels");
        assert!(loud < limit, "{name}: {loud} pixels shimmer in a still view");
    }
}
