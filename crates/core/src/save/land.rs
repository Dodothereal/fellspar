//! Region cache and FSP1 I/O. Only a genuinely absent file is fresh land.

use super::*;
use rustc_hash::FxHashSet;
use std::time::SystemTime;

type Key = (i32, i32);
pub(super) type Region = FxHashMap<Key, Packed>;

/// Edited sections of one column. Copies share the compressed bytes.
#[derive(Clone, Default)]
pub(super) struct Packed(Vec<(u8, Arc<[u8]>)>);

impl Packed {
    fn mask(&self) -> u32 {
        self.0.iter().fold(0, |mask, (s, _)| mask | (1 << s))
    }

    fn overlay(&mut self, newer: Packed) {
        let mask = newer.mask();
        self.0.retain(|(s, _)| mask & (1 << s) == 0);
        self.0.extend(newer.0);
    }
}

#[derive(Default)]
pub(super) struct Land {
    // Drop this lock *before* opening a file or waiting on a busy region.
    regions: Mutex<FxHashMap<Key, Arc<Mutex<Slot>>>>,
    stale: Mutex<FxHashSet<Key>>,
}

#[derive(Default)]
struct Slot {
    disk: Option<Disk>,
    /// Retain edits even if no base could be read or the column unloads.
    pending: Region,
    /// Columns returned to a caller without their saved edits. On recovery
    /// narrow the mask to the sections that actually existed on disk.
    missed: FxHashMap<Key, u32>,
    damage: Option<String>,
}

#[derive(Default)]
struct Disk {
    columns: Region,
    stamp: Option<(u64, SystemTime)>,
    checked: bool,
}

impl Disk {
    fn validate(&mut self, scratch: &mut Vec<u8>) -> io::Result<()> {
        if self.checked { return Ok(()); }
        for (key, p) in &self.columns {
            for (s, data) in &p.0 {
                if let Err(e) = section(data, scratch) {
                    return Err(bad(&format!("column {key:?}, section {s}   {e}")));
                }
            }
        }
        self.checked = true;
        Ok(())
    }

    /// Stream the original packed sections to avoid a second region-sized allocation.
    fn stage(&self, path: &Path) -> io::Result<(u64, SystemTime)> {
        let tmp = path.with_extension("part");
        let mut out = io::BufWriter::with_capacity(64 * 1024, create_part(path)?);
        out.write_all(MAGIC)?;
        out.write_all(&(self.columns.len() as i32).to_le_bytes())?;
        for (&(x, z), p) in &self.columns {
            out.write_all(&x.to_le_bytes())?;
            out.write_all(&z.to_le_bytes())?;
            out.write_all(&[p.0.len() as u8])?;
            for (s, d) in &p.0 {
                out.write_all(&[*s])?;
                out.write_all(&(d.len() as i32).to_le_bytes())?;
                out.write_all(d)?;
            }
        }
        out.flush()?;
        out.get_ref().sync_data()?;
        drop(out);

        // Check the base just before replacement. In particular, a cached
        // miss must never replace a file that has since appeared.
        let next = stamp(&tmp)?.ok_or_else(|| io::Error::other("missing staged region"))?;
        if region_stamp(path)? != self.stamp {
            let _ = fs::remove_file(&tmp);
            return Err(io::Error::other("region changed since load"));
        }
        Ok(next)
    }
}

