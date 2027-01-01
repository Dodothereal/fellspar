//! The adventure bank is mixed once on the loader. A keeper's call and
//! last breath use different parts of the same performance. The quick hit
//! between them stays procedural so a flurry never retriggers the call.

use super::{Cue, Kind, TAU, Take, sine};
use crate::audio::foley::adventures::{count, samples};
use fellspar_core::creature::vigil::Attack;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Adventure {
    Sickle,
    Prism,
    Pulse,
    Roots,
    Solar,
    Lightning,
    Comet,
    Forge,
    Chains,
    Bell,
    DeepBell,
    Crest,
    Drill,
}

impl Adventure {
    pub(super) const ALL: [Self; 13] = [
        Self::Sickle, Self::Prism, Self::Pulse, Self::Roots, Self::Solar, Self::Lightning, Self::Comet, Self::Forge,
        Self::Chains, Self::Bell, Self::DeepBell, Self::Crest, Self::Drill,
    ];

    pub fn attack(attack: Attack) -> Option<Self> {
        use Attack::*;
        Some(match attack {
            Scissors => Self::Sickle,
            Shards => Self::Prism,
            Toll | Squall | Eclipse | Undertow => Self::Pulse,
            Briars | Bloom => Self::Roots,
            Sundial | Sting => Self::Solar,
            Fork => Self::Lightning,
            Starfall => Self::Comet,
            Forge | Slag => Self::Forge,
            Chains => Self::Chains,
            _ => return None,
        })
    }

    // Length includes a soft release. Leave a gap between the two wave
    // fronts and between drill strokes, even when mining at full speed.
    fn patch(self) -> (&'static str, f32, f32, f32) {
        use Adventure::*;
        // Clip, seconds, speed and high-frequency roll-off.
        match self {
            Sickle => ("sickle", 0.57, 0.94, 7400.0),
            Prism => ("prism", 0.72, 0.94, 6800.0),
            Pulse => ("pulse", 0.61, 1.00, 6400.0),
            Roots => ("roots", 0.84, 0.98, 6500.0),
            Solar => ("solar", 0.75, 0.92, 5800.0),
            Lightning => ("lightning", 1.23, 1.00, 7100.0),
            Comet => ("comet", 1.08, 0.96, 7200.0),
            Forge => ("forge", 0.70, 0.93, 7100.0),
            Chains => ("chains", 0.99, 0.92, 6200.0),
            Bell => ("abbey", 1.58, 0.95, 4500.0),
            DeepBell => ("moonbell", 1.60, 0.91, 4800.0),
            Crest => ("crest", 1.35, 0.96, 7100.0),
            Drill => ("drill", 0.36, 0.82, 5400.0),
        }
    }
}

// Cue points in seconds of the original performances. In particular, the
// whale builds slowly. Start where the call breaks through the wind.
fn call(kind: Kind) -> Option<(&'static str, [f32; 2], f32, f32, f32)> {
    Some(match kind {
        // Clip, entry in each take, maximum tell, speed, roll-off.
        Kind::Thornback => ("thornback", [0.0, 0.0], 0.61, 0.77, 4000.0),
        Kind::Glasswing => ("glasswing", [0.01, 0.01], 0.64, 0.97, 6600.0),
        Kind::Bellkeeper => ("bellkeeper", [0.016, 0.008], 0.70, 0.96, 5900.0),
        Kind::Elderbloom => ("elderbloom", [0.17, 0.10], 0.78, 0.92, 5800.0),
        Kind::Sunspindle => ("sunspindle", [0.0, 0.0], 0.61, 0.85, 4600.0),
        Kind::Stormcrown => ("stormcrown", [0.12, 0.09], 0.73, 0.74, 1850.0),
        Kind::Moonwake => ("moonwake", [0.59, 0.55], 0.86, 0.95, 4900.0),
        Kind::Kilnheart => ("kilnheart", [0.006, 0.00], 0.86, 0.94, 6300.0),
        _ => return None,
    })
}

pub(super) fn takes(cue: Cue) -> Option<u32> {
    let name = match cue {
        Cue::Voice(k) => call(k)?.0,
        Cue::Adventure(effect) => effect.patch().0,
        _ => return None,
    };
    let n = count(name);
    (n > 1).then_some(n.min(16) as u32)
}

fn recording(name: &str, take: u32, sr: f32, start: f32, seconds: f32, speed: f32, cutoff: f32) -> Option<Vec<f32>> {
    let rate = sr / speed;
    let mut pcm = samples(name, take as usize % count(name).max(1), rate)?;
    let skip = (start * rate) as usize;
    if skip >= pcm.len() { return None; }
    pcm.drain(..skip);
    pcm.truncate((seconds * sr) as usize);
    let n = pcm.len();
    let alpha = 1.0 - (-TAU * cutoff / sr).exp();
    let mut low = 0.0;
    let release = (0.12 * sr).min(n as f32 * 0.21);
    for (i, x) in pcm.iter_mut().enumerate() {
        low += alpha * (*x - low);
        let fade = (i as f32 / (0.003 * sr)).min((n - i - 1) as f32 / release).min(1.0);
        *x = low * fade * fade * (3.0 - 2.0 * fade);
    }
    pcm.iter().any(|v| v.abs() > 0.001).then_some(pcm)
}

// Match perceived strength across takes without compressing individual
// transients or bringing up the quiet tails of bells and low impacts.
fn balance(pcm: &[f32], target: f32) -> f32 {
    let energy = pcm.iter().map(|x| x * x).sum::<f32>();
    let peak = pcm.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    (target / (energy / pcm.len() as f32).sqrt()).min(0.61 / peak).min(2.4)
}

