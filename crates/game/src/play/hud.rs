//! Gameplay overlays. Keep the centre for actions and the bottom for survival.

mod belt;
mod courts;
mod navigation;
mod pips;
mod vehicles;
#[cfg(test)]
mod tests;

use super::session::Session;
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Ink, Rect, Ui, ink::{self, AMBER, LINE}};
use fellspar_core::block::{State, id, id_of, meta_of};
use fellspar_core::creature::Kind;
use fellspar_core::inventory::BELT;
use fellspar_core::item::{self, Use, it};
use fellspar_core::physics::Hit;
use fellspar_core::player::Mode;
use fellspar_core::sim::Sim;
use glam::{Vec2, vec2};

const IVORY: Ink = Ink::rgb(0xFFF9E6);
const RED: Ink = Ink::rgb(0xF54935);

pub fn draw(ui: &mut Ui, gpu: &Gpu, s: &Session, hud: bool, time: f32, hit: Option<Hit>, scene: &crate::render::Scene) {
    if !hud {
        return;
    }
    let top = navigation::draw(ui, gpu, &s.sim);
    let clear = boss(ui, gpu, &s.sim, top);
    let above = if let Some(y) = vehicles::instruments(ui, gpu, s, time, scene) {
        y
    } else {
        if !vehicles::prompt(ui, gpu, &s.sim) { sight(ui, gpu, &s.sim, ui.size * 0.5, hit); }
        belt::draw(ui, gpu, &s.sim.player, time)
    };
    notices(ui, gpu, s, above, clear);
    pickups(ui, gpu, s);
}

fn plate(ui: &mut Ui, r: Rect, alpha: f32) {
    ui.rect(r, LINE.a(0.76 * alpha));
}

/// A narrow keyline preserves the silhouette against both sky and ground.
fn caption(ui: &mut Ui, gpu: &Gpu, at: Vec2, text: &str, size: f32, color: Ink) {
    let a = (color.0 >> 24) as f32 / 255.0;
    let px = (size * ui.scale * 0.08).round().max(1.0) / ui.scale;
    let origin = at - vec2(ui.width(Face::Bold, size, text), size) * 0.5;
    for dir in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y, Vec2::ONE] {
        ui.text(gpu, Face::Bold, size, origin + dir * px, LINE.a(0.88 * a), text);
    }
    ui.text(gpu, Face::Bold, size, origin, color, text);
}

fn label(ui: &mut Ui, gpu: &Gpu, at: Vec2, text: &str, size: f32, color: Ink, alpha: f32) {
    let w = ui.width(Face::Bold, size, text);
    plate(ui, Rect::new(at.x - w * 0.5 - 9.0, at.y - size * 0.5 - 5.0, w + 18.0, size + 10.0), alpha);
    ui.text_over(gpu, Face::Bold, size, at - vec2(w, size) * 0.5, color.a(alpha), text);
}

fn bar(ui: &mut Ui, r: Rect, amount: f32, color: Ink) {
    ui.rect(r, LINE);
    let track = r.inset(2.0);
    ui.rect(track, Ink::rgb(0x524841));
    if amount > 0.0 {
        let fill = Rect { w: (track.w * amount.min(1.0)).round().max(1.0), ..track };
        ui.rect(fill, color);
        ui.rect(Rect { h: 1.0, ..fill }, color.mix(IVORY, 0.42));
    }
}

