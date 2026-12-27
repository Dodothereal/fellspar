//! Storage and smelting share the same pack and belt controls.

use super::*;
use fellspar_core::sim::{KILN_FUEL, KILN_IN, KILN_OUT, Machine};

const FLAME: [&str; 12] = [
    "      #     ",
    "     #r#    ",
    "   # #rc#   ",
    "  #r#rrc#   ",
    "  #rrcccr#  ",
    " #rccchcr#  ",
    " #rcchhhcr# ",
    " #rchhwhcr# ",
    " #rchwwhcr# ",
    "  #rchhcr#  ",
    "   #rrrr#   ",
    "    ####    ",
];

fn accepts(k: usize, held: Stack) -> bool {
    held.is_empty() || match k {
        KILN_IN => recipe::smelt(held.id).is_some(),
        KILN_FUEL => recipe::fuel(held.id).is_some(),
        _ => false,
    }
}

/// Hover previews and quick moves agree even for logs that can be used
/// in both slots. Prefer smelting a log when there is room in the input.
fn destination(kiln: &Inventory, source: Stack) -> Option<usize> {
    if source.is_empty() {
        return None;
    }
    [KILN_IN, KILN_FUEL].into_iter().find(|&k| {
        let target = kiln.slots[k];
        accepts(k, source) && (target.is_empty() || (target.stacks_with(&source) && target.n < target.def().stack))
    })
}

fn load_kiln(pack: &mut Inventory, i: usize, kiln: &mut Inventory) {
    if let Some(k) = destination(kiln, pack.slots[i]) {
        kiln.click(k, &mut pack.slots[i]);
    }
}

fn kiln_click(slots: &mut Inventory, k: usize, held: &mut Stack, half: bool) {
    if accepts(k, *held) {
        if half {
            slots.click_alt(k, held);
        } else {
            slots.click(k, held);
        }
    } else if k == KILN_OUT && slots.slots[k].stacks_with(held) {
        // The output accepts nothing, even when merging into a carried stack.
        let out = &mut slots.slots[k];
        let room = held.def().stack.saturating_sub(held.n);
        let count = room.min(if half { out.n.div_ceil(2) } else { out.n });
        held.n += count;
        out.n -= count;
        if out.is_empty() {
            *out = Stack::EMPTY;
        }
    }
}

fn kiln_slots(ui: &mut Ui, gpu: &Gpu, l: BagLayout, slots: &mut Inventory, pack: &mut Inventory, held: &mut Stack) {
    let quick = destination(slots, pointed_stack(ui, l, pack));
    for (k, hint) in [(KILN_IN, "Ore, food, sand or logs"), (KILN_FUEL, "Coal, wood or emberflow"), (KILN_OUT, "Take finished items here")] {
        let r = l.kiln(k);
        let stack = slots.slots[k];
        let lit = if held.is_empty() { quick == Some(k) } else { accepts(k, *held) };
        if ui.slot(gpu, r, &stack, lit) {
            if ui.mouse.pressed || ui.mouse.alt_pressed {
                ui.captured = true;
                if ui.mouse.shift && ui.mouse.pressed {
                    slots.send(k, pack);
                } else {
                    kiln_click(slots, k, held, ui.mouse.alt_pressed);
                }
            } else if !accepts(k, *held) && !(k == KILN_OUT && stack.stacks_with(held)) {
                outline(ui, r, ink::RUST);
                ui.tip(vec![(hint.into(), ink::AMBER)]);
            } else if held.is_empty() {
                ui.tip(if stack.is_empty() { vec![(hint.into(), ink::MUTED)] } else { describe(stack) });
            }
        }
        let name = match k {
            KILN_IN => "Raw",
            KILN_FUEL => "Fuel",
            _ => "Output",
        };
        let at = if k == KILN_OUT { vec2(r.mid().x, r.y - 20.0) } else { vec2(r.x - l.step * 0.5, r.mid().y) };
        ui.text_mid(gpu, Face::Bold, 19.0, at, if lit { ink::RUST } else { ink::TYPE }, name);
    }
}

