//! The shape of the land: a pure function from (seed, x, z) to height, biome
//! and a few masks. Near terrain and every distant detail level call the same
//! code at different sample spacing, so they always agree.

use crate::noise::{Fractal, Grid2, Kind, curve, mix, smooth, unit};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Biome {
    Abyss,
    Shelf,
    Shoals,
    River,
    Beach,
    Sunmead,
    Duskwood,
    Emberfall,
    Mirefen,
    OchreDunes,
    Saltpans,
    Stairlands,
    Highlands,
    Frostfell,
    Crags,
    Whitecrown,
    BlossomVale,
    Amberwood,
    WillowMarsh,
    HeatherMoors,
    CloudForest,
    MoonGrove,
    Sunsteppe,
    RedCanyon,
    GlassDesert,
    AshBarrens,
    SilverTaiga,
    GlacierBasin,
    ChalkDowns,
    MossKarst,
    KelpForest,
    PrismReef,
}

impl Biome {
    pub const ALL: [Biome; 32] = [
        Biome::Abyss,
        Biome::Shelf,
        Biome::Shoals,
        Biome::River,
        Biome::Beach,
        Biome::Sunmead,
        Biome::Duskwood,
        Biome::Emberfall,
        Biome::Mirefen,
        Biome::OchreDunes,
        Biome::Saltpans,
        Biome::Stairlands,
        Biome::Highlands,
        Biome::Frostfell,
        Biome::Crags,
        Biome::Whitecrown,
        Biome::BlossomVale,
        Biome::Amberwood,
        Biome::WillowMarsh,
        Biome::HeatherMoors,
        Biome::CloudForest,
        Biome::MoonGrove,
        Biome::Sunsteppe,
        Biome::RedCanyon,
        Biome::GlassDesert,
        Biome::AshBarrens,
        Biome::SilverTaiga,
        Biome::GlacierBasin,
        Biome::ChalkDowns,
        Biome::MossKarst,
        Biome::KelpForest,
        Biome::PrismReef,
    ];
    #[inline(always)]
    pub fn from_u8(v: u8) -> Biome {
        Self::ALL.get(v as usize).copied().unwrap_or(Self::Abyss)
    }
    pub fn name(self) -> &'static str {
        match self {
            Biome::Abyss => "The Abyss",
            Biome::Shelf => "Open Shelf",
            Biome::Shoals => "Coral Shoals",
            Biome::River => "Riverbed",
            Biome::Beach => "Strand",
            Biome::Sunmead => "Sunmead",
            Biome::Duskwood => "Duskwood",
            Biome::Emberfall => "Emberfall",
            Biome::Mirefen => "Mirefen",
            Biome::OchreDunes => "Ochre Dunes",
            Biome::Saltpans => "Saltpans",
            Biome::Stairlands => "The Stairlands",
            Biome::Highlands => "Teal Highlands",
            Biome::Frostfell => "Frostfell",
            Biome::Crags => "The Crags",
            Biome::Whitecrown => "Whitecrown",
            Biome::BlossomVale => "Blossom Vale",
            Biome::Amberwood => "Amberwood",
            Biome::WillowMarsh => "Willow Marsh",
            Biome::HeatherMoors => "Heather Moors",
            Biome::CloudForest => "Cloud Forest",
            Biome::MoonGrove => "Moon Grove",
            Biome::Sunsteppe => "Sunsteppe",
            Biome::RedCanyon => "Red Canyon",
            Biome::GlassDesert => "Glass Desert",
            Biome::AshBarrens => "Ash Barrens",
            Biome::SilverTaiga => "Silver Taiga",
            Biome::GlacierBasin => "Glacier Basin",
            Biome::ChalkDowns => "Chalk Downs",
            Biome::MossKarst => "Moss Karst",
            Biome::KelpForest => "Kelp Forest",
            Biome::PrismReef => "Prism Reef",
        }
    }
    pub fn is_water(self) -> bool {
        matches!(self, Biome::Abyss | Biome::Shelf | Biome::Shoals | Biome::River | Biome::KelpForest | Biome::PrismReef)
    }
    pub fn cold(self) -> bool {
        matches!(self, Biome::Frostfell | Biome::Whitecrown | Biome::SilverTaiga | Biome::GlacierBasin)
    }
    pub fn arid(self) -> bool {
        matches!(self, Biome::OchreDunes | Biome::Saltpans | Biome::Stairlands | Biome::RedCanyon | Biome::GlassDesert | Biome::AshBarrens | Biome::Sunsteppe)
    }
}

