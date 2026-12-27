//! Slots that hold item stacks.

use crate::item::{ItemId, Stack, Use};
use serde::{Deserialize, Serialize};

/// Quick slots along the bottom of the screen.
pub const BELT: usize = 10;
pub const PACK: usize = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    /// The belt comes first, then the pack.
    pub slots: Vec<Stack>,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory::with_size(BELT + PACK)
    }
}

impl Inventory {
    pub fn with_size(n: usize) -> Self {
        Inventory { slots: vec![Stack::EMPTY; n] }
    }

    pub fn count(&self, id: ItemId) -> u32 {
        let count = |s: &Stack| if s.id == id { s.n as u32 } else { 0 };
        // A fixed trip count lets the compiler vectorize the common satchel scan.
        if let Ok(pack) = <&[Stack; BELT + PACK]>::try_from(self.slots.as_slice()) {
            pack.iter().map(count).sum()
        } else {
            self.slots.iter().map(count).sum()
        }
    }

    /// Put a stack away, topping up matching piles first. Returns what did not fit.
    pub fn add(&mut self, s: Stack) -> u16 {
        Self::add_to(&mut self.slots, s)
    }

    pub(crate) fn add_to(slots: &mut [Stack], mut s: Stack) -> u16 {
        if s.is_empty() {
            return 0;
        }
        let max = s.def().stack;
        let kind = s;
        for slot in slots.iter_mut().filter(|t| !t.is_empty() && t.stacks_with(&kind) && t.n < max) {
            let k = s.n.min(max - slot.n);
            slot.n += k;
            s.n -= k;
            if s.n == 0 {
                return 0;
            }
        }
        for slot in slots.iter_mut().filter(|t| t.is_empty()) {
            *slot = s.take(max);
            if s.n == 0 {
                return 0;
            }
        }
        s.n
    }

    /// Take up to `n` of an item. Returns how many were taken.
    pub fn remove(&mut self, id: ItemId, n: u32) -> u32 {
        Self::remove_from(&mut self.slots, id, n, |_| {})
    }

    pub(crate) fn remove_from(slots: &mut [Stack], id: ItemId, n: u32, mut taken: impl FnMut(Stack)) -> u32 {
        let mut left = n;
        // Drain the pack before the belt, so held items go last.
        for s in slots.iter_mut().rev().filter(|s| s.id == id && s.n > 0) {
            let k = (s.n as u32).min(left);
            taken(s.take(k as u16));
            left -= k;
            if left == 0 {
                break;
            }
        }
        n - left
    }

    /// Left click with `held` on a slot: pick up, put down, merge or swap.
    pub fn click(&mut self, i: usize, held: &mut Stack) {
        let Some(s) = self.slots.get_mut(i) else { return };
        if held.is_empty() {
            *held = std::mem::take(s);
        } else if s.is_empty() {
            *s = held.take(held.def().stack);
        } else if s.stacks_with(held) {
            s.n += held.take(s.def().stack.saturating_sub(s.n)).n;
        } else if held.n <= held.def().stack {
            std::mem::swap(s, held);
        }
    }

    /// Right click: take half, or drop one.
    pub fn click_alt(&mut self, i: usize, held: &mut Stack) {
        let Some(s) = self.slots.get_mut(i) else { return };
        if held.is_empty() {
            *held = s.take(s.n.div_ceil(2));
        } else if s.is_empty() {
            *s = held.take(1);
        } else if s.stacks_with(held) && s.n < s.def().stack {
            s.n += held.take(1).n;
        }
    }

    /// Move as much as fits. Keep the exact remainder in the original slot.
    pub fn send(&mut self, i: usize, to: &mut Inventory) {
        let Some(s) = self.slots.get_mut(i) else { return };
        s.n = to.add(*s);
        if s.is_empty() { *s = Stack::EMPTY; }
    }