fn kiln_progress(ui: &mut Ui, gpu: &Gpu, l: BagLayout, slots: &Inventory, burn: f32, burn_max: f32, done: f32) {
    let input = slots.slots[KILN_IN];
    let out = slots.slots[KILN_OUT];
    let result = recipe::smelt(input.id).filter(|_| !input.is_empty());
    let blocked = result.is_some_and(|(id, _)| !out.is_empty() && (out.id != id || out.n >= out.def().stack));
    let active = burn > 0.0 && !blocked && result.is_some();
    let progress = if active { done.clamp(0.0, 1.0) } else { 0.0 };
    let mid = l.ingredient(4);
    let output = l.kiln(KILN_OUT);
    let heat = (burn / burn_max.max(0.01)).clamp(0.0, 1.0);
    if burn > 0.0 {
        sprite(ui, mid.mid(), &FLAME, 4.0);
    } else {
        ui.icon(it::COAL, mid.inset(12.0), 0.38);
    }
    arrow(ui, mid, output, progress);
    let d = l.details();
    let (state, color) = if blocked {
        ("Clear output", ink::RUST)
    } else if result.is_none() {
        ("Add raw material", ink::TYPE)
    } else if !active {
        ("Add fuel", ink::RUST)
    } else {
        ("Smelting", ink::TYPE)
    };
    ui.text(gpu, Face::Bold, 25.0, vec2(d.x, d.y + 12.0), color, state);
    if active {
        ui.text_right(gpu, Face::Bold, 23.0, vec2(d.x + d.w, d.y + 12.0), ink::RUST, &format!("{:.0}%", progress * 100.0));
    }
    let next = Rect::new(d.x, d.y + 48.0, d.w, 32.0);
    if let Some((id, seconds)) = result {
        ui.icon(id, Rect { w: next.h, ..next }, 1.0);
        let duration = if active { format!("in {:.1}s", (1.0 - progress) * seconds) } else { format!("{seconds}s each") };
        let text = format!("{}   {duration}", item(id).name);
        label(ui, gpu, Rect { x: next.x + 42.0, w: next.w - 42.0, ..next }, 21.0, ink::TYPE, &text);
    } else {
        label(ui, gpu, next, 20.0, ink::NOTE, "Try ore, food, sand or logs");
    }
    let status = Rect::new(d.x, d.y + d.h - 82.0, d.w, 24.0);
    ui.text(gpu, Face::Body, 20.0, vec2(status.x, status.y), ink::TYPE, "Heat left");
    ui.text_right(gpu, Face::Bold, 20.0, vec2(status.x + d.w, status.y), ink::RUST, &format!("{:.0}s", burn.ceil()));
    let bar = Rect::new(d.x, status.y + 30.0, d.w, 22.0);
    ui.bevel(bar, ink::NIGHT, true);
    let fill = bar.inset(4.0);
    if heat > 0.0 {
        let w = (fill.w * heat).max(1.0);
        ui.rect(Rect { w, ..fill }, ink::AMBER);
        ui.rect(Rect { w, h: 3.0, ..fill }, ink::PAPER);
        ui.rect(Rect { w, y: fill.y + fill.h - 4.0, h: 4.0, ..fill }, Ink::rgb(0xDB6D26));
    }
    if !ui.captured && (ui.hover(mid) || ui.hover(bar) || ui.hover(status)) {
        let fuel = slots.slots[KILN_FUEL];
        let note = match recipe::fuel(fuel.id).filter(|_| !fuel.is_empty()) {
            Some(time) => format!("{:.0}s of fuel in reserve", time * fuel.n as f32),
            None => "Try coal, wood or emberflow".into(),
        };
        ui.tip(vec![("Kiln heat".into(), ink::PAPER), (note, ink::AMBER)]);
    }
}

