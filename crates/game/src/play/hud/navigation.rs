//! Show the scale for tracked destinations, or on demand when crouching.

use super::{AMBER, IVORY, LINE, caption, label};
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Ink, Rect, Ui};
use fellspar_core::creature::DROP_LIFETIME;
use fellspar_core::sim::{Machine, Sim};
use glam::vec2;
use std::f32::consts::TAU;

const FLAG: Ink = Ink::rgb(0xFF8154);

/// The centre notch is the exact heading. Home and waystones ride below
/// the scale so the bearings remain legible as a marker passes through.
pub(super) fn draw(ui: &mut Ui, gpu: &Gpu, sim: &Sim) -> f32 {
    const HEADINGS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let mid = ui.size.x * 0.5;
    let p = &sim.player;
    let lost = sim.lost_pack();
    if p.sneaking {
        let minute = (sim.days.fract() * 1440.0) as u32;
        let clock = format!("Day {}   {:02}:{:02}", sim.days.floor() as u64 + 1, minute / 60, minute % 60);
        let width = ui.width(Face::Bold, 18.0, &clock);
        caption(ui, gpu, vec2(ui.size.x - 20.0 - width * 0.5, 28.0), &clock, 18.0, IVORY);
    } else if sim.pin.is_none() && lost.is_none() && sim.fleet.current().is_none() {
        return 14.0;
    }
    let place = |angle: f32| {
        let d = (angle - p.yaw + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
        let x = d * (TAU / 32.0).recip() * 24.0;
        (x.abs() < 186.0).then(|| (mid + x, ((186.0 - x.abs()) / 42.0).min(1.0)))
    };
    for i in 0..32 {
        if let Some((x, alpha)) = place(i as f32 * TAU / 32.0) {
            if i % 4 == 0 {
                let color = if i == 0 { AMBER } else { IVORY };
                let size = if i % 8 == 0 { 19.0 } else { 16.0 };
                caption(ui, gpu, vec2(x, 29.0), HEADINGS[i / 4], size, color.a(alpha));
            } else if i % 2 == 0 {
                let r = Rect::new(x - 1.0, 25.0, 2.0, 7.0);
                ui.rect(r.inset(-1.0), LINE.a(alpha * 0.76));
                ui.rect(r, IVORY.a(alpha));
            }
        }
    }
    for (edge, color) in [(1.0, LINE), (0.0, IVORY)] {
        for i in 0..4 {
            let half = 8.0 - i as f32 * 2.0;
            let r = Rect::new(mid - half, 10.0 + i as f32 * 2.0, half * 2.0, 2.0);
            ui.rect(r.inset(-edge), color);
        }
    }
    let marker = |x: f64, z: f64| {
        let (dx, dz) = (x - p.pos.x, z - p.pos.z);
        if dx * dx + dz * dz < 36.0 { None } else { place(dx.atan2(-dz) as f32) }
    };
    for (q, m) in &sim.machines {
        if matches!(m, Machine::Waystone(_)) && let Some((x, alpha)) = marker(q.0 as f64 + 0.5, q.2 as f64 + 0.5) {
            for (half, height) in [(7.0, 2.0), (5.0, 4.0), (3.0, 6.0)] {
                ui.rect(Rect::new(x - half, 48.0 - height, half * 2.0, height * 2.0), LINE.a(alpha));
            }
            ui.rect(Rect::new(x - 5.0, 46.0, 10.0, 4.0), IVORY.a(alpha));
            ui.rect(Rect::new(x - 2.0, 44.0, 4.0, 8.0), IVORY.a(alpha));
        }
    }
    if let Some((x, alpha)) = marker(p.spawn.x, p.spawn.z) {
        // A stepped roof and doorway distinguish home even in monochrome.
        for (edge, color) in [(2.0, LINE), (0.0, AMBER)] {
            for i in 1..=4 {
                let half = i as f32 * 2.0;
                let roof = Rect::new(x - half, 40.0 + half, half * 2.0, 2.0);
                ui.rect(roof.inset(-edge), color.a(alpha));
            }
            ui.rect(Rect::new(x - 6.0, 50.0, 12.0, 6.0).inset(-edge), color.a(alpha));
        }
        ui.rect(Rect::new(x - 2.0, 51.0, 4.0, 5.0), LINE.a(alpha));
    }
    let mut bottom = 64.0;
    let mut pin_x = None;
    if let Some((x, z)) = sim.pin {
        let dx = x as f64 + 0.5 - p.pos.x;
        let dz = z as f64 + 0.5 - p.pos.z;
        let (x, text) = bearing(mid, p.yaw, dx, dz, dx.hypot(dz), "At pin");
        // A flag matches the atlas marker. A chevron keeps indicating which
        // way to turn after the target leaves the compass strip.
        for (edge, col) in [(2.0, LINE), (0.0, FLAG)] {
            ui.rect(Rect::new(x - 1.5, 40.0, 3.0, 17.0).inset(-edge), col);
            ui.rect(Rect::new(x, 40.0, 11.0, 8.0).inset(-edge), col);
        }
        label(ui, gpu, vec2(x, 74.0), &text, 17.0, IVORY, 1.0);
        pin_x = Some(x);
        bottom = 96.0;
    }
    if let Some(pack) = lost {
        let delta = pack.pos - p.pos;
        let (x, dist) = bearing(mid, p.yaw, delta.x, delta.z, delta.length(), "Here");
        let left = (DROP_LIFETIME - pack.age).max(0.0).ceil() as u32;
        let height = if delta.y.abs() >= 4.0 {
            format!("  {:.0} {}", delta.y.abs(), if delta.y > 0.0 { "up" } else { "down" })
        } else { String::new() };
        let text = format!("Pack  {dist}{height}   {}:{:02}", left / 60, left % 60);
        let y = if pin_x.is_some_and(|px| (px - x).abs() < 240.0) { 106.0 } else { 74.0 };
        if pin_x.is_none_or(|px| (px - x).abs() > 19.0) {
            for (edge, col) in [(2.0, LINE), (0.0, AMBER)] {
                ui.rect(Rect::new(x - 5.0, 40.0, 10.0, 5.0).inset(-edge), col);
                ui.rect(Rect::new(x - 9.0, 44.0, 18.0, 11.0).inset(-edge), col);
            }
            ui.rect(Rect::new(x - 8.0, 48.0, 16.0, 2.0), LINE);
            ui.rect(Rect::new(x - 2.0, 47.0, 4.0, 4.0), IVORY);
        }
        label(ui, gpu, vec2(x, y), &text, 17.0, if left <= 30 { FLAG } else { AMBER }, 1.0);
        bottom = y + 26.0;
    }
    bottom
}

fn bearing(mid: f32, yaw: f32, dx: f64, dz: f64, distance: f64, nearby: &str) -> (f32, String) {
    if distance < 2.0 { return (mid, nearby.into()); }
    let turn = (dx.atan2(-dz) as f32 - yaw + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
    let offset = if dx * dx + dz * dz < 1.0 { 0.0 } else { turn * (TAU / 32.0).recip() * 24.0 };
    let dist = if distance >= 1000.0 { format!("{:.1} km", distance / 1000.0) } else { format!("{distance:.0} m") };
    let text = if offset < -186.0 { format!("< {dist}") } else if offset > 186.0 { format!("{dist} >") } else { dist };
    (mid + offset.clamp(-186.0, 186.0), text)
}

#[test]
fn markers_follow_direction_across_north_and_a_vertical_recovery() {
    assert_eq!(bearing(0.0, 0.0, 0.0, -30.0, 30.0, "near"), (0.0, "30 m".into()));
    assert!(bearing(0.0, TAU - 0.1, 0.0, -30.0, 30.0, "near").0 > 0.0);
    assert_eq!(bearing(0.0, 1.0, 0.0, 0.0, 14.0, "near"), (0.0, "14 m".into()));
    assert!(bearing(0.0, 0.0, -9.0, 100.0, 100.0, "near").1.starts_with('<'));
    assert!(bearing(0.0, 0.0, 9.0, 100.0, 100.0, "near").1.ends_with('>'));
}
