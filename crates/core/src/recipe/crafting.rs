use super::{Recipe, Station};
use crate::inventory::{BELT, Inventory, PACK};
use crate::item::{ITEM_LIMIT, ItemId, Stack};

/// Sort ready recipes first, keeping the reason a recipe is unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CraftStatus {
    Ready,
    Full,
    Missing,
    Away,
}

#[derive(Clone, Copy, Default)]
struct Stock {
    count: u32,
    smallest: u16,
    /// Total room in matching unworn piles, capped at the largest possible result.
    room: u16,
}

#[derive(Clone, Copy)]
struct FirstPile {
    line: usize,
    slot: usize,
}

/// Read-only view for one pass through the recipe book. Borrowing the pack
/// prevents stale counts even when a caller edits its public slots directly.
pub struct Crafting<'a> {
    pack: &'a Inventory,
    stations: &'a [Station],
    stock: [Stock; ITEM_LIMIT],
    has_space: bool,
}

impl<'a> Crafting<'a> {
    pub fn new(pack: &'a Inventory, stations: &'a [Station]) -> Self {
        let mut stock = [Stock::default(); ITEM_LIMIT];
        let mut has_space = false;
        for s in &pack.slots {
            if s.is_empty() {
                has_space = true;
            } else if let Some(entry) = stock.get_mut(s.id as usize) {
                entry.smallest = if entry.count == 0 { s.n } else { entry.smallest.min(s.n) };
                entry.count += s.n as u32;
                if s.wear == 0 {
                    entry.room = entry.room.saturating_add(s.def().stack.saturating_sub(s.n));
                }
            }
        }
        Self { pack, stations, stock, has_space }
    }

    pub fn count(&self, id: ItemId) -> u32 {
        self.stock.get(id as usize).map_or_else(|| self.pack.count(id), |s| s.count)
    }

    pub fn status(&self, recipe: &Recipe) -> CraftStatus {
        if !self.stations.contains(&recipe.at) {
            return CraftStatus::Away;
        }
        if !recipe.enough(|id| self.count(id)) {
            return CraftStatus::Missing;
        }
        if !recipe.repeats_ingredient() && let Some(status) = self.room_for(recipe) {
            return status;
        }
        // Custom recipes can share ingredients, consume their own output type
        // or produce several stacks. Simulate those cases exactly.
        with_buffer(self.pack.slots.len(), |trial| recipe.try_make(&self.pack.slots, trial).0)
    }

    fn room_for(&self, recipe: &Recipe) -> Option<CraftStatus> {
        let out = recipe.out;
        if out.n > out.def().stack || out.wear != 0 {
            return None;
        }
        if self.has_space || self.stock.get(out.id as usize)?.room >= out.n {
            return Some(CraftStatus::Ready);
        }
        // A whole input pile can be spent if the smallest one fits within
        // its line's budget. try_make can then free at least one slot.
        for need in &recipe.needs {
            for &id in &need.any {
                if id == out.id {
                    return None;
                }
                let min = self.stock.get(id as usize)?.smallest;
                if min > 0 && min <= need.n {
                    return Some(CraftStatus::Ready);
                }
            }
        }
        Some(CraftStatus::Full)
    }

    /// Visit (need index, stack, missing) for a recipe diagram. Show actual
    /// payment order, including alternate materials needed to free a slot.
    pub fn ingredients(&self, recipe: &Recipe, visit: impl FnMut(usize, Stack, bool)) {
        let slots = &self.pack.slots;
        with_buffer(slots.len(), |trial| {
            let first = if self.has_space && recipe.out.n <= recipe.out.def().stack {
                None
            } else {
                recipe.try_make(slots, trial).1
            };
            trial.copy_from_slice(slots);
            recipe.spend(trial, first, visit);
        });
    }

    /// Count consecutive successful crafts, including the space each one uses.
    pub fn batch_size(&self, recipe: &Recipe, limit: usize) -> usize {
        if !self.stations.contains(&recipe.at) {
            return 0;
        }
        with_buffer(self.pack.slots.len(), |trial| {
            trial.copy_from_slice(&self.pack.slots);
            (0..limit).take_while(|_| recipe.craft_slots(trial)).count()
        })
    }
}

