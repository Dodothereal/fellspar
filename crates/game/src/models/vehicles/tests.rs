use super::*;
use crate::render::actors::Actor;
use VehicleKind::*;
use glam::Mat4;

fn model(kind: VehicleKind, pose: Pose) -> Vec<Actor> {
    let mut s = Stage::default();
    draw(&mut s, kind, &pose);
    s.list
}

fn bounds(a: &Actor) -> (Vec3, Vec3) {
    let c = Vec3::from_array(a.rows.map(|r| r.w));
    let half = Vec3::from_array(a.rows.map(|r| r.truncate().abs().element_sum() * 0.5));
    (c - half, c + half)
}

fn bottom(actors: &[Actor]) -> f32 {
    actors.iter().map(|a| bounds(a).0.y).fold(f32::INFINITY, f32::min)
}

#[test]
fn parked_models_match_the_simulation_envelopes_and_touch_the_ground() {
    for k in VehicleKind::ALL {
        let actors = model(k, Pose::default());
        let size = k.size().as_vec3();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for a in &actors {
            let (lo, hi) = bounds(a);
            if k == Kestrel && lo.y > 3.04 {
                // Check the main disc separately from the skid and fuselage envelope.
                assert!(hi.y <= size.y + 0.001);
                continue;
            }
            min = min.min(lo);
            max = max.max(hi);
        }
        let limit = size * vec3(0.5, 1.0, 0.5);
        assert!(min.y.abs() < 0.001, "{k:?} contacts at {}", min.y);
        for i in [0, 2] {
            assert!((min[i] + limit[i]).abs() < 0.01 && (max[i] - limit[i]).abs() < 0.01, "{k:?}: {min:?} .. {max:?}, expected {size:?}");
        }
        let top = actors.iter().map(|a| bounds(a).1.y).fold(0.0, f32::max);
        assert!((top - size.y).abs() < 0.016, "{k:?} height {top}");
    }
}

#[test]
fn wheels_turn_and_roll_without_lifting_the_chassis() {
    for k in [Roadster, Rover] {
        let rest = model(k, Pose::default());
        let front = |a: &&Actor| bounds(a).0.y < 0.001 && a.rows[2].w < 0.0;
        assert_eq!(rest.iter().filter(front).count(), 2);
        for i in 0..32 {
            let roll = TAU * i as f32 / 32.0;
            let steer = (if k == Rover { 0.64 } else { 0.55 }) * roll.cos();
            let moving = model(k, Pose { steer, roll, ..Pose::default() });
            assert!(bottom(&moving).abs() < 0.0001, "{k:?} at {roll}");
            assert_eq!(moving.iter().filter(|a| bounds(a).0.y < 0.001).count(), 4);
            let half = k.size().x as f32 * 0.5;
            for a in &moving {
                let (lo, hi) = bounds(a);
                assert!(lo.x >= -half - 0.001 && hi.x <= half + 0.001, "{k:?}: {lo:?} .. {hi:?} at {steer}");
            }
            for a in moving.iter().filter(front) {
                let axle = vec3(a.rows[0].x, a.rows[1].x, a.rows[2].x).normalize();
                assert!(axle.abs_diff_eq(ry(steer) * Vec3::X, 1e-5));
            }
        }
        let rolled = model(k, Pose { roll: 0.37, ..Pose::default() });
        let changed = rest.iter().zip(&rolled).filter(|(a, b)| a.rows != b.rows).count();
        assert!(changed >= 4 * 12, "{k:?} has static tread");
        let braking = model(k, Pose { brake: true, ..Pose::default() });
        assert!(braking.iter().filter(|a| a.flags >> 8 == 255 && a.rows[2].w > 0.0).count() >= 2);
    }
}

#[test]
fn gear_retracts_into_the_belly() {
    let mut last = 0.0;
    for i in 0..=20 {
        let gear = 1.0 - i as f32 / 20.0;
        let actors = model(Falcon, Pose { gear, ..Pose::default() });
        let height = bottom(&actors);
        assert!(height >= last - 0.004, "gear {gear}: {last} to {height}");
        last = height;
    }
    assert!(last > 0.60, "exposed gear at {last}");
}

#[test]
fn launchers_and_muzzle_flashes_line_up_with_projectile_origins() {
    for k in VehicleKind::ALL {
        let ready = model(k, Pose::default());
        let shot = model(k, Pose { firing: 1.0, ..Pose::default() });
        let seeker = |a: &&Actor| a.layers == all_faces(sk(Skin::Lens)) && a.tint == rgb(armament::SEEKER);
        assert_eq!(ready.iter().filter(seeker).count(), k.rack() as usize, "{k:?} loadout");
        for side in SIDES {
            let on_axis = |a: &Actor, port: Vec3| (a.rows[0].w - port.x).abs() < 0.0001 && (a.rows[1].w - port.y).abs() < 0.0001;
            let launch = k.launch_port(side as f64).as_vec3();
            assert!(ready.iter().filter(seeker).any(|a| on_axis(a, launch) && (bounds(a).0.z - launch.z).abs() < 0.0001), "{k:?} missing rocket at {launch}");
            let muzzle = k.cannon_port(side as f64).as_vec3();
            assert!(ready.iter().any(|a| on_axis(a, muzzle) && (bounds(a).0.z - muzzle.z).abs() < 0.0001), "{k:?} missing barrel at {muzzle}");
            assert!(shot.iter().any(|a| on_axis(a, muzzle) && a.rows[2].w < muzzle.z && a.flags >> 8 == 255), "{k:?} missing flash at {muzzle}");
        }
    }
}

