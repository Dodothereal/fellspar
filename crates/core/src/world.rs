//! Loaded columns and block edits.

use crate::block::{self, State, id, id_of, reg};
use crate::chunk::*;
use crate::light::{LightWorld, Relight, SUN};
use crate::worldgen::{Dimension, Generator};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

pub type LightStack = [Arc<Light>; SY];

/// One column the simulation can touch.
pub struct Loaded {
    pub col: Arc<Column>,
    /// Missing until the first light pass finishes.
    pub light: Option<Arc<LightStack>>,
    /// Bumped by every edit so stale worker results can be spotted.
    pub rev: u32,
    /// Sections that differ from generated terrain, one bit each.
    pub edited: u32,
    /// Edited since it was last written to disk.
    pub unsaved: bool,
    /// Revision that distant views last took into account.
    pub shown: u32,
}

pub struct World {
    pub generator: Arc<Generator>,
    pub columns: FxHashMap<ColPos, Loaded>,
    /// Sections whose mesh is out of date.
    pub dirty: FxHashSet<(ColPos, u8)>,
    /// Block positions changed since the simulation last looked.
    pub changed: Vec<(i32, i32, i32)>,
    relight: Relight,
    // Duplicate mesh invalidations during one synchronous light wave.
    // The dirty set stays authoritative, and every first insertion is
    // made in its original order.
    light_marks: Option<[(ColPos, u32); 16]>,
}

impl World {
    pub fn new(seed: u64) -> World {
        Self::in_dimension(seed, Dimension::Surface)
    }

    pub fn in_dimension(seed: u64, dimension: Dimension) -> World {
        World {
            generator: Arc::new(Generator::in_dimension(seed, dimension)),
            columns: FxHashMap::default(),
            dirty: FxHashSet::default(),
            changed: Vec::new(),
            relight: Relight::default(),
            light_marks: None,
        }
    }

    #[inline]
    pub fn column(&self, x: i32, z: i32) -> Option<&Loaded> {
        self.columns.get(&ColPos::of_block(x, z))
    }

    /// Whether blocks here can be read and edited.
    #[inline]
    pub fn ready(&self, x: i32, z: i32) -> bool {
        self.column(x, z).is_some_and(|c| c.light.is_some())
    }

    /// Block at a position. Unloaded land reads as solid so nothing falls into it.
    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> State {
        if y >= Y_MAX {
            return id::AIR;
        }
        match self.column(x, z) {
            Some(c) => c.col.get((x & 31) as usize, y, (z & 31) as usize),
            None => id::UNDERBONE,
        }
    }

