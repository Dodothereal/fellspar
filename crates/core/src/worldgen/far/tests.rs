use super::*;

#[test]
fn distant_inn_keeps_a_replaced_roof_and_a_demolished_bay() {
    use super::super::ruins::{Ruin, nearest};
    use std::sync::Arc;

    let g = Generator::new(2026);
    let site = nearest(&g, Ruin::OrchardInn, 0, 0).unwrap();
    // Sample the centre of an L1 cell, so all four blocks in its footprint
    // have to respect the same edit when the inn is drawn again.
    let (x, z) = (site.x | 1, site.z | 1);
    let p = ColPos::of_block(x, z);
    let (u, v) = ((x & 31) as usize, (z & 31) as usize);
    let j = v * CS + u;
    let original = super::super::column::generate(&g, p);
    let roof = Skyline::natural(&original).top[j] as i32 - 1;
    assert!(roof > site.y + 5);
    assert!(Skyline::of(&g, &original).is_none());
    for (y, material) in [(roof, id::FELT_RED), (site.y - 1, id::MARBLE_TILE)] {
        let line = Skyline::from_saved(&g, p, |c| {
            for h in y..=roof {
                let section = Arc::make_mut(&mut c.blocks[section_of(h).unwrap()]);
                section.set(vi(u, (h & 31) as usize, v), if h == y { material } else { id::AIR });
            }
            Arc::make_mut(&mut c.sky)[j] = c.scan_sky(u, v);
            Ok::<_, ()>(1 << section_of(y).unwrap())
        }).unwrap().unwrap();
        assert_eq!(line.top.iter().filter(|&&t| t != UNCHANGED).count(), 1);
        let overlay = Overlay::default();
        overlay.write().unwrap().insert(p, Arc::new(line));
        let far = generate_far(&g, 1, p.x >> 1, p.z >> 1, Some(&overlay));
        let cell = |w: i32| ((w >> 1) & 31) as usize + 1;
        let i = cell(z) * FW + cell(x);
        let rows = far.blocks.as_chunks::<FW2>().0;
        let top = rows.iter().rposition(|r| r[i] != id::AIR as u8).unwrap();
        assert_eq!(rows[top][i], material as u8);
        assert_eq!(top as i32 + far.sy0 * 32, coarse_height((y + 1) as f32, 2.0));
    }
}

/// Compare every near block in a 64 by 64 patch against the distant cell
/// covering that block. Using only coarse centres misses disappearing banks,
/// overhanging crowns and island edges. The reference is the playable column,
/// including displaced cliff faces and flora, not another call to surface().
fn compare_patch(cx: i32, cz: i32, levels: u32, mut visit: impl FnMut(usize, (i32, u16), (i32, u16))) {
    let g = Generator::new(2026);
    for dz in 0..2 {
        for dx in 0..2 {
            let p = ColPos::new(cx + dx, cz + dz);
            let near = super::super::column::generate(&g, p);
            for l in 1..=levels {
                let f = generate_far(&g, l, p.x >> l, p.z >> l, None);
                let cell = |v: i32| ((v >> l) & 31) as usize + 1;
                let rows = f.blocks.as_chunks::<FW2>().0;
                for z in 0..CS {
                    for x in 0..CS {
                        let h = near.sky[z * CS + x] as i32;
                        let k = cell(p.z * 32 + z as i32) * FW + cell(p.x * 32 + x as i32);
                        let j = rows.iter().rposition(|r| reg().absorb[r[k] as usize] != 0).unwrap();
                        let y = (f.sy0 * 32 + j as i32) << f.layer_level;
                        visit(l as usize - 1, (h, near.get(x, h - 1, z)), (y, rows[j][k] as u16));
                    }
                }
            }
        }
    }
}