#[test]
fn bodywork_and_instruments_use_the_vehicle_atlas() {
    use crate::render::actors::CARD;
    use Skin::*;
    for k in VehicleKind::ALL {
        let ready = model(k, Pose::default());
        for skin in [Enamel, Carbon, Radiator, Machined, Upholstery, Canopy, Lens, Console, Chevron, Roundel] {
            let mut pieces = ready.iter().filter(|a| a.layers == all_faces(sk(skin))).peekable();
            assert!(pieces.peek().is_some(), "{k:?} missing {skin:?}");
            for a in pieces {
                if matches!(skin, Canopy | Console | Chevron | Roundel) {
                    assert_eq!(a.tint, !0);
                    assert_ne!(a.flags & WHOLE, 0);
                    assert_eq!(a.uv, Vec4::new(0.0, 0.0, 1.0, 1.0));
                }
                if skin == Roundel {
                    assert_ne!(a.flags & CARD, 0);
                    let normal = Vec3::from_array(a.rows.map(|r| r.z));
                    let centre = Vec3::from_array(a.rows.map(|r| r.w));
                    assert!(normal.dot(centre) > 0.0, "{k:?} inward crest at {centre}");
                }
            }
        }
        if k != Roadster {
            assert!(ready.iter().any(|a| a.layers == all_faces(sk(Airframe))));
        }
        if k != Kestrel {
            // The tyres put the chevrons around the circumference, with
            // woven rubber on the sidewalls. Face 2 is the tread.
            let tyres = ready.iter().filter(|a| a.layers[0] & 1023 == sk(Carbon) && a.layers[0] >> 20 == sk(Tread));
            assert!(tyres.count() >= 3 * 8, "{k:?} missing treads");
        }
    }
}

#[test]
fn jet_ailerons_move_in_opposition_and_exhaust_tracks_power() {
    let pose = Pose { gear: 0.0, ..Default::default() };
    let idle = model(Falcon, pose);
    let turning = model(Falcon, Pose { steer: 0.39, ..pose });
    let swept = |side: f32| idle.iter().zip(&turning).any(|(a, b)| a.rows[0].w * side > 2.5 && a.rows[2].w > 2.0 && (a.rows[1].w - b.rows[1].w) * side > 0.04);
    assert!(swept(-1.0) && swept(1.0));
    let exhaust = |power| model(Falcon, Pose { power, ..pose }).iter().map(|a| bounds(a).1.z).fold(0.0, f32::max);
    assert!(exhaust(1.0) > exhaust(0.5) && exhaust(0.5) > exhaust(0.0));
}

#[test]
fn rotor_sweep_and_phase_wrap_match_the_airframe() {
    let still = model(Kestrel, Pose::default());
    let turned = model(Kestrel, Pose { rotor: 0.26, ..Pose::default() });
    let moving = |tail: bool| {
        still.iter().zip(&turned).any(|(a, b)| {
            let c = Vec3::from_array(a.rows.map(|r| r.w)) - Vec3::from_array(b.rows.map(|r| r.w));
            let in_rotor = if tail { a.rows[1].w < 3.04 && a.rows[2].w > 2.6 } else { a.rows[1].w > 3.04 };
            in_rotor && c.length() > 0.1
        })
    };
    assert!(moving(true) && moving(false));
    let mut reach = 0.0_f32;
    for step in 0..=32 {
        let rotor = TAU * step as f32 / 32.0;
        let pose = Pose { rotor, power: 0.87, ..Pose::default() };
        let actors = model(Kestrel, pose);
        let wrapped = model(Kestrel, Pose { rotor: rotor + TAU, ..pose });
        for (a, b) in actors.iter().zip(wrapped) {
            assert!(a.rows.iter().zip(b.rows).all(|(r, t)| r.abs_diff_eq(t, 0.00001)));
            if bounds(a).0.y < 3.04 {
                continue;
            }
            for i in 0..8 {
                let c = Vec4::new((i & 1) as f32 - 0.5, ((i >> 1) & 1) as f32 - 0.5, (i >> 2) as f32 - 0.5, 1.0);
                let r = a.rows[0].dot(c).hypot(a.rows[2].dot(c) + 0.92);
                reach = reach.max(r);
                assert!(r <= 4.301, "rotor reached {r}");
            }
        }
    }
    assert!(reach > 4.29);
}

