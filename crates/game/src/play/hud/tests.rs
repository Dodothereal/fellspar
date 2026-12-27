use super::*;
use crate::play::{input::Input, settings::Settings};
use crate::render::{Quality, Renderer, gpu::view, read_pixels};
use fellspar_core::{creature::Creature, item::Stack, player::MAX_BREATH, sim::Mining};
use glam::DVec3;
use wgpu::{TextureFormat, TextureUsages};
use winit::keyboard::KeyCode::*;

#[test]
#[ignore = "requires a wgpu adapter"]
fn rendered_belt_and_survival_feedback() {
    let (gpu, _) = Gpu::new(None).expect("GPU");
    println!("HUD on {}", gpu.name);
    let fmt = TextureFormat::Rgba8UnormSrgb;
    let renderer = Renderer::new(gpu, fmt, 64, 64, Quality::default());
    let gpu = &renderer.gpu;
    let mut ui = Ui::new(gpu, fmt, &renderer.albedo);
    let out = std::env::var_os("FELLSPAR_HUD_SHOTS").map(std::path::PathBuf::from);
    for (w, h) in [(960usize, 540usize), (1280, 720), (1920, 1080)] {
        let target = gpu.target("hud", w as u32, h as u32, fmt, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
        let mut render = |s: &Session, hud, t, name: &str| {
            ui.begin(vec2(w as f32, h as f32), 1.0, t);
            ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), Ink::rgb(0x989880));
            draw(&mut ui, gpu, s, hud, t);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            ui.finish(gpu, &mut enc, &view(&target));
            gpu.queue.submit([enc.finish()]);
            let px = read_pixels(gpu, &target);
            if let Some(dir) = &out && !name.is_empty() {
                let path = dir.join(format!("{name}-{h}.png"));
                crate::save_png(path.to_str().unwrap(), w as u32, h as u32, &px);
            }
            px
        };
        // A synthetic session without any vault or player files.
        let mut s = Session::backdrop(2026, &Settings::default());
        let background = render(&s, false, 0.0, "");
        assert!(background.as_chunks::<4>().0.iter().all(|c| c == &background[..4]));
        let pitch = w / 32;
        let x0 = (w - BELT * pitch) / 2;
        let pixel = |px: &[u8], x: usize, y: usize| {
            let at = (y * w + x) * 4;
            [px[at], px[at + 1], px[at + 2]]
        };
        let mut input = Input::default();
        for (i, key) in [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0].into_iter().enumerate() {
            input.key(key, true);
            s.sim.player.held = input.digit().unwrap();
            let px = render(&s, true, 0.0, "");
            // Measure the rendered strip, including its rim, against the
            // empty scene. No key legends should light up an empty slot.
            let y = h - pitch * 2 / 3;
            let width = (0..w).filter(|&x| pixel(&px, x, y) != pixel(&background, x, y)).count();
            assert!((0.30..=0.38).contains(&(width as f32 / w as f32)), "strip {width} on {w}");
            for j in 0..BELT {
                let x = x0 + j * pitch + pitch / 2;
                let top = h - pitch * 36 / 30;
                let bright = (top..top + pitch / 6).any(|y| pixel(&px, x, y)[0] > 240);
                assert_eq!(bright, i == j, "{key:?} at {w}x{h}, slot {j}");
                let inner = x - pitch / 3..x + pitch / 3;
                assert!((y - pitch / 3..y + pitch / 3).all(|row| inner.clone().all(|col| pixel(&px, col, row)[0] < 170)));
            }
            input.key(key, false);
            input.end_frame();
        }

        let p = &mut s.sim.player;
        p.mode = Mode::Wander;
        p.hunger = 3.0;
        p.health = 5.0;
        p.gear[1] = Stack::new(it::IRON_COAT, 1);
        p.eyes_in = Some(id::WATER);
        p.breath = MAX_BREATH * 0.45;
        p.pack.slots[0] = Stack::new(it::IRON_PICK, 1);
        p.pack.slots[0].wear = 475;
        p.pack.slots[8] = Stack::new(id::MARBLE_TILE, 99);
        p.pack.slots[9] = Stack::new(it::ROAST_HAUNCH, 12);
        let still = render(&s, true, 0.0, "low");
        let pulse = render(&s, true, 0.22, "pulse");
        let row = (h - pitch * 5 / 3) * w * 4;
        let middle = row + w * 2;
        let end = row + w * 4;
        assert!(still[row..middle] != pulse[row..middle], "low hearts should pulse");
        assert!(still[middle..end] != pulse[middle..end], "low food should move");
        s.sim.player.hurt = 0.60;
        let hit = render(&s, true, 0.0, "hit");
        assert!(still[row..middle] != hit[row..middle]);
        assert!(still[middle..end] == hit[middle..end]);

        s.sim.pin = Some((0, -20));
        s.sim.player.sneaking = true;
        s.sim.player.pos = DVec3::new(0.5, 80.0, 0.5);
        s.sim.player.yaw = 0.0;
        let mut pack = Creature::drop(Stack::new(it::FIBRE, 6), DVec3::new(0.5, 70.0, -18.0), DVec3::ZERO, 12);
        pack.lost = true;
        s.sim.creatures.push(pack);
        s.sim.mining = Some(Mining { at: [0; 3], state: id::FELLSPAR_SEAM, done: 0.57 });
        let tracked = render(&s, true, 0.0, "tracking");
        assert!(still[..w * 80] == background[..w * 80]);
        assert!(tracked[..w * 80] != background[..w * 80]);
        assert!(render(&s, false, 0.0, "") == background);
    }
}
