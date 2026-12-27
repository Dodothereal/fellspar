//! A world is one unit of ownership and one unit of recovery. The header's
//! checkpoint number commits all staged regions, including after a crash.
use super::*;
use std::io::ErrorKind;
use std::sync::atomic::{AtomicU64, Ordering};

/// Keep this guard from before reading the header until the last writer has
/// finished. The OS releases it on process death. It is intentionally not
/// removed on close, since locking two different inodes would be ineffective.
pub struct WorldLock {
    _file: fs::File,
}

impl WorldLock {
    pub fn acquire(root: &Path) -> io::Result<Self> {
        if !fs::symlink_metadata(root)?.is_dir() { return Err(bad("expected a world directory")); }
        // Sibling locks stay put during archive/restore and allow Windows to
        // rename a directory without an open file handle inside it.
        let path = match root.parent() {
            Some(p) if matches!(p.file_name().and_then(|n| n.to_str()), Some("worlds" | "archive")) => {
                let locks = p.with_file_name(".world-locks");
                fs::create_dir_all(&locks)?;
                if !fs::symlink_metadata(&locks)?.is_dir() { return Err(bad("expected a lock directory")); }
                let mut name = root.file_name().ok_or_else(|| bad("missing world name"))?.to_owned();
                name.push(".lock");
                locks.join(name)
            }
            _ => root.join(".fellspar.lock"),
        };
        regular(&path)?;
        let file = fs::File::options().read(true).write(true).create(true).truncate(false).open(path)?;
        match file.try_lock() {
            Err(fs::TryLockError::WouldBlock) => return Err(io::Error::other("This world is open in another window.")),
            Err(fs::TryLockError::Error(e)) => return Err(e),
            Ok(()) => {}
        }
        let guard = Self { _file: file };
        recover(root)?;
        Ok(guard)
    }
}

pub(super) fn regular(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(true),
        Ok(_) => Err(bad(&format!("expected a regular file at {}", path.display()))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn number() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    let last = LAST.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(time.max(n + 1))).unwrap();
    time.max(last + 1)
}

pub(super) fn directory(root: &Path, dimension: Dimension) -> PathBuf {
    match dimension {
        Dimension::Surface => root.to_path_buf(),
        Dimension::Cinder => root.join("realms/cinder"),
        Dimension::Aether => root.join("realms/aether"),
    }
}

/// Check each part of the save layout before writing or recovering files.
/// A shortcut inside one world must never redirect edits into another.
pub(super) fn land_directory(root: &Path, dimension: Dimension, create: bool) -> io::Result<PathBuf> {
    let dir = directory(root, dimension).join("land");
    let mut here = root.to_path_buf();
    if create { fs::create_dir_all(&here)?; }
    if !fs::symlink_metadata(&here)?.is_dir() { return Err(bad("expected a world directory")); }
    for part in dir.strip_prefix(root).unwrap() {
        here.push(part);
        if create && let Err(e) = fs::create_dir(&here) && e.kind() != ErrorKind::AlreadyExists {
            return Err(e);
        }
        if !fs::symlink_metadata(&here)?.is_dir() {
            return Err(bad("expected a world subdirectory"));
        }
    }
    Ok(dir)
}

#[derive(Serialize, Deserialize)]
struct Journal {
    checkpoint: u64,
    dimension: Dimension,
    // Coordinates and whether there was a previous file. No paths from disk.
    regions: Vec<((i32, i32), bool)>,
}

const JOURNAL: &str = ".checkpoint.json";

fn staged(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut f = create_part(&path.with_extension("part"))?;
    f.write_all(data)?;
    f.sync_data()
}

/// Restore all earlier files if the header rename never happened. For a
/// committed header only the backups are obsolete. Each step is idempotent.
pub(super) fn recover(root: &Path) -> io::Result<()> {
    let journal = root.join(JOURNAL);
    if !regular(&journal)? { return Ok(()); }
    let pending: Journal = serde_json::from_slice(&fs::read(&journal)?)?;
    let head = root.join("world.json");
    let committed = regular(&head)? && Vault::header(root)?.checkpoint == pending.checkpoint;
    let land = land_directory(root, pending.dimension, false)?;
    for &((x, z), existed) in &pending.regions {
        let path = land.join(format!("{x}_{z}.fsr"));
        let backup = path.with_extension("previous");
        let has_previous = regular(&backup)?;
        if committed {
            if has_previous { fs::remove_file(backup)?; }
        } else if has_previous {
            fs::rename(backup, &path)?;
        } else if !existed && regular(&path)? {
            // Park the newly published file, retaining the old absence.
            // The next checkpoint can safely reuse this temporary path.
            let part = path.with_extension("part");
            if regular(&part)? { return Err(bad("ambiguous pending region")); }
            fs::rename(path, part)?;
        }
    }
    fs::remove_file(journal)
}

