//! Plays the real game through simulated input and checks what happens.
//! Every step runs the same code a person at the keyboard would reach.

#[cfg(test)]
mod adventures;

use crate::play::game::{Game, Screen};
use crate::play::screens::{BagLayout, TravelLayout};
use fellspar_core::worldgen::Dimension;
use crate::render::ui::Rect;
use fellspar_core::recipe::Group;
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

    pub fn frame(&mut self, dt: f32) {
        self.game.frame(dt, &self.view);
    }

    pub fn frames(&mut self, n: usize) {
        for _ in 0..n { self.frame(DT); }
    }

    /// Run until a condition holds or time runs out.
    pub(crate) fn until(&mut self, limit: usize, mut f: impl FnMut(&Game) -> bool) -> bool {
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
    let by = size.y * 0.48;
    t.click(size.x * 0.5, by);
    t.check("clicking New world opens the form", t.game.screen == Screen::NewWorld);
    t.game.input.text.push_str("Larkmere");
    t.frames(1);
    t.game.input.key(K::Tab, true);
    t.frames(1);
    t.game.input.key(K::Tab, false);
    t.game.input.text.push_str("2026");
    t.frames(2);
    t.shot("02-new-world");
    t.click(size.x * 0.5 + 125.0, size.y * 0.5 + 270.0);
    t.check("setting out starts loading", t.game.screen == Screen::Arriving);
    let began = std::time::Instant::now();
    let there = t.until(8000, |g| g.screen == Screen::Play);
    println!("     world ready in {:.2} s", began.elapsed().as_secs_f32());
    t.check("the world loads and play begins", there);
    t.frames(90);
    t.check("the seed was used", t.game.session.seed == 2026 && t.game.session.name == "Larkmere");
    let p = &t.game.session.sim.player;
    let standing = p.contact.floor && !fellspar_core::player::BODY.stuck(&t.game.session.sim.world, p.pos);
    t.check("the wanderer stands on solid ground", standing);
    t.shot("03-arrival");
    // Let the real population system run first. The rest of the tour uses
    // a fixed cast so that attacks cannot interrupt inventory operations.
    let s = &t.game.session;
    let eye = s.sim.player.eye();
    let look = s.sim.player.look();
    let mut visible = Vec::new();
    for c in &s.sim.creatures {
        let traits = c.kind.traits();
        let to = c.pos + DVec3::Y * traits.body.height * 0.65;
        if c.kind.is_living() && !traits.hostile && eye.distance_squared(to) < 36.0 * 36.0
            && (to - eye).normalize_or_zero().dot(look) > 0.80 && fellspar_core::physics::player_sight(&s.sim.world, eye, to)
        {
            visible.push(c.kind);
        }
    }
    println!("     wildlife at spawn: {visible:?}");
    t.check("wildlife is visible ahead on arrival", !visible.is_empty());
    t.game.session.sim.rules.spawns = false;

    let lens = |g: &Game| (g.session.camera(0.0, &g.settings).fov_y * 0.5).tan();
    let normal = lens(&t.game);
    t.game.input.key(K::KeyZ, true);
    t.frames(3);
    let moving = lens(&t.game);
    t.frames(16);
    let zoomed = lens(&t.game);
    t.check("holding Z eases into the selected magnification", normal > moving && moving > zoomed
        && (normal / zoomed - t.game.settings.magnification).abs() < 0.01);
    t.shot("03c-zoom");
    t.game.session.sim.creatures.clear();
    t.game.input.key(K::KeyZ, false);
    t.frames(12);
    t.check("releasing Z restores the previous lens", (normal - lens(&t.game)).abs() < 0.0001);
    t.game.input.key(K::KeyZ, true);
    t.frames(12);
    t.game.lost_focus();
    t.check("focus loss cancels a held zoom", t.game.screen == Screen::Pause && !t.game.input.down(K::KeyZ)
        && (normal - lens(&t.game)).abs() < 0.0001);
    t.game.input.key(K::KeyZ, true);
    t.game.input.button(1, true);
    t.press(K::Escape);
    t.check("resuming with Escape drops keys and mouse buttons pressed while paused",
        t.game.screen == Screen::Play && !t.game.input.down(K::KeyZ) && !t.game.input.buttons[1]
        && (normal - lens(&t.game)).abs() < 0.0001);
    t.game.input.key(K::KeyZ, false);
    t.game.input.button(1, false);
    let budget = t.game.settings.wildlife;
    t.game.settings.wildlife = 0;
    t.game.session.sim.rules.spawns = true;
    t.game.command("/call Tuftling 5");
    t.frames(68);
    let animals = &t.game.session.sim.creatures;
    t.check("a zero wildlife budget leaves manually summoned animals in place",
        animals.iter().filter(|c| c.kind == Kind::Tuftling && c.summoned).count() == 5
        && !animals.iter().any(|c| c.kind.is_living() && !c.summoned));
    t.game.settings.wildlife = budget;
    t.game.session.sim.rules.spawns = false;
    t.game.session.sim.creatures.clear();
    t.press(K::KeyH);
    let before_guide = t.game.session.sim.tick;
    t.shot("03b-guide");
    t.press(K::ArrowRight);
    t.press(K::Digit9);
    t.check("9 opens the wildlife guide", t.game.guide_page() == Some(8));
    t.shot("03d-wildlife");
    t.press(K::Digit0);
    t.check("0 opens the building materials guide", t.game.guide_page() == Some(9));
    t.shot("03e-materials");
    t.press(K::Digit4);
    t.frames(10);
    t.check("reading the guide pauses the world", t.game.screen == Screen::Guide(false) && t.game.session.sim.tick == before_guide);
    t.press(K::Escape);
    t.check("closing the guide resumes play", t.game.screen == Screen::Play);
    t.press(K::F3);
    t.frames(24);
    t.shot("03a-diagnostics");
    t.press(K::F3);

    let scale = t.game.settings.scale;
    let ui_scale = t.game.ui.scale;
    t.game.settings.auto_fps = 60;
    for _ in 0..36 { t.frame(1.0 / 35.0); }
    let adapted = t.game.renderer.quality.scale;
    t.check("Auto FPS scales the scene independently of the HUD and saved preference",
        adapted < scale && t.game.ui.scale == ui_scale && t.game.settings.scale == scale);
    t.press(K::Escape);
    for _ in 0..33 { t.frame(1.0 / 24.0); }
    t.check("paused frames do not lower resolution", t.game.renderer.quality.scale == adapted);
    t.press(K::Escape);
    t.game.settings.auto_fps = 0;
    t.frames(2);
    t.check("turning off Auto FPS restores full selected detail", t.game.renderer.quality.scale == scale);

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
    let l = BagLayout::new(t.game.ui.size);
    t.click_rect(l.tab(Group::Building));
    t.click_rect(l.recipe(0));
    t.click_rect(l.make());
    t.click_rect(l.make());
    t.check("logs become planks", t.game.session.sim.player.pack.count(id::LANTERN_PLANK) == 8);
    t.click_rect(l.tab(Group::Home));
    t.click_rect(l.recipe(0));
    t.click_rect(l.make());
    t.check("planks become a workbench", t.game.session.sim.player.pack.count(id::WORKBENCH) == 1);
    t.game.input.cursor = l.ingredient(2).mid() * t.game.ui.scale;
    t.frames(2);
    t.shot("06-crafting");
    t.click_rect(l.ingredient(2));
    t.check("clicking missing planks finds a recipe using the wood in the pack",
        t.game.search_text() == fellspar_core::item::item(id::LANTERN_PLANK).name);
    t.shot("06a-component");
    t.click_rect(l.make());
    t.click_rect(l.previous_recipe());
    t.check("recipe back restores the original page", t.game.search_text().is_empty());
    t.click_rect(l.make());
    t.check("a component can be made and used without searching again", t.game.session.sim.player.pack.count(id::WORKBENCH) == 2);
    let bench = t.game.session.sim.player.pack.slots.iter().position(|s| s.id == id::WORKBENCH);
    if let Some(slot) = bench {
        t.game.input.cursor = l.slot(slot).mid() * t.game.ui.scale;
        t.press(K::Digit5);
        t.check("hover and 5 moves the bench to the belt", t.game.session.sim.player.pack.slots[4].id == id::WORKBENCH);
        t.press(K::Digit5);
        t.check("the swap can be reversed", t.game.session.sim.player.pack.slots[slot].id == id::WORKBENCH);
    }
    t.click_rect(l.search(false));
    t.game.input.text.push('e');
    t.press(K::KeyE);
    t.game.input.text.push_str("mber");
    t.frames(1);
    t.game.input.text.push(' ');
    t.frames(1);
    t.game.input.text.push_str("stone");
    t.frames(1);
    t.check("a focused search accepts E and spaces", t.game.screen == Screen::Satchel && t.game.search_text() == "ember stone");
    t.press(K::Escape);
    t.check("Escape closes the satchel", t.game.screen == Screen::Play);

    // Placing.
    if let Some(slot) = bench {
        t.game.session.sim.player.pack.slots.swap(slot, 4);
    } else {
        // Keep testing placement and the rest of the tour after a craft failure.
        t.game.session.sim.player.pack.slots[4] = Stack::new(id::WORKBENCH, 1);
    }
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
    let charted = t.until(600, Game::map_ready);
    t.check("M opens the atlas", t.game.screen == Screen::Atlas && charted);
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
    t.click(mid.x + 123.0, mid.y - 156.0);
    t.check("the pause menu opens Adventures", t.game.screen == Screen::Journal(true));
    t.press(K::Digit5);
    t.shot("10-adventures");
    t.press(K::KeyJ);
    t.check("the journal preserves pause and time", t.game.screen == Screen::Pause && t.game.session.sim.days == days);
    t.click(mid.x - 123.0, mid.y - 156.0);
    t.check("the pause menu opens the guide", t.game.screen == Screen::Guide(true));
    t.press(K::KeyH);
    t.check("a guide opened from pause returns to pause", t.game.screen == Screen::Pause);
    t.click(mid.x, mid.y);
    t.check("settings open", t.game.screen == Screen::Settings(true));
    t.frames(2);
    t.shot("11-settings");
    t.check("FPS starts visible", t.game.settings.show_fps);
    t.click(mid.x + 282.0, mid.y + 262.0);
    t.check("FPS can be hidden", !t.game.settings.show_fps);
    t.click(mid.x + 282.0, mid.y + 262.0);
    t.check("FPS can be restored", t.game.settings.show_fps);
    t.click(mid.x + 185.0, mid.y + 348.0);
    t.check("night light adjusts independently of brightness",
        t.game.settings.night_fill > 0.8 && t.game.settings.brightness == 1.0);
    t.click(mid.x + 12.0, mid.y + 348.0);
    t.check("night light returns to the original contrast", t.game.settings.night_fill == 0.0);
    t.click(mid.x - 26.0, mid.y + 348.0);
    t.check("brightness adjusts", t.game.settings.brightness > 1.4);
    t.click(mid.x - 116.5, mid.y + 348.0);
    t.check("brightness returns to neutral", t.game.settings.brightness == 1.0);
    t.press(K::Escape);
    t.check("settings persist", Settings::load(&root) == t.game.settings);
    t.press(K::Escape);

    // Something to fight at night.
    let response = t.game.command("mode wander");
    t.game.session.say(response);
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
    let frozen_age = t.game.session.sim.lost_pack().map(|c| c.age);
    t.frames(10);
    t.check("recovery timer pauses until you wake", frozen_age.is_some() && frozen_age == t.game.session.sim.lost_pack().map(|c| c.age));
    let s = t.game.ui.size;
    t.click(s.x * 0.5, s.y * 0.5 + 96.0);
    let awake = t.until(1200, |g| g.screen == Screen::Play);
    t.check("waking returns to play", awake && t.game.session.sim.player.health > 19.0);

    t.frames(4);
    t.check("your pack is marked after waking", t.game.session.sim.lost_pack().is_some());
    t.shot("13a-recovery");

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
    t.check("going to unloaded land pauses movement", t.game.screen == Screen::Arriving);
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
    t.click(mid.x, mid.y + 78.0);
    t.check("leaving returns to the title", t.game.screen == Screen::Title);
    t.frames(3);
    t.click(size.x * 0.5, by);
    let back = t.until(8000, |g| g.screen == Screen::Play);
    t.check("Continue reopens the world", back && t.game.session.name == "Larkmere");
    t.until(2000, |g| g.session.sim.world.ready(mark[0], mark[2]));
    t.check("blocks were saved", t.game.session.sim.world.get(mark[0], mark[1], mark[2]) == door);
    t.check("belongings were saved", t.game.session.sim.player.pack.count(it::FELLSPAR) == 17);
    let kept = matches!(t.game.session.sim.machines.get(&kiln), Some(Machine::Kiln { slots, .. }) if slots.slots[2].id == it::IRON_BAR);
    t.check("the kiln kept its iron", kept);
    t.crossings(mark);
    let _ = reg();

    // A failed window-close save must leave the session and last good
    // header available. Use a directory in place of the temporary file
    // so the test works identically on Windows and as an administrator.
    let folder = std::fs::read_dir(root.join("worlds")).unwrap().next().unwrap().unwrap().path();
    let part = folder.join("world.part");
    let previous = std::fs::read(folder.join("world.json")).unwrap();
    std::fs::create_dir(&part).unwrap();
    let kept_open = !t.game.shut_down();
    t.check("a failed close keeps the world and last save", kept_open && !t.game.session.is_backdrop()
        && std::fs::read(folder.join("world.json")).unwrap() == previous);
    std::fs::remove_dir(&part).unwrap();
    let saved = t.game.shut_down();
    t.check("retrying the close saves cleanly", saved);
    t.game.leave();
    let last = std::fs::read(folder.join("world.json")).unwrap();
    let mid = t.game.ui.size * 0.5;
    t.click(mid.x, mid.y * 0.96 + 166.0);
    t.check("Worlds opens after travelling", t.game.screen == Screen::Worlds);
    t.click(mid.x + 396.0, mid.y);
    t.shot("21-archive-confirm");
    t.click(mid.x + 396.0, mid.y);
    t.check("a second click in place cancels removal", folder.is_dir());
    t.click(mid.x + 396.0, mid.y);
    t.click(mid.x + 239.0, mid.y);
    let archived = root.join("archive").join(folder.file_name().unwrap());
    t.check("archive moves the complete world", !folder.exists() && archived.join("realms/aether").is_dir());
    t.click(mid.x - 100.0, mid.y + 186.0);
    t.shot("22-archive");
    t.click(mid.x + 239.0, mid.y);
    t.check("restore brings all three dimensions back", !archived.exists()
        && folder.join("realms/cinder").is_dir() && folder.join("realms/aether").is_dir()
        && std::fs::read(folder.join("world.json")).is_ok_and(|h| h == last));
    // Break only the disposable Skyreach region holding our test edit.
    // Keep an exact copy to exercise the repair path without leaving the app.
    t.press(K::Escape);
    if t.game.screen == Screen::Worlds { t.press(K::Escape); }
    let region = folder.join("realms/aether/land/-1_-1.fsr");
    let good = std::fs::read(&region).unwrap();
    std::fs::write(&region, b"truncated").unwrap();
    t.press(K::Enter);
    let stopped = t.until(4000, |g| g.screen == Screen::ReadFailure && g.session.stream.in_flight == 0);
    t.check("an unreadable region never becomes playable fresh land", stopped && !t.game.session.sim.world.ready(-2, -2));
    t.shot("23-terrain-recovery");
    t.check("terrain and inventory stay untouched on a failed open",
        std::fs::read(&region).unwrap() == b"truncated" && std::fs::read(folder.join("world.json")).unwrap() == last);
    std::fs::write(&region, good).unwrap();
    t.click(mid.x - 224.0, mid.y + 123.0);
    let recovered = t.until(5000, |g| g.screen == Screen::Play && g.session.sim.world.ready(-2, -2));
    t.check("retry loads the repaired Skyreach region", recovered && t.game.session.sim.dimension() == Dimension::Aether);
    t.game.leave();
    let _ = std::fs::remove_dir_all(&root);
    println!("{} passed, {} failed", t.passed, t.failed.len());
    t.failed.len()
}

