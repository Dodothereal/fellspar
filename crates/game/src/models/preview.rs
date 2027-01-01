//! Optional GPU review of first-person poses without starting a game or using a save.

use super::{HandPose, hand};
use crate::headless::Studio;
use crate::render::{Quality, Scene, actors, read_pixels};
use fellspar_core::block::{id, reg};
use fellspar_core::item::{FIRST_ITEM, Use, catalogue, it, item};
use fellspar_core::stream::StreamConfig;
use glam::{DVec3, Mat4, Vec2, Vec3, vec2, vec3};

/// Always verify the readback. Saving review images is optional so that
/// the GPU suite also runs in a clean checkout without a writable game home.
pub(super) fn check_still(name: &str, w: u32, h: u32, pixels: &[u8]) {
    let (rgba, remainder) = pixels.as_chunks::<4>();
    assert!(remainder.is_empty());
    assert_eq!(rgba.len(), w as usize * h as usize);
    assert!(rgba.iter().any(|p| p[..3] != rgba[0][..3]), "{name} is a uniform image");
    if let Some(dir) = std::env::var_os("FELLSPAR_STILLS").or_else(|| std::env::var_os("FELLSPAR_HOME")) {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::save_png(dir.join(format!("{name}.png")).to_str().unwrap(), w, h, pixels);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn hand_stills() {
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
        ("release", it::BOW, 0.0, 0.0),
        ("arrow", it::ARROW, 0.0, 0.0),
        ("haft", it::HAFT, 0.0, 0.0),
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
        ("guard", it::FELLSPAR_BLADE, 0.16, 0.0),
        ("cut", it::FELLSPAR_BLADE, 0.30, 0.0),
        ("slash", it::FELLSPAR_BLADE, 0.40, 0.0),
        ("return", it::FELLSPAR_BLADE, 0.56, 0.0),
        ("dig", it::IRON_SPADE, 0.40, 0.0),
        ("fell", it::COPPER_AXE, 0.40, 0.0),
        ("reap", it::STARSTEEL_SICKLE, 0.40, 0.0),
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
        if name == "release" {
            pose.follow = 1.0;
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
        check_still(&format!("hand-{name}"), w, h, &px);
    }
}

fn pose(swing: f32, draw: f32) -> HandPose {
    HandPose { swing, draw, follow: 0.0, consume: 0.0, raise: 1.0, bob: Vec2::ZERO, sway: Vec2::ZERO }
}

fn catalogue_poses(mut check: impl FnMut(u16, HandPose)) {
    for held in std::iter::once(0).chain(catalogue()) {
        for step in 0..=100 {
            let t = step as f32 / 100.0;
            check(held, pose(t, 0.0));
            if t > 0.0 {
                check(held, HandPose { raise: t, ..pose(0.0, 0.0) });
            }
            match item(held).does {
                Use::Food { .. } => check(held, HandPose { consume: t, ..pose(0.0, 0.0) }),
                Use::Bow => {
                    check(held, pose(0.0, t));
                    check(held, HandPose { follow: t, ..pose(0.0, 0.0) });
                }
                _ => {}
            }
        }
    }
}

// Dimensions are independent of pose. Hand wraps, arrow flights and
// tool heads now use the same inks as their counterparts on the player.
fn size(a: &actors::Actor) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|i| Vec3::from_array(a.rows.map(|row| row[i])).length()))
}

pub(super) fn bow_string(a: &actors::Actor) -> bool {
    let v = size(a) / hand::PX;
    v.x < 0.4 && v.z < 0.4 && v.y > 30.0
}

fn arrow_shaft(a: &actors::Actor) -> bool {
    (size(a) / hand::PX).abs_diff_eq(vec3(1.2, 1.2, 48.0), 0.001)
}

