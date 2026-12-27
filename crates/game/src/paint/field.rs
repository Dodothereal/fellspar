//! Two periodic noise channels for clouds, water and tint. Build each
//! gradient once per octave, shared by every pixel touching its cell.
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

pub fn noise_rg(size: usize) -> Vec<u8> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::brush::fbm;

    #[test]
    fn batched_gradients_match_original_noise() {
        let pixels = noise_rg(128);
        for (i, p) in pixels.as_chunks::<2>().0.iter().enumerate() {
            let (u, v) = ((i % 128) as f32 / 128.0, (i / 128) as f32 / 128.0);
            let rgb = [fbm(u, v, 4, 6, 900), fbm(u, v, 9, 5, 901)];
            assert_eq!(*p, rgb.map(|c| ((c * 0.62 + 0.5).clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
}
