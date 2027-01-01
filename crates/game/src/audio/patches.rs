//! One-shot mix recipes. Built once on the loader, or directly for WAV export.
//! The recording carries the gesture. The quieter synthesized layer supplies
//! weight, material resonances and the characteristic calls of this world.
use super::{Cue, foley};
use fellspar_core::{block::Sound, creature::Kind};

struct Patch {
    name: &'static str,
    recorded: f32,
    synth: f32,
    seconds: f32,
}

fn patch(c: Cue) -> Option<Patch> {
    use Sound::*;
    // Bank key, recording gain (source active RMS ~0.10), synth gain,
    // maximum recording length. Short contacts leave space for the next hit.
    let (name, recorded, synth, seconds) = match c {
        Cue::Vehicle(_) => return None,
        Cue::Step(s) => {
            let name = match s {
                Stone => "stone",
                Soil => "earth",
                Sward => "grass",
                Sand => "sand",
                Wood => "wood",
                Leaf => "leaves",
                Glass => "glass",
                Metal => "metal",
                Snow => "snow",
                Cloth => "cloth",
                Crystal => "crystal",
                Fluid => "wade",
            };
            (name, 0.57, 0.22, 0.47)
        }
        Cue::Dig(s) => match s {
            Stone | Glass | Crystal => ("chip", 0.56, 0.19, 0.31),
            Metal => ("ironhit", 0.59, 0.43, 0.39),
            Wood => ("chop", 0.75, 0.22, 0.36),
            Leaf => ("rustle", 0.50, 0.38, 0.31),
            Snow => ("powder", 0.57, 0.43, 0.32),
            Sand => ("grit", 0.59, 0.39, 0.33),
            Cloth => ("linen", 0.48, 0.29, 0.32),
            Fluid => ("wade", 0.56, 0.32, 0.36),
            _ => ("soil", 0.51, 0.21, 0.33),
        },
        Cue::Break(s) => match s {
            Glass | Crystal => ("shatter", 0.88, 0.36, 1.10),
            Stone => ("rubble", 0.86, 0.16, 0.90),
            Metal => ("ironhit", 1.00, 0.68, 0.58),
            Wood => ("splinter", 0.86, 0.16, 0.78),
            Leaf | Sward => ("rustle", 0.76, 0.40, 0.68),
            Cloth => ("linen", 0.71, 0.49, 0.55),
            Fluid => ("splash", 0.78, 0.24, 0.72),
            Soil => ("clod", 0.76, 0.21, 0.65),
            Sand => ("grit", 0.87, 0.46, 0.64),
            Snow => ("powder", 0.88, 0.45, 0.59),
        },
        Cue::Place(s) => match s {
            Stone => ("masonry", 0.75, 0.16, 0.50),
            Glass | Crystal => ("pane", 0.69, 0.38, 0.47),
            Metal => ("ironset", 0.76, 0.32, 0.52),
            Cloth => ("linen", 0.59, 0.28, 0.40),
            Snow => ("powder", 0.64, 0.26, 0.39),
            Sand => ("grit", 0.65, 0.30, 0.48),
            Wood => ("plank", 0.76, 0.19, 0.47),
            Fluid => ("splash", 0.63, 0.28, 0.58),
            _ => ("settle", 0.72, 0.40, 0.54),
        },
        // The adventure bank has its own decoder entry points, timing and mix.
        Cue::Adventure(_) => return None,
        Cue::Voice(k) => {
            let name = match k {
                Kind::Mossback => "mossback",
                Kind::Tuftling => "tuftling",
                Kind::Stiltstrider => "stiltstrider",
                Kind::Glimmerfin => "glimmerfin",
                Kind::Lanternmoth => "lanternmoth",
                Kind::Gloam => "gloam",
                Kind::Shardback => "shardback",
                Kind::Thornling => "thornling",
                Kind::Cinderhound => "cinderhound",
                Kind::Colossus => "colossus",
                Kind::Bramblehart => "bramblehart",
                Kind::Frostfox => "frostfox",
                Kind::Sailwing => "sailwing",
                Kind::Ribbonray => "ribbonray",
                Kind::Thornback | Kind::Glasswing | Kind::Bellkeeper | Kind::Elderbloom | Kind::Sunspindle
                | Kind::Stormcrown | Kind::Moonwake | Kind::Kilnheart => return None,
                Kind::Drop | Kind::Arrow | Kind::Barb | Kind::Falling => return None,
            };
            // A great deal of scale comes from the balance of close
            // noises (twitching wings, breath, grit) and the animal's
            // voiced call. Tiny flock members should leave space.
            let (recorded, voice) = match k {
                Kind::Mossback => (0.28, 0.76),
                Kind::Bramblehart => (0.53, 0.57),
                Kind::Lanternmoth => (0.22, 0.12),
                Kind::Tuftling => (0.43, 0.11),
                Kind::Glimmerfin => (0.33, 0.09),
                Kind::Colossus => (1.01, 0.58),
                Kind::Gloam => (0.70, 0.40),
                Kind::Sailwing => (0.54, 0.15),
                Kind::Frostfox => (0.70, 0.28),
                _ if k.traits().hostile => (1.05, 0.25),
                _ => (0.77, 0.17),
            };
            (name, recorded, voice, if k.traits().hostile { 2.4 } else { 1.65 })
        }
        Cue::Dive => ("dive", 1.08, 0.44, 1.45),
        Cue::Surface => ("emerge", 0.95, 0.32, 1.35),
        Cue::Splash => ("splash", 0.84, 0.19, 1.15),
        Cue::Swim => ("swim", 0.81, 0.38, 0.80),
        Cue::Equip => ("equip", 0.53, 0.14, 0.49),
        Cue::Draw => ("draw", 0.61, 0.26, 0.84),
        Cue::Swing => ("blade", 0.41, 0.22, 0.24),
        Cue::Shot => ("bow", 0.89, 0.31, 0.70),
        Cue::Thunder => ("thunder", 1.28, 0.48, 6.50),
        Cue::Hinge => ("hinge", 0.76, 0.17, 1.04),
        Cue::Eat => ("eat", 0.74, 0.17, 1.10),
        Cue::Drink => ("drink", 0.72, 0.12, 1.22),
        Cue::Craft => ("craft", 0.63, 0.21, 0.82),
        Cue::Pick => ("pickup", 0.37, 0.22, 0.35),
        Cue::Click => ("click", 0.52, 0.42, 0.23),
        Cue::Quench => ("quench", 0.86, 0.32, 1.48),
        Cue::Snap => ("snap", 0.72, 0.14, 0.66),
        Cue::Land => ("land", 0.85, 0.19, 0.63),
        Cue::Slam => ("slam", 1.24, 0.61, 2.20),
        Cue::Tap => ("tap", 0.41, 0.11, 0.16),
        Cue::Satchel => ("inventory", 0.48, 0.06, 0.58),
        Cue::Slash => ("slash", 0.59, 0.18, 0.48),
        Cue::Warp => ("warp", 0.84, 0.23, 2.45),
        Cue::Hurt => ("hurt", 0.91, 0.21, 0.58),
        Cue::Fall => ("fall", 0.90, 0.46, 0.84),
        Cue::Fade => ("fade", 0.65, 0.28, 1.78),
        // Hit and death responses have their own timing and pitch contours.
        Cue::Wound(_) | Cue::Slain(_) | Cue::Chime(_) => return None,
    };
    Some(Patch { name, recorded, synth, seconds })
}

