//! Optional GPU review of first-person poses without starting a game or using a save.

use super::{HandPose, hand};
use crate::headless::Studio;
use crate::render::{Quality, Scene, actors, read_pixels};
use fellspar_core::block::{id, reg};
use fellspar_core::item::{FIRST_ITEM, it};
use fellspar_core::stream::StreamConfig;
use glam::{DVec3, Mat4, Vec2, Vec3, vec2, vec3};

#[test]
#[ignore = "requires a GPU and an output directory in FELLSPAR_HOME"]
fn hand_stills() {
    let dir = std::path::PathBuf::from(std::env::var_os("FELLSPAR_HOME").unwrap());
    let (w, h) = (std::env::var("HAND_WIDTH").map_or(1280, |w| w.parse().unwrap()), 720);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, config, Quality { shadow_size: 1024, cascades: 2, ..Default::default() });
    let mut scene = Scene { eye: DVec3::new(0.5, 110.0, 0.5), pitch: -0.12, horizon: config.horizon as f32, clock: 10.0, ..Default::default() };
    st.settle(&scene);
    scene.eye.y = st.world.sky_at(0, 0).max(0) as f64 + 2.5;
    for (name, held, swing, draw) in [
        ("fist", 0, 0.0, 0.0),
        ("strike", 0, 0.4, 0.0),
        ("pick", it::FLINT_PICK, 0.0, 0.0),
        ("chop", it::COPPER_PICK, 0.4, 0.0),
        ("axe", it::COPPER_AXE, 0.0, 0.0),
        ("blade", it::FELLSPAR_BLADE, 0.0, 0.0),
        ("spade", it::IRON_SPADE, 0.0, 0.0),
        ("sickle", it::STARSTEEL_SICKLE, 0.0, 0.0),
        ("bow", it::BOW, 0.0, 0.0),
        ("half", it::BOW, 0.0, 0.45),
        ("draw", it::BOW, 0.0, 1.0),
        ("food", it::BARLEY_LOAF, 0.0, 0.0),
        ("bite", it::BARLEY_LOAF, 0.0, 0.0),
        ("shard", it::FELLSPAR, 0.0, 0.0),
        ("flower", id::SUNBELL, 0.0, 0.0),
        ("grass", id::SUN_SWARD, 0.0, 0.0),
        ("wick", id::WICK, 0.0, 0.0),
        ("lantern", id::LANTERN_WARM, 0.0, 0.0),
        ("bench", id::WORKBENCH, 0.0, 0.0),
        ("walk", it::IRON_PICK, 0.0, 0.0),
        ("night", 0, 0.0, 0.0),
        ("step", 0, 0.0, 0.0),
        ("raise", 0, 0.0, 0.0),
        ("iron", it::IRON_PICK, 0.0, 0.0),
        ("lift", it::IRON_PICK, 0.16, 0.0),
        ("mine", it::IRON_PICK, 0.40, 0.0),
        ("recover", it::IRON_PICK, 0.58, 0.0),
        ("slash", it::FELLSPAR_BLADE, 0.40, 0.0),
        ("place", id::SUN_SWARD, 0.39, 0.0),
        ("drink", it::TONIC, 0.0, 0.0),
        ("nock", it::BOW, 0.0, 0.20),
        ("anchor", it::BOW, 0.0, 0.70),
    ] {
        let walking = matches!(name, "walk" | "step");
        scene.fov_y = if walking {
            110.0f32
        } else if draw > 0.0 {
            50.0
        } else {
            74.0
        }
        .to_radians();
        scene.days = if name == "night" || name == "lantern" { 0.93 } else { 0.42 };
        let mut pose = pose(swing, draw);
        if matches!(name, "bite" | "drink") {
            pose.consume = 0.48;
        }
        if name == "raise" {
            pose.raise = 0.80;
        }
        if walking {
            pose.bob = vec2(0.02, -0.022);
            pose.sway = vec2(0.07, -0.07);
        }
        st.stage.clear();
        st.stage.flags = actors::HAND;
        st.stage.light = actors::light(15 | if held < FIRST_ITEM { reg().emitted(held) } else { 0 });
        hand(&mut st.stage, held, held != 0, &pose);
        st.renderer.cut();
        for _ in 0..10 {
            st.frame(&scene);
        }
        let px = read_pixels(&st.renderer.gpu, &st.target);
        crate::save_png(dir.join(format!("hand-{name}.png")).to_str().unwrap(), w, h, &px);
    }
}

fn pose(swing: f32, draw: f32) -> HandPose {
    HandPose { swing, draw, follow: 0.0, consume: 0.0, raise: 1.0, bob: Vec2::ZERO, sway: Vec2::ZERO }
}

