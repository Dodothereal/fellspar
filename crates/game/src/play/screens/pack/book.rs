//! Shared recipe book and Shape catalogue controls.

use super::*;
use fellspar_core::block::{Shape, reg};
use layout::{BOOK_COLS, BOOK_ROWS};

const SCROLL: u64 = 0x424F_4F4B;
const RECIPES_TABS: [(&str, ItemId); BOOK_COLS] = [
    ("All", 0), ("Tools", it::COPPER_PICK), ("Gear", it::HIDE_COAT), ("Build", id::OCHRE_BRICK),
    ("Home", id::LANTERN_WARM), ("Mech", 0), ("Food", it::BARLEY_LOAF),
];
const SHAPE_TABS: [(&str, ItemId); BOOK_COLS] = [
    ("All", 0), ("Blocks", id::SUN_SWARD), ("Plants", id::SUNBELL), ("Build", id::COFFER),
    ("Gear", it::COPPER_PICK), ("Food", it::BARLEY_LOAF), ("Items", it::SUNMETAL_BAR),
];
const COG: [&str; 12] = [
    "    ####    ",
    " ## #wh# ## ",
    " #hh#hh#hc# ",
    "  #whhhhca# ",
    "###hh##hca##",
    "#whh#  #hca#",
    "#hhc#  #cca#",
    "##acc##cc###",
    "  #acccca#  ",
    " #ca#aa#ac# ",
    " ## #aa# ## ",
    "    ####    ",
];

fn category(i: ItemId) -> usize {
    match item(i).does {
        Use::Place(b) => match reg().def(b).shape {
            Shape::Cross | Shape::Pad | Shape::Leaves => 2,
            Shape::Slab | Shape::Stair | Shape::Fence | Shape::Model(_) => 3,
            _ => 1,
        },
        Use::Seed(_) => 2,
        Use::Wear { .. } | Use::Tool { .. } | Use::Bow | Use::Pail(_) => 4,
        Use::Food { .. } => 5,
        Use::Material => 6,
    }
}

fn search(ui: &mut Ui, gpu: &Gpu, r: Rect, bag: &mut Bag, shape: bool) {
    if ui.mouse.pressed {
        bag.search_focused = !ui.captured && ui.hover(r);
        ui.captured |= bag.search_focused;
    }
    let lit = bag.search_focused || (!ui.captured && ui.hover(r));
    let color = if lit { ink::RUST } else { ink::NOTE };
    ui.bevel(r, if lit { ink::PAPER } else { ink::BASE.mix(ink::PAPER, 0.6) }, true);
    if lit {
        outline(ui, r, color);
    }
    // Magnifier and handle.
    for d in [0.0, 12.0] {
        ui.rect(Rect::new(r.x + 14.0, r.y + 11.0 + d, 9.0, 3.0), color);
        ui.rect(Rect::new(r.x + 11.0 + d, r.y + 14.0, 3.0, 9.0), color);
    }
    for d in [0.0, 3.0, 6.0] {
        ui.rect(Rect::new(r.x + 22.0 + d, r.y + 22.0 + d, 4.0, 4.0), color);
    }
    let field = Rect::new(r.x + 40.0, r.y + 4.0, r.w - 80.0, r.h - 8.0);
    if bag.search.is_empty() && !bag.search_focused {
        label(ui, gpu, field, 20.0, ink::NOTE, if shape { "Search items or vehicles" } else { "Search recipes" });
    } else {
        let w = ui.width(Face::Body, 19.0, &bag.search);
        let x = field.x + (field.w - w - 5.0).min(0.0);
        let clip = ui.push_clip(field);
        ui.text(gpu, Face::Body, 19.0, vec2(x, field.mid().y - 9.5), ink::TYPE, &bag.search);
        if bag.search_focused && (ui.time * 2.0).fract() < 0.5 {
            ui.rect(Rect::new(x + w + 2.0, r.y + 10.0, 2.0, r.h - 20.0), ink::RUST);
        }
        ui.pop_clip(clip);
    }
    if !bag.search.is_empty() {
        let clear = Rect::new(r.x + r.w - 38.0, r.y + 4.0, 34.0, 34.0);
        let hot = ui.hover(clear);
        if hot && !ui.captured {
            ui.rect(clear.inset(3.0), ink::BASE);
        }
        ui.text_mid(gpu, Face::Bold, 19.0, clear.mid(), if hot { ink::RUST } else { ink::NOTE }, "X");
        if hot && bag.search_focused && ui.mouse.pressed {
            bag.clear_search();
        }
    }
}

