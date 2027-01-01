mod dive_bench;
mod water;
mod quality_oracle;
mod shoreline;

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

#[test]
#[ignore = "requires a GPU"]
fn a_swing_leaves_no_hand_colour_on_the_newly_visible_landscape() {
    use crate::{paint::{items::Skin, skin_layer}, render::actors::{HAND, UNLIT, rgb}};
    use glam::{Quat, vec3};
    let (w, h) = (480, 270);
    let q = Quality { taa: true, bloom: false, shadow_size: 0, reflections: 0, ..Default::default() };
    let cfg = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, cfg, q);
    let s = Scene { eye: DVec3::new(-50.0, 24.0, -20.0), pitch: -0.24, days: 0.4, horizon: 640.0, ..Default::default() };
    st.settle(&s);
    // Two otherwise identical swings one noise period apart. The first
    // pose has a different paint colour in each. The terrain behind it
    // must resolve the same once the hand moves to the right.
    let mut swing = |paint, turn| {
        st.renderer.cut();
        let mut frames = Vec::new();
        for (x, tint) in [(-0.49, paint), (0.49, 0x60b760)] {
            st.stage.clear();
            st.stage.flags = HAND | UNLIT;
            st.stage.held(1, vec3(x, -0.05, -1.0), Quat::IDENTITY, |stage| {
                stage.cube(glam::Vec3::ZERO, vec3(0.35, 0.65, 0.10), skin_layer(Skin::Plain), rgb(tint));
            });
            let yaw = if x < 0.0 { 0.0 } else { turn };
            st.frame(&Scene { yaw, ..s });
            frames.push(read_pixels(&st.renderer.gpu, &st.target));
        }
        st.stage.clear();
        for _ in 2..64 { st.frame(&s); }
        frames
    };
    // The fractional shift uses all five taps of the moving-camera filter.
    for turn in [0.0, 0.0025] {
        let red = swing(0xff0000, turn);
        let blue = swing(0x0000ff, turn);
        let changed = |i: usize| red[i].as_chunks::<4>().0.iter().zip(blue[i].as_chunks::<4>().0)
            .enumerate().filter(|(k, (a, b))| *k % (w as usize) < (w / 2) as usize && a[0].abs_diff(b[0]) > 2).count();
        println!("yaw {turn}: hand colour changed {} pixels, {} remain after the swing", changed(0), changed(1));
        assert!(changed(0) > 5000);
        assert_eq!(changed(1), 0);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn a_flying_animal_does_not_leave_its_colours_in_the_sky() {
    use crate::{models::{self, Pose}, render::actors::{UNLIT, rgb}};
    use fellspar_core::creature::Kind;
    use glam::{Mat4, vec3};
    let (w, h) = (512, 288);
    let q = Quality { taa: true, bloom: false, shadow_size: 0, reflections: 0, ..Default::default() };
    let cfg = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, cfg, q);
    let s = Scene { eye: DVec3::new(-50.0, 110.0, -20.0), days: 0.4, horizon: 640.0, ..Default::default() };
    st.settle(&s);
    let mut flight = |paint, turn, leaves: bool| {
        st.renderer.cut();
        let mut frames = Vec::new();
        for (x, age, tint, yaw) in [(-0.88, 0.0, paint, 0.0), (0.88, 0.04, 0x60b760, turn)] {
            st.stage.clear();
            if x < 0.0 || !leaves {
                st.stage.at = Mat4::from_translation(vec3(x, -0.22, -2.2)) * Mat4::from_rotation_y(1.55);
                st.stage.flags = UNLIT;
                models::draw(&mut st.stage, Kind::Sailwing, &Pose { age, seed: 11, ..Default::default() });
                for part in &mut st.stage.list { part.tint = rgb(tint); }
                st.stage.world_end = st.stage.list.len() as u32;
            }
            st.frame(&Scene { yaw, ..s });
            frames.push(read_pixels(&st.renderer.gpu, &st.target));
        }
        st.stage.clear();
        for _ in 2..64 { st.frame(&s); }
        frames
    };
    // Cover a still camera, a slight pan, and dropping the optional
    // attachment when there are no more animals to render.
    for (turn, leaves) in [(0.0, false), (0.0025, false), (0.0025, true)] {
        let red = flight(0xff0000, turn, leaves);
        let blue = flight(0x0000ff, turn, leaves);
        let changed = |i: usize| red[i].as_chunks::<4>().0.iter().zip(blue[i].as_chunks::<4>().0)
            .enumerate().filter(|(k, (a, b))| *k % (w as usize) < (w / 2) as usize && a[0].abs_diff(b[0]) > 2).count();
        println!("yaw {turn}: bird colour changed {} pixels, {} remain in its wake", changed(0), changed(1));
        assert!(changed(0) > 500);
        assert_eq!(changed(1), 0);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn ground_shade_stops_at_ledges_and_fades_above_the_floor() {
    use crate::{paint::{items::Skin, skin_layer}, render::actors::{UNLIT, rgb}};
    use fellspar_core::creature::Kind;
    use glam::Vec3;
    let (w, h) = (640, 360);
    let q = Quality { taa: false, bloom: false, shadow_size: 0, ..Default::default() };
    let cfg = StreamConfig { detail: 4.0, horizon: 768.0, ..Default::default() };
    let mut st = Studio::new(2026, w, h, cfg, q);
    let scene = Scene { eye: DVec3::new(0.0, 660.0, 0.0), pitch: -0.44, ..Default::default() };
    st.settle(&scene);
    // Two platforms, with a two-block step running down the centre.
    st.stage.flags = UNLIT;
    for (x, y) in [(-2.0, -2.0), (2.0, -4.0)] {
        st.stage.cube(Vec3::new(x, y, -4.0), Vec3::new(4.0, 0.25, 6.0), skin_layer(Skin::Plain), rgb(0xbcbcbc));
    }
    st.frame(&scene);
    let clear = read_pixels(&st.renderer.gpu, &st.target);
    let mut changed = |height: f32| {
        st.stage.contacts.clear();
        st.stage.ground_shade(Kind::Frostfox, Vec3::new(0.0, -1.875 + height, -4.0), 0.35, 2);
        st.frame(&scene);
        let shaded = read_pixels(&st.renderer.gpu, &st.target);
        let mut sides = [0u64; 2];
        for (i, (p, q)) in clear.as_chunks::<4>().0.iter().zip(shaded.as_chunks::<4>().0).enumerate() {
            let x = i as u32 % w;
            if x.abs_diff(w / 2) > 1 {
                sides[usize::from(x > w / 2)] += p[1].saturating_sub(q[1]) as u64;
            }
        }
        assert_eq!(sides[1], 0, "contact leaked over the step");
        sides[0]
    };
    let (ground, leap, high) = (changed(0.0), changed(0.63), changed(2.0));
    println!("contact on floor, leaping and clear of floor: {ground}, {leap}, {high}");
    assert!(ground > 500 && leap > 0 && leap < ground / 2);
    assert_eq!(high, 0);
}

mod blur_oracle;

mod materials;
