//! Title, pause, create, worlds, settings and respawn menus.

use crate::mark;
mod guide;
pub use guide::{GUIDE_PAGES, first_page, guide, turn_page};

use crate::play::settings::Settings;
use crate::render::gpu::Gpu;
use crate::render::ui::{Face, Ink, Rect, Ui, ink};
use fellspar_core::block::id;
use fellspar_core::item::it;
use fellspar_core::player::Mode;
use glam::{Vec2, vec2};
use std::borrow::Cow;

const OAK: Ink = Ink::rgb(0x735732);

pub enum Pick {
    None,
    Back,
    Continue,
    New,
    Worlds,
    Settings,
    Guide,
    Retry,
    Quit,
    Leave,
    Create { name: String, seed: String, mode: Mode },
    Open(usize),
    Remove(usize),
    Archive,
    Restore(usize),
    Wake,
}

fn centered(mid: Vec2, w: f32, h: f32) -> Rect {
    Rect::new(mid.x - w * 0.5, mid.y - h * 0.5, w, h)
}

/// Names can include wide fallback glyphs. Shorten at a character boundary.
fn fit<'a>(ui: &Ui, face: Face, size: f32, text: &'a str, width: f32) -> Cow<'a, str> {
    if ui.width(face, size, text) <= width {
        return Cow::Borrowed(text);
    }
    let limit = width - ui.width(face, size, "...");
    let mut end = 0;
    let mut advance = 0.0;
    for (i, c) in text.char_indices() {
        let next = i + c.len_utf8();
        advance += ui.width(face, size, &text[i..next]);
        if advance > limit {
            break;
        }
        end = next;
    }
    Cow::Owned(format!("{}...", &text[..end]))
}

fn panel(ui: &mut Ui, w: f32, h: f32) -> Rect {
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::LINE.a(0.55));
    let r = centered(ui.size * 0.5, w, h);
    ui.panel(r);
    r
}

fn rule(ui: &mut Ui, r: Rect, y: f32) {
    ui.rect(Rect::new(r.x + 30.0, y, r.w - 60.0, 2.0), ink::WELL);
    ui.rect(Rect::new(r.x + 30.0, y + 2.0, r.w - 60.0, 2.0), ink::PAPER);
}

fn heading(ui: &mut Ui, gpu: &Gpu, r: Rect, label: &str, note: &str) {
    mark::crystal(ui, vec2(r.x + 51.0, r.y + 48.0), 1.15);
    ui.text(gpu, Face::Display, 38.0, vec2(r.x + 80.0, r.y + 29.0), ink::TYPE, label);
    let note = fit(ui, Face::Body, 20.0, note, r.w - 390.0);
    ui.text_right(gpu, Face::Body, 20.0, vec2(r.x + r.w - 36.0, r.y + 39.0), ink::NOTE, &note);
    rule(ui, r, r.y + 88.0);
}

fn click(ui: &mut Ui, r: Rect) -> bool {
    if ui.hover(r) && ui.mouse.pressed && !ui.captured {
        ui.captured = true;
        true
    } else {
        false
    }
}

fn stone(ui: &mut Ui, r: Rect, color: Ink) -> bool {
    let hot = ui.hover(r) && !ui.captured;
    ui.key_face(r, color, hot, hot && ui.mouse.down);
    click(ui, r)
}

fn caption(ui: &mut Ui, gpu: &Gpu, mid: Vec2, size: f32, label: &str) {
    ui.text_mid(gpu, Face::Bold, size, mid + vec2(0.0, 2.0), ink::LINE, label);
    ui.text_mid(gpu, Face::Bold, size, mid, ink::WHITE, label);
}

fn action(ui: &mut Ui, gpu: &Gpu, r: Rect, label: &str, primary: bool) -> bool {
    let hit = stone(ui, r, if primary { OAK } else { ink::RAISED });
    caption(ui, gpu, r.mid(), 26.0, label);
    hit
}

