//! Signal checks exercise the actual callback path with no host or audio device.
use super::*;
use fellspar_core::block::Sound;
use fellspar_core::creature::Kind;

#[test]
fn quiet_underwater_filters_reach_digital_silence() {
    let mut bus = Bus::new();
    bus.gain = 1.0;
    bus.filter(0.7, -0.5, 1.0);
    let mut direct = -0.5;
    for _ in 0..4096 {
        bus.filter(0.0, 0.0, 0.014);
        smooth(&mut direct, 0.0, 0.028);
    }
    assert_eq!(bus.lp, [0.0; 2]);
    assert_eq!(direct, 0.0);
}

impl Audio {
    /// Drive the same stereo callback from an offscreen game clock. Preload
    /// all takes so startup timing cannot change the first few sounds.
    pub(crate) fn offscreen() -> (Self, impl FnMut(&mut [f32])) {
        let sr = 48_000.0;
        let dials = Arc::new(Dials::new());
        let (send, recv) = sync_channel(PENDING);
        let mut mixer = Mixer::new(sr, recv, dials.clone());
        mixer.composer = Composer::new(sr, 2026);
        static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
        let bank = BANK.get_or_init(|| Arc::new(synth::every_cue().into_iter().map(|cue| (cue, OnceLock::from(load_takes(cue, sr)))).collect())).clone();
        let audio = Self {
            shuffles: FxHashMap::with_capacity_and_hasher(bank.len(), Default::default()),
            _stream: None,
            send,
            bank,
            dials,
            roll: 0x5EED,
            foot: 1.0,
            rate: 1.0,
            sample_rate: sr,
            last_call: None,
            last_drill: None,
        };
        (audio, move |out| mixer.fill(out, 2))
    }
}

#[test]
fn loaded_foley_is_audible_in_the_shared_bank() {
    let (audio, _mix) = Audio::offscreen();
    let bytes: usize = audio.bank.values().flat_map(|slot| slot.get().unwrap()).map(|samples| std::mem::size_of_val(&**samples)).sum();
    eprintln!("{} cues, {bytes} PCM bytes", audio.bank.len());
    assert!(bytes < 64 * 1024 * 1024, "one-shot bank uses {bytes} bytes");
    for (cue, slot) in audio.bank.iter() {
        let takes = slot.get().unwrap();
        assert!((1..=16).contains(&takes.len()));
        for (i, wave) in takes.iter().enumerate() {
            assert!(takes[..i].iter().all(|other| other != wave), "{cue:?} repeats take {i}");
        }
    }
    // Compare the actual preloaded PCM against independently decoded audio.
    // A synth-only fallback or an inaudible sample layer should fail here.
    for (cue, family) in [
        (Cue::Dive, "dive"),
        (Cue::Surface, "emerge"),
        (Cue::Swim, "swim"),
        (Cue::Step(Sound::Sward), "grass"),
        (Cue::Dig(Sound::Wood), "chop"),
        (Cue::Draw, "draw"),
        (Cue::Break(Sound::Glass), "shatter"),
        (Cue::Place(Sound::Wood), "plank"),
        (Cue::Equip, "equip"),
        (Cue::Swing, "blade"),
        (Cue::Shot, "bow"),
        (Cue::Hurt, "hurt"),
        (Cue::Warp, "warp"),
        (Cue::Slash, "slash"),
        (Cue::Satchel, "inventory"),
        (Cue::Break(Sound::Stone), "rubble"),
    ] {
        let takes = audio.bank[&cue].get().unwrap();
        let count = foley::count(family);
        assert!(count > 0, "missing {family} recordings");
        for (i, wave) in takes.iter().enumerate() {
            let source = foley::samples(family, i % count, audio.sample_rate).unwrap();
            let dot = wave.iter().zip(&source).map(|(x, y)| x * y).sum::<f32>();
            let source_power = source.iter().map(|x| x * x).sum::<f32>();
            let power = wave.iter().map(|x| x * x).sum::<f32>();
            let correlation = dot / (source_power * power).sqrt();
            assert!(correlation > 0.50, "{cue:?} take {i}: correlation {correlation}");
        }
    }
}