fn stamp(path: &Path) -> io::Result<Option<(u64, SystemTime)>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some((m.len(), m.modified()?))),
        Ok(_) => Err(io::Error::other("expected a regular region file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn region_stamp(path: &Path) -> io::Result<Option<(u64, SystemTime)>> {
    let present = stamp(path)?;
    // Previous releases moved unparseable files aside.
    if present.is_none() && path.with_extension("damaged").try_exists()? {
        return Err(bad("region set aside as damaged"));
    }
    Ok(present)
}

impl Vault {
    pub(super) fn path(&self, r: Key) -> PathBuf {
        self.dir.join("land").join(format!("{}_{}.fsr", r.0, r.1))
    }

    fn slot(&self, r: Key) -> Arc<Mutex<Slot>> {
        self.land.regions.lock().unwrap().entry(r).or_default().clone()
    }

    fn read_region(&self, r: Key) -> io::Result<Disk> {
        let path = self.path(r);
        let Some(stamp) = region_stamp(&path)? else {
            // A missing land directory is an I/O failure, not a cacheable miss.
            fs::metadata(self.dir.join("land"))?;
            return Ok(Disk::default());
        };
        let maximum = 8 + (REGION * REGION) as usize * (9 + SY * (5 + MAX_PACKED));
        if stamp.0 > maximum as u64 { return Err(bad("oversized region")); }
        let data = fs::read(&path)?;
        if data.len() as u64 != stamp.0 { return Err(io::Error::other("region changed during read")); }
        let columns = self.parse_region(&data).and_then(|columns| {
            if columns.keys().any(|&(x, z)| region_of(ColPos::new(x, z)) != r) {
                return Err(bad("column in wrong region"));
            }
            Ok(columns)
        }).inspect_err(|_| {
            // Keep the original in place across reopens. Never replace an
            // earlier rescue copy, even if the latest file is also damaged.
            if let Ok(mut backup) = fs::File::create_new(path.with_extension("damaged")) {
                let _ = backup.write_all(&data);
            }
        })?;
        Ok(Disk { columns, stamp: Some(stamp), checked: false })
    }

    pub(super) fn parse_region(&self, d: &[u8]) -> io::Result<Region> {
        if d.get(..4) != Some(MAGIC) { return Err(bad("not a region file")); }
        let mut rest = &d[4..];
        let mut take = |n: usize| {
            let (s, tail) = rest.split_at_checked(n).ok_or_else(|| bad("truncated region"))?;
            rest = tail;
            Ok::<_, io::Error>(s)
        };
        let int = |b: &[u8]| i32::from_le_bytes(b.try_into().unwrap());
        let count = int(take(4)?);
        if !(0..=REGION * REGION).contains(&count) { return Err(bad("invalid column count")); }
        let mut out = Region::default();
        out.reserve(count as usize);
        for _ in 0..count {
            let (x, z, n) = (int(take(4)?), int(take(4)?), take(1)?[0]);
            if n as usize > SY { return Err(bad("invalid section count")); }
            let mut p = Packed(Vec::with_capacity(n as usize));
            let mut mask = 0u32;
            for _ in 0..n {
                let s = take(1)?[0];
                if s as usize >= SY || mask & (1 << s) != 0 { return Err(bad("invalid or duplicate section")); }
                mask |= 1 << s;
                let len = usize::try_from(int(take(4)?)).map_err(|_| bad("negative section length"))?;
                if len > MAX_PACKED { return Err(bad("oversized section")); }
                p.0.push((s, Arc::from(take(len)?)));
            }
            if out.insert((x, z), p).is_some() { return Err(bad("duplicate column")); }
        }
        if !rest.is_empty() { return Err(bad("trailing bytes in region")); }
        Ok(out)
    }

    fn load(&self, r: Key, slot: &mut Slot) -> io::Result<()> {
        if slot.disk.is_some() { return Ok(()); }
        if let Some(reason) = &slot.damage { return Err(bad(reason)); }
        let disk = self.read_region(r).inspect_err(|e| {
            if e.kind() == io::ErrorKind::InvalidData { slot.damage = Some(e.to_string()); }
            eprintln!("region {r:?} unavailable: {e}");
        })?;
        slot.missed.retain(|key, mask| {
            *mask = disk.columns.get(key).map_or(0, Packed::mask);
            *mask != 0
        });
        slot.disk = Some(disk);
        Ok(())
    }

    /// Best-effort salvage for inspecting a damaged save. A game must use
    /// try_apply so a missing edit never turns into fresh playable terrain.
    pub fn apply(&self, col: &mut Column) -> u32 {
        self.overlay(col).0
    }

    /// On any I/O or decoding error the caller must discard this column.
    pub fn try_apply(&self, col: &mut Column) -> io::Result<u32> {
        let (mask, error) = self.overlay(col);
        match error {
            None => Ok(mask),
            Some(e) => Err(self.region_error(region_of(col.pos), e)),
        }
    }

    fn region_error(&self, r: Key, e: io::Error) -> io::Error {
        let path = self.path(r);
        io::Error::new(e.kind(), format!("{}   {e}", path.strip_prefix(&self.root).unwrap().display()))
    }

    /// Validate the landing area's saved terrain before changing the active
    /// dimension in world.json. The streamer reuses these cached regions.
    pub fn check_arrival(&self, center: ColPos, radius: u8) -> io::Result<()> {
        let radius = i32::from(radius);
        let lo = region_of(ColPos::new(center.x - radius, center.z - radius));
        let hi = region_of(ColPos::new(center.x + radius, center.z + radius));
        let mut scratch = Vec::new();
        for z in lo.1..=hi.1 {
            for x in lo.0..=hi.0 {
                let r = (x, z);
                let handle = self.slot(r);
                let mut slot = handle.lock().unwrap();
                self.load(r, &mut slot).map_err(|e| self.region_error(r, e))?;
                slot.disk.as_mut().unwrap().validate(&mut scratch).map_err(|e| self.region_error(r, e))?;
            }
        }
        Ok(())
    }

    /// A retry can follow an external repair. Invalidate damaged reads
    /// only when no live edits are queued against that region.
    pub fn retry_reads(&self) {
        let handles: Vec<_> = self.land.regions.lock().unwrap().iter().map(|(r, h)| (*r, h.clone())).collect();
        for (r, handle) in handles {
            let mut slot = handle.lock().unwrap();
            if slot.damage.is_some() && !self.land.stale.lock().unwrap().contains(&r) {
                *slot = Slot::default();
            }
        }
    }

    fn overlay(&self, col: &mut Column) -> (u32, Option<io::Error>) {
        let r = region_of(col.pos);
        let key = (col.pos.x, col.pos.z);
        let handle = self.slot(r);
        let mut error = None;
        let packed = {
            let mut slot = handle.lock().unwrap();
            if let Err(e) = self.load(r, &mut slot) {
                slot.missed.insert(key, u32::MAX);
                error = Some(e);
            } else if let Some(reason) = &slot.damage {
                error = Some(bad(reason));
            }
            let mut p = slot.disk.as_ref().and_then(|d| d.columns.get(&key)).cloned().unwrap_or_default();
            if let Some(newer) = slot.pending.get(&key) { p.overlay(newer.clone()); }
            p
        };
        let mut mask = 0;
        for (s, data) in packed.0 {
            match unpack(&data, &self.from_disk) {
                Ok(b) => {
                    col.blocks[s as usize] = Arc::new(b);
                    mask |= 1 << s;
                }
                Err(e) => {
                    let reason = format!("section {s} of {:?} is damaged: {e}", col.pos);
                    eprintln!("{reason}");
                    error = Some(bad(&reason));
                    handle.lock().unwrap().damage = Some(reason);
                }
            }
        }
        if mask != 0 { repair(col, mask); }
        if error.is_none() && mask != 0 {
            let mut slot = handle.lock().unwrap();
            // Only a live column rebuilt from the complete saved base may
            // replace sections it previously missed. Indexing the directory
            // alone doesn't establish this, nor do conflicting queued edits.
            if let Some(&missed) = slot.missed.get(&key)
                && !slot.pending.get(&key).is_some_and(|p| p.mask() & missed != 0)
            {
                slot.missed.remove(&key);
            }
        }
        (mask, error)
    }

    /// Every column with saved edits, read from disk.
    pub fn edited_columns(&self) -> Vec<ColPos> {
        let mut out = Vec::new();
        for e in fs::read_dir(self.dir.join("land")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(r) = name.strip_suffix(".fsr").and_then(|n| n.split_once('_')).and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?))) else { continue };
            let handle = self.slot(r);
            let mut slot = handle.lock().unwrap();
            if self.load(r, &mut slot).is_ok() {
                let disk = &slot.disk.as_ref().unwrap().columns;
                out.extend(disk.keys().chain(slot.pending.keys().filter(|k| !disk.contains_key(k))).map(|&(x, z)| ColPos::new(x, z)));
            }
        }
        out
    }

    /// Remember a column's edits. They reach the disk on the next save.
    pub fn store(&self, col: &Column, edited: u32) {
        let packed = Packed((0..SY).filter(|s| edited >> s & 1 != 0).map(|s| (s as u8, pack(&col.blocks[s], &self.to_disk).into())).collect());
        if packed.0.is_empty() { return; }
        let r = region_of(col.pos);
        let key = (col.pos.x, col.pos.z);
        let handle = self.slot(r);
        let mut slot = handle.lock().unwrap();
        if self.load(r, &mut slot).is_err() { slot.missed.insert(key, u32::MAX); }
        slot.pending.entry(key).or_default().overlay(packed);
        self.land.stale.lock().unwrap().insert(r);
    }

    fn stage_region(&self, r: Key, slot: &mut Slot) -> io::Result<(u64, SystemTime)> {
        self.load(r, slot)?;
        if let Some(reason) = &slot.damage { return Err(bad(reason)); }
        let disk = slot.disk.as_mut().unwrap();

        // A store may arrive without apply (and the index reads no payloads).
        // Validate the original once, before replacing even a single section.
        disk.validate(&mut Vec::new()).inspect_err(|e| slot.damage = Some(e.to_string()))?;
        for (key, p) in &slot.pending {
            let Some(&missed) = slot.missed.get(key) else { continue };
            // A reloaded column's cumulative edit mask also includes its
            // unchanged original sections. Those are safe to carry forward.
            if p.0.iter().any(|part| missed & (1 << part.0) != 0 && !disk.columns[key].0.contains(part)) {
                return Err(bad(&format!("edits overlap previously unreadable column {key:?}")));
            }
        }
        for (key, p) in slot.pending.drain() {
            disk.columns.entry(key).or_default().overlay(p);
        }

        disk.stage(&self.path(r))
    }

    pub(super) fn flush(&self, header: &Header, upgrade: Option<&DictionaryUpgrade>) -> io::Result<()> {
        let mut keys: Vec<_> = self.land.stale.lock().unwrap().iter().copied().collect();
        keys.sort_unstable();
        // Only affected slots are locked, in coordinate order. Unrelated
        // columns can keep streaming during compression and publication.
        let handles: Vec<_> = keys.iter().map(|&r| self.slot(r)).collect();
        let mut staged = Vec::with_capacity(keys.len());
        let mut regions = Vec::with_capacity(keys.len());
        for (&r, handle) in keys.iter().zip(&handles) {
            let mut slot = handle.lock().unwrap();
            let next = self.stage_region(r, &mut slot).map_err(|e| {
                io::Error::new(e.kind(), format!("cannot save region {r:?}: {e}"))
            })?;
            regions.push((r, slot.disk.as_ref().unwrap().stamp.is_some()));
            staged.push((slot, next));
        }
        checkpoint::publish(self, header, regions, upgrade)?;
        let mut dirty = self.land.stale.lock().unwrap();
        for (r, (mut slot, next)) in keys.into_iter().zip(staged) {
            slot.disk.as_mut().unwrap().stamp = Some(next);
            dirty.remove(&r);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
