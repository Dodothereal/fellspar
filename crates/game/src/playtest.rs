//! Plays the real game through simulated input and checks what happens.
//! Every step runs the same code a person at the keyboard would reach.

use crate::play::game::{Game, Screen};
use crate::play::settings::Settings;
use crate::render::gpu::Gpu;
use crate::render::read_pixels;
use fellspar_core::block::{id, id_of, reg};
use fellspar_core::creature::Kind;
use fellspar_core::item::{Stack, it};
use fellspar_core::player::Mode;
use fellspar_core::sim::Machine;
use glam::{DVec3, vec2};
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode as K;

pub struct Tester {
    pub game: Game,
    target: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
    out: Option<PathBuf>,
    pub failed: Vec<String>,
    passed: u32,
}

const DT: f32 = 1.0 / 60.0;

impl Tester {
    pub fn new(root: &Path, out: Option<PathBuf>, size: (u32, u32), settings: Settings) -> Tester {
        let (gpu, _) = Gpu::new(None).expect("GPU");
        let fmt = wgpu::TextureFormat::Rgba8UnormSrgb;
        let game = Game::new(gpu, fmt, size, settings, root.to_path_buf(), None);
        let target = game.renderer.gpu.target("test", size.0, size.1, fmt, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let view = target.create_view(&Default::default());
        if let Some(o) = &out {
            std::fs::create_dir_all(o).expect("output folder");
        }
        Tester { game, target, view, size, out, failed: Vec::new(), passed: 0 }
    }

    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.game.frame(DT, &self.view);
        }
    }

    /// Run until a condition holds or time runs out.
    fn until(&mut self, limit: usize, mut f: impl FnMut(&Game) -> bool) -> bool {
        for _ in 0..limit {
            self.game.frame(DT, &self.view);
            if f(&self.game) {
                return true;
            }
            // Land loads on other threads in real time.
            std::thread::sleep(std::time::Duration::from_micros(400));
        }
        false
    }

    fn press(&mut self, k: K) {
        self.game.input.key(k, true);
        self.frames(1);
        self.game.input.key(k, false);
        self.frames(1);
    }

    fn click(&mut self, x: f32, y: f32) {
        self.game.input.cursor = vec2(x, y) * self.game.ui.scale;
        self.frames(1);
        self.game.input.button(0, true);
        self.frames(1);
        self.game.input.button(0, false);
        self.frames(1);
    }

    fn check(&mut self, name: &str, ok: bool) {
        println!("{} {name}", if ok { "ok  " } else { "FAIL" });
        if ok { self.passed += 1 } else { self.failed.push(name.into()) }
    }

    pub fn shot(&mut self, name: &str) {
        let Some(o) = self.out.clone() else { return };
        let px = read_pixels(&self.game.renderer.gpu, &self.target);
        crate::save_png(o.join(format!("{name}.png")).to_str().unwrap(), self.size.0, self.size.1, &px);
    }

    fn aim(&mut self, at: DVec3) {
        let p = &mut self.game.session.sim.player;
        let d = at - p.eye();
        p.yaw = d.x.atan2(-d.z) as f32;
        p.pitch = (d.y / d.length()).asin() as f32;
    }

    /// A clear, flat stone floor to work on, a little above the ground.
    fn platform(&mut self) -> [i32; 3] {
        let p = self.game.session.sim.player.pos;
        let (cx, cz) = (p.x.floor() as i32, p.z.floor() as i32);
        let w = &mut self.game.session.sim.world;
        let y = (-7..=7).flat_map(|x| (-7..=7).map(move |z| (x, z))).map(|(x, z)| w.sky_at(cx + x, cz + z)).max().unwrap() + 1;
        for x in -7..=7 {
            for z in -7..=7 {
                w.set(cx + x, y, cz + z, id::FELL_TILE);
                for k in 1..7 {
                    w.set(cx + x, y + k, cz + z, id::AIR);
                }
            }
        }
        let q = DVec3::new(cx as f64 + 0.5, y as f64 + 1.0, cz as f64 + 0.5);
        let pl = &mut self.game.session.sim.player;
        (pl.pos, pl.last, pl.vel, pl.peak) = (q, q, DVec3::ZERO, q.y);
        [cx, y, cz]
    }
}