fn arrow(ui: &mut Ui, middle: Vec2, color: Ink) {
    for (row, len) in [1, 2, 4, 6, 8, 6, 4, 2, 1].into_iter().enumerate() {
        let p = middle + vec2(-10.0, row as f32 * 3.0 - 13.5);
        ui.rect(Rect::new(p.x, p.y, len as f32 * 3.0, 3.0), color);
    }
}

pub fn title_screen(ui: &mut Ui, gpu: &Gpu, last: Option<&str>, time: f32) -> Pick {
    ui.boxed(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::BLACK.a(0.10), ink::BLACK.a(0.32), 0.0, 0.0, ink::BLACK);
    mark::wordmark(ui, time);
    let first = vec2(ui.size.x * 0.5, ui.size.y * 0.48);
    let mut out = Pick::None;
    let mut key = |ui: &mut Ui, r: Rect, label: &str, choice: Pick, note: Option<&str>| {
        let hot = ui.hover(r);
        ui.rect(Rect { y: r.y + 4.0, ..r }, ink::BLACK.a(0.40));
        if stone(ui, r, ink::RAISED) { out = choice; }
        let mid = r.mid() + vec2(0.0, if hot && ui.mouse.down { 2.0 } else { -2.0 });
        let at = if note.is_some() { mid - vec2(0.0, 11.0) } else { mid };
        let size = if note.is_some() { 28.0 } else { 31.0 };
        let start = at - vec2(ui.width(Face::Bold, size, label), size) * 0.5;
        ui.text_over(gpu, Face::Bold, size, start, if hot { ink::TIDE } else { ink::WHITE }, label);
        if let Some(name) = note {
            let shown = fit(ui, Face::Body, 20.0, name, r.w - 72.0);
            let start = mid - vec2(ui.width(Face::Body, 20.0, &shown) * 0.5, -6.0);
            ui.text_over(gpu, Face::Body, 20.0, start, ink::TIDE, &shown);
            if hot && shown != name { ui.tip(vec![(name.to_owned(), ink::PAPER)]); }
        }
    };
    let width = 568.0;
    let row = |index: i32| first + vec2(0.0, index as f32 * 81.0);
    let offset = i32::from(last.is_some());
    if last.is_some() {
        key(ui, centered(row(0), width, 71.0), "Continue", Pick::Continue, last);
    }
    key(ui, centered(row(offset), width, 67.0), "New world", Pick::New, None);
    key(ui, centered(row(offset + 1), width, 67.0), "Worlds", Pick::Worlds, None);
    let lower = row(offset + 2) + vec2(0.0, 20.0);
    key(ui, centered(lower - vec2(146.0, 0.0), 276.0, 64.0), "Settings", Pick::Settings, None);
    key(ui, centered(lower + vec2(146.0, 0.0), 276.0, 64.0), "Quit", Pick::Quit, None);
    ui.text_over(gpu, Face::Body, 20.0, vec2(19.0, ui.size.y - 36.0), ink::PAPER, concat!("Fellspar ", env!("CARGO_PKG_VERSION")));
    out
}

pub fn read_failure(ui: &mut Ui, gpu: &Gpu, reason: &str, played: bool) -> Pick {
    ui.rect(Rect::new(0.0, 0.0, ui.size.x, ui.size.y), ink::NIGHT);
    let r = panel(ui, 950.0, 384.0);
    heading(ui, gpu, r, "Could not read saved terrain", "World paused");
    let line = fit(ui, Face::Bold, 22.0, reason, r.w - 80.0);
    ui.text(gpu, Face::Bold, 22.0, vec2(r.x + 40.0, r.y + 120.0), ink::RUST, &line);
    ui.text(gpu, Face::Body, 22.0, vec2(r.x + 40.0, r.y + 178.0), ink::TYPE, "The game left this file unchanged. The affected area is unavailable.");
    ui.text(gpu, Face::Body, 22.0, vec2(r.x + 40.0, r.y + 212.0), ink::TYPE, "Check the drive or restore the file from a backup, then try again.");
    if action(ui, gpu, Rect::new(r.x + 40.0, r.y + 284.0, 422.0, 62.0), "Try again", true) { return Pick::Retry; }
    let leave = if played { "Save and leave" } else { "Back to title" };
    if action(ui, gpu, Rect::new(r.x + 488.0, r.y + 284.0, 422.0, 62.0), leave, false) { Pick::Leave } else { Pick::None }
}

