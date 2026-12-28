//! Keep every setting and its explanation visible, even at maximum UI zoom.
use super::*;
use crate::play::settings::{AUTO_FPS, FRAME_CAPS};

const PAD: f32 = 36.0;
const GAP: f32 = 18.0;
const HEIGHT: f32 = 784.0;

fn width(size: Vec2) -> f32 {
    (size.x - 32.0).min(1476.0)
}

fn control(r: Rect, col: usize, row: usize) -> Rect {
    let width = (r.w - 2.0 * (PAD + GAP)) / 3.0;
    let x = r.x + PAD + col as f32 * (width + GAP);
    if row == 7 {
        Rect::new(x, r.y + 704.0, width, 56.0)
    } else {
        Rect::new(x, r.y + 128.0 + row as f32 * 82.0, width, 46.0)
    }
}

fn split_controls(row: Rect) -> [Rect; 2] {
    let w = (row.w - 10.0) * 0.5;
    [Rect { w, ..row }, Rect { x: row.x + w + 10.0, w, ..row }]
}

fn percent(ui: &mut Ui, gpu: &Gpu, r: Rect, label: &str, value: &mut f32) {
    if let Some(v) = ui.slider(gpu, r, label, &format!("{:.0}%", *value * 100.0), *value) {
        *value = v;
    }
}

// Unlimited is the rightmost stop. Keep an exact custom FPS value until dragged.
fn frame_position(limit: u32) -> f32 {
    if limit == 0 { return 1.0; }
    let nearest = (0..FRAME_CAPS.len()).min_by_key(|&i| FRAME_CAPS[i].abs_diff(limit)).unwrap();
    nearest as f32 / FRAME_CAPS.len() as f32
}

fn frame_limit(pos: f32) -> u32 {
    FRAME_CAPS.get((pos * FRAME_CAPS.len() as f32).round() as usize).copied().unwrap_or(0)
}

