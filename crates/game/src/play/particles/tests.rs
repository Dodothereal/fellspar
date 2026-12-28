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

// Independent scalar reference from the V2 shipping path.
impl Particles {
    /// Rain or snow around the camera. Each drop is a function of time.
    fn reference_weather(&self, stage: &mut Stage, w: &World, eye: DVec3, clock: f32, [rain, snow]: [f32; 2], face: Quat) {
        let amount = rain.max(snow) * self.density;
        if amount < 0.03 {
            return;
        }
        let flakes = snow > rain;
        let count = (amount * if flakes { 900.0 } else { 800.0 }) as i32;
        let layer = skin_layer(if flakes { Skin::Puff } else { Skin::Plain });
        let forward = face * Vec3::NEG_Z;
        let old_light = stage.light;
        stage.light = Vec4::X;
        // Drops stay put in the world as the camera moves past them.
        let wrap = |v: f64, f: f32| {
            let base = f as f64 * 34.0;
            base + ((v - base) / 34.0).round() * 34.0
        };
        for i in 0..count {
            let h = mix(i, 11, 0, 0x5EA5);
            let f = unit(h.rotate_left(5));
            let speed = if flakes { 1.6 + f * 0.9 } else { 17.0 + f * 5.0 };
            let drift = if flakes { (clock * 0.7 + i as f32).sin() as f64 * 0.8 } else { 0.0 };
            let x = wrap(eye.x, unit(h)) + drift;
            let z = wrap(eye.z, unit(h.rotate_left(11))) + drift * 0.6;
            let fall = (clock * speed + unit(h.rotate_left(19)) * 34.0) as f64;
            let y = eye.y + 13.0 - (fall + eye.y).rem_euclid(26.0);
            let rel = (DVec3::new(x, y, z) - eye).as_vec3();
            let depth = rel.dot(forward);
            if depth <= 0.35 || y < w.sky_at(x.floor() as i32, z.floor() as i32) as f64 {
                continue;
            }
            if flakes {
                stage.at = Mat4::from_rotation_translation(face, rel);
                let size = (0.035 + f * 0.035).min((depth - 0.35) * 0.015);
                stage.card(Vec3::ZERO, glam::Vec2::splat(size), layer, rgb(0xE2EFFF));
            } else {
                stage.at = Mat4::from_translation(rel);
                let size = vec3(0.012, 0.62, 0.012) * ((depth - 0.35) * 0.22).min(1.0);
                stage.push(Vec3::ZERO, size, all_faces(layer), rgb(0xA8C8DC), Vec4::ZERO, 0);
            }
        }
        stage.at = Mat4::IDENTITY;
        stage.light = old_light;
    }
}

#[test]
fn precipitation_wrapping_is_ieee_identical() {
    let check = |x: f64| assert_eq!(super::air::wrap_height(x).to_bits(), x.rem_euclid(26.0).to_bits(), "{x:?}");
    for &m in &[0., -0., 1., -1., 25., -25., (1u64<<42) as f64, -((1u64<<42) as f64), 1e17, -1e24] {
        let m: f64 = m * 26.;
        check(m); check(m.next_up()); check(m.next_down());
    }
    let mut bits = 1u64;
    for _ in 0..20000 {
        bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1);
        let x = f64::from_bits(bits);
        if x.is_finite() { check(x); }
    }
}

#[test]
fn moving_precipitation_matches_every_v2_actor_byte() {
    let mut w = World::new(72);
    use fellspar_core::{chunk::ColPos, world::Loaded, worldgen::column::generate};
    for z in -2..2 { for x in -2..2 {
        let pos = ColPos::new(x,z);
        let col = generate(&w.generator, pos);
        w.columns.insert(pos, Loaded { col: std::sync::Arc::new(col), light: None, rev:0, edited:0, shown:0, unsaved:false });
    }}
    let (mut reference, mut candidate, mut p) = (Stage::default(), Stage::default(), Particles::default());
    let mut rendered = 0;
    for i in 0..320 {
        let t = i as f32 * 0.137;
        let eye = DVec3::new(64.*(t as f64*0.17).cos(), if i%7==0 { -18.4 } else { 36.0 + 65.0*(t as f64*0.13).sin() }, t as f64*3.-64.);
        let face = Quat::from_rotation_y(t * 0.4) * Quat::from_rotation_x((t * 0.1).sin());
        let storm = if i % 11 == 0 { 1.5 } else { 1.0 };
        let weather = if i%2==0 { [0.,storm] } else {[storm,0.]};
        p.set_density([0.,0.02,0.12,0.48,1.,1.,1.][i%7]);
        reference.clear(); candidate.clear();
        p.reference_weather(&mut reference,&w,eye,t,weather,face);
        p.weather(&mut candidate,&w,eye,t,weather,face);
        assert!(bytemuck::cast_slice::<_,u8>(&reference.list) == bytemuck::cast_slice::<_,u8>(&candidate.list), "frame {i}");
        rendered += candidate.list.len();
    }
    println!("exact weather actors across 320 frames: {rendered}");
    assert!(rendered>14000);
}

#[test]
#[ignore = "serialize timing with other Mac mini performance tests"]
fn time_changing_precipitation() {
    use fellspar_core::{chunk::ColPos,world::Loaded,worldgen::column::generate};
    use std::{hint::black_box,time::Instant};
    let mut w=World::new(72);
    for z in -2..=2 { for x in -2..=2 {
        let pos=ColPos::new(x,z);
        let col=generate(&w.generator,pos);
        w.columns.insert(pos,Loaded { col:std::sync::Arc::new(col),light:None,rev:0,edited:0,shown:0,unsaved:false });
    }}
    let p=Particles::default();
    let mut stage=Stage::default();
    for weather in [[1.,0.],[0.,1.]] {
      for old in [true,false,false,true,false,true,true,false] {
        let start=Instant::now();
        let mut times=Vec::new();
        let mut actors=0;
        for frame in 0..4096 {
            let t=frame as f32 / 120.0;
            let eye=DVec3::new(t as f64*2.-40.,95.+8.*(t as f64*0.22).sin(),40.*(t as f64*0.15).cos());
            let face=Quat::from_rotation_y(t * 0.23) * Quat::from_rotation_x((t * 0.12).sin()*0.22);
            let st=Instant::now();
            stage.clear();
            if old { p.reference_weather(&mut stage,&w,eye,t,weather,face); }
            else { p.weather(&mut stage,&w,eye,t,weather,face); }
            times.push(st.elapsed().as_nanos());
            actors+=black_box(&stage.list).len();
        }
        let total=start.elapsed();
        times.sort_unstable();
        println!("weather={weather:?} v2={old} p50={}ns p99={}ns elapsed={total:?} actors={actors}", times[2048], times[4096*99/100]);
      }
    }
}