const WARP_X: Fractal = Fractal::new(101, 700.0, 2);
const WARP_Z: Fractal = Fractal::new(102, 700.0, 2);
const CONTINENT: Fractal = Fractal::new(103, 3600.0, 4);
const UPLIFT: Fractal = Fractal::new(104, 1700.0, 3);
const RIDGE: Fractal = Fractal::new(105, 640.0, 6).kind(Kind::Ridged).gain(0.5);
const HILLS: Fractal = Fractal::new(106, 240.0, 4);
const DETAIL: Fractal = Fractal::new(107, 38.0, 2);
const RIVER: Fractal = Fractal::new(108, 1500.0, 3);
const HEAT: Fractal = Fractal::new(109, 3000.0, 2);
const WET: Fractal = Fractal::new(110, 2300.0, 2);
const ODD: Fractal = Fractal::new(111, 1500.0, 2);
const DUNE: Fractal = Fractal::new(112, 130.0, 2).kind(Kind::Ridged);
const MESA: Fractal = Fractal::new(113, 430.0, 4);
const GROVE: Fractal = Fractal::new(114, 170.0, 3);
const PATCH: Fractal = Fractal::new(115, 21.0, 1);
const MOUTH: Fractal = Fractal::new(116, 210.0, 2);
const ISLE_REGION: Fractal = Fractal::new(117, 2800.0, 1);
const ISLE: Fractal = Fractal::new(118, 260.0, 3);
const ISLE_ALT: Fractal = Fractal::new(119, 1200.0, 1);
// Cross-cut the much broader temperature and rain bands. The same wet climate
// can have a cloud forest on one side of a valley and a plum grove on the other.
const PROVINCE: Fractal = Fractal::new(120, 780.0, 2);

const LAND: &[(f32, f32)] = &[
    (-0.60, -158.0),
    (-0.36, -96.0),
    (-0.23, -52.0),
    (-0.14, -17.0),
    (-0.095, -4.0),
    (-0.07, 2.2),
    (0.0, 9.0),
    (0.12, 20.0),
    (0.30, 36.0),
    (0.55, 58.0),
];

/// Sampled land surface over a square grid.
pub struct Surface {
    pub n: usize,
    /// World position of sample (0, 0) and spacing between samples.
    pub x0: f64,
    pub z0: f64,
    pub step: f64,
    /// Height of the ground; the top solid block is `h.floor() - 1`.
    pub h: Vec<f32>,
    pub biome: Vec<u8>,
    /// Amplitude of 3D overhangs in blocks.
    pub rough: Vec<f32>,
    /// Vegetation density, roughly -0.5..0.5.
    pub grove: Vec<f32>,
    /// Small-scale blotches, for grouping surface materials.
    pub patch: Vec<f32>,
    /// Positive where caves may break the surface.
    pub mouth: Vec<f32>,
    /// Floating isle extents. `isle_top <= isle_bottom` means none.
    pub isle_top: Vec<f32>,
    pub isle_bottom: Vec<f32>,
    pub has_isles: bool,
    /// Temperature after altitude cooling; below about -0.2 water freezes.
    pub heat: Vec<f32>,
    pub max_rough: f32,
}

impl Surface {
    #[inline(always)]
    pub fn at(&self, ix: usize, iz: usize) -> usize {
        iz * self.n + ix
    }
}

