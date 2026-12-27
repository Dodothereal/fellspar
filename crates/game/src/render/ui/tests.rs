use super::*;

#[test]
fn viewport_keeps_all_controls_and_round_trips_the_pointer() {
    for (w, h) in [(1, 1), (640, 360), (960, 540), (800, 900), (1024, 768), (1280, 720), (1600, 900), (1920, 1080), (3440, 1440), (3840, 2160)] {
        let px = vec2(w as f32, h as f32);
        let mut last = 0.0;
        for zoom in 14..=30 {
            let (scale, size) = viewport(px, zoom as f32 / 20.0);
            assert!(scale >= last && scale > 0.0);
            assert!(size.x >= 1280.0 && size.y >= 850.0, "{size:?}");
            assert!((size * scale - px).abs().max_element() < 0.001);
            last = scale;
        }
    }
    for (w, h) in [(1280, 720), (1600, 900), (1920, 1080), (3840, 2160)] {
        let (_, size) = viewport(vec2(w as f32, h as f32), 1.0);
        assert!(size.abs_diff_eq(vec2(1920.0, 1080.0), 0.001));
    }
}

#[test]
fn every_printable_character_survives_fractional_scales() {
    for face in [Face::Body, Face::Bold, Face::Display] {
        for px in [5.0, 8.5, 9.0, 10.5, 11.0, 12.5, 14.0, 16.0, 17.5, 19.0, 22.0, 23.5, 28.0, 38.0, 59.5, 118.0] {
            let strike = Strike::new(face, px);
            for c in ' '..='~' {
                let (metrics, mask) = strike.rasterize(c);
                assert_eq!(mask.len(), metrics.width * metrics.height);
                assert_eq!(metrics.advance_width, strike.advance(c));
                assert!(metrics.advance_width > 0.0);
                assert_eq!(mask.iter().any(|a| *a > 0), c != ' ', "{face:?} {px} {c}");
                if px >= 9.0 {
                    assert!(mask.iter().all(|&a| a == 255 || a == 0));
                    assert!(metrics.advance_width >= metrics.width as f32 + 1.0);
                }
                if c.is_ascii_digit() {
                    assert_eq!(metrics.advance_width, strike.advance('0'));
                }
            }
        }
    }
}

#[test]
fn faces_have_distinct_weights_and_letter_widths() {
    let ink = |f| Strike::new(f, 32.0).rasterize('H').1.into_iter().filter(|&p| p > 0).count();
    assert!(ink(Face::Body) < ink(Face::Bold));
    assert!(ink(Face::Bold) < ink(Face::Display));
    let body = Strike::new(Face::Body, 22.0);
    assert_ne!(body.rasterize('0').1, body.rasterize('O').1);
    assert_eq!(body.rasterize('\u{10ffff}').1, body.rasterize('?').1);
    assert!(body.advance('i') < body.advance('n'));
    assert!(body.advance('n') < body.advance('m'));
}