pub(super) fn controls(ui: &mut Ui, gpu: &Gpu, l: BagLayout, bag: &mut Bag, shape: bool) {
    let r = l.book;
    sprite(ui, vec2(r.x + PAD + 18.0, r.y + 34.0), &BOOK, 3.0);
    heading(ui, gpu, r, if shape { "Catalogue" } else { "Recipe book" });
    search(ui, gpu, l.search(shape), bag, shape);
    if !shape {
        let b = l.affordable();
        let hot = ui.hover(b) && !ui.captured;
        let square = Rect::new(b.x + 12.0, b.y + 7.0, 28.0, 28.0);
        ui.bevel(square, if hot || bag.affordable { ink::PAPER } else { ink::BASE.mix(ink::PAPER, 0.6) }, true);
        if bag.affordable {
            check(ui, square.mid(), false);
        }
        let color = if hot || bag.affordable { ink::RUST } else { ink::TYPE };
        ui.text_mid(gpu, Face::Bold, 20.0, vec2(b.x + 99.0, b.mid().y), color, "Craftable");
        if hot {
            let hint = if bag.affordable { "Show all recipes" } else { "Only show what you can make here" };
            ui.tip(vec![(hint.into(), ink::PAPER)]);
            if ui.mouse.pressed {
                bag.affordable = !bag.affordable;
                bag.history.clear();
                bag.scroll = 0.0;
                bag.pick = None;
                ui.captured = true;
            }
        }
    }
    let tabs = if shape { SHAPE_TABS } else { RECIPES_TABS };
    let current = if !bag.search.trim().is_empty() { 0 } else if shape { bag.shape_group } else { bag.group };
    // One row of page tabs. Only the open page has a solid paper face.
    let first = l.category(0);
    rule(ui, r, first.y + first.h);
    for (i, (text, icon)) in tabs.into_iter().enumerate() {
        let b = if shape || i == 0 { l.category(i) } else { l.tab(Group::ALL[i - 1]) };
        let on = i == current && !(shape && bag.vehicle.is_some());
        let hot = ui.hover(b) && !ui.captured;
        if on || hot {
            let paper = if on { ink::PAPER } else { ink::BASE.mix(ink::PAPER, 0.5) };
            ui.rect(Rect { x: b.x + 4.0, w: b.w - 8.0, ..b }, paper);
            ui.rect(Rect { y: b.y + 4.0, h: b.h - 4.0, ..b }, paper);
            ui.rect(Rect { y: b.y + b.h - 2.0, h: 5.0, ..b }, if on { ink::RUST } else { ink::NOTE });
        } else if i > 0 && current + 1 != i {
            ui.rect(Rect::new(b.x - 3.0, b.y + 7.0, 2.0, b.h - 14.0), ink::WELL.mix(ink::BASE, 0.45));
        }
        let tint = if on || hot { ink::RUST } else { ink::TYPE };
        if i == 0 {
            for j in 0..4 {
                ui.rect(Rect::new(b.mid().x - 12.0 + (j % 2) as f32 * 14.0, b.y + 9.0 + (j / 2) as f32 * 14.0, 10.0, 10.0), tint);
            }
        } else if icon == 0 {
            sprite(ui, vec2(b.mid().x, b.y + 21.0), &COG, 3.0);
        } else {
            ui.icon(icon, Rect::new(b.mid().x - 18.0, b.y + 2.0, 36.0, 36.0), 1.0);
        }
        let size = fitted(ui, Face::Bold, 18.0, b.w - 6.0, text);
        ui.text_mid(gpu, Face::Bold, size, vec2(b.mid().x, b.y + 48.0), tint, text);
        if hot {
            let full = if !shape && i > 0 { Group::ALL[i - 1].name() } else { text };
            if !bag.search.is_empty() {
                ui.tip(vec![(full.into(), ink::WHITE), ("Clears your search".into(), ink::MUTED)]);
            } else if full != text {
                ui.tip(vec![(full.into(), ink::WHITE)]);
            }
            if ui.mouse.pressed {
                bag.clear_search();
                bag.pick = None;
                if shape {
                    bag.shape_group = i;
                    bag.preview = None;
                } else {
                    bag.group = i;
                }
                ui.captured = true;
            }
        }
    }
}

