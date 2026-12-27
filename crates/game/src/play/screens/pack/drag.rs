//! A drag only marks destinations. The stack stays on the cursor until
//! release, so closing the window, death and saving see the normal ownership.

use super::*;
use crate::render::ui::Pointer;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    Pack(usize),
    Coffer(usize),
}

impl Slot {
    pub(super) fn rect(self, l: BagLayout) -> Rect {
        match self {
            Self::Pack(i) => l.slot(i),
            Self::Coffer(i) => l.coffer(i),
        }
    }

    fn at(l: BagLayout, at: Vec2, pack: &[Stack], coffer: &[Stack]) -> Option<Self> {
        (0..pack.len()).map(Self::Pack).chain((0..coffer.len()).map(Self::Coffer)).find(|slot| slot.rect(l).has(at))
    }

    /// A fast sweep can cross a whole cell between frames. Fill straight
    /// runs only, never guess a diagonal route or bridge separate grids.
    fn between(self, to: Self) -> Option<Self> {
        fn next(a: usize, b: usize) -> Option<usize> {
            let step = if a / BELT == b / BELT { 1 } else if a % BELT == b % BELT { BELT } else { return None };
            (a.abs_diff(b) > step).then(|| if a < b { a + step } else { a - step })
        }
        match (self, to) {
            (Self::Pack(a), Self::Pack(b)) if (a < BELT) == (b < BELT) => next(a, b).map(Self::Pack),
            (Self::Coffer(a), Self::Coffer(b)) => next(a, b).map(Self::Coffer),
            _ => None,
        }
    }

    fn room(self, held: Stack, pack: &[Stack], coffer: &[Stack]) -> u16 {
        let stack = match self {
            Self::Pack(i) => pack.get(i),
            Self::Coffer(i) => coffer.get(i),
        };
        match stack {
            Some(s) if s.is_empty() || s.stacks_with(&held) => held.def().stack.saturating_sub(s.n),
            _ => 0,
        }
    }
}

pub(super) struct Drag {
    right: bool,
    last: Option<Slot>,
    /// Ordered, distinct destinations and their current preview amounts.
    slots: Vec<(Slot, u16)>,
}

impl Drag {
    fn plan(&mut self, held: Stack, pack: &[Stack], coffer: &[Stack], hit: Option<Slot>) {
        // Pickups can change the inventory between frames. Never restore an
        // old slot or turn a placement into a swap with a newly arrived item.
        let room = |s: Slot| s.room(held, pack, coffer);
        self.slots.retain(|&(s, _)| room(s) > 0);
        self.slots.truncate(held.n as usize);
        if let Some(slot) = hit {
            let mut visit = |s| {
                if self.slots.len() < held.n as usize && room(s) > 0 && !self.slots.iter().any(|&(seen, _)| seen == s) {
                    self.slots.push((s, 0));
                }
            };
            let mut from = self.last.unwrap_or(slot);
            while let Some(next) = from.between(slot) {
                visit(next);
                from = next;
            }
            visit(slot);
        }
        self.last = hit;
        let each = if self.right { 1 } else { held.n / self.slots.len().max(1) as u16 };
        for (s, n) in &mut self.slots {
            *n = room(*s).min(each);
        }
    }
}

impl Bag {
    pub(super) fn cursor(&self) -> Stack {
        let Some(drag) = &self.drag else { return self.held };
        let placed: u16 = drag.slots.iter().map(|&(_, n)| n).sum();
        Stack { n: self.held.n - placed, ..self.held }
    }

    pub(super) fn preview_slot(&self, slot: Slot, current: Stack) -> Option<Stack> {
        let &(_, n) = self.drag.as_ref()?.slots.iter().find(|&&(s, _)| s == slot)?;
        Some(Stack { n: current.n + n, ..self.held })
    }

    pub(super) fn drag_slots(&mut self, ui: &mut Ui, l: BagLayout, pack: &mut Inventory, coffer: Option<&mut Inventory>) {
        if ui.captured || ui.active.is_some() {
            self.drag = None;
            ui.captured = true;
            return;
        }
        let storage = coffer.map_or(&mut [][..], |inv| inv.slots.as_mut_slice());
        ui.captured = self.distribute(&ui.mouse, l, &mut pack.slots, storage) || self.drag.is_some();
    }