#[test]
fn interleaved_steps_play_every_take_without_boundary_repeats() {
    let (mut audio, _mix) = Audio::offscreen();
    let (send, recv) = sync_channel(PENDING);
    audio.send = send;
    let step = Cue::Step(Sound::Stone);
    let bank = audio.bank.clone();
    let takes = bank[&step].get().unwrap();
    let mut previous = None;
    for _ in 0..10 {
        let mut seen = vec![false; takes.len()];
        for _ in 0..takes.len() {
            audio.play(Cue::Dig(Sound::Soil), 1.0, 0.0, 1.0);
            recv.try_recv().unwrap();
            audio.play(step, 1.0, 0.0, 1.0);
            let v = recv.try_recv().unwrap();
            let i = takes.iter().position(|t| Arc::ptr_eq(t, &v.data)).unwrap();
            assert!(!seen[i]);
            assert_ne!(previous, Some(i));
            assert!((0.94..1.06).contains(&v.rate));
            previous = Some(i);
            seen[i] = true;
        }
    }
    for _ in 0..3 {
        audio.play(Cue::Chime(0), 1.0, 0.0, 1.5);
        assert_eq!(recv.try_recv().unwrap().rate, 1.5);
    }
}

#[test]
fn underwater_impacts_keep_their_body_but_lose_brightness() {
    // Measure both channels before the first room reflection. Subtract an
    // identical, voiceless scene to isolate the direct signal from the surf.
    let sr = 48_000.0;
    let (mut m, send) = offline(sr);
    let (mut reference, _send) = offline(sr);
    let mut out = vec![0.0f32; sr as usize * 2];
    for mixer in [&mut m, &mut reference] {
        set(&mixer.dials.under, 1.0);
        mixer.fill(&mut out, 2);
    }
    let tone = |hz: f32| -> Arc<[f32]> { (0..1920).map(|i| 0.10 * (i as f32 * std::f32::consts::TAU * hz / sr).sin()).collect() };
    for (hz, left, right) in [(150.0, 1.0, 0.0), (6000.0, 0.0, 1.0)] {
        send.try_send(Voice { data: tone(hz), at: 0.0, rate: 1.0, left, right, fade: None }).unwrap();
    }
    let mut bed = [0.0f32; 3840];
    reference.fill(&mut bed, 2);
    m.fill(&mut out[..bed.len()], 2);
    let rms = |ch: usize| (out.iter().zip(&bed).skip(640 + ch).step_by(2).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / 1600.0).sqrt();
    assert!((0.064..0.072).contains(&rms(0)));
    assert!((0.007..0.016).contains(&rms(1)));
}

#[test]
fn herds_leave_room_for_nearby_calls_and_combat() {
    let (mut audio, mut mix) = Audio::offscreen();
    // Observe the queue directly while the real callback drives the clock.
    let (send, recv) = sync_channel(PENDING);
    audio.send = send;
    audio.dials.frames.store(u32::MAX - 48_000, Ordering::Relaxed);
    audio.play(Cue::Voice(Kind::Ribbonray), 0.008, 0.0, 1.0);
    assert!(recv.try_recv().is_err());
    for _ in 0..100 {
        for kind in Kind::LIVING.into_iter().filter(|k| !k.traits().hostile) {
            audio.play(Cue::Voice(kind), 0.25, 0.0, 1.0);
        }
    }
    assert_eq!(recv.try_iter().count(), 1);
    for cue in [Cue::Voice(Kind::Gloam), Cue::Wound(Kind::Frostfox), Cue::Slain(Kind::Frostfox), Cue::Tap] {
        audio.play(cue, 1.0, 0.0, 1.0);
    }
    assert_eq!(recv.try_iter().count(), 4);
    let mut buffer = vec![0.0; 48_000 * 2];
    mix(&mut buffer);
    audio.play(Cue::Voice(Kind::Bramblehart), 0.6, 0.0, 1.0);
    assert!(recv.try_recv().is_err());
    mix(&mut buffer);
    audio.play(Cue::Voice(Kind::Sailwing), 0.05, 0.0, 1.0);
    assert!(recv.try_recv().is_err());
    audio.play(Cue::Voice(Kind::Bramblehart), 0.6, 0.0, 1.0);
    assert!(recv.try_recv().is_ok());
}

fn offline(sr: f32) -> (Mixer, SyncSender<Voice>) {
    let (send, recv) = sync_channel(PENDING);
    let mut m = Mixer::new(sr, recv, Arc::new(Dials::new()));
    m.composer = Composer::new(sr, 77);
    set(&m.dials.volume, 1.0);
    (m, send)
}

