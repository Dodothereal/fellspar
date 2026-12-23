//! Menus and containers.

use super::hud::SLOT;
use super::session::Session;
use super::settings::Settings;
use crate::render::gpu::Gpu;
use crate::render::ui::{CHART, Face, Ink, Rect, Ui, ink};
use fellspar_core::inventory::{BELT, Inventory, PACK};
use fellspar_core::item::{self, ItemId, Stack, Use, item};
use fellspar_core::player::Mode;
use fellspar_core::recipe::{self, Group, RECIPES, Recipe, Station};
use fellspar_core::resonance::Pos;
use fellspar_core::sim::{KILN_FUEL, KILN_IN, KILN_OUT, Machine};
use fellspar_core::worldgen::Generator;
use fellspar_core::worldgen::surface::{Biome, surface};
use glam::{Vec2, vec2};

const GAP: f32 = 6.0;

/// State that belongs to open windows rather than the world.
#[derive(Default)]
pub struct Bag {
    /// Stack stuck to the pointer.
    pub held: Stack,
    pub group: usize,
    pub pick: Option<usize>,
    pub scroll: f32,
    pub search: String,
    pub only_ready: bool,
}

pub enum BagEvent {
    None,
    Tap,
    Crafted,
    Close,
}

fn describe(s: &Stack) -> Vec<(String, Ink)> {
    let d = s.def();
    let mut v = vec![(d.name.clone(), ink::PAPER)];
    match d.does {
        Use::Tool { tool, tier } => {
            v.push((format!("{tool:?}, speed {:.1}", item::tier_speed(tier)), ink::MUTED));
            v.push((format!("Strikes for {:.1}", item::attack_power(s)), ink::MUTED));
        }
        Use::Food { vigor, heal } => {
            v.push((format!("Restores {vigor:.0} vigor"), ink::AMBER));
            if heal > 0.0 {
                v.push((format!("Mends {heal:.0} health"), ink::EMBER));
            }
        }
        Use::Wear { guard, .. } => v.push((format!("Turns aside {:.0}% of blows", guard * 100.0), ink::TIDE)),
        Use::Seed(_) => v.push(("Sow on tilled loam".into(), ink::MUTED)),
        Use::Bow => v.push(("Hold to draw, release to loose".into(), ink::MUTED)),
        _ => {}
    }
    if d.wear > 0 {
        v.push((format!("{} of {} uses left", d.wear - s.wear, d.wear), ink::FAINT));
    }
    if recipe::fuel(s.id).is_some() {
        v.push(("Burns in a kiln".into(), ink::FAINT));
    }
    v
}

/// Draw a grid of slots and handle clicks. Returns a shift-clicked slot.
#[allow(clippy::too_many_arguments)]
fn grid(ui: &mut Ui, gpu: &Gpu, at: Vec2, cols: usize, inv: &mut Inventory, range: std::ops::Range<usize>, held: &mut Stack, lit: Option<usize>, tapped: &mut bool) -> Option<usize> {
    let mut sent = None;
    for (k, i) in range.enumerate() {
        let r = Rect::new(at.x + (k % cols) as f32 * (SLOT + GAP), at.y + (k / cols) as f32 * (SLOT + GAP), SLOT, SLOT);
        if ui.slot(gpu, r, &inv.slots[i], lit == Some(i)) {
            if ui.mouse.pressed || ui.mouse.alt_pressed {
                *tapped = true;
                ui.captured = true;
                if ui.mouse.shift && ui.mouse.pressed {
                    sent = Some(i);
                } else if ui.mouse.pressed {
                    inv.click(i, held);
                } else {
                    inv.click_alt(i, held);
                }
            }
            if held.is_empty() && !inv.slots[i].is_empty() {
                ui.tip(describe(&inv.slots[i]));
            }
        }
    }
    sent
}

fn title(ui: &mut Ui, gpu: &Gpu, r: Rect, t: &str) {
    ui.text(gpu, Face::Display, 32.0, vec2(r.x + 28.0, r.y + 20.0), ink::PAPER, t);
}

/// The pointer's own stack, drawn last.
fn carried(ui: &mut Ui, gpu: &Gpu, held: &Stack) {
    if !held.is_empty() {
        let m = ui.mouse.at;
        ui.stack(gpu, held, Rect::new(m.x - SLOT * 0.5, m.y - SLOT * 0.5, SLOT, SLOT));
    }
}

/// Pack and belt along the bottom of a window.
fn belongings(ui: &mut Ui, gpu: &Gpu, s: &mut Session, bag: &mut Bag, at: Vec2, tapped: &mut bool) -> Option<usize> {
    let held_slot = s.sim.player.held;
    let pack = &mut s.sim.player.pack;
    let a = grid(ui, gpu, at, 10, pack, BELT..BELT + PACK, &mut bag.held, None, tapped);
    let y = at.y + 3.0 * (SLOT + GAP) + 12.0;
    let b = grid(ui, gpu, vec2(at.x, y), 10, pack, 0..BELT, &mut bag.held, Some(held_slot), tapped);
    a.or(b)
}

