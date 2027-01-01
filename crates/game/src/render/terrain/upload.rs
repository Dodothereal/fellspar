//! Mesh replacement. The streamer owns the desired scene, including meshes
//! for which we may not yet have room. Keep those updates until we can commit.
mod compact;
mod staging;
#[cfg(test)]
mod tests;

use super::*;
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

const RETRY_QUADS: u64 = 262_144;
const RETRY_EVENTS: usize = 128;
const RETRY_DELAY: u8 = 30;
const MAX_PUTS: usize = 128;

fn requirements(parts: &[(i32, SectionMesh)]) -> (u64, usize) {
    parts.iter().fold((0, 0), |(quads, slots), (_, m)| {
        (quads + m.quads.len() as u64, slots + usize::from(!m.quads.is_empty()))
    })
}

type Key = (Node, Option<i32>);

// A slot must have staging space too, before its previous mesh is touched.
// Adjacent pages share a write and repeat edits reuse it until the final flush.
pub(super) struct Pages {
    marked: [bool; PAGES],
    needed: Vec<usize>,
    writes: Vec<(usize, wgpu::QueueWriteBufferView)>,
}

impl Pages {
    pub(super) fn new() -> Self {
        Self { marked: [false; PAGES], needed: Vec::new(), writes: Vec::new() }
    }

    fn mark(&mut self, slot: u32) {
        let page = slot as usize / PAGE;
        if !std::mem::replace(&mut self.marked[page], true) { self.needed.push(page); }
    }

    fn reserve(&mut self, gpu: &Gpu, sections: &wgpu::Buffer) -> bool {
        self.reserve_with(|offset, size| gpu.queue.write_buffer_with(sections, offset, size))
    }

    fn reserve_with(&mut self, mut write: impl FnMut(u64, wgpu::BufferSize) -> Option<wgpu::QueueWriteBufferView>) -> bool {
        const BYTES: u64 = (PAGE * size_of::<SectionGpu>()) as u64;
        // Keep sparse edits exact. In a larger batch, allow up to 16 KiB
        // of extra metadata per staging allocation avoided.
        let mut bridge = self.needed.len() >= 4;
        self.needed.sort_unstable();
        let mut i = 0;
        while i < self.needed.len() {
            let first = self.needed[i];
            let mut end = i + 1;
            while end < self.needed.len() && self.needed[end] == first + end - i { end += 1; }
            // Flights recycle scattered slots. One write from the CPU
            // mirror can bridge short gaps more cheaply than allocating
            // a staging buffer per run. Never overlap an open view.
            let tight = end;
            while bridge && end < self.needed.len() {
                let left = self.needed[end - 1] + 1;
                let right = self.needed[end];
                if right - left > 16 || self.marked[left..right].contains(&true) { break; }
                end += 1;
            }
            let size = wgpu::BufferSize::new((self.needed[end - 1] + 1 - first) as u64 * BYTES).unwrap();
            let dst = write(first as u64 * BYTES, size).or_else(|| {
                if end == tight { return None; }
                // Retry the original adjacent run under memory pressure.
                bridge = false;
                end = tight;
                write(first as u64 * BYTES, wgpu::BufferSize::new((end - i) as u64 * BYTES).unwrap())
            });
            let Some(dst) = dst else {
                for &page in &self.needed[i..] { self.marked[page] = false; }
                self.needed.clear();
                return false;
            };
            if end != tight { self.marked[first..=self.needed[end - 1]].fill(true); }
            self.writes.push((first, dst));
            i = end;
        }
        self.needed.clear();
        true
    }

    fn flush(&mut self, sections: &[SectionGpu]) {
        // Even a rolled-back transaction fills every acquired page from
        // the committed table. Dropping an unfilled view would write zeros.
        for (first, mut dst) in self.writes.drain(..) {
            let end = first + dst.len() / (PAGE * size_of::<SectionGpu>());
            dst.slice(..).copy_from_slice(bytemuck::cast_slice(&sections[first * PAGE..end * PAGE]));
            self.marked[first..end].fill(false);
        }
    }
}

#[derive(Default)]
pub(super) struct Pending {
    // At most one whole mesh OR one edit per section of a live node.
    events: BTreeMap<Key, SceneEvent>,
    after: Option<Key>,
    left: usize,
    backoff: u8,
    compaction: compact::Pass,
    staging: staging::Staging,
    changed_near: bool,
}

impl Pending {
    pub(super) fn is_empty(&self) -> bool { self.events.is_empty() }

    pub(super) fn contains(&self, n: Node) -> bool {
        !self.is_empty() && self.events.range((n, None)..=(n, Some(i32::MAX))).next().is_some()
    }

