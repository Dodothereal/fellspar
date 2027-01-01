//! Menus and in-world windows. The atlas and waystones share one travel panel.

mod chart;
mod landscapes;
mod menus;
mod pack;
pub use menus::*;
pub use pack::*;

use super::session::Session;
use crate::render::gpu::Gpu;
use crate::render::ui::{CHART, Face, Ink, Rect, Ui, ink};
use fellspar_core::block::id;
use fellspar_core::player::Mode;
use fellspar_core::resonance::Pos;
use fellspar_core::worldgen::Dimension;
use glam::{Vec2, vec2};
use landscapes::landscape;

#[derive(Default)]
pub struct Atlas {
    chart: chart::Chart,
    selected: Option<Dimension>,
    scroll: f32,
}

impl Atlas {
    pub fn at(p: Vec2) -> Self {
        let mut a = Self::default();
        a.open(p);
        a
    }

    pub fn open(&mut self, p: Vec2) {
        self.chart.reset(p);
        self.selected = None;
        self.scroll = 0.0;
    }

    pub fn ready(&self) -> bool { self.chart.ready() }
}

#[derive(Clone, Copy)]
pub struct TravelLayout {
    left: Rect,
    right: Rect,
}

impl TravelLayout {
    pub fn new(size: Vec2) -> Self {
        let side = (size.y - 260.0).min(size.x - 628.0).clamp(570.0, 718.0).floor();
        let height = side + 182.0;
        let x = ((size.x - side - 596.0) * 0.5).round();
        let y = ((size.y - height) * 0.5).round().max(52.0);
        let left = Rect::new(x, y, side + 56.0, height);
        let right = Rect::new(x + left.w + 12.0, y, 528.0, height);
        Self { left, right }
    }

    pub fn map(self) -> Rect {
        let r = self.left;
        Rect::new(r.x + 28.0, r.y + 67.0, r.w - 56.0, r.w - 56.0)
    }

    pub fn choice(self, d: Dimension) -> Rect {
        let r = self.right;
        let step = ((r.h - 302.0) / 3.0).floor();
        let i = Dimension::ALL.iter().position(|&k| k == d).unwrap();
        Rect::new(r.x + 24.0, r.y + 74.0 + step * i as f32, r.w - 48.0, step - 10.0)
    }

    pub fn cross(self) -> Rect {
        let r = self.right;
        Rect::new(r.x + 24.0, r.y + r.h - 82.0, r.w - 48.0, 58.0)
    }

