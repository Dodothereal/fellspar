//! Absolute maximum settings benchmark, stage profiler, and reference frame capture.
//! Exercises every quality slider at its maximum stop from `preferences.rs`:
//! detail=20 (640 blocks), horizon=32768 (32.8 km), shadows=3 (4096x4096 x 4),
//! reflections=2 (World), bloom=true, sunbeams=true, smoothing=true,
//! particles=1.0, wildlife=140, scale=1.5 (and 1.0 native).

use super::{Instant, Mode, Report, check_geometry, checked_frame};
use crate::headless::Studio;
use crate::play::game::Screen;
use crate::play::settings::Settings;
use crate::playtest::Tester;
use crate::render::{Quality, Scene, read_pixels};
use fellspar_core::item::{Stack, it};
use fellspar_core::stream::StreamConfig;
use fellspar_core::worldgen::Dimension;
use glam::{DVec3, vec2};
use winit::keyboard::KeyCode;

pub fn max_settings(scale: f32) -> Settings {
    Settings {
        detail: 20.0,
        horizon: 32_768.0,
        shadows: 3,
        reflections: 2,
        wildlife: 140,
        particles: 1.0,
        scale,
        auto_fps: 0,
        smoothing: true,
        bloom: true,
        sunbeams: true,
        vsync: false,
        frame_limit: 0,
        ..Settings::default()
    }
}

fn max_stream() -> StreamConfig {
    StreamConfig { detail: 20.0, horizon: 32_768.0, ..StreamConfig::default() }
}

const VIEWS: [(&str, DVec3, f32, f32, f64); 6] = [
    ("meadow and sea", DVec3::new(-50.0, 24.0, -20.0), 0.6, -0.10, 0.40),
    ("inside a dark forest", DVec3::new(1152.5, 42.0, -1535.5), 0.7, -0.05, 0.40),
    ("mountain overlook", DVec3::new(1280.5, 300.0, -511.5), 1.0, -0.22, 0.40),
    ("high above everything", DVec3::new(400.5, 430.0, 200.5), 2.2, -0.45, 0.40),
    ("close shore reflections", DVec3::new(-319.5, 2.0, -895.5), 0.0, -0.16, 0.38),
    ("underwater sunbeams", DVec3::new(-319.5, -4.6, -895.5), 1.97, 0.35, 0.38),
];

fn measure_views(r: &mut Report, label: &str, scale: f32, quick: bool) {
    let q = max_settings(scale).quality();
    let cfg = max_stream();
    let count = if quick { 60 } else { 180 };
    let warmup = if quick { 24 } else { 48 };
    let mut st = Studio::new(2026, 1920, 1080, cfg, q);
    let info = st.renderer.gpu.adapter.get_info();
    let feats = st.renderer.gpu.adapter.features();
    println!(
        "\n{label} (detail=20, horizon=32768, shadow=4096x4, world refl, TAA, bloom, sunbeams, scale={scale:.2}) on {} ({:?})",
        info.name, info.backend
    );
    println!("  adapter features: {feats:?}");
    let mut rates = Vec::new();
    for (name, eye, yaw, pitch, days) in VIEWS {
        let base = Scene { eye, yaw, pitch, clock: 5.0, days, horizon: 32_768.0, ..Default::default() };
        st.settle(&base);
        st.renderer.cut();
        let mut s = base.in_world(&st.world);
        for i in 0..warmup {
            s.yaw = yaw + (i as f32 - warmup as f32) * 0.002;
            s.clock = 5.0 + i as f32 / 60.0;
            s.days = days + f64::from(i) / 144_000.0;
            checked_frame(&mut st, &s, name);
        }
        st.wait();
        let mut shadow_frames = 0u32;
        let mut sum_quads = 0u64;
        let mut sum_shadow_quads = 0u64;
        let mut sum_spent = [0.0f64; 3];
        let t = Instant::now();
        for i in 0..count {
            let fi = i as f32;
            s.eye = eye + DVec3::new(0.035 * f64::from(fi), 0.0, 0.025 * f64::from(fi));
            s.yaw = yaw + fi * 0.003;
            s.clock = 5.0 + (warmup + i) as f32 / 60.0;
            s.days = days + f64::from(warmup + i) / 144_000.0;
            s = s.in_world(&st.world);
            checked_frame(&mut st, &s, name);
            let stats = st.renderer.terrain.stats;
            sum_quads += u64::from(stats.quads_drawn);
            sum_shadow_quads += u64::from(stats.quads_shadow);
            shadow_frames += u32::from(stats.quads_shadow > 0);
            for k in 0..3 {
                sum_spent[k] += f64::from(st.renderer.spent[k]);
            }
        }
        st.wait();
        let ms = t.elapsed().as_secs_f64() * 1e3 / count as f64;
        let fps = 1000.0 / ms;
        rates.push(fps);
        let g = st.renderer.times;
        let n = count as f64;
        println!(
            "    stats: {:.2}M drawn, {:.2}M shadow/f ({shadow_frames}/{count} sh-f), {} secs | cpu upload {:.2} list {:.2} enc {:.2} ms | gpu [exp {:.2} sh {:.2} opq {:.2} bld {:.2} mir {:.2} pst {:.2}]",
            sum_quads as f64 / n / 1e6,
            sum_shadow_quads as f64 / n / 1e6,
            st.renderer.terrain.stats.sections,
            sum_spent[0] / n, sum_spent[1] / n, sum_spent[2] / n,
            g.expand, g.shadow, g.opaque, g.blend, g.mirror, g.post,
        );
        r.add(&format!("{label}: {name}"), fps, "frames/s");
    }
    let hm = rates.len() as f64 / rates.iter().map(|v| 1.0 / v).sum::<f64>();
    r.add(&format!("{label}: overall"), hm, "frames/s");
    let (used, cap) = st.renderer.terrain.memory();
    r.add(&format!("{label}: land on GPU"), used as f64 / 1_048_576.0, "MB");
    println!("  GPU quad buffer: {:.1} / {:.1} MB, peak visible {:.2}M", used as f64 / 1_048_576.0, cap as f64 / 1_048_576.0, st.renderer.terrain.stats.peak_visible as f64 / 1e6);
}

