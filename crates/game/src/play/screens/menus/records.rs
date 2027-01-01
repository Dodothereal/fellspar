//! The cabinet keeps playing while the listener looks through the sleeves.
//! Only Play and Stop touch playback. Every other index is a selection.

use super::*;
use crate::audio::records::DISCS;
use fellspar_core::sim::Sim;

mod art;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordAction {
    None,
    Select(usize),
    Toggle,
    Stop,
    Close,
}

const SIZE: Vec2 = vec2(1216.0, 770.0);
const PLAYER: f32 = 34.0;
const RACK: f32 = 616.0;
const WIDTH: f32 = 568.0;
const TITLE_Y: f32 = -24.5;
const CAPTION_Y: f32 = 1.5;
const WOOD: Ink = Ink::rgb(0x30262C);
const FELT: Ink = Ink::rgb(0x203D3D);
const JADE: Ink = Ink::rgb(0x8EF2D1);

// Keep the three shelves contiguous in DISCS order. The two travelling
// songs follow the keepers on the Adventures shelf.
const SHELVES: [(&str, usize); 3] = [("Landscapes", 0), ("Realms", 7), ("Adventures", 14)];

fn shelf(i: usize) -> usize {
    SHELVES.partition_point(|&(_, first)| first <= i) - 1
}

fn tracks(page: usize) -> std::ops::Range<usize> {
    let end = SHELVES.get(page + 1).map_or(DISCS.len(), |&(_, first)| first);
    SHELVES[page].1..end
}

fn tab(r: Rect, page: usize) -> Rect {
    Rect::new(r.x + RACK + 192.0 * page as f32, r.y + 106.0, 184.0, 52.0)
}

fn row(r: Rect, offset: usize, count: usize) -> Rect {
    let dy = 510.0 / count as f32;
    Rect::new(r.x + RACK + 4.0, r.y + 174.0 + offset as f32 * dy, WIDTH - 8.0, dy)
}

fn caption_size(b: Rect) -> f32 { if b.h < 60.0 { 19.0 } else { 20.0 } }

fn transport(r: Rect) -> [Rect; 4] {
    [(0.0, 66.0), (76.0, 218.0), (304.0, 180.0), (494.0, 66.0)]
        .map(|(x, w)| Rect::new(r.x + PLAYER + x, r.y + 624.0, w, 62.0))
}

fn close(r: Rect) -> Rect { Rect::new(r.x + r.w - 184.0, r.y + 23.0, 152.0, 52.0) }

fn on_air(r: Rect) -> Rect { Rect::new(r.x + PLAYER, r.y + 462.0, 560.0, 52.0) }

fn duration(seconds: u16) -> String { format!("{}:{:02}", seconds / 60, seconds % 60) }

fn detail(i: usize, available: bool) -> String {
    let d = &DISCS[i];
    if available {
        format!("{}     /     {}", d.caption, duration(d.seconds))
    } else {
        format!("Defeat {} to unlock. Press J after closing.", d.caption)
    }
}

fn lock(ui: &mut Ui, mid: Vec2, color: Ink) {
    for (x, y, w, h) in [(-6, -9, 3, 10), (3, -9, 3, 10), (-4, -11, 8, 3), (-9, -2, 18, 13)] {
        ui.rect(Rect::new(mid.x + x as f32, mid.y + y as f32, w as f32, h as f32), color);
    }
    ui.rect(centered(mid + vec2(0.0, 4.0), 4.0, 6.0), WOOD);
}

fn meter(ui: &mut Ui, mid: Vec2, clock: f32) {
    for i in 0..4 {
        let v = (clock * (7.5 + i as f32 * 0.6) + i as f32 * 1.8).sin();
        let h = 6.0 + ((v + 1.0) * 2.5).round() * 4.0;
        ui.rect(Rect::new(mid.x - 11.0 + 6.0 * i as f32, mid.y + 12.0 - h, 4.0, h), JADE);
    }
}

fn badge(ui: &mut Ui, mid: Vec2) {
    for (r, color) in [(23, ink::LINE), (20, WOOD), (16, Ink::rgb(0x665260)),
        (14, WOOD), (9, ink::BRASS), (5, Ink::rgb(0xE36A32)), (2, ink::LINE)]
    {
        let d = r as f32 * 2.0;
        for (w, h) in [(d, d * 0.46), (d * 0.8, d * 0.8), (d * 0.46, d)] {
            ui.rect(centered(mid, w, h), color);
        }
    }
    for (x, y) in [(-13.0, -9.0), (-9.0, -13.0), (13.0, 9.0), (9.0, 13.0)] {
        ui.rect(centered(mid + vec2(x, y), 4.0, 4.0), ink::MUTED);
    }
}

