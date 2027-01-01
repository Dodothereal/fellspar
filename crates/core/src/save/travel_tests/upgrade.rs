use super::*;

// Old block IDs are the prefix shared with the 0.1 fixture. Use uniform
// sections so today's generator cannot introduce new block IDs into 0.2.
fn v02(name: &str, dimensions: &[Dimension]) -> Temp {
    let temp = Temp::new(name);
    let dir = &temp.0;
    let v = Vault::open(dir).unwrap();
    let mut sim = Sim::new(World::new(67), Player::new(DVec3::ZERO, Mode::Wander));
    sim.player.pack.add(Stack::new(it::FELLSPAR, 17));
    for &d in dimensions {
        if d != Surface { sim = sim.crossing(67, d).unwrap(); }
        sim.landing = false;
        let here = v.other(d).unwrap();
        let mut col = generate(&sim.world.generator, ColPos::new(0, 0));
        col.blocks[6] = Arc::new(Blocks::Uniform(with_meta(id::MARBLE, d as u16)));
        here.store(&col, 1 << 6);
        here.save("Old", 67, &mut sim).unwrap();
        fs::write(here.dir.join("blocks.json"), include_bytes!("../../../tests/fixtures/v0.1.0/blocks.json")).unwrap();
    }
    v02_header(dir);
    temp
}

#[test]
fn current_world_without_residents_rejects_numeric_checkpoint_readers_and_needs_no_backup() {
    let Temp(ref base) = Temp::new("new-format");
    let root = base.join("worlds");
    let dir = root.join("new");
    let v = Vault::open(&dir).unwrap();
    let mut sim = Sim::new(World::new(67), Player::new(DVec3::ZERO, Mode::Wander));
    for n in 0..=1 {
        sim.player.pack.slots[2] = Stack::new(id::LIME_PLASTER, n);
        v.save("New", 67, &mut sim).unwrap();
        let data = fs::read(dir.join("world.json")).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&data).unwrap();
        assert_eq!(json["residents"].as_array().unwrap().len(), 0);
        assert!(serde_json::from_value::<u64>(json["checkpoint"].clone()).is_err());
        assert!(json.get("played").is_none() && json.get("played_at").is_none());
        assert!(json["checkpoint"]["v4"].is_u64());
        assert!(json["checkpoint"].get("v3").is_none());
        assert_eq!(summaries(&root)[0].1.name, "New");
        let (_guard, h, _) = Vault::open_world(&dir).unwrap();
        assert_eq!(h.backup_version(), None);
        assert_eq!(Vault::restore(h).player.pack.count(id::LIME_PLASTER), u32::from(n));
        assert!(!dir.join("backup-v0.1.0").exists() && !dir.join("backup-v0.2.0").exists());
    }
}

#[test]
fn v3_upgrades_once_and_the_previous_writer_cannot_replay_v4() {
    #[derive(Deserialize)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum Previous { V2(u64), V3 { v3: u64 } }

    let Temp(ref dir) = Temp::new("v03-v04-migration");
    let file = dir.join("world.json");
    let mut sim = Sim::new(World::new(67), Player::new(DVec3::ZERO, Mode::Wander));
    sim.player.pack.add(Stack::new(it::FELLSPAR, 17));
    Vault::open(dir).unwrap().save("Original", 67, &mut sim).unwrap();
    let mut h: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    h["checkpoint"] = serde_json::json!({"v3": 123});
    h["played_at"] = h.as_object_mut().unwrap().remove("last_played").unwrap();
    let original = serde_json::to_vec(&h).unwrap();
    fs::write(&file, &original).unwrap();
    assert!(serde_json::from_value::<Previous>(h["checkpoint"].clone()).is_ok());
    let backup = dir.join("backup-v0.4.0");
    assert_eq!(Vault::header(dir).unwrap().backup_version(), Some("0.4.0"));
    assert!(!backup.exists());
    {
        let (_guard, h, v) = Vault::open_world(dir).unwrap();
        assert_eq!(fs::read(backup.join("world.json")).unwrap(), original);
        let mut sim = Vault::restore(h);
        assert_eq!(sim.player.pack.count(it::FELLSPAR), 17);
        sim.player.pack.add(Stack::new(it::FELLSPAR, 3));
        v.save("New", 67, &mut sim).unwrap();
    }
    let (_guard, h, _) = Vault::open_world(dir).unwrap();
    assert_eq!(h.backup_version(), None);
    assert_eq!(Vault::restore(h).player.pack.count(it::FELLSPAR), 20);
    assert_eq!(fs::read(backup.join("world.json")).unwrap(), original);
    assert!(!dir.join("backup-v0.4.0-1").exists());
    let current: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert!(serde_json::from_value::<Previous>(current["checkpoint"].clone()).is_err());
    let newer = serde_json::json!({"v5": 456});
    assert!(serde_json::from_value::<Generation>(newer).is_err());
}

