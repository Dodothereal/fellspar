use super::*;
use fellspar_core::mesh::Quad;
use fellspar_core::tex::Tex;

fn item(index: u32) -> Item {
    Item {
        origin: IVec3::ZERO, size: 32.0, first: 1_000 + index * 2_000, slot: MAX_SECTIONS - 1 - index,
        trim: Default::default(),
        start: [0, 0, 1, 64, 128, 193, 450, 963, 964, 965], sunlit: true, seen: true, near: true,
    }
}

// Simulate the shader's strided writes. Overlapping ranges, holes and
// overwriting the previously cached prefix must all fail the comparison.
fn expand(entries: &[Batch], prefix: u32, end: u32) -> Vec<(u32, u32)> {
    let mut quads = vec![None; (end - prefix) as usize];
    for b in entries {
        let count = b.packed >> 16;
        assert!(count <= BATCH);
        for lane in 0..64 {
            for j in (lane..count).step_by(64) {
                let at = (b.out + j).checked_sub(prefix).unwrap();
                assert!(quads[at as usize].replace((b.first + j, b.packed & 65535)).is_none());
            }
        }
    }
    quads.into_iter().map(Option::unwrap).collect()
}

#[test]
fn packed_batches_preserve_face_order_slots_and_partial_tails() {
    assert_eq!(size_of::<Batch>(), 12);
    let it = item(0);
    for faces in 0..(1 << (G_CUTOUT + 1)) {
        let expected: Vec<_> = (0..=G_CUTOUT).filter(|g| faces & (1 << g) != 0)
            .flat_map(|g| it.start[g]..it.start[g + 1]).map(|q| (it.first + q, it.slot)).collect();
        for room in [0, 255, 256, 257, 1024] {
            let mut out = 91;
            let mut data = Batches { entries: Vec::new(), limit: out + room, clipped: false };
            push_faces(&mut data, &mut out, &it, faces);
            let take = expected.len().min(room as usize);
            assert_eq!(data.clipped, take < expected.len());
            assert_eq!(expand(&data.entries, 91, out), &expected[..take]);
        }
    }
}

#[test]
fn lens_keeps_every_direction_seen_by_a_jittered_ray() {
    use crate::render::perspective;
    assert_eq!(Frustum::new(&Mat4::IDENTITY).faces, 63);
    let mut skipped = 0;
    let mut halves = 0;
    for i in 0..512 {
        let t = i as f32;
        let lens = perspective([12f32, 70., 105.][i % 3].to_radians(), [0.4, 1., 1.8, 3.][i % 4], 0.06);
        let m = lens * Mat4::from_rotation_z(t * 0.74) * Mat4::from_rotation_x(t * 0.35) * Mat4::from_rotation_y(t * 0.91);
        let f = Frustum::new(&m);
        let faces = f.faces;
        let forward = f.rays.forward();
        halves += u32::from(forward != Vec2::ZERO);
        // Sloped lava tops can be seen even when looking up.
        assert_ne!(faces & 4, 0);
        skipped += 6 - faces.count_ones();
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                let jitter = Mat4::from_translation(Vec3::new(-x, -y, 0.) / 16.);
                let ray = ((jitter * m).inverse() * Vec4::new(x, y, 0.06, 1.)).truncate();
                let horizontal = Vec2::new(ray.x, ray.z);
                assert!(forward.dot(horizontal) >= 0.0);
                // A stationary eye can still be using an older half-plane.
                for j in 0..16 {
                    let old = Vec2::from_angle(j as f32 * std::f32::consts::TAU / 16.0);
                    if f.rays.fits(old) { assert!(old.dot(horizontal) > 0.0); }
                }
                for (i, d) in [ray.x, -ray.x, ray.y, -ray.y, ray.z, -ray.z].into_iter().enumerate() {
                    if d < -1e-5 { assert_ne!(faces & (1 << i), 0, "lens {t}, ray {ray:?}, face {i}"); }
                }
            }
        }
    }
    assert!(skipped > 300);
    assert!(halves > 100 && halves < 480);
}

