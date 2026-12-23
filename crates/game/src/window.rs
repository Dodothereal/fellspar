//! The real window: events in, frames out.

use crate::audio::Audio;
use crate::play::game::Game;
use crate::play::settings::{Settings, home};
use crate::render::gpu::Gpu;
use glam::vec2;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    game: Game,
    last: Instant,
    grabbed: bool,
    focused: bool,
    vsync: bool,
    fullscreen: bool,
}

#[derive(Default)]
struct App {
    live: Option<Live>,
    failed: Option<String>,
    /// Close by itself after this many seconds, for smoke tests.
    limit: Option<f32>,
    started: Option<Instant>,
    frames: u32,
}

/// Open the window and run until the player quits.
pub fn run(limit: Option<f32>) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Poll);
    let mut app = App { limit, ..Default::default() };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    if let (Some(_), Some(t)) = (app.limit, app.started) {
        println!("{} frames in {:.1} s", app.frames, t.elapsed().as_secs_f32());
    }
    app.failed.map_or(Ok(()), Err)
}

fn present_mode(surface: &wgpu::Surface, adapter: &wgpu::Adapter, vsync: bool) -> wgpu::PresentMode {
    if vsync {
        return wgpu::PresentMode::Fifo;
    }
    let have = surface.get_capabilities(adapter).present_modes;
    [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox].into_iter().find(|m| have.contains(m)).unwrap_or(wgpu::PresentMode::Fifo)
}

impl Live {
    fn open(events: &ActiveEventLoop) -> Result<Live, String> {
        let root = home();
        let settings = Settings::load(&root);
        let attrs = Window::default_attributes().with_title("Fellspar").with_inner_size(winit::dpi::LogicalSize::new(1440.0, 860.0)).with_min_inner_size(winit::dpi::LogicalSize::new(720.0, 460.0));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let size = window.inner_size();
        let (gpu, surface) = Gpu::new(Some(window.clone()))?;
        let surface = surface.expect("a window was given");
        let mut config = surface.get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1)).ok_or("this GPU cannot draw to the window")?;
        let caps = surface.get_capabilities(&gpu.adapter);
        if let Some(f) = caps.formats.iter().find(|f| f.has_srgb_suffix()) {
            config.format = *f;
        }
        config.present_mode = present_mode(&surface, &gpu.adapter, settings.vsync);
        config.desired_maximum_frame_latency = 2;
        surface.configure(&gpu.device, &config);
        let vsync = settings.vsync;
        let game = Game::new(gpu, config.format, (config.width, config.height), settings, root, Audio::open());
        Ok(Live { window, surface, config, game, last: Instant::now(), grabbed: false, focused: true, vsync, fullscreen: false })
    }

    fn configure(&self) {
        self.surface.configure(&self.game.renderer.gpu.device, &self.config);
    }

    /// Hide and lock the pointer while looking around.
    fn grab(&mut self) {
        let want = self.focused && !self.game.wants_pointer();
        if want == self.grabbed {
            return;
        }
        self.grabbed = want;
        if want {
            let _ = self.window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            // Reappear in the middle, not wherever it was hidden.
            let _ = self.window.set_cursor_position(winit::dpi::PhysicalPosition::new(self.config.width as f64 * 0.5, self.config.height as f64 * 0.5));
        }
        self.window.set_cursor_visible(!want);
    }

    fn draw(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        if self.game.settings.vsync != self.vsync {
            self.vsync = self.game.settings.vsync;
            self.config.present_mode = present_mode(&self.surface, &self.game.renderer.gpu.adapter, self.vsync);
            self.configure();
        }
        if self.game.settings.fullscreen != self.fullscreen {
            self.fullscreen = self.game.settings.fullscreen;
            self.window.set_fullscreen(self.fullscreen.then_some(Fullscreen::Borderless(None)));
        }
        self.grab();
        use wgpu::CurrentSurfaceTexture as C;
        let (frame, stale) = match self.surface.get_current_texture() {
            C::Success(t) => (t, false),
            C::Suboptimal(t) => (t, true),
            C::Outdated | C::Lost => {
                self.configure();
                return;
            }
            // Hidden or busy: try again on the next pass.
            _ => {
                std::thread::sleep(std::time::Duration::from_millis(8));
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        self.game.frame(dt, &view);
        self.window.pre_present_notify();
        self.game.renderer.gpu.queue.present(frame);
        if stale {
            self.configure();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.live.is_none() {
            match Live::open(events) {
                Ok(l) => {
                    self.live = Some(l);
                    self.started = Some(Instant::now());
                }
                Err(e) => {
                    self.failed = Some(e);
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        let input = &mut l.game.input;
        match e {
            WindowEvent::CloseRequested => {
                l.game.shut_down();
                events.exit();
            }
            WindowEvent::Resized(s) => {
                if s.width > 0 && s.height > 0 {
                    (l.config.width, l.config.height) = (s.width, s.height);
                    l.configure();
                    l.game.resize(s.width, s.height);
                }
            }
            WindowEvent::Focused(f) => {
                l.focused = f;
                if !f {
                    input.release_all();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    if event.repeat {
                        input.repeat(k);
                    } else {
                        input.key(k, down);
                    }
                    if down && k == KeyCode::F11 && !event.repeat {
                        l.game.settings.fullscreen = !l.game.settings.fullscreen;
                    }
                }
                if event.state == ElementState::Pressed {
                    // Shortcuts are not typing.
                    let command = l.game.input.down(KeyCode::SuperLeft) || l.game.input.down(KeyCode::ControlLeft);
                    if let (Some(t), false) = (&event.text, command) {
                        l.game.input.text.push_str(t);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => input.cursor = vec2(position.x as f32, position.y as f32),
            WindowEvent::MouseInput { state, button, .. } => {
                let i = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    _ => return,
                };
                input.button(i, state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                input.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
            }
            WindowEvent::RedrawRequested => {
                l.draw();
                self.frames += 1;
                let over = self.limit.zip(self.started).is_some_and(|(s, t)| t.elapsed().as_secs_f32() > s);
                if l.game.quit || over {
                    l.game.shut_down();
                    events.exit();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) {
        if let (Some(l), DeviceEvent::MouseMotion { delta }) = (&mut self.live, e) {
            if l.grabbed {
                l.game.input.look += vec2(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(l) = &self.live {
            l.window.request_redraw();
        }
    }
}