    /// Shift-click inside one inventory: belt to pack or back.
    pub fn shuffle(&mut self, i: usize) {
        if self.slots.len() <= BELT || i >= self.slots.len() {
            return;
        }
        let (belt, pack) = self.slots.split_at_mut(BELT);
        let (s, to) = if i < BELT { (&mut belt[i], pack) } else { (&mut pack[i - BELT], belt) };
        s.n = Self::add_to(to, *s);
        if s.is_empty() { *s = Stack::EMPTY; }
    }

    /// Merge partial piles and order the pack; the belt is left alone.
    pub fn tidy(&mut self) {
        let from = if self.slots.len() > BELT { BELT } else { 0 };
        Self::tidy_slots(&mut self.slots[from..]);
    }

    /// Sort every row of storage without reserving a belt (e.g. a coffer).
    pub fn tidy_all(&mut self) {
        Self::tidy_slots(&mut self.slots);
    }

    fn tidy_slots(slots: &mut [Stack]) {
        slots.sort_unstable_by_key(|s| (s.id, s.wear));
        // Matching piles are adjacent. Only the last one written can have room.
        let mut used = 0;
        for i in 0..slots.len() {
            let mut s = slots[i];
            if s.is_empty() {
                continue;
            }
            if used > 0 && slots[used - 1].stacks_with(&s) {
                let prev = &mut slots[used - 1];
                prev.n += s.take(prev.def().stack.saturating_sub(prev.n)).n;
            }
            if !s.is_empty() {
                slots[used] = s;
                used += 1;
            }
        }
        slots[used..].fill(Stack::EMPTY);
    }

