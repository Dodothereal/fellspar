//! Section meshing.
//!
//! Visible faces are found 32 at a time with bitmasks, then merged greedily
//! when texture, corner shading and smooth light all match. Every quad packs
//! into 16 bytes; the vertex shader unpacks it.

use crate::block::*;
use crate::chunk::*;
use crate::noise::mix;
use crate::worldgen::far::{FW, FarColumn};
use bytemuck::{Pod, Zeroable};
use std::cell::RefCell;

/// One rectangle.
///
/// * `a`: x, y, z in eighths of a block plus [`BIAS`] (9 bits each), face (3), low shading bits (2)
/// * `b`: width-1 and height-1 in eighths (8 bits each), texture (10), high shading bits (6)
/// * `light`: smooth light at four corners, 16 bits each (sun, r, g, b nibbles)
///
/// Faces 0..=5 are +X -X +Y -Y +Z -Z; 6 and 7 are upright diagonals.
/// Shading holds four 2-bit corner occlusion values, or corner drops for fluids.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Eq, Debug)]
pub struct Quad {
    pub a: u32,
    pub b: u32,
    pub light: [u32; 2],
}

/// Added to coordinates so geometry may poke outside its section.
pub const BIAS: i32 = 64;

impl Quad {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(x: i32, y: i32, z: i32, w: i32, h: i32, face: u32, tex: u32, shade: u32, light: [u16; 4]) -> Quad {
        debug_assert!((1..=256).contains(&w) && (1..=256).contains(&h));
        Quad {
            a: (x + BIAS) as u32 | ((y + BIAS) as u32) << 9 | ((z + BIAS) as u32) << 18 | face << 27 | (shade & 3) << 30,
            b: (w - 1) as u32 | ((h - 1) as u32) << 8 | tex << 16 | (shade >> 2) << 26,
            light: [light[0] as u32 | (light[1] as u32) << 16, light[2] as u32 | (light[3] as u32) << 16],
        }
    }
    pub fn face(&self) -> u32 {
        self.a >> 27 & 7
    }
    pub fn size(&self) -> (u32, u32) {
        ((self.b & 255) + 1, (self.b >> 8 & 255) + 1)
    }
    pub fn origin(&self) -> [i32; 3] {
        [(self.a & 511) as i32 - BIAS, (self.a >> 9 & 511) as i32 - BIAS, (self.a >> 18 & 511) as i32 - BIAS]
    }
    pub fn tex(&self) -> u32 {
        self.b >> 16 & 1023
    }
}

/// Opaque faces by direction (0..6), then leaves and other alpha-tested
/// surfaces, then grasses and sprays that only matter up close, then blended.
pub const GROUPS: usize = 9;
pub const G_CUTOUT: usize = 6;
pub const G_FOLIAGE: usize = 7;
pub const G_BLEND: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct SectionMesh {
    pub quads: Vec<Quad>,
    /// `quads[start[g]..start[g + 1]]` belongs to group `g`.
    pub start: [u32; GROUPS + 1],
    /// Some face sees the sky, so the section can cast a sun shadow.
    pub sunlit: bool,
    /// Conservative connections through open space. Distant sections
    /// bypass cave culling and leave all links open.
    pub links: Links,
    /// Unoccupied distance from the bottom and top of a distant section,
    /// in eighth-voxel coordinates. Full-detail sections leave this zero.
    pub empty_y: [i16; 2],
    /// Tight 3D bounding box of all quads in eighth-voxel local coordinates.
    pub bounds_min: [i16; 3],
    pub bounds_max: [i16; 3],
}

/// Measure tight 3D local bounds (in eighth-voxel coordinates) across all quads.
pub fn measure_bounds(quads: &[Quad]) -> ([i16; 3], [i16; 3]) {
    if quads.is_empty() {
        return ([0; 3], [0; 3]);
    }
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for q in quads {
        let o = q.origin();
        let (w, h) = q.size();
        let (w, h) = (w as i32, h as i32);
        let (x1, y1, z1) = match q.face() {
            0 | 1 => (o[0], o[1] + h, o[2] + w),
            2 | 3 => (o[0] + w, o[1], o[2] + h),
            4 | 5 => (o[0] + w, o[1] + h, o[2]),
            _ => (o[0] + w, o[1] + h, o[2] + w),
        };
        lo[0] = lo[0].min(o[0]);
        lo[1] = lo[1].min(o[1]);
        lo[2] = lo[2].min(o[2]);
        hi[0] = hi[0].max(x1);
        hi[1] = hi[1].max(y1);
        hi[2] = hi[2].max(z1);
    }
    ([lo[0] as i16, lo[1] as i16, lo[2] as i16], [hi[0] as i16, hi[1] as i16, hi[2] as i16])
}

/// Bit `a * 6 + b` is set when light could pass from face `a` to face `b`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Links(pub u64);

impl Links {
    pub const ALL: Links = Links((1 << 36) - 1);
    #[inline(always)]
    pub fn joined(self, a: usize, b: usize) -> bool {
        self.0 >> (a * 6 + b) & 1 != 0
    }
    fn join(&mut self, faces: u8) {
        for a in 0..6 {
            if faces >> a & 1 != 0 {
                self.0 |= (faces as u64) << (a * 6);
            }
        }
    }
}

const P: usize = CS + 2;
const P2: usize = P * P;
pub const P3: usize = P * P * P;

#[inline(always)]
const fn pi(x: usize, y: usize, z: usize) -> usize {
    y * P2 + z * P + x
}

/// A section plus one voxel of its neighbours on every side.
pub struct Volume {
    pub blocks: Vec<u16>,
    pub light: Vec<u16>,
    /// World position of the section's corner, for hashing.
    pub origin: [i32; 3],
    /// Distant sections draw leaves solid and skip small details.
    pub far: bool,
    /// Keep skylight flat for large merges. Distant land still gets contact
    /// shading on the final rectangles.
    pub plain: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Volume { blocks: vec![0; P3], light: vec![0; P3], origin: [0; 3], far: false, plain: false }
    }
}

/// Blocks and light of a 3×3 patch of columns, centre at index 4.
pub struct Patch<'a> {
    pub blocks: [&'a [std::sync::Arc<Blocks>; SY]; 9],
    pub light: [&'a [std::sync::Arc<Light>; SY]; 9],
}

impl Volume {
    /// Copy section `s` of the centre column and its border. Returns `false`
    /// when a quick look proves that the section has nothing to draw.
    pub fn gather(&mut self, p: &Patch, pos: ColPos, s: usize) -> bool {
        let r = reg();
        let centre = &*p.blocks[4][s];
        if let Some(u) = centre.uniform() {
            if u == id::AIR {
                return false;
            }
            // Solid rock surrounded by solid rock.
            let solid = |b: &Blocks| b.uniform().is_some_and(|v| r.opaque(v));
            let up = s + 1 < SY && solid(&p.blocks[4][s + 1]);
            let down = s == 0 || solid(&p.blocks[4][s - 1]);
            if r.opaque(u) && up && down && [1, 3, 5, 7].iter().all(|&i| solid(&p.blocks[i][s])) {
                return false;
            }
        }
        self.origin = [pos.x * 32, Y_MIN + (s * CS) as i32, pos.z * 32];
        self.far = false;
        self.plain = false;
        for y in 0..P {
            let wy = s as i32 * 32 + y as i32 - 1;
            let base = y * P2;
            if wy < 0 || wy >= HEIGHT as i32 {
                let (b, l) = if wy < 0 { (id::UNDERBONE, 0) } else { (id::AIR, 15) };
                self.blocks[base..base + P2].fill(b);
                self.light[base..base + P2].fill(l);
                continue;
            }
            let (sy, ly) = (wy as usize >> 5, wy as usize & 31);
            for z in 0..P {
                let (cz, lz) = match z {
                    0 => (0, 31),
                    33 => (2, 0),
                    _ => (1, z - 1),
                };
                let row = base + z * P;
                let start = vi(0, ly, lz);
                let c = cz * 3;
                self.blocks[row] = p.blocks[c][sy].get(start + 31);
                p.blocks[c + 1][sy].copy_row(start, &mut self.blocks[row + 1..row + 33]);
                self.blocks[row + 33] = p.blocks[c + 2][sy].get(start);
                self.light[row] = p.light[c][sy].get(start + 31);
                let dst = &mut self.light[row + 1..row + 33];
                match &*p.light[c + 1][sy] {
                    Light::Sun(b) => {
                        // A whole row starts on a byte boundary. Unpack both
                        // skylight samples from each byte together.
                        let from = start / 2;
                        for (pair, &l) in dst.as_chunks_mut::<2>().0.iter_mut().zip(&b[from..from + CS / 2]) {
                            *pair = [(l & 15) as u16, (l >> 4) as u16];
                        }
                    }
                    l => l.copy_row(start, dst),
                }
                self.light[row + 33] = p.light[c + 2][sy].get(start);
            }
        }
        true
    }

    /// Load one section of a distant column.
    pub fn from_far(&mut self, f: &FarColumn, i: usize) {
        debug_assert_eq!(P, FW);
        let src = &f.blocks[i * CS * P2..(i * CS + P) * P2];
        for (d, &v) in self.blocks.iter_mut().zip(src) {
            *d = v as u16;
        }
        self.far = true;
        self.plain = f.level >= 2;
        self.origin = [0, 0, 0];
    }
}

/// Shading and texture of one unit face.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Key {
    /// Texture in the low 16 bits, shading above.
    mat: u32,
    light: u64,
}