/// The satchel: belongings, gear and everything that can be made.
pub fn satchel(ui: &mut Ui, gpu: &Gpu, s: &mut Session, bag: &mut Bag) -> BagEvent {
    let mut ev = BagEvent::None;
    let mut tapped = false;
    let shape = s.sim.player.mode == Mode::Shape;
    let (pw, ph) = (1376.0, 700.0);
    let r = Rect::new((ui.size.x - pw) * 0.5, (ui.size.y - ph) * 0.5, pw, ph);
    ui.panel(r);

    // Right side: what you carry.
    let bx = r.x + pw - 28.0 - (10.0 * SLOT + 9.0 * GAP);
    title(ui, gpu, Rect::new(bx - 28.0, r.y, 0.0, 0.0), "Satchel");
    if ui.button(gpu, Rect::new(r.x + pw - 128.0, r.y + 22.0, 100.0, 34.0), "Tidy", true) {
        s.sim.player.pack.tidy();
        tapped = true;
    }
    let gy = r.y + 76.0;
    for (k, name) in ["Hood", "Coat", "Boots"].iter().enumerate() {
        let gr = Rect::new(bx + k as f32 * (SLOT + 56.0), gy + 20.0, SLOT, SLOT);
        ui.text(gpu, Face::Body, 16.0, vec2(gr.x, gy - 2.0), ink::MUTED, name);
        let g = s.sim.player.gear[k];
        if ui.slot(gpu, gr, &g, false) {
            if ui.mouse.pressed {
                let fits = bag.held.is_empty() || matches!(bag.held.def().does, Use::Wear { slot, .. } if slot as usize == k);
                if fits {
                    std::mem::swap(&mut s.sim.player.gear[k], &mut bag.held);
                    tapped = true;
                }
            }
            if !g.is_empty() && bag.held.is_empty() {
                ui.tip(describe(&g));
            }
        }
    }
    let p = &s.sim.player;
    let tx = bx + 3.0 * (SLOT + 56.0) + 10.0;
    for (i, (k, v)) in [
        ("Guard", format!("{:.0}%", p.guard() * 100.0)),
        ("Position", format!("{:.0}, {:.0}, {:.0}", p.pos.x, p.pos.y, p.pos.z)),
        ("Day", format!("{}", s.sim.days.floor() as i64 + 1)),
    ]
    .iter()
    .enumerate()
    {
        let y = gy + 4.0 + i as f32 * 26.0;
        ui.text(gpu, Face::Body, 18.0, vec2(tx, y), ink::MUTED, k);
        ui.text_right(gpu, Face::Body, 18.0, vec2(r.x + pw - 30.0, y), ink::PAPER, v);
    }
    let by = r.y + ph - 28.0 - 4.0 * SLOT - 3.0 * GAP - 12.0;
    if let Some(i) = belongings(ui, gpu, s, bag, vec2(bx, by), &mut tapped) {
        // Shift-click wears gear, otherwise hops between belt and pack.
        let st = s.sim.player.pack.slots[i];
        if let (Use::Wear { slot, .. }, false) = (st.def().does, st.is_empty()) {
            let g = slot as usize;
            let old = std::mem::replace(&mut s.sim.player.gear[g], st);
            s.sim.player.pack.slots[i] = old;
        } else {
            s.sim.player.pack.shuffle(i);
        }
    }

    // Left side: makings, or the full catalogue when building freely.
    let lw = bx - r.x - 56.0;
    if shape {
        catalogue(ui, gpu, r, lw, bag, &mut tapped);
    } else if workshop(ui, gpu, r, lw, s, bag, &mut tapped) {
        ev = BagEvent::Crafted;
    }

    // Clicking outside throws what is held.
    if !ui.hover(r) && ui.mouse.pressed && !ui.captured {
        if bag.held.is_empty() {
            ev = BagEvent::Close;
        } else {
            s.sim.toss(std::mem::take(&mut bag.held));
            tapped = true;
        }
    }
    carried(ui, gpu, &bag.held);
    if tapped && matches!(ev, BagEvent::None) {
        ev = BagEvent::Tap;
    }
    ev
}

/// Scrollable list area. Returns the clipped offset.
fn scroller(ui: &mut Ui, area: Rect, content: f32, at: &mut f32) -> f32 {
    let most = (content - area.h).max(0.0);
    if ui.hover(area) {
        *at -= ui.mouse.wheel * 64.0;
    }
    *at = at.clamp(0.0, most);
    if most > 0.0 {
        let k = area.h / content;
        let bar = Rect::new(area.x + area.w + 5.0, area.y + *at * k, 5.0, area.h * k);
        ui.boxed(Rect::new(bar.x, area.y, 5.0, area.h), ink::BLACK.a(0.4), ink::BLACK.a(0.4), 2.5, 0.0, Ink(0));
        ui.boxed(bar, ink::BRASS.a(0.7), ink::BRASS.a(0.7), 2.5, 0.0, Ink(0));
    }
    *at
}

fn search_box(ui: &mut Ui, gpu: &Gpu, r: Rect, text: &str) {
    ui.boxed(r, ink::BLACK.a(0.4), ink::BLACK.a(0.3), 8.0, 1.0, ink::BRASS.a(0.35));
    let blink = (ui.time * 2.0).fract() < 0.5;
    if text.is_empty() {
        ui.text(gpu, Face::Body, 19.0, vec2(r.x + 14.0, r.y + r.h * 0.5 - 10.0), ink::FAINT, "Type to search");
    } else {
        let w = ui.text(gpu, Face::Body, 19.0, vec2(r.x + 14.0, r.y + r.h * 0.5 - 10.0), ink::PAPER, text);
        if blink {
            ui.rect(Rect::new(r.x + 16.0 + w, r.y + 9.0, 1.5, r.h - 18.0), ink::TIDE);
        }
    }
}

fn catalogue(ui: &mut Ui, gpu: &Gpu, r: Rect, lw: f32, bag: &mut Bag, tapped: &mut bool) {
    title(ui, gpu, r, "Everything");
    search_box(ui, gpu, Rect::new(r.x + 28.0, r.y + 66.0, lw, 40.0), &bag.search);
    let q = bag.search.to_lowercase();
    let list: Vec<ItemId> = item::catalogue().into_iter().filter(|&i| q.is_empty() || item(i).name.to_lowercase().contains(&q)).collect();
    let cell = 58.0;
    let cols = ((lw - 12.0) / (cell + 5.0)) as usize;
    let area = Rect::new(r.x + 28.0, r.y + 118.0, cols as f32 * (cell + 5.0), r.h - 146.0);
    let rows = list.len().div_ceil(cols);
    let off = scroller(ui, area, rows as f32 * (cell + 5.0), &mut bag.scroll);
    let clip = ui.push_clip(area);
    for (k, &i) in list.iter().enumerate() {
        let c = Rect::new(area.x + (k % cols) as f32 * (cell + 5.0), area.y + (k / cols) as f32 * (cell + 5.0) - off, cell, cell);
        if c.y + c.h < area.y || c.y > area.y + area.h {
            continue;
        }
        let hot = ui.hover(area) && ui.slot(gpu, c, &Stack::new(i, 1), false) || {
            if !ui.hover(area) {
                ui.slot(gpu, c, &Stack::new(i, 1), false);
            }
            false
        };
        if hot {
            if bag.held.is_empty() {
                ui.tip(describe(&Stack::new(i, 1)));
            }
            if ui.mouse.pressed {
                bag.held = Stack::new(i, item(i).stack);
                *tapped = true;
                ui.captured = true;
            } else if ui.mouse.alt_pressed {
                bag.held = Stack::new(i, 1);
                *tapped = true;
            }
        }
    }
    ui.pop_clip(clip);
}