fn realm(m: &Mixer, dimension: Dimension) {
    m.dials.dimension.store(dimension as u32, Ordering::Relaxed);
}

#[test]
fn mix_sliders_isolate_foley_weather_and_music_including_reflections() {
    let render = |music, effects, ambience, legacy| {
        let (mut audio, mut mix) = Audio::offscreen();
        if legacy {
            audio.levels(0.5, music, false);
        } else {
            audio.mix_levels(0.5, music, effects, ambience, false);
        }
        audio.air(Air { rain: 0.8, cave: 0.7, ..Air::default() }, Mood::Danger);
        audio.play(Cue::Shot, 0.6, 0.2, 1.0);
        let mut out = vec![0.0; 48_000 * 2];
        mix(&mut out);
        out
    };
    let full = render(1.0, 1.0, 1.0, true);
    assert!(full == render(1.0, 1.0, 1.0, false));
    assert!(render(0.0, 0.0, 0.0, false).iter().all(|&s| s == 0.0));
    let fx = render(0.0, 1.0, 0.0, false);
    let air = render(0.0, 0.0, 1.0, false);
    let score = render(1.0, 0.0, 0.0, false);
    let balanced = render(1.0, 0.25, 0.75, false);
    for channel in [&fx, &air, &score] {
        assert!(channel.iter().any(|s| s.abs() > 0.001));
    }
    for i in 0..full.len() {
        assert!((full[i] - (fx[i] + air[i] + score[i])).abs() < 1e-6);
        assert!((balanced[i] - (fx[i] * 0.25 + air[i] * 0.75 + score[i])).abs() < 1e-6);
    }
}

#[test]
fn keeper_score_follows_music_levels_and_ignores_repeated_frame_updates() {
    let render = |keeper, music, effects, repeated| {
        let (mut audio, mut mix) = Audio::offscreen();
        audio.mix_levels(1.0, music, effects, 0.0, false);
        audio.air(Air { cave: 0.7, ..Air::default() }, Mood::Night);
        audio.encounter(keeper);
        let mut out = vec![0.0; 48_000 * 4];
        if repeated {
            for block in out.chunks_mut(1024) {
                audio.encounter(keeper);
                mix(block);
            }
        } else {
            mix(&mut out);
        }
        audio.levels(1.0, music, true);
        let mut tail = [0.0; 16_000];
        mix(&mut tail);
        assert!(tail[13_000..].iter().all(|&x| x == 0.0));
        out
    };
    let active = Some(Kind::Sunspindle);
    let full = render(active, 1.0, 0.0, false);
    assert!(full.iter().any(|x| x.abs() > 0.025));
    assert!(full == render(active, 1.0, 0.0, true));
    let quiet = render(active, 0.25, 0.0, false);
    assert!(full.iter().zip(quiet).all(|(&x, y)| (0.25 * x - y).abs() < 1e-6));
    // Both the dry motif and its reflections belong to music. Ordinary
    // hostiles must also leave the opening night rest alone.
    for silent in [render(active, 0.0, 1.0, true), render(Some(Kind::Gloam), 1.0, 1.0, true), render(None, 1.0, 1.0, false)] {
        assert!(silent.iter().all(|&v| v == 0.0));
    }
}

#[test]
fn adventure_bank_preserves_recording_speed_and_leaves_room_for_the_fleet() {
    let (mut audio, _mix) = Audio::offscreen();
    let (send, recv) = sync_channel(PENDING);
    audio.send = send;
    let mut bytes = 0;
    let mut count = 0;
    for cue in synth::every_cue() {
        if adventure_rate(cue, audio.sample_rate).is_none() { continue; }
        let takes = audio.bank[&cue].get().unwrap();
        bytes += takes.iter().map(|t| std::mem::size_of_val(&**t)).sum::<usize>();
        count += takes.len();
        audio.play(cue, 1.0, 0.0, 1.0);
        let voice = recv.try_recv().unwrap();
        let speed = voice.rate * audio.sample_rate / 32_000.0;
        if matches!(cue, Cue::Voice(_)) {
            assert!((0.964..1.036).contains(&speed));
        } else {
            assert!((speed - 1.0).abs() < 1e-5, "{cue:?} plays at {speed}");
        }
        assert_eq!(adventure_rate(cue, 22_050.0), Some(22_050.0));
    }
    // 43 performances plus a separate death response for each keeper take.
    assert_eq!(count, 59);
    assert!(bytes < 8 * 1024 * 1024, "adventure recordings use {bytes} bytes");
}

