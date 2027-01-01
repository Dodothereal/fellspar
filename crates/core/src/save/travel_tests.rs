use super::*;
use crate::block::id;
use crate::creature::{Creature, Kind};
use crate::inventory::Inventory;
use crate::item::it;
use crate::player::Mode;
use crate::sim::Machine;
use crate::world::World;
use crate::worldgen::column::generate;
use glam::DVec3;
use Dimension::*;

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("fellspar-crossing-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("land")).unwrap();
        Temp(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn closing_while_fallen_resumes_at_a_checked_spawn() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v0.1.0");
    let mut h = Vault::header(&fixture).unwrap();
    h.player.health = 0.0;
    h.player.spawn = DVec3::new(0.5, 65.0, -4.5);
    let s = Vault::restore(h);
    assert_eq!(s.player.pos, s.player.spawn);
    assert!(s.player.health > 0.0 && !s.player.dead && !s.player.flying);
    assert!(s.check_landing);
}

#[test]
fn legacy_world_survives_a_crossing_and_reload() {
    // The 0.1.0 binary's real playtest world. Use only its edited region
    // around the tower, and leave the fixture itself untouched.
    let Temp(ref dir) = legacy("legacy");
    let before = fs::read(dir.join("land/-1_-1.fsr")).unwrap();
    let mut sim = Vault::restore(Vault::header(dir).unwrap());
    assert_eq!(sim.dimension(), Surface);
    assert!(!sim.world.generator.expanded);
    assert_eq!(sim.tick, 871);
    assert_eq!(sim.player.pack.count(it::FELLSPAR), 17);
    assert!(sim.player.flying);
    let home = sim.player.pos;
    let v = Vault::open(dir).unwrap();
    v.save("Larkmere", 2026, &mut sim).unwrap();
    let mut next = sim.crossing(2026, Aether).unwrap();
    assert!(next.landing);
    v.other(Aether).unwrap().save("Larkmere", 2026, &mut next).unwrap();
    let mut back = Vault::restore(Vault::header(dir).unwrap());
    assert!(back.landing);
    assert_eq!(back.dimension(), Aether);
    assert!(back.crossing(2026, Surface).is_none());
    back.landing = false;
    let back = back.crossing(2026, Surface).unwrap();
    assert!(!back.world.generator.expanded);
    assert_eq!(back.player.pos, home);
    assert!(back.player.flying);
    assert!(matches!(&back.machines[&(-54,8,-18)], Machine::Kiln { slots, .. } if slots.count(it::IRON_BAR) == 4));
    let mut c = generate(&back.world.generator, ColPos::of_block(-51,-12));
    assert_ne!(v.apply(&mut c), 0);
    assert_eq!(c.get((-51 & 31) as usize, 8, (-12 & 31) as usize), id::STARSTEEL_PLATE);
    assert_eq!(fs::read(dir.join("land/-1_-1.fsr")).unwrap(), before);
}

#[test]
fn terrain_version_survives_checkpoints_and_first_and_return_crossings() {
    let Temp(ref dir) = Temp::new("terrain-version");
    let v = Vault::open(dir).unwrap();
    let home = Sim::new(World::new(67), Player::new(DVec3::ZERO, Mode::Wander));
    let mut cinder = home.crossing(67, Cinder).unwrap();
    cinder.landing = false;
    v.other(Cinder).unwrap().save("Terrain", 67, &mut cinder).unwrap();
    let path = dir.join("world.json");
    let mut surface: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    surface.as_object_mut().unwrap().remove("vigils");
    surface["player"].as_object_mut().unwrap().remove("journal");
    for realm in surface["away"].as_array_mut().unwrap() {
        realm.as_object_mut().unwrap().remove("vigils");
    }
    let old = unmarked_header(dir);
    for (expanded, vigils) in [(true,true), (true,false), (false,false)] {
        // 0.4 has the additional biomes but none of the bell courts.
        if !vigils {
            fs::write(&path, serde_json::to_vec(if expanded { &surface } else { &old }).unwrap()).unwrap();
        }
        let header = Vault::header(dir).unwrap();
        assert_eq!(header.backup_version(), None);
        let mut sim = Vault::restore(header);
        assert_eq!(sim.world.generator.expanded, expanded);
        assert_eq!(sim.world.generator.has_vigils(), vigils);
        assert_eq!(sim.player.journal.cache_count(), 0);
        for dimension in [Surface, Aether, Cinder] {
            sim = sim.crossing(67, dimension).unwrap();
            assert_eq!(sim.world.generator.expanded, expanded);
            sim.landing = false;
            v.other(dimension).unwrap().save("Terrain", 67, &mut sim).unwrap();
            let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(json["expanded"], expanded);
            assert_eq!(json["vigils"], vigils);
            assert!(json["away"].as_array().unwrap().iter().all(|r| r["vigils"] == vigils));
            assert!(json["away"].as_array().unwrap().iter().all(|r| r["expanded"] == expanded));
            sim = Vault::restore(Vault::header(dir).unwrap());
            assert_eq!(sim.world.generator.expanded, expanded);
            assert_eq!(sim.world.generator.has_vigils(), vigils);
        }
    }
}

#[test]
fn three_worlds_keep_their_own_blocks_entities_time_and_map() {
    let Temp(ref dir) = Temp::new("realms");
    let mut sim = Sim::new(World::new(67), Player::new(DVec3::new(15.5, 65.0, -30.5), Mode::Wander));
    let v = Vault::open(dir).unwrap();
    let pos = ColPos::new(0, -1);
    let versions = [(Surface, id::MARBLE), (Cinder, id::FELL_BRICK), (Aether, id::LANTERN_ROSE)];
    for (i, (d, block)) in versions.into_iter().enumerate() {
        if i != 0 { sim = sim.crossing(67, d).unwrap(); }
        assert_eq!(sim.dimension(), d);
        sim.landing = false;
        sim.days = i as f64 + 0.5;
        sim.tick = 100 * i as u64;
        sim.player.pos = DVec3::new(4.5, 20.0 + i as f64, 10.5);
        sim.player.pack.add(Stack::new(it::FELLSPAR, 1));
        sim.chart_seen.insert((i as i32, -40));
        assert_eq!(sim.pin, None);
        sim.pin = Some((-21, 100 + i as i32));
        let mut inv = Inventory::with_size(30);
        inv.add(Stack::new(it::IRON_BAR, i as u16 + 7));
        sim.machines.insert((3, 5, 9), Machine::Coffer(inv));
        sim.spill(Stack::new(it::COAL, i as u16 + 4), sim.player.pos);
        // After rolling, a creature can have any nonzero state, even or odd.
        sim.creatures.push(Creature { seed: 70 + i as u32, ..Creature::new(Kind::Cinderhound, sim.player.pos, 11) });
        sim.world.changed.push((3, 5, 9));
        let mut c = generate(&sim.world.generator, pos);
        Arc::make_mut(&mut c.blocks[7]).set(4, block);
        let here = v.other(d).unwrap();
        here.store(&c, 1 << 7);
        here.save("Round trip", 67, &mut sim).unwrap();
        if d != Surface { assert!(v.save("Wrong realm", 67, &mut sim).is_err()); }
    }
    let mut sim = Vault::restore(Vault::header(dir).unwrap());
    assert_eq!(sim.dimension(), Aether);
    for _ in 0..2 {
        for (i, (d, block)) in versions.into_iter().enumerate() {
            sim = sim.crossing(67, d).unwrap();
            assert!(!sim.landing);
            assert_eq!(sim.tick, 100 * i as u64);
            assert_eq!(sim.days, i as f64 + 0.5);
            assert_eq!(sim.player.pos.y, 20.0 + i as f64);
            assert_eq!(sim.player.pack.count(it::FELLSPAR), 3);
            assert_eq!(sim.chart_seen.len(), 1);
            assert_eq!(sim.pin, Some((-21, 100 + i as i32)));
            assert!(sim.chart_seen.contains(&(i as i32, -40)));
            assert_eq!(sim.world.changed, vec![(3, 5, 9)]);
            assert_eq!(sim.creatures.len(), 2);
            assert_eq!(sim.creatures[0].item, Stack::new(it::COAL, i as u16 + 4));
            assert_eq!(sim.creatures[1].seed, 70 + i as u32);
            assert_eq!(sim.creatures[1].appearance, 11);
            assert!(matches!(&sim.machines[&(3,5,9)], Machine::Coffer(inv) if inv.count(it::IRON_BAR) == i as u32 + 7));
            assert_eq!(sim.away.len(), 2);
            let mut c = generate(&sim.world.generator, pos);
            let here = v.other(d).unwrap();
            assert_eq!(here.apply(&mut c), 1 << 7);
            assert_eq!(c.blocks[7].get(4), block);
            here.save("Round trip", 67, &mut sim).unwrap();
            sim = Vault::restore(Vault::header(dir).unwrap());
        }
    }
}

#[test]
fn older_block_dictionary_is_append_only_even_after_repeated_edits() {
    let Temp(ref dir) = Temp::new("dictionary");
    let mut keys: Vec<_> = reg().defs.iter().map(|b| b.key.clone()).collect();
    keys.swap(id::MARBLE as usize, id::CHALK as usize);
    keys.truncate(id::HEATHER_SWARD as usize);
    keys.push("retired_tile".into());
    fs::write(dir.join("blocks.json"), serde_json::to_vec(&keys).unwrap()).unwrap();
    let mut sim = Sim::new(World::new(123), Player::new(DVec3::ZERO, Mode::Wander));
    let pos = ColPos::new(2, 1);
    let v = Vault::open(dir).unwrap();
    let disk: Vec<String> = serde_json::from_slice(&fs::read(dir.join("blocks.json")).unwrap()).unwrap();
    assert_eq!(disk[..keys.len()], keys);
    let added = &reg().defs[id::HEATHER_SWARD as usize..];
    assert!(disk[keys.len()..].iter().eq(added.iter().map(|b| &b.key)));
    for meta in [1, 2, 3] {
        let mut col = generate(&sim.world.generator, pos);
        let mark = with_meta(id::CHALK, meta);
        let section = Arc::make_mut(&mut col.blocks[6]);
        section.set(114, mark);
        for (i, id) in (id::HEATHER_SWARD..=id::STAR_LIT).enumerate() {
            section.set(i, with_meta(id, meta));
        }
        v.store(&col, 1 << 6);
        for _ in 0..2 { v.save("Preserve IDs", 123, &mut sim).unwrap(); }
        for vault in [&v, &Vault::open(dir).unwrap()] {
            let mut fresh = generate(&sim.world.generator, pos);
            assert_eq!(vault.apply(&mut fresh), 1 << 6);
            assert_eq!(fresh.blocks[6].get(114), mark);
            for (i, id) in (id::HEATHER_SWARD..=id::STAR_LIT).enumerate() {
                assert_eq!(fresh.blocks[6].get(i), with_meta(id, meta));
            }
        }
    }
}

#[test]
fn existing_regions_never_get_a_replacement_dictionary_by_guesswork() {
    let Temp(ref dir) = Temp::new("missing-table");
    let v = Vault::in_dimension(dir, Cinder).unwrap();
    let table = v.dir.join("blocks.json");
    let region = v.path((-1, 0));
    fs::write(&region, b"saved edits").unwrap();
    fs::remove_file(&table).unwrap();
    let err = v.other(Cinder).err().unwrap();
    assert!(err.to_string().contains("blocks.json"));
    assert!(!table.exists());
    fs::write(&table, b"[]").unwrap();
    assert!(v.other(Cinder).is_err());
    assert_eq!(fs::read(&table).unwrap(), b"[]");
    assert_eq!(fs::read(&region).unwrap(), b"saved edits");
}

#[test]
#[cfg(unix)]
fn an_aliased_realm_cannot_overwrite_the_surface() {
    let Temp(ref dir) = Temp::new("shared-folder");
    let surface = Vault::open(dir).unwrap();
    fs::create_dir(dir.join("realms")).unwrap();
    std::os::unix::fs::symlink(dir, dir.join("realms/aether")).unwrap();
    assert!(surface.other(Aether).is_err());
    fs::remove_file(dir.join("realms/aether")).unwrap();
    fs::create_dir(dir.join("realms/aether")).unwrap();
    std::os::unix::fs::symlink(dir.join("land"), dir.join("realms/aether/land")).unwrap();
    assert!(surface.other(Aether).is_err());
    assert!(!dir.join("realms/aether/blocks.json").exists());
}

#[test]
fn invalid_region_lengths_cannot_overflow_the_parser() {
    let Temp(ref dir) = Temp::new("invalid");
    let v = Vault::open(dir).unwrap();
    let mut file = MAGIC.to_vec();
    file.extend(1i32.to_le_bytes());
    file.extend([0; 8]);
    file.extend([1, 7]);
    file.extend((-1i32).to_le_bytes());
    assert!(v.parse_region(&file).is_err());
}

fn legacy(name: &str) -> Temp {
    let dir = Temp::new(name);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v0.1.0");
    for name in ["world.json", "blocks.json", "land/-1_-1.fsr"] {
        fs::copy(source.join(name), dir.0.join(name)).unwrap();
    }
    dir
}

fn check_expansion(dir: &Path) {
    let keys: Vec<String> = serde_json::from_slice(&fs::read(dir.join("blocks.json")).unwrap()).unwrap();
    assert!(keys.iter().eq(reg().defs.iter().map(|b| &b.key)));
}

fn unmarked_header(dir: &Path) -> serde_json::Value {
    let mut h: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("world.json")).unwrap()).unwrap();
    h.as_object_mut().unwrap().remove("expanded");
    for realm in h["away"].as_array_mut().unwrap() {
        realm.as_object_mut().unwrap().remove("expanded");
    }
    h
}

