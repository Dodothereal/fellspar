//! Periodic noise and refracted sunlight for the shared RGBA texture.
use super::brush::lerp;
use fellspar_core::noise::{mix, unit};
use rayon::prelude::*;

struct Field {
    width: usize,
    gradients: Vec<(f32, f32)>,
    coordinates: Vec<(usize, f32, f32)>,
}

impl Field {
    fn new(size: usize, n: usize, seed: u32) -> Self {
        let width = n + 1;
        let gradients = (0..width * width).map(|i| {
            let hash = mix(((i % width) % n) as i32, 1, (i / width % n) as i32, seed);
            let a = unit(hash) * std::f32::consts::TAU;
            (a.cos(), a.sin())
        }).collect();
        let coordinates = (0..size).map(|i| {
            let x = i as f32 * n as f32 / size as f32;
            let f = x.fract();
            (x as usize, f, f * f * f * (f * (f * 6.0 - 15.0) + 10.0))
        }).collect();
        Self { width, gradients, coordinates }
    }

    #[inline]
    fn sample(&self, x: usize, y: usize) -> f32 {
        let (ix, dx, sx) = self.coordinates[x];
        let (iy, dy, sy) = self.coordinates[y];
        let dot = |i: usize, u: f32, v: f32| {
            let (gx, gy) = self.gradients[i];
            gx * u + gy * v
        };
        let i = iy * self.width + ix;
        let j = i + self.width;
        let a = lerp(dot(i, dx, dy), dot(i + 1, dx - 1.0, dy), sx);
        let b = lerp(dot(j, dx, dy - 1.0), dot(j + 1, dx - 1.0, dy - 1.0), sx);
        lerp(a, b, sy) * 1.5
    }
}

