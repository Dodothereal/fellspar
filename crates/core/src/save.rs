//! Worlds on disk.
//!
//! Terrain can always be generated again, so only sections a player has changed
//! are written. Blocks are stored by name, which keeps old worlds valid when
//! the block list grows.

use crate::block::{State, id_of, meta_of, reg, with_meta};
use crate::chunk::*;
use crate::item::{Stack, item, item_by_key};
use crate::player::Player;
use crate::sim::{Realm, Sim};
use crate::worldgen::Dimension;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAGIC: &[u8; 4] = b"FSP1";
/// Columns per region side.
const REGION: i32 = 16;

// An older writer would discard new realm state, creatures and inventory.
// Change a tag parsed by both the header and the recovery journal so that
// it also refuses to replay a half-published dictionary upgrade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Generation {
    V2(u64),
    V3 { v3: u64 },
    V4 { v4: u64 },
}

impl Default for Generation {
    fn default() -> Self { Self::V2(0) } // No checkpoint in 0.1.
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Header {
    #[serde(default)]
    checkpoint: Generation,
    pub name: String,
    pub seed: u64,
    // Flat so version-one saves still read as the Surface.
    #[serde(flatten)]
    pub realm: Realm,
    #[serde(default)]
    away: Vec<Realm>,
    pub player: Player,
    /// Item names by id at the time of saving.
    items: Vec<(u16, String)>,
    /// Seconds since 1970, for sorting the world list.
    // Older world browsers skip checkpoint, but require a known play time.
    #[serde(rename = "last_played", alias = "played_at", alias = "played")]
    pub played: u64,
}

struct Checkpoint {
    columns: Vec<(Arc<Column>, u32)>,
    header: Header,
}

// Keep the exact original files until the first checkpoint. A crossing
// may prepare an unvisited dimension before saving the departing one.
struct DictionaryUpgrade {
    original: Option<Vec<u8>>,
    expanded: Vec<u8>,
}

#[must_use]
pub struct SaveTask(Option<std::thread::JoinHandle<io::Result<()>>>);

impl SaveTask {
    pub fn finished(&self) -> bool {
        self.0.as_ref().is_none_or(|t| t.is_finished())
    }

    pub fn finish(mut self) -> io::Result<()> {
        self.0.take().unwrap().join().map_err(|_| io::Error::other("save worker stopped"))?
    }
}

impl Drop for SaveTask {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() { let _ = t.join(); }
    }
}

mod checkpoint;
mod upgrade;
mod land;
pub use checkpoint::WorldLock;

/// Access to one world's folder. Shared with the workers that load land.
pub struct Vault {
    /// The player and all dimension metadata share one atomic world header.
    root: PathBuf,
    dimension: Dimension,
    /// Region files and their block-name dictionary belong to one dimension.
    dir: PathBuf,
    /// Block ids as stored on disk, mapped to today's ids.
    from_disk: Vec<u16>,
    /// Append-only dictionary. A reordered registry never invalidates old regions.
    to_disk: Vec<u16>,
    land: land::Land,
    /// Also defer changes to destinations opened before the first save.
    upgrading: bool,
    /// Serialize saves and retain any pending expansion until publication succeeds.
    saving: Mutex<Option<DictionaryUpgrade>>,
}

fn region_of(p: ColPos) -> (i32, i32) {
    (p.x.div_euclid(REGION), p.z.div_euclid(REGION))
}

fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m)
}

/// Don't widen a private file's permissions when replacing it. A leftover
/// .part may be linked to a real save, so never truncate it in place.
fn create_part(path: &Path) -> io::Result<fs::File> {
    let tmp = path.with_extension("part");
    let mut options = fs::File::options();
    options.write(true).create_new(true);
    if let Some(_prior) = checkpoint::regular_file(path)? {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            options.mode(_prior.permissions().mode() & 0o777);
        }
    }
    match options.open(&tmp) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && fs::symlink_metadata(&tmp)?.is_file() => {
            fs::remove_file(&tmp)?;
            options.open(tmp)
        }
        result => result,
    }
}

