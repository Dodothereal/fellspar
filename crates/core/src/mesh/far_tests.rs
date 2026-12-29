use super::*;

fn shading(q: &Quad) -> u32 {
    (q.a >> 30) | (q.b >> 26) << 2
}

#[test]
fn distant_height_range_includes_both_packed_layers() {
    let mut f = FarColumn { rime: Vec::new(), level: 4, layer_level: 3, sy0: -2, sections: 2, wall: 0, blocks: vec![0; P2 * (CS * 2 + 2)] };
    for z in 1..=CS {
        f.blocks[pi(4, 5, z)] = id::BASALT as u8;
        f.blocks[pi(6, CS + 18, z)] = id::CHALK as u8;
    }
    let sections = mesh_far(&f);
    assert_eq!(sections.len(), 1);
    let (sy, m) = &sections[0];
    assert_eq!((*sy, m.empty_y), (-1, [4 * 4, (32 - 18) * 4]));
    // A long horizontal strip grows in Z, never in height.
    assert!(m.quads.iter().any(|q| q.face() == 2 && q.size().1 == 256));
}

#[test]
fn distant_terraces_keep_one_quad_and_shade_only_the_supported_edge() {
    let mut f = FarColumn { rime: Vec::new(), level: 2, layer_level: 2, sy0: 0, sections: 1, wall: 0, blocks: vec![0; P3] };
    for z in 6..14 {
        for x in 4..6 {
            f.blocks[pi(x, 5, z)] = id::CHALK as u8;
        }
        f.blocks[pi(3, 6, z)] = id::BASALT as u8;
    }
    // A single leaf at one end should not shade the entire opposite edge.
    f.blocks[pi(6, 6, 6)] = id::DUSK_LEAF as u8;
    let sections = mesh_far(&f);
    let tops: Vec<_> = sections[0].1.quads.iter().filter(|q| q.face() == 2 && q.origin()[1] == 40).collect();
    assert_eq!(tops.len(), 1);
    assert_eq!(tops[0].size(), (16, 64));
    assert_eq!(shading(tops[0]), 0xEE);
    assert_eq!(tops[0].light, [0x000F_000F; 2]);

    // A fluid uses those same bits for geometry, never for contact shade.
    for b in &mut f.blocks {
        if *b == id::CHALK as u8 {
            *b = id::WATER as u8;
        }
    }
    let sections = mesh_far(&f);
    let top = sections[0].1.quads.iter().find(|q| q.face() == 2 && q.origin()[1] == 40).unwrap();
    assert_eq!(top.size(), (16, 64));
    assert_eq!(shading(top), 0);
}

#[test]
fn a_solid_halo_cannot_hide_boundary_faces_or_fill_open_space() {
    let mut f = FarColumn { rime: Vec::new(), level: 1, layer_level: 1, sy0: -1, sections: 2, wall: -4, blocks: vec![0; (CS * 2 + 2) * P2] };
    // The solid base ends two coarse voxels below zero. Above it, the
    // matching-resolution halo predicts a continuous wall on all four sides.
    f.blocks[..(CS - 1) * P2].fill(id::BASALT as u8);
    for (x, z, hx, hz) in [(32, 7, 33, 7), (1, 7, 0, 7), (7, 32, 7, 33), (7, 1, 7, 0)] {
        for y in -2..=4 {
            let iy = (CS as i32 + 1 + y) as usize;
            f.blocks[pi(hx, iy, hz)] = id::BASALT as u8;
            f.blocks[pi(x, iy, z)] = match y {
                -2..=0 => id::BASALT,
                3 => id::LANTERN_LEAF,
                _ => id::AIR,
            } as u8;
        }
    }
    let sections = mesh_far(&f);
    for face in [0, 1, 4, 5] {
        let edge = if face & 1 == 0 { 256 } else { 0 };
        let mut spans = Vec::new();
        for (sy, m) in &sections {
            for q in &m.quads {
                let o = q.origin();
                if q.face() == face && o[(face / 2) as usize] == edge {
                    assert_eq!(q.size().0, 8);
                    assert_eq!(q.light, [0x000F_000F; 2]);
                    spans.push((sy * 32 + o[1] / 8, q.size().1 / 8));
                }
            }
        }
        spans.sort_unstable();
        assert_eq!(spans, [(-2, 2), (0, 1), (3, 1)], "face {face}");
    }
}

