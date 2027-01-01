//! The player's travel journal. Survey once at opening, never while drawing.
//! Chart the actual bell, not the centre of a thirty-block building.

mod keepers;
mod trials;

use super::*;
use super::super::can_leave;
use fellspar_core::{
    item::item,
    sim::Sim,
    worldgen::{Dimension, ruins::{Ruin, Site, routes}},
};

#[derive(Default)]
pub struct AdventureBook {
    pub page: usize,
    sites: [Option<Site>; Ruin::ADVENTURES.len()],
}

// Resolve the prerequisite before choosing a dimension. The same route
// drives the button, the instructions, and Enter's effect on the compass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Bell(i32, i32),
    Portable,
    Cross { to: Dimension, mark_home: bool },
    Unavailable,
}

fn page_for(kind: Ruin) -> usize {
    Ruin::ADVENTURES.iter().position(|&r| r == kind).expect("journal adventure")
}

impl AdventureBook {
    pub fn open(&mut self, sim: &Sim) {
        let p = sim.player.pos.floor().as_ivec3();
        let surface = routes(&sim.world.generator, p.x, p.z);
        self.sites[..surface.len()].copy_from_slice(&surface);
        self.sites[page_for(Ruin::StarfallPalace)] = sim.world.generator.starfall();
        self.sites[page_for(Ruin::Ironworks)] = sim.world.generator.ironworks();
        // Keep a charted route selected. On a first visit suggest a nearby
        // open challenge, including a non-combat one if that is closer.
        let pinned = self.sites.iter().position(|site| site.and_then(Site::bell)
            .is_some_and(|(x, _, z)| Some((x, z)) == sim.pin));
        let next = Ruin::ADVENTURES.iter().enumerate()
            .filter(|&(_, &r)| !sim.player.journal.cleared(r) && gate(sim, r).is_none())
            .filter_map(|(i, _)| Some((self.distance(sim, i)?, i))).min();
        let finale = Ruin::StarfallPalace;
        let unlocked = sim.player.mode == Mode::Wander && !sim.player.journal.cleared(finale)
            && gate(sim, finale).is_none();
        self.page = pinned.or_else(|| unlocked.then(|| page_for(finale)))
            .or_else(|| next.map(|(_, i)| i))
            .or_else(|| Ruin::ADVENTURES.iter().position(|&r| Some(r) == sim.player.journal.rehearsal))
            .unwrap_or(0);
    }

    fn distance(&self, sim: &Sim, i: usize) -> Option<i32> {
        let (x, _, z) = self.sites[i]?.bell()?;
        let p = sim.player.pos;
        Some((x as f64 + 0.5 - p.x).hypot(z as f64 + 0.5 - p.z).round() as i32)
    }

    fn route(&self, sim: &Sim) -> (Ruin, Route) {
        let i = gate(sim, Ruin::ADVENTURES[self.page]).map_or(self.page, page_for);
        let target = Ruin::ADVENTURES[i];
        let to = match target {
            Ruin::StarfallPalace => Dimension::Aether,
            Ruin::Ironworks => Dimension::Cinder,
            _ => Dimension::Surface,
        };
        let route = if !sim.world.generator.has_vigils() {
            if target.keeper().is_some() { Route::Portable } else { Route::Unavailable }
        } else if to != sim.dimension() {
            // M opens the atlas without activating a waystone.
            Route::Cross { to, mark_home: !can_leave(sim, to, false) }
        } else if let Some((x, _, z)) = self.sites[i].and_then(Site::bell) {
            Route::Bell(x, z)
        } else {
            Route::Unavailable
        };
        (target, route)
    }

    pub fn chart(&self, sim: &mut Sim) -> Option<String> {
        let (kind, route) = self.route(sim);
        let message = match route {
            Route::Cross { to, mark_home } => {
                if mark_home {
                    let home = sim.player.spawn.floor().as_ivec3();
                    sim.pin = Some((home.x, home.z));
                }
                let where_from = if mark_home { " near home" } else { "" };
                let keys = if kind == Ruin::Ironworks { "J, then K and Enter" } else { "J" };
                return Some(format!("Press M{where_from} and choose {}. Press {keys} there to chart {}.", to.name(), title(kind)));
            }
            Route::Portable if kind == Ruin::Ironworks =>
                "Vigil Bell set to Ember Siege. Face clear, level ground and right click the bell.".into(),
            Route::Portable => format!("Vigil Bell set to {}. Face clear, level ground and right click the bell.", title(kind)),
            Route::Bell(x, z) => {
                sim.pin = Some((x, z));
                format!("{}   /   Follow the compass to the gold bell at X {x}, Z {z}.", kind.name())
            }
            Route::Unavailable => return None,
        };
        if kind.keeper().is_some() { sim.player.journal.rehearsal = Some(kind); }
        Some(message)
    }
}