fn need_line(n: &recipe::Need, inv: &Inventory) -> (ItemId, String, bool) {
    let have: u32 = n.any.iter().map(|&i| inv.count(i)).sum();
    // Show the kind already in the bag, or the first that would do.
    let show = n.any.iter().copied().find(|&i| inv.count(i) > 0).unwrap_or(n.any[0]);
    let name = if n.any.len() >= 5 { if n.any.contains(&recipe::PLANKS[0]) { "Any planks".into() } else { "Any felt".into() } } else { item(show).name.clone() };
    (show, format!("{name}  {}/{}", have.min(999), n.n), have >= n.n as u32)
}

/// Recipe browser. Returns `true` when something was made.
fn workshop(ui: &mut Ui, gpu: &Gpu, r: Rect, lw: f32, s: &mut Session, bag: &mut Bag, tapped: &mut bool) -> bool {
    title(ui, gpu, r, "Make");
    let stations = s.sim.stations();
    let near: Vec<&str> = stations.iter().filter(|s| **s != Station::Hand).map(|s| s.name()).collect();
    let label = if near.is_empty() { "By hand only. A workbench opens more.".to_string() } else { format!("Nearby: {}", near.join(", ")) };
    ui.text(gpu, Face::Body, 17.0, vec2(r.x + 118.0, r.y + 32.0), ink::MUTED, &label);

    let mut x = r.x + 28.0;
    for (i, g) in Group::ALL.iter().enumerate() {
        let w = ui.width(Face::Body, 18.0, g.name()) + 24.0;
        let b = Rect::new(x, r.y + 66.0, w, 34.0);
        let on = bag.group == i;
        let hot = ui.hover(b);
        ui.boxed(b, if on { ink::BRASS.a(0.30) } else { ink::BLACK.a(0.25) }, if on { ink::BRASS.a(0.16) } else { ink::BLACK.a(0.20) }, 8.0, 1.0, ink::BRASS.a(if on { 0.9 } else if hot { 0.6 } else { 0.2 }));
        ui.text_mid(gpu, Face::Body, 18.0, b.mid(), if on || hot { ink::WHITE } else { ink::MUTED }, g.name());
        if hot && ui.mouse.pressed {
            bag.group = i;
            bag.scroll = 0.0;
            bag.pick = None;
            *tapped = true;
        }
        x += w + 6.0;
    }
    let group = Group::ALL[bag.group];
    let q = bag.search.to_lowercase();
    let mut list: Vec<(usize, &Recipe, bool)> = RECIPES
        .iter()
        .enumerate()
        .filter(|(_, c)| if q.is_empty() { c.group == group } else { item(c.out.id).name.to_lowercase().contains(&q) })
        .map(|(i, c)| (i, c, stations.contains(&c.at) && c.craftable(&s.sim.player.pack)))
        .collect();
    list.sort_by_key(|(i, c, ready)| (!*ready, !stations.contains(&c.at), *i));

    let cell = 58.0;
    let cols = 5usize;
    let area = Rect::new(r.x + 28.0, r.y + 114.0, cols as f32 * (cell + 5.0), r.h - 142.0);
    let rows = list.len().div_ceil(cols);
    let off = scroller(ui, area, rows as f32 * (cell + 5.0), &mut bag.scroll);
    let clip = ui.push_clip(area);
    for (k, (i, c, ready)) in list.iter().enumerate() {
        let b = Rect::new(area.x + (k % cols) as f32 * (cell + 5.0), area.y + (k / cols) as f32 * (cell + 5.0) - off, cell, cell);
        if b.y + b.h < area.y || b.y > area.y + area.h {
            continue;
        }
        let on = bag.pick == Some(*i);
        let hot = ui.hover(area) && ui.hover(b);
        ui.boxed(b, ink::BLACK.a(0.40), ink::BLACK.a(0.26), 7.0, if on { 2.0 } else { 1.0 }, if on { ink::BRASS } else if *ready { ink::TIDE.a(if hot { 0.9 } else { 0.5 }) } else { ink::FAINT.a(0.3) });
        ui.icon(c.out.id, b.inset(6.0), if *ready { 1.0 } else { 0.38 });
        if hot {
            ui.tip(vec![(item(c.out.id).name.clone(), ink::PAPER), (c.at.name().into(), ink::MUTED)]);
            if ui.mouse.pressed {
                bag.pick = Some(*i);
                *tapped = true;
            }
        }
    }
    ui.pop_clip(clip);

    // Details of the chosen recipe.
    let dx = area.x + area.w + 26.0;
    let dw = r.x + 28.0 + lw - dx;
    let pick = bag.pick.filter(|i| list.iter().any(|l| l.0 == *i)).or(list.first().map(|l| l.0));
    let Some(c) = pick.map(|i| &RECIPES[i]) else { return false };
    let top = r.y + 114.0;
    ui.boxed(Rect::new(dx, top, dw, r.h - 142.0), ink::BLACK.a(0.28), ink::BLACK.a(0.18), 10.0, 1.0, ink::BRASS.a(0.2));
    let icon = Rect::new(dx + dw * 0.5 - 52.0, top + 20.0, 104.0, 104.0);
    ui.icon(c.out.id, icon, 1.0);
    let name = if c.out.n > 1 { format!("{} x{}", item(c.out.id).name, c.out.n) } else { item(c.out.id).name.clone() };
    let size = if ui.width(Face::Body, 23.0, &name) > dw - 16.0 { 18.0 } else { 23.0 };
    ui.text_mid(gpu, Face::Body, size, vec2(dx + dw * 0.5, top + 148.0), ink::PAPER, &name);
    let here = stations.contains(&c.at);
    ui.text_mid(gpu, Face::Body, 16.0, vec2(dx + dw * 0.5, top + 174.0), if here { ink::MUTED } else { ink::EMBER }, if here { c.at.name() } else { "" });
    if !here {
        ui.text_mid(gpu, Face::Body, 16.0, vec2(dx + dw * 0.5, top + 174.0), ink::EMBER, &format!("Needs a {} nearby", c.at.name().to_lowercase()));
    }
    for (k, n) in c.needs.iter().enumerate() {
        let y = top + 200.0 + k as f32 * 46.0;
        let (show, text, ok) = need_line(n, &s.sim.player.pack);
        ui.icon(show, Rect::new(dx + 14.0, y, 38.0, 38.0), if ok { 1.0 } else { 0.5 });
        ui.text(gpu, Face::Body, 17.0, vec2(dx + 60.0, y + 10.0), if ok { ink::PAPER } else { ink::EMBER.mix(ink::PAPER, 0.35) }, &text);
    }
    let ready = here && c.craftable(&s.sim.player.pack);
    let y = top + r.h - 142.0 - 58.0;
    let half = (dw - 38.0) * 0.5;
    let mut made = false;
    if ui.button(gpu, Rect::new(dx + 14.0, y, half, 42.0), "Make", ready) {
        made = s.sim.craft(c);
    }
    if ui.button(gpu, Rect::new(dx + 24.0 + half, y, half, 42.0), "Make 5", ready) {
        for _ in 0..5 {
            made |= s.sim.craft(c);
        }
    }
    made
}