#[test]
fn catalogue_has_solid_grips_and_no_near_plane_cuts() {
    use fellspar_core::item::catalogue;
    let mut stage = actors::Stage::default();
    let mut check = |held, pose: HandPose| {
        stage.clear();
        stage.flags = actors::HAND;
        hand(&mut stage, held, held != 0, &pose);
        assert!(!stage.list.is_empty());
        assert_eq!(stage.at, glam::Mat4::IDENTITY);
        for actor in &stage.list {
            assert_eq!(actor.flags & (actors::HAND | actors::CARD), actors::HAND, "{held}");
            assert!(actor.rows.iter().all(|r| r.is_finite()));
            let z = actor.rows[2];
            let nearest = z.w + z.truncate().abs().element_sum() * 0.5;
            assert!(nearest < -0.05, "{held} swing {} draw {} bite {} at {nearest}", pose.swing, pose.draw, pose.consume);
        }
    };
    for held in std::iter::once(0).chain(catalogue()) {
        check(held, pose(0.0, 0.0));
    }
    for held in [0, it::BOW, it::FELLSPAR_PICK, it::COPPER_AXE, it::IRON_BLADE, it::BARLEY_LOAF, it::TONIC, id::LANTERN_LOG] {
        for step in 0..=50 {
            let t = step as f32 / 50.0;
            check(held, pose(t, 0.0));
            if matches!(held, it::BARLEY_LOAF | it::TONIC) {
                check(held, HandPose { consume: t, ..pose(0.0, 0.0) });
            }
            if held == it::BOW {
                check(held, pose(0.0, t));
            }
        }
    }
}

fn projection(aspect: f32, aim: f32) -> Mat4 {
    let proj = crate::render::perspective(62f32.to_radians(), aspect, 0.05);
    actors::HandData { proj, to_world: Mat4::IDENTITY }.framed(aim).proj
}

fn point(a: &actors::Actor, local: Vec3) -> Vec3 {
    Vec3::from_array(a.rows.map(|row| row.dot(local.extend(1.0))))
}

