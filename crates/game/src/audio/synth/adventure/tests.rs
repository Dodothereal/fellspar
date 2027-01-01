use super::*;
use crate::audio::synth::{ENCOUNTERS, every_cue, render, takes};

fn rms(wave: &[f32]) -> f32 {
    (wave.iter().map(|x| x * x).sum::<f32>() / wave.len() as f32).sqrt()
}

// Compare directly with the decoded take, before any filtering or support.
// Use only the excerpt that actually plays, including its release.
fn correlation(mix: &[f32], source: &[f32]) -> f32 {
    let n = mix.len().min(source.len());
    let dot = mix.iter().zip(source).map(|(x, y)| x * y).sum::<f32>();
    dot / (n as f32 * rms(&mix[..n]) * rms(&source[..n]))
}

#[test]
fn recorded_keeper_performances_lead_the_warning_and_return_in_the_final_breath() {
    for k in ENCOUNTERS {
        let cue = Cue::Voice(k);
        let (name, entry, _, speed, _) = call(k).unwrap();
        assert_eq!(name, format!("{k:?}").to_lowercase());
        assert_eq!(count(name), 2);
        assert_eq!(takes(cue), 2);
        for sr in [8_000.0, 32_000.0, 48_000.0] {
            for (i, start) in entry.into_iter().enumerate() {
                let wave = render(cue, i as u32, sr);
                let rate = sr / speed;
                let raw = samples(name, i, rate).unwrap();
                let r = correlation(&wave, &raw[(start * rate) as usize..]);
                assert!(r > 0.66, "{cue:?} take {i} at {sr} Hz lost its recording ({r})");
                assert!(wave.iter().all(|v| v.abs() < 0.67));
                let end = render(Cue::Slain(k), i as u32, sr);
                let rate = sr / (speed * 0.82);
                let raw = samples(name, i, rate).unwrap();
                let r = correlation(&end[(0.126 * sr) as usize..], &raw[((start + 0.18) * rate) as usize..]);
                assert!(r > 0.24, "{k:?} take {i} at {sr} Hz lost its final breath ({r})");
            }
        }
    }
}

#[test]
fn every_adventure_effect_uses_each_approved_take() {
    let bank = every_cue();
    let mut names = Vec::new();
    for effect in Adventure::ALL {
        let cue = Cue::Adventure(effect);
        let (name, _, speed, _) = effect.patch();
        assert!(!names.contains(&name));
        names.push(name);
        assert_eq!(bank.iter().filter(|&&c| c == cue).count(), 1);
        assert_eq!(count(name), if effect == Adventure::Drill { 3 } else { 2 });
        assert_eq!(takes(cue) as usize, count(name));
        for sr in [32_000.0, 48_000.0] {
            for i in 0..count(name) {
                let wave = render(cue, i as u32, sr);
                let raw = samples(name, i, sr / speed).unwrap();
                let start = if effect == Adventure::Crest { (0.36 * sr) as usize } else { 0 };
                let r = correlation(&wave[start..], &raw);
                assert!(r > 0.57, "{cue:?} take {i} at {sr} Hz lost its recording ({r})");
                assert!(rms(&wave[start..start + (0.025 * sr) as usize]) > 0.025, "{cue:?} take {i} has a late onset");
                assert!(wave.iter().all(|x| x.abs() < 0.67));
            }
        }
    }
}

#[test]
fn crest_leaves_space_for_the_hit_then_resolves_to_d_major() {
    let cue = Cue::Adventure(Adventure::Crest);
    for take in 0..takes(cue) {
        let wave = render(cue, take, 48_000.0);
        assert!(wave[..16_800].iter().all(|x| x.abs() < 0.001));
        let chord = &wave[37_440..47_040];
        for hz in [369.99, 440.0, 587.33] {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, sample) in chord.iter().enumerate() {
                let phase = i as f32 * hz / 48_000.0;
                a += sample * sine(phase);
                b += sample * sine(phase + 0.25);
            }
            assert!(a.hypot(b) / chord.len() as f32 > 0.014, "take {take} lost {hz} Hz");
        }
    }
}