impl Key {
    #[inline(always)]
    fn flat(tex: u32, ao: u32, light: u16) -> Self {
        Self { mat: tex | ao << 16, light: light as u64 * 0x0001_0001_0001_0001 }
    }

    /// Whether the shading is constant along u, so faces may merge that way.
    #[inline(always)]
    fn flat_u(&self) -> bool {
        let s = self.mat >> 16;
        (s & 0x33) == (s >> 2 & 0x33) && (self.light & 0x0000_FFFF_0000_FFFF) == (self.light >> 16 & 0x0000_FFFF_0000_FFFF)
    }
    #[inline(always)]
    fn flat_v(&self) -> bool {
        let s = self.mat >> 16;
        (s & 0x0F) == (s >> 4 & 0x0F) && (self.light & 0xFFFF_FFFF) == self.light >> 32
    }
}

/// Spread the four light nibbles into bytes so cells can be summed.
#[inline(always)]
fn spread(l: u16) -> u32 {
    let l = l as u32;
    (l & 0xF) | (l & 0xF0) << 4 | (l & 0xF00) << 8 | (l & 0xF000) << 12
}
#[inline(always)]
fn squeeze(e: u32) -> u16 {
    ((e & 0xF) | (e >> 4 & 0xF0) | (e >> 8 & 0xF00) | (e >> 12 & 0xF000)) as u16
}

/// Strides of the in-plane axes and the normal for each face.
const AXES: [(usize, usize, isize); 6] = [
    (P, P2, 1),
    (P, P2, -1),
    (1, P, P2 as isize),
    (1, P, -(P2 as isize)),
    (1, P2, P as isize),
    (1, P2, -(P as isize)),
];

struct Work {
    out: [Vec<Quad>; GROUPS],
    keys: Vec<Key>,
    opaque: Vec<u64>,
    leaf: Vec<u64>,
    other: Vec<u64>,
    slices: Vec<[[u32; CS]; CS]>,
}

thread_local! {
    static WORK: RefCell<Work> = RefCell::new(Work {
        out: Default::default(),
        keys: vec![Key::default(); CS2],
        opaque: vec![0; P2],
        leaf: vec![0; P2],
        other: vec![0; P2],
        slices: vec![[[0; CS]; CS]; 6],
    });
}

/// Bits 1..=32 of a padded row: the section itself.
const CENTRE: u64 = ((1 << 33) - 1) & !1;
const PADDED_ROW: u64 = (1 << P) - 1;

/// Build the mesh for a gathered volume.
pub fn mesh(v: &Volume) -> SectionMesh {
    WORK.with(|w| {
        let w = &mut *w.borrow_mut();
        let (leaves, other) = classify(v, w);
        build_faces(v, w, leaves, other);
        finish_mesh(v, w)
    })
}

fn classify(v: &Volume, w: &mut Work) -> (bool, bool) {
    // Three 17-bit lanes hold the masks for half a padded row. One lookup
    // and shift per voxel builds all three masks together.
    const HALF: usize = P / 2;
    const MASK: u64 = (1 << HALF) - 1;
    static CLASS: std::sync::LazyLock<[u64; MAX_BLOCKS]> = std::sync::LazyLock::new(|| {
        reg().flags.map(|f| {
            if f & F_OPAQUE != 0 {
                1
            } else if f & F_LEAVES != 0 {
                1 << HALF
            } else if f & F_AIR == 0 {
                1 << (2 * HALF)
            } else {
                0
            }
        })
    });
    let class = &*CLASS;
    let blocks: &[u16; P3] = v.blocks[..].try_into().unwrap();
    let mut any_leaf = false;
    let mut any_other = false;
    for (i, row) in blocks.as_chunks::<P>().0.iter().enumerate() {
        let first = row[0];
        let mut diff = 0;
        for &b in row {
            diff |= b ^ first;
        }
        let (mut o, mut l, x) = if diff == 0 {
            let code = class[id_of(first) as usize];
            // Only a row of identical states can set bits above the padding.
            let fill = |shift| if code >> shift & 1 != 0 { u64::MAX } else { 0 };
            (fill(0), fill(HALF), fill(HALF * 2))
        } else {
            let pack = |half: &[u16]| {
                let mut bits = 0;
                for (k, &b) in half.iter().enumerate() {
                    bits |= class[id_of(b) as usize] << k;
                }
                bits
            };
            let (lo, hi) = (pack(&row[..HALF]), pack(&row[HALF..]));
            let unpack = |shift| (lo >> shift & MASK) | (hi >> shift & MASK) << HALF;
            (unpack(0), unpack(HALF), unpack(HALF * 2))
        };
        if v.far {
            o |= l;
            l = 0;
        }
        w.opaque[i] = o;
        w.leaf[i] = l;
        w.other[i] = x;
        any_leaf |= l & CENTRE != 0;
        any_other |= x & CENTRE != 0;
    }

    (any_leaf, any_other)
}

fn build_faces(v: &Volume, w: &mut Work, any_leaf: bool, any_other: bool) {
    for g in &mut w.out {
        g.clear();
    }
    faces(v, w, false);
    if any_leaf {
        faces(v, w, true);
        puffs(v, w);
    }
    if any_other {
        others(v, w);
    }
}

fn finish_mesh(v: &Volume, w: &Work) -> SectionMesh {
    // The streamer builds its cave visibility graph from full detail only.
    let links = if v.far { Links::ALL } else { links(&w.opaque) };
    let total: usize = w.out.iter().map(|g| g.len()).sum();
    let mut quads = Vec::with_capacity(total);
    let mut start = [0u32; GROUPS + 1];
    let mut sunlit = false;
    for (g, q) in w.out.iter().enumerate() {
        start[g] = quads.len() as u32;
        if g < G_BLEND && !sunlit {
            sunlit = q.iter().any(|q| (q.light[0] | q.light[1]) & 0x000F_000F != 0);
        }
        quads.extend_from_slice(q);
    }
    start[GROUPS] = quads.len() as u32;
    let (bounds_min, bounds_max) = if v.far { ([0; 3], [0; 3]) } else { measure_bounds(&quads) };
    SectionMesh { quads, start, sunlit, links, empty_y: [0; 2], bounds_min, bounds_max }
}