#[test]
fn crest_and_pickup_cut_through_the_defeat_and_score() {
    let render = |win, pick| {
        let (mut audio, mut mix) = Audio::offscreen();
        audio.dimension(Dimension::Cinder);
        audio.mix_levels(1.0, 1.0, 1.0, 0.0, false);
        audio.air(Air { cave: 0.9, ..Air::default() }, Mood::Danger);
        audio.encounter(Some(Kind::Kilnheart));
        let mut out = vec![0.0; 96_000];
        mix(&mut out);
        audio.encounter(None);
        audio.play(Cue::Wound(Kind::Kilnheart), 0.9, 0.3, 1.0);
        audio.play(Cue::Slain(Kind::Kilnheart), 0.9, 0.3, 1.0);
        if win { audio.play(Cue::Adventure(Adventure::Crest), 0.92, 0.0, 1.0); }
        mix(&mut out[..57_600]); // A drop can be collected after 600 ms.
        if pick { audio.play(Cue::Pick, 0.8, 0.0, 1.0); }
        mix(&mut out[57_600..]);
        out
    };
    let plain = render(false, false);
    let crest = render(true, false);
    let full = render(true, true);
    let change = |a: &[f32], b: &[f32], start: usize| {
        let sum = a[start..].iter().zip(&b[start..]).take(9600).map(|(x, y)| (x - y).powi(2)).sum::<f32>();
        (sum / 9600.0).sqrt()
    };
    assert!(change(&plain, &crest, 0) < 0.001);
    assert!(change(&plain, &crest, 36_480) > 0.024);
    assert!(change(&crest, &full, 57_600) > 0.012);
    assert!(full.iter().all(|x| x.is_finite() && x.abs() < 0.94));
}

#[test]
fn drill_cuts_do_not_stack_or_mute_combat_feedback() {
    let (mut audio, mut mix) = Audio::offscreen();
    let drill = Cue::Adventure(Adventure::Drill);
    let (send, recv) = sync_channel(PENDING);
    audio.send = send;
    let mut motors = Vec::new();
    let mut chip = vec![0.0; 2 * 10_560];
    for _ in 0..3 {
        for _ in 0..9 {
            audio.play(drill, 1.0, 0.0, 1.0);
        }
        let motor = recv.try_recv().unwrap();
        assert!(motors.iter().all(|other| !Arc::ptr_eq(other, &motor.data)));
        motors.push(motor.data);
        assert!(recv.try_recv().is_err());
        mix(&mut chip); // one 220 ms mining chip
        audio.play(drill, 1.0, 0.0, 1.0);
        assert!(recv.try_recv().is_err());
        audio.play(Cue::Voice(Kind::Kilnheart), 1.0, 0.0, 1.0);
        assert!(recv.try_recv().is_ok());
        mix(&mut chip);
    }
}

#[test]
fn ember_siege_prelude_continues_through_kilnhearts_arrival() {
    // The waves have no keeper entity or boss cues yet. Only the encounter
    // dial tells the composer this is a siege rather than an ordinary cave.
    const WAVES: usize = 48_000 * 3; // 1.5 seconds of interleaved stereo
    let render = |keeper, prelude: bool, music| {
        let (mut audio, mut mix) = Audio::offscreen();
        audio.dimension(Dimension::Cinder);
        audio.mix_levels(1.0, music, 0.0, 0.0, false);
        let air = Air { cave: 0.85, ..Air::default() };
        audio.air(air, if prelude { Mood::Deep } else { Mood::Danger });
        audio.encounter(keeper);
        let mut out = vec![0.0; WAVES * 2];
        if prelude {
            let (waves, boss) = out.split_at_mut(WAVES);
            for block in waves.chunks_mut(1024) {
                audio.encounter(keeper);
                mix(block);
            }
            audio.air(air, Mood::Danger);
            audio.encounter(keeper);
            mix(boss);
        } else {
            // Uninterrupted reference, with no subsequent dial updates.
            mix(&mut out);
        }
        out
    };
    let siege = Some(Kind::Kilnheart);
    let prelude = render(siege, true, 1.0);
    let ordinary = render(None, false, 1.0);
    assert!(prelude[..WAVES].iter().any(|x| x.abs() > 0.025));
    assert!(prelude[..WAVES].iter().zip(ordinary).any(|(x, y)| (x - y).abs() > 0.025));
    assert!(prelude == render(siege, false, 1.0));
    assert!(render(siege, true, 0.0).iter().all(|&v| v == 0.0));
}

