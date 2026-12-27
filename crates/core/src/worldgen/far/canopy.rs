//! Distant tree silhouettes. Place the stem and the crown on one grid instead
//! of independently point sampling narrow logs and broad masses of leaves.

use super::{Biome, FW, FW2, FarCanvas, Tree, flora, id, mix, reg};

#[inline]
pub(super) fn is_tree(b: u16) -> bool {
    matches!(b, id::LANTERN_LOG..=id::FEN_LEAF | id::LUMEN_CAP | id::LUMEN_STEM)
}

fn species(t: Tree) -> Option<(u16, u16)> {
    Some(match t {
        Tree::Lantern => (id::LANTERN_LOG, id::LANTERN_LEAF),
        Tree::Dusk | Tree::DuskElder => (id::DUSK_LOG, id::DUSK_LEAF),
        Tree::Cinder => (id::CINDER_LOG, id::CINDER_LEAF),
        Tree::Rime => (id::RIME_LOG, id::RIME_LEAF),
        Tree::Fen => (id::FEN_LOG, id::FEN_LEAF),
        Tree::Shroom => (id::LUMEN_STEM, id::LUMEN_CAP),
        Tree::Boulder | Tree::Spire => return None,
    })
}

/// A grove seen beyond the range of individual stems. Its colour should
/// depend on biome and grove density, not replace every patch of open land.
pub(super) fn cover(b: Biome, grove: f32, x: i32, z: i32, seed: u32) -> Option<u16> {
    (0..3).find_map(|i| {
        let t = flora::choose(b, grove, mix(x, 57 + i, z, seed))?;
        let (_, leaf) = species(t)?;
        (t != Tree::Shroom).then_some(leaf)
    })
}

