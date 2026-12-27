//! The real window: events in, frames out.

use crate::audio::Audio;
use crate::play::game::{Game, Screen};
use crate::play::settings::{Settings, home};
use crate::render::gpu::Gpu;
use glam::vec2;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    game: Game,
    last: Instant,
    deadline: Option<(Duration, Instant)>,
    grabbed: bool,
    focused: bool,
    occluded: bool,
    vsync: bool,
    fullscreen: FullscreenState,
}

/// Keep simulation time on the actual acquisition clock. The limiter
/// instead advances its own deadlines so a small wake-up delay doesn't
/// reduce the requested rate on every subsequent frame.
fn next_deadline(previous: Option<(Duration, Instant)>, now: Instant, interval: Option<Duration>) -> Option<(Duration, Instant)> {
    let interval = interval?;
    let anchor = match previous {
        Some((old, due)) if old == interval && due <= now && now - due < interval => due,
        // A forced early redraw, changed cap or a long stall starts a new cadence.
        _ => now,
    };
    Some((interval, anchor + interval))
}

#[derive(Default)]
struct FullscreenState {
    requested: bool,
    pending: Option<Instant>,
}

impl FullscreenState {
    /// OS title-bar controls and F11 can both switch the window mode. Let
    /// an outstanding native transition finish before adopting its result.
    fn sync(&mut self, preference: &mut bool, native: bool, now: Instant) -> Option<bool> {
        if *preference != self.requested {
            self.requested = *preference;
            self.pending = Some(now + Duration::from_secs(2));
            return Some(*preference);
        }
        if native == self.requested || self.pending.is_none_or(|until| now >= until) {
            self.pending = None;
            self.requested = native;
            *preference = native;
        }
        None
    }
}

#[derive(Default)]
struct App {
    live: Option<Live>,
    exit: ExitState,
    /// Close by itself after this many seconds, for smoke tests.
    limit: Option<f32>,
    started: Option<Instant>,
    frames: u32,
}

#[derive(Default, Debug, PartialEq, Eq)]
enum ExitState {
    #[default]
    Running,
    Closed,
    Failed(String),
}

impl ExitState {
    /// Only a vetoed request can leave the game running for another attempt.
    fn request(&mut self, checkpoint: impl FnOnce() -> bool) -> bool {
        if *self == Self::Running && checkpoint() {
            *self = Self::Closed;
        }
        *self != Self::Running
    }

    /// Destruction and loop exit cannot be cancelled. Record even a failed
    /// attempt so a second notification cannot rewrite the last good save.
    fn finish(&mut self, checkpoint: impl FnOnce() -> bool) {
        if !self.request(checkpoint) {
            let message = "Fellspar is already closing. The final world save failed.";
            // AppKit may terminate the process without returning from run_app.
            eprintln!("{message}");
            *self = Self::Failed(message.into());
        }
    }
}

/// Open the window and run until the player quits.
pub fn run(limit: Option<f32>) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Poll);
    let mut app = App { limit, ..Default::default() };
    let result = events.run_app(&mut app);
    app.finish();
    result.map_err(|e| e.to_string())?;
    if let (Some(_), Some(t)) = (app.limit, app.started) {
        println!("{} frames in {:.1} s", app.frames, t.elapsed().as_secs_f32());
    }
    match app.exit {
        ExitState::Failed(e) => Err(e),
        _ => Ok(()),
    }
}

fn present_mode(surface: &wgpu::Surface, adapter: &wgpu::Adapter, vsync: bool) -> wgpu::PresentMode {
    if vsync {
        return wgpu::PresentMode::Fifo;
    }
    let have = surface.get_capabilities(adapter).present_modes;
    [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox].into_iter().find(|m| have.contains(m)).unwrap_or(wgpu::PresentMode::Fifo)
}

fn refresh_limit(window: &Window, mode: wgpu::PresentMode) -> Option<f32> {
    if mode != wgpu::PresentMode::Fifo { return None; }
    let rate = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).filter(|&hz| hz > 0);
    Some(rate.unwrap_or(60_000) as f32 * 0.001)
}

