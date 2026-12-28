//! Avoid allocating and faulting in a fresh Metal staging buffer for every
//! flight update. Never wait for the GPU or depend on a successful remap.
use super::*;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

const BYTES: u64 = 1 << 20; // Streamer's normal per-frame upload budget.

struct Chunk {
    buffer: wgpu::Buffer,
    ready: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct Staging {
    chunks: Vec<Chunk>,
    pub(super) first: bool,
}

fn fill(mut dst: wgpu::WriteOnly<'_, [u8]>, puts: &[SceneEvent]) {
    if let [SceneEvent::PutSection(_, _, m)] = puts {
        dst.copy_from_slice(bytemuck::cast_slice(&m.quads));
        return;
    }
    let mut at = 0;
    for e in puts {
        let SceneEvent::Put(_, parts) = e else { unreachable!() };
        for (_, m) in parts {
            let b: &[u8] = bytemuck::cast_slice(&m.quads);
            dst.slice(at..at + b.len()).copy_from_slice(b);
            at += b.len();
        }
    }
    debug_assert_eq!(at, dst.len());
}

impl Staging {
    #[cfg(test)]
    pub(super) fn ready_count(&self) -> usize {
        self.chunks.iter().filter(|c| c.ready.load(Ordering::Acquire)).count()
    }

    fn available(&mut self, gpu: &Gpu) -> Option<&Chunk> {
        if let Some(i) = self.chunks.iter().position(|c| c.ready.load(Ordering::Acquire)) {
            return Some(&self.chunks[i]);
        }
        if self.chunks.len() >= 2 { return None; }
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("streamed quads"),
            size: BYTES,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        if pollster::block_on(scope.pop()).is_some() { return None; }
        self.chunks.push(Chunk { buffer, ready: Arc::new(AtomicBool::new(true)) });
        self.chunks.last()
    }

    pub(super) fn write(&mut self, gpu: &Gpu, quads: &wgpu::Buffer, span: Span, puts: &[SceneEvent]) -> bool {
        let offset = span.at as u64 * 16;
        let size = span.len as u64 * 16;
        // A separate submission only pays off for larger transfers. Bound
        // it to one per apply, even for a whole view or a fragmented heap.
        if cfg!(target_os = "macos") && std::mem::take(&mut self.first)
            && (256 << 10..=BYTES).contains(&size)
            && let Some(chunk) = self.available(gpu)
            && let Ok(mut dst) = chunk.buffer.get_mapped_range_mut(..size)
        {
            fill(dst.slice(..), puts);
            drop(dst);
            chunk.buffer.unmap();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.copy_buffer_to_buffer(&chunk.buffer, 0, quads, offset, size);
            let ready = chunk.ready.clone();
            ready.store(false, Ordering::Relaxed);
            if gpu.queue.submit([enc.finish()]).is_none() { return false; }
            // The callback owns only a flag. A failed remap retires this
            // chunk until the next reset, just like a permanently busy one.
            chunk.buffer.map_async(wgpu::MapMode::Write, .., move |r| {
                ready.store(r.is_ok(), Ordering::Release);
            });
            return true;
        }
        let Some(mut dst) = gpu.queue.write_buffer_with(quads, offset, wgpu::BufferSize::new(size).unwrap()) else { return false };
        fill(dst.slice(..), puts);
        true
    }
}