#[test]
fn rocky_skyline_and_biome_caps_follow_the_playable_columns() {
    // The Crags, Whitecrown and the banded Stairlands.
    let mut error = [0; 4];
    let mut caps = [0; 4];
    for (x, z) in [(-38, -88), (28, 24), (16, 4)] {
        compare_patch(x, z, 4, |i, (h, b), (y, v)| {
            error[i] += (h - y).abs();
            caps[i] += i32::from(b == v);
        });
    }
    let count = (12 * CS2) as f32;
    for i in 0..4 {
        let mae = error[i] as f32 / count;
        let agreement = caps[i] as f32 / count;
        assert!(mae < [1.15, 2.25, 6.5, 11.0][i], "L{} mean absolute height error {mae}", i + 1);
        assert!(agreement > [0.88, 0.81, 0.70, 0.61][i], "L{} cap agreement {agreement}", i + 1);
    }
}

#[test]
fn banks_crowns_and_hanging_shelves_keep_their_footprints() {
    // Intersection over union penalises both lost and invented features.
    // The fixtures include a shallow, winding shore, three densities of
    // woodland, a thin apron over a fen and the mountain overlook.
    let check = |patches: &[(i32, i32)], matches: fn(i32, u16) -> bool, minimum: [f32; 4]| {
        let mut both = [0; 4];
        let mut either = [0; 4];
        let mut same = [0; 4];
        for &(x, z) in patches {
            compare_patch(x, z, 4, |i, (h, b), (y, v)| {
                let (a, c) = (matches(h, b), matches(y, v));
                both[i] += i32::from(a && c);
                either[i] += i32::from(a || c);
                same[i] += i32::from(a && c && b == v);
            });
        }
        for i in 0..4 {
            let overlap = both[i] as f32 / either[i] as f32;
            assert!(overlap > minimum[i], "{patches:?} L{} overlap {overlap}", i + 1);
        }
        (both, same)
    };
    check(&[(16, -12)], |_, b| b == id::WATER || b == id::ICE, [0.97, 0.92, 0.84, 0.70]);
    check(&[(-10, 18), (45, -51)], |y, _| y > 140, [0.97, 0.94, 0.89, 0.78]);
    // The old Duskwood transect is now sparse Moon Grove. Include an
    // interior of each of the dense forest types in the coverage sample.
    let (both, same) = check(&[(-100, 100), (46, -130), (30, -140), (156, -138), (60, -16), (34, -45)], |_, b| reg().flags(b) & F_LEAVES != 0 || b == id::LUMEN_CAP, [0.79, 0.70, 0.54, 0.39]);
    for i in 0..4 {
        assert!(same[i] * 100 >= both[i] * 90, "L{} changed tree species", i + 1);
    }
}

/// A small, isolated tree is the hard case for point sampling. Moving its
/// origin within a coarse cell must not be able to remove the entire stem.
#[test]
fn off_centre_stems_reach_the_crown_and_borrow_no_side_rails() {
    for level in 1..=2 {
        let step = 1 << level;
        for t in [Tree::Lantern, Tree::Dusk, Tree::DuskElder, Tree::Cinder, Tree::Rime, Tree::Fen, Tree::Shroom] {
            for dx in 0..step {
                let mut blocks = vec![0; (CS + 2) * FW2];
                let i = 12 * FW + 12;
                blocks[i] = id::LOAM as u8;
                let mut c = FarCanvas { blocks: &mut blocks, protected: [0; FW], level, ox: 0, oy: -1, oz: 0, ny: CS as i32 + 2, foliage: Vec::new() };
                c.tree(t, 12 * step + dx, 0, 12 * step, 0x4ab35);
                c.ground_stamps();
                let mut stack = blocks.as_chunks::<FW2>().0.iter().skip(1).map(|row| row[i] as u16).take_while(|&b| b != id::AIR);
                let root = stack.next().unwrap();
                assert!(LOGS.contains(&root) || root == id::LUMEN_STEM || reg().def(root).shape == crate::block::Shape::Fence);
                assert!(stack.any(|b| reg().flags(b) & F_LEAVES != 0 || b == id::LUMEN_CAP), "{level} {t:?} {dx}");
            }
        }
    }
}

