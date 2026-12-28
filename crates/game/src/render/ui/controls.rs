//! Interactive stone controls. All hit boxes stay in logical units.

use super::{Face, Gpu, Ink, Rect, Stack, Ui, ink};
use glam::vec2;

impl Ui {
    pub fn hover(&self, r: Rect) -> bool {
        let p = self.mouse.at * self.scale;
        r.has(self.mouse.at) && p.x >= self.clip[0] && p.y >= self.clip[1] && p.x < self.clip[2] && p.y < self.clip[3]
    }

    fn click(&mut self, hot: bool) -> bool {
        let hit = hot && self.mouse.pressed;
        self.captured |= hit;
        hit
    }

    fn fit_size(&self, face: Face, size: f32, text: &str, room: f32) -> f32 {
        let width = self.width(face, size, text);
        if width <= room { size } else { (size * (room - 2.0) / width).max(10.0) }
    }

    /// Recesses share the surrounding panel's lip. Small adjacent slots
    /// should read as one tray with gutters, not a row of separate keys.
    pub fn well(&mut self, r: Rect, hot: bool, selected: bool) {
        let b = (self.scale * 3.0).round().max(1.0) / self.scale;
        let rim = if selected { ink::RUST } else { ink::NOTE };
        let face = if hot { Ink::rgb(0xBFBBAE) } else if selected { Ink::rgb(0xA48C6B) } else { ink::WELL };
        let lip = if selected { ink::TIDE } else { ink::PAPER };
        self.rect(r, rim);
        self.rect(Rect::new(r.x + b, r.y + b, r.w - b, r.h - b), lip);
        self.rect(r.inset(b), face);
        if selected {
            self.rect(Rect { w: r.w - 2.0 * b, h: b, x: r.x + b, y: r.y + r.h - 2.0 * b }, ink::AMBER);
        }
    }

    /// The chisel and material sample are drawn in one instance. Both main
    /// menu and in-world controls use the same hover and press treatment.
    pub fn key_face(&mut self, r: Rect, color: Ink, hot: bool, pressed: bool) {
        let b = (self.scale * if r.h < 55.0 { 2.0 } else { 3.0 }).round().max(1.0);
        if hot { self.rect(r.inset(-b / self.scale), ink::PAPER); }
        let mut i = self.snapped(r);
        i.kind = 6;
        let face = if pressed { color.mix(ink::BLACK, 0.18) } else if hot { color.mix(ink::PAPER, 0.12) } else { color };
        i.top = face.0;
        i.bottom = face.mix(ink::WHITE, 0.52).0;
        i.border = ink::LINE.0;
        i.radius = f32::from(pressed);
        i.stroke = b;
        i.layer = fellspar_core::tex::Tex::Fellstone as u32;
        self.items.push(i);
    }

    pub fn button(&mut self, gpu: &Gpu, r: Rect, label: &str, enabled: bool) -> bool {
        let hot = enabled && self.hover(r) && !self.captured;
        let pressed = hot && self.mouse.down;
        if enabled {
            self.key_face(r, ink::RAISED, hot, pressed);
        } else {
            self.slab(r, ink::SLATE, true, ink::LINE);
        }
        let size = self.fit_size(Face::Bold, (r.h * 0.54).min(28.0), label, r.w - 18.0);
        let clip = self.push_clip(r.inset(3.0));
        let mid = r.mid() + vec2(0.0, if pressed { 1.5 } else { -1.5 });
        if enabled {
            let at = mid - vec2(self.width(Face::Bold, size, label), size) * 0.5;
            self.text_over(gpu, Face::Bold, size, at, if hot { ink::TIDE } else { ink::WHITE }, label);
        } else {
            self.text_mid(gpu, Face::Bold, size, mid, ink::FAINT, label);
        }
        self.pop_clip(clip);
        self.click(hot)
    }

    /// A labelled slider. Returns the new value while dragging, including
    /// when the pointer leaves the track. Clicking anywhere on the row works.
    pub fn slider(&mut self, gpu: &Gpu, r: Rect, label: &str, shown: &str, v: f32) -> Option<f32> {
        let key = (r.x.to_bits() as u64) << 32 | r.y.to_bits() as u64;
        let hot = self.hover(r) && !self.captured;
        if self.click(hot) {
            self.active = Some(key);
        }
        let drag = self.active == Some(key);
        let focus = hot || drag;
        let edge = if focus { ink::PAPER } else { ink::LINE };
        self.slab(r, ink::SLATE, true, edge);
        let pad = 16.0f32.min(r.w * 0.1);
        let x = r.x + pad;
        let w = (r.w - 2.0 * pad).max(1.0);
        let value = drag.then(|| ((self.mouse.at.x - x) / w).clamp(0.0, 1.0));

        let clip = self.push_clip(r.inset(3.0));
        let size = (r.h * 0.50).min(22.0);
        let right = self.fit_size(Face::Bold, size, shown, w * 0.45);
        let left = self.fit_size(Face::Body, size, label, w - self.width(Face::Bold, right, shown) - 12.0);
        let y = r.y + r.h * 0.33;
        self.text(gpu, Face::Body, left, vec2(x, y - left * 0.5), ink::PAPER, label);
        self.text_right(gpu, Face::Bold, right, vec2(x + w, y - right * 0.5), ink::TIDE, shown);

        let k = value.unwrap_or(v).clamp(0.0, 1.0);
        let y = r.y + r.h * 0.76;
        let knob = (r.h * 0.30).min(16.0);
        self.rect(Rect::new(x, y - 4.0, w, 8.0), ink::LINE);
        self.rect(Rect::new(x, y - 3.0, w * k, 5.0), ink::BRASS);
        self.bevel(Rect::new(x + w * k - 6.0, y - knob * 0.5, 12.0, knob), if focus { ink::TIDE } else { ink::PAPER }, false);
        self.pop_clip(clip);
        value
    }

