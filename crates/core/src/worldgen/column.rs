//! Full-detail column generation: 32×32 blocks, bedrock to sky.

use super::flora::{self, Canvas, Tree};
use super::surface::{Biome, Surface};
use super::{Dimension, Generator, blotch, cliff_at, is_rock, realms, ruins, skin};
use crate::block::{id, reg};
use crate::chunk::*;
use crate::noise::{Grid3, grid3, mix, smooth, unit};
use std::cell::RefCell;
use std::sync::{Arc, LazyLock};

/// Extra surface samples around the column, enough for overhanging trees.
pub const PAD: usize = flora::REACH as usize;
const N: usize = CS + 2 * PAD + 1;
/// Caves below this level are filled with emberflow.
const EMBER_LEVEL: i32 = -178;
/// Water level inside drowned cave regions.
const AQUIFER: i32 = -58;

struct Scratch {
    /// One byte per voxel for the whole column, y slowest.
    raw: Vec<u8>,
    /// Bytes of `raw` that may be non-zero from the previous job.
    dirty: std::ops::Range<usize>,
    tunnel_a: Vec<f32>,
    tunnel_b: Vec<f32>,
    cavern: Vec<f32>,
    rock: Vec<f32>,
    coarse: Vec<f32>,
    /// Lattice cells that were carved, for cave decoration.
    carved: Vec<u32>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch {
        raw: vec![0; HEIGHT * CS2],
        dirty: 0..0,
        tunnel_a: Vec::new(),
        tunnel_b: Vec::new(),
        cavern: Vec::new(),
        rock: Vec::new(),
        coarse: Vec::new(),
        carved: Vec::new(),
    });
}

#[inline(always)]
fn layer(y: i32) -> usize {
    ((y - Y_MIN) as usize) * CS2
}

/// Conservative vertical range of writes at one (x, z), including later
/// stamps. Overwriting a cell with air never shrinks the range.
#[derive(Clone, Copy)]
struct Span {
    bottom: i32,
    top: i32,
}

impl Span {
    #[inline]
    fn include(&mut self, y: i32) {
        self.bottom = self.bottom.min(y);
        self.top = self.top.max(y + 1);
    }
}

impl Scratch {
    /// The caller immediately fills everything below `base` with solid rock.
    fn prepare(&mut self, base: i32) {
        let start = self.dirty.start.max(layer(base));
        if start < self.dirty.end {
            self.raw[start..self.dirty.end].fill(0);
        }
    }
}

/// Writes features into the column, clipping everything outside it.
struct ColumnCanvas<'a> {
    raw: &'a mut [u8],
    glow: &'a mut Vec<u32>,
    x0: i32,
    z0: i32,
    spans: &'a mut [Span; CS2],
}

impl Canvas for ColumnCanvas<'_> {
    #[inline]
    fn put(&mut self, x: i32, y: i32, z: i32, block: u16, soft: bool) {
        let (lx, lz) = (x - self.x0, z - self.z0);
        if (lx | lz) & !31 != 0 || y <= Y_MIN + 4 || y >= Y_MAX - 1 {
            return;
        }
        let line = (lz as usize) << 5 | lx as usize;
        let i = layer(y) + line;
        let old = self.raw[i] as u16;
        if soft && old != id::AIR && !matches!(old, id::SUN_GRASS..=id::SNOW_COVER | id::HEATHER..=id::AGAVE) {
            return;
        }
        self.raw[i] = block as u8;
        self.spans[line].include(y);
        if reg().emit[block as usize] != 0 {
            self.glow.push(pack_local(lx as usize, y, lz as usize));
        }
    }
}

/// Trilinear interpolation of one 4³ lattice cell. Corner bits: x=1, z=2, y=4.
#[inline(always)]
fn tri(c: &[f32; 8]) -> [f32; 64] {
    let mut out = [0.0f32; 64];
    for y in 0..4 {
        let fy = y as f32 * 0.25;
        let a0 = c[0] + (c[4] - c[0]) * fy;
        let a1 = c[1] + (c[5] - c[1]) * fy;
        let a2 = c[2] + (c[6] - c[2]) * fy;
        let a3 = c[3] + (c[7] - c[3]) * fy;
        for z in 0..4 {
            let fz = z as f32 * 0.25;
            let b0 = a0 + (a2 - a0) * fz;
            let b1 = a1 + (a3 - a1) * fz;
            for x in 0..4 {
                out[y * 16 + z * 4 + x] = b0 + (b1 - b0) * (x as f32 * 0.25);
            }
        }
    }
    out
}

const LN: usize = 9;
const PLANE: usize = LN * LN;

#[inline(always)]
fn corners(f: &[f32], i: usize) -> [f32; 8] {
    let a = &f[i..i + PLANE + LN + 2];
    [a[0], a[1], a[LN], a[LN + 1], a[PLANE], a[PLANE + 1], a[PLANE + LN], a[PLANE + LN + 1]]
}