/// Cull all six directions in one pass over the occupied rows. Only the
/// X faces need a transpose. The other four already run along X.
fn faces(v: &Volume, w: &mut Work, leaves: bool) {
    let own = if leaves { &w.leaf } else { &w.opaque };
    let hidden = |i: usize| w.opaque[i] | if leaves { w.leaf[i] } else { 0 };
    let slices = &mut w.slices;
    let mut used = [0u32; 6];
    for y in 0..CS {
        for z in 0..CS {
            let i = (y + 1) * P + z + 1;
            let o = own[i] & CENTRE;
            if o == 0 {
                continue;
            }
            let row = hidden(i);
            for (face, mask) in [(0, row >> 1), (1, row << 1)] {
                let mut bits = ((o & !mask) >> 1) as u32;
                used[face] |= bits;
                while bits != 0 {
                    let x = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    slices[face][x][y] |= 1 << z;
                }
            }
            for (face, j, d, r) in [(2, i + P, y, z), (3, i - P, y, z), (4, i + 1, z, y), (5, i - 1, z, y)] {
                let bits = ((o & !hidden(j)) >> 1) as u32;
                if bits != 0 {
                    slices[face][d][r] = bits;
                    used[face] |= 1 << d;
                }
            }
        }
    }
    let r = reg();
    for (face, mut mask) in used.into_iter().enumerate() {
        let group = if leaves { G_CUTOUT } else { face };
        let side = face != 2 && face != 3;
        while mask != 0 {
            let d = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let rows = std::mem::take(&mut slices[face][d]);
            merge(v, (&w.opaque, &w.leaf), &mut w.keys, &mut w.out[group], face, d, rows, false, |b, front| {
                // A thin island rim may fit in a single coarse cell. The
                // crown stays green from above, with a bank and rock below.
                if v.far && b == id::TEAL_SWARD && face != 2 {
                    let below = (front as isize - AXES[face].2) as usize - P2;
                    if v.blocks[below] == id::AIR {
                        // Use the grass-edged bank on wide, shallow steps.
                        let material = if face == 3 { id::FELLSTONE } else if v.plain { id::TEAL_SWARD } else { id::LOAM };
                        return r.tex[material as usize][face] as u32;
                    }
                }
                // Where turf steps down one block at a time, let it flow over the
                // edge instead of showing a stripe of soil on every step.
                if side && is_sward(id_of(b)) && (v.far || is_sward(id_of(v.blocks[front - P2]))) {
                    return r.tex[id_of(b) as usize][2] as u32;
                }
                r.face_tex(b, face) as u32
            });
        }
    }
}

/// Greedy merge of one 32×32 slice. Calm fluids use the shade bits for height.
#[inline]
#[allow(clippy::too_many_arguments)]
fn merge(
    v: &Volume,
    masks: (&[u64], &[u64]),
    keys: &mut [Key],
    out: &mut Vec<Quad>,
    face: usize,
    d: usize,
    mut rows: [u32; 32],
    calm: bool,
    tex: impl Fn(u16, usize) -> u32,
) {
    let (du, dv, dn) = AXES[face];
    let sink = i32::from(calm && !v.far);
    let rim = v.far && match face {
        0 | 4 => d == CS - 1,
        1 | 5 => d == 0,
        _ => false,
    };
    // Index of the cell at (u, v) = (0, 0) in this slice.
    let base = match face {
        0 | 1 => pi(d + 1, 1, 1),
        2 | 3 => pi(1, d + 1, 1),
        _ => pi(1, 1, d + 1),
    };
    // A cliff or tree may touch just a few rows of this slice. Scan
    // those rows in the same order for both shading and greedy merging.
    // A taller rectangle can clear a later row, but never adds one.
    let mut used = 0u32;
    for (vv, &row) in rows.iter().enumerate() {
        used |= u32::from(row != 0) << vv;
    }
    let mut scan = used;
    while scan != 0 {
        let vv = scan.trailing_zeros() as usize;
        scan &= scan - 1;
        let mut b = rows[vv];
        while b != 0 {
            let u = b.trailing_zeros() as usize;
            b &= b - 1;
            let i = base + u * du + vv * dv;
            let front = (i as isize + dn) as usize;
            let t = tex(v.blocks[i], front);
            let mut k = if rim {
                // The lowered halo is not a reliable contact surface. Keep
                // the sky sample in open air. A face looking into solid rock
                // only shows if the other detail level omitted that rock.
                let sky = if reg().flags(v.blocks[front]) & F_OCCLUDES != 0 { 15 } else { v.light[front] };
                Key::flat(t, 0xFF, sky)
            } else if !v.far && !v.plain && du == 1 {
                shade_row(v, masks, front, u, dv, t)
            } else {
                shade(v, front, du, dv, t)
            };
            // Distant pools are level. Discard unused occlusion before it
            // splits the sheet at banks, keeping all four light samples.
            if calm && v.far {
                k.mat = t;
            }
            keys[vv * CS + u] = k;
        }
    }
    while used != 0 {
        let vv = used.trailing_zeros() as usize;
        used &= used - 1;
        while rows[vv] != 0 {
            let u = rows[vv].trailing_zeros() as usize;
            let k = keys[vv * CS + u];
            let mut wd = 1;
            if k.flat_u() {
                while u + wd < CS && rows[vv] >> (u + wd) & 1 != 0 && keys[vv * CS + u + wd] == k {
                    wd += 1;
                }
            }
            let mask = if wd == 32 { !0 } else { ((1u32 << wd) - 1) << u };
            let mut ht = 1;
            if k.flat_v() {
                while vv + ht < CS && rows[vv + ht] & mask == mask && keys[(vv + ht) * CS + u..(vv + ht) * CS + u + wd].iter().all(|x| *x == k) {
                    ht += 1;
                }
            }
            for r in &mut rows[vv..vv + ht] {
                *r &= !mask;
            }
            let (u8_, v8, d8) = (u as i32 * 8, vv as i32 * 8, d as i32 * 8);
            let (x, y, z) = match face {
                0 => (d8 + 8, v8, u8_),
                1 => (d8, v8, u8_),
                2 => (u8_, d8 + 8 - sink, v8),
                3 => (u8_, d8, v8),
                4 => (u8_, v8, d8 + 8),
                _ => (u8_, v8, d8),
            };
            let l = k.light;
            let ao = if calm {
                0
            } else if v.far && v.plain && !rim {
                let f = (base as isize + dn) as usize + u * du + vv * dv;
                far_contact(v, f, du, dv, wd, ht)
            } else {
                k.mat >> 16
            };
            out.push(Quad::new(
                x,
                y,
                z,
                wd as i32 * 8,
                ht as i32 * 8,
                face as u32,
                k.mat & 0xFFFF,
                ao,
                [l as u16, (l >> 16) as u16, (l >> 32) as u16, (l >> 48) as u16],
            ));
        }
    }
}

// Two sides and a diagonal for each corner: (u-, v-), (u+, v-), (u-, v+), (u+, v+).
const CORNERS: [(usize, usize, usize); 4] = [(3, 1, 0), (4, 1, 2), (3, 6, 5), (4, 6, 7)];

/// Occlusion depends only on the eight neighbours in the plane of a face.
const OCCLUSION: [u8; 256] = {
    let mut table = [0; 256];
    let mut bits = 0;
    while bits < table.len() {
        let mut c = 0;
        while c < CORNERS.len() {
            let (a, b, d) = CORNERS[c];
            let (sa, sb, sd) = (bits >> a & 1, bits >> b & 1, bits >> d & 1);
            let shade = if sa & sb != 0 { 0 } else { 3 - (sa + sb + sd) };
            table[bits] |= (shade as u8) << (c * 2);
            c += 1;
        }
        bits += 1;
    }
    table
};

/// Shade contacts after greedy merging. Require a blocker at both ends of
/// the edge, and limit the fade across a terrace to two coarse cells.
#[inline(always)]
fn far_contact(v: &Volume, f: usize, du: usize, dv: usize, width: usize, height: usize) -> u32 {
    let flags = &reg().flags;
    let blocked = |i: usize| flags[id_of(v.blocks[i]) as usize] & F_OCCLUDES != 0;
    let along = |i: usize, span: usize| u32::from(blocked(i) & blocked(i + span));
    let (su, sv) = ((width - 1) * du, (height - 1) * dv);
    // Drop one step at each end of an occluded edge, two in a recess.
    let mut ao = 0xFF;
    if width <= 2 {
        ao -= 0x11 * along(f - du, sv) + 0x44 * along(f + su + du, sv);
    }
    if height <= 2 {
        ao -= 0x05 * along(f - dv, su) + 0x50 * along(f + sv + dv, su);
    }
    ao
}