    /// Run before drawing either grid so the previews agree in both panels.
    /// Return whether this gesture consumed a press.
    fn distribute(&mut self, mouse: &Pointer, l: BagLayout, pack: &mut [Stack], coffer: &mut [Stack]) -> bool {
        let pressed = mouse.pressed || mouse.alt_pressed;
        if self.held.is_empty() {
            self.drag = None;
            return false;
        }
        if let Some(drag) = &mut self.drag {
            let down = if drag.right { mouse.alt_down } else { mouse.down };
            let other = if drag.right { mouse.pressed } else { mouse.alt_pressed };
            if down && other {
                // A chord cancels the gesture without clicking through it.
                self.drag = None;
                return true;
            }
            // A new press can follow a release between frames. Finish the
            // previous gesture at its last sampled slot in that case.
            let hit = if pressed { None } else { Slot::at(l, mouse.at, pack, coffer) };
            drag.plan(self.held, pack, coffer, hit);
            if down && !pressed {
                return false;
            }
            for &(slot, n) in &drag.slots {
                let dst = match slot {
                    Slot::Pack(i) => &mut pack[i],
                    Slot::Coffer(i) => &mut coffer[i],
                };
                let moved = self.held.take(n);
                if dst.is_empty() {
                    *dst = moved;
                } else {
                    dst.n += moved.n;
                }
                self.catalogue_stack = false;
            }
            self.drag = None;
        }
        // Pickups, swaps, quick moves and taps completed in one frame use
        // the ordinary click path. Sliding after picking up is not painting.
        if self.held.n <= 1 || mouse.shift || !(mouse.pressed && mouse.down || mouse.alt_pressed && mouse.alt_down) {
            return false;
        }
        if mouse.down && mouse.alt_down {
            return true;
        }
        let Some(slot) = Slot::at(l, mouse.at, pack, coffer) else { return false };
        let mut drag = Drag { right: mouse.alt_pressed, last: None, slots: Vec::new() };
        drag.plan(self.held, pack, coffer, Some(slot));
        if drag.slots.is_empty() {
            return false;
        }
        self.drag = Some(drag);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(r: Rect, right: bool) -> Pointer {
        Pointer { at: r.mid(), down: !right, pressed: !right, alt_down: right, alt_pressed: right, ..Default::default() }
    }

    #[test]
    fn preview_and_release_agree_for_every_stack_size_and_both_buttons() {
        let l = BagLayout::machine(vec2(1280.0, 850.0));
        for right in [false, true] {
            for n in 2..=99 {
                let held = Stack::new(it::COAL, n);
                let mut bag = Bag { held, ..Default::default() };
                let mut pack = [Stack::EMPTY; BELT + PACK];
                let mut chest = [Stack::EMPTY; 30];
                pack[1] = Stack::new(it::COAL, 98);
                pack[2] = Stack::new(it::COAL, 99);
                pack[3] = Stack::new(it::FLINT, 7);
                pack[4] = Stack { wear: 3, ..held };
                chest[0] = Stack::new(it::COAL, 7);
                let before = (pack, chest);
                let mut m = press(l.slot(0), right);
                assert!(bag.distribute(&m, l, &mut pack, &mut chest));
                m.pressed = false;
                m.alt_pressed = false;
                for r in [l.slot(1), l.slot(2), l.slot(3), l.slot(4), l.slot(0), l.coffer(0), l.coffer(0), l.slot(10)] {
                    m.at = r.mid();
                    assert!(!bag.distribute(&m, l, &mut pack, &mut chest));
                    assert_eq!((pack, chest), before);
                    assert_eq!(bag.held, held);
                }
                let share = if right { 1 } else { n / 4.min(n) };
                let mut expected = before;
                expected.0[0] = Stack::new(it::COAL, share);
                expected.0[1].n = 99;
                if n >= 3 {
                    expected.1[0].n += share;
                }
                if n >= 4 {
                    expected.0[10] = Stack::new(it::COAL, share);
                }
                let left = n - share * (n.min(4) - 1) - 1;
                assert_eq!(bag.cursor().n, left);
                for i in 0..pack.len() {
                    assert_eq!(bag.preview_slot(Slot::Pack(i), pack[i]).unwrap_or(pack[i]), expected.0[i]);
                }
                assert_eq!(bag.preview_slot(Slot::Coffer(0), chest[0]).unwrap_or(chest[0]), expected.1[0]);
                // Release outside both panels. A second frame must be inert.
                for _ in 0..2 {
                    assert!(!bag.distribute(&Pointer::default(), l, &mut pack, &mut chest));
                    assert_eq!((pack, chest), expected);
                    assert_eq!(bag.held, if left == 0 { Stack::EMPTY } else { Stack::new(it::COAL, left) });
                }
            }
        }
    }

    #[test]
    fn pickups_during_drag_cannot_be_swapped_out_or_overfilled() {
        let mut bag = Bag { held: Stack::new(it::STEW, 15), ..Default::default() };
        let l = BagLayout::new(vec2(1920.0, 1080.0));
        let mut inv = Inventory::default();
        let mut m = press(l.slot(0), false);
        assert!(bag.distribute(&m, l, &mut inv.slots, &mut []));
        m.pressed = false;
        m.at = l.slot(1).mid();
        bag.distribute(&m, l, &mut inv.slots, &mut []);
        assert_eq!(inv.add(Stack::new(id::LOAM, 6)), 0);
        assert_eq!(inv.add(Stack::new(it::STEW, 15)), 0);
        m.at = l.slot(2).mid();
        m.down = false;
        bag.distribute(&m, l, &mut inv.slots, &mut []);
        assert_eq!(inv.slots[..3], [Stack::new(id::LOAM, 6), Stack::new(it::STEW, 16), Stack::new(it::STEW, 7)]);
        assert_eq!(bag.held, Stack::new(it::STEW, 7));
    }

    #[test]
    fn fast_sweeps_fill_crossed_cells_in_order_without_bridging_gaps() {
        let l = BagLayout::machine(vec2(1280.0, 850.0));
        let mut bag = Bag { held: Stack::new(it::COAL, 11), ..Default::default() };
        let mut pack = [Stack::EMPTY; BELT + PACK];
        let mut chest = [Stack::EMPTY; 30];
        chest[16] = Stack::new(it::HIDE, 6);
        let mut m = press(l.coffer(6), true);
        bag.distribute(&m, l, &mut pack, &mut chest);
        m.alt_pressed = false;
        for r in [l.coffer(26), l.coffer(23), l.slot(13), l.slot(33), l.slot(3), l.close(), l.slot(8)] {
            m.at = r.mid();
            bag.distribute(&m, l, &mut pack, &mut chest);
        }
        m.at = l.slot(4).mid();
        m.alt_down = false;
        bag.distribute(&m, l, &mut pack, &mut chest);
        assert_eq!(chest[16], Stack::new(it::HIDE, 6));
        let filled = |slots: &[Stack]| slots.iter().enumerate().filter_map(|(i, s)| (*s == Stack::new(it::COAL, 1)).then_some(i)).collect::<Vec<_>>();
        assert_eq!(filled(&chest), [6, 23, 24, 25, 26]);
        assert_eq!(filled(&pack), [3, 7, 8, 13, 23, 33]);
        assert_eq!(bag.held, Stack::EMPTY);
    }

    #[test]
    fn adjacent_presses_without_an_idle_frame_still_deposit_once_each() {
        let l = BagLayout::new(vec2(1280.0, 850.0));
        let mut bag = Bag { held: Stack::new(it::COAL, 7), ..Default::default() };
        let mut pack = [Stack::EMPTY; BELT + PACK];
        for i in [3, 3, 6] {
            assert!(bag.distribute(&press(l.slot(i), true), l, &mut pack, &mut []));
        }
        bag.distribute(&Pointer::default(), l, &mut pack, &mut []);
        assert_eq!(pack[3..7], [Stack::new(it::COAL, 2), Stack::EMPTY, Stack::EMPTY, Stack::new(it::COAL, 1)]);
        assert_eq!(bag.held, Stack::new(it::COAL, 4));
    }

    #[test]
    fn clicks_and_interruptions_do_not_leave_pending_placements() {
        let held = Stack::new(it::FLINT, 13);
        let mut bag = Bag { held, ..Default::default() };
        let l = BagLayout::new(vec2(1280.0, 850.0));
        let mut pack = [Stack::EMPTY; BELT + PACK];
        pack[0] = Stack::new(id::LOAM, 3);
        let before = pack;
        let left = press(l.slot(1), false);
        let right = press(l.slot(1), true);
        for m in [
            press(l.slot(0), false), press(l.output(), false), press(l.gear(1), false),
            Pointer { shift: true, ..left }, Pointer { down: false, ..left }, Pointer { alt_down: false, ..right },
            Pointer { pressed: false, ..left },
        ] {
            assert!(!bag.distribute(&m, l, &mut pack, &mut []));
            assert!(bag.drag.is_none());
        }
        for m in [left, right] {
            assert!(bag.distribute(&m, l, &mut pack, &mut []));
            bag.clear_search();
            bag.distribute(&Pointer::default(), l, &mut pack, &mut []);
            assert_eq!((bag.held, pack), (held, before));
            assert!(bag.distribute(&m, l, &mut pack, &mut []));
            let chord = Pointer { pressed: !m.pressed, alt_pressed: !m.alt_pressed, down: true, alt_down: true, ..m };
            assert!(bag.distribute(&chord, l, &mut pack, &mut []));
            assert!(bag.drag.is_none());
            assert_eq!((bag.held, pack), (held, before));
        }
    }
}