/// Coffer or kiln beside the player's belongings.
pub fn machine(ui: &mut Ui, gpu: &Gpu, s: &mut Session, bag: &mut Bag, at: Pos) -> BagEvent {
    let mut tapped = false;
    let Some(mut m) = s.sim.machines.remove(&at) else { return BagEvent::Close };
    let gw = 10.0 * SLOT + 9.0 * GAP;
    let coffer = matches!(m, Machine::Coffer(_));
    let top_h = if coffer { 3.0 * (SLOT + GAP) + 76.0 } else { 236.0 };
    let (pw, ph) = (gw + 56.0, top_h + 4.0 * SLOT + 3.0 * GAP + 12.0 + 74.0);
    let r = Rect::new((ui.size.x - pw) * 0.5, (ui.size.y - ph) * 0.5, pw, ph);
    ui.panel(r);
    let x = r.x + 28.0;
    let mut sent_up = None;
    match &mut m {
        Machine::Coffer(inv) => {
            title(ui, gpu, r, "Coffer");
            if ui.button(gpu, Rect::new(r.x + pw - 128.0, r.y + 20.0, 100.0, 34.0), "Tidy", true) {
                inv.tidy();
                tapped = true;
            }
            sent_up = grid(ui, gpu, vec2(x, r.y + 68.0), 10, inv, 0..30, &mut bag.held, None, &mut tapped);
        }
        Machine::Kiln { slots, burn, burn_max, done } => {
            title(ui, gpu, r, "Kiln");
            let cx = r.x + pw * 0.5;
            let (ix, ox) = (cx - 170.0, cx + 110.0);
            let y = r.y + 72.0;
            for (k, lx, ly, label) in [(KILN_IN, ix, y, "Raw"), (KILN_FUEL, ix, y + SLOT + 22.0, "Fuel"), (KILN_OUT, ox, y + 40.0, "Finished")] {
                // Inputs are named on their left, the result on its right.
                let tx = if k == KILN_OUT { lx + SLOT + 14.0 } else { lx - 14.0 - ui.width(Face::Body, 16.0, label) };
                ui.text(gpu, Face::Body, 16.0, vec2(tx, ly + 22.0), ink::MUTED, label);
                let b = Rect::new(lx, ly, SLOT, SLOT);
                if ui.slot(gpu, b, &slots.slots[k], false) {
                    if ui.mouse.pressed && ui.mouse.shift {
                        sent_up = Some(k);
                        tapped = true;
                    } else if ui.mouse.pressed || ui.mouse.alt_pressed {
                        tapped = true;
                        let ok = match k {
                            KILN_OUT => bag.held.is_empty(),
                            KILN_FUEL => bag.held.is_empty() || recipe::fuel(bag.held.id).is_some(),
                            _ => bag.held.is_empty() || recipe::smelt(bag.held.id).is_some(),
                        };
                        if ok && ui.mouse.pressed {
                            slots.click(k, &mut bag.held);
                        } else if ok {
                            slots.click_alt(k, &mut bag.held);
                        }
                    }
                    if bag.held.is_empty() && !slots.slots[k].is_empty() {
                        ui.tip(describe(&slots.slots[k]));
                    }
                }
            }
            // Heat and progress.
            let f = if *burn_max > 0.0 { *burn / *burn_max } else { 0.0 };
            let g = Rect::new(ix + SLOT + 18.0, y + SLOT + 22.0, 14.0, SLOT);
            ui.boxed(g, ink::BLACK.a(0.5), ink::BLACK.a(0.4), 7.0, 1.0, ink::BRASS.a(0.3));
            ui.boxed(Rect::new(g.x + 3.0, g.y + 3.0 + (g.h - 6.0) * (1.0 - f), g.w - 6.0, (g.h - 6.0) * f), ink::AMBER, ink::EMBER, 4.0, 0.0, Ink(0));
            let a = Rect::new(ix + SLOT + 50.0, y + 64.0, ox - ix - SLOT - 76.0, 14.0);
            ui.boxed(a, ink::BLACK.a(0.5), ink::BLACK.a(0.4), 7.0, 1.0, ink::BRASS.a(0.3));
            ui.boxed(Rect::new(a.x + 3.0, a.y + 3.0, (a.w - 6.0) * *done, a.h - 6.0), ink::TIDE, ink::TIDE.mix(ink::NIGHT, 0.3), 4.0, 0.0, Ink(0));
        }
        Machine::Waystone(_) => {}
    }
    ui.text(gpu, Face::Body, 18.0, vec2(x, r.y + top_h + 6.0), ink::MUTED, "Satchel");
    let sent_down = belongings(ui, gpu, s, bag, vec2(x, r.y + top_h + 34.0), &mut tapped);
    // Shift-click carries whole stacks across.
    match &mut m {
        Machine::Coffer(inv) => {
            if let Some(i) = sent_up {
                inv.send(i, &mut s.sim.player.pack);
            }
            if let Some(i) = sent_down {
                s.sim.player.pack.send(i, inv);
            }
        }
        Machine::Kiln { slots, .. } => {
            if let Some(i) = sent_up {
                slots.send(i, &mut s.sim.player.pack);
            }
            if let Some(i) = sent_down {
                let st = s.sim.player.pack.slots[i];
                let to = if recipe::smelt(st.id).is_some() { Some(KILN_IN) } else { recipe::fuel(st.id).map(|_| KILN_FUEL) };
                if let (Some(k), false) = (to, st.is_empty()) {
                    let mut one = Inventory { slots: vec![slots.slots[k]] };
                    s.sim.player.pack.send(i, &mut one);
                    slots.slots[k] = one.slots[0];
                }
            }
        }
        Machine::Waystone(_) => {}
    }
    s.sim.machines.insert(at, m);
    let out = !ui.hover(r) && ui.mouse.pressed && !ui.captured && bag.held.is_empty();
    carried(ui, gpu, &bag.held);
    if out {
        BagEvent::Close
    } else if tapped {
        BagEvent::Tap
    } else {
        BagEvent::None
    }
}