fn bounds(a: &actors::Actor, proj: Mat4) -> (Vec2, Vec2) {
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = -lo;
    for i in 0..8 {
        let c = vec3((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) - 0.5;
        let xy = proj.project_point3(point(a, c)).truncate();
        lo = lo.min(xy);
        hi = hi.max(xy);
    }
    (lo, hi)
}

fn stage(held: u16, p: &HandPose) -> actors::Stage {
    let mut s = actors::Stage::default();
    s.flags = actors::HAND;
    hand(&mut s, held, held != 0, p);
    s
}

#[test]
fn empty_arm_is_one_tapered_silhouette_and_equipment_replaces_it() {
    let rest = pose(0.0, 0.0);
    let empty = stage(0, &rest);
    let [arm] = empty.list.as_slice() else { panic!("expected exactly one solid arm") };
    let proj = projection(16.0 / 9.0, 0.0);
    let tip = proj.project_point3(point(arm, Vec3::Y * 0.5));
    let frame = vec2(0.5 + 0.5 * tip.x, 0.5 - 0.5 * tip.y);
    assert!(frame.distance(vec2(0.76, 0.735)) < 0.025, "{frame:?}");
    let base = proj.project_point3(point(arm, -Vec3::Y * 0.5));
    assert!(base.y < -1.0 && base.x > tip.x && base.z > tip.z * 1.5);
    for id in fellspar_core::item::catalogue() {
        let equipped = stage(id, &rest);
        assert!(equipped.list.iter().all(|a| a.layers != arm.layers), "arm with {id}");
    }
}

#[test]
fn grip_stays_in_frame_while_walking() {
    for aspect in [1.0, 4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
        for held in [0, it::IRON_PICK, it::BOW, it::BARLEY_LOAF, id::LANTERN_LOG] {
            for side in [-1.0, 1.0] {
                for step in 0..=20 {
                    let t = step as f32 / 20.0;
                    let mut p = if held == it::BOW { pose(0.0, t) } else { pose(t, 0.0) };
                    p.bob = vec2(0.02 * side, -0.022);
                    p.sway = vec2(0.07 * side, -0.07);
                    let s = stage(held, &p);
                    // The empty prism continues offscreen. Track its far end,
                    // or the actual handle / object when something is equipped.
                    let grip = point(&s.list[0], if held == 0 { Vec3::Y * 0.5 } else { Vec3::ZERO });
                    let ndc = projection(aspect, s.hand_aim).project_point3(grip);
                    assert!(ndc.x.abs() < 0.94 && ndc.y.abs() < 0.94, "{held} {t} {aspect} {ndc}");
                }
            }
        }
    }
}

#[test]
fn tools_keep_their_working_end_visible_and_their_handle_below_frame() {
    let proj = projection(16.0 / 9.0, 0.0);
    for held in [it::IRON_PICK, it::COPPER_AXE, it::FELLSPAR_BLADE, it::IRON_SPADE, it::STARSTEEL_SICKLE] {
        let s = stage(held, &pose(0.0, 0.0));
        let top = s.list.iter().map(|a| bounds(a, proj).1.y).fold(f32::NEG_INFINITY, f32::max);
        assert!((0.0..0.45).contains(&top), "tool height {held} {top}");
        for step in 0..=100 {
            let t = step as f32 / 100.0;
            let mut p = pose(t, 0.0);
            p.sway = vec2(-0.07, 0.07);
            let s = stage(held, &p);
            let handle = &s.list[0];
            let base = proj.project_point3(point(handle, -Vec3::Y * 0.5));
            let head = proj.project_point3(point(handle, Vec3::Y * 0.5));
            assert!(base.y < -1.0 && base.x > head.x, "butt {held} {t} {base:?}");
            assert!(head.y > -0.80 && head.x.abs() < 0.88, "socket {held} {t} {head:?}");
        }
    }
}

#[test]
fn actions_leave_the_crosshair_clear() {
    for held in [
        0,
        it::IRON_PICK,
        it::COPPER_AXE,
        it::FELLSPAR_BLADE,
        it::IRON_SPADE,
        it::STARSTEEL_SICKLE,
        it::BOW,
        it::BARLEY_LOAF,
        it::TONIC,
        it::FELLSPAR,
        id::SUN_SWARD,
    ] {
        for step in 0..=50 {
            let t = step as f32 / 50.0;
            let mut p = match held {
                it::BOW => pose(0.0, t),
                it::BARLEY_LOAF | it::TONIC => HandPose { consume: t, ..pose(0.0, 0.0) },
                _ => pose(t, 0.0),
            };
            for side in [-1.0, 1.0] {
                p.sway = vec2(0.07 * side, 0.07);
                p.bob = vec2(0.03 * side, 0.0);
                let s = stage(held, &p);
                for aspect in [1.0, 1.65, 16.0 / 9.0, 32.0 / 9.0] {
                    let proj = projection(aspect, s.hand_aim);
                    for a in &s.list {
                        let (lo, hi) = bounds(a, proj);
                        // Keep a square of at least 32 pixels at 720p open.
                        assert!(
                            lo.x * aspect > 0.045 || hi.x * aspect < -0.045 || lo.y > 0.045 || hi.y < -0.045,
                            "{held} t={t} side={side} aspect={aspect} {lo}..{hi}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn swings_settle_before_repeat_and_bites_return_to_rest() {
    for held in [0, it::IRON_PICK, it::IRON_BLADE, it::BARLEY_LOAF, id::SUN_SWARD, it::BOW] {
        let start = stage(held, &pose(0.0, 0.0));
        let swing = stage(held, &pose(0.4, 0.0));
        assert_ne!(start.list[0].rows, swing.list[0].rows);
        for p in [pose(0.75, 0.0), pose(1.0, 0.0), HandPose { consume: 1.0, ..pose(0.0, 0.0) }] {
            let end = stage(held, &p);
            assert_eq!(start.list.len(), end.list.len());
            for (a, b) in start.list.iter().zip(&end.list) {
                assert_eq!(a.rows, b.rows, "did not return to rest for {held}");
            }
        }
        let hidden = stage(held, &HandPose { raise: 0.0, ..pose(0.0, 0.0) });
        assert!(hidden.list.is_empty());
    }
}

#[test]
fn bow_keeps_the_arrow_on_the_string_and_settles_at_full_draw() {
    for step in 14..=100 {
        let t = step as f32 / 100.0;
        let s = stage(it::BOW, &pose(0.0, t));
        let proj = projection(1.0, s.hand_aim);
        assert!(s.list.iter().any(|a| bounds(a, proj).0.y < -1.0), "bow leaves the lower edge at {t}");
        let shaft = s.list.iter().find(|a| a.tint == actors::rgb(0xD2904D)).unwrap();
        let nock = point(shaft, Vec3::Z * 0.5);
        let strings = s.list.iter().filter(|a| a.tint == actors::rgb(0xFFEAC3));
        assert_eq!(strings.clone().count(), 2);
        for string in strings {
            let end = point(string, Vec3::Y * 0.5);
            // The string extends a fraction of a pixel into both joints.
            assert!(end.distance(nock) < 0.004, "arrow detached at {t}");
        }
    }
    let mut walking = pose(0.0, 1.0);
    walking.sway = vec2(0.07, -0.07);
    walking.bob = vec2(0.02, -0.022);
    let still = stage(it::BOW, &pose(0.0, 1.0));
    let moving = stage(it::BOW, &walking);
    for (a, b) in still.list.iter().zip(&moving.list) {
        assert_eq!(a.rows, b.rows);
    }
}