    pub fn stone(self, index: usize) -> Rect {
        let r = self.left;
        Rect::new(r.x + 26.0, r.y + 122.0 + index as f32 * 76.0, r.w - 64.0, 68.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    Stay,
    Close,
    Waystone(Pos),
    Mark(Option<(i32, i32)>),
    Cross(Dimension),
}

fn color(d: Dimension) -> Ink {
    match d {
        Dimension::Surface => Ink::rgb(0xB9E997),
        Dimension::Cinder => Ink::rgb(0xFFAB76),
        Dimension::Aether => Ink::rgb(0xCFBBFF),
    }
}

/// A player in Wander can leave from home or a waystone. Returning to the
/// Surface is always possible, even after dismantling the arrival stone.
fn can_leave(sim: &fellspar_core::sim::Sim, to: Dimension, at_stone: bool) -> bool {
    let p = &sim.player;
    to != sim.dimension() && (p.mode == Mode::Shape || at_stone || to == Dimension::Surface || p.pos.distance_squared(p.spawn) <= 8.0 * 8.0)
}

pub fn travel(ui: &mut Ui, gpu: &Gpu, s: &Session, a: &mut Atlas, at: Option<Pos>) -> Travel {
    let l = TravelLayout::new(ui.size);
    let r = l.right;
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::NIGHT.a(0.55));
    ui.panel(l.left);
    ui.panel(r);
    match at {
        Some(p) => {
            if let Some(q) = waystones(ui, gpu, s, l, p, a) {
                return Travel::Waystone(q);
            }
        }
        None => {
            let action = a.chart.draw(ui, gpu, l, s);
            if action != Travel::Stay { return action; }
        }
    }
    let left = r.x + 24.0;
    ui.text(gpu, Face::Display, 32.0, vec2(left, r.y + 19.0), ink::TYPE, "Dimensions");
    if ui.button(gpu, Rect::new(r.x + r.w - 65.0, r.y + 15.0, 41.0, 41.0), "X", true) {
        return Travel::Close;
    }
    let current = s.sim.dimension();
    for d in Dimension::ALL {
        let row = l.choice(d);
        let hot = ui.hover(row);
        if hot && ui.mouse.pressed {
            ui.captured = true;
            a.selected = (current != d).then_some(d);
        }
        let selected = a.selected == Some(d);
        let tint = color(d);
        if hot || selected { ui.rect(row.inset(-2.0), tint); }
        let back = if selected { ink::SLATE.mix(tint, 0.20) } else if hot { ink::RAISED } else { ink::NIGHT };
        ui.bevel(row, back, !hot || ui.mouse.down);
        let m = vec2(row.x + 101.0, row.mid().y);
        ui.rect(Rect::new(m.x - 82.0, m.y - 52.0, 164.0, 104.0), ink::LINE);
        landscape(ui, m, 5.0, d);
        let x = row.x + 202.0;
        let y = row.mid().y;
        let (tag, desc) = match d {
            Dimension::Surface => ("Sunlit valleys", "Forests and deep caves"),
            Dimension::Cinder => ("Basalt spires", "Lava and lost foundries"),
            Dimension::Aether => ("Floating islands", "Bridges above the clouds"),
        };
        let state = if d == current { "You are here" } else if s.sim.visited(d) { "Visited" } else { "Unexplored" };
        ui.text(gpu, Face::Bold, 26.0, vec2(x, y - 53.0), tint, d.name());
        ui.text(gpu, Face::Body, 19.0, vec2(x, y - 17.0), ink::PAPER, tag);
        ui.text(gpu, Face::Body, 19.0, vec2(x, y + 6.0), ink::PAPER, desc);
        ui.text(gpu, Face::Bold, 17.0, vec2(x, y + 36.0), if d == current { ink::TIDE } else { ink::FAINT }, state);
    }
    let riding = s.sim.fleet.current().is_some();
    let departure = l.cross();
    let y = departure.y - 136.0;
    ui.rect(Rect::new(left, y - 6.0, departure.w, 2.0), ink::WELL);
    let allowed = a.selected.is_some_and(|d| can_leave(&s.sim, d, at.is_some()));
    let (heading, details, hint) = match a.selected {
        _ if riding => ("Park before crossing", "Press V to leave your vehicle.", "It will wait in this dimension."),
        Some(_) if !allowed => ("Return home to travel", "Stand within 8 blocks of your spawn", "or use any waystone."),
        Some(to) if s.sim.visited(to) => ("Return to your last position", "You keep your inventory and gear.", "Time pauses in the world you leave."),
        Some(Dimension::Aether) => ("Follow the golden bridge", "An updraft catches you if you fall.", "Use M to return to the Surface."),
        Some(Dimension::Cinder) => ("Look for the forge", "Take food and watch for lava.", "Use M to return to the Surface."),
        _ if current != Dimension::Surface => ("Choose a destination", "You can return to the Surface", "from anywhere in this dimension."),
        _ if !can_leave(&s.sim, Dimension::Cinder, at.is_some()) => ("Travel from home or a waystone", "Return within 8 blocks of your spawn", "to set out for another dimension."),
        _ => ("Choose a destination", "You keep your inventory and gear.", "Time pauses in the world you leave."),
    };
    ui.text(gpu, Face::Bold, 22.0, vec2(left, y + 12.0), ink::RUST, heading);
    ui.text(gpu, Face::Body, 20.0, vec2(left, y + 49.0), ink::TYPE, details);
    ui.text(gpu, Face::Body, 20.0, vec2(left, y + 78.0), ink::TYPE, hint);
    let caption = a.selected.map_or_else(|| "Travel".into(), |to| format!("Travel to {}", to.name()));
    if ui.button(gpu, departure, &caption, allowed && !riding) && let Some(to) = a.selected {
        return Travel::Cross(to);
    }
    if ui.mouse.pressed && !ui.hover(l.left) && !ui.hover(r) && !ui.captured {
        return Travel::Close;
    }
    Travel::Stay
}

fn waystones(ui: &mut Ui, gpu: &Gpu, s: &Session, l: TravelLayout, at: Pos, a: &mut Atlas) -> Option<Pos> {
    let mut list = s.sim.waystones();
    let here = list.iter().find(|w| w.0 == at).map_or("Waystone", |w| w.1.as_str());
    let r = l.left;
    let x = r.x + 26.0;
    ui.icon(id::WAYSTONE, Rect::new(x, r.y + 18.0, 61.0, 65.0), 1.0);
    ui.text(gpu, Face::Display, 32.0, vec2(x + 76.0, r.y + 19.0), ink::TYPE, "Waystones");
    let clip = ui.push_clip(Rect::new(x + 76.0, r.y + 57.0, r.w - 126.0, 33.0));
    ui.text(gpu, Face::Body, 21.0, vec2(x + 76.0, r.y + 60.0), ink::RUST, &format!("{}  /  {here}", s.sim.dimension().name()));
    ui.pop_clip(clip);
    list.retain(|w| w.0 != at);
    let dist = |p: Pos| (p.0 as f64 - at.0 as f64).hypot(p.2 as f64 - at.2 as f64);
    list.sort_by(|(p, _), (q, _)| dist(*p).total_cmp(&dist(*q)));
    let area = Rect::new(x, r.y + 118.0, r.w - 52.0, r.h - 214.0);
    ui.bevel(area.inset(-5.0), ink::NIGHT, true);
    if list.is_empty() {
        let mid = area.mid();
        ui.icon(id::WAYSTONE, Rect::new(mid.x - 60.0, mid.y - 148.0, 120.0, 128.0), 1.0);
        ui.text_mid(gpu, Face::Bold, 26.0, mid + vec2(0.0, 16.0), ink::TIDE, "Your first waystone");
        ui.text_mid(gpu, Face::Body, 20.0, mid + vec2(0.0, 63.0), ink::PAPER, "Raise or touch another stone to link it.");
        ui.text_mid(gpu, Face::Body, 20.0, mid + vec2(0.0, 94.0), ink::MUTED, "You can already travel between dimensions.");
    }
    let content = list.len() as f32 * 76.0;
    let max = (content - area.h).max(0.0);
    if ui.hover(area) { a.scroll -= ui.mouse.wheel * 65.0; }
    a.scroll = a.scroll.clamp(0.0, max);
    let clip = ui.push_clip(area);
    let mut dest = None;
    for (i, (p, name)) in list.iter().enumerate() {
        let mut b = l.stone(i);
        b.y -= a.scroll;
        if b.y + b.h < area.y || b.y > area.y + area.h { continue; }
        let hot = ui.hover(b);
        ui.bevel(b, if hot { ink::RAISED } else { ink::SLATE }, hot && ui.mouse.down);
        let cut = ui.push_clip(Rect::new(b.x + 10.0, b.y, b.w - 195.0, b.h));
        ui.text(gpu, Face::Bold, 22.0, vec2(b.x + 18.0, b.y + 8.0), ink::PAPER, name);
        ui.text(gpu, Face::Body, 18.0, vec2(b.x + 18.0, b.y + 38.0), ink::MUTED, &format!("{}   {}   {}", p.0, p.1, p.2));
        ui.pop_clip(cut);
        ui.text_right(gpu, Face::Body, 20.0, vec2(b.x + b.w - 14.0, b.y + 23.0), ink::TIDE, &format!("{:.0} blocks", dist(*p)));
        if hot && ui.mouse.pressed { dest = Some(*p); }
    }
    ui.pop_clip(clip);
    if max > 0.0 {
        let h = (area.h * area.h / content).max(20.0);
        ui.rect(Rect::new(area.x + area.w - 8.0, area.y + (area.h - h) * a.scroll / max, 8.0, h), ink::TIDE);
    }
    ui.text_mid(gpu, Face::Body, 21.0, vec2(r.mid().x, r.y + r.h - 51.0), ink::NOTE, if list.is_empty() { "Esc  Close" } else { "Choose a stone to travel to it" });
    dest
}

pub fn arriving(ui: &mut Ui, gpu: &Gpu, s: &Session) {
    let d = s.sim.dimension();
    let m = (ui.size * 0.5).round();
    let tint = color(d);
    let dark = ink::NIGHT;
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), dark);
    // Stagger the lit flecks on the dim stone background.
    for j in -5i32..=5 {
        for i in -10i32..=10 {
            let hash = (i * 127 + j * 57 + i * j * 13).rem_euclid(43);
            let xy = m + vec2((i * 96 + hash) as f32, (j * 95 + hash * 2) as f32);
            let w = 3.0 + (hash % 3) as f32;
            ui.rect(Rect::new(xy.x, xy.y, w, w), tint.a(0.05 + hash as f32 * 0.003));
        }
    }
    let frame = Rect::new(m.x - 267.0, m.y - 281.0, 534.0, 342.0);
    ui.panel(frame);
    ui.bevel(frame.inset(6.0), ink::NIGHT, true);
    landscape(ui, frame.mid(), 16.0, d);
    let size = (24.0 * 1000.0 / ui.width(Face::Body, 24.0, &s.name).max(1.0)).clamp(16.0, 24.0);
    ui.text_mid(gpu, Face::Body, size, m + vec2(0.0, -326.0), ink::MUTED, &s.name);
    ui.text_mid(gpu, Face::Display, 44.0, m + vec2(0.0, 125.0), ink::PAPER, &format!("Entering {}", d.name()));
    let bar = Rect::new(m.x - 267.0, m.y + 179.0, 534.0, 24.0);
    ui.bevel(bar, ink::SLATE, true);
    let k = (s.stream.progress() / 0.90).clamp(0.0, 1.0);
    let w = ((bar.w - 10.0) * k).round();
    if w >= 1.0 {
        ui.rect(Rect::new(bar.x + 5.0, bar.y + 5.0, w, 14.0), tint);
        ui.rect(Rect::new(bar.x + 5.0, bar.y + 5.0, w, 3.0), tint.mix(ink::WHITE, 0.55));
    }
    let tip = match d {
        Dimension::Surface => "Press M near home to travel between dimensions.",
        Dimension::Cinder => "The bridge leads north to a lost foundry.",
        Dimension::Aether => "If you fall, an updraft will carry you home.",
    };
    ui.text_mid(gpu, Face::Body, 22.0, m + vec2(0.0, 260.0), tint, tip);
}