fn noise_rg(size: usize) -> Vec<u8> {
    let octaves = |n: usize, count: u32, seed: u32| -> Vec<Field> {
        (0..count).map(|i| Field::new(size, n << i, seed + i * 131)).collect()
    };
    let channels = [octaves(4, 6, 900), octaves(9, 5, 901)];
    let mut px = vec![0; size * size * 2];
    px.par_chunks_mut(size * 2).enumerate().for_each(|(y, row)| {
        for (x, pixel) in row.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            for (dst, layers) in pixel.iter_mut().zip(&channels) {
                let (mut value, mut total, mut weight) = (0.0, 0.0, 1.0);
                for layer in layers {
                    value += layer.sample(x, y) * weight;
                    total += weight;
                    weight *= 0.5;
                }
                *dst = ((value / total * 0.62 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    });
    px
}

/// Separable, wraparound filter. Split each shifted row at the seam.
fn blur(src: &[f32], size: usize, weights: &[f32]) -> Vec<f32> {
    let center = weights.len() / 2 % size;
    let norm = weights.iter().sum::<f32>().recip();
    let mut out = vec![0.0; src.len()];
    out.par_chunks_mut(size).enumerate().for_each_init(|| vec![0.0; size], |tmp, (y, row)| {
        tmp.fill(0.0);
        for (i, &weight) in weights.iter().enumerate() {
            let start = ((y + size + i - center) % size) * size;
            for (p, v) in tmp.iter_mut().zip(&src[start..start + size]) {
                *p += v * (weight * norm);
            }
        }
        for (i, &weight) in weights.iter().enumerate() {
            let (left, right) = tmp.split_at((size + i - center) % size);
            for (p, v) in row.iter_mut().zip(right.iter().chain(left)) {
                *p += v * (weight * norm);
            }
        }
    });
    out
}

/// Project sunlight along the slope of a superposition of travelling waves.
/// Integer wave vectors make both the height and slope periodic. Separate
/// phases along x and y keep trigonometry out of the inner loop.
fn caustics(size: usize) -> (Vec<f32>, Vec<f32>) {
    use std::f32::consts::TAU;

    let n = 2 * size;
    let step = TAU / n as f32;
    let waves: Vec<_> = (0..24).map(|i| {
        let i = i as f32;
        let angle = (i + 0.3) * TAU / 48.0;
        let frequency = 15.0 + 3.8 * (i * 2.7).sin();
        let kx = (angle.cos() * frequency).round();
        let ky = (angle.sin() * frequency).round();
        let phase = i * i * 1.2345 % TAU;
        let xs: [Vec<_>; 2] = std::array::from_fn(|j| {
            (0..size).map(|x| ((2 * x + j) as f32 * step * kx + phase).sin_cos()).collect()
        });
        (kx, ky, xs)
    }).collect();

    // Two staggered rays per texel. Each band gets a private light buffer so folded
    // rays can overlap freely. Always add the bands in the same order.
    let scale = size as f32 * 0.00034;
    let bands: Vec<_> = (0..4).into_par_iter().map(|band| {
        let mut light = vec![0.0; size * size];
        let mut slope = vec![(0.0, 0.0); size];
        let axis = |v: f32| {
            let v = v + size as f32;
            let i = v as usize % size;
            (i, if i + 1 == size { 0 } else { i + 1 }, v.fract())
        };
        for y in band * n / 4..(band + 1) * n / 4 {
            slope.fill((0.0, 0.0));
            for (kx, ky, xs) in &waves {
                let (sy, cy) = (y as f32 * step * ky).sin_cos();
                for ((dx, dy), (sx, cx)) in slope.iter_mut().zip(&xs[y % 2]) {
                    let c = cx * cy - sx * sy;
                    *dx += kx * c;
                    *dy += ky * c;
                }
            }
            for (x, (dx, dy)) in slope.iter().enumerate() {
                let (x0, x1, u) = axis(x as f32 + (y % 2) as f32 * 0.5 + dx * scale);
                let (y0, y1, v) = axis(y as f32 * 0.5 + dy * scale);
                light[y0 * size + x0] += (1.0 - u) * (1.0 - v);
                light[y0 * size + x1] += u * (1.0 - v);
                light[y1 * size + x0] += (1.0 - u) * v;
                light[y1 * size + x1] += u * v;
            }
        }
        light
    }).collect();
    let mut bands = bands.into_iter();
    let mut light = bands.next().unwrap();
    for band in bands {
        for (p, v) in light.iter_mut().zip(band) {
            *p += v;
        }
    }

    // Reject diffuse light and roll off the brightest folds. The wider
    // footprint samples the same highlights for underwater shafts.
    let mut focus = blur(&light, size, &[1., 5., 9., 5., 1.]);
    for p in &mut focus {
        let energy = (*p * 0.5 - 0.67).max(0.0) * 0.9;
        *p = (energy / (1.0 + 0.7 * energy)).min(1.0);
    }
    let tent: [f32; 17] = std::array::from_fn(|i| (9 - i.abs_diff(8)) as f32);
    let shafts = blur(&focus, size, &tent);
    (focus, shafts)
}

/// R/G are the original cloud and water noise. B/A are focused and diffuse light.
pub fn noise_rgba(size: usize) -> Vec<u8> {
    if size == 0 { return Vec::new(); }
    let (rg, (focus, shafts)) = rayon::join(|| noise_rg(size), || caustics(size));
    let mut pixels = vec![0; size * size * 4];
    for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *p = [rg[2 * i], rg[2 * i + 1], (focus[i] * 255.0) as u8, (shafts[i] * 300.0) as u8];
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::brush::fbm;

    #[test]
    fn batched_gradients_match_original_noise() {
        let pixels = noise_rgba(128);
        for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let (u, v) = ((i % 128) as f32 / 128.0, (i / 128) as f32 / 128.0);
            let rgb = [fbm(u, v, 4, 6, 900), fbm(u, v, 9, 5, 901)];
            assert_eq!(p[..2], rgb.map(|c| ((c * 0.62 + 0.5).clamp(0.0, 1.0) * 255.0) as u8));
        }
    }

    #[test]
    fn small_and_odd_textures_are_repeatable() {
        for size in [0, 1, 3, 37] {
            let pixels = noise_rgba(size);
            assert_eq!(pixels.len(), size * size * 4);
            assert_eq!(pixels, noise_rgba(size));
        }
    }

    #[test]
    fn caustics_have_bright_folds_and_softer_shafts() {
        let rgba = noise_rgba(512);
        let pixels = rgba.as_chunks::<4>().0;
        let mut variation = [0u32; 2];
        for (i, channel) in [2, 3].into_iter().enumerate() {
            let sum: u32 = pixels.iter().map(|p| p[channel] as u32).sum();
            let mean = sum as f32 / (255.0 * pixels.len() as f32);
            assert!((0.17..0.27).contains(&mean));
            assert!(pixels.iter().any(|p| p[channel] == 0));
            assert!(pixels.iter().any(|p| p[channel] >= 245));
            variation[i] = pixels.windows(2).map(|p| p[0][channel].abs_diff(p[1][channel]) as u32).sum();
        }
        assert!(variation[1] < variation[0]);
    }

    #[test]
    fn caustic_filter_wraps_in_both_axes() {
        let mut light = [0.0; 25];
        light[0] = 16.0;
        let filtered = blur(&light, 5, &[1.0, 2.0, 1.0]);
        assert_eq!(filtered[0], 4.0);
        assert_eq!(filtered[4], 2.0);
        assert_eq!(filtered[20], 2.0);
        assert_eq!(filtered[24], 1.0);
        assert_eq!(filtered.iter().sum::<f32>(), 16.0);
    }
}
