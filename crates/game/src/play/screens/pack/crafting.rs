//! Recipe previews are read-only. The simulation owns the transaction, so
//! closing a preview or changing filters can never strand ingredients.

use super::*;
use fellspar_core::block::Tool;
use recipe::{CraftStatus as Status, Crafting, Need};

fn make(s: &mut Session, recipe: &Recipe, batches: usize) -> bool {
    let mut made = false;
    for _ in 0..batches {
        if !s.sim.craft(recipe) {
            break;
        }
        made = true;
    }
    made
}

fn have(n: &Need, pack: &Crafting<'_>) -> u32 {
    n.any.iter().map(|&id| pack.count(id)).sum()
}

fn alternatives(n: &Need) -> String {
    match n.any.as_slice() {
        [one] => item(*one).name.clone(),
        [a, b] => format!("{} or {}", item(*a).name, item(*b).name),
        a if a == recipe::PLANKS => "Any planks".into(),
        _ => "Any felt".into(),
    }
}

/// Follow a component without losing the parent recipe or changing any
/// stacks. Prefer a version the player can already make (e.g. local wood).
fn source(n: &Need, pack: &Crafting<'_>) -> Option<usize> {
    RECIPES.iter().enumerate()
        .filter(|(_, c)| n.any.contains(&c.out.id))
        .min_by_key(|(_, c)| pack.status(c))
        .map(|(i, _)| i)
}

fn gathering(id: ItemId) -> Option<&'static str> {
    Some(match id {
        it::FLINT => "Break scree. Some pieces contain flint.",
        it::FIBRE => "Pull up grass or reeds by hand.",
        it::COAL => "Mine coal seams or fire logs in a kiln.",
        it::COPPER_BAR => "Fire raw copper in a kiln.",
        it::IRON_BAR => "Fire raw iron in a kiln.",
        it::SUNMETAL_BAR => "Fire raw sunmetal in a kiln.",
        it::STARSTEEL_BAR => "Fire raw starsteel in a kiln.",
        it::FELLSPAR => "Mine a fellspar seam with an iron pick or better.",
        it::DOWN => "Gather down from tuftlings or stiltstriders.",
        it::HIDE => "Gather hide from mossbacks or stiltstriders.",
        it::LUMEN_DUST => "Gather lumen caps or hanging vines.",
        it::GLOAM_WISP => "Look for gloams after dark.",
        it::CARAPACE => "Shardbacks sometimes drop a carapace.",
        it::EMBER_HEART => "Cinderhounds sometimes drop ember hearts.",
        it::OLD_CORE => "Defeat a colossus.",
        id::RUBBLE => "Break fellstone to collect rubble.",
        id::FELLSTONE => "Fire rubble in a kiln.",
        id::GLASS => "Fire sand in a kiln.",
        id::REED | id::SEA_RIBBON => "Use a sickle to gather the plant intact.",
        id::SKYFLAX | id::MOONTHISTLE | id::SUNBELL | id::EMBER_POPPY | id::DUSKBELL =>
            "Pick the flower by hand.",
        i if recipe::LOGS.contains(&i) => "Hold the left mouse button to chop wood.",
        _ => return None,
    })
}

/// Use the space beside the armour slots for component help. A floating
/// tooltip here would hide the output and the materials it points to.
pub(super) struct Guide {
    pub need: &'static Need,
    count: u32,
    target: Option<usize>,
}

