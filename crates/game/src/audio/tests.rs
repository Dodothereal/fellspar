//! Signal checks exercise the actual callback path with no host or audio device.
use super::*;
use fellspar_core::creature::Kind;

impl Audio {
    /// Drive the same stereo callback from an offscreen game clock. Preload
    /// all takes so startup timing cannot change the first few sounds.
    pub(crate) fn offscreen() -> (Self, impl FnMut(&mut [f32])) {
        let sr = 48_000.0;
        let dials = Arc::new(Dials::default());
        let (send, recv) = sync_channel(PENDING);
        let mut mixer = Mixer::new(sr, recv, dials.clone());
        mixer.composer = Composer::new(sr, 2026);
        let bank = Arc::new(synth::every_cue().into_iter().map(|cue| {
            let takes: Vec<Arc<[f32]>> = (0..synth::takes(cue)).map(|k| synth::render(cue, k, sr).into()).collect();
            (cue, OnceLock::from(takes))
        }).collect());
        let audio = Self {
            _stream: None, send, bank, dials, roll: 0x5EED, previous: None, foot: 1.0,
            rate: 1.0, sample_rate: sr, last_call: None,
        };
        (audio, move |out| mixer.fill(out, 2))
    }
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
    let mut m = Mixer::new(sr, recv, Arc::default());
    m.composer = Composer::new(sr, 77);
    set(&m.dials.volume, 1.0);
    (m, send)
}

fn realm(m: &Mixer, dimension: Dimension) {
    m.dials.dimension.store(dimension as u32, Ordering::Relaxed);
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
