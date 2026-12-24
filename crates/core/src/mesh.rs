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
    /// Which pairs of section faces are joined by open space.
    pub links: Links,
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
    /// Skip corner shading so faces merge further. For land too distant for
    /// single corners to show.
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
                p.light[c + 1][sy].copy_row(start, &mut self.light[row + 1..row + 33]);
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
    slices: Vec<[u32; 32]>,
}

thread_local! {
    static WORK: RefCell<Work> = RefCell::new(Work {
        out: Default::default(),
        keys: vec![Key::default(); CS2],
        opaque: vec![0; P2],
        leaf: vec![0; P2],
        other: vec![0; P2],
        slices: vec![[0; 32]; 32],
    });
}

/// Bits 1..=32 of a padded row: the section itself.
const CENTRE: u64 = ((1 << 33) - 1) & !1;

/// Build the mesh for a gathered volume.
pub fn mesh(v: &Volume) -> SectionMesh {
    WORK.with(|w| mesh_in(v, &mut w.borrow_mut()))
}

fn mesh_in(v: &Volume, w: &mut Work) -> SectionMesh {
    let r = reg();
    let flags = &r.flags;
    for g in &mut w.out {
        g.clear();
    }
    let blocks: &[u16; P3] = v.blocks[..].try_into().unwrap();
    let solid_mask = if v.far { F_OPAQUE | F_LEAVES } else { F_OPAQUE };
    let mut any_leaf = false;
    let mut any_other = false;
    for (i, row) in blocks.chunks_exact(P).enumerate() {
        let first = row[0];
        let mut diff = 0;
        for &b in row {
            diff |= b ^ first;
        }
        let (mut o, mut l, mut x) = (0u64, 0u64, 0u64);
        if diff == 0 {
            let f = flags[id_of(first) as usize];
            if f & solid_mask != 0 {
                o = !0;
            } else if f & F_LEAVES != 0 {
                l = !0;
            } else if f & F_AIR == 0 {
                x = !0;
            }
        } else {
            for (k, &b) in row.iter().enumerate() {
                let f = flags[id_of(b) as usize];
                o |= ((f & solid_mask != 0) as u64) << k;
                l |= ((f & F_LEAVES != 0) as u64) << k;
                x |= ((f & (F_AIR | F_OPAQUE | F_LEAVES) == 0) as u64) << k;
            }
            if v.far {
                l = 0;
            }
        }
        w.opaque[i] = o;
        w.leaf[i] = l;
        w.other[i] = x;
        any_leaf |= l & CENTRE != 0;
        any_other |= x & CENTRE != 0;
    }

    for face in 0..6 {
        faces(v, w, face, false);
        if any_leaf {
            faces(v, w, face, true);
        }
    }
    if any_leaf {
        puffs(v, w);
    }
    if any_other {
        others(v, w);
    }

    let links = links(&w.opaque);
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
    SectionMesh { quads, start, sunlit, links }
}

/// Cull one direction, then merge each slice.
fn faces(v: &Volume, w: &mut Work, face: usize, leaves: bool) {
    let own = if leaves { &w.leaf } else { &w.opaque };
    let hidden = |i: usize| w.opaque[i] | if leaves { w.leaf[i] } else { 0 };
    let slices = &mut w.slices;
    let mut used = 0u32;
    for s in slices.iter_mut() {
        *s = [0; 32];
    }
    for y in 0..CS {
        for z in 0..CS {
            let i = (y + 1) * P + z + 1;
            let o = own[i];
            if o & CENTRE == 0 {
                continue;
            }
            let vis = match face {
                0 => o & !(hidden(i) >> 1),
                1 => o & !(hidden(i) << 1),
                2 => o & !hidden(i + P),
                3 => o & !hidden(i - P),
                4 => o & !hidden(i + 1),
                _ => o & !hidden(i - 1),
            };
            let bits = (vis >> 1) as u32;
            if bits == 0 {
                continue;
            }
            match face {
                0 | 1 => {
                    let mut b = bits;
                    used |= bits;
                    while b != 0 {
                        let x = b.trailing_zeros() as usize;
                        b &= b - 1;
                        slices[x][y] |= 1 << z;
                    }
                }
                2 | 3 => {
                    slices[y][z] = bits;
                    used |= 1 << y;
                }
                _ => {
                    slices[z][y] = bits;
                    used |= 1 << z;
                }
            }
        }
    }
    let group = if leaves { G_CUTOUT } else { face };
    while used != 0 {
        let d = used.trailing_zeros() as usize;
        used &= used - 1;
        let rows = slices[d];
        let side = face != 2 && face != 3;
        merge(v, &mut w.keys, &mut w.out[group], face, d, rows, 0, |b, front| {
            // Where turf steps down one block at a time, let it flow over the
            // edge instead of showing a stripe of soil on every step.
            let turf = side && (id::SUN_SWARD..=id::SNOW_SWARD).contains(&b);
            if turf && (v.far || (id::SUN_SWARD..=id::SNOW_SWARD).contains(&v.blocks[front - P2])) {
                return reg().tex[b as usize][2] as u32;
            }
            reg().face_tex(b, face) as u32
        });
    }
}

