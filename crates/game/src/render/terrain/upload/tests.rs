use super::*;
use fellspar_core::chunk::SY;
use fellspar_core::mesh::{Links, Quad};
use fellspar_core::stream::StreamConfig;
use fellspar_core::worldgen::Generator;
use std::sync::Arc;

fn node(x: i32) -> Node { Node { level: 0, x, z: 0 } }

fn mesh(n: usize, tag: u32) -> SectionMesh {
    let mut m = SectionMesh {
        quads: vec![Quad { a: tag, b: 0, light: [0; 2] }; n],
        bounds_min: [0; 3],
        bounds_max: [256; 3],
        sunlit: true,
        ..Default::default()
    };
    m.start[1..].fill(n as u32);
    m
}

fn put(x: i32, n: usize, tag: u32) -> SceneEvent {
    SceneEvent::Put(node(x), vec![(0, mesh(n, tag))])
}

fn edit(x: i32, y: i32, n: usize, tag: u32) -> SceneEvent {
    SceneEvent::PutSection(node(x), y, mesh(n, tag))
}

#[test]
fn pending_keeps_only_the_latest_wanted_version() {
    let a = node(0);
    let mut p = Pending::default();
    p.events.insert((a, None), put(0, 3, 10));
    let SceneEvent::Put(_, parts) = p.newer(edit(0, 0, 1, 11)) else { panic!("lost full mesh") };
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].1.quads[0].a, 11);
    assert!(p.is_empty());

    p.events.insert((a, Some(0)), edit(0, 0, 2, 12));
    p.events.insert((a, Some(1)), edit(0, 1, 1, 13));
    p.events.insert((node(1), None), put(1, 1, 14));
    p.newer(edit(0, 0, 0, 0));
    assert_eq!(p.events.len(), 2);
    assert!(p.events.contains_key(&(a, Some(1))));
    p.newer(put(0, 1, 15));
    assert!(!p.contains(a));
    assert!(p.contains(node(1)));
    p.newer(SceneEvent::Drop(node(1)));
    assert!(p.is_empty());
}

#[test]
fn retry_pass_yields_at_its_budget_and_stops_when_nothing_was_freed() {
    let mut p = Pending::default();
    for x in 0..4 { p.events.insert((node(x), None), put(x, 2, 0)); }
    assert!(!p.due());
    p.wake();
    let mut budget = 3;
    let (a, event) = p.next(&mut budget).unwrap();
    p.events.insert((a, None), event); // still blocked
    assert!(p.next(&mut budget).is_none());
    assert!(p.due());
    budget = RETRY_QUADS;
    for x in 1..4 {
        let (n, event) = p.next(&mut budget).unwrap();
        assert_eq!(n, node(x));
        p.events.insert((n, None), event);
    }
    assert!(!p.due());
    assert!(p.next(&mut budget).is_none());
    assert_eq!(p.events.len(), 4);
}

#[test]
fn newly_blocked_mesh_cannot_steal_a_retry_after_a_drop() {
    let mut p = Pending::default();
    p.block((node(1), None), put(1, 1, 10), false);
    p.wake();
    p.block((node(0), None), put(0, 9, 20), false);
    let mut budget = RETRY_QUADS;
    let (a, e) = p.next(&mut budget).unwrap();
    assert_eq!(a, node(0));
    p.block((a, None), e, true);
    assert_eq!(p.next(&mut budget).unwrap().0, node(1));
    assert!(!p.due());
}

#[test]
fn failed_staging_can_return_just_the_new_reservation() {
    for old in [Span { at: 0, len: 4 }, Span { at: 4, len: 4 }] {
        for len in 1..=8 {
            let mut r = old.alone(8);
            let Some((_, extra)) = Span::reserve(&mut r, len, old) else {
                assert!(old.at > 0 && (5..8).contains(&len));
                assert_eq!(r.used, old.len);
                continue;
            };
            r.free(extra.at, extra.len);
            assert_eq!(r.used, 4);
            let other = r.alloc(4).unwrap();
            assert_ne!(other, old.at);
            r.free(other, 4);
            r.free(old.at, old.len);
            assert_eq!(r.alloc(8), Some(0));
        }
    }
}

