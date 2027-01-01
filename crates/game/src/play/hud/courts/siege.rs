//! A small heading-up dial keeps guards behind the player visible without
//! putting arrows over the crosshair. Empty squares mark summoning gates.

use super::*;
use fellspar_core::sim::{TICKS_PER_SECOND, courts::Siege};
use glam::DVec3;

fn bearing(delta: DVec3, yaw: f32) -> Vec2 {
    let flat = vec2(delta.x as f32, delta.z as f32);
    // Leave room for the player arrow even at melee range.
    let radius = 11.0 + (flat.length() * 0.86).min(12.0);
    Vec2::from_angle(-yaw).rotate(flat.normalize_or_zero()) * radius
}

fn dial(ui: &mut Ui, centre: Vec2) {
    let r = Rect::new(centre.x - 30.0, centre.y - 30.0, 60.0, 60.0);
    ui.boxed(r, Ink::rgb(0x302725), ink::NIGHT, 30.0, 2.0, ink::RAISED);
    for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        let p = centre + d * 29.0;
        ui.rect(Rect::new(p.x - 2.0, p.y - 2.0, 4.0, 4.0), if d.y < 0.0 { IVORY } else { ink::FAINT });
    }
    for i in 0..3 {
        let w = 2.0 + 4.0 * i as f32;
        ui.rect(Rect::new(centre.x - w * 0.5, centre.y - 6.0 + 3.0 * i as f32, w, 3.0), IVORY);
    }
}

fn countdown(wait: u16) -> String {
    // A positive wait, even the final tick, must never read as zero.
    let tenths = (f64::from(wait) * 10.0 / TICKS_PER_SECOND).ceil() as u32;
    format!("In {}.{} s", tenths / 10, tenths % 10)
}

pub(super) fn draw(ui: &mut Ui, gpu: &Gpu, sim: &Sim, battle: &Siege, top: f32) -> f32 {
    let r = Rect::new(ui.size.x * 0.5 - 236.0, top, 472.0, 74.0);
    ui.rect(r, LINE.a(0.94));
    ui.icon(id::KILN_CREST, Rect::new(r.x + 10.0, top + 10.0, 46.0, 46.0), 1.0);
    let left = r.x + 64.0;
    let right = r.x + r.w - 85.0;
    ui.text(gpu, Face::Display, 24.0, vec2(left, top + 8.0), IVORY, "Ember Siege");
    let wave = if battle.round == 4 {
        "Stay off the grate".to_owned()
    } else {
        let suffix = if battle.encore { "  Encore" } else { "" };
        format!("Wave {} / 3{suffix}", battle.round)
    };
    ui.text(gpu, Face::Bold, 18.0, vec2(left, top + 37.0), AMBER, &wave);
    for i in 1..=3 {
        let w = (right - r.x - 25.0) / 3.0;
        let x = r.x + 13.0 + (w + 6.0) * (i - 1) as f32;
        let color = if i < battle.round { MINT } else if i == battle.round { ink::EMBER } else { ink::SLATE };
        ui.rect(Rect::new(x, top + 63.0, w, 4.0), color);
    }

    let centre = vec2(r.x + r.w - 41.0, r.mid().y);
    dial(ui, centre);
    let (status, detail) = readout(sim, battle, |at| {
        let p = centre + bearing(at - sim.player.pos, sim.player.yaw);
        let dot = Rect::new(p.x - 4.0, p.y - 4.0, 8.0, 8.0);
        ui.rect(dot.inset(-1.0), LINE);
        ui.rect(dot, if battle.wait > 0 { AMBER } else { ink::EMBER });
        if battle.wait > 0 { ui.rect(dot.inset(2.0), LINE); }
    });
    ui.text_right(gpu, Face::Bold, 22.0, vec2(right, top + 9.0), IVORY, &status);
    ui.text_right(gpu, Face::Bold, 19.0, vec2(right, top + 37.0), WARN, &detail);
    top + r.h + 12.0
}

fn readout(sim: &Sim, battle: &Siege, mut mark: impl FnMut(DVec3)) -> (String, String) {
    if battle.round == 4 {
        mark(battle.home);
        ("Kilnheart".to_owned(), countdown(battle.wait))
    } else if battle.wait > 0 {
        let mut n = 0;
        for (at, _) in battle.gates() {
            mark(at);
            n += 1;
        }
        (format!("{n} guards"), countdown(battle.wait))
    } else {
        let mut nearest = f64::INFINITY;
        let mut n = 0;
        for guard in sim.raiders() {
            mark(guard.pos);
            nearest = nearest.min(guard.pos.distance(sim.player.pos));
            n += 1;
        }
        let noun = if n == 1 { "guard" } else { "guards" };
        let range = if n == 0 { "Wave clear".into() } else { format!("Nearest {nearest:.0} m") };
        (format!("{n} {noun} left"), range)
    }
}