pub fn pause(ui: &mut Ui, gpu: &Gpu, name: &str) -> Pick {
    let r = panel(ui, 716.0, 704.0);
    let mid = r.mid();
    ui.text_mid(gpu, Face::Display, 42.0, vec2(mid.x, r.y + 54.0), ink::TYPE, "Paused");
    let name = fit(ui, Face::Body, 24.0, name, r.w - 80.0);
    ui.text_mid(gpu, Face::Body, 24.0, vec2(mid.x, r.y + 99.0), ink::RUST, &name);
    let mut out = Pick::None;
    for (i, (text, pick)) in [("Resume", Pick::Back), ("Settings", Pick::Settings), ("Save and leave", Pick::Leave)].into_iter().enumerate() {
        let b = centered(mid + vec2(0.0, (i as f32 - 1.0) * 78.0), 476.0, 66.0);
        if action(ui, gpu, b, text, i == 0) {
            out = pick;
        }
    }

    let manual = centered(mid + vec2(0.0, -156.0), 476.0, 58.0);
    if ui.button(gpu, manual, "Field guide   [H]", true) {
        out = Pick::Guide;
    }

    rule(ui, r, mid.y + 156.0);
    let controls = [
        [("WASD", "Move"), ("Space", "Jump"), ("F", "Fly in Shape")],
        [("Left click", "Dig or hit"), ("Right click", "Use or place"), ("E", "Satchel")],
        [("M", "Atlas"), ("/", "Console"), ("F3", "Stats")],
    ];
    for (col, hints) in controls.iter().enumerate() {
        for (row, (key, text)) in hints.iter().enumerate() {
            let at = vec2(r.x + [32.0, 242.0, 518.0][col], mid.y + 202.0 + row as f32 * 48.0);
            let cap = Rect::new(at.x, at.y - 15.0, if col == 1 { 126.0 } else { 72.0 }, 30.0);
            ui.bevel(cap, ink::NIGHT, true);
            ui.text_mid(gpu, Face::Bold, 20.0, cap.mid(), ink::TIDE, key);
            ui.text(gpu, Face::Body, 21.0, at + vec2(cap.w + 10.0, -10.5), ink::TYPE, text);
        }
    }
    out
}

pub fn fallen(ui: &mut Ui, gpu: &Gpu, recover: bool) -> Pick {
    let r = panel(ui, 664.0, 316.0);
    let mid = r.mid();
    ui.icon(it::GLOAM_WISP, centered(mid - vec2(0.0, 101.0), 72.0, 72.0), 1.0);
    ui.text_mid(gpu, Face::Display, 40.0, mid - vec2(0.0, 30.0), ink::TYPE, "The Fell keeps you");
    if recover {
        ui.text_mid(gpu, Face::Body, 22.0, mid + vec2(0.0, 12.0), ink::TYPE, "Follow the Pack marker to recover your gear.");
        ui.text_mid(gpu, Face::Body, 19.0, mid + vec2(0.0, 40.0), ink::RUST, "Drops last five minutes of play.");
    } else {
        ui.text_mid(gpu, Face::Body, 22.0, mid + vec2(0.0, 20.0), ink::NOTE, "You will wake at home.");
    }
    if action(ui, gpu, centered(mid + vec2(0.0, 96.0), 352.0, 64.0), "Wake again", true) { Pick::Wake } else { Pick::None }
}

/// Text fields of the new-world form.
#[derive(Default)]
pub struct Form {
    pub name: String,
    pub seed: String,
    pub on_seed: bool,
    pub shape: bool,
}

