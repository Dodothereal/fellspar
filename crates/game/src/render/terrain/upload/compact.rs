//! Last resort for an individual mesh that cannot fit in any one hole.
use super::*;

// Scratch holds the mesh being replaced (if any) plus a sliding window
// of at most 4 MiB. No need to duplicate the entire terrain buffer.
const WINDOW: u32 = 1 << 18;

#[derive(Default)]
pub(super) enum Pass {
    #[default]
    Available,
    Used,
    Deferred,
}

enum Transfer { Save, Restore }

fn moves(live: &[&mut Part], replaced: &[&mut Part], window: u32, mut copy: impl FnMut(Transfer, Span, u32)) {
    // Keep the previous version intact until even the incoming mesh's
    // staging allocation succeeds. Its sections need not start adjacent.
    let mut saved = window;
    for p in replaced {
        copy(Transfer::Save, p.span(), saved);
        saved += p.span().len;
    }

    // Pack towards zero in source order. Each write ends before the next
    // unread quad, even when the source and destination overlap. Coalesce
    // neighbouring sections so command count scales with holes.
    let mut next = 0;
    for run in live.chunk_by(|a, b| a.span().end() == b.first) {
        let mut at = run[0].first;
        let end = run.last().unwrap().span().end();
        if at == next { next = end; continue; }
        debug_assert!(at > next && window > 0);
        while at < end {
            let len = (end - at).min(window);
            copy(Transfer::Save, Span { at, len }, 0);
            copy(Transfer::Restore, Span { at: next, len }, 0);
            next += len;
            at += len;
        }
    }
    if saved > window {
        copy(Transfer::Restore, Span { at: next, len: saved - window }, window);
    }
}

impl Terrain {
    /// Return the relocated old mesh, now adjacent to all remaining space.
    /// A failed subsequent upload can still draw this entire committed scene.
    pub(super) fn compact(&mut self, gpu: &Gpu, (node, sy): Key, old: u32) -> Option<Span> {
        if self.pending.backoff != 0 { return None; }
        if !matches!(self.pending.compaction, Pass::Available) {
            // This upload is feasible. Wake it even if no more drops arrive.
            self.pending.compaction = Pass::Deferred;
            return None;
        }

        let mut live = Vec::new();
        let mut replaced = Vec::new();
        for (&n, g) in &mut self.nodes {
            for p in &mut g.parts {
                if n == node && sy.is_none_or(|y| y == p.sy) { replaced.push(p); } else { live.push(p); }
            }
        }
        debug_assert_eq!(old, replaced.iter().map(|p| p.span().len).sum::<u32>());
        live.sort_unstable_by_key(|p| p.first);
        let kept = self.ranges.used - old;
        let window = kept.min(WINDOW);
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let scratch = gpu.buffer("terrain compaction", (window + old) as u64 * 16,
            wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST);
        if pollster::block_on(scope.pop()).is_some() {
            self.pending.backoff = RETRY_DELAY;
            return None;
        }

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        moves(&live, &replaced, window, |direction, span, offset| {
            let (at, temp, bytes) = (span.at as u64 * 16, offset as u64 * 16, span.len as u64 * 16);
            match direction {
                Transfer::Save => enc.copy_buffer_to_buffer(&self.quads, at, &scratch, temp, bytes),
                Transfer::Restore => enc.copy_buffer_to_buffer(&scratch, temp, &self.quads, at, bytes),
            }
        });
        // Submit earlier queued quad writes before the copies, and the next
        // upload after them. No section slots or pending page views move.
        if gpu.queue.submit([enc.finish()]).is_none() {
            self.pending.backoff = RETRY_DELAY;
            return None;
        }
        let mut next = 0;
        for p in live.into_iter().chain(replaced) {
            p.first = next;
            next += p.span().len;
        }
        debug_assert_eq!(next, self.ranges.used);
        self.ranges = Span { at: 0, len: next }.alone(self.ranges.capacity);
        self.pending.compaction = Pass::Used;
        self.stale = true;
        Some(Span { at: kept, len: old })
    }
}

#[test]
fn overlapping_moves_match_a_snapshot_for_every_eight_quad_layout() {
    // Each address can be free, live, or part of the old mesh. Force
    // multi-window copies and a replacement in reverse section order.
    let mut start = [1; GROUPS + 1];
    start[0] = 0;
    for layout in 0..3usize.pow(8) {
        let mut parts: [Part; 8] = std::array::from_fn(|i| Part {
            first: i as u32, slot: i as u32, sy: 0, start, sunlit: true, bounds: Default::default(),
        });
        let mut pattern = layout;
        let mut live = Vec::new();
        let mut replaced = Vec::new();
        for p in &mut parts {
            match pattern % 3 {
                1 => live.push(p),
                2 => replaced.push(p),
                _ => {}
            }
            pattern /= 3;
        }
        replaced.reverse();
        let expected: Vec<_> = live.iter().chain(&replaced).map(|p| p.first + 1).collect();
        let window = live.len().min(2);
        let mut scratch = vec![0; window + replaced.len()];
        let mut data = [1u32, 2, 3, 4, 5, 6, 7, 8];
        moves(&live, &replaced, window as u32, |direction, span, offset| {
            let quads = &mut data[span.at as usize..span.end() as usize];
            let temp = &mut scratch[offset as usize..(offset + span.len) as usize];
            match direction {
                Transfer::Save => temp.copy_from_slice(quads),
                Transfer::Restore => quads.copy_from_slice(temp),
            }
        });
        assert_eq!(&data[..expected.len()], expected.as_slice(), "layout {layout}");
    }
}