#[test]
fn one_complete_backup_survives_cancelled_travel_failed_save_and_async_retry() {
    let Temp(ref dir) = v02("v02-retry", &Dimension::ALL);
    let backup = dir.join("backup-v0.2.0");
    fs::create_dir(dir.join("backup-v0.1.0")).unwrap();
    fs::write(dir.join("backup-v0.1.0/note"), b"keep").unwrap();
    fs::write(dir.join("realms/cinder/land/9_4.damaged"), b"rescue").unwrap();
    fs::write(dir.join("realms/cinder/land/9_4.part"), b"staged").unwrap();
    let mut originals = vec![dir.join("world.json"), dir.join("realms/cinder/land/9_4.damaged")];
    for d in Dimension::ALL {
        let realm = checkpoint::directory(dir, d);
        originals.extend([realm.join("blocks.json"), realm.join("land/0_0.fsr")]);
    }
    let originals: Vec<_> = originals.into_iter().map(|p| {
        (p.strip_prefix(dir).unwrap().to_owned(), fs::read(p).unwrap())
    }).collect();
    let check = |base: &Path| {
        for (p, bytes) in &originals { assert_eq!(fs::read(base.join(p)).unwrap(), *bytes); }
    };
    for _ in 0..2 {
        let (_guard, h, v) = Vault::open_world(dir).unwrap();
        assert_eq!(h.backup_version(), Some("0.2.0"));
        assert_eq!(h.realm.dimension, Aether);
        drop(v.other(Cinder).unwrap());
        check(dir);
        check(&backup);
        assert!(!backup.join("backup-v0.1.0").exists());
        assert!(!backup.join("realms/cinder/land/9_4.part").exists());
    }

    let (guard, h, v) = Vault::open_world(dir).unwrap();
    let v = Arc::new(v);
    let mut sim = Vault::restore(h);
    let mut col = generate(&sim.world.generator, ColPos::new(0, 0));
    v.try_apply(&mut col).unwrap();
    Arc::make_mut(&mut col.blocks[6]).set(4, id::LIME_PLASTER);
    v.store(&col, 1 << 6);
    sim.player.pack.add(Stack::new(id::WICKLIGHT, 5));
    let part = v.dir.join("blocks.part");
    fs::create_dir(&part).unwrap();
    assert!(v.autosave("Fail", 67, &mut sim).unwrap().finish().is_err());
    check(dir);
    fs::remove_dir(part).unwrap();
    v.autosave("Retry", 67, &mut sim).unwrap().finish().unwrap();
    check_expansion(&v.dir);
    drop((guard, v));

    let (_guard, h, v) = Vault::open_world(dir).unwrap();
    assert_eq!(h.backup_version(), None);
    let sim = Vault::restore(h);
    assert_eq!(sim.player.pack.count(it::FELLSPAR), 17);
    assert_eq!(sim.player.pack.count(id::WICKLIGHT), 5);
    assert_eq!(v.try_apply(&mut col).unwrap(), 1 << 6);
    assert_eq!(col.blocks[6].get(4), id::LIME_PLASTER);
    for d in [Cinder, Surface] {
        let table = checkpoint::directory(dir, d).join("blocks.json");
        assert_eq!(fs::read(&table).unwrap(), fs::read(backup.join(table.strip_prefix(dir).unwrap())).unwrap());
        let destination = v.other(d).unwrap();
        let mut next = sim.crossing(67, d).unwrap();
        assert_eq!(destination.try_apply(&mut col).unwrap(), 1 << 6);
        assert_eq!(col.blocks[6].get(0), with_meta(id::MARBLE, d as u16));
        destination.save("Travel", 67, &mut next).unwrap();
        check_expansion(&destination.dir);
    }
    check(&backup);
    assert_eq!(fs::read(dir.join("backup-v0.1.0/note")).unwrap(), b"keep");
    assert!(!dir.join("backup-v0.2.0-1").exists());
}