/// Choose where a waystone should send you.
pub fn waystones(ui: &mut Ui, gpu: &Gpu, s: &Session, at: Pos) -> Option<Option<Pos>> {
    let list = s.sim.waystones();
    let here = list.iter().find(|w| w.0 == at).map_or(String::new(), |w| w.1.clone());
    let others: Vec<_> = list.into_iter().filter(|w| w.0 != at).collect();
    let ph = 170.0 + others.len().clamp(1, 9) as f32 * 58.0;
    let r = Rect::new((ui.size.x - 560.0) * 0.5, (ui.size.y - ph) * 0.5, 560.0, ph);
    ui.panel(r);
    ui.text_mid(gpu, Face::Display, 38.0, vec2(r.mid().x, r.y + 44.0), ink::TIDE, &here);
    ui.text_mid(gpu, Face::Body, 18.0, vec2(r.mid().x, r.y + 80.0), ink::MUTED, if others.is_empty() { "No other stone answers. Raise one elsewhere." } else { "Lay a hand on the stone and think of" });
    for (i, (p, n)) in others.iter().take(9).enumerate() {
        let b = Rect::new(r.x + 40.0, r.y + 110.0 + i as f32 * 58.0, 480.0, 48.0);
        let far = ((p.0 - at.0) as f64).hypot((p.2 - at.2) as f64);
        if ui.button(gpu, b, &format!("{n}, {far:.0} paces"), true) {
            return Some(Some(*p));
        }
    }
    if ui.button(gpu, Rect::new(r.mid().x - 80.0, r.y + ph - 54.0, 160.0, 38.0), "Step back", true) {
        return Some(None);
    }
    None
}

pub enum Pick {
    None,
    Back,
    Continue,
    New,
    Worlds,
    Settings,
    Quit,
    Leave,
    Create { name: String, seed: String, mode: Mode },
    Open(usize),
    Delete(usize),
    Wake,
}

/// Name, tagline and the main choices.
pub fn title_screen(ui: &mut Ui, gpu: &Gpu, last: Option<&str>, time: f32) -> Pick {
    let h = ui.size.y;
    let x = 130.0;
    // Darken the side the words sit on, fading out smoothly.
    ui.shadow(Rect::new(-700.0, -700.0, 1060.0, h + 1400.0), 0.0, 420.0, ink::NIGHT.a(0.72));
    let y = h * 0.20;
    let word = "FELLSPAR";
    let mut cx = x;
    for (i, c) in word.chars().enumerate() {
        let lift = (time * 0.8 + i as f32 * 0.5).sin() * 2.0;
        let t = c.to_string();
        let w = ui.width(Face::Display, 118.0, &t);
        ui.text_over(gpu, Face::Display, 118.0, vec2(cx, y + lift), ink::PAPER, &t);
        cx += w + 7.0;
    }
    ui.boxed(Rect::new(x + 4.0, y + 132.0, cx - x - 16.0, 2.0), ink::BRASS.a(0.9), ink::BRASS.a(0.9), 1.0, 0.0, Ink(0));
    ui.text_over(gpu, Face::Body, 28.0, vec2(x + 4.0, y + 146.0), ink::PAPER.a(0.85), "A country laid down in layers. Dig, build, wander.");
    let mut out = Pick::None;
    let mut by = y + 226.0;
    let mut item = |ui: &mut Ui, label: &str, p: Pick| {
        if ui.button(gpu, Rect::new(x, by, 380.0, 58.0), label, true) {
            out = p;
        }
        by += 70.0;
    };
    if let Some(n) = last {
        item(ui, &format!("Continue {n}"), Pick::Continue);
    }
    item(ui, "New world", Pick::New);
    item(ui, "Worlds", Pick::Worlds);
    item(ui, "Settings", Pick::Settings);
    item(ui, "Quit", Pick::Quit);
    ui.text_over(gpu, Face::Body, 16.0, vec2(x + 4.0, h - 40.0), ink::MUTED.a(0.8), concat!("Version ", env!("CARGO_PKG_VERSION")));
    out
}

pub fn pause(ui: &mut Ui, gpu: &Gpu, name: &str) -> Pick {
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::NIGHT.a(0.50));
    let r = Rect::new(ui.size.x * 0.5 - 220.0, ui.size.y * 0.5 - 200.0, 440.0, 400.0);
    ui.panel(r);
    ui.text_mid(gpu, Face::Display, 36.0, vec2(r.mid().x, r.y + 48.0), ink::PAPER, name);
    let mut out = Pick::None;
    for (i, (t, p)) in [("Return", Pick::Back), ("Settings", Pick::Settings), ("Save and leave", Pick::Leave)].into_iter().enumerate() {
        if ui.button(gpu, Rect::new(r.x + 40.0, r.y + 100.0 + i as f32 * 74.0, 360.0, 58.0), t, true) {
            out = p;
        }
    }
    ui.text_mid(gpu, Face::Body, 16.0, vec2(r.mid().x, r.y + 356.0), ink::MUTED, "E satchel   M atlas   F fly   / console   F3 figures");
    out
}

pub fn fallen(ui: &mut Ui, gpu: &Gpu) -> Pick {
    let mid = vec2(ui.size.x * 0.5, ui.size.y * 0.42);
    ui.text_mid(gpu, Face::Display, 76.0, mid, ink::PAPER, "The Fell keeps you");
    ui.text_mid(gpu, Face::Body, 24.0, mid + vec2(0.0, 66.0), ink::MUTED, "What you carried lies where you fell.");
    if ui.button(gpu, Rect::new(mid.x - 150.0, mid.y + 120.0, 300.0, 58.0), "Wake again", true) { Pick::Wake } else { Pick::None }
}

/// Text fields of the new-world form.
#[derive(Default)]
pub struct Form {
    pub name: String,
    pub seed: String,
    pub on_seed: bool,
    pub shape: bool,
}

