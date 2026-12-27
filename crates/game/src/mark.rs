//! Shared amber crystal and carved lettering for the title, app icon and manual.

mod icon;
pub use icon::icon;

use crate::render::ui::{Ink, Rect, Ui, ink};
use glam::{Vec2, vec2};

// Nine blocks across. The two outside stems extend one block below the baseline.
#[rustfmt::skip]
const LETTERS: [&[u8; 79]; 14] = [
    b"######### ######### ###...... ###...... .######## ########. ..#####.. ########.",
    b"######### ######### ###...... ###...... ######### ######### .#######. #########",
    b"######### ######### ###...... ###...... ######### ######### ######### #########",
    b"###...... ###...... ###...... ###...... ###...... ###...### ###...### ###...###",
    b"###...... ###...... ###...... ###...... ###...... ###...### ###...### ###...###",
    b"#######.. #######.. ###...... ###...... ########. ###...### ###...### ###...###",
    b"#######.. #######.. ###...... ###...... ######### ######### ######### #########",
    b"#######.. #######.. ###...... ###...... .######## ######### ######### ########.",
    b"###...... ###...... ###...... ###...... ......### ########. ######### #######..",
    b"###...... ###...... ###...... ###...... ......### ###...... ###...### ###.####.",
    b"###...... ######### ######### ######### ######### ###...... ###...### ###..####",
    b"###...... ######### ######### ######### ######### ###...... ###...### ###...###",
    b"###...... ######### ######### ######### ########. ###...... ###...### ###...###",
    b"##....... ......... ......... ......... ......... ......... ......... .......##",
];
const EDGE: Ink = Ink::rgb(0x1D160E);

// A long, split facet. The alternating bands have their own palette so the shard
// stays bright against both the dawn sky and snow in the title panorama.
const SHARD: &[&str] = &[
    "         ##         ",
    "        ####        ",
    "       ##WW##       ",
    "       #WWWC#       ",
    "      ##WWWC##      ",
    "     ##WWWWCC##     ",
    "     #WWWCWCCB#     ",
    "    ##WWCCWCCB##    ",
    "   ##WWCCCWCCBB##   ",
    "   #WWCCCWWCCBBB#   ",
    "  ##WWCCWCCWBCBB##  ",
    " ##WWCCWCCCCWBBBB## ",
    " #WWCCWCCCCCBWBBBI# ",
    "##WWWCCWCCCCBBWBBI##",
    "#WWWCWCCWCCCBBBWBBI#",
    "#WWCWCCCWCCCBBBBWBI#",
    "#WCWCCCCWCCCBBBBBWI#",
    "#WCCCCCCWCCCBBBBBBI#",
    "#WCCCCCWCCCCBBBBBBI#",
    "#WCCCCWCCCCBBBBBBII#",
    "#WCCCWCCCCBBBBBBIII#",
    "#WCCWCCCCBBBBBBIIII#",
    "#WCCCCCCBBBBBBIIIIB#",
    "#WCCCCCBBBBBBIIIIBB#",
    "#CCCCCBBBBBBIIIIBBI#",
    "#BCCCBBBBBBIIIIBBII#",
    "##BBBCCBBBIIIIBBII##",
    " #IBBBBCCWIIIBBIII# ",
    " ##IIBBBBWBBBBBII## ",
    "  ##IIBBBWBBBBII##  ",
    "   #IIBBBWBBBBII#   ",
    "   ##IIBBWBBBII##   ",
    "    ##IIBWBBII##    ",
    "     #IIBWBBII#     ",
    "     ##IBWBBI##     ",
    "      ##IBBI##      ",
    "       #IBBI#       ",
    "       ##II##       ",
    "        ####        ",
    "         ##         ",
];

fn facet(key: u8) -> Option<Ink> {
    Some(match key {
        b'#' => EDGE,
        b'W' => Ink::rgb(0xFFFACA),
        b'C' => Ink::rgb(0xFFD95E),
        b'B' => Ink::rgb(0xF29A29),
        b'I' => Ink::rgb(0xB5541D),
        _ => return None,
    })
}

pub fn crystal(ui: &mut Ui, mid: Vec2, px: f32) {
    gem(&mut |r, c| ui.rect(r, c), mid, px);
}

fn gem(rect: &mut impl FnMut(Rect, Ink), mid: Vec2, px: f32) {
    for (row, line) in SHARD.iter().enumerate() {
        let mut x = 0;
        for run in line.as_bytes().chunk_by(|a, b| a == b) {
            let at = mid + vec2(x as f32 - 10.0, row as f32 - 20.0) * px;
            x += run.len();
            let Some(color) = facet(run[0]) else { continue };
            rect(Rect::new(at.x, at.y, run.len() as f32 * px, px), color);
        }
    }
}

