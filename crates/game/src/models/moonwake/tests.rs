use super::*;
use crate::render::actors::Actor;
use glam::Mat4;

fn center(a: &Actor) -> Vec3 {
    Vec3::from_array(a.rows.map(|r| r.w))
}

fn axis(a: &Actor, i: usize) -> Vec3 {
    Vec3::from_array(a.rows.map(|r| r[i]))
}

fn mark(s: &Stage, color: u32) -> &Actor {
    s.list.iter().find(|a| a.tint == rgb(color)).expect("missing landmark")
}

fn sample(p: &Pose, distance: f32, lens_scale2: f32) -> Stage {
    let at = Mat4::from_translation(Vec3::NEG_Z * distance);
    let mut s = Stage { at, lens_scale2, ..Default::default() };
    draw(&mut s, p);
    assert_eq!(s.at, at);
    s
}

fn attack(t: f32) -> Pose {
    let lunge = pulse(t, 0.24, 0.43, 1.15);
    Pose {
        age: 2.0 + t,
        windup: if t <= 0.0 { ease(1.0 + t) } else { 0.0 },
        ready: if t < 0.24 { 1.0 - lunge } else { 1.0 },
        lunge,
        follow: pulse(t - 0.108, 0.2832, 0.43, 1.15),
        hunting: true,
        air: 1.0,
        ..Default::default()
    }
}

#[test]
fn every_corner_fits_the_palace_at_every_detail_level() {
    let mut s = Stage::default();
    for (distance, budget) in [(0.0, 380), (40.0, 205), (80.0, 125)] {
        let root = Mat4::from_translation(Vec3::NEG_Z * distance);
        for i in 0..960 {
            let t = i as f32;
            let p = Pose {
                age: t * 0.091, stride: t * 0.167, track: Vec2::from_angle(t * 0.193),
                pitch: if i % 2 == 0 { -0.25 } else { 0.25 },
                recoil: (t * 0.293).sin().max(0.0),
                pace: 0.65 + 0.65 * (t * 0.17).cos(),
                fury: (t * 0.073).sin().clamp(0.0, 0.5) * 2.0,
                ..attack(t % 80.0 * 0.031 - 1.0)
            };
            s.clear();
            s.at = root;
            draw(&mut s, &p);
            assert_eq!(s.at, root);
            assert!(s.list.len() <= budget, "{} boxes at {distance}", s.list.len());
            for a in &s.list {
                let [x, y, z] = a.rows.map(|r| r.truncate());
                assert!(x.dot(y.cross(z)) > 1e-6);
                let extent = Vec3::from_array(a.rows.map(|r| r.truncate().abs().element_sum())) * 0.5;
                let mid = center(a) + Vec3::Z * distance;
                let lo = mid - extent;
                let hi = mid + extent;
                assert!(lo.cmpge(vec3(-7.4, -0.08, -3.2)).all() && hi.cmple(vec3(7.4, 7.0, 8.0)).all(),
                    "frame {i} at {distance}: {lo}..{hi}");
            }
        }
    }
}

#[test]
fn detail_and_lens_changes_preserve_landmarks_and_the_lit_forehead() {
    for p in [Pose::default(), attack(0.0), attack(0.35), Pose { fury: 1.0, ..attack(0.84) }] {
        let near = sample(&p, 0.0, 1.0);
        let mid = sample(&p, 40.0, 1.0);
        let far = sample(&p, 80.0, 1.0);
        let zoom = sample(&p, 80.0, 0.01);
        assert!(near.list.len() > mid.list.len() && mid.list.len() > far.list.len());
        assert_eq!(zoom.list.len(), near.list.len());
        for (stage, distance) in [(&near, 0.0), (&mid, 40.0), (&far, 80.0), (&zoom, 80.0)] {
            let star = mark(stage, POLARIS);
            assert!((star.flags >> 8 & 255) > 210);
            for color in [POLARIS, body::CHIN, fins::FIN_TIP, fins::FLUKE_TIP, sky::MOON, sky::NUCLEUS] {
                let at = center(mark(stage, color)) + Vec3::Z * distance;
                assert!(at.distance(center(mark(&near, color))) < 0.00004, "{color:x} shifted at {distance}");
            }
        }
    }
    let rest = sample(&Pose::default(), 0.0, 1.0);
    let star = center(mark(&rest, POLARIS));
    assert!(star.x.abs() < 0.2 && (-2.3..-1.6).contains(&star.z) && (2.0..3.5).contains(&star.y));
    assert!(center(mark(&rest, fins::FIN_TIP)).x.abs() > 5.75);
}

#[test]
fn the_call_opens_the_jaw_then_the_dive_folds_the_fins() {
    for distance in [3.0, 40.0, 80.0] {
        let tell = sample(&attack(0.0), distance, 1.0);
        let hit = sample(&attack(0.34), distance, 1.0);
        let recover = sample(&attack(1.0), distance, 1.0);
        let gape = |s: &Stage| {
            let chin = axis(mark(s, body::CHIN), 1);
            let comb = axis(mark(s, body::BALEEN), 1);
            chin.angle_between(comb)
        };
        assert!(gape(&tell) > 0.41 && gape(&hit) < 0.184 && gape(&recover) < 0.143);
        let tip = |s: &Stage| center(mark(s, fins::FIN_TIP));
        assert!(tip(&tell).y > tip(&hit).y + 1.8);
        assert!(tip(&hit).z > tip(&tell).z + 1.2);
        assert!(tip(&recover).x.abs() > tip(&hit).x.abs() + 0.7);
        let brow = |s: &Stage| center(mark(s, POLARIS));
        assert!(brow(&tell).y > brow(&hit).y + 0.94);
        assert!(brow(&hit).z < brow(&tell).z - 0.61);
    }
}

#[test]
fn the_strike_clock_hands_off_without_snapping_the_tail_or_jaw() {
    let mut previous = sample(&attack(0.0), 0.0, 1.0);
    for frame in 1..=144 {
        let next = sample(&attack(frame as f32 / 120.0), 0.0, 1.0);
        for color in [body::CHIN, fins::FLUKE_TIP, fins::FIN_TIP, sky::MOON] {
            let before = center(mark(&previous, color));
            let after = center(mark(&next, color));
            assert!(before.distance(after) < 0.468, "{color:x} jumped on frame {frame}");
        }
        previous = next;
    }
}

#[test]
fn the_captive_star_darkens_and_its_moon_keeps_orbiting() {
    for distance in [3.0, 40.0, 80.0] {
        let mut size = 0.0;
        for i in 0..=12 {
            let p = Pose { fury: i as f32 / 12.0, ..Default::default() };
            let s = sample(&p, distance, 1.0);
            let width = axis(mark(&s, sky::NUCLEUS), 0).length();
            assert!(width > size);
            size = width;
        }
        assert!(size > 1.5);
        let orbital_offset = |age| {
            let s = sample(&Pose { age, fury: 1.0, ..Default::default() }, distance, 1.0);
            center(mark(&s, sky::MOON)) - center(mark(&s, sky::NUCLEUS))
        };
        let before = orbital_offset(0.0);
        let after = orbital_offset(2.0);
        assert!(before.distance(after) > 0.81);
        assert!((before.length() - after.length()).abs() < 1e-5);
    }
}
