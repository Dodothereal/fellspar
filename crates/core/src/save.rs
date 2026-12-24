//! Worlds on disk.
//!
//! Terrain can always be generated again, so only sections a player has changed
//! are written. Blocks are stored by name, which keeps old worlds valid when
//! the block list grows.

use crate::block::{State, id_of, meta_of, reg, with_meta};
use crate::chunk::*;
use crate::item::{Stack, item, item_by_key};
use crate::player::Player;
use crate::resonance::Pos;
use crate::sim::{Machine, Sim, Weather};
use crate::world::World;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAGIC: &[u8; 4] = b"FSP1";
/// Columns per region side.
const REGION: i32 = 16;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub seed: u64,
    pub days: f64,
    pub tick: u64,
    pub weather: Weather,
    pub player: Player,
    /// Item names by id at the time of saving.
    items: Vec<(u16, String)>,
    machines: Vec<(Pos, Machine)>,
    /// Seconds since 1970, for sorting the world list.
    pub played: u64,
}

/// Edited sections of one column, already packed.
#[derive(Clone, Default)]
struct Packed(Vec<(u8, Vec<u8>)>);

type Region = FxHashMap<(i32, i32), Packed>;

/// Access to one world's folder. Shared with the workers that load land.
pub struct Vault {
    dir: PathBuf,
    /// Block ids as stored on disk, mapped to today's ids.
    from_disk: Vec<u16>,
    regions: Mutex<FxHashMap<(i32, i32), Region>>,
    /// Regions changed in memory but not yet written.
    stale: Mutex<FxHashSet<(i32, i32)>>,
}

fn region_of(p: ColPos) -> (i32, i32) {
    (p.x.div_euclid(REGION), p.z.div_euclid(REGION))
}

fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m)
}

/// Write through a temporary file so a crash never leaves half a save.
fn write_safely(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("part");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)
}

/// Pack a section: distinct states, then runs of indices, then LZ4.
fn pack(b: &Blocks) -> Vec<u8> {
    let mut table: Vec<State> = Vec::new();
    let mut runs: Vec<(u16, u16)> = Vec::new();
    for i in 0..CS3 {
        let s = b.get(i);
        let k = table.iter().position(|&t| t == s).unwrap_or_else(|| {
            table.push(s);
            table.len() - 1
        }) as u16;
        match runs.last_mut() {
            Some(r) if r.0 == k && r.1 < u16::MAX => r.1 += 1,
            _ => runs.push((k, 1)),
        }
    }
    let mut raw = Vec::with_capacity(4 + table.len() * 2 + runs.len() * 4);
    raw.extend((table.len() as u16).to_le_bytes());
    raw.extend(table.iter().flat_map(|s| s.to_le_bytes()));
    raw.extend(runs.iter().flat_map(|r| [r.0.to_le_bytes(), r.1.to_le_bytes()].concat()));
    lz4_flex::compress_prepend_size(&raw)
}

fn unpack(data: &[u8], ids: &[u16]) -> io::Result<Blocks> {
    // The size is stored in front; refuse absurd values before allocating.
    let claimed = data.get(..4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| bad("short section"))?;
    if claimed as usize > CS3 * 8 + 64 {
        return Err(bad("oversized section"));
    }
    let raw = lz4_flex::decompress_size_prepended(data).map_err(|_| bad("corrupt section"))?;
    let word = |i: usize| raw.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or_else(|| bad("truncated section"));
    let n = word(0)? as usize;
    let mut table = Vec::with_capacity(n);
    for i in 0..n {
        let s = word(2 + i * 2)?;
        let id = ids.get(id_of(s) as usize).copied().unwrap_or(0);
        table.push(if id == 0 { 0 } else { with_meta(id, meta_of(s)) });
    }
    let mut out = Vec::with_capacity(CS3);
    let mut at = 2 + n * 2;
    while at < raw.len() {
        let (k, len) = (word(at)? as usize, word(at + 2)? as usize);
        let s = *table.get(k).ok_or_else(|| bad("bad block index"))?;
        if out.len() + len > CS3 {
            return Err(bad("section overflows"));
        }
        out.resize(out.len() + len, s);
        at += 4;
    }
    if out.len() != CS3 {
        return Err(bad("section is incomplete"));
    }
    Ok(Blocks::from_states(&out))
}

impl Vault {
    /// Open or create a world folder.
    pub fn open(dir: &Path) -> io::Result<Vault> {
        fs::create_dir_all(dir.join("land"))?;
        let table = dir.join("blocks.json");
        let from_disk = match fs::read(&table) {
            Ok(b) => {
                let keys: Vec<String> = serde_json::from_slice(&b)?;
                keys.iter().map(|k| reg().by_key(k).unwrap_or(0)).collect()
            }
            Err(_) => (0..reg().defs.len() as u16).collect(),
        };
        Ok(Vault { dir: dir.to_path_buf(), from_disk, regions: Mutex::new(FxHashMap::default()), stale: Mutex::default() })
    }

