//! Preserve an independent, directly playable copy of the old save before
//! changing even its block IDs.
use super::{Dimension, Generation, Header, Vault, WorldLock, bad, checkpoint};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

impl Header {
    pub fn legacy(&self) -> bool {
        self.checkpoint == Generation::V2(0) && self.realm.dimension == Dimension::Surface && self.away.is_empty()
    }

    /// Version of the playable copy made on open, until the first save.
    pub fn backup_version(&self) -> Option<&'static str> {
        match self.checkpoint {
            Generation::V2(_) if self.legacy() => Some("0.1.0"),
            Generation::V2(_) => Some("0.2.0"),
            // 0.4.0 is the last reader of the shared 0.3/0.4 format.
            Generation::V3 { .. } => Some("0.4.0"),
            Generation::V4 { .. } => None,
        }
    }

    pub(super) fn prepare_upgrade(&self, root: &Path) -> io::Result<bool> {
        let Some(version) = self.backup_version() else { return Ok(false) };
        backup(root, self, version).map_err(|e| {
            io::Error::new(e.kind(), format!("Could not back up this {version} world. {e}"))
        })?;
        Ok(true)
    }
}

impl Vault {
    /// Acquire ownership before recovery, backup or dictionary expansion.
    /// Browsing the world list and reading headers never trigger a migration.
    pub fn open_world(root: &Path) -> io::Result<(WorldLock, Header, Self)> {
        let guard = WorldLock::acquire(root)?;
        let header = Self::header(root)?;
        let upgrading = header.prepare_upgrade(root)?;
        let vault = Self::load_dimension(root, header.realm.dimension, upgrading)?;
        Ok((guard, header, vault))
    }
}

/// Only copy the original game's files. A nested backup, lock file or
/// unrelated user folder must never get swept into a later backup.
fn files(root: &Path, header: &Header) -> io::Result<Vec<PathBuf>> {
    let mut list = vec![PathBuf::from("world.json")];
    for dimension in Dimension::ALL {
        if header.legacy() && dimension != Dimension::Surface { continue; }
        let visited = header.realm.dimension == dimension || header.away.iter().any(|r| r.dimension == dimension);
        let land = match checkpoint::land_directory(root, dimension, false) {
            Err(e) if !visited && e.kind() == io::ErrorKind::NotFound => continue,
            result => result?,
        };
        let table = checkpoint::directory(root, dimension).join("blocks.json");
        let start = list.len();
        for entry in fs::read_dir(land)? {
            let path = entry?.path();
            if matches!(path.extension().and_then(|v| v.to_str()), Some("fsr" | "damaged")) {
                list.push(path.strip_prefix(root).unwrap().to_owned());
            }
        }
        // A cancelled first crossing can leave empty directories. Preserve
        // every initialized realm, including any not yet in the header.
        if !visited && list.len() == start && !checkpoint::regular(&table)? { continue; }
        list.push(table.strip_prefix(root).unwrap().to_owned());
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
fn identical(root: &Path, other: &Path, header: &Header, list: &[PathBuf]) -> io::Result<bool> {
    if checkpoint::regular(&other.join(checkpoint::JOURNAL))? || files(other, header)? != list {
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

fn backup(root: &Path, header: &Header, version: &str) -> io::Result<()> {
    let list = files(root, header)?;
    let mut target = root.join(format!("backup-v{version}"));
    let mut suffix = 0u32;
    loop {
        let info = match fs::symlink_metadata(&target) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            result => result?,
        };
        // Never follow, modify or delete existing backup entries.
        if info.is_dir() && identical(root, &target, header, &list).unwrap_or(false) {
            return Ok(());
        }
        suffix += 1;
        target = root.join(format!("backup-v{version}-{suffix}"));
    }

    let stage = root.join(format!(".backup-{}.part", checkpoint::number()));
    let builder = &mut fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(builder, 0o700);
    builder.create(&stage)?;
    let publish = || -> io::Result<()> {
        for table in list.iter().filter(|name| name.ends_with("blocks.json")) {
            fs::create_dir_all(stage.join(table).with_file_name("land"))?;
        }
        for name in list {
            let mut from = fs::File::open(root.join(&name))?;
            let mut to = fs::File::create_new(stage.join(&name))?;
            let source = from.metadata()?;
            if io::copy(&mut from, &mut to)? != source.len() {
                return Err(io::Error::other("Incomplete backup file."));
            }
            to.set_permissions(source.permissions())?;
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