pub(super) fn count(ui: &mut Ui, gpu: &Gpu, l: BagLayout, text: &str) {
    let r = l.book;
    let size = fitted(ui, Face::Bold, 19.0, r.w - 324.0, text);
    ui.text_right(gpu, Face::Bold, size, vec2(r.x + r.w - PAD, r.y + 34.0 - size * 0.5), ink::NOTE, text);
}

pub(super) fn empty(ui: &mut Ui, gpu: &Gpu, l: BagLayout, bag: &mut Bag, filtered: bool) {
    let mid = l.area().mid();
    sprite(ui, mid - vec2(0.0, 92.0), &BOOK, 4.0);
    ui.text_mid(gpu, Face::Bold, 24.0, mid - vec2(0.0, 38.0), ink::TYPE, "No matches");
    if ui.button(gpu, Rect::new(mid.x - 104.0, mid.y, 208.0, 42.0), "Reset filters", true) {
        bag.clear_search();
        bag.group = 0;
        bag.shape_group = 0;
        bag.affordable = false;
        bag.pick = None;
    }
    let hint = if filtered { "Try turning off Craftable" } else { "Try another search or category" };
    ui.text_mid(gpu, Face::Body, 20.0, vec2(l.panel.mid().x, l.details().mid().y), ink::NOTE, hint);
}

pub(super) fn scroll(ui: &mut Ui, l: BagLayout, count: usize, bag: &mut Bag) -> f32 {
    let area = l.area();
    let rows = count.div_ceil(BOOK_COLS);
    let most = rows.saturating_sub(BOOK_ROWS) as f32 * l.step;
    let rail = Rect::new(area.x + area.w + 6.0, area.y, 14.0, area.h);
    if most == 0.0 {
        if ui.active == Some(SCROLL) {
            ui.active = None;
        }
        bag.scroll = 0.0;
        return 0.0;
    }
    ui.rect(rail, ink::WELL.mix(ink::BASE, 0.45));
    let tall = (area.h * BOOK_ROWS as f32 / rows as f32).round().max(28.0);
    let travel = area.h - tall;
    let hot = ui.hover(rail.inset(-3.0)) && !ui.captured;
    if !ui.captured && (ui.hover(area) || hot) {
        bag.scroll -= ui.mouse.wheel * l.step;
    }
    bag.scroll = bag.scroll.clamp(0.0, most);
    if hot && ui.mouse.pressed {
        let offset = ui.mouse.at.y - rail.y - bag.scroll * travel / most;
        bag.grab = if (0.0..tall).contains(&offset) { offset } else { tall * 0.5 };
        ui.active = Some(SCROLL);
        ui.captured = true;
    }
    let dragging = ui.active == Some(SCROLL);
    if dragging {
        bag.scroll = ((ui.mouse.at.y - rail.y - bag.grab) * most / travel).clamp(0.0, most);
    }
    let y = rail.y + (travel * bag.scroll / most).round();
    let thumb = Rect { y, h: tall, ..rail };
    ui.bevel(thumb, if hot || dragging { ink::RUST } else { ink::RAISED }, false);
    for dy in [-5.0, 0.0, 5.0] {
        ui.rect(Rect::new(thumb.x + 3.0, thumb.mid().y + dy - 1.0, thumb.w - 6.0, 2.0), ink::PAPER);
    }
    bag.scroll.round()
}

