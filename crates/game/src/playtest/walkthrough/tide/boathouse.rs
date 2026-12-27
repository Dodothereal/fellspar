//! Place every new block in a single building. The columns straddle a
//! section boundary, so the deck and the glazing also exercise remeshing
//! and light propagation across neighbouring sections after large edits.

use fellspar_core::block::{id::*, id_of, reg, with_meta};
use fellspar_core::world::World;
use glam::DVec3;

pub(super) fn build(world: &mut World) -> DVec3 {
    let (cx, cz) = (-320, -910);
    let mut put = |x, y, z, s| {
        world.set(cx + x, y, cz + z, s).expect("loaded bay");
    };
    let stair = |b, facing| with_meta(reg().stair_of(b).unwrap(), facing);
    let slab = |b| reg().slab_of(b).unwrap();
    let rail = reg().fence_of(DUSK_PLANK).unwrap();

    // Pier on piles, with a landing that steps down to the sea.
    for x in -6i32..=6 {
        for z in -4i32..=6 {
            let rim = x.abs() == 6 || z == -4 || z == 6;
            put(x, 1, z, if rim { RIVER_PAVING } else { PARQUET });
            if rim {
                if x.abs() >= 2 { put(x, 2, z, rail); }
                if [2, 6].contains(&x.abs()) && [-4, 1, 6].contains(&z) {
                    for y in -12..=2 { put(x, y, z, BOUND_BEAM); }
                    put(x, 3, z, LANTERN_WARM);
                }
            }
        }
    }
    for x in -1..=1 {
        put(x, 1, 6, stair(RIVER_PAVING, 0));
        put(x, 0, 6, RIVER_PAVING);
        put(x, 0, 7, stair(RIVER_PAVING, 0));
        put(x, 0, 8, slab(RIVER_PAVING));
    }

    // Timber frame, glazed bays, and a warm, furnished interior.
    for x in -4i32..=4 {
        for z in -3i32..=3 {
            if x.abs() != 4 && z.abs() != 3 { continue; }
            let post = (x.abs() == 4 && z.abs() == 3) || x.abs() == 1;
            for y in 2..=6 {
                let wall = match y {
                    _ if post => BOUND_BEAM,
                    2 | 6 => TIMBER_FRAME,
                    3 | 4 if x.abs() == 2 || x.abs() == 3 || z.abs() <= 1 => LATTICE_GLASS,
                    _ => LIME_PLASTER,
                };
                put(x, y, z, wall);
            }
        }
    }
    put(0, 2, 3, DOOR);
    put(0, 3, 3, with_meta(DOOR, 8));
    put(0, 4, 3, SUNBELL_MOSAIC);
    put(0, 5, 3, WICKLIGHT);
    for x in [-3, -2, 2, 3] {
        for y in 2..=4 { put(x, y, -2, BOOKSHELF); }
        put(x, 2, 4, WOVEN_RUSHES);
        put(x, 3, 4, if x.abs() == 2 { SUNBELL } else { DUSKBELL });
    }
    for x in [-2, 2] {
        put(x, 4, 0, WICKLIGHT);
        put(x, 2, 0, stair(PARQUET, if x < 0 { 3 } else { 1 }));
    }
    put(0, 2, 0, rail);
    put(0, 3, 0, slab(PARQUET));

    // Stepped gables, terracotta verge, slate panels and a capped flue.
    for x in -5i32..=5 {
        let ridge = 11 - x.abs();
        for y in 7..ridge {
            for z in [-3, 3] {
                let block = match (x, y) {
                    (0, 7 | 8) => WICKLIGHT,
                    (-1 | 1, _) => TIMBER_FRAME,
                    _ => LIME_PLASTER,
                };
                put(x, y, z, block);
            }
        }
        for z in -4i32..=4 {
            let tile = if z.abs() == 4 { CLAY_ROOF } else { SLATE_SHINGLE };
            if x == 0 {
                put(x, ridge, z, slab(CLAY_ROOF));
                put(x, ridge - 1, z, tile);
            } else {
                put(x, ridge, z, stair(tile, if x < 0 { 3 } else { 1 }));
                put(x, ridge - 1, z, if z.abs() == 4 { CLAY_ROOF } else { SLATE_SHINGLE });
            }
        }
    }
    for y in 2..=10 { put(-3, y, -1, DARK_BRICK); }
    put(-3, 11, -1, slab(SLATE_SHINGLE));
    for x in [-4, 4] {
        put(x, 4, 4, with_meta(LANTERN_WARM, 1));
    }

    // Verify the final states, including the eight cut forms. A later
    // construction step must not overwrite the only instance of a block.
    let mut used = std::collections::BTreeSet::new();
    for x in -6..=6 {
        for z in -4..=8 {
            for y in 0..=11 { used.insert(id_of(world.get(cx + x, y, cz + z))); }
        }
    }
    for b in LIME_PLASTER..=BOOKSHELF {
        assert!(used.contains(&b));
        for shape in [reg().slab_of(b), reg().stair_of(b)].into_iter().flatten() {
            assert!(used.contains(&shape));
        }
    }
    DVec3::new(cx as f64 + 0.5, 4.5, cz as f64 + 0.5)
}