impl Live {
    fn open(events: &ActiveEventLoop) -> Result<Live, String> {
        let root = home();
        let settings = Settings::load(&root);
        let attrs = Window::default_attributes().with_title("Fellspar").with_inner_size(winit::dpi::LogicalSize::new(1440.0, 860.0)).with_min_inner_size(winit::dpi::LogicalSize::new(720.0, 460.0));
        #[cfg(not(target_os = "macos"))]
        let attrs = attrs.with_window_icon(winit::window::Icon::from_rgba(crate::mark::icon(64), 64, 64).ok());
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
        let mut game = Game::new(gpu, config.format, (config.width, config.height), settings, root, Audio::open());
        game.refresh_hz = refresh_limit(&window, config.present_mode);
        Ok(Live { window, surface, config, game, last: Instant::now(), deadline: None, grabbed: false, focused: true, occluded: false, vsync, fullscreen: FullscreenState::default() })
    }

    fn configure(&mut self) {
        self.game.refresh_hz = refresh_limit(&self.window, self.config.present_mode);
        self.surface.configure(&self.game.renderer.gpu.device, &self.config);
    }

    /// Hide and lock the pointer while looking around.
    fn grab(&mut self) {
        let want = self.focused && !self.occluded && !self.game.wants_pointer();
        if want == self.grabbed {
            return;
        }
        self.grabbed = want;
        if want {
            let _ = self.window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            // Opening a menu can recenter the pointer. Switching apps must not.
            if self.focused && !self.occluded {
                let _ = self.window.set_cursor_position(winit::dpi::PhysicalPosition::new(self.config.width as f64 * 0.5, self.config.height as f64 * 0.5));
            }
        }
        self.window.set_cursor_visible(!want);
    }

