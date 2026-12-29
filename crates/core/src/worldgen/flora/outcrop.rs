//! Rocks grow in horizontal courses. Both render distances use the same
//! course centres and materials, including thin tips and leaning pinnacles.

use super::{Canvas, Plot, Rng, groves::radial, id};
use glam::IVec3;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcrop {
    Tor,
    Chalk,
    Hoodoo,
    Glass,
    Basalt,
    Serac,
    Karst,
}

impl Outcrop {
    /// Emit the centre, radius, block and whether this course belongs
    /// to the main formation (as opposed to a smaller companion).
    pub fn courses(self, hash: u32, mut place: impl FnMut(IVec3, i32, u16, bool)) {
        let mut r = Rng(hash | 1);
        let angle = r.f() * TAU;
        let up = IVec3::Y;
        match self {
            Self::Tor | Self::Chalk => {
                // A line of exposed beds with a broken, stair-stepped crest.
                let tor = self == Self::Tor;
                let axis = radial(angle, 1.0);
                let rise = if tor { 3 + r.below(4) } else { 2 + r.below(2) };
                for i in -1i32..=1 {
                    let top = (rise - i.abs() * (1 + r.below(3))).max(1);
                    for y in -2..top {
                        let hard = (y + rise).rem_euclid(3) == 1;
                        let radius = if i == 0 && (hard || y < 1) { 2 } else { 1 };
                        let b = match (tor, hard) {
                            (true, true) => id::FELLSTONE,
                            (true, false) => id::SHALE,
                            (false, true) => id::TRAVERTINE,
                            (false, false) => id::CHALK,
                        };
                        place(axis * (i * 2) + up * y, radius, b, i == 0);
                    }
                }
            }
            Self::Hoodoo | Self::Karst => {
                // Eroded necks beneath resistant overhangs. Smaller neighbours
                // repeat the same bedding at a common world-relative height.
                let karst = self == Self::Karst;
                let rise = if karst { 6 + r.below(9) } else { 5 + r.below(8) };
                let n = 1 + r.below(3);
                let phase = r.below(6);
                for i in (0..n).rev() {
                    let centre = if i == 0 { IVec3::ZERO } else { radial(angle + i as f32 * 2.4, 3.5) };
                    let h = if i == 0 { rise } else { 2 + r.below(rise - 3) };
                    let radius = if i == 0 { 2 } else { 1 };
                    for y in -3..h {
                        let seam = (y + phase).rem_euclid(6);
                        let cap = y >= h - 2;
                        let waist = !cap && y >= h / 3 && (!karst || seam < 2);
                        let w = radius + i32::from(y < 1 || cap) - i32::from(waist);
                        let b = if karst {
                            if y == h - 1 { id::MOSS_SWARD } else if seam < 2 { id::CHALK } else { id::TRAVERTINE }
                        } else if cap || seam == 0 {
                            id::JASPER
                        } else if seam == 3 {
                            id::OCHRESTONE
                        } else {
                            id::ROSESTONE
                        };
                        place(centre + up * y, w, b, i == 0);
                    }
                }
            }
            Self::Glass | Self::Serac => {
                // A faceted leader and a fan of shorter splinters diverging
                // from its foot. Freeze the lean before each one-block tip.
                let ice = self == Self::Serac;
                let rise = 7 + r.below(if ice { 11 } else { 8 });
                let n = 3 + r.below(4);
                for i in 0..n {
                    let a = angle + i as f32 * TAU / n as f32;
                    let h = if i == 0 { rise } else { 3 + r.below(rise - 4) };
                    let foot = if i == 0 { IVec3::ZERO } else { radial(a, 2.5) };
                    let tilt = if ice { 0.9 } else { 2.4 };
                    for y in -2..h {
                        let t = y.max(0).min(h - 3) as f32 / h as f32;
                        let p = foot + up * y + radial(a, t * tilt);
                        let w = if y >= h - 2 { 0 } else if i == 0 && y < h / 2 { 2 } else { 1 };
                        let b = if ice {
                            if y == h - 1 { id::SNOW } else { id::DEEP_ICE }
                        } else if y == h - 1 && i == 0 {
                            id::CRYSTAL_CYAN
                        } else {
                            id::VERDIGRIS
                        };
                        place(p, w, b, i == 0);
                    }
                }
            }
            Self::Basalt => {
                // Jointed lava columns with light, vesicular caps.
                let rise = 4 + r.below(7);
                let n = 4 + r.below(5);
                for i in 0..n {
                    let centre = if i == 0 { IVec3::ZERO } else { radial(angle + i as f32 * 2.4, 1.8 + r.f()) };
                    let h = if i == 0 { rise } else { 1 + r.below(rise - 1) };
                    let pale = r.below(3);
                    for y in -2..h {
                        let b = if y >= h - pale { id::PUMICE } else { id::BASALT };
                        place(centre + up * y, 1, b, i == 0);
                    }
                }
            }
        }
    }
}

impl<C: Canvas> Plot<'_, C> {
    pub(super) fn outcrop(&mut self, kind: Outcrop, hash: u32) {
        let mut r = Rng(hash ^ 0x4ab3_5da7);
        kind.courses(hash, |p, w, b, _| {
            for z in -w..=w {
                for x in -w..=w {
                    if x * x + z * z > w * w + w / 2 {
                        continue;
                    }
                    let q = p + IVec3::new(x, 0, z);
                    self.block(q, b, false);
                    if b == id::MOSS_SWARD {
                        if r.below(4) == 0 {
                            self.block(q + IVec3::Y, id::CAVE_FERN, true);
                        }
                        if (x.abs() + z.abs() == w && (x == 0 || z == 0)) && r.below(3) != 0 {
                            let edge = q + IVec3::new(x.signum(), 0, z.signum());
                            self.block(edge, id::FEN_LEAF, true);
                            for k in 1..=r.below(5).min(q.y) {
                                self.block(edge - IVec3::Y * k, id::HANGING_VINE, true);
                            }
                        }
                    }
                }
            }
        });
    }
}
