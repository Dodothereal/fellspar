use super::*;
use fellspar_core::chunk::{Blocks, CS2, Column, Light, Y_MIN};
use fellspar_core::world::Loaded;
use fellspar_core::worldgen::column::generate;
use std::fs;

fn settings() -> Settings {
    Settings { detail: 4.0, horizon: 512.0, ..Default::default() }
}

#[test]
fn arrows_leave_the_bow_aligned_and_clear_the_eye_before_appearing() {
    let mut p = Player::new(DVec3::new(0.5, 120.0, 0.5), Mode::Shape);
    p.pack.slots[p.held] = Stack::new(it::BOW, 1);
    let mut s = Session::assemble(Sim::new(World::new(2026), p), None, "Bow".into(), 2026, &settings(), false);
    for (yaw, pitch) in [(0.0, 0.0), (1.35, -0.5), (-2.85, 1.2)] {
        s.sim.player.yaw = yaw;
        s.sim.player.pitch = pitch;
        s.sim.loose(1.0);
        let c = s.sim.creatures.last().unwrap();
        let direction = c.vel.normalize().as_vec3();
        let rotation = Quat::from_rotation_y(-c.last_yaw) * Quat::from_rotation_x(c.pitch);
        assert!((rotation * Vec3::NEG_Z).distance(direction) < 1e-5);
        assert_eq!(c.last_yaw, c.yaw);
        let start = (c.pos - s.sim.player.eye()).as_vec3();
        for zoom in [1.0_f32, 3.5, 8.0] {
            let mut stage = Stage { lens_scale2: zoom.recip().powi(2), ..Default::default() };
            s.draw_creature(&mut stage, c, start, 0.0, false);
            assert!(stage.list.is_empty());
            for distance in [0.7, 1.0, 1.5, 2.4, 6.0, 16.0] {
                stage.list.clear();
                s.draw_creature(&mut stage, c, start + direction * (distance - 0.4), 1.0, false);
                assert_eq!(stage.list.len(), 4);
                // At the widest part of either feather, the shot covers only
                // a small fraction of the field even at maximum magnification.
                for part in &stage.list {
                    for i in 0..8 {
                        let v = vec3((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) - 0.5;
                        let corner = Vec3::from_array(part.rows.map(|r| r.dot(v.extend(1.0))));
                        let local = rotation.inverse() * corner;
                        assert!(local.z < -0.5);
                        assert!(local.truncate().length() * zoom < -local.z * 0.08);
                    }
                }
            }
        }
    }
}

#[test]
fn arrows_settle_smoothly_after_a_close_hit_even_while_zoomed() {
    let p = Player::new(DVec3::ZERO, Mode::Shape);
    let s = Session::assemble(Sim::new(World::new(2026), p), None, "Bow".into(), 2026, &settings(), false);
    let mut arrow = Creature::new(Kind::Arrow, DVec3::ZERO, 123);
    arrow.friendly = true;
    arrow.contact.floor = true;
    for (zoom, distance) in [(1.0_f32, 1.6), (8.0, 5.0)] {
        let rel = vec3(0.0, -0.08, -distance);
        let mut stage = Stage { lens_scale2: zoom.recip().powi(2), ..Default::default() };
        let mut size = |tick: i32, alpha| {
            stage.list.clear();
            arrow.age = tick as f32 * DT as f32;
            s.draw_creature(&mut stage, &arrow, rel, alpha, false);
            assert!(!stage.list.is_empty());
            stage.at.x_axis.length()
        };
        let mut last = size(0, 1.0);
        assert!(last < 0.7);
        for tick in 1..=4 {
            for frame in 0..=4 {
                let now = size(tick, frame as f32 * 0.25);
                assert!((-1e-5..0.1).contains(&(now - last)));
                last = now;
            }
        }
        assert!((1.0 - last).abs() < 1e-5);
    }
}

#[test]
fn a_zoomed_bow_follows_the_string_through_release_then_lowers() {
    let mut p = Player::new(DVec3::new(0.5, 120.0, 0.5), Mode::Shape);
    p.pack.slots[p.held] = Stack::new(it::BOW, 1);
    let sim = Sim::new(World::new(2026), p);
    let mut s = Session::assemble(sim, None, "Bow".into(), 2026, &settings(), false);
    s.zoom(true, 0.2, 3.5);
    let draw = |s: &Session| {
        let mut stage = Stage::default();
        s.draw_hand(&mut stage, &Scene::default(), 1.0);
        (stage.list.len(), stage.hand_aim)
    };
    assert_eq!(draw(&s), (0, 0.0));
    assert!(s.bow(true, true, 0.9));
    assert_eq!(draw(&s).1, 1.0);
    s.bow(false, false, 0.01);
    assert_eq!(s.sim.draw, 0.0);
    s.motion.update(0.035, &s.sim.player, true, false);
    let (boxes, aim) = draw(&s);
    assert!(boxes > 0 && aim == 1.0);
    s.motion.update(0.135, &s.sim.player, true, false);
    assert!((0.01..0.99).contains(&draw(&s).1));
    s.motion.update(0.08, &s.sim.player, true, false);
    assert_eq!(draw(&s), (0, 0.0));
}

#[test]
fn failed_crossing_preserves_the_world_and_an_interrupted_return_rechecks_the_floor() {
    let dir = std::env::temp_dir().join(format!("fellspar-transit-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let set = settings();
    let mut original = Session::create(&dir, "Test crossing", 2026, Mode::Wander, &set).unwrap();
    original.sim.landing = false;
    original.sim.player.pack.slots[2] = Stack::new(it::FELLSPAR, 23);
    original.save().unwrap();
    let header = dir.join("world.json");
    let prior = fs::read(&header).unwrap();
    // Block creation of the target directory without changing permissions.
    fs::write(dir.join("realms"), b"occupied").unwrap();
    assert!(original.cross(Dimension::Aether, &set).is_err());
    assert_eq!(fs::read(&header).unwrap(), prior);
    assert_eq!(original.sim.dimension(), Dimension::Surface);
    assert_eq!(original.sim.player.pack.count(it::FELLSPAR), 23);
    fs::remove_file(dir.join("realms")).unwrap();
    let sky = original.cross(Dimension::Aether, &set).unwrap();
    drop(original);
    assert!(sky.sim.landing);
    assert!(Session::open(&dir, &set).is_err(), "crossing must keep the original lock");
    drop(sky);
    let mut sky = Session::open(&dir, &set).unwrap();
    assert!(sky.sim.landing);
    sky.sim.landing = false;
    let back = sky.cross(Dimension::Surface, &set).unwrap();
    drop(sky);
    assert!(back.sim.check_landing && !back.sim.landing);
    drop(back);
    let restored = Session::open(&dir, &set).unwrap();
    assert!(restored.sim.check_landing && !restored.sim.landing);
    assert_eq!(restored.sim.player.pack.count(it::FELLSPAR), 23);
    drop(restored);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unreadable_destination_cannot_strand_the_player_in_a_different_dimension() {
    let dir = std::env::temp_dir().join(format!("fellspar-crossing-damage-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let set = settings();
    let mut surface = Session::create(&dir, "At home", 2026, Mode::Wander, &set).unwrap();
    surface.sim.landing = false;
    surface.sim.player.pack.slots[2] = Stack::new(it::FELLSPAR, 23);
    Vault::in_dimension(&dir, Dimension::Cinder).unwrap();
    let region = dir.join("realms/cinder/land/-1_-1.fsr");
    fs::write(&region, b"broken").unwrap();
    let error = surface.cross(Dimension::Cinder, &set).err().unwrap();
    assert!(error.to_string().contains("-1_-1.fsr"));
    assert!(error.to_string().contains("cinder"));
    assert_eq!(fs::read(&region).unwrap(), b"broken");
    assert_eq!(surface.sim.dimension(), Dimension::Surface);
    drop(surface);
    let mut reopened = Session::open(&dir, &set).unwrap();
    assert_eq!(reopened.sim.dimension(), Dimension::Surface);
    assert_eq!(reopened.sim.player.pack.count(it::FELLSPAR), 23);
    fs::write(&region, b"FSP1\0\0\0\0").unwrap();
    let cinder = reopened.cross(Dimension::Cinder, &set).unwrap();
    assert_eq!(cinder.sim.dimension(), Dimension::Cinder);
    drop((cinder, reopened));
    fs::remove_dir_all(dir).unwrap();
}

fn empty_column(dimension: Dimension) -> World {
    let mut world = World::in_dimension(2026, dimension);
    let pos = ColPos::new(0, 0);
    let col = Column {
        pos, blocks: std::array::from_fn(|_| Arc::new(Blocks::Uniform(id::AIR))),
        sky: Arc::new([Y_MIN as i16; CS2]), biome: Arc::new([0; CS2]),
        glow: Arc::new(Vec::new()), wall: Y_MIN as i16, shade: None,
    };
    let light = std::array::from_fn(|_| Arc::new(Light::Uniform(15)));
    world.columns.insert(pos, Loaded { col: Arc::new(col), light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
    world
}

fn drawn_hand(s: &Session) -> Option<u16> {
    let mut stage = Stage::default();
    s.draw_hand(&mut stage, &Scene::default(), 1.0);
    assert_eq!(stage.list.is_empty(), stage.grip.is_none());
    stage.grip.map(|(id, _)| id)
}

#[test]
fn quick_slot_changes_hide_the_fist_even_before_the_next_update() {
    let set = settings();
    let mut p = Player::new(DVec3::new(16.5, 136.0, 16.5), Mode::Wander);
    p.pack.slots[1] = Stack::new(it::IRON_PICK, 1);
    p.pack.slots[2] = Stack::new(it::STARSTEEL_PICK, 1);
    let sim = Sim::new(empty_column(Dimension::Surface), p);
    let mut s = Session::assemble(sim, None, "Slots".into(), 2026, &set, false);
    let frame = |s: &mut Session| s.update(0.01, Intent::default(), &mut None, &set);
    assert_eq!(drawn_hand(&s), Some(0));
    s.sim.player.held = 1;
    assert_eq!(drawn_hand(&s), None);
    frame(&mut s);
    assert_eq!(drawn_hand(&s), Some(it::IRON_PICK));

    // Reverse while the pick is still rising, then switch mid-punch.
    s.sim.player.held = 0;
    s.strike(0.01, true);
    frame(&mut s);
    assert_eq!(drawn_hand(&s), Some(0));
    assert!(s.hands.swing.is_some());
    s.sim.player.held = 2;
    assert_eq!(drawn_hand(&s), None);
    frame(&mut s);
    assert_eq!(drawn_hand(&s), Some(it::STARSTEEL_PICK));
    assert_eq!(s.hands.swing, None);

    s.sim.player.held = 1;
    s.strike(0.01, true);
    frame(&mut s);
    assert_eq!(drawn_hand(&s), Some(it::IRON_PICK));
    assert!(s.hands.swing.is_some_and(|t| t > 0.0));
}

#[test]
fn last_bite_finishes_then_a_pickup_replaces_the_fist_on_the_same_tick() {
    let set = settings();
    let mut p = Player::new(DVec3::new(16.5, 136.0, 16.5), Mode::Wander);
    p.hunger = 10.0;
    p.pack.slots[0] = Stack::new(it::BARLEY_LOAF, 1);
    let mut sim = Sim::new(empty_column(Dimension::Surface), p);
    sim.rules.spawns = false;
    let mut s = Session::assemble(sim, None, "Pickup".into(), 2026, &set, false);
    let tick = |s: &mut Session| s.update(DT, Intent::default(), &mut None, &set);
    s.sim.interact();
    assert!(s.sim.player.holding().is_empty());
    tick(&mut s);
    assert!(s.hands.consume.is_some());
    assert_eq!(drawn_hand(&s), Some(it::BARLEY_LOAF));
    for _ in 0..(0.7 / DT) as usize { tick(&mut s); }
    assert!(s.hands.consume.is_none());
    assert_eq!(drawn_hand(&s), Some(0));

    let pick = Stack::new(it::IRON_PICK, 1);
    let mut drop = Creature::drop(pick, s.sim.player.pos + DVec3::Y * 0.8, DVec3::ZERO, 42);
    drop.age = 1.0;
    s.sim.creatures.push(drop);
    tick(&mut s);
    assert_eq!(s.sim.player.holding(), pick);
    assert_eq!(drawn_hand(&s), Some(pick.id));
}

#[test]
fn a_fast_pick_keeps_moving_between_short_digs_and_stops_in_air() {
    let mut world = empty_column(Dimension::Surface);
    for z in 12..=15 { world.set(16, 137, z, id::FELLSTONE); }
    let mut p = Player::new(DVec3::new(16.5, 136.0, 16.5), Mode::Wander);
    p.yaw = 0.0;
    p.pitch = 0.0;
    p.contact.floor = true;
    p.pack.slots[0] = Stack::new(it::STARSTEEL_PICK, 1);
    let mut s = Session::assemble(Sim::new(world, p), None, "Pick".into(), 2026, &settings(), false);
    let (mut strokes, mut broken) = (0, 0);
    let dt = 1.0 / 120.0;
    for i in 0..165 {
        s.strike(dt, i == 0);
        for event in &s.sim.events {
            assert!(!matches!(event, Event::Dug { .. }), "fixture must mine faster than the chip interval");
            if matches!(event, Event::Broke { .. }) { broken += 1; }
        }
        s.hear(&mut None);
        if s.hands.swing == Some(0.0) { strokes += 1; }
        s.hands.update(dt, s.sim.player.holding(), false);
    }
    assert_eq!(broken, 4);
    assert!((3..=4).contains(&strokes), "got {strokes} strokes");
    assert_eq!(s.hands.swing, None);
}

#[test]
fn a_destroyed_island_cannot_leave_the_player_in_a_rescue_loop() {
    let world = empty_column(Dimension::Aether);
    let home = DVec3::new(16.5, 136.0, 16.5);
    let sim = Sim::new(world, Player::new(home, Mode::Wander));
    let mut s = Session::assemble(sim, None, "Void".into(), 2026, &settings(), false);
    // A solid flag alone would accept both of these landing traps.
    s.sim.world.set(16, 135, 16, block::with_meta(id::HATCH, 4));
    assert!(!dry_floor(&s.sim.world, 16, 136, 16));
    s.sim.world.set(16, 135, 16, id::HATCH);
    assert!(dry_floor(&s.sim.world, 16, 136, 16));
    s.sim.world.set(16, 135, 16, id::AIR);
    s.sim.world.set(16, -41, 16, id::MARBLE);
    assert!(!dry_floor(&s.sim.world, 16, -40, 16));
    s.sim.player.spawn = home.with_y(-40.0);
    s.sim.player.relocate(home.with_y(-40.0));
    assert!(s.rescue_from_void());
    s.check_arrival();
    s.finish_landing();
    let p = s.sim.player.pos;
    assert!(!s.sim.check_landing && !s.sim.landing);
    assert!(p.y > 0.0 && !fellspar_core::player::BODY.stuck(&s.sim.world, p));
    for x in 15..=17 {
        for z in 15..=17 { assert!(dry_floor(&s.sim.world, x, p.y.floor() as i32, z)); }
    }
    assert!(!s.rescue_from_void());
}

#[test]
fn autosaves_are_frozen_at_one_tick_and_never_undo_a_later_manual_save() {
    let dir = std::env::temp_dir().join(format!("fellspar-checkpoint-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut s = Session::create(&dir, "Checkpoints", 2026, Mode::Wander, &settings()).unwrap();
    s.sim.landing = false;
    let pos = ColPos::new(0, 0);
    let col = generate(&s.sim.world.generator, pos);
    let light = std::array::from_fn(|_| Arc::new(Light::Uniform(15)));
    s.sim.world.columns.insert(pos, Loaded { col: Arc::new(col), light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
    let edit = |s: &mut Session, n: u16| {
        let block = if n.is_multiple_of(2) { id::MARBLE } else { id::FELL_BRICK };
        s.sim.world.set(12, 67, 12, block).unwrap();
        s.sim.player.pack.slots[3] = Stack::new(it::FELLSPAR, n);
        s.sim.pin = Some((n as i32, 1));
    };
    let check = |n: u16| {
        let disk = Vault::restore(Vault::header(&dir).unwrap());
        assert_eq!(disk.player.pack.slots[3].n, n);
        assert_eq!(disk.pin, Some((n as i32, 1)));
        let vault = Vault::open(&dir).unwrap();
        let mut col = generate(&disk.world.generator, pos);
        assert_ne!(vault.apply(&mut col), 0);
        assert_eq!(col.get(12, 67, 12), if n.is_multiple_of(2) { id::MARBLE } else { id::FELL_BRICK });
    };
    edit(&mut s, 1);
    s.start_autosave();
    edit(&mut s, 2);
    s.finish_autosave();
    s.poll_autosave().unwrap();
    check(1);
    assert!(s.sim.world.columns[&pos].unsaved);
    for n in 2..18 {
        s.start_autosave();
        edit(&mut s, n + 1);
        s.save().unwrap();
        check(n + 1);
    }

    // A background I/O error is visible once, retriable and cannot replace
    // the previous header. Simulate a failed write on all host platforms.
    let part = dir.join("world.part");
    fs::create_dir(&part).unwrap();
    edit(&mut s, 19);
    s.start_autosave();
    s.finish_autosave();
    assert!(s.poll_autosave().is_err());
    assert!(s.poll_autosave().is_ok());
    assert!(!s.autosave_due());
    assert_eq!(Vault::header(&dir).unwrap().player.pack.slots[3].n, 18);
    fs::remove_dir(part).unwrap();
    s.save().unwrap();
    check(19);
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn first_open_of_a_legacy_save_preserves_the_original_through_travel() {
    let dir = std::env::temp_dir().join(format!("fellspar-old-world-{}", std::process::id()));
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures/v0.1.0");
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("land")).unwrap();
    let files = ["world.json", "blocks.json", "land/-1_-1.fsr"];
    for path in files { fs::copy(fixture.join(path), dir.join(path)).unwrap(); }
    let set = settings();
    let mut player = Session::open(&dir, &set).unwrap();
    assert!(player.note.as_ref().is_some_and(|(text, _)| text.contains("backup")));
    assert_eq!(player.sim.player.pack.count(it::FELLSPAR), 17);
    let next = player.cross(Dimension::Cinder, &set).unwrap();
    drop((player, next));
    let back = Session::open(&dir, &set).unwrap();
    assert_eq!(back.sim.dimension(), Dimension::Cinder);
    assert_eq!(back.sim.player.pack.count(it::FELLSPAR), 17);
    assert!(back.note.is_none());
    drop(back);
    for path in files {
        assert_eq!(fs::read(dir.join("backup-v0.1.0").join(path)).unwrap(), fs::read(fixture.join(path)).unwrap());
    }
    assert!(!dir.join("backup-v0.1.0-1").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn birds_above_the_lens_remain_visible_to_the_lake() {
    let eye = DVec3::new(0.5, 1.5, 0.5);
    let p = Player::new(eye - DVec3::Y * 1.62, Mode::Shape);
    let mut sim = Sim::new(World::new(2026), p);
    sim.creatures.push(Creature::new(Kind::Sailwing, eye + DVec3::new(0.0, 8.5, -24.0), 57));
    let mut set = settings();
    let s = Session::assemble(sim, None, "Bird".into(), 2026, &set, false);
    let scene = Scene { eye, pitch: -30.0_f32.to_radians(), ..Default::default() };
    let mut stage = Stage::default();
    s.populate(&mut stage, &scene, 16.0 / 9.0, false, None, &set);
    assert!(stage.world_end > 0);
    set.reflections = 1;
    s.populate(&mut stage, &scene, 16.0 / 9.0, false, None, &set);
    assert_eq!(stage.world_end, 0);
}

#[test]
fn reopening_edited_realm_rebuilds_saved_horizon_from_disk() {
    use fellspar_core::chunk::{vi, section_of, Y_MAX};
    let dir = std::env::temp_dir().join(format!("fellspar-index-land-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let set = settings();
    for dimension in [Dimension::Surface, Dimension::Cinder, Dimension::Aether] {
        let path = dir.join(dimension.name());
        let vault = Vault::in_dimension(&path, dimension).unwrap();
        let world = World::in_dimension(2026, dimension);
        let p = ColPos::new(9, -11);
        let mut c = generate(&world.generator, p);
        let y = Y_MAX - 2;
        let s = section_of(y).unwrap();
        Arc::make_mut(&mut c.blocks[s]).set(vi(2, (y & 31) as usize, 5), id::FELT_RED);
        vault.store(&c, 1 << s);
        let mut sim = Sim::new(world, Player::new(DVec3::new(0.5, 120.0, 0.5), Mode::Shape));
        vault.save("Horizon", 2026, &mut sim).unwrap();
        drop(vault);

        let game = Session::open(&path, &set).unwrap();
        let (indexed, line) = game.built.as_ref().unwrap().recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        assert_eq!(indexed, p);
        assert_eq!((line.top[5 * 32 + 2], line.block[5 * 32 + 2]), ((y + 1) as i16, id::FELT_RED as u8));
    }
    fs::remove_dir_all(dir).unwrap();
}

// QA-only: append this IDENTICAL ignored fixture to play/session/tests.rs in V2 and V3.
#[test]
#[ignore = "controlled native save-open benchmark using disposable fixtures"]
fn qa_saved_settlement_open() {
    use std::{collections::BTreeSet, time::{Duration, Instant}};
    let Some(root) = std::env::var_os("FELLSPAR_QA_SAVE_ROOT") else {
        eprintln!("Needs a marked disposable settlement fixture to time; skipped."); return;
    };
    let root = std::path::PathBuf::from(root);
    assert_eq!(std::fs::read_to_string(root.join("QA_ONLY")).unwrap(), "Fellspar synthetic saved settlement\n");
    let realm = std::env::var("FELLSPAR_QA_REALM").unwrap();
    let dimension = Dimension::ALL.into_iter().find(|d| d.name() == realm).unwrap();
    let path = root.join(dimension.name());
    let set = Settings::default();
    let start = Instant::now();
    let mut game = Session::open(&path, &set).unwrap();
    let opened = start.elapsed();
    assert_eq!(game.name, "V3 disposable settlement");
    assert_eq!(game.sim.dimension(), dimension);
    let at = game.sim.player.pos;
    // The production Session::stream_at loop forwards at most 16 index results
    // per update. Intercept that same loop here solely to know exactly when
    // all 256 changed columns have been delivered; stream_at still drives the
    // regular streamer, loaded columns, terrain updates and any arrival check.
    let index = game.built.take().unwrap();
    let mut delivered = BTreeSet::new();
    let mut indexed = None;
    let mut arrival = None;
    loop {
        for (p, k) in index.try_iter().take(16) {
            assert!(delivered.insert((p.x,p.z)));
            assert!(k.block.contains(&(id::FELT_RED as u8)));
            game.stream.show_changes(p, k);
        }
        if delivered.len() == 256 && indexed.is_none() { indexed = Some(start.elapsed()); }
        game.stream_at(at);
        game.stream.events.clear(); // No renderer: drain CPU mesh handoffs as a live consumer would.
        assert!(game.stream.read_error.is_none());
        if arrival.is_none() && [-4,4].iter().all(|&x| [-4,4].iter().all(|&z|
            game.sim.world.ready(at.x.floor() as i32+x, at.z.floor() as i32+z))) {
            arrival = Some(start.elapsed());
        }
        if indexed.is_some() && game.stream.settled() { break; }
        assert!(start.elapsed() < Duration::from_secs(30), "settlement never finished");
        std::thread::sleep(Duration::from_micros(200));
    }
    let complete = start.elapsed();
    let ms = |d: Duration| d.as_secs_f64()*1000.;
    assert_eq!(delivered.len(),256);
    println!("session_open realm={} open_ms={:.3} spawn_neighborhood_ready_ms={:.3} all_outlines_delivered_ms={:.3} all_terrain_settled_ms={:.3} outlines={}",
             dimension.name(),ms(opened),ms(arrival.unwrap()),ms(indexed.unwrap()),ms(complete),delivered.len());
}

#[test]
fn returning_home_or_reviving_finds_a_safe_spot_beside_a_parked_rover() {
    use fellspar_core::vehicle::{Placement, VehicleKind};
    let mut world = empty_column(Dimension::Surface);
    for x in 7..=25 {
        for z in 7..=25 {
            world.set(x, 9, z, id::MARBLE);
        }
    }
    let home = DVec3::new(16.5, 10.0, 15.5);
    let mut sim = Sim::new(world, Player::new(home, Mode::Shape));
    sim.player.relocate(home + 6.0 * DVec3::Z);
    sim.player.yaw = 0.0;
    sim.player.pitch = 0.0;
    sim.deploy_vehicle(Placement { kind: VehicleKind::Rover, turns: 0 }, false).unwrap();
    let mut s = Session::assemble(sim, None, "Parked".into(), 2026, &settings(), false);
    assert!(!s.sim.fleet.room_to_land(home));
    for n in 0..3 {
        match n {
            0 => s.sim.player.relocate(home),
            1 => s.sim.player.revive(),
            _ => {
                s.sim.player.flying = true;
                s.sim.player.relocate(home + DVec3::Y);
            }
        }
        s.check_arrival();
        s.finish_landing();
        let p = s.sim.player.pos;
        assert!(s.sim.fleet.room_to_land(p) && safe_stance(&s.sim.world, p));
        assert!(p.distance(home) < 3.0 && !s.sim.check_landing);
        assert_eq!(s.sim.fleet.vehicles().len(), 1);
    }
}

#[test]
fn narrow_and_zoomed_sights_only_allow_visible_locks() {
    let set = Settings { magnification: 8.0, fov: 50.0, ..settings() };
    let p = Player::new(DVec3::ZERO, Mode::Shape);
    let mut s = Session::assemble(Sim::new(World::new(2026), p), None, "Sight".into(), 2026, &set, false);
    let size = vec2(1600.0, 900.0);
    let above = 5.0_f64.to_radians().cos();
    assert!(s.sight_limit(&set, size) < above);
    s.zoom(true, 1.0, set.magnification);
    let zoomed = s.sight_limit(&set, size);
    assert!(zoomed > above);
    assert!(s.sight_limit(&set, vec2(1280.0, 2300.0)) > zoomed);
    assert!(zoomed < 2.0_f64.to_radians().cos());
}