    /// Wear down a tool by one use. Returns `true` if it broke.
    pub fn wear(&mut self, i: usize) -> bool {
        let Some(s) = self.slots.get_mut(i) else { return false };
        // Attacks and mining use the held slot. Armour wears only when equipped
        // and absorbing a hit, which is handled by Player::harm.
        let d = s.def();
        if s.is_empty() || d.wear == 0 || !matches!(d.does, Use::Tool { .. } | Use::Bow) {
            return false;
        }
        if s.wear.saturating_add(1) >= d.wear {
            s.take(1);
            return true;
        }
        s.wear += 1;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::id;
    use crate::item::it;

    #[test]
    fn piles_fill_before_new_slots_open() {
        let mut v = Inventory::with_size(3);
        assert_eq!(v.add(Stack::new(id::LOAM, 90)), 0);
        assert_eq!(v.add(Stack::new(id::LOAM, 20)), 0);
        assert_eq!(v.slots[0].n, 99);
        assert_eq!(v.slots[1].n, 11);
        assert_eq!(v.add(Stack::new(it::FLINT_PICK, 2)), 1);
        assert_eq!(v.count(id::LOAM), 110);
    }

    #[test]
    fn clicks_never_create_or_destroy_items() {
        let mut v = Inventory::with_size(4);
        v.add(Stack::new(id::LOAM, 77));
        v.add(Stack::new(it::FLINT, 5));
        let mut held = Stack::EMPTY;
        let mut h = 5u32;
        for _ in 0..4000 {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let i = (h >> 10) as usize % 4;
            match h >> 30 {
                0 | 1 => v.click(i, &mut held),
                2 => v.click_alt(i, &mut held),
                _ => v.tidy(),
            }
            let total = |id| v.count(id) + if held.id == id { held.n as u32 } else { 0 };
            assert_eq!((total(id::LOAM), total(it::FLINT)), (77, 5));
        }
    }

    #[test]
    fn quick_moves_keep_partial_stacks_and_worn_gear() {
        let mut v = Inventory::default();
        let pick = Stack { wear: 33, ..Stack::new(it::IRON_PICK, 1) };
        v.slots.fill(Stack::new(id::LOAM, 99));
        v.slots[2] = pick;
        v.slots[BELT + 2] = Stack::new(it::IRON_PICK, 1);
        v.slots[BELT + 3].n = 92;
        v.shuffle(2);
        assert_eq!(v.slots[2], pick);
        v.shuffle(1);
        assert_eq!(v.slots[1], Stack::new(id::LOAM, 92));
        assert_eq!(v.slots[BELT + 3].n, 99);

        let mut coffer = Inventory::with_size(1);
        coffer.slots[0] = Stack::new(id::LOAM, 96);
        v.send(1, &mut coffer);
        assert_eq!(v.slots[1], Stack::new(id::LOAM, 89));
        assert_eq!(coffer.slots[0].n, 99);
        coffer.send(0, &mut v);
        assert_eq!(coffer.slots[0].n, 89);
        coffer.slots[0] = Stack::EMPTY;
        v.send(2, &mut coffer);
        assert_eq!(coffer.slots[0], pick);
        assert_eq!(v.slots[2], Stack::EMPTY);
        coffer.send(0, &mut v);
        assert_eq!(v.slots[2], pick);
    }

    #[test]
    fn tidy_preserves_belt_wear_and_stack_limits() {
        let mut v = Inventory::default();
        let pick = Stack::new(it::FLINT_PICK, 1);
        let worn = Stack { wear: 45, ..pick };
        v.slots[0] = Stack::new(it::STEW, 3);
        v.slots[BELT..BELT + 7].copy_from_slice(&[
            worn, Stack::new(it::STEW, 6), pick, Stack::new(it::STEW, 16),
            worn, Stack::new(it::STEW, 11), Stack::new(it::STEW, 7),
        ]);
        let belt = v.slots[..BELT].to_vec();
        v.tidy();
        assert_eq!(&v.slots[..BELT], belt);
        assert_eq!(&v.slots[BELT..BELT + 6], &[
            Stack::new(it::STEW, 16), Stack::new(it::STEW, 16), Stack::new(it::STEW, 8),
            pick, worn, worn,
        ]);
        assert!(v.slots[BELT + 6..].iter().all(|s| *s == Stack::EMPTY));
        v.tidy_all();
        assert_eq!(v.slots[2], Stack::new(it::STEW, 11));
        assert_eq!(&v.slots[3..6], &[pick, worn, worn]);
        let once = v.clone();
        v.tidy_all();
        assert_eq!(v, once);
    }

    #[test]
    fn clicks_preserve_wear_and_respect_slot_limits() {
        let mut v = Inventory::with_size(2);
        let worn = Stack { wear: 50, ..Stack::new(it::COPPER_COAT, 1) };
        let fresh = Stack::new(it::COPPER_COAT, 1);
        let mut held = worn;
        v.slots[0] = fresh;
        v.click_alt(0, &mut held);
        assert_eq!((v.slots[0], held), (fresh, worn));
        v.click(0, &mut held);
        assert_eq!((v.slots[0], held), (worn, fresh));
        v.click_alt(1, &mut held);
        v.click_alt(0, &mut held);
        assert_eq!((v.slots[0], v.slots[1], held), (Stack::EMPTY, fresh, worn));
        let mut pails = Stack::new(it::PAIL, 17);
        v.click(0, &mut pails);
        assert_eq!((v.slots[0].n, pails.n), (16, 1));
    }

    #[test]
    fn mining_cannot_break_held_armour() {
        let mut v = Inventory::with_size(1);
        for id in [it::HIDE_HOOD, it::COPPER_COAT, it::IRON_BOOTS, it::FLINT_PICK, it::BOW] {
            let mut last = Stack::new(id, 1);
            last.wear = last.def().wear - 1;
            v.slots[0] = last;
            if matches!(last.def().does, Use::Wear { .. }) {
                assert!(!v.wear(0));
                assert_eq!(v.slots[0], last);
            } else {
                assert!(v.wear(0));
                assert_eq!(v.slots[0], Stack::EMPTY);
            }
        }
    }
}
