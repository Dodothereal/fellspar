use super::*;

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
                let mut c = FarCanvas { blocks: &mut blocks, level, ox: 0, oy: -1, oz: 0, ny: CS as i32 + 2, foliage: Vec::new() };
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
    let mut c = FarCanvas { blocks: &mut blocks, level: 2, ox: 0, oy: 0, oz: 0, ny: CS as i32 + 2, foliage: Vec::new() };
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
            let k = ((y >> level) - f.sy0 * 32 + 1) as usize;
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
fn no_turf_only_islands_in_the_cliff_view() {
    let g = Generator::new(2026);
    let mut caps = 0;
    for level in 2..=4 {
        let f = generate_far(&g, level, 1456 >> (level + 5), -1632 >> (level + 5), None);
        for i in FW2..f.blocks.len() {
            if f.blocks[i] == id::TEAL_SWARD as u8 {
                caps += 1;
                assert_ne!(f.blocks[i - FW2], id::AIR as u8);
            }
        }
    }
    assert!(caps > 0);
}