pub fn new_world(ui: &mut Ui, gpu: &Gpu, f: &mut Form) -> Pick {
    let r = Rect::new(ui.size.x * 0.5 - 340.0, ui.size.y * 0.5 - 270.0, 680.0, 540.0);
    ui.panel(r);
    title(ui, gpu, r, "New world");
    let mut out = Pick::None;
    for (k, (label, hint)) in [("Name", "Untitled country"), ("Seed", "Leave empty for a surprise")].iter().enumerate() {
        let y = r.y + 84.0 + k as f32 * 92.0;
        ui.text(gpu, Face::Body, 18.0, vec2(r.x + 40.0, y), ink::MUTED, label);
        let b = Rect::new(r.x + 40.0, y + 26.0, 600.0, 46.0);
        let on = f.on_seed == (k == 1);
        ui.boxed(b, ink::BLACK.a(0.45), ink::BLACK.a(0.35), 8.0, if on { 1.8 } else { 1.0 }, ink::BRASS.a(if on { 0.95 } else { 0.3 }));
        if ui.hover(b) && ui.mouse.pressed {
            f.on_seed = k == 1;
        }
        let t = if k == 0 { &f.name } else { &f.seed };
        if t.is_empty() {
            ui.text(gpu, Face::Body, 22.0, vec2(b.x + 16.0, b.y + 11.0), ink::FAINT, hint);
        }
        let w = ui.text(gpu, Face::Body, 22.0, vec2(b.x + 16.0, b.y + 11.0), ink::PAPER, t);
        if on && (ui.time * 2.0).fract() < 0.5 {
            ui.rect(Rect::new(b.x + 18.0 + w, b.y + 10.0, 1.6, 26.0), ink::TIDE);
        }
    }
    for (k, (name, text)) in [("Wander", "Gather, craft and survive the nights."), ("Shape", "Fly, and build with everything.")].iter().enumerate() {
        let b = Rect::new(r.x + 40.0 + k as f32 * 306.0, r.y + 284.0, 294.0, 116.0);
        let on = f.shape == (k == 1);
        let hot = ui.hover(b);
        ui.boxed(b, if on { ink::BRASS.a(0.22) } else { ink::BLACK.a(0.30) }, if on { ink::BRASS.a(0.10) } else { ink::BLACK.a(0.22) }, 10.0, if on { 2.0 } else { 1.0 }, ink::BRASS.a(if on { 0.95 } else if hot { 0.6 } else { 0.25 }));
        ui.text(gpu, Face::Display, 28.0, vec2(b.x + 20.0, b.y + 20.0), ink::PAPER, name);
        ui.text(gpu, Face::Body, 17.0, vec2(b.x + 20.0, b.y + 64.0), ink::MUTED, text);
        if hot && ui.mouse.pressed {
            f.shape = k == 1;
        }
    }
    if ui.button(gpu, Rect::new(r.x + 40.0, r.y + 440.0, 200.0, 56.0), "Back", true) {
        out = Pick::Back;
    }
    if ui.button(gpu, Rect::new(r.x + 260.0, r.y + 440.0, 380.0, 56.0), "Set out", true) {
        out = Pick::Create { name: f.name.clone(), seed: f.seed.clone(), mode: if f.shape { Mode::Shape } else { Mode::Wander } };
    }
    out
}

pub fn worlds(ui: &mut Ui, gpu: &Gpu, list: &[(String, String)], scroll: &mut f32, doomed: Option<usize>) -> Pick {
    let r = Rect::new(ui.size.x * 0.5 - 400.0, ui.size.y * 0.5 - 340.0, 800.0, 680.0);
    ui.panel(r);
    title(ui, gpu, r, "Worlds");
    let mut out = Pick::None;
    let area = Rect::new(r.x + 32.0, r.y + 80.0, 724.0, 500.0);
    if list.is_empty() {
        ui.text_mid(gpu, Face::Body, 24.0, area.mid(), ink::MUTED, "Nothing here yet.");
    }
    let off = scroller(ui, area, list.len() as f32 * 88.0, scroll);
    let clip = ui.push_clip(area);
    for (i, (name, about)) in list.iter().enumerate() {
        let b = Rect::new(area.x, area.y + i as f32 * 88.0 - off, 724.0, 78.0);
        if b.y + b.h < area.y || b.y > area.y + area.h {
            continue;
        }
        let hot = ui.hover(area) && ui.hover(b);
        ui.boxed(b, ink::RAISED.a(if hot { 0.8 } else { 0.45 }), ink::SLATE.a(0.7), 10.0, 1.0, ink::BRASS.a(if hot { 0.8 } else { 0.25 }));
        ui.text(gpu, Face::Display, 27.0, vec2(b.x + 22.0, b.y + 13.0), ink::PAPER, name);
        ui.text(gpu, Face::Body, 17.0, vec2(b.x + 22.0, b.y + 47.0), ink::MUTED, about);
        let d = Rect::new(b.x + b.w - 150.0, b.y + 20.0, 130.0, 38.0);
        // A second click is needed before anything is lost.
        let sure = doomed == Some(i);
        if ui.button(gpu, d, if sure { "Really?" } else { "Remove" }, ui.hover(area)) {
            out = Pick::Delete(i);
        } else if hot && ui.mouse.pressed && !ui.captured {
            out = Pick::Open(i);
        }
    }
    ui.pop_clip(clip);
    if ui.button(gpu, Rect::new(r.x + 32.0, r.y + 608.0, 200.0, 50.0), "Back", true) {
        out = Pick::Back;
    }
    if ui.button(gpu, Rect::new(r.x + 556.0, r.y + 608.0, 200.0, 50.0), "New world", true) {
        out = Pick::New;
    }
    out
}

