use super::*;
use fellspar_core::chunk::Y_MAX;

#[test]
fn density_scales_the_work_and_zero_stops_weather_and_debris() {
    let mut effects = Particles::default();
    effects.set_density(0.5);
    effects.splash(DVec3::ZERO, 12);
    assert_eq!(effects.len(), 6);
    effects.set_density(0.0);
    effects.splash(DVec3::ZERO, 12);
    effects.burst([0; 3], id::FELL_BRICK);
    let world = World::new(2026);
    effects.ambient(&world, DVec3::ZERO, true, 0.1);
    let mut stage = Stage::default();
    effects.weather(&mut stage, &world, DVec3::Y * 180.0, 9.0, [1.0, 0.0], Quat::IDENTITY);
    assert!(stage.list.is_empty() && effects.len() == 0 && effects.probes == 0.0);
}

/// Drive actual crossing events, camera and temporal smoothing on a test save.
/// Optional PNGs go only to a caller-supplied review folder.
#[test]
#[ignore = "requires a wgpu adapter"]
fn crossing_stills() {
    use crate::play::{game::Screen, session::Session, settings::Settings};
    use crate::playtest::Tester;
    use fellspar_core::{item::{Stack, it}, player::Mode};

    let root = std::env::temp_dir().join(format!("fellspar-particle-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let out = std::env::var_os("FELLSPAR_PARTICLE_SHOTS").map(Into::into);
    let set = Settings::default();
    let mut t = Tester::new(&root, out, (1600, 900), set.clone());
    t.game.session = Session::create(&root.join("test"), "Particles", 2026, Mode::Wander, &set).unwrap();
    t.game.session.sim.rules.spawns = false;
    t.game.session.sim.player.pack.slots[0] = Stack::new(it::IRON_PICK, 1);
    t.game.screen = Screen::Arriving;
    for realm in Dimension::ALL {
        if realm != Dimension::Surface {
            t.game.command(&format!("dimension {}", realm.name()));
        }
        let start = std::time::Instant::now();
        while t.game.screen == Screen::Arriving {
            assert!(start.elapsed().as_secs() < 45);
            t.frames(1);
        }
        assert_eq!(t.game.screen, Screen::Play);
        assert_eq!(t.game.session.sim.dimension(), realm);
        if realm == Dimension::Surface {
            t.frames(35);
            let p = &t.game.session.sim.player;
            let at = p.eye() + p.look() * 2.5 - DVec3::Y * 0.55;
            t.game.session.particles.burst(at.floor().as_ivec3().to_array(), id::LANTERN_LOG);
            t.frames(8);
            t.shot("Surface-chips");
            t.game.command("sky storm");
            t.frames(60);
            t.shot("Surface-rain");
            continue;
        }
        let mut frame = 0;
        for stop in [12, 36, 75, 210] {
            t.frames(stop - frame);
            frame = stop;
            let particles = &t.game.session.particles;
            let shards = particles.list.iter().filter(|s| matches!(s.form, Form::Shard)).count();
            println!("{} f{frame}: {shards} shards, {} specks", realm.name(), particles.len());
            assert_eq!(shards > 0, frame <= 36);
            t.shot(&format!("{}-{frame:03}", realm.name()));
        }
        t.game.command("time night");
        t.frames(150);
        assert!(t.game.session.particles.list.iter().any(|s| matches!((realm, s.form),
            (Dimension::Cinder, Form::Ember) | (Dimension::Aether, Form::Mote))));
        t.shot(&format!("{}-night", realm.name()));
        t.game.session.sim.player.yaw = 0.95;
        t.frames(80);
        t.shot(&format!("{}-drift", realm.name()));
    }
    drop(t);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn travelling_shards_are_small_even_passing_the_camera() {
    let w = World::in_dimension(2026, Dimension::Cinder);
    let at = DVec3::new(0.5, 85.0, -0.5);
    let mut p = Particles::default();
    p.sparks(at, 40, 2.4, 0.6, 0x8CF2FF, 1.2, 0.08, -0.4);
    let cam = Quat::from_rotation_x(-8f32.to_radians());
    let proj = crate::render::perspective(74f32.to_radians(), 16.0 / 9.0, 0.05) * Mat4::from_quat(cam.conjugate());
    let mut stage = Stage::default();
    let mut max_px = 0.0f32;
    for frame in 1..=75 {
        p.update(&w, 1.0 / 60.0);
        for walk in [0.0, 2.5] {
            stage.clear();
            let eye = at + DVec3::Y * 0.62 - DVec3::Z * (walk * frame as f64 / 60.0);
            p.draw(&mut stage, &w, eye, cam);
            assert_eq!(stage.at, Mat4::IDENTITY);
            assert_eq!(stage.list.len() % 2, 0);
            for shard in stage.list.as_chunks::<2>().0 {
                let mut lo = glam::Vec2::splat(f32::INFINITY);
                let mut hi = -lo;
                for a in shard {
                    assert_eq!(a.flags & CARD, 0);
                    for i in 0..8 {
                        let corner = Vec4::new((i & 1) as f32 - 0.5, (i >> 1 & 1) as f32 - 0.5, (i >> 2 & 1) as f32 - 0.5, 1.0);
                        let pos = Vec3::from_array(a.rows.map(|r| r.dot(corner)));
                        let ndc = proj.project_point3(pos);
                        assert!(ndc.is_finite() && ndc.z > 0.0 && ndc.z < 1.0);
                        lo = lo.min(ndc.truncate());
                        hi = hi.max(ndc.truncate());
                    }
                }
                if lo.max_element() < 1.0 && hi.min_element() > -1.0 {
                    max_px = max_px.max(((hi - lo) * glam::vec2(800.0, 450.0)).max_element());
                }
            }
        }
    }
    println!("Largest visible shard at 1600x900: {max_px:.1} px");
    assert!((8.0..30.0).contains(&max_px));
    assert_eq!(p.len(), 0);
}

#[test]
fn air_is_local_to_each_realm_and_refresh_rate_independent() {
    let eye = DVec3::Y * (Y_MAX + 20) as f64;
    for realm in Dimension::ALL {
        let w = World::in_dimension(2026, realm);
        let mut counts = Vec::new();
        for fps in [30, 60, 120, 240] {
            let mut p = Particles::default();
            for _ in 0..2 * fps {
                p.ambient(&w, eye, true, 1.0 / fps as f32);
                p.update(&w, 1.0 / fps as f32);
            }
            counts.push(p.len());
            if realm == Dimension::Surface {
                assert_eq!(p.len(), 0);
            } else {
                assert!((1..=24).contains(&p.len()));
                for s in &p.list {
                    match (realm, s.form) {
                        (Dimension::Cinder, Form::Ember) => assert!(s.vel.y > 0.0),
                        (Dimension::Aether, Form::Mote) => assert!(s.vel.x > 0.0),
                        _ => panic!("unexpected ambient effect in {realm:?}"),
                    }
                }
            }
        }
        assert!(counts.iter().all(|n| *n == counts[0]));
    }
}

#[test]
fn debris_bounces_then_rests_and_uses_the_struck_face() {
    // At the world ceiling unloaded terrain gives us a synthetic floor.
    let w = World::new(1);
    let mut p = Particles::default();
    let top = reg().face_tex(id::LANTERN_LOG, 2) as u32;
    p.chips([0, Y_MAX - 1, 0], 2, id::LANTERN_LOG, 4);
    assert!(p.list.iter().all(|s| matches!(s.form, Form::Chip { layer, .. } if layer == top)));
    let chip = &mut p.list[0];
    chip.vel = Vec3::NEG_Y * 4.0;
    chip.life = 1.0;
    p.update(&w, 1.0 / 60.0);
    assert!(p.list[0].vel.y > 0.0);
    for _ in 0..15 {
        p.update(&w, 1.0 / 60.0);
    }
    let resting = p.list[0];
    assert_eq!(resting.vel, Vec3::ZERO);
    assert!(resting.pos.y >= Y_MAX as f64);
    p.update(&w, 1.0 / 60.0);
    assert_eq!(resting.pos, p.list[0].pos);
    assert_eq!(resting.spin, p.list[0].spin);
}

#[test]
fn budget_is_shared_and_reclaimed() {
    let w = World::in_dimension(2026, Dimension::Aether);
    let mut p = Particles::default();
    p.burst([0; 3], id::AIR);
    p.burst([0; 3], id::WATER);
    assert_eq!(p.len(), 0);
    p.dust(DVec3::ZERO, MOST - 2, 1.0, 0xFFE0B0);
    p.splash(DVec3::ZERO, 10);
    p.burst([0; 3], id::FELL_BRICK);
    p.ambient(&w, DVec3::Y * 500.0, false, 1.0);
    p.sparks(DVec3::ZERO, 40, 2.4, 0.6, 0x8CF2FF, 1.2, 0.08, -0.4);
    assert_eq!(p.len(), MOST);
    p.update(&w, 2.0);
    assert_eq!(p.len(), 0);
}

#[test]
fn weather_skips_the_rear_half_and_preserves_lighting() {
    let p = Particles::default();
    let w = World::new(2026);
    let mut stage = Stage::default();
    let eye = DVec3::Y * 100.0;
    let cam = Quat::from_rotation_y(1.0);
    let forward = cam * Vec3::NEG_Z;
    stage.light = Vec4::Y;
    for (rain, snow) in [(1.0, 0.0), (0.0, 1.0)] {
        stage.clear();
        p.weather(&mut stage, &w, eye, 2.0, [rain, snow], cam);
        assert!((300..500).contains(&stage.list.len()));
        assert_eq!(stage.light, Vec4::Y);
        assert_eq!(stage.at, Mat4::IDENTITY);
        for a in &stage.list {
            let rel = Vec3::from_array(a.rows.map(|r| r.w));
            assert!(rel.dot(forward) >= 0.35);
        }
    }
}