    #[inline]
    pub fn light_at(&self, x: i32, y: i32, z: i32) -> u16 {
        let Some(s) = section_of(y) else {
            return if y >= Y_MAX { SUN } else { 0 };
        };
        match self.column(x, z).and_then(|c| c.light.as_ref()) {
            Some(l) => l[s].get(vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize)),
            None => SUN,
        }
    }

    pub fn sky_at(&self, x: i32, z: i32) -> i32 {
        self.column(x, z).map_or(Y_MIN, |c| c.col.sky[((z & 31) as usize) << 5 | (x & 31) as usize] as i32)
    }

    pub fn biome_at(&self, x: i32, z: i32) -> crate::worldgen::surface::Biome {
        let b = self.column(x, z).map_or(5, |c| c.col.biome[((z & 31) as usize) << 5 | (x & 31) as usize]);
        crate::worldgen::surface::Biome::from_u8(b)
    }

    /// Change one block, repairing sky height, light and mesh state.
    /// Returns the previous block, or `None` if the column is not ready.
    pub fn set(&mut self, x: i32, y: i32, z: i32, s: State) -> Option<State> {
        let sec = section_of(y)?;
        let pos = ColPos::of_block(x, z);
        let (lx, ly, lz) = ((x & 31) as usize, (y & 31) as usize, (z & 31) as usize);
        let loaded = self.columns.get_mut(&pos)?;
        loaded.light.as_ref()?;
        let old = loaded.col.blocks[sec].get(vi(lx, ly, lz));
        if old == s {
            return Some(old);
        }
        let r = reg();
        let col = Arc::make_mut(&mut loaded.col);
        // Digging opens views through the ground.
        if !r.opaque(s) && y < col.wall as i32 {
            col.wall = y as i16;
        }
        Arc::make_mut(&mut col.blocks[sec]).set(vi(lx, ly, lz), s);
        loaded.rev = loaded.rev.wrapping_add(1);
        loaded.edited |= 1 << sec;
        loaded.unsaved = true;

        let i = lz << 5 | lx;
        let old_sky = col.sky[i] as i32;
        let (was, now) = (r.absorb[id_of(old) as usize], r.absorb[id_of(s) as usize]);
        let new_sky = if now != 0 && y >= old_sky {
            y + 1
        } else if now == 0 && y == old_sky - 1 {
            col.scan_sky(lx, lz) as i32
        } else {
            old_sky
        };
        let mut span = new_sky.min(old_sky)..new_sky.max(old_sky);
        if new_sky != old_sky {
            Arc::make_mut(&mut col.sky)[i] = new_sky as i16;
        }
        // The dim air under an isle has a floor that edits can move too.
        if let Some([lo, hi]) = col.shade.as_ref().map(|s| s[i].map(|v| v as i32)).filter(|r| r[0] < r[1]) {
            let floor = if now != 0 && (lo..hi).contains(&y) {
                y + 1
            } else if now == 0 && y == lo - 1 {
                let mut f = y;
                while f > Y_MIN && r.absorb[id_of(col.get(lx, f - 1, lz)) as usize] == 0 {
                    f -= 1;
                }
                f
            } else {
                lo
            };
            if floor != lo {
                Arc::make_mut(col.shade.as_mut().unwrap())[i][0] = floor as i16;
                span = floor.min(lo)..floor.max(lo);
            }
        }

        // Future light passes in neighbouring columns seed from these
        // positions. Keep in-flight workers' snapshots intact.
        let (old_emit, emit) = (r.emitted(old), r.emitted(s));
        if old_emit != emit {
            let p = pack_local(lx, y, lz);
            if emit == 0 {
                Arc::make_mut(&mut col.glow).retain(|&v| v != p);
            } else if !col.glow.contains(&p) {
                Arc::make_mut(&mut col.glow).push(p);
            }
        }
        // Light only needs repair when opacity or emission changed.
        if was != now || old_emit != emit {
            let mut fix = std::mem::take(&mut self.relight);
            let own = self.light_marks.is_none();
            if own { self.begin_edit_marks(); }
            fix.update(self, x, y, z, span);
            if own { self.end_edit_marks(); }
            self.relight = fix;
        }
        self.mark(x, y, z);
        self.changed.push((x, y, z));
        Some(old)
    }

    /// Flag every section whose mesh samples this cell.
    fn mark(&mut self, x: i32, y: i32, z: i32) {
        let edge = |v: i32| match v & 31 {
            0 => -1,
            31 => 1,
            _ => 0,
        };
        let (ex, ey, ez) = (edge(x), edge(y), edge(z));
        let pos = ColPos::of_block(x, z);
        let s = (y >> 5) - SY_MIN;
        for dx in [0, ex] {
            for dz in [0, ez] {
                for dy in [0, ey] {
                    let sy = s + dy;
                    if (0..SY as i32).contains(&sy) {
                        self.mark_section(pos.offset(dx, dz), sy as u8);
                    }
                    if ey == 0 {
                        break;
                    }
                }
                if ez == 0 {
                    break;
                }
            }
            if ex == 0 {
                break;
            }
        }
    }

    /// Scope the duplicate proofs to one synchronous edit or simulation
    /// step. No caller can drain dirty meshes within this scope.
    pub(crate) fn begin_edit_marks(&mut self) {
        debug_assert!(self.light_marks.is_none());
        self.light_marks = Some([(ColPos::new(0, 0), 0); 16]);
    }

    pub(crate) fn end_edit_marks(&mut self) {
        self.light_marks = None;
    }

    #[inline]
    fn mark_section(&mut self, pos: ColPos, sy: u8) {
        if let Some(recent) = &mut self.light_marks {
            // Light travels locally, so the four-by-four direct-mapped
            // cache never misses in ordinary waves. Collisions only forget
            // a proof; the underlying dirty set handles them normally.
            let i = ((pos.z & 3) * 4 + (pos.x & 3)) as usize;
            let (at, mask) = &mut recent[i];
            if *at != pos {
                *at = pos;
                *mask = 0;
            }
            let bit = 1 << sy;
            if *mask & bit != 0 { return; }
            *mask |= bit;
        }
        self.dirty.insert((pos, sy));
    }

    /// First solid ground at or below the sky, for spawning things.
    pub fn ground(&self, x: i32, z: i32) -> Option<i32> {
        let mut y = self.sky_at(x, z).min(Y_MAX - 1);
        self.column(x, z)?;
        while y > Y_MIN {
            let below = self.get(x, y - 1, z);
            if reg().solid(below) && reg().flags(below) & block::F_LEAVES == 0 {
                return Some(y);
            }
            y -= 1;
        }
        None
    }

    pub fn heap_bytes(&self) -> usize {
        self.columns
            .values()
            .map(|c| {
                let light = c.light.as_ref().map_or(0, |stack| {
                    stack.iter().enumerate().map(|(i, section)| {
                        let bytes = section.heap_bytes();
                        // Repeated skylight may share one allocation across
                        // several heights, even after an edit splits a run.
                        if bytes != 0 && Arc::strong_count(section) > 1
                            && stack[..i].iter().any(|other| Arc::ptr_eq(section, other))
                        { 0 } else { bytes }
                    }).sum()
                });
                c.col.heap_bytes() + light
            })
            .sum()
    }
}

