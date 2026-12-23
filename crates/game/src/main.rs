mod headless;
mod paint;
mod render;

use glam::DVec3;

pub fn save_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let f = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(rgba).unwrap();
}

/// `--name value` from the command line.
fn opt<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Render one still, or a tour: `--tour "Biome:yaw:pitch:up:time, ..."`.
fn shot(args: &[String]) {
    use fellspar_core::worldgen::surface::{Biome, find_biome};
    let cfg = fellspar_core::stream::StreamConfig { detail: opt(args, "--detail", 9.0), horizon: opt(args, "--horizon", 8192.0), ..Default::default() };
    let (w, h) = (opt(args, "--width", 1600), opt(args, "--height", 900));
    let mut st = headless::Studio::new(opt(args, "--seed", 2026), w, h, cfg, render::Quality::default());
    let base = render::Scene {
        fov_y: opt::<f32>(args, "--fov", 70.0).to_radians(),
        clouds: opt(args, "--clouds", 0.42),
        rain: opt(args, "--rain", 0.0),
        horizon: cfg.horizon as f32,
        clock: 40.0,
        ..Default::default()
    };
    let mut take = |x: f64, z: f64, y: Option<f64>, up: f64, yaw: f32, pitch: f32, days: f64, path: &str| {
        let mut scene = render::Scene { eye: DVec3::new(x, 200.0, z), yaw: yaw.to_radians(), pitch: pitch.to_radians(), days, ..base };
        let t = st.settle(&scene);
        let ground = st.world.sky_at(x as i32, z as i32).max(0) as f64;
        scene.eye.y = y.unwrap_or(ground + up);
        st.shoot(&scene, path);
        println!("{path} at {x:.0},{:.0},{z:.0} loaded in {t:?}", scene.eye.y);
        println!("  {:?}\n  {:?}", st.renderer.terrain.stats, st.renderer.times);
    };
    let tour: String = opt(args, "--tour", String::new());
    if tour.is_empty() {
        let y = opt(args, "--y", f64::NAN);
        take(opt(args, "--x", 0.0), opt(args, "--z", 0.0), (!y.is_nan()).then_some(y), opt(args, "--up", 2.0), opt(args, "--yaw", 0.0), opt(args, "--pitch", -8.0), opt(args, "--time", 0.42), &args[2]);
        return;
    }
    let generator = fellspar_core::worldgen::Generator::new(opt(args, "--seed", 2026));
    for (i, stop) in tour.split(',').enumerate() {
        let f: Vec<&str> = stop.trim().split(':').collect();
        let num = |k: usize, d: f64| f.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let Some(b) = Biome::ALL.into_iter().find(|b| format!("{b:?}").eq_ignore_ascii_case(f[0])) else {
            println!("unknown biome {}", f[0]);
            continue;
        };
        let Some((x, z)) = find_biome(generator.seed, b, 0, 0, 40_000) else {
            println!("no {b:?} nearby");
            continue;
        };
        let path = args[2].replace(".png", &format!("-{i:02}-{}.png", f[0].to_lowercase()));
        take(x as f64 + 0.5, z as f64 + 0.5, None, num(3, 6.0), num(1, 0.0) as f32, num(2, -8.0) as f32, num(4, 0.40), &path);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("sheet") => {
            let (w, h, px) = paint::contact_sheet(opt(&args, "--cols", 16), opt(&args, "--from", 0));
            save_png(&args[2], w, h, &px);
        }
        Some("shot") => shot(&args),
        _ => eprintln!("usage: fellspar shot <file.png> [--x --z --up --yaw --pitch --time --seed]"),
    }
}
