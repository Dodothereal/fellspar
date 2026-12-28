//! A single recessed tray. All edges share one pixel grid with the pips.

use super::{AMBER, IVORY, LINE, RED, caption, pips};
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Ink, Rect, Ui};
use fellspar_core::inventory::BELT;
use fellspar_core::item::{FIRST_ITEM, Stack};
use fellspar_core::player::{Mode, Player};
use glam::{Vec2, vec2};

struct Layout {
    tray: Rect,
    unit: f32,
}

impl Layout {
    fn new(size: Vec2, scale: f32) -> Self {
        // An even device-pixel pitch gives both halves of a slot the same
        // width at fractional zoom. Keep at least one pixel per pip texel.
        let width = size.x * scale;
        let half = if scale <= 0.62 { (width / 64.0).min(30.0 * scale) } else { 30.0 * scale };
        let pitch = half.round().max(15.0).min(width / 22.0) * 2.0 / scale;
        let unit = pitch / 30.0;
        let w = BELT as f32 * pitch;
        let tray = Rect::new((size.x - w) * 0.5, size.y - 34.0 * unit, w, 28.0 * unit);
        Self { tray, unit }
    }

    fn slot(&self, i: usize) -> Rect {
        let pitch = self.tray.w / BELT as f32;
        Rect::new(self.tray.x + i as f32 * pitch, self.tray.y, pitch, self.tray.h)
    }
}

/// Return the topmost occupied row for positioning temporary messages.
pub(super) fn draw(ui: &mut Ui, gpu: &Gpu, p: &Player, time: f32) -> f32 {
    let layout = Layout::new(ui.size, ui.scale);
    let u = layout.unit;
    let r = layout.tray;
    ui.boxed(r, Ink::rgb(0x0F0C0A).a(0.84), Ink::rgb(0x1B1611).a(0.78), 0.0, 0.0, Ink(0));
    rim(ui, r, u);
    for i in 1..BELT {
        let x = layout.slot(i).x;
        ui.rect(Rect::new(x - u * 0.5, r.y, u, r.h), IVORY.a(0.12));
    }
    let active = layout.slot(p.held);
    ui.boxed(active, IVORY.a(0.10), IVORY.a(0.04), 0.0, 0.0, Ink(0));
    for (i, stack) in p.pack.slots[..BELT].iter().enumerate() {
        if !stack.is_empty() {
            contents(ui, gpu, stack, layout.slot(i), u);
        }
    }
    // The overlap sits in front of neighbouring item shadows.
    selector(ui, active, u);
    if p.mode == Mode::Wander { pips::draw(ui, gpu, p, r, u, time) } else { r.y - 4.0 * u }
}

fn frame(ui: &mut Ui, r: Rect, width: f32, color: Ink) {
    ui.boxed(r, Ink(0), Ink(0), 0.0, width, color);
}

fn rim(ui: &mut Ui, r: Rect, u: f32) {
    let stone = r.inset(-2.0 * u);
    let base = Ink::rgb(0x8B8479);
    frame(ui, r.inset(-3.0 * u), u, LINE);
    frame(ui, stone, 2.0 * u, base);
    ui.rect(Rect { h: u, ..stone }, Ink::rgb(0xC8C0AE));
    ui.rect(Rect { y: stone.y + stone.h - u, h: u, ..stone }, Ink::rgb(0x564F49));
    ui.rect(Rect { x: stone.x + stone.w - u, w: u, ..stone }, Ink::rgb(0x655E55));
    // Short, irregular chips catch the light along the two cut edges.
    for (x, length) in [(7, 4), (32, 9), (57, 2), (89, 5), (135, 8), (168, 3), (190, 6), (225, 2), (247, 6), (281, 7)] {
        let w = length as f32 * u;
        ui.rect(Rect::new(r.x + x as f32 * u, stone.y, w, u), base);
        ui.rect(Rect::new(r.x + r.w - x as f32 * u - w, r.y + r.h, w, u), Ink::rgb(0xA9A294));
    }
    ui.rect(Rect { h: u, ..r }, LINE.a(0.44));
}

fn selector(ui: &mut Ui, slot: Rect, u: f32) {
    let r = slot.inset(-3.0 * u);
    let outer = Rect { y: r.y - u, h: r.h + 2.0 * u, ..r };
    let face = outer.inset(u);
    frame(ui, outer, u, LINE);
    frame(ui, face, 2.0 * u, IVORY);
    let inner = face.inset(2.0 * u);
    frame(ui, inner, u, LINE);
    ui.rect(Rect { y: face.y + face.h - u, h: u, ..face }, Ink::rgb(0xC8B99D));
    ui.rect(Rect { h: u, ..face }, Ink::rgb(0xFFFFFF));
    // A heavier return on each corner makes the selection legible even
    // over a full row of pale blocks.
    for x in [inner.x, inner.x + inner.w - 6.0 * u] {
        for y in [inner.y, inner.y + inner.h - u] {
            ui.rect(Rect::new(x, y, 6.0 * u, u), IVORY);
        }
    }
    for x in [inner.x, inner.x + inner.w - u] {
        for y in [inner.y, inner.y + inner.h - 6.0 * u] {
            ui.rect(Rect::new(x, y, u, 6.0 * u), IVORY);
        }
    }
}

fn contents(ui: &mut Ui, gpu: &Gpu, stack: &Stack, r: Rect, u: f32) {
    let max = stack.def().wear;
    let worn = max > 0 && stack.wear > 0;
    // Block models already have an inset. Leave flat, full-bleed sprites
    // a texel for their shadow and lift worn tools clear of the track.
    let side = if stack.id >= FIRST_ITEM { 26.0 * u } else { r.h };
    let origin = r.mid() - Vec2::splat(side * 0.5);
    let y = if worn { r.y } else { origin.y };
    ui.icon(stack.id, Rect::new(origin.x, y, side, side), 1.0);

    if stack.n > 1 {
        let label = stack.n.to_string();
        let size = (11.0 * u).min(r.w * 1.3 / label.len() as f32);
        let w = ui.width(Face::Bold, size, &label);
        let x = r.x + r.w - w * 0.5 - 3.0 * u;
        let y = r.y + r.h - size * 0.5 - if worn { 4.0 * u } else { 0.0 };
        caption(ui, gpu, vec2(x, y), &label, size, Ink::rgb(0xFFFFFF));
    }
    if worn {
        let left = max.saturating_sub(stack.wear) as f32 / max as f32;
        let color = if left < 0.2 { RED } else if left < 0.5 { AMBER } else { Ink::rgb(0xAADF59) };
        let track = Rect::new(r.x + 5.0 * u, r.y + r.h - 4.0 * u, r.w - 10.0 * u, 2.0 * u);
        ui.rect(track.inset(-u), LINE);
        ui.rect(track, Ink::rgb(0x65574D));
        ui.rect(Rect { w: track.w * left, ..track }, color);
    }
}
