//! Rendering without a window: screenshots and benchmarks.

use crate::render::actors::Stage;
use crate::render::gpu::Gpu;
use crate::render::{Quality, Renderer, Scene, read_pixels};
use fellspar_core::stream::{StreamConfig, Streamer};
use fellspar_core::world::World;
use fellspar_core::worldgen::Dimension;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Studio {
    pub world: World,
    pub stream: Streamer,
    pub renderer: Renderer,
    pub target: wgpu::Texture,
    pub size: (u32, u32),
    pub stage: Stage,
    /// Milliseconds the last frame spent on streaming.
    pub streamed: f32,
}

impl Studio {
    pub fn new(seed: u64, w: u32, h: u32, config: StreamConfig, quality: Quality) -> Studio {
        Self::in_dimension(seed, Dimension::Surface, w, h, config, quality)
    }

    pub fn in_dimension(seed: u64, dimension: Dimension, w: u32, h: u32, config: StreamConfig, quality: Quality) -> Studio {
        let (gpu, _) = Gpu::new(None).expect("GPU");
        let fmt = wgpu::TextureFormat::Rgba8UnormSrgb;
        let renderer = Renderer::new(gpu, fmt, w, h, quality);
        let target = renderer.gpu.target("shot", w, h, fmt, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let world = World::in_dimension(seed, dimension);
        let stream = Streamer::new(config, world.generator.clone(), Arc::new(|_| 0));
        Studio { world, stream, renderer, target, size: (w, h), stage: Stage::default(), streamed: 0.0 }
    }

    /// Stream until everything around the eye is on the GPU.
    pub fn settle(&mut self, scene: &Scene) -> Duration {
        let t = Instant::now();
        loop {
            self.stream.update(&mut self.world, scene.eye.x, scene.eye.z);
            if self.stream.settled() {
                self.stream.update(&mut self.world, scene.eye.x, scene.eye.z);
                return t.elapsed();
            }
            assert!(t.elapsed() < Duration::from_secs(120), "world never finished loading");
            std::thread::sleep(Duration::from_micros(300));
        }
    }

    pub fn frame(&mut self, scene: &Scene) {
        let t = Instant::now();
        self.stream.update(&mut self.world, scene.eye.x, scene.eye.z);
        self.streamed = t.elapsed().as_secs_f32() * 1e3;
        let events = std::mem::take(&mut self.stream.events);
        let v = self.target.create_view(&Default::default());
        let frame = self.renderer.render(scene, &self.stream, events, &self.stage, &v);
        self.renderer.submit(frame);
    }

    pub fn wait(&self) {
        let _ = self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Render enough frames for temporal smoothing to converge, then save.
    pub fn shoot(&mut self, scene: &Scene, path: &str) {
        self.settle(scene);
        self.renderer.cut();
        let mut s = scene.in_world(&self.world);
        for i in 0..40 {
            s.clock = scene.clock + i as f32 / 240.0;
            self.frame(&s);
        }
        let px = read_pixels(&self.renderer.gpu, &self.target);
        crate::save_png(path, self.size.0, self.size.1, &px);
    }
}

#[cfg(test)]
mod tests;