#[test]
fn detached_stamp_is_pruned_but_a_short_root_gap_is_repaired() {
    let mut blocks = vec![0; (CS + 2) * FW2];
    let i = 12 * FW + 12;
    blocks[FW2 + i] = id::CHALK as u8;
    let mut c = FarCanvas { blocks: &mut blocks, protected: [0; FW], level: 2, ox: 0, oy: 0, oz: 0, ny: CS as i32 + 2, foliage: Vec::new() };
    for x in [48, 80] {
        c.put(x, 12, 48, id::DUSK_LOG, false);
        c.put(x + 2, 16, 50, id::DUSK_LEAF, true);
    }
    c.ground_stamps();
    assert!(reg().solid(blocks[2 * FW2 + i] as u16));
    assert_eq!(blocks[4 * FW2 + i], id::DUSK_LEAF as u8);
    assert!(blocks.as_chunks::<FW2>().0.iter().all(|row| row[i + 8] == 0));
}

#[test]
fn cliff_view_islands_keep_air_under_stone_and_saved_buildings() {
    let g = Generator::new(2026);
    // Seeded, inhabited rock off the left of the mountain overlook.
    let (x, z) = (1457, -1631);
    let pos = ColPos::of_block(x, z);
    let fine = super::super::column::generate(&g, pos);
    let (u, v) = ((x & 31) as usize, (z & 31) as usize);
    assert_eq!(fine.get(u, 120, v), id::AIR);
    assert!(reg().solid(fine.get(u, 210, v)));
    let j = v * CS + u;
    let line = Skyline::of(&g, &fine);
    assert!(line.as_ref().is_none_or(|line| line.top[j] == UNCHANGED));
    let mut edit = Skyline { top: [UNCHANGED; CS2], block: [0; CS2] };
    edit.top[j] = 250;
    edit.block[j] = id::MARBLE_TILE as u8;
    let overlay = Overlay::default();
    overlay.write().unwrap().insert(pos, std::sync::Arc::new(edit));
    for level in 1..=3 {
        let f = generate_far(&g, level, pos.x >> level, pos.z >> level, Some(&overlay));
        let at = |y: i32| {
            let k = ((y >> f.layer_level) - f.sy0 * 32 + 1) as usize;
            f.blocks[k * FW2 + (((z >> level) & 31) as usize + 1) * FW + ((x >> level) & 31) as usize + 1] as u16
        };
        assert_eq!(at(120), id::AIR, "solid wall at level {level}");
        assert!(reg().solid(at(210)), "rock missing at level {level}");
        if level == 1 {
            assert_eq!(at(248), id::MARBLE_TILE);
        }
    }
}

#[test]
fn shared_ice_has_no_internal_walls_but_keeps_its_open_water_edge() {
    let g = Generator::new(2026);
    let surface = |tile: &FarColumn, x: usize, z: usize| {
        let y = (SEA - tile.sy0 * CS as i32) as usize;
        tile.blocks[y * FW2 + z * FW + x] as u16
    };
    let (mut frozen, mut open, mut bank) = (0, 0, 0);
    // Cross the frost line at sea, then follow the cold shore onto land.
    for (level, cx, cz) in [(1, -8, 0), (1, -7, 1), (2, -4, 2), (2, -4, 3)] {
        let west = generate_far(&g, level, cx, cz, None);
        let east = generate_far(&g, level, cx + 1, cz, None);
        for (tile, other, x, nx, face, edge_x) in [(&west, &east, CS, 1, 0, 256), (&east, &west, 1, CS, 1, 0)] {
            let meshes = crate::mesh::mesh_far(tile);
            for z in 1..=CS {
                let neighbour = surface(other, nx, z);
                let halo = surface(tile, if x == CS { CS + 1 } else { 0 }, z);
                assert_eq!(halo == id::ICE, neighbour == id::ICE, "L{level} face {face} row {z}");
                if halo == id::WATER && reg().opaque(neighbour) {
                    bank += 1;
                }
                if surface(tile, x, z) != id::ICE {
                    continue;
                }
                let sample = z as i32 * 8 - 4;
                let wall = meshes.iter().any(|(sy, mesh)| mesh.quads.iter().any(|q| {
                    let [u, y, v] = q.origin();
                    q.face() == face && q.tex() == crate::tex::Tex::Ice as u32 && u == edge_x && sy * 256 + y == -8
                        && (v..v + q.size().0 as i32).contains(&sample)
                }));
                if neighbour == id::ICE {
                    assert!(!wall, "internal ice wall on L{level} face {face} row {z}");
                    frozen += 1;
                } else if neighbour == id::WATER {
                    assert!(wall, "missing ice edge on L{level} face {face} row {z}");
                    open += 1;
                }
            }
        }
    }
    assert!(frozen > 0 && open > 0 && bank > 0, "shared ice {frozen}, open water {open}, lowered bank {bank}");
}