pub(super) fn visible(l: BagLayout, i: usize, off: f32) -> Option<Rect> {
    let r = l.recipe(i);
    let y = r.y - off;
    let area = l.area();
    (y + r.h > area.y && y < area.y + area.h).then_some(Rect { y, ..r })
}

fn details(ui: &mut Ui, gpu: &Gpu, l: BagLayout, id: ItemId, pack: &mut Inventory, bag: &mut Bag) {
    let d = item(id);
    let at = l.ingredient(0);
    let side = l.details().h;
    let well = Rect { w: side, h: side, ..at };
    ui.well(well, false, false);
    ui.icon(id, well.inset(18.0), 1.0);
    let x = well.x + side + 24.0;
    let w = l.panel.x + l.panel.w - PAD - x;
    let size = fitted(ui, Face::Bold, 26.0, w, &d.name);
    ui.text(gpu, Face::Bold, size, vec2(x, well.y + 3.0), ink::TYPE, &d.name);
    let stats = format!("Stack size {}    Carrying {}", d.stack, pack.count(id));
    label(ui, gpu, Rect::new(x, well.y + 36.0, w, 24.0), 20.0, ink::RUST, &stats);
    let mut lines = describe(Stack::new(id, 1));
    if let Use::Place(b) = d.does {
        let block = reg().def(b);
        if block.needs_floor {
            lines.push(("Place on solid ground".into(), ink::MUTED));
        } else if block.faces_player {
            lines.push(("Faces you when placed".into(), ink::MUTED));
        }
    }
    if lines.len() == 1 {
        let kind = match d.does {
            Use::Place(_) => "Place in the world",
            Use::Pail(_) => "Carry a liquid",
            _ => "Material",
        };
        lines.push((kind.into(), ink::MUTED));
    }
    for (i, (text, _)) in lines.iter().skip(1).take(3).enumerate() {
        label(ui, gpu, Rect::new(x, well.y + 66.0 + i as f32 * 24.0, w, 24.0), 19.0, ink::NOTE, text);
    }
    let add = Rect::new(x, well.y + well.h - 42.0, (w - 8.0) * 0.5, 42.0);
    let discard = Rect { x: x + add.w + 8.0, ..add };
    let fits = pack.slots.iter().any(|s| s.is_empty() || (s.id == id && s.n < d.stack));
    if ui.button(gpu, add, "Add to pack", fits) {
        pack.add(Stack::new(id, d.stack));
    }
    if ui.hover(add) && !ui.captured {
        let n = d.stack - pack.clone().add(Stack::new(id, d.stack));
        let message = if n > 0 { format!("Add {n} x {}", d.name) } else { "Satchel full".into() };
        ui.tip(vec![(message, ink::PAPER)]);
    }
    if ui.hover(discard) && !bag.held.is_empty() && !ui.captured {
        ui.tip(vec![(format!("Discard {} x {}", bag.held.n, bag.held.def().name), ink::AMBER)]);
    }
    if ui.button(gpu, discard, "Discard held", !bag.held.is_empty()) {
        bag.held = Stack::EMPTY;
    }
}

fn take_from_catalogue(bag: &mut Bag, pack: &mut Inventory, stack: Stack) -> bool {
    if !bag.held.is_empty() && !bag.catalogue_stack {
        let mut stored = pack.clone();
        if stored.add(bag.held) > 0 {
            return false;
        }
        *pack = stored;
    }
    bag.held = stack;
    bag.catalogue_stack = true;
    true
}

#[derive(Default)]
pub(super) struct CatalogueList {
    key: Option<(usize, String)>,
    entries: Vec<ItemId>,
}

impl CatalogueList {
    pub(super) fn has_items(&mut self, query: &str, group: usize) -> bool {
        self.update(query, group);
        !self.entries.is_empty()
    }

    fn update(&mut self, query: &str, group: usize) {
        if self.key.as_ref().is_some_and(|(g, q)| *g == group && q.eq_ignore_ascii_case(query)) { return; }
        let q = query.to_ascii_lowercase();
        self.entries.clear();
        self.entries.extend(item::catalogue().into_iter().filter(|&id| {
            if q.is_empty() { group == 0 || group == category(id) }
            else { item(id).name.to_ascii_lowercase().contains(&q) }
        }));
        self.key = Some((group, q));
    }
}