fn headroom(mut out: Vec<f32>, ceiling: f32) -> Vec<f32> {
    let peak = out.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    if peak > ceiling {
        for x in &mut out { *x *= ceiling / peak; }
    }
    out
}

pub(super) fn voice(kind: Kind, slain: bool, take: u32, sr: f32, mut bed: Vec<f32>) -> Vec<f32> {
    let Some((name, entry, tell, speed, cutoff)) = call(kind) else { return bed };
    let start = entry[take as usize % entry.len()];
    let (at, start, len, speed) = if slain {
        // A fatal blow also plays the hit. Leave its attack intact and let
        // the procedural collapse or whistle finish the gesture alone.
        let available = (bed.len() as f32 / sr - 0.126).min(1.05);
        (0.126, start + 0.18, available, speed * 0.82)
    } else {
        (0.0, start, tell, speed)
    };
    let Some(pcm) = recording(name, take, sr, start, len, speed, cutoff) else { return bed };
    if !slain {
        bed.resize((tell * sr) as usize, 0.0);
    }
    let level = match kind {
        Kind::Stormcrown => 0.075,
        Kind::Sunspindle | Kind::Glasswing => 0.090,
        Kind::Moonwake => 0.122,
        _ => 0.107,
    };
    let gain = balance(&pcm, level * if slain { 0.76 } else { 1.0 });
    let offset = (at * sr) as usize;
    let support = match kind {
        Kind::Sunspindle => 0.37, // The escapement beneath the recorded gears.
        Kind::Stormcrown => 0.20,
        Kind::Moonwake => 0.33,
        _ => 0.26,
    };
    for (i, (out, x)) in bed.iter_mut().skip(offset).zip(&pcm).enumerate() {
        let t = i as f32 / sr;
        let edge = (1.0 - t / 0.045).max(0.0);
        let under = if slain {
            // Recover the natural tail before the cut ends.
            let release = ((pcm.len() - i) as f32 / (sr * 0.14)).min(1.0);
            let dip = if kind == Kind::Thornback { 0.24 } else { 0.52 };
            1.0 - dip * release * (t * 30.0).min(1.0)
        } else {
            support + 0.27 * edge
        };
        // A faint, detuned return from the spires gives the whale a second
        // apparent source, keeping the recorded low call in front.
        let echo = if kind == Kind::Moonwake && t > 0.12 {
            let release = ((pcm.len() - 1 - i) as f32 / (sr * 0.12)).min(1.0);
            pcm[((t - 0.12) * sr * 0.976) as usize] * 0.18 * release
        } else { 0.0 };
        *out = *out * under + (x + echo) * gain;
    }
    // The warning can end sooner than the underlying procedural resonance.
    for (i, x) in bed.iter_mut().rev().take((sr * 0.012) as usize).enumerate() {
        *x *= i as f32 / (sr * 0.012);
    }
    headroom(bed, if kind == Kind::Stormcrown { 0.49 } else { 0.66 })
}

pub(super) fn effect(effect: Adventure, take: u32, seed: u32, sr: f32) -> Vec<f32> {
    use Adventure::*;
    let (name, len, speed, cutoff) = effect.patch();
    // Give the final impact room before the crest sparkles.
    let delay = if effect == Crest { 0.36 } else { 0.0 };
    let mut body = Take::new(len + delay, sr, seed);
    if effect == Crest {
        // D, A, leading tone, octave. Resolve into a soft major third.
        // Fixed tuning keeps the voices together on both performances.
        for (beat, hz, gain) in [(0.0, 293.66, 0.15), (0.12, 440.0, 0.14), (0.24, 554.37, 0.11),
            (0.39, 587.33, 0.16), (0.39, 369.99, 0.10), (0.39, 440.0, 0.09)] {
            body.add(delay + beat, len - beat, |t, _| {
                let p = t * hz;
                gain * (t * 130.0).min(1.0) * (-3.9 * t).exp() * (sine(p) + 0.22 * sine(p * 2.0))
            });
        }
    } else {
        // One short contact under each recording. Put the weight below
        // the high spray of glass, sun rays, chain links and drill teeth.
        let (hz, decay) = match effect {
            Sickle | Prism => (382.0, 0.034),
            Solar | Lightning | Comet => (132.0, 0.072),
            Forge | Roots | Pulse => (81.0, 0.093),
            Chains => (201.0, 0.052),
            Bell | DeepBell => (146.83, 0.33),
            Drill => (113.0, 0.065),
            Crest => unreachable!(),
        };
        body.strike(0.0, 0.35, hz, &[(1.0, 1.0, decay), (2.01, 0.47, 0.55 * decay), (3.72, 0.35, 0.32 * decay)]);
    }
    let Some(pcm) = recording(name, take, sr, 0.0, len, speed, cutoff) else { return body.done(0.38) };
    let (target, support) = match effect {
        Drill => (0.073, 0.10),
        Crest => (0.067, 0.24),
        Sickle | Prism | Solar | Chains => (0.078, 0.13),
        Bell | DeepBell => (0.069, 0.085),
        _ => (0.099, 0.16),
    };
    let mut out = body.done(support);
    let gain = balance(&pcm, target);
    let offset = (delay * sr) as usize;
    out.resize(out.len().max(offset + pcm.len()), 0.0);
    for (sample, x) in out.iter_mut().skip(offset).zip(pcm) {
        *sample += x * gain;
    }
    headroom(out, if effect == Drill { 0.46 } else { 0.66 })
}