    pub(super) fn due(&self) -> bool {
        !self.is_empty() && (self.left != 0 || self.backoff == 1)
    }

    fn cancel(&mut self, n: Node) {
        while let Some((&key, _)) = self.events.range((n, None)..=(n, Some(i32::MAX))).next() {
            self.events.remove(&key);
            self.changed_near |= n.level == 0;
        }
        self.left = self.left.min(self.events.len());
    }

    fn newer(&mut self, e: SceneEvent) -> SceneEvent {
        if self.is_empty() { return e; }
        match e {
            SceneEvent::Put(n, _) | SceneEvent::Drop(n) => self.cancel(n),
            SceneEvent::PutSection(n, y, m) => {
                if let Some(SceneEvent::Put(_, mut parts)) = self.events.remove(&(n, None)) {
                    self.changed_near |= n.level == 0;
                    // This edit is based on the waiting version, which may
                    // never have made it to the GPU in the first place.
                    if let Some((_, old)) = parts.iter_mut().find(|(sy, _)| *sy == y) {
                        *old = m;
                    } else {
                        parts.push((y, m));
                    }
                    return SceneEvent::Put(n, parts);
                }
                if self.events.remove(&(n, Some(y))).is_some() { self.changed_near |= n.level == 0; }
                return SceneEvent::PutSection(n, y, m);
            }
        }
        e
    }

    fn wake(&mut self) { self.left = self.events.len(); }

    fn block(&mut self, key: Key, event: SceneEvent, retry: bool) {
        self.events.insert(key, event);
        if !retry {
            self.changed_near |= key.0.level == 0;
            // A new key may sort ahead of a mesh waiting for a recent
            // release. Do not let it consume that mesh's only retry.
            if self.left != 0 { self.wake(); }
        }
    }

    // One bounded pass per release, carrying our place over to the next
    // frame. Hard limits never trigger a poll of every mesh on idle frames.
    fn next(&mut self, budget: &mut u64) -> Option<(Node, SceneEvent)> {
        if self.left == 0 { return None; }
        let (&key, e) = self.after.and_then(|k| self.events.range((Excluded(k), Unbounded)).next())
            .or_else(|| self.events.first_key_value())?;
        let n = match e {
            SceneEvent::Put(_, parts) => requirements(parts).0,
            SceneEvent::PutSection(_, _, m) => m.quads.len() as u64,
            SceneEvent::Drop(_) => unreachable!(),
        };
        // A single large node must still be able to make progress.
        if n > *budget && *budget != RETRY_QUADS { return None; }
        *budget = budget.saturating_sub(n);
        self.left -= 1;
        self.after = Some(key);
        self.events.remove(&key).map(|event| (key.0, event))
    }
}

#[derive(Clone, Copy, Default)]
struct Span {
    at: u32,
    len: u32,
}

impl Span {
    fn end(self) -> u32 { self.at + self.len }

    // The last resident mesh can grow into free space on both sides.
    // Rebuild this trivial layout without inspecting the allocator's holes.
    fn alone(self, capacity: u32) -> Ranges {
        let mut r = Ranges::new(capacity);
        r.alloc(self.end()).unwrap();
        r.free(0, self.at);
        r
    }

    // Only the extra span belongs to this attempt until staging succeeds.
    fn reserve(ranges: &mut Ranges, len: u32, old: Span) -> Option<(Self, Self)> {
        if len <= old.len {
            return Some((Span { at: old.at, len }, Span::default()));
        }
        if let Some(at) = ranges.alloc(len) {
            let span = Span { at, len };
            return Some((span, span));
        }
        if old.len == 0 { return None; }
        // A drop can free just enough space next to the retained mesh.
        let need = len - old.len;
        let extra = Span { at: ranges.alloc(need)?, len: need };
        if extra.at == old.end() || extra.end() == old.at {
            return Some((Span { at: old.at.min(extra.at), len }, extra));
        }
        ranges.free(extra.at, extra.len);
        None
    }
}

impl Part {
    fn span(&self) -> Span { Span { at: self.first, len: self.start[GROUPS] } }
}

impl NodeGpu {
    // Most nodes came from one upload. Section edits can split that run.
    fn contiguous(&self) -> Span {
        let Some(p) = self.parts.first() else { return Span::default() };
        let mut run = p.span();
        let mut end = run.end();
        for p in &self.parts[1..] {
            run.at = run.at.min(p.first);
            end = end.max(p.span().end());
            run.len += p.start[GROUPS];
        }
        if run.end() == end { run } else { Span::default() }
    }
}

