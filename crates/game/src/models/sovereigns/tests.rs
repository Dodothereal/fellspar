use super::*;
use crate::render::actors::Actor;
use glam::Mat4;

const BOSSES: [Kind; 3] = [Kind::Elderbloom, Kind::Sunspindle, Kind::Stormcrown];

fn bounds(a: &Actor) -> (Vec3, Vec3) {
    let [x, y, z] = a.rows;
    let center = vec3(x.w, y.w, z.w);
    let extent = Vec3::from_array(a.rows.map(|row| row.truncate().abs().element_sum())) * 0.5;
    (center - extent, center + extent)
}

#[test]
fn planted_steps_and_airborne_clearance_through_the_attack() {
    let mut s = Stage::default();
    for k in BOSSES {
        for distance in [3.0, 40.0, 80.0] {
            let root = Mat4::from_translation(Vec3::NEG_Z * distance);
            for i in 0..240 {
                let t = i as f32;
                let attack = (t % 40.0 - 12.0) * 0.031;
                let p = Pose {
                    age: t * 0.063,
                    pace: (t * 0.06).cos() * 0.65 + 0.65,
                    track: Vec2::from_angle(t * 0.11),
                    stride: t * 0.067,
                    pitch: (t * 0.22).sin() * 0.25,
                    air: [0.0, 0.5, 1.0][i % 3],
                    recoil: (t * 0.39).sin().max(0.0),
                    windup: if attack < 0.0 { 1.0 + attack / 0.38 } else { 0.0 },
                    lunge: pulse(attack, 0.15, 0.28, 0.78),
                    follow: pulse(attack - 0.0675, 0.177, 0.28, 0.78),
                    fury: ease(t / 100.0),
                    ..Default::default()
                };
                s.clear();
                s.at = root;
                draw(&mut s, k, &p);
                assert_eq!(s.at, root);
                let mut low = f32::INFINITY;
                for a in &s.list {
                    let [x, y, z] = a.rows.map(|row| row.truncate());
                    assert!(x.dot(y.cross(z)) > 1e-6, "{k:?} degenerate box at {i}");
                    let (lo, hi) = bounds(a);
                    assert!(lo.is_finite() && hi.is_finite());
                    if k == Kind::Stormcrown {
                        assert!(lo.x >= -5.05 && hi.x <= 5.05, "wings at {i}");
                    }
                    low = low.min(lo.y);
                }
                let clear = if p.air == 0.0 { low.abs() < 1e-4 } else { low > 0.0 };
                assert!(clear, "{k:?} at {distance}, frame {i}, lowest point {low}");
            }
        }
    }
}

#[test]
fn supporting_feet_do_not_skate_on_retreat_or_sidestep() {
    let mut s = Stage::default();
    for k in BOSSES {
        for track in [Vec2::NEG_Y, Vec2::X] {
            let mut anchors = Vec::new();
            for frame in 0..=8 {
                let stride = 0.14 + frame as f32 * 0.013;
                s.clear();
                s.at = Mat4::from_translation(-vec3(track.x, 0.0, track.y) * stride);
                draw(&mut s, k, &Pose { stride, track, pace: 0.83, ..Default::default() });
                let toes: Vec<_> = s.list.iter().filter(|a| bounds(a).0.y.abs() < 1e-5)
                    .map(|a| vec3(a.rows[0].w, a.rows[1].w, a.rows[2].w)).collect();
                if frame == 0 {
                    anchors = toes;
                } else {
                    anchors.retain(|a| toes.iter().any(|b| a.distance(*b) < 1e-5));
                }
                assert!(!anchors.is_empty(), "{k:?} lost support on {track:?}");
            }
        }
    }
}

#[test]
fn glowing_targets_survive_simplification_and_zoom_recovers_detail() {
    let mut s = Stage::default();
    for (k, color) in [
        (Kind::Elderbloom, elderbloom::HEART),
        (Kind::Sunspindle, sunspindle::LENS),
        (Kind::Stormcrown, stormcrown::STAR),
    ] {
        let mut counts = Vec::new();
        for (distance, lens, budget) in [(5.0, 1.0, 250), (38.0, 1.0, 210), (82.0, 1.0, 135), (82.0, 0.01, 250)] {
            s.clear();
            s.at = Mat4::from_translation(Vec3::NEG_Z * distance);
            s.lens_scale2 = lens;
            draw(&mut s, k, &Pose::default());
            assert!(s.list.len() <= budget, "{k:?} used {} boxes", s.list.len());
            counts.push(s.list.len());
            let core = s.list.iter().find(|a| a.tint == rgb(color)).unwrap();
            let [x, y, z] = core.rows;
            assert!(x.w.abs() < 0.25 && (1.0..2.5).contains(&y.w));
            assert!((-1.8..-0.8).contains(&(z.w + distance)));
            assert!((core.flags >> 8 & 255) >= 190);
        }
        assert!(counts[0] > counts[1] && counts[1] > counts[2]);
        assert_eq!(counts[0], counts[3]);
    }
}

#[test]
fn windup_raises_the_silhouette_strike_reaches_forward_and_fury_adds_light() {
    let mut s = Stage::default();
    for k in BOSSES {
        let mut measure = |windup, strike, fury| {
            s.clear();
            draw(&mut s, k, &Pose { windup, lunge: strike, follow: strike, fury, ..Default::default() });
            let mut top = 0.0f32;
            let mut front = 0.0f32;
            let mut glow = 0;
            for a in &s.list {
                let (lo, hi) = bounds(a);
                front = front.min(lo.z);
                top = top.max(hi.y);
                glow += a.flags >> 8 & 255;
            }
            (top, front, glow)
        };
        let rest = measure(0.0, 0.0, 0.0);
        let tell = measure(1.0, 0.0, 0.0);
        let hit = measure(0.0, 1.0, 0.0);
        let fierce = measure(0.0, 0.0, 1.0);
        assert!(tell.0 > rest.0 + 0.30, "{k:?} windup {tell:?} vs {rest:?}");
        assert!(hit.1 < rest.1 - 0.55, "{k:?} strike {hit:?} vs {rest:?}");
        assert!(fierce.2 > rest.2 + 600, "{k:?} fury {fierce:?} vs {rest:?}");
    }
}

#[test]
fn the_first_strike_frames_release_the_brace_without_rewinding_on_recovery() {
    // At the transition out of Tell the duel clears windup immediately.
    // The leading attack curve still has the rest of its rise to go.
    let mut previous = windup(&Pose { windup: 1.0, ..Default::default() });
    assert_eq!(previous, 1.0);
    for frame in 1..=30 {
        let t = frame as f32 * 0.01;
        let lunge = pulse(t, 0.15, 0.28, 0.78);
        let follow = pulse(t - 0.0675, 0.177, 0.28, 0.78);
        let ready = if t < 0.15 { 1.0 - lunge } else { 1.0 };
        let brace = windup(&Pose { ready, lunge, follow, ..Default::default() });
        assert!((0.0..0.11).contains(&(previous - brace)));
        previous = brace;
    }
    assert_eq!(previous, 0.0);
}
