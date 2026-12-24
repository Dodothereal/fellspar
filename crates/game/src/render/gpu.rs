//! Device setup and small helpers.

use std::sync::Arc;
use winit::window::Window;

pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub timestamps: bool,
    /// Shaders may use 16-bit floats, which halves what vertices write out.
    pub half: bool,
    pub name: String,
}

impl Gpu {
    /// Open the best GPU, optionally one that can present to `window`.
    pub fn new(window: Option<Arc<Window>>) -> Result<(Gpu, Option<wgpu::Surface<'static>>), String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = match window {
            Some(w) => Some(instance.create_surface(w).map_err(|e| format!("cannot draw to the window: {e}"))?),
            None => None,
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface.as_ref(),
            ..Default::default()
        }))
        .map_err(|e| format!("no usable GPU: {e}"))?;
        let have = adapter.features();
        let timestamps = have.contains(wgpu::Features::TIMESTAMP_QUERY);
        let mut features = wgpu::Features::empty();
        if timestamps {
            features |= wgpu::Features::TIMESTAMP_QUERY;
        }
        if have.contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE) {
            features |= wgpu::Features::RG11B10UFLOAT_RENDERABLE;
        }
        let half = have.contains(wgpu::Features::SHADER_F16);
        if half {
            features |= wgpu::Features::SHADER_F16;
        }
        let top = adapter.limits();
        let mut limits = wgpu::Limits::default();
        limits.max_storage_buffer_binding_size = top.max_storage_buffer_binding_size.min(1 << 30);
        limits.max_buffer_size = top.max_buffer_size.min(1 << 30);
        limits.max_texture_array_layers = top.max_texture_array_layers.min(1024);
        limits.max_texture_dimension_2d = top.max_texture_dimension_2d;
        limits.max_storage_buffers_per_shader_stage = top.max_storage_buffers_per_shader_stage.min(8);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("fellspar"),
            required_features: features,
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| format!("cannot open the GPU: {e}"))?;
        let info = adapter.get_info();
        Ok((Gpu { name: format!("{} ({:?})", info.name, info.backend), adapter, device, queue, timestamps, half }, surface))
    }

    pub fn shader(&self, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(parts.concat().into()) })
    }

    pub fn buffer(&self, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
    }

    pub fn target(&self, label: &str, w: u32, h: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
}

pub fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

/// Hands out ranges of a large buffer, merging neighbours when freed.
pub struct Ranges {
    /// Free ranges sorted by offset.
    free: Vec<(u32, u32)>,
    pub used: u32,
    pub capacity: u32,
}

impl Ranges {
    pub fn new(capacity: u32) -> Ranges {
        Ranges { free: vec![(0, capacity)], used: 0, capacity }
    }

    pub fn alloc(&mut self, n: u32) -> Option<u32> {
        // Best fit keeps large holes available for large meshes.
        let i = self.free.iter().enumerate().filter(|(_, r)| r.1 >= n).min_by_key(|(_, r)| r.1)?.0;
        let (at, len) = self.free[i];
        if len == n {
            self.free.remove(i);
        } else {
            self.free[i] = (at + n, len - n);
        }
        self.used += n;
        Some(at)
    }

    pub fn free(&mut self, at: u32, n: u32) {
        if n == 0 {
            return;
        }
        self.used -= n;
        let i = self.free.partition_point(|r| r.0 < at);
        self.free.insert(i, (at, n));
        if i + 1 < self.free.len() && at + n == self.free[i + 1].0 {
            self.free[i].1 += self.free[i + 1].1;
            self.free.remove(i + 1);
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == self.free[i].0 {
            self.free[i - 1].1 += self.free[i].1;
            self.free.remove(i);
        }
    }

    /// Extend the managed space after the backing buffer grew.
    pub fn grow(&mut self, capacity: u32) {
        let old = self.capacity;
        self.capacity = capacity;
        self.used += capacity - old;
        self.free(old, capacity - old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_never_overlap_and_merge_back() {
        let mut r = Ranges::new(10_000);
        let mut live: Vec<(u32, u32)> = vec![];
        let mut h = 9u32;
        for _ in 0..5000 {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if h >> 31 == 0 || live.is_empty() {
                let n = 1 + (h >> 8) % 200;
                if let Some(at) = r.alloc(n) {
                    assert!(live.iter().all(|&(a, m)| at + n <= a || a + m <= at));
                    live.push((at, n));
                }
            } else {
                let (a, n) = live.swap_remove((h >> 8) as usize % live.len());
                r.free(a, n);
            }
        }
        for (a, n) in live {
            r.free(a, n);
        }
        assert_eq!(r.free, vec![(0, 10_000)]);
        assert_eq!(r.used, 0);
        r.grow(12_000);
        assert_eq!(r.free, vec![(0, 12_000)]);
    }
}
