//! A black, unlit target receives no surface lighting and casts no shadow.
//! The centre band sees only the intervening water, even during the pan.
use super::*;
use crate::{
    paint::{items::Skin, skin_layer},
    render::actors::{UNLIT, rgb},
};
use glam::{Mat4, vec3};

const W: u32 = 480;
const H: u32 = 270;
const ROW: usize = 72;
// Across, towards and away from the morning sun.
const HEADINGS: [f32; 3] = [0.0, 113.0, 293.0];

fn quality(taa: bool) -> Quality {
    Quality { taa, bloom: false, shadow_size: 1024, reflections: 0, ..Default::default() }
}

fn ocean() -> (Studio, Scene) {
    let cfg = StreamConfig { detail: 3.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, W, H, cfg, quality(false));
    let s = Scene {
        eye: DVec3::new(-1799.5, -6.125, 1700.5),
        clock: 40.0,
        days: 0.38,
        clouds: 0.0,
        horizon: 640.0,
        ..Default::default()
    };
    st.settle(&s);
    (st, s)
}

fn panel(st: &mut Studio, yaw: f32, distance: f32, colour: u32) {
    st.stage.clear();
    st.stage.at = Mat4::from_rotation_y(-yaw);
    st.stage.flags = UNLIT;
    st.stage.cube(vec3(0.0, 0.0, -distance), vec3(48.0, 10.0, 0.1), skin_layer(Skin::Plain), rgb(colour));
}

fn capture(st: &mut Studio, s: Scene) -> Vec<u8> {
    let s = s.in_world(&st.world);
    assert_eq!(s.submerged, 1);
    assert!((s.immersion + s.eye.y as f32 + 0.125).abs() < 0.001);
    st.frame(&s);
    assert!(!st.renderer.terrain.stats.clipped);
    read_pixels(&st.renderer.gpu, &st.target)
}

// Average 3x3 patches of green, the dominant luminance channel.
// Project the original rays into the frame after a horizontal turn.
fn samples(pixels: &[u8], fov: f32, turn: f32) -> Vec<f32> {
    let focal = 0.5 * H as f32 / (0.5 * fov).tan();
    let (sin, cos) = turn.sin_cos();
    let mut out = Vec::new();
    for y in (-18..18).step_by(3) {
        for column in 0..ROW {
            let x = 3.0 * (column as f32 + 0.5 - ROW as f32 / 2.0);
            let y = y as f32 + 1.5;
            let z = cos + sin * x / focal;
            let u = (W as f32 * 0.5 + (cos * x - sin * focal) / z) as usize;
            let v = (H as f32 * 0.5 + y / z) as usize;
            let mut sum = 0;
            for j in v - 1..=v + 1 {
                for i in u - 1..=u + 1 {
                    sum += u32::from(pixels[(j * W as usize + i) * 4 + 1]);
                }
            }
            out.push(sum as f32 / 9.0);
        }
    }
    out
}

fn mean(a: &[f32]) -> f32 {
    a.iter().sum::<f32>() / a.len() as f32
}

fn difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
}

fn dark_target(st: &mut Studio, view: Scene, taa: bool) -> Vec<f32> {
    panel(st, view.yaw, 20.0, 0);
    st.renderer.cut();
    if taa {
        let scene = view.in_world(&st.world);
        for _ in 0..16 {
            st.frame(&scene);
        }
    }
    samples(&capture(st, view), view.fov_y, 0.0)
}