impl Guide {
    pub(super) fn draw(&self, ui: &mut Ui, gpu: &Gpu, r: Rect) {
        let n = self.need;
        let title = alternatives(n);
        let missing = (n.n as u32).saturating_sub(self.count);
        let mut stock = if missing > 0 { format!("Need {missing} more") } else { format!("{} in pack", self.count) };
        if n.any.len() > 1 && n.n > 1 { stock.push_str("   Materials can be mixed"); }
        let hint = if let Some(i) = self.target {
            format!("Click for {} recipe", RECIPES[i].out.def().name)
        } else {
            n.any.iter().filter_map(|&id| gathering(id)).collect::<Vec<_>>().join(" ")
        };
        let y = r.mid().y - if hint.is_empty() { 23.0 } else { 35.0 };
        ui.rect(r, ink::BASE.mix(ink::PAPER, 0.62));
        ui.rect(Rect { w: 4.0, ..r }, ink::RUST);
        let x = r.x + 14.0;
        let w = r.w - 24.0;
        ui.text(gpu, Face::Bold, fitted(ui, Face::Bold, 21.0, w, &title), vec2(x, y), ink::TYPE, &title);
        label(ui, gpu, Rect::new(x, y + 23.0, w, 23.0), 19.0, ink::NOTE, &stock);
        if !hint.is_empty() {
            label(ui, gpu, Rect::new(x, y + 46.0, w, 23.0), 19.0, ink::RUST, &hint);
        }
    }
}

impl Bag {
    fn follow_recipe(&mut self, from: usize, to: usize) {
        if from == to { return; }
        self.history.push(BookPage {
            pick: from, group: self.group, scroll: self.scroll,
            search: std::mem::take(&mut self.search), affordable: self.affordable,
        });
        self.pick = Some(to);
        self.group = 0;
        self.scroll = 0.0;
        self.search = RECIPES[to].out.def().name.clone();
        self.search_focused = false;
        self.affordable = false;
    }

    fn previous_recipe(&mut self) {
        if let Some(page) = self.history.pop() {
            self.pick = Some(page.pick);
            self.group = page.group;
            self.scroll = page.scroll;
            self.search = page.search;
            self.search_focused = false;
            self.affordable = page.affordable;
        }
    }
}

/// One stack per square, in ingredient consumption order. Prefer single items
/// for the diagram. Combine matching items only when a recipe exceeds nine.
#[derive(Clone, Copy, Debug)]
struct Cell {
    stack: Stack,
    need: usize,
    missing: bool,
}

fn diagram(c: &Recipe, pack: &Crafting<'_>) -> [Option<Cell>; 9] {
    let mut parts = Vec::with_capacity(9);
    pack.ingredients(c, |need, stack, missing| {
        for _ in 0..stack.n {
            parts.push(Cell { stack: Stack { n: 1, ..stack }, need, missing });
        }
    });
    while parts.len() > 9 {
        let Some(i) = parts.windows(2).position(|p| p[0].need == p[1].need && p[0].stack.id == p[1].stack.id && p[0].missing == p[1].missing) else {
            break;
        };
        let merged = parts.remove(i + 1);
        parts[i].stack.n += merged.stack.n;
    }
    let order: &[usize] = match (c.out.def().does, parts.len()) {
        // The last piece is the cord that binds the head to the haft.
        (Use::Tool { tool: Tool::Pick, .. }, 6) => &[0, 1, 2, 4, 7, 5],
        (Use::Tool { tool: Tool::Axe, .. }, 6) => &[0, 1, 3, 4, 7, 5],
        (Use::Tool { .. }, 5) => &[1, 2, 4, 7, 5],
        (Use::Tool { .. }, 4) => &[1, 4, 7, 5],
        (_, 1) => &[4],
        (_, 2) => &[1, 4],
        (_, 3) => &[3, 4, 5],
        (_, 4) => &[0, 1, 3, 4],
        (_, 5) => &[1, 3, 5, 7, 4],
        (_, 6) => &[0, 1, 2, 3, 4, 5],
        (_, 7) => &[0, 2, 3, 5, 6, 8, 4],
        (_, 8) => &[0, 1, 2, 3, 5, 6, 7, 8],
        _ => &[0, 1, 2, 3, 5, 6, 7, 8, 4],
    };
    let mut cells = [None; 9];
    for (&square, part) in order.iter().zip(parts) {
        cells[square] = Some(part);
    }
    cells
}

pub(super) fn need_row(r: Rect, c: &Recipe, i: usize) -> Rect {
    let pitch = ((r.h - 98.0) / c.needs.len().max(1) as f32).min(36.0);
    Rect::new(r.x, r.y + 49.0 + pitch * i as f32, r.w, pitch)
}