/// Write through a temporary file so a crash never leaves half a save.
pub fn write_safely(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("part");
    create_part(path)?.write_all(data)?;
    fs::rename(&tmp, path)
}

/// Pack a section: distinct states, then runs of indices, then LZ4.
fn pack(b: &Blocks, ids: &[u16]) -> Vec<u8> {
    let encode = |s: State| {
        let id = id_of(s);
        with_meta(ids.get(id as usize).copied().unwrap_or(id), meta_of(s))
    };
    if let Blocks::Uniform(s) = b {
        let [lo, hi] = encode(*s).to_le_bytes();
        let [a, b] = (CS3 as u16).to_le_bytes();
        return lz4_flex::compress_prepend_size(&[1, 0, lo, hi, 0, 0, a, b]);
    }
    // Long solid runs are frequent. Look up a palette entry just once per
    // run and write two words directly, with no intermediate byte vectors.
    let mut table = Vec::with_capacity(32);
    let mut lookup = FxHashMap::default();
    let mut runs = Vec::with_capacity(256);
    let mut start = 0;
    while start < CS3 {
        let state = b.get(start);
        let mut end = start + 1;
        while end < CS3 && b.get(end) == state { end += 1; }
        let k = *lookup.entry(state).or_insert_with(|| {
            table.push(encode(state));
            (table.len() - 1) as u16
        });
        runs.push((k, (end - start) as u16));
        start = end;
    }
    let mut raw = Vec::with_capacity(2 + table.len() * 2 + runs.len() * 4);
    raw.extend((table.len() as u16).to_le_bytes());
    for state in table { raw.extend(state.to_le_bytes()); }
    for (k, len) in runs {
        raw.extend(k.to_le_bytes());
        raw.extend(len.to_le_bytes());
    }
    lz4_flex::compress_prepend_size(&raw)
}

// At most one palette word and one run per cell, plus the palette length.
const MAX_RAW: usize = 2 + CS3 * 6;
const MAX_PACKED: usize = 4 + lz4_flex::block::get_maximum_output_size(MAX_RAW);

struct Section<'a> {
    palette: &'a [[u8; 2]],
    runs: &'a [[u8; 4]],
}

/// Check the compressed payload and run boundaries without expanding whole
/// sections. Flush can reuse one scratch buffer across an entire region.
fn section<'a>(data: &[u8], raw: &'a mut Vec<u8>) -> io::Result<Section<'a>> {
    let (size, data) = data.split_first_chunk::<4>().ok_or_else(|| bad("short section"))?;
    let size = u32::from_le_bytes(*size) as usize;
    if !(8..=MAX_RAW).contains(&size) { return Err(bad("invalid section size")); }
    raw.resize(size, 0);
    let len = lz4_flex::block::decompress_into(data, raw).map_err(|_| bad("corrupt section"))?;
    if len != size { return Err(bad("incorrect section size")); }
    let n = u16::from_le_bytes([raw[0], raw[1]]) as usize;
    if n == 0 || n > CS3 || 2 + n * 2 > len { return Err(bad("invalid palette size")); }
    let (table, runs) = raw[2..].split_at(n * 2);
    let (runs, rest) = runs.as_chunks::<4>();
    if !rest.is_empty() { return Err(bad("truncated section")); }
    let mut remaining = CS3;
    for &[a, b, c, d] in runs {
        let k = u16::from_le_bytes([a, b]) as usize;
        let count = u16::from_le_bytes([c, d]) as usize;
        if k >= n { return Err(bad("bad block index")); }
        if count == 0 || count > remaining { return Err(bad("invalid section run")); }
        remaining -= count;
    }
    if remaining != 0 { return Err(bad("section is incomplete")); }
    Ok(Section { palette: table.as_chunks::<2>().0, runs })
}

