//! Optional readback in the actual ironworks, using the light at chest
//! height and the same contact pass as a live creature.
use super::*;
use crate::headless::Studio;
use crate::render::{Quality, Scene, actors::light, read_pixels};
use fellspar_core::{stream::StreamConfig, worldgen::Dimension};
use glam::{DVec3, Mat4};

#[test]
#[ignore = "requires a GPU"]
fn ironworks() {
    let (w, h) = (1152, 720);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let quality = Quality { shadow_size: 1024, cascades: 2, ..Default::default() };
    let mut st = Studio::in_dimension(2026, Dimension::Cinder, w, h, config, quality);
    let site = st.world.generator.ironworks().unwrap();
    let pos = DVec3::new(site.x as f64 + 0.5, site.y as f64, site.z as f64 + 0.5);
    for (name, turn, height, pose) in [
        ("guard", 0.12, 1.65, Pose { age: 2.0, ..Default::default() }),
        ("step", 0.86, 4.65, Pose { age: 2.7, pace: 1.0, stride: 0.76, ..Default::default() }),
        ("windup", -0.32, 1.65, Pose { age: 3.8, windup: 1.0, fury: 1.0, ..Default::default() }),
        ("strike", 0.23, 2.2, Pose { age: 4.1, lunge: 1.0, follow: 0.86, fury: 1.0, ..Default::default() }),
    ] {
        let scene = Scene {
            dimension: Dimension::Cinder,
            eye: pos + DVec3::new(10.4, height, 0.0),
            yaw: -FRAC_PI_2, pitch: ((2.65 - height) / 10.4).atan() as f32,
            fov_y: 0.754, horizon: config.horizon as f32, clock: pose.age, ..Default::default()
        };
        st.settle(&scene);
        let mut scene = scene.in_world(&st.world);
        let rel = (pos - scene.eye).as_vec3();
        let yaw = FRAC_PI_2 + turn;
        let s = &mut st.stage;
        s.clear();
        s.at = Mat4::from_rotation_translation(ry(-yaw), rel);
        s.light = light(st.world.light_at(site.x, site.y + 3, site.z));
        crate::models::draw(s, Kind::Kilnheart, &pose);
        s.ground_shade(Kind::Kilnheart, rel, yaw, 0);
        s.world_end = s.list.len() as u32;
        st.renderer.cut();
        for _ in 0..24 {
            scene.clock += 1.0 / 240.0;
            st.frame(&scene);
        }
        let pixels = read_pixels(&st.renderer.gpu, &st.target);
        crate::models::preview::check_still(&format!("kilnheart-{name}"), w, h, &pixels);
    }
}