/// Near faces running along X can reuse three classified rows instead of
/// looking up eight block states and their flags again. Skip the central
/// bit to match the ordering in CORNERS. The halo covers both ends of X.
#[inline(always)]
fn shade_row(v: &Volume, masks: (&[u64], &[u64]), f: usize, u: usize, dv: usize, tex: u32) -> Key {
    let row = f / P;
    let stride = dv / P;
    let ring = |rows: &[u64]| {
        let a = rows[row - stride] >> u;
        let b = rows[row] >> u;
        let c = rows[row + stride] >> u;
        ((a & 7) | (b & 1) << 3 | (b & 4) << 2 | (c & 7) << 5) as u8
    };
    let (solid, leaves) = masks;
    let opaque = ring(solid);
    let ao = OCCLUSION[(opaque | ring(leaves)) as usize] as u32;
    let l = &v.light[f - 1 - dv..=f + 1 + dv];
    let own = l[dv + 1];
    let mut samples = [l[0], l[1], l[2], l[dv], l[dv + 2], l[2 * dv], l[2 * dv + 1], l[2 * dv + 2]];
    let mut diff = 0;
    for (i, sample) in samples.iter_mut().enumerate() {
        if opaque >> i & 1 != 0 {
            *sample = own;
        }
        diff |= *sample ^ own;
    }
    if diff == 0 {
        return Key::flat(tex, ao, own);
    }
    smooth_light(tex, ao, own, samples, opaque)
}

/// Corner occlusion and smooth light for a face looking into cell `f`.
#[inline(always)]
fn shade(v: &Volume, f: usize, du: usize, dv: usize, tex: u32) -> Key {
    let own = v.light[f];
    if v.plain {
        return Key::flat(tex, 0xFF, own);
    }
    let flags = &reg().flags;
    let n = [f - du - dv, f - dv, f + du - dv, f - du, f + du, f - du + dv, f + dv, f + du + dv];
    let mut bits = 0u8;
    // At a distance the face pass treats leaves as solid. Do not mix light
    // from inside those same blocks into the visible face.
    let blocks_light = if v.far { F_OCCLUDES } else { F_OPAQUE };
    let mut opaque = 0u8;
    let mut diff = 0u16;
    let mut samples = [0; 8];
    for (k, &p) in n.iter().enumerate() {
        let mask = flags[id_of(v.blocks[p]) as usize];
        bits |= ((mask & F_OCCLUDES != 0) as u8) << k;
        opaque |= ((mask & blocks_light != 0) as u8) << k;
        // Blocked cells count as the face's own cell, so walls never
        // bleed darkness onto lit ground.
        let l = if mask & blocks_light != 0 { own } else { v.light[p] };
        samples[k] = l;
        diff |= l ^ own;
    }
    let ao = OCCLUSION[bits as usize] as u32;
    if diff == 0 {
        return Key::flat(tex, ao, own);
    }
    if v.far && dv == P && v.blocks[f] == id::WATER {
        // L1 beds can sample the lowered skirt, even diagonally at a bank.
        // Its water has no reliable depth. Extend the submerged face's own
        // light there without darkening exposed walls or the air over a lake.
        for (k, &p) in n.iter().enumerate() {
            if samples[k] != own && v.blocks[p] == id::WATER && crate::worldgen::far::edge(p % P2) {
                samples[k] = own;
            }
        }
    }
    smooth_light(tex, ao, own, samples, opaque)
}

#[inline(always)]
fn smooth_light(tex: u32, ao: u32, own: u16, samples: [u16; 8], opaque: u8) -> Key {
    let mut light = 0u64;
    let e0 = spread(own);
    let e = samples.map(spread);
    for (c, &(a, b, d)) in CORNERS.iter().enumerate() {
        // Two opaque sides also hide the diagonal.
        let ed = if opaque >> a & (opaque >> b) & 1 != 0 { e0 } else { e[d] };
        let sum = e0 + e[a] + e[b] + ed + 0x0202_0202;
        light |= (squeeze(sum >> 2 & 0x0F0F_0F0F) as u64) << (c * 16);
    }
    Key { mat: tex | ao << 16, light }
}

/// Diagonal sprays of foliage so canopies read as soft masses, not cubes.
fn puffs(v: &Volume, w: &mut Work) {
    for y in 0..CS {
        for z in 0..CS {
            let i = (y + 1) * P + z + 1;
            let full = |j: usize| w.leaf[j] | w.opaque[j];
            let o = full(i);
            let buried = o >> 1 & o << 1 & full(i + P) & full(i - P) & full(i + 1) & full(i - 1);
            let mut b = ((w.leaf[i] & !buried & CENTRE) >> 1) as u32;
            while b != 0 {
                let x = b.trailing_zeros() as usize;
                b &= b - 1;
                let p = pi(x + 1, y + 1, z + 1);
                let h = mix(v.origin[0] + x as i32, v.origin[1] + y as i32, v.origin[2] + z as i32, 0x1EAF);
                if h & 7 == 0 {
                    continue;
                }
                let l = v.light[p].max(v.light[p + P2]);
                let t = reg().face_tex(v.blocks[p], 0) as u32;
                let s = 11 + (h >> 4 & 1) as i32;
                let off = -(s - 8) / 2;
                let (jx, jy, jz) = ((h >> 8 & 1) as i32, (h >> 9 & 1) as i32, (h >> 10 & 1) as i32);
                let face = 6 + (h >> 11 & 1);
                let (qx, qy, qz) = (x as i32 * 8 + off + jx, y as i32 * 8 + off + jy, z as i32 * 8 + off + jz);
                w.out[G_FOLIAGE].push(Quad::new(qx, qy, qz, s, s, face, t, 0xFF, [l; 4]));
            }
        }
    }
}

/// Fluid surface height in eighths.
pub fn fluid_height(s: State) -> i32 {
    let m = meta_of(s);
    if m & 8 != 0 {
        8
    } else if m == 0 {
        7
    } else {
        (7 - m as i32).max(1)
    }
}

/// Plants that live inside water.
#[inline(always)]
pub fn submerged(i: u16) -> bool {
    matches!(i, id::SEA_RIBBON | id::FAN_CORAL)
}

/// The fluid filling a cell, seeing through water plants.
#[inline(always)]
pub fn fluid_in(s: State) -> Option<u16> {
    let i = id_of(s);
    match i {
        id::WATER | id::EMBERFLOW => Some(i),
        _ if submerged(i) => Some(id::WATER),
        _ => None,
    }
}