/// Evaluate a slowly varying field on every fourth sample and interpolate.
fn field(f: &Fractal, seed: u32, g: &Grid2, warp: Option<(&[f32], &[f32])>, out: &mut [f32]) {
    const S: usize = 4;
    let finest = f.wavelength / f.lacunarity.powi(f.octaves as i32 - 1);
    if finest < g.step * S as f64 * 9.0 || g.nx < 16 {
        f.grid(seed, g, warp, out);
        return;
    }
    let cn = (g.nx - 1).div_ceil(S) + 1;
    let coarse = Grid2 { x0: g.x0, z0: g.z0, step: g.step * S as f64, nx: cn, nz: cn };
    let mut c = [0.0f32; 400];
    match warp {
        None => f.grid(seed, &coarse, None, &mut c),
        Some((wx, wz)) => {
            let mut cx = [0.0f32; 400];
            let mut cz = [0.0f32; 400];
            for iz in 0..cn {
                for ix in 0..cn {
                    let j = (iz * S).min(g.nz - 1) * g.nx + (ix * S).min(g.nx - 1);
                    cx[iz * cn + ix] = wx[j];
                    cz[iz * cn + ix] = wz[j];
                }
            }
            f.grid(seed, &coarse, Some((&cx, &cz)), &mut c);
        }
    }
    let mut row = [0.0f32; 32];
    for iz in 0..g.nz {
        let (z0, tz) = (iz / S, (iz % S) as f32 / S as f32);
        let z1 = (z0 + 1).min(cn - 1);
        for (ix, r) in row.iter_mut().enumerate().take(cn) {
            let a = c[z0 * cn + ix];
            *r = a + (c[z1 * cn + ix] - a) * tz;
        }
        let dst = &mut out[iz * g.nx..(iz + 1) * g.nx];
        // Interpolate a whole interval at once. The last coarse sample
        // belongs to the tail on a 4k + 1 grid.
        let expand = |a: f32, b: f32| std::array::from_fn(|j| a + (b - a) * (j as f32 / S as f32));
        let (groups, tail) = dst.as_chunks_mut::<S>();
        for (group, pair) in groups.iter_mut().zip(row.windows(2)) {
            *group = expand(pair[0], pair[1]);
        }
        let last = groups.len();
        let end = expand(row[last], row[(last + 1).min(cn - 1)]);
        tail.copy_from_slice(&end[..tail.len()]);
    }
}

fn any(v: &[f32], f: impl Fn(f32) -> bool) -> bool {
    v.iter().any(|&x| f(x))
}

/// Compute the surface on an `n`×`n` grid (`n <= 64`).
///
/// Use `n = 4k + 1`: slow fields are sampled on every fourth point, and that
/// width makes the last one land inside the grid, so neighbours agree exactly.
pub fn surface(seed: u32, x0: f64, z0: f64, step: f64, n: usize) -> Surface {
    sample(seed, x0, z0, step, n, true)
}