    /// An on/off switch. Returns `true` when flipped.
    pub fn toggle(&mut self, gpu: &Gpu, r: Rect, label: &str, on: bool) -> bool {
        let hot = self.hover(r) && !self.captured;
        self.key_face(r, ink::RAISED, hot, hot && self.mouse.down);
        let clip = self.push_clip(r.inset(3.0));
        let mid = r.mid().y;
        let h = (r.h * 0.54).min(26.0);
        let t = Rect::new(r.x + r.w - 16.0 - h * 2.0, mid - h * 0.5, h * 2.0, h);
        // Half-width settings use the position of the switch as the state.
        // Reserving room for another word made "Sunbeams" unreadably small.
        let compact = r.w < 260.0;
        let size = (r.h * 0.50).min(if compact { 20.0 } else { 22.0 });
        let label_size = self.fit_size(Face::Body, size, label, t.x - r.x - if compact { 24.0 } else { 78.0 });
        self.text_over(gpu, Face::Body, label_size, vec2(r.x + 16.0, mid - label_size * 0.5), ink::PAPER, label);
        let (state, color) = if on { ("On", ink::TIDE) } else { ("Off", ink::PAPER) };
        if !compact {
            self.text_over(gpu, Face::Bold, size, vec2(t.x - 12.0 - self.width(Face::Bold, size, state), mid - size * 0.5), color, state);
        }
        self.bevel(t, if on { Ink::rgb(0x5D722F) } else { ink::SLATE }, true);
        let x = if on { t.x + h } else { t.x };
        self.bevel(Rect::new(x, t.y, h, h), color, hot && self.mouse.down);
        self.pop_clip(clip);
        self.click(hot)
    }

    /// An inventory slot. Returns whether the pointer is over it.
    pub fn slot(&mut self, gpu: &Gpu, r: Rect, s: &Stack, lit: bool) -> bool {
        let hot = self.hover(r) && !self.captured;
        self.well(r, hot, lit);
        self.stack(gpu, s, r);
        hot
    }

    pub fn tip(&mut self, lines: Vec<(String, Ink)>) {
        self.tip = Some(lines);
    }

    pub(super) fn draw_tip(&mut self, gpu: &Gpu, lines: &[(String, Ink)]) {
        if lines.is_empty() {
            return;
        }
        let style = |i| if i == 0 { (Face::Bold, 22.0) } else { (Face::Body, 19.0) };
        let width = lines
            .iter()
            .enumerate()
            .map(|(i, (s, _))| {
                let (face, size) = style(i);
                self.width(face, size, s)
            })
            .fold(0.0, f32::max);
        let w = (width + 36.0).min(self.size.x - 24.0);
        let h = 26.0 + lines.len() as f32 * 25.0;
        // Flip the tooltip instead of covering the item at the screen edges.
        let place = |p: f32, extent: f32, limit: f32| {
            let pos = if p + extent + 30.0 <= limit { p + 18.0 } else { p - extent - 18.0 };
            pos.min(limit - extent - 12.0).max(12.0)
        };
        let x = place(self.mouse.at.x, w, self.size.x);
        let y = place(self.mouse.at.y, h, self.size.y);
        let r = Rect::new(x, y, w, h);
        self.rect(Rect { x: x + 4.0, y: y + 5.0, ..r }, ink::BLACK.a(0.55));
        self.bevel(r, ink::NIGHT, false);
        self.rect(Rect::new(x + 4.0, y + 4.0, 3.0, h - 10.0), ink::TIDE);
        let clip = self.push_clip(r.inset(5.0));
        for (i, (s, c)) in lines.iter().enumerate() {
            let (face, size) = style(i);
            let size = self.fit_size(face, size, s, w - 36.0);
            let at = vec2(x + 19.0, y + 12.0 + i as f32 * 25.0);
            self.text(gpu, face, size, at, *c, s);
        }
        self.pop_clip(clip);
    }
}