/// Fluids, glass, plants and models.
fn others(v: &Volume, w: &mut Work) {
    let r = reg();
    // Calm surfaces and glass sheets are collected as masks and merged.
    let mut calm = [[[0u32; CS]; CS]; 2];
    let mut calm_used = 0u32;
    // The face pass drained its slices. Glass can reuse all six directions.
    let glass = &mut w.slices;
    let mut glass_used = [0u32; 6];
    for y in 0..CS {
        for z in 0..CS {
            let row = (y + 1) * P + z + 1;
            let mut b = ((w.other[row] & CENTRE) >> 1) as u32;
            if b == 0 {
                continue;
            }
            // The far pass stores water in the leaf masks. Water with
            // only its top open to air goes straight into the calm sheet.
            // Leave ice, overhangs and exposed sides to the model checks.
            if v.far && w.leaf[row] != 0 {
                let closed = |i: usize| w.opaque[i] | w.leaf[i];
                let here = closed(row);
                let enclosed = (here << 1) & (here >> 1) & closed(row + 1) & closed(row - 1) & closed(row - P);
                let air = !(closed(row + P) | w.other[row + P]);
                let tops = ((w.leaf[row] & enclosed & air) >> 1) as u32 & b;
                if tops != 0 {
                    calm[0][y][z] = tops;
                    calm_used |= 1 << y;
                    b &= !tops;
                }
            }
            // A uniform row includes the two X neighbours. Under an ocean
            // most such rows are buried in water on all four other sides.
            let water = |i: usize| w.other[i] == u64::MAX && v.blocks[i * P] == id::WATER;
            if water(row) && water(row + P) && water(row - P) && water(row + 1) && water(row - 1) {
                continue;
            }
            while b != 0 {
                let x = b.trailing_zeros() as usize;
                b &= b - 1;
                let p = pi(x + 1, y + 1, z + 1);
                let s = v.blocks[p];
                let i = id_of(s);
                let near = |f: usize| v.blocks[(p as isize + AXES[f].2) as usize];
                let (x8, y8, z8) = (x as i32 * 8, y as i32 * 8, z as i32 * 8);
                match r.def(s).shape {
                    Shape::Fluid => {
                        let above = near(2);
                        let covered = fluid_in(above) == Some(i);
                        let lit = v.light[p + P2].max(v.light[p]);
                        let group = if i == id::WATER { G_BLEND } else { 2 };
                        let tex = r.tex[i as usize][0] as u32;
                        let mut top = [8i32; 4];
                        // At an ice/water interface the ice already forms
                        // the sheet. A second reflecting plane one eighth
                        // below it bleeds through at every section edge.
                        if !covered && !r.opaque(above) && !(i == id::WATER && id_of(above) == id::ICE) {
                            let calm_here = v.far
                                || meta_of(s) == 0
                                    && [0, 1, 4, 5].iter().all(|&f| {
                                        let n = near(f);
                                        fluid_in(n) != Some(i) || meta_of(n) == 0 || submerged(id_of(n))
                                    });
                            if calm_here {
                                calm[(i != id::WATER) as usize][y][z] |= 1 << x;
                                calm_used |= 1 << y;
                                top = [if v.far { 8 } else { 7 }; 4];
                            } else {
                                // Corner height: the highest fluid touching the corner.
                                for (c, t) in top.iter_mut().enumerate() {
                                    let (cu, cv) = ((c & 1) as isize * 2 - 1, (c >> 1) as isize * 2 - 1);
                                    let mut m = 1;
                                    for (du, dv) in [(0, 0), (cu, 0), (0, cv), (cu, cv)] {
                                        let q = (p as isize + du + dv * P as isize) as usize;
                                        if fluid_in(v.blocks[q]) == Some(i) {
                                            let full = fluid_in(v.blocks[q + P2]) == Some(i);
                                            m = m.max(if full { 8 } else { fluid_height(v.blocks[q]) });
                                        }
                                    }
                                    *t = m;
                                }
                                let hi = *top.iter().max().unwrap();
                                let drop = |c: usize| ((hi - top[c]).min(3) as u32) << (c * 2);
                                w.out[group].push(Quad::new(x8, y8 + hi, z8, 8, 8, 2, tex, drop(0) | drop(1) | drop(2) | drop(3), [lit; 4]));
                            }
                        }
                        for f in [0, 1, 3, 4, 5] {
                            let n = near(f);
                            let hidden = if v.far { r.flags(n) & F_AIR == 0 } else { fluid_in(n) == Some(i) || r.opaque(n) };
                            if hidden {
                                continue;
                            }
                            let l = v.light[(p as isize + AXES[f].2) as usize].max(v.light[p]);
                            let h = if covered { 8 } else { (top.iter().sum::<i32>() / 4).max(1) };
                            let (qx, qz) = (x8 + if f == 0 { 8 } else { 0 }, z8 + if f == 4 { 8 } else { 0 });
                            let h = if f == 3 { 8 } else { h };
                            w.out[if group == 2 { f } else { group }].push(Quad::new(qx, y8, qz, 8, h, f as u32, tex, 0, [l; 4]));
                        }
                    }
                    Shape::Glass => {
                        for f in 0..6 {
                            let n = near(f);
                            if r.opaque(n) || id_of(n) == i {
                                continue;
                            }
                            let (d, vv, uu) = match f {
                                0 | 1 => (x, y, z),
                                2 | 3 => (y, z, x),
                                _ => (z, y, x),
                            };
                            glass[f][d][vv] |= 1 << uu;
                            glass_used[f] |= 1 << d;
                        }
                    }
                    Shape::Cross => {
                        if v.far {
                            continue;
                        }
                        let l = v.light[p];
                        let t = r.face_tex(s, 0) as u32;
                        let h = mix(v.origin[0] + x as i32, 7, v.origin[2] + z as i32, 0xB10C);
                        // Grasses wander and vary in height; tended or stacked plants stand still.
                        let wild = matches!(i, id::SUN_GRASS..=id::FROST_TUFT | id::COTTON_GRASS);
                        let (jx, jz, ht) = if wild {
                            ((h & 3) as i32 - 1, (h >> 2 & 3) as i32 - 1, 6 + (h >> 4 & 3) as i32)
                        } else {
                            (0, 0, 8)
                        };
                        for f in 6..8 {
                            w.out[G_FOLIAGE].push(Quad::new(x8 + jx, y8, z8 + jz, 8, ht, f, t, 0xFF, [l; 4]));
                        }
                        if submerged(i) && fluid_in(near(2)) != Some(id::WATER) && !r.opaque(near(2)) && id_of(near(2)) != id::ICE {
                            calm[0][y][z] |= 1 << x;
                            calm_used |= 1 << y;
                        }
                    }
                    Shape::Pad => {
                        let t = r.face_tex(s, 2) as u32;
                        w.out[G_CUTOUT].push(Quad::new(x8, y8 + 1, z8, 8, 8, 2, t, 0xFF, [v.light[p]; 4]));
                    }
                    _ => {
                        let mut joins = 0u8;
                        for f in [0usize, 1, 4, 5] {
                            joins |= (joins_with(s, near(f)) as u8) << f;
                        }
                        let cut = cutout_model(s);
                        let list = cuboids(s, joins);
                        let own = v.light[p];
                        for c in list.as_slice() {
                            for f in 0..6 {
                                let axis = f / 2;
                                let edge = if f & 1 == 0 { c.max[axis] == 8 } else { c.min[axis] == 0 };
                                let n = near(f);
                                if edge && r.opaque(n) {
                                    continue;
                                }
                                let l = if edge { v.light[(p as isize + AXES[f].2) as usize].max(own) } else { own };
                                let mut o = [x8 + c.min[0] as i32, y8 + c.min[1] as i32, z8 + c.min[2] as i32];
                                if f & 1 == 0 {
                                    o[axis] = [x8, y8, z8][axis] + c.max[axis] as i32;
                                }
                                let sz = |a: usize| (c.max[a] - c.min[a]) as i32;
                                let (qw, qh) = match axis {
                                    0 => (sz(2), sz(1)),
                                    1 => (sz(0), sz(2)),
                                    _ => (sz(0), sz(1)),
                                };
                                // Recessed undersides sit in shadow.
                                let ao = if f == 3 { 0x55 } else { 0xFF };
                                let g = if cut { G_CUTOUT } else { f };
                                w.out[g].push(Quad::new(o[0], o[1], o[2], qw, qh, f as u32, c.tex[f] as u32, ao, [l; 4]));
                            }
                        }
                    }
                }
            }
        }
    }
    while calm_used != 0 {
        let y = calm_used.trailing_zeros() as usize;
        calm_used &= calm_used - 1;
        for (fluid, g, rows) in [(id::WATER, G_BLEND, calm[0][y]), (id::EMBERFLOW, 2, calm[1][y])] {
            if rows.iter().all(|&r| r == 0) {
                continue;
            }
            let tex = r.tex[fluid as usize][0] as u32;
            merge(v, (&w.opaque, &w.leaf), &mut w.keys, &mut w.out[g], 2, y, rows, true, |_, _| tex);
        }
    }
    for f in 0..6 {
        let mut used = glass_used[f];
        while used != 0 {
            let d = used.trailing_zeros() as usize;
            used &= used - 1;
            let rows = std::mem::take(&mut glass[f][d]);
            merge(v, (&w.opaque, &w.leaf), &mut w.keys, &mut w.out[G_BLEND], f, d, rows, false, |b, _| r.face_tex(b, f) as u32);
        }
    }
}