pub fn console(ui: &mut Ui, gpu: &Gpu, line: &str, time: f32) {
    let w = (ui.size.x - 48.0).min(1180.0);
    let r = Rect::new(24.0, ui.size.y - 94.0, w, 64.0);
    let desc = match line.trim_start_matches('/').split_whitespace().next().unwrap_or("") {
        "dimension" => "dimension   surface   /   cinderdeep   /   skyreach",
        "time" => "time   dawn   /   noon   /   dusk   /   night   /   0 to 24",
        "give" => "give   item   [count]      Example   give iron_pick",
        "sky" => "sky   clear   /   rain   /   storm",
        "go" => "go   x   y   z",
        "call" => "call   creature   [count]",
        "mode" => "mode   shape   /   wander",
        "home" => "home   Return to your spawn point",
        "seed" => "seed   Show the current world seed",
        _ => "time    give    go    mode    sky    call    home    seed    dimension",
    };
    let top = Rect::new(r.x, r.y - 50.0, w, 46.0);
    ui.rect(top, ink::NIGHT.a(0.92));
    ui.text(gpu, Face::Body, 21.0, vec2(top.x + 18.0, top.y + 12.0), ink::PAPER, desc);
    ui.text_right(gpu, Face::Bold, 18.0, vec2(top.x + w - 18.0, top.y + 14.0), ink::FAINT, "Up / Down  History");
    ui.bevel(r, ink::NIGHT, true);
    ui.text(gpu, Face::Bold, 26.0, vec2(r.x + 14.0, r.y + 18.0), ink::TIDE, "/");
    let field = Rect::new(r.x + 36.0, r.y + 8.0, r.w - 57.0, r.h - 16.0);
    let clip = ui.push_clip(field);
    let width = ui.width(Face::Body, 26.0, line);
    let x = field.x - (width + 8.0 - field.w).max(0.0);
    ui.text(gpu, Face::Body, 26.0, vec2(x, r.y + 18.0), ink::PAPER, line);
    if time.fract() < 0.60 {
        ui.rect(Rect::new(x + width + 1.0, r.y + 18.0, 3.0, 28.0), ink::TIDE);
    }
    ui.pop_clip(clip);
}