impl LightWorld for World {
    #[inline]
    fn state(&self, x: i32, y: i32, z: i32) -> State {
        self.get(x, y, z)
    }
    #[inline]
    fn light(&self, x: i32, y: i32, z: i32) -> u16 {
        self.light_at(x, y, z)
    }
    fn set_light(&mut self, x: i32, y: i32, z: i32, v: u16) {
        let Some(s) = section_of(y) else { return };
        if let Some(l) = self.columns.get_mut(&ColPos::of_block(x, z)).and_then(|c| c.light.as_mut()) {
            let l = Arc::make_mut(l);
            Arc::make_mut(&mut l[s]).set(vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize), v);
            self.mark(x, y, z);
        }
    }
    #[inline]
    fn source(&self, x: i32, y: i32, z: i32) -> u16 {
        self.column(x, z).map_or(0, |c| c.col.source((x & 31) as usize, y, (z & 31) as usize))
    }
    #[inline]
    fn loaded_light(&self, x: i32, y: i32, z: i32) -> Option<u16> {
        let stack = self.column(x, z)?.light.as_ref()?;
        let Some(s) = section_of(y) else { return Some(if y >= Y_MAX { SUN } else { 0 }) };
        Some(stack[s].get(vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize)))
    }
    #[inline]
    fn loaded(&self, x: i32, z: i32) -> bool {
        self.ready(x, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::light_column;
    use crate::worldgen::column::generate;

    /// A 5×5 column world with the inner 3×3 lit.
    pub fn patch(seed: u64) -> World {
        let mut w = World::new(seed);
        for z in -2..=2 {
            for x in -2..=2 {
                let p = ColPos::new(x, z);
                w.columns.insert(p, Loaded { col: Arc::new(generate(&w.generator, p)), light: None, rev: 0, edited: 0, unsaved: false, shown: 0 });
            }
        }
        for z in -1..=1 {
            for x in -1..=1 {
                let l = {
                    let c: [&Column; 9] = std::array::from_fn(|i| &*w.columns[&ColPos::new(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1)].col);
                    light_column(&c)
                };
                w.columns.get_mut(&ColPos::new(x, z)).unwrap().light = Some(Arc::new(l));
            }
        }
        w
    }

    #[test]
    fn editing_real_terrain_keeps_light_consistent() {
        let mut w = patch(31);
        let mut h = 77u32;
        for _ in 0..300 {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (x, z) = ((h >> 8) as i32 % 32, (h >> 14) as i32 % 32);
            let y = w.sky_at(x, z) + (h >> 21) as i32 % 9 - 6;
            let b = [id::AIR, id::AIR, id::FELLSTONE, id::LANTERN_WARM, id::GLASS][(h >> 27) as usize % 5];
            w.set(x, y, z, b);
        }
        // The centre column must agree with a from-scratch pass.
        let fresh = light_column(&std::array::from_fn(|i| &*w.columns[&ColPos::new(i as i32 % 3 - 1, i as i32 / 3 - 1)].col));
        let c = &w.columns[&ColPos::new(0, 0)];
        for s in 0..SY {
            for i in 0..CS3 {
                if !reg().opaque(c.col.blocks[s].get(i)) && id_of(c.col.blocks[s].get(i)) != id::EMBERFLOW {
                    assert_eq!(c.light.as_ref().unwrap()[s].get(i), fresh[s].get(i), "section {s} cell {i}");
                }
            }
        }
        assert!(!w.dirty.is_empty());
    }

    #[test]
    fn filament_power_updates_glow_without_mutating_worker_snapshots() {
        let mut w = patch(5);
        let pos = ColPos::new(-1, -1);
        let p = pack_local(31, 350, 29);
        let off = id::FILAMENT;
        let on = block::with_meta(off, 1);
        w.set(-1, 350, -3, off).unwrap();
        let before = w.columns[&pos].col.clone();
        w.set(-1, 350, -3, on).unwrap();
        let lit = w.columns[&pos].col.clone();
        assert!(!before.glow.contains(&p));
        assert!(lit.glow.contains(&p));
        w.set(-1, 350, -3, off).unwrap();
        assert!(lit.glow.contains(&p));
        assert_eq!(w.columns[&pos].col.glow, before.glow);
    }

    #[test]
    fn light_mark_cache_preserves_dirty_set_and_first_insertion_order() {
        let mut ordinary = World::new(2026);
        let mut cached = World::new(2026);
        cached.light_marks = Some([(ColPos::new(0, 0), 0); 16]);
        for i in 0..400 {
            // Negative columns, vertical limits, section corners and
            // deliberate collisions in the small direct-mapped cache.
            let x = [-128, -1, 0, 31, 32, 127, 128, 159][i % 8];
            let y = [Y_MIN, -129, 0, 1, Y_MAX - 1][i % 5];
            let z = [-129, 0, 1, 31, 32, 128, 129][i % 7];
            ordinary.mark(x, y, z);
            cached.mark(x, y, z);
        }
        assert_eq!(ordinary.dirty, cached.dirty);
        assert!(ordinary.dirty.iter().eq(cached.dirty.iter()));
        cached.light_marks = None;
        cached.dirty.clear();
        cached.mark(0, 0, 0);
        assert_eq!(cached.dirty.len(), 8);
    }

    #[test]
    fn edits_on_a_corner_touch_all_eight_sections() {
        let mut w = patch(5);
        w.dirty.clear();
        w.mark(0, 0, 0);
        assert_eq!(w.dirty.len(), 8);
        w.dirty.clear();
        w.mark(5, 5, 5);
        assert_eq!(w.dirty.len(), 1);
    }
}