#[test]
fn clock_and_dial_follow_ticks_and_player_heading() {
    use std::f32::consts::{FRAC_PI_2, TAU};

    assert_eq!(countdown(60), "In 3.0 s");
    assert_eq!(countdown(35), "In 1.8 s");
    assert_eq!(countdown(1), "In 0.1 s");
    let front = bearing(DVec3::NEG_Z, 0.0);
    assert!(front.y < -10.0 && front.x == 0.0);
    assert!(bearing(DVec3::X, FRAC_PI_2).distance(front) < 1e-4);
    assert!(bearing(DVec3::Z, TAU).distance(-front) < 1e-4);
    assert!(bearing(DVec3::NEG_Z, FRAC_PI_2).x < 0.0);
    assert!(bearing(DVec3::X * 50.0, 0.0).length() <= 23.0);
    assert_eq!(bearing(DVec3::Y, 1.2), Vec2::ZERO);
}

#[test]
fn count_and_bearings_switch_from_gates_to_living_guards() {
    use fellspar_core::{creature::Creature, player::Player, world::World};

    let home = DVec3::ZERO;
    let mut sim = Sim::new(World::new(1), Player::new(home, Mode::Wander));
    let mut battle = Siege { home, ticks: 50, round: 3, wait: 35, encore: true };
    let mut marks = Vec::new();
    let panel = readout(&sim, &battle, |at| marks.push(at));
    assert_eq!(panel, ("5 guards".into(), "In 1.8 s".into()));
    assert!(marks.iter().copied().eq(battle.gates().map(|(at, _)| at)));

    battle.wait = 0;
    let pos = DVec3::X * 5.0;
    let mut guard = Creature::new(Kind::Cinderhound, pos, 58);
    guard.raider = true;
    sim.creatures.push(guard);
    sim.creatures.push(Creature::new(Kind::Cinderhound, home, 25));
    marks.clear();
    let panel = readout(&sim, &battle, |at| marks.push(at));
    assert_eq!(panel, ("1 guard left".into(), "Nearest 5 m".into()));
    assert_eq!(marks, [pos]);
    sim.creatures[0].dead = true;
    assert_eq!(readout(&sim, &battle, |_| panic!()).1, "Wave clear");

    battle.round = 4;
    battle.wait = 20;
    marks.clear();
    let panel = readout(&sim, &battle, |at| marks.push(at));
    assert_eq!(panel, ("Kilnheart".into(), "In 1.0 s".into()));
    assert_eq!(marks, [home]);
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn siege_suppresses_place_titles_and_yields_the_whole_hud_to_kilnheart() {
    use crate::{play::settings::Settings, render::{Quality, Renderer, gpu::view, read_pixels}};
    use fellspar_core::{creature::Creature, worldgen::surface::Biome};
    use wgpu::{TextureFormat, TextureUsages};

    let (gpu, _) = Gpu::new(None).expect("GPU");
    let fmt = TextureFormat::Rgba8UnormSrgb;
    let renderer = Renderer::new(gpu, fmt, 64, 64, Quality::default());
    let gpu = &renderer.gpu;
    let mut ui = Ui::new(gpu, fmt, &renderer.albedo);
    let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
    let target = gpu.target("siege hud", 960, 540, fmt, usage);
    let mut render = |session: &Session| {
        ui.begin(vec2(960.0, 540.0), 1.0, 0.0);
        ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::BASE);
        let clear = super::super::boss(&mut ui, gpu, &session.sim, 35.0);
        super::super::notices(&mut ui, gpu, session, 460.0, clear);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        ui.finish(gpu, &mut enc, &view(&target));
        gpu.queue.submit([enc.finish()]);
        read_pixels(gpu, &target)
    };
    let mut s = Session::backdrop(725, &Settings::default());
    let home = s.sim.player.pos + DVec3::X * 8.0;
    let bare = render(&s);
    let mut battle = Siege { home, ticks: 0, round: 3, wait: 35, encore: true };
    s.sim.siege = Some(battle);
    let wave = render(&s);
    assert!(wave != bare);
    s.place = Some((Biome::Sunmead, 2.0));
    assert!(wave == render(&s));
    battle.round = 4;
    s.sim.siege = Some(battle);
    let grate = render(&s);
    assert!(grate != wave && grate != bare);
    battle.wait = 0;
    s.sim.siege = Some(battle);
    let mut boss = Creature::new(Kind::Kilnheart, home, 92);
    boss.vigil.as_mut().unwrap().bound = true;
    s.sim.creatures.push(boss);
    let duel = render(&s);
    assert!(duel != grate);
    s.sim.siege = None;
    assert!(duel == render(&s));
}