fn measure_play(r: &mut Report, label: &str, scale: f32, quick: bool) {
    let dir = std::env::temp_dir().join(format!("fellspar-maxwalk-{}-{}", std::process::id(), (scale * 100.0) as u32));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).expect("bench folder");
    let mut t = Tester::new(&dir, None, (1920, 1080), max_settings(scale));
    let count = if quick { 96 } else { 240 };
    println!("\n{label} gameplay walk (1920x1080, scale={scale:.2}, {count} frames/realm)");
    let mut rates = Vec::new();
    for d in Dimension::ALL {
        if d == Dimension::Surface {
            t.game.create("MaxWalk", "2026", Mode::Wander).unwrap();
        } else {
            t.game.command(&format!("dimension {}", d.name()));
        }
        let ready = t.until(20_000, |g| {
            check_geometry(&g.renderer.terrain.stats, d.name());
            g.screen == Screen::Play && g.session.sim.dimension() == d && g.session.stream.settled()
        });
        assert!(ready, "never arrived in {}", d.name());
        t.game.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("wait");
        t.game.session.sim.player.pack.slots[0] = Stack::new(it::IRON_PICK, 1);
        t.game.command("call lanternmoth 16");
        for _ in 0..36 {
            t.frames(1);
            check_geometry(&t.game.renderer.terrain.stats, d.name());
        }
        t.game.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("wait");
        t.game.input.key(KeyCode::KeyW, true);
        let start = Instant::now();
        for i in 0..count {
            let time = i as f32 / 120.0;
            t.game.input.look = vec2(0.65 * (time * 3.2).cos(), 0.30 * (time * 4.0).sin());
            t.frame(1.0 / 120.0);
            check_geometry(&t.game.renderer.terrain.stats, d.name());
        }
        t.game.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("wait");
        let elapsed = start.elapsed().as_secs_f64();
        t.game.input.key(KeyCode::KeyW, false);
        let fps = count as f64 / elapsed;
        rates.push(fps);
        let g = t.game.renderer.times;
        println!(
            "   {}: {} creatures, {:.2}M drawn | gpu [exp {:.2} sh {:.2} opq {:.2} bld {:.2} mir {:.2} pst {:.2}]",
            d.name(), t.game.session.sim.creatures.len(),
            t.game.renderer.terrain.stats.quads_drawn as f64 / 1e6,
            g.expand, g.shadow, g.opaque, g.blend, g.mirror, g.post,
        );
        r.add(&format!("{label} walk: {}", d.name()), fps, "frames/s");
    }
    let hm = rates.len() as f64 / rates.iter().map(|v| 1.0 / v).sum::<f64>();
    r.add(&format!("{label} walk: overall"), hm, "frames/s");
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
}