    fn draw(&mut self) -> bool {
        if self.game.settings.vsync != self.vsync {
            self.vsync = self.game.settings.vsync;
            self.config.present_mode = present_mode(&self.surface, &self.game.renderer.gpu.adapter, self.vsync);
            self.configure();
        }
        if let Some(full) = self.fullscreen.sync(&mut self.game.settings.fullscreen, self.window.fullscreen().is_some(), Instant::now()) {
            self.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        }
        self.grab();
        use wgpu::CurrentSurfaceTexture as C;
        let (frame, stale) = match self.surface.get_current_texture() {
            C::Success(t) => (t, false),
            C::Suboptimal(t) => (t, true),
            C::Outdated | C::Lost => {
                self.configure();
                return false;
            }
            // Hidden or busy: try again on the next pass.
            _ => {
                std::thread::sleep(std::time::Duration::from_millis(8));
                return false;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        // Include time waiting for the drawable and any skipped acquisitions.
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.game.frame(dt, &view);
        self.window.pre_present_notify();
        self.game.renderer.gpu.queue.present(frame);
        let interval = frame_interval(self.game.screen, self.game.settings.frame_limit);
        self.deadline = next_deadline(self.deadline, now, interval);
        if stale {
            self.configure();
        }
        true
    }
}

impl App {
    fn request_exit(&mut self, events: &ActiveEventLoop) {
        let Some(l) = &mut self.live else { return };
        if self.exit.request(|| l.game.shut_down()) {
            events.exit();
        } else {
            // The player can retry. An expired timer must not retry every frame.
            self.limit = None;
            l.grab();
            l.window.request_redraw();
        }
    }

    fn finish(&mut self) {
        // macOS Quit (including Command-Q and the Dock) can skip CloseRequested.
        // Game::shut_down joins the pending autosave before writing the last tick.
        if let Some(l) = &mut self.live {
            self.exit.finish(|| l.game.shut_down());
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.live.is_none() && self.exit == ExitState::Running {
            match Live::open(events) {
                Ok(l) => {
                    self.live = Some(l);
                    self.started = Some(Instant::now());
                }
                Err(e) => {
                    self.exit = ExitState::Failed(e);
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        // winit can still deliver queued redraws after events.exit().
        if self.exit != ExitState::Running || id != l.window.id() {
            return;
        }
        // Wake a paced menu immediately on a click or keystroke. A held
        // button and a moving cursor can use the regular menu cadence.
        if matches!(e, WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }) {
            if !l.focused || l.occluded {
                return;
            }
            if wake_on_input(l.game.screen, l.game.settings.frame_limit) {
                l.window.request_redraw();
            }
        }
        let input = &mut l.game.input;
        match e {
            WindowEvent::CloseRequested => self.request_exit(events),
            WindowEvent::Destroyed => {
                self.finish();
                events.exit();
            }
            WindowEvent::Resized(s) => {
                if s.width > 0 && s.height > 0 {
                    (l.config.width, l.config.height) = (s.width, s.height);
                    l.configure();
                    l.game.resize(s.width, s.height);
                }
            }
            WindowEvent::Moved(_) => l.game.refresh_hz = refresh_limit(&l.window, l.config.present_mode),
            WindowEvent::Occluded(hidden) => {
                l.occluded = hidden;
                l.last = Instant::now();
                l.deadline = None;
                if hidden {
                    l.game.lost_focus();
                } else {
                    l.window.request_redraw();
                }
                l.grab();
            }
            WindowEvent::Focused(f) => {
                l.focused = f;
                l.last = Instant::now();
                l.deadline = None;
                if !f {
                    l.game.lost_focus();
                }
                l.grab();
                let active = f || self.limit.is_some();
                events.set_control_flow(if active { ControlFlow::Poll } else { ControlFlow::Wait });
                l.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    let k = input.shortcut(k, &event.key_without_modifiers(), down);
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
                    let command = [KeyCode::SuperLeft, KeyCode::SuperRight, KeyCode::ControlLeft, KeyCode::ControlRight]
                        .iter().any(|k| l.game.input.down(*k));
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
                if !l.occluded && l.draw() {
                    self.frames += 1;
                }
                let over = self.limit.zip(self.started).is_some_and(|(s, t)| t.elapsed().as_secs_f32() > s);
                if l.game.quit || over {
                    self.request_exit(events);
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) {
        if let (Some(l), DeviceEvent::MouseMotion { delta }) = (&mut self.live, e)
            && self.exit == ExitState::Running && l.grabbed && l.focused {
            l.game.input.look += vec2(delta.0 as f32, delta.1 as f32);
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.exit != ExitState::Running {
            return;
        }
        let Some(l) = &mut self.live else { return };
        if !keep_drawing(l.focused, l.occluded, self.limit) {
            if let Some((limit, start)) = self.limit.zip(self.started) {
                let remaining = limit - start.elapsed().as_secs_f32();
                if remaining > 0.0 {
                    events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f32(remaining.min(10.0))));
                } else {
                    self.request_exit(events);
                }
            } else {
                events.set_control_flow(ControlFlow::Wait);
            }
            return;
        }
        if let Some((_, next)) = l.deadline && Instant::now() < next {
            events.set_control_flow(ControlFlow::WaitUntil(next));
            return;
        }
        events.set_control_flow(ControlFlow::Poll);
        l.window.request_redraw();
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.finish();
    }
}

/// A timed window smoke test can launch without keyboard focus. Let it
/// exercise presentation without taking focus or accepting background
/// input. A hidden surface should always sleep until it becomes visible.
fn keep_drawing(focused: bool, hidden: bool, limit: Option<f32>) -> bool {
    !hidden && (focused || limit.is_some())
}

#[test]
fn a_visible_timed_test_can_draw_without_taking_focus() {
    assert!(keep_drawing(true, false, None));
    assert!(!keep_drawing(false, false, None));
    assert!(keep_drawing(false, false, Some(3.0)));
    for focused in [false, true] {
        for limit in [None, Some(3.0)] {
            assert!(!keep_drawing(focused, true, limit));
        }
    }
}

// A capped frame should not leave a click sitting in an interactive menu
// while the pointer is already moving to the next slot.
fn wake_on_input(screen: Screen, limit: u32) -> bool {
    screen != Screen::Play && frame_interval(screen, limit).is_some()
}

fn frame_interval(screen: Screen, limit: u32) -> Option<Duration> {
    if limit > 0 && !matches!(screen, Screen::Arriving | Screen::ReadFailure) {
        let minimum = Duration::from_secs_f64(1.0 / limit as f64);
        Some(minimum.max(menu_interval(screen).unwrap_or_default()))
    } else {
        menu_interval(screen)
    }
}

/// No artificial wait in gameplay, inventory or loading. The title still
/// pans at 60 Hz. A paused world only needs to respond to the pointer.
fn menu_interval(screen: Screen) -> Option<Duration> {
    let hz = match screen {
        Screen::Title | Screen::Worlds | Screen::NewWorld | Screen::Settings(_) => 60,
        Screen::Pause | Screen::ReadFailure | Screen::Guide(_) | Screen::Atlas | Screen::Waystones(_) | Screen::Fallen => 30,
        _ => return None,
    };
    Some(Duration::from_secs_f64(1.0 / hz as f64))
}

#[test]
fn gameplay_and_loading_are_never_paced_by_menu_timers() {
    for s in [Screen::Play, Screen::Satchel, Screen::Machine((1, 2, 3)), Screen::Arriving, Screen::Console] {
        assert_eq!(menu_interval(s), None);
    }
    assert!(menu_interval(Screen::Pause) > menu_interval(Screen::Title));
}

#[test]
fn caps_are_optional_and_never_delay_streaming() {
    assert_eq!(frame_interval(Screen::Play, 0), None);
    assert_eq!(frame_interval(Screen::Play, 100), Some(Duration::from_millis(10)));
    assert_eq!(frame_interval(Screen::Arriving, 30), None);
    assert_eq!(frame_interval(Screen::Pause, 144), menu_interval(Screen::Pause));
}

#[test]
fn input_wakes_interactive_screens_even_at_a_low_cap() {
    for screen in [Screen::Satchel, Screen::Machine((1, 2, 3)), Screen::Console, Screen::Pause] {
        assert!(wake_on_input(screen, 15));
    }
    assert!(!wake_on_input(Screen::Play, 15));
    assert!(!wake_on_input(Screen::Arriving, 15));
}

#[test]
fn delayed_wakes_keep_their_cadence_without_a_backlog_after_stalls() {
    let start = Instant::now();
    let interval = frame_interval(Screen::Play, 240).unwrap();
    let mut due = next_deadline(None, start, Some(interval));
    for i in 1..=240 {
        let wake = start + interval * i + Duration::from_micros(500);
        due = next_deadline(due, wake, Some(interval));
        assert_eq!(due.unwrap().1, start + interval * (i + 1));
    }
    let late = start + Duration::from_secs(2);
    let rebased = next_deadline(due, late, Some(interval));
    assert_eq!(rebased.unwrap().1, late + interval);
    let changed = next_deadline(rebased, late, Some(2 * interval));
    assert_eq!(changed.unwrap().1, late + 2 * interval);
    assert_eq!(next_deadline(changed, late, None), None);
}

#[test]
fn native_and_requested_fullscreen_changes_stay_in_sync() {
    let mut mode = FullscreenState::default();
    let mut full = false;
    let t = Instant::now();
    assert_eq!(mode.sync(&mut full, true, t), None);
    assert!(full);
    full = false;
    assert_eq!(mode.sync(&mut full, true, t), Some(false));
    assert_eq!(mode.sync(&mut full, true, t), None);
    assert!(!full);
    assert_eq!(mode.sync(&mut full, false, t), None);
    assert_eq!(mode.sync(&mut full, true, t), None);
    assert!(full);
    full = false;
    assert_eq!(mode.sync(&mut full, true, t), Some(false));
    assert_eq!(mode.sync(&mut full, true, t + Duration::from_secs(3)), None);
    assert!(full, "recover from a rejected request");
}

#[test]
fn failed_close_can_be_retried_but_success_is_final() {
    let mut exit = ExitState::Running;
    assert!(!exit.request(|| false));
    assert_eq!(exit, ExitState::Running);
    assert!(exit.request(|| true));
    assert!(exit.request(|| panic!("duplicate close")));
    exit.finish(|| panic!("destroyed after close"));
    exit.finish(|| panic!("loop exit after close"));
    assert_eq!(exit, ExitState::Closed);
}

#[test]
fn failed_terminal_save_is_not_retried_during_teardown() {
    let mut exit = ExitState::Running;
    exit.finish(|| false);
    exit.finish(|| panic!("a second save could overwrite the last good checkpoint"));
    assert!(matches!(exit, ExitState::Failed(_)));
}

#[test]
fn native_quit_joins_autosave_and_restores_the_final_tick() {
    use crate::play::session::Session;
    use fellspar_core::player::Mode;
    use std::fs;

    let dir = std::env::temp_dir().join(format!("fellspar-quit-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let settings = Settings { detail: 4.0, horizon: 512.0, ..Default::default() };
    let mut world = Session::create(&dir, "Quit", 2026, Mode::Wander, &settings).unwrap();
    world.sim.tick = 100;
    world.sim.pin = Some((1, 2));
    world.start_autosave();
    world.sim.tick += 1;
    world.sim.pin = Some((3, 4));
    let mut exit = ExitState::Running;
    exit.finish(|| world.save().is_ok());
    assert_eq!(exit, ExitState::Closed);
    exit.finish(|| panic!("loop exit after destruction"));
    drop(world);

    let resumed = Session::open(&dir, &settings).unwrap();
    assert_eq!(resumed.sim.tick, 101);
    assert_eq!(resumed.sim.pin, Some((3, 4)));
    drop(resumed);
    fs::remove_dir_all(dir).unwrap();
}
