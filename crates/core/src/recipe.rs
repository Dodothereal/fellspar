//! Crafting. Recipes list what they need and which station must be nearby;
//! there is no grid to memorise.

use crate::block::{id, reg};
use crate::item::{ItemId, Stack, it};
use std::sync::LazyLock;

mod crafting;
pub use crafting::{CraftStatus, Crafting};

#[cfg(test)]
mod transactions;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Station {
    Hand,
    Bench,
    Loom,
    Anvil,
}

impl Station {
    pub fn name(self) -> &'static str {
        match self {
            Station::Hand => "By hand",
            Station::Bench => "Workbench",
            Station::Loom => "Loom",
            Station::Anvil => "Anvil",
        }
    }
    pub fn block(self) -> Option<u16> {
        match self {
            Station::Hand => None,
            Station::Bench => Some(id::WORKBENCH),
            Station::Loom => Some(id::LOOM),
            Station::Anvil => Some(id::ANVIL),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Group {
    Tools,
    Gear,
    Building,
    Home,
    Machines,
    Food,
}

impl Group {
    pub const ALL: [Group; 6] = [Group::Tools, Group::Gear, Group::Building, Group::Home, Group::Machines, Group::Food];
    pub fn name(self) -> &'static str {
        match self {
            Group::Tools => "Tools",
            Group::Gear => "Gear",
            Group::Building => "Building",
            Group::Home => "Home",
            Group::Machines => "Machines",
            Group::Food => "Food",
        }
    }
}

/// One line of a recipe: any of `any`, `n` in total.
#[derive(Clone, Debug)]
pub struct Need {
    pub any: Vec<ItemId>,
    pub n: u16,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub out: Stack,
    pub needs: Vec<Need>,
    pub at: Station,
    pub group: Group,
}

pub const LOGS: &[u16] = &[id::LANTERN_LOG, id::DUSK_LOG, id::CINDER_LOG, id::RIME_LOG, id::FEN_LOG, id::DUSK_ROOT, id::FEN_ROOT];
pub const PLANKS: &[u16] = &[id::LANTERN_PLANK, id::DUSK_PLANK, id::CINDER_PLANK, id::RIME_PLANK, id::FEN_PLANK];
const FELTS: &[u16] = &[id::FELT_WHITE, id::FELT_GREY, id::FELT_INK, id::FELT_RED, id::FELT_OCHRE, id::FELT_MOSS, id::FELT_TEAL, id::FELT_INDIGO];

pub static RECIPES: LazyLock<Vec<Recipe>> = LazyLock::new(build);

fn build() -> Vec<Recipe> {
    use Group::*;
    use Station::*;
    let mut v = Vec::new();
    let mut add = |group: Group, at: Station, out: ItemId, n: u16, needs: &[(&[ItemId], u16)]| {
        v.push(Recipe { out: Stack::new(out, n), needs: needs.iter().map(|&(a, n)| Need { any: a.to_vec(), n }).collect(), at, group });
    };

    // First steps
    for (log, plank) in [(id::LANTERN_LOG, id::LANTERN_PLANK), (id::DUSK_LOG, id::DUSK_PLANK), (id::CINDER_LOG, id::CINDER_PLANK), (id::RIME_LOG, id::RIME_PLANK), (id::FEN_LOG, id::FEN_PLANK)] {
        add(Building, Hand, plank, 4, &[(&[log], 1)]);
    }
    add(Building, Hand, id::DUSK_PLANK, 4, &[(&[id::DUSK_ROOT], 1)]);
    add(Building, Hand, id::FEN_PLANK, 4, &[(&[id::FEN_ROOT], 1)]);
    add(Tools, Hand, it::HAFT, 4, &[(PLANKS, 2)]);
    add(Tools, Hand, it::CORD, 1, &[(&[it::FIBRE], 3)]);
    add(Home, Hand, id::WORKBENCH, 1, &[(PLANKS, 6)]);
    add(Home, Hand, id::WICK, 4, &[(&[it::HAFT], 1), (&[it::COAL, it::FIBRE], 1)]);

    // Tools share one shape per kind
    for (mat, tier, at) in [(it::FLINT, 0u16, Bench), (it::COPPER_BAR, 1, Anvil), (it::IRON_BAR, 2, Anvil), (it::FELLSPAR, 3, Anvil), (it::STARSTEEL_BAR, 4, Anvil)] {
        let first = it::FLINT_PICK + tier * 5;
        for (k, n) in [(0, 3), (1, 3), (2, 1), (3, 2), (4, 2)] {
            let bind: &[(&[ItemId], u16)] = &[(&[mat], n), (&[it::HAFT], 2), (&[it::CORD], 1)];
            add(Tools, at, first + k, 1, bind);
        }
    }
    add(Tools, Bench, it::BOW, 1, &[(&[it::HAFT], 3), (&[it::CORD], 3)]);
    add(Tools, Bench, it::ARROW, 6, &[(&[it::HAFT], 1), (&[it::FLINT], 1), (&[it::DOWN], 1)]);
    add(Tools, Anvil, it::PAIL, 1, &[(&[it::IRON_BAR, it::COPPER_BAR], 3)]);

    for (mat, first, at) in [(it::HIDE, it::HIDE_HOOD, Loom), (it::COPPER_BAR, it::COPPER_HOOD, Anvil), (it::IRON_BAR, it::IRON_HOOD, Anvil), (it::STARSTEEL_BAR, it::STARSTEEL_HOOD, Anvil)] {
        for (k, n) in [(0, 4), (1, 7), (2, 4)] {
            add(Gear, at, first + k, 1, &[(&[mat], n), (&[it::CORD], 2)]);
        }
    }

    // Stonework
    add(Building, Bench, id::FELL_BRICK, 4, &[(&[id::RUBBLE, id::FELLSTONE], 4)]);
    add(Building, Bench, id::FELL_TILE, 4, &[(&[id::FELLSTONE, id::FELL_BRICK], 4)]);
    add(Building, Bench, id::FELL_CARVED, 1, &[(&[id::FELL_BRICK], 2)]);
    add(Building, Bench, id::MOSSY_BRICK, 2, &[(&[id::FELL_BRICK], 2), (&[it::FIBRE], 1)]);
    add(Building, Bench, id::DARK_BRICK, 4, &[(&[id::DARKFELL], 4)]);
    add(Building, Bench, id::CHALK_BRICK, 4, &[(&[id::CHALK], 4)]);
    add(Building, Bench, id::OCHRE_BRICK, 4, &[(&[id::OCHRESTONE], 4)]);
    add(Building, Bench, id::BASALT_BRICK, 4, &[(&[id::BASALT], 4)]);
    add(Building, Bench, id::BASALT_PILLAR, 2, &[(&[id::BASALT], 2)]);
    add(Building, Bench, id::MARBLE_TILE, 4, &[(&[id::MARBLE], 4)]);
    add(Building, Bench, id::MARBLE_POLISHED, 2, &[(&[id::MARBLE], 2), (&[it::SUNMETAL_BAR], 1)]);
    add(Building, Bench, id::CINDER_BRICK, 4, &[(&[id::CINDERROCK], 4)]);
    add(Building, Bench, id::ROSE_BRICK, 4, &[(&[id::ROSESTONE, id::JASPER], 4)]);
    add(Building, Bench, id::AZURE_TILE, 4, &[(&[id::OCHRE_BRICK], 4), (&[id::VERDIGRIS], 1)]);
    add(Building, Bench, id::THATCH, 2, &[(&[it::BARLEY_SHEAF, it::FIBRE], 4)]);

    // House walls, roofing and paving. The two roof coverings and both
    // floorboards and pavers can also be cut into steps and half blocks.
    add(Building, Bench, id::LIME_PLASTER, 4, &[(&[id::CHALK, id::TRAVERTINE], 1), (&[id::SAND, id::OCHRE_SAND], 3)]);
    add(Building, Bench, id::TIMBER_FRAME, 4, &[(&[id::LIME_PLASTER], 2), (PLANKS, 2)]);
    add(Building, Bench, id::BOUND_BEAM, 4, &[(PLANKS, 4), (&[it::COPPER_BAR], 1)]);
    add(Building, Bench, id::CLAY_ROOF, 4, &[(&[id::OCHRE_BRICK], 4)]);
    add(Building, Bench, id::SLATE_SHINGLE, 4, &[(&[id::BASALT, id::RUBBLE], 4), (&[it::COAL], 1)]);
    add(Building, Bench, id::RIVER_PAVING, 4, &[(&[id::SCREE, id::RUBBLE], 3), (&[id::SAND, id::OCHRE_SAND], 1)]);
    add(Building, Bench, id::SUNBELL_MOSAIC, 4, &[(&[id::LIME_PLASTER], 4), (&[id::SUNBELL], 1), (&[id::SKYFLAX, id::STARFLOWER], 1)]);
    add(Building, Bench, id::PARQUET, 4, &[(PLANKS, 4)]);
    add(Building, Bench, id::WOVEN_RUSHES, 2, &[(&[it::FIBRE], 4)]);
    add(Building, Bench, id::LATTICE_GLASS, 4, &[(&[id::GLASS], 4), (&[it::COPPER_BAR], 1)]);
    add(Home, Bench, id::WICKLIGHT, 2, &[(PLANKS, 2), (&[it::FIBRE], 2), (&[id::WICK], 2)]);
    add(Home, Bench, id::BOOKSHELF, 1, &[(PLANKS, 4), (&[it::FIBRE], 3), (&[it::CORD], 1)]);

    for (i, d) in reg().defs.iter().enumerate() {
        if d.base == 0 {
            continue;
        }
        let i = i as u16;
        if reg().slab_of(d.base) == Some(i) {
            add(Building, Bench, i, 2, &[(&[d.base], 1)]);
        } else if reg().stair_of(d.base) == Some(i) {
            add(Building, Bench, i, 4, &[(&[d.base], 3)]);
        } else {
            add(Building, Bench, i, 3, &[(&[d.base], 2)]);
        }
    }
    for (plate, bar) in [(id::COPPER_PLATE, it::COPPER_BAR), (id::IRON_PLATE, it::IRON_BAR), (id::SUNMETAL_PLATE, it::SUNMETAL_BAR), (id::STARSTEEL_PLATE, it::STARSTEEL_BAR)] {
        add(Building, Anvil, plate, 1, &[(&[bar], 4)]);
    }
    add(Building, Bench, id::COPPER_PATINA, 1, &[(&[id::COPPER_PLATE], 1), (&[id::SALT], 1)]);
    for (glass, dye) in [(id::GLASS_AMBER, id::SUNBELL), (id::GLASS_TEAL, id::SKYFLAX), (id::GLASS_ROSE, id::EMBER_POPPY)] {
        add(Building, Bench, glass, 4, &[(&[id::GLASS], 4), (&[dye], 1)]);
    }

    // Keep a crest for display or work it into its keeper's signature gear.
    add(Tools, Bench, it::BRIAR_CLEAVER, 1, &[(&[id::THORN_CREST], 1), (&[it::HAFT], 2), (&[it::CORD], 1)]);
    add(Tools, Bench, it::PRISM_BOW, 1, &[(&[id::GLASS_CREST], 1), (&[it::HAFT], 3), (&[it::CORD], 2)]);
    add(Tools, Bench, it::CHIME_MAUL, 1, &[(&[id::CHIME_CREST], 1), (&[it::HAFT], 2), (&[it::COPPER_BAR], 2)]);
    add(Tools, Anvil, it::BLOOM_REAPER, 1, &[(&[id::BLOOM_CREST], 1), (&[it::HAFT], 3), (&[it::FELLSPAR], 2)]);
    add(Tools, Anvil, it::SOLAR_LANCE, 1, &[(&[id::SUN_CREST], 1), (&[it::HAFT], 3), (&[it::SUNMETAL_BAR], 2)]);
    add(Tools, Anvil, it::EMBER_DRILL, 1, &[(&[id::KILN_CREST], 1), (&[it::IRON_BAR], 5), (&[it::EMBER_HEART], 2)]);
    add(Gear, Anvil, it::STAR_MANTLE, 1, &[(&[id::MOON_CREST], 1), (&[it::DOWN], 6), (&[it::STARSTEEL_BAR], 3)]);
    add(Gear, Anvil, it::GALE_BOOTS, 1, &[(&[id::STORM_CREST], 1), (&[it::DOWN], 4), (&[it::IRON_BAR], 2)]);
    add(Home, Bench, id::VIGIL_BELL, 1, &[(&[it::COPPER_BAR], 4), (&[id::FELL_BRICK], 1), (&[it::LUMEN_DUST], 1)]);

    // Home comforts
    add(Home, Bench, id::GRAMOPHONE, 1, &[(&[id::CHIME], 1), (&[it::COPPER_BAR], 3), (PLANKS, 2)]);
    add(Home, Bench, id::KILN, 1, &[(&[id::RUBBLE, id::OCHRESTONE], 8), (&[id::CLAY, id::MUD], 2)]);
    add(Home, Bench, id::LOOM, 1, &[(PLANKS, 6), (&[it::CORD], 4)]);
    add(Home, Bench, id::ANVIL, 1, &[(&[it::COPPER_BAR, it::IRON_BAR], 8), (&[id::FELL_BRICK], 2)]);
    add(Home, Bench, id::COFFER, 1, &[(PLANKS, 8), (&[it::CORD], 1)]);
    add(Home, Bench, id::DOOR, 1, &[(PLANKS, 6)]);
    add(Home, Anvil, id::DOOR_IRON, 1, &[(&[it::IRON_BAR], 5)]);
    add(Home, Bench, id::HATCH, 2, &[(PLANKS, 5)]);
    add(Home, Bench, id::LADDER, 4, &[(&[it::HAFT], 7)]);
    add(Home, Loom, id::BEDROLL, 1, &[(FELTS, 2), (&[it::DOWN], 4), (&[it::CORD], 2)]);
    add(Home, Loom, id::FELT_WHITE, 2, &[(&[it::DOWN, id::COTTON_GRASS], 3), (&[it::FIBRE], 1)]);
    for (f, dyes) in [
        (id::FELT_GREY, &[id::MOONTHISTLE][..]),
        (id::FELT_INK, &[it::COAL]),
        (id::FELT_RED, &[id::EMBER_POPPY, id::FIREWEED]),
        (id::FELT_OCHRE, &[id::SUNBELL]),
        (id::FELT_MOSS, &[id::REED, id::AGAVE]),
        (id::FELT_TEAL, &[id::SEA_RIBBON]),
        (id::FELT_INDIGO, &[id::DUSKBELL, id::HEATHER]),
    ] {
        add(Home, Loom, f, 4, &[(&[id::FELT_WHITE], 4), (dyes, 1)]);
    }
    add(Home, Bench, id::LANTERN_WARM, 2, &[(&[it::COPPER_BAR], 1), (&[id::GLASS], 1), (&[id::WICK], 1)]);
    add(Home, Bench, id::LANTERN_CYAN, 2, &[(&[it::COPPER_BAR], 1), (&[id::GLASS], 1), (&[it::LUMEN_DUST], 2)]);
    add(Home, Bench, id::LANTERN_ROSE, 2, &[(&[it::COPPER_BAR], 1), (&[id::GLASS], 1), (&[id::CRYSTAL_ROSE], 1)]);
    add(Home, Bench, id::LANTERN_GREEN, 2, &[(&[it::COPPER_BAR], 1), (&[id::GLASS], 1), (&[id::GLOWCAP], 2)]);
    add(Home, Anvil, id::WAYSTONE, 1, &[(&[id::FELL_CARVED], 3), (&[it::FELLSPAR], 6), (&[it::SUNMETAL_BAR], 2)]);

    // Resonance
    add(Machines, Bench, id::FILAMENT, 8, &[(&[it::COPPER_BAR], 1)]);
    add(Machines, Bench, id::CELL, 1, &[(&[it::FELLSPAR], 2), (&[it::COPPER_BAR], 2)]);
    add(Machines, Bench, id::SWITCH, 1, &[(&[it::HAFT], 1), (&[id::RUBBLE], 1)]);
    add(Machines, Bench, id::BUTTON, 2, &[(&[id::FELLSTONE, id::RUBBLE], 1)]);
    add(Machines, Bench, id::TREADLE, 1, &[(&[id::FELL_TILE, id::FELL_BRICK], 1), (&[it::COPPER_BAR], 1)]);
    add(Machines, Bench, id::LAMP, 1, &[(&[id::GLASS], 2), (&[it::LUMEN_DUST], 1), (&[id::FILAMENT], 2)]);
    for g in [id::LOGIC_ANY, id::LOGIC_ALL, id::LOGIC_NOT, id::LOGIC_ODD] {
        add(Machines, Bench, g, 2, &[(&[id::FELL_TILE, id::FELL_BRICK], 1), (&[id::FILAMENT], 3), (&[it::FELLSPAR], 1)]);
    }
    add(Machines, Bench, id::ECHO, 2, &[(&[id::FELL_TILE, id::FELL_BRICK], 1), (&[id::FILAMENT], 2), (&[id::CRYSTAL_CYAN], 1)]);
    add(Machines, Bench, id::PUSHER, 1, &[(PLANKS, 3), (&[it::IRON_BAR], 1), (&[id::RUBBLE], 4), (&[id::FILAMENT], 1)]);
    add(Machines, Bench, id::CHIME, 1, &[(PLANKS, 6), (&[it::SUNMETAL_BAR, it::COPPER_BAR], 2)]);

    add(Food, Bench, it::BARLEY_LOAF, 1, &[(&[it::BARLEY_SHEAF], 3)]);
    add(Food, Bench, it::STEW, 1, &[(&[it::ROAST_HAUNCH, it::SMOKED_FIN], 1), (&[it::ROOT, it::ROAST_ROOT], 1), (&[it::BEANS], 2)]);
    add(Food, Bench, it::TONIC, 1, &[(&[id::MOONTHISTLE], 3), (&[it::LUMEN_DUST], 1), (&[it::BRAMBLEBERRIES], 1)]);
    v
}

/// What a kiln makes of an item, and how many seconds that takes.
pub fn smelt(i: ItemId) -> Option<(ItemId, f32)> {
    Some(match i {
        it::RAW_COPPER => (it::COPPER_BAR, 7.0),
        it::RAW_IRON => (it::IRON_BAR, 9.0),
        it::RAW_SUNMETAL => (it::SUNMETAL_BAR, 9.0),
        it::RAW_STARSTEEL => (it::STARSTEEL_BAR, 16.0),
        id::SAND | id::OCHRE_SAND | id::PUMICE => (id::GLASS, 6.0),
        id::RUBBLE => (id::FELLSTONE, 6.0),
        id::CLAY | id::SHALE => (id::OCHRE_BRICK, 6.0),
        it::RAW_HAUNCH => (it::ROAST_HAUNCH, 7.0),
        it::RAW_FIN => (it::SMOKED_FIN, 6.0),
        it::ROOT => (it::ROAST_ROOT, 5.0),
        _ if LOGS.contains(&i) => (it::COAL, 8.0),
        _ => return None,
    })
}

/// Seconds of heat one piece of fuel gives.
pub fn fuel(i: ItemId) -> Option<f32> {
    Some(match i {
        it::COAL => 72.0,
        it::HAFT => 4.0,
        it::PAIL_EMBER => 900.0,
        it::EMBER_HEART => 400.0,
        id::DRY_SHRUB => 4.0,
        _ if LOGS.contains(&i) => 16.0,
        _ if PLANKS.contains(&i) => 12.0,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{Tool, with_meta};
    use crate::inventory::Inventory;
    use crate::item::{Use, drops, item};
    use std::collections::HashSet;

    /// Assume renewable resources, but no equipment, prebuilt stations or ruin
    /// loot. Exercise actual drops and harvest tiers rather than granting ore,
    /// planks or intact dye plants just because the world contains the block.
    #[test]
    fn progression_has_no_dead_ends() {
        let wild = [
            id::SCREE, id::FELLSTONE, id::DARKFELL, id::CHALK, id::OCHRESTONE, id::BASALT, id::MARBLE,
            id::CINDERROCK, id::CLAY, id::MUD, id::SAND, id::SALT, id::SUNBELL, id::DUSKBELL, id::EMBER_POPPY,
            id::SKYFLAX, id::MOONTHISTLE, id::REED, id::GLOWCAP, id::SEA_RIBBON, id::SUN_GRASS, id::EMBER_GRASS,
            id::TEAL_GRASS, id::BRAMBLEBERRY, id::LUMEN_CAP, id::CRYSTAL_CYAN, id::CRYSTAL_ROSE, id::COAL_SEAM,
            id::COPPER_SEAM, id::IRON_SEAM, id::SUNMETAL_SEAM, id::FELLSPAR_SEAM, id::STARSTEEL_SEAM,
            id::ROSESTONE, id::JASPER, id::VERDIGRIS, id::TRAVERTINE, id::PUMICE, id::SHALE,
            id::COTTON_GRASS, id::HEATHER, id::FIREWEED, id::AGAVE, id::STARFLOWER,
        ];
        // Creature spoils are the only non-block inputs.
        let mut have: HashSet<ItemId> = [it::HIDE, it::DOWN, it::RAW_HAUNCH, it::RAW_FIN].into();
        // Bell encounters are repeatable. Take the actual guaranteed drops
        // so an unimplemented reward cannot silently pass this reachability test.
        for kind in crate::creature::Kind::LIVING.into_iter().filter(|k| k.keeper()) {
            let mut keeper = crate::creature::Creature::new(kind, glam::DVec3::ZERO, 5);
            keeper.vigil.as_mut().unwrap().bound = true;
            have.extend(keeper.spoils().into_iter().filter(|s| !s.is_empty()).map(|s| s.id));
        }
        let reachable = |r: &Recipe, have: &HashSet<ItemId>| {
            r.at.block().is_none_or(|b| have.contains(&b))
                && r.needs.iter().all(|n| n.any.iter().any(|i| have.contains(i)))
        };
        loop {
            let before = have.len();
            let mut tools = vec![Stack::EMPTY];
            tools.extend(have.iter().filter(|&&id| matches!(item(id).does, Use::Tool { .. })).map(|&id| Stack::new(id, 1)));
            for tool in &tools {
                for &b in wild.iter().chain(LOGS) {
                    for roll in [0.0, 0.33, 0.99] {
                        have.extend(drops(b, tool, || roll).into_iter().filter(|s| !s.is_empty()).map(|s| s.id));
                    }
                }
            }
            if have.contains(&it::BARLEY_SEED) && tools.iter().any(|s| matches!(s.def().does, Use::Tool { tool: Tool::Spade | Tool::Sickle, .. })) {
                have.extend(drops(with_meta(id::BARLEY, 7), &Stack::EMPTY, || 0.5).into_iter().map(|s| s.id));
            }
            for r in RECIPES.iter() {
                if reachable(r, &have) {
                    have.insert(r.out.id);
                }
            }
            if have.contains(&id::KILN) && have.iter().any(|&id| fuel(id).is_some()) {
                let made: Vec<u16> = have.iter().filter_map(|&i| smelt(i).map(|s| s.0)).collect();
                have.extend(made);
            }
            if have.len() == before {
                break;
            }
        }
        for r in RECIPES.iter() {
            assert!(reachable(r, &have), "{} can never be made", item(r.out.id).name);
        }
        assert!(have.contains(&it::STARSTEEL_PICK) && have.contains(&id::WAYSTONE));
    }

    #[test]
    fn gramophone_needs_a_bench_chime_three_bars_and_two_mixed_planks() {
        let r = RECIPES.iter().find(|r| r.out.id == id::GRAMOPHONE).unwrap();
        assert_eq!((r.group, r.at, r.out.n), (Group::Home, Station::Bench, 1));
        let mut inv = Inventory::default();
        inv.add(Stack::new(id::CHIME, 1));
        inv.add(Stack::new(it::COPPER_BAR, 2));
        inv.add(Stack::new(id::DUSK_PLANK, 1));
        inv.add(Stack::new(id::RIME_PLANK, 1));
        assert!(!r.craft(&mut inv));
        inv.add(Stack::new(it::COPPER_BAR, 1));
        assert_eq!(Crafting::new(&inv, &[Station::Hand]).status(r), CraftStatus::Away);
        assert_eq!(Crafting::new(&inv, &[Station::Bench]).status(r), CraftStatus::Ready);
        assert!(r.craft(&mut inv));
        assert_eq!(inv.count(id::GRAMOPHONE), 1);
        assert_eq!(inv.count(id::CHIME) + inv.count(it::COPPER_BAR) + inv.count(id::DUSK_PLANK) + inv.count(id::RIME_PLANK), 0);
    }

    #[test]
    fn crafting_consumes_exactly_the_ingredients() {
        let mut inv = Inventory::default();
        inv.add(Stack::new(id::DUSK_PLANK, 4));
        inv.add(Stack::new(id::RIME_PLANK, 3));
        let bench = RECIPES.iter().find(|r| r.out.id == id::WORKBENCH).unwrap();
        assert!(bench.craft(&mut inv));
        assert_eq!(inv.count(id::WORKBENCH), 1);
        assert_eq!(inv.count(id::DUSK_PLANK) + inv.count(id::RIME_PLANK), 1);
        assert!(!bench.craft(&mut inv));
    }
}
