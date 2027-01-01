//! Driving and flight instruments leave the horizon and the road open.
use super::*;
use crate::render::Scene;
use fellspar_core::vehicle::{RELOAD, ROCKET_DELAY, STALL_SPEED, Vehicle, VehicleKind::*};

const MINT: Ink = Ink::rgb(0x84F5D6);
const HOT: Ink = Ink::rgb(0xFF8059);

/// Keep amber instruments legible above bright sand, clouds and snow.
fn instrument(ui: &mut Ui, r: Rect) {
    ui.rect(r, LINE.a(0.91));
}

pub(super) fn prompt(ui: &mut Ui, gpu: &Gpu, sim: &Sim) -> bool {
    let Some(i) = sim.vehicle_target() else { return false };
    let v = sim.fleet.vehicles()[i];
    let mid = ui.size * 0.5;
    let hint = if sim.player.mode == Mode::Shape { "V   Board      Shift + V   Remove" } else { "V   Board" };
    ui.rect(Rect::new(mid.x - 2.0, mid.y - 2.0, 4.0, 4.0), IVORY);
    caption(ui, gpu, mid + vec2(0.0, 41.0), v.kind.name(), 24.0, IVORY);
    label(ui, gpu, mid + vec2(0.0, 74.0), hint, 19.0, AMBER, 1.0);
    true
}

pub(super) fn instruments(ui: &mut Ui, gpu: &Gpu, s: &Session, time: f32, scene: &Scene) -> Option<f32> {
    let mid = ui.size.x * 0.5;
    let bottom = ui.size.y - 20.0;
    if let Some(plan) = s.ride.plan {
        let preview = s.sim.preview_vehicle(plan);
        let at = vec2(mid, bottom - 65.0);
        let tint = if preview.issue.is_some() { HOT } else { MINT };
        let status = preview.issue.unwrap_or(if preview.vehicle.grounded {
            "Left   Park here      Right   Place and board"
        } else {
            "Right   Launch in flight"
        });
        let name = format!("Place {}", plan.kind.name());
        caption(ui, gpu, at, &name, 29.0, tint);
        label(ui, gpu, at + vec2(0.0, 35.0), status, 21.0, IVORY, 1.0);
        caption(ui, gpu, at + vec2(0.0, 63.0), "Q / Wheel   Rotate      F   Fly      Esc   Cancel", 18.0, IVORY);
        let m = ui.size * 0.5;
        for side in [-1.0, 1.0] {
            ui.rect(Rect::new(m.x + side * 8.0 - 3.0, m.y - 1.0, 6.0, 2.0), tint);
            ui.rect(Rect::new(m.x - 1.0, m.y + side * 8.0 - 3.0, 2.0, 6.0), tint);
        }
        return Some(at.y - 25.0);
    }

    let v = s.sim.fleet.current()?;
    let x = 25.0;
    let tray = Rect::new(x, bottom - 111.0, 244.0, 111.0);
    instrument(ui, tray);
    let status = match v.kind {
        _ if v.waiting => "Loading",
        _ if v.boost => "Boost",
        Falcon if v.grounded => "Runway",
        Falcon if v.forward_speed() < STALL_SPEED => "Stall",
        Falcon if v.gear > 0.5 => "Gear down",
        Falcon => "In flight",
        Kestrel if v.grounded => "On skids",
        Kestrel if v.vel.length() < 0.65 => "Hover",
        Kestrel => "In flight",
        _ if v.slip() > 3.0 => "Drift",
        _ if v.brake => "Brake",
        _ if v.forward_speed() < -0.15 => "Reverse",
        _ if !v.grounded => "Airborne",
        _ if v.vel.length() < 0.15 => "Idle",
        _ => "Drive",
    };
    let tint = if v.brake || status == "Stall" {
        HOT
    } else if v.boost {
        MINT
    } else {
        AMBER
    };
    ui.text(gpu, Face::Display, 24.0, vec2(x + 13.0, tray.y + 9.0), IVORY, v.kind.name());
    ui.text_right(gpu, Face::Bold, 18.0, vec2(x + tray.w - 14.0, tray.y + 14.0), tint, status);
    let speed = format!("{:.0}", v.vel.length());
    let width = ui.text(gpu, Face::Bold, 45.0, vec2(x + 12.0, tray.y + 35.0), IVORY, &speed);
    ui.text(gpu, Face::Body, 22.0, vec2(x + width + 20.0, tray.y + 54.0), IVORY, "m/s");
    let text = if v.kind.aircraft() { "Power" } else { "Revs" };
    let power = format!("{text}  {:.0}%", 100.0 * v.power);
    ui.text_right(gpu, Face::Bold, 18.0, vec2(x + tray.w - 14.0, tray.y + 56.0), IVORY, &power);
    for i in 0..18 {
        let on = v.power * 18.0 > i as f64;
        let h = 6.0 + (i / 6) as f32 * 2.0;
        ui.rect(Rect::new(x + 14.0 + i as f32 * 12.0, bottom - 13.0 - h, 10.0, h), if on { tint } else { IVORY.a(0.21) });
    }

    let guide = match v.kind {
        Roadster | Rover => "W / S   Drive & reverse      A / D   Steer      Space   Brake      Mouse   Aim      B   Horn",
        Falcon if v.grounded => "W   Throttle      A / D   Taxi      Space   Lift off at 15 m/s      S   Brake",
        Falcon => "W / S   Throttle      Mouse   Aim      A / D   Bank      Space / Shift   Climb & dive",
        Kestrel => "Space / Shift   Rise & land      WASD   Move      Mouse   Aim",
    };
    // Both rows share one tray, level with the instruments on either side,
    // so the keys stay legible over pale bodywork and bright ground.
    const KEYS: &str = "R   Boost      C   Camera      X   Centre      M   Atlas      V   Exit";
    let w = ui.width(Face::Bold, 19.0, guide);
    let size = (19.0 * (ui.size.x - 590.0) / w).min(19.0);
    let fit = size / 19.0;
    let w = (w * fit).max(ui.width(Face::Bold, 18.0 * fit, KEYS)) + 28.0;
    instrument(ui, Rect::new(mid - w * 0.5, bottom - 65.0, w, 65.0));
    ui.text_mid(gpu, Face::Bold, size, vec2(mid, bottom - 46.0), IVORY, guide);
    ui.text_mid(gpu, Face::Bold, 18.0 * fit, vec2(mid, bottom - 18.0), AMBER, KEYS);
    weapons(ui, gpu, s, v, scene);
    let top = if s.sim.player.mode == Mode::Wander {
        pips::draw(ui, gpu, &s.sim.player, Rect::new(mid - 288.0, bottom - 68.0, 576.0, 0.0), 1.85, time)
    } else {
        bottom - 70.0
    };
    Some(top)
}