fn sight(ui: &mut Ui, gpu: &Gpu, sim: &Sim, mid: Vec2, hit: Option<Hit>) {
    // An open centre keeps the block face and distant targets visible.
    let (x, y) = (mid.x, mid.y);
    let edge = (1.0 / ui.scale).max(1.0);
    for r in [
        Rect::new(x - 1.0, y - 11.0, 2.0, 7.0),
        Rect::new(x - 1.0, y + 4.0, 2.0, 7.0),
        Rect::new(x - 11.0, y - 1.0, 7.0, 2.0),
        Rect::new(x + 4.0, y - 1.0, 7.0, 2.0),
    ] {
        ui.rect(r.inset(-edge), LINE.a(0.78));
        ui.rect(r, IVORY.a(0.94));
    }
    let p = &sim.player;
    let held = p.holding();
    let info = mid + vec2(0.0, 46.0);
    if p.gliding() {
        let speed = p.vel.with_y(0.0).length();
        let text = format!("Gliding   {:.0} m/s", speed);
        caption(ui, gpu, mid - vec2(0.0, 33.0), &text, 18.0, ink::TIDE);
    }
    let draw = Rect::new(x - 27.0, y + 18.0, 54.0, 7.0);
    if let Some(m) = sim.mining {
        let ok = item::harvests(m.state, &held);
        bar(ui, draw, m.done, if ok { IVORY } else { AMBER });
        if !ok {
            let hint = if let Some((i, tool)) = p.pack.slots[..BELT].iter().enumerate().find(|(_, tool)| item::harvests(m.state, tool)) {
                format!("Press {} for {}", (i + 1) % BELT, tool.def().name)
            } else if let Some(tool) = item::required_tool(m.state) {
                format!("{} or better to collect", tool)
            } else {
                "No drops with this tool".to_owned()
            };
            label(ui, gpu, info, &hint, 18.0, AMBER, 1.0);
        }
        return;
    }
    if sim.draw > 0.0 {
        bar(ui, draw, sim.draw, if sim.draw >= 1.0 { AMBER } else { IVORY });
    }
    if !sim.creatures.is_empty() && let Some(i) = sim.creature_at(hit.as_ref()) {
        let c = &sim.creatures[i];
        if c.kind != Kind::Colossus && !c.dead && !c.vigil.as_ref().is_some_and(|d| d.bound) {
            let t = c.kind.traits();
            let flash = ((c.hurt - 0.2) * 4.0).clamp(0.0, 1.0);
            caption(ui, gpu, info, t.name, 19.0, IVORY.mix(AMBER, flash));
            if t.hostile || c.health < t.health {
                let color = if t.hostile { RED } else { AMBER };
                bar(ui, Rect::new(x - 48.0, info.y + 14.0, 96.0, 8.0), c.health / t.health, color.mix(IVORY, flash));
            }
        }
    } else if !p.sneaking && !matches!(held.def().does, Use::Bow) && let Some(h) = hit {
        let [bx, by, bz] = h.block;
        let state = sim.world.get(bx, by, bz);
        if id_of(state) == id::VIGIL_BELL && sim.siege.is_some() { return; }
        let Some(action) = interaction(state, sim.night()) else { return };
        let hint = format!("RMB   {action}");
        // A tray of its own keeps the prompt legible over a bright key.
        label(ui, gpu, info, &hint, 18.0, IVORY, 1.0);
    }
}

/// Match the block actions in Sim::touch. Sneaking bypasses these, and
/// holding a bow reserves the secondary button for drawing it.
fn interaction(state: State, night: bool) -> Option<&'static str> {
    Some(match id_of(state) {
        id::VIGIL_BELL => "Ring bell",
        id::RELIQUARY => "Take hidden seal",
        id::NOTE_AMBER => "Play one bar",
        id::NOTE_CYAN => "Play two bars",
        id::NOTE_ROSE => "Play three bars",
        id::NOTE_GREEN => "Play four bars",
        id::STAR_DARK | id::STAR_LIT => "Turn star",
        id::COFFER => "Open coffer",
        id::WAYSTONE | id::WAYSTONE_TOP => "Travel",
        id::WORKBENCH | id::ANVIL | id::LOOM => "Craft",
        id::KILN | id::KILN_LIT => "Use kiln",
        id::BEDROLL => if night { "Sleep" } else { "Set home" },
        id::BRAMBLEBERRY => "Gather berries",
        id::DOOR | id::HATCH => if meta_of(state) & 4 == 0 { "Open" } else { "Close" },
        id::SWITCH => "Toggle",
        id::BUTTON => "Press",
        id::CHIME => "Tune",
        id::ECHO => "Change delay",
        _ => return None,
    })
}