fn unpack(data: &[u8], ids: &[u16]) -> io::Result<Blocks> {
    let mut raw = Vec::new();
    let Section { palette, runs } = section(data, &mut raw)?;
    let decode = |&bytes: &[u8; 2]| {
        let s = u16::from_le_bytes(bytes);
        let id = ids.get(id_of(s) as usize).copied().unwrap_or(0);
        if id == 0 { 0 } else { with_meta(id, meta_of(s)) }
    };
    if palette.len() == 1 { return Ok(Blocks::Uniform(decode(&palette[0]))); }
    let table: Vec<_> = palette.iter().map(decode).collect();
    let mut out = Vec::with_capacity(CS3);
    for &[a, b, c, d] in runs {
        let k = u16::from_le_bytes([a, b]) as usize;
        out.resize(out.len() + u16::from_le_bytes([c, d]) as usize, table[k]);
    }
    Ok(Blocks::from_states(&out))
}

impl Vault {
    /// Open or create a world folder.
    pub fn open(dir: &Path) -> io::Result<Vault> {
        Self::in_dimension(dir, Dimension::Surface)
    }

    pub fn other(&self, dimension: Dimension) -> io::Result<Vault> {
        Self::load_dimension(&self.root, dimension, self.upgrading)
    }

    /// Lower-level entry point for callers that already own the world.
    /// Use open_world to acquire the lock and recover interrupted saves.
    pub fn in_dimension(root: &Path, dimension: Dimension) -> io::Result<Vault> {
        if checkpoint::regular(&root.join(checkpoint::JOURNAL))? {
            return Err(bad("Recover the interrupted checkpoint with Vault::open_world first."));
        }
        let upgrading = checkpoint::regular(&root.join("world.json"))?
            && Self::header(root)?.prepare_upgrade(root)?;
        Self::load_dimension(root, dimension, upgrading)
    }

    fn load_dimension(root: &Path, dimension: Dimension, upgrading: bool) -> io::Result<Vault> {
        let dir = checkpoint::directory(root, dimension);
        let land = checkpoint::land_directory(root, dimension, true)?;
        let table = dir.join("blocks.json");
        let original = checkpoint::regular(&table)?.then(|| fs::read(&table)).transpose()?;
        let mut keys: Vec<String> = original.as_deref().map(serde_json::from_slice).transpose()?.unwrap_or_default();
        // Never guess historical numeric IDs from today's registry. An
        // unrelated fresh dictionary can silently turn every saved block
        // into a different material, even in a healthy region.
        if keys.is_empty() {
            for entry in fs::read_dir(land)? {
                if matches!(entry?.path().extension().and_then(|e| e.to_str()), Some("fsr" | "previous" | "damaged")) {
                    return Err(bad(&format!("Restore {} before opening this world.", table.strip_prefix(root).unwrap().display())));
                }
            }
        }
        let old_len = keys.len();
        let mut to_disk = Vec::with_capacity(reg().defs.len());
        for def in &reg().defs {
            let at = keys.iter().position(|k| k == &def.key).unwrap_or_else(|| {
                keys.push(def.key.clone());
                keys.len() - 1
            });
            to_disk.push(at as u16);
        }
        if keys.len() > crate::block::MAX_BLOCKS {
            return Err(bad("block dictionary is full"));
        }
        // An older header triggers a byte-for-byte backup check on each open.
        // Commit new names with the first checkpoint so closing early is a no-op.
        let mut upgrade = None;
        if keys.len() != old_len {
            let expanded = serde_json::to_vec(&keys)?;
            if upgrading {
                upgrade = Some(DictionaryUpgrade { original, expanded });
            } else {
                write_safely(&table, &expanded)?;
            }
        }
        let from_disk = keys.iter().map(|k| reg().by_key(k).unwrap_or(0)).collect();
        Ok(Vault {
            root: root.to_path_buf(), dimension, dir, from_disk, to_disk,
            land: land::Land::default(), upgrading, saving: Mutex::new(upgrade),
        })
    }

