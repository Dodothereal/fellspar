use super::*;
use crate::render::actors::Actor;
use glam::Mat4;

fn actors(s: &Stage, color: u32) -> impl Iterator<Item = &Actor> {
    s.list.iter().filter(move |a| a.tint == rgb(color))
}

fn center(a: &Actor) -> Vec3 {
    Vec3::from_array(a.rows.map(|r| r.w))
}

fn bottom(a: &Actor) -> f32 {
    let y = a.rows[1];
    y.w - 0.5 * y.truncate().abs().element_sum()
}

fn sample(p: &Pose, distance: f32, lens_scale2: f32) -> Stage {
    let at = Mat4::from_translation(Vec3::NEG_Z * distance);
    let mut s = Stage { at, lens_scale2, ..Default::default() };
    draw(&mut s, p);
    assert_eq!(s.at, at);
    s
}

fn attack(t: f32) -> Pose {
    let lunge = pulse(t, 0.16, 0.36, 0.85);
    Pose {
        age: 2.0 + t,
        windup: if t <= 0.0 { 1.0 + t } else { 0.0 },
        ready: if t < 0.16 { 1.0 - lunge } else { 1.0 },
        lunge, follow: pulse(t - 0.072, 0.1888, 0.36, 0.85),
        hunting: true, ..Default::default()
    }
}

#[test]
fn planted_on_two_or_more_feet_at_every_detail_level() {
    for (distance, budget) in [(0.0, 400), (40.0, 220), (80.0, 140)] {
        for i in 0..960 {
            let t = i as f32;
            let p = Pose {
                stride: t * 0.163, track: Vec2::from_angle(t * 0.097),
                pace: [0.0, 0.18, 0.45, 1.0, 1.3][i % 5],
                recoil: (t * 0.171).sin().max(0.0),
                fury: (t * 0.12).sin().clamp(0.0, 0.5) * 2.0,
                air: if i % 7 == 0 { 1.0 } else { 0.0 },
                ..attack(t % 80.0 * 0.025 - 1.0)
            };
            let s = sample(&p, distance, 1.0);
            assert!(s.list.len() <= budget, "{} boxes at {distance}", s.list.len());
            assert!(s.list.iter().all(|a| {
                let [x, y, z] = a.rows.map(|r| r.truncate());
                center(a).is_finite() && x.dot(y.cross(z)) > 1e-6
            }));
            assert_eq!(actors(&s, legs::SOLE).count(), 4);
            assert!(actors(&s, legs::SOLE).filter(|a| bottom(a) == 0.0).count() >= 2);
            assert_eq!(s.list.iter().map(bottom).fold(f32::INFINITY, f32::min), 0.0, "frame {i} at {distance}");
        }
    }
}

#[test]
fn the_supporting_diagonal_holds_position_through_a_change_of_pace() {
    for track in [Vec2::Y, Vec2::NEG_Y, Vec2::X, vec2(-0.6, 0.8)] {
        let mut anchors = [None; 2];
        for i in 0..=32 {
            let t = i as f32 / 32.0;
            let stride = 0.56 + 0.26 * t;
            let p = Pose { stride, track, pace: 0.4 + t * 0.9, ..Default::default() };
            let s = sample(&p, 0.0, 1.0);
            let mut planted = actors(&s, legs::SOLE).filter(|a| bottom(a) == 0.0);
            for anchor in &mut anchors {
                let foot = center(planted.next().unwrap()) - vec3(track.x, 0.0, track.y) * stride;
                assert!(foot.distance(*anchor.get_or_insert(foot)) < 1e-5);
            }
            assert!(planted.next().is_none());
        }
    }
}

#[test]
fn both_hammers_land_flat_together_and_lift_on_recovery() {
    for distance in [0.0, 40.0, 80.0] {
        let mut last = [Vec3::ZERO; 2];
        for i in 0..=90 {
            let t = i as f32 * 0.01;
            let p = Pose { pace: 1.0, stride: t * 3.2, fury: 1.0, recoil: 1.0, ..attack(t) };
            let s = sample(&p, distance, 1.0);
            assert_eq!(actors(&s, hammers::SHOE).count(), 2);
            for (prev, a) in last.iter_mut().zip(actors(&s, hammers::SHOE)) {
                let mid = center(a) + Vec3::Z * distance;
                if i == 0 {
                    assert!(bottom(a) > 4.0);
                } else {
                    assert!(mid.distance(*prev) < 0.8, "jump at {t}");
                }
                if (16..=36).contains(&i) {
                    assert!((0.0..1e-5).contains(&bottom(a)) && mid.z < -3.0);
                    let y = a.rows[1];
                    assert!(y.x.abs() + y.y.abs() < 1e-5);
                } else if i > 80 {
                    assert!(bottom(a) > 1.2 && mid.x.abs() > 3.0);
                }
                *prev = mid;
            }
        }
    }
}

#[test]
fn opening_the_grate_exposes_the_core_and_stokes_both_stacks() {
    for distance in [0.0, 40.0, 80.0] {
        let mut opening = 0.0;
        let mut start = 0;
        for i in 0..=12 {
            let p = Pose { fury: i as f32 / 12.0, ..Default::default() };
            let s = sample(&p, distance, 1.0);
            let fangs = actors(&s, body::FANG);
            assert_eq!(fangs.count(), 8);
            let width = actors(&s, body::FANG).map(|a| center(a).x.abs()).fold(f32::INFINITY, f32::min);
            assert!(width > opening);
            opening = width;
            let heart = actors(&s, body::HEART).next().unwrap();
            let at = center(heart) + Vec3::Z * distance;
            assert!(at.x.abs() < 1e-5 && (1.9..2.4).contains(&at.y) && (-1.99..-1.4).contains(&at.z));
            assert!((heart.flags >> 8 & 255) > 215);
            assert_eq!(actors(&s, stacks::FLUE).count(), 2);
            let glow = s.list.iter().map(|a| (a.flags >> 8) & 255).sum::<u32>();
            if i == 0 {
                start = glow;
                assert!(width < 0.25);
            } else if i == 12 {
                assert!(width > 0.76 && glow > start + start / 6);
            }
        }
    }
}

#[test]
fn zoom_restores_detail_without_moving_landmarks() {
    let p = Pose { fury: 0.5, ..attack(-0.4) };
    let near = sample(&p, 0.0, 1.0);
    let zoom = sample(&p, 80.0, 0.01);
    assert_eq!(near.list.len(), zoom.list.len());
    for distance in [40.0, 80.0] {
        let s = sample(&p, distance, 1.0);
        assert!(s.list.len() < near.list.len());
        for tint in [body::HEART, body::FANG, body::IVORY, hammers::SHOE, legs::SOLE, stacks::FLUE] {
            let a = center(actors(&s, tint).next().unwrap()) + Vec3::Z * distance;
            let b = center(actors(&near, tint).next().unwrap());
            assert!(a.distance(b) < 2e-5);
        }
    }
}
