//! An audiovisual integration test. By default this only needs a graphics
//! device. Set FELLSPAR_CAPTURE to a directory to record the same inputs
//! as 1080p60 video with game audio using a local FFmpeg installation.
mod boathouse;
mod fleet;
mod shallows;
mod tide;
mod vigils;

use super::*;
use std::io::Write;
use std::process::{Child, Command, Stdio};

fn encoder() -> Command {
    let cmd = std::env::var_os("FELLSPAR_FFMPEG").unwrap_or_else(|| "ffmpeg".into());
    let mut ffmpeg = Command::new(cmd);
    ffmpeg.args(["-v", "error", "-y"]);
    ffmpeg
}

struct Walk<F> {
    t: Tester,
    mix: F,
    samples: Vec<f32>,
    video: Option<Child>,
}

impl<F: FnMut(&mut [f32])> Walk<F> {
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.t.frame(DT);
            let start = self.samples.len();
            self.samples.resize(start + 2 * 800, 0.0);
            (self.mix)(&mut self.samples[start..]);
            if let Some(video) = &mut self.video {
                let pixels = read_pixels(&self.t.game.renderer.gpu, &self.t.target);
                video
                    .stdin
                    .as_mut()
                    .unwrap()
                    .write_all(&pixels)
                    .expect("record frame");
            }
        }
    }

    fn key(&mut self, key: K) {
        self.t.game.input.key(key, true);
        self.frames(1);
        self.t.game.input.key(key, false);
        self.frames(1);
    }

    fn look(&mut self, x: f32, y: f32, n: usize) {
        let ease = |i: usize| {
            let t = i as f32 / n as f32;
            t * t * (3.0 - 2.0 * t)
        };
        for i in 0..n {
            self.t.game.input.look = vec2(x, y) * (ease(i + 1) - ease(i));
            self.frames(1);
        }
    }

    fn click(&mut self, r: Rect, dwell: usize) {
        let a = self.t.game.input.cursor;
        let b = r.mid() * self.t.game.ui.scale;
        for i in 1..=12 {
            self.t.game.input.cursor = a.lerp(b, i as f32 / 12.0);
            self.frames(1);
        }
        self.frames(dwell);
        self.t.game.input.button(0, true);
        self.frames(5);
        self.t.game.input.button(0, false);
        self.frames(3);
    }

    fn cross(&mut self, to: Dimension) {
        self.key(K::KeyM);
        assert!(self.t.until(400, Game::map_ready));
        let layout = TravelLayout::new(self.t.game.ui.size);
        self.frames(25);
        self.click(layout.choice(to), 9);
        self.frames(26);
        self.t.shot(&format!("map-{}", to.name()));
        self.click(layout.cross(), 11);
        assert_eq!(self.t.game.session.sim.dimension(), to);
        // Keep a short view of the loading art. The map and world streaming
        // jobs are not tied to the simulation clock.
        self.wait_for_land();
    }

    fn wait_for_land(&mut self) {
        for _ in 0..38 {
            if self.t.game.screen != Screen::Arriving {
                break;
            }
            self.frames(1);
        }
        assert!(self.t.until(5000, |g| g.screen == Screen::Play
            && g.session.stream.settled()));
        self.t.game.session.sim.rules.spawns = false;
        self.frames(32);
    }

    fn finish(mut self, scratch: &Path, file: &str) {
        let frames = self.samples.len() / 1600;
        assert!(frames > 1200 && self.samples.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let peak = self.samples.iter().map(|x| x.abs()).fold(0.0, f32::max);
        assert!(peak > 0.05, "silent mix");
        println!("{frames} gameplay frames, {peak:.3} peak audio amplitude");
        if let Some(mut video) = self.video.take() {
            assert!(video.wait().unwrap().success());
            let pcm = scratch.join("sound.f32");
            std::fs::write(&pcm, bytemuck::cast_slice(&self.samples)).unwrap();
            let out = self
                .t
                .out
                .as_ref()
                .unwrap()
                .join(file);
            let status = encoder()
                .arg("-i")
                .arg(scratch.join("video.mp4"))
                .args(["-f", "f32le", "-ar", "48000", "-ac", "2", "-i"])
                .arg(pcm)
                .args([
                    "-c:v",
                    "copy",
                    "-c:a",
                    "aac",
                    "-b:a",
                    "192k",
                    "-shortest",
                    "-movflags",
                    "+faststart",
                ])
                .arg(out)
                .status()
                .expect("mux sound and picture");
            assert!(status.success());
        }
    }
}