/// Returns `true` when the player is finished.
pub fn settings(ui: &mut Ui, gpu: &Gpu, s: &mut Settings, name: &str) -> bool {
    let r = panel(ui, width(ui.size), HEIGHT);
    heading(ui, gpu, r, "Settings", name);
    let row = |col, i| control(r, col, i);
    let reflection_hint = ["Reflect only the sky in water.", "Reflect what is on screen.", "Mirror nearby land in water."];
    let groups = [
        ("World", [
            "How far the landscape extends.",
            "Draw every block in this range.",
            "Sharper edges at higher levels.",
            reflection_hint[s.reflections as usize],
            "Glow and underwater light rays.",
            "Adjust dust and sparks.",
            "Limit natural creature spawns.",
        ]),
        ("Controls and sound", [
            "Widen or narrow the view.",
            "Hold Z to zoom in during play.",
            "Adjust mouse sensitivity.",
            "Move the mouse up to look down.",
            "Set camera bob and hand sway.",
            "Steps and strikes / wind and rain.",
            "Master adjusts all sounds.",
        ]),
        ("Display", [
            "Auto adjusts scale to target FPS.",
            "Reduce shimmer on distant blocks.",
            "Match the display refresh rate.",
            "Cap the frame rate during play.",
            "F11 also switches this mode.",
            "Resize menus and the HUD.",
            "Show the frame rate during play.",
        ]),
    ];
    for (col, (title, hints)) in groups.into_iter().enumerate() {
        ui.text(gpu, Face::Bold, 22.0, vec2(row(col, 0).x + 2.0, r.y + 98.0), ink::RUST, title);
        for (i, hint) in hints.into_iter().enumerate() {
            let b = row(col, i);
            ui.text(gpu, Face::Body, 20.0, vec2(b.x + 6.0, b.y + b.h + 3.0), ink::NOTE, hint);
        }
    }

    let km = s.horizon / 1000.0;
    if let Some(v) = ui.slider(gpu, row(0, 0), "Horizon", &format!("{km:.1} km"), ((s.horizon / 512.0).log2() / 6.0) as f32) {
        s.horizon = 512.0 * 2f64.powf((v as f64 * 12.0).round() / 2.0);
    }
    if let Some(v) = ui.slider(gpu, row(0, 1), "Full detail", &format!("{:.0} blocks", s.detail * 32.0), ((s.detail - 4.0) / 16.0) as f32) {
        s.detail = (4.0 + v as f64 * 16.0).round();
    }
    if let Some(v) = ui.slider(gpu, row(0, 2), "Shadows", ["Off", "Soft", "Clear", "Fine"][s.shadows as usize], s.shadows as f32 / 3.0) {
        s.shadows = (v * 3.0).round() as u8;
    }
    if let Some(v) = ui.slider(gpu, row(0, 3), "Reflections", ["Sky", "Screen", "World"][s.reflections as usize], s.reflections as f32 / 2.0) {
        s.reflections = (v * 2.0).round() as u8;
    }
    let [bloom, sunbeams] = split_controls(row(0, 4));
    if ui.toggle(gpu, bloom, "Bloom", s.bloom) {
        s.bloom = !s.bloom;
    }
    if ui.toggle(gpu, sunbeams, "Sunbeams", s.sunbeams) {
        s.sunbeams = !s.sunbeams;
    }
    percent(ui, gpu, row(0, 5), "Particles", &mut s.particles);
    if let Some(v) = ui.slider(gpu, row(0, 6), "Wildlife", &s.wildlife.to_string(), s.wildlife as f32 / 140.0) {
        s.wildlife = (v * 140.0).round() as u32;
    }

    if let Some(v) = ui.slider(gpu, row(1, 0), "Field of view", &format!("{:.0}", s.fov), (s.fov - 50.0) / 60.0) {
        s.fov = (50.0 + v * 60.0).round();
    }
    if let Some(v) = ui.slider(gpu, row(1, 1), "Magnification", &format!("{:.1}x", s.magnification), (s.magnification - 1.5) / 6.5) {
        s.magnification = 1.5 + (v * 13.0).round() * 0.5;
    }
    if let Some(v) = ui.slider(gpu, row(1, 2), "Look speed", &format!("{:.2}", s.sensitivity), (s.sensitivity - 0.1) / 2.9) {
        s.sensitivity = ((0.1 + v * 2.9) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(1, 3), "Invert vertical look", s.invert) {
        s.invert = !s.invert;
    }
    let [bob, hand] = split_controls(row(1, 4));
    if ui.toggle(gpu, bob, "Bob", s.bob) {
        s.bob = !s.bob;
    }
    percent(ui, gpu, hand, "Hand sway", &mut s.hand_motion);
    let [effects, ambience] = split_controls(row(1, 5));
    percent(ui, gpu, effects, "Effects", &mut s.effects);
    percent(ui, gpu, ambience, "Ambience", &mut s.ambience);
    let [volume, music] = split_controls(row(1, 6));
    percent(ui, gpu, volume, "Master", &mut s.volume);
    percent(ui, gpu, music, "Music", &mut s.music);

    let [scale, auto] = split_controls(row(2, 0));
    if let Some(v) = ui.slider(gpu, scale, "Scale", &format!("{:.0}%", s.scale * 100.0), s.scale - 0.5) {
        s.scale = ((0.5 + v) * 20.0).round() / 20.0;
    }
    let target = if s.auto_fps == 0 { "Off".to_owned() } else { s.auto_fps.to_string() };
    let step = (0..AUTO_FPS.len()).min_by_key(|&i| AUTO_FPS[i].abs_diff(s.auto_fps)).unwrap();
    let steps = (AUTO_FPS.len() - 1) as f32;
    if let Some(v) = ui.slider(gpu, auto, "Auto FPS", &target, step as f32 / steps) {
        s.auto_fps = AUTO_FPS[(v * steps).round() as usize];
    }
    if ui.toggle(gpu, row(2, 1), "Smooth edges", s.smoothing) {
        s.smoothing = !s.smoothing;
    }
    if ui.toggle(gpu, row(2, 2), "Vertical sync", s.vsync) {
        s.vsync = !s.vsync;
    }
    let cap = if s.frame_limit == 0 { "Unlimited".to_owned() } else { format!("{} FPS", s.frame_limit) };
    if let Some(v) = ui.slider(gpu, row(2, 3), "Frame limit", &cap, frame_position(s.frame_limit)) {
        s.frame_limit = frame_limit(v);
    }
    if ui.toggle(gpu, row(2, 4), "Full screen", s.fullscreen) {
        s.fullscreen = !s.fullscreen;
    }
    if let Some(v) = ui.slider(gpu, row(2, 5), "Interface size", &format!("{:.0}%", s.zoom * 100.0), (s.zoom - 0.7) / 0.8) {
        s.zoom = ((0.7 + v * 0.8) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(2, 6), "Show FPS", s.show_fps) {
        s.show_fps = !s.show_fps;
    }

    let [brightness, night] = split_controls(row(1, 7));
    if let Some(v) = ui.slider(gpu, brightness, "Brightness", &format!("{:.0}%", s.brightness * 100.0), (s.brightness.log2() + 1.0) * 0.5) {
        s.brightness = ((v * 2.0 - 1.0).exp2() * 20.0).round() / 20.0;
    }
    percent(ui, gpu, night, "Night light", &mut s.night_fill);
    if ui.button(gpu, row(0, 7), "Defaults", true) {
        *s = Settings { fullscreen: s.fullscreen, ..Settings::default() };
    }
    action(ui, gpu, row(2, 7), "Done", true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_caps_have_distinct_stops_and_unlimited_is_last() {
        assert!(FRAME_CAPS.windows(2).all(|pair| pair[0] < pair[1]));
        for &fps in FRAME_CAPS {
            assert_eq!(frame_limit(frame_position(fps)), fps);
        }
        assert_eq!(frame_limit(frame_position(59)), 60);
        assert_eq!(frame_position(0), 1.0);
        assert_eq!(frame_limit(1.0), 0);
    }

    #[test]
    fn settings_fit_the_logical_viewport_and_keep_the_existing_click_targets() {
        for size in [vec2(1280.0, 850.0), vec2(1400.5, 875.0), vec2(1920.0, 1080.0), vec2(2560.0, 1080.0)] {
            let r = panel_bounds(size, width(size), HEIGHT);
            assert!(r.x >= 16.0 && r.y >= 52.0);
            assert!(r.x + r.w <= size.x - 16.0 && r.y + r.h + 6.0 <= size.y);
            for col in 0..3 {
                for i in 0..8 {
                    let b = control(r, col, i);
                    assert!(b.x >= r.x + PAD && b.x + b.w <= r.x + r.w - PAD + 0.01);
                    assert!(b.y >= r.y + 128.0 && b.y + b.h <= r.y + r.h - 24.0);
                    if i < 7 {
                        assert!(b.y + b.h + 23.0 < control(r, col, i + 1).y, "room for the hint");
                    }
                    if col < 2 {
                        assert!(b.x + b.w < control(r, col + 1, i).x);
                    }
                }
            }
            for i in 4..=7 {
                let [left, right] = split_controls(control(r, 1, i));
                assert!(left.w >= 185.0 && left.x + left.w < right.x);
            }
            for (col, row, x, y) in [(2, 6, 282.0, 262.0), (0, 7, -400.0, 348.0), (1, 7, 185.0, 348.0), (2, 7, 430.0, 348.0)] {
                assert!(control(r, col, row).has(size * 0.5 + vec2(x, y)));
            }
        }
    }
}