pub(super) fn run(r: &mut Report, quick: bool) {
    measure_views(r, "max-150%", 1.5, quick);
    measure_views(r, "max-100%", 1.0, quick);
    measure_play(r, "max-150%", 1.5, quick);
    measure_play(r, "max-100%", 1.0, quick);
}

/// Isolate individual GPU pass costs at absolute maximum settings by toggling one feature at a time.
pub(super) fn probe() {
    println!("Absolute maximum settings GPU isolation probe (detail=20, horizon=32768, shadow=4096x4, moving view).");
    let full150 = max_settings(1.5).quality();
    let full100 = max_settings(1.0).quality();
    for (view_name, eye, yaw, pitch, days) in [
        ("mountain overlook", DVec3::new(1280.5, 300.0, -511.5), 1.0f32, -0.22f32, 0.40),
        ("dark forest", DVec3::new(1152.5, 42.0, -1535.5), 0.7, -0.05, 0.40),
        ("close shore", DVec3::new(-319.5, 2.0, -895.5), 0.0, -0.16, 0.38),
    ] {
        println!("\n=== View: {view_name} ===");
        let base = Scene { eye, yaw, pitch, clock: 5.0, days, horizon: 32_768.0, ..Default::default() };
        let cases: Vec<(&str, u32, u32, Quality)> = vec![
            ("abs max (1080p x 1.5 = 2880x1620)", 1920, 1080, full150),
            ("  - no bloom", 1920, 1080, Quality { bloom: false, ..full150 }),
            ("  - no bloom, no TAA", 1920, 1080, Quality { bloom: false, taa: false, ..full150 }),
            ("  - no shadows (4096->0)", 1920, 1080, Quality { shadow_size: 0, ..full150 }),
            ("  - no reflections (world->sky)", 1920, 1080, Quality { reflections: 0, ..full150 }),
            ("  - bare (no sh/blm/taa/refl)", 1920, 1080, Quality { shadow_size: 0, bloom: false, taa: false, reflections: 0, ..full150 }),
            ("  - bare 240x135 (vertices only)", 240, 135, Quality { shadow_size: 0, bloom: false, taa: false, reflections: 0, scale: 1.0, ..full100 }),
            ("  - 240x135 WITH 4096 shadows", 240, 135, Quality { bloom: false, taa: false, reflections: 0, scale: 1.0, ..full100 }),
            ("max 100% (1920x1080)", 1920, 1080, full100),
        ];
        let mut st = Studio::new(2026, 1920, 1080, max_stream(), full150);
        st.settle(&base);
        for (name, w, h, q) in cases {
            if st.size != (w, h) {
                st.size = (w, h);
                st.target = st.renderer.gpu.target("shot", w, h, wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
                st.renderer.resize(w, h);
            }
            st.renderer.set_quality(q, w, h);
            let mut s = base.in_world(&st.world);
            for i in 0..24 {
                s.eye = eye + DVec3::new(0.035 * f64::from(i), 0.0, 0.025 * f64::from(i));
                s.yaw = yaw + i as f32 * 0.003;
                s.clock = 5.0 + i as f32 / 60.0;
                s.days = days + f64::from(i) / 144_000.0;
                s = s.in_world(&st.world);
                checked_frame(&mut st, &s, name);
            }
            st.wait();
            let n = 60;
            let mut sh_quads = 0u64;
            let mut sh_frames = 0u32;
            let t = Instant::now();
            for i in 0..n {
                let fi = (24 + i) as f32;
                s.eye = eye + DVec3::new(0.035 * f64::from(fi), 0.0, 0.025 * f64::from(fi));
                s.yaw = yaw + fi * 0.003;
                s.clock = 5.0 + fi / 60.0;
                s.days = days + f64::from(fi) / 144_000.0;
                s = s.in_world(&st.world);
                checked_frame(&mut st, &s, name);
                sh_quads += u64::from(st.renderer.terrain.stats.quads_shadow);
                sh_frames += u32::from(st.renderer.terrain.stats.quads_shadow > 0);
            }
            st.wait();
            let ms = t.elapsed().as_secs_f64() * 1e3 / n as f64;
            let stats = st.renderer.terrain.stats;
            let g = st.renderer.times;
            println!(
                "  {name:<36} {ms:6.2} ms ({:6.1} fps)  drawn {:.2}M  sh {:.2}M/f ({sh_frames}/{n}) | gpu[c1 {:.2} sh {:.2} mir {:.2} p1 {:.2} hiz {:.2} c2 {:.2} p2 {:.2} bld {:.2} taa {:.2} blm {:.2} fin {:.2}]",
                1000.0 / ms,
                stats.quads_drawn as f64 / 1e6,
                sh_quads as f64 / n as f64 / 1e6,
                g.expand, g.shadow, g.mirror, g.pass1, g.hiz, g.cull2, g.pass2, g.blend, g.taa, g.bloom, g.finish,
            );
        }
    }
}

/// Capture deterministic reference PNGs at absolute maximum settings for pixel-level visual verification.
pub(super) fn capture_shots(dir: &str) {
    let out = std::path::Path::new(dir);
    std::fs::create_dir_all(out).expect("create shots dir");
    let q = max_settings(1.5).quality();
    let mut shots: Vec<(Dimension, &str, DVec3, f32, f32, f64)> = VIEWS
        .into_iter()
        .map(|(n, e, y, p, d)| (Dimension::Surface, n, e, y, p, d))
        .collect();
    shots.push((Dimension::Cinder, "cinderdeep", DVec3::new(0.5, 42.0, 0.5), 0.4, -0.15, 0.40));
    shots.push((Dimension::Aether, "skyreach", DVec3::new(0.5, 92.0, 0.5), 0.8, -0.18, 0.40));
    for (idx, (dim, name, eye, yaw, pitch, days)) in shots.into_iter().enumerate() {
        let mut st = Studio::in_dimension(2026, dim, 1920, 1080, max_stream(), q);
        let eye = if dim == Dimension::Surface { eye } else { st.world.generator.arrival() + DVec3::new(0.0, 12.0, 0.0) };
        let base = Scene { dimension: dim, eye, yaw, pitch, clock: 5.0, days, horizon: 32_768.0, ..Default::default() };
        st.settle(&base);
        // Canonicalize initial upload order for deterministic pixel reference.
        use fellspar_core::stream::SceneEvent;
        let mut nodes = std::collections::BTreeMap::new();
        for e in std::mem::take(&mut st.stream.events) {
            match e {
                SceneEvent::Put(n, p) => { nodes.insert(n, p); }
                SceneEvent::Drop(n) => { nodes.remove(&n); }
                SceneEvent::PutSection(n, y, m) => {
                    if let Some(p) = nodes.get_mut(&n) {
                        if let Some((_, old)) = p.iter_mut().find(|(sy, _)| *sy == y) { *old = m; } else { p.push((y, m)); }
                    }
                }
            }
        }
        st.stream.events = nodes.into_iter().map(|(n, mut p)| {
            p.sort_by_key(|(sy, _)| *sy);
            SceneEvent::Put(n, p)
        }).collect();
        st.renderer.cut();
        let mut s = base.in_world(&st.world);
        for i in 0..32 {
            s.clock = 5.0 + i as f32 / 120.0;
            checked_frame(&mut st, &s, name);
        }
        st.wait();
        let px = read_pixels(&st.renderer.gpu, &st.target);
        let b = st.renderer.terrain.quad_breakdown();
        let [p1, rej_b, ret_q, p2] = st.renderer.terrain.read_cull_counters(&st.renderer.gpu);
        let slug = name.replace(' ', "-");
        let path = out.join(format!("{idx:02}-{slug}.png"));
        crate::save_png(path.to_str().unwrap(), 1920, 1080, &px);
        println!(
            "saved {} ({:.2}M cpu -> {:.2}M p1 + {:.2}M p2 [rejB={} retQ={:.2}M] | near_opq={:.2}M farL0={:.2}M farL1+={:.2}M)",
            path.display(),
            st.renderer.terrain.stats.quads_drawn as f64 / 1e6,
            p1 as f64 / 1e6, p2 as f64 / 1e6, rej_b, ret_q as f64 / 1e6,
            b[0] as f64 / 1e6, (b[3] + b[4]) as f64 / 1e6, b[5] as f64 / 1e6,
        );
    }
}
