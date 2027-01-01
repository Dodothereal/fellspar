//! Shared pixel art and controls for the pack and its workstations.

use super::*;

/// Original 12-pixel sprites. The brass buckle, page edges and shield boss
/// catch the same light. Only the book has a red ribbon.
pub(super) const SATCHEL: [&str; 12] = [
    "    ####    ",
    "   #a##a#   ",
    "  ##b##b##  ",
    " #hhhhhaaa# ",
    " #aaaaaaab# ",
    " #bb####bb# ",
    "##b#hwwc#b##",
    "#a##h##c##b#",
    "#ab#cccc#bb#",
    "#abaaabbabb#",
    " #bbbbbbbb# ",
    "  ########  ",
];
pub(super) const BOOK: [&str; 12] = [
    "            ",
    " ###    ### ",
    "#www####www#",
    "#wwwwhhwwww#",
    "#waawhhwaaw#",
    "#wwwwhhwwww#",
    "#waawhhwrrw#",
    "#wwwwhhwrrw#",
    "#hhhhbbhrrh#",
    "#bb##bb#rrb#",
    " ##  ###rr# ",
    "        r   ",
];
pub(super) const SHIELD: [&str; 12] = [
    "     ##     ",
    "   ##hh##   ",
    " ##hhwwhh## ",
    " #hhhaabac# ",
    " #hawahbbc# ",
    " #haaahbbc# ",
    " #haahcbbc# ",
    " #haaacbbc# ",
    "  #haacbc#  ",
    "   #hacb#   ",
    "    #hc#    ",
    "     ##     ",
];

pub(super) fn sprite(ui: &mut Ui, mid: Vec2, rows: &[&str; 12], unit: f32) {
    let start = mid - Vec2::splat(unit * 6.0);
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            let color = match ch {
                b'#' => Ink::rgb(0x382216),
                b'h' => Ink::rgb(0xFFD27C),
                b'w' => Ink::rgb(0xFFF4D2),
                b'a' => Ink::rgb(0xBA6B37),
                b'b' => Ink::rgb(0x753B21),
                b'c' => Ink::rgb(0xE89828),
                b'r' => Ink::rgb(0xA72D1E),
                _ => continue,
            };
            ui.rect(Rect::new(start.x + x as f32 * unit, start.y + y as f32 * unit, unit, unit), color);
        }
    }
}

pub(super) fn rule(ui: &mut Ui, panel: Rect, y: f32) {
    let line = Rect::new(panel.x + PAD, y, panel.w - PAD * 2.0, 2.0);
    ui.rect(line, ink::WELL);
    ui.rect(Rect { y: line.y + 2.0, ..line }, ink::BASE.mix(ink::WHITE, 0.62));
}

pub(super) fn outline(ui: &mut Ui, r: Rect, color: Ink) {
    ui.boxed(r, Ink(0), Ink(0), 0.0, 2.0, color);
}

/// A check cut from five overlapping squares. Keep a dark keyline when
/// marking a recipe so it also reads over light wood and metal.
pub(super) fn check(ui: &mut Ui, mid: Vec2, over_item: bool) {
    for pad in [2.0, 0.0] {
        if pad > 0.0 && !over_item { continue; }
        let color = if over_item && pad == 0.0 { ink::TIDE } else { ink::TYPE };
        for (i, y) in [0.0, 3.0, 0.0, -3.0, -6.0].into_iter().enumerate() {
            ui.rect(Rect::new(mid.x - 8.0 + i as f32 * 3.0, mid.y + y, 4.0, 4.0).inset(-pad), color);
        }
    }
}

pub(super) fn fitted(ui: &Ui, face: Face, size: f32, width: f32, text: &str) -> f32 {
    let mut px = size;
    while px > 12.0 && ui.width(face, px, text) > width {
        px -= 1.0;
    }
    px
}

pub(super) fn label(ui: &mut Ui, gpu: &Gpu, r: Rect, size: f32, color: Ink, text: &str) {
    let size = fitted(ui, Face::Body, size, r.w, text);
    let clip = ui.push_clip(r);
    ui.text(gpu, Face::Body, size, vec2(r.x, r.mid().y - size * 0.5), color, text);
    ui.pop_clip(clip);
}

pub(super) fn heading(ui: &mut Ui, gpu: &Gpu, r: Rect, text: &str) {
    ui.text(gpu, Face::Display, 30.0, vec2(r.x + PAD + 46.0, r.y + 19.0), ink::TYPE, text);
}

pub(super) fn close(ui: &mut Ui, gpu: &Gpu, layout: BagLayout) -> bool {
    let r = layout.close();
    if ui.hover(r) && !ui.captured {
        ui.tip(vec![("Close  [Esc]".into(), ink::PAPER)]);
    }
    ui.button(gpu, r, "X", true)
}

