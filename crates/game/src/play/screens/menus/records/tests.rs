use super::*;
use crate::render::ui::{Pointer, Strike};
use fellspar_core::{player::Player, world::World};
use glam::DVec3;

#[test]
fn shelf_order_and_type_fit_at_small_scales() {
    let r = panel_bounds(vec2(1280.0, 850.0), SIZE.x, SIZE.y);
    assert!(r.x >= 0.0 && r.y + r.h <= 850.0);
    assert!((0..SHELVES.len()).flat_map(tracks).eq(0..DISCS.len()));
    for (i, d) in DISCS.iter().enumerate() {
        assert!(tracks(shelf(i)).contains(&i));
        if d.gate.is_some() { assert_eq!(shelf(i), 2); }
    }
    // Both editions of the bank, including the two extra travelling songs.
    for count in 7..=10 {
        let mut bottom = r.y + 174.0;
        for offset in 0..count {
            let b = row(r, offset, count);
            assert!((b.y - bottom).abs() < 0.001 && b.h >= 51.0);
            bottom = b.y + b.h;
        }
        assert!((bottom - (r.y + 684.0)).abs() < 0.001);
    }
    for scale in std::iter::once(460.0 / 850.0).chain((54..=300).map(|p| p as f32 * 0.01)) {
        let check = |face, size: f32, text: &str, room: f32| {
            let px = (size * scale * 2.0_f32).round() * 0.5;
            let strike = Strike::new(face, px);
            let width = text.chars().map(|c| strike.advance(c)).sum::<f32>() / scale;
            assert!(width <= room, "{text} needs {width} of {room} at {scale}");
        };
        check(Face::Display, 38.0, "Gramophone", 268.0);
        check(Face::Bold, 22.0, "24 / 24 collected", 226.0);
        check(Face::Body, 21.0, "Keeps playing within 32 blocks.", 382.0);
        for (name, _) in SHELVES { check(Face::Bold, 23.0, name, 166.0); }
        let bounds = |face, size: f32| {
            let px = (size * scale * 2.0_f32).round() * 0.5;
            let strike = Strike::new(face, px);
            let (cap, _) = strike.rasterize('H');
            let (desc, _) = strike.rasterize('g');
            ((px * 0.84 - 0.5 - cap.height as f32) / scale, (px * 0.84 + 0.5 - desc.ymin as f32) / scale)
        };
        for count in 7..=10 {
            let b = row(r, 0, count);
            let (top, bottom) = bounds(Face::Bold, 23.0);
            let (_, desc) = bounds(Face::Body, caption_size(b));
            assert!(b.h * 0.5 + TITLE_Y + top > 2.0, "title touches the rim at {scale}");
            assert!(TITLE_Y + bottom < CAPTION_Y, "title reaches the caption at {scale}");
            assert!(CAPTION_Y + desc < b.h * 0.5 - 2.0, "caption touches the rim at {scale}");
        }
        for (i, d) in DISCS.iter().enumerate() {
            check(Face::Display, 35.0, d.title, 560.0);
            check(Face::Bold, 23.0, d.title, 348.0);
            check(Face::Body, 22.0, d.title, 362.0);
            check(Face::Body, 20.0, d.caption, 348.0);
            check(Face::Body, 21.0, &duration(d.seconds), 64.0);
            check(Face::Body, 22.0, &detail(i, true), 560.0);
            if d.gate.is_some() { check(Face::Body, 22.0, &detail(i, false), 560.0); }
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn offscreen_records_and_controls() {
    use crate::render::{Quality, Renderer};
    use RecordAction::{Close, None, Select, Stop, Toggle};
    let (gpu, _) = Gpu::new(Option::None).expect("GPU");
    let fmt = wgpu::TextureFormat::Rgba8UnormSrgb;
    let renderer = Renderer::new(gpu, fmt, 64, 64, Quality::default());
    let gpu = &renderer.gpu;
    let mut ui = Ui::new(gpu, fmt, &renderer.albedo);
    let mut sim = Sim::new(World::new(67), Player::new(DVec3::ZERO, Mode::Wander));
    let keeper = DISCS.iter().position(|d| d.gate.is_some()).unwrap();
    let last = DISCS.len() - 1;
    for (w, h) in [(720, 460), (1280, 850), (1920, 1080)] {
        let px = vec2(w as f32, h as f32);
        ui.begin(px, 1.5, 0.0);
        let r = panel_bounds(ui.size, SIZE.x, SIZE.y);
        let [prev, play, stop, next] = transport(r);
        let mut hit = |i, live, b: Rect, mode| {
            sim.player.mode = mode;
            ui.mouse = Pointer::default();
            ui.begin(px, 1.5, 1.0);
            ui.mouse.at = (b.mid() * ui.scale).round() / ui.scale;
            ui.mouse.pressed = true;
            let pick = records(&mut ui, gpu, &sim, i, live, 1.0);
            assert!(ui.queued_quads() < 8000, "{} quads", ui.queued_quads());
            pick
        };
        let idle = Option::None;
        for i in 0..DISCS.len() {
            let page = tracks(shelf(i));
            let b = row(r, i - page.start, page.len());
            assert_eq!(hit(page.start, Some(0), b, Mode::Wander), Select(i));
        }
        for page in 0..SHELVES.len() {
            let from = tracks((page + 1) % SHELVES.len()).start;
            assert_eq!(hit(from, idle, tab(r, page), Mode::Wander), Select(tracks(page).start));
        }
        assert_eq!(hit(0, idle, prev, Mode::Wander), Select(last));
        assert_eq!(hit(last, idle, next, Mode::Wander), Select(0));
        assert_eq!(hit(0, idle, play, Mode::Wander), Toggle);
        assert_eq!(hit(0, idle, stop, Mode::Wander), None);
        assert_eq!(hit(keeper, Some(0), play, Mode::Wander), None);
        assert_eq!(hit(keeper, Some(0), on_air(r), Mode::Wander), Select(0));
        assert_eq!(hit(keeper, Some(0), stop, Mode::Wander), Stop);
        assert_eq!(hit(keeper, Some(0), play, Mode::Shape), Toggle);
        assert_eq!(hit(keeper, Some(0), close(r), Mode::Shape), Close);

        if let Some(out) = std::env::var_os("FELLSPAR_RECORD_SHOTS") {
            let target = gpu.target("records", w, h, fmt, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
            let view = target.create_view(&Default::default());
            for (name, i, live, mode) in [
                ("idle", 0, idle, Mode::Wander), ("browse", 8, Some(0), Mode::Wander),
                ("locked", 20, Some(8), Mode::Wander), ("playing", 21, Some(21), Mode::Shape),
            ] {
                sim.player.mode = mode;
                ui.mouse = Pointer::default();
                ui.begin(px, 1.5, 0.0);
                records(&mut ui, gpu, &sim, i, live, 1.25);
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                ui.finish(gpu, &mut enc, &view);
                gpu.queue.submit([enc.finish()]);
                let bytes = crate::render::read_pixels(gpu, &target);
                let path = std::path::Path::new(&out).join(format!("{name}-{w}.png"));
                crate::save_png(path.to_str().unwrap(), w, h, &bytes);
            }
        }
    }
}
