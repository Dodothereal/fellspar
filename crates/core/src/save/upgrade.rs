//! The first crossing writes a multi-dimension world. Preserve an independent,
//! directly playable copy of the old save before changing even its block IDs.
use super::{Dimension, Header, Vault, WorldLock, bad, checkpoint};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

impl Header {
    pub fn legacy(&self) -> bool {
        self.checkpoint == 0 && self.realm.dimension == Dimension::Surface && self.away.is_empty()
    }
}

impl Vault {
    /// Acquire ownership before recovery, backup or dictionary expansion.
    /// Browsing the world list and reading headers never trigger a migration.
    pub fn open_world(root: &Path) -> io::Result<(WorldLock, Header, Self)> {
        let guard = WorldLock::acquire(root)?;
        let header = Self::header(root)?;
        if header.legacy() {
            backup(root).map_err(|e| {
                io::Error::new(e.kind(), format!("Could not back up this 0.1.0 world. {e}"))
            })?;
        }
        let vault = Self::in_dimension(root, header.realm.dimension)?;
        Ok((guard, header, vault))
    }
}

/// Only copy the original game's files. A nested backup, lock file or
/// unrelated user folder must never get swept into a later backup.
fn files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let land = checkpoint::land_directory(root, Dimension::Surface, false)?;
    let mut list = vec![PathBuf::from("world.json"), PathBuf::from("blocks.json")];
    for entry in fs::read_dir(land)? {
        let entry = entry?;
        if matches!(
            entry.path().extension().and_then(|v| v.to_str()),
            Some("fsr" | "damaged")
        ) {
            list.push(Path::new("land").join(entry.file_name()));
        }
    }
    for name in &list {
        if !checkpoint::regular(&root.join(name))? {
            return Err(bad(&format!(
                "Restore {} before opening this world.",
                name.display()
            )));
        }
    }
    list.sort();
    Ok(list)
}

// After a close during loading, the header can still be the original one.
// Reuse a complete backup only if every byte matches the current save.
fn identical(root: &Path, other: &Path, list: &[PathBuf]) -> io::Result<bool> {
    if files(other)? != list {
        return Ok(false);
    }
    let mut first = vec![0u8; 64 * 1024];
    let mut second = vec![0u8; first.len()];
    for name in list {
        let mut a = fs::File::open(root.join(name))?;
        let mut b = fs::File::open(other.join(name))?;
        if a.metadata()?.len() != b.metadata()?.len() {
            return Ok(false);
        }
        loop {
            let n = a.read(&mut first)?;
            if n == 0 {
                break;
            }
            b.read_exact(&mut second[..n])?;
            if first[..n] != second[..n] {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn backup(root: &Path) -> io::Result<()> {
    let list = files(root)?;
    let mut target = root.join("backup-v0.1.0");
    let mut suffix = 0u32;
    loop {
        let info = match fs::symlink_metadata(&target) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            result => result?,
        };
        // Never follow, modify or delete existing backup entries.
        if info.is_dir() && identical(root, &target, &list).unwrap_or(false) {
            return Ok(());
        }
        suffix += 1;
        target = root.join(format!("backup-v0.1.0-{suffix}"));
    }

    let stage = root.join(format!(".backup-{}.part", checkpoint::number()));
    fs::create_dir(&stage)?;
    let publish = || -> io::Result<()> {
        fs::create_dir(stage.join("land"))?;
        for name in list {
            let mut from = fs::File::open(root.join(&name))?;
            let mut to = fs::File::create_new(stage.join(&name))?;
            let bytes = from.metadata()?.len();
            if io::copy(&mut from, &mut to)? != bytes {
                return Err(io::Error::other("Incomplete backup file."));
            }
            to.sync_all()?;
        }
        fs::rename(&stage, &target)
    };
    let result = publish();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}