/// An arrow with a stepped head. In the kiln its fill follows the smelt.
pub(super) fn arrow(ui: &mut Ui, from: Rect, to: Rect, amount: f32) {
    let width = to.x - from.x - from.w - 16.0;
    let x = from.x + from.w + 8.0;
    let y = to.mid().y;
    let draw = |ui: &mut Ui, pad: f32, c: Ink| {
        ui.rect(Rect::new(x, y - 5.0, width - 16.0, 10.0).inset(-pad), c);
        for i in 0..5 {
            let h = 15.0 - i as f32 * 3.0;
            ui.rect(Rect::new(x + width - 20.0 + i as f32 * 4.0, y - h, 4.0, 2.0 * h).inset(-pad), c);
        }
    };
    draw(ui, 2.0, ink::NOTE);
    draw(ui, 0.0, ink::WELL);
    if amount > 0.0 {
        let clip = ui.push_clip(Rect::new(x, y - 15.0, width * amount.min(1.0), 30.0));
        draw(ui, 0.0, ink::AMBER);
        ui.rect(Rect::new(x, y - 5.0, width - 20.0, 3.0), ink::PAPER);
        ui.pop_clip(clip);
    }
}

pub(super) fn footer(ui: &mut Ui, gpu: &Gpu, panel: Rect, actions: &[(&str, &str)]) {
    let y = panel.y + panel.h - 70.0;
    rule(ui, panel, y + 10.0);
    let mut size = 20.0;
    let width = loop {
        let w = actions.iter().map(|(key, action)| {
            ui.width(Face::Bold, size - 2.0, key) + 22.0 + ui.width(Face::Body, size, action) + 24.0
        }).sum::<f32>() - 24.0;
        if w <= panel.w - PAD * 2.0 || size <= 14.0 {
            break w;
        }
        size -= 1.0;
    };
    let mut x = panel.mid().x - width * 0.5;
    for (key, action) in actions {
        let w = ui.width(Face::Bold, size - 2.0, key) + 14.0;
        let cap = Rect::new(x, y + 24.0, w, 28.0);
        ui.bevel(cap, ink::BASE.mix(ink::WHITE, 0.52), false);
        ui.text_mid(gpu, Face::Bold, size - 2.0, cap.mid() - Vec2::Y, ink::TYPE, key);
        x += w + 8.0;
        x += ui.text(gpu, Face::Body, size, vec2(x, y + 38.0 - size * 0.5), ink::TYPE, action) + 24.0;
    }
}

pub(super) fn describe(s: Stack) -> Vec<(String, Ink)> {
    let d = s.def();
    let mut v = vec![(d.name.clone(), ink::WHITE)];
    match d.does {
        Use::Tool { tier, .. } => {
            v.push((format!("Speed {:.1}x   Damage {:.1}", item::tier_speed(tier), item::attack_power(&s)), ink::PAPER));
        }
        Use::Food { hunger, heal } => {
            if hunger > 0.0 {
                v.push((format!("Hunger +{hunger}"), ink::AMBER));
            }
            let reserve = item::saturation(s.id);
            if reserve >= 1.0 {
                v.push((format!("Saturation +{reserve}"), ink::PAPER));
            }
            if heal > 0.0 {
                v.push((format!("Health +{heal}"), ink::EMBER));
            }
        }
        Use::Wear { guard, .. } => v.push((format!("Guard +{:.0}%", guard * 100.0), ink::TIDE)),
        Use::Seed(_) => v.push(("Sow on tilled loam".into(), ink::MUTED)),
        Use::Bow => v.push(("Hold to draw, release to shoot".into(), ink::MUTED)),
        Use::Place(b) => if let Some(tool) = item::required_tool(b) {
            v.push((format!("Harvest with {tool} or better"), ink::MUTED));
        },
        _ => {}
    }
    let ability = match s.id {
        it::BRIAR_CLEAVER => "Swings cut through nearby foes in a wide arc.",
        it::PRISM_BOW => "Loose three shafts for the cost of one.",
        it::CHIME_MAUL => "The impact repels foes within four blocks.",
        it::BLOOM_REAPER => "Restore one health per hit on a hostile.",
        it::SOLAR_LANCE => "Pierce a line of foes up to seven blocks away.",
        it::STAR_MANTLE => "Hold jump while falling to glide. Steer to soar.",
        it::GALE_BOOTS => "Jump again in the air. Softens long falls.",
        it::EMBER_DRILL => "Cuts a 3x3 face. Crouch for one block.",
        id::VIGIL_BELL => "Press J to choose a keeper for your bell.",
        id::RELIQUARY => "Seek the six hidden seals in the courts.",
        id::THORN_CREST..=id::STORM_CREST | id::MOON_CREST => "Craft, display or hold at the bell for an encore.",
        _ => "",
    };
    if !ability.is_empty() { v.push((ability.into(), ink::TIDE)); }
    if d.wear > 0 {
        v.push((format!("{} / {} uses left", d.wear.saturating_sub(s.wear), d.wear), ink::MUTED));
    }
    if let Some((id, seconds)) = recipe::smelt(s.id) {
        v.push((format!("Kiln   {} in {seconds}s", item(id).name), ink::MUTED));
    }
    if let Some(heat) = recipe::fuel(s.id) {
        v.push((format!("Fuel   {heat}s per item"), ink::AMBER));
    }
    v
}
