mod audio;
mod bench;
mod headless;
mod mark;
mod models;
mod paint;
mod play;
mod playtest;
mod render;
mod window;

use glam::DVec3;
use fellspar_core::worldgen::Dimension;

fn dimension_named(value: &str) -> Option<Dimension> {
    match value.to_ascii_lowercase().as_str() {
        "surface" => Some(Dimension::Surface),
        "cinderdeep" | "cinder" => Some(Dimension::Cinder),
        "skyreach" | "aether" => Some(Dimension::Aether),
        _ => None,
    }
}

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

/// Every creature in a row, for checking models.
fn parade(args: &[String]) {
    use fellspar_core::creature::Kind;
    use glam::{Mat4, Vec3, Vec4};
    let only: String = opt(args, "--only", String::new());
    let kinds: Vec<Kind> = Kind::LIVING.into_iter().filter(|k| only.is_empty() || k.traits().name.eq_ignore_ascii_case(&only)).collect();
    if kinds.is_empty() {
        eprintln!("unknown creature '{only}'. Choose one of {}", Kind::LIVING.map(|k| k.traits().name).join(", "));
        std::process::exit(2);
    }
    let cfg = fellspar_core::stream::StreamConfig { detail: 4.0, horizon: 1500.0, ..Default::default() };
    let (w, h) = (opt(args, "--width", 1600), opt(args, "--height", 900));
    let mut st = headless::Studio::new(2026, w, h, cfg, render::Quality::default());
    let mut scene = render::Scene { eye: DVec3::new(320.5, 300.0, 576.5), days: opt(args, "--time", 0.42), horizon: 1500.0, clock: 20.0, yaw: 0.0, pitch: opt::<f32>(args, "--pitch", -4.0).to_radians(), fov_y: opt::<f32>(args, "--fov", 38.0).to_radians(), ..Default::default() };
    st.settle(&scene);
    // High above the ground so nothing gets in the way.
    scene.eye.y = 260.0;
    let gap = 2.1;
    let mut x = -(kinds.len() as f32 - 1.0) * gap * 0.5;
    let fit = (kinds.len() as f32 * gap + 3.0) * 0.5 * h as f32 / (w as f32 * (scene.fov_y * 0.5).tan());
    let back = opt::<f32>(args, "--back", if only.is_empty() { fit } else { 6.0 });
    for k in &kinds {
        let pose = models::Pose {
            age: opt(args, "--age", 3.3), stride: opt(args, "--stride", 0.5), pace: opt(args, "--pace", 0.8),
            hunting: k.traits().hostile, seed: opt(args, "--seed", 0x9E37), ..Default::default()
        };
        let extra = if *k == Kind::Colossus { 1.0 } else { 0.0 };
        x += extra;
        st.stage.light = Vec4::new(1.0, 0.0, 0.0, 0.0);
        st.stage.at = Mat4::from_translation(Vec3::new(x, -1.6, -back)) * Mat4::from_rotation_y(opt::<f32>(args, "--turn", 205.0).to_radians());
        models::draw(&mut st.stage, *k, &pose);
        x += gap + extra;
    }
    println!("{} boxes for {} creatures", st.stage.list.len(), kinds.len());
    st.shoot(&scene, &args[2]);
}