/// Greedy merge of one 32×32 slice. `sink` lowers top faces, in eighths.
#[inline]
#[allow(clippy::too_many_arguments)]
fn merge(
    v: &Volume,
    keys: &mut [Key],
    out: &mut Vec<Quad>,
    face: usize,
    d: usize,
    mut rows: [u32; 32],
    sink: i32,
    tex: impl Fn(u16, usize) -> u32,
) {
    let (du, dv, dn) = AXES[face];
    // Index of the cell at (u, v) = (0, 0) in this slice.
    let base = match face {
        0 | 1 => pi(d + 1, 1, 1),
        2 | 3 => pi(1, d + 1, 1),
        _ => pi(1, 1, d + 1),
    };
    for (vv, &row) in rows.iter().enumerate() {
        let mut b = row;
        while b != 0 {
            let u = b.trailing_zeros() as usize;
            b &= b - 1;
            let i = base + u * du + vv * dv;
            let front = (i as isize + dn) as usize;
            keys[vv * CS + u] = shade(v, front, du, dv, tex(v.blocks[i], front));
        }
    }
    for vv in 0..CS {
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
            out.push(Quad::new(
                x,
                y,
                z,
                wd as i32 * 8,
                ht as i32 * 8,
                face as u32,
                k.mat & 0xFFFF,
                k.mat >> 16,
                [l as u16, (l >> 16) as u16, (l >> 32) as u16, (l >> 48) as u16],
            ));
        }
    }
}

