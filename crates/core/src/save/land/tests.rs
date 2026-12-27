use super::*;
use crate::block::id;
use crate::player::Mode;
use crate::world::World;
use crate::worldgen::column::generate;
use glam::DVec3;

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn world(name: &str) -> (Temp, Vault, Sim, Column) {
    let dir = std::env::temp_dir().join(format!("fellspar-land-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let v = Vault::open(&dir).unwrap();
    let mut sim = Sim::new(World::new(1), Player::new(DVec3::ZERO, Mode::Wander));
    let col = generate(&sim.world.generator, ColPos::new(-1, 0));
    v.save("Before", 1, &mut sim).unwrap();
    (Temp(dir), v, sim, col)
}

// Build a single FSP1 record independently of the writer, including malformed cases.
fn record(parts: &[(u8, &[u8])]) -> Vec<u8> {
    let mut d = MAGIC.to_vec();
    d.extend(1i32.to_le_bytes());
    d.extend((-1i32).to_le_bytes());
    d.extend(0i32.to_le_bytes());
    d.push(parts.len() as u8);
    for &(s, bytes) in parts {
        d.push(s);
        d.extend((bytes.len() as i32).to_le_bytes());
        d.extend(bytes);
    }
    d
}

fn solid(block: State) -> Vec<u8> { pack(&Blocks::Uniform(block), &[]) }

#[test]
fn structural_damage_never_clobbers_a_rescue_copy_or_the_original() {
    let (dir, v, mut sim, col) = world("structure");
    let path = v.path((-1, 0));
    let backup = path.with_extension("damaged");
    fs::write(&backup, b"earlier damage").unwrap();
    let good = solid(id::MARBLE);
    let mut duplicate = record(&[(4, &good)]);
    duplicate.extend_from_within(8..);
    duplicate[4] = 2;
    let mut trailing = record(&[(4, &good)]);
    trailing.push(0);
    let mut wrong_region = record(&[(4, &good)]);
    wrong_region[8..12].copy_from_slice(&0i32.to_le_bytes());
    for bytes in [
        duplicate, trailing, wrong_region, record(&[(4, &good), (4, &good)]),
        record(&[(SY as u8, &good)]), record(&[(u8::MAX, &good)]),
    ] {
        fs::write(&path, &bytes).unwrap();
        let v = Vault::open(&dir.0).unwrap();
        assert!(v.edited_columns().is_empty());
        v.store(&col, 1 << 4);
        for _ in 0..2 {
            assert_eq!(v.save("After", 1, &mut sim).unwrap_err().kind(), io::ErrorKind::InvalidData);
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(fs::read(&backup).unwrap(), b"earlier damage");
        }
    }
    // A quarantined file from an older release is not proof of virgin terrain.
    fs::remove_file(&path).unwrap();
    v.store(&col, 1 << 4);
    assert!(v.save("After", 1, &mut sim).is_err());
    assert!(!path.exists());
    assert_eq!(Vault::header(&dir.0).unwrap().name, "Before");
}

#[test]
fn bad_payload_blocks_even_a_cold_store_and_keeps_good_sections_readable() {
    let (dir, v, mut sim, mut col) = world("payload");
    let path = v.path((-1, 0));
    let good = solid(id::MARBLE);
    let mut overclaimed = good.clone();
    overclaimed[..4].copy_from_slice(&12u32.to_le_bytes());
    let zero_run = lz4_flex::compress_prepend_size(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128]);
    let index = lz4_flex::compress_prepend_size(&[1, 0, 0, 0, 1, 0, 0, 128]);
    for broken in [&overclaimed[..], &zero_run, &index, b"broken", &[]] {
        let bytes = record(&[(4, &good), (5, broken)]);
        fs::write(&path, &bytes).unwrap();
        for apply in [false, true] {
            let v = Vault::open(&dir.0).unwrap();
            if apply {
                assert_eq!(v.apply(&mut col), 1 << 4);
                assert_eq!(col.blocks[4].get(0), id::MARBLE);
            }
            col.blocks[5] = Arc::new(Blocks::Uniform(id::CHALK));
            v.store(&col, 1 << 5);
            assert_eq!(v.save("After", 1, &mut sim).unwrap_err().kind(), io::ErrorKind::InvalidData);
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }
    assert_eq!(Vault::header(&dir.0).unwrap().name, "Before");
}

#[test]
fn unreadable_region_retries_and_merges_disjoint_edits_without_losing_neighbors() {
    let (dir, v, mut sim, mut col) = world("retry");
    let path = v.path((-1, 0));
    let mut prior = record(&[(4, &solid(id::MARBLE))]);
    prior.extend_from_within(8..);
    prior[4] = 2;
    let next = 8 + (prior.len() - 8) / 2;
    prior[next..next + 4].copy_from_slice(&(-2i32).to_le_bytes());
    fs::create_dir(&path).unwrap();
    assert_eq!(v.apply(&mut col), 0);
    col.blocks[5] = Arc::new(Blocks::Uniform(id::CHALK));
    v.store(&col, 1 << 5);
    assert!(v.save("After", 1, &mut sim).is_err());
    assert_eq!(Vault::header(&dir.0).unwrap().name, "Before");
    let mut reload = generate(&sim.world.generator, col.pos);
    assert_eq!(v.apply(&mut reload), 1 << 5);
    assert_eq!(reload.blocks[5].get(0), id::CHALK);
    col.blocks[6] = Arc::new(Blocks::Uniform(id::FELL_BRICK));
    v.store(&col, 1 << 6);
    fs::remove_dir(&path).unwrap();
    fs::write(&path, prior).unwrap();
    v.save("After", 1, &mut sim).unwrap();
    // On the next pass the streamer includes the unchanged recovered
    // section in its cumulative mask. That must not block later edits.
    let mask = v.apply(&mut reload);
    assert_eq!(mask, 0b111 << 4);
    reload.blocks[4] = Arc::new(Blocks::Uniform(id::CHALK));
    reload.blocks[7] = Arc::new(Blocks::Uniform(id::FELL_BRICK));
    v.store(&reload, mask | (1 << 7));
    v.save("Updated", 1, &mut sim).unwrap();
    let v = Vault::open(&dir.0).unwrap();
    assert_eq!(v.apply(&mut col), 0b1111 << 4);
    assert_eq!(col.blocks[4].get(0), id::CHALK);
    assert_eq!(col.blocks[5].get(0), id::CHALK);
    assert_eq!(col.blocks[6].get(0), id::FELL_BRICK);
    let mut neighbor = generate(&sim.world.generator, ColPos::new(-2, 0));
    assert_eq!(v.apply(&mut neighbor), 1 << 4);
    assert_eq!(neighbor.blocks[4].get(0), id::MARBLE);
}

#[test]
fn recovery_before_store_does_not_authorize_overwriting_unseen_edits() {
    let (dir, v, mut sim, mut col) = world("conflict");
    let path = v.path((-1, 0));
    fs::create_dir(&path).unwrap();
    assert_eq!(v.apply(&mut col), 0);
    fs::remove_dir(&path).unwrap();
    let bytes = record(&[(4, &solid(id::MARBLE))]);
    fs::write(&path, &bytes).unwrap();
    // A background index can recover the base before the generated column unloads.
    assert_eq!(v.edited_columns(), [col.pos]);
    col.blocks[4] = Arc::new(Blocks::Uniform(id::CHALK));
    v.store(&col, 1 << 4);
    for _ in 0..2 {
        assert!(v.save("After", 1, &mut sim).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    assert_eq!(Vault::header(&dir.0).unwrap().name, "Before");
}

#[test]
fn changed_or_new_file_after_cache_fill_is_not_overwritten() {
    let (dir, v, mut sim, mut col) = world("changed");
    let path = v.path((-1, 0));
    assert_eq!(v.apply(&mut col), 0);
    let prior = record(&[(4, &solid(id::MARBLE))]);
    fs::write(&path, &prior).unwrap();
    v.store(&col, 1 << 4);
    assert!(v.save("After", 1, &mut sim).is_err());
    assert_eq!(fs::read(&path).unwrap(), prior);
    let v = Vault::open(&dir.0).unwrap();
    assert_eq!(v.apply(&mut col), 1 << 4);
    fs::write(&path, b"truncated").unwrap();
    v.store(&col, 1 << 5);
    assert!(v.save("After", 1, &mut sim).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"truncated");
}

#[test]
fn region_and_header_part_failures_keep_the_last_save_and_allow_retries() {
    let (dir, v, mut sim, mut col) = world("parts");
    let path = v.path((-1, 0));
    let part = path.with_extension("part");
    let header_part = dir.0.join("world.part");
    let prior = record(&[(4, &solid(id::MARBLE))]);
    fs::write(&path, &prior).unwrap();
    col.blocks[5] = Arc::new(Blocks::Uniform(id::CHALK));
    v.store(&col, 1 << 5);
    fs::create_dir(&part).unwrap();
    assert!(v.save("After", 1, &mut sim).is_err());
    assert_eq!(fs::read(&path).unwrap(), prior);
    fs::remove_dir(&part).unwrap();
    fs::create_dir(&header_part).unwrap();
    assert!(v.save("After", 1, &mut sim).is_err());
    assert_eq!(Vault::header(&dir.0).unwrap().name, "Before");
    // Both terrain and inventory must still be the previous checkpoint.
    let mut before = generate(&sim.world.generator, col.pos);
    assert_eq!(Vault::open(&dir.0).unwrap().apply(&mut before), 1 << 4);
    fs::remove_dir(&header_part).unwrap();
    v.save("After", 1, &mut sim).unwrap();
    assert_eq!(Vault::header(&dir.0).unwrap().name, "After");
    assert_eq!(Vault::open(&dir.0).unwrap().apply(&mut col), 0b11 << 4);
    assert_eq!(col.blocks[4].get(0), id::MARBLE);
    assert_eq!(col.blocks[5].get(0), id::CHALK);
}

#[test]
fn waiting_on_one_region_does_not_block_unrelated_workers() {
    use std::{sync::mpsc, thread, time::Duration};
    let (_dir, v, sim, col) = world("workers");
    v.store(&col, 1 << 4);
    let mut other = generate(&sim.world.generator, ColPos::new(0, 0));
    let busy = v.slot((-1, 0));
    let guard = busy.lock().unwrap();
    let (send, receive) = mpsc::channel();
    thread::scope(|s| {
        let flush = s.spawn(|| v.flush(&v.snapshot("After", 1, &sim).unwrap().header, None));
        let start = std::time::Instant::now();
        while Arc::strong_count(&busy) < 3 && start.elapsed() < Duration::from_secs(3) {
            thread::yield_now();
        }
        let waiting = Arc::strong_count(&busy) >= 3;
        s.spawn(|| send.send(v.apply(&mut other)).unwrap());
        let result = receive.recv_timeout(Duration::from_secs(3));
        drop(guard);
        assert!(waiting);
        assert_eq!(result.unwrap(), 0);
        flush.join().unwrap().unwrap();
    });
}

#[test]
fn full_region_reuses_cached_land_and_preserves_every_other_section() {
    let (dir, v, mut sim, mut col) = world("full");
    let path = v.path((-1, 0));
    let marble = solid(id::MARBLE);
    let mut bytes = MAGIC.to_vec();
    bytes.extend((REGION * REGION).to_le_bytes());
    for x in -REGION..0 {
        for z in 0..REGION {
            bytes.extend(x.to_le_bytes());
            bytes.extend(z.to_le_bytes());
            bytes.push(SY as u8);
            for s in 0..SY {
                bytes.push(s as u8);
                bytes.extend((marble.len() as i32).to_le_bytes());
                bytes.extend(&marble);
            }
        }
    }
    fs::write(&path, bytes).unwrap();
    assert_eq!(v.edited_columns().len(), (REGION * REGION) as usize);
    let parked = path.with_extension("parked");
    fs::rename(&path, &parked).unwrap();
    assert_eq!(v.apply(&mut col), (1 << SY) - 1);
    fs::rename(&parked, &path).unwrap();

    col.blocks[6] = Arc::new(Blocks::Uniform(id::CHALK));
    v.store(&col, 1 << 6);
    v.save("After", 1, &mut sim).unwrap();
    let v = Vault::open(&dir.0).unwrap();
    let disk = v.read_region((-1, 0)).unwrap();
    assert_eq!(disk.columns.len(), (REGION * REGION) as usize);
    let chalk = solid(id::CHALK);
    for (pos, p) in disk.columns {
        assert_eq!(p.mask(), (1 << SY) - 1);
        for (s, data) in p.0 {
            let expected = if (pos, s) == ((-1, 0), 6) { &chalk } else { &marble };
            assert_eq!(data.as_ref(), expected);
        }
    }
}

#[test]
fn stale_part_cannot_truncate_another_region() {
    let (_dir, v, mut sim, col) = world("linked");
    let other = v.path((0, 0));
    let mut original = record(&[(4, &solid(id::MARBLE))]);
    original[8..12].copy_from_slice(&0i32.to_le_bytes());
    fs::write(&other, &original).unwrap();
    fs::hard_link(&other, v.path((-1, 0)).with_extension("part")).unwrap();
    v.store(&col, 1 << 4);
    v.save("After", 1, &mut sim).unwrap();
    assert_eq!(fs::read(other).unwrap(), original);
    assert!(v.path((-1, 0)).is_file());
}

#[test]
fn one_bad_region_keeps_the_whole_checkpoint_queued() {
    let (dir, v, mut sim, col) = world("isolation");
    let bad_path = v.path((-1, 0));
    fs::create_dir(&bad_path).unwrap();
    v.store(&col, 1 << 5);
    let mut other = generate(&sim.world.generator, ColPos::new(0, 0));
    other.blocks[4] = Arc::new(Blocks::Uniform(id::MARBLE));
    v.store(&other, 1 << 4);
    assert!(v.save("After", 1, &mut sim).is_err());
    assert_eq!(Vault::header(&dir.0).unwrap().name, "Before");
    let fresh = Vault::open(&dir.0).unwrap();
    assert_eq!(fresh.apply(&mut other), 0);
    assert_eq!(v.apply(&mut other), 1 << 4);
    assert_eq!(other.blocks[4].get(0), id::MARBLE);
    assert!(bad_path.is_dir());
    fs::remove_dir(&bad_path).unwrap();
    v.save("After", 1, &mut sim).unwrap();
    assert!(bad_path.is_file());
    assert_eq!(Vault::open(&dir.0).unwrap().apply(&mut other), 1 << 4);
    assert_eq!(Vault::header(&dir.0).unwrap().name, "After");
}