pub(super) fn sample(seed: u32, x0: f64, z0: f64, step: f64, n: usize, expanded: bool) -> Surface {
    debug_assert!(n % 4 == 1 || n < 16);
    let g = Grid2 { x0, z0, step, nx: n, nz: n };
    let m = n * n;
    let buf = || vec![0.0f32; m];
    let (mut wx, mut wz) = (buf(), buf());
    field(&WARP_X, seed, &g, None, &mut wx);
    field(&WARP_Z, seed, &g, None, &mut wz);
    for v in wx.iter_mut().chain(wz.iter_mut()) {
        *v *= 95.0;
    }
    let warp = Some((&wx[..], &wz[..]));
    let (mut cont, mut up, mut river, mut heat, mut wet, mut odd) = (buf(), buf(), buf(), buf(), buf(), buf());
    field(&CONTINENT, seed, &g, warp, &mut cont);
    field(&UPLIFT, seed, &g, warp, &mut up);
    field(&RIVER, seed, &g, warp, &mut river);
    field(&HEAT, seed, &g, warp, &mut heat);
    field(&WET, seed, &g, warp, &mut wet);
    field(&ODD, seed, &g, warp, &mut odd);
    let mut province = buf();
    if expanded {
        field(&PROVINCE, seed, &g, warp, &mut province);
    }
    let (mut hills, mut detail, mut grove, mut patch, mut mouth) = (buf(), buf(), buf(), buf(), buf());
    field(&HILLS, seed, &g, None, &mut hills);
    if step < 24.0 {
        DETAIL.grid(seed, &g, None, &mut detail);
    }
    if step < 12.0 {
        PATCH.grid(seed, &g, None, &mut patch);
    }
    field(&GROVE, seed, &g, None, &mut grove);
    if step < 2.0 {
        field(&MOUTH, seed, &g, None, &mut mouth);
    }

    // Region weights decide which expensive fields are needed at all.
    let (mut mount, mut arid) = (buf(), buf());
    for i in 0..m {
        arid[i] = smooth(0.07, 0.16, heat[i]) * smooth(0.03, -0.07, wet[i]);
        mount[i] = smooth(0.03, 0.27, up[i]) * smooth(-0.05, 0.08, cont[i]) * (1.0 - 0.85 * arid[i]);
    }
    let (mut ridge, mut dune, mut mesa) = (buf(), buf(), buf());
    if any(&mount, |v| v > 0.0) {
        RIDGE.grid(seed, &g, warp, &mut ridge);
    }
    if any(&arid, |v| v > 0.0) {
        DUNE.grid(seed, &g, None, &mut dune);
        field(&MESA, seed, &g, None, &mut mesa);
    }

    let mut s = Surface {
        n,
        x0,
        z0,
        step,
        h: buf(),
        biome: vec![0; m],
        rough: buf(),
        grove,
        patch: Vec::new(),
        mouth,
        isle_top: Vec::new(),
        isle_bottom: Vec::new(),
        has_isles: false,
        heat: buf(),
        max_rough: 0.0,
    };

    // Separate the piecewise curve and biome branches so the intervening
    // hills, cliffs and mountain calculations can run in vector lanes.
    for (h, &c) in s.h.iter_mut().zip(&cont) {
        *h = curve(LAND, c);
    }

    for i in 0..m {
        let (c, mt, od) = (cont[i], mount[i], odd[i]);
        let mut h = s.h[i];
        let inland = smooth(-0.08, 0.10, c);
        h += hills[i] * (5.0 + 26.0 * inland) * (1.0 - 0.4 * mt);
        h += detail[i] * (1.1 + 5.0 * mt);

        // Pale cliffs along some coasts.
        let cliff = smooth(0.10, 0.17, od) * smooth(-0.078, -0.066, c) * smooth(0.06, -0.02, c);
        h += cliff * 24.0;

        // Mountain ranges: broad shoulders with sharp ridged crests.
        let r = ((ridge[i] - 0.22) / 0.66).clamp(0.0, 1.15);
        h += mt * (22.0 + 40.0 * r + 285.0 * r * r * mt);
        s.h[i] = h;
    }

    for i in 0..m {
        let (c, mt, ar, od) = (cont[i], mount[i], arid[i], odd[i]);
        let mut h = s.h[i];

        // Arid country splits three ways.
        let w_mesa = ar * smooth(-0.01, 0.05, od);
        let w_salt = ar * smooth(-0.15, -0.20, od);
        let w_dune = (ar - w_mesa - w_salt).max(0.0);
        if ar > 0.0 && c > -0.1 {
            h += w_dune * (dune[i] * 21.0 - 6.0);
            h += (8.0 + detail[i] * 0.3 - h) * w_salt * smooth(-0.07, -0.03, c);
            let steps = 14.0
                + 34.0 * smooth(-0.10, -0.075, mesa[i])
                + 30.0 * smooth(0.02, 0.04, mesa[i])
                + 34.0 * smooth(0.13, 0.15, mesa[i])
                + hills[i] * 7.0
                + detail[i] * 1.6;
            h += (steps - h) * w_mesa * smooth(-0.07, -0.02, c);
        }

        // Fens sit right at the waterline.
        let w_mire = smooth(0.05, 0.12, wet[i]) * smooth(-0.10, -0.02, heat[i]) * smooth(0.13, 0.06, c) * smooth(-0.085, -0.07, c) * (1.0 - mt);
        h += (0.6 + hills[i] * 7.0 + detail[i] * 2.4 - h) * w_mire;

        // Rivers cut valleys down to the sea and fade out in the high ranges.
        let rv = river[i].abs();
        let valley = smooth(0.085, 0.008, rv) * (1.0 - 0.8 * mt) * (1.0 - 0.7 * w_mesa) * smooth(-0.10, -0.06, c);
        let bed = -5.5 + detail[i] * 1.2;
        if h > bed {
            h += (bed - h) * valley * valley * (3.0 - 2.0 * valley);
        }
        // Blend relief before the jittered biome decision. Even a border
        // dotted with outlying trees cannot produce a one-block-wide cliff.
        let p = province[i];
        if expanded {
            let inland = smooth(2.0, 16.0, h) * (1.0 - valley);
            if inland > 0.0 {
                let rock = s.grove[i];
                let high = smooth(0.06, 0.21, p);
                let low = smooth(-0.06, -0.21, p);
                let temp = heat[i] - (h - 45.0).max(0.0) * 0.0013;
                let cold = smooth(-0.13, -0.235, temp);
                let humid = smooth(0.045, 0.14, wet[i]) * (1.0 - cold);
                // Channels cut flat floors between banded sandstone fins.
                let gorge = smooth(0.135, 0.025, rock.abs());
                let canyon = ar * high * (12.0 - gorge * (h * 0.65).min(42.0));
                // Limestone towers have steep flanks and broad, rounded tops.
                let towers = smooth(0.065, 0.225, rock) * (28.0 + 8.0 * hills[i]);
                let karst = humid * high * (towers - 3.0);
                // Scoured basins with ribs of ice and recessed blue floors.
                let ice = cold * low * (smooth(0.10, 0.28, rock.abs()) * 9.0 - (h * 0.23).min(21.0));
                // Wind scours shallow bowls into dry glass fields. Rolling chalk
                // downs pick up the same folds where the climate is milder.
                let folds = low * (1.0 - cold) * (1.0 - humid) * (hills[i] * 11.0 - rock.abs() * 5.0);
                h += inland * (canyon + karst + ice + folds);
            } else if h < -3.0 && h > -30.0 && p > 0.0 {
                // A broken reef shelf stays below the intertidal zone.
                let shelf = smooth(-30.0, -18.0, h) * smooth(-3.0, -10.0, h);
                h += shelf * smooth(0.0, 0.12, p) * smooth(0.015, 0.095, heat[i])
                    * (1.0 + 4.5 * smooth(-0.05, 0.10, s.grove[i]));
            }
        }
        s.h[i] = h.clamp(-178.0, 430.0);

        // Biome choice is jittered so borders dissolve instead of forming lines.
        let (ix, iz) = (i % n, i / n);
        let (bx, bz) = ((x0 + ix as f64 * step).floor() as i32, (z0 + iz as f64 * step).floor() as i32);
        let jit = (unit(mix(bx, 17, bz, seed)) - 0.5) * 0.022 + patch[i] * 0.016;
        let t = heat[i] - (h - 45.0).max(0.0) * 0.0013 + jit;
        let w = wet[i] + jit;
        s.heat[i] = t;
        let biome = if h < -0.6 {
            if valley > 0.6 && c > -0.075 {
                Biome::River
            } else if h > -24.0 && t > 0.03 {
                Biome::Shoals
            } else if h > -50.0 {
                Biome::Shelf
            } else {
                Biome::Abyss
            }
        } else if w_mire > 0.5 {
            Biome::Mirefen
        } else if (h < 3.2 + jit * 40.0 && c < -0.045 && mt < 0.5) || (h < 1.4 && valley > 0.5) {
            Biome::Beach
        } else if ar + jit * 4.0 > 0.5 {
            if w_mesa > w_dune && w_mesa > w_salt {
                Biome::Stairlands
            } else if w_salt > w_dune {
                Biome::Saltpans
            } else {
                Biome::OchreDunes
            }
        } else if t < -0.30 {
            if h > 105.0 { Biome::Whitecrown } else { Biome::Frostfell }
        } else if h > 118.0 + jit * 900.0 && mt > 0.4 {
            Biome::Crags
        } else if t < -0.165 {
            Biome::Frostfell
        } else if w > 0.055 {
            Biome::Duskwood
        } else if t > 0.055 {
            Biome::Emberfall
        } else if od > 0.05 || h > 62.0 {
            Biome::Highlands
        } else {
            Biome::Sunmead
        };
        s.biome[i] = if expanded { province_biome(biome, p + jit, t, w, h, od) } else { biome } as u8;
        let rough = mt * smooth(0.42, 0.72, ridge[i]) * 15.0 * smooth(40.0, 90.0, h) + w_mesa * 6.0 * (1.0 - valley);
        s.rough[i] = if rough > 0.8 { rough } else { 0.0 };
        s.max_rough = s.max_rough.max(s.rough[i]);
    }

    s.patch = patch;

    // Floating isles drift over a few regions.
    let mut region = buf();
    field(&ISLE_REGION, seed, &g, None, &mut region);
    if any(&region, |v| v > 0.20) {
        let (mut isle, mut alt) = (buf(), buf());
        field(&ISLE, seed, &g, None, &mut isle);
        field(&ISLE_ALT, seed, &g, None, &mut alt);
        s.isle_top = vec![-1000.0; m];
        s.isle_bottom = vec![0.0; m];
        for i in 0..m {
            let k = smooth(0.10, 0.40, isle[i]) * smooth(0.20, 0.30, region[i]);
            if k > 0.02 {
                let a = 205.0 + alt[i] * 90.0;
                let depth = k.powf(1.25) * (36.0 + 60.0 * hills[i].abs()) + detail[i] * 3.0 * k;
                let top = a + k * 7.0 + hills[i] * 9.0 * k + detail[i];
                if a - depth > s.h[i] + 30.0 && depth > 1.0 {
                    s.isle_top[i] = top;
                    s.isle_bottom[i] = a - depth;
                    s.has_isles = true;
                }
            }
        }
    }
    s
}