#[test]
fn muting_active_effects_and_ambience_fades_their_tails_to_silence() {
    for (effects, ambience, end) in [(1.0, 0.0, 1300), (0.0, 1.0, 6200)] {
        let (mut audio, mut mix) = Audio::offscreen();
        audio.mix_levels(1.0, 0.0, effects, ambience, false);
        audio.air(Air { rain: 1.0, cave: 1.0, under: 1.0, ..Air::default() }, Mood::Day);
        let mut out = vec![0.0; 48_000 * 2];
        mix(&mut out);
        audio.play(Cue::Dive, 1.0, 0.0, 1.0);
        mix(&mut out[..9600]);
        audio.mix_levels(1.0, 0.0, 0.0, 0.0, false);
        mix(&mut out);
        assert!(out[..512].iter().any(|s| s.abs() > 0.0001));
        assert!(out[end..].iter().all(|&s| s == 0.0));
    }
}

#[test]
fn distinct_quiet_stereo_realms_fade_back_to_silence() {
    for sr in [8_000, 44_100, 48_000, 96_000, 192_000] {
        let (mut m, _send) = offline(sr as f32);
        let mut out = vec![0.0f32; sr * 2];
        m.fill(&mut out, 2);
        assert!(out.iter().all(|&s| s == 0.0));
        let mut previous = 0.0;
        for dimension in [Dimension::Cinder, Dimension::Aether, Dimension::Surface] {
            realm(&m, dimension);
            let mut max_jump = 0.0f32;
            let mut peak = 0.0f32;
            let mut energy = 0.0;
            let mut low = 0.0;
            let mut bass = 0.0;
            let mut side = 0.0;
            let mut dc = 0.0;
            let cutoff = 1.0 - (-std::f32::consts::TAU * 220.0 / sr as f32).exp();
            for second in 0..6 {
                m.fill(&mut out, 2);
                for frame in out.as_chunks::<2>().0 {
                    let (l, r) = (frame[0], frame[1]);
                    assert!(l.is_finite() && r.is_finite());
                    peak = peak.max(l.abs()).max(r.abs());
                    max_jump = max_jump.max((l - previous).abs());
                    previous = l;
                    low += (l - low) * cutoff;
                    if second >= 2 {
                        energy += l * l;
                        bass += low * low;
                        side += (l - r).powi(2);
                        dc += l;
                    }
                }
            }
            assert!(peak < 0.14 && max_jump < 0.10, "{dimension:?} at {sr} Hz, peak {peak}, jump {max_jump}");
            if dimension == Dimension::Surface {
                assert!(out.iter().all(|s| s.abs() < 1e-5), "stuck portal tail");
                continue;
            }
            let rms = (energy / (4 * sr) as f32).sqrt();
            let low_fraction = bass / energy;
            assert!((0.0015..0.024).contains(&rms), "{dimension:?} at {sr} Hz, RMS {rms}");
            assert!(dc.abs() / ((4 * sr) as f32) < 0.0015);
            assert!(side > energy * 0.01, "no stereo movement");
            if dimension == Dimension::Cinder {
                assert!(low_fraction > 0.48, "missing rumble at {sr} Hz, bass {low_fraction}");
            } else {
                assert!(low_fraction < 0.42, "missing high air at {sr} Hz, bass {low_fraction}");
            }
        }
    }
}

#[test]
fn island_wind_preserves_the_higher_resonances() {
    let (mut m, _send) = offline(48_000.0);
    realm(&m, Dimension::Aether);
    set(&m.dials.wind, 0.65);
    let mut out = vec![0.0f32; 48_000 * 2];
    let (mut low, mut bass, mut energy) = (0.0, 0.0, 0.0);
    for second in 0..8 {
        m.fill(&mut out, 2);
        for &v in out.iter().step_by(2) {
            low += (v - low) * 0.0284;
            if second >= 3 {
                bass += low * low;
                energy += v * v;
            }
        }
    }
    assert!(bass < energy * 0.45);
}