/// Conservative face-to-face visibility on a grid of 4³ cells.
fn links(opaque: &[u64]) -> Links {
    let mut open = [0u64; 8];
    for (cy, plane) in open.iter_mut().enumerate() {
        for cz in 0..8 {
            let mut full = !0u64;
            for y in 0..4 {
                for z in 0..4 {
                    full &= opaque[(cy * 4 + y + 1) * P + cz * 4 + z + 1];
                }
            }
            let full = (full >> 1) as u32;
            for cx in 0..8 {
                *plane |= ((full >> (cx * 4) & 15 != 15) as u64) << (cz * 8 + cx);
            }
        }
    }
    if open == [u64::MAX; 8] { return Links::ALL; }
    connected_faces(open)
}

// An entire 8×8 horizontal slice fits in a word. Flood each reachable
// component across slices instead of visiting six neighbours per cell.
// Sealed internal pockets cannot touch a section face, so never seed one.
fn connected_faces(mut open: [u64; 8]) -> Links {
    const WEST: u64 = 0x0101_0101_0101_0101;
    const EAST: u64 = WEST << 7;
    const NORTH: u64 = 0xff;
    const SOUTH: u64 = NORTH << 56;
    const EDGES: u64 = WEST | EAST | NORTH | SOUTH;
    let mut links = Links::default();
    for y0 in 0..8 {
        let boundary = if y0 == 0 || y0 == 7 { u64::MAX } else { EDGES };
        while open[y0] & boundary != 0 {
            let mut reached = [0u64; 8];
            reached[y0] = 1 << (open[y0] & boundary).trailing_zeros();
            let mut work = 1u8 << y0;
            let mut faces = 0u8;
            while work != 0 {
                let y = work.trailing_zeros() as usize;
                work &= work - 1;
                let mut bits = std::mem::take(&mut reached[y]);
                let available = open[y];
                loop {
                    let adjacent = ((bits & !EAST) << 1) | ((bits & !WEST) >> 1) | (bits << 8) | (bits >> 8);
                    let next = bits | (adjacent & available);
                    if next == bits { break; }
                    bits = next;
                }
                open[y] &= !bits;
                faces |= ((bits & EAST != 0) as u8)
                    | ((bits & WEST != 0) as u8) << 1
                    | ((y == 7) as u8) << 2
                    | ((y == 0) as u8) << 3
                    | ((bits & SOUTH != 0) as u8) << 4
                    | ((bits & NORTH != 0) as u8) << 5;
                if faces == 63 {
                    return Links::ALL;
                }
                let mut spread = |to: usize| {
                    let next = bits & open[to];
                    if next != 0 {
                        reached[to] |= next;
                        work |= 1 << to;
                    }
                };
                if y > 0 { spread(y - 1); }
                if y < 7 { spread(y + 1); }
            }
            links.join(faces);
        }
    }
    links
}

/// Mesh every section of a distant column. Returns coarse section index and mesh.
pub fn mesh_far(f: &FarColumn) -> Vec<(i32, SectionMesh)> {
    thread_local!(static VOL: RefCell<Volume> = RefCell::new(Volume::default()));
    VOL.with(|v| WORK.with(|w| mesh_far_in(f, &mut v.borrow_mut(), &mut w.borrow_mut())))
}

/// Distant leaves already count as solid, so the spare classification lane
/// is available for water. Keep its mask until the lighting pass. Most of
/// an ocean has no fluid faces and can skip the individual model checks.
fn far_masks(src: &[u8], w: &mut Work) -> bool {
    const HALF: usize = P / 2;
    const MASK: u64 = (1 << HALF) - 1;
    static CLASS: std::sync::LazyLock<[u64; 256]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|b| match b as u16 {
            id::AIR => 0,
            id::WATER => 1 << HALF,
            block if reg().flags(block) & F_OCCLUDES != 0 => 1,
            _ => 1 << (2 * HALF),
        })
    });
    let class = &*CLASS;
    let mut other = false;
    let mut wet = false;
    for (i, row) in src.as_chunks::<P>().0.iter().enumerate() {
        let first = row[0];
        let (solid, water, special) = if *row == [first; P] {
            let code = class[first as usize];
            let fill = |shift| if code >> shift & 1 != 0 { u64::MAX } else { 0 };
            (fill(0), fill(HALF), fill(2 * HALF))
        } else {
            let pack = |half: &[u8]| {
                let mut bits = 0;
                for (j, &b) in half.iter().enumerate() {
                    bits |= class[b as usize] << j;
                }
                bits
            };
            let (lo, hi) = (pack(&row[..HALF]), pack(&row[HALF..]));
            let get = |shift| (lo >> shift & MASK) | (hi >> shift & MASK) << HALF;
            (get(0), get(HALF), get(2 * HALF))
        };
        w.opaque[i] = solid;
        w.leaf[i] = water;
        w.other[i] = special;
        other |= special & CENTRE != 0;
        wet |= water & CENTRE != 0;
    }
    if wet {
        for y in 1..=CS {
            for i in y * P + 1..y * P + P - 1 {
                let water = w.leaf[i];
                if water & CENTRE == 0 {
                    continue;
                }
                let full = |i: usize| w.opaque[i] | w.leaf[i] | w.other[i];
                let row = full(i);
                let enclosed = (row << 1) & (row >> 1) & full(i + 1) & full(i - 1) & full(i - P) & w.leaf[i + P];
                w.other[i] |= water & !enclosed;
                other |= w.other[i] & CENTRE != 0;
            }
        }
    }
    other
}

mod rime;

fn mesh_far_in(f: &FarColumn, v: &mut Volume, w: &mut Work) -> Vec<(i32, SectionMesh)> {
    static EMPTY: [u8; CS * P2] = [0; CS * P2];
    let mut out = Vec::with_capacity(f.sections);
    let ly = f.layer_level;
    // Reuse the mesher's opaque masks (including distant leaves) to track
    // overhead shade one row at a time across section boundaries.
    let mut roof = [0u64; P];
    for i in (0..f.sections).rev() {
        let sy = f.sy0 + i as i32;
        // The void between land and an island may span several sections.
        // It casts no shadow and doesn't break the existing roof mask.
        let bottom = (sy * CS as i32) << ly;
        let crown = f.rime.iter().any(|t| t.base as i32 + t.height as i32 > bottom && (t.base as i32) < bottom + (32 << ly));
        if !crown && f.blocks[(i * CS + 1) * P2..((i + 1) * CS + 1) * P2] == EMPTY {
            continue;
        }
        v.from_far(f, i);
        let other = far_masks(&f.blocks[i * CS * P2..(i * CS + P) * P2], w);
        for y in (0..P).rev() {
            let depth = (-((sy * CS as i32 + y as i32 - 1) << ly)).clamp(0, 15) as u16;
            for (z, mask) in roof.iter_mut().enumerate() {
                let row = y * P + z;
                let dst = &mut v.light[row * P..(row + 1) * P];
                if *mask == 0 {
                    dst.fill(15);
                } else if *mask & PADDED_ROW == PADDED_ROW {
                    dst.fill(10);
                } else {
                    for (x, l) in dst.iter_mut().enumerate() {
                        *l = if *mask >> x & 1 != 0 { 10 } else { 15 };
                    }
                }
                // Open water absorbs one skylight step per world block.
                // The pool itself samples the air above it and stays lit.
                // Leave skirt walls lit. L1 bed corners use the interior
                // sample in shade() where the halo could be skirt fill.
                if depth > 0 && (1..=CS).contains(&z) && w.leaf[row] != 0 {
                    let mut wet = w.leaf[row] & CENTRE;
                    if wet == CENTRE && depth == 15 {
                        dst[1..=CS].fill(0);
                    } else {
                        while wet != 0 {
                            let x = wet.trailing_zeros() as usize;
                            dst[x] = dst[x].saturating_sub(depth);
                            wet &= wet - 1;
                        }
                    }
                }
                // Padding overlaps adjacent sections and must not affect the roof.
                if y > 0 && y < P - 1 {
                    *mask |= w.opaque[row];
                }
            }
        }
        let mut base = ((f.wall >> ly) - sy * CS as i32).clamp(0, CS as i32) as usize;
        // Below 48 blocks of sea even the least absorbed channel transmits
        // under 2% and the bed receives no skylight. Merge the dark bed into
        // one plane in the meshing scratch only. Require a closed, flooded
        // section: never bridge open sky, an air pocket or a volcanic fault.
        let bed = CS.saturating_sub(48usize.div_ceil(1 << ly));
        if sy == -1
            && f.level >= 3
            && w.leaf[bed * P + 1..bed * P + 1 + CS].iter().any(|row| row & CENTRE != 0)
            && w.opaque[P..(CS + 1) * P].iter().zip(&w.leaf[P..]).all(|(o, water)| (o | water) & PADDED_ROW == PADDED_ROW)
        {
            w.opaque[..(bed + 1) * P].fill(u64::MAX);
            w.other[..(bed + 1) * P].fill(0);
            v.blocks[bed * P2..(bed + 1) * P2].fill(id::FELLSTONE);
            base = base.max(bed);
        }
        // The horizontal halo predicts a neighbour at this resolution. At
        // a transition it can hide the ends of cliffs, islands and trees
        // that the adjacent tile never sampled. Clear only the padding
        // bits, after lighting, so empty spans stay open. Below the base,
        // follow any exposed rim down to the last cut in the seabed.
        for y in 1..=CS {
            let rows = &mut w.opaque[y * P..(y + 1) * P];
            if y <= base && rows.iter().all(|row| row & PADDED_ROW == PADDED_ROW) {
                continue;
            }
            rows[0] = 0;
            rows[P - 1] = 0;
            for row in &mut rows[1..=CS] {
                *row &= CENTRE;
            }
        }
        build_faces(v, w, false, other);
        if crown {
            rime::draw(f, v, w, bottom);
        }
        let mut m = finish_mesh(v, w);
        if m.quads.is_empty() {
            continue;
        }
        let shift = f.level - ly;
        if shift > 0 {
            pack_far_layers(&mut m, sy, shift);
        }
        let section = sy >> shift;
        if let Some((last, previous)) = out.last_mut()
            && *last == section
        {
            join_far_layers(previous, m);
        } else {
            out.push((section, m));
        }
    }
    // Measure the packed geometry on the meshing worker, so uploading
    // a whole view doesn't have to scan millions of quads a second time.
    for (_, m) in &mut out {
        let (lo, hi) = measure_bounds(&m.quads);
        m.bounds_min = lo;
        m.bounds_max = hi;
        m.empty_y = [lo[1], 256 - hi[1]];
    }
    out
}