fn gate(sim: &Sim, kind: Ruin) -> Option<Ruin> {
    sim.player.journal.prerequisite(kind).filter(|_| sim.player.mode == Mode::Wander)
}

struct Entry {
    clue: &'static str,
    tactics: &'static str,
    reward: u16,
    gift: &'static str,
    benefit: &'static str,
}

const ENTRIES: [Entry; Ruin::ADVENTURES.len()] = [
    Entry {
        clue: "A snorting boar tears up the old tournament ground.",
        tactics: "Sidestep its charge. Close in when the tusks hit the dirt.",
        reward: it::BRIAR_CLEAVER, gift: "Briar Cleaver   /   Workbench",
        benefit: "Sweep nearby foes in a wide arc with each blow.",
    },
    Entry {
        clue: "A glass mantis haunts the cloister above the reflecting pools.",
        tactics: "Slip between the flying shards and run clear of the cross.",
        reward: it::PRISM_BOW, gift: "Prism Bow   /   Workbench",
        benefit: "Split a single arrow into three diverging shots.",
    },
    Entry {
        clue: "A bronze guard keeps watch beneath the great bell.",
        tactics: "Jump over the ringing waves. Watch for a second toll.",
        reward: it::CHIME_MAUL, gift: "Chime Maul   /   Workbench",
        benefit: "Knock back foes around the point of impact.",
    },
    Entry {
        clue: "Three hungry flowers share one heart in the sacred tree.",
        tactics: "Keep moving through the spores. Rush in for the petal storm.",
        reward: it::BLOOM_REAPER, gift: "Bloom Reaper   /   Anvil",
        benefit: "Restore one health with each hit on a hostile creature.",
    },
    Entry {
        clue: "The keeper of the brass clock measures time in sunlight.",
        tactics: "Dodge the sunbeams. Stay between the pincers as they close.",
        reward: it::SOLAR_LANCE, gift: "Solar Lance   /   Anvil",
        benefit: "Pierce a line of enemies up to seven blocks away.",
    },
    Entry {
        clue: "A crowned sky hunter nests in the high watchtower.",
        tactics: "Dodge its dive, jump both waves and punish the landing.",
        reward: it::GALE_BOOTS, gift: "Gale Boots   /   Anvil",
        benefit: "Jump again in midair and shrug off longer falls.",
    },
    Entry {
        clue: "The well sings a new tune each time you beat its melody.",
        tactics: "Watch the bars. Right click the four keys in the order shown.",
        reward: id::CRYSTAL_CYAN, gift: "Deep breath   /   Permanent",
        benefit: "Stay underwater twice as long. Win four cyan crystals.",
    },
    Entry {
        clue: "Race to light the tower from the lowest stair to the crown.",
        tactics: "Right click all six gold lanterns in order. Beat your best time.",
        reward: it::DOWN, gift: "Light feet   /   Permanent",
        benefit: "Fall four extra blocks safely. Win eight pieces of down.",
    },
    Entry {
        clue: "Weave a full sky on a board of nine stars.",
        tactics: "Right click a star to flip it and its four neighbours. Light all nine.",
        reward: it::ARROW, gift: "Star quiver   /   Permanent",
        benefit: "Keep every third arrow you fire. Win a bundle of 24.",
    },
    Entry {
        clue: "A star whale draws the tides beneath a crown of stars.",
        tactics: "Jump the inward tide and find the quiet band in the eclipse.",
        reward: it::STAR_MANTLE, gift: "Star Mantle   /   Anvil",
        benefit: "Hold jump as you fall to glide from island to island.",
    },
    Entry {
        clue: "Survive three waves to wake Kilnheart, the walking furnace.",
        tactics: "Turn with the chains. Stay between the falling hammers.",
        reward: it::EMBER_DRILL, gift: "Ember Drill   /   Anvil",
        benefit: "Drill 3x3 through rock in Wander. Crouch for one block.",
    },
];

const CLUES: [&str; 6] = [
    "Search the lodge loft.", "Search the high tower.", "Search the roof above the bell.",
    "Search the hollow tree.", "Search the observatory.", "Search the high galleries.",
];

fn title(r: Ruin) -> &'static str {
    r.keeper().map_or_else(|| r.name(), |k| k.traits().name)
}

fn progress_note(sim: &Sim) -> String {
    let history = &sim.player.journal;
    let vigils = sim.world.generator.has_vigils();
    let available = Ruin::ADVENTURES.iter().filter(|k| vigils || k.keeper().is_some());
    let total = available.clone().count();
    let cleared = available.filter(|&&k| history.cleared(k)).count();
    let encores = Ruin::COURTS[..6].iter().filter(|&&k| history.encore(k)).count();
    if vigils {
        format!("{cleared} / {total} won       {} / 6 hidden seals       {encores} / 6 surface encores", history.cache_count())
    } else {
        format!("{cleared} / {total} keepers defeated       {encores} / 6 encores for guard")
    }
}