fn read_buffer<T: bytemuck::Pod>(gpu: &Gpu, src: &wgpu::Buffer, offset: u64, size: u64) -> Vec<T> {
    let buf = gpu.buffer("test mesh", size, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(src, offset, &buf, 0, size);
    gpu.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buf.slice(..).get_mapped_range().unwrap();
    bytemuck::cast_slice(&bytes).to_vec()
}

fn read(gpu: &Gpu, t: &Terrain, x: i32, sy: i32) -> Vec<u32> {
    let p = t.nodes[&node(x)].parts.iter().find(|p| p.sy == sy).unwrap();
    let data = read_buffer::<Quad>(gpu, &t.quads, p.first as u64 * 16, p.start[GROUPS] as u64 * 16);
    data.iter().map(|q| q.a).collect()
}

#[test]
#[ignore = "requires a graphics adapter"]
fn packed_expansion_crosses_rows_and_preserves_a_cached_prefix() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 8);
    let mut expected = vec![[77u32, 99]];
    gpu.queue.write_buffer(&t.visible, 0, bytemuck::cast_slice(&expected));
    for i in 0..=ROW as u32 {
        let count = [1, 64, 65, 128, 129, 192, 193, 255, 256].get(i as usize).copied().unwrap_or(1);
        let slot = MAX_SECTIONS - 1 - i;
        let first = i * 256;
        t.batch_data.entries.push(Batch { first, out: expected.len() as u32, packed: slot | (count << 16) });
        expected.extend((0..count).map(|j| [first + j, slot]));
    }
    let (width, rows) = dispatch_size(t.batch_data.entries.len());
    t.batch_data.entries.resize(width * rows, Batch::default());
    t.ensure_expansion(&gpu, 1, expected.len() as u32);
    gpu.queue.write_buffer(&t.batches, 0, bytemuck::cast_slice(&t.batch_data.entries));
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    t.expand(&mut enc.begin_compute_pass(&Default::default()));
    gpu.queue.submit([enc.finish()]);
    let actual = read_buffer::<[u32; 2]>(&gpu, &t.visible, 0, expected.len() as u64 * 8);
    assert_eq!(actual, expected);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn a_large_upload_can_split_across_many_small_holes() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 256);
    t.quad_limit = 256;
    t.apply(&gpu, (0..16).map(|x| put(x, 16, x as u32)).collect());
    t.apply(&gpu, (0..16).step_by(2).map(|x| SceneEvent::Drop(node(x))).collect());
    t.apply(&gpu, (16..144).map(|x| put(x, 1, x as u32)).collect());
    assert_eq!(t.ranges.used, 256);
    assert!(!t.stats.clipped);
    let data = read_buffer::<Quad>(&gpu, &t.quads, 0, 256 * 16);
    for (&node, entry) in &t.nodes {
        let span = entry.parts[0].span();
        assert!(data[span.at as usize..span.end() as usize].iter().all(|q| q.a == node.x as u32));
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn four_children_in_two_holes_become_one_drawable_parent() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 8);
    t.quad_limit = 8;
    t.slots = (0..5).rev().collect();
    let page_bytes = (PAGE * size_of::<SectionGpu>()) as u64;
    t.sections = gpu.buffer("test slots", page_bytes, wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST);
    let parent = Node { level: 1, x: 0, z: 0 };
    let children = [node(0), node(1), Node { z: 1, ..node(0) }, Node { z: 1, ..node(1) }];
    let other = node(8);
    let child = |i: usize| SceneEvent::Put(children[i], vec![(0, mesh(1, 10 + i as u32))]);
    t.apply(&gpu, vec![child(0), child(1), put(8, 4, 20), child(2), child(3)]);
    let other_slot = t.nodes[&other].parts[0].slot;
    assert_eq!(t.nodes[&other].parts[0].first, 2);

    // The streamer announces the parent before dropping its stand-ins.
    // Move a freshly queued write while its metadata page is still open.
    let mut m = mesh(4, 0);
    for (i, q) in m.quads.iter_mut().enumerate() { q.a = 40 + i as u32; }
    m.start[1..=G_CUTOUT].fill(1);
    m.start[G_FOLIAGE] = 2;
    m.start[G_BLEND] = 3;
    let mut events = vec![put(8, 4, 21), SceneEvent::Put(parent, vec![(0, m)])];
    events.extend(children.map(SceneEvent::Drop));
    t.apply(&gpu, events);
    assert!(!t.stats.clipped && t.pending.is_empty());
    assert_eq!(t.memory(), (128, 128));
    assert_eq!(t.nodes.len(), 2);
    assert_eq!(t.nodes[&other].parts[0].slot, other_slot);
    assert_eq!(read(&gpu, &t, 8, 0), [21; 4]);
    let p = &t.nodes[&parent].parts[0];
    let (slot, first) = (p.slot, p.first);
    let data = read_buffer::<Quad>(&gpu, &t.quads, first as u64 * 16, 4 * 16);
    assert_eq!(data.iter().map(|q| q.a).collect::<Vec<_>>(), [40, 41, 42, 43]);
    let page = read_buffer::<SectionGpu>(&gpu, &t.sections, 0, page_bytes);
    assert_eq!(page[slot as usize].level, 1);
    assert_eq!(page[slot as usize].origin, [0; 3]);
    assert_eq!(page[other_slot as usize].origin, [8 * 32, 0, 0]);
    assert!(!t.pages.marked.contains(&true) && t.pages.writes.is_empty());

    let mut s = Streamer::new(StreamConfig { workers: 0, ..Default::default() }, Arc::new(Generator::new(0)), Arc::new(|_| 0));
    s.drawn = vec![parent, other];
    let v = ViewSet { cam_block: IVec3::ZERO, cam_frac: Vec3::splat(0.5), main: Frustum::new(&Mat4::IDENTITY), reflect: Reflection::Off, shadows: &[], light: Vec3::Y };
    let lists = t.prepare(&gpu, &s, &v, |_| None);
    assert_eq!((lists.opaque.count, lists.cutout.count, lists.blend.count), (1, 2, 1));
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    t.expand(&mut enc.begin_compute_pass(&Default::default()));
    gpu.queue.submit([enc.finish()]);
    let visible = read_buffer::<[u32; 2]>(&gpu, &t.visible, 8, 3 * 8);
    assert_eq!(visible, [1, 2, 3].map(|i| [first + i, slot]));
    assert_eq!(t.cull_batches.entries.len(), 1);
    assert_eq!(t.cull_batches.entries[0].first, first);
    assert_eq!(t.cull_batches.entries[0].packed, slot | (1 << 16));

    t.apply(&gpu, vec![SceneEvent::Drop(parent), SceneEvent::Drop(other)]);
    t.apply(&gpu, vec![]);
    // Removals alone must invalidate the cached visibility prefix, even
    // with an unchanged camera and stream version.
    t.prepare(&gpu, &s, &v, |_| None);
    assert!(!t.needs_expansion() && t.items.is_empty() && t.nodes.is_empty());
    assert!(t.pending.is_empty() && !t.stats.clipped);
    assert_eq!((t.ranges.used, t.slots.len()), (0, 5));
    t.apply(&gpu, vec![put(9, 8, 50)]);
    assert_eq!(read(&gpu, &t, 9, 0), [50; 8]);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn scattered_replacements_reuse_their_own_space_one_pass_per_frame() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 8);
    t.quad_limit = 8;
    t.slots = (0..7).rev().collect();
    t.apply(&gpu, vec![put(0, 1, 1), put(1, 1, 2), put(2, 1, 3), put(3, 1, 4),
        edit(0, 1, 1, 5), edit(1, 1, 1, 6), put(4, 2, 7)]);
    assert!(t.slots.is_empty());
    t.apply(&gpu, vec![put(0, 2, 10), put(1, 2, 11)]);
    assert!(t.stats.clipped && t.pending.due());
    assert_eq!(read(&gpu, &t, 0, 0), [10; 2]);
    assert_eq!(read(&gpu, &t, 1, 0), [2]);
    assert_eq!(read(&gpu, &t, 1, 1), [6]);
    t.apply(&gpu, vec![]);
    assert!(t.pending.is_empty() && !t.stats.clipped);
    assert_eq!(read(&gpu, &t, 0, 0), [10; 2]);
    assert_eq!(read(&gpu, &t, 1, 0), [11; 2]);
    assert_eq!(read(&gpu, &t, 2, 0), [3]);
    assert_eq!(read(&gpu, &t, 3, 0), [4]);
    assert_eq!(read(&gpu, &t, 4, 0), [7; 2]);
    assert_eq!((t.ranges.used, t.slots.len()), (8, 2));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn multiple_fragmented_uploads_share_one_frame_when_there_is_room_to_grow() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 16);
    t.quad_limit = 24;
    t.apply(&gpu, (0..16).map(|i| put(i, 1, i as u32 + 1)).collect());
    // Two holes, each half the size of the new mesh. This frequently
    // occurs at the full-detail boundary when crossing several columns.
    t.apply(&gpu, vec![SceneEvent::Drop(node(3)), SceneEvent::Drop(node(11)), put(16, 2, 17),
                       SceneEvent::Drop(node(4)), SceneEvent::Drop(node(13)), put(17, 2, 18)]);
    assert!(t.pending.is_empty() && !t.stats.clipped);
    assert_eq!((t.ranges.used, t.generation), (16, 1));
    for i in 0..16 {
        if !matches!(i, 3 | 4 | 11 | 13) { assert_eq!(read(&gpu, &t, i, 0), [i as u32 + 1]); }
    }
    assert_eq!(read(&gpu, &t, 16, 0), [17; 2]);
    assert_eq!(read(&gpu, &t, 17, 0), [18; 2]);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn section_growth_releases_only_the_relocated_old_span() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 8);
    t.quad_limit = 16;
    t.apply(&gpu, vec![put(0, 2, 10), put(1, 1, 11), put(2, 3, 12), put(3, 2, 13)]);
    let slot = t.nodes[&node(1)].parts[0].slot;
    t.apply(&gpu, vec![SceneEvent::Drop(node(0)), SceneEvent::Drop(node(3)), edit(1, 0, 5, 14)]);
    assert_eq!(t.ranges.used, 8);
    assert_eq!(t.generation, 0, "fragmentation alone did not require a larger buffer");
    assert_eq!(t.nodes[&node(1)].parts[0].slot, slot);
    assert_eq!(read(&gpu, &t, 1, 0), [14; 5]);
    assert_eq!(read(&gpu, &t, 2, 0), [12; 3]);
    t.quad_limit = 8;
    t.apply(&gpu, vec![edit(1, 0, 6, 15)]);
    assert!(t.stats.clipped && !t.pending.due());
    assert_eq!(read(&gpu, &t, 1, 0), [14; 5]);
    t.apply(&gpu, vec![SceneEvent::Drop(node(1)), SceneEvent::Drop(node(2))]);
    t.apply(&gpu, vec![]);
    assert!(t.pending.is_empty() && t.nodes.is_empty() && !t.stats.clipped);
    assert_eq!((t.ranges.used, t.slots.len()), (0, MAX_SECTIONS as usize));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn metadata_pages_coalesce_and_flush_the_committed_table() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let size = (PAGE * 4 * size_of::<SectionGpu>()) as u64;
    let buf = gpu.buffer("test slots", size, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC);
    let mut pages = Pages::new();
    for i in [3, 0, 1, 0] { pages.mark((i * PAGE) as u32); }
    assert!(pages.reserve(&gpu, &buf));
    assert_eq!(pages.writes.len(), 2);
    pages.mark(1);
    assert!(pages.reserve(&gpu, &buf));
    assert_eq!(pages.writes.len(), 2);
    let table = vec![SectionGpu { origin: [9, 8, 7], level: 2, bounds: [0; 4] }; 4 * PAGE];
    pages.flush(&table);
    let data = read_buffer::<SectionGpu>(&gpu, &buf, 0, size);
    for (i, section) in data.iter().enumerate() {
        assert_eq!(section.origin, if i / PAGE == 2 { [0; 3] } else { [9, 8, 7] });
    }
    assert!(!pages.marked.contains(&true));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn blocked_uploads_recover_on_the_gpu_without_losing_or_replaying_meshes() {
    let (gpu, _) = Gpu::new(None).unwrap();
    println!("Testing terrain on {}", gpu.name);
    let mut t = Terrain::with_capacity(&gpu, 8);
    t.quad_limit = 8;
    t.slots = vec![1, 0];
    t.apply(&gpu, vec![put(0, 3, 10), put(1, 5, 11)]);
    let a = node(0);
    let b = node(1);
    let slot = t.nodes[&a].parts[0].slot;
    t.apply(&gpu, vec![put(0, 6, 12)]);
    assert!(t.stats.clipped);
    assert_eq!(t.memory(), (128, 128));
    assert_eq!(read(&gpu, &t, 0, 0), [10; 3]);
    assert_eq!(read(&gpu, &t, 1, 0), [11; 5]);

    let mut s = Streamer::new(StreamConfig { workers: 0, ..Default::default() }, Arc::new(Generator::new(0)), Arc::new(|_| 0));
    s.drawn = vec![a, b];
    s.walls.insert(a, 1000);
    for (x, z) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        s.links.insert(ColPos::new(x, z), [Links::default(); SY]);
    }
    let v = ViewSet { cam_block: IVec3::ZERO, cam_frac: Vec3::splat(0.5), main: Frustum::new(&Mat4::IDENTITY), reflect: Reflection::Off, shadows: &[], light: Vec3::Y };
    t.prepare(&gpu, &s, &v, |_| None);
    assert!(t.stats.clipped && t.caves.outside);
    assert_eq!(t.stats.sections, 2);
    assert!(t.stands[0].wall < 0.0);
    for _ in 0..10 { t.apply(&gpu, vec![]); }
    assert!(t.stats.clipped && !t.stale && !t.pending.due());
    t.prepare(&gpu, &s, &v, |_| None);
    assert!(!t.needs_expansion(), "idle blocked frames keep the cached main list");

    // Edits apply to the waiting mesh, never to the retained version.
    t.apply(&gpu, vec![edit(0, 1, 2, 13), edit(0, 0, 4, 14)]);
    assert_eq!(t.nodes[&a].parts[0].slot, slot);
    assert_eq!(read(&gpu, &t, 0, 0), [10; 3]);
    t.apply(&gpu, vec![SceneEvent::Drop(b)]);
    assert!(!t.stats.clipped);
    assert_eq!(read(&gpu, &t, 0, 0), [14; 4]);
    assert_eq!(read(&gpu, &t, 0, 1), [13; 2]);
    t.prepare(&gpu, &s, &v, |_| None);
    assert!(!t.stats.clipped && !t.caves.outside);
    assert_eq!(t.stats.quads_total, 6);
    s.links.remove(&ColPos::new(1, 0));
    s.links_version += 1;
    t.prepare(&gpu, &s, &v, |_| None);
    assert!(t.caves.outside, "portal changes also invalidate a stationary view");

    // Emptying one section makes room for another in the same submission.
    t.apply(&gpu, vec![edit(0, 0, 7, 15)]);
    assert!(t.stats.clipped);
    assert_eq!(read(&gpu, &t, 0, 0), [14; 4]);
    t.apply(&gpu, vec![edit(0, 0, 6, 16), edit(0, 1, 0, 0)]);
    assert!(!t.stats.clipped);
    assert_eq!(read(&gpu, &t, 0, 0), [16; 6]);
    assert_eq!(t.slots.len(), 1);
    assert_eq!(t.ranges.used, 6);

    // Slot exhaustion must not install a partial multi-section node.
    t.apply(&gpu, vec![put(1, 1, 20)]);
    t.apply(&gpu, vec![SceneEvent::Put(a, vec![(0, mesh(1, 21)), (1, mesh(1, 22))]), put(2, 1, 23)]);
    assert!(t.stats.clipped);
    assert_eq!(read(&gpu, &t, 0, 0), [16; 6]);
    assert!(!t.nodes.contains_key(&node(2)));
    t.apply(&gpu, vec![SceneEvent::Drop(node(2)), SceneEvent::Drop(b)]);
    assert!(!t.stats.clipped);
    assert_eq!(read(&gpu, &t, 0, 0), [21]);
    assert_eq!(read(&gpu, &t, 0, 1), [22]);
    assert_eq!(t.ranges.used, 2);

    // A newer whole mesh or a world change cancels all obsolete retries.
    t.apply(&gpu, vec![edit(0, 2, 1, 24), edit(0, 1, 9, 25)]);
    assert!(t.stats.clipped);
    t.apply(&gpu, vec![put(0, 1, 26)]);
    assert!(!t.stats.clipped);
    assert_eq!(t.nodes[&a].parts.len(), 1);
    assert_eq!(read(&gpu, &t, 0, 0), [26]);
    t.apply(&gpu, vec![put(0, 9, 27)]);
    assert!(t.stats.clipped);
    assert_eq!(t.generation, 0);
    t.clear();
    assert!(t.pending.is_empty() && !t.stats.clipped);
    assert_eq!(t.ranges.used, 0);

    // The survivor has no single adjacent hole large enough for the edit.
    t.apply(&gpu, vec![put(0, 3, 28), put(1, 2, 29), put(2, 3, 30)]);
    t.apply(&gpu, vec![edit(1, 0, 8, 31), SceneEvent::Drop(a), SceneEvent::Drop(node(2))]);
    assert!(!t.stats.clipped);
    assert_eq!(read(&gpu, &t, 1, 0), [31; 8]);
    t.apply(&gpu, vec![SceneEvent::Drop(b)]);
    assert_eq!(t.ranges.used, 0);

    // Actual buffer growth must carry over bytes queued earlier this frame.
    t.quad_limit = 16;
    t.apply(&gpu, vec![put(0, 6, 30), put(1, 6, 31)]);
    assert_eq!(t.generation, 1);
    assert_eq!(read(&gpu, &t, 0, 0), [30; 6]);
    assert_eq!(read(&gpu, &t, 1, 0), [31; 6]);
    assert_eq!(t.ranges.used, 12);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn churn_under_pressure_converges_to_the_last_surviving_edits() {
    // A single large stand-in will eventually leave enough space for every
    // pending column. Until then the tiny heap and slot table fragment.
    let (gpu, _) = Gpu::new(None).unwrap();
    let mut t = Terrain::with_capacity(&gpu, 256);
    t.quad_limit = 256;
    t.slots = (0..24).rev().collect();
    let blocker = node(-1);
    let filler = (0..14).map(|y| (y, mesh(16, 0))).collect();
    t.apply(&gpu, vec![SceneEvent::Put(blocker, filler)]);
    let mut wanted = BTreeMap::<i32, BTreeMap<i32, (usize, u32)>>::new();
    let mut seed = 126_u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) % n
    };
    let mut blocked = 0;
    for frame in 0..100 {
        let mut events = Vec::new();
        for j in 0..8 {
            let x = next(6) as i32;
            let y = next(3) as i32;
            let len = next(10) as usize;
            let tag = 1 + 8 * frame + j;
            match next(10) {
                0 => {
                    events.push(SceneEvent::Drop(node(x)));
                    wanted.remove(&x);
                }
                1..=3 => {
                    events.push(put(x, len, tag));
                    let parts = wanted.entry(x).or_default();
                    parts.clear();
                    if len > 0 { parts.insert(0, (len, tag)); }
                }
                _ => {
                    let Some(parts) = wanted.get_mut(&x) else { continue };
                    events.push(edit(x, y, len, tag));
                    if len == 0 { parts.remove(&y); } else { parts.insert(y, (len, tag)); }
                }
            }
        }
        t.apply(&gpu, events);
        gpu.queue.submit([]);
        blocked += t.stats.clipped as usize;
        let mut used = [false; 256];
        let mut slots = [false; 24];
        for g in t.nodes.values() {
            for p in &g.parts {
                assert!(!std::mem::replace(&mut slots[p.slot as usize], true));
                for q in &mut used[p.first as usize..p.span().end() as usize] {
                    assert!(!std::mem::replace(q, true), "overlapping allocations at frame {frame}");
                }
            }
        }
        assert_eq!(t.ranges.used as usize, used.into_iter().filter(|v| *v).count());
        for &s in &t.slots { assert!(!std::mem::replace(&mut slots[s as usize], true)); }
        assert!(slots.into_iter().all(|v| v));
    }
    assert!(blocked > 0);
    t.apply(&gpu, vec![SceneEvent::Drop(blocker)]);
    assert!(!t.stats.clipped && t.pending.is_empty());
    assert_eq!(t.nodes.len(), wanted.len());
    for (x, sections) in wanted {
        assert_eq!(t.nodes[&node(x)].parts.len(), sections.len());
        for (y, (n, tag)) in sections {
            assert_eq!(read(&gpu, &t, x, y), vec![tag; n]);
        }
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn bridged_pages_survive_partial_failure_and_retry_exact_runs() {
    let (gpu, _) = Gpu::new(None).unwrap();
    let bytes = (PAGE * size_of::<SectionGpu>()) as u64;
    let buf = gpu.buffer("test slots", 48 * bytes, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC);
    let mut pages = Pages::new();
    for i in [2, 6, 9, 16, 40] { pages.mark((i * PAGE) as u32); }
    // Roll back after the first view was acquired. A later update can
    // reuse any covered page, including a gap in the original request.
    assert!(!pages.reserve_with(|at, size| {
        if at == 40 * bytes { return None; }
        gpu.queue.write_buffer_with(&buf, at, size)
    }));
    assert_eq!(pages.writes.len(), 1);
    assert!(!pages.marked[40]);
    for i in [0, 1, 4, 18, 21, 24, 27] { pages.mark((i * PAGE) as u32); }
    assert!(pages.reserve(&gpu, &buf));
    assert_eq!(pages.writes.len(), 3, "the second reservation must not cross an open view");
    let mut table = vec![SectionGpu { origin: [1, 2, 3], level: 2, bounds: [0; 4] }; 48 * PAGE];
    table[4 * PAGE].level = 7;
    pages.flush(&table);
    let actual = read_buffer::<SectionGpu>(&gpu, &buf, 0, 48 * bytes);
    for (i, section) in actual.iter().enumerate() {
        let written = matches!(i / PAGE, 0..=16 | 18..=27);
        assert_eq!(section.level, if written { table[i].level } else { 0 });
    }
    assert!(!pages.marked.contains(&true));

    // If a wider buffer is unavailable, acquire only adjacent runs.
    for i in [0, 1, 6, 9, 13] { pages.mark((i * PAGE) as u32); }
    let mut attempts = 0;
    assert!(pages.reserve_with(|at, size| {
        attempts += 1;
        if size.get() > 2 * bytes { return None; }
        gpu.queue.write_buffer_with(&buf, at, size)
    }));
    assert_eq!((attempts, pages.writes.len()), (5, 4));
    assert!(!pages.marked[4]);
    pages.flush(&table);
    assert!(!pages.marked.contains(&true));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn streamed_writes_survive_following_queue_writes_compaction_and_growth() {
    let (gpu, _) = Gpu::new(None).unwrap();
    const N: usize = 16_384;
    let mut t = Terrain::with_capacity(&gpu, 4 * N as u32);
    t.quad_limit = 4 * N as u32;
    t.apply(&gpu, vec![put(0, N, 1), put(1, N, 2), put(2, N, 3), put(3, N, 4), edit(3, 0, N, 5)]);
    assert_eq!(read(&gpu, &t, 3, 0), vec![5; N]);
    if cfg!(target_os = "macos") { assert_eq!(t.pending.staging.ready_count(), 1); }

    // The edit uses the recycled buffer. Packing moves it before the
    // next upload can fit, with the metadata views still open.
    t.apply(&gpu, vec![SceneEvent::Drop(node(0)), SceneEvent::Drop(node(2)),
                       edit(1, 0, N, 6), put(4, 2 * N, 7)]);
    assert!(!t.stats.clipped);
    assert_eq!(t.nodes[&node(1)].parts[0].first, 0);
    assert_eq!(read(&gpu, &t, 1, 0), vec![6; N]);
    assert_eq!(read(&gpu, &t, 3, 0), vec![5; N]);
    assert_eq!(read(&gpu, &t, 4, 0), vec![7; 2 * N]);

    t.quad_limit = 6 * N as u32;
    t.apply(&gpu, vec![edit(1, 0, N, 8), put(5, 2 * N, 9)]);
    assert_eq!((t.generation, t.ranges.used), (1, 6 * N as u32));
    assert_eq!(read(&gpu, &t, 1, 0), vec![8; N]);
    assert_eq!(read(&gpu, &t, 5, 0), vec![9; 2 * N]);
    if cfg!(target_os = "macos") { assert_eq!(t.pending.staging.ready_count(), 1); }
}
