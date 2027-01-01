use super::*;
use crate::{block::id, creature::{FlowField, step_all, tests::scene}, physics::tests::stage, worldgen::ruins::Ruin};

fn hits(deeds: &[Deed]) -> usize {
    deeds.iter().filter(|d| matches!(d, Deed::Strike { .. })).count()
}

#[test]
fn every_keeper_telegraphs_recovers_and_changes_its_pattern() {
    let w = stage(1);
    let flow = FlowField::default();
    let mut seen = Vec::new();
    for kind in Ruin::ADVENTURES.into_iter().filter_map(Ruin::keeper) {
        let home = DVec3::new(0.5, 0.0, 0.5);
        let mut cast = vec![Creature::new(kind, home, 72)];
        let mut attacks = Vec::new();
        let mut warnings = 0;
        let mut rests = 0;
        let mut last = Beat::Stalk;
        for tick in 0..810 {
            if tick == 390 { cast[0].health *= 0.4; }
            let p = if tick < 320 { home + 3.0 * DVec3::X } else { home + 6.5 * DVec3::Z };
            let acts = step_all(&mut cast, &scene(&w, p, &flow, tick));
            let c = &cast[0];
            let d = c.vigil.as_ref().unwrap();
            assert!(c.pos.is_finite() && c.vel.is_finite() && !c.dead);
            assert!((c.pos - home).with_y(0.0).length() <= 8.001);
            assert!(c.pos.y >= -1e-4 && c.pos.y < 3.1, "{kind:?} at {:?}", c.pos);
            let mut marks = 0;
            d.marks(0.5, |m| {
                marks += 1;
                match m {
                    Mark::Line { a, b, half } => assert!(a.is_finite() && b.is_finite() && half > 0.0),
                    Mark::Ring { at, inner, outer } => assert!(at.is_finite() && inner >= 0.0 && outer > inner),
                }
            });
            assert_eq!(marks > 0, matches!(d.beat, Beat::Tell | Beat::Strike));
            if d.beat == Beat::Tell && last != Beat::Tell {
                assert!(acts.iter().any(|a| matches!(a, Deed::Voice { kind: k, .. } if *k == kind)));
                warnings += 1;
                if !attacks.contains(&d.attack) { attacks.push(d.attack); }
                if !seen.contains(&d.attack) { seen.push(d.attack); }
            }
            if d.beat == Beat::Recover && last == Beat::Strike { rests += 1; }
            if acts.iter().any(|a| matches!(a, Deed::Strike { .. } | Deed::Volley { .. })) {
                assert_eq!(d.beat, Beat::Strike);
            }
            if d.beat == Beat::Strike && last != Beat::Strike { assert_eq!(last, Beat::Tell); }
            last = d.beat;
        }
        assert!(warnings > 6 && rests > 5 && attacks.len() >= 2, "{kind:?} {attacks:?}");
        assert_eq!(cast[0].vigil.as_ref().unwrap().fury(), 1.0);
    }
    assert!(seen.len() >= 14, "{seen:?}");
}

#[test]
fn two_ripples_each_land_once_even_when_the_first_is_still_in_reach() {
    let w = stage(1);
    let flow = FlowField::default();
    let mut c = Creature::new(Kind::Stormcrown, DVec3::ZERO, 44);
    let mut d = c.vigil.take().unwrap();
    d.attack = Attack::Squall;
    d.begin(Beat::Strike, 43);
    for (height, expected) in [(0.0, vec![14, 29]), (0.65, vec![])] {
        let mut wave = d.clone();
        let mut arrived = Vec::new();
        for t in 0..43 {
            wave.age = t;
            let mut deeds = Vec::new();
            wave.attack(&mut c, &scene(&w, DVec3::new(8.0, height, 0.0), &flow, t.into()), &mut deeds);
            if hits(&deeds) > 0 { arrived.push(t); }
            if t == 14 {
                // Reload between the leading and trailing edges of the wave.
                wave = serde_json::from_slice(&serde_json::to_vec(&wave).unwrap()).unwrap();
            }
        }
        assert_eq!(arrived, expected);
    }
}

