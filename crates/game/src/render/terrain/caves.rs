//! Face connectivity for full-detail sections. A section can contain
//! disjoint tunnels. Visiting one entrance must not mute the others.
use fellspar_core::chunk::{ColPos, SY, SY_MIN};
use fellspar_core::mesh::Links;
use glam::IVec3;
use rustc_hash::FxHashMap;

const ALL: u8 = 63;
const EDGE: usize = usize::MAX;
const DY: [i32; 6] = [0, 0, 1, -1, 0, 0];

struct Column {
    links: [Links; SY],
    neighbours: [usize; 6],
    horizontal: u8,
    seen: u32,
    exits: [u8; SY],
}

#[derive(Default)]
pub(super) struct Caves {
    key: Option<(u64, IVec3)>,
    ids: FxHashMap<ColPos, usize>,
    columns: Vec<Column>,
    queue: Vec<(usize, usize, u8)>,
    gaps: Vec<(usize, usize)>,
    pub outside: bool,
}

impl Caves {
    pub fn invalidate(&mut self) { self.key = None; }
    pub fn current(&self, version: u64, cam: IVec3) -> bool { self.key == Some((version, cam)) }

    pub fn seen(&self, p: ColPos) -> u32 {
        // A missing connectivity record cannot prove a mesh is hidden.
        self.ids.get(&p).map_or(u32::MAX, |&i| self.columns[i].seen)
    }

    pub fn trace(&mut self, links: &FxHashMap<ColPos, [Links; SY]>, version: u64, cam: IVec3, missing: impl Fn(ColPos) -> bool) {
        if self.current(version, cam) { return; }
        self.key = Some((version, cam));
        self.ids.clear();
        self.columns.clear();
        self.queue.clear();
        self.gaps.clear();
        self.outside = false;
        self.ids.reserve(links.len());
        self.columns.reserve(links.len());
        for (&p, &links) in links {
            if missing(p) { continue; }
            let i = self.columns.len();
            self.ids.insert(p, i);
            // A straight ray can never double back along any axis.
            let mut horizontal = ALL;
            if p.x < cam.x { horizontal &= !1; }
            if p.x > cam.x { horizontal &= !2; }
            if p.z < cam.z { horizontal &= !16; }
            if p.z > cam.z { horizontal &= !32; }
            self.columns.push(Column { links, neighbours: [i; 6], horizontal, seen: 0, exits: [0; SY] });
        }
        // Resolve horizontal neighbours once per column, not once per
        // portal along every path through the air.
        for (&p, &i) in &self.ids {
            let near = |x, z| self.ids.get(&p.offset(x, z)).copied().unwrap_or(EDGE);
            let c = &mut self.columns[i];
            c.neighbours = [near(1, 0), near(-1, 0), i, i, near(0, 1), near(0, -1)];
            // Only a missing neighbour *towards* the eye can be an
            // entrance. The ordinary outer rim needs no extra work.
            for f in [0, 1, 4, 5] {
                if c.neighbours[f] == EDGE && c.horizontal & (1 << f) == 0 {
                    self.gaps.push((i, f));
                }
            }
        }
        let sy = cam.y - SY_MIN;
        if let Some(&i) = self.ids.get(&ColPos::new(cam.x, cam.z)) && (0..SY as i32).contains(&sy) {
            self.visit(i, sy as usize, ALL, sy);
        } else if (0..SY as i32).contains(&sy) {
            // The camera column itself has yet to stream in. No barrier
            // can be proved, so retain every available neighbouring mesh.
            self.outside = true;
            for c in &mut self.columns { c.seen = u32::MAX; }
            return;
        } else {
            self.outside = true;
            let (y, face) = if sy < 0 { (0, 3) } else { (SY - 1, 2) };
            for i in 0..self.columns.len() {
                let exits = openings(self.columns[i].links[y], face);
                self.visit(i, y, exits, sy);
            }
        }
        self.flood(0, sy);
        if self.outside && !self.gaps.is_empty() {
            // A ray can cross unloaded space and re-enter a disconnected
            // island at any height. Seed just those faces, then keep using
            // the normal portal tests behind them. Never open a sealed room.
            let at = self.queue.len();
            while let Some((i, face)) = self.gaps.pop() {
                for y in 0..SY {
                    let exits = openings(self.columns[i].links[y], face);
                    self.visit(i, y, exits, sy);
                }
            }
            self.flood(at, sy);
        }
    }

    fn flood(&mut self, mut at: usize, sy: i32) {
        while at < self.queue.len() {
            let (i, y, mut exits) = self.queue[at];
            at += 1;
            while exits != 0 {
                let face = exits.trailing_zeros() as usize;
                exits &= exits - 1;
                let next = self.columns[i].neighbours[face];
                let ny = y as i32 + DY[face];
                if next == EDGE || !(0..SY as i32).contains(&ny) {
                    self.outside |= ny >= 0;
                    continue;
                }
                let ny = ny as usize;
                let exits = openings(self.columns[next].links[ny], face ^ 1);
                self.visit(next, ny, exits, sy);
            }
        }
    }