#[test]
fn catalogue_animates_without_hands_cuffs_or_near_plane_cuts() {
    let fist = stage(0, &pose(0.0, 0.0));
    let unarmed: Vec<_> = fist.list.iter().map(|a| (a.tint, size(a))).collect();
    let mut stage = actors::Stage::default();
    catalogue_poses(|held, pose| {
        stage.clear();
        stage.flags = actors::HAND;
        hand(&mut stage, held, held != 0, &pose);
        assert!(!stage.list.is_empty(), "missing model for {held}");
        let (id, transform) = stage.grip.expect("missing motion transform");
        assert_eq!(id, held);
        assert!(transform.is_finite() && transform.inverse().is_finite());
        assert_eq!(stage.at, Mat4::IDENTITY);
        for actor in &stage.list {
            if held != 0 {
                let on_arm = unarmed.iter().any(|&(ink, dims)| actor.tint == ink && dims.abs_diff_eq(size(actor), 0.0001));
                assert!(!on_arm, "unarmed part {:x} on {held}", actor.tint);
            }
            assert_eq!(actor.flags & (actors::HAND | actors::CARD), actors::HAND, "{held}");
            assert!(actor.rows.iter().all(|r| r.is_finite()));
            let z = actor.rows[2];
            let nearest = z.w + z.truncate().abs().element_sum() * 0.5;
            assert!(nearest < -0.05, "{held} swing {} draw {} bite {} at {nearest}", pose.swing, pose.draw, pose.consume);
        }
    });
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
    let mut s = actors::Stage { flags: actors::HAND, ..Default::default() };
    hand(&mut s, held, held != 0, p);
    s
}

fn silhouette(s: &actors::Stage, proj: Mat4) -> (Vec2, Vec2) {
    s.list.iter().map(|a| bounds(a, proj)).reduce(|(lo, hi), (a, b)| (lo.min(a), hi.max(b))).unwrap()
}

#[test]
fn empty_slot_keeps_the_fist_and_sleeve() {
    let proj = projection(16.0 / 9.0, 0.0);
    let s = stage(0, &pose(0.0, 0.0));
    let palm = s.list.iter().find(|a| a.tint == actors::rgb(0xEFA27D)).unwrap();
    let hand = proj.project_point3(point(palm, Vec3::ZERO));
    let arm = s.list.iter().find(|a| a.tint == actors::rgb(0x39747B)).unwrap();
    let base = proj.project_point3(point(arm, Vec3::Z * 0.5));
    assert!(base.y < -1.0 && base.x > hand.x && base.z > hand.z * 1.5);
    let frame = vec2(0.5 + 0.5 * hand.x, 0.5 - 0.5 * hand.y);
    assert!(frame.distance(vec2(0.76, 0.735)) < 0.035, "{frame:?}");
}

#[test]
fn catalogue_rests_at_the_lower_right_edge() {
    let proj = projection(16.0 / 9.0, 0.0);
    for held in catalogue() {
        let s = stage(held, &pose(0.0, 0.0));
        let (lo, hi) = silhouette(&s, proj);
        assert!(lo.x > 0.25 && lo.x < 0.8 && hi.x > 0.55, "{held} {lo}..{hi}");
        assert!(lo.y < -0.85 && hi.y > -0.85, "{held} {lo}..{hi}");
    }
}

#[test]
fn models_stay_visible_while_walking() {
    for aspect in [1.0, 4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
        for held in [0, it::IRON_PICK, it::IRON_BLADE, it::BOW, it::BARLEY_LOAF, id::LANTERN_LOG] {
            for side in [-1.0, 1.0] {
                for step in 0..=20 {
                    let t = step as f32 / 20.0;
                    let mut p = if held == it::BOW { pose(0.0, t) } else { pose(t, 0.0) };
                    p.bob = vec2(0.02 * side, -0.022);
                    p.sway = vec2(0.07 * side, -0.07);
                    let s = stage(held, &p);
                    let (lo, hi) = silhouette(&s, projection(aspect, s.hand_aim));
                    let visible = hi.min(Vec2::ONE) - lo.max(Vec2::NEG_ONE);
                    assert!(visible.min_element() > 0.05, "{held} {t} {aspect} {lo}..{hi}");
                }
            }
        }
    }
}