/// Corner occlusion and smooth light for a face looking into cell `f`.
#[inline(always)]
fn shade(v: &Volume, f: usize, du: usize, dv: usize, tex: u32) -> Key {
    if v.plain {
        let l = v.light[f] as u64;
        return Key { mat: tex | 0xFF << 16, light: l | l << 16 | l << 32 | l << 48 };
    }
    let flags = &reg().flags;
    let occ = |p: usize| flags[(v.blocks[p] & ID_MASK) as usize] & F_OCCLUDES != 0;
    let opq = |p: usize| flags[(v.blocks[p] & ID_MASK) as usize] & F_OPAQUE != 0;
    let n = [f - du - dv, f - dv, f + du - dv, f - du, f + du, f - du + dv, f + dv, f + du + dv];
    let mut bits = 0u32;
    let own = v.light[f];
    let mut diff = 0u16;
    for (k, &p) in n.iter().enumerate() {
        bits |= (occ(p) as u32) << k;
        diff |= v.light[p] ^ own;
    }
    if bits == 0 && diff == 0 {
        let l = own as u64;
        return Key { mat: tex | 0xFF << 16, light: l | l << 16 | l << 32 | l << 48 };
    }
    // Corner order: (u-, v-), (u+, v-), (u-, v+), (u+, v+)
    const C: [(usize, usize, usize); 4] = [(3, 1, 0), (4, 1, 2), (3, 6, 5), (4, 6, 7)];
    let mut ao = 0u32;
    let mut light = 0u64;
    let e0 = spread(own);
    for (c, &(a, b, d)) in C.iter().enumerate() {
        let (sa, sb, sd) = (bits >> a & 1, bits >> b & 1, bits >> d & 1);
        let shade = if sa & sb != 0 { 0 } else { 3 - (sa + sb + sd) };
        ao |= shade << (c * 2);
        // Average the open cells around the corner. Blocked cells count as the
        // face's own cell so walls never bleed darkness onto lit ground.
        let (oa, ob) = (opq(n[a]), opq(n[b]));
        let ea = if oa { e0 } else { spread(v.light[n[a]]) };
        let eb = if ob { e0 } else { spread(v.light[n[b]]) };
        let ed = if (oa && ob) || opq(n[d]) { e0 } else { spread(v.light[n[d]]) };
        let sum = e0 + ea + eb + ed + 0x0202_0202;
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
    let mut calm = [[0u32; 32]; 32];
    let mut calm_used = 0u32;
    let mut glass = vec![[0u32; 32]; 0];
    let mut glass_used = [0u32; 6];
    for y in 0..CS {
        for z in 0..CS {
            let mut b = ((w.other[(y + 1) * P + z + 1] & CENTRE) >> 1) as u32;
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
                        if !covered && !r.opaque(above) {
                            let calm_here = meta_of(s) == 0
                                && [0, 1, 4, 5].iter().all(|&f| {
                                    let n = near(f);
                                    fluid_in(n) != Some(i) || meta_of(n) == 0 || submerged(id_of(n))
                                });
                            if calm_here || v.far {
                                calm[y][z] |= 1 << x;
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
                            if fluid_in(n) == Some(i) || r.opaque(n) || (v.far && r.flags(n) & F_AIR == 0) {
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
                        if glass.is_empty() {
                            glass = vec![[0u32; 32]; 32 * 6];
                        }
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
                            glass[f * 32 + d][vv] |= 1 << uu;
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
                        let wild = (id::SUN_GRASS..=id::FROST_TUFT).contains(&i);
                        let (jx, jz, ht) = if wild {
                            ((h & 3) as i32 - 1, (h >> 2 & 3) as i32 - 1, 6 + (h >> 4 & 3) as i32)
                        } else {
                            (0, 0, 8)
                        };
                        for f in 6..8 {
                            w.out[G_FOLIAGE].push(Quad::new(x8 + jx, y8, z8 + jz, 8, ht, f, t, 0xFF, [l; 4]));
                        }
                        if submerged(i) && fluid_in(near(2)) != Some(id::WATER) && !r.opaque(near(2)) {
                            calm[y][z] |= 1 << x;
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
        let sink = if v.far { 0 } else { 1 };
        // Water and emberflow never share a slice in practice; split if they do.
        for (fluid, g) in [(id::WATER, G_BLEND), (id::EMBERFLOW, 2)] {
            let mut rows = calm[y];
            for (z, row) in rows.iter_mut().enumerate() {
                let mut b = *row;
                while b != 0 {
                    let x = b.trailing_zeros() as usize;
                    b &= b - 1;
                    if fluid_in(v.blocks[pi(x + 1, y + 1, z + 1)]) != Some(fluid) {
                        *row &= !(1 << x);
                    }
                }
            }
            if rows.iter().all(|&r| r == 0) {
                continue;
            }
            let tex = r.tex[fluid as usize][0] as u32;
            let from = w.out[g].len();
            merge(v, &mut w.keys, &mut w.out[g], 2, y, rows, sink, |_, _| tex);
            // Shading bits mean "corner drop" on fluids: calm water has none.
            for q in &mut w.out[g][from..] {
                q.a &= 0x3FFF_FFFF;
                q.b &= 0x03FF_FFFF;
            }
        }
    }
    for f in 0..6 {
        let mut used = glass_used[f];
        while used != 0 {
            let d = used.trailing_zeros() as usize;
            used &= used - 1;
            merge(v, &mut w.keys, &mut w.out[G_BLEND], f, d, glass[f * 32 + d], 0, |b, _| r.face_tex(b, f) as u32);
        }
    }
}

/// Conservative face-to-face visibility on a grid of 4³ cells.
fn links(opaque: &[u64]) -> Links {
    let mut open = [0u8; 64];
    let mut all_open = true;
    let mut none_open = true;
    for cy in 0..8 {
        for cz in 0..8 {
            let mut full = !0u64;
            for y in 0..4 {
                for z in 0..4 {
                    full &= opaque[(cy * 4 + y + 1) * P + cz * 4 + z + 1];
                }
            }
            let full = (full >> 1) as u32;
            let mut bits = 0u8;
            for cx in 0..8 {
                bits |= ((full >> (cx * 4) & 15 != 15) as u8) << cx;
            }
            open[cy * 8 + cz] = bits;
            all_open &= bits == 0xFF;
            none_open &= bits == 0;
        }
    }
    if all_open {
        return Links::ALL;
    }
    let mut out = Links::default();
    if none_open {
        return out;
    }
    let mut stack = [0u16; 512];
    for start in 0..512usize {
        let (row, x) = (start >> 3, start & 7);
        if open[row] >> x & 1 == 0 {
            continue;
        }
        let mut faces = 0u8;
        let mut n = 1;
        stack[0] = start as u16;
        open[row] &= !(1 << x);
        while n > 0 {
            n -= 1;
            let c = stack[n] as usize;
            let (cx, cz, cy) = (c & 7, c >> 3 & 7, c >> 6);
            faces |= ((cx == 7) as u8) | ((cx == 0) as u8) << 1 | ((cy == 7) as u8) << 2 | ((cy == 0) as u8) << 3 | ((cz == 7) as u8) << 4 | ((cz == 0) as u8) << 5;
            let mut go = |ok: bool, t: usize| {
                if ok && open[t >> 3] >> (t & 7) & 1 != 0 {
                    open[t >> 3] &= !(1 << (t & 7));
                    stack[n] = t as u16;
                    n += 1;
                }
            };
            go(cx < 7, c + 1);
            go(cx > 0, c.wrapping_sub(1));
            go(cz < 7, c + 8);
            go(cz > 0, c.wrapping_sub(8));
            go(cy < 7, c + 64);
            go(cy > 0, c.wrapping_sub(64));
        }
        out.join(faces);
    }
    out
}

/// Mesh every section of a distant column. Returns coarse section index and mesh.
pub fn mesh_far(f: &FarColumn) -> Vec<(i32, SectionMesh)> {
    thread_local!(static VOL: RefCell<Volume> = RefCell::new(Volume::default()));
    VOL.with(|v| {
        let v = &mut *v.borrow_mut();
        let mut out = Vec::with_capacity(f.sections);
        // Cells with something overhead get a soft shade; open cells full sun.
        let mut roof = [false; P2];
        for i in (0..f.sections).rev() {
            v.from_far(f, i);
            let flags = &reg().flags;
            for y in (0..P).rev() {
                for c in 0..P2 {
                    let k = y * P2 + c;
                    v.light[k] = if roof[c] { 10 } else { 15 };
                    // The padding layers overlap the next section, so only
                    // interior layers may change the roof.
                    if y > 0 && y < P - 1 && flags[v.blocks[k] as usize & 1023] & (F_OPAQUE | F_LEAVES) != 0 {
                        roof[c] = true;
                    }
                }
            }
            let m = mesh(v);
            if !m.quads.is_empty() {
                out.push((f.sy0 + i as i32, m));
            }
        }
        out
    })
}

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
        let solid = |x: i32, y: i32, z: i32| mix(x, y, z, 3) % 5 < 2 || (y < 12 && mix(x, y, z, 4) % 9 != 0);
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
    fn links_see_through_tunnels_only() {
        let v = volume(|x, y, z| if (8..12).contains(&y) && (8..12).contains(&z) { 0 } else { (x >= -1) as u16 * id::FELLSTONE });
        let l = mesh(&v).links;
        assert!(l.joined(0, 1) && l.joined(1, 0));
        assert!(!l.joined(0, 2) && !l.joined(4, 5));
        assert_eq!(mesh(&volume(|_, _, _| 0)).links, Links::ALL);
    }
}