    /// One checkpoint captures the player, dormant dimensions and exactly
    /// the versions of terrain that were live at the same tick. The block
    /// arrays are immutable Arcs until the next edit, so taking the snapshot
    /// never copies full columns or reads the filesystem.
    fn snapshot(&self, name: &str, seed: u64, sim: &Sim) -> io::Result<Checkpoint> {
        if sim.dimension() != self.dimension {
            return Err(bad("attempted to write land to another dimension"));
        }
        let columns = sim.world.columns.values().filter(|l| l.unsaved)
            .map(|l| (l.col.clone(), l.edited)).collect();
        let mut used: Vec<u16> = Vec::new();
        let mut note = |s: &Stack| {
            if !s.is_empty() && !used.contains(&s.id) {
                used.push(s.id);
            }
        };
        sim.player.pack.slots.iter().chain(sim.player.gear.iter()).for_each(&mut note);
        let realm = Realm::snapshot(sim, false);
        realm.stacks().chain(sim.away.iter().flat_map(Realm::stacks)).for_each(&mut note);
        let played = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let h = Header {
            checkpoint: Generation::V4 { v4: checkpoint::number() },
            name: name.into(),
            seed,
            realm,
            away: sim.away.clone(),
            player: sim.player.clone(),
            items: used.iter().map(|&i| (i, item(i).key.clone())).collect(),
            played,
        };
        Ok(Checkpoint { columns, header: h })
    }

    fn commit(&self, checkpoint: Checkpoint) -> io::Result<()> {
        let mut upgrade = self.saving.lock().unwrap();
        checkpoint::recover(&self.root)?;
        for (col, mask) in checkpoint.columns {
            self.store(&col, mask);
        }
        self.flush(&checkpoint.header, upgrade.as_ref())?;
        *upgrade = None;
        Ok(())
    }

    pub fn save(&self, name: &str, seed: u64, sim: &mut Sim) -> io::Result<()> {
        let checkpoint = self.snapshot(name, seed, sim)?;
        self.commit(checkpoint)?;
        for col in sim.world.columns.values_mut() { col.unsaved = false; }
        Ok(())
    }

    /// The session owns this task. Join before another store to this vault
    /// or unloading edited columns. This orders an older snapshot before a
    /// later explicit save, even if the worker has not been scheduled yet.
    pub fn autosave(self: &Arc<Self>, name: &str, seed: u64, sim: &mut Sim) -> io::Result<SaveTask> {
        let checkpoint = self.snapshot(name, seed, sim)?;
        let vault = self.clone();
        let writer = std::thread::Builder::new().name("autosave".into()).spawn(move || vault.commit(checkpoint))?;
        // Now that the task owns these revisions, later edits will set the
        // flag again. A failed spawn leaves every flag intact.
        for col in sim.world.columns.values_mut() { col.unsaved = false; }
        Ok(SaveTask(Some(writer)))
    }