fn directions(sim: &Sim, page: usize, target: Ruin, route: Route) -> (String, String) {
    const SIEGE_REPLAY: &str = "Best time covers all waves and Kilnheart. Hold its crest for an encore.";
    let kind = Ruin::ADVENTURES[page];
    let history = &sim.player.journal;
    let locked = target != kind;
    let finale = kind == Ruin::StarfallPalace;
    let wins = || Ruin::COURTS[..6].iter().filter(|&&k| history.cleared(k)).count();
    if !sim.world.generator.has_vigils() {
        if route == Route::Unavailable {
            return (
                "Trials need a new world. Your terrain is preserved.".into(),
                "You can call all eight keepers here with a Vigil Bell.".into(),
            );
        }
        let hint = if kind == Ruin::Ironworks {
            "Ring your Vigil Bell on level ground to start the optional siege.".into()
        } else if locked && finale {
            format!("{} / 6 keepers defeated. Set your Vigil Bell to {}.", wins(), title(target))
        } else if locked {
            format!("First defeat {}. Use your Vigil Bell to call the keeper.", title(target))
        } else if history.cleared(kind) {
            "For an encore, ring your Vigil Bell while holding this keeper's crest.".into()
        } else {
            "Place a Vigil Bell on level ground. Right click it to call the keeper.".into()
        };
        let detail = if kind == Ruin::Ironworks && history.cleared(kind) {
            SIEGE_REPLAY
        } else if history.cleared(kind) && history.mastered() {
            "All six encores won. You have 10% more guard."
        } else if history.cleared(kind) {
            "Win encores against the first six keepers for 10% more guard."
        } else {
            "Workbench    /    Vigil Bell    /    4 copper bars, 1 fell brick, 1 lumen dust."
        };
        return (hint, detail.into());
    }

    let hint = match route {
        Route::Cross { to, mark_home: false } => format!("Close the journal, press M and choose {}. Press J on arrival.", to.name()),
        Route::Cross { to, mark_home: true } => format!("Press M near home or use a waystone to travel to {}.", to.name()),
        Route::Unavailable => "No court found nearby. Travel farther and check again.".into(),
        _ if kind == Ruin::Ironworks && history.cleared(kind) => SIEGE_REPLAY.into(),
        _ if kind == Ruin::Ironworks => "Ring the gold bell to start the optional siege. No seals needed.".into(),
        _ if locked && finale => "Win all six surface fights to wake Moonwake.".into(),
        _ if locked => format!("First defeat {} at {} to unseal this bell.", title(target), target.name()),
        _ if history.encore(kind) && history.mastered() => "All surface encores won. You have 10% more guard.".into(),
        _ if history.encore(kind) => "Win the six surface encores to gain 10% guard.".into(),
        _ if history.cleared(kind) && kind.keeper().is_some() =>
            "For an encore, ring the bell while holding its keeper's crest.".into(),
        _ => "Follow the compass and right click the gold bell to begin.".into(),
    };
    let detail = if locked && finale {
        format!("{} / 6 defeated    /    Next fight    {} at {}.", wins(), title(target), target.name())
    } else if locked && matches!(route, Route::Cross { .. }) {
        format!("Next fight    /    {} at {}.", title(target), target.name())
    } else if finale {
        "Walk 24 blocks south from the Skyreach landing, then take the west bridge.".into()
    } else if kind == Ruin::Ironworks {
        "Go 8 blocks south from the Cinderdeep landing, then west to the Ironworks.".into()
    } else if kind.keeper().is_none() {
        "Ring the bell again to replay. The first victory grants the gift.".into()
    } else if history.found(kind) {
        "Hidden seal collected. Find all six to unlock the journey home.".into()
    } else {
        format!("Hidden seal    /    {} Find six to unlock the journey home.", CLUES[page])
    };
    (hint, detail)
}

fn line(ui: &mut Ui, gpu: &Gpu, at: Vec2, face: Face, size: f32, ink: Ink, s: &str) {
    let width = ui.width(face, size, s);
    let sz = size * (760.0 / width.max(1.0)).min(1.0);
    ui.text(gpu, face, sz, at, ink, s);
}

const SIZE: Vec2 = vec2(1192.0, 770.0);
const SHORTCUTS: [&str; Ruin::ADVENTURES.len()] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "K"];

fn chapter_button(r: Rect, i: usize) -> Rect {
    let y = r.y + 131.0 + (i / 3) as f32 * 174.0 + (i % 3) as f32 * 46.0;
    Rect::new(r.x + 31.0, y, 344.0, 42.0)
}