pub fn machine(ui: &mut Ui, gpu: &Gpu, s: &mut Session, bag: &mut Bag, at: Pos) -> BagEvent {
    let Some(m) = s.sim.machines.get_mut(&at) else { return BagEvent::Close };
    let l = BagLayout::machine(ui.size);
    let panel = l.panel;
    backdrop(ui);
    ui.panel(panel);
    let p = &mut s.sim.player;
    let coffer = match m {
        Machine::Coffer(inv) => Some(inv),
        Machine::Kiln { .. } => None,
        Machine::Waystone(_) => return BagEvent::Close,
    };
    bag.drag_slots(ui, l, &mut p.pack, coffer);
    if close(ui, gpu, l) {
        return BagEvent::Close;
    }
    let icon = Rect::new(panel.x + PAD, panel.y + 15.0, 38.0, 38.0);
    match m {
        Machine::Coffer(inv) => {
            heading(ui, gpu, panel, "Coffer");
            ui.icon(id::COFFER, icon, 1.0);
            let tidy = Rect { x: l.close().x - 116.0, w: 106.0, ..l.close() };
            if ui.button(gpu, tidy, "Tidy", true) {
                inv.tidy_all();
            }
            if ui.hover(tidy) && !ui.captured {
                ui.tip(vec![("Sort coffer and merge stacks".into(), ink::PAPER)]);
            }
            let (sent, used) = grid(ui, gpu, l, inv, bag, |_, _| false, Slot::Coffer);
            let tint = if used == inv.slots.len() { ink::RUST } else { ink::NOTE };
            ui.text_right(gpu, Face::Bold, 19.0, vec2(tidy.x - 18.0, tidy.y + 10.5), tint, &format!("{used} / {}", inv.slots.len()));
            if let Some(i) = sent {
                inv.send(i, &mut p.pack);
            }
        }
        Machine::Kiln { slots, burn, burn_max, done } => {
            heading(ui, gpu, panel, "Kiln");
            ui.icon(if *burn > 0.0 { id::KILN_LIT } else { id::KILN }, icon, 1.0);
            kiln_slots(ui, gpu, l, slots, &mut p.pack, &mut bag.held);
            kiln_progress(ui, gpu, l, slots, *burn, *burn_max, *done);
        }
        Machine::Waystone(_) => return BagEvent::Close,
    }
    if let Some(i) = belongings(ui, gpu, l, p, bag, &[]) {
        match m {
            Machine::Coffer(inv) => p.pack.send(i, inv),
            Machine::Kiln { slots, .. } => load_kiln(&mut p.pack, i, slots),
            Machine::Waystone(_) => {}
        }
    }
    if !ui.hover(panel) && ui.mouse.pressed && !ui.captured && bag.held.is_empty() {
        return BagEvent::Close;
    }
    finish(ui, gpu, l, bag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coffer_tidies_all_rows_and_preserves_wear() {
        let mut inv = Inventory::with_size(30);
        inv.slots[2] = Stack::new(it::COAL, 11);
        inv.slots[13] = Stack::new(it::COAL, 33);
        let pick = Stack { wear: 33, ..Stack::new(it::IRON_PICK, 1) };
        inv.slots[29] = pick;
        inv.tidy_all();
        assert_eq!(inv.slots[0], Stack::new(it::COAL, 44));
        assert_eq!(inv.slots[1], pick);
        assert!(inv.slots[2..].iter().all(Stack::is_empty));
    }

    #[test]
    fn kiln_routes_dual_use_logs_and_never_takes_items_into_output() {
        let mut kiln = Inventory::with_size(3);
        let mut pack = Inventory::default();
        pack.slots[0] = Stack::new(it::RAW_IRON, 12);
        pack.slots[1] = Stack::new(id::LANTERN_LOG, 6);
        pack.slots[2] = Stack::new(it::HIDE, 15);
        assert_eq!(destination(&kiln, pack.slots[1]), Some(KILN_IN));
        for i in 0..3 {
            if i == 1 { assert_eq!(destination(&kiln, pack.slots[i]), Some(KILN_FUEL)); }
            load_kiln(&mut pack, i, &mut kiln);
        }
        assert_eq!(kiln.slots[KILN_IN], Stack::new(it::RAW_IRON, 12));
        assert_eq!(kiln.slots[KILN_FUEL], Stack::new(id::LANTERN_LOG, 6));
        assert_eq!(pack.slots[2], Stack::new(it::HIDE, 15));
        let mut held = Stack::new(it::IRON_BAR, 95);
        kiln_click(&mut kiln, KILN_OUT, &mut held, false);
        assert!(kiln.slots[KILN_OUT].is_empty());
        kiln.slots[KILN_OUT] = Stack::new(it::IRON_BAR, 5);
        kiln_click(&mut kiln, KILN_OUT, &mut held, true);
        assert_eq!(held.n, 98);
        kiln_click(&mut kiln, KILN_OUT, &mut held, false);
        assert_eq!(held.n, 99);
        assert_eq!(kiln.slots[KILN_OUT], Stack::new(it::IRON_BAR, 1));
    }
}