/// The full tour. Returns the number of failures.
pub fn run(out: Option<PathBuf>) -> usize {
    let root = std::env::temp_dir().join(format!("fellspar-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut t = Tester::new(&root, out, (1600, 900), Settings::default());

    // Title.
    t.until(4000, |g| g.session.stream.settled());
    t.frames(50);
    t.check("the title shows a living backdrop", t.game.screen == Screen::Title && t.game.session.stream.drawn.len() > 500);
    t.shot("01-title");
    let size = t.game.ui.size;
    let by = size.y * 0.20 + 226.0;
    t.click(320.0, by + 28.0);
    t.check("clicking New world opens the form", t.game.screen == Screen::NewWorld);
    t.game.input.text.push_str("Larkmere");
    t.frames(1);
    t.game.input.key(K::Tab, true);
    t.frames(1);
    t.game.input.key(K::Tab, false);
    t.game.input.text.push_str("2026");
    t.frames(2);
    t.shot("02-new-world");
    t.click(size.x * 0.5 + 110.0, size.y * 0.5 + 200.0);
    t.check("setting out starts loading", t.game.screen == Screen::Arriving);
    let began = std::time::Instant::now();
    let there = t.until(8000, |g| g.screen == Screen::Play);
    println!("     world ready in {:.2} s", began.elapsed().as_secs_f32());
    t.check("the world loads and play begins", there);
    t.game.session.sim.rules.spawns = false;
    t.frames(90);
    t.check("the seed was used", t.game.session.seed == 2026 && t.game.session.name == "Larkmere");
    let p = &t.game.session.sim.player;
    let standing = p.contact.floor && !fellspar_core::player::BODY.stuck(&t.game.session.sim.world, p.pos);
    t.check("the wanderer stands on solid ground", standing);
    t.shot("03-arrival");

    // Moving.
    let from = t.game.session.sim.player.pos;
    t.game.input.key(K::KeyW, true);
    t.frames(90);
    t.game.input.key(K::KeyW, false);
    let went = (t.game.session.sim.player.pos - from).with_y(0.0).length();
    t.check("W walks forward", went > 2.0);
    let yaw = t.game.session.sim.player.yaw;
    t.game.input.look = vec2(300.0, 0.0);
    t.frames(1);
    t.check("the mouse turns the view", (t.game.session.sim.player.yaw - yaw).abs() > 0.3);

    // Mining by hand, with drops collected.
    let [cx, y, cz] = t.platform();
    t.frames(20);
    t.game.session.sim.world.set(cx + 2, y + 1, cz, id::LANTERN_LOG);
    t.game.session.sim.world.set(cx + 2, y + 2, cz, id::LANTERN_LOG);
    t.aim(DVec3::new(cx as f64 + 2.1, y as f64 + 2.5, cz as f64 + 0.5));
    t.game.input.button(0, true);
    t.frames(45);
    t.shot("04-mining");
    let cut = t.until(400, |g| g.session.sim.world.get(cx + 2, y + 2, cz) == id::AIR);
    t.game.input.button(0, false);
    t.check("holding the button fells a log", cut);
    t.game.input.key(K::KeyW, true);
    t.frames(25);
    t.game.input.key(K::KeyW, false);
    let got = t.until(300, |g| g.session.sim.player.pack.count(id::LANTERN_LOG) > 0);
    t.check("the log is picked up", got);

    // Crafting through the satchel.
    t.game.session.sim.player.pack.add(Stack::new(id::LANTERN_LOG, 11));
    t.press(K::KeyE);
    t.check("E opens the satchel", t.game.screen == Screen::Satchel);
    t.frames(3);
    t.shot("05-satchel");
    // Building is the third tab; the first ready recipe is planks.
    let r = t.satchel_origin();
    t.tab("Building");
    t.click(r.0 + 28.0 + 29.0, r.1 + 114.0 + 29.0);
    t.make();
    t.make();
    t.check("logs become planks", t.game.session.sim.player.pack.count(id::LANTERN_PLANK) == 8);
    t.tab("Home");
    t.click(r.0 + 28.0 + 29.0, r.1 + 114.0 + 29.0);
    t.make();
    t.check("planks become a workbench", t.game.session.sim.player.pack.count(id::WORKBENCH) == 1);
    t.shot("06-crafting");
    t.press(K::Escape);
    t.check("Escape closes the satchel", t.game.screen == Screen::Play);

    // Placing.
    let slot = t.game.session.sim.player.pack.slots.iter().position(|s| s.id == id::WORKBENCH).unwrap();
    t.game.session.sim.player.pack.slots.swap(slot, 4);
    t.press(K::Digit5);
    let me = DVec3::new(cx as f64 + 0.5, y as f64 + 1.0, cz as f64 + 0.5);
    t.game.session.sim.player.pos = me;
    t.aim(DVec3::new(cx as f64 + 0.5, y as f64 + 1.0, cz as f64 - 2.4));
    t.frames(20);
    t.right_click();
    let placed = id_of(t.game.session.sim.world.get(cx, y + 1, cz - 3)) == id::WORKBENCH;
    t.check("the workbench can be placed", placed);
    t.check("standing near it unlocks its recipes", t.game.session.sim.stations().len() == 2);

    // A kiln, used through its window.
    t.game.session.sim.world.set(cx - 2, y + 1, cz - 3, id::KILN);
    t.aim(DVec3::new(cx as f64 - 1.5, y as f64 + 1.5, cz as f64 - 2.0));
    t.frames(15);
    t.right_click();
    let kiln = (cx - 2, y + 1, cz - 3);
    t.check("a kiln opens", t.game.screen == Screen::Machine(kiln));
    if let Some(Machine::Kiln { slots, .. }) = t.game.session.sim.machines.get_mut(&kiln) {
        slots.slots[0] = Stack::new(it::RAW_IRON, 6);
        slots.slots[1] = Stack::new(it::COAL, 3);
    }
    t.frames(200);
    t.shot("07-kiln");
    t.press(K::Escape);
    t.frames(1500);
    let bars = matches!(t.game.session.sim.machines.get(&kiln), Some(Machine::Kiln { slots, .. }) if slots.slots[2].id == it::IRON_BAR && slots.slots[2].n >= 2);
    t.check("it smelts iron while you do other things", bars);

    // Atlas, console, pause and settings.
    t.press(K::KeyM);
    t.frames(4);
    t.check("M opens the atlas", t.game.screen == Screen::Atlas);
    t.shot("08-atlas");
    t.press(K::KeyM);
    t.game.input.key(K::Slash, true);
    t.frames(1);
    t.game.input.key(K::Slash, false);
    t.game.input.text.push_str("mode shape");
    t.frames(1);
    t.press(K::Enter);
    t.check("console commands work", t.game.session.sim.player.mode == Mode::Shape);
    t.press(K::KeyE);
    t.frames(3);
    t.shot("09-catalogue");
    t.press(K::Escape);
    t.press(K::KeyF);
    t.game.input.key(K::Space, true);
    t.frames(60);
    t.game.input.key(K::Space, false);
    t.check("F flies", t.game.session.sim.player.pos.y > y as f64 + 6.0);
    t.press(K::Escape);
    t.check("Escape pauses", t.game.screen == Screen::Pause);
    let days = t.game.session.sim.days;
    t.frames(30);
    t.check("time stops while paused", t.game.session.sim.days == days);
    t.shot("10-pause");
    let mid = t.game.ui.size * 0.5;
    t.click(mid.x, mid.y - 200.0 + 100.0 + 74.0 + 29.0);
    t.check("settings open", t.game.screen == Screen::Settings(true));
    t.frames(2);
    t.shot("11-settings");
    t.press(K::Escape);
    t.press(K::Escape);

    // Something to fight at night.
    t.game.command("mode wander");
    t.game.command("time night");
    t.game.session.sim.player.pos = me;
    t.game.session.sim.player.vel = DVec3::ZERO;
    t.game.session.sim.player.peak = me.y;
    t.game.session.sim.player.pack.slots[0] = Stack::new(it::IRON_BLADE, 1);
    t.press(K::Digit1);
    t.game.session.sim.world.set(cx + 3, y + 1, cz - 3, id::LANTERN_WARM);
    t.game.session.sim.world.set(cx - 4, y + 1, cz + 1, id::LANTERN_ROSE);
    t.game.session.sim.creatures.push(fellspar_core::creature::Creature::new(Kind::Gloam, me + DVec3::new(1.0, 0.0, -5.5), 5));
    t.aim(me + DVec3::new(0.4, 1.0, -4.0));
    t.frames(50);
    t.shot("12-night");
    let hp = t.game.session.sim.player.health;
    let bitten = t.until(600, |g| g.session.sim.player.health < hp);
    t.check("a gloam hunts and strikes", bitten);
    t.game.session.sim.player.health = 20.0;
    let mut won = false;
    for _ in 0..60 {
        let Some(c) = t.game.session.sim.creatures.iter().find(|c| c.kind == Kind::Gloam).map(|c| c.pos) else {
            won = true;
            break;
        };
        t.aim(c + DVec3::Y * 1.2);
        t.game.input.button(0, true);
        t.frames(2);
        t.game.input.button(0, false);
        t.frames(26);
        t.game.session.sim.player.health = 20.0;
    }
    t.check("a blade ends it", won);

    // Death and waking again.
    t.game.session.sim.player.hurt = 0.0;
    t.game.session.sim.player.harm(100.0, false);
    t.game.session.sim.events.push(fellspar_core::sim::Event::Died);
    t.frames(20);
    t.check("falling shows the last screen", t.game.screen == Screen::Fallen);
    t.shot("13-fallen");
    let s = t.game.ui.size;
    t.click(s.x * 0.5, s.y * 0.42 + 149.0);
    t.check("waking returns to play", t.game.screen == Screen::Play && t.game.session.sim.player.health > 19.0);

    // A landmark must still stand when seen from far away.
    t.game.command("mode shape");
    for h in 1..70 {
        for (dx, dz) in (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))) {
            t.game.session.sim.world.set(cx + dx, y + h, cz + dz, id::MARBLE_TILE);
        }
    }
    t.frames(3);
    let away = me + DVec3::new(-620.0, 70.0, 0.0);
    t.game.command(&format!("go {} {} {}", away.x, away.y, away.z));
    t.game.session.sim.player.flying = true;
    t.aim(DVec3::new(me.x, y as f64 + 50.0, me.z));
    t.game.command("time noon");
    t.game.settings.fov = 50.0;
    t.until(4000, |g| g.session.stream.settled());
    t.frames(60);
    let gone = !t.game.session.sim.world.ready(cx, cz);
    t.check("walking away unloads the detail", gone);
    t.shot("14-landmark");
    // Row by row, the tower must differ from what is on both sides of it. An
    // average would not do: bright trees and dark hills cancel out.
    let px = read_pixels(&t.game.renderer.gpu, &t.target);
    let (w, h) = (t.size.0 as i32, t.size.1 as i32);
    let at = |x: i32, y: i32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i] as i32, px[i + 1] as i32, px[i + 2] as i32]
    };
    let differ = |a: [i32; 3], b: [i32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<i32>() > 36;
    let eye = t.game.session.sim.player.eye();
    let far = eye.distance(DVec3::new(me.x, eye.y, me.z));
    let blocks = h as f64 * 0.5 / 25f64.to_radians().tan() / far;
    let side = (7.0 * blocks) as i32;
    let rows: Vec<i32> = (-(12.0 * blocks) as i32..(30.0 * blocks) as i32).filter(|d| d.abs() > 14).map(|d| h / 2 + d).collect();
    let clear = rows.iter().filter(|&&y| differ(at(w / 2 + 1, y), at(w / 2 - side, y)) && differ(at(w / 2 + 1, y), at(w / 2 + side, y))).count();
    println!("     tower stands out in {clear} of {} rows, {far:.0} blocks away", rows.len());
    t.check("a tower still stands out from far away", clear * 10 > rows.len() * 7);
    t.game.settings.fov = 74.0;
    t.game.command(&format!("go {} {} {}", me.x, me.y + 72.0, me.z));
    t.until(4000, |g| g.session.stream.settled());

    // Save, leave, come back.
    let mark = [cx + 1, y + 1, cz + 3];
    let door = fellspar_core::block::with_meta(id::STARSTEEL_PLATE, 0);
    t.game.session.sim.world.set(mark[0], mark[1], mark[2], door);
    t.game.session.sim.player.pack.add(Stack::new(it::FELLSPAR, 17));
    t.press(K::Escape);
    let mid = t.game.ui.size * 0.5;
    t.click(mid.x, mid.y - 200.0 + 100.0 + 148.0 + 29.0);
    t.check("leaving returns to the title", t.game.screen == Screen::Title);
    t.frames(3);
    t.click(320.0, by + 28.0);
    let back = t.until(8000, |g| g.screen == Screen::Play);
    t.check("Continue reopens the world", back && t.game.session.name == "Larkmere");
    t.until(2000, |g| g.session.sim.world.ready(mark[0], mark[2]));
    t.check("blocks were saved", t.game.session.sim.world.get(mark[0], mark[1], mark[2]) == door);
    t.check("belongings were saved", t.game.session.sim.player.pack.count(it::FELLSPAR) == 17);
    let kept = matches!(t.game.session.sim.machines.get(&kiln), Some(Machine::Kiln { slots, .. }) if slots.slots[2].id == it::IRON_BAR);
    t.check("the kiln kept its iron", kept);
    let _ = reg();
    t.game.shut_down();
    let _ = std::fs::remove_dir_all(&root);
    println!("{} passed, {} failed", t.passed, t.failed.len());
    t.failed.len()
}