#[test]
fn jump_cue_leads_the_first_damaging_edge_even_during_the_tell() {
    let w = stage(1);
    let flow = FlowField::default();
    for (attack, radius, arrivals) in [
        (Attack::Toll, 1.1, &[0][..]),
        (Attack::Toll, 2.5, &[3]),
        (Attack::Squall, 2.5, &[3, 18]),
        (Attack::Squall, 8.0, &[14, 29]),
        (Attack::Undertow, 14.0, &[3]),
        (Attack::Undertow, 15.4, &[0]),
        (Attack::Undertow, 17.0, &[]),
        (Attack::Toll, 18.0, &[]),
    ] {
        let mut c = Creature::new(Kind::Bellkeeper, DVec3::ZERO, 11);
        let mut d = c.vigil.take().unwrap();
        d.attack = attack;
        let (lead, strike, _) = attack.timing();
        let p = DVec3::X * radius;
        d.begin(Beat::Tell, lead);
        let mut cues = Vec::new();
        let mut hits_at = Vec::new();
        let mut previous = false;
        for tick in -i32::from(lead)..i32::from(strike) {
            if tick == 0 { d.begin(Beat::Strike, strike); }
            let jump = d.evade(p) == Some("Jump");
            if jump && !previous { cues.push(tick); }
            previous = jump;
            assert_eq!(d.evade(p + DVec3::Y * 0.65), None);
            let mut deeds = Vec::new();
            d.attack(&mut c, &scene(&w, p, &flow, 0), &mut deeds);
            if hits(&deeds) > 0 { hits_at.push(tick); }
            d.age += 1;
        }
        assert_eq!(hits_at, arrivals, "{attack:?} at {radius}");
        let expected = arrivals.iter().map(|t| t - 5).collect::<Vec<_>>();
        assert_eq!(cues, expected, "{attack:?} at {radius}");
    }
}

#[test]
fn volley_warning_matches_a_grazing_projectile() {
    let w = stage(1);
    let flow = FlowField::default();
    let home = DVec3::new(0.5, 0.0, 0.5);
    for (kind, attack) in [
        (Kind::Thornback, Attack::Quills),
        (Kind::Glasswing, Attack::Shards),
        (Kind::Elderbloom, Attack::Spores),
    ] {
        let mut c = Creature::new(kind, home, 42);
        let mut d = c.vigil.take().unwrap();
        let target = home + DVec3::X * 8.0;
        d.advance(&mut c, &scene(&w, target, &flow, 0), &mut Vec::new());
        d.attack = attack;
        for (dz, danger) in [(0.44, true), (0.46, false)] {
            let p = target + DVec3::Z * dz;
            let mut live = d.clone();
            let mut deeds = Vec::new();
            live.advance(&mut c, &scene(&w, p, &flow, 1), &mut deeds);
            live.attack(&mut c, &scene(&w, p, &flow, 1), &mut deeds);
            let mut shots = deeds.iter().filter_map(|deed| {
                let Deed::Volley { from, vel, .. } = *deed else { return None };
                Some(Creature { vel, ..Creature::new(Kind::Barb, from, 42) })
            }).collect::<Vec<_>>();
            let landed = (2..16).any(|t| hits(&step_all(&mut shots, &scene(&w, p, &flow, t))) > 0);
            assert_eq!(landed, danger, "{attack:?} at {dz}");
            assert_eq!(d.evade(p), landed.then_some("Dodge"), "{attack:?} at {dz}");
        }
    }
}

#[test]
fn moving_out_of_a_locked_strike_or_taking_cover_prevents_damage() {
    let mut w = stage(1);
    let flow = FlowField::default();
    let mut c = Creature::new(Kind::Bellkeeper, DVec3::new(0.5, 0.0, 0.5), 14);
    let mut d = c.vigil.take().unwrap();
    let target = DVec3::new(4.5, 0.0, 0.5);
    d.index = 1;
    d.advance(&mut c, &scene(&w, target, &flow, 1), &mut Vec::new());
    assert_eq!(d.attack, Attack::Hammer);
    let mut copy = d.clone();
    d.advance(&mut c, &scene(&w, target + DVec3::Z * 4.0, &flow, 2), &mut Vec::new());
    assert_eq!(d.target, target);
    let mut deeds = Vec::new();
    d.attack(&mut c, &scene(&w, target + DVec3::Z * 4.0, &flow, 3), &mut deeds);
    assert_eq!(hits(&deeds), 0);
    for _ in 0..3 {
        d.attack(&mut c, &scene(&w, target, &flow, 4), &mut deeds);
    }
    assert_eq!(hits(&deeds), 1);
    w.set(2, 1, 0, id::GLASS);
    copy.begin(Beat::Strike, 6);
    copy.attack(&mut c, &scene(&w, target, &flow, 5), &mut deeds);
    assert_eq!(hits(&deeds), 1);
}

#[test]
fn the_outer_gallery_is_not_a_free_firing_position() {
    let w = stage(2);
    let flow = FlowField::default();
    for kind in Ruin::ADVENTURES.into_iter().filter_map(Ruin::keeper) {
        let mut cast = vec![Creature::new(kind, DVec3::ZERO, 99)];
        let mut attacks = 0;
        for tick in 0..105 {
            let at = DVec3::X * 18.0;
            let deeds = step_all(&mut cast, &scene(&w, at, &flow, tick));
            attacks += deeds.iter().filter(|d| matches!(d, Deed::Strike {..} | Deed::Volley {..})).count();
        }
        assert!(attacks > 0, "{kind:?}");
    }
}