impl Tester {
    fn reach(&mut self, to: Dimension) -> bool {
        let l = TravelLayout::new(self.game.ui.size);
        if self.game.screen == Screen::Play { self.press(K::KeyM); }
        if self.game.screen == Screen::Atlas { self.until(400, Game::map_ready); }
        self.click_rect(l.choice(to));
        self.click_rect(l.cross());
        self.until(5000, |g| g.screen == Screen::Play && g.session.sim.dimension() == to)
    }

    fn crossings(&mut self, mark: [i32; 3]) {
        use Dimension::*;
        self.game.session.sim.rules.spawns = false;
        self.game.command("mode shape");
        self.game.session.sim.player.flying = true;
        self.game.session.sim.player.pack.slots[3] = Stack::new(it::IRON_PICK, 1);
        self.press(K::Digit4);
        self.press(K::F1);
        self.check("F1 hides the interface", !self.game.hud);
        self.press(K::F1);
        self.check("F1 restores the interface", self.game.hud);
        self.press(K::KeyM);
        let l = TravelLayout::new(self.game.ui.size);
        let ready = self.until(400, Game::map_ready);
        self.check("map finishes surveying", ready);
        let time = self.game.session.sim.days;
        self.game.input.cursor = l.map().mid() * self.game.ui.scale;
        self.game.input.wheel = 1.0;
        self.frames(1);
        self.game.input.button(0, true);
        self.frames(1);
        self.game.input.cursor.x += 120.0;
        self.frames(2);
        self.game.input.button(0, false);
        let done = self.until(400, Game::map_ready);
        self.check("zoom and drag leave gameplay paused", done && self.game.session.sim.days == time);
        self.game.input.cursor = (l.map().mid() + vec2(95.0, -117.0)) * self.game.ui.scale;
        self.right_click();
        let surface_pin = self.game.session.sim.pin;
        self.check("right click sets a pin on the panned atlas", surface_pin.is_some());
        self.right_click();
        self.check("right clicking a pin clears it", self.game.session.sim.pin.is_none());
        self.right_click();
        self.click_rect(l.choice(Cinder));
        self.shot("15-crossing");
        self.click_rect(l.cross());
        self.shot("16-loading");
        let arrived = self.until(5000, |g| g.screen == Screen::Play);
        let cinder = arrived && self.game.session.sim.dimension() == Cinder;
        self.check("Shape crosses to Cinderdeep through M", cinder);
        if !cinder { return; }
        self.frames(36);
        let sim = &self.game.session.sim;
        let p = &sim.player;
        let safe = p.contact.floor && p.pos.distance(p.spawn) < 0.1 && !fellspar_core::player::BODY.stuck(&sim.world, p.pos);
        self.check("arriving keeps the belt and resources", p.held == 3 && p.holding().id == it::IRON_PICK && p.pack.count(it::FELLSPAR) == 17);
        self.check("Cinderdeep has a sound landing", safe);
        self.shot("17-cinderdeep");
        self.check("the Surface pin stays on the Surface", self.game.session.sim.pin.is_none());
        self.press(K::KeyM);
        self.until(400, Game::map_ready);
        self.game.input.cursor = (l.map().mid() + vec2(0.0, -72.0) * (l.map().w / crate::render::ui::CHART as f32)) * self.game.ui.scale;
        self.frames(2);
        self.shot("17a-landmarks");
        self.right_click();
        self.check("the atlas snaps a pin to the foundry", self.game.session.sim.pin == Some((0, -72)));
        self.press(K::KeyM);
        self.frames(2);
        self.shot("17b-compass");
        // A very short tap on a high-refresh display must reach physics.
        self.game.input.key(K::Space, true);
        self.game.input.key(K::Space, false);
        self.frame(0.0001);
        self.frame(0.011);
        self.check("jump registers between movement ticks", self.game.session.sim.player.vel.y > 0.0);
        self.frames(70);
        let y = self.game.session.sim.player.pos.y.floor() as i32;
        let stone = (2, y, 0);
        let w = &mut self.game.session.sim.world;
        let placed = id_of(w.get(2, y, 0)) == id::WAYSTONE && id_of(w.get(2, y + 1, 0)) == id::WAYSTONE_TOP;
        self.check("a working portal stone stands beside the landing", placed && self.game.session.sim.machines.contains_key(&stone));
        self.game.session.sim.world.set(-2, y, -2, id::LANTERN_ROSE);
        self.aim(DVec3::new(2.5, y as f64 + 0.6, 0.5));
        self.frames(3);
        self.right_click();
        self.check("right click opens the arrival stone", self.game.screen == Screen::Waystones(stone));
        self.shot("18-stone");
        self.game.command("mode wander");
        let reached = self.reach(Aether);
        self.check("waystones reach Skyreach in Wander", reached);
        if !reached { return; }
        self.frames(35);
        self.shot("19-skyreach");
        self.press(K::KeyH);
        self.shot("19a-guide");
        self.press(K::KeyH);
        self.trail_supplies();
        let sim = &self.game.session.sim;
        self.check("Skyreach is a separate landscape", sim.player.pos.y > 100.0 && sim.player.contact.floor && sim.world.get(-2, y, -2) != id::LANTERN_ROSE);
        self.game.session.sim.world.set(-2, y, -2, id::FELL_BRICK);
        let old_pos = self.game.session.sim.player.pos;
        self.game.session.sim.player.relocate(DVec3::new(30.0, -36.0, 0.5));
        let rescued = self.until(800, |g| g.screen == Screen::Play && g.session.sim.player.pos.distance(old_pos) < 1.0);
        self.check("a fall through the clouds returns you with your pack", rescued && !self.game.session.sim.player.dead && self.game.session.sim.player.pack.count(it::FELLSPAR) == 17);
        self.game.input.key(K::KeyW, true);
        self.game.input.button(0, true);
        self.game.lost_focus();
        self.check("losing focus clears held controls and pauses", !self.game.input.down(K::KeyW) && !self.game.input.buttons[0] && self.game.screen == Screen::Pause);
        self.frames(3);
        let size = self.game.ui.size;
        self.click(size.x * 0.5, size.y * 0.5 + 78.0);
        self.check("Save and leave works in Skyreach", self.game.screen == Screen::Title);
        self.click(size.x * 0.5, size.y * 0.48);
        let reopened = self.until(4000, |g| g.screen == Screen::Play);
        self.check("Continue resumes Skyreach and its own edit", reopened && self.game.session.sim.dimension() == Aether && self.game.session.sim.world.get(-2, y, -2) == id::FELL_BRICK);
        self.game.session.sim.rules.spawns = false;
        let returned = self.reach(Cinder);
        self.check("the same coordinate kept its Cinderdeep edit", returned && self.game.session.sim.world.get(-2, y, -2) == id::LANTERN_ROSE);
        if !returned { return; }
        self.check("the foundry pin survived Save and leave", self.game.session.sim.pin == Some((0, -72)));
        // The arrival stone can be dismantled without trapping the player.
        self.game.session.sim.world.set(2, y, 0, id::AIR);
        self.game.session.sim.machines.remove(&stone);
        self.game.session.sim.player.relocate(DVec3::new(0.5, y as f64 + 0.05, -14.5));
        self.press(K::KeyM);
        self.click_rect(l.choice(Aether));
        self.click_rect(l.cross());
        self.check("leaving for a new dimension in Wander needs home or a stone", self.game.screen == Screen::Atlas && self.game.session.sim.dimension() == Cinder);
        let back = self.reach(Surface);
        self.check("return to Surface stays available away from home", back);
        if !back { return; }
        self.until(2000, |g| g.session.sim.world.ready(mark[0], mark[2]));
        self.check("Surface landmarks survived the round trip", self.game.session.sim.world.get(mark[0], mark[1], mark[2]) == id::STARSTEEL_PLATE);
        self.check("the original Surface pin returns", self.game.session.sim.pin == surface_pin);
        self.check("all three realms are now known", Dimension::ALL.iter().all(|&d| self.game.session.sim.visited(d)));
        let pos = self.game.session.sim.player.pos;
        let reply = self.game.command("go nan -inf 0");
        self.check("invalid console coordinates are rejected", reply.starts_with("go ") && self.game.session.sim.player.pos == pos);
        self.press(K::Slash);
        self.game.input.text.push_str("dimension skyreach");
        self.frames(1);
        self.shot("20-console");
        self.press(K::Enter);
        let command = self.until(4000, |g| g.screen == Screen::Play && g.session.sim.dimension() == Aether);
        self.check("console travel survives the loading screen", command && self.game.session.sim.world.get(-2, y, -2) == id::FELL_BRICK);
    }

