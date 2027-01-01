//! A Shape-only page in the book. Its buttons start a preview directly,
//! without passing a transferable stack through the cursor or the belt.

use super::*;
use fellspar_core::vehicle::{CAPACITY, Fleet, VehicleKind::*};

mod thumbnail;

fn description(kind: VehicleKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        Roadster => ("Sports car", "Quick off the line. Slide through turns.", "W / S   Drive and reverse      Space   Drift"),
        Rover => ("Off-road truck", "Low gearing for rough, steep trails.", "W / S   Drive and reverse      Space   Brake"),
        Falcon => ("Fighter jet", "Swept wings and twin cannons.", "W   Throttle      Space   Lift off at 15 m/s"),
        Kestrel => ("Helicopter", "Hover, strafe and fire from the air.", "Space / Shift   Rise and land      WASD   Fly"),
    }
}

fn matched(kind: VehicleKind, query: &str) -> bool {
    let tags = match kind {
        Roadster => "roadster sports cars automobile drift",
        Rover => "rover cars off-road offroad trucks 4x4",
        Falcon => "falcon fighter jets planes aircraft airplane",
        Kestrel => "kestrel helicopters chopper rotorcraft aircraft",
    };
    query.is_empty()
        || "vehicles".starts_with(query)
        || "fleet".starts_with(query)
        || query.split_whitespace().all(|word| tags.split_whitespace().any(|tag| tag.starts_with(word)))
}

pub(super) fn open(ui: &mut Ui, gpu: &Gpu, l: BagLayout, bag: &mut Bag) -> bool {
    let q = bag.search.trim().to_ascii_lowercase();
    if !q.is_empty() {
        // Never hide an existing item search (e.g. "air" in "stair").
        let found = VehicleKind::ALL.into_iter().find(|&k| matched(k, &q));
        if found.is_none() {
            bag.vehicle = None;
        } else if bag.vehicle.is_none() && q.len() >= 3 && !bag.catalogue.has_items(&q, bag.shape_group) {
            bag.vehicle = found;
        }
    }
    let active = bag.vehicle.is_some();
    if ui.button(gpu, l.vehicles(), if active { "All items" } else { "Vehicles" }, true) {
        bag.clear_search();
        bag.vehicle = (!active).then_some(Roadster);
        return !active;
    }
    active
}

pub(super) fn catalogue(ui: &mut Ui, gpu: &Gpu, l: BagLayout, bag: &mut Bag, fleet: &Fleet) -> Option<VehicleKind> {
    let query = bag.search.trim().to_ascii_lowercase();
    let kinds = VehicleKind::ALL.into_iter().filter(|&k| matched(k, &query));
    let hover = kinds.clone().enumerate().find(|(i, _)| ui.hover(l.vehicle(*i)) && !ui.captured).map(|(_, kind)| kind);
    let selected = hover.or_else(|| bag.vehicle.filter(|&k| matched(k, &query))).or_else(|| kinds.clone().next())?;
    bag.vehicle = Some(selected);
    let count = fleet.vehicles().len();
    let allowed = bag.held.is_empty() && count < CAPACITY;
    let mut place = hover.is_some() && allowed && ui.mouse.pressed;
    ui.captured |= place;
    for (i, kind) in kinds.enumerate() {
        let r = l.vehicle(i);
        let hot = hover == Some(kind);
        let (class, summary, _) = description(kind);
        let accent = Ink::rgb(match kind {
            Roadster => 0xFF7863,
            Rover => 0xFFC162,
            Falcon => 0x91D6FF,
            Kestrel => 0x6CE9C5,
        });
        let on = selected == kind;
        let fill = if on { ink::NIGHT.mix(accent, 0.15) } else { ink::SLATE };
        ui.bevel(r, fill, !hot);
        if on {
            outline(ui, r.inset(2.0), accent);
        }
        let w = (r.h * 1.34).min(r.w * 0.37);
        let picture = Rect::new(r.x + 10.0, r.y + 10.0, w - 10.0, r.h - 20.0);
        ui.rect(picture, ink::NIGHT.mix(accent, 0.08));
        thumbnail::paint(ui, gpu, kind, picture.inset(4.0));
        let x = picture.x + picture.w + 16.0;
        let y = r.mid().y;
        let width = r.x + r.w - x - 10.0;
        ui.text(gpu, Face::Bold, 18.0, vec2(x, y - 42.0), accent, class);
        ui.text(gpu, Face::Display, 28.0, vec2(x - 1.0, y - 18.0), ink::PAPER, kind.name());
        label(ui, gpu, Rect::new(x, y + 18.0, width, 26.0), 19.0, ink::MUTED, summary);
    }

    let panel = l.panel;
    ui.icon(id::OCHRE_BRICK, Rect::new(panel.x + PAD, panel.y + 16.0, 36.0, 36.0), 1.0);
    heading(ui, gpu, panel, "Shape   /   Vehicles");
    ui.text_right(gpu, Face::Bold, 19.0, vec2(l.close().x - 18.0, panel.y + 24.0), ink::NOTE, &format!("{count} / {CAPACITY} here"));
    let at = l.ingredient(0);
    let well = Rect { w: l.details().h * 1.23, h: l.details().h, ..at };
    ui.bevel(well, Ink::rgb(0x273440), true);
    thumbnail::paint(ui, gpu, selected, well.inset(8.0));
    let x = well.x + well.w + 18.0;
    let width = panel.x + panel.w - PAD - x;
    let (_, _, controls) = description(selected);
    let hint = if !bag.held.is_empty() {
        "Put the held item away first."
    } else if !allowed {
        "Fleet full. Shift + V removes a parked vehicle."
    } else if selected.aircraft() {
        "Use open ground or start in flight with F."
    } else {
        "Choose open ground, then right-click to drive."
    };
    ui.text(gpu, Face::Display, 28.0, vec2(x, well.y + 3.0), ink::TYPE, selected.name());
    label(ui, gpu, Rect::new(x, well.y + 40.0, width, 23.0), 20.0, ink::RUST, controls);
    label(ui, gpu, Rect::new(x, well.y + 70.0, width, 23.0), 19.0, ink::TYPE, hint);
    label(ui, gpu, Rect::new(x, well.y + 96.0, width, 23.0), 18.0, ink::TYPE, "Left   Cannon      Right   Homing rockets");
    label(ui, gpu, Rect::new(x, well.y + 122.0, width, 23.0), 18.0, ink::RUST, "Weapons destroy terrain and buildings.");
    let button = Rect::new(x, well.y + well.h - 44.0, width, 44.0);
    if ui.button(gpu, button, &format!("Place {}", selected.name()), allowed) {
        place = true;
    }
    place.then_some(selected)
}

#[test]
fn vehicle_search_includes_common_names_and_models() {
    for (key, expected) in
        [("car", 2), ("cars", 2), ("jet", 1), ("fighter jet", 1), ("helicopter", 1), ("vehicles", 4), ("aircraft", 2), ("stone", 0)]
    {
        assert_eq!(VehicleKind::ALL.into_iter().filter(|&k| matched(k, key)).count(), expected, "{key}");
    }
}