fn header(ui: &mut Ui, gpu: &Gpu, r: Rect, sim: &Sim) {
    badge(ui, vec2(r.x + 55.0, r.y + 48.0));
    ui.text(gpu, Face::Display, 38.0, vec2(r.x + 94.0, r.y + 28.0), ink::TYPE, "Gramophone");
    let collected = DISCS.iter().filter(|d| d.unlocked(sim)).count();
    let count = format!("{collected} / {} collected", DISCS.len());
    ui.text(gpu, Face::Bold, 22.0, vec2(r.x + 374.0, r.y + 37.0), ink::RUST, &count);
    ui.text_right(gpu, Face::Body, 21.0, vec2(close(r).x - 26.0, r.y + 37.0),
        ink::NOTE, "Keeps playing within 32 blocks.");
    rule(ui, r, r.y + 88.0);
}

fn browser(ui: &mut Ui, gpu: &Gpu, r: Rect, sim: &Sim, selected: usize,
    playing: Option<usize>, clock: f32) -> RecordAction {
    let mut result = RecordAction::None;
    let page = shelf(selected);
    for (j, &(label, first)) in SHELVES.iter().enumerate() {
        let b = tab(r, j);
        if stone(ui, b, if page == j { OAK } else { ink::RAISED }) && page != j {
            result = RecordAction::Select(first);
        }
        caption(ui, gpu, b.mid() - vec2(0.0, 2.0), 23.0, label);
        if page == j {
            ui.rect(Rect::new(b.x + 10.0, b.y + b.h - 7.0, b.w - 20.0, 4.0), ink::AMBER);
        }
    }

    ui.bevel(Rect::new(r.x + RACK, r.y + 170.0, WIDTH, 518.0), ink::NIGHT, true);
    let shelf = tracks(page);
    for (offset, i) in shelf.clone().enumerate() {
        let d = &DISCS[i];
        let b = row(r, offset, shelf.len());
        let y = b.mid().y;
        let focus = i == selected;
        let locked = !d.unlocked(sim);
        let live = Some(i) == playing;
        let hot = ui.hover(b) && !ui.captured;
        let mut fill = if focus { Ink::rgb(0x785025) } else if live { FELT }
            else if i % 2 == 0 { WOOD } else { Ink::rgb(0x3C3033) };
        if hot { fill = fill.mix(ink::PAPER, if ui.mouse.down { 0.06 } else { 0.14 }); }
        ui.rect(b, fill);
        ui.rect(Rect { h: 2.0, ..b }, if focus { ink::BRASS } else { ink::NIGHT });
        if focus {
            ui.rect(Rect { w: 6.0, ..b }, ink::AMBER);
            ui.rect(Rect::new(b.x, b.y + b.h - 2.0, b.w, 2.0), ink::BRASS);
        }
        if click(ui, b) { result = RecordAction::Select(i); }

        let side = if b.h >= 70.0 { 60.0 } else if b.h >= 62.0 { 52.0 } else { 40.0 };
        let cover = centered(vec2(b.x + 50.0, y), side, side);
        ui.rect(cover.inset(-2.0), ink::LINE);
        art::jacket(ui, vec2(cover.x, cover.y), side, i);
        let name = fit(ui, Face::Bold, 23.0, d.title, b.w - 212.0);
        ui.text(gpu, Face::Bold, 23.0, vec2(b.x + 96.0, y + TITLE_Y),
            if focus { ink::TIDE } else { ink::WHITE }, &name);
        let size = caption_size(b);
        let note = fit(ui, Face::Body, size, d.caption, b.w - 212.0);
        ui.text(gpu, Face::Body, size, vec2(b.x + 96.0, y + CAPTION_Y), ink::MUTED, &note);
        let state = vec2(b.x + b.w - 100.0, y);
        if live { meter(ui, state, clock); }
        else if locked { lock(ui, state, ink::BRASS); }
        ui.text_right(gpu, Face::Body, 21.0, vec2(b.x + b.w - 16.0, y - 10.5),
            if live { JADE } else { ink::PAPER }, &duration(d.seconds));
    }
    result
}

fn current(ui: &mut Ui, gpu: &Gpu, r: Rect, selected: usize,
    playing: Option<usize>, clock: f32) -> RecordAction {
    let b = on_air(r);
    let at = |x, y| vec2(b.x + x, b.y + y);
    let Some(i) = playing else {
        ui.rect(b, WOOD);
        ui.rect(centered(at(28.0, 26.0), 15.0, 15.0), ink::MUTED);
        ui.text(gpu, Face::Body, 22.0, at(55.0, 15.0), ink::PAPER, "No record playing");
        return RecordAction::None;
    };
    let jump = i != selected;
    let hot = jump && ui.hover(b);
    ui.rect(b, if hot { FELT.mix(ink::PAPER, 0.1) } else { FELT });
    meter(ui, at(28.0, 26.0), clock);
    ui.text(gpu, Face::Bold, 21.0, at(55.0, 15.0), JADE, "Playing");
    let title = fit(ui, Face::Body, 22.0, DISCS[i].title, 362.0);
    ui.text(gpu, Face::Body, 22.0, at(160.0, 15.0), ink::WHITE, &title);
    if jump {
        arrow(ui, at(535.0, 26.0), JADE);
        if hot { ui.tip(vec![("Show playing record".into(), ink::PAPER)]); }
        if click(ui, b) { return RecordAction::Select(i); }
    }
    RecordAction::None
}