/// Render one still, or a tour: `--tour "Biome:yaw:pitch:up:time, ..."`.
fn shot(args: &[String]) {
    use fellspar_core::worldgen::surface::{Biome, find_biome};
    let cfg = fellspar_core::stream::StreamConfig { detail: opt(args, "--detail", 9.0), horizon: opt(args, "--horizon", 8192.0), ..Default::default() };
    let (w, h) = (opt(args, "--width", 1600), opt(args, "--height", 900));
    let dimension = dimension_named(&opt(args, "--dimension", String::from("surface"))).expect("dimension must be surface, cinderdeep or skyreach");
    let quality = render::Quality { reflections: opt::<u8>(args, "--reflections", 2).min(2), ..Default::default() };
    let mut st = headless::Studio::in_dimension(opt(args, "--seed", 2026), dimension, w, h, cfg, quality);
    let origin = if dimension == Dimension::Surface { DVec3::ZERO } else { st.world.generator.arrival() };
    let base = render::Scene {
        dimension,
        fov_y: opt::<f32>(args, "--fov", 70.0).to_radians(),
        clouds: opt(args, "--clouds", 0.42),
        rain: opt(args, "--rain", 0.0),
        night_fill: opt::<f32>(args, "--night-light", 0.0).clamp(0.0, 1.0),
        horizon: cfg.horizon as f32,
        clock: 40.0,
        ..Default::default()
    };
    let mut take = |x: f64, z: f64, y: Option<f64>, up: f64, yaw: f32, pitch: f32, days: f64, path: &str| {
        let mut scene = render::Scene { eye: DVec3::new(x, 200.0, z), yaw: yaw.to_radians(), pitch: pitch.to_radians(), days, ..base };
        let t = st.settle(&scene);
        let ground = st.world.sky_at(x.floor() as i32, z.floor() as i32).max(0) as f64;
        scene.eye.y = y.unwrap_or(ground + up);
        st.shoot(&scene, path);
        println!("{path} at {x:.0},{:.0},{z:.0} loaded in {t:?}", scene.eye.y);
        println!("  {:?}\n  {:?}", st.renderer.terrain.stats, st.renderer.times);
    };
    let tour: String = opt(args, "--tour", String::new());
    if tour.is_empty() {
        let y = opt(args, "--y", f64::NAN);
        take(opt(args, "--x", origin.x), opt(args, "--z", origin.z), (!y.is_nan()).then_some(y), opt(args, "--up", 2.0), opt(args, "--yaw", 0.0), opt(args, "--pitch", -8.0), opt(args, "--time", 0.42), &args[2]);
        return;
    }
    assert_eq!(dimension, Dimension::Surface, "named biome tours are on the Surface");
    let generator = fellspar_core::worldgen::Generator::new(opt(args, "--seed", 2026));
    for (i, stop) in tour.split(',').enumerate() {
        let f: Vec<&str> = stop.trim().split(':').collect();
        let num = |k: usize, d: f64| f.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        use fellspar_core::worldgen::ruins::{Ruin, nearest};
        if let Some(k) = Ruin::ALL.into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(f[0])) {
            let Some(s) = nearest(&generator, k, 0, 0) else { continue };
            // Stand back along the line of sight and look at it.
            // The new plans face local -Z before their quarter turn.
            let (angle, distance, height) = match k {
                Ruin::Circle | Ruin::Tower | Ruin::Camp | Ruin::Vault => (30.0, 17.0, 7.0),
                Ruin::Shipwreck | Ruin::TideTemple => (200.0, 22.0, 11.0),
                Ruin::Lighthouse | Ruin::Abbey | Ruin::Beacon | Ruin::MoonShrine => (204.0, 44.0, 22.0),
                _ => (204.0, 34.0, 16.0),
            };
            let (yaw, back) = (num(1, angle + 90.0 * s.turn() as f64), num(5, distance));
            let (dx, dz) = (yaw.to_radians().sin() * back, -yaw.to_radians().cos() * back);
            let path = args[2].replace(".png", &format!("-{i:02}-{}.png", f[0].to_lowercase()));
            let y = s.y as f64 + num(3, height);
            take(s.x as f64 + 0.5 - dx, s.z as f64 + 0.5 - dz, Some(y), 0.0, yaw as f32, num(2, -14.0) as f32, num(4, 0.40), &path);
            continue;
        }
        let Some(b) = Biome::ALL.into_iter().find(|b| format!("{b:?}").eq_ignore_ascii_case(f[0])) else {
            println!("unknown biome {}", f[0]);
            continue;
        };
        let Some((x, z)) = find_biome(generator.seed, b, 0, 0, 40_000) else {
            println!("no {b:?} nearby");
            continue;
        };
        let path = args[2].replace(".png", &format!("-{i:02}-{}.png", f[0].to_lowercase()));
        // A floating island overhead should not hide the requested terrain.
        let survey = generator.surface(x as f64 + 0.5, z as f64 + 0.5, 1.0, 5);
        let up = num(3, 6.0);
        let y = (survey.has_isles && survey.isle_top[0] > survey.isle_bottom[0])
            .then(|| (survey.h[0].floor() as f64).max(0.0) + up);
        take(x as f64 + 0.5, z as f64 + 0.5, y, up, num(1, 0.0) as f32, num(2, -8.0) as f32, num(4, 0.40), &path);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if matches!(args.get(1).map(String::as_str), Some("sheet" | "shot" | "icon" | "parade" | "sounds" | "review"))
        && args.get(2).is_none_or(|a| a.starts_with("--")) {
        eprintln!("{} needs an output path. Try 'fellspar help'.", args[1]);
        std::process::exit(2);
    }
    match args.get(1).map(String::as_str) {
        Some("sheet") if args[2].to_ascii_lowercase().ends_with(".html") => {
            paint::book::write(&args[2]).expect("write texture book");
        }
        Some("sheet") => {
            let (w, h, px) = paint::contact_sheet(opt(&args, "--cols", 16), opt(&args, "--from", 0));
            save_png(&args[2], w, h, &px);
        }
        Some("icon") => {
            let n = opt(&args, "--size", 1024usize).clamp(1, 4096);
            if args.iter().any(|a| a == "--wordmark") {
                let (h, pixels) = mark::lettering(n);
                save_png(&args[2], n as u32, h as u32, &pixels);
            } else {
                save_png(&args[2], n as u32, n as u32, &mark::icon(n));
            }
        }
        Some("shot") => shot(&args),
        Some("parade") => parade(&args),
        Some("sounds") => audio::export(std::path::Path::new(&args[2])).expect("write sounds"),
        Some("bench") => bench::run(args.iter().position(|a| a == "--json").and_then(|i| args.get(i + 1)).map(String::as_str), args.iter().any(|a| a == "--quick"), &opt(&args, "--only", String::new())),
        Some("probe") => bench::probe(),
        Some("review") if args.len() > 2 => playtest::review(&args),
        Some("playtest") => std::process::exit(playtest::run(args.get(2).map(Into::into)) as i32),
        Some("help" | "--help" | "-h") => println!(
            "fellspar [--for seconds]      play, optionally closing the window after a set duration
fellspar shot <file.png>      render a view with --dimension surface|cinderdeep|skyreach or --tour a list of regions
                              use --reflections 0|1|2 for sky, screen or world and --night-light 0..1 for night brightness
fellspar parade <file.png>    render all creatures or choose one with --only Bramblehart
                              set the pose with --age, --stride, --pace, --turn and --seed, and distance with --back
fellspar sheet <file.png>     render every texture
fellspar sheet <file.html>    inspect the atlas and all its mip levels offline
fellspar icon <file.png>      paint the app icon or --wordmark at --size pixels wide
fellspar sounds <folder>      write every sound effect and some music as WAV
fellspar bench [--json f]     measure speed, or use --only play for all three dimensions
fellspar review <folder>      inspect menus and gameplay at --width, --height and --zoom
fellspar playtest [folder]    play through the game automatically and check it"
        ),
        // Anything unfamiliar is a mistake, never a reason to open a window.
        Some(other) if !other.starts_with("--") => {
            eprintln!("unknown command '{other}'. Try 'fellspar help'.");
            std::process::exit(2);
        }
        _ => {
            let limit = opt(&args, "--for", 0.0f32);
            if let Err(e) = window::run((limit > 0.0).then_some(limit)) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
}
