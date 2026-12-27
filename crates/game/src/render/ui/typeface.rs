//! Fellspar's lettering. Each cut is seven rows tall from cap to baseline,
//! with room for two rows below. The face is proportional except for digits.

use super::Face;
use fontdue::Metrics;

#[derive(Clone, Copy)]
struct Cut {
    rows: [u8; 9],
    columns: usize,
}

const fn cut(pattern: &str) -> Cut {
    let b = pattern.as_bytes();
    let mut rows = [0; 9];
    let (mut x, mut y, mut n) = (0, 0, 0);
    let mut columns = 0;
    while n < b.len() {
        if b[n] == b'/' {
            if y == 0 {
                columns = x;
            }
            assert!(x == columns);
            y += 1;
            x = 0;
        } else {
            assert!(b[n] == b'.' || b[n] == b'#');
            rows[y] |= ((b[n] == b'#') as u8) << x;
            x += 1;
        }
        n += 1;
    }
    assert!(x > 0 && x <= 8 && (y == 0 || x == columns));
    Cut { rows, columns: x }
}

// Each slash starts a new row. The three compact faces share the same skeleton.
#[rustfmt::skip]
const LETTERS: [Cut; 95] = [
    cut("..."),                                                                   // space
    cut("#/#/#/#/#/./#"),                                                         // !
    cut("#.#/#.#/#.#"),                                                           // "
    cut(".#.#./.#.#./#####/.#.#./#####/.#.#./.#.#."),                             // #
    cut("..#../.####/#.#../.###./..#.#/####./..#.."),                             // $
    cut("##..#/##..#/...#./..#../.#.../#..##/#..##"),                             // %
    cut(".##../#..#./#..#./.##../#.#.#/#..#./.##.#"),                             // &
    cut("#/#/#"),                                                                 // '
    cut("..#/.#./#../#../#../.#./..#"),                                           // (
    cut("#../.#./..#/..#/..#/.#./#.."),                                           // )
    cut("...../..#../#.#.#/.###./.#.#./#...#"),                                   // *
    cut("...../..#../..#../#####/..#../..#.."),                                   // +
    cut("../../../../../../.#/.#/#."),                                            // ,
    cut("..../..../..../..../####"),                                              // -
    cut("././././././#"),                                                         // .
    cut("....#/....#/...#./..#../.#.../#..../#...."),                             // /
    cut(".###./#...#/#...#/#.#.#/#...#/#...#/.###."),                             // 0
    cut("..#../.##../..#../..#../..#../..#../.###."),                             // 1
    cut(".###./#...#/....#/...#./..#../.#.../#####"),                             // 2
    cut("####./....#/....#/.###./....#/....#/####."),                             // 3
    cut("...#./..##./.#.#./#..#./#####/...#./...#."),                             // 4
    cut("#####/#..../#..../####./....#/....#/####."),                             // 5
    cut(".###./#..../#..../####./#...#/#...#/.###."),                             // 6
    cut("#####/....#/...#./..#../..#../.#.../.#..."),                             // 7
    cut(".###./#...#/#...#/.###./#...#/#...#/.###."),                             // 8
    cut(".###./#...#/#...#/.####/....#/....#/.###."),                             // 9
    cut("././#/./././#"),                                                         // :
    cut("../../.#/../../.#/.#/#."),                                               // ;
    cut("..../...#/..#./.#../#.../.#../..#./...#"),                               // <
    cut("...../...../#####/...../#####"),                                         // =
    cut("..../#.../.#../..#./...#/..#./.#../#..."),                               // >
    cut(".###./#...#/....#/...#./..#../...../..#.."),                             // ?
    cut("..####./.#....#/#..##.#/#.#.#.#/#.#.#.#/#..###./.#...../..####."),       // @
    cut(".###./#...#/#...#/#...#/#####/#...#/#...#"),                             // A
    cut("####./#...#/#...#/####./#...#/#...#/####."),                             // B
    cut(".####/#..../#..../#..../#..../#..../.####"),                             // C
    cut("####./#...#/#...#/#...#/#...#/#...#/####."),                             // D
    cut("#####/#..../#..../####./#..../#..../#####"),                             // E
    cut("#####/#..../#..../####./#..../#..../#...."),                             // F
    cut(".####/#..../#..../#.###/#...#/#...#/.###."),                             // G
    cut("#...#/#...#/#...#/#####/#...#/#...#/#...#"),                             // H
    cut("###/.#./.#./.#./.#./.#./###"),                                           // I
    cut("####/...#/...#/...#/...#/#..#/.##."),                                    // J
    cut("#...#/#..#./#.#../##.../#.#../#..#./#...#"),                             // K
    cut("#.../#.../#.../#.../#.../#.../####"),                                    // L
    cut("#.....#/##...##/#.#.#.#/#..#..#/#.....#/#.....#/#.....#"),               // M
    cut("#...#/##..#/##..#/#.#.#/#..##/#..##/#...#"),                             // N
    cut(".###./#...#/#...#/#...#/#...#/#...#/.###."),                             // O
    cut("####./#...#/#...#/####./#..../#..../#...."),                             // P
    cut(".###./#...#/#...#/#...#/#...#/#.#.#/.###./....#"),                       // Q
    cut("####./#...#/#...#/####./#.#../#..#./#...#"),                             // R
    cut(".####/#..../#..../.###./....#/....#/####."),                             // S
    cut("#####/..#../..#../..#../..#../..#../..#.."),                             // T
    cut("#...#/#...#/#...#/#...#/#...#/#...#/.###."),                             // U
    cut("#...#/#...#/#...#/#...#/.#.#./.#.#./..#.."),                             // V
    cut("#.....#/#.....#/#.....#/#..#..#/#..#..#/#.#.#.#/.#...#."),               // W
    cut("#...#/#...#/.#.#./..#../.#.#./#...#/#...#"),                             // X
    cut("#...#/#...#/.#.#./..#../..#../..#../..#.."),                             // Y
    cut("#####/....#/...#./..#../.#.../#..../#####"),                             // Z
    cut("###/#../#../#../#../#../###"),                                           // [
    cut("#..../#..../.#.../..#../...#./....#/....#"),                             // \
    cut("###/..#/..#/..#/..#/..#/###"),                                           // ]
    cut("..#../.#.#./#...#"),                                                     // ^
    cut("...../...../...../...../...../...../...../#####"),                       // _
    cut("#./.#"),                                                                 // `
    cut("..../..../###./...#/.###/#..#/.###"),                                    // a
    cut("#.../#.../###./#..#/#..#/#..#/###."),                                    // b
    cut("..../..../.###/#.../#.../#.../.###"),                                    // c
    cut("...#/...#/.###/#..#/#..#/#..#/.###"),                                    // d
    cut("..../..../.##./#..#/####/#.../.###"),                                    // e
    cut("..#/.#./###/.#./.#./.#./.#."),                                           // f
    cut("..../..../.###/#..#/#..#/#..#/.###/...#/###."),                          // g
    cut("#.../#.../###./#..#/#..#/#..#/#..#"),                                    // h
    cut("#/./#/#/#/#/#"),                                                         // i
    cut("..#/.../..#/..#/..#/..#/..#/..#/##."),                                   // j
    cut("#.../#.../#..#/#.#./##../#.#./#..#"),                                    // k
    cut("#./#./#./#./#./#./##"),                                                  // l
    cut("......./......./###.##./#..#..#/#..#..#/#..#..#/#..#..#"),               // m
    cut("..../..../###./#..#/#..#/#..#/#..#"),                                    // n
    cut("..../..../.##./#..#/#..#/#..#/.##."),                                    // o
    cut("..../..../###./#..#/#..#/#..#/###./#.../#..."),                          // p
    cut("..../..../.###/#..#/#..#/#..#/.###/...#/...#"),                          // q
    cut(".../.../##./#.#/#../#../#.."),                                           // r
    cut("..../..../.###/#.../.##./...#/###."),                                    // s
    cut(".../.#./###/.#./.#./.#./..#"),                                           // t
    cut("..../..../#..#/#..#/#..#/#..#/.###"),                                    // u
    cut("...../...../#...#/#...#/#...#/.#.#./..#.."),                             // v
    cut("......./......./#.....#/#..#..#/#..#..#/#..#..#/.##.##."),               // w
    cut("...../...../#...#/.#.#./..#../.#.#./#...#"),                             // x
    cut("..../..../#..#/#..#/#..#/#..#/.###/...#/.##."),                          // y
    cut("..../..../####/...#/.##./#.../####"),                                    // z
    cut("..##/.#../.#../#.../.#../.#../..##"),                                    // {
    cut("#/#/#/#/#/#/#/#"),                                                       // |
    cut("##../..#./..#./...#/..#./..#./##.."),                                    // }
    cut("....../....../....../.##..#/#..##."),                                    // ~
];

