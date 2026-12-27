//! Keep the title and save browser light even for well-travelled worlds.

use super::{Game, Mode, PathBuf, Screen, save};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Default)]
pub(super) struct WorldIndex {
    pub rows: Vec<(String, String)>,
    pub folders: Vec<PathBuf>,
}

impl WorldIndex {
    fn scan(root: &Path) -> Self {
        let (folders, rows) = save::summaries(root).into_iter().map(|(dir, h)| {
            let mode = if h.mode() == Mode::Shape { "Shape" } else { "Wander" };
            let day = (h.days.floor() as i64).saturating_add(1);
            let about = format!("{mode}  /  {}  /  Day {day}  /  Seed {}", h.dimension.name(), h.seed as i64);
            (dir, (h.name, about))
        }).unzip();
        Self { folders, rows }
    }
}

impl Game {
    pub(super) fn refresh(&mut self) {
        self.list = WorldIndex::scan(&self.worlds_dir());
        if self.archive.is_some() {
            self.archive = Some(WorldIndex::scan(&self.root.join("archive")));
        }
        self.doomed = None;
    }

    pub(super) fn browse(&mut self, archived: bool) {
        self.archive = archived.then(WorldIndex::default);
        self.refresh();
        self.scroll = 0.0;
        self.screen = Screen::Worlds;
    }

    pub(super) fn change_world(&mut self, index: usize, remove: bool) {
        let archived = self.archive.is_some();
        let list = self.archive.as_ref().unwrap_or(&self.list);
        let Some(dir) = list.folders.get(index) else { return };
        if let Err(e) = transfer(&self.root, dir, archived, remove) {
            self.report(format!("Could not update this world. {e}"));
        }
        self.refresh();
    }
}

/// A normal removal is a rename. Only the separate archive view offers
/// permanent deletion. Never merge two directories or follow a replaced link.
fn transfer(root: &Path, dir: &Path, archived: bool, remove: bool) -> io::Result<()> {
    let (from, to) = if archived { ("archive", "worlds") } else { ("worlds", "archive") };
    let src = root.join(from);
    let dst = root.join(to);
    if dir.parent() != Some(src.as_path()) || !fs::symlink_metadata(&src)?.is_dir() || !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::other("The world folder has changed."));
    }
    let _guard = save::WorldLock::acquire(dir)?;
    let file = dir.join("world.json");
    if !fs::symlink_metadata(file)?.is_file() {
        return Err(io::Error::other("The save file has changed."));
    }
    if archived && remove {
        // Validate that this is still a complete save before erasing a folder.
        save::Vault::header(dir)?;
        return fs::remove_dir_all(dir);
    }
    fs::create_dir_all(&dst)?;
    if !fs::symlink_metadata(&dst)?.is_dir() {
        return Err(io::Error::other("The destination folder has changed."));
    }
    let target = dst.join(dir.file_name().ok_or_else(|| io::Error::other("Missing world folder"))?);
    match fs::symlink_metadata(&target) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::rename(dir, target),
        Err(e) => Err(e),
        Ok(_) => Err(io::Error::new(io::ErrorKind::AlreadyExists, "A world with this folder name already exists.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::{session::Session, settings::Settings};

    #[test]
    fn archive_survives_relaunch_and_refuses_to_replace_other_worlds() {
        let root = std::env::temp_dir().join(format!("fellspar-archive-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = root.join("worlds/first");
        let archive = root.join("archive/first");
        let s = Session::create(&dir, "First", 2026, Mode::Wander, &Settings::default()).unwrap();
        assert!(transfer(&root, &dir, false, true).is_err());
        assert!(dir.is_dir() && !archive.exists());
        drop(s);
        let header = fs::read(dir.join("world.json")).unwrap();
        let other = dir.join("realms/aether");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("sample"), "intact").unwrap();
        let index = WorldIndex::scan(&root.join("worlds"));
        assert_eq!(index.rows[0].0, "First");
        assert!(index.rows[0].1.contains("Wander  /  Surface"));
        transfer(&root, &dir, false, true).unwrap();
        assert!(WorldIndex::scan(&root.join("worlds")).rows.is_empty());
        assert_eq!(WorldIndex::scan(&root.join("archive")).folders, vec![archive.clone()]);
        fs::create_dir(&dir).unwrap();
        assert!(transfer(&root, &archive, true, false).is_err());
        assert!(dir.is_dir());
        fs::remove_dir(&dir).unwrap();
        transfer(&root, &archive, true, false).unwrap();
        assert_eq!(fs::read(dir.join("world.json")).unwrap(), header);
        assert_eq!(fs::read_to_string(other.join("sample")).unwrap(), "intact");
        assert!(transfer(&root, &dir, true, true).is_err());
        transfer(&root, &dir, false, true).unwrap();
        transfer(&root, &archive, true, true).unwrap();
        assert!(!archive.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