fn requirements(ui: &mut Ui, gpu: &Gpu, r: Rect, c: &Recipe, state: Status, pack: &Crafting<'_>, focus: Option<usize>) -> Option<usize> {
    let mut follow = None;
    let mut name = c.out.def().name.clone();
    if c.out.n > 1 {
        name.push_str(&format!(" x{}", c.out.n));
    }
    let size = fitted(ui, Face::Bold, 24.0, r.w, &name);
    ui.text(gpu, Face::Bold, size, vec2(r.x, r.y), ink::TYPE, &name);
    let station = match state {
        Status::Away => format!("Needs {}", c.at.name()),
        Status::Full => "Satchel full".into(),
        _ => c.at.name().into(),
    };
    let tint = if matches!(state, Status::Away | Status::Full) { ink::RUST } else { ink::NOTE };
    let counts = "Have / need";
    let w = ui.width(Face::Body, 18.0, counts);
    let line = Rect::new(r.x, r.y + 26.0, r.w - w - 8.0, 22.0);
    label(ui, gpu, line, 18.0, tint, &station);
    if state == Status::Away && let Some(id) = c.at.block() {
        let hot = ui.hover(line) && !ui.captured;
        let width = ui.width(Face::Body, 18.0, &station).min(line.w);
        ui.rect(Rect::new(line.x, line.y + line.h - 1.0, width, if hot { 3.0 } else { 1.0 }), tint);
        if hot {
            let need = Need { any: vec![id], n: 1 };
            let mut lines = vec![(format!("Stand near the {}", c.at.name().to_ascii_lowercase()), ink::WHITE)];
            if pack.count(id) > 0 { lines.push(("You have one to place".into(), ink::MUTED)); }
            if let Some(i) = source(&need, pack) {
                lines.push(("Click to view recipe".into(), ink::TIDE));
                if ui.mouse.pressed {
                    ui.captured = true;
                    follow = Some(i);
                }
            }
            ui.tip(lines);
        }
    }
    ui.text_right(gpu, Face::Body, 18.0, vec2(r.x + r.w, line.y + 2.0), ink::NOTE, counts);
    for (i, n) in c.needs.iter().enumerate() {
        let row = need_row(r, c, i);
        if focus == Some(i) {
            ui.rect(Rect { x: row.x - 4.0, w: row.w + 8.0, ..row }, ink::BASE.mix(ink::PAPER, 0.65));
        }
        let count = have(n, pack);
        let text = format!("{count} / {}", n.n);
        let w = ui.width(Face::Bold, 19.0, &text);
        let shade = if count >= n.n as u32 { ink::TYPE } else { ink::RUST };
        let icon = n.any.iter().find(|&&id| pack.count(id) > 0).copied().unwrap_or(n.any[0]);
        ui.icon(icon, Rect::new(row.x, row.mid().y - 11.0, 22.0, 22.0), 1.0);
        let name = alternatives(n);
        let area = Rect { x: row.x + 28.0, w: r.w - w - 36.0, ..row };
        if let [a, b] = n.any.as_slice() && area.h >= 30.0 && ui.width(Face::Body, 17.0, &name) > area.w {
            let half = Rect { h: area.h * 0.5, ..area };
            label(ui, gpu, half, 16.0, ink::TYPE, &item(*a).name);
            label(ui, gpu, Rect { y: area.mid().y, ..half }, 16.0, ink::TYPE, &format!("or {}", item(*b).name));
        } else {
            label(ui, gpu, area, 20.0, ink::TYPE, &name);
        }
        ui.text_right(gpu, Face::Bold, 19.0, vec2(r.x + r.w, row.mid().y - 9.5), shade, &text);
    }
    follow
}

#[derive(Default)]
struct Preview {
    batches: usize,
    follow: Option<usize>,
    guide: Option<Guide>,
}