// Exercise the 0.2 wire format independently of the current writer.
fn v02_header(dir: &Path) {
    let path = dir.join("world.json");
    let mut h = unmarked_header(dir);
    h["checkpoint"] = 42.into();
    h["played"] = h.as_object_mut().unwrap().remove("last_played").unwrap();
    fs::write(path, serde_json::to_vec(&h).unwrap()).unwrap();
}

mod upgrade;

#[test]
fn upgrade_preserves_a_playable_old_world_once_and_never_mutates_it() {
    let Temp(ref dir) = legacy("copy");
    let backup = dir.join("backup-v0.1.0");
    let mut originals = Vec::new();
    for file in ["world.json", "blocks.json", "land/-1_-1.fsr"] {
        originals.push((file, fs::read(dir.join(file)).unwrap()));
    }
    assert!(Vault::header(dir).unwrap().legacy());
    assert!(!backup.exists());
    fs::create_dir(dir.join("notes")).unwrap();
    fs::write(dir.join("land/unfinished.part"), b"unfinished").unwrap();
    let (guard, h, v) = Vault::open_world(dir).unwrap();
    assert!(h.legacy());
    assert!(Vault::open_world(dir).is_err());
    assert!(!backup.join("notes").exists());
    assert!(!backup.join("land/unfinished.part").exists());
    for (name, contents) in &originals {
        assert_eq!(&fs::read(dir.join(name)).unwrap(), contents);
    }
    // Simulate closing before the first save succeeds.
    drop((guard, h, v));
    let (guard, h, v) = Vault::open_world(dir).unwrap();
    assert!(!dir.join("backup-v0.1.0-1").exists());
    let mut sim = Vault::restore(h);
    sim.player.pack.slots[2] = crate::item::Stack::new(it::BARLEY_LOAF, 3);
    v.save("Upgrade", 2026, &mut sim).unwrap();
    check_expansion(dir);
    drop((guard, v));
    let (_guard, h, _v) = Vault::open_world(dir).unwrap();
    assert!(!h.legacy());
    assert_eq!(h.name, "Upgrade");
    assert!(!dir.join("backup-v0.1.0-1").exists());
    fs::write(dir.join("land/-1_-1.fsr"), b"independent").unwrap();
    for (name, contents) in originals {
        assert_eq!(fs::read(backup.join(name)).unwrap(), contents);
    }
    let h = Vault::header(&backup).unwrap();
    assert!(h.legacy());
    assert_eq!(h.player.pack.count(it::FELLSPAR), 17);
}