#[test]
fn submerged_rim_stops_where_the_padded_slice_is_fully_buried() {
    let mut f = FarColumn { rime: Vec::new(), level: 3, layer_level: 3, sy0: -1, sections: 1, wall: 0, blocks: vec![id::BASALT as u8; P3] };
    f.blocks[(P - 1) * P2..].fill(0);
    // The next coarser tile can sample this inlet one cell to either side.
    for y in CS - 2..=CS {
        f.blocks[pi(16, y, 0)] = id::WATER as u8;
    }
    let sections = mesh_far(&f);
    let rim: Vec<_> = sections[0].1.quads.iter().filter(|q| q.face() == 5).collect();
    assert_eq!(rim.len(), 1);
    assert_eq!(rim[0].origin(), [0, 29 * 8, 0]);
    assert_eq!(rim[0].size(), (256, 24));
}

#[test]
fn distant_layer_packing_preserves_world_heights_and_draw_groups() {
    for level in 4..=crate::worldgen::far::MAX_LEVEL {
        let mut f = FarColumn { rime: Vec::new(), level, layer_level: crate::worldgen::far::vertical_level(level), sy0: -1, sections: 3, wall: 0, blocks: vec![0; (CS * 3 + 2) * P2] };
        // Sea at zero, a cliff crossing the boundary of the storage
        // sections, an elevated shelf and an independent glass roof.
        f.blocks[pi(1, CS, 1)] = id::WATER as u8;
        for y in 31..=32 {
            f.blocks[pi(9, CS + 1 + y, 4)] = id::BASALT as u8;
        }
        f.blocks[pi(7, CS + 43, 9)] = id::CHALK as u8;
        f.blocks[pi(4, CS + 5, 6)] = id::ICE as u8;
        let sections = mesh_far(&f);
        assert_eq!(sections.iter().map(|(sy, _)| *sy).collect::<Vec<_>>(), [0, -1]);
        let dy = 1 << crate::worldgen::far::vertical_level(level);
        let mut tops = Vec::new();
        for (sy, m) in sections {
            assert_eq!(m.start[GROUPS] as usize, m.quads.len());
            for g in 0..GROUPS {
                for q in &m.quads[m.start[g] as usize..m.start[g + 1] as usize] {
                    if g < 6 {
                        assert_eq!(q.face() as usize, g);
                    }
                    let y = ((sy * 256 + q.origin()[1]) << level) / 8;
                    if q.face() == 2 {
                        assert_eq!(q.size(), (8, 8));
                        tops.push((y, g));
                    } else if q.face() != 3 {
                        assert_eq!(q.size().1 << level, (dy * 8) as u32);
                    }
                }
            }
        }
        tops.sort_unstable();
        assert_eq!(tops, [(0, G_BLEND), (5 * dy, G_BLEND), (33 * dy, 2), (43 * dy, 2)]);
    }
}

#[test]
fn outer_mesh_skyline_matches_the_playable_world() {
    use crate::worldgen::{Generator, column::generate, far};

    // Measure the actual draw geometry, including the final conversion
    // from storage layers to eighth-voxel offsets and renderer sections.
    // Sample all quadrants, with ocean, forests, ridges and hanging land.
    for level in 4..=far::MAX_LEVEL {
        let step = 1 << level;
        let mut errors = Vec::new();
        for (seed, cx, cz) in [(2026, 0, -1), (2026, -1, -1), (54, 1, 1), (54, -1, 0)] {
            let g = Generator::new(seed);
            let m = mesh_far(&far::generate_far(&g, level, cx, cz, None));
            for v in [2, 10, 20, 29] {
                for u in [2, 11, 22, 28] {
                    let x = (cx * 32 + u) * step + step / 2;
                    let z = (cz * 32 + v) * step + step / 2;
                    let c = generate(&g, ColPos::of_block(x, z));
                    let h = c.sky[((z & 31) * 32 + (x & 31)) as usize] as i32;
                    let mut top = None;
                    for (sy, s) in &m {
                        for q in &s.quads {
                            let [a, b, d] = q.origin();
                            let (w, l) = q.size();
                            if q.face() == 2 && (a..a + w as i32).contains(&(u * 8 + 4)) && (d..d + l as i32).contains(&(v * 8 + 4)) {
                                let y = (sy * 256 + b) * step / 8;
                                top = Some(y.max(top.unwrap_or(Y_MIN)));
                            }
                        }
                    }
                    errors.push((h - top.expect("hole in the distant surface")).abs());
                }
            }
        }
        // A thin island can vanish between samples. Bound both the
        // common error and the total contribution of large outliers.
        errors.sort_unstable();
        assert!(errors[errors.len() * 3 / 4] <= step / 4, "L{level} errors {errors:?}");
        assert!(errors.iter().sum::<i32>() * 5 <= step * errors.len() as i32, "L{level} errors {errors:?}");
    }
}