// A mask for eight adjacent cave tiles. First reduce each vertical edge,
// then share its comparisons with the four tiles that touch it. Comparing
// both halves separately is equivalent to taking min/max of all corners.
fn cave_masks(a: &[f32], b: &[f32], cav: &[f32], rock: &[f32], cells: usize) -> Vec<[u8; 64]> {
    const SEAM: f32 = 0.30;
    let mut out = vec![[0u8; 64]; cells];
    for (cy, tiles) in out.iter_mut().enumerate().skip(1) {
        let by = Y_MIN + cy as i32 * 4;
        let depth = ((40.0 - by as f32) / 200.0).clamp(0.0, 1.0);
        let bore = 0.092 * (0.85 + 0.45 * depth);
        let hall = 0.50 - 0.20 * depth;
        fn frame(v: &[f32], cy: usize) -> &[f32; PLANE * 2] {
            v[cy * PLANE..][..PLANE * 2].try_into().unwrap()
        }
        let (a, b, c, r) = (frame(a, cy), frame(b, cy), frame(cav, cy), frame(rock, cy));
        let mut edges = [0u8; PLANE];
        for i in 0..PLANE {
            let j = i + PLANE;
            edges[i] = ((a[i] < bore) | (a[j] < bore)) as u8
                | ((((a[i] > -bore) | (a[j] > -bore)) as u8) << 1)
                | ((((b[i] < bore) | (b[j] < bore)) as u8) << 2)
                | ((((b[i] > -bore) | (b[j] > -bore)) as u8) << 3)
                | ((((c[i] > hall) | (c[j] > hall)) as u8) << 4)
                | ((((r[i] > SEAM) | (r[j] > SEAM)) as u8) << 5)
                | ((((r[i] < -SEAM) | (r[j] < -SEAM)) as u8) << 6)
                | ((((r[i].abs() <= SEAM) | (r[j].abs() <= SEAM)) as u8) << 7);
        }
        for z in 0..8 {
            for x in 0..8 {
                let j = z * LN + x;
                tiles[z * 8 + x] = edges[j] | edges[j + 1] | edges[j + LN] | edges[j + LN + 1];
            }
        }
    }
    out
}

/// Evaluate noise on an 8-block lattice and refine it to the 4-block one.
fn smooth_field(seed: u32, pos: ColPos, wl: [f64; 3], ny: usize, coarse: &mut Vec<f32>, out: &mut Vec<f32>) {
    const M: usize = 5;
    let cny = ny.div_ceil(2) + 1;
    coarse.resize(M * M * cny, 0.0);
    let g = Grid3 { origin: [(pos.x * 32) as f64, Y_MIN as f64, (pos.z * 32) as f64], step: [8.0; 3], n: [M, cny, M] };
    grid3(seed, &g, wl, 2, 0.5, coarse);
    out.resize(PLANE * ny, 0.0);
    for iy in 0..ny {
        let (y0, ty) = (iy / 2, (iy & 1) as f32 * 0.5);
        let (a, b) = (&coarse[y0 * M * M..], &coarse[(y0 + 1) * M * M..]);
        let mut p = [0.0f32; M * M];
        for i in 0..M * M {
            p[i] = a[i] + (b[i] - a[i]) * ty;
        }
        for iz in 0..LN {
            let (z0, tz) = (iz / 2, (iz & 1) as f32 * 0.5);
            let z1 = (z0 + 1).min(M - 1);
            for ix in 0..LN {
                let (x0, tx) = (ix / 2, (ix & 1) as f32 * 0.5);
                let x1 = (x0 + 1).min(M - 1);
                let l = p[z0 * M + x0] + (p[z0 * M + x1] - p[z0 * M + x0]) * tx;
                let h = p[z1 * M + x0] + (p[z1 * M + x1] - p[z1 * M + x0]) * tx;
                out[iy * PLANE + iz * LN + ix] = l + (h - l) * tz;
            }
        }
    }
}

pub fn generate(g: &Generator, pos: ColPos) -> Column {
    generate_surveyed(g, pos).0
}

/// Return whether the height field alone cannot reproduce the natural skyline.
/// Reuse the site survey rather than querying the placement grid a second time.
pub(crate) fn generate_surveyed(g: &Generator, pos: ColPos) -> (Column, bool) {
    SCRATCH.with(|s| match g.dimension {
        Dimension::Surface => generate_in(g, pos, &mut s.borrow_mut()),
        _ => (realm_column(g, pos, &mut s.borrow_mut()), true),
    })
}

fn realm_column(g: &Generator, pos: ColPos, sc: &mut Scratch) -> Column {
    let (x0, z0) = (pos.x * 32, pos.z * 32);
    let volcanic = g.dimension == Dimension::Cinder;
    sc.prepare(if volcanic { realms::STRATA_BASE } else { Y_MIN });
    let raw = &mut sc.raw[..];
    if volcanic {
        raw[..CS2].fill(id::UNDERBONE as u8);
        raw[CS2..layer(realms::STRATA_BASE)].fill(id::DARKFELL as u8);
    }

    let mut glow = Vec::new();
    let mut biome = boxed();
    let low = if volcanic { Y_MIN } else { 0 };
    let mut spans = [Span { bottom: if volcanic { Y_MIN } else { Y_MAX }, top: Y_MIN }; CS2];
    let r = reg();
    for i in 0..CS2 {
        let (x, z) = (i % CS, i / CS);
        let (wx, wz) = (x0 + x as i32, z0 + z as i32);
        let p = realms::sample(g, wx, wz);
        biome[i] = p.biome as u8;
        let mut span = spans[i];
        p.paint(g, wx, wz, 1, |y, b| {
            debug_assert!(y >= low);
            debug_assert!(b <= u8::MAX as u16);
            raw[layer(y) + i] = b as u8;
            span.include(y);
            if r.emit[b as usize] != 0 {
                glow.push(pack_local(x, y, z));
            }
        });
        spans[i] = span;
    }
    if volcanic {
        seams(g, pos, raw, 0, &mut glow);
    }
    let mut c = ColumnCanvas { raw, glow: &mut glow, x0, z0, spans: &mut spans };
    realms::stamp(g, x0, z0, CS as i32, 0, &mut c);
    let top = spans.iter().map(|s| s.top).max().unwrap();
    let bottom = spans.iter().map(|s| s.bottom).min().unwrap().min(top);
    // A cavern or court may have removed a previously glowing voxel.
    glow.retain(|&p| r.emit[raw[p as usize] as usize] != 0);

    // Include overhanging leaves rooted in the next column, even above void.
    let mut shade = (!volcanic && top > Y_MIN).then(boxed::<[i16; 2], CS2>);
    let mut sky = boxed();
    for i in 0..CS2 {
        let solid = |y| r.absorb[raw[layer(y) + i] as usize] != 0;
        let Span { bottom, top: mut y } = spans[i];
        while y > bottom && !solid(y - 1) {
            y -= 1;
        }
        if y <= bottom {
            y = Y_MIN;
        }
        sky[i] = y as i16;
        if let Some(shade) = &mut shade && y > Y_MIN {
            let mut roof = bottom;
            while roof + 1 < y && !solid(roof) {
                roof += 1;
            }
            shade[i] = [Y_MIN as i16, roof as i16];
        }
    }
    sc.dirty = layer(bottom)..layer(top);
    let air = Arc::new(Blocks::Uniform(id::AIR));
    let blocks = std::array::from_fn(|i| {
        if i * CS3 >= sc.dirty.end || (i + 1) * CS3 <= sc.dirty.start {
            air.clone()
        } else {
            Arc::new(Blocks::from_bytes(&raw[i * CS3..(i + 1) * CS3]))
        }
    });
    Column {
        pos, blocks, sky: Arc::from(sky), biome: Arc::from(biome), glow: Arc::new(glow),
        shade: shade.map(Arc::from),
        // Cavern mouths and hanging islands must never mask the horizon.
        wall: if volcanic { -80 } else { Y_MIN as i16 },
    }
}