/// All compression, validation and large writes finish before publication.
/// The journal stays in place until either the new header is authoritative
/// or all the old region files have been restored, even on a second failure.
pub(super) fn publish(v: &Vault, header: &Header, regions: Vec<((i32, i32), bool)>) -> io::Result<()> {
    let head = v.root.join("world.json");
    let part = head.with_extension("part");
    regular(&head)?;
    staged(&head, &serde_json::to_vec(header)?)?;
    if regions.is_empty() { return fs::rename(part, head); }

    let journal = v.root.join(JOURNAL);
    let pending = Journal { checkpoint: header.checkpoint, dimension: v.dimension, regions };
    for &(r, _) in &pending.regions {
        if regular(&v.path(r).with_extension("previous"))? { return Err(bad("unexpected backup region")); }
    }
    staged(&journal, &serde_json::to_vec(&pending)?)?;
    fs::rename(journal.with_extension("part"), &journal)?;
    let publish = || -> io::Result<()> {
        for &(r, existed) in &pending.regions {
            let path = v.path(r);
            if existed { fs::rename(&path, path.with_extension("previous"))?; }
            fs::rename(path.with_extension("part"), path)?;
        }
        fs::rename(part, head)
    };
    if let Err(e) = publish() {
        recover(&v.root)?;
        return Err(e);
    }
    // A cleanup error cannot undo a successful header rename. The next
    // save or open will finish housekeeping before reusing the backup names.
    for &(k, existed) in &pending.regions {
        if existed && fs::remove_file(v.path(k).with_extension("previous")).is_err() { return Ok(()); }
    }
    let _ = fs::remove_file(journal);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{player::Mode, world::World};
    use glam::DVec3;

    #[test]
    fn opening_after_an_interruption_recovers_exactly_one_complete_generation() {
        // Simulate process death at each rename boundary, covering both
        // replacement of an existing region and creation of a new one.
        for stage in 0..=4 {
            let root = std::env::temp_dir().join(format!("fellspar-checkpoint-{stage}-{}", std::process::id()));
            fs::create_dir(&root).unwrap();
            let guard = WorldLock::acquire(&root).unwrap();
            assert!(WorldLock::acquire(&root).is_err());
            let v = Vault::in_dimension(&root, Dimension::Aether).unwrap();
            let mut s = Sim::new(World::in_dimension(5, Dimension::Aether), Player::new(DVec3::ZERO, Mode::Wander));
            v.save("Before", 5, &mut s).unwrap();
            let first = v.path((-1, 0));
            let second = v.path((2, 0));
            fs::write(&first, b"old land").unwrap();
            let header = v.snapshot("After", 5, &s).unwrap().header;
            let tx = Journal { checkpoint: header.checkpoint, dimension: v.dimension, regions: vec![((-1, 0), true), ((2, 0), false)] };
            staged(&root.join("world.json"), &serde_json::to_vec(&header).unwrap()).unwrap();
            fs::write(root.join(JOURNAL), serde_json::to_vec(&tx).unwrap()).unwrap();
            if stage >= 1 { fs::rename(&first, first.with_extension("previous")).unwrap(); }
            if stage >= 2 { fs::write(&first, b"new land").unwrap(); }
            if stage >= 3 { fs::write(&second, b"another region").unwrap(); }
            if stage >= 4 { fs::rename(root.join("world.part"), root.join("world.json")).unwrap(); }
            drop(guard);

            let guard = WorldLock::acquire(&root).unwrap();
            recover(&root).unwrap();
            let committed = stage == 4;
            assert_eq!(Vault::header(&root).unwrap().name, if committed { "After" } else { "Before" });
            assert_eq!(fs::read(&first).unwrap(), if committed { b"new land" } else { b"old land" });
            assert_eq!(second.exists(), committed);
            assert!(!root.join(JOURNAL).exists() && !first.with_extension("previous").exists());
            drop(guard);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn a_late_rename_failure_rolls_back_every_prior_region() {
        let root = std::env::temp_dir().join(format!("fellspar-late-failure-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let v = Vault::open(&root).unwrap();
        let mut s = Sim::new(World::new(1), Player::new(DVec3::ZERO, Mode::Wander));
        v.save("Before", 1, &mut s).unwrap();
        let h = v.snapshot("After", 1, &s).unwrap().header;
        let old = v.path((1, 2));
        let new = v.path((3, 4));
        fs::write(&old, b"original").unwrap();
        fs::write(old.with_extension("part"), b"replacement").unwrap();
        fs::write(new.with_extension("part"), b"new").unwrap();
        // The last staged file was lost, after the other two were ready.
        assert!(publish(&v, &h, vec![((1, 2), true), ((3, 4), false), ((5, 6), false)]).is_err());
        assert_eq!(fs::read(old).unwrap(), b"original");
        assert!(!new.exists());
        assert_eq!(Vault::header(&root).unwrap().name, "Before");
        assert!(!root.join(JOURNAL).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