impl Terrain {
    fn slot(&mut self, node: Node, sy: i32, bounds: [u32; 4]) -> u32 {
        let slot = self.slots.pop().expect("preflighted section count");
        let s = node.size();
        self.section_data[slot as usize] = SectionGpu { origin: [node.x * s, sy * s, node.z * s], level: node.level as u32, bounds };
        debug_assert!(self.pages.marked[slot as usize / PAGE]);
        slot
    }

    fn release(&mut self, n: &NodeGpu, kept: Span) {
        // Release adjacent sections together, even though each can also be
        // edited or removed individually.
        let mut run = Span::default();
        for p in &n.parts {
            self.slots.push(p.slot);
            if run.at + run.len != p.first {
                self.free_except(run, kept);
                run = p.span();
            } else {
                run.len += p.start[GROUPS];
            }
        }
        self.free_except(run, kept);
    }

    fn free_except(&mut self, old: Span, kept: Span) {
        if old.len == 0 { return; }
        // The new span is disjoint, or covers a prefix of each reused run.
        let first = if kept.at <= old.at { old.at.max(kept.end()) } else { old.at };
        if old.end() > first { self.ranges.free(first, old.end() - first); }
    }

    /// Grow only within the storage binding limit. Never copy to or publish
    /// an invalid buffer if the driver cannot allocate it.
    fn grow(&mut self, gpu: &Gpu, capacity: u32) -> bool {
        use wgpu::BufferUsages as U;
        if self.pending.backoff > 0 { return false; }
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let bigger = gpu.buffer("quads", capacity as u64 * 16, U::STORAGE | U::COPY_DST | U::COPY_SRC);
        if pollster::block_on(scope.pop()).is_some() {
            self.pending.backoff = RETRY_DELAY;
            return false;
        }
        if self.ranges.used != 0 {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.copy_buffer_to_buffer(&self.quads, 0, &bigger, 0, self.ranges.capacity as u64 * 16);
            if gpu.queue.submit([enc.finish()]).is_none() {
                self.pending.backoff = RETRY_DELAY;
                return false;
            }
        }
        self.quads = bigger;
        self.ranges.grow(capacity);
        self.generation += 1;
        self.rebuild_cull_bind(gpu);
        true
    }

    /// Keep the previous mesh live until both destination and staging are
    /// secured. Its address can change if the heap has to be compacted.
    fn stage(&mut self, gpu: &Gpu, len: u32, old: &mut Span, slots: usize, puts: &[SceneEvent]) -> Option<Span> {
        let cap = self.ranges.capacity.min(self.quad_limit);
        let mut reservation = if len.saturating_sub(old.len) <= cap - self.ranges.used {
            Span::reserve(&mut self.ranges, len, *old)
        } else { None };
        if reservation.is_none() {
            // Batches can still subdivide. Only individual uploads may
            // grow or compact the heap. Count even scattered old sections.
            let (key, reclaim) = match puts {
                [SceneEvent::Put(n, _)] => {
                    let count = self.nodes.get(n).map_or(0, |g| g.parts.iter().map(|p| p.span().len).sum());
                    ((*n, None), count)
                }
                [SceneEvent::PutSection(n, sy, _)] => ((*n, Some(*sy)), old.len),
                _ => return None,
            };
            let retained = self.ranges.used - reclaim;
            if len > self.quad_limit - retained { return None; }
            // A long flight or teleport can queue many large, unrelated
            // replacements while the heap is nearly full. Leave headroom
            // then, or when another compaction would stall this frame.
            // Below that pressure, reuse the existing allocation.
            let crowded = self.ranges.used >= cap - cap / 8;
            let packed_once = !matches!(self.pending.compaction, compact::Pass::Available);
            if len > cap - retained || (cap < self.quad_limit && (crowded || packed_once)) {
                let want = (cap + cap / 2).max(cap + len).min(self.quad_limit);
                if !self.grow(gpu, want) { return None; }
                reservation = Span::reserve(&mut self.ranges, len, *old);
            }
            if reservation.is_none() && old.len != self.ranges.used {
                *old = self.compact(gpu, key, reclaim)?;
                reservation = Span::reserve(&mut self.ranges, len, *old);
            }
        }
        let (span, extra) = match reservation {
            Some(pair) => pair,
            None if old.len == self.ranges.used && len <= self.ranges.capacity => {
                (Span { at: old.at.min(self.ranges.capacity - len), len }, Span::default())
            }
            None => return None,
        };
        let _scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        // Slot pops draw from the free stack or slots recycled inside this
        // batch. A section edited in place needs no metadata change.
        for &s in self.slots.iter().rev().take(slots) { self.pages.mark(s); }
        for e in puts {
            match e {
                SceneEvent::Put(n, _) => if let Some(g) = self.nodes.get(n) {
                    for p in &g.parts { self.pages.mark(p.slot); }
                }
                SceneEvent::PutSection(n, sy, _) => if let Some(g) = self.nodes.get(n)
                    && let Some(p) = g.parts.iter().find(|p| p.sy == *sy)
                {
                    self.pages.mark(p.slot);
                }
                SceneEvent::Drop(_) => {}
            }
        }
        if !self.pages.reserve(gpu, &self.sections) || !self.pending.staging.write(gpu, &self.quads, span, puts) {
            self.ranges.free(extra.at, extra.len);
            self.pending.backoff = RETRY_DELAY;
            return None;
        }
        if reservation.is_none() { self.ranges = span.alone(self.ranges.capacity); }
        Some(span)
    }