#[test]
fn turns_and_zoom_cannot_reuse_a_half_plane_behind_the_lens() {
    use crate::render::perspective;
    let lens = |yaw: f32, fov: f32| {
        Frustum::new(&(perspective(fov.to_radians(), 1.8, 0.06) * Mat4::from_rotation_y(yaw.to_radians()))).rays
    };
    let first = lens(0., 70.).forward();
    assert_ne!(first, Vec2::ZERO);
    assert!(lens(10., 70.).fits(first));
    assert!(lens(50., 17.).fits(first));
    assert!(!lens(50., 70.).fits(first));
    assert!(!lens(180., 17.).fits(first));
    assert!(lens(180., 17.).fits(Vec2::ZERO));
}

#[test]
fn far_cutouts_keep_order_unsorted_tails_and_partial_batches() {
    let q = |f| Quad::new(0, 8, 0, 8, 8, f, Tex::Ice as u32, 0, [0; 4]);
    let mut mesh = SectionMesh::default();
    for f in 0..6 { mesh.quads.push(q(f)); }
    for (f, n) in [1, 0, 255, 257, 4, 21].into_iter().enumerate() {
        mesh.quads.extend(std::iter::repeat_n(q(f as u32), n));
    }
    let tail = mesh.quads.len();
    mesh.quads.extend([q(1), q(2), q(7), q(0)]);
    let end = mesh.quads.len() as u32;
    mesh.start = [0, 1, 2, 3, 4, 5, 6, end, end, end];
    let it = Item { start: mesh.start, ..item(0) };
    let mut cuts = bounds::Cutouts::default();
    cuts.set(it.slot, &mesh);
    for faces in 0..64 {
        let expected: Vec<_> = mesh.quads.iter().enumerate()
            .filter(|(i, q)| *i >= tail || faces & (1 << q.face()) != 0)
            .map(|(i, _)| (it.first + i as u32, it.slot)).collect();
        for room in [0, 1, 255, 256, 257, 1024] {
            let mut out = 17;
            let mut data = Batches { entries: Vec::new(), limit: out + room, clipped: false };
            cuts.push_far(&mut data, &mut out, &it, faces);
            assert_eq!(data.clipped, expected.len() > room as usize);
            assert_eq!(expand(&data.entries, 17, out), &expected[..expected.len().min(room as usize)]);
        }
    }
}

#[test]
fn reusing_a_slot_preserves_two_sided_and_exceptional_geometry() {
    let mut vis = Visibility::default();
    let mut it = Item { slot: 2, ..item(0) };
    let q = |f, y, tex: Tex| Quad::new(0, y, 0, 8, 8, f, tex as u32, 0xff, [0; 4]);
    for (face, y, tex, count, retained) in [
        (5, 8, Tex::Ice, 300, 0),
        (5, 8, Tex::Ice, 3, 3),
        (3, 264, Tex::Ice, 300, 300),
        (2, 8, Tex::Emberflow, 300, 300),
        (6, -2, Tex::Ice, 300, 300),
        (4, 8, Tex::Ice, 300, 300),
    ] {
        let mut mesh = SectionMesh::default();
        mesh.quads.resize(count, q(face, y, tex));
        mesh.quads.push(q(7, -2, Tex::Ice));
        mesh.quads.push(q(2, 8, Tex::Water));
        let n = count as u32;
        mesh.start[G_FOLIAGE..].copy_from_slice(&[n, n + 1, n + 2]);
        it.start = mesh.start;
        vis.cutouts.set(it.slot, &mesh);
        for (d, opaque, cutout) in [(0.0, 0, n + 1), (CLOSE, retained, 0)] {
            vis.candidates.clear();
            vis.candidates.push(Candidate { index: 0, trim: Default::default(), faces: 1 << 4, distance2: d * d, centre: Vec3::ZERO, half: 17.0 });
            let mut data = Batches { entries: Vec::new(), limit: 5000, clipped: false };
            let (lists, end) = vis.append_main(&[it], &Frustum::new(&Mat4::IDENTITY), &mut data, 0);
            assert_eq!((lists.far.count, lists.cutout.count, lists.blend.count), (opaque, cutout, 1));
            assert_eq!(expand(&data.entries, 0, end).last(), Some(&(it.first + n + 1, it.slot)));
        }
    }
}

#[test]
fn dispatch_grid_covers_the_tail_with_bounded_padding() {
    for rows in 1..=MAX_BATCHES / ROW {
        for n in [(rows - 1) * ROW + 1, rows * ROW - 1, rows * ROW] {
            let (width, height) = dispatch_size(n);
            assert_eq!(height, rows);
            assert!(width <= ROW);
            assert!((n..n + rows).contains(&(width * height)));
            assert_eq!(dispatch_size(width * height), (width, height));
        }
    }
    assert_eq!(Batch::default().packed >> 16, 0);
}

