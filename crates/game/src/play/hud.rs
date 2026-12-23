//! What floats over the world while playing.

use super::session::Session;
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Ink, Rect, Ui, ink};
use fellspar_core::creature::Kind;
use fellspar_core::inventory::BELT;
use fellspar_core::player::{MAX_BREATH, MAX_HEALTH, MAX_VIGOR, Mode};
use fellspar_core::sim::Machine;
use glam::vec2;

pub const SLOT: f32 = 62.0;
const GAP: f32 = 6.0;

/// A framed meter with soft divisions.
fn meter(ui: &mut Ui, r: Rect, v: f32, low: Ink, high: Ink, right: bool) {
    let v = v.clamp(0.0, 1.0);
    ui.boxed(r, ink::BLACK.a(0.55), ink::BLACK.a(0.45), r.h * 0.5, 1.0, ink::BRASS.a(0.35));
    let f = r.inset(3.0);
    let w = f.w * v;
    if w > 1.0 {
        let x = if right { f.x + f.w - w } else { f.x };
        ui.boxed(Rect::new(x, f.y, w, f.h), high, low, f.h * 0.5, 0.0, Ink(0));
    }
    for i in 1..5 {
        let x = f.x + f.w * i as f32 / 5.0;
        ui.rect(Rect::new(x - 0.5, f.y + 1.0, 1.0, f.h - 2.0), ink::BLACK.a(0.35));
    }
}

pub fn draw(ui: &mut Ui, gpu: &Gpu, s: &Session, hud: bool, time: f32) {
    let (w, h) = (ui.size.x, ui.size.y);
    let mid = vec2(w * 0.5, h * 0.5);
    let sim = &s.sim;
    let p = &sim.player;
    if !hud {
        return;
    }

    // Sight: a quiet ring that fills while mining or drawing a bow.
    let busy = sim.mining.map_or(0.0, |m| m.done).max(sim.draw);
    ui.boxed(Rect::new(mid.x - 2.0, mid.y - 2.0, 4.0, 4.0), ink::WHITE.a(0.9), ink::WHITE.a(0.9), 2.0, 0.0, Ink(0));
    ui.boxed(Rect::new(mid.x - 11.0, mid.y - 11.0, 22.0, 22.0), Ink(0), Ink(0), 11.0, 1.4, ink::WHITE.a(0.38));
    if busy > 0.02 {
        ui.pie(mid, 15.0, busy, ink::TIDE.a(0.35));
    }

    // Belt.
    let bw = BELT as f32 * SLOT + (BELT - 1) as f32 * GAP;
    let (bx, by) = (mid.x - bw * 0.5, h - SLOT - 22.0);
    ui.shadow(Rect::new(bx - 8.0, by - 4.0, bw + 16.0, SLOT + 12.0), 14.0, 16.0, ink::BLACK.a(0.45));
    for i in 0..BELT {
        let on = i == p.held;
        let r = Rect::new(bx + i as f32 * (SLOT + GAP), by - if on { 6.0 } else { 0.0 }, SLOT, SLOT);
        ui.boxed(r, ink::NIGHT.a(if on { 0.86 } else { 0.62 }), ink::NIGHT.a(if on { 0.80 } else { 0.50 }), 9.0, if on { 2.4 } else { 1.0 }, if on { ink::BRASS } else { ink::BRASS.a(0.28) });
        ui.stack(gpu, &p.pack.slots[i], r);
        let key = ((i + 1) % 10).to_string();
        ui.text(gpu, Face::Body, 13.0, vec2(r.x + 6.0, r.y + 4.0), ink::MUTED.a(0.65), &key);
    }
    let held = p.holding();
    if s.named > 0.0 && !held.is_empty() {
        let a = (s.named * 1.6).min(1.0);
        let t = &held.def().name;
        let tw = ui.width(Face::Body, 24.0, t);
        ui.text_over(gpu, Face::Body, 24.0, vec2(mid.x - tw * 0.5, by - 74.0), ink::PAPER.a(a), t);
    }

    // Body.
    if p.mode == Mode::Wander {
        let y = by - 32.0;
        let half = bw * 0.5 - 12.0;
        let hp = p.health / MAX_HEALTH;
        let shiver = if p.health <= 5.0 { (time * 30.0).sin() * 1.2 } else { 0.0 };
        meter(ui, Rect::new(bx, y + shiver, half, 16.0), hp, Ink::rgb(0xB23327), ink::EMBER.mix(ink::WHITE, 0.12), false);
        meter(ui, Rect::new(bx + bw - half, y, half, 16.0), p.vigor / MAX_VIGOR, Ink::rgb(0xB5802A), ink::AMBER, true);
        ui.text_over(gpu, Face::Body, 15.0, vec2(bx + 12.0, y - 17.0), ink::PAPER.a(0.75), "Health");
        ui.text_right(gpu, Face::Body, 15.0, vec2(bx + bw - 12.0, y - 17.0), ink::PAPER.a(0.75), "Vigor");
        let g = p.guard();
        if g > 0.0 {
            let t = format!("Guard {:.0}%", g * 100.0);
            let tw = ui.width(Face::Body, 15.0, &t);
            ui.text_over(gpu, Face::Body, 15.0, vec2(bx + half - tw - 8.0, y - 17.0), ink::MUTED.a(0.8), &t);
        }
        if p.breath < MAX_BREATH - 0.1 {
            let r = Rect::new(mid.x - 130.0, y - 42.0, 260.0, 12.0);
            meter(ui, r, p.breath / MAX_BREATH, Ink::rgb(0x2C8FA8), Ink::rgb(0x8CE8F4), false);
        }
    }

    compass(ui, gpu, s, time);

    // Where you are.
    if let Some((b, left)) = s.place {
        let a = (left.min(5.0 - left) * 1.4).clamp(0.0, 1.0);
        let t = b.name();
        let y = h * 0.20;
        let tw = ui.width(Face::Display, 58.0, t);
        ui.text_over(gpu, Face::Display, 58.0, vec2(mid.x - tw * 0.5, y), ink::PAPER.a(a), t);
        let lw = tw * 0.5 * a;
        ui.boxed(Rect::new(mid.x - lw, y + 70.0, lw * 2.0, 2.0), ink::BRASS.a(a * 0.8), ink::BRASS.a(a * 0.8), 1.0, 0.0, Ink(0));
    }
    if let Some((t, left)) = &s.note {
        let a = (*left * 2.0).min(1.0);
        let tw = ui.width(Face::Body, 24.0, t);
        let r = Rect::new(mid.x - tw * 0.5 - 22.0, by - 128.0, tw + 44.0, 40.0);
        ui.boxed(r, ink::NIGHT.a(0.66 * a), ink::NIGHT.a(0.66 * a), 20.0, 1.0, ink::BRASS.a(0.4 * a));
        ui.text(gpu, Face::Body, 24.0, vec2(r.x + 22.0, r.y + 8.0), ink::PAPER.a(a), t);
    }

    // Things picked up.
    for (i, (st, left)) in s.feed.iter().rev().take(6).enumerate() {
        let a = (*left * 1.5).min(1.0);
        let y = h - 90.0 - i as f32 * 46.0;
        let t = format!("{} {}", st.n, st.def().name);
        let tw = ui.width(Face::Body, 20.0, &t);
        ui.icon(st.id, Rect::new(w - 62.0, y, 38.0, 38.0), a);
        ui.text_over(gpu, Face::Body, 20.0, vec2(w - 74.0 - tw, y + 9.0), ink::PAPER.a(a), &t);
    }

    // Something enormous is awake.
    if let Some(c) = sim.creatures.iter().find(|c| c.kind == Kind::Colossus && c.pos.distance(p.pos) < 70.0) {
        let r = Rect::new(mid.x - 300.0, 92.0, 600.0, 16.0);
        ui.text_mid(gpu, Face::Display, 26.0, vec2(mid.x, 76.0), ink::PAPER, "The Colossus");
        meter(ui, r, c.health / Kind::Colossus.traits().health, Ink::rgb(0x2C8FA8), ink::TIDE, false);
    }
}