    fn put(&mut self, gpu: &Gpu, puts: &[SceneEvent], count: u64, slots: usize) -> bool {
        let batch = puts.len() > 1;
        let mut old = Span::default();
        let mut available = self.slots.len();
        if !batch && let SceneEvent::Put(n, _) = &puts[0] && let Some(g) = self.nodes.get(n) {
            available += g.parts.len();
            old = g.contiguous();
        }
        if slots > available || count > self.quad_limit as u64 { return false; }
        let kept = if count == 0 {
            Span::default()
        } else {
            let Some(run) = self.stage(gpu, count as u32, &mut old, slots, puts) else { return false };
            run
        };
        let mut first = kept.at;
        for e in puts {
            let SceneEvent::Put(n, parts) = e else { unreachable!() };
            if !self.pending.is_empty() { self.pending.cancel(*n); }
            let mut out = if let Some(mut prev) = self.nodes.remove(n) {
                let freed = batch || prev.parts.len() > slots || old.len == 0 || kept.at != old.at || kept.len < old.len;
                self.release(&prev, if batch { Span::default() } else { kept });
                if freed { self.pending.wake(); }
                // Repeated remeshing usually needs the same section capacity.
                prev.parts.clear();
                prev
            } else {
                NodeGpu { parts: Vec::with_capacity(parts.len()) }
            };
            for (sy, m) in parts {
                if m.quads.is_empty() { continue; }
                let bounds = bounds::Bounds::from_mesh(m, *n);
                let slot = self.slot(*n, *sy, bounds.gpu);
                self.pools[slot as usize] = water::Pool::from_mesh(m, *n, *sy);
                self.visibility.cutouts.set(slot, m);
                out.parts.push(Part { sy: *sy, slot, first, start: m.start, sunlit: m.sunlit, bounds });
                first += m.quads.len() as u32;
            }
            self.nodes.insert(*n, out);
        }
        debug_assert_eq!(first - kept.at, kept.len);
        true
    }

    fn put_section(&mut self, gpu: &Gpu, e: &SceneEvent) -> bool {
        let &SceneEvent::PutSection(node, sy, ref m) = e else { unreachable!() };
        let Some(n) = self.nodes.get(&node) else { return true };
        let prev = n.parts.iter().position(|p| p.sy == sy);
        let mut old = prev.map(|i| n.parts[i].span()).unwrap_or_default();
        let kept = if m.quads.is_empty() {
            Span::default()
        } else {
            if prev.is_none() && self.slots.is_empty() { return false; }
            let Ok(len) = u32::try_from(m.quads.len()) else { return false };
            let Some(run) = self.stage(gpu, len, &mut old, usize::from(prev.is_none()), std::slice::from_ref(e)) else { return false };
            run
        };
        if let Some(i) = prev {
            let parts = &mut self.nodes.get_mut(&node).unwrap().parts;
            if kept.len == 0 {
                self.slots.push(parts.remove(i).slot);
            } else {
                // Slot and origin are unchanged; update tight GPU bounds in place.
                let bounds = bounds::Bounds::from_mesh(m, node);
                let p = &mut parts[i];
                p.first = kept.at;
                p.start = m.start;
                p.bounds = bounds;
                p.sunlit = m.sunlit;
                self.section_data[p.slot as usize].bounds = bounds.gpu;
                self.pools[p.slot as usize] = water::Pool::from_mesh(m, node, sy);
                self.visibility.cutouts.set(p.slot, m);
            }
            self.free_except(old, kept);
            if kept.at != old.at || kept.len < old.len { self.pending.wake(); }
        } else if kept.len != 0 {
            let bounds = bounds::Bounds::from_mesh(m, node);
            let slot = self.slot(node, sy, bounds.gpu);
            self.pools[slot as usize] = water::Pool::from_mesh(m, node, sy);
            self.visibility.cutouts.set(slot, m);
            self.nodes.get_mut(&node).unwrap().parts.push(Part { sy, slot, first: kept.at, start: m.start, sunlit: m.sunlit, bounds });
        }
        true
    }

