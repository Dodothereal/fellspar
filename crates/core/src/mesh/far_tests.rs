use super::*;

fn shading(q: &Quad) -> u32 {
    (q.a >> 30) | (q.b >> 26) << 2
}

#[test]
fn distant_terraces_keep_one_quad_and_shade_only_the_supported_edge() {
    let mut f = FarColumn { level: 2, sy0: 0, sections: 1, wall: 0, blocks: vec![0; P3] };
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
    let mut f = FarColumn { level: 1, sy0: -1, sections: 2, wall: -4, blocks: vec![0; (CS * 2 + 2) * P2] };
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
    let mut f = FarColumn { level: 3, sy0: -1, sections: 1, wall: 0, blocks: vec![id::BASALT as u8; P3] };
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