fn letter(rect: &mut impl FnMut(Rect, Ink), origin: Vec2, unit: f32, index: usize) {
    let block =
        |x, y, w, h| Rect::new(origin.x + x * unit, origin.y + y * unit, w * unit, h * unit);
    let stone = |x: i32, y: i32| {
        (0..9).contains(&x)
            && LETTERS
                .get(y as usize)
                .is_some_and(|row| row[index * 10 + x as usize] == b'#')
    };

    // Silhouette first, then the rock visible under each overhang, then the cut face.
    for y in 0..14 {
        for x in 0..9 {
            if stone(x, y) && !stone(x - 1, y) {
                let w = (x..9).take_while(|&i| stone(i, y)).count() as f32;
                rect(block(x as f32 - 0.6, y as f32 - 0.6, w + 1.2, 4.3), EDGE);
            }
        }
    }
    for y in 0..14 {
        for x in 0..9 {
            if !stone(x, y) {
                continue;
            }
            let noise = (x * 53 + y * 37 + x * y * 11 + index as i32 * 29) % 31;
            let (i, j) = (x as f32, y as f32);
            let (left, right) = (!stone(x - 1, y), !stone(x + 1, y));
            let (top, bottom) = (!stone(x, y - 1), !stone(x, y + 1));
            if bottom {
                let side = if left {
                    0xA28868
                } else if right {
                    0x503B29
                } else if noise < 12 {
                    0x69513B
                } else {
                    0x856C4D
                };
                rect(block(i, j + 1.0, 1.0, 1.9), Ink::rgb(side));
                rect(block(i, j + 2.5, 1.0, 0.4), Ink::rgb(0x38291F));
            }
            let color = if y < 5 {
                0xFFF3D7
            } else if y < 9 {
                0xE9E1CE
            } else {
                0xCFC3AC
            };
            let tint = Ink::rgb(color).mix(Ink::rgb(0x7F6547), if noise < 5 { 0.18 } else { 0.0 });
            rect(block(i, j, 1.0, 1.0), tint);
            if noise == 5 || noise == 12 {
                rect(block(i + 0.2, j + 0.2, 0.5, 0.5), tint.mix(EDGE, 0.13));
            }
            if left {
                rect(block(i, j, 0.32, 1.0), Ink::rgb(0xFFFDF1));
            }
            if right {
                rect(block(i + 0.64, j, 0.36, 1.0), Ink::rgb(0xA3947E));
            }
            if top {
                rect(block(i, j, 1.0, 0.4), ink::WHITE);
            }
            if bottom {
                rect(block(i, j + 0.58, 1.0, 0.42), Ink::rgb(0x978466));
            }
        }
    }
}

pub fn wordmark(ui: &mut Ui, time: f32) {
    let u = (ui.size.x / 129.0).min(ui.size.y / 88.0);
    let mid = vec2(ui.size.x * 0.5, ui.size.y * 0.247);
    draw(&mut |r, c| ui.rect(r, c), mid, u, time);
}

fn draw(rect: &mut impl FnMut(Rect, Ink), mid: Vec2, u: f32, time: f32) {
    for n in 0..8 {
        let x = if n < 4 { -45.0 } else { 6.0 } + (n % 4) as f32 * 10.0;
        letter(rect, mid + vec2(x, -7.0) * u, u, n);
    }
    gem(rect, mid, u * 0.5);

    // A pinprick of light crosses the crystal and catches the two outer edges.
    for (i, (x, y)) in [
        (0.8, -8.0),
        (-3.8, -1.2),
        (3.4, 3.0),
        (42.5, -7.0),
        (-43.0, -7.0),
    ]
    .into_iter()
    .enumerate()
    {
        let k = ((time * 0.32 - i as f32 * 0.2).rem_euclid(1.0) * 2.0 - 1.0).abs();
        if k < 0.78 {
            continue;
        }
        let p = mid + vec2(x, y) * u;
        let s = ((k - 0.78) * 14.0).ceil() * u * 0.14;
        for (w, h) in [(s, s * 3.5), (s * 2.5, s), (s * 1.5, s * 1.5)] {
            rect(Rect::new(p.x - w, p.y - h, w * 2.0, h * 2.0), ink::WHITE);
        }
    }
}

/// Reuse the game's geometry for transparent artwork at any resolution.
pub fn lettering(width: usize) -> (usize, Vec<u8>) {
    let unit = width as f32 / 96.0;
    let height = width.div_ceil(4);
    let mid = vec2(width as f32, height as f32) * 0.5;
    let mut image = vec![0; width * height * 4];
    draw(
        &mut |r, c| {
            let span = |pos: f32, extent: f32, limit: usize| {
                let from = (pos.round() as usize).min(limit);
                let to = ((pos + extent).round() as usize).clamp(from, limit);
                from..to
            };
            let xs = span(r.x, r.w, width);
            for y in span(r.y, r.h, height) {
                for x in xs.clone() {
                    let i = (y * width + x) * 4;
                    image[i..i + 4].copy_from_slice(&c.0.to_le_bytes());
                }
            }
        },
        mid,
        unit,
        0.0,
    );
    (height, image)
}