    fn path(&self, r: (i32, i32)) -> PathBuf {
        self.dir.join("land").join(format!("{}_{}.fsr", r.0, r.1))
    }

    fn read_region(&self, r: (i32, i32)) -> Region {
        let Ok(data) = fs::read(self.path(r)) else { return Region::default() };
        self.parse_region(&data).unwrap_or_else(|e| {
            // Keep the damaged file for rescue and carry on with fresh land.
            eprintln!("region {r:?} is damaged ({e}); set aside");
            let _ = fs::rename(self.path(r), self.path(r).with_extension("damaged"));
            Region::default()
        })
    }

    fn parse_region(&self, d: &[u8]) -> io::Result<Region> {
        if d.get(..4) != Some(MAGIC) {
            return Err(bad("not a region file"));
        }
        let mut at = 4;
        let mut take = |n: usize| {
            let s = d.get(at..at + n).ok_or_else(|| bad("truncated region"));
            at += n;
            s
        };
        let int = |b: &[u8]| i32::from_le_bytes(b.try_into().unwrap());
        let count = int(take(4)?);
        let mut out = Region::default();
        for _ in 0..count {
            let (x, z, n) = (int(take(4)?), int(take(4)?), take(1)?[0]);
            let mut p = Packed::default();
            for _ in 0..n {
                let s = take(1)?[0];
                let len = int(take(4)?) as usize;
                p.0.push((s, take(len)?.to_vec()));
            }
            out.insert((x, z), p);
        }
        Ok(out)
    }

    /// Lay saved edits over a freshly generated column. Returns the edited
    /// sections as a bit mask.
    pub fn apply(&self, col: &mut Column) -> u32 {
        let r = region_of(col.pos);
        let packed = {
            let mut m = self.regions.lock().unwrap();
            let region = m.entry(r).or_insert_with(|| self.read_region(r));
            region.get(&(col.pos.x, col.pos.z)).cloned()
        };
        let Some(packed) = packed else { return 0 };
        let mut mask = 0;
        for (s, data) in packed.0 {
            if s as usize >= SY {
                continue;
            }
            match unpack(&data, &self.from_disk) {
                Ok(b) => {
                    col.blocks[s as usize] = Arc::new(b);
                    mask |= 1 << s;
                }
                Err(e) => eprintln!("section {s} of {:?} skipped: {e}", col.pos),
            }
        }
        if mask != 0 {
            repair(col, mask);
        }
        mask
    }