pub fn new_world(ui: &mut Ui, gpu: &Gpu, f: &mut Form) -> Pick {
    let r = panel(ui, 856.0, 660.0);
    heading(ui, gpu, r, "New world", "Tab switches fields");
    let left = r.x + 36.0;
    for (i, (label, hint)) in [("World name", "Untitled country"), ("Seed", "Enter a word or number, or leave blank for a random world")].into_iter().enumerate() {
        let y = r.y + 110.0 + i as f32 * 102.0;
        ui.text(gpu, Face::Bold, 21.0, vec2(left, y), ink::TYPE, label);
        let b = Rect::new(left, y + 31.0, 784.0, 54.0);
        if click(ui, b) {
            f.on_seed = i == 1;
        }
        let focused = f.on_seed == (i == 1);
        if focused || ui.hover(b) {
            ui.rect(b.inset(-2.0), if focused { ink::TIDE } else { ink::FAINT });
        }
        ui.bevel(b, ink::NIGHT, true);
        let t = if i == 0 { &f.name } else { &f.seed };
        let clip = ui.push_clip(b.inset(8.0));
        let width = ui.width(Face::Body, 24.0, t);
        let x = b.x + 18.0 - (width - (b.w - 36.0)).max(0.0);
        if t.is_empty() {
            ui.text(gpu, Face::Body, 20.0, vec2(x + 3.0, b.mid().y - 10.0), ink::FAINT, hint);
        } else {
            ui.text(gpu, Face::Body, 24.0, vec2(x, b.mid().y - 12.0), ink::WHITE, t);
        }
        if focused && (ui.time * 1.65).fract() < 0.6 {
            ui.rect(Rect::new(x + width, b.mid().y - 14.0, 2.0, 28.0), ink::TIDE);
        }
        ui.pop_clip(clip);
    }

    ui.text(gpu, Face::Bold, 21.0, vec2(left, r.y + 316.0), ink::TYPE, "Game mode");
    let modes = [("Wander", it::COPPER_PICK, "Gather, craft and find", "shelter before nightfall."), ("Shape", id::LANTERN_WARM, "Fly with F and build", "with every block.")];
    for (i, (mode, icon, line1, line2)) in modes.into_iter().enumerate() {
        let b = Rect::new(left + i as f32 * 400.0, r.y + 349.0, 384.0, 138.0);
        if click(ui, b) {
            f.shape = i == 1;
        }
        let on = f.shape == (i == 1);
        if on || ui.hover(b) {
            ui.rect(b.inset(-2.0), if on { ink::TIDE } else { ink::FAINT });
        }
        ui.bevel(b, if on { OAK } else { ink::NIGHT }, !on);
        ui.icon(icon, centered(vec2(b.x + 55.0, b.mid().y), 74.0, 74.0), 1.0);
        let check = Rect::new(b.x + b.w - 44.0, b.y + 20.0, 24.0, 24.0);
        ui.bevel(check, ink::NIGHT, true);
        if on {
            ui.rect(check.inset(6.0), ink::TIDE);
        }
        ui.text(gpu, Face::Bold, 27.0, vec2(b.x + 103.0, b.y + 19.0), if on { ink::TIDE } else { ink::PAPER }, mode);
        for (n, line) in [line1, line2].into_iter().enumerate() {
            ui.text(gpu, Face::Body, 20.0, vec2(b.x + 103.0, b.y + 59.0 + n as f32 * 26.0), ink::PAPER, line);
        }
    }

    ui.text_mid(gpu, Face::Body, 20.0, vec2(r.mid().x, r.y + 525.0), ink::NOTE, "WASD to move     Space to jump     E to craft     Esc for controls");
    let y = r.y + 568.0;
    let back = ui.button(gpu, Rect::new(left, y, 234.0, 64.0), "Back", true);
    let create = action(ui, gpu, Rect::new(left + 250.0, y, 534.0, 64.0), "Set out", true);
    if back {
        Pick::Back
    } else if create {
        Pick::Create { name: f.name.clone(), seed: f.seed.clone(), mode: if f.shape { Mode::Shape } else { Mode::Wander } }
    } else {
        Pick::None
    }
}

