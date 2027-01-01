//! Journal panoramas. Work in a small opaque pixel grid, then batch the
//! visible colour runs once, even when the player flips pages repeatedly.

mod ascent;
mod loom;
mod songwell;

use crate::render::ui::{Ink, Rect, Ui};
use fellspar_core::worldgen::ruins::Ruin;
use std::sync::LazyLock;

const W: usize = 190;
const H: usize = 47;

struct Tile {
    x: u8,
    y: u8,
    w: u8,
    h: u8,
    ink: Ink,
}

static SONG: LazyLock<Vec<Tile>> = LazyLock::new(|| tiles(songwell::landscape));
static LOOM: LazyLock<Vec<Tile>> = LazyLock::new(|| tiles(loom::landscape));
static CLIMB: LazyLock<Vec<Tile>> = LazyLock::new(|| tiles(ascent::landscape));

pub(super) fn paint(ui: &mut Ui, r: Rect, kind: Ruin) {
    let art = match kind {
        Ruin::Songwell => &SONG,
        Ruin::StarLoom => &LOOM,
        Ruin::LanternAscent => &CLIMB,
        _ => return,
    };
    // At fractional zoom, two spans ending on the same half-pixel can
    // round differently if their widths are added to different origins.
    // Snap the shared grid once, including the edges of the whole frame.
    let xs = edges::<{ W + 1 }>(r.x, r.w, ui.scale);
    let ys = edges::<{ H + 1 }>(r.y, r.h, ui.scale);
    for t in art.iter() {
        let x = xs[t.x as usize];
        let y = ys[t.y as usize];
        let w = xs[(t.x + t.w) as usize] - x;
        let h = ys[(t.y + t.h) as usize] - y;
        ui.rect(Rect::new(x, y, w, h), t.ink);
    }
}

fn edges<const N: usize>(start: f32, length: f32, scale: f32) -> [f32; N] {
    std::array::from_fn(|i| {
        let t = i as f32 / (N - 1) as f32;
        (start * scale + length * scale * t).round() / scale
    })
}

fn tiles(draw: fn(&mut Canvas)) -> Vec<Tile> {
    let mut c = Canvas([[0; W]; H]);
    draw(&mut c);
    let mut out: Vec<Tile> = Vec::new();
    // Extend matching spans from the previous scanline. This matters for
    // the organ pipes and loom, where many spans are a single pixel wide.
    let mut last = [usize::MAX; W];
    for (y, row) in c.0.iter().enumerate() {
        let mut x = 0;
        while x < W {
            let ink = Ink::rgb(row[x]);
            let mut end = x + 1;
            while end < W && row[end] == row[x] {
                end += 1;
            }
            let w = (end - x) as u8;
            if let Some(t) = out.get_mut(last[x])
                && t.y + t.h == y as u8
                && t.w == w
                && t.ink == ink
            {
                t.h += 1;
            } else {
                last[x] = out.len();
                out.push(Tile {
                    x: x as u8,
                    y: y as u8,
                    w,
                    h: 1,
                    ink,
                });
            }
            x = end;
        }
    }
    out
}

struct Canvas([[u32; W]; H]);

impl Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        let x0 = x.clamp(0, W as i32) as usize;
        let x1 = (x + w).clamp(0, W as i32) as usize;
        for row in y.max(0)..(y + h).min(H as i32) {
            self.0[row as usize][x0..x1].fill(rgb);
        }
    }

    fn dot(&mut self, x: i32, y: i32, rgb: u32) {
        self.rect(x, y, 1, 1, rgb);
    }

    fn bar(&mut self, x: i32, y: i32, w: i32, rgb: u32) {
        self.rect(x, y, w, 1, rgb);
    }

    fn bands(&mut self, stops: &[(i32, u32)]) {
        for &(y, rgb) in stops {
            self.rect(0, y, W as i32, H as i32 - y, rgb);
        }
    }

    // Silhouettes with hand-placed peaks, saddles and shelves.
    fn ridge(&mut self, rgb: u32, points: &[(i32, i32)]) {
        for pair in points.windows(2) {
            let (x, y) = pair[0];
            let (u, v) = pair[1];
            for i in x..u {
                let top = y + (v - y) * (i - x) / (u - x);
                self.rect(i, top, 1, H as i32 - top, rgb);
            }
        }
    }

    fn sprite(&mut self, x: i32, y: i32, palette: &[u32], rows: &[&str]) {
        for (j, row) in rows.iter().enumerate() {
            for (i, b) in row.bytes().enumerate() {
                if b != b'.' {
                    self.dot(x + i as i32, y + j as i32, palette[(b - b'0') as usize]);
                }
            }
        }
    }

    fn glint(&mut self, x: i32, y: i32, rim: u32, core: u32) {
        self.bar(x - 1, y, 3, rim);
        self.rect(x, y - 1, 1, 3, rim);
        self.dot(x, y, core);
    }

    fn fir(&mut self, x: i32, foot: i32, h: i32, rgb: u32) {
        self.rect(x, foot - h, 1, h, rgb);
        for i in 2..h - 1 {
            let w = (i + 1) / 4 - i32::from(i % 4 == 1);
            self.bar(x - w, foot - h + i, 2 * w + 1, rgb);
        }
    }

    fn disc(&mut self, x: i32, y: i32, radius: i32, rgb: u32) {
        for j in -radius..=radius {
            let w = (radius * radius + radius / 2 - j * j).isqrt();
            self.bar(x - w, y + j, 2 * w + 1, rgb);
        }
    }
}