pub(super) fn catalogue(ui: &mut Ui, gpu: &Gpu, l: BagLayout, s: &mut Session, bag: &mut Bag) {
    let pack = &mut s.sim.player.pack;
    ui.icon(id::OCHRE_BRICK, Rect::new(l.panel.x + PAD, l.panel.y + 16.0, 36.0, 36.0), 1.0);
    heading(ui, gpu, l.panel, "Shape");
    let mut listing = std::mem::take(&mut bag.catalogue);
    listing.update(bag.search.trim(), bag.shape_group);
    let list = &listing.entries;
    let noun = if list.len() == 1 { "item" } else { "items" };
    ui.text_right(gpu, Face::Bold, 19.0, vec2(l.close().x - 18.0, l.panel.y + 24.0), ink::NOTE, &format!("{} {noun}", list.len()));
    let off = scroll(ui, l, list.len(), bag);
    let clip = ui.push_clip(l.area());
    let mut preview = bag.preview.filter(|id| list.contains(id)).or_else(|| list.first().copied());
    for (index, &id) in list.iter().enumerate() {
        let Some(r) = visible(l, index, off) else { continue };
        let hot = ui.hover(r) && !ui.captured;
        ui.well(r, hot, !ui.hover(l.area()) && preview == Some(id));
        ui.icon(id, r.inset(r.w * 0.09), 1.0);
        if hot {
            preview = Some(id);
            if bag.held.is_empty() {
                ui.tip(describe(Stack::new(id, 1)));
            } else if !bag.catalogue_stack && !ui.mouse.shift && pack.clone().add(bag.held) > 0 {
                ui.tip(vec![("Put the held item away first".into(), ink::AMBER)]);
            }
            if ui.mouse.pressed || ui.mouse.alt_pressed {
                let stack = Stack::new(id, if ui.mouse.alt_pressed { 1 } else { item(id).stack });
                if ui.mouse.shift {
                    pack.add(stack);
                } else if !take_from_catalogue(bag, pack, stack) {
                    ui.tip(vec![("Put the held item away first".into(), ink::AMBER)]);
                }
                bag.preview = Some(id);
                ui.captured = true;
            }
        }
    }
    ui.pop_clip(clip);
    bag.catalogue = listing;
    if let Some(id) = preview {
        details(ui, gpu, l, id, pack, bag);
    } else {
        empty(ui, gpu, l, bag, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_cache_matches_original_filters_in_order() {
        let mut listing = CatalogueList::default();
        for group in 0..7 {
            for query in ["", "ember", "EMBER", "poppy", "stone", "zzzz"] {
                let q = query.to_ascii_lowercase();
                let before: Vec<_> = item::catalogue().into_iter().filter(|&id| {
                    if q.is_empty() { group == 0 || group == category(id) }
                    else { item(id).name.to_ascii_lowercase().contains(&q) }
                }).collect();
                for _ in 0..2 {
                    listing.update(query, group);
                    assert_eq!(listing.entries, before);
                }
            }
        }
    }

    #[test]
    fn changing_catalogue_selection_protects_inventory_items() {
        let worn = Stack { wear: 42, ..Stack::new(it::COPPER_PICK, 1) };
        let mut bag = Bag { held: worn, ..Default::default() };
        let mut pack = Inventory::default();
        pack.slots.fill(Stack::new(it::COAL, 99));
        let stone = Stack::new(id::FELLSTONE, 99);
        assert!(!take_from_catalogue(&mut bag, &mut pack, stone));
        assert_eq!(bag.held, worn);
        pack.slots[2] = Stack::EMPTY;
        assert!(take_from_catalogue(&mut bag, &mut pack, stone));
        assert_eq!(pack.slots[2], worn);
        let new = Stack::new(it::HIDE, 1);
        assert!(take_from_catalogue(&mut bag, &mut pack, new));
        assert_eq!(bag.held, new);
        assert_eq!(pack.count(stone.id), 0);
    }
}
