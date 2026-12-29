use super::*;
use std::time::Duration;

fn run(s: &mut Streamer, w: &mut World, x: f64, z: f64) {
    for _ in 0..20_000 {
        s.update(w, x, z);
        if s.settled() && !s.dirty_tree {
            s.update(w, x, z);
            return;
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    panic!("streaming never settled: {:.2}", s.progress());
}

/// Every drawn node covers its own ground exactly once.
fn check_cover(s: &Streamer) {
    // The incremental walk must match a fresh traversal in draw order.
    let mut full = Vec::new();
    let mut gaps = Vec::new();
    for &root in &s.roots {
        s.cover(root, &mut full, &mut gaps);
    }
    assert_eq!(s.drawn, full);
    let seen: FxHashSet<_> = s.drawn.iter().copied().collect();
    assert_eq!(seen.len(), s.drawn.len());
    assert_eq!(s.stand_ins, s.ready.difference(&s.wanted).copied().collect());
    for n in &s.drawn {
        assert!(s.ready.contains(n));
        let mut p = *n;
        while p.level < MAX_LEVEL as u8 {
            p = p.parent();
            assert!(!seen.contains(&p), "{n:?} overlaps {p:?}");
        }
    }
    let q = s.shared.queue.lock().unwrap();
    assert_eq!(s.in_flight, q.pending.len() + q.running.iter().flatten().count() + q.done.len());
}

#[test]
fn aprons_match_exact_neighbourhoods_across_grid_and_horizon_boundaries() {
    let mut w = World::new(8);
    let mut s = Streamer::new(StreamConfig { workers: 0, ..Default::default() }, w.generator.clone(), Arc::new(|_| 0));
    for (detail, horizon) in [(0.5, 32.), (1., 160.), (3.25, 100.), (9., 8192.), (20., 512.), (20., 32768.), (0., 160.)] {
        for (x, z) in [(0., 0.), (-32., 16.), (63.999, -64.001), (-7560.2, 2007.8)] {
            s.configure(detail, horizon);
            s.update(&mut w, x, z);
            for (apron, pad) in [(&s.want_lit, 1), (&s.want_blocks, 2)] {
                let mut expected = FxHashSet::default();
                for n in s.wanted.iter().filter(|n| n.level == 0) {
                    for dz in -pad..=pad {
                        for dx in -pad..=pad {
                            expected.insert(ColPos::new(n.x + dx, n.z + dz));
                        }
                    }
                }
                assert_eq!(apron.iter().collect::<FxHashSet<_>>(), expected);
                assert!(expected.iter().all(|p| apron.contains(p)));
            }
            assert_eq!(s.stage.len(), s.want_blocks.iter().count());
            check_cover(&s);
        }
    }
}

fn far_result(n: Node, count: usize) -> Done {
    let quads = vec![crate::mesh::Quad { a: 0, b: 0, light: [0; 2] }; count];
    Done::Far(n, vec![(0, SectionMesh { quads, ..Default::default() })], 0)
}

#[test]
fn upload_bursts_leave_meshes_in_order_without_delaying_reads_or_cancellation() {
    let node = |x| Node { level: 1, x, z: 0 };
    let far = |x, count| far_result(node(x), count);
    let wanted = |n: Node| n.x < 4;
    let p = ColPos::new(0, 0);
    let done = vec![far(0, 40_000), far(1, 30_000), far(2, 500), far(9, 100), Done::ReadFailed(p, "read failed".into()), far(3, 200_000)];
    let mut q = Queue { quads: done.iter().map(Done::quads).sum(), done, ..Default::default() };
    assert!(q.full());
    let batch = q.take_frame(1.0, wanted);
    assert!(matches!(batch.as_slice(), [Done::Far(a, ..), Done::Far(gone, ..), Done::ReadFailed(..)] if *a == node(0) && *gone == node(9)));
    assert_eq!(q.quads, 230_500);
    assert!(!q.full());
    let batch = q.take_frame(1.0, wanted);
    assert!(matches!(batch.as_slice(), [Done::Far(a, ..), Done::Far(b, ..)] if *a == node(1) && *b == node(2)));
    assert_eq!(q.quads, 200_000);
    assert_eq!(q.take_frame(1.0, wanted).len(), 1, "an oversized mesh must still advance");
    assert_eq!(q.quads, 0);
    assert!(q.done.is_empty());
}

#[test]
fn edits_and_replans_invalidate_deferred_results_before_upload() {
    let mut w = World::new(8);
    let cfg = StreamConfig { detail: 0., horizon: 32_768., workers: 0 };
    let mut s = Streamer::new(cfg, w.generator.clone(), Arc::new(|_| 0));
    let node = |x| Node { level: MAX_LEVEL as u8, x, z: 0 };
    let change = |s: &mut Streamer, x, height| {
        s.show_changes(ColPos::new(x << MAX_LEVEL, 0), Skyline { top: [height; CS2], block: [1; CS2] });
    };
    // Complete a far-only view, then finish four refreshes together.
    s.update(&mut w, 0., 0.);
    {
        let mut q = s.shared.queue.lock().unwrap();
        q.pending.clear();
        q.done.extend(s.wanted.iter().map(|&n| Done::Far(n, Vec::new(), 0)));
    }
    s.update(&mut w, 0., 0.);
    assert!(s.settled());
    for x in [0, 1, 2, 8] { change(&mut s, x, 100); }
    {
        let mut q = s.shared.queue.lock().unwrap();
        assert_eq!(q.pending.len(), 4);
        q.pending.clear();
        q.done.extend([0, 1, 2, 8].map(|x| far_result(node(x), 40_000)));
        q.quads = q.done.iter().map(Done::quads).sum();
    }
    s.events.clear();
    s.update(&mut w, 0., 0.);
    assert!(matches!(s.events.as_slice(), [SceneEvent::Put(n, _)] if *n == node(0)));
    assert_eq!(s.in_flight, 3);
    check_cover(&s);
    // The second edit invalidates tile 2. A small move loses tile 8.
    change(&mut s, 2, 200);
    s.events.clear();
    s.update(&mut w, -16., 0.);
    check_cover(&s);
    let puts: Vec<_> = s.events.iter().filter_map(|e| if let SceneEvent::Put(n, _) = e { Some(*n) } else { None }).collect();
    assert_eq!(puts, [node(1)]);
    assert!(!s.ready.contains(&node(8)));
    let q = s.shared.queue.lock().unwrap();
    assert_eq!(q.quads, 0);
    assert!(q.done.is_empty());
    assert_eq!(q.pending.iter().filter(|e| e.job.request() == Request::Mesh(node(2))).count(), 1);
}

#[test]
fn partial_replacements_keep_the_draw_list_stable_until_the_branch_can_switch() {
    let w = World::new(8);
    let mut s = Streamer::new(StreamConfig { workers: 0, ..Default::default() }, w.generator.clone(), Arc::new(|_| 0));
    let parent = Node { level: 2, x: -1, z: 1 };
    let children = parent.children();
    let finer = children[1].children();
    let stable = Node { x: 0, ..parent };
    s.roots.extend([parent, stable]);
    s.interior.extend([parent, children[1]]);
    s.wanted.extend([children[0], children[2], children[3], stable]);
    s.wanted.extend(finer);
    s.ready.extend([parent, stable]);
    s.stand_ins.insert(parent);
    s.choose_drawn(true);
    let version = s.drawn_version;
    for &n in &[children[3], finer[0], finer[1], children[0], finer[2], children[2]] {
        s.ready.insert(n);
        s.choose_drawn(false);
        assert_eq!(s.drawn, [parent, stable]);
        assert_eq!(s.drawn_version, version);
        check_cover(&s);
    }
    s.ready.insert(finer[3]);
    s.choose_drawn(false);
    assert_eq!(s.drawn_version, version + 1);
    assert_eq!(s.ready, s.wanted);
    assert!(s.gaps.is_empty());
    assert!(matches!(s.events.as_slice(), [SceneEvent::Drop(n)] if *n == parent));
    check_cover(&s);
}

/// Rasterize the small test horizon into full-detail column coordinates.
fn footprint<'a>(nodes: impl IntoIterator<Item = &'a Node>) -> FxHashSet<ColPos> {
    let mut area = FxHashSet::default();
    for n in nodes {
        let size = 1 << n.level;
        for z in 0..size {
            for x in 0..size {
                assert!(area.insert(ColPos::new(n.x * size + x, n.z * size + z)));
            }
        }
    }
    area
}

#[test]
fn teleport_cancels_running_generation_even_when_returning_to_the_same_column() {
    let mut w = World::new(8);
    let (started, wait) = std::sync::mpsc::channel();
    let (release, gate) = std::sync::mpsc::channel();
    let gate = Mutex::new(Some(gate));
    let edits = Arc::new(move |col: &mut Column| {
        if let Some(gate) = gate.lock().unwrap().take() {
            started.send(col.pos).unwrap();
            let _ = gate.recv_timeout(Duration::from_secs(5));
            return 1; // Only the cancelled request had this edit.
        }
        0
    });
    let mut s = Streamer::new(StreamConfig { detail: 1.0, horizon: 180.0, workers: 1 }, w.generator.clone(), edits);
    s.update(&mut w, 0.0, 0.0);
    let blocked = wait.recv_timeout(Duration::from_secs(5)).unwrap();
    s.update(&mut w, -100_000.0, 30_000.0);
    check_cover(&s);
    assert!(!s.stage.contains_key(&blocked));
    assert!(s.shared.cancelled[0].load(Ordering::Relaxed));
    s.update(&mut w, 0.0, 0.0);
    release.send(()).unwrap();
    run(&mut s, &mut w, 0.0, 0.0);
    check_cover(&s);
    assert_eq!(w.columns[&blocked].edited, 0);
    assert_eq!(w.columns.len(), s.want_blocks.iter().count());
    assert_eq!(s.progress(), 1.0);
}

#[test]
fn paused_stream_bounds_results_and_discards_them_on_teleport() {
    let mut w = World::new(8);
    let cfg = StreamConfig { detail: 9.0, horizon: 8192.0, workers: 2 };
    let mut s = Streamer::new(cfg, w.generator.clone(), Arc::new(|_| 0));
    s.update(&mut w, 0.0, 0.0);
    let start = Instant::now();
    loop {
        let q = s.shared.queue.lock().unwrap();
        if q.full() && q.running.iter().all(Option::is_none) {
            assert!(q.done.len() <= 128 + cfg.workers);
            assert!(!q.pending.is_empty());
            break;
        }
        drop(q);
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }
    s.configure(1.0, 160.0);
    run(&mut s, &mut w, -100_000.0, -20_000.0);
    check_cover(&s);
    assert_eq!(s.stage.len(), s.want_blocks.iter().count());
    assert_eq!(w.columns.len(), s.want_blocks.iter().count());
    assert!(w.columns.keys().all(|p| s.want_blocks.contains(p)));
    assert!(s.unloaded.is_empty());
    let shared = Arc::downgrade(&s.shared);
    s.update(&mut w, 0.0, 0.0);
    drop(s);
    assert!(shared.upgrade().is_none(), "a worker outlived its stream");
}

#[test]
fn changing_horizon_keeps_coarse_and_fine_stand_ins_until_replaced() {
    let mut w = World::new(8);
    let cfg = StreamConfig { detail: 2.0, horizon: 700.0, workers: 2 };
    let mut s = Streamer::new(cfg, w.generator.clone(), Arc::new(|_| 0));
    run(&mut s, &mut w, 0.0, 0.0);
    let old = *s.drawn.iter().find(|n| n.level >= 3).unwrap();
    let x = (old.x as f64 + 0.5) * old.size() as f64;
    let z = (old.z as f64 + 0.5) * old.size() as f64;
    s.configure(2.0, 100.0);
    s.update(&mut w, x, z);
    check_cover(&s);
    assert!(s.drawn.contains(&old), "lost the parent above the new roots");
    run(&mut s, &mut w, x, z);
    assert!(!s.ready.contains(&old));
    let centre = Node::column(ColPos::of_block(x as i32, z as i32));
    assert!(s.drawn.contains(&centre));
    s.configure(2.0, 700.0);
    s.update(&mut w, x + 250.0, z);
    check_cover(&s);
    assert!(!s.wanted.contains(&centre));
    assert!(s.drawn.contains(&centre), "lost finer meshes before their replacement");
    run(&mut s, &mut w, x + 250.0, z);
    check_cover(&s);
    assert_eq!(s.ready, s.wanted);
}

#[test]
fn late_distant_edits_coalesce_without_publishing_a_stale_mesh() {
    let mut w = World::new(8);
    let cfg = StreamConfig { detail: 1.0, horizon: 200.0, workers: 2 };
    let mut s = Streamer::new(cfg, w.generator.clone(), Arc::new(|_| 0));
    s.update(&mut w, 0.0, 0.0);
    let start = Instant::now();
    let n = loop {
        let q = s.shared.queue.lock().unwrap();
        if let Some(Done::Far(n, ..)) = q.done.iter().find(|d| matches!(d, Done::Far(n, ..) if n.level == 1)) {
            break *n;
        }
        drop(q);
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    };
    let p = ColPos::new(n.x << 1, n.z << 1);
    for height in [170, 190] {
        s.show_changes(p, Skyline { top: [height; CS2], block: [crate::block::id::MARBLE as u8; CS2] });
    }
    run(&mut s, &mut w, 0.0, 0.0);
    check_cover(&s);
    let far = s.wanted.iter().filter(|n| n.level > 0).count();
    assert_eq!(s.counters().far.load(Ordering::Relaxed) as usize, far + 1);
    let mut puts = s.events.iter().filter_map(|e| match e {
        SceneEvent::Put(node, sections) if *node == n => Some(sections),
        _ => None,
    });
    let sections = puts.next().unwrap();
    assert!(puts.next().is_none());
    let expected = mesh_far(&generate_far(&w.generator, 1, n.x, n.z, Some(&s.shared.overlay)));
    assert_eq!(sections.len(), expected.len());
    for ((y, mesh), (ey, em)) in sections.iter().zip(expected) {
        assert_eq!(*y, ey);
        assert_eq!(mesh.quads, em.quads);
    }
}

#[test]
fn restored_edits_have_outlines_before_movement_and_survive_unload() {
    let mut w = World::new(8);
    let p = ColPos::new(0, 0);
    let edits = Arc::new(move |col: &mut Column| {
        if col.pos != p {
            return 0;
        }
        let sec = section_of(350).unwrap();
        Arc::make_mut(&mut col.blocks[sec]).set(vi(3, 350 & 31, 3), crate::block::id::MARBLE);
        Arc::make_mut(&mut col.sky)[3 * CS + 3] = 351;
        1 << sec
    });
    let mut s = Streamer::new(StreamConfig { detail: 1.0, horizon: 200.0, workers: 2 }, w.generator.clone(), edits);
    run(&mut s, &mut w, 0.0, 0.0);
    assert_eq!(s.shared.overlay.read().unwrap()[&p].top[3 * CS + 3], 351);
    w.set(3, 351, 3, crate::block::id::MARBLE).unwrap();
    s.update(&mut w, 10_000.0, -10_000.0);
    assert_eq!(s.shared.overlay.read().unwrap()[&p].top[3 * CS + 3], 352);
    assert!(s.unloaded.iter().any(|(pos, l)| *pos == p && l.unsaved && l.edited != 0));
}

#[test]
fn realm_outlines_compare_saved_and_live_edits_to_the_original_until_eviction() {
    use crate::block::id;
    use crate::worldgen::Dimension;
    use crate::worldgen::far::UNCHANGED;

    // Both columns contain generated landmarks that must stay out of the overlay.
    for (dimension, z) in [(Dimension::Cinder, -72), (Dimension::Aether, -104)] {
        let mut w = World::in_dimension(2026, dimension);
        let p = ColPos::of_block(0, z);
        let wz = p.z * 32 + 3;
        let i = 3 * CS + 3;
        let edits = Arc::new(move |col: &mut Column| {
            if col.pos != p {
                return 0;
            }
            let sec = section_of(350).unwrap();
            Arc::make_mut(&mut col.blocks[sec]).set(vi(3, 350 & 31, 3), id::MARBLE);
            Arc::make_mut(&mut col.sky)[i] = 351;
            1 << sec
        });
        let mut s = Streamer::new(StreamConfig { detail: 0.5, horizon: 32.0, workers: 1 }, w.generator.clone(), edits);
        let check = |s: &Streamer, block: u16| {
            let lines = s.shared.overlay.read().unwrap();
            let line = &lines[&p];
            assert_eq!(line.top.iter().filter(|&&t| t != UNCHANGED).count(), 1);
            assert_eq!((line.top[i], line.block[i]), (351, block as u8));
        };
        run(&mut s, &mut w, 16.0, z as f64);
        assert_eq!(s.natural.len(), w.columns.len());
        assert!(s.natural[&p].top[i] < 351);
        check(&s, id::MARBLE);

        w.set(3, 350, wz, id::FELT_RED).unwrap();
        s.update(&mut w, 15.0, z as f64);
        check(&s, id::FELT_RED);
        w.set(3, 350, wz, id::AIR).unwrap();
        s.update(&mut w, 16.0, z as f64);
        assert!(!s.shared.overlay.read().unwrap().contains_key(&p));

        w.set(3, 350, wz, id::FELT_RED).unwrap();
        s.update(&mut w, 10_000.0, 10_000.0);
        assert!(!w.columns.contains_key(&p));
        assert!(!s.natural.contains_key(&p));
        check(&s, id::FELT_RED);
        let f = generate_far(&w.generator, 1, p.x >> 1, p.z >> 1, Some(&s.shared.overlay));
        assert!(f.blocks.contains(&(id::FELT_RED as u8)));
    }
}

#[test]
fn edited_lights_survive_neighbour_unload_and_relight() {
    use crate::block::{id, reg};
    use crate::light::{SUN, dim};

    let mut w = World::new(8);
    let mut s = Streamer::new(StreamConfig { detail: 0.5, horizon: 32.0, workers: 1 }, w.generator.clone(), Arc::new(|_| 0));
    run(&mut s, &mut w, 16.0, 16.0);
    assert!(s.natural.is_empty());
    let pos = ColPos::new(0, 0);
    let east = pos.offset(1, 0);
    let y = 350;
    for block in [id::LANTERN_WARM, id::LANTERN_CYAN, id::AIR] {
        w.set(31, y, 16, block).unwrap();
        let expected = SUN | dim(reg().emitted(block), 1);
        assert_eq!(w.light_at(32, y, 16), expected);

        // Move just far enough to evict the east neighbour but keep the
        // unsaved source column. The new light pass only sees its glow list.
        s.update(&mut w, -160.0, 16.0);
        assert!(!w.columns.contains_key(&east));
        assert!(w.columns[&pos].unsaved);
        run(&mut s, &mut w, 16.0, 16.0);
        assert!(w.ready(32, 16));
        assert_eq!(w.light_at(32, y, 16), expected, "reloaded neighbour of block {block}");
        let entries = w.columns[&pos].col.glow.iter().filter(|&&p| p == pack_local(31, y, 16)).count();
        assert_eq!(entries, usize::from(block != id::AIR));
    }
}

#[test]
fn walking_keeps_ground_covered_and_memory_bounded() {
    let mut w = World::new(8);
    let cfg = StreamConfig { detail: 2.0, horizon: 700.0, workers: 4 };
    let mut s = Streamer::new(cfg, w.generator.clone(), Arc::new(|_| 0));
    run(&mut s, &mut w, 0.0, 0.0);
    check_cover(&s);
    let first = w.columns.len();
    let mut previous = footprint(&s.drawn);
    for i in 1..30 {
        // Do not wait: the tree must stay valid while work is pending.
        s.update(&mut w, i as f64 * 33.0, i as f64 * 7.0);
        check_cover(&s);
        let current = footprint(&s.drawn);
        let wanted = footprint(&s.wanted);
        assert!(previous.intersection(&wanted).all(|p| current.contains(p)), "lost ground at step {i}");
        previous = current;
    }
    run(&mut s, &mut w, 1000.0, 200.0);
    check_cover(&s);
    assert_eq!(footprint(&s.drawn), footprint(&s.wanted));
    assert!(w.columns.len() < first * 5, "{} columns after walking, {first} at first", w.columns.len());
}

#[test]
fn edits_remesh_immediately() {
    let mut w = World::new(9);
    let mut s = Streamer::new(StreamConfig { detail: 2.0, horizon: 200.0, workers: 3 }, w.generator.clone(), Arc::new(|_| 0));
    run(&mut s, &mut w, 16.0, 16.0);
    s.events.clear();
    let y = w.sky_at(16, 16);
    w.set(16, y, 16, crate::block::id::MARBLE).unwrap();
    s.update(&mut w, 16.0, 16.0);
    assert!(s.events.iter().any(|e| matches!(e, SceneEvent::PutSection(..))));
    assert!(w.dirty.is_empty());
}

#[test]
fn failed_columns_never_enter_the_world_and_can_be_retried() {
    let mut w = World::new(2026);
    let loadable = Arc::new(AtomicBool::new(false));
    let permit = loadable.clone();
    let target = ColPos::new(0, 0);
    let edits = Arc::new(move |col: &mut Column| {
        if col.pos == target && !permit.load(Ordering::Acquire) {
            return Err(std::io::Error::other("read failed"));
        }
        Ok(if col.pos == target { 1 << 5 } else { 0 })
    });
    let config = StreamConfig { detail: 1.0, horizon: 180.0, workers: 2 };
    let mut s = Streamer::checked(config, w.generator.clone(), edits);
    for _ in 0..10_000 {
        s.update(&mut w, 0.5, 0.5);
        if s.read_error.is_some() && s.in_flight == 0 { break; }
        std::thread::sleep(Duration::from_micros(500));
    }
    assert_eq!(s.read_error.as_deref(), Some("read failed"));
    assert!(!w.columns.contains_key(&target) && !s.settled());
    loadable.store(true, Ordering::Release);
    s.retry_reads();
    run(&mut s, &mut w, 0.5, 0.5);
    assert_eq!(w.columns[&target].edited, 1 << 5);
    assert!(s.read_error.is_none());
    check_cover(&s);
}