#[test]
fn cancelled_first_crossing_does_not_add_a_dictionary_or_another_backup() {
    let Temp(ref dir) = v02("v02-new-land", &[Surface]);
    for _ in 0..2 {
        let (_guard, h, v) = Vault::open_world(dir).unwrap();
        let next = v.other(Cinder).unwrap();
        let sim = Vault::restore(h).crossing(67, Cinder).unwrap();
        let header = next.snapshot("Crossing", 67, &sim).unwrap().header;
        // Force rollback after installing a brand new dictionary.
        assert!(checkpoint::publish(&next, &header, vec![((7, 7), false)], next.saving.lock().unwrap().as_ref()).is_err());
        assert!(!next.dir.join("blocks.json").exists());
        assert_eq!(Vault::header(dir).unwrap().backup_version(), Some("0.2.0"));
        assert!(!dir.join("backup-v0.2.0/realms").exists());
    }
    let (_guard, h, v) = Vault::open_world(dir).unwrap();
    let mut home = Vault::restore(h);
    let next = v.other(Cinder).unwrap();
    v.save("Home", 67, &mut home).unwrap();
    next.save("Crossing", 67, &mut home.crossing(67, Cinder).unwrap()).unwrap();
    check_expansion(&next.dir);
    assert!(!dir.join("backup-v0.2.0-1").exists());
}

#[test]
fn a_changed_dormant_dimension_gets_its_own_backup() {
    let Temp(ref dir) = v02("v02-changed", &Dimension::ALL);
    drop(Vault::open_world(dir).unwrap());
    let path = Path::new("realms/cinder/blocks.json");
    let first = fs::read(dir.join(path)).unwrap();
    let mut second = first.clone();
    second.push(b' ');
    fs::write(dir.join(path), &second).unwrap();
    for _ in 0..2 { drop(Vault::open_world(dir).unwrap()); }
    assert_eq!(fs::read(dir.join("backup-v0.2.0").join(path)).unwrap(), first);
    assert_eq!(fs::read(dir.join("backup-v0.2.0-1").join(path)).unwrap(), second);
    assert!(!dir.join("backup-v0.2.0-2").exists());
}

#[cfg(unix)]
#[test]
fn a_linked_dormant_realm_blocks_upgrade_and_private_files_stay_private() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let Temp(ref dir) = v02("v02-links", &Dimension::ALL);
    let path = dir.join("world.json");
    let original = fs::read(&path).unwrap();
    let files = ["world.json", "realms/aether/blocks.json", "realms/aether/land/0_0.fsr"];
    for file in files {
        fs::set_permissions(dir.join(file), fs::Permissions::from_mode(0o600)).unwrap();
    }
    let nested = dir.join("realms/cinder/land");
    fs::rename(&nested, dir.join("parked")).unwrap();
    symlink(dir.join("parked"), &nested).unwrap();
    assert!(Vault::open_world(dir).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!dir.join("backup-v0.2.0").exists());
    fs::remove_file(&nested).unwrap();
    fs::rename(dir.join("parked"), nested).unwrap();
    let (_guard, h, v) = Vault::open_world(dir).unwrap();
    let mut sim = Vault::restore(h);
    let mut col = generate(&sim.world.generator, ColPos::new(0, 0));
    let mask = v.try_apply(&mut col).unwrap();
    v.store(&col, mask);
    v.save("Private", 67, &mut sim).unwrap();
    for file in files {
        for path in [dir.join(file), dir.join("backup-v0.2.0").join(file)] {
            assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}