/// Returns `true` when the player is finished.
pub fn settings(ui: &mut Ui, gpu: &Gpu, s: &mut Settings, name: &str) -> bool {
    let r = Rect::new(ui.size.x * 0.5 - 520.0, ui.size.y * 0.5 - 350.0, 1040.0, 700.0);
    ui.panel(r);
    title(ui, gpu, r, "Settings");
    ui.text_right(gpu, Face::Body, 17.0, vec2(r.x + r.w - 32.0, r.y + 32.0), ink::FAINT, name);
    let row = |c: usize, i: usize| Rect::new(r.x + 32.0 + c as f32 * 496.0, r.y + 112.0 + i as f32 * 60.0, 480.0, 48.0);
    ui.text(gpu, Face::Body, 18.0, vec2(r.x + 34.0, r.y + 80.0), ink::BRASS, "Picture");
    ui.text(gpu, Face::Body, 18.0, vec2(r.x + 530.0, r.y + 80.0), ink::BRASS, "Feel and sound");
    let km = s.horizon / 1000.0;
    if let Some(v) = ui.slider(gpu, row(0, 0), "Horizon", &format!("{km:.1} km"), ((s.horizon / 512.0).log2() / 6.0) as f32) {
        // Doubling steps: half a kilometre to thirty-two.
        s.horizon = 512.0 * 2f64.powf((v as f64 * 12.0).round() / 2.0);
    }
    if let Some(v) = ui.slider(gpu, row(0, 1), "Full detail", &format!("{:.0} blocks", s.detail * 32.0), ((s.detail - 4.0) / 16.0) as f32) {
        s.detail = (4.0 + v as f64 * 16.0).round();
    }
    if let Some(v) = ui.slider(gpu, row(0, 2), "Shadows", ["Off", "Soft", "Clear", "Fine"][s.shadows as usize], s.shadows as f32 / 3.0) {
        s.shadows = (v * 3.0).round() as u8;
    }
    if let Some(v) = ui.slider(gpu, row(0, 3), "Resolution", &format!("{:.0}%", s.scale * 100.0), (s.scale - 0.5) / 1.0) {
        s.scale = ((0.5 + v) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(0, 4), "Smooth edges", s.smoothing) {
        s.smoothing = !s.smoothing;
    }
    if ui.toggle(gpu, row(0, 5), "Bloom", s.bloom) {
        s.bloom = !s.bloom;
    }
    if ui.toggle(gpu, row(0, 6), "Match the display's refresh", s.vsync) {
        s.vsync = !s.vsync;
    }
    if ui.toggle(gpu, row(0, 7), "Full screen", s.fullscreen) {
        s.fullscreen = !s.fullscreen;
    }
    if let Some(v) = ui.slider(gpu, row(1, 0), "Field of view", &format!("{:.0}", s.fov), (s.fov - 50.0) / 60.0) {
        s.fov = (50.0 + v * 60.0).round();
    }
    if let Some(v) = ui.slider(gpu, row(1, 1), "Look speed", &format!("{:.2}", s.sensitivity), (s.sensitivity - 0.1) / 2.9) {
        s.sensitivity = ((0.1 + v * 2.9) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(1, 2), "Invert up and down", s.invert) {
        s.invert = !s.invert;
    }
    if ui.toggle(gpu, row(1, 3), "Sway while walking", s.bob) {
        s.bob = !s.bob;
    }
    if let Some(v) = ui.slider(gpu, row(1, 4), "Volume", &format!("{:.0}%", s.volume * 100.0), s.volume) {
        s.volume = v;
    }
    if let Some(v) = ui.slider(gpu, row(1, 5), "Music", &format!("{:.0}%", s.music * 100.0), s.music) {
        s.music = v;
    }
    if let Some(v) = ui.slider(gpu, row(1, 6), "Interface size", &format!("{:.0}%", s.zoom * 100.0), (s.zoom - 0.7) / 0.8) {
        s.zoom = ((0.7 + v * 0.8) * 20.0).round() / 20.0;
    }
    if ui.button(gpu, Rect::new(r.x + 32.0, r.y + 628.0, 200.0, 50.0), "Defaults", true) {
        *s = Settings { fullscreen: s.fullscreen, ..Settings::default() };
    }
    ui.button(gpu, Rect::new(r.x + r.w - 232.0, r.y + 628.0, 200.0, 50.0), "Done", true)
}

/// Pan and zoom of the atlas.
pub struct Atlas {
    pub centre: Vec2,
    /// Blocks per picture pixel, as a power of two.
    pub zoom: i32,
    drawn: Option<(i32, i32, i32, usize)>,
    drag: Option<Vec2>,
    pub took: f32,
}

impl Default for Atlas {
    fn default() -> Self {
        Atlas { centre: Vec2::ZERO, zoom: 2, drawn: None, drag: None, took: 0.0 }
    }
}

impl Atlas {
    pub fn at(centre: Vec2) -> Atlas {
        Atlas { centre, ..Default::default() }
    }
}

fn biome_ink(b: Biome) -> [f32; 3] {
    let c: u32 = match b {
        Biome::Abyss => 0x1B3A5C,
        Biome::Shelf => 0x2A5F80,
        Biome::Shoals => 0x3E9AA0,
        Biome::River => 0x3F86A8,
        Biome::Beach => 0xE4CC9C,
        Biome::Sunmead => 0xB5B050,
        Biome::Duskwood => 0x6A5CA8,
        Biome::Emberfall => 0xC4683C,
        Biome::Mirefen => 0x64783F,
        Biome::OchreDunes => 0xDC9A5C,
        Biome::Saltpans => 0xECE4DE,
        Biome::Stairlands => 0xC07A48,
        Biome::Highlands => 0x46988A,
        Biome::Frostfell => 0xCFE0EA,
        Biome::Crags => 0x7E88A0,
        Biome::Whitecrown => 0xF4F8FC,
    };
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

/// Paint the chart straight from the terrain function.
fn survey(g: &Generator, cx: f64, cz: f64, per: f64, seen: Option<&rustc_hash::FxHashSet<(i32, i32)>>) -> Vec<u8> {
    use rayon::prelude::*;
    const T: usize = 64;
    let n = CHART as usize;
    let tiles: Vec<(usize, Vec<u8>)> = (0..(n / T) * (n / T))
        .into_par_iter()
        .map(|t| {
            let (tx, tz) = (t % (n / T) * T, t / (n / T) * T);
            // One extra sample for slopes; two calls would be needed for more.
            let x0 = cx + (tx as f64 - n as f64 * 0.5) * per;
            let z0 = cz + (tz as f64 - n as f64 * 0.5) * per;
            let mut out = vec![0u8; T * T * 4];
            for (qx, qz) in [(0, 0), (32, 0), (0, 32), (32, 32)] {
                let s = surface(g.seed, x0 + qx as f64 * per, z0 + qz as f64 * per, per, 33);
                for z in 0..32 {
                    for x in 0..32 {
                        let i = z * 33 + x;
                        let b = Biome::from_u8(s.biome[i]);
                        let h = s.h[i];
                        let slope = ((h - s.h[i + 1]) + (h - s.h[i + 33])) / per as f32;
                        let mut c = biome_ink(b);
                        let shade = if h < 0.0 { 1.0 + (h / 160.0).max(-0.45) } else { (1.0 + slope * 0.34).clamp(0.55, 1.35) * (0.90 + (h / 420.0).min(0.35)) };
                        // Contour every forty blocks of height
                        let line = h > 0.0 && ((h / 40.0).floor() != (s.h[i + 1] / 40.0).floor() || (h / 40.0).floor() != (s.h[i + 33] / 40.0).floor());
                        for v in &mut c {
                            *v *= shade * if line { 0.80 } else { 1.0 };
                        }
                        let (wx, wz) = (x0 + (qx + x) as f64 * per, z0 + (qz + z) as f64 * per);
                        let known = seen.is_none_or(|k| k.contains(&((wx / 64.0).floor() as i32, (wz / 64.0).floor() as i32)));
                        if !known {
                            // Hearsay: coasts and nothing more, on old paper.
                            let paper = if h < 0.0 { [104.0, 100.0, 92.0] } else { [134.0, 124.0, 104.0] };
                            let coast = (h < 0.0) != (s.h[i + 1] < 0.0) || (h < 0.0) != (s.h[i + 33] < 0.0);
                            c = paper.map(|v: f32| if coast { v * 0.6 } else { v * 0.86 });
                        }
                        let o = ((qz + z) * T + qx + x) * 4;
                        for k in 0..3 {
                            out[o + k] = c[k].clamp(0.0, 255.0) as u8;
                        }
                        out[o + 3] = 255;
                    }
                }
            }
            (t, out)
        })
        .collect();
    let mut px = vec![0u8; n * n * 4];
    for (t, data) in tiles {
        let (tx, tz) = (t % (n / T) * T, t / (n / T) * T);
        for z in 0..T {
            let a = ((tz + z) * n + tx) * 4;
            px[a..a + T * 4].copy_from_slice(&data[z * T * 4..(z + 1) * T * 4]);
        }
    }
    px
}

/// The atlas. Returns `true` to close.
pub fn atlas(ui: &mut Ui, gpu: &Gpu, s: &Session, a: &mut Atlas) -> bool {
    let side = (ui.size.y - 170.0).min(ui.size.x - 120.0);
    let r = Rect::new((ui.size.x - side) * 0.5 - 24.0, (ui.size.y - side) * 0.5 - 40.0, side + 48.0, side + 100.0);
    ui.panel(r);
    let m = Rect::new(r.x + 24.0, r.y + 64.0, side, side);
    title(ui, gpu, r, "Atlas");
    let per = 2f64.powi(a.zoom);
    if ui.hover(m) {
        if ui.mouse.wheel != 0.0 {
            let z = (a.zoom - ui.mouse.wheel.signum() as i32).clamp(0, 6);
            // Keep the spot under the pointer in place.
            let k = (ui.mouse.at - m.mid()) / side * CHART as f32;
            a.centre += k * (per - 2f64.powi(z)) as f32;
            a.zoom = z;
        }
        if ui.mouse.pressed {
            a.drag = Some(ui.mouse.at);
        }
    }
    if !ui.mouse.down {
        a.drag = None;
    }
    if let Some(from) = a.drag {
        a.centre -= (ui.mouse.at - from) / side * CHART as f32 * 2f32.powi(a.zoom);
        a.drag = Some(ui.mouse.at);
    }
    let per = 2f64.powi(a.zoom);
    let key = ((a.centre.x as f64 / per) as i32, (a.centre.y as f64 / per) as i32, a.zoom, s.chart_seen.len());
    if a.drawn != Some(key) {
        let t = std::time::Instant::now();
        let seen = (s.sim.player.mode == Mode::Wander).then_some(&s.chart_seen);
        ui.set_chart(gpu, &survey(&s.sim.world.generator, key.0 as f64 * per, key.1 as f64 * per, per, seen));
        a.took = t.elapsed().as_secs_f32() * 1000.0;
        a.drawn = Some(key);
    }
    ui.chart(m, [0.0, 0.0, 1.0, 1.0], 8.0);
    let clip = ui.push_clip(m);
    let at = |x: f64, z: f64| {
        let k = side as f64 / (CHART as f64 * per);
        vec2(m.mid().x + ((x - a.centre.x as f64) * k) as f32, m.mid().y + ((z - a.centre.y as f64) * k) as f32)
    };
    let p = &s.sim.player;
    let mut pins: Vec<(Vec2, Ink, String)> = vec![(at(p.spawn.x, p.spawn.z), ink::AMBER, "Home".into())];
    for (q, n) in s.sim.waystones() {
        pins.push((at(q.0 as f64, q.2 as f64), ink::TIDE, n));
    }
    for (c, k, n) in pins {
        ui.boxed(Rect::new(c.x - 6.0, c.y - 6.0, 12.0, 12.0), k, k, 6.0, 2.0, ink::NIGHT);
        ui.text_over(gpu, Face::Body, 17.0, vec2(c.x + 11.0, c.y - 9.0), ink::PAPER, &n);
    }
    // The player: a dot with a short pointer ahead of it.
    let c = at(p.pos.x, p.pos.z);
    for i in 1..5 {
        let d = vec2(p.yaw.sin(), -p.yaw.cos()) * (4.0 + i as f32 * 3.4);
        let w = 6.5 - i as f32 * 1.1;
        ui.boxed(Rect::new(c.x + d.x - w * 0.5, c.y + d.y - w * 0.5, w, w), ink::WHITE, ink::WHITE, w * 0.5, 0.0, Ink(0));
    }
    ui.boxed(Rect::new(c.x - 7.0, c.y - 7.0, 14.0, 14.0), ink::EMBER, ink::EMBER, 7.0, 2.0, ink::WHITE);
    ui.pop_clip(clip);
    let f = (ui.mouse.at - m.mid()) / side * CHART as f32 * per as f32 + a.centre;
    if ui.hover(m) {
        let known = p.mode == Mode::Shape || s.chart_seen.contains(&((f.x / 64.0).floor() as i32, (f.y / 64.0).floor() as i32));
        let q = surface(s.sim.world.generator.seed, f.x as f64, f.y as f64, 1.0, 5);
        let name = if known { Biome::from_u8(q.biome[0]).name() } else { "Uncharted" };
        ui.text(gpu, Face::Body, 19.0, vec2(m.x, m.y + side + 9.0), ink::PAPER, &format!("{name}   {:.0}, {:.0}", f.x, f.y));
    }
    ui.text_right(gpu, Face::Body, 17.0, vec2(m.x + side, m.y + side + 10.0), ink::MUTED, &format!("{:.1} km across, drawn in {:.0} ms", per * CHART as f64 / 1000.0, a.took));
    !ui.hover(r) && ui.mouse.pressed
}