    pub fn header(dir: &Path) -> io::Result<Header> {
        let path = dir.join("world.json");
        if !checkpoint::regular(&path)? {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Missing world.json"));
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }

    /// Bring a saved world back to life.
    pub fn restore(h: Header) -> Sim {
        let mut names: FxHashMap<u16, u16> = FxHashMap::default();
        for (i, key) in &h.items {
            names.insert(*i, item_by_key(key).unwrap_or(0));
        }
        let fix = |s: &mut Stack| {
            let i = names.get(&s.id).copied().unwrap_or(0);
            *s = if i == 0 || s.is_empty() { Stack::EMPTY } else { Stack { id: i, ..*s } };
        };
        let mut player = h.player;
        player.pack.slots.iter_mut().chain(player.gear.iter_mut()).for_each(fix);
        let respawning = player.health <= 0.0;
        player.wake();
        let mut realm = h.realm;
        realm.remap(fix);
        let mut sim = realm.resume(h.seed, player);
        // Closing the window on the death screen performs the same safe
        // arrival check on reload as choosing to respawn in the menu.
        sim.check_landing |= respawning;
        for mut away in h.away {
            if !sim.visited(away.dimension) {
                away.remap(fix);
                sim.away.push(away);
            }
        }
        sim
    }
}

/// Fix the derived data of a column after its sections were replaced.
fn repair(col: &mut Column, mask: u32) {
    let mut sky = [0i16; CS2];
    for z in 0..CS {
        for x in 0..CS {
            sky[z * CS + x] = col.scan_sky(x, z);
        }
    }
    col.sky = Arc::new(sky);
    if let Some(shade) = &mut col.shade {
        let s = Arc::make_mut(shade);
        for (i, range) in s.iter_mut().enumerate() {
            let [lo, hi] = *range;
            if lo < hi {
                let (x, z) = (i % CS, i / CS);
                let mut y = hi as i32 - 1;
                while y > Y_MIN && reg().absorb[id_of(blocks_at(&col.blocks, x, y, z)) as usize] == 0 {
                    y -= 1;
                }
                range[0] = (y + 1) as i16;
            }
        }
    }
    // Lights placed by players are not in the generator's list.
    let mut glow = (*col.glow).clone();
    glow.retain(|&i| (mask >> (i >> 15)) & 1 == 0);
    for s in (0..SY).filter(|s| mask >> s & 1 != 0) {
        for i in 0..CS3 {
            if reg().emitted(col.blocks[s].get(i)) != 0 {
                glow.push(i as u32 & 1023 | ((s * CS + (i >> 10)) as u32) << 10);
            }
        }
    }
    col.glow = Arc::new(glow);
    // Saved edits may have opened the ground; find the lowest gap they left.
    let r = reg();
    'down: for s in 0..SY {
        let base = Y_MIN + (s * CS) as i32;
        if base >= col.wall as i32 {
            break;
        }
        if mask >> s & 1 == 0 {
            continue;
        }
        for i in 0..CS3 {
            let y = base + (i >> 10) as i32;
            if y >= col.wall as i32 {
                break 'down;
            }
            if !r.opaque(col.blocks[s].get(i)) {
                col.wall = y as i16;
                break 'down;
            }
        }
    }
}

fn blocks_at(b: &[Arc<Blocks>; SY], x: usize, y: i32, z: usize) -> State {
    section_of(y).map_or(0, |s| b[s].get(vi(x, (y & 31) as usize, z)))
}

/// The title screen needs only this projection of world.json. Skipping
/// column timers, residents and the inactive dimensions avoids allocating
/// their simulation state before the player actually opens a world.
#[derive(Deserialize)]
pub struct Summary {
    pub name: String,
    pub seed: u64,
    #[serde(default)]
    pub dimension: Dimension,
    pub days: f64,
    player: PlayerSummary,
    #[serde(rename = "last_played", alias = "played_at", alias = "played")]
    played: u64,
}

#[derive(Deserialize)]
struct PlayerSummary {
    mode: crate::player::Mode,
}

impl Summary {
    pub fn mode(&self) -> crate::player::Mode { self.player.mode }
}