/// Use a visible question mark if neither of the bundled fonts covers a glyph.
fn letter(c: char) -> Cut {
    let c = if (' '..='~').contains(&c) { c } else { '?' };
    LETTERS[c as usize - 32]
}

/// Compute in device pixels. A subpixel advance keeps the logical length
/// of a label stable, while the actual strokes always meet on pixel edges.
#[derive(Clone, Copy)]
pub(super) struct Strike {
    unit: f32,
    cap: usize,
    extra_x: usize,
    extra_y: usize,
}

impl Strike {
    pub fn new(face: Face, px: f32) -> Self {
        let (em, weight, accent) = match face {
            Face::Body => (11.0, 0.0, 0.0),
            Face::Bold => (11.2, 0.48, 0.16),
            Face::Display => (10.4, 0.64, 0.28),
        };
        // A 9px label still has room for a full 7-row strike. Keep the
        // thinnest stems alive when a window is just below native size.
        let unit = if px >= 9.0 { (px / em).max(1.0) } else { px / em };
        let cap = match (px * 0.67).round() as usize {
            6 if px >= 9.0 => 7,
            11 if px < 16.5 => 10,
            11 => 12,
            13 => 14,
            n => n.max(1),
        };
        Self { unit, cap, extra_x: if unit >= 1.4 { (unit * weight).round() as usize } else { 0 }, extra_y: (unit * accent).round() as usize }
    }

