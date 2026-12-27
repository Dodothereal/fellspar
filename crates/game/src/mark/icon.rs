//! A suspended shard over the two sides of a volcanic valley.
//! Paint at a fixed pixel scale so the Dock and the inventory share a grid.
use super::{Ink, SHARD, facet};

fn shard(x: i32, y: i32) -> Option<Ink> {
    let line = SHARD.get((y - 10) as usize)?;
    facet(*line.as_bytes().get((x - 22) as usize)?)
}

fn landscape(x: i32, y: i32) -> Ink {
    let rgb = Ink::rgb;
    let left = x < 32;
    let edge = if left { x } else { 63 - x };
    let t = ((y - 7) as f32 / 34.0).clamp(0.0, 1.0);
    let mut col = rgb(0x291822).mix(rgb(0xD15932), t * t);
    let glow = (1.0 - ((x - 31).pow(2) + (y - 34).pow(2)) as f32 / 546.0).max(0.0);
    col = col.mix(rgb(0xFFD05E), glow * glow * 0.94);
    // Detached ledges catch the last few orange pixels of daylight.
    let ledge = match edge {
        0..=8 => 26,
        9..=12 => 29,
        13..=15 => 35,
        16..=21 => 37,
        _ => 40,
    } + if left { 0 } else { 3 };
    if y >= ledge {
        col = rgb(if y == ledge { 0xEF8841 } else { 0x723031 });
    }
    let lip = match edge {
        0..=10 => 35,
        11..=14 => 38,
        15..=17 => 40,
        18..=20 => 44,
        21..=25 => 49,
        _ => 52,
    } - if left { 0 } else { 2 };
    if y >= lip {
        col = rgb(match (y - lip, edge) {
            (0, 22..) => 0xF99E38,
            (0, _) => 0xAB5031,
            (1, _) => 0x55272A,
            (_, 13 | 14 | 19 | 23 | 24) => 0x361F24,
            _ => 0x271A20,
        });
    }
    // A few motes bracket the silhouette at small sizes.
    for (a, b) in [(16, 20), (44, 16), (49, 26), (12, 14), (19, 30)] {
        let d = (x - a).abs() + (y - b).abs();
        if d == 0 {
            return rgb(0xFFF4BB);
        }
        if d == 1 && (a == 16 || a == 49) {
            return rgb(0xF39E4A);
        }
    }
    if shard(x, y - 2).is_some() {
        col = col.mix(rgb(0x1A1014), 0.7);
    }
    shard(x, y).unwrap_or(col)
}

/// Keep the outer mask smooth even when the art inside uses hard pixel edges.
/// Precompute the 64 x 64 field once, then box filter tiny taskbar icons.
pub fn icon(n: usize) -> Vec<u8> {
    let grid: Vec<_> = (0..4096)
        .map(|p| landscape(p % 64, p / 64).0.to_le_bytes())
        .collect();
    let mut out = Vec::with_capacity(n * n * 4);
    let factor = 64_usize.div_ceil(n);
    let samples = factor * factor;
    for y in 0..n {
        for x in 0..n {
            let at = |i, sub| ((i * factor + sub) * 2 + 1) * 32 / (n * factor);
            // Approximate linear light when shrinking the amber glints.
            let mut sum = [0usize; 3];
            for dy in 0..factor {
                for dx in 0..factor {
                    let p = grid[at(y, dy) * 64 + at(x, dx)];
                    for (dst, v) in sum.iter_mut().zip(p) {
                        *dst += (v as usize).pow(2);
                    }
                }
            }
            let inset = |i| ((i as f32 + 0.5) / n as f32 - 0.5).abs() - 0.22;
            let (a, b) = (inset(x), inset(y));
            let d = a.max(0.).hypot(b.max(0.)) + a.max(b).min(0.) - 0.19;
            let alpha = (0.5 - d * n as f32).clamp(0., 1.);
            let rim = ((d + 0.018) * 72.0).clamp(0., 1.);
            if alpha == 0. {
                out.extend([0; 4]);
                continue;
            }
            let light = ((1.4 - (x + y + 1) as f32 / n as f32) * 1.25).clamp(0., 1.) * 255.;
            out.extend(sum.map(|s| {
                let v = (s as f32 / samples as f32).sqrt();
                (v + (light - v) * rim * 0.24).round() as u8
            }));
            out.push((alpha * 255.).round() as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_icons_keep_a_readable_shard_and_clear_corners() {
        assert_eq!(SHARD.len(), 40);
        assert!(SHARD.iter().all(|row| row.len() == 20));
        for n in [16, 24, 32, 48, 64, 128, 256, 512, 1024] {
            let pixels = icon(n);
            assert_eq!(pixels.len(), n * n * 4);
            assert_eq!(pixels[3], 0);
            let i = (n * n / 2 + n / 2) * 4;
            assert_eq!(pixels[i + 3], 255);
            let (r, g, b) = (pixels[i], pixels[i + 1], pixels[i + 2]);
            assert!(
                r > 210 && r > g && g > 120 && g > b,
                "{n}px center {:?}",
                &pixels[i..i + 4]
            );
        }
        let (height, image) = super::super::lettering(1152);
        assert_eq!(height, 288);
        assert_eq!(image.len(), height * 1152 * 4);
        assert_eq!(image[3], 0);
        assert_eq!(image[(height / 2 * 1152 + 576) * 4 + 3], 255);
    }
}