#[test]
fn temporal_tracking_follows_every_part_through_a_swing() {
    let jitter = vec3(0.00031, -0.0015, 0.0);
    for aspect in [0.85, 4.0 / 3.0, 16.0 / 9.0, 2.4] {
        let proj = projection(aspect, 0.0);
        let lens = actors::HandData { proj, to_world: Mat4::IDENTITY };
        let mut previous = None;
        for held in [it::FELLSPAR_BLADE, it::IRON_PICK, it::BOW, it::BARLEY_LOAF, id::SUN_SWARD] {
            let mut last = stage(held, &pose(0.0, 0.0));
            let mut view = lens;
            assert_eq!(view.track(-jitter, &last, &mut previous), Mat4::ZERO, "item switch reused a grip");
            for frame in 1..=16 {
                let now = stage(held, &pose(frame as f32 * 0.05, 0.0));
                let mut view = lens;
                let track = view.track(jitter, &now, &mut previous);
                assert_eq!(now.list.len(), last.list.len());
                for (i, (part, before)) in now.list.iter().zip(&last.list).enumerate() {
                    let tip = Vec3::splat(0.5);
                    let current = view.proj.project_point3(point(part, tip));
                    let depth = current.z * 0.08 + 0.92;
                    let projected = track.project_point3(current.with_z((depth - 0.92) * 12.5));
                    let expected = proj.project_point3(point(before, tip));
                    assert!(projected.distance(expected) < 0.0001, "{held} frame {frame} part {i}");
                }
                last = now;
            }
        }
    }
}

const TOOLS: [u16; 5] = [it::IRON_PICK, it::COPPER_AXE, it::FELLSPAR_BLADE, it::IRON_SPADE, it::STARSTEEL_SICKLE];

// The working end is the furthest piece along the tool's local +Y,
// independent of the order in which the head and haft were emitted.
fn working_end(s: &actors::Stage) -> Vec3 {
    let axis = s.grip.unwrap().1.y_axis.truncate();
    s.list.iter().map(|a| point(a, Vec3::ZERO)).max_by(|a, b| a.dot(axis).total_cmp(&b.dot(axis))).unwrap()
}

#[test]
fn tools_rise_to_the_right_and_keep_their_working_end_visible() {
    let proj = projection(16.0 / 9.0, 0.0);
    for held in TOOLS {
        let s = stage(held, &pose(0.0, 0.0));
        let grip = s.grip.unwrap().1;
        let pivot = proj.project_point3(grip.w_axis.truncate());
        let head = proj.project_point3(working_end(&s));
        let (lo, hi) = silhouette(&s, proj);
        assert!(lo.y < -1.0 && (0.0..0.55).contains(&hi.y), "tool height {held} {lo}..{hi}");
        assert!(head.x > pivot.x && head.y > pivot.y + 0.5, "tool angle {held} {pivot} to {head}");
        for step in 0..=100 {
            let t = step as f32 / 100.0;
            let mut p = pose(t, 0.0);
            p.sway = vec2(-0.07, 0.07);
            let s = stage(held, &p);
            let ndc = proj.project_point3(working_end(&s)).truncate();
            assert!(ndc.abs().max_element() < 0.88, "head {held} {t} {ndc}");
        }
    }
}

#[test]
fn tools_lift_then_strike_toward_the_target() {
    let proj = projection(16.0 / 9.0, 0.0);
    for held in TOOLS {
        let at = |t| working_end(&stage(held, &pose(t, 0.0)));
        let rest = at(0.0);
        let lift = at(0.115);
        let strike = at(0.4);
        assert!(lift.y > rest.y && strike.y < rest.y, "stroke {held} {rest} {lift} {strike}");
        let distance = |v| proj.project_point3(v).truncate().length();
        assert!(distance(strike) < 0.5 * distance(rest), "off target {held} {strike}");
        if held == it::IRON_PICK {
            assert!(strike.z < rest.z - 0.30 && strike.x > 0.0);
        } else if held == it::FELLSPAR_BLADE {
            assert!(strike.x < -0.15);
        }
    }
}