fn index(ui: &mut Ui, gpu: &Gpu, sim: &Sim, book: &mut AdventureBook, r: Rect) {
    let history = &sim.player.journal;
    let trials = if sim.world.generator.has_vigils() { "Trials" } else { "Trials    /    New worlds only" };
    let categories = ["Minibosses", "Bosses", trials, "Finale and siege"];
    for (i, &kind) in Ruin::ADVENTURES.iter().enumerate() {
        let b = chapter_button(r, i);
        if i % 3 == 0 {
            ui.text(gpu, Face::Bold, 21.0, vec2(b.x + 1.0, b.y - 27.0), ink::RUST, categories[i / 3]);
        }
        let selected = i == book.page;
        let done = history.cleared(kind);
        let tone = if selected { OAK } else if done { Ink::rgb(0x465f51) } else { ink::RAISED };
        if stone(ui, b, tone) { book.page = i; }
        let edge = if selected { ink::TIDE } else { ink::MUTED };
        if selected { ui.rect(Rect::new(b.x + 4.0, b.y + 4.0, 4.0, b.h - 8.0), edge); }
        ui.text_mid(gpu, Face::Bold, 20.0, vec2(b.x + 24.0, b.mid().y), edge, SHORTCUTS[i]);
        if let Some(crest) = kind.keeper().and_then(|k| k.crest()) {
            ui.emblem(crest, Rect::new(b.x + 42.0, b.mid().y - 16.0, 32.0, 32.0));
        } else {
            ui.icon(ENTRIES[i].reward, Rect::new(b.x + 40.0, b.y + 3.0, 36.0, 36.0), 1.0);
        }
        ui.text(gpu, Face::Bold, 22.0, vec2(b.x + 88.0, b.mid().y - 11.0), ink::WHITE, title(kind));
        let (s, color) = if history.encore(kind) {
            ("Encore".into(), ink::TIDE)
        } else if done {
            ("Won".into(), ink::TIDE)
        } else if gate(sim, kind).is_some() {
            ("Sealed".into(), ink::MUTED)
        } else if let Some(m) = book.distance(sim, i) {
            (format!("{m} m"), ink::PAPER)
        } else if kind == Ruin::Ironworks {
            ("Optional".into(), ink::PAPER)
        } else {
            (String::new(), edge)
        };
        ui.text_right(gpu, Face::Body, 18.0, vec2(b.x + b.w - 14.0, b.mid().y - 9.0), color, &s);
    }
}

fn recall_ready(sim: &Sim) -> bool {
    sim.keeper().is_none() && sim.trial.is_none() && sim.siege.is_none()
        && !sim.player.dead && !sim.landing && !sim.check_landing
}

fn progress(sim: &Sim, book: &AdventureBook, kind: Ruin) -> String {
    let history = &sim.player.journal;
    match (kind, history.siege_best, history.climb_best) {
        (Ruin::Ironworks, Some(t), _) =>
            format!("Best   {}:{:02}.{:02}", t / 1200, t / 20 % 60, t % 20 * 5),
        (Ruin::LanternAscent, _, Some(t)) => format!("Best   {:.2} s", t as f32 * 0.05),
        _ if history.cleared(kind) => format!("Won   {}", history.wins(kind)),
        _ => book.distance(sim, book.page).map_or(String::new(), |m| format!("{m} m")),
    }
}