/// Heading strip with home, waystones and the hour.
fn compass(ui: &mut Ui, gpu: &Gpu, s: &Session, _time: f32) {
    let mid = ui.size.x * 0.5;
    let half = 250.0;
    let r = Rect::new(mid - half, 18.0, half * 2.0, 34.0);
    ui.boxed(r, ink::NIGHT.a(0.55), ink::NIGHT.a(0.38), 17.0, 1.0, ink::BRASS.a(0.30));
    let p = &s.sim.player;
    let turn = std::f32::consts::TAU;
    let place = |a: f32| {
        let d = (a - p.yaw + turn * 0.5).rem_euclid(turn) - turn * 0.5;
        let k = d / 1.35;
        (k.abs() < 1.0).then(|| (mid + k * (half - 22.0), 1.0 - k.abs().powi(3)))
    };
    for i in 0..24 {
        if let Some((x, a)) = place(i as f32 / 24.0 * turn) {
            if i % 6 == 0 {
                let t = ["N", "E", "S", "W"][i / 6];
                ui.text_mid(gpu, Face::Display, 22.0, vec2(x, 35.0), if i == 0 { ink::EMBER.a(a) } else { ink::PAPER.a(a) }, t);
            } else {
                let hgt = if i % 3 == 0 { 9.0 } else { 5.0 };
                ui.rect(Rect::new(x - 0.7, 35.0 - hgt * 0.5, 1.4, hgt), ink::MUTED.a(a * 0.7));
            }
        }
    }
    let mut mark = |x: f64, z: f64, c: Ink| {
        let (dx, dz) = (x - p.pos.x, z - p.pos.z);
        if dx.hypot(dz) < 6.0 {
            return;
        }
        if let Some((sx, a)) = place((dx as f32).atan2(-dz as f32)) {
            ui.boxed(Rect::new(sx - 4.5, 47.0, 9.0, 9.0), c.a(a), c.a(a), 4.5, 1.0, ink::NIGHT.a(a));
        }
    };
    mark(p.spawn.x, p.spawn.z, ink::AMBER);
    for (q, m) in &s.sim.machines {
        if matches!(m, Machine::Waystone(_)) {
            mark(q.0 as f64 + 0.5, q.2 as f64 + 0.5, ink::TIDE);
        }
    }
    // The day as an arc: sun or moon travelling left to right.
    let h = s.sim.days.fract() as f32;
    let (k, sun) = if (0.235..0.775).contains(&h) { ((h - 0.235) / 0.54, true) } else { (((h - 0.775).rem_euclid(1.0)) / 0.46, false) };
    let x = r.x + 18.0 + k * (r.w - 36.0);
    let y = 14.0 - (k * std::f32::consts::PI).sin() * 7.0;
    let c = if sun { ink::AMBER } else { Ink::rgb(0xC4D2FF) };
    ui.shadow(Rect::new(x - 6.0, y - 6.0, 12.0, 12.0), 6.0, 7.0, c.a(0.5));
    ui.boxed(Rect::new(x - 5.0, y - 5.0, 10.0, 10.0), c, c, 5.0, 0.0, Ink(0));
}
