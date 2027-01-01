//! Items, tools and what blocks drop.

use crate::block::{Shape, State, Tool, id, id_of, is_sward, meta_of, reg};
use std::sync::LazyLock;

/// Block ids double as item ids; everything else starts at [`FIRST_ITEM`].
pub type ItemId = u16;
pub const FIRST_ITEM: u16 = 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
    Hood,
    Coat,
    Boots,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use {
    /// Puts a block in the world.
    Place(u16),
    Material,
    Tool { tool: Tool, tier: u8 },
    /// Hunger restored, health restored.
    Food { hunger: f32, heal: f32 },
    Wear { slot: Slot, guard: f32 },
    /// Sows a crop on tilled soil.
    Seed(u16),
    /// Carries a fluid block, or `AIR` when empty.
    Pail(u16),
    Bow,
}

#[derive(Clone, Debug)]
pub struct ItemDef {
    pub key: String,
    pub name: String,
    pub does: Use,
    pub stack: u16,
    /// Uses before it breaks; 0 never wears.
    pub wear: u16,
}

/// A pile of identical items. `n == 0` is an empty slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Stack {
    pub id: ItemId,
    pub n: u16,
    pub wear: u16,
}

impl Stack {
    pub const EMPTY: Stack = Stack { id: 0, n: 0, wear: 0 };
    pub const fn new(id: ItemId, n: u16) -> Stack {
        Stack { id, n, wear: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    pub fn def(&self) -> &'static ItemDef {
        item(self.id)
    }
    pub fn stacks_with(&self, o: &Stack) -> bool {
        self.id == o.id && self.wear == o.wear
    }

    /// Split off up to `n` items, retaining the exact wear on both pieces.
    pub fn take(&mut self, n: u16) -> Stack {
        let n = n.min(self.n);
        if n == 0 {
            return Stack::EMPTY;
        }
        let taken = Stack { n, ..*self };
        self.n -= n;
        if self.is_empty() {
            *self = Stack::EMPTY;
        }
        taken
    }
}

macro_rules! items {
    ($($ID:ident => $name:literal, $does:expr, $stack:expr, $wear:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u16)]
        enum Index { $($ID),* }
        /// Ids of items that are not blocks.
        pub mod it { $(pub const $ID: u16 = super::FIRST_ITEM + super::Index::$ID as u16;)* }
        pub(crate) const ITEM_LIMIT: usize = FIRST_ITEM as usize + [$(it::$ID),*].len();
        fn written() -> Vec<ItemDef> {
            vec![$(ItemDef { key: stringify!($ID).to_ascii_lowercase(), name: $name.into(), does: $does, stack: $stack, wear: $wear }),*]
        }
    };
}

const M: Use = Use::Material;
const fn tool(tool: Tool, tier: u8) -> Use {
    Use::Tool { tool, tier }
}
const fn food(hunger: f32, heal: f32) -> Use {
    Use::Food { hunger, heal }
}
const fn wear(slot: Slot, guard: f32) -> Use {
    Use::Wear { slot, guard }
}
use Slot::*;
use Tool::{Axe, Blade, Pick, Sickle, Spade};