fn preview(ui: &mut Ui, gpu: &Gpu, layout: BagLayout, c: &'static Recipe, state: Status, pack: &Crafting<'_>, pointed: Stack) -> Preview {
    let ready = state == Status::Ready;
    let cells = diagram(c, pack);
    // Hover either representation of an ingredient to trace it to the other
    // one and to compatible piles in storage. Also works from the pack back.
    let inspect = if ui.captured { None } else {
        (0..c.needs.len()).find(|&i| ui.hover(need_row(layout.details(), c, i))).or_else(|| {
            cells.iter().enumerate().find_map(|(i, cell)| cell.filter(|_| ui.hover(layout.ingredient(i))).map(|p| p.need))
        })
    };
    let focus = inspect.or_else(|| c.needs.iter().position(|n| !pointed.is_empty() && n.any.contains(&pointed.id)));
    let guide = inspect.map(|i| {
        let need = &c.needs[i];
        Guide { need, count: have(need, pack), target: source(need, pack) }
    });
    let mut follow = requirements(ui, gpu, layout.details(), c, state, pack, focus);
    if ui.mouse.pressed && !ui.captured && let Some(i) = guide.as_ref().and_then(|g| g.target) {
        ui.captured = true;
        follow = Some(i);
    }
    for (index, cell) in cells.into_iter().enumerate() {
        let r = layout.ingredient(index);
        let hot = cell.is_some() && ui.hover(r) && !ui.captured;
        ui.well(r, hot, cell.is_some_and(|p| Some(p.need) == focus));
        let Some(part) = cell else { continue };
        if part.missing {
            ui.icon(part.stack.id, r.inset(r.w * 0.10), if hot { 0.85 } else { 0.52 });
            if part.stack.n > 1 {
                ui.text_over(gpu, Face::Bold, 19.0, vec2(r.x + r.w - 19.0, r.y + r.h - 24.0), ink::WHITE, &part.stack.n.to_string());
            }
            let minus = Rect::new(r.x + 6.0, r.y + r.h - 17.0, 18.0, 12.0);
            ui.rect(minus, ink::RUST);
            ui.rect(Rect::new(minus.x + 3.0, minus.y + 4.0, 12.0, 4.0), ink::PAPER);
        } else {
            ui.stack(gpu, &part.stack, r);
        }
    }
    let out = layout.output();
    arrow(ui, layout.ingredient(5), out, if ready { 1.0 } else { 0.0 });
    let hot = ui.slot(gpu, out, &c.out, ready);
    let clicked = hot && ready && ui.mouse.pressed;
    if hot {
        let mut lines = describe(c.out);
        if ready {
            lines.push(("Click to make   Shift for up to 5 batches".into(), ink::TIDE));
        }
        ui.tip(lines);
        ui.captured |= clicked;
    }
    let batches = if ready { pack.batch_size(c, 5) } else { 0 };
    let more = if batches < 2 { 5 } else { batches };
    let one = layout.make();
    let five = layout.make_five();
    let once = ui.button(gpu, one, &format!("Make {}", c.out.n), ready);
    let many = ui.button(gpu, five, &format!("Make {}", c.out.n as usize * more), batches >= 2);
    if clicked || once {
        return Preview { batches: if ui.mouse.shift { batches } else { 1 }, ..Default::default() };
    } else if many {
        return Preview { batches, ..Default::default() };
    }
    if !ui.captured && (ui.hover(one) || ui.hover(five)) {
        let total = if ui.hover(five) { more } else if ui.mouse.shift && ready { batches } else { 1 };
        let note = match state {
            Status::Away => format!("Stand near the {}", c.at.name().to_ascii_lowercase()),
            Status::Full => "Make room in your satchel".into(),
            Status::Missing => "Gather the missing ingredients".into(),
            Status::Ready if total > batches => "Only one batch available".into(),
            Status::Ready => format!("Make {} x {}", c.out.n as usize * total, c.out.def().name),
        };
        ui.tip(vec![(note, ink::PAPER)]);
    }
    Preview { batches: 0, follow, guide }
}

/// A preview is recomputed whenever its live inputs differ. The exact
/// inventory (including wear and slot order) matters for output space.
#[derive(Default)]
pub(super) struct RecipeList {
    inventory: Vec<Stack>,
    stations: Vec<Station>,
    query: String,
    group: usize,
    affordable: bool,
    entries: Vec<(usize, Status)>,
    total: usize,
    ready: usize,
}

