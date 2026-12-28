//! Voxel storage. The world is made of 32³ sections stacked into columns.

use crate::block::{self, State};
use std::sync::Arc;

pub const CS: usize = 32;
pub const CS2: usize = CS * CS;
pub const CS3: usize = CS * CS * CS;
/// Lowest section index.
pub const SY_MIN: i32 = -6;
/// Sections per column.
pub const SY: usize = 20;
/// Lowest and one-past-highest block.
pub const Y_MIN: i32 = SY_MIN * CS as i32;
pub const Y_MAX: i32 = Y_MIN + (SY * CS) as i32;
pub const HEIGHT: usize = SY * CS;
/// Water fills everything below this level.
pub const SEA: i32 = 0;

/// Index inside a section: x fastest, then z, then y.
#[inline(always)]
pub const fn vi(x: usize, y: usize, z: usize) -> usize {
    y << 10 | z << 5 | x
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct ColPos {
    pub x: i32,
    pub z: i32,
}

impl ColPos {
    pub const fn new(x: i32, z: i32) -> Self {
        ColPos { x, z }
    }
    pub fn of_block(x: i32, z: i32) -> Self {
        ColPos { x: x >> 5, z: z >> 5 }
    }
    pub fn offset(self, dx: i32, dz: i32) -> Self {
        ColPos { x: self.x + dx, z: self.z + dz }
    }
}

/// Section index of a block height, or `None` outside the world.
#[inline(always)]
pub fn section_of(y: i32) -> Option<usize> {
    let s = (y >> 5) - SY_MIN;
    if (0..SY as i32).contains(&s) { Some(s as usize) } else { None }
}

/// Block data for one section.
#[derive(Clone)]
pub enum Blocks {
    /// Every voxel is the same.
    Uniform(State),
    /// Every voxel is a plain block with id below 256.
    Byte(Box<[u8; CS3]>),
    Wide(Box<[u16; CS3]>),
}

/// Allocate a boxed array without going through the stack.
pub fn boxed<T: bytemuck::Zeroable, const N: usize>() -> Box<[T; N]> {
    let v: Vec<T> = (0..N).map(|_| T::zeroed()).collect();
    match v.into_boxed_slice().try_into() {
        Ok(b) => b,
        Err(_) => unreachable!(),
    }
}

impl Blocks {
    #[inline(always)]
    pub fn get(&self, i: usize) -> State {
        match self {
            Blocks::Uniform(s) => *s,
            Blocks::Byte(b) => b[i & (CS3 - 1)] as u16,
            Blocks::Wide(b) => b[i & (CS3 - 1)],
        }
    }

    /// Write one voxel, widening the storage if the state needs it.
    pub fn set(&mut self, i: usize, s: State) {
        match self {
            Blocks::Uniform(u) => {
                let u = *u;
                if u == s {
                    return;
                }
                if u < 256 && s < 256 {
                    let mut b: Box<[u8; CS3]> = boxed();
                    b.fill(u as u8);
                    b[i] = s as u8;
                    *self = Blocks::Byte(b);
                } else {
                    let mut b: Box<[u16; CS3]> = boxed();
                    b.fill(u);
                    b[i] = s;
                    *self = Blocks::Wide(b);
                }
            }
            Blocks::Byte(b) => {
                if s < 256 {
                    b[i] = s as u8;
                } else {
                    let mut w: Box<[u16; CS3]> = boxed();
                    for (d, &v) in w.iter_mut().zip(b.iter()) {
                        *d = v as u16;
                    }
                    w[i] = s;
                    *self = Blocks::Wide(w);
                }
            }
            Blocks::Wide(b) => b[i] = s,
        }
    }

    pub fn from_bytes(src: &[u8]) -> Blocks {
        debug_assert_eq!(src.len(), CS3);
        if is_uniform(src) {
            return Blocks::Uniform(src[0] as u16);
        }
        let mut b: Box<[u8; CS3]> = boxed();
        b.copy_from_slice(src);
        Blocks::Byte(b)
    }

    /// Smallest representation of arbitrary states.
    pub fn from_states(src: &[u16]) -> Blocks {
        debug_assert_eq!(src.len(), CS3);
        let first = src[0];
        if src.iter().all(|&s| s == first) {
            return Blocks::Uniform(first);
        }
        if src.iter().all(|&s| s < 256) {
            let mut b: Box<[u8; CS3]> = boxed();
            for (d, &s) in b.iter_mut().zip(src) {
                *d = s as u8;
            }
            return Blocks::Byte(b);
        }
        let mut b: Box<[u16; CS3]> = boxed();
        b.copy_from_slice(src);
        Blocks::Wide(b)
    }

    /// Copy a run of `n` voxels along x into `out`.
    #[inline(always)]
    pub fn copy_row(&self, start: usize, out: &mut [u16]) {
        match self {
            Blocks::Uniform(s) => out.fill(*s),
            Blocks::Byte(b) => {
                for (d, &v) in out.iter_mut().zip(&b[start..]) {
                    *d = v as u16;
                }
            }
            Blocks::Wide(b) => {
                let n = out.len();
                out.copy_from_slice(&b[start..start + n]);
            }
        }
    }

    pub fn uniform(&self) -> Option<State> {
        if let Blocks::Uniform(s) = self { Some(*s) } else { None }
    }

    pub fn heap_bytes(&self) -> usize {
        match self {
            Blocks::Uniform(_) => 0,
            Blocks::Byte(_) => CS3,
            Blocks::Wide(_) => CS3 * 2,
        }
    }
}

/// Whole-slice equality check that vectorises.
pub fn is_uniform(src: &[u8]) -> bool {
    let first = src[0];
    src.chunks(256).all(|c| c.iter().fold(0u8, |a, &v| a | (v ^ first)) == 0)
}

/// Light for one section. A light cell is `sun | r << 4 | g << 8 | b << 12`.
#[derive(Clone)]
pub enum Light {
    Uniform(u16),
    /// Skylight only, two voxels per byte.
    Sun(Box<[u8; CS3 / 2]>),
    Full(Box<[u16; CS3]>),
}

impl Light {
    #[inline(always)]
    pub fn get(&self, i: usize) -> u16 {
        let i = i & (CS3 - 1);
        match self {
            Light::Uniform(v) => *v,
            Light::Sun(b) => (b[i >> 1] >> ((i & 1) * 4) & 15) as u16,
            Light::Full(b) => b[i],
        }
    }

    pub fn set(&mut self, i: usize, v: u16) {
        match self {
            Light::Uniform(u) if *u == v => {}
            // A skylight-only edit does not need a 64 KiB colour section.
            Light::Uniform(u) if *u < 16 && v < 16 => {
                let both = (*u as u8) * 0x11;
                let mut b: Box<[u8; CS3 / 2]> = boxed();
                b.fill(both);
                let sh = (i & 1) * 4;
                b[i >> 1] = (both & !(15 << sh)) | (v as u8) << sh;
                *self = Light::Sun(b);
            }
            Light::Full(b) => b[i] = v,
            Light::Sun(b) if v < 16 => {
                let sh = (i & 1) * 4;
                b[i >> 1] = b[i >> 1] & !(15 << sh) | (v as u8) << sh;
            }
            _ => {
                let mut w: Box<[u16; CS3]> = boxed();
                match self {
                    Light::Uniform(old) => w.fill(*old),
                    Light::Sun(packed) => {
                        for (pair, &p) in w.as_chunks_mut::<2>().0.iter_mut().zip(packed.iter()) {
                            *pair = [(p & 15) as u16, (p >> 4) as u16];
                        }
                    }
                    Light::Full(_) => unreachable!(),
                }
                w[i] = v;
                *self = Light::Full(w);
            }
        }
    }

    pub fn from_cells(src: &[u16]) -> Light {
        debug_assert_eq!(src.len(), CS3);
        let first = src[0];
        let mut diff = 0u16;
        let mut any = 0u16;
        for &v in src {
            diff |= v ^ first;
            any |= v;
        }
        if diff == 0 {
            return Light::Uniform(first);
        }
        if any < 16 {
            let mut b: Box<[u8; CS3 / 2]> = boxed();
            for (d, p) in b.iter_mut().zip(src.as_chunks::<2>().0) {
                *d = p[0] as u8 | (p[1] as u8) << 4;
            }
            return Light::Sun(b);
        }
        let mut b: Box<[u16; CS3]> = boxed();
        b.copy_from_slice(src);
        Light::Full(b)
    }

    #[inline(always)]
    pub fn copy_row(&self, start: usize, out: &mut [u16]) {
        match self {
            Light::Uniform(v) => out.fill(*v),
            Light::Sun(b) => {
                for (k, d) in out.iter_mut().enumerate() {
                    let i = start + k;
                    *d = (b[i >> 1] >> ((i & 1) * 4) & 15) as u16;
                }
            }
            Light::Full(b) => {
                let n = out.len();
                out.copy_from_slice(&b[start..start + n]);
            }
        }
    }

    pub fn heap_bytes(&self) -> usize {
        match self {
            Light::Uniform(_) => 0,
            Light::Sun(_) => CS3 / 2,
            Light::Full(_) => CS3 * 2,
        }
    }
}

/// Everything known about a 32×32 column of the world.
#[derive(Clone)]
pub struct Column {
    pub pos: ColPos,
    pub blocks: [Arc<Blocks>; SY],
    /// First cell with an unobstructed view of the sky, per (z, x).
    pub sky: Arc<[i16; CS2]>,
    pub biome: Arc<[u8; CS2]>,
    /// Every (x, z) is solid ground at least up to here, so nothing behind and
    /// below can be seen past this column.
    pub wall: i16,
    /// Glowing blocks as packed local positions, used for the first light pass.
    pub glow: Arc<Vec<u32>>,
    /// Open air beneath a floating isle, as (floor, roof) per (z, x). Daylight
    /// reaches it from the sides, so it is dim instead of dark. Empty ranges
    /// have floor >= roof; most columns have none at all.
    pub shade: Option<Arc<[[i16; 2]; CS2]>>,
}

/// Skylight level in the open air under a floating isle.
pub const SHADE: u16 = 11;

/// Pack a column-local position: x, z in 5 bits, height above the floor in 10.
#[inline(always)]
pub const fn pack_local(x: usize, y: i32, z: usize) -> u32 {
    x as u32 | (z as u32) << 5 | ((y - Y_MIN) as u32) << 10
}
#[inline(always)]
pub const fn unpack_local(p: u32) -> (usize, i32, usize) {
    ((p & 31) as usize, (p >> 10) as i32 + Y_MIN, (p >> 5 & 31) as usize)
}

impl Column {
    #[inline]
    pub fn get(&self, x: usize, y: i32, z: usize) -> State {
        match section_of(y) {
            Some(s) => self.blocks[s].get(vi(x, (y & 31) as usize, z)),
            None => {
                if y < Y_MIN {
                    block::id::UNDERBONE
                } else {
                    block::id::AIR
                }
            }
        }
    }

    /// Skylight a cell receives directly, before any spreading.
    #[inline(always)]
    pub fn source(&self, x: usize, y: i32, z: usize) -> u16 {
        let i = z * CS + x;
        if y >= self.sky[i] as i32 {
            return 15;
        }
        match &self.shade {
            Some(s) if y >= s[i][0] as i32 && y < s[i][1] as i32 => SHADE,
            _ => 0,
        }
    }

    /// Recompute the sky map entry for one (x, z) by scanning down.
    pub fn scan_sky(&self, x: usize, z: usize) -> i16 {
        let r = block::reg();
        for s in (0..SY).rev() {
            match &*self.blocks[s] {
                Blocks::Uniform(u) if r.absorb[block::id_of(*u) as usize] == 0 => continue,
                b => {
                    for y in (0..CS).rev() {
                        if r.absorb[block::id_of(b.get(vi(x, y, z))) as usize] != 0 {
                            return (Y_MIN + (s * CS + y) as i32 + 1) as i16;
                        }
                    }
                }
            }
        }
        Y_MIN as i16
    }

    pub fn heap_bytes(&self) -> usize {
        self.blocks.iter().map(|b| b.heap_bytes()).sum::<usize>() + CS2 * 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_widens_without_losing_data() {
        let mut b = Blocks::Uniform(0);
        b.set(5, 7);
        assert!(matches!(b, Blocks::Byte(_)));
        b.set(9, block::with_meta(3, 2));
        assert!(matches!(b, Blocks::Wide(_)));
        assert_eq!((b.get(5), b.get(9), b.get(10)), (7, block::with_meta(3, 2), 0));
    }

    #[test]
    fn light_round_trips() {
        let mut l = Light::Uniform(15);
        l.set(100, 3);
        l.set(101, 0x1234);
        assert_eq!((l.get(99), l.get(100), l.get(101)), (15, 3, 0x1234));
        let cells: Vec<u16> = (0..CS3).map(|i| (i % 16) as u16).collect();
        let l = Light::from_cells(&cells);
        assert!(matches!(l, Light::Sun(_)));
        assert!((0..CS3).all(|i| l.get(i) == cells[i]));
        let mut row = [0u16; 32];
        l.copy_row(64, &mut row);
        assert_eq!(&row[..], &cells[64..96]);
    }

    #[test]
    fn sunlight_edits_stay_packed_until_any_colour_appears() {
        let mut light = Light::Uniform(15);
        for (i, v) in [(0, 0), (1, 7), (CS3 - 1, 3)] {
            light.set(i, v);
        }
        assert_eq!(light.heap_bytes(), CS3 / 2);
        light.set(17, 0xf12a);
        for i in 0..CS3 {
            let expected = match i { 0 => 0, 1 => 7, 17 => 0xf12a, j if j == CS3 - 1 => 3, _ => 15 };
            assert_eq!(light.get(i), expected);
        }
    }

    #[test]
    fn local_positions_pack() {
        for p in [(0, Y_MIN, 0), (31, Y_MAX - 1, 31), (5, 0, 17)] {
            assert_eq!(unpack_local(pack_local(p.0, p.1, p.2)), p);
        }
    }
}