    #[inline]
    fn visit(&mut self, i: usize, y: usize, exits: u8, eye: i32) {
        let c = &mut self.columns[i];
        // The wall itself is visible even if it admits no rays.
        c.seen |= 1 << y;
        let mut new = exits & c.horizontal & !c.exits[y];
        if (y as i32) < eye { new &= !4; }
        if (y as i32) > eye { new &= !8; }
        if new != 0 {
            c.exits[y] |= new;
            self.queue.push((i, y, new));
        }
    }
}

#[inline]
fn openings(links: Links, from: usize) -> u8 {
    (links.0 >> (from * 6)) as u8 & ALL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_entrance_can_reveal_a_tunnel_behind_the_first_wall() {
        let mut graph = FxHashMap::default();
        let k = (-SY_MIN) as usize;
        let east = ColPos::new(2, 1);
        for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1), (2, 1)] {
            let mut c = [Links::default(); SY];
            c[k] = if (x, z) == (1, 1) { Links(3 | (3 << 6)) } else { Links::ALL };
            graph.insert(ColPos::new(x, z), c);
        }
        // Close the alternate route around the corner through (2, 0).
        graph.insert(ColPos::new(2, 0), [Links::default(); SY]);
        let mut caves = Caves::default();
        caves.trace(&graph, 1, IVec3::ZERO, |_| false);
        assert_ne!(caves.seen(east) & (1 << k), 0);
        graph.get_mut(&ColPos::new(1, 1)).unwrap()[k] = Links::default();
        caves.trace(&graph, 2, IVec3::ZERO, |_| false);
        assert_eq!(caves.seen(east) & (1 << k), 0);
        assert_ne!(caves.seen(ColPos::new(1, 1)) & (1 << k), 0);
    }

    #[test]
    fn sight_reenters_across_missing_columns_until_the_gap_fills() {
        let k = (-SY_MIN) as usize;
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let p = |d| ColPos::new(dx * d, dz * d);
            let mut graph = FxHashMap::default();
            graph.insert(p(0), [Links::ALL; SY]);
            graph.insert(p(3), [Links::ALL; SY]);
            graph.insert(p(4), [Links::default(); SY]);
            graph.insert(p(5), [Links::ALL; SY]);
            let mut caves = Caves::default();
            caves.trace(&graph, 1, IVec3::ZERO, |_| false);
            assert!(caves.outside);
            assert_eq!(caves.seen(p(2)), u32::MAX);
            assert_ne!(caves.seen(p(3)) & (1 << (k + 1)), 0);
            assert_ne!(caves.seen(p(4)) & (1 << k), 0);
            assert_eq!(caves.seen(p(5)), 0, "the solid island wall still occludes");
            graph.insert(p(1), [Links::default(); SY]);
            graph.insert(p(2), [Links::ALL; SY]);
            caves.trace(&graph, 2, IVec3::ZERO, |_| false);
            assert!(caves.outside);
            assert_eq!(caves.seen(p(3)), 0, "complete coverage restores culling");
        }
    }

    #[test]
    fn streaming_gaps_never_hide_a_section_visible_across_open_air() {
        let mut seed = 0x7abcu32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 24
        };
        let mut full = Caves::default();
        let mut partial = Caves::default();
        for version in 0..32 {
            let mut reference = FxHashMap::default();
            let mut loaded = FxHashMap::default();
            for x in -4..=4 {
                for z in -4..=4 {
                    let p = ColPos::new(x, z);
                    let mut sections = [Links::ALL; SY];
                    if next() > 70 || (x, z) == (0, 0) {
                        for section in &mut sections {
                            if next() < 80 { *section = Links::default(); }
                        }
                        loaded.insert(p, sections);
                    }
                    reference.insert(p, sections);
                }
            }
            full.trace(&reference, version, IVec3::ZERO, |_| false);
            partial.trace(&loaded, version, IVec3::ZERO, |_| false);
            for &p in loaded.keys() {
                assert_eq!(full.seen(p) & !partial.seen(p), 0, "missing sight line to {p:?}");
            }
        }
    }

    #[test]
    fn a_sealed_room_hides_the_exterior_until_the_roof_opens() {
        let mut graph = FxHashMap::default();
        for x in -2..=2 {
            for z in -2..=2 { graph.insert(ColPos::new(x, z), [Links::default(); SY]); }
        }
        let island = ColPos::new(5, 0);
        graph.insert(island, [Links::ALL; SY]);
        let mut caves = Caves::default();
        caves.trace(&graph, 1, IVec3::ZERO, |_| false);
        assert!(!caves.outside);
        assert_eq!(caves.seen(island), 0);
        graph.get_mut(&ColPos::new(0, 0)).unwrap().fill(Links::ALL);
        caves.trace(&graph, 2, IVec3::ZERO, |_| false);
        assert!(caves.outside);
        caves.trace(&graph, 2, IVec3::new(9, 0, 0), |_| false);
        assert_eq!(caves.seen(ColPos::new(0, 0)), u32::MAX);
    }
}
