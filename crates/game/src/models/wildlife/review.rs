//! Optional GPU contact sheets. The baseline in each row is at local y=0.
use super::*;
use crate::headless::Studio;
use crate::models::{Skin, draw, rgb, ry, sk};
use crate::render::{Quality, Scene, actors::UNLIT, read_pixels};
use fellspar_core::creature::{Creature, Kind::*, Mood};
use fellspar_core::stream::StreamConfig;
use glam::DVec3;

#[test]
#[ignore = "requires a GPU"]
fn pose_sheets() {
    let (w, h) = (2100, 300);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, config, Quality { shadow_size: 1024, cascades: 2, ..Default::default() });
    let back = 17.0f32;
    let scene = Scene {
        eye: DVec3::new(0.5, 270.0, 0.5), fov_y: 2.0 * (0.5 / back).atan(),
        horizon: config.horizon as f32, clock: 10.0, ..Default::default()
    };
    st.settle(&scene);
    let walkers = [Mossback, Stiltstrider, Thornling, Cinderhound, Colossus];
    let hunters = [Gloam, Shardback, Thornling, Cinderhound, Colossus];
    for (name, kinds) in [
        ("stride", walkers), ("strike", hunters), ("rest", [Mossback, Tuftling, Stiltstrider, Shardback, Cinderhound]),
        ("air", [Tuftling, Glimmerfin, Lanternmoth, Stiltstrider, Cinderhound]), ("hurt", hunters),
        ("coast", [Bramblehart, Frostfox, Sailwing, Ribbonray, Stiltstrider]),
    ] {
        let mut pixels = Vec::new();
        // Keep the eye on the same level for each row so the front of
        // the platform never obscures contact with the ground.
        for kind in kinds {
            let s = &mut st.stage;
            s.clear();
            s.flags = UNLIT;
            s.at = Mat4::from_translation(vec3(0.0, 0.0, -back));
            s.cube(vec3(0.0, 0.0, -1.2), vec3(9.0, 1.5, 0.04), sk(Skin::Plain), rgb(0x779099));
            s.flags = 0;
            let (size, stride) = match kind {
                Mossback => (2.86, 1.04), Stiltstrider => (if name == "air" { 3.70 } else { 2.96 }, 1.98), Thornling => (1.56, 0.73),
                Shardback => (2.25, 0.88), Cinderhound => (2.36, 1.50), Colossus => (4.72, 2.08),
                Gloam => (2.68, 1.0), Lanternmoth => (1.08, 1.0), Glimmerfin => (0.85, 1.0),
                Tuftling => (if name == "air" { 1.42 } else { 0.96 }, 1.0),
                Bramblehart => (2.65, 1.8), Frostfox => (1.86, 1.22),
                Sailwing => (2.10, 0.72), Ribbonray => (1.97, 0.80),
                _ => unreachable!(),
            };
            let y = -0.417;
            s.at = Mat4::from_translation(vec3(0.0, y, -back));
            s.cube(vec3(0.0, -0.022, 0.0), vec3(7.5, 0.044, 0.9), sk(Skin::Plain), rgb(0x354752));
            for col in 0..7 {
                let t = col as f32 / 6.0;
                let x = col as f32 - 3.0;
                let mut c = Creature::new(kind, DVec3::ZERO, 0x9E37);
                c.age = 2.1 + t * 0.48;
                c.contact.floor = true;
                c.yaw = 0.0;
                c.last_yaw = 0.0;
                c.mood = if name == "strike" { Mood::Hunt } else { Mood::Idle };
                let mut rise = 0.0;
                match name {
                    "rest" => c.age = t * 8.0,
                    "coast" if kind.traits().flies || kind.traits().swims => {
                        c.contact.floor = false;
                        c.age = 1.2 + t * 0.96;
                        c.vel.z = -kind.traits().speed;
                        c.vel.y = (t as f64 * 2.0 - 1.0) * 1.4;
                        c.stride = t * stride;
                        rise = 0.36;
                    }
                    "air" => {
                        c.contact.floor = col == 0 || col == 6;
                        c.vel.y = if c.contact.floor { 0.0 } else { 5.2 * (1.0 - 2.0 * t as f64) };
                        c.vel.z = -kind.traits().speed;
                        c.stride = t * 0.72;
                        rise = match kind {
                            Glimmerfin | Lanternmoth => 0.29,
                            Tuftling => 0.34 * t * (1.0 - t) * 4.0,
                            _ => 0.15 * t * (1.0 - t) * 4.0,
                        };
                    }
                    "strike" => {
                        c.attack_age = [0.0, 0.035, 0.075, 0.105, 0.15, 0.22, 0.38][col] * if kind == Colossus { 1.91 } else { 1.0 };
                        c.cooldown = 1.0;
                    }
                    "hurt" => c.hurt = 0.45 * (1.0 - t),
                    _ => {
                        c.vel.z = -kind.traits().speed;
                        c.stride = stride * t;
                    }
                }
                c.last_vel = c.vel.as_vec3();
                let angle = if name == "strike" || name == "hurt" { 224.0f32 } else { 246.0 };
                let pivot = vec3(x, y + rise, -back);
                s.at = Mat4::from_scale_rotation_translation(Vec3::splat(0.91 / size), ry(angle.to_radians() - (x / back).atan()), pivot);
                draw(s, kind, &Pose::of(&c, 0.0));
            }
            st.renderer.cut();
            for _ in 0..7 { st.frame(&scene); }
            pixels.extend_from_slice(&read_pixels(&st.renderer.gpu, &st.target));
        }
        crate::models::preview::check_still(&format!("wildlife-{name}"), w, h * 5, &pixels);
    }
}