/// Branch within an established climate, keeping sea, river and land distinct.
/// Small-scale patches alter the margin, never the relief of the province.
#[inline]
fn province_biome(base: Biome, p: f32, t: f32, w: f32, h: f32, odd: f32) -> Biome {
    use Biome::*;
    match base {
        Shoals if p > 0.045 && h < -2.0 => PrismReef,
        Shelf | Shoals if (-44.0..-5.0).contains(&h) && t > -0.2 && p < -0.065 => KelpForest,
        Mirefen if p > -0.01 => WillowMarsh,
        Frostfell | Whitecrown if p < -0.11 => GlacierBasin,
        Frostfell if p > 0.065 => SilverTaiga,
        Crags if t < -0.15 && p < -0.08 => GlacierBasin,
        OchreDunes | Saltpans | Stairlands if p > 0.115 => RedCanyon,
        OchreDunes | Saltpans | Stairlands if p < -0.12 => GlassDesert,
        OchreDunes | Stairlands if t > 0.23 && odd > -0.03 => AshBarrens,
        Emberfall if p < -0.155 => AshBarrens,
        Emberfall if w < 0.0 && p > 0.0 => Sunsteppe,
        Emberfall if p > 0.12 => Amberwood,
        Duskwood if p > 0.16 => MossKarst,
        Duskwood if p < -0.17 => MoonGrove,
        Duskwood if h > 49.0 || (w > 0.19 && odd < -0.06) => CloudForest,
        Duskwood if p > 0.045 && t > -0.06 => BlossomVale,
        Duskwood if p < -0.065 && t > -0.045 => Amberwood,
        Sunmead | Highlands if p < -0.14 => ChalkDowns,
        Highlands if p > 0.035 => HeatherMoors,
        Sunmead if p > 0.12 && t < -0.07 => HeatherMoors,
        Sunmead if p > 0.09 => BlossomVale,
        Sunmead if w < -0.14 && t > 0.0 => Sunsteppe,
        _ => base,
    }
}

