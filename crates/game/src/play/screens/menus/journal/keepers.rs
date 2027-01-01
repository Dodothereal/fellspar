//! Full-bleed portraits of the keepers in their courts. Each palette
//! runs from the background washes to the finest foreground highlights.
use crate::render::ui::{Ink, Rect, Ui};
use fellspar_core::creature::Kind;
use std::sync::OnceLock;

mod briar;
mod chime;
mod heartroot;
mod ironworks;
mod meridian;
mod mirror;
mod roost;
mod starfall;

const W: usize = 190;
const H: usize = 47;
const KEYS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+*";

struct Painting {
    palette: &'static [u32],
    rows: &'static [&'static [u8; W]; H],
    strokes: OnceLock<Vec<Stroke>>,
}

#[derive(Clone, Copy)]
struct Stroke {
    x: u8,
    y: u8,
    right: u8,
    bottom: u8,
    color: u8,
}

impl Painting {
    const fn new(palette: &'static [u32], rows: &'static [&'static [u8; W]; H]) -> Self {
        Self { palette, rows, strokes: OnceLock::new() }
    }

    fn strokes(&self) -> &[Stroke] {
        self.strokes.get_or_init(|| {
            let mut ranks = [u8::MAX; 256];
            for (i, &key) in KEYS[..self.palette.len()].iter().enumerate() {
                ranks[key as usize] = i as u8;
            }
            let image = self.rows.map(|row| row.map(|key| ranks[key as usize]));
            let mut covered = [[false; W]; H];
            let mut strokes = Vec::new();
            for y in 0..H {
                for x in 0..W {
                    if covered[y][x] { continue; }
                    // Let a broad stroke pass under details painted later.
                    // Score candidate rectangles by newly covered pixels,
                    // allowing up to seven pixels of overdraw per saved quad.
                    let color = image[y][x];
                    let mut right = x + 1;
                    let mut bottom = y + 1;
                    let mut limit = W;
                    let mut best = 0;
                    let mut columns = [0usize; W];
                    for b in y..H {
                        let mut count = 0;
                        for a in x..limit {
                            if image[b][a] < color {
                                limit = a;
                                break;
                            }
                            if image[b][a] == color && !covered[b][a] {
                                columns[a] += 1;
                            }
                            count += columns[a];
                            let area = (b + 1 - y) * (a + 1 - x);
                            let score = (8 * count).saturating_sub(area);
                            if score > best {
                                best = score;
                                right = a + 1;
                                bottom = b + 1;
                            }
                        }
                        if limit == x { break; }
                    }
                    for b in y..bottom {
                        for a in x..right {
                            covered[b][a] |= image[b][a] == color;
                        }
                    }
                    strokes.push(Stroke { x: x as u8, y: y as u8, right: right as u8, bottom: bottom as u8, color });
                }
            }
            strokes.sort_unstable_by_key(|s| s.color);
            strokes
        })
    }
}

pub(super) fn paint(ui: &mut Ui, r: Rect, kind: Kind) {
    let art = match kind {
        Kind::Thornback => &briar::ART,
        Kind::Glasswing => &mirror::ART,
        Kind::Bellkeeper => &chime::ART,
        Kind::Elderbloom => &heartroot::ART,
        Kind::Sunspindle => &meridian::ART,
        Kind::Stormcrown => &roost::ART,
        Kind::Moonwake => &starfall::ART,
        Kind::Kilnheart => &ironworks::ART,
        _ => return,
    };
    // Ui::rect snaps shared edges to the physical pixel grid.
    let pixel_w = r.w / W as f32;
    let pixel_h = r.h / H as f32;
    let x = |v: u8| r.x + v as f32 * pixel_w;
    let y = |v: u8| r.y + v as f32 * pixel_h;
    for s in art.strokes() {
        let rect = Rect::new(x(s.x), y(s.y), x(s.right) - x(s.x), y(s.bottom) - y(s.y));
        ui.rect(rect, Ink::rgb(art.palette[s.color as usize]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plate_reproduces_its_source_pixels_within_budget() {
        for art in [
            &briar::ART,
            &mirror::ART,
            &chime::ART,
            &heartroot::ART,
            &meridian::ART,
            &roost::ART,
            &starfall::ART,
            &ironworks::ART,
        ] {
            let strokes = art.strokes();
            assert!(strokes.len() <= 2_000, "{} quads", strokes.len());
            let mut canvas = [[0u8; W]; H];
            for s in strokes {
                assert!((s.color as usize) < art.palette.len());
                for row in &mut canvas[s.y as usize..s.bottom as usize] {
                    row[s.x as usize..s.right as usize].fill(KEYS[s.color as usize]);
                }
            }
            for (row, source) in canvas.iter().zip(art.rows) {
                assert_eq!(row, *source);
            }
        }
    }
}