items! {
    HAFT => "Haft", M, 99, 0;
    FLINT => "Flint", M, 99, 0;
    COAL => "Coal", M, 99, 0;
    RAW_COPPER => "Raw Copper", M, 99, 0;
    COPPER_BAR => "Copper Bar", M, 99, 0;
    RAW_IRON => "Raw Iron", M, 99, 0;
    IRON_BAR => "Iron Bar", M, 99, 0;
    RAW_SUNMETAL => "Raw Sunmetal", M, 99, 0;
    SUNMETAL_BAR => "Sunmetal Bar", M, 99, 0;
    FELLSPAR => "Fellspar Shard", M, 99, 0;
    RAW_STARSTEEL => "Star Ore", M, 99, 0;
    STARSTEEL_BAR => "Starsteel Bar", M, 99, 0;
    FIBRE => "Plant Fibre", M, 99, 0;
    CORD => "Cord", M, 99, 0;
    HIDE => "Hide", M, 99, 0;
    DOWN => "Down", M, 99, 0;
    LUMEN_DUST => "Lumen Dust", M, 99, 0;
    CARAPACE => "Shard Carapace", M, 99, 0;
    GLOAM_WISP => "Gloam Wisp", M, 99, 0;
    EMBER_HEART => "Ember Heart", M, 99, 0;
    OLD_CORE => "Colossus Core", M, 16, 0;

    BRAMBLEBERRIES => "Brambleberries", food(2.0, 0.0), 99, 0;
    RAW_HAUNCH => "Raw Haunch", food(2.0, 0.0), 99, 0;
    ROAST_HAUNCH => "Roast Haunch", food(8.0, 1.0), 99, 0;
    RAW_FIN => "Glimmerfin", food(1.5, 0.0), 99, 0;
    SMOKED_FIN => "Smoked Glimmerfin", food(6.0, 1.0), 99, 0;
    BARLEY_LOAF => "Barley Loaf", food(6.0, 0.0), 99, 0;
    ROOT => "Emberroot", Use::Seed(id::EMBERROOT), 99, 0;
    ROAST_ROOT => "Roast Emberroot", food(5.0, 0.0), 99, 0;
    BEANS => "Bluebeans", Use::Seed(id::BLUEBEAN), 99, 0;
    STEW => "Wayfarer's Stew", food(14.0, 4.0), 16, 0;
    TONIC => "Moonthistle Tonic", food(1.0, 10.0), 16, 0;
    BARLEY_SEED => "Barley Seed", Use::Seed(id::BARLEY), 99, 0;
    BARLEY_SHEAF => "Barley Sheaf", M, 99, 0;

    FLINT_PICK => "Flint Pick", tool(Pick, 1), 1, 90;
    FLINT_AXE => "Flint Axe", tool(Axe, 1), 1, 90;
    FLINT_SPADE => "Flint Spade", tool(Spade, 1), 1, 90;
    FLINT_BLADE => "Flint Blade", tool(Blade, 1), 1, 90;
    FLINT_SICKLE => "Flint Sickle", tool(Sickle, 1), 1, 90;
    COPPER_PICK => "Copper Pick", tool(Pick, 2), 1, 210;
    COPPER_AXE => "Copper Axe", tool(Axe, 2), 1, 210;
    COPPER_SPADE => "Copper Spade", tool(Spade, 2), 1, 210;
    COPPER_BLADE => "Copper Blade", tool(Blade, 2), 1, 210;
    COPPER_SICKLE => "Copper Sickle", tool(Sickle, 2), 1, 210;
    IRON_PICK => "Iron Pick", tool(Pick, 3), 1, 480;
    IRON_AXE => "Iron Axe", tool(Axe, 3), 1, 480;
    IRON_SPADE => "Iron Spade", tool(Spade, 3), 1, 480;
    IRON_BLADE => "Iron Blade", tool(Blade, 3), 1, 480;
    IRON_SICKLE => "Iron Sickle", tool(Sickle, 3), 1, 480;
    FELLSPAR_PICK => "Fellspar Pick", tool(Pick, 4), 1, 1100;
    FELLSPAR_AXE => "Fellspar Axe", tool(Axe, 4), 1, 1100;
    FELLSPAR_SPADE => "Fellspar Spade", tool(Spade, 4), 1, 1100;
    FELLSPAR_BLADE => "Fellspar Blade", tool(Blade, 4), 1, 1100;
    FELLSPAR_SICKLE => "Fellspar Sickle", tool(Sickle, 4), 1, 1100;
    STARSTEEL_PICK => "Starsteel Pick", tool(Pick, 5), 1, 2600;
    STARSTEEL_AXE => "Starsteel Axe", tool(Axe, 5), 1, 2600;
    STARSTEEL_SPADE => "Starsteel Spade", tool(Spade, 5), 1, 2600;
    STARSTEEL_BLADE => "Starsteel Blade", tool(Blade, 5), 1, 2600;
    STARSTEEL_SICKLE => "Starsteel Sickle", tool(Sickle, 5), 1, 2600;

    HIDE_HOOD => "Hide Hood", wear(Hood, 0.05), 1, 110;
    HIDE_COAT => "Hide Coat", wear(Coat, 0.09), 1, 150;
    HIDE_BOOTS => "Hide Boots", wear(Boots, 0.04), 1, 120;
    COPPER_HOOD => "Copper Helm", wear(Hood, 0.08), 1, 200;
    COPPER_COAT => "Copper Hauberk", wear(Coat, 0.14), 1, 260;
    COPPER_BOOTS => "Copper Greaves", wear(Boots, 0.06), 1, 210;
    IRON_HOOD => "Iron Helm", wear(Hood, 0.12), 1, 380;
    IRON_COAT => "Iron Hauberk", wear(Coat, 0.20), 1, 480;
    IRON_BOOTS => "Iron Greaves", wear(Boots, 0.10), 1, 400;
    STARSTEEL_HOOD => "Starsteel Helm", wear(Hood, 0.17), 1, 1500;
    STARSTEEL_COAT => "Starsteel Hauberk", wear(Coat, 0.30), 1, 1900;
    STARSTEEL_BOOTS => "Starsteel Greaves", wear(Boots, 0.15), 1, 1600;

    BOW => "Hunting Bow", Use::Bow, 1, 320;
    ARROW => "Arrow", M, 99, 0;
    PAIL => "Pail", Use::Pail(id::AIR), 16, 0;
    PAIL_WATER => "Pail of Water", Use::Pail(id::WATER), 1, 0;
    PAIL_EMBER => "Pail of Emberflow", Use::Pail(id::EMBERFLOW), 1, 0;

    BRIAR_CLEAVER => "Briar Cleaver", tool(Axe, 4), 1, 1400;
    PRISM_BOW => "Prism Bow", Use::Bow, 1, 800;
    CHIME_MAUL => "Chime Maul", tool(Pick, 4), 1, 1800;
    BLOOM_REAPER => "Bloom Reaper", tool(Sickle, 5), 1, 2800;
    SOLAR_LANCE => "Solar Lance", tool(Blade, 5), 1, 3000;
    GALE_BOOTS => "Gale Boots", wear(Boots, 0.17), 1, 1800;
    STAR_MANTLE => "Star Mantle", wear(Coat, 0.33), 1, 2400;
    EMBER_DRILL => "Ember Drill", tool(Pick, 5), 1, 5400;
}

