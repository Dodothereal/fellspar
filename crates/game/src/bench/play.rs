//! Exercise the real session, simulation, view model and interface without
//! vsync, a window or the user's save folder. Keep the old scenery test
//! independent so earlier releases remain comparable.

use super::{Instant, Mode, Report, check_geometry};
use crate::play::game::Screen;
use crate::play::settings::Settings;
use crate::playtest::Tester;
use fellspar_core::item::{Stack, it};
use fellspar_core::worldgen::Dimension;
use glam::vec2;
use winit::keyboard::KeyCode;

fn drain(t: &Tester) {
    t.game.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("wait for GPU");
}

pub(super) fn measure(r: &mut Report, quick: bool) {
    let dir = std::env::temp_dir().join(format!("fellspar-walk-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("a fresh benchmark folder");
    let mut t = Tester::new(&dir, None, (1920, 1080), Settings::default());
    println!("\nGameplay at 1920 x 1080 on {}, full quality, 8 km horizon, off screen", t.game.renderer.gpu.name);
    let count = if quick { 144 } else { 600 };
    println!("   {count} walking frames at a fixed 120 Hz. CPU submit includes simulation, UI and any queue backpressure. FPS includes the final GPU wait.");
    for d in Dimension::ALL {
        let start = Instant::now();
        if d == Dimension::Surface {
            t.game.create("Walk", "2026", Mode::Wander).unwrap();
        } else {
            t.game.command(&format!("dimension {}", d.name()));
        }
        let ready = t.until(12000, |g| {
            check_geometry(&g.renderer.terrain.stats, d.name());
            g.screen == Screen::Play && g.session.sim.dimension() == d && g.session.stream.settled()
        });
        assert!(ready, "never arrived in {}", d.name());
        drain(&t);
        r.add(&format!("{}: enter and settle", d.name()), start.elapsed().as_secs_f64() * 1e3, "ms");
        t.game.session.sim.player.pack.slots[0] = Stack::new(it::IRON_PICK, 1);
        t.game.command("call lanternmoth 8");
        for _ in 0..60 {
            t.frames(1);
            check_geometry(&t.game.renderer.terrain.stats, d.name());
        }
        drain(&t);
        let mut cpu = Vec::with_capacity(count);
        let mut prepared = Vec::with_capacity(count);
        let mut queued = Vec::with_capacity(count);
        let mut shadow_frames = 0;
        let origin = t.game.session.sim.player.pos;
        let tick = t.game.session.sim.tick;
        // A fixed amount of simulation per submitted frame, independent of
        // machine speed. Allow the same normal frame overlap as the game.
        t.game.input.key(KeyCode::KeyW, true);
        let start = Instant::now();
        for i in 0..count {
            let time = i as f32 / 120.0;
            t.game.input.look = vec2(0.65 * (time * 3.2).cos(), 0.30 * (time * 4.0).sin());
            let began = Instant::now();
            t.frame(1.0 / 120.0);
            let ms = began.elapsed().as_secs_f64() * 1e3;
            cpu.push(ms);
            prepared.push(t.game.prepared_ms as f64);
            queued.push(ms - t.game.prepared_ms as f64);
            check_geometry(&t.game.renderer.terrain.stats, d.name());
            shadow_frames += usize::from(t.game.renderer.terrain.stats.quads_shadow > 0);
        }
        drain(&t);
        let elapsed = start.elapsed().as_secs_f64();
        t.game.input.key(KeyCode::KeyW, false);
        assert!(t.game.screen == Screen::Play && t.game.session.sim.tick > tick);
        let walk = t.game.session.sim.player.pos.distance(origin);
        let stats = &t.game.renderer.terrain.stats;
        println!("   {} creatures, {:.2} M peak quads", t.game.session.sim.creatures.len(), stats.peak_visible as f64 / 1e6);
        let (slow, _) = cpu.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
        println!("   Slowest submit on frame {}. {:.3} ms before submit and {:.3} ms in the final submission.", slow + 1, prepared[slow], queued[slow]);
        cpu.sort_by(f64::total_cmp);
        prepared.sort_by(f64::total_cmp);
        queued.sort_by(f64::total_cmp);
        r.add(&format!("{}: walking with HUD", d.name()), count as f64 / elapsed, "frames/s");
        r.add(&format!("{}: CPU submit median", d.name()), cpu[count / 2], "ms");
        r.add(&format!("{}: CPU submit 99th percentile", d.name()), cpu[count * 99 / 100], "ms");
        r.add(&format!("{}: slowest CPU submit", d.name()), cpu[count - 1], "ms");
        r.add(&format!("{}: game and encoding p99", d.name()), prepared[count * 99 / 100], "ms");
        r.add(&format!("{}: finish and queue p99", d.name()), queued[count * 99 / 100], "ms");
        r.add(&format!("{}: walking displacement", d.name()), walk, "blocks");
        r.add(&format!("{}: walking frames with terrain shadows", d.name()), shadow_frames as f64, "frames");
    }
    drop(t);
    std::fs::remove_dir_all(dir).expect("remove benchmark world");
}