fn scroll_worlds(ui: &mut Ui, area: Rect, content: f32, at: &mut f32) {
    // Ui::active carries a control ID in the high word and the pointer's
    // offset into the thumb in the low word for the duration of a drag.
    const SCROLL: u64 = 0x574F_524C;
    let limit = (content - area.h).max(0.0);
    if limit == 0.0 {
        *at = 0.0;
        return;
    }
    let track = Rect::new(area.x + area.w + 8.0, area.y, 18.0, area.h);
    let thumb = (area.h * area.h / content).max(32.0);
    if ui.hover(area) || ui.hover(track) {
        *at -= ui.mouse.wheel * 84.0;
    }
    *at = at.clamp(0.0, limit);
    let travel = track.h - thumb;
    let pointer = ui.mouse.at.y - track.y;
    if click(ui, track) {
        let local = pointer - *at * travel / limit;
        let grab = if (0.0..thumb).contains(&local) { local } else { thumb * 0.5 };
        ui.active = Some((SCROLL << 32) | u64::from(grab.to_bits()));
    }
    let drag = ui.active.filter(|key| key >> 32 == SCROLL);
    if let Some(key) = drag {
        let grab = f32::from_bits(key as u32);
        *at = ((pointer - grab) * limit / travel).clamp(0.0, limit);
    }
    let y = track.y + *at * travel / limit;
    ui.bevel(track, ink::NIGHT, true);
    ui.bevel(Rect { y, h: thumb, ..track }, if ui.hover(track) || drag.is_some() { ink::TIDE } else { ink::MUTED }, false);
}

pub fn worlds(ui: &mut Ui, gpu: &Gpu, list: &[(String, String)], scroll: &mut f32, doomed: Option<usize>, archived: bool) -> Pick {
    let height = if list.is_empty() { 266.0 } else { list.len().min(5) as f32 * 104.0 - 8.0 };
    let r = panel(ui, 1040.0, height + 222.0);
    let count = if list.len() == 1 { "1 saved world".to_owned() } else { format!("{} saved worlds", list.len()) };
    heading(ui, gpu, r, if archived { "Archived worlds" } else { "Worlds" }, &count);
    let mut out = Pick::None;
    let mut area = Rect::new(r.x + 32.0, r.y + 112.0, r.w - 64.0, height);
    if list.len() > 5 {
        area.w -= 26.0;
    }
    if list.is_empty() {
        ui.bevel(area, ink::NIGHT, true);
        ui.icon(id::CRYSTAL_SPRIG, centered(area.mid() - vec2(0.0, 56.0), 100.0, 100.0), 1.0);
        ui.text_mid(gpu, Face::Bold, 28.0, area.mid() + vec2(0.0, 35.0), ink::PAPER, if archived { "Archive empty" } else { "No saved worlds" });
        ui.text_mid(gpu, Face::Body, 21.0, area.mid() + vec2(0.0, 76.0), ink::MUTED, if archived { "Worlds you archive can be restored here." } else { "Create a world to start exploring." });
    }
    scroll_worlds(ui, area, list.len() as f32 * 104.0 - 8.0, scroll);
    let clip = ui.push_clip(area);
    for (i, (name, about)) in list.iter().enumerate() {
        let b = Rect::new(area.x, area.y + i as f32 * 104.0 - *scroll, area.w, 96.0);
        if b.y + b.h <= area.y || b.y >= area.y + area.h {
            continue;
        }
        let sure = doomed == Some(i);
        let remove = Rect::new(b.x + b.w - 158.0, b.y + 21.0, 138.0, 54.0);
        let hot = ui.hover(b) && !ui.hover(remove) && !sure;
        ui.bevel(b, if hot { OAK } else { ink::NIGHT }, true);
        let icon = if about.starts_with("Shape") { id::LANTERN_WARM } else { it::COPPER_PICK };
        ui.icon(icon, centered(vec2(b.x + 48.0, b.mid().y), 64.0, 64.0), 1.0);
        let x = b.x + 96.0;
        let width = b.w - if sure || archived { 450.0 } else { 360.0 };
        let label = fit(ui, Face::Bold, 26.0, name, width);
        ui.text(gpu, Face::Bold, 26.0, vec2(x, b.y + 16.0), ink::WHITE, &label);
        if sure {
            ui.text(gpu, Face::Body, 20.0, vec2(x, b.y + 55.0), ink::AMBER, if archived { "Permanently delete this world?" } else { "Move to archive? You can restore it later." });
            // Confirm in a different place so a double-click on Remove is safe.
            let confirm = Rect { x: remove.x - 156.0, w: 144.0, ..remove };
            if stone(ui, confirm, if archived { Ink::rgb(0x964535) } else { OAK }) {
                out = Pick::Remove(i);
            }
            caption(ui, gpu, confirm.mid(), 21.0, if archived { "Delete" } else { "Archive" });
            if stone(ui, remove, ink::RAISED) {
                out = Pick::Worlds;
            }
            caption(ui, gpu, remove.mid(), 21.0, "Cancel");
        } else {
            let details = fit(ui, Face::Body, 19.0, about, width);
            ui.text(gpu, Face::Body, 19.0, vec2(x, b.y + 55.0), ink::MUTED, &details);
            if hot && (details != about.as_str() || label != name.as_str()) {
                ui.tip(vec![(name.clone(), ink::PAPER), (about.clone(), ink::MUTED)]);
            }
            if archived {
                let restore = Rect { x: remove.x - 156.0, w: 144.0, ..remove };
                if stone(ui, restore, OAK) { out = Pick::Restore(i); }
                caption(ui, gpu, restore.mid(), 21.0, "Restore");
            } else {
                arrow(ui, vec2(remove.x - 47.0, b.mid().y), if hot { ink::WHITE } else { ink::TIDE });
            }
            if stone(ui, remove, ink::RAISED) {
                out = Pick::Remove(i);
            } else if hot && click(ui, b) {
                out = if archived { Pick::Restore(i) } else { Pick::Open(i) };
            }
            caption(ui, gpu, remove.mid(), 21.0, if archived { "Delete" } else { "Archive" });
        }
    }
    ui.pop_clip(clip);
    if ui.button(gpu, Rect::new(r.x + 32.0, r.y + r.h - 88.0, 224.0, 60.0), "Back", true) {
        out = if archived { Pick::Archive } else { Pick::Back };
    }
    if archived {
        ui.text_right(gpu, Face::Body, 20.0, vec2(r.x + r.w - 36.0, r.y + r.h - 68.0), ink::NOTE, "Choose a world to restore it.");
        return out;
    }
    if ui.button(gpu, Rect::new(r.x + 281.0, r.y + r.h - 88.0, 266.0, 60.0), "View archive", true) { out = Pick::Archive; }
    if action(ui, gpu, Rect::new(r.x + r.w - 352.0, r.y + r.h - 88.0, 320.0, 60.0), "New world", true) {
        out = Pick::New;
    }
    out
}

