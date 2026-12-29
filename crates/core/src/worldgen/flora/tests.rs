use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Capture {
    origin: IVec3,
    writes: Vec<(IVec3, u16, bool)>,
}

impl Canvas for Capture {
    fn put(&mut self, x: i32, y: i32, z: i32, block: u16, soft: bool) {
        let p = IVec3::new(x, y, z) - self.origin;
        assert!(p.x.abs() <= REACH && p.z.abs() <= REACH, "outside column padding at {p}");
        assert!((-3..30).contains(&p.y), "outside vertical budget at {p}");
        assert!(block != id::AIR && block <= u8::MAX as u16);
        self.writes.push((p, block, soft));
    }
}

fn capture(t: Tree, hash: u32, origin: IVec3) -> Capture {
    let mut c = Capture { origin, ..Capture::default() };
    grow(&mut c, t, origin.x, origin.y, origin.z, hash);
    c
}

/// Replay writes on open ground and flood upwards from every rooted cell.
/// A floating fringe can be invisible in projection behind a solid crown.
fn check_support(t: Tree, hash: u32, stamp: &Capture) {
    let mut cells = HashMap::new();
    for &(p, b, soft) in &stamp.writes {
        if soft {
            cells.entry(p).or_insert(b);
        } else {
            cells.insert(p, b);
        }
    }
    if t == Tree::Canopy(Species::Moon) {
        assert!(cells.values().filter(|&&b| b == id::LUMEN_CAP).count() >= 2, "unlit tree {hash}");
    }
    let mut stack: Vec<_> = cells.keys().copied().filter(|p| p.y <= 0).collect();
    while let Some(p) = stack.pop() {
        if cells.remove(&p).is_some() {
            for d in [IVec3::X, IVec3::Y, IVec3::Z] {
                stack.extend([p + d, p - d]);
            }
        }
    }
    assert!(cells.is_empty(), "detached blocks in {t:?} {hash}: {cells:?}");
}

#[test]
fn new_stamps_fit_the_halo_and_move_exactly_across_chunk_boundaries() {
    use Outcrop::*;
    use Species::*;
    let trees = [Cherry, Amber, Willow, Cloud, Moon, Acacia, Silver, Thorn].map(Tree::Canopy);
    let stones = [Tor, Chalk, Hoodoo, Glass, Basalt, Serac, Karst].map(Tree::Outcrop);
    for t in trees.into_iter().chain(stones) {
        let mut heights = HashSet::new();
        for i in 0..96 {
            let hash = mix(i, 57, -i, 491);
            let near = capture(t, hash, IVec3::ZERO);
            check_support(t, hash, &near);
            let far = capture(t, hash, IVec3::new(33_554_431, 82, -33_554_432));
            assert_eq!(near.writes, far.writes, "{t:?} {hash}");
            let height = near.writes.iter().map(|(p, _, _)| p.y + 1).max().unwrap();
            heights.insert(height);
            if let Tree::Canopy(s) = t {
                assert_eq!(height, s.dimensions(hash).0, "{t:?} {hash}");
                assert!(near.writes.iter().any(|(p, b, _)| p.y == height - 1 && *b == s.materials().1));
            }
        }
        assert!(heights.len() >= 2, "{t:?} never varies in height");
    }
}

#[test]
fn new_land_biomes_grow_plants_and_leave_underwater_columns_alone() {
    for &b in &Biome::ALL[Biome::BlossomVale as usize..] {
        let mut has_feature = false;
        let mut plants = HashSet::new();
        for x in 0..2048 {
            let h = mix(x, 77, 42, 923);
            has_feature |= choose(b, 0.1, h).is_some();
            let p = cover(b, 0.1, mix(x / 7, 13, 6, 923), h);
            if p != id::AIR {
                assert!(p <= u8::MAX as u16);
                plants.insert(p);
            }
        }
        assert_eq!(has_feature, !b.is_water(), "{b:?}");
        if b.is_water() {
            assert!(plants.is_empty(), "{b:?}");
        } else {
            assert!(plants.len() >= 2, "{b:?}");
        }
    }
}