#[test]
fn another_frustum_can_append_without_overwriting_the_primary_view() {
    let items = [item(0), item(1), item(2)];
    let mut vis = Visibility::default();
    for (i, x) in [0.0, 100.0, 100.5].into_iter().enumerate() {
        vis.candidates.push(Candidate {
            index: i as u32, faces: 2, distance2: [0.0, FOLIAGE_REACH.powi(2), CLOSE.powi(2)][i],
            trim: Default::default(),
            centre: Vec3::new(x, 0.0, 0.0), half: 17.0,
        });
    }
    let mut data = Batches { entries: Vec::new(), limit: 5000, clipped: false };
    let (a, offset) = vis.append_main(&items, &Frustum::new(&Mat4::IDENTITY), &mut data, 0);
    let before = expand(&data.entries, 0, offset);
    let other = Frustum::new(&Mat4::from_translation(Vec3::new(-100.0, 0.0, 0.0)));
    let (b, end) = vis.append_main(&items, &other, &mut data, offset);
    let both = expand(&data.entries, 0, end);
    assert_eq!(&both[..offset as usize], before);
    assert_eq!((a.opaque.count, a.far.count, a.cutout.count, a.blend.count), (1, 0, 514, 1));
    assert_eq!(b.opaque.start, offset);
    assert_eq!((b.opaque.count, b.far.count, b.cutout.count, b.blend.count), (1, 514, 513, 2));
    assert_eq!(both[b.blend.start as usize].1, items[2].slot);
    assert_eq!(both[b.blend.start as usize + 1].1, items[1].slot);
    assert!(!data.clipped);
}

#[test]
fn incremental_stand_order_matches_stable_sort_even_after_a_cut() {
    let mut stands: Vec<_> = (0..1024).map(|i| Stand {
        x: i, z: 0, size: 32.0, wall: 0.0, distance2: (i / 3) as f32, first: 0, count: 0,
    }).collect();
    for stride in [1, 2, 79, 1023] {
        for s in &mut stands { s.distance2 = ((s.x * stride % 1024) / 3) as f32; }
        let mut reference = stands.clone();
        reference.sort_by(|a, b| a.distance2.total_cmp(&b.distance2));
        sort_stands(&mut stands);
        assert!(stands.iter().zip(&reference).all(|(a, b)| a.x == b.x));
    }
}

#[test]
fn block_rejection_keeps_every_sunlit_section_in_the_scalar_frustum() {
    let edge = Item { origin: IVec3::new(i32::MAX - 31, 0, i32::MIN), ..item(0) };
    assert_eq!(CasterBlock::new(&[edge]).centre, edge.origin + 16);
    let mut seed = 63u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as i32
    };
    let eye = IVec3::new(89_000_000, -21, -98_000_000);
    let frac = Vec3::new(0.125, 0.75, 0.999);
    let mut visible = 0;
    let mut rejected = 0;
    for n in 0..400 {
        let mat = Mat4::from_scale(Vec3::new(1.0 / 96.0, 1.0 / 96.0, -1.0 / 800.0))
            * Mat4::from_rotation_x(n as f32 * 0.09) * Mat4::from_rotation_y(n as f32 * 1.17);
        let f = Frustum::new(&mat);
        let r = [mat.row(0), mat.row(1), mat.row(2), mat.row(3)];
        let planes = [r[3] + r[0], r[3] - r[0], r[3] + r[1], r[3] - r[1], r[3] - r[2]]
            .map(|p| p / p.truncate().length().max(1e-6));
        let base = eye + IVec3::new(next() % 4096 - 2048, 0, next() % 4096 - 2048);
        let mut items = [item(0); CasterBlock::SIZE];
        for it in &mut items {
            it.origin = base + IVec3::new(next() % 8, next() % 4, next() % 8) * 32;
            it.size = (32 << (next() % 4)) as f32;
            it.sunlit = n != 0 && next() % 3 != 0;
        }
        let block = CasterBlock::new(&items);
        let accepted = block.mask != 0 && f.touches((block.centre - eye).as_vec3() - frac, block.half);
        rejected += usize::from(!accepted);
        for (i, it) in items.iter().enumerate() {
            assert_eq!(block.mask & (1 << i) != 0, it.sunlit);
            let centre = (it.origin - eye).as_vec3() - frac + it.size * 0.5;
            let half = it.size * 0.5 + 1.0;
            let scalar = planes.iter().all(|p| p.truncate().dot(centre) + p.w + half * (p.x.abs() + p.y.abs() + p.z.abs()) >= 0.0);
            assert_eq!(f.touches(centre, half), scalar);
            if scalar && it.sunlit {
                visible += 1;
                assert!(accepted);
            }
        }
    }
    assert!(rejected > 100 && visible > 10);
}