fn boss(ui: &mut Ui, gpu: &Gpu, sim: &Sim, top: f32) -> f32 {
    if let Some(clear) = courts::status(ui, gpu, sim, top) { return clear; }
    let distance = |pos: glam::DVec3| pos.distance_squared(sim.player.pos);
    let Some(c) = sim.creatures.iter()
        .filter(|c| c.kind == Kind::Colossus && !c.dead && distance(c.pos) < 70.0 * 70.0)
        .min_by(|a, b| distance(a.pos).total_cmp(&distance(b.pos))) else { return top };
    let mid = ui.size.x * 0.5;
    let r = Rect::new(mid - 200.0, top, 400.0, 50.0);
    plate(ui, r, 1.0);
    ui.text_mid(gpu, Face::Display, 22.0, vec2(mid, r.y + 16.0), IVORY, "The Colossus");
    let track = Rect::new(r.x + 14.0, r.y + 31.0, r.w - 28.0, 11.0);
    bar(ui, track, c.health / c.kind.traits().health, RED);
    for i in 1..10 {
        ui.rect(Rect::new(track.x + track.w * i as f32 * 0.1, track.y, 2.0, track.h), LINE.a(0.65));
    }
    r.y + r.h + 12.0
}

fn notices(ui: &mut Ui, gpu: &Gpu, s: &Session, above: f32, clear: f32) {
    let mid = ui.size.x * 0.5;
    if let Some((b, left)) = s.place && s.sim.trial.is_none() && s.sim.siege.is_none() && s.sim.keeper().is_none() {
        let a = (left.min(5.0 - left) * 1.4).clamp(0.0, 1.0);
        let y = (ui.size.y * 0.17).max(clear);
        let name = s.sim.dimension().biome_name(b);
        let w = ui.width(Face::Display, 34.0, name);
        ui.text_over(gpu, Face::Display, 34.0, vec2(mid - w * 0.5, y), IVORY.a(a), name);
        let span = w * 0.38 * a;
        ui.rect(Rect::new(mid - span, y + 42.0, span * 2.0, 2.0), AMBER.a(a));
    }
    let p = &s.sim.player;
    let held = p.holding();
    let mut bottom = above;
    let hands = s.sim.fleet.current().is_none() && s.ride.plan.is_none();
    if hands && p.mode == Mode::Wander && matches!(held.def().does, Use::Bow) && p.pack.count(it::ARROW) == 0 {
        caption(ui, gpu, vec2(mid, bottom - 19.0), "No arrows", 19.0, AMBER);
        bottom -= 28.0;
    } else if hands && s.named > 0.0 && !held.is_empty() && s.sim.mining.is_none() && s.sim.draw == 0.0 {
        let a = (s.named * 1.6).min(1.0);
        let name = if held.id == it::EMBER_DRILL && p.mode == Mode::Wander {
            "Ember Drill   /   3x3 in natural ground   /   Crouch for one block"
        } else { &held.def().name };
        caption(ui, gpu, vec2(mid, bottom - 19.0), name, 22.0, IVORY.a(a));
        bottom -= 30.0;
    }
    if let Some((text, left)) = &s.note {
        let a = (*left * 2.0).min(1.0);
        let w = ui.width(Face::Bold, 18.0, text);
        let size = 18.0 * ((ui.size.x - 80.0) / w).min(1.0);
        label(ui, gpu, vec2(mid, bottom - 21.0), text, size, IVORY, a);
    }
}

fn pickups(ui: &mut Ui, gpu: &Gpu, s: &Session) {
    // Stay beside the boss and biome titles, even at the largest UI zoom.
    let room = (ui.size.x * 0.5 - 350.0).min(400.0);
    for (i, (stack, left)) in s.feed.iter().rev().take(3).enumerate() {
        let alpha = (*left * 2.0).min(1.0);
        let text = &stack.def().name;
        let count = format!("+{}", stack.n);
        let cw = ui.width(Face::Bold, 19.0, &count);
        let size = 19.0 * ((room - 72.0 - cw) / ui.width(Face::Body, 19.0, text)).min(1.0);
        let w = 72.0 + cw + ui.width(Face::Body, size, text);
        let r = Rect::new(ui.size.x - w - 12.0, 62.0 + 46.0 * i as f32, w, 42.0);
        plate(ui, r, alpha);
        ui.icon(stack.id, Rect::new(r.x + 6.0, r.y + 4.0, 34.0, 34.0), alpha);
        ui.text(gpu, Face::Body, size, vec2(r.x + 48.0, r.mid().y - size * 0.5), IVORY.a(alpha), text);
        ui.text_right(gpu, Face::Bold, 19.0, vec2(r.x + w - 12.0, r.y + 11.0), AMBER.a(alpha), &count);
    }
}