#[test]
fn flooded_shallows_keep_sun_at_the_surface_and_attenuate_at_the_bed() {
    for level in 2..=4 {
        let mut f = FarColumn { rime: Vec::new(), level, layer_level: crate::worldgen::far::vertical_level(level), sy0: -1, sections: 1, wall: 0, blocks: vec![id::BASALT as u8; P3] };
        f.blocks[(CS + 1) * P2..].fill(0);
        for y in CS - 1..=CS {
            for z in 8..12 {
                for x in 8..12 {
                    f.blocks[pi(x, y, z)] = id::WATER as u8;
                }
            }
        }
        let sections = mesh_far(&f);
        let m = &sections[0].1;
        let pool = &m.quads[m.start[G_BLEND] as usize..];
        assert_eq!(pool.len(), 1);
        assert_eq!(pool[0].size(), (32, 32));
        assert_eq!(pool[0].light, [0x000F_000F; 2]);
        let floor = m.quads.iter().find(|q| q.face() == 2 && q.origin()[0] == 7 * 8 && q.origin()[2] == 7 * 8).unwrap();
        let light = 15u32.saturating_sub(2 << crate::worldgen::far::vertical_level(level));
        assert_eq!(floor.light, [light * 0x0001_0001; 2]);
    }
}

#[test]
fn shallow_l1_beds_keep_interior_light_at_all_four_tile_corners() {
    let mut f = FarColumn { rime: Vec::new(), level: 1, layer_level: 1, sy0: -1, sections: 2, wall: -4, blocks: vec![0; (CS * 2 + 2) * P2] };
    let bed = CS - 2;
    f.blocks[..(bed + 1) * P2].fill(id::BASALT as u8);
    f.blocks[(bed + 1) * P2..(CS + 1) * P2].fill(id::WATER as u8);
    // The skirt adds another layer of artificial water beside the solid bed.
    for i in 0..P {
        for (x, z) in [(0, i), (P - 1, i), (i, 0), (i, P - 1)] {
            f.blocks[pi(x, bed, z)] = id::WATER as u8;
        }
    }
    for sky in [15u32, 10] {
        if sky == 10 {
            f.blocks[(CS + 4) * P2..(CS + 5) * P2].fill(id::CHALK as u8);
        }
        let (_, m) = mesh_far(&f).into_iter().find(|(sy, _)| *sy == -1).unwrap();
        let floor = &m.quads[m.start[2] as usize..m.start[3] as usize];
        assert_eq!(floor.len(), 1, "a bright border split the flat bed");
        assert_eq!(floor[0].origin(), [0, bed as i32 * 8, 0]);
        assert_eq!(floor[0].size(), (256, 256));
        assert_eq!(floor[0].light, [(sky - 4) * 0x0001_0001; 2]);
        for face in [0, 1, 4, 5] {
            let rim = &m.quads[m.start[face] as usize..m.start[face + 1] as usize];
            assert_eq!(rim.len(), 1);
            assert_eq!(rim[0].light, [sky * 0x0001_0001; 2]);
        }
        assert_eq!(m.quads[m.start[G_BLEND] as usize].light, [sky * 0x0001_0001; 2]);
    }
}

#[test]
fn distant_ocean_merges_only_below_dark_water_and_keeps_air_pockets() {
    let mut f = FarColumn { rime: Vec::new(), level: 3, layer_level: 3, sy0: -1, sections: 1, wall: -96, blocks: vec![id::BASALT as u8; P3] };
    f.blocks[(CS + 1) * P2..].fill(0);
    f.blocks[(CS - 12 + 1) * P2..(CS + 1) * P2].fill(id::WATER as u8);
    let sections = mesh_far(&f);
    let m = &sections[0].1;
    let bed = &m.quads[m.start[2] as usize..m.start[3] as usize];
    assert_eq!(bed.len(), 1);
    assert_eq!(bed[0].origin()[1], (CS as i32 - 6) * 8);
    assert_eq!(bed[0].light, [0; 2]);
    assert_eq!(m.quads.len() - m.start[G_BLEND] as usize, 1);
    assert_eq!(f.blocks[pi(16, CS - 8, 16)], id::WATER as u8);

    f.blocks[pi(16, CS - 8, 16)] = 0;
    let sections = mesh_far(&f);
    let m = &sections[0].1;
    let bed = &m.quads[m.start[2] as usize..m.start[3] as usize];
    assert_eq!(bed[0].origin()[1], (CS as i32 - 12) * 8);
    let water = &m.quads[m.start[G_BLEND] as usize..];
    assert!(water.iter().any(|q| q.face() == 2 && q.origin()[1] == (CS as i32 - 9) * 8));
}

