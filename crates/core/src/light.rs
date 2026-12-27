//! Skylight and coloured block light.
//!
//! The first pass for a column depends only on the 3×3 columns around it,
//! because light travels at most fifteen blocks. That makes it a pure function
//! that workers can run in any order. Edits afterwards update light in place.

use crate::block::{self, State, id_of, reg};
use crate::chunk::*;
use std::cell::RefCell;
use std::sync::Arc;

/// Fully lit by the sky, no block light.
pub const SUN: u16 = 15;

const D: usize = 64;
const M: usize = 16;

/// Low bit of every nonzero light channel.
#[inline(always)]
fn active(l: u16) -> u16 {
    (l | l >> 1 | l >> 2 | l >> 3) & 0x1111
}

/// Subtract `loss` from every nibble, stopping at zero.
#[inline(always)]
pub fn dim(l: u16, loss: u8) -> u16 {
    if loss <= 1 {
        return l - active(l);
    }
    let s = loss as u16;
    let f = |sh: u16| (l >> sh & 15).saturating_sub(s) << sh;
    f(0) | f(4) | f(8) | f(12)
}

/// Per-nibble maximum.
#[inline(always)]
pub fn brighter(a: u16, b: u16) -> u16 {
    let m = |mask: u16| (a & mask).max(b & mask);
    m(0xF) | m(0xF0) | m(0xF00) | m(0xF000)
}

struct Scratch {
    sun: Vec<u8>,
    glow: Vec<u16>,
    queue: Vec<u32>,
    cells: Vec<u16>,
    shade: Vec<[i32; 2]>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch {
        sun: vec![0; D * D * HEIGHT],
        glow: vec![0; D * D * HEIGHT],
        queue: Vec::new(),
        cells: vec![0; CS3],
        shade: vec![[0; 2]; D * D],
    });
}

