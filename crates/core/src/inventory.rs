//! Slots that hold item stacks.

use crate::item::{ItemId, Stack};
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
        self.slots.iter().filter(|s| s.id == id).map(|s| s.n as u32).sum()
    }

    /// Put a stack away, topping up matching piles first. Returns what did not fit.
    pub fn add(&mut self, mut s: Stack) -> u16 {
        if s.is_empty() {
            return 0;
        }
        let max = s.def().stack;
        let kind = s;
        for slot in self.slots.iter_mut().filter(|t| !t.is_empty() && t.stacks_with(&kind) && t.n < max) {
            let k = s.n.min(max - slot.n);
            slot.n += k;
            s.n -= k;
            if s.n == 0 {
                return 0;
            }
        }
        for slot in self.slots.iter_mut().filter(|t| t.is_empty()) {
            let k = s.n.min(max);
            *slot = Stack { n: k, ..s };
            s.n -= k;
            if s.n == 0 {
                return 0;
            }
        }
        s.n
    }

    /// Take up to `n` of an item. Returns how many were taken.
    pub fn remove(&mut self, id: ItemId, n: u32) -> u32 {
        let mut left = n;
        // Drain the pack before the belt, so held items go last.
        for s in self.slots.iter_mut().rev().filter(|s| s.id == id && s.n > 0) {
            let k = (s.n as u32).min(left);
            s.n -= k as u16;
            left -= k;
            if s.n == 0 {
                *s = Stack::EMPTY;
            }
            if left == 0 {
                break;
            }
        }
        n - left
    }

    /// Left click with `held` on a slot: pick up, put down, merge or swap.
    pub fn click(&mut self, i: usize, held: &mut Stack) {
        let Some(s) = self.slots.get_mut(i) else { return };
        if !held.is_empty() && !s.is_empty() && s.stacks_with(held) {
            let k = held.n.min(s.def().stack - s.n.min(s.def().stack));
            s.n += k;
            held.n -= k;
            if held.n == 0 {
                *held = Stack::EMPTY;
            }
        } else {
            std::mem::swap(s, held);
        }
    }

    /// Right click: take half, or drop one.
    pub fn click_alt(&mut self, i: usize, held: &mut Stack) {
        let Some(s) = self.slots.get_mut(i) else { return };
        if held.is_empty() {
            let k = s.n.div_ceil(2);
            *held = Stack { n: k, ..*s };
            s.n -= k;
            if s.n == 0 {
                *s = Stack::EMPTY;
            }
            if held.n == 0 {
                *held = Stack::EMPTY;
            }
        } else if s.is_empty() || (s.stacks_with(held) && s.n < s.def().stack) {
            *s = Stack { n: s.n + 1, ..*held };
            held.n -= 1;
            if held.n == 0 {
                *held = Stack::EMPTY;
            }
        }
    }

    /// Move a whole slot into another inventory, or a range of this one.
    pub fn send(&mut self, i: usize, to: &mut Inventory) {
        let s = std::mem::take(&mut self.slots[i]);
        let left = to.add(s);
        if left > 0 {
            self.slots[i] = Stack { n: left, ..s };
        }
    }

    /// Shift-click inside one inventory: belt to pack or back.
    pub fn shuffle(&mut self, i: usize) {
        if self.slots.len() <= BELT {
            return;
        }
        let s = std::mem::take(&mut self.slots[i]);
        let mut part = Inventory { slots: if i < BELT { self.slots[BELT..].to_vec() } else { self.slots[..BELT].to_vec() } };
        let left = part.add(s);
        let at = if i < BELT { BELT } else { 0 };
        self.slots[at..at + part.slots.len()].copy_from_slice(&part.slots);
        if left > 0 {
            self.slots[i] = Stack { n: left, ..s };
        }
    }

    /// Merge partial piles and order the pack; the belt is left alone.
    pub fn tidy(&mut self) {
        let from = if self.slots.len() > BELT { BELT } else { 0 };
        let mut all: Vec<Stack> = self.slots[from..].iter().copied().filter(|s| !s.is_empty()).collect();
        all.sort_by_key(|s| (s.id, s.wear));
        let mut out = Inventory::with_size(self.slots.len() - from);
        for s in all {
            out.add(s);
        }
        self.slots[from..].copy_from_slice(&out.slots);
    }

    /// Wear down a tool by one use. Returns `true` if it broke.
    pub fn wear(&mut self, i: usize) -> bool {
        let s = &mut self.slots[i];
        let max = s.def().wear;
        if s.is_empty() || max == 0 {
            return false;
        }
        s.wear += 1;
        if s.wear >= max {
            *s = Stack::EMPTY;
            return true;
        }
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
}
