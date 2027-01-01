//! Satchel, crafting, Shape catalogue and workstation screens.

mod book;
mod crafting;
mod drag;
mod fleet;
mod layout;
mod machines;
mod widgets;

pub use layout::BagLayout;
pub use machines::machine;

use crate::play::session::Session;
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Ink, Rect, Ui, ink};
use drag::{Drag, Slot};
use fellspar_core::block::id;
use fellspar_core::inventory::{BELT, Inventory, PACK};
use fellspar_core::item::{self, ItemId, Stack, Use, it, item};
use fellspar_core::player::{Mode, Player};
use fellspar_core::recipe::{self, Group, RECIPES, Recipe, Station};
use fellspar_core::resonance::Pos;
use fellspar_core::sim::{KILN_FUEL, KILN_IN};
use fellspar_core::vehicle::VehicleKind;
use glam::{Vec2, vec2};
use layout::PAD;
use widgets::*;

/// Temporary window state only. The belt, satchel and equipment live on Player.
struct BookPage {
    pick: usize,
    group: usize,
    scroll: f32,
    search: String,
    affordable: bool,
}

#[derive(Default)]
pub struct Bag {
    pub held: Stack,
    /// Zero shows all recipes, then Group::ALL in order.
    pub group: usize,
    pub pick: Option<usize>,
    pub scroll: f32,
    pub search: String,
    pub search_focused: bool,
    pub affordable: bool,
    history: Vec<BookPage>,
    recipes: crafting::RecipeList,
    catalogue: book::CatalogueList,
    shape_group: usize,
    vehicle: Option<VehicleKind>,
    preview: Option<ItemId>,
    /// Only newly spawned catalogue stacks can be replaced freely.
    catalogue_stack: bool,
    grab: f32,
    drag: Option<Drag>,
}

impl Bag {
    pub fn clear_search(&mut self) {
        // Also called when closing the bag, losing focus or dying.
        self.drag = None;
        self.history.clear();
        self.search.clear();
        self.search_focused = false;
        self.vehicle = None;
        self.scroll = 0.0;
    }

    /// Keep type-to-search, including spaces between words. Clicking the
    /// field first lets E start a query instead of closing the window.
    pub fn edit_search(&mut self, typed: &str, backspace: bool) {
        if typed.is_empty() && !backspace {
            return;
        }
        self.history.clear();
        if backspace {
            self.search.pop();
        }
        let text = if self.search.is_empty() { typed.trim_start() } else { typed };
        self.search.extend(text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(32usize.saturating_sub(self.search.len())));
        self.search_focused = true;
        self.scroll = 0.0;
        self.pick = None;
    }
}

pub enum BagEvent {
    None,
    Tap,
    Crafted,
    Close,
    Vehicle(VehicleKind),
}

fn backdrop(ui: &mut Ui) {
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::NIGHT.a(0.50));
}

/// Draw the pointer stack after every other slot.
fn finish(ui: &mut Ui, gpu: &Gpu, l: BagLayout, bag: &Bag) -> BagEvent {
    let cursor = bag.cursor();
    if !cursor.is_empty() {
        let side = l.step - 4.0;
        // Keep the preview and its count visible underneath the pointer.
        let offset = if bag.drag.is_some() { vec2(0.1, -1.0) } else { Vec2::splat(-0.5) };
        let pos = (ui.mouse.at + offset * side).clamp(Vec2::ZERO, ui.size - Vec2::splat(side));
        ui.stack(gpu, &cursor, Rect::new(pos.x, pos.y, side, side));
    }
    if ui.captured && (ui.mouse.pressed || ui.mouse.alt_pressed) { BagEvent::Tap } else { BagEvent::None }
}

/// Preview destinations and ingredients before picking an item up.
fn pointed_stack(ui: &Ui, l: BagLayout, pack: &Inventory) -> Stack {
    if ui.captured { return Stack::EMPTY; }
    pack.slots.iter().enumerate().find(|&(i, s)| !s.is_empty() && ui.hover(l.slot(i)))
        .map_or(Stack::EMPTY, |(_, &s)| s)
}