    fn single(&mut self, gpu: &Gpu, e: SceneEvent, retry: bool) -> bool {
        let key = match &e {
            SceneEvent::Put(n, parts) => {
                let (count, slots) = requirements(parts);
                if self.put(gpu, std::slice::from_ref(&e), count, slots) { return true; }
                (*n, None)
            }
            SceneEvent::PutSection(n, sy, _) => {
                if self.put_section(gpu, &e) { return true; }
                (*n, Some(*sy))
            }
            SceneEvent::Drop(n) => {
                if let Some(old) = self.nodes.remove(n) {
                    self.release(&old, Span::default());
                    self.pending.wake();
                }
                return true;
            }
        };
        self.pending.block(key, e, retry);
        false
    }

    pub fn apply(&mut self, gpu: &Gpu, events: Vec<SceneEvent>) {
        if self.pending.backoff > 0 {
            self.pending.backoff -= 1;
            if self.pending.backoff == 0 { self.pending.wake(); }
        }
        if events.is_empty() && (self.pending.is_empty() || self.pending.left == 0) { return; }
        self.pending.staging.first = self.pending.backoff == 0;
        let mut changed = !events.is_empty();
        // Pre-size the empty buffer when a whole view arrives at once.
        if self.ranges.used == 0 && events.len() > 16 {
            let mut count = 0u64;
            let mut slots = 0;
            for e in &events {
                if let SceneEvent::Put(_, parts) = e {
                    let (len, needed) = requirements(parts);
                    count += len;
                    slots += needed;
                }
            }
            let cap = ((count + count / 10).next_multiple_of(1 << 18)).min(self.quad_limit as u64);
            if count > self.ranges.capacity as u64 && count <= self.quad_limit as u64 && slots <= self.slots.len() {
                self.grow(gpu, cap as u32);
            }
        }
        let mut events = events.into_iter();
        let mut batch_limit = MAX_PUTS;
        while !events.as_slice().is_empty() {
            // Keep the 8 MiB / 128 node upload path. If slots or a contiguous
            // range are scarce, try independently with each node's own space.
            let (mut n, mut count, mut slots) = (0, 0, 0);
            for e in events.as_slice().iter().take(batch_limit) {
                let SceneEvent::Put(_, parts) = e else { break };
                let (len, needed) = requirements(parts);
                if count + len > 1 << 19 || slots + needed > self.slots.len() { break; }
                slots += needed;
                n += 1;
                count += len;
            }
            if n > 1 && count > 0 {
                if self.put(gpu, &events.as_slice()[..n], count, slots) {
                    events.nth(n - 1);
                    batch_limit = (batch_limit * 2).min(MAX_PUTS);
                    continue;
                }
                // A fragmented heap can still fit several smaller runs.
                // Halve in place before falling back to individual writes.
                // Skip subdivision when staging ran out of memory.
                if n > 4 && self.pending.backoff == 0 {
                    batch_limit = n / 2;
                    continue;
                }
            }
            let cap = self.ranges.capacity;
            for e in events.by_ref().take(n.max(1)) {
                let e = self.pending.newer(e);
                self.single(gpu, e, false);
            }
            if self.ranges.capacity != cap || n < batch_limit { batch_limit = MAX_PUTS; }
        }
        let mut budget = RETRY_QUADS;
        for _ in 0..RETRY_EVENTS {
            let Some((n, e)) = self.pending.next(&mut budget) else { break };
            if self.single(gpu, e, true) {
                self.pending.changed_near |= n.level == 0;
                changed = true;
            }
        }
        self.pages.flush(&self.section_data);
        // Keep optional staging memory out of the way of allocation retries.
        if self.pending.backoff != 0 { self.pending.staging = Default::default(); }
        // A second compaction must wait for another frame, independently
        // of the driver's allocation backoff and the batch subdivision path.
        if matches!(std::mem::take(&mut self.pending.compaction), compact::Pass::Deferred) && self.pending.backoff == 0 {
            self.pending.wake();
        }
        if !changed { return; }
        self.stale = true;
        if self.pending.is_empty() { self.pending.backoff = 0; }
        if std::mem::take(&mut self.pending.changed_near) { self.caves.invalidate(); }
        self.stats.clipped = !self.pending.is_empty() || self.batch_data.clipped;
    }
}