impl RecipeList {
    fn matches(&self, c: &Recipe) -> bool {
        if self.query.is_empty() { self.group == 0 || self.group == c.group as usize + 1 }
        else { c.out.def().name.to_ascii_lowercase().contains(&self.query) }
    }

    fn update(&mut self, inventory: &Inventory, stations: &[Station], view: &Crafting<'_>, query: &str, group: usize, affordable: bool) {
        if self.inventory == inventory.slots && self.stations == stations && self.query.eq_ignore_ascii_case(query)
            && self.group == group && self.affordable == affordable { return; }
        self.inventory.clone_from(&inventory.slots);
        self.stations.clear();
        self.stations.extend_from_slice(stations);
        self.query.clear();
        self.query.push_str(query);
        self.query.make_ascii_lowercase();
        self.group = group;
        self.affordable = affordable;
        let mut entries = std::mem::take(&mut self.entries);
        entries.clear();
        self.total = 0;
        for (i, c) in RECIPES.iter().enumerate() {
            if !self.matches(c) { continue; }
            self.total += 1;
            let state = view.status(c);
            if !affordable || state == Status::Ready { entries.push((i, state)); }
        }
        entries.sort_unstable_by_key(|&(i, state)| (state, i));
        self.ready = entries.iter().take_while(|(_, state)| *state == Status::Ready).count();
        self.entries = entries;
    }
}