pub struct ItemRegistry {
    blocks: Vec<ItemDef>,
    items: Vec<ItemDef>,
}

pub static ITEMS: LazyLock<ItemRegistry> = LazyLock::new(|| ItemRegistry {
    blocks: reg()
        .defs
        .iter()
        .enumerate()
        .map(|(i, d)| ItemDef { key: d.key.clone(), name: d.name.clone(), does: Use::Place(i as u16), stack: 99, wear: 0 })
        .collect(),
    items: written(),
});

pub fn item(i: ItemId) -> &'static ItemDef {
    let r = &*ITEMS;
    if i >= FIRST_ITEM { r.items.get((i - FIRST_ITEM) as usize).unwrap_or(&r.blocks[0]) } else { r.blocks.get(i as usize).unwrap_or(&r.blocks[0]) }
}

/// Extra hunger points spent before the visible meter. Cooking makes a
/// longer-lasting trail meal. Medicine mends wounds without this reserve.
pub fn saturation(i: ItemId) -> f32 {
    match i {
        it::BRAMBLEBERRIES | it::RAW_FIN | it::RAW_HAUNCH => 0.25,
        it::ROAST_ROOT => 1.5,
        it::BARLEY_LOAF => 2.0,
        it::SMOKED_FIN => 3.0,
        it::ROAST_HAUNCH => 4.0,
        it::STEW => 6.0,
        _ => 0.0,
    }
}