/// Check that both lenses still see all surfaces. Reflections can see
/// faces that the main camera cannot, especially below an overhang.
#[test]
#[ignore = "requires a GPU"]
fn face_pruning_matches_full_sections_on_land_and_in_water() {
    use crate::{headless::Studio, render::{Quality, Scene, read_pixels}};
    let q = Quality { taa: false, bloom: false, shadow_size: 0, ..Default::default() };
    let mut st = Studio::new(2026, 640, 360, Default::default(), q);
    let mut total = [0u64; 2];
    for (eye, yaw) in [
        (DVec3::new(-319.5, 4.0, -895.5), 0.0),
        (DVec3::new(1152.5, 42.0, -1535.5), 0.7),
        (DVec3::new(1280.5, 300.0, -511.5), 1.0),
        (DVec3::new(1152.5, 173.0, -1535.5), 0.1),
    ] {
        let start = Scene { eye, yaw, days: 0.4, clock: 10.0, ..Default::default() };
        st.settle(&start);
        st.frame(&start);
        for i in 0..15 {
            let t = i as f32;
            let s = Scene {
                yaw: yaw + 0.43 * t,
                pitch: (t * 0.88).sin() * 0.85 - 0.41,
                roll: 0.09 * (t * 1.28).cos(),
                fov_y: [74.0f32, 18.0, 100.0][i % 3].to_radians(),
                ..start
            };
            let mut grab = |unpruned| {
                st.renderer.cut();
                let vis = &mut st.renderer.terrain.visibility;
                vis.eye = None;
                vis.prefix = None;
                vis.cutouts.unpruned = unpruned;
                st.frame(&s);
                let stats = st.renderer.terrain.stats;
                assert!(!stats.clipped);
                total[unpruned as usize] += u64::from(stats.quads_drawn);
                read_pixels(&st.renderer.gpu, &st.target)
            };
            let a = grab(true);
            let b = grab(false);
            // Even repeated unpruned captures can differ by one blue
            // quantization step in the packed HDR buffer on Metal.
            let mut steps = 0;
            for (p, q) in a.into_iter().zip(b) {
                let d = p.abs_diff(q);
                assert!(d <= 4, "missing face at {eye:?} frame {i}, delta {d}");
                steps += usize::from(d > 1);
            }
            assert!(steps < 16, "unstable image at {eye:?} frame {i}: {steps} channels");
        }
    }
    println!("pruned {} of {} submitted terrain quads", total[1] - total[0], total[1]);
    assert!(total[0] < total[1]);
}

#[test]
fn incomplete_reflection_keeps_the_main_list_and_discards_the_capture() {
    let mut batches = Batches { entries: Vec::new(), limit: 32, clipped: false };
    let mut out = 0;
    let it = Item { origin: -IVec3::splat(16), ..item(0) };
    push_range(&mut batches, &mut out, &it, 0, 5);
    let v = ViewSet {
        cam_block: IVec3::ZERO, cam_frac: Vec3::ZERO, reflect: Reflection::Above,
        main: Frustum::new(&Mat4::IDENTITY), shadows: &[], light: Vec3::Y,
    };
    let view = crate::render::reflection::View { eye: -Vec3::Y, frustum: v.main, plane: -0.5, window: false };
    let result = water::append(std::slice::from_ref(&it), &Default::default(), &v, view, None, &mut batches, &mut out);
    assert!(result.is_none());
    assert_eq!((batches.entries.len(), out, batches.clipped), (1, 5, false));
    // Let the first sector fit and the next overflow. The whole window
    // is optional, so keep only the commands that preceded it.
    batches.limit = 1100;
    let view = crate::render::reflection::View { eye: Vec3::Y, plane: 0.5, window: true, ..view };
    assert!(water::window(&[it], &Default::default(), &v, view, &mut batches, &mut out).is_none());
    assert_eq!((batches.entries.len(), out, batches.clipped), (1, 5, false));
}