fn weapons(ui: &mut Ui, gpu: &Gpu, s: &Session, v: &Vehicle, scene: &Scene) {
    let mid = ui.size * 0.5;
    let hit = s.ride.hit;
    // The open reticle marks the actual convergence ray. Four inward
    // corners flash when a round reaches a living target.
    for side in [-1.0, 1.0] {
        let offset = side * 13.0;
        for (pad, color) in [(1.0, LINE.a(0.86)), (0.0, MINT)] {
            ui.rect(Rect::new(mid.x + offset - 5.0, mid.y - 1.0, 10.0, 2.0).inset(-pad), color);
            ui.rect(Rect::new(mid.x - 1.0, mid.y + offset - 5.0, 2.0, 10.0).inset(-pad), color);
        }
        if hit > 0.0 {
            for sign in [-1.0, 1.0] {
                for n in 0..4 {
                    let p = mid + vec2(side, sign) * (8.0 + n as f32 * 2.0);
                    ui.rect(Rect::new(p.x - 2.0, p.y - 2.0, 4.0, 4.0), AMBER.a((hit * 7.0).min(1.0)));
                }
            }
        }
    }

    if let Some(lock) = s.sim.fleet.track()
        && let Some(point) = scene.screen_point(lock.centre, ui.size)
        && point.cmpge(Vec2::splat(35.0)).all()
        && point.cmple(ui.size - 35.0).all()
    {
        let depth = scene.eye.distance(lock.centre) as f32;
        let projected = lock.radius as f32 * ui.size.y / (2.0 * depth * (scene.fov_y * 0.5).tan());
        let half = projected.clamp(24.0, 80.0) + 20.0 * (1.0 - lock.progress as f32);
        let tint = if lock.locked() { HOT } else { AMBER };
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                let c = point + vec2(x, y) * half;
                for (pad, ink) in [(1.0, LINE), (0.0, tint)] {
                    ui.rect(Rect::new(c.x - 1.5, c.y - y * 5.5 - 7.0, 3.0, 14.0).inset(-pad), ink);
                    ui.rect(Rect::new(c.x - x * 5.5 - 7.0, c.y - 1.5, 14.0, 3.0).inset(-pad), ink);
                }
            }
        }
        let distance = v.at.pos.distance(lock.centre);
        let state = if lock.locked() { "LOCKED" } else { "TRACKING" };
        let target = format!("{state}    {}    {distance:.0} m", lock.name);
        let width = ui.width(Face::Bold, 18.0, &target) * 0.5 + 14.0;
        let at = vec2(point.x.clamp(width, ui.size.x - width), (point.y - half - 24.0).max(64.0));
        label(ui, gpu, at, &target, 18.0, tint, 1.0);
    }

    let r = Rect::new(ui.size.x - 280.0, ui.size.y - 131.0, 255.0, 111.0);
    instrument(ui, r);
    let at = vec2(r.x + 14.0, r.y + 10.0);
    if v.kind.aircraft() {
        let alt = format!("Alt  {:.0} m", v.at.pos.y);
        let rise = format!("{:+.1} m/s", v.vel.y);
        let panel = Rect::new(r.x, r.y - 41.0, r.w, 38.0);
        instrument(ui, panel);
        ui.text(gpu, Face::Bold, 21.0, vec2(at.x, panel.y + 8.0), IVORY, &alt);
        ui.text_right(gpu, Face::Bold, 19.0, vec2(r.x + r.w - 14.0, panel.y + 10.0), MINT, &rise);
    }
    let direct = s.ride.direct;
    ui.text(gpu, Face::Bold, 20.0, at, if direct { AMBER } else { MINT }, if direct { "Direct" } else { "Guided" });
    ui.text_right(gpu, Face::Bold, 17.0, vec2(r.x + r.w - 14.0, at.y + 2.0), IVORY, "G   Switch");
    let cannon = if v.overheated { "Cooling" } else { "LMB   Cannon" };
    ui.text(gpu, Face::Bold, 18.0, at + vec2(0.0, 34.0), IVORY, cannon);
    bar(ui, Rect::new(at.x + 122.0, at.y + 38.0, 106.0, 11.0), v.heat as f32, if v.heat > 0.8 { HOT } else { AMBER });
    let rocket = if v.rockets == 0 { "Reloading" } else { "RMB   Rocket" };
    ui.text(gpu, Face::Bold, 18.0, at + vec2(0.0, 66.0), IVORY, rocket);
    let rack = Rect::new(at.x + 122.0, at.y + 69.0, 106.0, 13.0);
    if v.rockets == 0 {
        bar(ui, rack, (1.0 - v.reload / RELOAD) as f32, AMBER);
    } else {
        let pitch = (rack.w + 3.0) / v.kind.rack() as f32;
        for i in 0..v.kind.rack() {
            let r = Rect::new(rack.x + i as f32 * pitch, rack.y, pitch - 3.0, rack.h);
            ui.rect(r, if i < v.rockets { MINT } else { IVORY.a(0.20) });
            if v.reload > 0.0 && i < v.rockets {
                ui.rect(Rect { w: r.w * (v.reload / ROCKET_DELAY) as f32, ..r }, LINE.a(0.72));
            }
        }
    }
    let (blocks, left) = s.ride.blast;
    if left > 0.0 {
        caption(ui, gpu, vec2(mid.x, mid.y + 77.0), &format!("{blocks} blocks destroyed"), 19.0, AMBER.a((left * 3.0).min(1.0)));
    }
}
