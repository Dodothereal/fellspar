use super::*;
use crate::block::with_meta;
use crate::player::BODY;
use tests::stage;

#[test]
fn fast_diagonal_move_cannot_cross_a_thin_door_or_fall_through_a_hatch() {
    let mut w = stage(0);
    w.set(8, 3, 8, id::DOOR);
    w.set(8, 3, 12, id::HATCH);
    let mut buf = vec![];
    let (p, c) = BODY.slide(&w, DVec3::new(6.5, 3.0, 6.0), DVec3::new(4.0, 0.0, 4.0), false, &mut buf);
    assert!(c.wall && (p.z - 7.7).abs() < 1e-8 && (p.x - 10.5).abs() < 1e-8, "{p} {c:?}");
    let (p, _) = BODY.slide(&w, DVec3::new(6.5, 5.125, 12.5), DVec3::new(2.0, -3.0, 0.0), false, &mut buf);
    assert!((p.y - 3.125).abs() < 1e-8 && !BODY.stuck(&w, p), "{p}");
}

#[test]
fn step_uses_the_actual_riser_height_under_a_low_lintel() {
    let mut w = stage(0);
    w.set(6, 0, 5, id::HATCH);
    w.set(6, 2, 5, id::MARBLE);
    let (p, c) = BODY.slide(&w, DVec3::new(5.5, 0.0, 5.5), DVec3::new(0.7, -0.02, 0.0), true, &mut vec![]);
    assert!(!c.wall && c.floor && p.y == 0.125 && p.x == 6.2, "{p} {c:?}");
    w.set(6, 0, 5, reg().slab_of(id::RUBBLE).unwrap());
    let (p, c) = BODY.slide(&w, DVec3::new(5.5, 0.0, 5.5), DVec3::new(0.7, -0.02, 0.0), true, &mut vec![]);
    assert!(c.wall && c.floor && p.y == 0.0 && (p.x - 5.7).abs() < 1e-8, "{p} {c:?}");
}

#[test]
fn step_and_pick_rotated_stairs_in_both_halves() {
    let mut w = stage(0);
    let stair = reg().stair_of(id::RUBBLE).unwrap();
    for (m, dir) in [DVec3::NEG_Z, DVec3::NEG_X, DVec3::Z, DVec3::X].into_iter().enumerate() {
        let centre = DVec3::new(8.5, 0.0, 8.5);
        w.set(8, 0, 8, with_meta(stair, m as u16));
        let mut p = centre - dir;
        for expected in [0.5, 1.0] {
            let (q, c) = BODY.slide(&w, p, dir * 0.46 - DVec3::Y * 0.01, true, &mut vec![]);
            assert!(c.floor && !c.wall && (q.y - expected).abs() < 1e-8 && !BODY.stuck(&w, q), "{m} {q} {c:?}");
            p = q;
            let from = centre + dir * (expected - 0.75) + DVec3::Y * 2.0;
            let h = raycast(&w, from, DVec3::NEG_Y, 2.0, false).unwrap();
            assert_eq!((h.block, h.face, h.point.y), ([8, 0, 8], 2, expected));
        }
    }
}

#[test]
fn picking_ignores_outgoing_faces_and_corner_only_intersections() {
    let mut w = stage(1);
    w.set(0, 1, 2, id::MARBLE);
    w.set(-3, 1, 2, id::GLASS);
    let h = raycast(&w, DVec3::new(0.0, 1.4, 2.5), DVec3::NEG_X, 2.0, false).unwrap();
    assert_eq!((h.block, h.face, h.distance), ([-3, 1, 2], 0, 2.0));
    w.set(4, 2, 5, id::MARBLE);
    w.set(6, 2, 6, id::GLASS);
    let h = raycast(&w, DVec3::new(4.5, 2.5, 4.5), DVec3::new(1.0, 0.0, 1.0), 4.0, false).unwrap();
    assert_eq!(h.block, [6, 2, 6]);
}