fn generate_in(g: &Generator, pos: ColPos, sc: &mut Scratch) -> (Column, bool) {
    let (wx0, wz0) = (pos.x * 32, pos.z * 32);
    let mut s = g.surface((wx0 - PAD as i32) as f64 + 0.5, (wz0 - PAD as i32) as f64 + 0.5, 1.0, N);
    let sites = ruins::prepare(g, &mut s);
    let mut glow: Vec<u32> = Vec::new();

    // Ground heights for our own 32×32 footprint.
    let mut ih = [0i16; CS2];
    let (mut lo, mut hi) = (i16::MAX, i16::MIN);
    for z in 0..CS {
        for x in 0..CS {
            let v = s.h[s.at(x + PAD, z + PAD)].floor() as i16;
            ih[z * CS + x] = v;
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    let (lo, hi) = (lo as i32, hi as i32);

    // Solid rock up to the lowest point is two memsets.
    sc.prepare(lo.max(Y_MIN));
    let raw = &mut sc.raw[..];
    raw[..layer(lo.clamp(Y_MIN, -116))].fill(id::DARKFELL as u8);
    if lo > -116 {
        let mut edge = [0i16; CS2];
        for z in 0..CS {
            for x in 0..CS {
                edge[z * CS + x] = (-102.0 + s.grove[s.at(x + PAD, z + PAD)] * 26.0).clamp(-116.0, -88.0) as i16;
            }
        }
        for y in -116..(-88).min(lo) {
            let row = &mut raw[layer(y)..layer(y + 1)];
            for i in 0..CS2 {
                row[i] = if (y as i16) < edge[i] { id::DARKFELL as u8 } else { id::FELLSTONE as u8 };
            }
        }
        if lo > -88 {
            raw[layer(-88)..layer(lo)].fill(id::FELLSTONE as u8);
        }
    }
    for y in lo.max(Y_MIN)..hi {
        let yy = y as i16;
        let row = &mut raw[layer(y)..layer(y + 1)];
        let rock = if y < -102 { id::DARKFELL } else { id::FELLSTONE } as u8;
        for i in 0..CS2 {
            if yy < ih[i] {
                row[i] = rock;
            }
        }
    }

    if s.max_rough > 0.0 {
        overhangs(g, pos, &s, raw, &mut ih, lo, hi);
    }
    // Sculpting can lower the seabed as well as raise a ridge. The
    // water fill must start at the new minimum, or a suspended sheet
    // of water will reflect the sand from both sides.
    let lo = ih.iter().copied().min().unwrap() as i32;
    let hi = ih.iter().copied().max().unwrap() as i32;
    // Overhangs may arch over open air, so discount their reach.
    let wall = lo as i16 - (s.max_rough * 2.0).ceil() as i16;

    let lattice = Fields {
        a: &mut sc.tunnel_a,
        b: &mut sc.tunnel_b,
        cavern: &mut sc.cavern,
        rock: &mut sc.rock,
        coarse: &mut sc.coarse,
        carved: &mut sc.carved,
    };
    carve(g, pos, &s, lattice, raw, &ih, hi, &mut glow);

    // Regional bedrock continues down into ravines and shallow cave walls.
    for z in 0..CS {
        for x in 0..CS {
            let i = z * CS + x;
            let b = Biome::from_u8(s.biome[s.at(x + PAD, z + PAD)]);
            let depth = super::strata_depth(b);
            if depth == 0 {
                continue;
            }
            let t = ih[i] as i32;
            let grove = s.grove[s.at(x + PAD, z + PAD)];
            for y in (t - depth).max(Y_MIN + 6)..t {
                let j = layer(y) + i;
                if is_rock(raw[j] as u16) {
                    raw[j] = super::stratum(g, b, y, grove) as u8;
                }
            }
        }
    }

    seams(g, pos, raw, hi, &mut glow);

    // Soil, sand, snow.
    for z in 0..CS {
        for x in 0..CS {
            let i = z * CS + x;
            let k = s.at(x + PAD, z + PAD);
            let t = ih[i] as i32;
            if t <= Y_MIN + 5 {
                continue;
            }
            let rise = (s.h[k + 1] - s.h[k - 1]).abs().max((s.h[k + N] - s.h[k - N]).abs());
            let h = mix(wx0 + x as i32, 5, wz0 + z as i32, g.seed);
            let b = Biome::from_u8(s.biome[k]);
            let steep = rise > cliff_at(b) || s.rough[k] > 7.0 && rise > 1.6;
            let (cap, fill, depth) = skin(g, b, t as f32, steep, blotch(s.patch[k], h));
            let mut j = layer(t - 1) + i;
            if raw[j] == 0 {
                continue;
            }
            // A sheet of water smothers sward.
            raw[j] = if t < SEA && crate::block::is_sward(cap) { fill as u8 } else { cap as u8 };
            let depth = depth + (h >> 28 & 1) as i32;
            for _ in 0..depth.min(t - 6 - Y_MIN) {
                j -= CS2;
                if raw[j] == 0 {
                    break;
                }
                raw[j] = fill as u8;
            }
        }
    }

    // Sea, lakes and rivers.
    for y in lo.max(Y_MIN)..SEA {
        let yy = y as i16;
        let row = &mut raw[layer(y)..layer(y + 1)];
        for i in 0..CS2 {
            if yy >= ih[i] && row[i] == 0 {
                row[i] = id::WATER as u8;
            }
        }
    }
    if lo < SEA {
        for z in 0..CS {
            for x in 0..CS {
                let i = z * CS + x;
                if (ih[i] as i32) < SEA && s.heat[s.at(x + PAD, z + PAD)] < -0.215 {
                    raw[layer(SEA - 1) + i] = id::ICE as u8;
                }
            }
        }
    }

    // Uneven floor of the world.
    for y in 0..5 {
        for i in 0..CS2 {
            if y == 0 || mix(wx0 + (i & 31) as i32, y, wz0 + (i >> 5) as i32, g.seed) & 7 > y as u32 * 2 {
                raw[layer(Y_MIN + y) + i] = id::UNDERBONE as u8;
            }
        }
    }

    // Isles, trees, structures and ground cover.
    let mut spans = [Span { bottom: Y_MIN, top: hi.max(SEA) }; CS2];
    let mut c = ColumnCanvas { raw, glow: &mut glow, x0: wx0, z0: wz0, spans: &mut spans };
    if s.has_isles {
        isles(g, &s, &mut c);
    }
    flora::origins(g.seed, &s, |x, z, i, t, h| {
        if s.has_isles && s.isle_top[i] > s.isle_bottom[i] && h & 1 == 0 {
            let t = if h & 2 == 0 { Tree::Lantern } else { Tree::Dusk };
            flora::grow(&mut c, t, x, s.isle_top[i].floor() as i32, z, h);
        } else if !ruins::clearing(&sites, x, z) {
            flora::grow(&mut c, t, x, s.h[i].floor() as i32, z, h);
        }
    });
    for site in &sites {
        ruins::build(site, &mut c);
    }
    ground_cover(g, &s, &ih, &mut c, &sites);
    let top = spans.iter().map(|s| s.top).max().unwrap();

    // Highest light-blocking cell per (x, z).
    let mut sky: Box<[i16; CS2]> = boxed();
    let absorb = &reg().absorb;
    for i in 0..CS2 {
        let mut y = spans[i].top.min(Y_MAX - 1);
        while y >= Y_MIN && absorb[raw[layer(y) + i] as usize] == 0 {
            y -= 1;
        }
        sky[i] = (y + 1) as i16;
    }

    let shade = s.has_isles.then(|| {
        let mut out: Box<[[i16; 2]; CS2]> = boxed();
        for z in 0..CS {
            for x in 0..CS {
                let (i, k) = (z * CS + x, s.at(x + PAD, z + PAD));
                let roof = s.isle_bottom[k].floor() as i32;
                out[i] = [0, 0];
                if s.isle_top[k] > s.isle_bottom[k] && sky[i] as i32 > roof {
                    let mut y = roof - 1;
                    while y > Y_MIN && absorb[raw[layer(y) + i] as usize] == 0 {
                        y -= 1;
                    }
                    out[i] = [(y + 1) as i16, roof as i16];
                }
            }
        }
        Arc::from(out)
    });

    let mut biome: Box<[u8; CS2]> = boxed();
    for z in 0..CS {
        for x in 0..CS {
            biome[z * CS + x] = s.biome[s.at(x + PAD, z + PAD)];
        }
    }

    let used = ((top - Y_MIN) as usize + 1).min(HEIGHT);
    sc.dirty = 0..used * CS2;
    let air = Arc::new(Blocks::Uniform(id::AIR));
    let blocks = std::array::from_fn(|i| {
        if i * CS >= used { air.clone() } else { Arc::new(Blocks::from_bytes(&raw[i * CS3..(i + 1) * CS3])) }
    });
    let col = Column { pos, blocks, sky: Arc::from(sky), biome: Arc::from(biome), wall, glow: Arc::new(glow), shade };
    (col, !sites.is_empty())
}

/// Borrow bundle for the cave lattices.
struct Fields<'a> {
    a: &'a mut Vec<f32>,
    b: &'a mut Vec<f32>,
    cavern: &'a mut Vec<f32>,
    rock: &'a mut Vec<f32>,
    coarse: &'a mut Vec<f32>,
    carved: &'a mut Vec<u32>,
}
/// Push the surface in and out with 3D noise so cliffs lean and arch.
fn overhangs(g: &Generator, pos: ColPos, s: &Surface, raw: &mut [u8], ih: &mut [i16; CS2], lo: i32, hi: i32) {
    let r = s.max_rough.ceil() as i32;
    let y0 = ((lo - r - Y_MIN).max(8) / 4) * 4 + Y_MIN;
    let y1 = (hi + r + 4).min(Y_MAX - 8);
    let cells = ((y1 - y0) as usize).div_ceil(4);
    let ny = cells + 1;
    let mut f = vec![0.0f32; PLANE * ny];
    let gr = Grid3 { origin: [(pos.x * 32) as f64, y0 as f64, (pos.z * 32) as f64], step: [4.0; 3], n: [LN, ny, LN] };
    grid3(g.seed ^ 0x0C1F, &gr, [44.0, 30.0, 44.0], 2, 0.5, &mut f);
    for cz in 0..8 {
        for cx in 0..8 {
            // Skip tiles that are smooth, and heights noise cannot reach.
            let (mut tlo, mut thi, mut tr) = (f32::MAX, f32::MIN, 0.0f32);
            for z in 0..4 {
                for x in 0..4 {
                    let k = s.at(cx * 4 + x + PAD, cz * 4 + z + PAD);
                    tlo = tlo.min(s.h[k] - s.rough[k]);
                    thi = thi.max(s.h[k] + s.rough[k]);
                    tr = tr.max(s.rough[k]);
                }
            }
            if tr == 0.0 {
                continue;
            }
            for cy in 0..cells {
                let by = y0 + cy as i32 * 4;
                if ((by + 4) as f32) < tlo || by as f32 > thi {
                    continue;
                }
                let v = tri(&corners(&f, cy * PLANE + cz * LN + cx));
                for y in 0..4 {
                    let base = layer(by + y as i32);
                    for z in 0..4 {
                        for x in 0..4 {
                            let (lx, lz) = (cx * 4 + x, cz * 4 + z);
                            let k = s.at(lx + PAD, lz + PAD);
                            if s.rough[k] == 0.0 {
                                continue;
                            }
                            let d = s.h[k] - (by + y as i32) as f32 - 0.5 + v[y * 16 + z * 4 + x] * 1.7 * s.rough[k];
                            raw[base + lz * CS + lx] = if d > 0.0 { id::FELLSTONE as u8 } else { 0 };
                        }
                    }
                }
            }
        }
    }
    for z in 0..CS {
        for x in 0..CS {
            if s.rough[s.at(x + PAD, z + PAD)] == 0.0 {
                continue;
            }
            let i = z * CS + x;
            let mut y = (hi + r + 3).min(Y_MAX - 8);
            while y > Y_MIN + 8 && raw[layer(y) + i] == 0 {
                y -= 1;
            }
            ih[i] = (y + 1) as i16;
        }
    }
}

/// Tunnels, caverns, drowned galleries and the ember sea, plus rock intrusions.
#[allow(clippy::too_many_arguments)]
fn carve(g: &Generator, pos: ColPos, s: &Surface, f: Fields, raw: &mut [u8], ih: &[i16; CS2], hi: i32, glow: &mut Vec<u32>) {
    let cells = ((hi - Y_MIN) as usize).div_ceil(4).min(HEIGHT / 4 - 1);
    let ny = cells + 1;
    let gr = Grid3 { origin: [(pos.x * 32) as f64, Y_MIN as f64, (pos.z * 32) as f64], step: [4.0; 3], n: [LN, ny, LN] };
    f.a.resize(PLANE * ny, 0.0);
    f.b.resize(PLANE * ny, 0.0);
    grid3(g.seed ^ 0xCA7E_0001, &gr, [78.0, 47.0, 78.0], 1, 0.5, f.a);
    grid3(g.seed ^ 0xCA7E_0002, &gr, [78.0, 47.0, 78.0], 1, 0.5, f.b);
    smooth_field(g.seed ^ 0xCA7E_0003, pos, [128.0, 58.0, 128.0], ny, f.coarse, f.cavern);
    smooth_field(g.seed ^ 0xCA7E_0004, pos, [150.0, 84.0, 150.0], ny, f.coarse, f.rock);
    f.carved.clear();

    const BORE: f32 = 0.092;
    const SEAM: f32 = 0.30;
    let masks = cave_masks(f.a, f.b, f.cavern, f.rock, cells);
    let mut tiles = [(0usize, i32::MAX, f32::MAX); 64];
    for (i, dst) in tiles.iter_mut().enumerate() {
        let (cx, cz) = (i % 8, i / 8);
        let mut tile_hi = i32::MIN;
        let mut tile_lo = i32::MAX;
        let mut wettest = f32::MAX;
        for z in 0..4 {
            for x in 0..4 {
                let h = ih[(cz * 4 + z) * CS + cx * 4 + x] as i32;
                tile_hi = tile_hi.max(h);
                tile_lo = tile_lo.min(h);
                wettest = wettest.min(s.mouth[s.at(cx * 4 + x + PAD, cz * 4 + z + PAD)]);
            }
        }
        *dst = (((tile_hi - Y_MIN) as usize).div_ceil(4).min(cells), tile_lo, wettest);
    }
    const WORDS: usize = (HEIGHT / 4).div_ceil(64);
    let mut hits = [[0u64; WORDS]; 64];
    // Walk the voxel buffer in height bands instead of repeatedly striding
    // through the whole column. Emission only occurs at one fixed height.
    for cy in 1..cells {
        let by = Y_MIN + cy as i32 * 4;
        let depth01 = ((40.0 - by as f32) / 200.0).clamp(0.0, 1.0);
        let hall = 0.50 - 0.20 * depth01;
        let bore = BORE * (0.85 + 0.45 * depth01);
        for cz in 0..8 {
            for cx in 0..8 {
                let slot = cz * 8 + cx;
                let (top, tile_lo, wettest) = tiles[slot];
                let flags = masks[cy][slot];
                let rock = flags >> 5;
                let tunnel = flags & 15 == 15;
                let cavern = flags & 16 != 0;
                if cy >= top || rock & 3 == 0 && !tunnel && !cavern {
                    continue;
                }
                let li = cy * PLANE + cz * LN + cx;

                // Basalt, chalk and marble bodies inside the fellstone.
                if rock & 3 != 0 {
                    let kind = |v: f32| -> u8 {
                        if v > SEAM {
                            id::BASALT as u8
                        } else if v < -SEAM {
                            if by > -60 { id::CHALK as u8 } else { id::MARBLE as u8 }
                        } else {
                            0
                        }
                    };
                    let whole = match rock {
                        1 => id::BASALT as u8,
                        2 => if by > -60 { id::CHALK as u8 } else { id::MARBLE as u8 },
                        _ => 0,
                    };
                    let v = if whole == 0 { tri(&corners(f.rock, li)) } else { [0.0; 64] };
                    for y in 0..4 {
                        let base = layer(by + y as i32) + cz * 4 * CS + cx * 4;
                        for z in 0..4 {
                            let row = &mut raw[base + z * CS..base + z * CS + 4];
                            for x in 0..4 {
                                let k = if whole != 0 { whole } else { kind(v[y * 16 + z * 4 + x]) };
                                if k != 0 && row[x] != 0 {
                                    row[x] = k;
                                }
                            }
                        }
                    }
                }

                // Caves. Most cells are rejected from their corners alone.
                if !tunnel && !cavern {
                    continue;
                }
                // Interpolation stays within the corner bounds. An excluded
                // field cannot contribute even when the other one is open.
                let av = if tunnel { tri(&corners(f.a, li)) } else { [0.0; 64] };
                let bv = if tunnel { tri(&corners(f.b, li)) } else { [0.0; 64] };
                let cv = if cavern { tri(&corners(f.cavern, li)) } else { [0.0; 64] };
                // Even the thinnest underwater roof in this cell has full
                // openness once it has 13 + 9 blocks of cover.
                let deep = tile_lo - (by + 3) >= 22;
                let mut hit = false;
                for y in 0..4 {
                    let wy = by + y as i32;
                    let base = layer(wy);
                    for z in 0..4 {
                        for x in 0..4 {
                            let j = y * 16 + z * 4 + x;
                            let (lx, lz) = (cx * 4 + x, cz * 4 + z);
                            let distance = av[j] * av[j] + bv[j] * bv[j];
                            if deep {
                                if !(tunnel && distance < bore * bore || cv[j] > hall) {
                                    continue;
                                }
                            } else {
                                let h = ih[lz * CS + lx] as i32;
                                if wy >= h {
                                    continue;
                                }
                                let m = s.mouth[s.at(lx + PAD, lz + PAD)];
                                // Keep a roof on caves except at chosen mouths, and never under water.
                                let cover = if h < 5 { (h - wy) as f32 - 9.0 } else { (h - wy) as f32 + (m - 0.10).max(0.0) * 90.0 };
                                let open = smooth(4.0, 13.0, cover);
                                let r = bore * open;
                                if !(tunnel && distance < r * r || cv[j] > hall + (1.0 - open) * 0.6) {
                                    continue;
                                }
                            }
                            let i = base + lz * CS + lx;
                            // Drowned regions are walled off by a thin uncarved shell.
                            let wet = if wy <= AQUIFER && wettest < -0.18 {
                                let m = s.mouth[s.at(lx + PAD, lz + PAD)];
                                if (m + 0.20).abs() < 0.012 {
                                    continue;
                                }
                                m < -0.20
                            } else {
                                false
                            };
                            raw[i] = if wy <= EMBER_LEVEL {
                                if wy == EMBER_LEVEL {
                                    glow.push(pack_local(lx, wy, lz));
                                }
                                id::EMBERFLOW as u8
                            } else if wet {
                                id::WATER as u8
                            } else {
                                0
                            };
                            hit = true;
                        }
                    }
                }
                if hit {
                    hits[slot][cy / 64] |= 1u64 << (cy % 64);
                }
            }
        }
    }
    // Decoration may read its neighbour. Restore the original tile-major,
    // height-minor visit order without reordering or sorting voxels.
    for (slot, words) in hits.into_iter().enumerate() {
        for (i, mut bits) in words.into_iter().enumerate() {
            while bits != 0 {
                let cy = i * 64 + bits.trailing_zeros() as usize;
                f.carved.push((cy << 6 | slot) as u32);
                bits &= bits - 1;
            }
        }
    }
    decorate_caves(g, pos, s, f.carved, raw, ih, glow);
}

/// Moss, fungi, vines and crystals on cave floors and ceilings.
fn decorate_caves(g: &Generator, pos: ColPos, s: &Surface, carved: &[u32], raw: &mut [u8], ih: &[i16; CS2], glow: &mut Vec<u32>) {
    // Cave life's depth offset is the same at this height in every world.
    static DEPTH: LazyLock<[f32; HEIGHT]> =
        LazyLock::new(|| std::array::from_fn(|i| ((Y_MIN + i as i32) as f32 * 0.021).sin() * 0.16));
    let depth = &*DEPTH;
    let (wx0, wz0) = (pos.x * 32, pos.z * 32);
    for &c in carved {
        let (cy, cz, cx) = ((c >> 6) as i32, (c >> 3 & 7) as usize, (c & 7) as usize);
        let by = Y_MIN + cy * 4;
        if by >= -30 || by + 3 < EMBER_LEVEL {
            continue;
        }
        for z in 0..4 {
            for x in 0..4 {
                let (lx, lz) = (cx * 4 + x, cz * 4 + z);
                let k = s.at(lx + PAD, lz + PAD);
                let i = lz * CS + lx;
                for y in 0..4 {
                    let wy = by + y;
                    if wy >= ih[i] as i32 || wy < EMBER_LEVEL {
                        continue;
                    }
                    let j = layer(wy) + i;
                    if raw[j] != 0 {
                        continue;
                    }
                    let below = raw[j - CS2] as u16;
                    let above = raw[j + CS2] as u16;
                    if !is_rock(below) && !is_rock(above) {
                        continue;
                    }
                    let h = mix(wx0 + lx as i32, wy, wz0 + lz as i32, g.seed ^ 0xF00D);
                    // `grove` doubles as the cave-life map, offset by depth.
                    let life = s.grove[k] + depth[(wy - Y_MIN) as usize];
                    let mut set = |j: usize, b: u16, y: i32| {
                        raw[j] = b as u8;
                        if reg().emit[b as usize] != 0 {
                            glow.push(pack_local(lx, y, lz));
                        }
                    };
                    if wy < -30 && life > 0.14 {
                        if is_rock(below) {
                            if h & 7 != 0 {
                                set(j - CS2, id::GLOWMOSS, wy - 1);
                            }
                            match h >> 8 & 63 {
                                0..=3 => set(j, id::GLOWCAP, wy),
                                4..=15 => set(j, id::CAVE_FERN, wy),
                                _ => {}
                            }
                        } else if is_rock(above) && h & 15 == 0 {
                            set(j, id::HANGING_VINE, wy);
                        }
                    } else if wy < -70 && life < -0.20 {
                        if is_rock(below) && h & 31 == 0 {
                            set(j, id::CRYSTAL_SPRIG, wy);
                        } else if (is_rock(below) || is_rock(above)) && h >> 5 & 31 == 0 {
                            let b = if h & 0x1000 == 0 { id::CRYSTAL_CYAN } else { id::CRYSTAL_ROSE };
                            if is_rock(below) { set(j - CS2, b, wy - 1) } else { set(j + CS2, b, wy + 1) }
                        }
                    } else if wy < -150 && is_rock(below) && h & 7 == 0 {
                        set(j - CS2, id::CINDERROCK, wy - 1);
                    }
                }
            }
        }
    }
}

/// Ore veins as short random walks that start and stay inside the column.
fn seams(g: &Generator, pos: ColPos, raw: &mut [u8], hi: i32, glow: &mut Vec<u32>) {
    // (block, lowest, highest, veins per column, steps)
    const TABLE: &[(u16, i32, i32, u32, u32)] = &[
        (id::COAL_SEAM, -70, 150, 24, 20),
        (id::COPPER_SEAM, -100, 70, 17, 15),
        (id::IRON_SEAM, -172, 28, 16, 11),
        (id::SUNMETAL_SEAM, -182, -70, 5, 8),
        (id::FELLSPAR_SEAM, -186, -96, 5, 7),
        (id::STARSTEEL_SEAM, -188, -148, 2, 4),
        (id::SCREE, -160, 60, 5, 40),
        (id::CLAY, -40, 20, 3, 30),
    ];
    for (t, &(b, lo, top, count, steps)) in TABLE.iter().enumerate() {
        for n in 0..count {
            let mut h = mix(pos.x, (t as i32) << 8 | n as i32, pos.z, g.seed ^ 0x0EE5);
            let mut x = 2 + (h & 0xFF) as i32 % 28;
            let mut z = 2 + (h >> 8 & 0xFF) as i32 % 28;
            let mut y = lo + (h >> 16) as i32 % (top - lo);
            if y >= hi {
                continue;
            }
            for _ in 0..steps {
                h = h.wrapping_mul(0x5851_F42D).wrapping_add(0x1405_7B7F);
                let r = h >> 24;
                match r % 6 {
                    0 => x += 1,
                    1 => x -= 1,
                    2 => z += 1,
                    3 => z -= 1,
                    4 => y += 1,
                    _ => y -= 1,
                }
                x = x.clamp(0, 31);
                z = z.clamp(0, 31);
                y = y.clamp(Y_MIN + 6, Y_MAX - 2);
                // Thicken the walk so veins read as blobs, not threads.
                for (dx, dy) in [(0, 0), ((r >> 3 & 1) as i32, 0), (0, (r >> 4 & 1) as i32)] {
                    let xx = (x + dx).min(31);
                    let i = layer(y + dy) + ((z as usize) << 5 | xx as usize);
                    if matches!(raw[i] as u16, id::FELLSTONE | id::DARKFELL | id::BASALT) {
                        raw[i] = b as u8;
                        if b == id::FELLSPAR_SEAM {
                            glow.push(pack_local(xx as usize, y + dy, z as usize));
                        }
                    }
                }
            }
        }
    }
}

/// Floating land: turf on top, tapering rock and crystal below.
fn isles(g: &Generator, s: &Surface, c: &mut ColumnCanvas) {
    for z in 0..CS {
        for x in 0..CS {
            let k = s.at(x + PAD, z + PAD);
            let (t, b) = (s.isle_top[k].floor() as i32, s.isle_bottom[k].floor() as i32);
            if t <= b {
                continue;
            }
            let (wx, wz) = (c.x0 + x as i32, c.z0 + z as i32);
            for y in b..t {
                let d = t - 1 - y;
                let block = if d == 0 {
                    id::TEAL_SWARD
                } else if d < 4 {
                    id::LOAM
                } else if y < b + 2 && mix(wx, y, wz, g.seed) & 127 == 0 {
                    id::CRYSTAL_CYAN
                } else if (y >> 2) & 3 == 0 {
                    id::CHALK
                } else {
                    id::FELLSTONE
                };
                c.put(wx, y, wz, block, false);
            }
            let h = mix(wx, 91, wz, g.seed);
            if unit(h) < 0.3 {
                c.put(wx, t, wz, if h & 0xF0 == 0 { id::SKYFLAX } else { id::TEAL_GRASS }, true);
            }
        }
    }
}

fn ground_cover(g: &Generator, s: &Surface, ih: &[i16; CS2], c: &mut ColumnCanvas, sites: &[ruins::Site]) {
    for z in 0..CS {
        for x in 0..CS {
            let i = z * CS + x;
            let k = s.at(x + PAD, z + PAD);
            let t = ih[i] as i32;
            if !(Y_MIN + 8..Y_MAX - 8).contains(&t) {
                continue;
            }
            let (wx, wz) = (c.x0 + x as i32, c.z0 + z as i32);
            let floor = c.raw[layer(t - 1) + i] as u16;
            let cell = c.raw[layer(t) + i] as u16;
            let h = mix(wx, 77, wz, g.seed);
            let b = Biome::from_u8(s.biome[k]);
            if cell == id::WATER {
                // Water in a bath, cistern or wreck is intentional. Kelp
                // would otherwise overwrite the decking or a submerged prize.
                if ruins::clearing(sites, wx, wz) { continue; }
                let depth = SEA - t;
                if b == Biome::KelpForest && depth >= 4 {
                    // Tall stands alternate with winding open lanes. Leave a
                    // clear surface for swimmers and the ice above the tips.
                    let density = (0.18 + s.patch[k] * 0.42 + s.grove[k] * 0.18).clamp(0.02, 0.46);
                    if unit(h) < density {
                        let top = (depth - 2).min(3 + (h >> 8 & 15) as i32);
                        for y in 0..top {
                            c.put(wx, t + y, wz, id::SEA_RIBBON, false);
                        }
                    } else if h & 63 == 0 {
                        c.put(wx, t, wz, id::FAN_CORAL, false);
                    }
                } else if b == Biome::PrismReef && depth >= 3 {
                    // Coral gardens grow around coloured mineral chimneys.
                    let patch = blotch(s.patch[k], h);
                    if patch < 85 && h >> 8 & 7 < 3 {
                        let column = (depth - 2).min(1 + (h >> 16 & 3) as i32);
                        let rock = if s.grove[k] > 0.0 { id::ROSESTONE } else { id::VERDIGRIS };
                        for y in 0..column {
                            c.put(wx, t + y, wz, rock, false);
                        }
                        let tip = match h >> 21 & 15 {
                            0 => id::CRYSTAL_ROSE,
                            1 => id::CRYSTAL_CYAN,
                            _ => id::FAN_CORAL,
                        };
                        c.put(wx, t + column, wz, tip, false);
                    } else if h & 15 < 5 {
                        c.put(wx, t, wz, id::FAN_CORAL, false);
                    } else if h & 15 == 6 {
                        c.put(wx, t, wz, id::SEA_RIBBON, false);
                    }
                } else if b == Biome::Shoals && depth >= 3 {
                    if h & 15 < 3 {
                        c.put(wx, t, wz, id::FAN_CORAL, false);
                    } else if h & 15 < 6 {
                        // Ribbons grow as tall as the water allows.
                        for y in 0..(depth - 2).min(1 + (h >> 8 & 7) as i32) {
                            c.put(wx, t + y, wz, id::SEA_RIBBON, false);
                        }
                    }
                } else if b == Biome::Shelf && depth >= 4 && h & 31 == 0 {
                    for y in 0..(depth - 2).min(2 + (h >> 8 & 7) as i32) {
                        c.put(wx, t + y, wz, id::SEA_RIBBON, false);
                    }
                } else if matches!(b, Biome::River | Biome::Mirefen | Biome::WillowMarsh) && depth <= 3 && h & 31 < 3 && s.heat[k] > -0.15 {
                    c.put(wx, SEA, wz, id::MIREPAD, true);
                }
                continue;
            }
            if cell != id::AIR {
                continue;
            }
            let soil = crate::block::is_sward(floor)
                || matches!(floor, id::OCHRE_SAND | id::SAND | id::SALT | id::MUD)
                || matches!((b, floor),
                    (Biome::MoonGrove, id::GLOWMOSS)
                    | (Biome::GlacierBasin, id::SNOW | id::DEEP_ICE)
                    | (Biome::RedCanyon, id::CLAY | id::JASPER | id::ROSESTONE)
                    | (Biome::AshBarrens | Biome::GlassDesert, id::PUMICE | id::SHALE | id::VERDIGRIS));
            if !soil {
                continue;
            }
            let patch = mix(wx.div_euclid(7), 13, wz.div_euclid(7), g.seed);
            let p = flora::cover(b, s.grove[k], patch, h);
            if p != id::AIR {
                c.put(wx, t, wz, p, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic_and_order_independent() {
        let g = Generator::new(1234);
        let a = generate(&g, ColPos::new(3, -7));
        // Dirty the scratch buffer with an unrelated column in between.
        let _ = generate(&g, ColPos::new(100, 40));
        let b = generate(&g, ColPos::new(3, -7));
        for s in 0..SY {
            for i in 0..CS3 {
                assert_eq!(a.blocks[s].get(i), b.blocks[s].get(i));
            }
        }
        assert_eq!(a.sky[..], b.sky[..]);
    }

    #[test]
    fn shoals_are_filled_down_to_the_sculpted_seabed() {
        let mut g = Generator::new(2026);
        // Keep the original regression point. The expanded coast grows
        // a raised mineral reef here instead of the flat sandy bed.
        g.expanded = false;
        let c = generate(&g, ColPos::of_block(-320, -896));
        assert_eq!(c.get(0, -11, 0), id::SAND);
        for y in -10..SEA {
            assert_eq!(crate::mesh::fluid_in(c.get(0, y, 0)), Some(id::WATER), "air below water at {y}");
        }
    }

    #[test]
    fn expanded_seabeds_have_no_trapped_air_under_the_surface() {
        let g = Generator::new(2026);
        for biome in [Biome::Shoals, Biome::KelpForest, Biome::PrismReef] {
            let (x, z) = g.find_biome(biome, 0, 0, 8192).unwrap();
            let c = generate(&g, ColPos::of_block(x, z));
            let mut wet = 0;
            for k in 0..CS2 {
                let (u, v) = (k % CS, k / CS);
                if c.biome[k] != biome as u8 { continue; }
                for y in (Y_MIN..SEA).rev() {
                    let b = c.get(u, y, v);
                    if reg().solid(b) { break; }
                    assert_eq!(crate::mesh::fluid_in(b), Some(id::WATER), "{biome:?} at {u},{y},{v}");
                    wet += 1;
                }
            }
            assert!(wet > CS2);
        }
    }

    #[test]
    fn world_has_a_floor_and_open_sky() {
        let g = Generator::new(99);
        for p in 0..6 {
            let c = generate(&g, ColPos::new(p * 37, p * -21));
            for z in 0..CS {
                for x in 0..CS {
                    assert_eq!(c.get(x, Y_MIN, z), id::UNDERBONE);
                    assert_eq!(c.get(x, Y_MAX - 1, z), id::AIR);
                    assert_eq!(c.sky[z * CS + x], c.scan_sky(x, z));
                }
            }
        }
    }
}