fn prepare() -> (PathBuf, Walk<impl FnMut(&mut [f32])>) {
    let capture = std::env::var_os("FELLSPAR_CAPTURE").map(PathBuf::from);
    let root = std::env::temp_dir().join(format!(
        "fellspar-walk-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let size = if capture.is_some() {
        (1920, 1080)
    } else {
        (960, 540)
    };
    let stills = capture.clone().or_else(|| std::env::var_os("FELLSPAR_STILLS").map(PathBuf::from));
    let mut t = Tester::new(&root, stills, size, Settings::default());
    let (audio, mix) = crate::audio::Audio::offscreen();
    t.game.audio = Some(audio);
    assert!(t.until(5000, |g| g.session.stream.settled()));
    let video = capture.map(|_| {
        encoder()
            .args([
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                "1920x1080",
                "-r",
                "60",
                "-i",
                "-",
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "16",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(root.join("video.mp4"))
            .stdin(Stdio::piped())
            .spawn()
            .expect("start FFmpeg")
    });
    let w = Walk {
        t,
        mix,
        video,
        samples: Vec::new(),
    };
    (root, w)
}

#[test]
#[ignore = "requires a GPU and exercises the full game and stereo mixer"]
fn day_on_the_trail() {
    let (root, mut w) = prepare();
    w.frames(75);
    w.t.shot("title");
    w.t.game.create("Larkmere", "2026", Mode::Wander).unwrap();
    let p = &mut w.t.game.session.sim.player;
    p.pack.slots[0] = Stack::EMPTY;
    for (i, (id, n)) in [
        (it::IRON_PICK, 1),
        (it::BOW, 1),
        (it::IRON_BLADE, 1),
        (it::BARLEY_LOAF, 3),
        (id::LANTERN_LOG, 6),
        (id::LANTERN_PLANK, 2),
        (id::LANTERN_WARM, 8),
        (id::FELL_BRICK, 32),
        (id::GLASS, 16),
        (it::ARROW, 16),
    ]
    .into_iter()
    .enumerate()
    {
        p.pack.slots[i + 1] = Stack::new(id, n);
    }
    p.hunger = 11.0;
    w.wait_for_land();
    w.t.shot("meadow");
    let start = w.t.game.session.sim.player.pos;
    w.t.game.input.key(K::KeyW, true);
    w.look(-112.0, 38.0, 34);
    w.key(K::Space);
    w.frames(24);
    w.t.game.input.key(K::KeyW, false);
    w.look(136.0, -56.0, 41);
    assert!(w.t.game.session.sim.player.pos.distance(start) > 2.0);
    w.key(K::Digit2);
    w.frames(30);
    w.t.shot("pick");
    w.t.game.input.button(0, true);
    w.frames(7);
    w.t.shot("swing");
    w.t.game.input.button(0, false);
    w.frames(30);
    w.key(K::Digit3);
    w.frames(22);
    w.t.game.input.button(1, true);
    w.frames(60);
    assert_eq!(w.t.game.session.sim.draw, 1.0);
    w.t.shot("aim");
    w.frames(14);
    w.t.game.input.button(1, false);
    w.frames(24);
    assert_eq!(w.t.game.session.sim.player.pack.count(it::ARROW), 15);
    w.key(K::Digit5);
    w.frames(26);
    w.t.game.input.button(1, true);
    w.frames(14);
    w.t.shot("loaf");
    w.t.game.input.button(1, false);
    w.frames(28);
    assert!(w.t.game.session.sim.player.hunger > 16.0);
    w.key(K::KeyE);
    let l = BagLayout::new(w.t.game.ui.size);
    w.frames(18);
    w.click(l.tab(Group::Home), 6);
    w.click(l.recipe(0), 9);
    w.frames(18);
    w.t.shot("ingredients");
    w.click(l.ingredient(2), 28);
    w.click(l.make(), 9);
    assert_eq!(w.t.game.session.sim.player.pack.count(id::LANTERN_PLANK), 6);
    w.click(l.previous_recipe(), 10);
    w.frames(20);
    w.t.shot("workbench");
    w.click(l.make(), 16);
    assert_eq!(w.t.game.session.sim.player.pack.count(id::WORKBENCH), 1);
    w.frames(23);
    w.key(K::Escape);
    w.key(K::Digit4);
    w.frames(25);
    w.cross(Dimension::Cinder);
    w.t.shot("cinder");
    w.t.game.input.key(K::KeyW, true);
    w.look(121.0, 22.0, 49);
    w.t.game.input.key(K::KeyW, false);
    w.t.game.input.button(0, true);
    w.frames(8);
    w.t.game.input.button(0, false);
    w.look(-186.0, -62.0, 52);
    w.key(K::Digit8);
    w.frames(35);
    w.t.shot("lamp");
    w.cross(Dimension::Aether);
    w.t.shot("skyreach");
    let start = w.t.game.session.sim.player.pos;
    w.t.game.input.key(K::KeyW, true);
    w.frames(57);
    w.key(K::Digit2);
    w.frames(132);
    w.t.game.input.key(K::KeyW, false);
    w.look(-218.0, -46.0, 70);
    w.t.shot("bridge");
    w.frames(44);
    let p = &w.t.game.session.sim.player;
    assert!(!p.dead && p.contact.floor && p.pos.z < start.z - 10.0);
    w.finish(&root, "Fellspar-walkthrough.mp4");
    std::fs::remove_dir_all(&root).unwrap();
}