#[derive(Clone, Copy)]
enum Sec<'a> {
    Uniform(u8),
    Byte(&'a [u8; CS3]),
    Wide(&'a [u16; CS3]),
}

/// Light loss lookup over the 64×64 neighbourhood.
struct Field<'a> {
    secs: [Sec<'a>; 9 * SY],
    absorb: &'static [u8; block::MAX_BLOCKS],
}

impl<'a> Field<'a> {
    fn new(cols: &[&'a Column; 9]) -> Self {
        let absorb = &*reg().absorb;
        let mut secs = [Sec::Uniform(0); 9 * SY];
        for (c, dst) in cols.iter().zip(secs.as_chunks_mut::<SY>().0) {
            for (s, slot) in c.blocks.iter().zip(dst) {
                *slot = match &**s {
                    Blocks::Uniform(u) => Sec::Uniform(absorb[id_of(*u) as usize]),
                    Blocks::Byte(b) => Sec::Byte(b),
                    Blocks::Wide(b) => Sec::Wide(b),
                };
            }
        }
        Field { secs, absorb }
    }
    /// `i` indexes the 64×64×HEIGHT domain.
    #[inline(always)]
    fn loss(&self, i: usize) -> u8 {
        let (x, z, y) = ((i & 63) + 16, (i >> 6 & 63) + 16, i >> 12);
        let c = (z >> 5) * 3 + (x >> 5);
        let v = vi(x & 31, y & 31, z & 31);
        match self.secs[c * SY + (y >> 5)] {
            Sec::Uniform(a) => a,
            Sec::Byte(b) => self.absorb[b[v] as usize],
            Sec::Wide(b) => self.absorb[id_of(b[v]) as usize],
        }
    }
}

/// Blocks between a cell and the centre column; light that cannot survive the
/// trip is not worth tracking.
#[inline(always)]
fn reach(i: usize) -> i32 {
    const DISTANCE: [u8; D * D] = {
        const fn dist(x: usize) -> usize {
            M.saturating_sub(x) + x.saturating_sub(M + CS - 1)
        }
        let mut table = [0; D * D];
        let mut i = 0;
        while i < D * D {
            table[i] = (dist(i % D) + dist(i / D)) as u8;
            i += 1;
        }
        table
    };
    DISTANCE[i & (D * D - 1)] as i32
}

/// Queued cells are within 14 steps of the centre, so x and z always
/// have padding. At the top and bottom, a self-edge never improves light.
#[inline(always)]
fn neighbors(i: usize) -> [usize; 6] {
    const LAYER: usize = D * D;
    let above = if i < LAYER * (HEIGHT - 1) { i + LAYER } else { i };
    let below = if i >= LAYER { i - LAYER } else { i };
    [i + 1, i - 1, i + D, i - D, above, below]
}

/// Compute light for the centre of nine columns, ordered z-major.
pub fn light_column(cols: &[&Column; 9]) -> [Arc<Light>; SY] {
    SCRATCH.with(|s| light_in(cols, &mut s.borrow_mut()))
}

fn light_in(cols: &[&Column; 9], sc: &mut Scratch) -> [Arc<Light>; SY] {
    let f = Field::new(cols);
    let centre = cols[4];
    sc.queue.clear();

    // Sky heights over the whole neighbourhood, in domain layers.
    let mut sky = [0i32; D * D];
    for z in 0..D {
        for x in 0..D {
            let (wx, wz) = (x + 16, z + 16);
            sky[z * D + x] = cols[(wz >> 5) * 3 + (wx >> 5)].sky[(wz & 31) * CS + (wx & 31)] as i32 - Y_MIN;
        }
    }

    // Dim air under floating isles, as (floor, roof) in domain layers.
    let shady = cols.iter().any(|c| c.shade.is_some());
    let shade = &mut sc.shade;
    if shady {
        shade.fill([0; 2]);
        for z in 0..D {
            for x in 0..D {
                let (wx, wz) = (x + 16, z + 16);
                if let Some(s) = &cols[(wz >> 5) * 3 + (wx >> 5)].shade {
                    let r = s[(wz & 31) * CS + (wx & 31)];
                    if r[0] < r[1] {
                        shade[z * D + x] = [r[0] as i32 - Y_MIN, r[1] as i32 - Y_MIN];
                    }
                }
            }
        }
    }
    let dim_air = |i: usize| shady && ((i >> 12) as i32) >= shade[i & 4095][0] && ((i >> 12) as i32) < shade[i & 4095][1];

    // Seed skylight where open cells border shaded ones.
    let sun = &mut sc.sun[..];
    let queue = &mut sc.queue;
    let top = HEIGHT as i32;
    for z in 1..D - 1 {
        for x in 1..D - 1 {
            let c = z * D + x;
            // Visit each receiving cell once, even at a cliff with several
            // open sides. A higher neighbour cannot add another sky source.
            if reach(c) >= SUN as i32 - 1 {
                continue;
            }
            let h = sky[c];
            let sides = [c + 1, c - 1, c + D, c - D];
            let start = sides.iter().fold(h - 1, |y, &n| y.min(sky[n]));
            let mut push = |y: i32, from: u8| {
                let i = (y as usize) << 12 | c;
                let l = from.saturating_sub(f.loss(i).max(1));
                if l > sun[i] && l as i32 > reach(c) && !(l <= SHADE as u8 && dim_air(i)) {
                    sun[i] = l;
                    queue.push(i as u32);
                }
            };
            for y in start.max(0)..h.min(top) {
                push(y, SUN as u8);
            }
            if !shady || reach(c) >= SHADE as i32 - 1 {
                continue;
            }
            let [lo, hi] = shade[c];
            if lo < hi {
                if lo > 0 {
                    push(lo - 1, SHADE as u8);
                }
                // A hanging canopy or an edited roof can pass dim light up.
                if hi < h {
                    push(hi, SHADE as u8);
                }
            }
            // Neighbouring isles often overlap for hundreds of layers.
            // A dim source cannot brighten another dim source. Only their
            // exposed edges need to seed the flood.
            for n in sides {
                let [a, b] = shade[n];
                let end = b.min(h);
                for y in a..end.min(lo) {
                    push(y, SHADE as u8);
                }
                for y in a.max(hi)..end {
                    push(y, SHADE as u8);
                }
            }
        }
    }
    let mut at = 0;
    while at < queue.len() {
        let i = queue[at] as usize;
        at += 1;
        let l = sun[i];
        if l <= 1 {
            continue;
        }
        for n in neighbors(i) {
            if sun[n] + 1 >= l || (n >> 12) as i32 >= sky[n & 4095] {
                continue;
            }
            let a = f.loss(n);
            if a >= 15 {
                continue;
            }
            let v = l.saturating_sub(a.max(1));
            if v > sun[n] && v as i32 > reach(n) && !(v <= SHADE as u8 && dim_air(n)) {
                sun[n] = v;
                queue.push(n as u32);
            }
        }
    }
    let sun_end = queue.len();

    // Block light, all three channels at once.
    let glow = &mut sc.glow[..];
    let r = reg();
    for (k, c) in cols.iter().enumerate() {
        let (ox, oz) = ((k % 3) as i32 * 32 - 16, (k / 3) as i32 * 32 - 16);
        for &p in c.glow.iter() {
            let (x, y, z) = unpack_local(p);
            let (dx, dz) = (x as i32 + ox, z as i32 + oz);
            if !(0..64).contains(&dx) || !(0..64).contains(&dz) {
                continue;
            }
            let i = ((y - Y_MIN) as usize) << 12 | (dz as usize) << 6 | dx as usize;
            let e = r.emitted(c.get(x, y, z));
            let peak = (e >> 4 & 15).max(e >> 8 & 15).max(e >> 12) as i32;
            if e == 0 || peak <= reach(i) {
                continue;
            }
            let v = brighter(glow[i], e);
            if v != glow[i] {
                glow[i] = v;
                queue.push(i as u32);
            }
        }
    }
    let mut at = sun_end;
    while at < queue.len() {
        let i = queue[at] as usize;
        at += 1;
        let l = glow[i];
        let next = dim(l, 1);
        if next == 0 {
            continue;
        }
        for n in neighbors(i) {
            let old = glow[n];
            let combined = brighter(old, next);
            if combined == old {
                continue;
            }
            let a = f.loss(n);
            if a >= 15 {
                continue;
            }
            let v = if a <= 1 { combined } else { brighter(old, dim(l, a)) };
            if v == old {
                continue;
            }
            let peak = (v >> 4 & 15).max(v >> 8 & 15).max(v >> 12) as i32;
            if peak > reach(n) {
                glow[n] = v;
                queue.push(n as u32);
            }
        }
    }

    // Which sections of the centre column were touched?
    let mut sunlit = [false; SY];
    let mut glowing = [false; SY];
    for (part, touched) in [(&queue[..sun_end], &mut sunlit), (&queue[sun_end..], &mut glowing)] {
        for &q in part {
            let i = q as usize;
            if reach(i) == 0 {
                touched[i >> 17] = true;
            }
        }
    }
    let (lo, hi) = centre.sky.iter().fold((i16::MAX, i16::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let (lo, hi) = (lo as i32 - Y_MIN, hi as i32 - Y_MIN);
    let (floor, roof) = centre.shade.iter()
        .flat_map(|ranges| ranges.iter())
        .filter(|r| r[0] < r[1])
        .fold((HEIGHT as i32, 0), |(l, h), r| (l.min(r[0] as i32 - Y_MIN), h.max(r[1] as i32 - Y_MIN)));
    let bright = Arc::new(Light::Uniform(SUN));
    let dark = Arc::new(Light::Uniform(0));
    let out = std::array::from_fn(|s| {
        let (y0, y1) = ((s * CS) as i32, (s * CS + CS) as i32);
        if !glowing[s] && y0 >= hi {
            return bright.clone();
        }
        let has_shade = y1 > floor && y0 < roof;
        let underground = !has_shade && !sunlit[s] && y1 <= lo;
        if !glowing[s] && underground {
            return dark.clone();
        }
        // Fill coloured sections directly in their final buffer. Unless all
        // cells have the same colour they need full-width storage.
        let mut full = glowing[s].then(boxed::<u16, CS3>);
        let cells = match &mut full {
            Some(data) => &mut data[..],
            None => &mut sc.cells[..],
        };
        for y in 0..CS {
            let wy = y0 + y as i32;
            for z in 0..CS {
                let from = ((wy as usize) << 12) | (z + 16) << 6 | 16;
                let (su, gl) = (&sun[from..from + CS], &glow[from..from + CS]);
                let h = &sky[(z + 16) * D + 16..(z + 16) * D + 48];
                let row = &mut cells[vi(0, y, z)..vi(0, y, z) + CS];
                if underground {
                    row.copy_from_slice(gl);
                    continue;
                }
                for x in 0..CS {
                    row[x] = if wy >= h[x] { SUN } else { su[x] as u16 } | gl[x];
                }
                if has_shade {
                    let start = from & 4095;
                    for (cell, &[lo, hi]) in row.iter_mut().zip(&shade[start..start + CS]) {
                        if wy >= lo && wy < hi {
                            *cell = (*cell & !15) | (*cell & 15).max(SHADE);
                        }
                    }
                }
            }
        }
        Arc::new(match full {
            Some(b) if b[0] > SUN && b.iter().all(|&l| l == b[0]) => Light::Uniform(b[0]),
            Some(b) => Light::Full(b),
            None => Light::from_cells(&sc.cells),
        })
    });

    for &q in &queue[..sun_end] {
        sun[q as usize] = 0;
    }
    for &q in &queue[sun_end..] {
        glow[q as usize] = 0;
    }
    out
}

/// What incremental lighting needs from the world. Positions outside loaded
/// columns read as opaque and unlit.
pub trait LightWorld {
    fn state(&self, x: i32, y: i32, z: i32) -> State;
    fn light(&self, x: i32, y: i32, z: i32) -> u16;
    fn set_light(&mut self, x: i32, y: i32, z: i32, v: u16);
    /// Skylight the cell receives directly: 15 in the open, less under isles.
    fn source(&self, x: i32, y: i32, z: i32) -> u16;
    fn loaded(&self, x: i32, z: i32) -> bool;
}

/// Reusable queues for edits.
#[derive(Default)]
pub struct Relight {
    dark: Vec<(i32, i32, i32, u16)>,
    lit: Vec<(i32, i32, i32)>,
}

const DIR: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];

impl Relight {
    /// Repair light after the block at (x, y, z) changed. The world must already
    /// hold the new block and sky height. `column` spans the heights whose direct
    /// skylight changed along with it.
    pub fn update(&mut self, w: &mut impl LightWorld, x: i32, y: i32, z: i32, column: std::ops::Range<i32>) {
        self.dark.clear();
        self.lit.clear();
        // Affected cells forget their light and are refilled from around them.
        self.forget(w, x, y, z);
        for yy in column {
            if yy != y {
                self.forget(w, x, yy, z);
            }
        }
        self.settle(w);
    }

    fn forget(&mut self, w: &mut impl LightWorld, x: i32, y: i32, z: i32) {
        let l = w.light(x, y, z);
        if l != 0 {
            w.set_light(x, y, z, 0);
        }
        self.dark.push((x, y, z, l));
    }

    fn settle(&mut self, w: &mut impl LightWorld) {
        let r = reg();
        let forgotten = self.dark.len();
        let mut at = 0;
        while at < self.dark.len() {
            let (x, y, z, l) = self.dark[at];
            // The edit itself can open a path for any channel. Elsewhere,
            // refill only channels cleared by the removal wave. In particular,
            // a lamp removed in daylight need not flood the sky all over again.
            let channels = if at < forgotten { 0xFFFF } else { active(l) * 15 };
            at += 1;
            for (dx, dy, dz) in DIR {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(Y_MIN..Y_MAX).contains(&ny) || !w.loaded(nx, nz) {
                    continue;
                }
                let n = w.light(nx, ny, nz);
                if n == 0 {
                    continue;
                }
                let mut keep = n;
                let mut lost = 0;
                for sh in [0, 4, 8, 12] {
                    let (a, b) = (n >> sh & 15, l >> sh & 15);
                    if a != 0 && a < b && (sh != 0 || a > w.source(nx, ny, nz)) {
                        keep &= !(15 << sh);
                        lost |= a << sh;
                    }
                }
                if lost != 0 {
                    w.set_light(nx, ny, nz, keep);
                    self.dark.push((nx, ny, nz, lost));
                }
                // A level of one cannot travel another step.
                if keep & channels & 0xEEEE != 0 {
                    self.lit.push((nx, ny, nz));
                }
            }
        }
        // Boundary cells retained their own light. Only cleared cells
        // need to check their sources, once the removal wave has settled.
        for &(x, y, z, _) in &self.dark {
            let own = r.emitted(w.state(x, y, z)) | w.source(x, y, z);
            if own != 0 {
                let old = w.light(x, y, z);
                let v = brighter(old, own);
                if v != old {
                    w.set_light(x, y, z, v);
                    self.lit.push((x, y, z));
                }
            }
        }
        let mut at = 0;
        while at < self.lit.len() {
            let (x, y, z) = self.lit[at];
            at += 1;
            let l = w.light(x, y, z);
            let next = dim(l, 1);
            if next == 0 {
                continue;
            }
            for (dx, dy, dz) in DIR {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(Y_MIN..Y_MAX).contains(&ny) || !w.loaded(nx, nz) {
                    continue;
                }
                let old = w.light(nx, ny, nz);
                let combined = brighter(old, next);
                if combined == old {
                    continue;
                }
                let a = r.absorb[id_of(w.state(nx, ny, nz)) as usize];
                let v = if a <= 1 { combined } else { brighter(old, dim(l, a)) };
                if v != old {
                    w.set_light(nx, ny, nz, v);
                    self.lit.push((nx, ny, nz));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::id;
    use crate::worldgen::{Dimension, Generator, column::generate};

    #[test]
    fn nibble_maths() {
        assert_eq!(dim(0x1032, 1), 0x0021);
        assert_eq!(dim(0xF5A3, 4), 0xB160);
        assert_eq!(brighter(0x1F0A, 0x2E1B), 0x2F1B);
    }

    /// Slow but obviously correct: relax until nothing changes.
    fn reference(cols: &[Column; 9]) -> impl Fn(i32, i32, i32) -> u16 {
        let r = reg();
        let get = |x: i32, y: i32, z: i32| {
            let c = &cols[((z + 32) as usize >> 5) * 3 + ((x + 32) as usize >> 5)];
            (c.get(x as usize & 31, y, z as usize & 31), c.source(x as usize & 31, y, z as usize & 31))
        };
        let idx = |x: i32, y: i32, z: i32| ((y - Y_MIN) * 96 * 96 + (z + 32) * 96 + x + 32) as usize;
        let mut l = vec![0u16; 96 * 96 * HEIGHT];
        let mut q = std::collections::VecDeque::new();
        for y in Y_MIN..Y_MAX {
            for z in -32..64 {
                for x in -32..64 {
                    let (s, own) = get(x, y, z);
                    let v = r.emitted(s) | own;
                    if v != 0 {
                        l[idx(x, y, z)] = v;
                        q.push_back((x, y, z));
                    }
                }
            }
        }
        while let Some((x, y, z)) = q.pop_front() {
            let v = l[idx(x, y, z)];
            for (dx, dy, dz) in DIR {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(-32..64).contains(&nx) || !(-32..64).contains(&nz) || !(Y_MIN..Y_MAX).contains(&ny) {
                    continue;
                }
                let a = r.absorb[id_of(get(nx, ny, nz).0) as usize];
                if a >= 15 {
                    continue;
                }
                let n = brighter(l[idx(nx, ny, nz)], dim(v, a.max(1)));
                if n != l[idx(nx, ny, nz)] {
                    l[idx(nx, ny, nz)] = n;
                    q.push_back((nx, ny, nz));
                }
            }
        }
        move |x, y, z| l[idx(x, y, z)]
    }

    /// Somewhere with a floating isle overhead.
    fn isle_column() -> (u64, i32, i32) {
        for seed in 0..40 {
            let g = Generator::new(seed);
            for i in 0..400 {
                let (x, z) = (i % 20 * 9 - 90, i / 20 * 9 - 90);
                let s = crate::worldgen::surface::surface(g.seed, x as f64 * 32.0 + 16.5, z as f64 * 32.0 + 16.5, 1.0, 5);
                if s.has_isles {
                    return (seed, x, z);
                }
            }
        }
        panic!("no isles anywhere");
    }

    #[test]
    fn column_light_matches_brute_force() {
        for (dimension, (seed, cx, cz)) in [
            (Dimension::Surface, (1, 0, 0)),
            (Dimension::Surface, (77, 12, -40)),
            (Dimension::Surface, isle_column()),
            (Dimension::Aether, (7, 0, 0)),
            (Dimension::Cinder, (7, 0, 0)),
        ] {
            let g = Generator::in_dimension(seed, dimension);
            let cols: [Column; 9] = std::array::from_fn(|i| generate(&g, ColPos::new(cx + i as i32 % 3 - 1, cz + i as i32 / 3 - 1)));
            let light = light_column(&std::array::from_fn(|i| &cols[i]));
            let want = reference(&cols);
            for y in Y_MIN..Y_MAX {
                for z in 0..32 {
                    for x in 0..32 {
                        // Light inside rock or emberflow is never drawn, and the
                        // first pass only seeds the surface of ember lakes.
                        let b = cols[4].get(x, y, z);
                        if reg().opaque(b) || b == id::EMBERFLOW {
                            continue;
                        }
                        let got = light[((y - Y_MIN) >> 5) as usize].get(vi(x, (y & 31) as usize, z));
                        assert_eq!(got, want(x as i32, y, z as i32), "{dimension:?} seed {seed} at {x},{y},{z} block {}", reg().def(b).name);
                    }
                }
            }
        }
    }

    #[test]
    fn dim_air_lights_a_translucent_roof_from_below() {
        let mut c = generate(&Generator::new(1), ColPos::new(0, 0));
        c.blocks.fill(Arc::new(Blocks::Uniform(id::AIR)));
        c.glow = Arc::default();
        c.sky = Arc::new([6; CS2]);
        c.shade = Some(Arc::new([[Y_MIN as i16, 0]; CS2]));
        let mut b = vec![id::AIR as u8; CS3];
        b[..CS2].fill(id::WATER as u8);
        b[5 * CS2..6 * CS2].fill(id::FELLSTONE as u8);
        let s = section_of(0).unwrap();
        c.blocks[s] = Arc::new(Blocks::from_bytes(&b));
        let light = light_column(&[&c; 9]);
        assert_eq!(light[0].get(0), SHADE);
        assert_eq!(light[s].get(vi(0, 0, 31)), SHADE - 1);
        assert_eq!(light[s].get(vi(16, 1, 16)), SHADE - 2);
        assert_eq!(light[s].get(vi(16, 6, 16)), SUN);
    }

    #[test]
    fn last_reachable_glow_crosses_a_seam_at_both_world_limits() {
        let mut c = generate(&Generator::new(1), ColPos::new(0, 0));
        c.blocks.fill(Arc::new(Blocks::Uniform(id::AIR)));
        c.glow = Arc::default();
        c.sky = Arc::new([Y_MIN as i16; CS2]);
        c.shade = None;
        let mut west = c.clone();
        for y in [Y_MIN, Y_MAX - 1] {
            let s = section_of(y).unwrap();
            let i = vi(18, (y & 31) as usize, 8);
            Arc::make_mut(&mut west.blocks[s]).set(i, id::LANTERN_CYAN);
            Arc::make_mut(&mut west.glow).push(pack_local(18, y, 8));
        }
        let mut patch = [&c; 9];
        patch[3] = &west;
        let light = light_column(&patch);
        for (s, y) in [(0, 0), (SY - 1, CS - 1)] {
            assert_eq!(light[s].get(vi(0, y, 8)), SUN | 0x1000);
            assert_eq!(light[s].get(vi(1, y, 8)), SUN);
        }
        // The same worker must forget both waves before its next job.
        let next = light_column(&[&c; 9]);
        assert!(next.iter().all(|l| matches!(**l, Light::Uniform(SUN))));
    }

    /// A tiny world for edit tests.
    struct Box3 {
        n: i32,
        b: Vec<u16>,
        l: Vec<u16>,
    }
    impl Box3 {
        fn i(&self, x: i32, y: i32, z: i32) -> usize {
            (((y - Y_MIN) * self.n + z) * self.n + x) as usize
        }
    }
    impl LightWorld for Box3 {
        fn state(&self, x: i32, y: i32, z: i32) -> State {
            self.b[self.i(x, y, z)]
        }
        fn light(&self, x: i32, y: i32, z: i32) -> u16 {
            self.l[self.i(x, y, z)]
        }
        fn set_light(&mut self, x: i32, y: i32, z: i32, v: u16) {
            let i = self.i(x, y, z);
            self.l[i] = v;
        }
        fn source(&self, x: i32, y: i32, z: i32) -> u16 {
            if y >= self.sky(x, z) { SUN } else { 0 }
        }
        fn loaded(&self, x: i32, z: i32) -> bool {
            (0..self.n).contains(&x) && (0..self.n).contains(&z)
        }
    }
    impl Box3 {
        fn sky(&self, x: i32, z: i32) -> i32 {
            (Y_MIN..Y_MAX).rev().find(|&y| reg().absorb[id_of(self.state(x, y, z)) as usize] != 0).map_or(Y_MIN, |y| y + 1)
        }
    }

    #[test]
    fn removing_one_lamp_restores_the_other_colour_in_daylight() {
        let n = 12;
        let size = (n * n * HEIGHT as i32) as usize;
        let mut w = Box3 { n, b: vec![id::AIR; size], l: vec![SUN; size] };
        let mut r = Relight::default();
        for (x, block) in [(3, id::LANTERN_CYAN), (7, id::LANTERN_ROSE), (3, id::AIR)] {
            let i = w.i(x, 0, 6);
            w.b[i] = block;
            r.update(&mut w, x, 0, 6, 0..0);
        }
        let rose = reg().emitted(id::LANTERN_ROSE);
        for x in 0..n {
            for y in -15i32..=15 {
                let steps = x.abs_diff(7) + y.abs_diff(0);
                let expected = if steps == 0 { rose } else { dim(rose, steps as u8) };
                assert_eq!(w.light(x, y, 6), SUN | expected);
            }
        }
    }

    #[test]
    fn edits_match_a_fresh_computation() {
        let n = 12;
        let size = (n * n * HEIGHT as i32) as usize;
        let mut w = Box3 { n, b: vec![0; size], l: vec![0; size] };
        for y in Y_MIN..8 {
            for z in 0..n {
                for x in 0..n {
                    let i = w.i(x, y, z);
                    w.b[i] = id::FELLSTONE;
                }
            }
        }
        for y in 8..Y_MAX {
            for z in 0..n {
                for x in 0..n {
                    w.set_light(x, y, z, SUN);
                }
            }
        }
        let fresh = |w: &Box3| {
            let mut f = Box3 { n, b: w.b.clone(), l: vec![0; size] };
            let mut r = Relight::default();
            for z in 0..n {
                for x in 0..n {
                    for y in Y_MIN..40 {
                        let source = reg().emitted(f.state(x, y, z)) | f.source(x, y, z);
                        if source != 0 {
                            f.set_light(x, y, z, source);
                            r.lit.push((x, y, z));
                        }
                    }
                }
            }
            for y in 40..Y_MAX {
                for z in 0..n {
                    for x in 0..n {
                        f.set_light(x, y, z, SUN);
                    }
                }
            }
            r.settle(&mut f);
            f.l
        };
        let mut r = Relight::default();
        let mut h = 12345u32;
        let kinds = [id::AIR, id::AIR, id::FELLSTONE, id::LANTERN_WARM, id::LANTERN_CYAN, id::LANTERN_LEAF, id::GLASS, id::WATER, id::LANTERN_ROSE];
        for step in 0..160 {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (x, y, z) = ((h >> 8) as i32 % n, 2 + (h >> 14) as i32 % 14, (h >> 22) as i32 % n);
            let old_sky = w.sky(x, z);
            let i = w.i(x, y, z);
            w.b[i] = kinds[(h >> 4) as usize % kinds.len()];
            let sky = w.sky(x, z);
            r.update(&mut w, x, y, z, sky.min(old_sky)..sky.max(old_sky));
            if step % 20 == 19 {
                assert!(w.l == fresh(&w), "light diverged at step {step}");
            }
        }
    }
}
