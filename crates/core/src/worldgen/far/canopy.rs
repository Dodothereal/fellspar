//! Distant tree silhouettes. Place the stem and the crown on one grid instead
//! of independently point sampling narrow logs and broad masses of leaves.

use super::{Biome, FW, FW2, FarCanvas, Tree, flora, id, mix, reg};
use flora::{Outcrop, Species};

#[inline]
pub(super) fn is_tree(b: u16) -> bool {
    matches!(b, id::LANTERN_LOG..=id::FEN_LEAF | id::LUMEN_CAP | id::LUMEN_STEM | id::BLOSSOM_LEAF..=id::PLUM_LEAF)
}

fn species(t: Tree) -> Option<(u16, u16)> {
    Some(match t {
        Tree::Lantern => (id::LANTERN_LOG, id::LANTERN_LEAF),
        Tree::Dusk | Tree::DuskElder => (id::DUSK_LOG, id::DUSK_LEAF),
        Tree::Cinder => (id::CINDER_LOG, id::CINDER_LEAF),
        Tree::Rime => (id::RIME_LOG, id::RIME_LEAF),
        Tree::Fen => (id::FEN_LOG, id::FEN_LEAF),
        Tree::Shroom => (id::LUMEN_STEM, id::LUMEN_CAP),
        Tree::Canopy(s) => s.materials(),
        Tree::Boulder | Tree::Spire | Tree::Outcrop(_) => return None,
    })
}

fn radius(t: Tree) -> f32 {
    match t {
        Tree::Lantern | Tree::DuskElder => 5.5,
        Tree::Dusk => 4.1,
        Tree::Fen => 4.6,
        Tree::Rime | Tree::Cinder => 3.3,
        Tree::Shroom => 2.6,
        Tree::Canopy(s) => s.radius(),
        Tree::Boulder | Tree::Spire | Tree::Outcrop(_) => 0.0,
    }
}

/// A bounded sample of the same jittered five-block origin lattice as
/// flora::origins. Use the four cells nearest the centre of the footprint.
/// A 4096-block tile mustn't enumerate all 670,000 candidate trees.
pub(super) fn cover(b: Biome, grove: f32, x: i32, z: i32, seed: u32, island: bool) -> Option<(u16, bool)> {
    const CELL: i32 = 5;
    let cells = |v: i32| {
        let first = (v - CELL / 2 - 1).div_euclid(CELL);
        first..=first + 1
    };
    for gz in cells(z) {
        for gx in cells(x) {
            let h = mix(gx, 31, gz, seed);
            let u = gx * CELL + (h >> 4) as i32 % CELL;
            let v = gz * CELL + (h >> 12) as i32 % CELL;
            let key = mix(u, 57, v, seed);
            let Some(mut t) = flora::choose(b, grove, key) else { continue };
            let above = island && key & 1 == 0;
            if above {
                t = if key & 2 == 0 { Tree::Lantern } else { Tree::Dusk };
            }
            let radius = radius(t);
            let (dx, dz) = ((u - x) as f32 + 0.5, (v - z) as f32 + 0.5);
            if dx * dx + dz * dz <= radius * radius {
                return Some((species(t)?.1, above));
            }
        }
    }
    None
}

/// The first draws in flora::grow set height, lean and crown width.
/// Reuse those decisions without rasterising every leaf of every branch.
fn draw(h: &mut u32) -> u32 {
    *h ^= *h << 13;
    *h ^= *h >> 17;
    *h ^= *h << 5;
    *h
}

/// Match the two draws at the start of flora::grow's Rime branch.
pub(super) fn rime(x: u8, z: u8, base: i32, hash: u32) -> super::RimeTree {
    let mut h = hash | 1;
    let height = 11 + ((draw(&mut h) >> 8) % 9) as u8;
    let stem = 2 + ((draw(&mut h) >> 8) & 1) as u8;
    super::RimeTree { x, z, base: base as i16, height, stem }
}

/// Check the final layers, including ruins and refined island undersides.
/// Keep the ground beneath each trunk intact when meshing it separately.
pub(super) fn check_support(f: &mut super::FarColumn) {
    if f.rime.is_empty() { return; }
    let dy = 1 << f.layer_level;
    let reg = reg();
    f.rime.retain(|t| {
        let y = (t.base as i32 >> f.layer_level) - f.sy0 * 32;
        let end = y + (t.height as i32 + dy - 1) / dy;
        if y < 0 || end > f.sections as i32 * 32 { return false; }
        let cell = |v: u8| (v as usize >> f.level) + 1;
        let k = cell(t.x) + FW * cell(t.z);
        let at = |i: i32| f.blocks[i as usize * FW2 + k] as u16;
        reg.solid(at(y)) && !is_tree(at(y)) && (y + 1..=end).all(|i| at(i) == id::AIR)
    });
}

