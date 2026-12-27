//! Mesh replacement. The streamer owns the desired scene, including meshes
//! for which we may not yet have room. Keep those updates until we can commit.
#[cfg(test)]
mod tests;

use super::*;
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

const RETRY_QUADS: u64 = 262_144;
const RETRY_EVENTS: usize = 128;
const RETRY_DELAY: u8 = 30;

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
        const BYTES: u64 = (PAGE * size_of::<SectionGpu>()) as u64;
        self.needed.sort_unstable();
        let mut i = 0;
        while i < self.needed.len() {
            let first = self.needed[i];
            let mut end = i + 1;
            while end < self.needed.len() && self.needed[end] == first + end - i { end += 1; }
            let size = wgpu::BufferSize::new((end - i) as u64 * BYTES).unwrap();
            let Some(dst) = gpu.queue.write_buffer_with(sections, first as u64 * BYTES, size) else {
                for &page in &self.needed[i..] { self.marked[page] = false; }
                self.needed.clear();
                return false;
            };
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
    fn slot(&mut self, node: Node, sy: i32) -> u32 {
        let slot = self.slots.pop().expect("preflighted section count");
        let s = node.size();
        self.section_data[slot as usize] = SectionGpu { origin: [node.x * s, sy * s, node.z * s], level: node.level as u32 };
        debug_assert!(self.pages.marked[slot as usize / PAGE]);
        slot
    }

    fn release(&mut self, n: NodeGpu, kept: Span) {
        // Release adjacent sections together, even though each can also be
        // edited or removed individually.
        let mut run = Span::default();
        for p in n.parts {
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
            gpu.queue.submit([enc.finish()]);
        }
        self.quads = bigger;
        self.ranges.grow(capacity);
        self.generation += 1;
        true
    }

    /// Acquire both the destination and staging memory before changing any
    /// live ranges or slots. An in-place write is safe in GPU queue order.
    fn stage(&mut self, gpu: &Gpu, len: u32, old: Span, slots: usize, puts: &[SceneEvent]) -> Option<(Span, wgpu::QueueWriteBufferView)> {
        if len > self.quad_limit || len.saturating_sub(old.len) > self.quad_limit - self.ranges.used {
            return None;
        }
        let mut reservation = Span::reserve(&mut self.ranges, len, old);
        let cap = self.ranges.capacity;
        if reservation.is_none() && puts.len() <= 1 && cap < self.quad_limit && (old.len != self.ranges.used || len > cap) {
            let want = (cap + cap / 2).max(cap + len).min(self.quad_limit);
            if !self.grow(gpu, want) { return None; }
            reservation = Span::reserve(&mut self.ranges, len, old);
        }
        let (span, extra) = match reservation {
            Some(pair) => pair,
            None if old.len == self.ranges.used && len <= self.ranges.capacity => {
                (Span { at: old.at.min(self.ranges.capacity - len), len }, Span::default())
            }
            None => return None,
        };
        let size = wgpu::BufferSize::new(len as u64 * 16).unwrap();
        let _scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        // Slot pops draw from the free stack or slots recycled inside this
        // batch. A section edited in place needs no metadata change.
        for &s in self.slots.iter().rev().take(slots) { self.pages.mark(s); }
        for e in puts {
            if let SceneEvent::Put(n, _) = e && let Some(g) = self.nodes.get(n) {
                for p in &g.parts { self.pages.mark(p.slot); }
            }
        }
        let dst = if self.pages.reserve(gpu, &self.sections) {
            gpu.queue.write_buffer_with(&self.quads, span.at as u64 * 16, size)
        } else { None };
        let Some(dst) = dst else {
            self.ranges.free(extra.at, extra.len);
            self.pending.backoff = RETRY_DELAY;
            return None;
        };
        if reservation.is_none() { self.ranges = span.alone(self.ranges.capacity); }
        Some((span, dst))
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
        let (kept, mut dst) = if count == 0 {
            (Span::default(), None)
        } else {
            let Some((run, dst)) = self.stage(gpu, count as u32, old, slots, puts) else { return false };
            (run, Some(dst))
        };
        let mut first = kept.at;
        for e in puts {
            let SceneEvent::Put(n, parts) = e else { unreachable!() };
            if !self.pending.is_empty() { self.pending.cancel(*n); }
            if let Some(prev) = self.nodes.remove(n) {
                let freed = batch || prev.parts.len() > slots || old.len == 0 || kept.at != old.at || kept.len < old.len;
                self.release(prev, if batch { Span::default() } else { kept });
                if freed { self.pending.wake(); }
            }
            let mut out = NodeGpu { parts: Vec::with_capacity(parts.len()) };
            for (sy, m) in parts {
                if m.quads.is_empty() { continue; }
                let b: &[u8] = bytemuck::cast_slice(&m.quads);
                let offset = (first - kept.at) as usize * 16;
                dst.as_mut().unwrap().slice(offset..offset + b.len()).copy_from_slice(b);
                let slot = self.slot(*n, *sy);
                out.parts.push(Part { sy: *sy, slot, first, start: m.start, sunlit: m.sunlit });
                first += m.quads.len() as u32;
            }
            self.nodes.insert(*n, out);
        }
        debug_assert_eq!(first - kept.at, kept.len);
        true
    }

    fn put_section(&mut self, gpu: &Gpu, node: Node, sy: i32, m: &SectionMesh) -> bool {
        let Some(n) = self.nodes.get(&node) else { return true };
        let prev = n.parts.iter().position(|p| p.sy == sy);
        let old = prev.map(|i| n.parts[i].span()).unwrap_or_default();
        let kept = if m.quads.is_empty() {
            Span::default()
        } else {
            if prev.is_none() && self.slots.is_empty() { return false; }
            let Ok(len) = u32::try_from(m.quads.len()) else { return false };
            let Some((run, mut dst)) = self.stage(gpu, len, old, usize::from(prev.is_none()), &[]) else { return false };
            dst.slice(..).copy_from_slice(bytemuck::cast_slice(&m.quads));
            run
        };
        if let Some(i) = prev {
            let parts = &mut self.nodes.get_mut(&node).unwrap().parts;
            if kept.len == 0 {
                self.slots.push(parts.remove(i).slot);
            } else {
                // Both slot and origin are unchanged; no metadata upload.
                let p = &mut parts[i];
                p.first = kept.at;
                p.start = m.start;
                p.sunlit = m.sunlit;
            }
            self.free_except(old, kept);
            if kept.at != old.at || kept.len < old.len { self.pending.wake(); }
        } else if kept.len != 0 {
            let slot = self.slot(node, sy);
            self.nodes.get_mut(&node).unwrap().parts.push(Part { sy, slot, first: kept.at, start: m.start, sunlit: m.sunlit });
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
            SceneEvent::PutSection(n, sy, m) => {
                if self.put_section(gpu, *n, *sy, m) { return true; }
                (*n, Some(*sy))
            }
            SceneEvent::Drop(n) => {
                if let Some(old) = self.nodes.remove(n) {
                    self.release(old, Span::default());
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
        while !events.as_slice().is_empty() {
            // Keep the 8 MiB / 128 node upload path. If slots or a contiguous
            // range are scarce, try independently with each node's own space.
            let (mut n, mut count, mut slots) = (0, 0, 0);
            for e in events.as_slice().iter().take(128) {
                let SceneEvent::Put(_, parts) = e else { break };
                let (len, needed) = requirements(parts);
                if count + len > 1 << 19 || slots + needed > self.slots.len() { break; }
                slots += needed;
                n += 1;
                count += len;
            }
            if n > 1 && count > 0 && self.put(gpu, &events.as_slice()[..n], count, slots) {
                events.nth(n - 1);
            } else {
                for e in events.by_ref().take(n.max(1)) {
                    let e = self.pending.newer(e);
                    self.single(gpu, e, false);
                }
            }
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
        if !changed { return; }
        self.stale = true;
        if self.pending.is_empty() { self.pending.backoff = 0; }
        if std::mem::take(&mut self.pending.changed_near) { self.caves.invalidate(); }
        self.stats.clipped = !self.pending.is_empty() || self.batch_data.clipped;
    }
}