// Keep normal pack transactions on the stack, including five-at-a-time previews.
// Inventory::with_size also permits larger, non-player inventories.
fn with_buffer<T>(len: usize, f: impl FnOnce(&mut [Stack]) -> T) -> T {
    let mut buf = [Stack::EMPTY; BELT + PACK];
    if let Some(trial) = buf.get_mut(..len) {
        f(trial)
    } else {
        f(&mut vec![Stack::EMPTY; len])
    }
}

impl Recipe {
    /// Checks ingredients only. Use [Crafting::status] for room and station checks.
    pub fn craftable(&self, inv: &Inventory) -> bool {
        if !self.enough(|id| inv.count(id)) {
            return false;
        }
        !self.repeats_ingredient() || with_buffer(inv.slots.len(), |trial| {
            trial.copy_from_slice(&inv.slots);
            self.spend(trial, None, |_, _, _| {})
        })
    }

    fn enough(&self, count: impl Fn(ItemId) -> u32) -> bool {
        self.needs.iter().all(|need| {
            let mut left = need.n as u32;
            for &id in &need.any {
                left = left.saturating_sub(count(id));
                if left == 0 {
                    break;
                }
            }
            left == 0
        })
    }

    fn repeats_ingredient(&self) -> bool {
        self.needs.iter().enumerate().any(|(i, need)| {
            need.any.iter().enumerate().any(|(j, id)| {
                need.any[..j].contains(id) || self.needs[..i].iter().any(|n| n.any.contains(id))
            })
        })
    }

    /// Consume ingredients and store the whole result or leave every slot intact.
    /// The simulation handles the station check.
    pub fn craft(&self, inv: &mut Inventory) -> bool {
        self.craft_slots(&mut inv.slots)
    }

    fn craft_slots(&self, slots: &mut [Stack]) -> bool {
        with_buffer(slots.len(), |trial| {
            if self.try_make(slots, trial).0 != CraftStatus::Ready {
                return false;
            }
            slots.copy_from_slice(trial);
            true
        })
    }

    fn try_make(&self, original: &[Stack], trial: &mut [Stack]) -> (CraftStatus, Option<FirstPile>) {
        trial.copy_from_slice(original);
        if !self.spend(trial, None, |_, _, _| {}) {
            return (CraftStatus::Missing, None);
        }
        if Inventory::add_to(trial, self.out) == 0 {
            return (CraftStatus::Ready, None);
        }
        // Every book recipe outputs at most one stack. If the usual payment
        // blocked the craft, retry with one whole pile reserved for spending.
        if let Some(first) = self.pile_to_empty(original) {
            trial.copy_from_slice(original);
            if self.spend(trial, Some(first), |_, _, _| {}) && Inventory::add_to(trial, self.out) == 0 {
                return (CraftStatus::Ready, Some(first));
            }
        }
        (CraftStatus::Full, None)
    }

    fn pile_to_empty(&self, slots: &[Stack]) -> Option<FirstPile> {
        // Keep the normal material mix if possible. Otherwise substitute as
        // few units as needed, retaining recipe and pack order for ties.
        let mut best = None;
        let mut fewest = u16::MAX;
        for (line, need) in self.needs.iter().enumerate() {
            let mut left = need.n;
            for &id in &need.any {
                let budget = left;
                for (slot, s) in slots.iter().enumerate().rev().filter(|(_, s)| s.id == id && !s.is_empty()) {
                    left = left.saturating_sub(s.n);
                    let extra = s.n.saturating_sub(budget);
                    if s.n <= need.n && (best.is_none() || extra < fewest) {
                        best = Some(FirstPile { line, slot });
                        if extra == 0 {
                            return best;
                        }
                        fewest = extra;
                    }
                }
            }
        }
        best
    }

    fn spend(&self, slots: &mut [Stack], first: Option<FirstPile>, mut visit: impl FnMut(usize, Stack, bool)) -> bool {
        let mut complete = true;
        for (line, need) in self.needs.iter().enumerate() {
            let mut left = need.n as u32;
            if let Some(pile) = first.filter(|p| p.line == line) {
                let stack = std::mem::take(&mut slots[pile.slot]);
                left -= stack.n as u32;
                visit(line, stack, false);
            }
            for &id in &need.any {
                if left == 0 {
                    break;
                }
                left -= Inventory::remove_from(slots, id, left, |s| visit(line, s, false));
            }
            if left != 0 {
                complete = false;
                if let Some(&id) = need.any.first() {
                    visit(line, Stack::new(id, left as u16), true);
                }
            }
        }
        complete
    }
}