/// Returns `true` when the player is finished.
pub fn settings(ui: &mut Ui, gpu: &Gpu, s: &mut Settings, name: &str) -> bool {
    let r = panel(ui, 1184.0, 800.0);
    heading(ui, gpu, r, "Settings", name);
    let mid = r.mid();
    let row = |col: usize, i: usize| centered(mid + vec2(if col == 0 { -282.0 } else { 282.0 }, -256.0 + i as f32 * 74.0), 544.0, 44.0);
    for (col, title) in ["Graphics", "Controls, sound and interface"].into_iter().enumerate() {
        ui.text(gpu, Face::Bold, 20.0, vec2(row(col, 0).x, mid.y - 306.0), ink::RUST, title);
    }
    let hints = [
        [
            "How far you can see across the landscape.",
            "Draw every block within this distance.",
            "Higher quality gives shadows finer edges.",
            "Lower the render scale to improve frame rate.",
            "Reduce shimmer on distant blocks.",
            "Add a glow around bright lights.",
            "Match the display refresh rate to prevent tearing.",
            "Fill the display. F11 also switches this mode.",
        ],
        [
            "Widen or narrow the view around you.",
            "How quickly the mouse turns the camera.",
            "Move the mouse up to look down.",
            "Let the camera sway as you walk.",
            "Adjust the overall sound level.",
            "Adjust the music separately.",
            "Resize menus and the in-game display.",
            "Show the frame rate during play.",
        ],
    ];
    for (col, texts) in hints.iter().enumerate() {
        for (i, hint) in texts.iter().enumerate() {
            let b = row(col, i);
            ui.text(gpu, Face::Body, 20.0, vec2(b.x + 8.0, b.y + b.h + 2.0), ink::NOTE, hint);
        }
    }

    let km = s.horizon / 1000.0;
    if let Some(v) = ui.slider(gpu, row(0, 0), "Horizon", &format!("{km:.1} km"), ((s.horizon / 512.0).log2() / 6.0) as f32) {
        s.horizon = 512.0 * 2f64.powf((v as f64 * 12.0).round() / 2.0);
    }
    if let Some(v) = ui.slider(gpu, row(0, 1), "Full detail", &format!("{:.0} blocks", s.detail * 32.0), ((s.detail - 4.0) / 16.0) as f32) {
        s.detail = (4.0 + v as f64 * 16.0).round();
    }
    if let Some(v) = ui.slider(gpu, row(0, 2), "Shadows", ["Off", "Soft", "Clear", "Fine"][s.shadows as usize], s.shadows as f32 / 3.0) {
        s.shadows = (v * 3.0).round() as u8;
    }
    if let Some(v) = ui.slider(gpu, row(0, 3), "Resolution", &format!("{:.0}%", s.scale * 100.0), s.scale - 0.5) {
        s.scale = ((0.5 + v) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(0, 4), "Smooth edges", s.smoothing) {
        s.smoothing = !s.smoothing;
    }
    if ui.toggle(gpu, row(0, 5), "Bloom", s.bloom) {
        s.bloom = !s.bloom;
    }
    if ui.toggle(gpu, row(0, 6), "Vertical sync", s.vsync) {
        s.vsync = !s.vsync;
    }
    if ui.toggle(gpu, row(0, 7), "Full screen", s.fullscreen) {
        s.fullscreen = !s.fullscreen;
    }
    if let Some(v) = ui.slider(gpu, row(1, 0), "Field of view", &format!("{:.0}", s.fov), (s.fov - 50.0) / 60.0) {
        s.fov = (50.0 + v * 60.0).round();
    }
    if let Some(v) = ui.slider(gpu, row(1, 1), "Look speed", &format!("{:.2}", s.sensitivity), (s.sensitivity - 0.1) / 2.9) {
        s.sensitivity = ((0.1 + v * 2.9) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(1, 2), "Invert vertical look", s.invert) {
        s.invert = !s.invert;
    }
    if ui.toggle(gpu, row(1, 3), "Walking sway", s.bob) {
        s.bob = !s.bob;
    }
    if let Some(v) = ui.slider(gpu, row(1, 4), "Volume", &format!("{:.0}%", s.volume * 100.0), s.volume) {
        s.volume = v;
    }
    if let Some(v) = ui.slider(gpu, row(1, 5), "Music", &format!("{:.0}%", s.music * 100.0), s.music) {
        s.music = v;
    }
    if let Some(v) = ui.slider(gpu, row(1, 6), "Interface size", &format!("{:.0}%", s.zoom * 100.0), (s.zoom - 0.7) / 0.8) {
        s.zoom = ((0.7 + v * 0.8) * 20.0).round() / 20.0;
    }
    if ui.toggle(gpu, row(1, 7), "Show FPS", s.show_fps) {
        s.show_fps = !s.show_fps;
    }
    let light = centered(mid + vec2(0.0, 348.0), 544.0, 52.0);
    if let Some(v) = ui.slider(gpu, light, "Brightness", &format!("{:.0}%", s.brightness * 100.0), (s.brightness.log2() + 1.0) * 0.5) {
        s.brightness = ((v * 2.0 - 1.0).exp2() * 20.0).round() / 20.0;
    }
    if ui.button(gpu, Rect::new(r.x + 38.0, r.y + 720.0, 230.0, 56.0), "Defaults", true) {
        *s = Settings { fullscreen: s.fullscreen, ..Settings::default() };
    }
    action(ui, gpu, Rect::new(r.x + r.w - 278.0, r.y + 720.0, 240.0, 56.0), "Done", true)
}

#[cfg(test)]
mod tests;