/// The GPU and the streamer's bounds still use cubic sections. Pack the
/// shorter storage layers into the existing eighth-voxel coordinates. Top
/// and bottom faces have their second axis along Z, so only move those.
fn pack_far_layers(m: &mut SectionMesh, sy: i32, shift: u32) {
    let base = (sy & ((1 << shift) - 1)) * 256;
    for q in &mut m.quads {
        let y = q.origin()[1];
        let start = (base + y) >> shift;
        q.a = (q.a & !(511 << 9)) | ((start + BIAS) as u32) << 9;
        if !matches!(q.face(), 2 | 3) {
            let end = (base + y + q.size().1 as i32) >> shift;
            q.b = (q.b & !(255 << 8)) | ((end - start).max(1) as u32 - 1) << 8;
        }
    }
}

/// Emit one mesh per renderer section, keeping all direction and blend
/// ranges contiguous even when an island shares a section with its shore.
fn join_far_layers(dst: &mut SectionMesh, src: SectionMesh) {
    let mut quads = Vec::with_capacity(dst.quads.len() + src.quads.len());
    for g in 0..GROUPS {
        let start = quads.len() as u32;
        for m in [&*dst, &src] {
            quads.extend_from_slice(&m.quads[m.start[g] as usize..m.start[g + 1] as usize]);
        }
        dst.start[g] = start;
    }
    dst.start[GROUPS] = quads.len() as u32;
    dst.quads = quads;
    dst.sunlit |= src.sunlit;
}

