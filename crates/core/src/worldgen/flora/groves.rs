//! Tree forms for the Surface groves. The distant renderer uses the same
//! height, palette and crown envelope, without tracing individual branches.

use super::{Canvas, Plot, Rng, blob, id};
use glam::IVec3;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Cherry,
    Amber,
    Willow,
    Cloud,
    Moon,
    Acacia,
    Silver,
    Thorn,
}

impl Species {
    pub fn materials(self) -> (u16, u16) {
        match self {
            Self::Cherry => (id::CINDER_LOG, id::BLOSSOM_LEAF),
            Self::Amber => (id::LANTERN_LOG, id::GOLD_LEAF),
            Self::Willow => (id::FEN_LOG, id::WILLOW_LEAF),
            Self::Cloud => (id::DUSK_LOG, id::FEN_LEAF),
            Self::Moon => (id::DUSK_LOG, id::PLUM_LEAF),
            Self::Acacia => (id::CINDER_LOG, id::LANTERN_LEAF),
            Self::Silver => (id::RIME_LOG, id::SILVER_LEAF),
            Self::Thorn => (id::FEN_LOG, id::FEN_LEAF),
        }
    }

    /// Total height and height to the first substantial mass of foliage.
    pub fn dimensions(self, hash: u32) -> (i32, i32) {
        let n = |range| (hash >> 11) as i32 % range;
        match self {
            Self::Cherry => (8 + n(4), 3 + n(4)),
            Self::Amber => (14 + n(7), 5 + n(7) / 2),
            Self::Willow => (10 + n(4), 4 + n(4)),
            Self::Cloud => (21 + n(9), 11 + n(9)),
            Self::Moon => (11 + n(6), 4 + n(6) / 2),
            Self::Acacia => (8 + n(4), 4 + n(4)),
            Self::Silver => (14 + n(10), 3 + n(10) / 3),
            Self::Thorn => (5 + n(3), 2 + n(3)),
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Self::Cherry => 4.5,
            Self::Amber => 3.6,
            Self::Willow => 5.2,
            Self::Cloud => 6.0,
            Self::Moon => 3.8,
            Self::Acacia => 4.6,
            Self::Silver => 2.8,
            Self::Thorn => 2.6,
        }
    }
}

fn up(h: i32) -> IVec3 {
    IVec3::new(0, h, 0)
}

pub(super) fn radial(angle: f32, distance: f32) -> IVec3 {
    let (z, x) = angle.sin_cos();
    IVec3::new((x * distance).round() as i32, 0, (z * distance).round() as i32)
}

