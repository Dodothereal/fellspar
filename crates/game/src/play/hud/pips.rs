//! Original 14 by 13 pixel silhouettes. The dark well remains visible as
//! each pip empties, and the clipped edge always faces the centre of the belt.

use super::{IVORY, LINE};
use crate::render::{gpu::Gpu, ui::{Ink, Rect, StampKey, Ui}};
use fellspar_core::block::id;
use fellspar_core::player::{MAX_BREATH, MAX_HEALTH, MAX_HUNGER, Player};
use glam::{Vec2, vec2};

type Pattern = [&'static [u8; 14]; 13];
type Palette = [Ink; 6];

const HEART: Pattern = [
    b"..####..####..",
    b".#3443##3333#.",
    b"#355443332223#",
    b"#354333333222#",
    b"#343333333322#",
    b"#333333333221#",
    b".#3333333221#.",
    b"..#33333221#..",
    b"...#333221#...",
    b"....#3221#....",
    b".....#21#.....",
    b"......##......",
    b"..............",
];

const ROAST: Pattern = [
    b".......####...",
    b".....##4433##.",
    b"....#46643332#",
    b"...#463323332#",
    b"...#433223332#",
    b"...#332333321#",
    b"...#233333221#",
    b"...#12332211#.",
    b".##6511111##..",
    b"#66655####....",
    b"#6655#........",
    b".##65#........",
    b"...##.........",
];

// A bite out of the glazed end exposes a scalloped edge. Keep the bone
// and the silhouette of the missing portion so half a ration reads at 1x.
const BITTEN: Pattern = [
    b".......####...",
    b".....##xx43##.",
    b"....#xxx44332#",
    b"...#xxxxx4332#",
    b"...#xxxx43332#",
    b"...#xx4433321#",
    b"...#xxx433221#",
    b"...#xxx43211#.",
    b".##65xx111##..",
    b"#66655####....",
    b"#6655#........",
    b".##65#........",
    b"...##.........",
];

const COAT: Pattern = [
    b"..###....###..",
    b".#654#..#456#.",
    b"#65444##44443#",
    b"#544345543343#",
    b"#333443344332#",
    b".##34333342##.",
    b"..#34333342#..",
    b"..#34333342#..",
    b"..#33333332#..",
    b"..#22244221#..",
    b"..#54444432#..",
    b"..##########..",
    b"..............",
];

const BUBBLE: Pattern = [
    b".....####.....",
    b"...##4333##...",
    b"..#45522223#..",
    b".#4521111123#.",
    b".#5211111112#.",
    b"#421111111123#",
    b"#321111111123#",
    b"#321111111123#",
    b".#2111111124#.",
    b".#3211111254#.",
    b"..#32222554#..",
    b"...##3344##...",
    b".....####.....",
];

const BLOOD: Palette = [
    Ink::rgb(0x941A23), Ink::rgb(0xD62529), Ink::rgb(0xFC433B),
    Ink::rgb(0xFF7662), IVORY, IVORY,
];
const GLAZE: Palette = [
    Ink::rgb(0x752615), Ink::rgb(0xB7441B), Ink::rgb(0xEF7826),
    Ink::rgb(0xFFC162), Ink::rgb(0xC19B66), IVORY,
];
const STEEL: Palette = [
    Ink::rgb(0x58544C), Ink::rgb(0x827E74), Ink::rgb(0xB9B7AD),
    Ink::rgb(0xE2DFD3), IVORY, Ink::rgb(0xFFFFFF),
];
const EMPTY: Palette = [
    Ink::rgb(0x574B42), Ink::rgb(0x493E36), Ink::rgb(0x362D27),
    Ink::rgb(0x302621), Ink::rgb(0x645649), Ink::rgb(0x493E36),
];

fn runs(at: Vec2, u: f32, rows: &Pattern, shades: &Palette, end: usize, emit: &mut dyn FnMut(Rect, Ink)) {
    for (y, row) in rows.iter().enumerate() {
        let color = |x: usize| match row[x] {
            b'.' => Ink(0),
            b'#' => LINE,
            b'x' => EMPTY[2],
            n => (if x < end { shades } else { &EMPTY })[(n - b'1') as usize],
        };
        // One rectangle per run, including runs across the empty half.
        let mut x = 0;
        while x < row.len() {
            let start = x;
            let c = color(x);
            x += 1;
            while x < row.len() && color(x) == c {
                x += 1;
            }
            if c != Ink(0) {
                let r = Rect::new(at.x + start as f32 * u, at.y + y as f32 * u, (x - start) as f32 * u, u);
                emit(r, c);
            }
        }
    }
}

fn halves(value: f32, max: f32) -> f32 {
    (value.clamp(0.0, max) * (20.0 / max)).ceil() * 0.5
}

#[allow(clippy::too_many_arguments)]
fn pip(ui: &mut Ui, gpu: &Gpu, slot: usize, at: Vec2, u: f32, shape: usize, shades: &Palette, fill: f32) {
    let rows = [&HEART, &ROAST, &BITTEN, &COAT, &BUBBLE][shape];
    let end = (fill.clamp(0.0, 1.0) * 14.0).round() as usize;
    let key = StampKey { at, unit: u, variant: (shape * 16 + end) as u16, palette: *shades };
    ui.pixel_stamp(gpu, slot, key, |emit| runs(at, u, rows, shades, end, emit));
}

pub(super) fn draw(ui: &mut Ui, gpu: &Gpu, p: &Player, tray: Rect, u: f32, time: f32) -> f32 {
    let hearts = halves(p.health, MAX_HEALTH);
    let meals = halves(p.hunger, MAX_HUNGER);
    let guard = p.guard() * 10.0;
    let air = p.eyes_in == Some(id::WATER) || p.breath < MAX_BREATH - 0.1;
    let breath = p.breath * (10.0 / MAX_BREATH);
    let bubbles = [LINE.a(0.20), IVORY.a(0.48), Ink::rgb(0xEAE4D9), IVORY, Ink::rgb(0xFFFFFF), IVORY];
    let spent = [Ink(0), Ink(0), LINE.a(0.36), IVORY.a(0.12), IVORY.a(0.24), Ink(0)];
    let y = tray.y - 19.0 * u;
    let above = y - 15.0 * u;

    // A hit kicks the hearts up a pixel and flashes them ivory. The slower
    // pulse only affects living hearts and never obscures the half pip.
    let hit = ((p.hurt - 0.30) / 0.30).clamp(0.0, 1.0);
    let pulse = if p.health <= MAX_HEALTH * 0.25 { (time * 7.5).sin().max(0.0) } else { 0.0 };
    let red = BLOOD.map(|c| c.mix(IVORY, (hit * 0.86).max(pulse * 0.30)));
    for i in 0..10 {
        let step = i as f32;
        let left = tray.x + step * 15.0 * u;
        let right = tray.x + tray.w - (14.0 + step * 15.0) * u;
        let jump = if hit > 0.55 || (pulse > 0.60 && step < hearts) { u } else { 0.0 };
        pip(ui, gpu, i * 4, vec2(left, y - jump), u, 0, &red, hearts - step);
        let shake = if p.hunger <= MAX_HUNGER * 0.25 && (time * 6.0 - step * 0.8).sin() > 0.78 { u } else { 0.0 };
        let portion = meals - step;
        let roast = if portion == 0.5 { 2 } else { 1 };
        pip(ui, gpu, i * 4 + 1, vec2(right, y - shake), u, roast, &GLAZE, portion.ceil());
        if guard > 0.0 {
            pip(ui, gpu, i * 4 + 2, vec2(left, above), u, 3, &STEEL, guard - step);
        }
        if air {
            let remaining = breath - step;
            let pop = if remaining > 0.0 && remaining < 0.25 { u } else { 0.0 };
            let glass = if remaining > 0.0 { &bubbles } else { &spent };
            pip(ui, gpu, i * 4 + 3, vec2(right, above - pop), u, 4, glass, 1.0);
        }
    }
    if guard > 0.0 || air { above } else { y }
}

#[test]
fn each_visible_point_is_half_a_pip() {
    for max in [MAX_HEALTH, MAX_HUNGER] {
        assert_eq!(halves(0.0, max), 0.0);
        assert_eq!(halves(0.01, max), 0.5);
        assert_eq!(halves(max - 0.01, max), 10.0);
        for n in 1..=20 {
            assert_eq!(halves(n as f32 * max / 20.0, max), n as f32 * 0.5);
        }
    }
}