pub fn item_by_key(key: &str) -> Option<ItemId> {
    let r = &*ITEMS;
    r.items
        .iter()
        .position(|d| d.key == key)
        .map(|i| i as u16 + FIRST_ITEM)
        .or_else(|| r.blocks.iter().position(|d| d.key == key).map(|i| i as u16))
}

/// Everything a builder may take freely, in catalogue order.
pub fn catalogue() -> Vec<ItemId> {
    let blocks = reg().defs.iter().enumerate().filter(|(_, d)| !d.hidden).map(|(i, _)| i as u16);
    blocks.chain((0..ITEMS.items.len()).map(|i| i as u16 + FIRST_ITEM)).collect()
}

/// Mining speed for a tool tier.
pub fn tier_speed(tier: u8) -> f32 {
    [1.0, 2.6, 4.2, 6.6, 9.5, 14.0][tier.min(5) as usize]
}

/// Damage dealt by hitting something with this item.
pub fn attack_power(s: &Stack) -> f32 {
    if s.is_empty() {
        return 1.5;
    }
    match s.id {
        it::BRIAR_CLEAVER => return 10.0,
        it::CHIME_MAUL => return 9.0,
        it::BLOOM_REAPER => return 11.0,
        it::SOLAR_LANCE => return 14.0,
        _ => {}
    }
    match s.def().does {
        Use::Tool { tool: Tool::Blade, tier } => 3.0 + tier as f32 * 1.9,
        Use::Tool { tool: Tool::Axe, tier } => 2.5 + tier as f32 * 1.6,
        Use::Tool { tier, .. } => 1.8 + tier as f32 * 0.9,
        _ => 1.5,
    }
}

/// Whether breaking this block with this tool yields anything.
pub fn harvests(s: State, held: &Stack) -> bool {
    let d = reg().def(s);
    if d.tier == 0 {
        return true;
    }
    matches!(held.def().does, Use::Tool { tool, tier } if !held.is_empty() && tool == d.tool && tier >= d.tier)
}

/// Name the least expensive tool that actually yields drops. Keep the
/// hint tied to the block and tool data when new materials are added.
pub fn required_tool(s: State) -> Option<&'static str> {
    let d = reg().def(s);
    if d.tier == 0 { return None; }
    ITEMS.items.iter().filter_map(|def| match def.does {
        Use::Tool { tool, tier } if tool == d.tool && tier >= d.tier => Some((tier, def.name.as_str())),
        _ => None,
    }).min_by_key(|&(tier, _)| tier).map(|(_, name)| name)
}

/// Seconds to break a block with the held item, or `None` if it cannot be broken.
pub fn break_time(s: State, held: &Stack) -> Option<f32> {
    let d = reg().def(s);
    if d.hardness < 0.0 {
        return None;
    }
    if d.hardness == 0.0 {
        return Some(0.0);
    }
    let speed = match held.def().does {
        Use::Tool { tool, tier } if !held.is_empty() && (tool == d.tool || (tool == Tool::Blade && matches!(d.shape, Shape::Leaves))) => tier_speed(tier),
        _ => 1.0,
    };
    let penalty = if harvests(s, held) { 1.0 } else { 3.5 };
    // Rock is slow going without the right tool.
    let bare = if speed == 1.0 && d.tool == Tool::Pick { 1.8 } else { 1.0 };
    Some(d.hardness * penalty * bare / speed)
}

