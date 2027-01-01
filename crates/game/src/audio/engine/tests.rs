use super::*;

fn state(kind: VehicleKind) -> Drive {
    Drive {
        kind,
        gear: 2,
        boost: true,
        inside: false,
        revs: 0.72,
        power: 0.82,
        speed: 0.63,
        slide: 0.24,
        contact: 1.0,
        loose: 0.75,
    }
}

#[test]
fn continuous_motors_crossfade_and_stop_at_every_output_rate() {
    for rate in [8000, 44100, 48000, 96000] {
        let mut engine = Motor::default();
        for kind in VehicleKind::ALL {
            let mut out = vec![[0.0; 2]; rate / 3];
            let drive = state(kind);
            let restored = Drive::unpack(drive.pack()).unwrap();
            assert_eq!(restored.kind, kind);
            assert_eq!(restored.gear, drive.gear);
            assert!((drive.slide - restored.slide).abs() < 0.003);
            assert!(restored.boost && !restored.inside);
            engine.mix(&mut out, rate as f32, drive.pack());
            assert!(out.iter().flatten().all(|v| v.is_finite() && v.abs() < 1.0));
            assert!(out.iter().flatten().any(|v| v.abs() > 0.03));
            assert!(out.iter().any(|v| (v[1] - v[0]).abs() > 0.0004));
        }
        let mut silence = vec![[0.0; 2]; rate / 4];
        engine.mix(&mut silence, rate as f32, 0);
        assert!(silence[rate / 8..].iter().flatten().all(|&v| v == 0.0));
    }
}

#[test]
fn long_loops_are_continuous_across_odd_callback_sizes() {
    let mut a = Motor::default();
    let mut b = Motor::default();
    let bytes = a.tracks.iter().map(|t| std::mem::size_of_val(&**t)).sum::<usize>();
    assert!(bytes < 10 * 1024 * 1024);
    for kind in VehicleKind::ALL {
        let drive = state(kind).pack();
        let mut first = vec![[0.0; 2]; 44100 * 8];
        let mut second = first.clone();
        a.mix(&mut first, 44100.0, drive);
        for block in second.chunks_mut(347) {
            b.mix(block, 44100.0, drive);
        }
        assert!(first == second, "{kind:?} restarts at a callback boundary");
        let loudness: Vec<_> = first[4410..]
            .as_chunks::<11025>()
            .0
            .iter()
            .map(|w| (w.iter().map(|s| s[0] * s[0]).sum::<f32>() / w.len() as f32).sqrt())
            .collect();
        assert!(
            loudness.iter().all(|x| (0.015..0.118).contains(x)),
            "{kind:?}: {loudness:?}"
        );
    }
}

#[test]
fn loose_ground_skid_ground_effect_and_afterburner_obey_the_scene() {
    let mut d = state(VehicleKind::Roadster);
    let gravel = mix_targets(d);
    d.loose = 0.0;
    let road = mix_targets(d);
    assert!(gravel[13].level > 0.0 && road[13].level == 0.0 && gravel[14].level < road[14].level);
    d.contact = 0.0;
    assert!(mix_targets(d)[12..15].iter().all(|t| t.level == 0.0));
    d.kind = VehicleKind::Kestrel;
    assert_eq!(mix_targets(d)[11].level, 0.0);
    d.contact = 1.0;
    assert!(mix_targets(d)[11].level > 0.0);
    d.kind = VehicleKind::Falcon;
    let burn = mix_targets(d)[8].level;
    d.boost = false;
    assert!(burn > mix_targets(d)[8].level * 2.0);
}

#[test]
fn every_action_has_its_own_recording_and_all_variants_are_reachable() {
    for effect in VehicleSound::all() {
        let cue = Cue::Vehicle(effect);
        assert!((1..=4).contains(&effect.takes()), "{effect:?}");
        assert_eq!(effect.takes(), super::super::synth::takes(cue));
        for n in 0..effect.takes() {
            assert_eq!(effect.render(n, 44100.0), super::super::synth::render(cue, n, 44100.0));
        }
    }
}