#[test]
fn labels_fit_their_controls_at_every_supported_scale() {
    for (face, size, room, label) in [
        (Face::Body, 20.0, 528.0, "Match the display refresh rate to prevent tearing."),
        (Face::Body, 19.0, 142.0, "Use or place"),
        (Face::Bold, 18.0, 66.0, "Space"),
        (Face::Bold, 26.0, 202.0, "New world"),
    ] {
        for n in 58..=255 {
            let scale = n as f32 * 0.01;
            let strike = Strike::new(face, (size * scale * 2.0).round() * 0.5);
            let width = label.chars().map(|c| strike.advance(c)).sum::<f32>() / scale;
            assert!(width <= room, "{label} is {width} at scale {scale}");
        }
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn rendered_controls_and_fallback_text() {
    use wgpu::{TextureFormat, TextureUsages};
    let (gpu, _) = Gpu::new(None).unwrap();
    let (art, _) = crate::render::upload_materials(&gpu);
    let fmt = TextureFormat::Rgba8UnormSrgb;
    let mut ui = Ui::new(&gpu, fmt, &art);
    let size = vec2(1920.0, 1080.0);
    let r = Rect::new(100.0, 100.0, 480.0, 48.0);
    ui.begin(size, 1.0, 0.0);
    ui.mouse = Pointer { at: r.mid(), pressed: true, down: true, ..Default::default() };
    let clip = ui.push_clip(Rect::new(0.0, 0.0, r.x, r.y));
    assert!(!ui.button(&gpu, r, "Clipped", true));
    ui.pop_clip(clip);
    assert!(!ui.button(&gpu, r, "Disabled", false));
    assert_eq!(ui.slider(&gpu, r, "Interface size", "100%", 0.5), Some(0.5));
    assert!(!ui.toggle(&gpu, r, "Already captured", false));
    ui.mouse.pressed = false;
    ui.mouse.at.x = r.x + r.w + 100.0;
    ui.begin(size, 1.5, 0.0);
    assert_eq!(ui.scale, 1.0);
    assert_eq!(ui.slider(&gpu, r, "Interface size", "150%", 1.0), Some(1.0));
    ui.mouse.down = false;
    ui.begin(size, 1.5, 0.0);
    assert!(ui.scale > 1.0);
    assert!(ui.active.is_none());

    ui.begin(size, 1.0, 0.0);
    ui.rect(Rect::new(0.0, 0.0, size.x, size.y), ink::NIGHT);
    ui.panel(Rect::new(48.0, 40.0, 1824.0, 1000.0));
    ui.mouse.at = r.mid();
    ui.button(&gpu, r, "Focused", true);
    ui.slider(&gpu, Rect { y: 170.0, ..r }, "Horizon", "8.2 km", 0.35);
    ui.toggle(&gpu, Rect { y: 240.0, ..r }, "Full screen", true);
    for (i, face) in [Face::Body, Face::Bold, Face::Display].iter().enumerate() {
        let sample = "Hello, Grünwald! 0123456789";
        assert!(ui.fallback_font(*face, 'ü').is_some());
        assert!(ui.fallback_font(*face, 'G').is_none());
        let at = vec2(640.0, 90.0 + i as f32 * 60.0);
        let expected = ui.width(*face, 36.0, sample);
        let w = ui.text(&gpu, *face, 36.0, at, ink::TYPE, sample);
        assert_eq!(w, expected);
        assert_eq!(w, ui.width(*face, 36.0, sample));
        let before = ui.items.quads.len();
        let clip = ui.push_clip(Rect::new(0.0, 0.0, 1.0, 1.0));
        assert_eq!(w, ui.text(&gpu, *face, 36.0, at + Vec2::ONE, ink::LINE, sample));
        assert_eq!(ui.items.quads.len(), before, "cached glyphs still honour the new clip");
        ui.pop_clip(clip);
    }
    let sample = "Fellspar   Satchel   World   Settings   Make 5   Shadows    0123456789";
    for (i, px) in
        [8.0, 9.5, 10.0, 11.5, 12.5, 14.0, 15.0, 16.0, 16.5, 17.0, 18.0, 19.0, 19.5, 20.0, 21.0, 22.0, 24.0, 26.0, 28.0, 30.0].into_iter().enumerate()
    {
        let y = 320.0 + i as f32 * 34.0;
        ui.text(&gpu, Face::Body, px, vec2(90.0, y), ink::TYPE, sample);
        ui.text(&gpu, Face::Bold, px, vec2(1080.0, y), ink::TYPE, "Make 5   Controls 12   x86   Power");
    }
    ui.mouse.at = size - Vec2::ONE;
    ui.tip(vec![("Fellspar Pick".to_owned(), ink::PAPER), ("300 of 800 uses left".to_owned(), ink::MUTED)]);
    let t = gpu.target("test", 1920, 1080, fmt, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    ui.finish(&gpu, &mut enc, &view(&t));
    gpu.queue.submit([enc.finish()]);
    let pixels = crate::render::read_pixels(&gpu, &t);
    let check = |x: usize, y: usize, ink: Ink| {
        let rgb = &pixels[(y * 1920 + x) * 4..][..3];
        assert!(rgb.iter().zip(ink.0.to_le_bytes()).all(|(&a, b)| a.abs_diff(b) <= 1));
    };
    check(98, 120, ink::PAPER);
    check(100, 120, ink::LINE);
    check(62, 120, ink::BASE);
    let at = |x: usize, y: usize| &pixels[(y * 1920 + x) * 4..][..3];
    let face = at(112, 120);
    assert!(face[0] >= face[1] && face[1] >= face[2], "neutral stone button");
    assert!(at(112, 103)[0] > face[0] && at(112, 144)[0] < face[0], "top-lit rim");
    assert!((113..200).any(|x| at(x, 120) != face), "the key has grain");
    if let Ok(path) = std::env::var("FELLSPAR_UI_SHEET") {
        crate::save_png(&path, 1920, 1080, &pixels);
    }
}