    /// Every column with saved edits, read from disk.
    pub fn edited_columns(&self) -> Vec<ColPos> {
        let mut out = Vec::new();
        for e in fs::read_dir(self.dir.join("land")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(r) = name.strip_suffix(".fsr").and_then(|n| n.split_once('_')).and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?))) else { continue };
            let mut m = self.regions.lock().unwrap();
            out.extend(m.entry(r).or_insert_with(|| self.read_region(r)).keys().map(|&(x, z)| ColPos::new(x, z)));
        }
        out
    }

    /// Remember a column's edits. They reach the disk on the next [`flush`](Self::flush).
    pub fn store(&self, col: &Column, edited: u32) {
        let packed = Packed((0..SY).filter(|s| edited >> s & 1 != 0).map(|s| (s as u8, pack(&col.blocks[s]))).collect());
        let r = region_of(col.pos);
        let mut m = self.regions.lock().unwrap();
        m.entry(r).or_insert_with(|| self.read_region(r)).insert((col.pos.x, col.pos.z), packed);
        self.stale.lock().unwrap().insert(r);
    }

    /// Write the given regions.
    fn flush(&self, which: impl Iterator<Item = (i32, i32)>) -> io::Result<()> {
        let m = self.regions.lock().unwrap();
        for r in which {
            let Some(region) = m.get(&r) else { continue };
            let mut out = MAGIC.to_vec();
            out.extend((region.len() as i32).to_le_bytes());
            for (&(x, z), p) in region {
                out.extend(x.to_le_bytes());
                out.extend(z.to_le_bytes());
                out.push(p.0.len() as u8);
                for (s, d) in &p.0 {
                    out.push(*s);
                    out.extend((d.len() as i32).to_le_bytes());
                    out.extend(d);
                }
            }
            write_safely(&self.path(r), &out)?;
        }
        Ok(())
    }

    /// Save everything that changed.
    pub fn save(&self, name: &str, seed: u64, sim: &mut Sim) -> io::Result<()> {
        // Block names first: region files are meaningless without them.
        if self.from_disk.iter().enumerate().any(|(i, &d)| i as u16 != d) || self.from_disk.len() != reg().defs.len() || !self.dir.join("blocks.json").exists() {
            self.migrate()?;
        }
        for l in sim.world.columns.values_mut() {
            if l.unsaved {
                self.store(&l.col, l.edited);
                l.unsaved = false;
            }
        }
        let stale: Vec<_> = self.stale.lock().unwrap().iter().copied().collect();
        self.flush(stale.iter().copied())?;
        // Only forget them once they are safely on disk.
        let mut left = self.stale.lock().unwrap();
        for r in &stale {
            left.remove(r);
        }
        drop(left);
        let mut used: Vec<u16> = Vec::new();
        let mut note = |s: &Stack| {
            if !s.is_empty() && !used.contains(&s.id) {
                used.push(s.id);
            }
        };
        sim.player.pack.slots.iter().chain(sim.player.gear.iter()).for_each(&mut note);
        for m in sim.machines.values() {
            if let Machine::Coffer(i) | Machine::Kiln { slots: i, .. } = m {
                i.slots.iter().for_each(&mut note);
            }
        }
        let played = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let h = Header {
            name: name.into(),
            seed,
            days: sim.days,
            tick: sim.tick,
            weather: sim.weather,
            player: sim.player.clone(),
            items: used.iter().map(|&i| (i, item(i).key.clone())).collect(),
            machines: sim.machines.iter().map(|(p, m)| (*p, m.clone())).collect(),
            played,
        };
        write_safely(&self.dir.join("world.json"), &serde_json::to_vec(&h)?)
    }

    /// Rewrite old region files with today's block ids.
    fn migrate(&self) -> io::Result<()> {
        let same = self.from_disk.iter().enumerate().all(|(i, &d)| i as u16 == d);
        if !same {
            let mut list = Vec::new();
            for e in fs::read_dir(self.dir.join("land"))? {
                let name = e?.file_name().to_string_lossy().into_owned();
                if let Some((x, z)) = name.strip_suffix(".fsr").and_then(|n| n.split_once('_')).and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?))) {
                    list.push((x, z));
                }
            }
            let mut m = self.regions.lock().unwrap();
            for &r in &list {
                let region = m.entry(r).or_insert_with(|| self.read_region(r));
                for p in region.values_mut() {
                    for (_, d) in &mut p.0 {
                        if let Ok(b) = unpack(d, &self.from_disk) {
                            *d = pack(&b);
                        }
                    }
                }
            }
            drop(m);
            self.flush(list.into_iter())?;
        }
        let keys: Vec<&str> = reg().defs.iter().map(|d| d.key.as_str()).collect();
        write_safely(&self.dir.join("blocks.json"), &serde_json::to_vec(&keys)?)
    }

    pub fn header(dir: &Path) -> io::Result<Header> {
        Ok(serde_json::from_slice(&fs::read(dir.join("world.json"))?)?)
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
        player.wake();
        let mut sim = Sim::new(World::new(h.seed), player);
        sim.days = h.days;
        sim.tick = h.tick;
        sim.weather = h.weather;
        for (p, mut m) in h.machines {
            if let Machine::Coffer(i) | Machine::Kiln { slots: i, .. } = &mut m {
                i.slots.iter_mut().for_each(fix);
            }
            sim.machines.insert(p, m);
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
        for i in 0..CS2 {
            let [lo, hi] = s[i];
            if lo < hi {
                let (x, z) = (i % CS, i / CS);
                let mut y = hi as i32 - 1;
                while y > Y_MIN && reg().absorb[id_of(blocks_at(&col.blocks, x, y, z)) as usize] == 0 {
                    y -= 1;
                }
                s[i][0] = (y + 1) as i16;
            }
        }
    }
    // Lights placed by players are not in the generator's list.
    let mut glow = (*col.glow).clone();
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

/// List saved worlds, most recent first.
pub fn list(root: &Path) -> Vec<(PathBuf, Header)> {
    let mut v: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().filter_map(|e| Some((e.path(), Vault::header(&e.path()).ok()?))).collect();
    v.sort_by_key(|(_, h)| std::cmp::Reverse(h.played));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::id;
    use crate::item::it;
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
        let back = unpack(&pack(&b), &ids).unwrap();
        for i in 0..CS3 {
            let (a, c) = (b.get(i), back.get(i));
            assert_eq!(a, c, "cell {i}: id {} meta {} came back as id {} meta {}; {} blocks registered", id_of(a), meta_of(a), id_of(c), meta_of(c), reg().defs.len());
        }
        // A block this version does not know loads as air, not as something else.
        let mut odd = Blocks::Uniform(id::FELLSTONE);
        odd.set(3, 1000);
        assert_eq!(unpack(&pack(&odd), &ids).unwrap().get(3), id::AIR);
        // Damage must be reported, never trusted.
        let good = pack(&b);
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
