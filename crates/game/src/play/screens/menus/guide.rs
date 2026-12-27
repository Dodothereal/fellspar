//! An optional, pause-safe field manual. Diagrams use the actual item
//! sprites, so a first-time player can match a resource to a slot.
use super::*;
use fellspar_core::worldgen::Dimension;

struct Page {
    title: &'static str,
    landscape: Dimension,
    entries: [(u16, &'static str, &'static str, &'static str); 4],
}

pub const GUIDE_PAGES: usize = 8;
const PAGES: [Page; GUIDE_PAGES] = [
    Page { title: "First tools", landscape: Dimension::Surface, entries: [
        (id::LANTERN_LOG, "Chop two logs", "Hold left click on a tree trunk. Press E and choose", "its planks in the recipe book. Each log makes four."),
        (id::WORKBENCH, "Set up a workbench", "Use six planks to make a workbench. Right click to", "place it. Stand nearby to unlock its recipes."),
        (it::FLINT, "Look for scree and reeds", "Break scree for a chance at flint. Gather reeds", "by hand. Three plant fibres make one cord."),
        (it::FLINT_PICK, "Make a flint pick", "Turn the last two planks into four hafts. Combine two", "hafts with three flints and one cord at the bench."),
    ] },
    Page { title: "The satchel", landscape: Dimension::Surface, entries: [
        (id::COFFER, "Move stacks", "Left click to pick up a stack. Right click to split it", "or place one item. Shift-click moves the whole stack."),
        (id::LANTERN_PLANK, "Share a stack", "Drag with the left button to divide a held stack evenly.", "Drag with the right button to leave one in each slot."),
        (it::IRON_PICK, "Fill the belt", "Point at a slot and press 1 through 0 to swap it", "with that belt slot. Use the wheel to select a tool."),
        (it::CORD, "Follow a recipe", "Click a missing ingredient or a required station to", "find its recipe. Use Back to return to the original."),
    ] },
    Page { title: "Home and hearth", landscape: Dimension::Surface, entries: [
        (id::KILN, "Fire a kiln", "Use eight rubble or ochrestone and two clay or mud.", "Add ore above and fuel below. Logs make coal."),
        (it::FLINT_SICKLE, "Plant a field", "Right click soil near water with a spade or sickle.", "Gather barley seed from grass and plant it on top."),
        (id::BEDROLL, "Set a home", "Weave a bedroll at a loom. Right click it to set home.", "At night, clear nearby threats before sleeping."),
        (id::CHIME, "Make music", "Lay filament from a switch to a chime. Right click the", "chime to tune it, then flip the switch to hear the note."),
    ] },
    Page { title: "Travel", landscape: Dimension::Surface, entries: [
        (id::WAYSTONE, "Cross between dimensions", "Press M within eight blocks of home, or use a waystone.", "Choose another dimension and confirm the journey."),
        (id::CRYSTAL_CYAN, "Find the way back", "Your pack travels with you. Each dimension remembers", "where you left. Return to the Surface from anywhere."),
        (id::LANTERN_CYAN, "Mark a trail", "Drag the atlas to pan. Scroll to zoom. Right click a", "place to pin it on the compass. Right click to clear."),
        (it::HIDE_COAT, "Recover a fallen pack", "Follow the pack marker after you respawn. Drops last", "five minutes of active time in that dimension."),
    ] },
    Page { title: "Cinderdeep", landscape: Dimension::Cinder, entries: [
        (id::CRYSTAL_ROSE, "Follow the red crystal", "Walk north along the lantern bridge to the foundry.", "Look for a suspended crystal between the two towers."),
        (id::COFFER, "Find the supply mine", "From the landing, go a few steps south and turn east.", "Follow the tunnel to a coffer inside the geode."),
        (it::IRON_PICK, "Collect ore", "Use an iron pick or better for fellspar seams. Watch", "the mining bar for a warning if a tool is too weak."),
        (id::DARKFELL, "Stay above the flow", "Carry spare blocks to bridge hot channels. Hold Shift", "to crouch at an edge while placing the next block."),
    ] },
    Page { title: "Skyreach", landscape: Dimension::Aether, entries: [
        (id::CRYSTAL_CYAN, "Climb to the observatory", "Follow the bridge north through the blue crystal arch.", "The observatory stands on the next island."),
        (id::CHIME, "Play the carillon", "Head south from the landing, then take the eastern", "bridge. Walk on its six treadles to play different notes."),
        (id::LANTERN_ROSE, "Follow the lights", "Each treadle lights its own lamp. Right click a chime", "to change its pitch, then step on the plate again."),
        (it::DOWN, "Caught by the wind", "A fall below the islands returns you home with your", "pack. In Wander, a rescue uses some food."),
    ] },
    Page { title: "Shape mode", landscape: Dimension::Surface, entries: [
        (id::FELL_BRICK, "Build freely", "Press E for the catalogue. Left click for a stack,", "right click for one, or Shift-click to store it."),
        (id::MARBLE_TILE, "Copy a block", "Point at a block and press the middle mouse button", "to select the same material for building."),
        (it::DOWN, "Take flight", "Press F or tap Space twice. Hold Space to rise and", "Shift to descend. Hold Ctrl or R to fly faster."),
        (id::WAYSTONE, "Visit every dimension", "Press M anywhere in Shape to choose a destination.", "Press F1 to hide the interface for a clean view."),
    ] },
    Page { title: "Food and health", landscape: Dimension::Surface, entries: [
        (it::BRAMBLEBERRIES, "Eat when hungry", "Pick berries from brambles. Hold right click with food", "selected to eat. Each drumstick holds two food points."),
        (it::BARLEY_LOAF, "Pack a meal", "Cooked meals keep you full longer. Sprinting, jumping,", "mining and fighting all use food. Resting is free."),
        (it::STEW, "Recover health", "Stay above seven and a half drumsticks to heal.", "Healing draws on your food. Stew restores health too."),
        (it::TONIC, "Keep a tonic handy", "With two drumsticks left you cannot sprint. At zero you", "lose health. You can drink a tonic on a full stomach."),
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

pub fn guide(ui: &mut Ui, gpu: &Gpu, page: &mut usize) -> Pick {
    let r = panel(ui, 1184.0, 770.0);
    heading(ui, gpu, r, "Field guide", "World paused     /     Left and right arrows turn the page");
    let start = r.y + 112.0;
    for (i, section) in PAGES.iter().enumerate() {
        let b = Rect::new(r.x + 32.0, start + i as f32 * 54.0, 288.0, 47.0);
        let selected = i == *page;
        if stone(ui, b, if selected { OAK } else { ink::RAISED }) {
            *page = i;
        }
        let edge = if selected { ink::TIDE } else { ink::MUTED };
        if selected {
            ui.rect(Rect::new(b.x + 4.0, b.y + 4.0, 5.0, b.h - 8.0), edge);
        }
        ui.text_mid(gpu, Face::Bold, 22.0, vec2(b.x + 29.0, b.mid().y), edge, &(i + 1).to_string());
        ui.text(gpu, Face::Bold, 22.0, vec2(b.x + 54.0, b.mid().y - 11.0), ink::WHITE, section.title);
    }
    let section = &PAGES[*page];
    let panorama = Rect::new(r.x + 32.0, r.y + 556.0, 288.0, 180.0);
    ui.bevel(panorama.inset(-3.0), ink::NIGHT, true);
    super::super::landscapes::landscape(ui, panorama.mid(), 9.0, section.landscape);
    let x = r.x + 360.0;
    for (i, &(icon, title, first, second)) in section.entries.iter().enumerate() {
        let y = start + i as f32 * 140.0;
        let slot = Rect::new(x, y + 16.0, 88.0, 88.0);
        ui.well(slot, ui.hover(slot), false);
        ui.icon(icon, slot.inset(9.0), 1.0);
        if ui.hover(slot) {
            ui.tip(vec![(fellspar_core::item::item(icon).name.clone(), ink::PAPER)]);
        }
        let tx = x + 110.0;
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
    if ui.button(gpu, Rect::new(x, y, 208.0, 56.0), "Previous", true) { *page = turn_page(*page, -1); }
    if ui.button(gpu, Rect::new(x + 222.0, y, 208.0, 56.0), "Next", true) { *page = turn_page(*page, 1); }
    if action(ui, gpu, Rect::new(r.x + r.w - 292.0, y, 258.0, 56.0), "Done", true) { Pick::Back } else { Pick::None }
}
