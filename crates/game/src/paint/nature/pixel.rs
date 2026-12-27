//! Indexed pixel art. Digits run from shade to light. Letters a..g
//! address a second ramp (fruit, flowers or heartwood). A dot leaves the
//! previous layer intact. Patches crossing a tile edge wrap to its neighbour.

use super::{Art, Px, SIZE, hex};

pub(super) type Palette = [Px; 7];

pub(super) fn palette(colors: [u32; 7]) -> Palette {
    std::array::from_fn(|i| Px::new(hex(colors[i]), 0.12 + 0.05 * i as f32))
}

fn put(a: &mut Art, x: usize, y: usize, px: Px) {
    let i = (y % SIZE) * SIZE + x % SIZE;
    a.rgb[i] = px.c;
    a.alpha[i] = px.a;
    a.gloss[i] = px.gloss;
    a.glow[i] = px.glow;
    a.height[i] = px.h;
}

fn draw(a: &mut Art, p: &Palette, q: &Palette, scale: usize, x: usize, y: usize, rows: &[&str]) {
    for (j, row) in rows.iter().enumerate() {
        for (i, code) in row.bytes().enumerate() {
            let px = match code {
                b'.' => continue,
                b'0'..=b'6' => p[(code - b'0') as usize],
                b'a'..=b'g' => q[(code - b'a') as usize],
                _ => panic!("unknown pigment in {row}"),
            };
            for dy in 0..scale {
                for dx in 0..scale {
                    put(a, (x + i) * scale + dx, (y + j) * scale + dy, px);
                }
            }
        }
    }
}

pub(super) fn stamp(a: &mut Art, p: &Palette, x: usize, y: usize, rows: &[&str]) {
    draw(a, p, p, SIZE / 16, x, y, rows);
}

pub(super) fn fine(a: &mut Art, p: &Palette, x: usize, y: usize, rows: &[&str]) {
    draw(a, p, p, 1, x, y, rows);
}

pub(super) fn dots(a: &mut Art, px: Px, points: &[(usize, usize)]) {
    for &(x, y) in points {
        put(a, x, y, px);
    }
}

/// Short silhouettes sit on the ground. Full tile paintings fill 16 rows.
pub(super) fn sprite(p: &Palette, q: &Palette, rows: &[&str]) -> Art {
    debug_assert!(rows.iter().all(|row| row.len() <= 16));
    let mut a = Art::blank();
    a.relief = 0.17;
    draw(&mut a, p, q, SIZE / 16, 0, 16 - rows.len(), rows);
    a
}

pub(super) fn tile(p: &Palette, rows: [&str; 16]) -> Art {
    debug_assert!(rows.iter().all(|row| row.len() == 16));
    sprite(p, p, &rows)
}

/// Fine details confined to an existing silhouette. A vein can run across
/// the edge of a leaf or crystal without changing its cutout or emission.
pub(super) fn trace(a: &mut Art, p: &Palette, x: usize, y: usize, rows: &[&str]) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, code) in row.bytes().enumerate() {
            if code == b'.' {
                continue;
            }
            let px = p[(code - b'0') as usize];
            let i = (y + dy) % SIZE * SIZE + (x + dx) % SIZE;
            if a.alpha[i] > 0.0 {
                a.rgb[i] = px.c;
                a.height[i] = px.h;
                a.gloss[i] = px.gloss;
            }
        }
    }
}