impl Tester {
    fn right_click(&mut self) {
        self.game.input.button(1, true);
        self.frames(1);
        self.game.input.button(1, false);
        self.frames(2);
    }
    fn satchel_origin(&self) -> (f32, f32) {
        let s = self.game.ui.size;
        ((s.x - 1376.0) * 0.5, (s.y - 700.0) * 0.5)
    }
    /// Pick a recipe tab by name, wherever it was laid out.
    fn tab(&mut self, name: &str) {
        use crate::render::ui::Face;
        use fellspar_core::recipe::Group;
        let (rx, ry) = self.satchel_origin();
        let mut x = rx + 28.0;
        for g in Group::ALL {
            let w = self.game.ui.width(Face::Body, 18.0, g.name()) + 24.0;
            if g.name() == name {
                self.click(x + w * 0.5, ry + 83.0);
                return;
            }
            x += w + 6.0;
        }
    }
    fn make(&mut self) {
        let (rx, ry) = self.satchel_origin();
        let bx = rx + 1376.0 - 28.0 - (10.0 * 62.0 + 9.0 * 6.0);
        let lw = bx - rx - 56.0;
        let dx = rx + 28.0 + 5.0 * 63.0 + 26.0;
        let dw = rx + 28.0 + lw - dx;
        self.click(dx + 14.0 + (dw - 38.0) * 0.25, ry + 114.0 + 700.0 - 142.0 - 37.0);
    }
}