    fn width(self, columns: usize) -> usize {
        let w = (columns as f32 * self.unit).round().max(1.0) as usize;
        // The small bowls of a, b and e need three free pixels between
        // stems as soon as the strokes become two pixels thick.
        if columns == 4 && self.unit >= 1.5 { w.max(7) } else { w }
    }

    pub fn advance(self, c: char) -> f32 {
        if c == ' ' {
            return 3.5 * self.unit;
        }
        let letter = letter(c);
        let width = letter.columns as f32 * self.unit;
        let spacing = if letter.columns < 3 { 1.35 } else { 1.08 };
        (width + self.unit * spacing).max(self.width(letter.columns) as f32 + self.unit.min(1.0)) + self.extra_x as f32
    }

    pub fn rasterize(self, c: char) -> (Metrics, Vec<u8>) {
        let mut metrics = Metrics { advance_width: self.advance(c), ..Default::default() };
        if c == ' ' {
            return (metrics, Vec::new());
        }
        let letter = letter(c);
        let wide = self.width(letter.columns);
        let rows = if letter.rows[8] != 0 {
            9
        } else if letter.rows[7] != 0 {
            8
        } else {
            7
        };
        let tall = (self.cap * rows + 3) / 7;
        let w = wide + self.extra_x;
        let h = tall + self.extra_y;
        metrics.width = w;
        metrics.height = h;
        metrics.ymin = self.cap as i32 - tall as i32;

        let mut mask = vec![0u8; w * h];
        if wide < letter.columns || self.cap < 7 {
            // Smaller than the master grid. Integrate the area of each
            // cell instead of dropping a stroke or skipping a row of dots.
            let sx = w as f32 / letter.columns as f32;
            let sy = h as f32 / rows as f32;
            for y in 0..rows {
                for x in 0..letter.columns {
                    if letter.rows[y] & (1 << x) == 0 {
                        continue;
                    }
                    let (l, t) = (x as f32 * sx, y as f32 * sy);
                    for j in (t as usize)..((t + sy).ceil() as usize).min(h) {
                        let dy = (t + sy).min((j + 1) as f32) - t.max(j as f32);
                        for i in (l as usize)..((l + sx).ceil() as usize).min(w) {
                            let dx = (l + sx).min((i + 1) as f32) - l.max(i as f32);
                            let a = &mut mask[j * w + i];
                            *a = a.saturating_add((dx * dy * 255.0).round() as u8);
                        }
                    }
                }
            }
        } else {
            // Reconcile fractional cell sizes once per edge. Extra weight
            // grows into the next cell but never plugs a one-cell counter.
            let span = |n: usize, edge: &[usize], extra: usize| {
                let end = edge[n + 1] + extra;
                let limit = edge.get(n + 2).map_or(end, |&next| next - 1);
                edge[n]..end.min(limit)
            };
            let mut x_edges = [0; 9];
            let xs = &mut x_edges[..=letter.columns];
            for (i, x) in xs.iter_mut().enumerate() {
                *x = (i as f32 * wide as f32 / letter.columns as f32).round_ties_even() as usize;
            }
            // Put surplus pixels inside letters first. These small sizes
            // otherwise give H, h, n and i visibly different stem weights.
            if self.unit < 1.5 {
                match letter.columns {
                    2 => xs[1] = 1,
                    3 => xs[1..3].copy_from_slice(&[1, 2]),
                    4 | 5 => {
                        xs[1] = 1;
                        xs[letter.columns - 1] = wide - 1;
                    }
                    _ => {}
                }
            } else if self.unit < 2.5 && letter.columns >= 3 && letter.columns % 2 == 1 {
                let mid = letter.columns / 2;
                xs[mid] = (wide - 1) / 2;
                xs[mid + 1] = xs[mid] + 2;
            }
            let ys: [usize; 10] = std::array::from_fn(|i| (i * self.cap + 3) / 7);
            for y in 0..rows {
                let rows = span(y, &ys[..=rows], self.extra_y);
                for x in 0..letter.columns {
                    if letter.rows[y] & (1 << x) == 0 {
                        continue;
                    }
                    let cols = span(x, xs, self.extra_x);
                    for j in rows.clone() {
                        mask[j * w + cols.start..j * w + cols.end].fill(255);
                    }
                }
            }
        }
        (metrics, mask)
    }
}