#[test]
fn distant_calm_surfaces_join_across_unused_bank_shading_but_keep_skylight() {
    for fluid in [id::WATER, id::EMBERFLOW] {
        let mut f = FarColumn { rime: Vec::new(), level: 1, layer_level: 1, sy0: 0, sections: 1, wall: 0, blocks: vec![0; P3] };
        for z in 6..14 {
            for x in 4..12 {
                f.blocks[pi(x, 5, z)] = fluid as u8;
            }
            f.blocks[pi(3, 6, z)] = id::BASALT as u8;
        }
        let tops = |f: &FarColumn| {
            let tex = reg().tex[fluid as usize][0] as u32;
            mesh_far(f).remove(0).1.quads.into_iter().filter(|q| q.face() == 2 && q.tex() == tex).collect::<Vec<_>>()
        };
        let open = tops(&f);
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].origin(), [24, 40, 40]);
        assert_eq!(open[0].size(), (64, 64));
        assert_eq!(shading(&open[0]), 0);
        assert_eq!(open[0].light, [0x000F_000F; 2]);

        // A shelf above half the pool still needs a transition in light.
        for z in 6..14 {
            for x in 4..8 {
                f.blocks[pi(x, 9, z)] = id::BASALT as u8;
            }
        }
        let covered = tops(&f);
        assert!(covered.iter().any(|q| q.light == [0x000A_000A; 2]));
        assert!(covered.iter().any(|q| q.light == [0x000F_000F; 2]));
        assert!(covered.iter().all(|q| shading(q) == 0));
        assert_eq!(covered.iter().map(|q| q.size().0 * q.size().1).sum::<u32>(), 64 * 64);
    }
}

#[test]
fn distant_water_masks_match_individual_fluid_faces_at_edges_and_under_ice() {
    // All cells are above sea level with no opaque roof. The ordinary
    // volume path can therefore supply an exact, uniformly lit reference.
    let mut f = FarColumn { rime: Vec::new(), level: 1, layer_level: 1, sy0: 0, sections: 1, wall: 0, blocks: vec![0; P3] };
    for z in [1, 2, 3, 10, 11, 12, 13, 30, 31, 32] {
        for x in 1..=CS {
            f.blocks[pi(x, 6, z)] = id::WATER as u8;
            f.blocks[pi(x, 7, z)] = id::WATER as u8;
        }
    }
    // A single row can mix enclosed tops, open sides, a hole underneath
    // and a frozen patch. The sides and underside must stay in draw order.
    f.blocks[pi(4, 7, 11)] = 0;
    f.blocks[pi(8, 6, 11)] = 0;
    f.blocks[pi(12, 8, 11)] = id::ICE as u8;
    f.blocks[pi(16, 7, 11)] = id::EMBERFLOW as u8;

    for level in [1, 2] {
        f.level = level;
        f.layer_level = crate::worldgen::far::vertical_level(level);
        let mut v = Volume::default();
        v.from_far(&f, 0);
        v.light.fill(15);
        let reference = mesh(&v);
        let sections = mesh_far(&f);
        assert_eq!(sections.len(), 1);
        let (sy, m) = &sections[0];
        assert_eq!((*sy, m.start, m.links, m.sunlit), (0, reference.start, reference.links, reference.sunlit));
        assert_eq!(m.quads, reference.quads);
    }
}

#[test]
fn distant_rime_footprints_track_the_playable_forest() {
    use crate::worldgen::Generator;
    // Project the actual upward-facing quads onto the same one-block
    // grid as the playable trees. Sample a full L3 tile in Frostfell.
    for (expanded, cx, cz) in [(false, -96, -56), (true, 120, -208)] {
        let mut g = Generator::new(9981);
        g.expanded = expanded;
        check_rime_tile(&g, cx, cz);
    }
}

