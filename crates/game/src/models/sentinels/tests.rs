use super::*;
use crate::render::actors::Actor;
use glam::Mat4;

const KINDS: [Kind; 3] = [Kind::Thornback, Kind::Glasswing, Kind::Bellkeeper];

fn bottom(a: &Actor) -> f32 {
    let y = a.rows[1];
    y.w - 0.5 * y.truncate().abs().element_sum()
}

fn marked(s: &Stage, color: u32) -> &Actor {
    s.list.iter().find(|a| a.tint == rgb(color)).expect("missing landmark")
}

fn sample(k: Kind, p: &Pose, distance: f32) -> Stage {
    let root = Mat4::from_translation(Vec3::NEG_Z * distance);
    let mut s = Stage { at: root, ..Default::default() };
    draw(&mut s, k, p);
    assert_eq!(s.at, root);
    s
}

#[test]
fn distant_models_preserve_lit_targets_inside_the_body() {
    for (kind, color, radius, height) in [
        (Kind::Thornback, thornback::SEED, 0.95, 2.0),
        (Kind::Glasswing, glasswing::POLLEN, 0.725, 2.55),
        (Kind::Bellkeeper, bellkeeper::HEART, 0.825, 3.05),
    ] {
        for i in 0..96 {
            let p = Pose { age: i as f32 * 0.09, fury: (i % 3) as f32 * 0.5, ..Default::default() };
            let mut last = usize::MAX;
            let mut anchor = None;
            for (distance, limit) in [(0.0, 152), (40.0, 120), (80.0, 80)] {
                let s = sample(kind, &p, distance);
                assert!(s.list.len() <= limit && s.list.len() < last, "{kind:?} at {distance}");
                last = s.list.len();
                let target = marked(&s, color);
                assert!((target.flags >> 8 & 255) > 140);
                let [x, y, z] = target.rows;
                let at = vec3(x.w, y.w, z.w + distance);
                assert!(at.x.abs().max(at.z.abs()) <= radius && (0.0..height).contains(&at.y), "{kind:?}: {at}");
                assert!(at.distance(*anchor.get_or_insert(at)) < 1e-5);
            }
        }
    }
}

#[test]
fn feet_stay_planted_and_rigs_remain_finite_through_combat() {
    let mut s = Stage::default();
    for (kind, sole) in [(Kind::Thornback, thornback::HOOF), (Kind::Glasswing, glasswing::CLAW), (Kind::Bellkeeper, bellkeeper::SOLE)] {
        for i in 0..360 {
            let t = i as f32;
            for (pace, track) in [(0.0, Vec2::ZERO), (0.6, Vec2::Y), (1.3, Vec2::X), (1.0, vec2(-0.6, -0.8))] {
                let p = Pose {
                    age: t * 0.111, stride: t * 0.032, pace, track,
                    recoil: (t * 0.197).sin().max(0.0),
                    windup: (t * 0.127).cos().max(0.0),
                    lunge: (t * 0.127).sin().clamp(0.0, 0.8) * 1.25,
                    follow: (t * 0.127 - 0.432).sin().max(0.0),
                    fury: (t * 0.033).sin().max(0.0),
                    ..Default::default()
                };
                s.clear();
                s.at = Mat4::from_translation(Vec3::Z * [0.0, 40.0, 80.0][i % 3]);
                draw(&mut s, kind, &p);
                for a in &s.list {
                    let [x, y, z] = a.rows.map(|r| r.truncate());
                    assert!(x.cross(y).dot(z) > 0.0 && bottom(a) >= -1e-5, "{kind:?} step {i}, pace {pace}");
                }
                assert!(s.list.iter().any(|a| a.tint == rgb(sole) && bottom(a).abs() < 1e-5), "{kind:?} step {i}");
            }
        }
    }
}