#[test]
#[ignore = "requires a GPU"]
fn the_sun_is_visible_through_the_surface_at_its_refracted_angle() {
    let (mut st, s) = ocean();
    for days in [0.38, 0.62] {
        // Snell's law contracts the horizontal component of the ray.
        let sun = crate::render::sky::in_dimension(s.dimension, days, 0.0, 0.0).sun;
        let yaw = sun.x.atan2(-sun.z);
        let pitch = (sun.x.hypot(sun.z) * 0.75).acos();
        let [toward, away] = [yaw, yaw + std::f32::consts::PI].map(|yaw| {
            let pixels = capture(&mut st, Scene { days, yaw, pitch, ..s });
            // Allow the disc to wander a little with the ripples. Use
            // several patches so a single bright pixel cannot pass.
            let band = samples(&pixels, s.fov_y, 0.0);
            let mut centre: Vec<_> = band
                .as_chunks::<ROW>().0.iter()
                .flat_map(|row| row[ROW / 2 - 6..ROW / 2 + 6].iter().copied())
                .collect();
            centre.sort_unstable_by(f32::total_cmp);
            mean(&centre[centre.len() - 4..])
        });
        println!("day {days}, highlights towards sun {toward:.1}, away {away:.1}");
        assert!(toward > away + 15.0, "missing sun through the surface");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn submerged_objects_lose_contrast_with_distance() {
    let (mut st, s) = ocean();
    for yaw in HEADINGS {
        let view = Scene { yaw: yaw.to_radians(), ..s };
        let [near, mid, far] = [4.0, 20.0, 40.0].map(|distance| {
            let [black, white] = [0, 0xffffff].map(|colour| {
                panel(&mut st, view.yaw, distance, colour);
                mean(&samples(&capture(&mut st, view), view.fov_y, 0.0))
            });
            white - black
        });
        println!("yaw {yaw}, target contrast at 4/20/40 blocks: {near:.1}/{mid:.1}/{far:.1}");
        assert!(near > 100.0 && mid > 0.15 * near, "lost nearby detail");
        assert!(mid < 0.85 * near && far < 0.85 * mid, "missing water absorption");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn light_in_open_water_fades_with_depth_night_and_cover() {
    use fellspar_core::block::id;
    let (mut st, s) = ocean();
    // Equal path lengths on opposite sides have the same attenuation and
    // vignette. Their difference picks up streaks even if the fog is bright.
    let measure = |st: &mut Studio, name: &str, scene: Scene| {
        [false, true].map(|taa| {
            st.renderer.set_quality(quality(taa), W, H);
            let mut light = Vec::new();
            let mut opposite = Vec::new();
            for yaw in HEADINGS {
                let view = Scene { yaw: yaw.to_radians(), ..scene };
                let a = dark_target(st, view, taa);
                // Mirror each row separately to cancel the depth gradient.
                opposite.extend(a.as_chunks::<ROW>().0.iter().flat_map(|row| row.iter().rev().copied()));
                light.extend(a);
            }
            let avg = mean(&light);
            let variation = difference(&light, &opposite);
            light.sort_unstable_by(f32::total_cmp);
            let bright = light[light.len() * 99 / 100];
            println!(
                "taa {taa} {name}: mean {avg:.2}, p99 {bright:.2}, opposite-ray difference {variation:.2}"
            );
            (avg, bright, variation)
        })
    };
    let open = measure(&mut st, "sunlit", s);
    // Rebuilding the targets must clear old illumination and recreate it
    // when the setting is restored, even if cascades are disabled.
    let toggle = |st: &mut Studio, sunbeams| {
        st.renderer.set_quality(Quality { sunbeams, shadow_size: 0, ..quality(false) }, W, H);
        dark_target(st, Scene { yaw: 113.0_f32.to_radians(), ..s }, false)
    };
    let on = toggle(&mut st, true);
    let off = toggle(&mut st, false);
    assert!(mean(&on) > mean(&off) + 5.0, "Sunbeams did not change the open water");
    assert!(difference(&on, &toggle(&mut st, true)) < 0.5, "sunbeams did not return");
    let below = measure(&mut st, "48 blocks down", Scene { eye: s.eye.with_y(-48.125), ..s });
    let midnight = measure(&mut st, "midnight", Scene { days: 0.0, ..s });

    // A solid deck above sea level keeps the water column and all sight
    // lines intact, but casts a shadow over the full path to the panel.
    let p = s.eye.floor().as_ivec3();
    for z in -32..=32 {
        for x in -32..=32 {
            st.world.set(p.x + x, 1, p.z + z, id::DARK_BRICK).unwrap();
        }
    }
    st.settle(&s);
    let covered = measure(&mut st, "under deck", s);
    let shaded = toggle(&mut st, true);
    assert!(difference(&shaded, &toggle(&mut st, false)) < 0.5, "shafts leaked without shadows");
    for (i, (day, lit, streaks)) in open.into_iter().enumerate() {
        let (deep, _, faded) = below[i];
        let (night, _, dark) = midnight[i];
        let (_, roof, shaded) = covered[i];
        assert!(day > deep * 1.15 && night < day * 0.6, "water stayed bright");
        assert!(streaks > 1.0, "uniform daylight fog");
        assert!(faded < streaks * 0.7 && dark < streaks * 0.5, "shafts at depth or in darkness");
        assert!(roof < lit && shaded < streaks * 0.6, "sunlight leaked through the deck");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn underwater_light_tracks_the_world_during_a_turn() {
    let (mut st, s) = ocean();
    let errors = [false, true].map(|taa| {
        st.renderer.set_quality(quality(taa), W, H);
        let mut aligned_error = 0.0;
        let mut screen_error = 0.0;
        for yaw in HEADINGS {
            let view = Scene { yaw: yaw.to_radians(), ..s };
            let start = dark_target(&mut st, view, taa);
            let still = difference(&start, &samples(&capture(&mut st, view), view.fov_y, 0.0));
            let mut worst = 0.0_f32;
            let mut screen = 0.0;
            for i in 1..=6 {
                let turn = (i as f32).to_radians();
                let next = Scene { yaw: view.yaw + turn, clock: view.clock + i as f32 / 120.0, ..view };
                let pixels = capture(&mut st, next);
                worst = worst.max(difference(&start, &samples(&pixels, view.fov_y, turn)));
                screen = difference(&start, &samples(&pixels, view.fov_y, 0.0));
            }
            println!("taa {taa} yaw {yaw}: still {still:.2}, worst aligned {worst:.2}, screen {screen:.2}");
            assert!(still < 1.0, "static light flickers");
            assert!(worst < 1.0 + screen * 0.75, "light jumped during the turn");
            aligned_error += worst;
            screen_error += screen;
        }
        (aligned_error, screen_error)
    });
    // Looking away from the sun can yield a nearly featureless view.
    // Require motion across the set, and a better match in world space.
    for (aligned_error, screen_error) in errors {
        assert!(screen_error > HEADINGS.len() as f32, "no visible movement");
        assert!(aligned_error < screen_error * 0.75, "light followed the camera");
    }
}
