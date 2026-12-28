//! Two overlapping, independently positioned reads of pre-seamed mono loops.
use super::noise;
use crate::audio::{Shuffle, foley};

const TAKES: usize = 4;

#[derive(Default)]
struct Head {
    take: usize,
    at: f64,
    step: f64,
    delay: usize,
    width: f32,
}

impl Head {
    fn read(&mut self, pcm: &[i16]) -> (f32, f32) {
        let len = pcm.len() - 1;
        let i = self.at as usize;
        let frac = (self.at - i as f64) as f32;
        let sample = |j: usize| {
            let a = pcm[j] as f32;
            a + (pcm[j + 1] as f32 - a) * frac
        };
        // A quiet, decorrelated side signal. Folding to mono restores the
        // original sound without any delayed copies or comb filtering.
        let j = if i < self.delay { i + len } else { i } - self.delay;
        self.at += self.step;
        if self.at >= len as f64 {
            self.at -= len as f64;
        }
        (sample(i), sample(j) * self.width)
    }
}

#[derive(Default)]
pub(super) struct Layer {
    takes: Vec<Box<[i16]>>,
    shuffle: Shuffle,
    seed: u32,
    sr: f32,
    rate: f32,
    outgoing: Head,
    incoming: Head,
    frame: u32,
    duration: u32,
}

impl Layer {
    pub(super) fn load(name: &str, sr: f32, seed: u32) -> Self {
        let rate = sr.min(32_000.0);
        let takes = (0..foley::count(name).min(TAKES)).filter_map(|i| foley::samples(name, i, rate));
        Self::new(sr, rate, seed, takes)
    }

    fn new(sr: f32, rate: f32, seed: u32, takes: impl Iterator<Item = Vec<f32>>) -> Self {
        // Decode one take at a time before opening the stream. At most 24 MiB
        // of PCM across seven full banks of four 14-second takes, even at 192 kHz.
        let takes = takes.take(TAKES).filter(|v| v.len() >= 2).map(|v| {
            let mut pcm = Vec::with_capacity(v.len() + 1);
            pcm.extend(v.into_iter().map(|s| (s * 32_768.0).round() as i16));
            pcm.push(pcm[0]); // interpolation guard across the loop seam
            pcm.into_boxed_slice()
        }).collect();
        let mut layer = Self { takes, seed, sr, rate, ..Self::default() };
        if layer.available() {
            layer.incoming = layer.pick();
        }
        layer
    }

    pub(super) fn available(&self) -> bool {
        !self.takes.is_empty()
    }

    fn pick(&mut self) -> Head {
        noise(&mut self.seed);
        let take = self.shuffle.draw(self.takes.len(), self.seed);
        let len = self.takes[take].len() - 1;
        let offset = 0.5 + 0.24 * noise(&mut self.seed) as f64;
        // A lone take still overlaps a different part of itself.
        let at = (self.incoming.at + offset * len as f64) % len as f64;
        Head {
            take,
            at,
            step: (self.rate / self.sr * (1.0 + 0.026 * noise(&mut self.seed))) as f64,
            delay: ((self.rate * (0.023 + 0.009 * noise(&mut self.seed))) as usize).min(len - 1),
            width: if noise(&mut self.seed) < 0.0 { -0.24 } else { 0.24 },
        }
    }

    pub(super) fn mix(&mut self, gain: f32, l: &mut f32, r: &mut f32) {
        if gain < 1e-6 || !self.available() {
            return;
        }
        if self.frame == self.duration {
            let next = self.pick();
            self.outgoing = std::mem::replace(&mut self.incoming, next);
            self.duration = (self.sr * (4.9 + 0.95 * noise(&mut self.seed))) as u32;
            self.frame = 0;
        }
        // Normalize the two gains together for constant power. The survivor
        // runs straight through the handoff, including its fractional phase.
        let b = self.frame as f32 / self.duration as f32;
        let a = 1.0 - b;
        self.frame += 1;
        let volume = gain / (32_768.0 * (a * a + b * b).sqrt());
        let (x, sx) = self.outgoing.read(&self.takes[self.outgoing.take]);
        let (y, sy) = self.incoming.read(&self.takes[self.incoming.take]);
        let mid = (a * x + b * y) * volume;
        let side = (a * sx + b * sy) * volume;
        *l += mid + side;
        *r += mid - side;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn every_take_plays_once_per_bag_without_boundary_repeats() {
        for n in 2..=TAKES {
            let mut layer = Layer::new(48_000.0, 32_000.0, 88, (0..n).map(|_| vec![0.1; 32]));
            let mut last = None;
            for _ in 0..20 {
                let mut seen = [false; TAKES];
                for _ in 0..n {
                    let take = layer.incoming.take;
                    assert_ne!(last, Some(take));
                    assert!(!seen[take]);
                    seen[take] = true;
                    last = Some(take);
                    layer.frame = layer.duration;
                    layer.mix(1.0, &mut 0.0, &mut 0.0);
                }
            }
        }
    }

    #[test]
    fn single_and_multiple_takes_wrap_and_handoff_in_stereo() {
        for count in [1, 4] {
            // Short periodic fixtures force hundreds of fractional wraps
            // (including the delayed read) between changes of take.
            let takes = (1..=count).map(|k| {
                let len = 900 + k * 50;
                (0..len).map(|i| 0.15 * (TAU * i as f32 * k as f32 / len as f32).sin()).collect()
            });
            let mut layer = Layer::new(12_000.0, 8_000.0, 290, takes);
            let mut prev = (0.0, 0.0);
            let (mut center, mut stereo, mut changes) = (0.0, 0.0, 0);
            for i in 0..12_000 * 34 {
                let (mut l, mut r) = (0.0, 0.0);
                layer.mix(1.0, &mut l, &mut r);
                changes += usize::from(layer.frame == 1);
                if i > 0 {
                    assert!((l - prev.0).abs().max((r - prev.1).abs()) < 0.006);
                }
                prev = (l, r);
                center += (l + r).powi(2);
                stereo += (l - r).powi(2);
            }
            assert!(changes >= 6 && center > 10_000.0 && stereo > center * 0.01);
        }
    }

    #[test]
    fn missing_or_truncated_takes_leave_other_layers_untouched() {
        let mut layer = Layer::new(48_000.0, 32_000.0, 1, [vec![], vec![0.1]].into_iter());
        let (mut l, mut r) = (0.012, -0.02);
        layer.mix(1.0, &mut l, &mut r);
        assert_eq!((l, r), (0.012, -0.02));
    }
}