fn check_rime_tile(g: &crate::worldgen::Generator, cx: i32, cz: i32) {
    use crate::worldgen::{column::generate, far::generate_far};
    let mut near = vec![false; 256 * 256];
    for dz in 0..8 {
        for dx in 0..8 {
            let c = generate(g, ColPos::new(cx + dx, cz + dz));
            for z in 0..CS {
                for x in 0..CS {
                    let y = c.sky[z * CS + x] as i32;
                    let i = (dz as usize * CS + z) * 256 + dx as usize * CS + x;
                    near[i] = (0..y).rev().any(|k| matches!(c.get(x, k, z), id::RIME_LOG | id::RIME_LEAF));
                }
            }
        }
    }
    assert!(near.iter().filter(|&&b| b).count() > 10_000);
    let leaf = reg().face_tex(id::RIME_LEAF, 2) as u32;
    for level in 1..=3 {
        let mut far = vec![false; near.len()];
        for dz in (0..8).step_by(1 << level) {
            for dx in (0..8).step_by(1 << level) {
                let f = generate_far(g, level, (cx + dx) >> level, (cz + dz) >> level, None);
                for (_, m) in mesh_far(&f) {
                    for q in &m.quads[m.start[2] as usize..m.start[3] as usize] {
                        if q.tex() != leaf { continue; }
                        let [x, _, z] = q.origin();
                        let (w, d) = q.size();
                        let blocks = |v: i32| (v << level) / 8;
                        let x0 = dx * 32 + blocks(x);
                        let x1 = dx * 32 + blocks(x + w as i32);
                        for row in dz * 32 + blocks(z)..dz * 32 + blocks(z + d as i32) {
                            far[(row * 256 + x0) as usize..(row * 256 + x1) as usize].fill(true);
                        }
                    }
                }
            }
        }
        let both = near.iter().zip(&far).filter(|(a, b)| **a && **b).count();
        let either = near.iter().zip(&far).filter(|(a, b)| **a || **b).count();
        let overlap = both as f32 / either as f32;
        assert!(overlap > 0.75, "L{level} canopy overlap {overlap}");
    }
}

#[test]
fn distant_conifers_keep_their_height_and_stay_inside_section_bounds() {
    use crate::worldgen::far::RimeTree;
    for (level, layer_level) in [(1, 1), (2, 2), (2, 1), (3, 3), (3, 2)] {
        let w = 32 << level;
        let sections = 2 << (level - layer_level);
        let mut f = FarColumn {
            level, layer_level, sy0: 0, sections, wall: 0,
            blocks: vec![0; P2 * (sections * 32 + 2)],
            rime: Vec::new(),
        };
        // Exercise both exact and partial cuts through a crown, including
        // the case where the next section has no terrain at all.
        for offset in [1, 2] {
            for (x, z) in [(0, 0), (w - 1, w - 1), (w - 2, 1), (23, 42)] {
                let base = w - (offset << level);
                f.rime.clear();
                f.rime.push(RimeTree { x: x as u8, z: z as u8, base: base as i16, height: 19, stem: 3 });
                let parts = mesh_far(&f);
                assert_eq!(parts.len(), 2);
                let mut peak = 0;
                let mut segments = Vec::new();
                for (sy, m) in parts {
                    assert!(m.sunlit);
                    for face in 0..6 {
                        for q in &m.quads[m.start[face] as usize..m.start[face + 1] as usize] {
                            assert_eq!(q.face(), face as u32);
                            let [x, y, z] = q.origin();
                            let (a, b) = q.size();
                            let (a, b) = (a as i32, b as i32);
                            let [dx, dy, dz] = match face {
                                0 | 1 => [0, b, a],
                                2 | 3 => [a, 0, b],
                                _ => [a, b, 0],
                            };
                            assert!(x >= 0 && z >= 0 && x + dx <= 256 && z + dz <= 256);
                            assert!(y >= m.empty_y[0] as i32 && y + dy <= 256 - m.empty_y[1] as i32);
                            let from = (sy * 256 + y) << level;
                            let to = from + (dy << level);
                            peak = peak.max(to / 8);
                            if face == 0 { segments.push((from / 8, to / 8)); }
                        }
                    }
                }
                assert_eq!(peak, base + 19);
                segments.sort_unstable();
                assert_eq!(segments.first().unwrap().0, base);
                let mut connected = base;
                for (from, to) in segments {
                    assert!(from <= connected);
                    connected = connected.max(to);
                }
                assert_eq!(connected, peak);
            }
        }
    }
}