#[test]
fn callback_size_and_repeated_dimension_updates_do_not_change_the_score() {
    let (mut a, _sa) = offline(44_100.0);
    let (mut b, _sb) = offline(44_100.0);
    for m in [&a, &b] {
        set(&m.dials.music, 1.0);
        set(&m.dials.wind, 0.42);
        set(&m.dials.crickets, 0.6);
        m.dials.mood.store(Mood::Danger as u32, Ordering::Relaxed);
    }
    let mut x = [0.0f32; 1470];
    let mut y = x;
    for i in 0..720 {
        let dimension = [Dimension::Surface, Dimension::Cinder, Dimension::Aether, Dimension::Cinder][(i / 80) % 4];
        if i % 80 == 0 {
            realm(&a, dimension);
        }
        a.fill(&mut x, 2);
        for chunk in y.chunks_mut(254) {
            realm(&b, dimension);
            b.fill(chunk, 2);
        }
        assert_eq!(x, y);
        assert!(x.iter().all(|&v| v.is_finite() && v.abs() < 0.98));
    }
}

#[test]
fn volume_and_pause_ramp_dry_music_and_wet_tails_to_zero() {
    let (mut m, _send) = offline(48_000.0);
    set(&m.dials.music, 1.0);
    set(&m.dials.cave, 0.9);
    set(&m.dials.under, 0.9);
    m.dials.mood.store(Mood::Danger as u32, Ordering::Relaxed);
    let mut out = vec![0.0f32; 48_000 * 2];
    m.fill(&mut out, 2);
    assert!(out.iter().any(|s| s.abs() > 0.01));
    set(&m.dials.hush, 1.0);
    m.fill(&mut out, 2);
    assert!(out[..1000].iter().any(|s| s.abs() > 0.001));
    assert!(out[14_000..].iter().all(|&v| v == 0.0));
    set(&m.dials.hush, 0.0);
    m.fill(&mut out, 2);
    assert!(out.iter().any(|s| s.abs() > 0.01));
    set(&m.dials.volume, 0.0);
    m.fill(&mut out, 2);
    assert!(out[1500..].iter().all(|&v| v == 0.0));
}

#[test]
fn voice_storm_is_bounded_and_stereo_linked() {
    let (mut m, send) = offline(48_000.0);
    let wave: Arc<[f32]> = synth::render(Cue::Slam, 0, m.sr).into();
    let voice = |rate| Voice { data: wave.clone(), at: 0.0, rate, left: 1.0, right: 0.5, fade: None };
    for _ in 0..PENDING {
        send.try_send(voice(1.0)).unwrap();
    }
    assert!(send.try_send(voice(1.0)).is_err());
    let mut out = [0.0f32; 512];
    m.fill(&mut out, 2);
    assert_eq!(m.voices.len(), 1);
    let capacity = m.voices.capacity();
    let mut peak = 0.0f32;
    for burst in 0..48 {
        for i in 0..PENDING {
            send.try_send(voice(0.9 + 0.003 * i as f32)).unwrap();
        }
        m.fill(&mut out, 2);
        assert!(m.voices.len() <= VOICES + TAILS);
        assert_eq!(m.voices.capacity(), capacity);
        for frame in out.as_chunks::<2>().0 {
            peak = peak.max(frame[0].abs());
            assert!(frame[0].abs() < 0.971 && frame[1].abs() < 0.971);
            // The first room reflection arrives at 41.3 ms. Until then
            // the dry sound's exact 2:1 pan should survive the limiter.
            if burst < 6 {
                assert!((frame[0] * 0.5 - frame[1]).abs() < 1e-5);
            }
        }
    }
    assert!(peak > 0.94);
}

#[test]
fn native_pcm_formats_preserve_both_polarities_and_silence() {
    fn check<T: SizedSample + FromSample<f32>>() {
        let (mut m, send) = offline(48_000.0);
        let mut out = [T::EQUILIBRIUM; 1024];
        m.fill(&mut out, 1);
        assert!(out.iter().all(|&s| s == T::EQUILIBRIUM));
        send.try_send(Voice { data: synth::render(Cue::Tap, 0, m.sr).into(), at: 0.0, rate: 1.0, left: 1.0, right: 0.5, fade: None }).unwrap();
        m.fill(&mut out, 1);
        assert!(out.iter().any(|&s| s > T::EQUILIBRIUM));
        assert!(out.iter().any(|&s| s < T::EQUILIBRIUM));
    }
    check::<f32>();
    check::<f64>();
    check::<i8>();
    check::<i16>();
    check::<cpal::I24>();
    check::<i32>();
    check::<i64>();
    check::<u8>();
    check::<u16>();
    check::<cpal::U24>();
    check::<u32>();
    check::<u64>();
}