/// What a block turns into when broken. `roll` supplies random numbers in 0..1.
pub fn drops(s: State, held: &Stack, mut roll: impl FnMut() -> f32) -> Vec<Stack> {
    if !harvests(s, held) {
        return Vec::new();
    }
    let b = id_of(s);
    let one = |i: ItemId| vec![Stack::new(i, 1)];
    // Between `lo` and `hi` of something.
    let some = |i: ItemId, lo: u16, hi: u16, r: f32| {
        let n = lo + ((r * (hi - lo + 1) as f32) as u16).min(hi - lo);
        if n == 0 { Vec::new() } else { vec![Stack::new(i, n)] }
    };
    let sickle = matches!(held.def().does, Use::Tool { tool: Tool::Sickle, .. }) && !held.is_empty();
    match b {
        id::AIR | id::WATER | id::EMBERFLOW | id::UNDERBONE | id::PUSHER_HEAD | id::WAYSTONE_TOP => Vec::new(),
        id::FELLSTONE => one(id::RUBBLE),
        i if is_sward(i) || matches!(i, id::TILLED | id::TILLED_WET) => one(id::LOAM),
        id::GLOWMOSS => {
            let mut v = one(id::DARKFELL);
            v.extend(some(it::LUMEN_DUST, 0, 1, roll()));
            v
        }
        id::SCREE => {
            if roll() < 0.28 { one(it::FLINT) } else { one(id::SCREE) }
        }
        id::COAL_SEAM => some(it::COAL, 1, 2, roll()),
        id::COPPER_SEAM => some(it::RAW_COPPER, 1, 3, roll()),
        id::IRON_SEAM => some(it::RAW_IRON, 1, 2, roll()),
        id::SUNMETAL_SEAM => some(it::RAW_SUNMETAL, 1, 2, roll()),
        id::FELLSPAR_SEAM => some(it::FELLSPAR, 1, 3, roll()),
        id::STARSTEEL_SEAM => one(it::RAW_STARSTEEL),
        id::CRYSTAL_SPRIG => some(it::FELLSPAR, 0, 1, roll()),
        id::LUMEN_CAP | id::HANGING_VINE => some(it::LUMEN_DUST, 1, 2, roll()),
        _ if matches!(reg().def(s).shape, Shape::Leaves) => {
            if sickle {
                one(b)
            } else {
                let mut v = Vec::new();
                if roll() < 0.10 {
                    v.push(Stack::new(it::HAFT, 1));
                }
                if roll() < 0.05 {
                    v.push(Stack::new(it::FIBRE, 1));
                }
                v
            }
        }
        id::SUN_GRASS | id::DUSK_GRASS | id::EMBER_GRASS | id::TEAL_GRASS | id::FROST_TUFT | id::CAVE_FERN | id::DRY_SHRUB => {
            if sickle {
                return some(it::FIBRE, 1, 3, roll());
            }
            let r = roll();
            if b == id::DRY_SHRUB {
                some(it::HAFT, 1, 2, roll())
            } else if r < 0.30 {
                one(it::FIBRE)
            } else if r < 0.42 && b == id::SUN_GRASS {
                one(it::BARLEY_SEED)
            } else if r < 0.36 && b == id::EMBER_GRASS {
                one(it::ROOT)
            } else if r < 0.36 && b == id::TEAL_GRASS {
                one(it::BEANS)
            } else {
                Vec::new()
            }
        }
        // A sickle keeps dye and textile plants intact. Bare hands strip fibre.
        id::REED | id::SEA_RIBBON | id::COTTON_GRASS | id::AGAVE if sickle => one(b),
        id::REED | id::COTTON_GRASS | id::AGAVE => some(it::FIBRE, 1, 2, roll()),
        id::BRAMBLEBERRY => some(it::BRAMBLEBERRIES, 2, 4, roll()),
        id::SEA_RIBBON => one(it::FIBRE),
        id::BARLEY => {
            if meta_of(s) & 7 == 7 {
                let mut v = some(it::BARLEY_SHEAF, 1, 3, roll());
                v.extend(some(it::BARLEY_SEED, 1, 2, roll()));
                v
            } else {
                one(it::BARLEY_SEED)
            }
        }
        id::EMBERROOT => if meta_of(s) & 7 == 7 { some(it::ROOT, 2, 4, roll()) } else { one(it::ROOT) },
        id::BLUEBEAN => if meta_of(s) & 7 == 7 { some(it::BEANS, 2, 5, roll()) } else { one(it::BEANS) },
        id::SNOW_COVER => Vec::new(),
        id::KILN_LIT => one(id::KILN),
        id::LAMP_ON => one(id::LAMP),
        _ if matches!(reg().def(s).shape, Shape::Glass) && !sickle => Vec::new(),
        // The upper half of a door is not a second door.
        id::DOOR | id::DOOR_IRON if meta_of(s) & 8 != 0 => Vec::new(),
        _ if matches!(reg().def(s).shape, Shape::Slab) && meta_of(s) & 2 != 0 => vec![Stack::new(b, 2)],
        _ => one(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn better_tools_are_faster_and_unlock_seams() {
        let flint = Stack::new(it::FLINT_PICK, 1);
        let iron = Stack::new(it::IRON_PICK, 1);
        assert!(break_time(id::FELLSTONE, &iron) < break_time(id::FELLSTONE, &flint));
        assert!(break_time(id::FELLSTONE, &flint) < break_time(id::FELLSTONE, &Stack::EMPTY));
        assert!(drops(id::FELLSPAR_SEAM, &flint, || 0.5).is_empty());
        assert_eq!(required_tool(id::FELLSPAR_SEAM), Some("Iron Pick"));
        assert_eq!(required_tool(id::FELLSTONE), None);
        assert_eq!(drops(id::FELLSPAR_SEAM, &iron, || 0.5)[0].id, it::FELLSPAR);
        assert_eq!(break_time(id::UNDERBONE, &iron), None);
    }

    #[test]
    fn keys_resolve_both_ways() {
        for i in catalogue() {
            assert_eq!(item_by_key(&item(i).key), Some(i), "{}", item(i).key);
        }
    }

    #[test]
    fn regional_blocks_are_placeable_in_shape_and_respect_wander_drops() {
        let options = catalogue();
        let sickle = Stack::new(it::FLINT_SICKLE, 1);
        for b in id::HEATHER_SWARD..=id::ROSE_BRICK {
            assert!(options.contains(&b));
            assert_eq!(item(b).does, Use::Place(b));
            let drop = if is_sward(b) { id::LOAM } else { b };
            assert_eq!(drops(b, &sickle, || 0.5), [Stack::new(drop, 1)]);
        }
        for b in id::BLOSSOM_LEAF..=id::PLUM_LEAF {
            assert!(drops(b, &Stack::EMPTY, || 0.5).is_empty());
            assert_eq!(drops(b, &Stack::EMPTY, || 0.0), [Stack::new(it::HAFT, 1), Stack::new(it::FIBRE, 1)]);
        }
    }

    #[test]
    fn cutting_dyes_keeps_bare_hand_fibre_available() {
        let sickle = Stack::new(it::FLINT_SICKLE, 1);
        for plant in [id::REED, id::SEA_RIBBON, id::COTTON_GRASS, id::AGAVE] {
            assert_eq!(drops(plant, &sickle, || 0.9), [Stack::new(plant, 1)]);
            assert_eq!(drops(plant, &Stack::EMPTY, || 0.0), [Stack::new(it::FIBRE, 1)]);
        }
        assert_eq!(drops(id::REED, &Stack::EMPTY, || 0.9), [Stack::new(it::FIBRE, 2)]);
    }

    #[test]
    fn unsuccessful_rolls_leave_no_empty_drops() {
        assert!(drops(id::CRYSTAL_SPRIG, &Stack::EMPTY, || 0.0).is_empty());
        assert_eq!(drops(id::GLOWMOSS, &Stack::EMPTY, || 0.0), [Stack::new(id::DARKFELL, 1)]);
    }
}
