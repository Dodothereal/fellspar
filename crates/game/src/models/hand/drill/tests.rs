use super::*;
use crate::models::{HandPose, hand};
use crate::render::actors::{Actor, EXTRUDED, HAND};
use fellspar_core::item::it;
use glam::{Mat4, Vec2};

fn held(id: u16, swing: f32) -> Stage {
    let pose = HandPose { swing, draw: 0.0, follow: 0.0, consume: 0.0, raise: 1.0, bob: Vec2::ZERO, sway: Vec2::ZERO };
    let mut stage = Stage { flags: HAND, ..Default::default() };
    hand(&mut stage, id, true, &pose);
    stage
}

fn center(a: &Actor) -> Vec3 {
    Vec3::from_array(a.rows.map(|r| r.w))
}

#[test]
fn working_end_turns_inside_the_jacket_and_returns_to_rest() {
    let rest = held(it::EMBER_DRILL, 0.0);
    assert!(!rest.list.is_empty());
    assert!(rest.list.iter().all(|a| a.flags & (EXTRUDED | HAND) == HAND));
    let local = |s: &Stage, a: &Actor| s.grip.unwrap().1.inverse().transform_point3(center(a)) / PX;
    let axis = rx(CANT) * Vec3::Y;
    let hot = |s: &Stage| s.list.iter().map(|a| (a.flags >> 8) & 255).sum::<u32>();
    let turning = held(it::EMBER_DRILL, 0.31);
    assert!(hot(&turning) > hot(&rest));
    let mut cutting_edges = 0;
    for (a, b) in rest.list.iter().zip(&turning.list) {
        let start = local(&rest, a);
        let hit = local(&turning, b);
        if start.dot(axis) > 28.0 && start.cross(axis).length() > 1.0 {
            assert!(start.distance(hit) > 1.0);
            assert!((start.cross(axis).length() - hit.cross(axis).length()).abs() < 0.001);
            cutting_edges += 1;
        }
        if a.tint == rgb(JADE[3]) {
            assert!(start.distance(hit) < 0.001, "loose casing");
        }
    }
    assert!(cutting_edges >= 16);
    for step in 0..=40 {
        let swing = step as f32 / 40.0;
        let s = held(it::EMBER_DRILL, swing);
        assert_eq!(s.grip.unwrap().1, held(it::FELLSPAR_PICK, swing).grip.unwrap().1);
        assert_eq!(s.at, Mat4::IDENTITY);
        assert_eq!(s.list.len(), rest.list.len());
        if swing >= 0.75 {
            for (a, b) in rest.list.iter().zip(s.list) {
                assert_eq!(a.rows, b.rows);
                assert_eq!(a.flags, b.flags);
            }
        }
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn drill_stills() {
    use crate::headless::Studio;
    use crate::models::preview::check_still;
    use crate::render::{Quality, Scene, read_pixels};
    use fellspar_core::{stream::StreamConfig, worldgen::Dimension};
    use glam::DVec3;

    let (w, h) = (1280, 800);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::in_dimension(2026, Dimension::Cinder, w, h, config, Quality { shadow_size: 1024, cascades: 2, ..Default::default() });
    let site = st.world.generator.ironworks().unwrap();
    let scene = Scene {
        dimension: Dimension::Cinder,
        eye: DVec3::new(site.x as f64 + 9.5, site.y as f64 + 1.65, site.z as f64 + 0.5),
        yaw: -FRAC_PI_2,
        pitch: 0.014,
        days: 0.42,
        clock: 10.0,
        fov_y: 74.0_f32.to_radians(),
        horizon: config.horizon as f32,
        ..Scene::default()
    };
    st.settle(&scene);
    let scene = scene.in_world(&st.world);
    for (name, swing) in [("rest", 0.0), ("lift", 0.123), ("cut", 0.36), ("close", 0.0), ("hot", 0.287)] {
        st.stage = held(it::EMBER_DRILL, swing);
        st.stage.light = crate::render::actors::light(st.world.light_at(site.x + 9, site.y + 2, site.z));
        if matches!(name, "close" | "hot") {
            let turn = rz(-0.71) * ry(if name == "hot" { 1.67 } else { 0.84 });
            let pivot = vec3(0.0, 0.0, -0.708) - turn * Vec3::Y * (14.0 * PX);
            st.stage.clear();
            st.stage.flags = HAND;
            st.stage.held(it::EMBER_DRILL, pivot, turn, |s| draw(s, swing));
        }
        st.renderer.cut();
        for _ in 0..10 {
            st.frame(&scene);
        }
        check_still(&format!("ember-drill-{name}"), w, h, &read_pixels(&st.renderer.gpu, &st.target));
    }
    // Sample both sizes through the game's inventory shader, including
    // slot colour, the drop shadow and the mip chosen for each rectangle.
    use crate::render::{
        gpu::view,
        ui::{Rect, Ui, ink},
    };
    use wgpu::{TextureFormat, TextureUsages};
    let gpu = &st.renderer.gpu;
    let fmt = TextureFormat::Rgba8UnormSrgb;
    let target = gpu.target("drill slots", 80, 40, fmt, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
    let mut ui = Ui::new(gpu, fmt, &st.renderer.albedo);
    ui.begin(Vec2::new(80.0, 40.0), 1.0, 0.0);
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::WELL);
    for (x, y, size) in [(4.0, 4.0, 32.0), (52.0, 12.0, 16.0)] {
        let rect = Rect::new(x / ui.scale, y / ui.scale, size / ui.scale, size / ui.scale);
        ui.icon(it::EMBER_DRILL, rect, 1.0);
    }
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    ui.finish(gpu, &mut enc, &view(&target));
    gpu.queue.submit([enc.finish()]);
    let pixels = read_pixels(gpu, &target);
    // Enlarge after readback so the smaller icon actually uses its mip.
    let mut sprite = Vec::with_capacity(640 * 320 * 4);
    for y in 0..320 {
        for x in 0..640 {
            let (u, v) = if x < 320 { (x / 8, y / 8) } else { (50 + (x - 320) / 16, 10 + y / 16) };
            let index = 4 * (v * 80 + u);
            sprite.extend_from_slice(&pixels[index..index + 4]);
        }
    }
    check_still("ember-drill-icon", 640, 320, &sprite);
}