#[test]
fn supporting_foot_does_not_slide_as_the_root_advances() {
    let mut s = Stage::default();
    for (kind, sole) in [(Kind::Thornback, thornback::HOOF), (Kind::Glasswing, glasswing::CLAW), (Kind::Bellkeeper, bellkeeper::SOLE)] {
        for track in [Vec2::Y, Vec2::NEG_Y, Vec2::X] {
            let mut anchor = None;
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let p = Pose { stride: 0.41 + t * 0.163, pace: 0.42 + t * 0.68, track, ..Default::default() };
                s.clear();
                s.at = Mat4::from_translation(-vec3(track.x, 0.0, track.y) * p.stride);
                draw(&mut s, kind, &p);
                let foot = marked(&s, sole);
                let at = Vec3::from_array(foot.rows.map(|r| r.w));
                assert!(bottom(foot).abs() < 1e-5 && at.distance(*anchor.get_or_insert(at)) < 1e-5, "{kind:?} {track}");
            }
        }
    }
}

#[test]
fn banking_a_leap_tucks_the_low_wing_clear_of_the_floor() {
    for side in [-1.0, 1.0] {
        for pitch in [-0.25, 0.0, 0.25] {
            for i in 0..64 {
                let p = Pose {
                    age: i as f32 * 0.093, pace: 1.3, track: vec2(side, 0.0), air: 1.0,
                    pitch, fury: 1.0, windup: 1.0, recoil: 1.0, ..Default::default()
                };
                let s = sample(Kind::Glasswing, &p, 0.0);
                assert!(s.list.iter().all(|a| bottom(a) > 0.0));
            }
        }
    }
}

#[test]
fn hammer_lands_flat_even_mid_step_and_bell_swings_free() {
    for i in 0..72 {
        let p = Pose {
            age: i as f32 * 0.13, stride: i as f32 * 0.041, pace: 1.0,
            lunge: 1.0, follow: (i % 7) as f32 / 6.0, recoil: (i % 2) as f32, ..Default::default()
        };
        let s = sample(Kind::Bellkeeper, &p, [0.0, 40.0, 80.0][i % 3]);
        let face = marked(&s, bellkeeper::STRIKER);
        assert!(bottom(face).abs() < 1e-5 && face.rows[1].y.abs() < 1e-5 && face.rows[1].x.abs() < 1e-5);
        assert!(bottom(marked(&s, bellkeeper::LIP)) > 0.2);
    }
}

#[test]
fn tells_strikes_and_second_phase_change_the_silhouette_at_every_distance() {
    let edge = |s: &Stage, axis: usize, sign: f32| {
        s.list.iter().map(|a| {
            let r = a.rows[axis];
            sign * r.w + 0.5 * r.truncate().abs().element_sum()
        }).fold(f32::NEG_INFINITY, f32::max)
    };
    for kind in KINDS {
        for distance in [0.0, 40.0, 80.0] {
            let pose = |windup, lunge, fury| sample(kind, &Pose { windup, lunge, fury, ..Default::default() }, distance);
            let rest = pose(0.0, 0.0, 0.0);
            let tell = pose(1.0, 0.0, 0.0);
            let strike = pose(0.0, 1.0, 0.0);
            let fierce = pose(0.0, 0.0, 1.0);
            assert!(edge(&strike, 2, -1.0) > edge(&rest, 2, -1.0) + 0.24);
            assert!(edge(&fierce, 1, 1.0) > edge(&rest, 1, 1.0) + 0.075);
            match kind {
                Kind::Thornback => {
                    let nose = |s: &Stage| marked(s, thornback::SNOUT).rows[1].w;
                    assert!(nose(&tell) < nose(&rest) - 0.39 && nose(&strike) > nose(&rest) + 0.101);
                }
                Kind::Glasswing => {
                    assert!(edge(&tell, 0, 1.0) > edge(&rest, 0, 1.0) + 0.3);
                    let tip = |s: &Stage| s.list.iter().filter(|a| a.tint == rgb(glasswing::ICE))
                        .map(|a| a.rows[2].w).fold(f32::INFINITY, f32::min);
                    assert!(tip(&strike) < tip(&tell) - 1.0);
                }
                Kind::Bellkeeper => {
                    assert!(bottom(marked(&tell, bellkeeper::STRIKER)) > 3.0);
                    assert!(marked(&tell, bellkeeper::LIP).rows[2].w + 1.0 < marked(&strike, bellkeeper::LIP).rows[2].w);
                }
                _ => unreachable!(),
            }
        }
    }
}