    fn trail_supplies(&mut self) {
        let p = &mut self.game.session.sim.player;
        let pack = p.pack.clone();
        p.hunger = 9.0;
        p.saturation = 0.0;
        p.pack.slots[4] = Stack::new(it::BARLEY_LOAF, 3);
        p.pack.slots[5] = Stack::new(it::BOW, 1);
        p.pack.slots[10] = Stack::new(it::ARROW, 1);
        self.press(K::Digit5);
        self.frames(18);
        self.shot("19b-hunger");
        self.game.input.button(1, true);
        self.frames(13);
        self.shot("19c-eating");
        let p = &self.game.session.sim.player;
        self.check("one bite fills three food marks and builds saturation",
            p.holding().n == 2 && p.hunger > 14.9 && p.saturation > 1.9);
        self.frames(95);
        self.game.input.button(1, false);
        self.frames(2);
        let p = &self.game.session.sim.player;
        self.check("holding use stops eating when full", p.holding().n == 1 && p.hunger == 20.0);
        self.press(K::Digit6);
        self.frames(18);
        self.game.input.key(K::KeyZ, true);
        self.game.input.button(1, true);
        self.frames(55);
        self.shot("19d-aim");
        self.check("the bow reaches full draw with an arrow", self.game.session.sim.draw == 1.0);
        self.game.input.button(1, false);
        self.frames(2);
        self.shot("19e-loose");
        self.game.input.key(K::KeyZ, false);
        let sim = &self.game.session.sim;
        self.check("release fires one arrow and clears the draw",
            sim.draw == 0.0 && sim.player.pack.slots[10].is_empty() && sim.creatures.iter().any(|c| c.kind == Kind::Arrow));
        self.frames(20);
        self.right_click();
        self.check("an empty quiver gives feedback", self.game.session.note.as_ref().is_some_and(|(s, _)| s == "No arrows left."));
        self.game.session.sim.player.pack = pack;
        self.press(K::Digit4);
    }