impl<C: Canvas> Plot<'_, C> {
    /// Walk each crossed axis separately so even sloping forks have solid
    /// face contact all the way from the trunk to their tips.
    fn limb(&mut self, from: IVec3, to: IVec3, wood: u16) {
        let delta = to - from;
        let steps = delta.abs().max_element().max(1);
        let mut p = from;
        self.block(p, wood, false);
        for i in 1..=steps {
            let next = from + (delta.abs() * i + IVec3::splat(steps / 2)) / steps * delta.signum();
            for axis in [0, 2, 1] {
                if p[axis] != next[axis] {
                    p[axis] = next[axis];
                    self.block(p, wood, false);
                }
            }
        }
    }

    fn tuft(&mut self, r: &mut Rng, p: IVec3, w: f32, h: f32, leaf: u16) {
        blob(self, r, p.as_vec3().to_array(), [w, h, w], leaf);
    }

    fn trail(&mut self, p: IVec3, length: i32, block: u16) {
        for k in 0..length {
            self.block(p - up(k), block, true);
        }
    }

    pub(super) fn tree(&mut self, species: Species, hash: u32, r: &mut Rng) {
        let (wood, leaf) = species.materials();
        let (height, stem) = species.dimensions(hash);
        let tip = height - 1;
        let start = r.f() * TAU;
        match species {
            Species::Cherry => {
                // Short vase with an open centre below overlapping sprays.
                let fork = up(stem - 2);
                self.limb(IVec3::ZERO, fork, wood);
                let n = 3 + r.below(3);
                for i in 0..n {
                    let a = start + TAU * i as f32 / n as f32;
                    let elbow = fork + up(1) + radial(a, 2.0);
                    let end = up(tip - 3 - (i & 1)) + radial(a + 0.3, 2.5 + r.f());
                    self.limb(fork, elbow, wood);
                    self.limb(elbow, end, wood);
                    let spread = 2.0 + r.f() * 0.65;
                    self.tuft(r, end + up(1), spread, 1.65, leaf);
                    if i & 1 == 0 {
                        self.tuft(r, end + radial(a + 0.75, 1.5), 1.45, 1.2, leaf);
                    }
                }
                self.tuft(r, up(tip - 1), 2.55, 1.55, leaf);
            }
            Species::Amber => {
                // Long leader with ascending, spirally set flame-shaped lobes.
                self.limb(IVec3::ZERO, up(tip - 2), wood);
                let n = 5 + r.below(3);
                for i in 0..n {
                    let y = stem + 1 + (tip - stem - 3) * i / n;
                    let p = up(y) + radial(start + 2.4 * i as f32, 2.0 - i as f32 / n as f32);
                    self.limb(up(y - 2), p, wood);
                    let w = 1.95 + 0.45 * r.f();
                    self.tuft(r, p, w, 2.55, leaf);
                }
                self.tuft(r, up(tip - 2), 1.95, 2.5, leaf);
            }
            Species::Willow => {
                // Arching ribs terminate in separated curtains. The shorter
                // inside tresses leave a sheltered hollow around the bole.
                let fork = up(tip - 5);
                self.limb(IVec3::ZERO, fork, wood);
                let n = 5 + r.below(3);
                for i in 0..n {
                    let a = start + TAU * i as f32 / n as f32;
                    let root = radial(a, 2.0);
                    self.limb(up(2), root - up(1), id::FEN_ROOT);
                    let arch = up(tip - 2) + radial(a, 2.0);
                    let p = up(tip - 3) + radial(a, 3.6);
                    self.limb(fork, arch, wood);
                    self.limb(arch, p, wood);
                    self.tuft(r, p, 2.35, 1.75, leaf);
                    for j in -2..=2 {
                        let drop = p + radial(a + j as f32 * 0.54, 1.55);
                        self.trail(drop, 2 + r.below(tip - 4), leaf);
                    }
                }
                self.tuft(r, up(tip - 2), 3.6, 2.35, leaf);
            }
            Species::Cloud => {
                // A fluted giant with high, stepped shelves. Buttresses taper
                // into the ground beyond the trunk, below a clear mid-storey.
                for d in [IVec3::ZERO, IVec3::X, IVec3::Z, IVec3::X + IVec3::Z] {
                    self.limb(d - up(2), d + up(tip - 4 - r.below(4)), wood);
                }
                for d in [IVec3::X, IVec3::Z, -IVec3::X, -IVec3::Z] {
                    let foot = d * (3 + r.below(2));
                    self.limb(up(5 + r.below(4)), foot, id::DUSK_ROOT);
                    self.limb(foot, foot - up(2), id::DUSK_ROOT);
                    self.block(foot + up(1), id::CAVE_FERN, true);
                }
                for i in 0..7 {
                    let a = start + i as f32 * 2.4;
                    let y = stem + i;
                    let end = up(y) + radial(a, 4.2 - i as f32 * 0.3);
                    self.limb(up(y - 3), end, wood);
                    // The diagonal at (2, 0, 2) must be solid so the outer
                    // fringe on the next layer always has a neighbour.
                    self.tuft(r, end + up(1), 3.3, 1.85, leaf);
                    let hanging = end + radial(a, 2.0);
                    self.trail(hanging, 3 + r.below(6), id::HANGING_VINE);
                }
                self.tuft(r, up(tip - 2), 3.95, 2.45, leaf);
            }
            Species::Moon => {
                // Alternate crescent boughs, each carrying a pendant light.
                self.limb(IVec3::ZERO, up(tip - 2), wood);
                for i in 0..4 {
                    let a = start + 2.8 * i as f32;
                    let y = stem + 1 + i * (tip - stem - 3) / 3;
                    let bend = radial(a - 0.5, 2.0) + up(y - 1);
                    let end = radial(a, 3.0 - 0.35 * i as f32) + up(y);
                    self.limb(up(y - 1), bend, wood);
                    self.limb(bend, end, wood);
                    self.tuft(r, end + up(1), 2.3, 1.5, leaf);
                    // Hang the light beyond the bend, clear of the last
                    // vertical step in the branch.
                    let pendant = end + radial(a, 1.0);
                    self.block(pendant, leaf, true);
                    self.block(pendant - up(1), id::LUMEN_CAP, true);
                }
                self.tuft(r, up(tip - 1), 2.2, 1.4, leaf);
            }
            Species::Acacia | Species::Thorn => {
                // Wind-trained boughs. The savanna form spans two broad,
                // offset tables, the downs form grows close to the ground.
                let tall = species == Species::Acacia;
                let fork = up(stem - 1);
                self.limb(IVec3::ZERO, fork, wood);
                for (i, angle) in [0.0, 2.7, 4.3].into_iter().enumerate() {
                    let a = start + angle;
                    let reach = if tall { 4.0 - i as f32 } else { 2.0 - 0.5 * i as f32 };
                    let end = up(tip - 1 - (i as i32 & 1)) + radial(a, reach);
                    let joint = fork + radial(a, reach * 0.6) + up(1);
                    self.limb(fork, joint, wood);
                    self.limb(joint, end, wood);
                    let w = if tall { 2.75 + r.f() * 0.65 } else { 1.7 + r.f() * 0.45 };
                    self.tuft(r, end, w, if tall { 1.18 } else { 1.5 }, leaf);
                }
            }
            Species::Silver => {
                // Gaps between downward-pointing whorls make the lit spire
                // much narrower than a rimepine even at the same height.
                self.limb(IVec3::ZERO, up(tip - 2), wood);
                for y in (stem + 1..tip - 1).step_by(3) {
                    let reach = 1.0 + 2.3 * (tip - y) as f32 / (tip - stem) as f32;
                    let a = r.f() * TAU;
                    for k in 0..5 {
                        let angle = a + k as f32 * TAU / 5.0;
                        let mut last = up(y);
                        for step in 1..=reach.round() as i32 {
                            let p = up(y - step / 2) + radial(angle, step as f32);
                            if p.x != last.x && p.z != last.z {
                                self.block(IVec3::new(p.x, last.y, last.z), leaf, true);
                            }
                            self.block(p, leaf, true);
                            self.block(p + up(1), leaf, true);
                            last = p;
                        }
                    }
                    self.tuft(r, up(y), reach * 0.75, 1.6, leaf);
                }
                self.tuft(r, up(tip - 2), 1.3, 2.35, leaf);
            }
        }
    }
}