fn buttons(ui: &mut Ui, gpu: &Gpu, r: Rect, selected: usize, available: bool,
    playing: Option<usize>) -> RecordAction {
    let [prev, play, stop, next] = transport(r);
    let mut result = RecordAction::None;
    for (b, delta) in [(prev, -1), (next, 1)] {
        if stone(ui, b, ink::RAISED) {
            let i = (selected as isize + delta).rem_euclid(DISCS.len() as isize);
            result = RecordAction::Select(i as usize);
        }
        let sign = delta as f32;
        for (j, h) in [26.0, 22.0, 16.0, 10.0, 4.0].into_iter().enumerate() {
            ui.rect(centered(b.mid() + vec2((j as f32 * 4.0 - 12.0) * sign, 0.0), 4.0, h), ink::PAPER);
        }
        ui.rect(centered(b.mid() + vec2(12.0 * sign, 0.0), 4.0, 26.0), ink::PAPER);
    }
    if !available {
        ui.bevel(play, ink::SLATE, true);
        lock(ui, play.mid() - vec2(58.0, 0.0), ink::BRASS);
        ui.text_mid(gpu, Face::Bold, 25.0, play.mid() + vec2(16.0, 0.0), ink::MUTED, "Locked");
    } else if playing == Some(selected) {
        ui.bevel(play, FELT, true);
        ui.text_mid(gpu, Face::Bold, 26.0, play.mid(), JADE, "Playing");
    } else {
        if stone(ui, play, OAK) { result = RecordAction::Toggle; }
        arrow(ui, play.mid() - vec2(50.0, 0.0), ink::TIDE);
        caption(ui, gpu, play.mid() + vec2(16.0, -1.0), 28.0, "Play");
    }
    let enabled = playing.is_some();
    if enabled {
        if stone(ui, stop, ink::RAISED) { result = RecordAction::Stop; }
    } else {
        ui.bevel(stop, ink::SLATE, true);
    }
    let tone = if enabled { ink::PAPER } else { ink::FAINT };
    ui.rect(centered(stop.mid() - vec2(46.0, 0.0), 18.0, 18.0), tone);
    ui.text_mid(gpu, Face::Bold, 26.0, stop.mid() + vec2(16.0, -1.0), tone, "Stop");
    result
}

fn shortcuts(ui: &mut Ui, gpu: &Gpu, r: Rect) {
    rule(ui, r, r.y + 704.0);
    for (x, w, key, label) in [
        (34.0, 132.0, "Up / Down", "Browse or scroll"),
        (430.0, 90.0, "Enter", "Play / stop"),
        (758.0, 94.0, "Space", "Stop"),
        (1018.0, 66.0, "Esc", "Close"),
    ] {
        let b = Rect::new(r.x + x, r.y + 719.0, w, 31.0);
        ui.bevel(b, ink::NIGHT, true);
        ui.text_mid(gpu, Face::Bold, 20.0, b.mid(), ink::TIDE, key);
        ui.text(gpu, Face::Body, 21.0, vec2(b.x + w + 14.0, b.y + 5.0), ink::TYPE, label);
    }
}

pub fn records(ui: &mut Ui, gpu: &Gpu, sim: &Sim, selected: usize, playing: Option<usize>, clock: f32) -> RecordAction {
    let selected = selected.min(DISCS.len() - 1);
    let playing = playing.filter(|&i| i < DISCS.len());
    let d = &DISCS[selected];
    let available = d.unlocked(sim);
    let r = panel(ui, SIZE.x, SIZE.y);
    header(ui, gpu, r, sim);
    let mut result = browser(ui, gpu, r, sim, selected, playing, clock);

    let x = r.x + PLAYER;
    ui.bevel(Rect::new(x - 4.0, r.y + 106.0, WIDTH, 412.0), ink::NIGHT, true);
    art::player(ui, vec2(x, r.y + 110.0), selected, playing, clock);
    let show = current(ui, gpu, r, selected, playing, clock);
    if show != RecordAction::None { result = show; }

    let title = fit(ui, Face::Display, 35.0, d.title, 560.0);
    ui.text(gpu, Face::Display, 35.0, vec2(x, r.y + 532.0), ink::TYPE, &title);
    let note = detail(selected, available);
    ui.text(gpu, Face::Body, 22.0, vec2(x, r.y + 578.0),
        if available { ink::NOTE } else { ink::RUST }, &note);
    let pressed = buttons(ui, gpu, r, selected, available, playing);
    if pressed != RecordAction::None { result = pressed; }
    shortcuts(ui, gpu, r);
    if ui.button(gpu, close(r), "Close", true) { return RecordAction::Close; }
    result
}