#[test]
fn multichannel_leaves_surround_channels_silent() {
    let (mut m, _send) = offline(48_000.0);
    let mut unsigned = [0u16; 6 * 256];
    m.fill(&mut unsigned, 6);
    assert!(unsigned.iter().all(|&s| s == 32768));
    realm(&m, Dimension::Aether);
    for _ in 0..400 {
        m.fill(&mut unsigned, 6);
    }
    assert!(unsigned.as_chunks::<6>().0.iter().all(|s| s[2..] == [32768; 4]));
    assert!(unsigned.iter().any(|&s| s != 32768));
    assert!(unsigned.as_chunks::<6>().0.iter().any(|s| s[0] != s[1]));
}

/// Replay the existing audio engine at actual callback granularity without a
/// host or output device. Hash every sample bit; time buffer production itself.
#[test]
#[ignore = "deterministic native audio performance trace"]
fn recorded_audio_callback() {
    use std::{hint::black_box,time::Instant};
    fn fold(h:&mut u64, x:f32) { *h=(*h^u64::from(x.to_bits())).wrapping_mul(1099511628211); }
    let sr=48_000.;
    let start=Instant::now();
    let (mut audio,mut callback)=Audio::offscreen();
    let bank_ms=start.elapsed().as_secs_f64()*1000.;
    let mut bank=14695981039346656037u64;
    let mut samples=0;
    for c in synth::every_cue() {
        for take in audio.bank[&c].get().unwrap() {
            for &x in take.iter() { fold(&mut bank,x);samples+=1; }
        }
    }
    let mut overall=14695981039346656037u64;
    let mut timings=Vec::new();
    let n=512;
    let mut out=vec![0.0f32;n*2];
    let cues=[Cue::Step(Sound::Sward),Cue::Dig(Sound::Wood),Cue::Dive,Cue::Swing,Cue::Thunder,Cue::Swim,Cue::Voice(Kind::Bramblehart),Cue::Break(Sound::Stone),Cue::Place(Sound::Wood),Cue::Equip,Cue::Surface];
    for (realm,d) in [Dimension::Surface,Dimension::Cinder,Dimension::Aether,Dimension::Surface].into_iter().enumerate() {
        audio.dimension(d);
        let mut h=14695981039346656037u64;
        for i in 0..1800 {
            let t=i as f32*n as f32/sr;
            let air=Air {wind:0.6+0.2*(t*0.2).sin(),rain:0.6+0.2*(t*0.6).cos(),shore:0.8,forest:0.7,cave:(0.6*(t*0.43).sin()).max(0.),under:if i<700 {0.} else if i<1300 {1.} else {0.}, crickets:0.5};
            let mood=if i<400 {Mood::Day} else if i<800 {Mood::Night} else if i<1200 {Mood::Deep} else {Mood::Danger};
            audio.air(air,mood);
            audio.mix_levels(0.7,0.6,0.8,0.8,(1500..1550).contains(&i));
            if i%11==0 {
                audio.play(cues[(i/11+realm)%cues.len()],0.65, (t*1.1).sin(),0.93+(t*0.9).cos()*0.1);
            }
            if i%130==0 {
                for (j,&c) in cues.iter().enumerate() { audio.play(c,0.45+0.02*j as f32,0.1*j as f32-0.5,1.); }
            }
            let start=Instant::now(); callback(black_box(&mut out)); timings.push(start.elapsed().as_secs_f64()*1e6);
            for &x in &out { assert!(x.is_finite());fold(&mut h,x);fold(&mut overall,x); }
        }
        println!("AUDIO_REALM,{realm},{h:016x}");
    }
    timings.sort_by(f64::total_cmp);
    let elapsed=timings.iter().sum::<f64>()/1000.;
    println!("AUDIO_TRACE,bank_ms={bank_ms:.3},bank_samples={samples},bank_hash={bank:016x},callbacks={},samples={},hash={overall:016x},total_ms={elapsed:.3},p50_us={:.3},p99_us={:.3},p999_us={:.3}",timings.len(),timings.len()*n*2,timings[timings.len()/2],timings[timings.len()*99/100],timings[timings.len()*999/1000]);
}
