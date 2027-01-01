use super::{PX, Stage, Vec3, it, relic_colors, rgb};
use crate::models::{HandPose, hand};
use crate::render::actors::{Actor, EXTRUDED, HAND};
use glam::Vec2;

fn stage(held: u16, swing: f32, draw: f32, follow: f32) -> Stage {
    let pose = HandPose { swing, draw, follow, consume: 0.0, raise: 1.0, bob: Vec2::ZERO, sway: Vec2::ZERO };
    let mut s = Stage { flags: HAND, ..Default::default() };
    hand(&mut s, held, true, &pose);
    s
}

fn point(actor: &Actor, v: Vec3) -> Vec3 {
    Vec3::from_array(actor.rows.map(|row| row.dot(v.extend(1.0))))
}

#[test]
fn relics_keep_the_tool_grip_but_move_their_own_parts() {
    for (held, base) in [
        (it::BRIAR_CLEAVER, it::FELLSPAR_AXE),
        (it::CHIME_MAUL, it::FELLSPAR_PICK),
        (it::BLOOM_REAPER, it::STARSTEEL_SICKLE),
        (it::SOLAR_LANCE, it::STARSTEEL_BLADE),
    ] {
        let local = |s: &Stage| {
            let inverse = s.grip.unwrap().1.inverse();
            s.list.iter().map(|a| inverse.transform_point3(point(a, Vec3::ZERO))).collect::<Vec<_>>()
        };
        let rest = stage(held, 0.0, 0.0, 0.0);
        let hit = stage(held, 0.35, 0.0, 0.0);
        assert_eq!(hit.grip.unwrap().1, stage(base, 0.35, 0.0, 0.0).grip.unwrap().1);
        assert!(hit.list.iter().all(|a| a.flags & EXTRUDED == 0));
        assert_eq!(rest.list.len(), hit.list.len());
        assert!(local(&rest).into_iter().zip(local(&hit)).any(|(a, b)| a.distance(b) > PX * 0.5), "rigid relic {held}");
    }
    let boots = stage(it::GALE_BOOTS, 0.0, 0.0, 0.0);
    assert!(!boots.list.is_empty() && boots.list.iter().all(|a| a.flags & EXTRUDED != 0));
}

#[test]
fn prism_arrows_fan_from_one_nock_and_release_together() {
    let string = rgb(relic_colors(it::PRISM_BOW)[2][5]);
    let shafts = |s: &Stage| {
        s.list.iter().filter_map(|a| {
            let nock = point(a, Vec3::Z * 0.5);
            let end = point(a, -Vec3::Z * 0.5);
            ((end.distance(nock) - 48.0 * PX).abs() < 0.0001).then_some((nock, end))
        }).collect::<Vec<_>>()
    };
    let mut length = None;
    for step in 14..=100 {
        let draw = step as f32 * 0.01;
        let s = stage(it::PRISM_BOW, 0.0, draw, 0.0);
        let fan = shafts(&s);
        assert_eq!(fan.len(), 3);
        let nock = fan[0].0;
        let local = s.grip.unwrap().1.inverse();
        for (i, &(start, end)) in fan.iter().enumerate() {
            assert!(start.distance(nock) < 0.0001);
            assert!(fan[..i].iter().all(|&(_, other)| end.distance(other) > 2.5 * PX));
            // The fan is widest where it passes the front of the grip.
            let a = local.transform_point3(start);
            let b = local.transform_point3(end);
            let front = a.lerp(b, (a.z + 2.0 * PX) / (a.z - b.z));
            assert!(front.x < -2.5 * PX, "shaft {i} clips the grip at {draw}");
        }
        let halves = s.list.iter().filter(|a| a.tint == string);
        assert_eq!(halves.clone().count(), 2);
        for half in halves {
            let end = point(half, Vec3::Y * 0.5);
            assert!(end.distance(nock) < 0.004, "detached string at {draw}");
            let span = end.distance(point(half, -Vec3::Y * 0.5));
            assert!((span - *length.get_or_insert(span)).abs() < 0.0001, "stretching string at {draw}");
        }
    }
    let released = stage(it::PRISM_BOW, 0.0, 0.0, 1.0);
    assert_eq!(released.hand_aim, 1.0);
    assert!(shafts(&released).is_empty());
}

#[test]
#[ignore = "requires a GPU"]
fn relic_stills() {
    use crate::headless::Studio;
    use crate::models::preview::check_still;
    use crate::render::{Quality, Scene, read_pixels};
    use fellspar_core::stream::StreamConfig;
    use glam::DVec3;

    let (w, h) = (1280, 720);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, config, Quality { shadow_size: 1024, cascades: 2, ..Default::default() });
    let mut scene = Scene {
        eye: DVec3::new(0.5, 110.0, 0.5), pitch: -0.12, days: 0.42, clock: 10.0,
        horizon: config.horizon as f32, ..Default::default()
    };
    st.settle(&scene);
    scene.eye.y = st.world.sky_at(0, 0).max(0) as f64 + 2.5;
    for (name, held, swing, draw) in [
        ("briar", it::BRIAR_CLEAVER, 0.0, 0.0),
        ("briar-cut", it::BRIAR_CLEAVER, 0.35, 0.0),
        ("prism", it::PRISM_BOW, 0.0, 0.0),
        ("prism-half", it::PRISM_BOW, 0.0, 0.5),
        ("prism-draw", it::PRISM_BOW, 0.0, 1.0),
        ("chime", it::CHIME_MAUL, 0.0, 0.0),
        ("chime-strike", it::CHIME_MAUL, 0.35, 0.0),
        ("bloom", it::BLOOM_REAPER, 0.0, 0.0),
        ("bloom-cut", it::BLOOM_REAPER, 0.35, 0.0),
        ("solar", it::SOLAR_LANCE, 0.0, 0.0),
        ("solar-strike", it::SOLAR_LANCE, 0.35, 0.0),
        ("gale", it::GALE_BOOTS, 0.0, 0.0),
    ] {
        st.stage = stage(held, swing, draw, 0.0);
        scene.fov_y = if draw > 0.0 { 50.0_f32 } else { 74.0_f32 }.to_radians();
        st.renderer.cut();
        for _ in 0..10 {
            st.frame(&scene);
        }
        let px = read_pixels(&st.renderer.gpu, &st.target);
        check_still(&format!("hand-{name}"), w, h, &px);
    }
}