pub fn journal(ui: &mut Ui, gpu: &Gpu, sim: &Sim, book: &mut AdventureBook) -> Pick {
    let r = panel(ui, SIZE.x, SIZE.y);
    let history = &sim.player.journal;
    heading(ui, gpu, r, "Adventures", &progress_note(sim));
    index(ui, gpu, sim, book, r);
    let i = book.page;
    let kind = Ruin::ADVENTURES[i];
    let (target, route) = book.route(sim);
    let entry = &ENTRIES[i];
    let x = r.x + 398.0;
    let at = |dy| vec2(x, r.y + dy);
    let art = Rect::new(x, r.y + 110.0, 760.0, 188.0);
    ui.bevel(art.inset(-4.0), ink::NIGHT, true);
    if let Some(k) = kind.keeper() { keepers::paint(ui, art, k); }
    else { trials::paint(ui, art, kind); }

    let heading = if kind == Ruin::Ironworks { format!("{}   /   Ember Siege", title(kind)) }
        else if route == Route::Portable { format!("{}   /   Vigil Bell", title(kind)) }
        else if kind.keeper().is_some() { format!("{}   /   {}", title(kind), kind.name()) }
        else { kind.name().to_owned() };
    line(ui, gpu, at(318.0), Face::Display, 34.0, ink::TYPE, &heading);
    let progress = progress(sim, book, kind);
    ui.text_right(gpu, Face::Bold, 22.0, vec2(x + 760.0, r.y + 326.0), ink::RUST, &progress);
    line(ui, gpu, at(367.0), Face::Body, 24.0, ink::TYPE, entry.clue);
    line(ui, gpu, at(400.0), Face::Body, 24.0, ink::TYPE, entry.tactics);

    let plate = Rect::new(x, r.y + 449.0, 760.0, 96.0);
    ui.bevel(plate, ink::SLATE, true);
    let slot = Rect::new(x + 14.0, plate.y + 12.0, 72.0, 72.0);
    ui.icon(entry.reward, slot, 1.0);
    if ui.hover(slot) { ui.tip(vec![(item(entry.reward).name.clone(), ink::PAPER)]); }
    ui.text(gpu, Face::Bold, 23.0, at(466.0) + Vec2::X * 100.0, ink::TIDE, entry.gift);
    ui.text(gpu, Face::Body, 22.0, at(502.0) + Vec2::X * 100.0, ink::PAPER, entry.benefit);

    let (hint, detail) = directions(sim, i, target, route);
    line(ui, gpu, at(565.0), Face::Bold, 21.0, ink::RUST, &hint);
    line(ui, gpu, at(600.0), Face::Body, 21.0, ink::NOTE, &detail);
    let controls = match route {
        Route::Portable => "1 to 9, 0 or K    Choose        Enter    Set bell        J    Close",
        Route::Cross { mark_home: false, .. } => "1 to 9, 0 or K    Choose        Enter    Directions        J    Close",
        Route::Unavailable => "1 to 9, 0 or K    Choose        J    Close",
        _ => "1 to 9, 0 or K    Choose        Enter    Chart        J    Close",
    };
    line(ui, gpu, at(637.0), Face::Body, 20.0, ink::NOTE, controls);
    let y = r.y + 680.0;
    let mut out = Pick::None;
    if ui.button(gpu, Rect::new(x, y, 150.0, 58.0), "Close", true) { out = Pick::Back; }
    if sim.world.generator.has_vigils() && history.cache_count() == 6
        && ui.button(gpu, Rect::new(x + 163.0, y, 226.0, 58.0), "Return home", recall_ready(sim)) {
        out = Pick::Recall;
    }
    let b = Rect::new(x + 404.0, y, 356.0, 58.0);
    let label = match route {
        Route::Cross { mark_home: true, .. } => "Mark way home".into(),
        Route::Cross { to, mark_home: false } => format!("Directions to {}", to.name()),
        Route::Portable => format!("Set bell to {}", title(target)),
        Route::Bell(..) if target != kind => format!("Find {}", title(target)),
        Route::Bell(..) => "Mark bell on compass".into(),
        Route::Unavailable => {
            ui.button(gpu, b, "Route unavailable", false);
            return out;
        }
    };
    if action(ui, gpu, b, &label, true) { out = Pick::Chart; }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fellspar_core::{creature::Creature, player::Player, world::World};
    use glam::DVec3;
    use std::sync::Arc;

    fn wanderer(realm: Dimension) -> Sim {
        let home = DVec3::new(-2.5, 50.0, 4.5);
        let mut sim = Sim::new(World::in_dimension(2026, realm), Player::new(home, Mode::Wander));
        sim.player.relocate(home + 200.0 * DVec3::X);
        sim.pin = Some((81, -15));
        sim
    }

    fn win(sim: &mut Sim, court: Ruin) {
        let mut keeper = Creature::new(court.keeper().unwrap(), sim.player.pos + 8.0 * DVec3::Z, 42);
        keeper.vigil.as_mut().unwrap().bound = true;
        // Exercise the real victory path with only the final hit left.
        keeper.health = 1.0;
        sim.creatures.push(keeper);
        sim.wound(sim.creatures.len() - 1, 10.0, DVec3::ZERO, sim.player.pos);
        assert!(sim.player.journal.cleared(court), "{court:?}");
    }

    #[test]
    fn distant_skyreach_prerequisite_uses_surface_return_without_moving_the_pin() {
        let mut sim = wanderer(Dimension::Aether);
        let mut book = AdventureBook::default();
        book.open(&sim);
        let pin = sim.pin;
        for selected in [Ruin::StarfallPalace, Ruin::Heartroot] {
            book.page = Ruin::ADVENTURES.iter().position(|&k| k == selected).unwrap();
            let (target, route) = book.route(&sim);
            assert_eq!(target, Ruin::BriarRing);
            assert_eq!(route, Route::Cross { to: Dimension::Surface, mark_home: false });
            let (hint, detail) = directions(&sim, book.page, target, route);
            assert!(hint.contains("Surface") && !hint.contains("home"));
            assert!(detail.contains("Thornback"));
            let note = book.chart(&mut sim).unwrap();
            assert!(note.contains("Press M") && note.contains("Surface") && !note.contains("home"));
            assert_eq!(sim.pin, pin);
            assert_eq!(sim.player.journal.rehearsal, None);
        }
        let mut surface = sim.crossing(2026, Dimension::Surface).unwrap();
        book.open(&surface);
        book.page = page_for(Ruin::StarfallPalace);
        let (x, _, z) = book.sites[0].unwrap().bell().unwrap();
        book.chart(&mut surface).unwrap();
        assert_eq!(surface.pin, Some((x, z)));
        assert_eq!(surface.player.journal.rehearsal, Some(Ruin::BriarRing));
    }

    #[test]
    fn skyreach_route_marks_home_only_when_the_atlas_requires_it() {
        let mut sim = wanderer(Dimension::Cinder);
        for &court in &Ruin::COURTS[..6] { win(&mut sim, court); }
        let mut book = AdventureBook::default();
        book.open(&sim);
        assert_eq!(Ruin::ADVENTURES[book.page], Ruin::StarfallPalace);
        let pin = sim.pin;
        for (mode, distance, needs_home) in [
            (Mode::Shape, 200.0, false),
            (Mode::Wander, 8.0, false),
            (Mode::Wander, 8.1, true),
        ] {
            sim.player.mode = mode;
            sim.player.relocate(sim.player.spawn + DVec3::X * distance);
            let note = book.chart(&mut sim).unwrap();
            assert!(note.contains("Skyreach"));
            assert_eq!(note.contains("home"), needs_home);
            assert_eq!(sim.pin, if needs_home { Some((-3, 4)) } else { pin });
        }
    }

    #[test]
    fn ironworks_has_its_own_route_and_full_siege_time() {
        let mut sim = wanderer(Dimension::Cinder);
        let mut book = AdventureBook::default();
        book.open(&sim);
        assert_eq!(Ruin::ADVENTURES[book.page], Ruin::Ironworks);
        assert!(progress_note(&sim).contains("0 / 11"));
        let works = sim.world.generator.ironworks().unwrap();
        let (x, _, z) = works.bell().unwrap();
        assert_ne!((x, z), (works.x, works.z));
        assert_eq!(book.route(&sim), (Ruin::Ironworks, Route::Bell(x, z)));
        book.chart(&mut sim).unwrap();
        assert_eq!(sim.pin, Some((x, z)));
        assert_eq!(sim.player.journal.rehearsal, Some(Ruin::Ironworks));
        win(&mut sim, Ruin::Ironworks);
        assert_eq!(gate(&sim, Ruin::StarfallPalace), Some(Ruin::BriarRing));
        assert_eq!(sim.player.journal.cache_count(), 0);
        sim.player.journal.siege_best = Some(2 * 1200 + 61);
        sim.player.journal.climb_best = Some(30);
        assert_eq!(progress(&sim, &book, Ruin::Ironworks), "Best   2:03.05");
        assert_eq!(progress(&sim, &book, Ruin::LanternAscent), "Best   1.50 s");
        let (hint, detail) = directions(&sim, book.page, Ruin::Ironworks, book.route(&sim).1);
        assert!(hint.contains("waves") && detail.contains("west"));
        for &court in &Ruin::COURTS[..6] { win(&mut sim, court); }
        book.open(&sim);
        assert_eq!(Ruin::ADVENTURES[book.page], Ruin::Ironworks, "keep a charted route selected");
        sim.pin = None;
        book.open(&sim);
        assert_eq!(Ruin::ADVENTURES[book.page], Ruin::StarfallPalace);
    }

    #[test]
    fn siege_is_optional_and_uses_cinderdeep_travel_rules() {
        let mut sim = wanderer(Dimension::Surface);
        let mut book = AdventureBook::default();
        book.open(&sim);
        book.page = page_for(Ruin::Ironworks);
        assert_eq!(book.route(&sim), (Ruin::Ironworks, Route::Cross { to: Dimension::Cinder, mark_home: true }));
        sim.player.relocate(sim.player.spawn);
        let pin = sim.pin;
        let message = book.chart(&mut sim).unwrap();
        assert!(message.contains("Cinderdeep") && message.contains("J, then K"));
        assert_eq!(sim.pin, pin);
        for &court in &Ruin::COURTS[..6] { win(&mut sim, court); }
        assert_eq!(gate(&sim, Ruin::StarfallPalace), None);
        assert!(!sim.player.journal.cleared(Ruin::Ironworks));
    }

    #[test]
    fn siege_reward_matches_the_keepers_crest_and_anvil_recipe() {
        use fellspar_core::recipe::{RECIPES, Station};
        let siege = &ENTRIES[page_for(Ruin::Ironworks)];
        let crest = Ruin::Ironworks.keeper().unwrap().crest().unwrap();
        assert_eq!(crest, id::KILN_CREST);
        assert_eq!(siege.reward, it::EMBER_DRILL);
        let recipe = RECIPES.iter().find(|r| r.out.id == siege.reward).unwrap();
        assert_eq!(recipe.at, Station::Anvil);
        assert!(recipe.needs.iter().any(|need| need.any.contains(&crest)));
        assert!(siege.gift.contains(recipe.at.name()) && siege.benefit.contains("Crouch"));
    }

    #[test]
    fn return_home_stays_disabled_between_siege_waves() {
        let mut sim = wanderer(Dimension::Cinder);
        assert!(recall_ready(&sim));
        sim.siege = Some(fellspar_core::sim::courts::Siege {
            home: sim.player.pos, round: 2, ticks: 410, wait: 50, encore: false,
        });
        assert!(sim.keeper().is_none() && sim.trial.is_none());
        assert!(!recall_ready(&sim));
        sim.siege = None;
        assert!(recall_ready(&sim));
    }

    #[test]
    fn all_eleven_chapters_fit_at_small_scales() {
        use crate::render::ui::Strike;
        assert_eq!(SHORTCUTS, ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "K"]);
        assert_eq!(SHORTCUTS[page_for(Ruin::StarfallPalace)], "0");
        assert_eq!(SHORTCUTS[page_for(Ruin::Ironworks)], "K");
        let r = panel_bounds(vec2(1280.0, 850.0), SIZE.x, SIZE.y);
        for scale in std::iter::once(460.0 / 850.0).chain((54..=150).map(|p| p as f32 * 0.01)) {
            let width = |face, size: f32, text: &str| {
                let strike = Strike::new(face, (size * scale * 2.0_f32).round() * 0.5);
                text.chars().map(|c| strike.advance(c)).sum::<f32>() / scale
            };
            let mut bottom = r.y + 92.0;
            for (i, &kind) in Ruin::ADVENTURES.iter().enumerate() {
                let b = chapter_button(r, i);
                assert!(b.y >= bottom + if i % 3 == 0 { 30.0 } else { 4.0 });
                assert!(b.x > r.x && b.x + b.w < r.x + 398.0 && b.y + b.h <= r.y + r.h - 24.0);
                assert!(b.h * scale >= 22.0 && width(Face::Bold, 20.0, SHORTCUTS[i]) < 26.0);
                let status = if matches!(kind, Ruin::Ironworks | Ruin::StarfallPalace) { "42426407 m" } else { "9999 m" };
                let used = width(Face::Bold, 22.0, title(kind)) + width(Face::Body, 18.0, status);
                assert!(used <= b.w - 110.0, "{kind:?} at {scale} needs {used}");
                bottom = b.y + b.h;
            }
            let heading = width(Face::Display, 34.0, "Kilnheart   /   Ember Siege");
            let time = width(Face::Bold, 22.0, "Best   999:59.95");
            assert!(heading + time < 740.0);
            let siege = &ENTRIES[page_for(Ruin::Ironworks)];
            assert!(width(Face::Body, 22.0, siege.benefit) < 646.0);
            assert!(width(Face::Bold, 26.0, "Directions to Cinderdeep") < 340.0);
        }
    }

    #[test]
    fn legacy_world_can_finish_all_eight_fights_with_one_portable_bell() {
        let mut sim = wanderer(Dimension::Aether);
        Arc::make_mut(&mut sim.world.generator).vigils = false;
        let pin = sim.pin;
        let mut book = AdventureBook::default();
        book.open(&sim);
        assert!(book.sites.iter().all(Option::is_none));
        assert!(progress_note(&sim).contains("0 / 8"));
        assert!(!progress_note(&sim).contains("seals"));
        book.page = page_for(Ruin::Ironworks);
        assert_eq!(book.route(&sim), (Ruin::Ironworks, Route::Portable));
        let (hint, detail) = directions(&sim, book.page, Ruin::Ironworks, Route::Portable);
        assert!(hint.contains("Vigil Bell") && detail.contains("Workbench"));
        assert!(!detail.contains("Ironworks") && !detail.contains("west"));
        assert!(book.chart(&mut sim).unwrap().contains("Ember Siege"));
        assert_eq!(sim.player.journal.rehearsal, Some(Ruin::Ironworks));
        assert_eq!(sim.pin, pin);
        win(&mut sim, Ruin::Ironworks);
        assert!(!sim.player.journal.mastered());
        book.page = page_for(Ruin::StarfallPalace);
        for &next in Ruin::COURTS[..6].iter().chain([&Ruin::StarfallPalace]) {
            let (target, route) = book.route(&sim);
            assert_eq!((target, route), (next, Route::Portable));
            let (hint, detail) = directions(&sim, book.page, target, route);
            assert!(hint.contains("Vigil Bell") && detail.contains("Workbench"));
            assert!(!hint.contains("Palace") && !detail.contains("west"));
            let note = book.chart(&mut sim).unwrap();
            assert!(note.contains(title(next)) && note.contains("Vigil Bell"));
            assert_eq!(sim.player.journal.rehearsal, Some(next));
            assert_eq!(sim.pin, pin);
            win(&mut sim, next);
        }
        assert!(progress_note(&sim).contains("8 / 8"));
        for (i, kind) in Ruin::ADVENTURES.iter().enumerate().filter(|(_, k)| k.keeper().is_none()) {
            book.page = i;
            assert_eq!(book.route(&sim), (*kind, Route::Unavailable));
            assert!(book.chart(&mut sim).is_none());
            assert_eq!(sim.player.journal.rehearsal, Some(Ruin::StarfallPalace));
            assert_eq!(sim.pin, pin);
        }
    }

    #[test]
    #[ignore = "requires a wgpu adapter"]
    fn skyreach_and_legacy_journal_controls() {
        use crate::play::{game::Screen, settings::Settings};
        use crate::playtest::Tester;
        use winit::keyboard::KeyCode::{self, *};

        fn press(t: &mut Tester, key: KeyCode) {
            t.game.input.key(key, true);
            t.frames(1);
            t.game.input.key(key, false);
            t.frames(1);
        }

        let out = std::env::var_os("FELLSPAR_JOURNAL_SHOTS").map(Into::into);
        let settings = Settings { detail: 4.0, horizon: 1536.0, wildlife: 0, show_fps: false, ..Settings::default() };
        let root = std::env::temp_dir().join(format!("fellspar-journal-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut t = Tester::new(&root, out, (720, 460), settings);
        t.game.create("Crossing", "2026", Mode::Wander).unwrap();
        assert!(t.until(5000, |g| g.screen == Screen::Play));
        assert_eq!(t.game.command("/dimension skyreach"), "Welcome to Skyreach.");
        assert!(t.until(5000, |g| g.screen == Screen::Play));
        let sim = &mut t.game.session.sim;
        sim.player.spawn += DVec3::X * 200.0;
        let pin = Some((81, -15));
        sim.pin = pin;
        // Aim at physical pixels on the smallest window, including the last row.
        let ui = &mut t.game.ui;
        let mut book = AdventureBook::default();
        book.open(sim);
        for i in 0..Ruin::ADVENTURES.len() {
            ui.begin(vec2(720.0, 460.0), 0.7, 0.0);
            let b = chapter_button(panel_bounds(ui.size, SIZE.x, SIZE.y), i);
            ui.mouse.at = (b.mid() * ui.scale).round() / ui.scale;
            ui.mouse.pressed = true;
            book.page = (i + 1) % Ruin::ADVENTURES.len();
            journal(ui, &t.game.renderer.gpu, sim, &mut book);
            assert_eq!(book.page, i);
        }
        ui.mouse = Default::default();
        press(&mut t, KeyJ);
        press(&mut t, KeyK);
        t.shot("skyreach-siege");
        press(&mut t, Digit0);
        t.shot("skyreach-prerequisite");
        press(&mut t, Enter);
        assert_eq!(t.game.screen, Screen::Play);
        assert_eq!(t.game.session.sim.pin, pin);
        t.shot("skyreach-directions");
        Arc::make_mut(&mut t.game.session.sim.world.generator).vigils = false;
        press(&mut t, KeyH);
        t.shot("legacy-skyreach");
        press(&mut t, Digit4);
        t.shot("legacy-travel");
        press(&mut t, KeyH);
        press(&mut t, KeyJ);
        press(&mut t, Digit7);
        t.shot("legacy-trial");
        press(&mut t, Enter);
        assert_eq!(t.game.screen, Screen::Journal(false));
        press(&mut t, Digit0);
        t.shot("legacy-finale");
        press(&mut t, Enter);
        assert_eq!(t.game.session.sim.player.journal.rehearsal, Some(Ruin::BriarRing));
        assert_eq!(t.game.session.sim.pin, pin);
        for &court in &Ruin::COURTS[..6] { win(&mut t.game.session.sim, court); }
        press(&mut t, KeyJ);
        t.shot("legacy-moonwake");
        press(&mut t, Enter);
        assert_eq!(t.game.session.sim.player.journal.rehearsal, Some(Ruin::StarfallPalace));
        assert_eq!(t.game.session.sim.pin, pin);
        press(&mut t, KeyJ);
        press(&mut t, KeyK);
        t.shot("legacy-siege");
        press(&mut t, Enter);
        assert_eq!(t.game.session.sim.player.journal.rehearsal, Some(Ruin::Ironworks));
        win(&mut t.game.session.sim, Ruin::Ironworks);
        t.game.session.sim.player.journal.siege_best = Some(2461);
        press(&mut t, KeyJ);
        press(&mut t, KeyK);
        t.shot("legacy-siege-best");
        press(&mut t, ArrowRight);
        press(&mut t, Enter);
        assert_eq!(t.game.session.sim.player.journal.rehearsal, Some(Ruin::BriarRing));
        assert_eq!(t.game.session.sim.pin, pin);
        drop(t);
        std::fs::remove_dir_all(root).unwrap();
    }
}