/// Return the quick-move source and the visible storage count (excluding the belt).
fn grid(
    ui: &mut Ui, gpu: &Gpu, l: BagLayout, inv: &mut Inventory, bag: &mut Bag,
    lit: impl Fn(usize, Stack) -> bool, slot: impl Fn(usize) -> Slot,
) -> (Option<usize>, usize) {
    let mut sent = None;
    let mut used = 0;
    for i in 0..inv.slots.len() {
        let target = slot(i);
        let r = target.rect(l);
        let preview = bag.preview_slot(target, inv.slots[i]);
        let stack = preview.unwrap_or(inv.slots[i]);
        if !stack.is_empty() && !matches!(target, Slot::Pack(i) if i < BELT) {
            used += 1;
        }
        let hot = ui.slot(gpu, r, &stack, lit(i, stack) || preview.is_some());
        if preview.is_some() {
            outline(ui, r.inset(2.0), ink::TIDE);
        }
        if !hot {
            continue;
        }
        if ui.mouse.pressed || ui.mouse.alt_pressed {
            ui.captured = true;
            if ui.mouse.shift && ui.mouse.pressed {
                sent = Some(i);
            } else if ui.mouse.pressed {
                inv.click(i, &mut bag.held);
            } else {
                inv.click_alt(i, &mut bag.held);
            }
        } else if bag.held.is_empty() && !stack.is_empty() {
            let mut lines = describe(stack);
            if stack.def().stack > 1 {
                lines.push((format!("Stack   {} / {}", stack.n, stack.def().stack), ink::MUTED));
            }
            if matches!(target, Slot::Pack(_)) && !bag.search_focused {
                lines.push(("1-9 or 0 to swap with belt".into(), ink::TIDE));
            }
            ui.tip(lines);
        }
    }
    (sent, used)
}

fn belongings(ui: &mut Ui, gpu: &Gpu, l: BagLayout, p: &mut Player, bag: &mut Bag, linked: &[ItemId]) -> Option<usize> {
    let pack = &mut p.pack;
    let first = l.slot(BELT);
    let y = first.y - 30.0;
    let right = l.panel.x + l.panel.w - PAD;
    sprite(ui, vec2(first.x + 18.0, y), &SATCHEL, 3.0);
    ui.text(gpu, Face::Display, 28.0, vec2(first.x + 46.0, y - 14.0), ink::TYPE, "Satchel");
    let tidy = Rect::new(right - 106.0, y - 20.0, 106.0, 40.0);
    if ui.button(gpu, tidy, "Tidy", true) {
        pack.tidy();
    }
    if ui.hover(tidy) && !ui.captured {
        ui.tip(vec![("Sort satchel and merge stacks".into(), ink::PAPER), ("Belt stays in order".into(), ink::MUTED)]);
    }
    let lit = |i, stack: Stack| i == p.held || (!stack.is_empty() && linked.contains(&stack.id));
    let (sent, used) = grid(ui, gpu, l, pack, bag, lit, Slot::Pack);
    let tint = if used == PACK { ink::RUST } else { ink::NOTE };
    ui.text_right(gpu, Face::Bold, 19.0, vec2(right - 124.0, y - 9.5), tint, &format!("{used} / {PACK}"));
    for i in 0..BELT {
        let r = l.slot(i);
        let mid = vec2(r.mid().x, r.y - 16.0);
        let color = if i == p.held {
            ui.rect(Rect::new(mid.x - 13.0, mid.y - 11.0, 26.0, 22.0), ink::RUST);
            ink::PAPER
        } else { ink::NOTE };
        ui.text_mid(gpu, Face::Bold, 19.0, mid, color, &((i + 1) % BELT).to_string());
    }
    if bag.held.is_empty() {
        footer(ui, gpu, l.panel, &[("Left", "Move"), ("Right", "Take half"), ("Shift + left", "Quick move")]);
    } else if bag.held.n > 1 {
        footer(ui, gpu, l.panel, &[("Left", "Place"), ("Drag", "Split"), ("Right drag", "One each"), ("Esc", "Stow")]);
    } else {
        footer(ui, gpu, l.panel, &[("Left", "Place or swap"), ("Right", "Place one"), ("Esc", "Put away")]);
    }
    sent
}

fn equip_or_move(p: &mut Player, i: usize) {
    let st = p.pack.slots[i];
    if st.is_empty() {
        return;
    }
    if let Use::Wear { slot, .. } = st.def().does {
        std::mem::swap(&mut p.gear[slot as usize], &mut p.pack.slots[i]);
    } else {
        p.pack.shuffle(i);
    }
}