#[test]
fn actions_leave_the_crosshair_clear() {
    catalogue_poses(|held, mut p| {
        for (side, up) in [(-1.0, 1.0), (0.0, 1.0), (1.0, 1.0), (0.0, 0.0)] {
            p.sway = vec2(0.07 * side, 0.07 * up);
            p.bob = vec2(0.04 * side, 0.032 * up);
            let s = stage(held, &p);
            for aspect in [1.0, 1.65, 16.0 / 9.0, 32.0 / 9.0] {
                let proj = projection(aspect, s.hand_aim);
                for a in &s.list {
                    let (lo, hi) = bounds(a, proj);
                    // Keep a square of at least 32 pixels at 720p open.
                    assert!(
                        lo.x * aspect > 0.045 || hi.x * aspect < -0.045 || lo.y > 0.045 || hi.y < -0.045,
                        "{held} swing={} bite={} draw={} follow={} raise={} side={side} up={up} aspect={aspect} {lo}..{hi}",
                        p.swing, p.consume, p.draw, p.follow, p.raise
                    );
                }
            }
        }
    });
}

#[test]
fn swings_settle_before_repeat_and_bites_return_to_rest() {
    for held in std::iter::once(0).chain(catalogue()) {
        let start = stage(held, &pose(0.0, 0.0));
        let swing = stage(held, &pose(0.4, 0.0));
        let rest = start.grip.unwrap().1.w_axis;
        let strike = swing.grip.unwrap().1.w_axis;
        assert!(strike.x < rest.x && strike.z < rest.z, "no inward reach for {held} {rest} to {strike}");
        if matches!(item(held).does, Use::Food { .. }) {
            let bite = stage(held, &HandPose { consume: 0.48, ..pose(0.0, 0.0) });
            assert_ne!(start.grip, bite.grip);
        }
        for p in [pose(0.75, 0.0), pose(1.0, 0.0), HandPose { consume: 1.0, ..pose(0.0, 0.0) }] {
            let end = stage(held, &p);
            assert_eq!(start.grip, end.grip);
            assert_eq!(start.list.len(), end.list.len());
            for (a, b) in start.list.iter().zip(&end.list) {
                assert_eq!(a.rows, b.rows, "did not return to rest for {held}");
            }
        }
        let hidden = stage(held, &HandPose { raise: 0.0, ..pose(0.0, 0.0) });
        assert!(hidden.list.is_empty() && hidden.grip.is_none());
    }
}

#[test]
fn bow_keeps_the_arrow_on_the_string_and_settles_at_full_draw() {
    for step in 14..=100 {
        let t = step as f32 / 100.0;
        let s = stage(it::BOW, &pose(0.0, t));
        let proj = projection(1.0, s.hand_aim);
        assert!(s.list.iter().any(|a| bounds(a, proj).0.y < -1.0), "bow leaves the lower edge at {t}");
        let shaft = s.list.iter().find(|a| arrow_shaft(a)).unwrap();
        let nock = point(shaft, Vec3::Z * 0.5);
        let strings = s.list.iter().filter(|a| bow_string(a));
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

#[test]
fn bow_releases_the_arrow_before_lowering_its_aim() {
    let drawn = stage(it::BOW, &pose(0.0, 1.0));
    let rest = stage(it::BOW, &pose(0.0, 0.0));
    let mut aim = drawn.hand_aim;
    assert_eq!(aim, 1.0);
    for step in (0..=100).rev() {
        let follow = step as f32 / 100.0;
        let s = stage(it::BOW, &HandPose { follow, ..pose(0.0, 0.0) });
        assert!(!s.list.iter().any(arrow_shaft));
        assert_eq!(s.list.len(), rest.list.len());
        assert!(s.hand_aim <= aim);
        aim = s.hand_aim;
        if step == 100 {
            assert_eq!(aim, drawn.hand_aim);
            assert_ne!(s.grip, rest.grip);
        }
        if step == 0 {
            assert_eq!(aim, 0.0);
            assert_eq!(s.grip, rest.grip);
        }
    }
}