    fn right_click(&mut self) {
        self.game.input.button(1, true);
        self.frames(1);
        self.game.input.button(1, false);
        self.frames(2);
    }
    fn click_rect(&mut self, r: Rect) {
        self.click(r.mid().x, r.mid().y);
    }
}

/// Deterministic reference screens for art and layout review. These use the
/// actual frame path, but do not depend on yesterday's menu hit locations.
pub fn review(args: &[String]) {
    use crate::opt;
    use fellspar_core::inventory::Inventory;
    let size = (opt(args, "--width", 1600), opt(args, "--height", 900));
    let settings = Settings {
        zoom: opt(args, "--zoom", 1.0), fov: opt(args, "--fov", 74.0),
        horizon: opt(args, "--horizon", 2048.0), detail: 6.0,
        ..Settings::default()
    };
    let only: String = opt(args, "--only", "all".into());
    let show = |s: &str| only == "all" || only == s;
    let root = std::env::temp_dir().join(format!("fellspar-review-{}", std::process::id()));
    std::fs::create_dir(&root).expect("fresh review world");
    let mut t = Tester::new(&root, Some(args[2].as_str().into()), size, settings);
    let screen = |t: &mut Tester, s, name| {
        t.game.screen = s;
        if s == Screen::Atlas { t.until(600, Game::map_ready); }
        t.frames(3);
        t.shot(name);
    };
    if show("menus") {
        t.until(4000, |g| g.session.stream.settled());
        t.frames(28);
        screen(&mut t, Screen::Title, "title");
        screen(&mut t, Screen::NewWorld, "create");
        screen(&mut t, Screen::Settings(false), "settings");
    }
    t.game.create("Larkmere", "2026", Mode::Wander).unwrap();
    t.game.session.sim.rules.spawns = false;
    assert!(t.until(5000, |g| g.screen == Screen::Play && g.session.stream.settled()));
    t.frames(36);
    if show("hud") { t.shot("empty"); }
    let p = &mut t.game.session.sim.player;
    p.health = 15.0;
    p.hunger = 13.0;
    p.gear[1] = Stack::new(it::IRON_COAT, 1);
    for (i, (id, count)) in [
        (it::FELLSPAR_PICK, 1), (it::IRON_BLADE, 1), (id::LANTERN_LOG, 16), (id::LANTERN_PLANK, 6),
        (id::FELL_BRICK, 38), (id::LANTERN_WARM, 9), (it::BOW, 1), (it::BARLEY_LOAF, 4),
        (id::WAYSTONE, 1), (id::WORKBENCH, 1), (it::FELLSPAR, 12), (it::ARROW, 32),
        (it::COPPER_AXE, 1), (it::IRON_BAR, 13), (it::FIBRE, 23), (it::COAL, 11),
    ].into_iter().enumerate() {
        p.pack.slots[i] = Stack::new(id, count);
    }
    p.pack.slots[0].wear = 405;
    if show("hud") {
        t.frames(28);
        t.shot("belt");
        for (n, k) in [("sword", K::Digit2), ("block", K::Digit3), ("bow", K::Digit7), ("bread", K::Digit8)] {
            t.press(k);
            t.frames(26);
            t.shot(n);
        }
        t.press(K::Digit1);
        t.frames(25);
    }
    if show("pack") {
        screen(&mut t, Screen::Satchel, "satchel");
        t.game.session.sim.player.mode = Mode::Shape;
        screen(&mut t, Screen::Satchel, "catalogue");
        t.game.session.sim.player.mode = Mode::Wander;
        let pos = (0, 0, 0);
        let mut slots = Inventory::with_size(3);
        slots.slots[0] = Stack::new(it::RAW_IRON, 12);
        slots.slots[1] = Stack::new(it::COAL, 4);
        slots.slots[2] = Stack::new(it::IRON_BAR, 3);
        t.game.session.sim.machines.insert(pos, Machine::Kiln { slots, burn: 7.0, burn_max: 14.0, done: 0.55 });
        screen(&mut t, Screen::Machine(pos), "kiln");
        t.game.session.sim.machines.insert(pos, Machine::Coffer(Inventory::with_size(30)));
        screen(&mut t, Screen::Machine(pos), "coffer");
    }
    if show("menus") {
        screen(&mut t, Screen::Pause, "pause");
        screen(&mut t, Screen::Guide(true), "guide");
        screen(&mut t, Screen::Fallen, "death");
        screen(&mut t, Screen::Console, "console");
        screen(&mut t, Screen::Atlas, "atlas");
        let p = t.game.session.sim.player.pos.floor().as_ivec3();
        let loc = (p.x + 1, p.y, p.z);
        t.game.session.sim.machines.insert(loc, Machine::Waystone("Larkmere".into()));
        screen(&mut t, Screen::Waystones(loc), "waystone");
        for i in 1..13 {
            t.game.session.sim.machines.insert((loc.0 + i * 95, loc.1, loc.2), Machine::Waystone(format!("Cairn {i}")));
        }
        screen(&mut t, Screen::Waystones(loc), "waystones");
        t.game.leave();
        t.until(4000, |g| g.session.stream.settled());
        t.frames(28);
        t.shot("continue");
        screen(&mut t, Screen::Worlds, "worlds");
    }
    drop(t);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
mod walkthrough;

#[cfg(test)]
mod vehicles;

/// Matched real Game::frame, full-quality outdoor weather and crowd recording.
/// Fixed input clock, legacy and candidate compile THIS IDENTICAL fixture.
/// GPU completions determine throughput, not the simulation step or refresh.
#[cfg(test)]
#[test]
#[ignore = "native graphics; isolated disposable storm walk performance trace"]
fn recorded_storm_walk() {
    use std::time::Instant;
    let root=std::env::temp_dir().join(format!("fellspar-storm-walk-{}",std::process::id()));
    std::fs::create_dir(&root).expect("fresh temporary test world");
    let mut t=Tester::new(&root,None,(1920,1080),Settings::default());
    t.game.create("Storm trail", "2026", Mode::Wander).unwrap();
    assert!(t.until(12000,|g|g.screen==Screen::Play && g.session.stream.settled()));
    t.game.command("sky storm");
    t.game.command("time noon");
    t.game.command("call lanternmoth 12");
    t.game.command("call bramblehart 8");
    t.game.session.sim.player.pack.slots[0]=Stack::new(it::IRON_PICK,1);
    let at=t.game.session.sim.player.pos;
    const N:usize=720;
    let dt=1.0/120.0;
    t.frames(80);
    t.game.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let mut cpu=Vec::with_capacity(N);
    let mut frame=Vec::with_capacity(N);
    let mut rain=0;let mut snow=0;let mut crowd=0;
    let began=Instant::now();
    for i in 0..N {
        t.game.input.key(K::KeyW,true);
        t.game.input.key(K::KeyD,(240..420).contains(&i));
        t.game.input.look=vec2(0.9*(i as f32*0.021).cos(),0.25*(i as f32*0.026).sin());
        let tick=Instant::now(); t.frame(dt); frame.push(tick.elapsed().as_secs_f64()*1000.);
        cpu.push(t.game.prepared_ms as f64);
        assert!(t.game.screen==Screen::Play && !t.game.renderer.terrain.stats.clipped);
        if i%60==0 {
            let scene=t.game.session.camera(0.,&t.game.settings);
            rain+=usize::from(scene.rain>0.15);snow+=usize::from(scene.snow>0.15);
            crowd=crowd.max(t.game.session.sim.creatures.len());
        }
    }
    t.game.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let elapsed=began.elapsed().as_secs_f64();
    let distance=t.game.session.sim.player.pos.distance(at);
    assert!(rain+snow>=10 && distance>4.0 && crowd>=8,"trace not representative: {rain} {snow} {distance} {crowd}");
    cpu.sort_by(f64::total_cmp);frame.sort_by(f64::total_cmp);
    println!("STORM_WALK,frames={N},fps={:.4},submit_p50_ms={:.4},submit_p99_ms={:.4},prep_p50_ms={:.4},prep_p99_ms={:.4},wet_samples={},snow_samples={snow},crowd={crowd},distance={distance:.4}",N as f64/elapsed,frame[N/2],frame[N*99/100],cpu[N/2],cpu[N*99/100],rain+snow);
    drop(t);
    std::fs::remove_dir_all(&root).expect("remove this isolated test world");
}