fn equipment(ui: &mut Ui, gpu: &Gpu, l: BagLayout, s: &mut Session, bag: &mut Bag, guide: Option<&crafting::Guide>) {
    let p = &mut s.sim.player;
    let first = l.gear(0);
    rule(ui, l.panel, first.y - 14.0);
    let candidate = if bag.held.is_empty() { pointed_stack(ui, l, &p.pack) } else { bag.held };
    for (i, (name, ghost)) in [("Hood", it::COPPER_HOOD), ("Coat", it::COPPER_COAT), ("Boots", it::COPPER_BOOTS)].into_iter().enumerate() {
        let r = l.gear(i);
        let slot = &mut p.gear[i];
        let matches = !candidate.is_empty() && matches!(candidate.def().does, Use::Wear { slot, .. } if slot as usize == i);
        let fits = bag.held.is_empty() || matches;
        let hot = ui.slot(gpu, r, slot, matches);
        if slot.is_empty() {
            ui.icon(ghost, r.inset(10.0), 0.34);
        }
        ui.text_mid(gpu, Face::Body, 18.0, vec2(r.mid().x, r.y + r.h + 12.0), ink::NOTE, name);
        if !hot {
            continue;
        }
        if ui.mouse.pressed || ui.mouse.alt_pressed {
            ui.captured = true;
            if ui.mouse.pressed && ui.mouse.shift && !slot.is_empty() {
                if p.pack.add(*slot) == 0 {
                    *slot = Stack::EMPTY;
                }
            } else if fits {
                std::mem::swap(slot, &mut bag.held);
            }
        } else if bag.held.is_empty() {
            if slot.is_empty() {
                ui.tip(vec![(format!("Equip {name}"), ink::PAPER), ("Shift-click gear in your pack".into(), ink::MUTED)]);
            } else {
                let mut lines = describe(*slot);
                lines.push(("Shift-click to put away".into(), ink::MUTED));
                ui.tip(lines);
            }
        } else if !fits {
            outline(ui, r, ink::RUST);
        }
    }
    let x = first.x + 3.0 * l.step + 22.0;
    let right = l.panel.x + l.panel.w - PAD;
    if let Some(guide) = guide {
        guide.draw(ui, gpu, Rect::new(x, first.y, right - x, first.h + 20.0));
        return;
    }
    let day = s.sim.days.floor() as i64 + 1;
    let guard = format!("Guard  {:.0}%", p.guard() * 100.0);
    let pos = format!("Position  {:.0}, {:.0}, {:.0}", p.pos.x, p.pos.y, p.pos.z);
    let y = first.mid().y - 14.0;
    sprite(ui, vec2(x + 12.0, y), &SHIELD, 2.0);
    ui.text(gpu, Face::Bold, 21.0, vec2(x + 33.0, y - 10.5), ink::TYPE, &guard);
    if !ui.captured && ui.hover(Rect::new(x, y - 14.0, 154.0, 28.0)) {
        ui.tip(vec![("Guard".into(), ink::WHITE), ("Damage blocked by your armour".into(), ink::MUTED)]);
    }
    ui.text_right(gpu, Face::Body, 20.0, vec2(right, y - 10.0), ink::NOTE, &format!("Day {day}"));
    label(ui, gpu, Rect::new(x, y + 20.0, right - x, 24.0), 19.0, ink::NOTE, &pos);
}

pub fn satchel(ui: &mut Ui, gpu: &Gpu, s: &mut Session, bag: &mut Bag) -> BagEvent {
    let l = BagLayout::new(ui.size);
    let shape = s.sim.player.mode == Mode::Shape;
    backdrop(ui);
    ui.panel(l.book);
    ui.panel(l.panel);
    bag.drag_slots(ui, l, &mut s.sim.player.pack, None);
    if close(ui, gpu, l) {
        return BagEvent::Close;
    }
    book::controls(ui, gpu, l, bag, shape);
    let vehicles = shape && fleet::open(ui, gpu, l, bag);
    let (made, guide) = if vehicles {
        if let Some(kind) = fleet::catalogue(ui, gpu, l, bag, &s.sim.fleet) {
            return BagEvent::Vehicle(kind);
        }
        (false, None)
    } else if shape {
        book::catalogue(ui, gpu, l, s, bag);
        (false, None)
    } else {
        crafting::workshop(ui, gpu, l, s, bag)
    };
    if vehicles {
        footer(ui, gpu, l.book, &[("Left", "Preview in world"), ("Esc", "Close")]);
    } else if shape {
        footer(ui, gpu, l.book, &[("Left", "Stack"), ("Right", "One"), ("Shift + left", "Store")]);
    } else {
        footer(ui, gpu, l.book, &[("Right", "Make"), ("Shift + left", "Up to 5 batches")]);
    }
    let before = bag.held;
    equipment(ui, gpu, l, s, bag, guide.as_ref());
    let linked = guide.as_ref().map(|g| g.need.any.as_slice()).unwrap_or_default();
    if let Some(i) = belongings(ui, gpu, l, &mut s.sim.player, bag, linked) {
        equip_or_move(&mut s.sim.player, i);
    }
    if bag.held != before {
        bag.catalogue_stack = false;
    }
    // The gutter between windows is safe even with a carried stack.
    let bounds = Rect { w: l.panel.x + l.panel.w - l.book.x, ..l.book };
    if !ui.hover(bounds) && ui.mouse.pressed && !ui.captured {
        if bag.held.is_empty() {
            return BagEvent::Close;
        }
        s.sim.toss(std::mem::take(&mut bag.held));
        ui.captured = true;
    }
    let event = finish(ui, gpu, l, bag);
    if made { BagEvent::Crafted } else { event }
}

#[cfg(test)]
mod tests;