#[cfg(test)]
mod far_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(f: impl Fn(i32, i32, i32) -> u16) -> Volume {
        let mut v = Volume::default();
        for y in 0..P {
            for z in 0..P {
                for x in 0..P {
                    let b = f(x as i32 - 1, y as i32 - 1, z as i32 - 1);
                    v.blocks[pi(x, y, z)] = b;
                    v.light[pi(x, y, z)] = if reg().opaque(b) { 0 } else { 15 };
                }
            }
        }
        v
    }

    #[test]
    fn gathered_halo_matches_individual_samples_in_every_storage_format() {
        use std::sync::Arc;
        let mut blocks: [[_; SY]; 9] = std::array::from_fn(|_| std::array::from_fn(|_| Arc::new(Blocks::Uniform(id::AIR))));
        let mut lights: [[_; SY]; 9] = std::array::from_fn(|_| std::array::from_fn(|_| Arc::new(Light::Uniform(15))));
        for c in 0..9 {
            for s in 0..3 {
                let tag = c * 3 + s;
                let values: Vec<_> = (0..CS3).map(|i| (i + i / CS + i / CS2 + tag) as u16).collect();
                blocks[c][s] = Arc::new(match (c + s) % 3 {
                    0 => Blocks::Uniform(id::BASALT),
                    1 => Blocks::from_bytes(&values.iter().map(|&v| v as u8).collect::<Vec<_>>()),
                    _ => Blocks::from_states(&values),
                });
                lights[c][s] = Arc::new(match (c + s) % 3 {
                    0 => Light::Uniform(tag as u16),
                    1 => Light::from_cells(&values),
                    _ => Light::from_cells(&values.iter().map(|v| v & 15).collect::<Vec<_>>()),
                });
            }
        }
        let p = Patch { blocks: blocks.each_ref(), light: lights.each_ref() };
        let mut v = Volume::default();
        assert!(v.gather(&p, ColPos::new(-1, 2), 1));
        for y in 0..P {
            for z in 0..P {
                for x in 0..P {
                    let (wx, wy, wz) = (x + CS - 1, y + CS - 1, z + CS - 1);
                    let (c, s) = (wz / CS * 3 + wx / CS, wy / CS);
                    let i = vi(wx % CS, wy % CS, wz % CS);
                    let dst = pi(x, y, z);
                    assert_eq!(v.blocks[dst], blocks[c][s].get(i));
                    assert_eq!(v.light[dst], lights[c][s].get(i));
                }
            }
        }
    }

    /// Count unit faces covered by quads per direction, checking for overlap.
    fn coverage(m: &SectionMesh) -> [std::collections::HashSet<(i32, i32, i32)>; 6] {
        let mut out: [std::collections::HashSet<_>; 6] = Default::default();
        for g in 0..6 {
            for q in &m.quads[m.start[g] as usize..m.start[g + 1] as usize] {
                let o = q.origin();
                let (w, h) = q.size();
                for i in 0..w as i32 / 8 {
                    for j in 0..h as i32 / 8 {
                        let (x, y, z) = (o[0] / 8, o[1] / 8, o[2] / 8);
                        let c = match q.face() {
                            0 => (x - 1, y + j, z + i),
                            1 => (x, y + j, z + i),
                            2 => (x + i, y - 1, z + j),
                            3 => (x + i, y, z + j),
                            4 => (x + i, y + j, z - 1),
                            _ => (x + i, y + j, z),
                        };
                        assert!(out[g].insert(c), "face drawn twice");
                    }
                }
            }
        }
        out
    }

    #[test]
    fn greedy_mesh_covers_exactly_the_visible_faces() {
        let solid = |x: i32, y: i32, z: i32| mix(x, y, z, 3) % 5 < 2 || (y < 12 && !mix(x, y, z, 4).is_multiple_of(9));
        let v = volume(|x, y, z| if solid(x, y, z) { if x > 16 { id::MARBLE } else { id::BASALT } } else { 0 });
        let got = coverage(&mesh(&v));
        for (f, d) in FACE_DIR.iter().enumerate() {
            let mut want = std::collections::HashSet::new();
            for y in 0..32 {
                for z in 0..32 {
                    for x in 0..32 {
                        if solid(x, y, z) && !solid(x + d[0], y + d[1], z + d[2]) {
                            want.insert((x, y, z));
                        }
                    }
                }
            }
            assert_eq!(got[f], want, "face {f}");
        }
    }

    #[test]
    fn flat_ground_merges_into_one_quad() {
        let v = volume(|_, y, _| if y < 10 { id::FELLSTONE } else { 0 });
        let m = mesh(&v);
        assert_eq!(m.quads.len(), 1);
        assert_eq!(m.quads[0].size(), (256, 256));
        assert!(m.sunlit);
    }

    #[test]
    fn corners_darken_beside_walls() {
        let v = volume(|x, y, _| if y < 10 || (x < 5 && y < 14) { id::FELLSTONE } else { 0 });
        let m = mesh(&v);
        let tops: Vec<_> = m.quads.iter().filter(|q| q.face() == 2 && q.origin()[1] == 80).collect();
        // One strip along the wall, one large open area.
        assert_eq!(tops.len(), 2);
        assert!(tops.iter().any(|q| q.size() == (8, 256)));
    }

    #[test]
    fn near_row_shading_matches_individual_samples_through_the_halo() {
        let mut v = volume(|x, y, z| {
            let t = if y % 7 == 0 { z as u32 } else { mix(x, y, z, 42) };
            match t & 3 {
                0 => id::AIR,
                1 => id::LANTERN_LEAF,
                2 => with_meta(id::LANTERN_LOG, 2),
                _ => id::GLASS,
            }
        });
        for (i, l) in v.light.iter_mut().enumerate() {
            *l = mix(i as i32, 7, 9, 23) as u16;
        }
        WORK.with(|work| {
            let w = &mut *work.borrow_mut();
            classify(&v, w);
            for dv in [P, P2] {
                for d in 0..P {
                    for r in 1..=CS {
                        let (y, z) = if dv == P { (d, r) } else { (r, d) };
                        for u in 0..CS {
                            let f = pi(u + 1, y, z);
                            let got = shade_row(&v, (&w.opaque, &w.leaf), f, u, dv, 31);
                            let want = shade(&v, f, 1, dv, 31);
                            assert_eq!((got.mat, got.light), (want.mat, want.light), "at {u},{y},{z}, stride {dv}");
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn opaque_sides_hide_diagonal_light_but_leaves_pass_colour() {
        let mut v = Volume::default();
        let f = pi(1, 1, 1);
        v.light[f - 1 - P] = 0xF84C;
        v.blocks[f - 1] = id::BASALT;
        v.blocks[f - P] = id::BASALT;
        let closed = shade(&v, f, 1, P, 0);
        assert_eq!(closed.light, 0);
        assert_eq!(closed.mat >> 16 & 3, 0);
        v.blocks[f - P] = id::LANTERN_LEAF;
        let leafy = shade(&v, f, 1, P, 0);
        assert_eq!(leafy.light, 0x4213);
        assert_eq!(leafy.mat, closed.mat);
        v.far = true;
        v.light[f - P] = 15;
        let solid_leaves = shade(&v, f, 1, P, 0);
        assert_eq!(solid_leaves.light, closed.light);
        assert_eq!(solid_leaves.mat, closed.mat);
    }

    #[test]
    fn turf_flows_over_mixed_sward_steps_but_leaves_exposed_banks() {
        for (upper, lower) in [(id::HEATHER_SWARD, id::SUN_SWARD), (id::SUN_SWARD, id::ASH_SWARD)] {
            let mut v = volume(|x, y, z| match (x, y, z) {
                (10, 5, 10) => upper,
                (11, 4, 10) => lower,
                _ => id::AIR,
            });
            let side = |m: &SectionMesh, face| {
                m.quads.iter().find(|q| q.face() == face && q.origin()[1] == 40).unwrap().tex()
            };
            let near = mesh(&v);
            let top = reg().face_tex(upper, 2) as u32;
            assert_eq!(side(&near, 0), top);
            assert_eq!(side(&near, 1), reg().face_tex(upper, 1) as u32);
            v.far = true;
            assert_eq!(side(&mesh(&v), 1), top);
        }
    }

    #[test]
    fn fluids_and_glass_keep_separate_faces_across_reused_slices() {
        let v = volume(|x, y, z| match (x, y, z) {
            (0, 3, 0) => id::WATER,
            (31, 3, 0) => id::EMBERFLOW,
            (16, 3, 0) => id::GLASS,
            (15, 3, 16) => id::DUSK_LEAF,
            (31, 4, 31) => with_meta(id::LANTERN_LOG, 1),
            _ => id::AIR,
        });
        let m = mesh(&v);
        let count = |g: usize, b, face| {
            m.quads[m.start[g] as usize..m.start[g + 1] as usize].iter()
                .filter(|q| q.face() == face && q.tex() == reg().face_tex(b, face as usize) as u32)
                .count()
        };
        for f in 0..6 {
            assert_eq!(count(G_BLEND, id::GLASS, f), 1);
            assert_eq!(count(G_BLEND, id::WATER, f), 1);
            assert_eq!(count(f as usize, id::EMBERFLOW, f), 1);
            assert_eq!(count(G_CUTOUT, id::DUSK_LEAF, f), 1);
            assert_eq!(count(f as usize, with_meta(id::LANTERN_LOG, 1), f), 1);
        }
        let empty = mesh(&Volume::default());
        assert!(empty.quads.is_empty());
        assert_eq!(mesh(&v).quads, m.quads);
    }

    #[test]
    fn far_roof_spans_sections_and_both_ends_of_a_row() {
        let mut f = FarColumn { rime: Vec::new(), level: 2, layer_level: 2, sy0: -1, sections: 2, wall: 0, blocks: vec![0; (CS * 2 + 2) * P2] };
        for x in [1, 16, 32] {
            f.blocks[pi(x, 2, 1)] = id::FELLSTONE as u8;
        }
        f.blocks[pi(1, CS + 1, 1)] = id::LANTERN_LEAF as u8;
        f.blocks[pi(32, CS + 3, 1)] = id::BASALT as u8;
        let sections = mesh_far(&f);
        let (sy, bottom) = &sections[1];
        assert_eq!(*sy, -1);
        let tops = &bottom.quads[bottom.start[2] as usize..bottom.start[3] as usize];
        assert_eq!(tops.len(), 3);
        for (q, light) in tops.iter().zip([10, 15, 10]) {
            assert_eq!(q.light, [light | light << 16; 2]);
        }
    }


    #[test]
    fn visibility_matches_independent_cell_flood() {
        fn reference(open: [u64; 8]) -> Links {
            let mut seen = [false; 512];
            let mut links = Links::default();
            for seed in 0..512 {
                if seen[seed] || open[seed / 64] >> (seed % 64) & 1 == 0 { continue; }
                let mut todo = vec![seed];
                seen[seed] = true;
                let mut faces = 0u8;
                while let Some(i) = todo.pop() {
                    let (x, z, y) = ((i & 7) as i32, ((i >> 3) & 7) as i32, (i >> 6) as i32);
                    for (face, (dx, dy, dz)) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)].into_iter().enumerate() {
                        let (x, y, z) = (x + dx, y + dy, z + dz);
                        if !((0..8).contains(&x) && (0..8).contains(&y) && (0..8).contains(&z)) {
                            faces |= 1 << face;
                        } else {
                            let j = ((y * 8 + z) * 8 + x) as usize;
                            if !seen[j] && open[j / 64] >> (j % 64) & 1 != 0 {
                                seen[j] = true;
                                todo.push(j);
                            }
                        }
                    }
                }
                links.join(faces);
            }
            links
        }
        let mut state = 0xe7fb_16a9u32;
        for i in 0..768 {
            let threshold = (i % 33) as u32;
            let open = std::array::from_fn(|_| (0..64).fold(0, |row, x| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                row | (u64::from(state >> 27 < threshold) << x)
            }));
            assert_eq!(connected_faces(open), reference(open), "lattice {i}");
        }
    }

    #[test]
    fn links_see_through_tunnels_only() {
        let v = volume(|x, y, z| if (8..12).contains(&y) && (8..12).contains(&z) { 0 } else { (x >= -1) as u16 * id::FELLSTONE });
        let l = mesh(&v).links;
        assert!(l.joined(0, 1) && l.joined(1, 0));
        assert!(!l.joined(0, 2) && !l.joined(4, 5));
        assert_eq!(mesh(&volume(|_, _, _| 0)).links, Links::ALL);
    }
}