/// List saved worlds, most recent first. Ignore links and partial folders.
pub fn summaries(root: &Path) -> Vec<(PathBuf, Summary)> {
    let mut v: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().filter_map(|e| {
        if !e.file_type().ok()?.is_dir() { return None; }
        let path = e.path().join("world.json");
        let file = fs::symlink_metadata(&path).ok()?;
        if !file.is_file() { return None; }
        let info: Summary = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        Some((e.path(), info, file.modified().ok()))
    }).collect();
    // Two quick saves can have the same second in the original file format.
    v.sort_unstable_by_key(|(_, h, stamp)| std::cmp::Reverse((h.played, *stamp)));
    v.into_iter().map(|(path, summary, _)| (path, summary)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::id;
    use crate::item::it;
    use crate::sim::Machine;
    use crate::world::World;
    use crate::player::Mode;
    use crate::worldgen::column::generate;
    use glam::DVec3;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fellspar-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn sections_survive_packing() {
        let mut b = Blocks::Uniform(id::FELLSTONE);
        let known = reg().defs.len() - 1;
        for i in 0..900 {
            b.set(i * 37 % CS3, with_meta((1 + i % known) as u16, (i % 13) as u16));
        }
        let ids: Vec<u16> = (0..reg().defs.len() as u16).collect();
        let back = unpack(&pack(&b, &[]), &ids).unwrap();
        for i in 0..CS3 {
            let (a, c) = (b.get(i), back.get(i));
            assert_eq!(a, c, "cell {i}: id {} meta {} came back as id {} meta {}; {} blocks registered", id_of(a), meta_of(a), id_of(c), meta_of(c), reg().defs.len());
        }
        // A block this version does not know loads as air, not as something else.
        let mut odd = Blocks::Uniform(id::FELLSTONE);
        odd.set(3, 1000);
        assert_eq!(unpack(&pack(&odd, &[]), &ids).unwrap().get(3), id::AIR);
        // Damage must be reported, never trusted.
        let good = pack(&b, &[]);
        for cut in [0, 3, 10, good.len() / 2] {
            assert!(unpack(&good[..cut], &ids).is_err());
        }
    }

    #[test]
    fn a_world_comes_back_as_it_was_left() {
        let dir = temp("round");
        let v = Vault::open(&dir).unwrap();
        let mut sim = Sim::new(World::new(77), Player::new(DVec3::new(3.0, 90.0, 4.0), Mode::Wander));
        let pos = ColPos::new(-3, 5);
        let mut col = generate(&sim.world.generator, pos);
        let mut section = (*col.blocks[8]).clone();
        section.set(vi(4, 5, 6), id::LANTERN_ROSE);
        section.set(vi(9, 5, 6), with_meta(id::DOOR, 5));
        col.blocks[8] = Arc::new(section);
        sim.world.columns.insert(pos, crate::world::Loaded { col: Arc::new(col.clone()), light: None, rev: 1, edited: 1 << 8, unsaved: true, shown: 0 });
        sim.player.pack.add(Stack { id: it::IRON_PICK, n: 1, wear: 33 });
        sim.machines.insert((1, 2, 3), Machine::Coffer({ let mut i = crate::inventory::Inventory::with_size(30); i.add(Stack::new(it::FELLSPAR, 7)); i }));
        v.save("Test", 77, &mut sim).unwrap();

        let v = Vault::open(&dir).unwrap();
        let back = Vault::restore(Vault::header(&dir).unwrap());
        assert_eq!(back.player.pack, sim.player.pack);
        assert!(matches!(&back.machines[&(1, 2, 3)], Machine::Coffer(i) if i.count(it::FELLSPAR) == 7));
        let mut fresh = generate(&back.world.generator, pos);
        assert_eq!(v.apply(&mut fresh), 1 << 8);
        for i in 0..CS3 {
            assert_eq!(fresh.blocks[8].get(i), col.blocks[8].get(i));
        }
        assert!(fresh.glow.len() > generate(&back.world.generator, pos).glow.len());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn land_edited_and_then_left_behind_is_still_saved() {
        let dir = temp("left");
        let v = Vault::open(&dir).unwrap();
        let mut sim = Sim::new(World::new(5), Player::new(DVec3::ZERO, Mode::Shape));
        let mut col = generate(&sim.world.generator, ColPos::new(40, 2));
        Arc::make_mut(&mut col.blocks[9]).set(77, id::MARBLE);
        // The column has already unloaded, so only the vault knows about it.
        v.store(&col, 1 << 9);
        v.save("Test", 5, &mut sim).unwrap();
        let mut fresh = generate(&sim.world.generator, ColPos::new(40, 2));
        assert_eq!(Vault::open(&dir).unwrap().apply(&mut fresh), 1 << 9);
        assert_eq!(fresh.blocks[9].get(77), id::MARBLE);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn damaged_regions_are_set_aside() {
        let dir = temp("damage");
        let v = Vault::open(&dir).unwrap();
        fs::write(v.path((0, 0)), b"FSP1\x05\0\0\0garbage").unwrap();
        let g = crate::worldgen::Generator::new(1);
        let mut c = generate(&g, ColPos::new(1, 1));
        assert_eq!(v.apply(&mut c), 0);
        assert!(v.path((0, 0)).with_extension("damaged").exists());
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod travel_tests;