#[test]
fn detail_follows_the_lens_and_joints_restore_stage_state() {
    let pose = Pose { occupied: true, power: 0.87, firing: 0.53, gear: 0.46, steer: -0.35, roll: 0.67, rotor: 1.21, brake: true };
    for k in VehicleKind::ALL {
        let root = Mat4::from_rotation_translation(ry(0.72) * rx(0.462), vec3(2.0, 14.0, -89.0));
        let light = Vec4::new(0.5, 0.6, 0.25, 0.0);
        let mut s = Stage { at: root, light, flags: 1 << 16, ..Stage::default() };
        let [close, near, mid, far] = [0.01, 0.0625, 0.25, 1.0].map(|lens| {
            s.lens_scale2 = lens;
            s.list.clear();
            draw(&mut s, k, &pose);
            assert_eq!(s.at, root);
            assert_eq!(s.light, light);
            assert_eq!(s.flags, 1 << 16);
            for a in &s.list {
                assert_eq!(a.light, light);
                assert_ne!(a.flags & (1 << 16), 0);
                assert!(a.rows.iter().all(|r| r.is_finite() && r.truncate().length_squared() > 0.0));
            }
            s.list.len()
        });
        assert!(close > near && near > mid && mid > far && far > 0, "{k:?}: {close}, {near}, {mid}, {far}");
        assert!(close <= 640, "{k:?}: {close}");
        assert!(near <= 400 && far <= 145, "{k:?}: {near}, {mid}, {far}");
        assert!(model(k, pose).len() > model(k, Pose { occupied: false, ..pose }).len());
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn fleet_stills() {
    use crate::{
        headless::Studio,
        models::preview::check_still,
        render::{Quality, Scene, read_pixels},
    };
    use fellspar_core::stream::StreamConfig;
    let (w, h) = (1200, 800);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, config, Quality { shadow_size: 1024, cascades: 2, ..Default::default() });
    let mut scene = Scene { fov_y: 35_f32.to_radians(), clock: 10.0, horizon: config.horizon as f32, ..Scene::default() };
    scene.eye.y = 260.0;
    st.settle(&scene);
    for (kind, back) in [(Roadster, 6.61), (Rover, 7.32), (Falcon, 14.1), (Kestrel, 12.0)] {
        let centre = Vec3::Y * kind.size().y as f32 * 0.49;
        let side = if kind == Falcon { ("flight", 1.77, 0.29, back, centre) } else { ("parked", -FRAC_PI_2, -0.12, back, centre) };
        let (detail, cabin, stores) = match kind {
            Roadster => (vec3(-0.962, 0.658, -0.686), vec3(0.0, 1.079, 0.011), vec3(-0.6, 0.725, -1.838)),
            Rover => (vec3(-0.993, 0.917, -0.843), vec3(0.0, 1.324, 1.505), vec3(-0.522, 1.065, -2.104)),
            Falcon => (vec3(-0.407, 1.653, -2.126), vec3(-2.358, 1.316, 1.322), vec3(-2.291, 0.881, -0.267)),
            Kestrel => (vec3(-0.897, 1.638, -1.954), vec3(0.0, 2.694, -0.808), vec3(-1.281, 1.066, -1.408)),
        };
        for (name, turn, pitch, distance, focus) in [
            ("front", 2.31, -0.307, back, centre),
            ("rear", -0.68, -0.39, back, centre),
            side,
            ("detail", 1.775, -0.183, 2.828, detail),
            ("launcher", 2.624, if kind == Falcon { 0.138 } else { -0.244 }, 2.306, stores),
            ("overhead", 0.63, -0.785, if kind.aircraft() { 4.32 } else { 2.955 }, cabin),
        ] {
            scene.pitch = pitch;
            let pose = if matches!(name, "parked" | "launcher" | "overhead") {
                Pose::default()
            } else {
                Pose {
                    gear: if name == "flight" { 0.0 } else { 1.0 },
                    steer: 0.24,
                    roll: 0.32,
                    rotor: 0.27,
                    occupied: true,
                    power: 0.91,
                    brake: name == "rear",
                    firing: if name == "front" { 0.78 } else { 0.0 },
                }
            };
            st.stage.clear();
            let offset = scene.forward() * distance - ry(turn) * focus;
            st.stage.at = Mat4::from_translation(offset) * Mat4::from_rotation_y(turn);
            if name != "flight" {
                part(&mut st.stage, vec3(0.0, -0.106, 0.0), vec3(46.0, 0.21, 46.0), 0x798692);
            }
            draw(&mut st.stage, kind, &pose);
            st.stage.world_end = st.stage.list.len() as u32;
            st.renderer.cut();
            for _ in 0..10 {
                st.frame(&scene);
            }
            let pixels = read_pixels(&st.renderer.gpu, &st.target);
            check_still(&format!("fleet-{kind:?}-{name}"), w, h, &pixels);
        }
    }
}
