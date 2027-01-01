use super::*;

#[test]
fn shared_clock_rooms_match_three_independent_delay_networks_bit_for_bit() {
    use glam::Vec4;
    for sr in [8_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let mut reference = std::array::from_fn::<_, 3, _>(|_| Room::new(sr));
        let mut packed = MixerRoom::new(sr);
        let mut rng = Rng(5822);
        for i in 0..120_000 {
            let input = |rng: &mut Rng| {
                if i < 30_000 || i % 3671 == 0 {
                    rng.f() - 0.5
                } else {
                    0.0
                }
            };
            let l = Vec4::new(input(&mut rng), input(&mut rng), input(&mut rng), 0.0);
            let r = Vec4::new(input(&mut rng), input(&mut rng), input(&mut rng), 0.0);
            let decay = 0.80 + 0.08 * rng.f();
            let (out_l, out_r) = packed.run(l, r, decay);
            for k in 0..3 {
                let (a, b) = reference[k].run(l[k], r[k], decay);
                assert_eq!((out_l[k].to_bits(), out_r[k].to_bits()), (a.to_bits(), b.to_bits()));
            }
            assert_eq!((out_l.w, out_r.w), (0.0, 0.0));
        }
    }
}

fn advance(c: &mut Composer, seconds: f32) -> f32 {
    let mut peak = 0.0_f32;
    for _ in 0..(seconds * c.sr) as usize {
        let (l, r) = c.next();
        assert!(l.is_finite() && r.is_finite());
        peak = peak.max(l.abs()).max(r.abs());
    }
    peak
}

fn lead(c: &Composer) -> &str {
    c.streams[c.lead.unwrap()].track.name
}

#[test]
fn geography_and_time_select_distinct_music() {
    use Dimension::*;
    for (m, d, rain, shore, cold, expected) in [
        (Mood::Day, Surface, 0.0, 0.0, false, Scene::Day),
        (Mood::Day, Surface, 0.0, 0.8, false, Scene::Shore),
        (Mood::Day, Surface, 0.0, 0.0, true, Scene::Snow),
        (Mood::Night, Surface, 0.5, 0.0, false, Scene::Rain),
        (Mood::Night, Surface, 0.0, 0.0, false, Scene::Night),
        (Mood::Deep, Surface, 0.9, 0.8, true, Scene::Deep),
        (Mood::Day, Cinder, 0.0, 0.0, false, Scene::Cinder),
        (Mood::Night, Aether, 0.0, 0.0, true, Scene::Aether),
        (Mood::Danger, Aether, 0.8, 0.0, false, Scene::Peril),
    ] {
        let air = Air {
            rain,
            shore,
            ..Air::default()
        };
        assert!(Scene::landscape(m, d, air, cold) == expected);
    }
}

#[test]
fn brief_caves_do_not_interrupt_and_a_longer_visit_resumes_the_same_phrase() {
    let mut c = Composer::new(48_000.0, 95);
    let mut reference = Composer::new(48_000.0, 95);
    advance(&mut c, 5.0);
    advance(&mut reference, 5.0);
    let first = c.lead.unwrap();
    c.request(Scene::Deep);
    for _ in 0..48_000 * 4 {
        assert_eq!(c.next(), reference.next());
    }
    c.request(Scene::Day);
    assert_eq!(c.next(), reference.next());
    c.request(Scene::Deep);
    advance(&mut c, 10.0);
    assert_ne!(c.lead.unwrap(), first);
    assert_eq!(c.audible.count_ones(), 1);
    // Compare the dry decoder positions across an arbitrarily long rest.
    let cursor = c.streams[first].source_time();
    assert!(cursor > 14.0);
    advance(&mut c, 2.0);
    assert_eq!(c.streams[first].source_time(), cursor);
    c.request(Scene::Day);
    advance(&mut c, 9.0);
    assert_eq!(c.lead, Some(first));
    assert_eq!(c.streams.len(), 2);
    assert!((c.streams[first].source_time() - cursor - 3.5).abs() < 0.01);
}