impl FarCanvas<'_> {
    /// Draw connected horizontal sections of the tree. Radii are in world
    /// blocks, with the original sub-voxel root offset retained, so two trees
    /// snapping to adjacent cells do not have identical crowns.
    pub(super) fn tree(&mut self, t: Tree, x: i32, base: i32, z: i32, hash: u32) {
        let step = 1 << self.level;
        let Some((wood, leaf)) = species(t) else {
            if self.level <= 2 {
                flora::grow(self, t, x, base * step, z, hash);
            }
            return;
        };
        // Match the first height draw from flora::grow for the straight
        // trees. The root-bearing fen tree has more draws before its height.
        let mut h = hash | 1;
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        let pick = |n| (h >> 8) as i32 % n;
        let height = match t {
            Tree::Lantern => 8 + pick(4),
            Tree::Dusk => 11 + pick(6),
            Tree::DuskElder => 20 + pick(8),
            Tree::Cinder => 8 + pick(4),
            Tree::Rime => 11 + pick(9),
            Tree::Fen => 9 + pick(4),
            Tree::Shroom => 6 + pick(5),
            _ => unreachable!(),
        };
        let cx = (x >> self.level) - self.ox;
        let cz = (z >> self.level) - self.oz;
        let cy = base - self.oy;
        let height = ((height + step / 2) / step).max(if self.level < 3 { 2 } else { 1 });
        if cy < 1 || cy + height >= self.ny {
            return;
        }
        let stem = match t {
            Tree::Lantern | Tree::Fen => height - ((3 + step / 2) / step).max(1),
            Tree::Shroom => height - 1,
            Tree::Rime => 1,
            _ => (height * 2 + 1) / 5,
        }
        .max(1)
        .min(height - 1);
        let inside = |v| (1..FW as i32 - 1).contains(&v);
        let centre = inside(cx) && inside(cz);
        let mut put = |u: i32, y: i32, v: i32, b: u16| {
            let i = (cy + y) as usize * FW2 + v as usize * FW + u as usize;
            let old = self.blocks[i] as u16;
            if old == id::AIR {
                self.foliage.push(i);
                self.blocks[i] = b as u8;
            } else if b == wood && is_tree(old) {
                self.blocks[i] = b as u8;
            }
        };
        if centre {
            for y in 0..stem {
                put(cx, y, cz, wood);
            }
        }
        if self.level == 3 {
            if centre {
                for y in stem..height {
                    put(cx, y, cz, leaf);
                }
            }
            return;
        }
        let fx = (x & (step - 1)) as f32 + 0.5 - step as f32 * 0.5;
        let fz = (z & (step - 1)) as f32 + 0.5 - step as f32 * 0.5;
        for y in stem..height {
            let a = (y - stem) as f32 / (height - stem - 1).max(1) as f32;
            let width = match t {
                Tree::Lantern => 5.7 - 2.4 * a,
                Tree::Shroom => 2.6,
                Tree::DuskElder => 5.8 - 3.5 * a * a,
                Tree::Dusk => 3.9 - 2.3 * a * a,
                Tree::Cinder => 3.6 - 1.9 * a * a,
                Tree::Rime => (3.9 - 3.5 * a) * if y & 1 == 0 { 0.77 } else { 1.0 },
                Tree::Fen => 4.7 - 0.9 * a,
                _ => unreachable!(),
            };
            let reach = (width / step as f32 + 0.5) as i32;
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    if !inside(cx + dx) || !inside(cz + dz) {
                        continue;
                    }
                    let (u, v) = ((dx * step) as f32 - fx, (dz * step) as f32 - fz);
                    if (dx == 0 && dz == 0) || u * u + v * v <= width * width {
                        put(cx + dx, y, cz + dz, leaf);
                    }
                }
            }
        }
    }

    /// An edit or ruin can cut a tree, and in the outlying realms a
    /// centre sample can move a ledge down one voxel or miss an island rim
    /// altogether. Bridge short root gaps, then keep only components reaching
    /// land or crossing the outer halo. Work is proportional to planted cells.
    pub(super) fn ground_stamps(&mut self) {
        if self.foliage.is_empty() {
            return;
        }
        let solid = |b: u8| b != 0 && !is_tree(b as u16) && reg().solid(b as u16);
        // Attach near misses before flooding, while all original cells are
        // still in place. Never grow supports down through open sky.
        let first = self.foliage.len();
        for n in 0..first {
            let i = self.foliage[n];
            let b = self.blocks[i];
            if (id::LANTERN_LOG..=id::FEN_LOG).contains(&(b as u16)) && self.blocks[i - FW2] == 0 && i >= 2 * FW2 && solid(self.blocks[i - 2 * FW2]) {
                self.blocks[i - FW2] = b;
                self.foliage.push(i - FW2);
            }
        }
        let mut live = Vec::with_capacity(self.foliage.len());
        // A cleared cell is the visited mark. The live list doubles as
        // the search queue so no second volume or visited mask is needed.
        for &origin in &self.foliage {
            let b = self.blocks[origin];
            if !is_tree(b as u16) {
                continue;
            }
            let start = live.len();
            let mut cursor = start;
            let mut supported = false;
            live.push((origin, b));
            self.blocks[origin] = 0;
            while cursor < live.len() {
                let (i, _) = live[cursor];
                cursor += 1;
                let (x, z) = (i % FW, i / FW % FW);
                // Part of a neighbouring crown may reach over this edge.
                if x <= 1 || z <= 1 || x >= FW - 2 || z >= FW - 2 {
                    supported = true;
                    if super::edge(i % FW2) {
                        continue;
                    }
                }
                supported |= solid(self.blocks[i - FW2]);
                for j in [i - 1, i + 1, i - FW, i + FW, i - FW2, i + FW2] {
                    let b = self.blocks[j];
                    if is_tree(b as u16) {
                        self.blocks[j] = 0;
                        live.push((j, b));
                    }
                }
            }
            if !supported {
                live.truncate(start);
            }
        }
        for (i, b) in live {
            self.blocks[i] = b;
        }
        // An isolated rail model is a centred quarter-width post. At L2
        // that is exactly one block. Never use one beside another solid,
        // where the model would grow horizontal bars. Tall trees in dense
        // stands keep bark and benefit from the greedy opaque face pass.
        if self.level >= 2 {
            for &i in &self.foliage {
                let b = self.blocks[i] as u16;
                if !(id::LANTERN_LOG..=id::FEN_LOG).contains(&b)
                    || super::edge(i % FW2)
                    || [i - 1, i + 1, i - FW, i + FW].iter().any(|&j| self.blocks[j] != 0)
                    || !is_tree(self.blocks[i + FW2] as u16)
                {
                    continue;
                }
                let plank = id::LANTERN_PLANK + (b - id::LANTERN_LOG);
                if let Some(post) = reg().fence_of(plank).and_then(|v| u8::try_from(v).ok()) {
                    self.blocks[i] = post;
                }
            }
        }
    }
}