#[test]
fn first_checkpoint_retries_the_dictionary_and_new_edits_together() {
    let Temp(ref dir) = legacy("retry-upgrade");
    let backup = dir.join("backup-v0.1.0");
    let (guard, h, v) = Vault::open_world(dir).unwrap();
    let mut sim = Vault::restore(h);
    let pos = ColPos::of_block(-51, -12);
    let mut col = generate(&sim.world.generator, pos);
    let section = section_of(8).unwrap();
    assert_ne!(v.try_apply(&mut col).unwrap() & (1 << section), 0);
    let first = id::LIME_PLASTER;
    let mut added: Vec<_> = (first..reg().defs.len() as u16).collect();
    assert_eq!(first, 194);
    assert!(added.len() >= 20);
    added.push(with_meta(reg().stair_of(id::PARQUET).unwrap(), 5));
    for (i, &block) in added.iter().enumerate() {
        Arc::make_mut(&mut col.blocks[section]).set(i, block);
    }
    v.store(&col, 1 << section);
    sim.player.pack.add(Stack::new(id::BOUND_BEAM, 6));

    fs::create_dir(dir.join("blocks.part")).unwrap();
    assert!(v.save("After", 2026, &mut sim).is_err());
    for file in ["world.json", "blocks.json", "land/-1_-1.fsr"] {
        assert_eq!(fs::read(dir.join(file)).unwrap(), fs::read(backup.join(file)).unwrap());
    }
    fs::remove_dir(dir.join("blocks.part")).unwrap();
    let v = Arc::new(v);
    v.autosave("After", 2026, &mut sim).unwrap().finish().unwrap();
    check_expansion(dir);
    v.save("Again", 2026, &mut sim).unwrap();
    drop((guard, v));

    let (_guard, h, v) = Vault::open_world(dir).unwrap();
    let sim = Vault::restore(h);
    assert_eq!(sim.player.pack.count(it::FELLSPAR), 17);
    assert_eq!(sim.player.pack.count(id::BOUND_BEAM), 6);
    let mut col = generate(&sim.world.generator, pos);
    v.try_apply(&mut col).unwrap();
    assert_eq!(col.get((-51 & 31) as usize, 8, (-12 & 31) as usize), id::STARSTEEL_PLATE);
    for (i, &block) in added.iter().enumerate() {
        assert_eq!(col.blocks[section].get(i), block);
    }
}