#[test]
fn foreground_wins_over_the_landscape_but_never_leaks_into_the_menu() {
    let mut c = Composer::new(44_100.0, 95);
    c.journey = Some(&world::HARBOR);
    c.encounter = Some(&world::PERIL);
    let context = |c: &mut Composer, title| c.listen(Mood::Night, Dimension::Aether, Air::default(), title, false);
    context(&mut c, false);
    assert!(advance(&mut c, 1.0) > 0.01);
    assert_eq!(lead(&c), world::PERIL.name);
    c.encounter = None;
    context(&mut c, false);
    advance(&mut c, 1.0);
    assert_eq!(lead(&c), world::HARBOR.name);
    context(&mut c, true);
    advance(&mut c, 4.0);
    assert_eq!(lead(&c), world::TITLE.name);
    assert_eq!(c.audible.count_ones(), 1);
}

#[test]
fn long_rests_count_down_at_studio_rates_and_peril_can_interrupt_them() {
    let mut c = Composer::new(192_000.0, 77);
    c.current = Some(Scene::Day);
    c.rest = 120 * 192_000;
    for _ in 0..1024 {
        c.next();
    }
    assert_eq!(c.rest, 120 * 192_000 - 1024);
    c.request(Scene::Peril);
    assert!(advance(&mut c, 0.8) > 0.01);
    assert_eq!(lead(&c), world::PERIL.name);
}

#[test]
fn interrupted_playlists_shuffle_only_at_the_end_of_a_piece() {
    let mut c = Composer::new(8000.0, 77);
    assert!(advance(&mut c, 7.0) > 0.005);
    let first = c.lead;
    for i in 0..4800 {
        c.request(if i % 2 == 0 { Scene::Day } else { Scene::Shore });
        c.next();
    }
    c.request(Scene::Day);
    assert_eq!(c.lead, first);
    // Exercise genuine MP3 end-of-stream, then the shuffle and rest.
    let mut elapsed = 0;
    while c.lead.is_some() && elapsed < 170 {
        advance(&mut c, 1.0);
        elapsed += 1;
    }
    assert!((140..=164).contains(&elapsed));
    assert!(c.lead.is_none());
    assert_eq!(c.audible, 0);
    assert!(c.rest > 0);
    advance(&mut c, 40.0);
    assert!(c.lead.is_some() && c.lead != first);
    assert_eq!(c.streams.len(), 2);
}

#[test]
fn all_output_rates_preserve_real_time_and_continuity() {
    for rate in [8000, 22050, 44100, 48000, 96000, 192000] {
        let mut c = Composer::new(rate as f32, 123);
        c.request(Scene::Title);
        let mut head = 0;
        let mut peak = 0.0_f32;
        for i in 0..rate * 4 {
            let (l, r) = c.next();
            if l.abs() > 0.005 && head == 0 {
                head = i;
            }
            peak = peak.max(l.abs()).max(r.abs());
        }
        let seconds = head as f32 / rate as f32;
        assert!(
            (1.5..1.9).contains(&seconds),
            "title starts after {seconds}s at {rate} Hz"
        );
        assert!((0.035..0.98).contains(&peak));
    }
}

#[test]
fn the_needle_has_an_independent_clock_and_cannot_swell_on_exit() {
    let mut c = Composer::new(44_100.0, 60);
    let listen = |c: &mut Composer| c.listen(Mood::Day, Dimension::Aether, Air::default(), false, false);
    listen(&mut c);
    advance(&mut c, 6.0);
    let score = c.lead.unwrap();
    let song = &world::AETHER;
    c.record = Some((song, [0.8, 0.6]));
    listen(&mut c);
    assert!(advance(&mut c, 0.7) > 0.005);
    let disc = c.lead.unwrap();
    assert_ne!(score, disc);
    assert!((c.streams[disc].source_time() - 0.7).abs() < 0.001);
    let old = c.streams[score].source_time();
    assert!(old > 4.0);
    c.record = Some((song, [0.0; 2]));
    listen(&mut c);
    advance(&mut c, 0.2);
    assert_eq!(advance(&mut c, 0.5), 0.0);
    c.record = None;
    listen(&mut c);
    advance(&mut c, 0.1);
    assert_eq!(c.streams[disc].balance, Some([0.0; 2]));
    assert_eq!(c.lead.unwrap(), score);
    advance(&mut c, 1.0);
    assert!((c.streams[score].source_time() - (old + 1.1)).abs() < 0.002);
    c.record = Some((song, [1.0; 2]));
    listen(&mut c);
    advance(&mut c, 0.2);
    assert!((c.streams[disc].source_time() - 0.2).abs() < 0.001);
    c.encounter = Some(&world::PERIL);
    listen(&mut c);
    advance(&mut c, 0.7);
    assert_eq!(lead(&c), world::PERIL.name);
}