/// Search outward from a point for the middle of a biome.
pub fn find_biome(seed: u32, want: Biome, x: i32, z: i32, reach: i32) -> Option<(i32, i32)> {
    search(seed, true, want, x, z, reach)
}

impl super::Generator {
    /// Locate an interior patch in this world's version of the Surface.
    pub fn find_biome(&self, want: Biome, x: i32, z: i32, reach: i32) -> Option<(i32, i32)> {
        if self.dimension != super::Dimension::Surface || (!self.expanded && want as u8 >= Biome::BlossomVale as u8) {
            return None;
        }
        search(self.seed, self.expanded, want, x, z, reach)
    }
}

fn search(seed: u32, expanded: bool, want: Biome, x: i32, z: i32, reach: i32) -> Option<(i32, i32)> {
    const STEP: i32 = 64;
    const N: i32 = 33;
    let tile = STEP * (N - 1);
    let rings = reach / tile + 1;
    let mut best: Option<(i32, (i32, i32))> = None;
    for r in 0..=rings {
        for tz in -r..=r {
            for tx in -r..=r {
                if tx.abs().max(tz.abs()) != r {
                    continue;
                }
                let (ox, oz) = (x + tx * tile - tile / 2, z + tz * tile - tile / 2);
                let s = sample(seed, ox as f64, oz as f64, STEP as f64, N as usize, expanded);
                for iz in 2..N as usize - 2 {
                    for ix in 2..N as usize - 2 {
                        if s.biome[s.at(ix, iz)] != want as u8 {
                            continue;
                        }
                        let (u, v) = (ox + ix as i32 * STEP, oz + iz as i32 * STEP);
                        if (u - x).abs().max((v - z).abs()) > reach {
                            continue;
                        }
                        // Prefer spots well inside: count matching neighbours.
                        let mut score = 0;
                        for dz in 0..5 {
                            for dx in 0..5 {
                                score += (s.biome[(iz + dz - 2) * N as usize + ix + dx - 2] == want as u8) as i32;
                            }
                        }
                        if best.is_none_or(|b| score > b.0) {
                            // Narrow coves and mountain edges can move between
                            // map scales. Confirm against the actual column grid.
                            let ox = (u & !31) - 8;
                            let oz = (v & !31) - 8;
                            let fine = sample(seed, ox as f64 + 0.5, oz as f64 + 0.5, 1.0, 49, expanded);
                            if fine.biome[fine.at((u - ox) as usize, (v - oz) as usize)] == want as u8 {
                                best = Some((score, (u, v)));
                                if score == 25 { return Some((u, v)); }
                            }
                        }
                    }
                }
            }
        }
        if best.is_some_and(|b| b.0 >= 18) {
            break;
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_provinces_occur_and_round_trip_through_the_atlas() {
        let mut g = crate::worldgen::Generator::new(2026);
        for b in Biome::ALL {
            assert_eq!(Biome::from_u8(b as u8), b);
            let (x, z) = g.find_biome(b, 0, 0, 12_288).unwrap_or_else(|| panic!("missing {b:?}"));
            let col = g.surface(x as f64 - 7.5, z as f64 - 7.5, 1.0, 49);
            assert_eq!(Biome::from_u8(col.biome[col.at(8, 8)]), b);
            let name = b.name();
            assert_eq!(Biome::ALL.iter().filter(|v| v.name() == name).count(), 1);
        }
        g.expanded = false;
        assert!(g.find_biome(Biome::GlassDesert, 0, 0, 8192).is_none());
    }

    #[test]
    fn detail_levels_agree() {
        let seed = 42;
        let fine = surface(seed, 1000.5, -3000.5, 1.0, 49);
        // The same points, evaluated as part of a coarser grid.
        let coarse = surface(seed, 1000.5, -3000.5, 4.0, 12);
        let mut worst = 0.0f32;
        for iz in 0..12 {
            for ix in 0..12 {
                worst = worst.max((fine.h[iz * 4 * 49 + ix * 4] - coarse.h[iz * 12 + ix]).abs());
            }
        }
        assert!(worst < 2.0, "height differs by {worst}");
    }

    #[test]
    fn neighbouring_grids_line_up() {
        for seed in 0..40 {
            let a = surface(seed, 0.5, 0.5, 1.0, 49);
            let b = surface(seed, 32.5, 0.5, 1.0, 49);
            for iz in 0..49 {
                for ix in 0..17 {
                    let (i, j) = (iz * 49 + ix + 32, iz * 49 + ix);
                    assert!((a.h[i] - b.h[j]).abs() < 2e-3, "seam at {ix},{iz}");
                    assert_eq!(a.biome[i], b.biome[j]);
                }
            }
        }
    }
}