pub(super) fn workshop(ui: &mut Ui, gpu: &Gpu, layout: BagLayout, s: &mut Session, bag: &mut Bag) -> (bool, Option<Guide>) {
    let stations = s.sim.stations();
    let pack = &Crafting::new(&s.sim.player.pack, &stations);
    let near: Vec<_> = stations.iter().filter(|&&at| at != Station::Hand).map(|at| at.name()).collect();
    let panel = layout.panel;
    let station = stations.iter().find_map(|s| s.block()).unwrap_or(id::WORKBENCH);
    ui.icon(station, Rect::new(panel.x + PAD - 2.0, panel.y + 14.0, 40.0, 40.0), 1.0);
    heading(ui, gpu, panel, "Crafting");
    if let Some(page) = bag.history.last() {
        let text = format!("Back to {}", RECIPES[page.pick].out.def().name);
        if ui.button(gpu, layout.previous_recipe(), &text, true) {
            bag.previous_recipe();
        }
    } else {
        let info = if near.is_empty() { "Place a workbench for more recipes".to_owned() } else { format!("Nearby   {}", near.join(", ")) };
        let size = fitted(ui, Face::Body, 19.0, panel.w - 318.0, &info);
        ui.text_right(gpu, Face::Body, size, vec2(layout.close().x - 16.0, panel.y + 34.0 - size * 0.5), ink::NOTE, &info);
    }

    let mut listing = std::mem::take(&mut bag.recipes);
    listing.update(&s.sim.player.pack, &stations, pack, bag.search.trim(), bag.group, bag.affordable);
    if listing.total > 0 {
        book::count(ui, gpu, layout, &format!("{} / {} ready", listing.ready, listing.total));
    }
    if listing.entries.is_empty() {
        book::empty(ui, gpu, layout, bag, listing.total > 0);
        bag.recipes = listing;
        return (false, None);
    }
    let list = &listing.entries;
    let mut quick = 0;
    // Keep a depleted preview disabled under the pointer. Repeated clicks
    // must not craft another recipe just because the ready list changed.
    let mut selected = bag.pick.filter(|&i| RECIPES.get(i).is_some_and(|c| listing.matches(c))).unwrap_or(list[0].0);
    let scroll = book::scroll(ui, layout, list.len(), bag);
    let clip = ui.push_clip(layout.area());
    for (k, &(i, state)) in list.iter().enumerate() {
        let Some(r) = book::visible(layout, k, scroll) else { continue };
        let c = &RECIPES[i];
        let hot = ui.hover(r) && !ui.captured;
        let ready = state == Status::Ready;
        ui.well(r, hot, selected == i);
        ui.icon(c.out.id, r.inset(r.w * 0.09), if ready || hot || selected == i { 1.0 } else { 0.85 });
        if ready {
            check(ui, vec2(r.x + 13.0, r.y + r.h - 13.0), true);
        }
        if hot {
            let name = if c.out.n == 1 { c.out.def().name.clone() } else { format!("{} x{}", c.out.def().name, c.out.n) };
            let mut lines = vec![(name, ink::WHITE)];
            let station = if state == Status::Away { format!("Needs {}", c.at.name()) } else { c.at.name().to_owned() };
            lines.push((station, if state == Status::Away { ink::AMBER } else { ink::MUTED }));
            for n in &c.needs {
                let count = have(n, pack);
                let shade = if count < n.n as u32 { ink::AMBER } else { ink::PAPER };
                lines.push((format!("{}   {count} / {}", alternatives(n), n.n), shade));
            }
            if state == Status::Full {
                lines.push(("Satchel full".into(), ink::AMBER));
            } else if ready {
                lines.push(("Right-click to make".into(), ink::TIDE));
            }
            ui.tip(lines);
            if ui.mouse.pressed || ui.mouse.alt_pressed {
                selected = i;
                ui.captured = true;
                if ready && (ui.mouse.alt_pressed || ui.mouse.shift) {
                    quick = if ui.mouse.shift { 5 } else { 1 };
                }
            }
        }
    }
    ui.pop_clip(clip);
    bag.pick = Some(selected);
    bag.recipes = listing;
    let c = &RECIPES[selected];
    let pointed = pointed_stack(ui, layout, &s.sim.player.pack);
    let action = preview(ui, gpu, layout, c, pack.status(c), pack, pointed);
    if let Some(next) = action.follow { bag.follow_recipe(selected, next); }
    (make(s, c, action.batches.max(quick)), action.guide)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uncached_list(inventory: &Inventory, stations: &[Station], query: &str, group: usize, affordable: bool) -> (Vec<(usize, Status)>, usize, usize) {
        let pack = Crafting::new(inventory, stations);
        let q = query.to_ascii_lowercase();
        let mut list: Vec<_> = RECIPES.iter().enumerate()
            .filter(|(_, c)| if q.is_empty() { group == 0 || group == c.group as usize + 1 } else { c.out.def().name.to_ascii_lowercase().contains(&q) })
            .map(|(i,c)| (i,pack.status(c))).collect();
        let total = list.len();
        list.retain(|(_, state)| !affordable || *state == Status::Ready);
        list.sort_unstable_by_key(|&(i,state)| (state,i));
        let ready = list.iter().take_while(|(_,state)| *state == Status::Ready).count();
        (list,total,ready)
    }

    #[test]
    fn cached_recipe_order_and_status_follow_every_live_input() {
        let mut list = RecipeList::default();
        let mut inv = Inventory::default();
        let at = [Station::Hand, Station::Bench, Station::Loom, Station::Anvil];
        for turn in 0..10 {
            // Every relevant dimension changes, including direct slot edits,
            // wear, ingredient counts, output space and station availability.
            if turn == 5 { inv.slots.fill(Stack::new(id::LANTERN_LOG, 99)); }
            inv.slots[2] = Stack { wear: turn as u16 % 2, ..Stack::new(it::FLINT, turn as u16) };
            inv.slots[3].n = turn as u16 * 2;
            let stations = &at[..turn % 4 + 1];
            let pack = Crafting::new(&inv, stations);
            for group in 0..7 {
                for q in ["", "glass", "GLASS", "COal", "timber frame", "zzzz"] {
                    for affordable in [false,true] {
                        let (before, total, ready) = uncached_list(&inv, stations, q, group, affordable);
                        for _ in 0..2 {
                            list.update(&inv, stations, &pack, q, group, affordable);
                            assert_eq!((&list.entries, list.total, list.ready), (&before, total, ready));
                        }
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "isolated paired recipe query measurement"]
    fn measure_recipe_filter_cache() {
        let mut inv = Inventory::default();
        for (i,s) in inv.slots.iter_mut().enumerate() {
            *s = Stack::new(item::catalogue()[i*5 % item::catalogue().len()], (i*3 % 67 + 1) as u16);
        }
        let at = [Station::Hand,Station::Bench,Station::Loom,Station::Anvil];
        let mut list = RecipeList::default();
        for (scenario, query) in [("all", ""), ("filtered", "a")] {
            for pass in 0..4 {
                for cached in if pass % 2 == 0 { [false,true] } else { [true,false] } {
                    let mut time = Vec::new();
                    for i in 0..1002 {
                        let start = std::time::Instant::now();
                        if cached {
                            list.update(&inv, &at, &Crafting::new(&inv,&at), query, 0, false);
                            std::hint::black_box(&list.entries);
                        } else { std::hint::black_box(uncached_list(&inv,&at,query,0,false)); }
                        if i >= 2 { time.push(start.elapsed().as_nanos()); }
                    }
                    time.sort_unstable();
                    println!("recipe query {scenario} pass={pass} cached={cached} p50_us={:.3} p99_us={:.3}", time[500] as f64/1000., time[990] as f64/1000.);
                }
            }
        }
    }

    #[test]
    fn every_diagram_accounts_for_missing_and_mixed_ingredients() {
        for c in RECIPES.iter() {
            assert!(c.needs.len() <= 4, "{}", c.out.def().name);
            for stock in [0, 1, 99] {
                let mut pack = Inventory::default();
                for n in &c.needs {
                    for &id in &n.any {
                        pack.add(Stack::new(id, stock));
                    }
                }
                let at = [c.at];
                let view = Crafting::new(&pack, &at);
                let cells = diagram(c, &view);
                let mut spent = pack.clone();
                for cell in cells.into_iter().flatten() {
                    let n = &c.needs[cell.need];
                    assert!(n.any.contains(&cell.stack.id));
                    if !cell.missing {
                        assert_eq!(spent.remove(cell.stack.id, cell.stack.n as u32), cell.stack.n as u32);
                    }
                }
                for (i, n) in c.needs.iter().enumerate() {
                    let parts = cells.iter().flatten().filter(|part| part.need == i);
                    let count: u16 = parts.clone().map(|p| p.stack.n).sum();
                    let missing: u16 = parts.filter(|p| p.missing).map(|p| p.stack.n).sum();
                    assert_eq!(count, n.n, "{}", c.out.def().name);
                    assert_eq!(missing as u32, (n.n as u32).saturating_sub(have(n, &view)));
                }
                if c.craftable(&pack) {
                    let mut crafted = pack.clone();
                    assert!(c.craft(&mut crafted));
                    assert_eq!(spent.add(c.out), 0);
                    assert_eq!(spent, crafted);
                }
            }
        }
    }

    #[test]
    fn batch_checks_respect_materials_stations_and_room() {
        let c = RECIPES.iter().find(|r| r.out.id == id::LANTERN_PLANK).unwrap();
        let mut pack = Inventory::default();
        pack.slots.fill(Stack::new(it::FLINT, 99));
        pack.slots[2] = Stack::new(id::LANTERN_LOG, 2);
        let before = pack.clone();
        assert!(Crafting::new(&pack, &[Station::Hand]).status(c) == Status::Full);
        assert_eq!(Crafting::new(&pack, &[Station::Hand]).batch_size(c, 5), 0);
        assert_eq!(pack, before);
        pack.slots[2].n = 1;
        assert!(Crafting::new(&pack, &[Station::Hand]).status(c) == Status::Ready);
        assert_eq!(Crafting::new(&pack, &[Station::Hand]).batch_size(c, 5), 1);
        pack.slots[2].n = 15;
        pack.slots[3] = Stack::new(id::LANTERN_PLANK, 90);
        assert_eq!(Crafting::new(&pack, &[Station::Hand]).batch_size(c, 5), 2);
        pack.slots[3] = Stack::EMPTY;
        assert_eq!(Crafting::new(&pack, &[Station::Hand]).batch_size(c, 5), 5);
        let bench = RECIPES.iter().find(|r| r.out.id == id::KILN).unwrap();
        assert!(Crafting::new(&pack, &[Station::Hand]).status(bench) == Status::Away);
    }
}
