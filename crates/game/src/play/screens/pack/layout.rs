//! Shared drawing and hit rectangles in logical units. The book and the
//! inventory use the same pitch, down to the smallest supported viewport.

use super::*;

pub(super) const BOOK_COLS: usize = 7;
pub(super) const BOOK_ROWS: usize = 8;
pub(super) const PAD: f32 = 24.0;
const GAP: f32 = 4.0;

#[derive(Clone, Copy)]
pub struct BagLayout {
    pub book: Rect,
    pub panel: Rect,
    pub step: f32,
}

impl BagLayout {
    pub fn new(size: Vec2) -> Self {
        // Leave room for the scrollbar and the gutter between windows.
        let step = ((size.x - 156.0) / 17.0).min((size.y - 334.0) / 8.0).clamp(64.0, 76.0).floor();
        let bw = BOOK_COLS as f32 * step - GAP + PAD * 2.0 + 20.0;
        let pw = BELT as f32 * step - GAP + PAD * 2.0;
        let h = BOOK_ROWS as f32 * step + 260.0;
        let x = ((size.x - bw - 12.0 - pw) * 0.5).round();
        // The FPS counter extends to y=47 even at maximum interface zoom.
        let y = ((size.y - h) * 0.5).round().max(52.0);
        Self { book: Rect::new(x, y, bw, h), panel: Rect::new(x + bw + 12.0, y, pw, h), step }
    }

    pub fn machine(size: Vec2) -> Self {
        let mut layout = Self::new(size);
        let h = 7.0 * layout.step + 232.0;
        layout.panel = Rect::new(((size.x - layout.panel.w) * 0.5).round(), ((size.y - h) * 0.5).round(), layout.panel.w, h);
        layout
    }

    pub fn close(self) -> Rect {
        Rect::new(self.panel.x + self.panel.w - PAD - 40.0, self.panel.y + 14.0, 40.0, 40.0)
    }

    pub fn previous_recipe(self) -> Rect {
        let close = self.close();
        Rect::new(close.x - 336.0, close.y, 324.0, close.h)
    }

    pub fn search(self, shape: bool) -> Rect {
        Rect::new(self.book.x + PAD, self.book.y + 62.0, self.book.w - 2.0 * PAD - if shape { 0.0 } else { 162.0 }, 42.0)
    }

    pub fn affordable(self) -> Rect {
        let r = self.search(false);
        Rect::new(r.x + r.w + 8.0, r.y, 154.0, r.h)
    }

    pub fn vehicles(self) -> Rect {
        Rect::new(self.book.x + self.book.w - PAD - 148.0, self.book.y + 14.0, 148.0, 40.0)
    }

    pub fn vehicle(self, index: usize) -> Rect {
        let r = self.area();
        let h = (r.h + 6.0) / 4.0;
        Rect::new(r.x, r.y + index as f32 * h, self.book.w - PAD * 2.0, h - 6.0)
    }

    pub(super) fn category(self, index: usize) -> Rect {
        let pitch = (self.book.w - 2.0 * PAD + GAP) / BOOK_COLS as f32;
        let x = (index as f32 * pitch).round();
        Rect::new(self.book.x + PAD + x, self.book.y + 114.0, ((index + 1) as f32 * pitch).round() - x - GAP, 64.0)
    }

    pub fn tab(self, group: Group) -> Rect {
        self.category(group as usize + 1)
    }

    /// Position in the displayed order, before applying the scroll offset.
    pub fn recipe(self, index: usize) -> Rect {
        self.cell(vec2(self.book.x + PAD, self.book.y + 190.0), index, BOOK_COLS)
    }

    pub(super) fn area(self) -> Rect {
        let first = self.recipe(0);
        Rect::new(first.x, first.y, BOOK_COLS as f32 * self.step - GAP, BOOK_ROWS as f32 * self.step - GAP)
    }

    pub(super) fn cell(self, origin: Vec2, i: usize, columns: usize) -> Rect {
        let side = self.step - GAP;
        Rect::new(origin.x + (i % columns) as f32 * self.step, origin.y + (i / columns) as f32 * self.step, side, side)
    }

    pub fn ingredient(self, index: usize) -> Rect {
        self.cell(vec2(self.panel.x + PAD, self.panel.y + 68.0), index, 3)
    }

    pub fn output(self) -> Rect {
        let r = self.ingredient(5);
        Rect { x: r.x + 2.0 * self.step, ..r }.inset(-8.0)
    }

    pub(super) fn details(self) -> Rect {
        let start = self.ingredient(0);
        let x = self.output().x + self.output().w + 22.0;
        Rect::new(x, start.y, self.panel.x + self.panel.w - PAD - x, self.step * 3.0 - GAP)
    }

    pub fn make(self) -> Rect {
        let d = self.details();
        Rect::new(d.x, d.y + d.h - 42.0, (d.w - 8.0) * 0.5, 42.0)
    }

    pub fn make_five(self) -> Rect {
        let b = self.make();
        Rect { x: b.x + b.w + 8.0, ..b }
    }

    pub fn gear(self, i: usize) -> Rect {
        self.cell(vec2(self.panel.x + PAD, self.panel.y + 3.0 * self.step + 88.0), i, 3)
    }

    pub fn slot(self, i: usize) -> Rect {
        let start = vec2(self.panel.x + PAD, self.panel.y + self.panel.h - 4.0 * self.step - 100.0);
        if i < BELT {
            self.cell(start + vec2(0.0, 3.0 * self.step + 30.0), i, BELT)
        } else {
            self.cell(start, i - BELT, BELT)
        }
    }

    pub fn coffer(self, i: usize) -> Rect {
        self.cell(vec2(self.panel.x + PAD, self.panel.y + 68.0), i, BELT)
    }

    pub fn kiln(self, i: usize) -> Rect {
        match i {
            KILN_IN => self.ingredient(1),
            KILN_FUEL => self.ingredient(7),
            _ => self.output(),
        }
    }
}
