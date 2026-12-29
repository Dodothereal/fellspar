//! Pixel checks against the actual game pipelines and a settled coastal view.
use super::*;

#[test]
#[ignore = "requires a GPU"]
fn open_water_reflects_islands_and_transmits_the_sky_from_below() {
    // At Coral Shoals the island hangs over the right half of the water.
    // Looking down also pushes the island completely off screen.
    let (w, h) = (800, 450);
    let q = Quality { taa: false, bloom: false, shadow_size: 1024, ..Default::default() };
    let mut st = Studio::new(2026, w, h, Default::default(), q);
    let shore = Scene {
        eye: DVec3::new(-319.5, 4.0, -895.5),
        pitch: -8.0f32.to_radians(), days: 0.38, clock: 40.0,
        ..Default::default()
    };
    st.settle(&shore);
    let mut capture = |s: Scene, reflections| {
        let s = s.in_world(&st.world);
        st.renderer.set_quality(Quality { reflections, ..q }, w, h);
        st.frame(&s);
        assert!(!st.renderer.terrain.stats.clipped);
        let pixels = read_pixels(&st.renderer.gpu, &st.target);
        (s, pixels)
    };
    for pitch in [-8.0_f32, -34.0] {
        let s = Scene { pitch: pitch.to_radians(), ..shore };
        let (_, sky) = capture(s, 0);
        let (_, world) = capture(s, 2);
        let darker = (0..w*h).filter(|i| {
            let (x, y) = (i % w, i / w);
            let j = (i * 4 + 1) as usize;
            x > w * 3 / 5 && y < h * 2 / 3 && sky[j].saturating_sub(world[j]) > 25
        }).count();
        println!("island at {pitch} degrees covers {darker} high-contrast reflection pixels");
        assert!(darker > 1000, "island missing when pitched {pitch}");
    }
    let submerged = Scene { eye: shore.eye.with_y(-2.5), pitch: 72.0_f32.to_radians(), ..shore };
    let (s, clouds) = capture(submerged, 2);
    assert_eq!(s.submerged, 1);
    assert!((s.immersion - 2.375).abs() < 0.001);
    let (_, clear) = capture(Scene { clouds: 0.0, ..submerged }, 2);
    let changed = clouds.as_chunks::<4>().0.iter().zip(clear.as_chunks::<4>().0).filter(|(a, b)| a[0].abs_diff(b[0]) > 28).count();
    println!("{changed} pixels of cloud visible under water");
    assert!(changed > 1500, "the submerged camera cannot see through the surface");
    let sideways = Scene { pitch: 26.0f32.to_radians(), ..submerged };
    let (_, plain) = capture(sideways, 0);
    let (_, internally_reflected) = capture(sideways, 2);
    let changed = plain.as_chunks::<4>().0.iter().zip(internally_reflected.as_chunks::<4>().0)
        .filter(|(a, b)| a[1].abs_diff(b[1]) > 12).count();
    assert!(changed > 1000, "the seabed should reflect at grazing angles");
    let (air, _) = capture(Scene { eye: shore.eye.with_y(-0.1), ..shore }, 2);
    assert_eq!((air.submerged, air.immersion), (0, 0.0));

    // A red panel 31 degrees above the horizontal is outside the Snell
    // window without refraction. Its transmitted image should rise to
    // about 49 degrees, well above the centre of this 36 degree view.
    use crate::{paint::{items::Skin, skin_layer}, render::actors::{UNLIT, rgb}};
    use glam::Vec3;
    let upward = Scene { pitch: 36.0_f32.to_radians(), ..submerged }.in_world(&st.world);
    st.frame(&upward);
    let empty = read_pixels(&st.renderer.gpu, &st.target);
    st.stage.flags = UNLIT;
    st.stage.cube(Vec3::new(0.0, 12.0, -20.0), Vec3::new(6.0, 5.0, 0.3), skin_layer(Skin::Plain), rgb(0xff0000));
    st.frame(&upward);
    let marked = read_pixels(&st.renderer.gpu, &st.target);
    let mut halves = [0; 2];
    for (i, (p, q)) in empty.as_chunks::<4>().0.iter().zip(marked.as_chunks::<4>().0).enumerate() {
        if p[1].saturating_sub(q[1]) > 25 { halves[usize::from(i as u32 / w > h / 2)] += 1; }
    }
    println!("image of above-water marker through surface: {halves:?}");
    assert!(halves[0] > 300 && halves[1] < 20);

    // At 50 degrees the far air ray passes well beyond this low bridge.
    // Starting the refracted ray at the water puts it under the deck.
    st.stage.clear();
    let bridge = Scene { pitch: 50.0_f32.to_radians(), ..s };
    st.frame(&bridge);
    let empty = read_pixels(&st.renderer.gpu, &st.target);
    st.stage.flags = UNLIT;
    st.stage.cube(Vec3::new(0.0, s.immersion + 1.1, -3.25), Vec3::new(3.0, 0.2, 1.8), skin_layer(Skin::Plain), rgb(0xff0000));
    st.frame(&bridge);
    let marked = read_pixels(&st.renderer.gpu, &st.target);
    let count = (0..w*h).filter(|i| {
        let j = (i * 4 + 1) as usize;
        (i % w).abs_diff(w / 2) < 70 && (i / w).abs_diff(h / 2) < 12 && empty[j].saturating_sub(marked[j]) > 25
    }).count();
    println!("{count} pixels of low bridge overhead in the centre of the lens");
    assert!(count > 1200, "nearby deck disappeared through the surface");

    // Rays with a vertical component below sqrt(1 - (3/4)^2) must
    // reflect. A band of clamped, horizontal rays would smear this red
    // wall down into the seabed. Allow a margin for the moving ripples.
    st.stage.clear();
    let rim = Scene { pitch: 26.0f32.to_radians(), ..s };
    st.frame(&rim);
    let empty = read_pixels(&st.renderer.gpu, &st.target);
    st.stage.flags = UNLIT;
    st.stage.cube(Vec3::new(0.0, s.immersion + 6.0, -40.0), Vec3::new(54.0, 13.0, 0.4), skin_layer(Skin::Plain), rgb(0xff0000));
    st.frame(&rim);
    let marked = read_pixels(&st.renderer.gpu, &st.target);
    let (sin, cos) = rim.pitch.sin_cos();
    let scale = (0.5 * rim.fov_y).tan() / h as f32;
    let (mut outside, mut inside) = (0, 0);
    for (i, (p, q)) in empty.as_chunks::<4>().0.iter().zip(marked.as_chunks::<4>().0).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        if x.abs_diff(w / 2) > 120 || p[1].saturating_sub(q[1]) < 10 { continue; }
        let nx = ((2 * x + 1) as f32 - w as f32) * scale;
        let ny = (h as f32 - (2 * y + 1) as f32) * scale;
        let up = (sin + cos * ny) / (1.0 + nx * nx + ny * ny).sqrt();
        if (0.61..0.645).contains(&up) { outside += 1; }
        if (0.665..0.698).contains(&up) { inside += 1; }
    }
    println!("wall pixels outside and inside the critical angle: {outside}, {inside}");
    assert!(outside < 10 && inside > 300);
}