#[test]
fn island_shade_crosses_the_seam_between_two_lake_tiles() {
    let g = Generator::new(2026);
    // Both sides of the border lie well inside the shadow. Allow the
    // greedy mesher to split or merge the surface in either direction.
    for (x, sample) in [(4, 252), (5, 4)] {
        let tile = generate_far(&g, 1, x, -41, None);
        let (_, sea) = crate::mesh::mesh_far(&tile).into_iter().find(|p| p.0 == -1).unwrap();
        let top = sea.quads.iter().find(|q| {
            let [u, y, v] = q.origin();
            let (w, h) = q.size();
            q.face() == 2 && q.tex() == crate::tex::Tex::Water as u32 && y == 256
                && (u..u + w as i32).contains(&sample) && (v..v + h as i32).contains(&84)
        }).expect("open water at the seam");
        assert_eq!(top.light, [0x000a_000a; 2], "tile {x} leaks sunlight under the island");
    }
}

#[test]
fn thin_island_rims_keep_turf_above_and_rock_underneath() {
    let g = Generator::new(2026);
    let mut rims = 0;
    for level in 2..=4 {
        let f = generate_far(&g, level, 1456 >> (level + 5), -1632 >> (level + 5), None);
        let meshes = crate::mesh::mesh_far(&f);
        let dy = 1 << f.layer_level;
        let step = 1 << level;
        for i in FW2..f.blocks.len() - FW2 {
            if edge(i % FW2) || f.blocks[i] != id::TEAL_SWARD as u8 || f.blocks[i - FW2] != 0 || f.blocks[i + FW2] != 0 {
                continue;
            }
            let x = (i % FW - 1) as i32 * 8 + 4;
            let z = ((i / FW) % FW - 1) as i32 * 8 + 4;
            let y = (f.sy0 * 32 + (i / FW2) as i32 - 1) * dy;
            for (face, h, block) in [(2, y + dy, id::TEAL_SWARD), (3, y, id::FELLSTONE)] {
                assert!(meshes.iter().any(|(sy, m)| m.quads.iter().any(|q| {
                    let [u, v, w] = q.origin();
                    let (width, length) = q.size();
                    q.face() == face && q.tex() == reg().tex[block as usize][face as usize] as u32
                        && (sy * 256 + v) * step == h * 8 && u <= x && x < u + width as i32 && w <= z && z < w + length as i32
                })), "wrong material on face {face} of L{level} rim at {x},{y},{z}");
            }
            rims += 1;
        }
    }
    assert!(rims > 0);
}

