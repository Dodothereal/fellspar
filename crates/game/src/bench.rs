//! Repeatable measurements of every part that has to be fast.

mod edits;
mod max;
mod play;
mod submit;

use crate::headless::Studio;
use crate::render::terrain::TerrainStats;
use crate::render::{Quality, Scene};
use fellspar_core::block::{id, reg};
use fellspar_core::chunk::*;
use fellspar_core::creature::{Creature, FlowField, Kind, Scene as Living, step_all};
use fellspar_core::light::light_column;
use fellspar_core::mesh::{Patch, Volume, mesh, mesh_far};
use fellspar_core::player::{Mode, Player};
use fellspar_core::sim::{Rules, Sim};
use fellspar_core::stream::{StreamConfig, Streamer, default_workers};
use fellspar_core::world::World;
use fellspar_core::worldgen::Generator;
use fellspar_core::worldgen::column::generate;
use fellspar_core::worldgen::far::generate_far;
use glam::DVec3;
use rayon::prelude::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Report(Vec<(String, f64, &'static str)>);
impl Report {
    fn add(&mut self, name: &str, v: f64, unit: &'static str) {
        let shown = if v >= 1000.0 || unit == "frames" { format!("{v:.0}") } else if v >= 10.0 { format!("{v:.1}") } else { format!("{v:.3}") };
        println!("  {name:<58} {shown:>10} {unit}");
        self.0.push((name.into(), v, unit));
    }
}

/// Median in seconds. Use the upper middle sample for even counts, as in the release.
fn median(n: usize, mut f: impl FnMut() -> f64) -> f64 {
    let mut v: Vec<f64> = (0..n).map(|_| f()).collect();
    v.sort_by(f64::total_cmp);
    v[n / 2]
}

fn secs(f: impl FnOnce()) -> f64 {
    let t = Instant::now();
    f();
    t.elapsed().as_secs_f64()
}

// Check every frame, even during arrival and warm-up. A failed terrain
// upload may succeed on a later frame and clear the clipping flag.
fn check_geometry(stats: &TerrainStats, case: &str) {
    assert!(!stats.clipped, "invalid benchmark ({case}): GPU terrain limit reached, geometry clipped ({stats:?})");
}

fn checked_frame(st: &mut Studio, scene: &Scene, case: &str) {
    st.frame(scene);
    check_geometry(&st.renderer.terrain.stats, case);
}

#[test]
#[should_panic(expected = "geometry clipped")]
fn reject_clipped_geometry() {
    check_geometry(&TerrainStats { clipped: true, ..Default::default() }, "test");
}

pub fn run(json: Option<&str>, quick: bool, only: &str) {
    let mut r = Report(Vec::new());
    let _ = reg();
    let runs = if quick { 1 } else { 5 };
    let suite = if only.is_empty() { "all" } else { only };
    let profile = if quick { "quick" } else { "full" };
    println!("Benchmark {suite} ({profile}), {} threads available, {} streaming workers",
        std::thread::available_parallelism().map_or(1, |n| n.get()), default_workers());
    if only.is_empty() || only == "land" {
        land(&mut r, runs);
    }
    if only.is_empty() || only == "creatures" {
        creatures(&mut r, runs);
    }
    if only.is_empty() || only == "simulation" {
        simulation(&mut r, runs);
    }
    if only.is_empty() || only == "load" {
        load(&mut r, runs);
    }
    if only.is_empty() || only == "frames" {
        frames(&mut r, quick);
    }
    if only.is_empty() || only == "same" {
        like_for_like(&mut r);
    }
    if only.is_empty() || only == "play" {
        play::measure(&mut r, quick);
    }
    if only == "max" {
        max::run(&mut r, quick);
    }
    if only == "max-probe" {
        max::probe();
    }
    if let Some(dir) = only.strip_prefix("max-shots:") {
        max::capture_shots(dir);
    }
    if let Some(p) = json {
        let rows: Vec<_> = r.0.iter().map(|(n, v, u)| serde_json::json!({ "name": n, "value": v, "unit": u })).collect();
        std::fs::write(p, serde_json::to_vec_pretty(&rows).unwrap()).expect("write results");
        println!("\nwrote {p}");
    }
}

fn land(r: &mut Report, runs: usize) {
    println!("Land (a column is 32 x 32 x 640 blocks, the area of four 16 x 16 chunks)");
    let g = Generator::new(2026);
    let spots: Vec<ColPos> = (0..512).map(|i| ColPos::new(i % 32 * 7 - 110, i / 32 * 13 - 100)).collect();
    let one = median(runs, || secs(|| spots[..128].iter().for_each(|&p| drop(std::hint::black_box(generate(&g, p))))) / 128.0);
    r.add("generate one column, one thread", one * 1e6, "us");
    let all = median(runs, || secs(|| spots.par_iter().for_each(|&p| drop(std::hint::black_box(generate(&g, p))))) / 512.0);
    r.add("generate, all cores", 1.0 / all, "columns/s");
    r.add("generate, all cores", 4.0 / all, "16x16 chunks/s");
    r.add("generate, all cores", CS2 as f64 * HEIGHT as f64 / all / 1e9, "billion blocks/s");

    let n = 14i32;
    let cols: Vec<Column> = (0..n * n).into_par_iter().map(|i| generate(&g, ColPos::new(i % n + 40, i / n - 20))).collect();
    let at = |x: i32, z: i32| &cols[(z * n + x) as usize];
    let inner: Vec<(i32, i32)> = (1..n - 1).flat_map(|z| (1..n - 1).map(move |x| (x, z))).collect();
    let lit = |&(x, z): &(i32, i32)| light_column(&std::array::from_fn(|i| at(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1)));
    let t = median(runs, || secs(|| inner.iter().for_each(|p| drop(std::hint::black_box(lit(p))))) / inner.len() as f64);
    r.add("light one column, one thread", t * 1e6, "us");
    let lights: Vec<_> = inner.par_iter().map(lit).collect();
    let m = n - 2;
    let lat = |x: i32, z: i32| &lights[((z - 1) * m + x - 1) as usize];
    let core: Vec<(i32, i32)> = (2..n - 2).flat_map(|z| (2..n - 2).map(move |x| (x, z))).collect();
    let (mut sections, mut quads) = (0usize, 0usize);
    let mut v = Volume::default();
    let t = median(runs, || {
        (sections, quads) = (0, 0);
        secs(|| {
            for &(x, z) in &core {
                let p = Patch { blocks: std::array::from_fn(|i| &at(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1).blocks), light: std::array::from_fn(|i| lat(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1)) };
                for s in 0..SY {
                    if v.gather(&p, at(x, z).pos, s) {
                        sections += 1;
                        quads += mesh(&v).quads.len();
                    }
                }
            }
        })
    });
    r.add("mesh one 32x32x32 section, one thread", t / sections as f64 * 1e6, "us");
    r.add("mesh, one thread", quads as f64 / t / 1e6, "million quads/s");
    let far: Vec<(u32, i32, i32)> = (0..210i32).map(|i| (1 + (i % 7) as u32, (i / 7) % 6 - 3, i / 42 - 2)).collect();
    let t = median(runs, || secs(|| far.iter().for_each(|&(l, x, z)| drop(std::hint::black_box(mesh_far(&generate_far(&g, l, x, z, None)))))) / far.len() as f64);
    r.add("generate and mesh one distant column, one thread", t * 1e6, "us");
}

/// A flat, lit field for crowds.
fn field(size: i32) -> World {
    use fellspar_core::world::Loaded;
    let mut w = World::new(1);
    let rock = Arc::new(Blocks::Uniform(id::FELLSTONE));
    let air = Arc::new(Blocks::Uniform(id::AIR));
    let bright = Arc::new(Light::Uniform(15));
    let dark = Arc::new(Light::Uniform(0));
    for z in -size..=size {
        for x in -size..=size {
            let pos = ColPos::new(x, z);
            let below = |s: usize| (s as i32 + SY_MIN) < 0;
            let col = Column {
                pos,
                blocks: std::array::from_fn(|s| if below(s) { rock.clone() } else { air.clone() }),
                sky: Arc::new([0; CS2]),
                biome: Arc::new([5; CS2]),
                glow: Arc::new(Vec::new()),
                wall: 0,
                shade: None,
            };
            let light = std::array::from_fn(|s| if below(s) { dark.clone() } else { bright.clone() });
            w.columns.insert(pos, Loaded { col: Arc::new(col), light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
        }
    }
    w
}

fn creatures(r: &mut Report, runs: usize) {
    println!("\nCreatures (walking, colliding, avoiding each other, deciding; 20 ticks a second allows 50 ms)");
    let w = field(9);
    let mut flow = FlowField::default();
    flow.rebuild(&w, DVec3::ZERO);
    let t = median(runs, || secs(|| flow.rebuild(&w, DVec3::ZERO)));
    r.add("shared path field around the player", t * 1e6, "us");
    for n in [1_000, 10_000, 100_000] {
        let side = 520.0;
        let mut all: Vec<Creature> = (0..n)
            .map(|i| {
                let h = |k: u32| (i as u32).wrapping_mul(2_654_435_761).rotate_left(k) as f64 / u32::MAX as f64 - 0.5;
                Creature::new([Kind::Mossback, Kind::Tuftling, Kind::Gloam, Kind::Cinderhound][i % 4], DVec3::new(h(0) * side, 0.0, h(13) * side), i as u32 * 77 + 5)
            })
            .collect();
        let mut tick = 0;
        let mut go = |all: &mut Vec<Creature>| {
            tick += 1;
            let s = Living { world: &w, player: DVec3::ZERO, prey: true, flow: &flow, night: true, dt: 0.05, tick };
            secs(|| drop(step_all(all, &s)))
        };
        for _ in 0..20 {
            go(&mut all);
        }
        let t = median(30, || go(&mut all));
        r.add(&format!("one tick with {n} creatures"), t * 1e3, "ms");
    }
}

fn simulation(r: &mut Report, runs: usize) {
    println!("\nWorld updates");
    edits::measure(r, runs);
    let mut sim = Sim::new(field(3), Player::new(DVec3::new(0.5, 0.0, 0.5), Mode::Shape));
    sim.rules = Rules { spawns: false, weather: false, ..Default::default() };
    for i in 0..24 {
        sim.world.set(i % 6 * 14 - 38, 8, i / 6 * 14 - 24, id::WATER);
    }
    let (mut ticks, mut worst, mut total) = (0, 0.0f64, 0.0);
    while ticks < 160 {
        let t = secs(|| sim.step());
        worst = worst.max(t);
        total += t;
        ticks += 1;
    }
    r.add("24 springs flooding, average tick", total / ticks as f64 * 1e3, "ms");
    r.add("24 springs flooding, worst tick", worst * 1e3, "ms");
}

fn load(r: &mut Report, runs: usize) {
    println!("\nCold load, from nothing to every block and mesh in place");
    for (name, detail, horizon) in [("1 km horizon", 9.0, 1024.0), ("8 km horizon (default)", 9.0, 8192.0), ("32 km horizon", 9.0, 32_768.0)] {
        let t = median(runs, || {
            let mut w = World::new(2026);
            let mut s = Streamer::new(StreamConfig { detail, horizon, workers: default_workers() }, w.generator.clone(), Arc::new(|_| 0));
            secs(|| {
                loop {
                    s.update(&mut w, 0.0, 0.0);
                    if s.settled() {
                        break;
                    }
                    std::thread::sleep(Duration::from_micros(200));
                }
            })
        });
        r.add(name, t * 1e3, "ms");
    }
}

fn frames(r: &mut Report, quick: bool) {
    println!("\nFrames at 1920 x 1080, off screen, no frame cap. FPS includes the final GPU wait.");
    let views = [
        ("meadow and sea", DVec3::new(-50.0, 24.0, -20.0), 0.6f32, -0.10f32),
        ("inside a dark forest", DVec3::new(1152.5, 42.0, -1535.5), 0.7, -0.05),
        ("mountain overlook", DVec3::new(1280.5, 300.0, -511.5), 1.0, -0.22),
        ("high above everything", DVec3::new(400.5, 430.0, 200.5), 2.2, -0.45),
    ];
    let count = if quick { 120 } else { 400 };
    for (mode, q) in [("full quality", Quality::default()), ("light quality", Quality { shadow_size: 0, taa: false, bloom: false, ..Quality::default() })] {
        let mut st = Studio::new(2026, 1920, 1080, StreamConfig::default(), q);
        println!(" {mode}, 8 km horizon, on {}", st.renderer.gpu.name);
        let mut rates = Vec::new();
        for (name, eye, yaw, pitch) in views {
            let mut s = Scene { eye, yaw, pitch, clock: 5.0, days: 0.40, ..Default::default() };
            st.settle(&s);
            for _ in 0..60 {
                checked_frame(&mut st, &s, name);
            }
            st.wait();
            let t = Instant::now();
            for i in 0..count {
                // A slow turn, so culling and lists change every frame.
                s.yaw = yaw + i as f32 * 0.002;
                s.clock += 0.004;
                checked_frame(&mut st, &s, name);
            }
            st.wait();
            let ms = t.elapsed().as_secs_f64() * 1e3 / count as f64;
            rates.push(1000.0 / ms);
            r.add(&format!("{mode}: {name}"), 1000.0 / ms, "frames/s");
        }
        let hm = rates.len() as f64 / rates.iter().map(|v| 1.0 / v).sum::<f64>();
        r.add(&format!("{mode}: overall"), hm, "frames/s");
        let s = Scene { eye: views[2].1, yaw: views[2].2, pitch: views[2].3, clock: 5.0, days: 0.40, ..Default::default() };
        submit::measure(r, &mut st, mode, s);
        if mode == "full quality" {
            flight(r, &mut st, quick);
            let (used, _) = st.renderer.terrain.memory();
            r.add("land on the GPU", used as f64 / 1048576.0, "MB");
            r.add("land in main memory", st.world.heap_bytes() as f64 / 1048576.0, "MB");
        }
    }
}

/// The same view distance as published figures for other games: 256 blocks,
/// all of it at full detail.
fn like_for_like(r: &mut Report) {
    println!("\nThe same frames with the view cut to 256 blocks, all at full detail");
    let plain = Quality { shadow_size: 0, taa: false, bloom: false, ..Quality::default() };
    for (mode, q) in [("256 blocks, full quality", Quality::default()), ("256 blocks, light quality", plain)] {
        let mut st = Studio::new(2026, 1920, 1080, StreamConfig { detail: 8.0, horizon: 256.0, ..Default::default() }, q);
        let mut rates = Vec::new();
        for (eye, yaw, pitch) in [(DVec3::new(-50.0, 24.0, -20.0), 0.6f32, -0.10f32), (DVec3::new(1152.5, 42.0, -1535.5), 0.7, -0.05), (DVec3::new(1280.5, 300.0, -511.5), 1.0, -0.22)] {
            let mut s = Scene { eye, yaw, pitch, clock: 5.0, days: 0.40, horizon: 256.0, ..Default::default() };
            st.settle(&s);
            for _ in 0..80 {
                checked_frame(&mut st, &s, mode);
            }
            st.wait();
            let t = Instant::now();
            for i in 0..600 {
                s.yaw = yaw + i as f32 * 0.002;
                checked_frame(&mut st, &s, mode);
            }
            st.wait();
            rates.push(600.0 / t.elapsed().as_secs_f64());
        }
        let hm = rates.len() as f64 / rates.iter().map(|v| 1.0 / v).sum::<f64>();
        r.add(mode, hm, "frames/s");
    }
}

/// Fly fast over new country and look for hitches.
fn flight(r: &mut Report, st: &mut Studio, quick: bool) {
    let mut s = Scene { eye: DVec3::new(0.0, 210.0, 0.0), pitch: -0.25, clock: 5.0, days: 0.40, ..Default::default() };
    st.settle(&s);
    // The first frame somewhere new uploads the whole view. In the game that is
    // hidden by the arrival screen, so report it on its own.
    let arrive = secs(|| {
        st.frame(&s);
        st.wait();
    });
    check_geometry(&st.renderer.terrain.stats, "flight arrival");
    r.add("first frame in a new place (whole view uploaded)", arrive * 1e3, "ms");
    for _ in 0..30 {
        checked_frame(st, &s, "flight warm-up");
    }
    st.wait();
    struct Sample {
        ms: f64,
        submit: f64,
        stream: f32,
        spent: [f32; 3],
        eye: DVec3,
        shadow_quads: u32,
    }
    let (speed, duration) = (120.0, if quick { 4.0 } else { 15.0 });
    let mut samples = Vec::with_capacity((duration * 500.0) as usize);
    let (mut holes, began) = (0, Instant::now());
    let mut last = Instant::now();
    while began.elapsed().as_secs_f64() < duration {
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        s.eye.x += speed * dt;
        s.eye.z -= speed * 0.4 * dt;
        s.yaw = 1.19;
        s.clock += dt as f32;
        st.frame(&s);
        let submit = last.elapsed().as_secs_f64() * 1e3;
        st.wait();
        let ms = last.elapsed().as_secs_f64() * 1e3;
        check_geometry(&st.renderer.terrain.stats, "flight");
        samples.push(Sample { ms, submit, stream: st.streamed, spent: st.renderer.spent, eye: s.eye, shadow_quads: st.renderer.terrain.stats.quads_shadow });
        holes += (st.stream.progress() < 0.5) as usize;
    }
    // Console I/O during flight would change the next movement step. Wait
    // time is wall time remaining after submission, not GPU execution time.
    for f in samples.iter().filter(|f| f.ms > 14.0) {
        let [upload, list, encode] = f.spent;
        println!("   {:5.1} ms frame at x {:.1} z {:.1}: submit {:.1} (stream {:.1}, upload {upload:.1}, list {list:.1}, encode {encode:.1}), wait {:.1}, {} shadow quads",
            f.ms, f.eye.x, f.eye.z, f.submit, f.stream, f.ms - f.submit, f.shadow_quads);
    }
    let mut times: Vec<_> = samples.iter().map(|f| f.ms).collect();
    times.sort_by(f64::total_cmp);
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    r.add("flying 120 blocks/s over new land, average", 1000.0 / mean, "frames/s");
    r.add("flying 120 blocks/s, slowest 1% of frames", times[times.len() * 99 / 100], "ms");
    r.add("flying 120 blocks/s, slowest frame", times[times.len() - 1], "ms");
    let p99 = |metric: fn(&Sample) -> f64| {
        let mut values: Vec<_> = samples.iter().map(metric).collect();
        values.sort_by(f64::total_cmp);
        values[values.len() * 99 / 100]
    };
    r.add("flying 120 blocks/s, CPU submit p99", p99(|f| f.submit), "ms");
    r.add("flying 120 blocks/s, GPU wait p99", p99(|f| f.ms - f.submit), "ms");
    r.add("flying 120 blocks/s, streaming p99", p99(|f| f.stream as f64), "ms");
    r.add("flying 120 blocks/s, upload p99", p99(|f| f.spent[0] as f64), "ms");
    r.add("flying 120 blocks/s, sampled frames", times.len() as f64, "frames");
    r.add("flying 120 blocks/s, frames over 16.67 ms", times.iter().filter(|&&ms| ms > 1000.0 / 60.0).count() as f64, "frames");
    r.add("flying 120 blocks/s, less than half the land in place", holes as f64, "frames");
}

/// Separate vertex, pixel and full-screen costs by changing one thing at a time.
pub fn probe() {
    println!("Offscreen probe, cached (frozen view and clock). Mean frame time includes the final GPU wait.");
    let eye = DVec3::new(1280.5, 300.0, -511.5);
    let base = Scene { eye, yaw: 1.0, pitch: -0.22, clock: 5.0, days: 0.40, ..Default::default() };
    let full = Quality::default();
    let off = Quality { shadow_size: 0, taa: false, bloom: false, ..full };
    let cases: Vec<(&str, u32, u32, Quality, f64, Scene)> = vec![
        ("everything, 1080p", 1920, 1080, full, 9.0, base),
        ("no shadows", 1920, 1080, Quality { shadow_size: 0, ..full }, 9.0, base),
        ("no shadows, bloom, smoothing", 1920, 1080, off, 9.0, base),
        ("same, 960x540", 960, 540, off, 9.0, base),
        ("same, 240x135 (vertices only)", 240, 135, off, 9.0, base),
        ("240x135 with shadows", 240, 135, Quality { taa: false, bloom: false, ..full }, 9.0, base),
        ("looking at the sky, 1080p", 1920, 1080, off, 9.0, Scene { pitch: 1.5, ..base }),
        ("less detail (5), 1080p", 1920, 1080, off, 5.0, base),
        ("less detail (5), 240x135", 240, 135, off, 5.0, base),
    ];
    for (name, w, h, q, detail, scene) in cases {
        let mut st = Studio::new(2026, w, h, StreamConfig { detail, ..Default::default() }, q);
        st.settle(&scene);
        for _ in 0..80 {
            checked_frame(&mut st, &scene, name);
        }
        st.wait();
        let mut shadow_frames = 0;
        let t = Instant::now();
        for _ in 0..150 {
            checked_frame(&mut st, &scene, name);
            shadow_frames += usize::from(st.renderer.terrain.stats.quads_shadow > 0);
        }
        st.wait();
        let ms = t.elapsed().as_secs_f64() * 1e3 / 150.0;
        let g = st.renderer.times;
        println!("{name:<34} {ms:6.2} ms   {:.2} M quads drawn, {:.2} M shadow   [shadow {:.2} opaque {:.2} mirror {:.2} blend {:.2} post {:.2}]   {shadow_frames}/150 frames drew terrain shadows", st.renderer.terrain.stats.quads_drawn as f64 / 1e6, st.renderer.terrain.stats.quads_shadow as f64 / 1e6, g.shadow, g.opaque, g.mirror, g.blend, g.post);
    }
}