#[test]
fn changing_only_the_dictionary_requires_a_separate_backup() {
    let Temp(ref dir) = legacy("changed-table");
    let table = dir.join("blocks.json");
    let original = fs::read(&table).unwrap();
    let (guard, h, v) = Vault::open_world(dir).unwrap();
    let mut keys: Vec<String> = serde_json::from_slice(&original).unwrap();
    keys.push("retired_tile".into());
    let changed = serde_json::to_vec(&keys).unwrap();
    fs::write(&table, &changed).unwrap();
    assert!(v.save("Changed", 2026, &mut Vault::restore(h)).is_err());
    assert_eq!(fs::read(&table).unwrap(), changed);
    drop((guard, v));

    for _ in 0..2 { drop(Vault::open_world(dir).unwrap()); }
    assert_eq!(fs::read(dir.join("backup-v0.1.0/blocks.json")).unwrap(), original);
    assert_eq!(fs::read(dir.join("backup-v0.1.0-1/blocks.json")).unwrap(), changed);
    assert!(!dir.join("backup-v0.1.0-2").exists());
}

#[test]
fn version_0_2_recovers_its_journal_and_expands_each_visited_dimension() {
    let Temp(ref dir) = legacy("v02");
    let original = fs::read(dir.join("blocks.json")).unwrap();
    let surface = Vault::restore(Vault::header(dir).unwrap());
    // Build the two-realm fixture without opening the old 0.1 header for play.
    fs::remove_file(dir.join("world.json")).unwrap();
    let mut sim = surface.crossing(2026, Cinder).unwrap();
    sim.landing = false;
    let pos = ColPos::new(0, 0);
    let mut col = generate(&sim.world.generator, pos);
    col.blocks[6] = Arc::new(Blocks::Uniform(id::MARBLE));
    let v = Vault::in_dimension(dir, Cinder).unwrap();
    v.store(&col, 1 << 6);
    v.save("Two realms", 2026, &mut sim).unwrap();
    v02_header(dir);
    // Both dimensions contain only edits expressible in the original 194 IDs.
    fs::write(v.dir.join("blocks.json"), &original).unwrap();
    // An interrupted 0.2 save has no dictionary field in its journal.
    let region = v.path((0, 0));
    fs::rename(&region, region.with_extension("previous")).unwrap();
    fs::write(dir.join(".checkpoint.json"), br#"{"checkpoint":1,"dimension":"Cinder","regions":[[[0,0],true]]}"#).unwrap();
    drop(v);

    assert!(Vault::in_dimension(dir, Cinder).is_err());
    assert!(!dir.join("backup-v0.2.0").exists());
    let (guard, h, v) = Vault::open_world(dir).unwrap();
    assert!(region.is_file() && !region.with_extension("previous").exists());
    assert!(!dir.join(".checkpoint.json").exists());
    assert!(!h.legacy());
    assert_eq!(h.backup_version(), Some("0.2.0"));
    let backup = dir.join("backup-v0.2.0");
    assert_eq!(fs::read(backup.join("realms/cinder/land/0_0.fsr")).unwrap(), fs::read(&region).unwrap());
    assert!(!backup.join(".checkpoint.json").exists());
    let mut sim = Vault::restore(h);
    assert_eq!(sim.dimension(), Cinder);
    assert_eq!(fs::read(v.dir.join("blocks.json")).unwrap(), original);
    assert_eq!(fs::read(dir.join("blocks.json")).unwrap(), original);
    let mut col = generate(&sim.world.generator, pos);
    assert_eq!(v.try_apply(&mut col).unwrap(), 1 << 6);
    assert_eq!(col.blocks[6].get(0), id::MARBLE);
    Arc::make_mut(&mut col.blocks[6]).set(1, id::WICKLIGHT);
    v.store(&col, 1 << 6);
    v.save("Expanded", 2026, &mut sim).unwrap();
    check_expansion(&v.dir);
    drop((guard, v));

    let (_guard, h, v) = Vault::open_world(dir).unwrap();
    assert_eq!(h.backup_version(), None);
    let sim = Vault::restore(h);
    assert!(!sim.world.generator.expanded);
    let mut col = generate(&sim.world.generator, pos);
    assert_eq!(v.try_apply(&mut col).unwrap(), 1 << 6);
    assert_eq!(col.blocks[6].get(0), id::MARBLE);
    assert_eq!(col.blocks[6].get(1), id::WICKLIGHT);
    let home = sim.crossing(2026, Surface).unwrap();
    assert!(!home.world.generator.expanded);
    let surface = v.other(Surface).unwrap();
    check_expansion(dir);
    let mut col = generate(&home.world.generator, ColPos::of_block(-51, -12));
    surface.try_apply(&mut col).unwrap();
    assert_eq!(col.get((-51 & 31) as usize, 8, (-12 & 31) as usize), id::STARSTEEL_PLATE);
    assert!(!dir.join("backup-v0.1.0").exists());
}

#[test]
fn upgrade_leaves_previous_backups_intact_when_the_old_game_kept_playing() {
    let Temp(ref dir) = legacy("second-copy");
    fs::write(dir.join("backup-v0.1.0"), b"already taken").unwrap();
    drop(Vault::open_world(dir).unwrap());
    let region = Path::new("land/-1_-1.fsr");
    let original = fs::read(dir.join(region)).unwrap();
    let mut changed = original.clone();
    changed[7] ^= 1;
    fs::write(dir.join(region), &changed).unwrap();
    drop(Vault::open_world(dir).unwrap());
    assert_eq!(fs::read(dir.join("backup-v0.1.0")).unwrap(), b"already taken");
    assert_eq!(fs::read(dir.join("backup-v0.1.0-1").join(region)).unwrap(), original);
    assert_eq!(fs::read(dir.join("backup-v0.1.0-2").join(region)).unwrap(), changed);
}

#[cfg(unix)]
#[test]
fn upgrade_rejects_linked_regions_and_headers_before_writing() {
    use std::os::unix::fs::symlink;
    let Temp(ref dir) = legacy("bad-backup");
    let before = fs::read(dir.join("world.json")).unwrap();
    let table = fs::read(dir.join("blocks.json")).unwrap();
    symlink("../blocks.json", dir.join("land/5_6.fsr")).unwrap();
    assert!(Vault::open_world(dir).is_err());
    assert!(!dir.join("backup-v0.1.0").exists());
    assert_eq!(fs::read(dir.join("world.json")).unwrap(), before);
    assert_eq!(fs::read(dir.join("blocks.json")).unwrap(), table);
    fs::remove_file(dir.join("land/5_6.fsr")).unwrap();
    fs::rename(dir.join("world.json"), dir.join("header")).unwrap();
    symlink("header",dir.join("world.json")).unwrap();
    assert!(Vault::open_world(dir).is_err());
    assert!(!dir.join("backup-v0.1.0").exists());
    assert_eq!(fs::read(dir.join("header")).unwrap(), before);
}