#[test]
fn broad_apron_depth_tracks_the_playable_fen() {
    let g = Generator::new(2026);
    let pos = ColPos::new(-8, 18);
    let near = super::super::column::generate(&g, pos);
    for level in [2, 3] {
        let f = generate_far(&g, level, pos.x >> level, pos.z >> level, None);
        let rows = f.blocks.as_chunks::<FW2>().0;
        let mut count = 0;
        let mut error = 0;
        for (i, &[floor, bottom]) in near.shade.as_ref().unwrap().iter().enumerate() {
            if floor >= bottom {
                continue;
            }
            let (x, z) = (i % CS, i / CS);
            let Some(depth) = (1..=4).find(|d| near.get(x, bottom as i32 + d - 1, z) == id::TEAL_SWARD) else { continue };
            let cell = |p: i32, u: usize| (((p * 32 + u as i32) >> level) & 31) as usize + 1;
            let col = cell(pos.z, z) * FW + cell(pos.x, x);
            let Some(roof) = rows.iter().rposition(|r| r[col] == id::TEAL_SWARD as u8) else { continue };
            let layers = rows[..=roof].iter().rev().take_while(|r| r[col] != 0).count();
            error += (((layers as i32) << f.layer_level) - depth).abs();
            count += 1;
        }
        assert!(count > 900, "L{level} lost the lip");
        assert!(error * 10 < count * if level == 2 { 8 } else { 16 }, "L{level} depth error {error}/{count}");
    }
}

#[test]
fn refining_a_lip_preserves_tree_support_and_the_rock_palette() {
    let mut f = FarColumn { rime: Vec::new(), level: 3, layer_level: 3, sy0: 0, sections: 1, wall: 0, blocks: vec![0; (CS + 2) * FW2] };
    let mut s = Generator::new(2026).surface(0.0, 0.0, 8.0, FW + 3);
    s.isle_top = vec![180.0; s.h.len()];
    s.isle_bottom = vec![178.0; s.h.len()];
    let mut sky = vec![(0, 0); FW2];
    let at = |x: usize, y: usize| (y + 1) * FW2 + FW + x;
    for x in 1..=CS {
        sky[FW + x] = (22, 23);
        f.blocks[at(x, 22)] = id::TEAL_SWARD as u8;
    }
    f.blocks[at(1, 23)] = id::DUSK_LOG as u8;
    f.blocks[at(1, 24)] = id::DUSK_LEAF as u8;
    sky[FW + 2] = (20, 23);
    f.blocks[at(2, 20)] = id::CRYSTAL_CYAN as u8;
    f.blocks[at(2, 21)] = id::CHALK as u8;
    relief::refine_islands(&mut f, &s, 1, &sky);
    assert_eq!(f.layer_level, 2);
    for (x, y, b) in [(1, 23, id::DUSK_LOG), (1, 24, id::DUSK_LEAF), (2, 20, id::CRYSTAL_CYAN), (2, 21, id::CHALK)] {
        for j in [2 * y, 2 * y + 1] {
            assert_eq!(f.blocks[at(x, j)], b as u8);
        }
    }
    assert_eq!(f.blocks[at(1, 45)], id::TEAL_SWARD as u8);
    assert_eq!(f.blocks[at(3, 44)], id::TEAL_SWARD as u8);
    assert_eq!(f.blocks[at(3, 45)], 0);
    assert_eq!(f.blocks[at(3, 43)], 0);
}

#[test]
fn edits_keep_the_original_storage_grid_on_a_broad_island() {
    let g = Generator::new(2026);
    let pos = ColPos::new(-8, 18);
    let mut line = Skyline { top: [UNCHANGED; CS2], block: [0; CS2] };
    for i in [2 * CS + 2, 4 * CS + 4] {
        line.top[i] = 288;
        line.block[i] = id::MARBLE_TILE as u8;
    }
    let overlay = Overlay::default();
    overlay.write().unwrap().insert(pos, std::sync::Arc::new(line));
    for level in [2, 3] {
        let f = generate_far(&g, level, pos.x >> level, pos.z >> level, Some(&overlay));
        assert_eq!(f.layer_level, level);
        let x = (((pos.x * 32) >> level) & 31) as usize + 1;
        let z = (((pos.z * 32) >> level) & 31) as usize + 1;
        let at = |y: i32| f.blocks[((y >> level) - f.sy0 * 32 + 1) as usize * FW2 + z * FW + x];
        assert_eq!(at(287), id::MARBLE_TILE as u8);
        assert_eq!(at(120), id::AIR as u8);
    }
}