pub(super) fn takes(c: Cue, fallback: u32) -> u32 {
    let count = patch(c).map_or(0, |p| foley::count(p.name));
    // With only one recording, vary its supporting patch. Otherwise each
    // slot is a distinct performance, with a tighter cap on long rolls.
    let limit = match c {
        Cue::Step(_) => 12,
        Cue::Thunder => 3,
        _ => 6,
    };
    if count < 2 { fallback } else { count.min(limit) as u32 }
}

pub(super) fn layer(c: Cue, take: u32, sr: f32, bed: Vec<f32>) -> Vec<f32> {
    let Some(p) = patch(c) else { return bed };
    let count = foley::count(p.name);
    if count == 0 {
        return bed;
    }
    let Some(recording) = foley::samples(p.name, take as usize % count, sr) else { return bed };
    p.mix(bed, &recording, sr)
}

impl Patch {
    fn mix(self, mut bed: Vec<f32>, recording: &[f32], sr: f32) -> Vec<f32> {
        let n = recording.len().min((self.seconds * sr) as usize);
        if n < 2 || !recording[..n].iter().any(|x| x.abs() > 0.001) {
            return bed;
        }
        for v in &mut bed {
            *v *= self.synth;
        }
        bed.resize(n.max(bed.len()), 0.0);
        let release = (sr * if n < recording.len() { 0.055 } else { 0.012 }).min(n as f32 * 0.4);
        for (i, (out, &x)) in bed.iter_mut().zip(&recording[..n]).enumerate() {
            let fade = (i as f32 / (0.0007 * sr)).min((n - 1 - i) as f32 / release).min(1.0);
            *out += self.recorded * x * fade;
        }
        // Scale the whole take only on overs, preserving transient shape.
        let peak = bed.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if peak > 0.95 {
            for x in &mut bed {
                *x *= 0.95 / peak;
            }
        }
        bed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::synth;

    #[test]
    fn every_recorded_action_can_shuffle_distinct_performances() {
        for cue in synth::every_cue() {
            let Some(p) = patch(cue) else { continue };
            let count = foley::count(p.name);
            assert!(count >= 2, "{cue:?} needs alternatives in {}", p.name);
            assert_eq!(synth::takes(cue) as usize, count, "{cue:?} has unreachable takes");
        }
    }

    #[test]
    fn species_have_their_own_calls_and_keep_timed_combat_responses() {
        for kind in Kind::LIVING {
            let cue = Cue::Voice(kind);
            assert!(patch(Cue::Wound(kind)).is_none());
            assert!(patch(Cue::Slain(kind)).is_none());
            if synth::ENCOUNTERS.contains(&kind) {
                assert!(patch(cue).is_none());
                continue;
            }
            let p = patch(cue).unwrap();
            assert_eq!(p.name, format!("{kind:?}").to_lowercase());
            let count = foley::count(p.name);
            for i in 0..synth::takes(cue) {
                let wave = synth::render(cue, i, 48_000.0);
                assert!(wave.len() <= 48_000 * 3);
                let raw = foley::samples(p.name, i as usize % count, 48_000.0).unwrap();
                let dot: f32 = wave.iter().zip(&raw).map(|(x, y)| x * y).sum();
                let energy: f32 = raw.iter().take(wave.len()).map(|x| x * x).sum();
                assert!(dot > 0.55 * p.recorded * energy, "{kind:?} take {i} lost its recorded voice");
            }
        }
    }

    #[test]
    fn missing_or_silent_recordings_preserve_the_fallback() {
        let dry = vec![0.0, -0.5, 0.25, 0.0];
        for raw in [&[][..], &[0.0; 20]] {
            assert_eq!(patch(Cue::Dive).unwrap().mix(dry.clone(), raw, 48_000.0), dry);
        }
        assert_eq!(layer(Cue::Chime(2), 0, 48_000.0, dry.clone()), dry);
    }
}