impl FarCanvas<'_> {
    /// Sample the same ledges as the playable rock. Keep the centre of a
    /// narrow pinnacle even when all of the sample points miss its tip.
    fn outcrop(&mut self, kind: Outcrop, x: i32, base: i32, z: i32, hash: u32) {
        let step = 1 << self.level;
        let cx = (x >> self.level) - self.ox;
        let cz = (z >> self.level) - self.oz;
        let offset = |v| (v & (step - 1)) - step / 2;
        let (fx, fz) = (offset(x), offset(z));
        if self.level == 3 && (matches!(kind, Outcrop::Tor | Outcrop::Chalk) || fx * fx + fz * fz > 9) {
            return;
        }
        kind.courses(hash, |p, w, block, keep_tip| {
            let cy = base + (p.y >> self.level) - self.oy;
            if cy < 1 || cy >= self.ny - 1 {
                return;
            }
            let (u, v) = (fx + p.x, fz + p.z);
            let cells = |offset: i32| {
                let first = -((w - offset) >> self.level);
                let last = (offset + w) >> self.level;
                if keep_tip { first.min(0)..=last.max(0) } else { first..=last }
            };
            for dz in cells(v) {
                for dx in cells(u) {
                    if !(1..FW as i32 - 1).contains(&(cx + dx)) || !(1..FW as i32 - 1).contains(&(cz + dz)) {
                        continue;
                    }
                    let (a, b) = (dx * step - u, dz * step - v);
                    if !(keep_tip && dx == 0 && dz == 0) && a * a + b * b > w * w + w / 2 {
                        continue;
                    }
                    let i = cy as usize * FW2 + (cz + dz) as usize * FW + (cx + dx) as usize;
                    self.blocks[i] = block as u8;
                }
            }
        });
    }

    /// Draw connected horizontal sections of the tree. Radii are in world
    /// blocks, with the original sub-voxel root offset retained, so two trees
    /// snapping to adjacent cells do not have identical crowns.
    pub(super) fn tree(&mut self, t: Tree, x: i32, base: i32, z: i32, hash: u32) {
        let step = 1 << self.level;
        let Some((wood, leaf)) = species(t) else {
            if let Tree::Outcrop(kind) = t {
                self.outcrop(kind, x, base, z, hash);
            } else if self.level <= 2 {
                flora::grow(self, t, x, base * step, z, hash);
            }
            return;
        };
        let mut h = hash | 1;
        if t == Tree::Fen {
            for _ in 0..8 {
                draw(&mut h);
            }
        }
        let first = draw(&mut h);
        let pick = |n| (first >> 8) as i32 % n;
        let height = match t {
            Tree::Lantern => 9 + pick(4),
            Tree::Dusk => 11 + pick(6),
            Tree::DuskElder => 20 + pick(8),
            Tree::Cinder => 8 + pick(4),
            Tree::Rime => 11 + pick(9),
            Tree::Fen => 9 + pick(4),
            Tree::Shroom => 6 + pick(5),
            Tree::Canopy(s) => s.dimensions(hash).0,
            _ => unreachable!(),
        };
        let cx = (x >> self.level) - self.ox;
        let cz = (z >> self.level) - self.oz;
        let cy = base - self.oy;
        let mut fx = (x & (step - 1)) as f32 + 0.5 - step as f32 * 0.5;
        let mut fz = (z & (step - 1)) as f32 + 0.5 - step as f32 * 0.5;
        if t == Tree::Lantern {
            let lean = 3.0 * ((height - 4) as f32 / (height - 3) as f32).powi(2);
            let mut bend = || ((crate::noise::unit(draw(&mut h)) - 0.5) * lean).round();
            fx += bend();
            fz += bend();
        } else if t == Tree::DuskElder {
            fx += 0.5;
            fz += 0.5;
        } else if self.level < 3 && matches!(t, Tree::Canopy(Species::Acacia | Species::Thorn)) {
            // A sub-cell lean can shift the rounded crown, but should not
            // discard the whole plant when just its root cell survives.
            let angle = crate::noise::unit(first) * std::f32::consts::TAU;
            fx += angle.cos();
            fz += angle.sin();
        }
        let height = ((height + (step - 1) / 2) / step).max(if self.level < 3 { 2 } else { 1 });
        if cy < 1 || cy + height >= self.ny {
            return;
        }
        let stem = match t {
            Tree::Lantern | Tree::Fen => height - ((3 + step / 2) / step).max(1),
            Tree::Shroom => height - 1,
            Tree::Rime => 1,
            Tree::Canopy(s) => (s.dimensions(hash).1 + step / 2) / step,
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
        if self.level == 3 {
            // Only the crown resolves here. Filling the base with the stem
            // makes an eight-block-wide log in dense stands. Suppress small
            // crowns near corners that would cover an entire empty clearing.
            let radius = radius(t) + 0.5;
            if centre && fx * fx + fz * fz <= radius * radius {
                for y in 0..height {
                    put(cx, y, cz, leaf);
                }
            }
            return;
        }
        if centre {
            for y in 0..stem {
                put(cx, y, cz, wood);
            }
        }
        let size = crate::noise::unit(draw(&mut h));
        for y in stem..height {
            let a = (y - stem) as f32 / (height - stem - 1).max(1) as f32;
            let width = match t {
                Tree::Lantern => 5.7 - 2.4 * a,
                Tree::Shroom => 2.2 + ((h >> 8) & 1) as f32,
                Tree::DuskElder => 5.5 - 2.2 * a * a,
                Tree::Dusk => 4.1 - 2.2 * a * a,
                Tree::Cinder => 2.9 + 0.9 * size - 1.5 * a * a,
                Tree::Rime => (3.6 - 3.2 * a) * if y & 1 == 0 { 0.72 } else { 1.0 },
                Tree::Fen => 4.7 - 0.9 * a,
                Tree::Canopy(s) => s.radius() * match s {
                    Species::Cherry => 1.0 - 0.35 * a * a,
                    Species::Amber => 1.0 - 0.6 * a * a,
                    Species::Willow => 1.0 - 0.4 * a.powi(4),
                    Species::Cloud => 1.0 - 0.36 * a,
                    Species::Moon => 1.0 - 0.38 * a,
                    Species::Acacia | Species::Thorn => 1.0 - 0.09 * a,
                    Species::Silver => (1.0 - 0.78 * a) * if (y - stem) & 1 == 0 { 1.0 } else { 0.68 },
                },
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
                        if t == Tree::Canopy(Species::Willow) && y == stem && u * u + v * v > 14.0 {
                            let drop = ((mix(dx, 29, dz, hash) >> 28) as i32 % 5 / step).min(stem - 1);
                            for k in 1..=drop {
                                put(cx + dx, y - k, cz + dz, leaf);
                            }
                        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_crowns_keep_their_height_and_species_over_off_centre_roots() {
        use Species::*;
        for s in [Cherry, Amber, Willow, Cloud, Moon, Acacia, Silver, Thorn] {
            for level in 1..=3 {
                let step = 1 << level;
                let ny = 20;
                let mut blocks = vec![0; ny * FW2];
                for dx in 0..step {
                    blocks.fill(0);
                    let i = 12 * FW + 12;
                    blocks[i] = id::LOAM as u8;
                    let mut c = FarCanvas { blocks: &mut blocks, protected: [0; FW], level, ox: 0, oy: -1, oz: 0, ny: ny as i32, foliage: Vec::new() };
                    let hash = mix(dx, 57, step, 821);
                    c.tree(Tree::Canopy(s), 12 * step + dx, 0, 12 * step + step / 2, hash);
                    c.ground_stamps();
                    let stack = blocks.as_chunks::<FW2>().0.iter().skip(1).map(|row| row[i] as u16);
                    let h = stack.clone().take_while(|&b| b != id::AIR).count();
                    if level == 3 && (dx as f32 + 0.5 - step as f32 * 0.5).abs() > s.radius() {
                        continue;
                    }
                    let expected = ((s.dimensions(hash).0 + (step - 1) / 2) / step).max(if level < 3 { 2 } else { 1 });
                    assert_eq!(h as i32, expected, "{s:?} L{level} {dx}");
                    assert_eq!(stack.take(h).next_back(), Some(s.materials().1), "{s:?} L{level} {dx}");
                }
            }
        }
    }
}
