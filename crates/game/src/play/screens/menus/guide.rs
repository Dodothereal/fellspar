//! An optional, pause-safe field manual. Diagrams use the actual item
//! sprites, so a first-time player can match a resource to a slot.
use super::*;
use fellspar_core::{block::reg, worldgen::Dimension};

mod portraits;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
enum Picture {
    Item(u16),
    Animal(&'static portraits::Portrait),
    Samples(&'static [u16]),
}
use Picture::{Animal, Item, Samples};

type Entry = (Picture, &'static str, &'static str, &'static str);

struct Page {
    title: &'static str,
    landscape: Dimension,
    entries: [Entry; 4],
}

impl Page {
    fn entries(&self, has_vigils: bool) -> [Entry; 4] {
        if has_vigils { return self.entries; }
        self.entries.map(|entry| match entry.0 {
            Item(id::VIGIL_BELL) => (
                entry.0, "Craft a Vigil Bell at a workbench",
                "Press J, choose a keeper and press Enter. Place",
                "your bell on level ground and right click it.",
            ),
            Item(id::MOON_CREST) => (
                entry.0, "Call Moonwake",
                "In Wander, defeat six keepers first. Press J, then",
                "0 and Enter. Ring your Vigil Bell to call Moonwake.",
            ),
            Item(id::KILN_CREST) => (
                entry.0, entry.1,
                "Press J, then K and Enter. Ring your Vigil Bell on",
                "level ground. Beat three waves to face Kilnheart.",
            ),
            _ => entry,
        })
    }
}

// Input::digit maps the number row to slots in this order.
const KEYS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
pub const GUIDE_PAGES: usize = KEYS.len();
const PAGES: [Page; GUIDE_PAGES] = [
    Page { title: "First tools", landscape: Dimension::Surface, entries: [
        (Item(id::LANTERN_LOG), "Chop two logs", "Hold left click on a tree trunk. Press E and choose", "its planks in the recipe book. Each log makes four."),
        (Item(id::WORKBENCH), "Set up a workbench", "Use six planks to make a workbench. Right click to", "place it. Stand nearby to unlock its recipes."),
        (Item(it::FLINT), "Look for scree and reeds", "Break scree for a chance at flint. Gather reeds", "by hand. Three plant fibres make one cord."),
        (Item(it::FLINT_PICK), "Make a flint pick", "Turn the last two planks into four hafts. Combine two", "hafts with three flints and one cord at the bench."),
    ] },
    Page { title: "The satchel", landscape: Dimension::Surface, entries: [
        (Item(id::COFFER), "Move stacks", "Left click to pick up a stack. Right click to split it", "or place one item. Shift-click moves the whole stack."),
        (Item(id::LANTERN_PLANK), "Share a stack", "Drag with the left button to divide a held stack evenly.", "Drag with the right button to leave one in each slot."),
        (Item(it::IRON_PICK), "Fill the belt", "Point at a slot and press 1 through 0 to swap it", "with that belt slot. Use the wheel to select a tool."),
        (Item(it::CORD), "Follow a recipe", "Click a missing ingredient or a required station to", "find its recipe. Use Back to return to the original."),
    ] },
    Page { title: "Home and hearth", landscape: Dimension::Surface, entries: [
        (Item(id::KILN), "Fire a kiln", "Use eight rubble or ochrestone and two clay or mud.", "Add ore above and fuel below. Logs make coal."),
        (Item(it::FLINT_SICKLE), "Plant a field", "Right click soil near water with a spade or sickle.", "Gather barley seed from grass and plant it on top."),
        (Item(id::BEDROLL), "Set a home", "Weave a bedroll at a loom. Right click it to set home.", "At night, clear nearby threats before sleeping."),
        (Item(id::CHIME), "Make music", "Lay filament from a switch to a chime. Right click the", "chime to tune it, then flip the switch to hear the note."),
    ] },
    Page { title: "Travel", landscape: Dimension::Surface, entries: [
        (Item(id::WAYSTONE), "Cross between dimensions", "Press M within eight blocks of home, or use a waystone.", "Choose another dimension and confirm the journey."),
        (Item(id::CRYSTAL_CYAN), "Find the way back", "Your pack travels with you. Each dimension remembers", "where you left. Return to the Surface from anywhere."),
        (Item(id::VIGIL_BELL), "Choose an adventure", "Press J to chart a bell, then follow the compass.", "Right click the bell to start a fight or a trial."),
        (Item(it::HIDE_COAT), "Recover a fallen pack", "Follow the pack marker after you respawn. Drops last", "five minutes of active time in that dimension."),
    ] },
    Page { title: "Cinderdeep", landscape: Dimension::Cinder, entries: [
        (Item(id::CRYSTAL_ROSE), "Follow the red crystal", "Walk north along the lantern bridge to the foundry.", "Look for a suspended crystal between the two towers."),
        (Item(id::COFFER), "Find the supply mine", "Go eight blocks south from the landing, then east.", "Bring an iron pick for seams near the geode coffer."),
        (Item(id::KILN_CREST), "Ember Siege   /   Optional", "Go 8 blocks south from the landing, then west to", "the Ironworks. Press J, K and Enter to mark the bell."),
        (Item(id::DARKFELL), "Stay above the flow", "Carry spare blocks to bridge hot channels. Hold Shift", "to crouch at an edge while placing the next block."),
    ] },
    Page { title: "Skyreach", landscape: Dimension::Aether, entries: [
        (Item(id::CRYSTAL_CYAN), "Climb to the observatory", "Follow the bridge north through the blue crystal arch.", "The observatory stands on the next island."),
        (Item(id::CHIME), "Play the carillon", "Go 24 blocks south from the landing, then cross the", "east bridge. Walk on the six treadles to play a tune."),
        (Item(id::MOON_CREST), "Ring the western bell", "Defeat the six surface keepers. Take the west bridge", "to Starfall Palace. Press J for the Moonwake fight."),
        (Item(it::DOWN), "Caught by the wind", "A fall below the islands returns you home with your", "pack. In Wander, a rescue uses some food."),
    ] },
    Page { title: "Shape mode", landscape: Dimension::Surface, entries: [
        (Item(id::FELL_BRICK), "Build freely", "Press E for the catalogue. Left click for a stack,", "right click for one, or Shift-click to store it."),
        (Item(id::MARBLE_TILE), "Copy a block", "Point at a block and press the middle mouse button", "to select the same material for building."),
        (Item(it::DOWN), "Take flight", "Press F or tap Space twice. Hold Space to rise and", "Shift to descend. Hold Ctrl or R to fly faster."),
        (Item(id::WAYSTONE), "Visit every dimension", "Press M anywhere in Shape to choose a destination.", "Press F1 to hide the interface for a clean view."),
    ] },
    Page { title: "Food and health", landscape: Dimension::Surface, entries: [
        (Item(it::BRAMBLEBERRIES), "Eat when hungry", "Pick berries from brambles. Hold right click with food", "selected to eat. Each drumstick holds two food points."),
        (Item(it::BARLEY_LOAF), "Pack a meal", "Cooked meals keep you full longer. Sprinting, jumping,", "mining and fighting all use food. Resting is free."),
        (Item(it::STEW), "Recover health", "Stay above seven and a half drumsticks to heal.", "Healing draws on your food. Stew restores health too."),
        (Item(it::TONIC), "Keep a tonic handy", "With two drumsticks left you cannot sprint. At zero you", "lose health. You can drink a tonic on a full stomach."),
    ] },
    Page { title: "Wildlife", landscape: Dimension::Surface, entries: [
        (Animal(&portraits::HART), "Bramblehart", "Watch the herds graze in Sunmead and Duskwood.", "In Wander, stay six blocks back or they may bolt."),
        (Animal(&portraits::FOX), "Frostfox", "Look for a white tail tip in Frostfell or Whitecrown.", "Watch it stalk a tuftling, then spring into the air."),
        (Animal(&portraits::BIRD), "Sailwing", "Look up from a Skyreach bridge or a sandy coast.", "A few wingbeats carry it into a long, circling glide."),
        (Animal(&portraits::RAY), "Ribbonray", "Dive into a deep river or swim out past the beach.", "Look for rows of lights gliding along the bottom."),
    ] },
    Page { title: "House building", landscape: Dimension::Surface, entries: [
        (Samples(&[id::LIME_PLASTER, id::TIMBER_FRAME, id::BOUND_BEAM, id::LATTICE_GLASS]), "Walls and windows", "Mix chalk and sand for lime plaster. Add planks for", "timber frames. Bind planks or glass with copper."),
        (Samples(&[id::CLAY_ROOF, id::SLATE_SHINGLE]), "Clay roof tile and slate shingle", "Use ochrestone bricks for clay tiles. For slate,", "mix rubble and coal. Pitch the roof with stairs."),
        (Samples(&[id::RIVER_PAVING, id::PARQUET]), "River paving and herringbone parquet", "Cut planks into parquet or mix scree with sand", "for paving. One block makes two slabs."),
        (Samples(&[id::WOVEN_RUSHES, id::SUNBELL_MOSAIC, id::WICKLIGHT, id::BOOKSHELF]), "Furnish a room", "Lay woven rushes around a sunbell mosaic.", "Light a bookshelf with a wicklight panel."),
    ] },
];

pub fn first_page(d: Dimension, mode: Mode) -> usize {
    match d {
        Dimension::Cinder => 4,
        Dimension::Aether => 5,
        Dimension::Surface if mode == Mode::Shape => 6,
        Dimension::Surface => 0,
    }
}

pub fn turn_page(index: usize, delta: isize) -> usize {
    (index as isize + delta).rem_euclid(PAGES.len() as isize) as usize
}

const SIZE: Vec2 = vec2(1184.0, 770.0);
const NOTE: &str = "World paused    /    Left and right arrows or number keys";

fn topic(r: Rect, i: usize) -> Rect {
    Rect::new(r.x + 32.0, r.y + 112.0 + i as f32 * 48.0, 288.0, 43.0)
}

fn panorama(r: Rect) -> Rect {
    Rect::new(r.x + 64.0, r.y + 599.0, 224.0, 140.0)
}

fn draw_item(ui: &mut Ui, slot: Rect, icon: u16) {
    ui.well(slot, ui.hover(slot), false);
    ui.icon(icon, slot.inset(slot.w * 0.1), 1.0);
    if ui.hover(slot) {
        ui.tip(vec![(fellspar_core::item::item(icon).name.clone(), ink::PAPER)]);
    }
}

// Two rows of materials. Each cuttable block sits beside its slab and stairs.
fn samples(bases: &[u16]) -> impl Iterator<Item = (Rect, u16)> {
    bases.chunks_exact(bases.len() / 2).enumerate().flat_map(|(row, pair)| {
        let blocks = pair.iter().flat_map(|&id| [Some(id), reg().slab_of(id), reg().stair_of(id)].into_iter().flatten());
        let left = if pair.len() == 1 { 0.0 } else { 28.0 };
        blocks.enumerate().map(move |(col, id)| {
            (Rect::new(left + col as f32 * 56.0, 6.0 + row as f32 * 56.0, 52.0, 52.0), id)
        })
    })
}

impl Picture {
    fn indent(self) -> f32 {
        if matches!(self, Samples(_)) { 186.0 } else { 110.0 }
    }

    fn hint(self) -> &'static str {
        match self {
            Animal(_) => "Hold Z for a closer look. Adjust Wildlife in Settings.",
            Samples(_) => "Hover for names. In Wander, press E by a workbench for recipes.",
            Item(_) => "Hold Z to zoom in during play. Adjust magnification in Settings.",
        }
    }

    fn draw(self, ui: &mut Ui, x: f32, y: f32) {
        let slot = Rect::new(x, y + 16.0, 88.0, 88.0);
        match self {
            Item(id) => draw_item(ui, slot, id),
            Animal(portrait) => portrait.draw(ui, slot),
            Samples(bases) => {
                for (r, id) in samples(bases) {
                    draw_item(ui, Rect { x: x + r.x, y: y + r.y, ..r }, id);
                }
            }
        }
    }
}

pub fn guide(ui: &mut Ui, gpu: &Gpu, page: &mut usize, has_vigils: bool) -> Pick {
    let r = panel(ui, SIZE.x, SIZE.y);
    heading(ui, gpu, r, "Field guide", NOTE);
    for (i, section) in PAGES.iter().enumerate() {
        let b = topic(r, i);
        let selected = i == *page;
        if stone(ui, b, if selected { OAK } else { ink::RAISED }) {
            *page = i;
        }
        let edge = if selected { ink::TIDE } else { ink::MUTED };
        if selected {
            ui.rect(Rect::new(b.x + 4.0, b.y + 4.0, 5.0, b.h - 8.0), edge);
        }
        ui.text_mid(gpu, Face::Bold, 22.0, vec2(b.x + 29.0, b.mid().y), edge, KEYS[i]);
        ui.text(gpu, Face::Bold, 22.0, vec2(b.x + 54.0, b.mid().y - 11.0), ink::WHITE, section.title);
    }
    let section = &PAGES[*page];
    let panorama = panorama(r);
    ui.bevel(panorama.inset(-3.0), ink::NIGHT, true);
    super::super::landscapes::landscape(ui, panorama.mid(), 7.0, section.landscape);
    let x = r.x + 360.0;
    for (i, (icon, title, first, second)) in section.entries(has_vigils).into_iter().enumerate() {
        let y = r.y + 112.0 + i as f32 * 140.0;
        icon.draw(ui, x, y);
        let tx = x + icon.indent();
        ui.text(gpu, Face::Bold, 26.0, vec2(tx, y + 12.0), ink::TYPE, title);
        for (j, line) in [first, second].iter().enumerate() {
            let width = ui.width(Face::Body, 22.0, line).max(1.0);
            let font = 22.0 * ((r.x + r.w - 30.0 - tx) / width).min(1.0);
            ui.text(gpu, Face::Body, font, vec2(tx, y + 52.0 + j as f32 * 30.0), ink::NOTE, line);
        }
        if i < 3 {
            ui.rect(Rect::new(x, y + 129.0, r.x + r.w - 34.0 - x, 2.0), ink::WELL);
        }
    }
    let y = r.y + 678.0;
    ui.text(gpu, Face::Body, 20.0, vec2(x, y - 31.0), ink::RUST, section.entries[0].0.hint());
    if ui.button(gpu, Rect::new(x, y, 208.0, 56.0), "Previous", true) { *page = turn_page(*page, -1); }
    if ui.button(gpu, Rect::new(x + 222.0, y, 208.0, 56.0), "Next", true) { *page = turn_page(*page, 1); }
    if action(ui, gpu, Rect::new(r.x + r.w - 292.0, y, 258.0, 56.0), "Done", true) { Pick::Back } else { Pick::None }
}

#[test]
fn legacy_guide_teaches_the_portable_bell_in_both_realms() {
    use crate::render::ui::Strike;
    let skyreach = &PAGES[first_page(Dimension::Aether, Mode::Wander)];
    let cinderdeep = &PAGES[first_page(Dimension::Cinder, Mode::Wander)];
    assert!(skyreach.entries(true)[2].3.contains("Starfall Palace"));
    assert!(cinderdeep.entries(true)[2].3.contains("Ironworks"));
    let travel = PAGES[3].entries(false)[2];
    let finale = skyreach.entries(false)[2];
    let siege = cinderdeep.entries(false)[2];
    assert!(travel.1.contains("Vigil Bell") && travel.2.contains("Press J"));
    assert!(finale.1.contains("Moonwake") && finale.3.contains("Vigil Bell"));
    assert!(siege.1.contains("Ember Siege") && siege.2.contains("K and Enter") && siege.2.contains("Vigil Bell"));
    for (picture, title, first, second) in [travel, finale, siege] {
        let room = SIZE.x - 360.0 - picture.indent() - 30.0;
        for (face, size, text) in [(Face::Bold, 26.0, title), (Face::Body, 22.0, first), (Face::Body, 22.0, second)] {
            assert!(!text.contains("west") && !text.contains("Palace") && !text.contains("Ironworks"));
            for scale in [460.0 / 850.0, 0.75, 1.0, 1.5, 2.0] {
                let strike = Strike::new(face, (size * scale * 2.0_f32).round() * 0.5);
                let width = text.chars().map(|c| strike.advance(c)).sum::<f32>() / scale;
                assert!(width <= room, "{text} needs {width} of {room} at {scale}");
            }
        }
    }
}
