use super::*;
use crate::render::ui::Pointer;
use crate::render::{Quality, Renderer};

/// Exercise the same hit testing as the game with synthetic save rows. No
/// filesystem operations or real save names are involved, even for deletion.
#[test]
#[ignore = "requires a wgpu adapter"]
fn offscreen_menu_clicks() {
    let (gpu, _) = Gpu::new(None).expect("GPU");
    let fmt = wgpu::TextureFormat::Rgba8UnormSrgb;
    let renderer = Renderer::new(gpu, fmt, 64, 64, Quality::default());
    let gpu = &renderer.gpu;
    let mut ui = Ui::new(gpu, fmt, &renderer.albedo);
    let list: Vec<_> = (0..10).map(|i| (format!("World {i}"), "Wander  /  Surface  /  Day 789  /  Seed -1234567890123456789".to_owned())).collect();
    for (px, zoom) in [(vec2(1280.0, 850.0), 1.5), (vec2(1920.0, 1080.0), 1.0), (vec2(1024.0, 576.0), 1.0), (vec2(720.0, 460.0), 1.5)] {
        let start = |ui: &mut Ui, x, y| {
            ui.mouse = Pointer::default();
            ui.begin(px, zoom, 0.0);
            ui.mouse.at = ui.size * 0.5 + vec2(x, y);
            ui.mouse.pressed = true;
        };
        start(&mut ui, 0.0, 0.0);
        ui.mouse.at.y = ui.size.y * 0.48;
        assert!(matches!(title_screen(&mut ui, gpu, None, 0.0), Pick::New));
        ui.captured = false;
        assert!(matches!(title_screen(&mut ui, gpu, Some("Meadow"), 0.0), Pick::Continue));

        let mut f = Form::default();
        start(&mut ui, 200.0, 88.0);
        new_world(&mut ui, gpu, &mut f);
        start(&mut ui, 125.0, 270.0);
        assert!(matches!(new_world(&mut ui, gpu, &mut f), Pick::Create { mode: Mode::Shape, .. }));

        let mut scroll = 0.0;
        start(&mut ui, 330.0, -207.0);
        assert!(matches!(worlds(&mut ui, gpu, &list, &mut scroll, None, false), Pick::Remove(0)));
        start(&mut ui, 330.0, -207.0);
        assert!(matches!(worlds(&mut ui, gpu, &list, &mut scroll, Some(0), false), Pick::Worlds));
        start(&mut ui, 180.0, -207.0);
        assert!(matches!(worlds(&mut ui, gpu, &list, &mut scroll, Some(0), false), Pick::Remove(0)));
        start(&mut ui, 0.0, 209.0);
        ui.mouse.wheel = -100.0;
        assert!(matches!(worlds(&mut ui, gpu, &list, &mut scroll, None, false), Pick::Open(9)));
        start(&mut ui, 330.0, -290.0);
        scroll = 80.0;
        assert!(matches!(worlds(&mut ui, gpu, &list, &mut scroll, Some(0), false), Pick::None));

        start(&mut ui, 479.0, -180.0);
        ui.mouse.down = true;
        scroll = 0.0;
        worlds(&mut ui, gpu, &list, &mut scroll, None, false);
        assert!(scroll < 0.01, "grabbing the scroll thumb must not jump");
        ui.mouse.pressed = false;
        ui.mouse.at.y += 52.0;
        ui.begin(px, zoom, 0.0);
        worlds(&mut ui, gpu, &list, &mut scroll, None, false);
        assert!(scroll > 100.0 && scroll < 110.0);

        let mut prefs = Settings { fullscreen: true, ..Default::default() };
        let change = |ui: &mut Ui, prefs: &mut Settings, x, y| {
            start(ui, x, y);
            assert!(!settings(ui, gpu, prefs, ""));
        };
        change(&mut ui, &mut prefs, 175.0, -150.0);
        assert!(prefs.magnification > 5.0 && prefs.zoom == 1.0);
        change(&mut ui, &mut prefs, -420.0, 10.0);
        assert_eq!(prefs.quality().reflections, 1);
        change(&mut ui, &mut prefs, -330.0, 95.0);
        assert!(!prefs.quality().sunbeams && prefs.quality().bloom);
        change(&mut ui, &mut prefs, -550.0, 95.0);
        assert!(!prefs.quality().sunbeams && !prefs.quality().bloom);
        change(&mut ui, &mut prefs, -300.0, 260.0);
        assert!(prefs.wildlife > 70);
        change(&mut ui, &mut prefs, -100.0, 95.0);
        assert!(!prefs.bob && prefs.hand_motion == 1.0);
        change(&mut ui, &mut prefs, 100.0, 95.0);
        change(&mut ui, &mut prefs, -420.0, 177.0);
        assert!((0.4..0.6).contains(&prefs.hand_motion) && prefs.particles < 0.75);
        let hand_motion = prefs.hand_motion;
        assert_eq!((prefs.effects, prefs.ambience), (1.0, 1.0));
        change(&mut ui, &mut prefs, -100.0, 177.0);
        assert!((0.4..0.6).contains(&prefs.effects) && prefs.ambience == 1.0);
        let effects = prefs.effects;
        change(&mut ui, &mut prefs, 12.0, 177.0);
        assert_eq!((prefs.effects, prefs.ambience, prefs.hand_motion), (effects, 0.0, hand_motion));
        assert_eq!((prefs.volume, prefs.music), (0.8, 0.55));
        change(&mut ui, &mut prefs, -12.0, 262.0);
        change(&mut ui, &mut prefs, 12.0, 262.0);
        assert_eq!((prefs.volume, prefs.music, prefs.effects, prefs.ambience), (1.0, 0.0, effects, 0.0));
        change(&mut ui, &mut prefs, 420.0, 10.0);
        assert!(prefs.frame_limit > 0);
        change(&mut ui, &mut prefs, 545.0, -232.0);
        assert!(prefs.auto_fps > 0 && prefs.scale == 1.0);
        let target = prefs.auto_fps;
        change(&mut ui, &mut prefs, 290.0, -232.0);
        assert!(prefs.scale < 1.0 && prefs.auto_fps == target);
        change(&mut ui, &mut prefs, 185.0, 348.0);
        assert!(prefs.night_fill > 0.8 && prefs.brightness == 1.0);
        change(&mut ui, &mut prefs, -28.0, 348.0);
        assert!(prefs.brightness > 1.4);
        start(&mut ui, 282.0, 262.0);
        assert!(!settings(&mut ui, gpu, &mut prefs, ""));
        assert!(!prefs.show_fps);
        start(&mut ui, -400.0, 348.0);
        assert!(!settings(&mut ui, gpu, &mut prefs, ""));
        assert_eq!(prefs, Settings { fullscreen: true, ..Settings::default() });
        start(&mut ui, 430.0, 348.0);
        assert!(settings(&mut ui, gpu, &mut prefs, ""));
    }
}