#[test]
#[ignore = "requires a GPU"]
fn the_near_plane_does_not_cut_a_hole_in_the_surface_when_emerging() {
    let (w, h) = (800, 450);
    let q = Quality { taa: false, bloom: false, shadow_size: 0, ..Default::default() };
    let cfg = StreamConfig { detail: 4.0, horizon: 768.0, ..Default::default() };
    let mut st = Studio::new(2026, w, h, cfg, q);
    let s = Scene {
        // Deep water keeps the reflected bottom dark enough to distinguish
        // it from the sky, including with full world reflections enabled.
        eye: DVec3::new(-1799.5, -0.15, 1700.5),
        pitch: 89.9f32.to_radians(), days: 0.38, clock: 35.0,
        ..Default::default()
    };
    st.settle(&s);
    for reflections in 0..=2 {
        st.renderer.set_quality(Quality { reflections, ..q }, w, h);
        let mut sample = |depth: f64| {
            let scene = Scene { eye: s.eye.with_y(-0.125 - depth), ..s }.in_world(&st.world);
            assert!((scene.immersion - depth as f32).abs() < 1e-5);
            st.renderer.cut();
            st.frame(&scene);
            let px = read_pixels(&st.renderer.gpu, &st.target);
            // Corners lie outside Snell's window. Sky there means the
            // interface clipped away before it could reflect the seabed.
            let mut corners = 0u32;
            let mut middle = 0u32;
            let mut n = 0;
            for y in 0..30 {
                for x in 0..24 {
                    for (u, v) in [(x, y), (w-1-x, y), (x, h-1-y), (w-1-x, h-1-y)] {
                        corners += u32::from(px[((v * w + u) * 4 + 1) as usize]);
                        middle += u32::from(px[(((y + 200) * w + x + 388) * 4 + 1) as usize]);
                        n += 1;
                    }
                }
            }
            (corners / n, middle / n)
        };
        let reference = sample(0.20);
        for depth in [0.025, 0.004] {
            let (corners, sky) = sample(depth);
            println!("mode {reflections}, immersion {depth}: corners {corners}, sky {sky} (reference {reference:?})");
            assert!(corners.abs_diff(reference.0) < 20 && sky > corners + 25);
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn looking_up_from_water_brings_offscreen_land_inside_the_lens() {
    use fellspar_core::block::id;
    let (w, h) = (800, 450);
    let q = Quality { taa: false, bloom: false, shadow_size: 0, ..Default::default() };
    let cfg = StreamConfig { detail: 4.0, horizon: 768.0, ..Default::default() };
    let mut st = Studio::new(2026, w, h, cfg, q);
    let scene = Scene {
        eye: DVec3::new(-319.5, -1.6, -895.5),
        pitch: 89.9f32.to_radians(), days: 0.38, clock: 35.0,
        ..Default::default()
    };
    st.settle(&scene);
    let scene = scene.in_world(&st.world);
    assert_eq!(scene.submerged, 1);
    let capture = |st: &mut Studio, s: Scene, reflections| {
        st.renderer.set_quality(Quality { reflections, ..q }, w, h);
        st.renderer.cut();
        st.frame(&s);
        assert!(!st.renderer.terrain.stats.clipped);
        read_pixels(&st.renderer.gpu, &st.target)
    };
    let back = Scene { yaw: std::f32::consts::PI, ..scene };
    let back_clear = capture(&mut st, back, 2);
    let clear = capture(&mut st, scene, 2);
    let screen = capture(&mut st, scene, 1);
    // At most 28 degrees above the horizontal. The direct lens ends
    // above 38 degrees on this side, but the bent one reaches the shore.
    for z in -903..=-889 {
        for y in 1..=10 {
            st.world.set(-296, y, z, id::DARK_BRICK).unwrap();
        }
    }
    st.settle(&scene);
    let count = |before: &[u8], after: &[u8]| {
        let mut sides = [0; 2];
        for (i, (p, q)) in before.as_chunks::<4>().0.iter().zip(after.as_chunks::<4>().0).enumerate() {
            if p[1].saturating_sub(q[1]) > 25 { sides[usize::from(i as u32 % w >= w / 2)] += 1; }
        }
        sides
    };
    assert_eq!(count(&screen, &capture(&mut st, scene, 1)), [0, 0]);
    let wall = count(&clear, &capture(&mut st, scene, 2));
    println!("offscreen wall seen through the surface: {wall:?}");
    assert!(wall[0] == 0 && wall[1] > 1000);
    // Turning around exchanges the two halves of the lens.
    let turned = count(&back_clear, &capture(&mut st, back, 2));
    println!("shore after a half turn: {turned:?}");
    assert!(turned[0] > 1000 && turned[1] == 0);

    // A flat, low wall in one section can merge into a single long quad.
    // Its upper edge is 1.125 blocks above water and at least 8.5 away.
    // Refraction compresses it to the outermost ring of the window.
    let wide = Scene { eye: scene.eye.with_z(-879.5), ..scene }.in_world(&st.world);
    assert_eq!(wide.submerged, 1);
    let clear = capture(&mut st, wide, 2);
    use fellspar_core::{mesh::{Quad, SectionMesh}, stream::{Node, SceneEvent}, tex::Tex};
    let node = Node { level: 0, x: -10, z: -28 };
    let long_face = SectionMesh {
        quads: vec![Quad::new(9 * 8, 0, 2 * 8, 29 * 8, 8, 1, Tex::DarkBrick as u32, 255, [15; 4])],
        start: [0, 0, 1, 1, 1, 1, 1, 1, 1, 1],
        ..Default::default()
    };
    st.stream.events.push(SceneEvent::PutSection(node, 0, long_face));
    let low = capture(&mut st, wide, 2);
    let radius = h as f32 * 0.5 * (3.0 / 7f32.sqrt()) / (wide.fov_y * 0.5).tan();
    let (mut rim, mut centre) = (0, 0);
    for (i, (p, q)) in clear.as_chunks::<4>().0.iter().zip(low.as_chunks::<4>().0).enumerate() {
        if p[1].saturating_sub(q[1]) <= 25 { continue; }
        let dx = (i as u32 % w) as f32 + 0.5 - w as f32 * 0.5;
        let dy = (i as u32 / w) as f32 + 0.5 - h as f32 * 0.5;
        if dx.hypot(dy) < radius * 0.9 { centre += 1; } else { rim += 1; }
    }
    println!("low wall pixels at the rim and inside: {rim}, {centre}");
    assert!(rim > 400 && centre < 10, "a flat wall bowed into the sky");
}

#[test]
#[ignore = "requires a GPU"]
fn wildlife_moves_in_the_mirror_between_landscape_captures() {
    use crate::models::{self, Pose};
    use fellspar_core::creature::Kind;
    use glam::{Mat4, Vec3};
    let (w, h) = (800, 450);
    let q = Quality { taa: false, bloom: false, shadow_size: 0, ..Default::default() };
    let cfg = StreamConfig { detail: 4.0, horizon: 1024.0, ..Default::default() };
    let mut st = Studio::new(2026, w, h, cfg, q);
    let s = Scene {
        eye: DVec3::new(-319.5, 1.4, -895.5),
        pitch: -0.14, days: 0.38, clock: 40.0, horizon: 1024.0, ..Default::default()
    };
    st.settle(&s);
    st.frame(&s);
    // Freeze sky, lens, terrain and shadows. For each pose, compare the
    // same fully visible animal with and without its mirror draw.
    for (x, age) in [(-2.0, 0.0), (2.0, 5.7)] {
        st.stage.clear();
        st.stage.at = Mat4::from_translation(Vec3::new(x, -1.55, -7.0)) * Mat4::from_rotation_y(1.7);
        models::draw(&mut st.stage, Kind::Bramblehart, &Pose { age, seed: 11, ..Default::default() });
        st.frame(&s);
        let a = read_pixels(&st.renderer.gpu, &st.target);
        st.stage.world_end = st.stage.list.len() as u32;
        st.frame(&s);
        let b = read_pixels(&st.renderer.gpu, &st.target);
        let mut sides = [0; 2];
        for (i, (p, q)) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).enumerate() {
            if p[1].abs_diff(q[1]) > 12 {
                assert!(i as u32 / w > h / 2, "reflection leaked above the animal");
                sides[usize::from(i as u32 % w > w / 2)] += 1;
            }
        }
        println!("reflected hart at {x} covers {sides:?} pixels");
        assert!(sides[usize::from(x > 0.0)] > 100);
        assert_eq!(sides[usize::from(x < 0.0)], 0, "stale reflection");
        st.stage.world_end = 0;
        st.frame(&s);
        assert!(a == read_pixels(&st.renderer.gpu, &st.target), "stale actor layer");
    }
}

mod sunlight;