#[test]
fn source_selection_uses_visible_surface_and_skips_flow() {
    let mut w = stage(0);
    w.set(6, 2, 6, id::WATER);
    w.set(5, 2, 6, with_meta(id::WATER, 1));
    let from = DVec3::new(4.5, 2.95, 6.5);
    assert!(raycast(&w, from, DVec3::X, 4.0, true).is_none());
    let h = raycast(&w, from.with_y(2.5), DVec3::X, 4.0, true).unwrap();
    assert_eq!(h.block, [6, 2, 6]);
    let h = raycast(&w, DVec3::new(6.5, 3.5, 6.5), DVec3::NEG_Y, 3.0, true).unwrap();
    assert_eq!((h.face, h.point.y), (2, 2.875));
    w.set(6, 3, 6, id::WATER);
    assert_eq!(raycast(&w, from, DVec3::X, 4.0, true).unwrap().block, [6, 2, 6]);
    assert!(raycast(&w, from, DVec3::X, 4.0, false).is_none());
}

#[test]
fn degenerate_rays_miss_and_exact_reach_crosses_a_column_seam() {
    let mut w = stage(1);
    w.set(32, 1, 2, id::DOOR);
    let p = DVec3::new(27.0, 1.5, 2.0625);
    for (d, reach) in [(DVec3::ZERO, 5.0), (DVec3::NAN, 1.0), (DVec3::X, f64::NAN), (DVec3::X, 4.999)] {
        assert!(raycast(&w, p, d, reach, false).is_none());
    }
    let h = raycast(&w, p, DVec3::X * 3.0, 5.0, false).unwrap();
    assert_eq!((h.block, h.face, h.distance), ([32, 1, 2], 1, 5.0));
    assert!(raycast(&w, p.with_z(2.5), DVec3::X, 6.0, false).is_none());
}

#[test]
fn line_of_sight_continues_through_transparent_blocks_to_actual_solids() {
    let mut w = stage(0);
    let a = DVec3::new(2.5, 2.25, 4.5);
    let b = a.with_x(10.5);
    w.set(3, 2, 4, id::CAVE_FERN);
    w.set(4, 2, 4, id::GLASS);
    assert!(sight(&w, a, b));
    w.set(6, 2, 4, id::MARBLE);
    assert!(!sight(&w, a, b));
    w.set(6, 2, 4, reg().slab_of(id::RUBBLE).unwrap());
    assert!(!sight(&w, a, b));
    assert!(sight(&w, a.with_y(2.75), b.with_y(2.75)));
}

#[test]
fn sneaking_rechecks_footing_after_a_wall_redirects_motion() {
    let mut w = stage(0);
    w.set(4, 3, 4, id::MARBLE);
    w.set(5, 4, 4, id::MARBLE);
    w.set(5, 3, 5, id::MARBLE);
    let mut p = DVec3::new(4.7, 4.0, 5.29);
    let mut buf = vec![];
    for _ in 0..50 {
        let (q, c) = BODY.sneak(&w, p, DVec3::new(0.02, -0.01, 0.02), &mut buf);
        assert!(c.wall && c.floor && q.z < 5.3 && !BODY.stuck(&w, q), "{q} {c:?}");
        p = q;
    }
}

#[test]
fn high_speed_upward_motion_stops_at_an_inverted_slab() {
    let mut w = stage(1);
    w.set(-4, 8, 3, with_meta(reg().slab_of(id::RUBBLE).unwrap(), 1));
    let start = DVec3::new(-6.0, 2.0, 3.5);
    let (p, c) = BODY.slide(&w, start, DVec3::new(4.0, 8.0, 0.0), false, &mut vec![]);
    assert!(c.ceiling && !c.wall && !c.floor && !BODY.stuck(&w, p));
    assert!((p.y + BODY.height - 8.5).abs() < 1e-8 && p.x == -2.0);
    let h = raycast(&w, start.with_x(-3.5), DVec3::Y, 8.0, false).unwrap();
    assert_eq!((h.point.y, h.face), (8.5, 3));
}
