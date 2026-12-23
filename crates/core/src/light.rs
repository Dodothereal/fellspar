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
const M: i32 = 16;

/// Subtract `loss` from every nibble, stopping at zero.
#[inline(always)]
pub fn dim(l: u16, loss: u8) -> u16 {
    if loss <= 1 {
        let any = (l | l >> 1 | l >> 2 | l >> 3) & 0x1111;
        return l - any;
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
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch {
        sun: vec![0; D * D * HEIGHT],
        glow: vec![0; D * D * HEIGHT],
        queue: Vec::new(),
        cells: vec![0; CS3],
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
    secs: Vec<Sec<'a>>,
    absorb: &'static [u8; block::MAX_BLOCKS],
}

impl<'a> Field<'a> {
    fn new(cols: &[&'a Column; 9]) -> Self {
        let absorb = &*reg().absorb;
        let mut secs = Vec::with_capacity(9 * SY);
        for c in cols {
            for s in &c.blocks {
                secs.push(match &**s {
                    Blocks::Uniform(u) => Sec::Uniform(absorb[id_of(*u) as usize]),
                    Blocks::Byte(b) => Sec::Byte(b),
                    Blocks::Wide(b) => Sec::Wide(b),
                });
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
    let (x, z) = ((i & 63) as i32, (i >> 6 & 63) as i32);
    (M - x).max(x - (M + 31)).max(0) + (M - z).max(z - (M + 31)).max(0)
}

const STEP: [isize; 6] = [1, -1, 64, -64, 4096, -4096];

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
    let mut shade = vec![[0i32; 2]; if shady { D * D } else { 0 }];
    if shady {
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
            let h = sky[c];
            let mut push = |i: usize, from: u8| {
                let a = f.loss(i);
                if a >= 15 {
                    return;
                }
                let l = from - a.max(1);
                if l > sun[i] && l as i32 > reach(i) && !(l <= SHADE as u8 && dim_air(i)) {
                    sun[i] = l;
                    queue.push(i as u32);
                }
            };
            if h > 0 && h <= top {
                push((h as usize - 1) << 12 | c, 15);
            }
            for n in [c + 1, c - 1, c + D, c - D] {
                for y in h.max(0)..sky[n].min(top) {
                    push((y as usize) << 12 | n, 15);
                }
            }
            if shady && shade[c][0] < shade[c][1] {
                let [lo, hi] = shade[c];
                if lo > 0 {
                    push((lo as usize - 1) << 12 | c, SHADE as u8);
                }
                for n in [c + 1, c - 1, c + D, c - D] {
                    for y in lo..hi.min(sky[n]) {
                        push((y as usize) << 12 | n, SHADE as u8);
                    }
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
        let (x, z, y) = (i & 63, i >> 6 & 63, i >> 12);
        for (d, st) in STEP.iter().enumerate() {
            match d {
                0 if x == 63 => continue,
                1 if x == 0 => continue,
                2 if z == 63 => continue,
                3 if z == 0 => continue,
                4 if y == HEIGHT - 1 => continue,
                5 if y == 0 => continue,
                _ => {}
            }
            let n = (i as isize + st) as usize;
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
        let (x, z, y) = (i & 63, i >> 6 & 63, i >> 12);
        for (d, st) in STEP.iter().enumerate() {
            match d {
                0 if x == 63 => continue,
                1 if x == 0 => continue,
                2 if z == 63 => continue,
                3 if z == 0 => continue,
                4 if y == HEIGHT - 1 => continue,
                5 if y == 0 => continue,
                _ => {}
            }
            let n = (i as isize + st) as usize;
            let old = glow[n];
            if brighter(old, next) == old {
                continue;
            }
            let a = f.loss(n);
            if a >= 15 {
                continue;
            }
            let v = brighter(old, if a <= 1 { next } else { dim(l, a) });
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
    let mut touched = 0u32;
    for &q in queue.iter() {
        let i = q as usize;
        if (i & 63).wrapping_sub(16) < 32 && (i >> 6 & 63).wrapping_sub(16) < 32 {
            touched |= 1 << (i >> 17);
        }
    }
    let (lo, hi) = centre.sky.iter().fold((i16::MAX, i16::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let (lo, hi) = (lo as i32 - Y_MIN, hi as i32 - Y_MIN);
    let bright = Arc::new(Light::Uniform(SUN));
    let dark = Arc::new(Light::Uniform(0));
    let out = std::array::from_fn(|s| {
        let (y0, y1) = ((s * CS) as i32, (s * CS + CS) as i32);
        let hit = touched >> s & 1 != 0;
        if !hit && y0 >= hi {
            return bright.clone();
        }
        if !hit && !shady && y1 <= lo {
            return dark.clone();
        }
        let cells = &mut sc.cells[..];
        for y in 0..CS {
            let wy = y0 + y as i32;
            for z in 0..CS {
                let from = ((wy as usize) << 12) | (z + 16) << 6 | 16;
                let (su, gl) = (&sun[from..from + CS], &glow[from..from + CS]);
                let h = &sky[(z + 16) * D + 16..(z + 16) * D + 48];
                let row = &mut cells[vi(0, y, z)..vi(0, y, z) + CS];
                for x in 0..CS {
                    row[x] = if wy >= h[x] { SUN } else { su[x] as u16 } | gl[x];
                }
                if shady {
                    for x in 0..CS {
                        if (row[x] & 15) < SHADE && dim_air(from + x) {
                            row[x] = row[x] & !15 | SHADE;
                        }
                    }
                }
            }
        }
        Arc::new(Light::from_cells(cells))
    });

    for &q in queue.iter() {
        sun[q as usize] = 0;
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
        w.set_light(x, y, z, 0);
        self.dark.push((x, y, z, l));
    }

    fn settle(&mut self, w: &mut impl LightWorld) {
        let r = reg();
        let mut at = 0;
        while at < self.dark.len() {
            let (x, y, z, l) = self.dark[at];
            at += 1;
            // Any cell cleared here may still be a source in its own right.
            self.lit.push((x, y, z));
            for (dx, dy, dz) in DIR {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(Y_MIN..Y_MAX).contains(&ny) || !w.loaded(nx, nz) {
                    continue;
                }
                let n = w.light(nx, ny, nz);
                if n == 0 {
                    continue;
                }
                let own = w.source(nx, ny, nz);
                let mut keep = n;
                let mut lost = 0;
                for sh in [0, 4, 8, 12] {
                    let (a, b) = (n >> sh & 15, l >> sh & 15);
                    if a != 0 && a < b && !(sh == 0 && a <= own) {
                        keep &= !(15 << sh);
                        lost |= a << sh;
                    }
                }
                if lost != 0 {
                    w.set_light(nx, ny, nz, keep);
                    self.dark.push((nx, ny, nz, lost));
                }
                if keep != 0 {
                    self.lit.push((nx, ny, nz));
                }
            }
        }
        // Re-seed sources, then flood outward again.
        for i in 0..self.lit.len() {
            let (x, y, z) = self.lit[i];
            let v = brighter(w.light(x, y, z), r.emitted(w.state(x, y, z)) | w.source(x, y, z));
            if v != w.light(x, y, z) {
                w.set_light(x, y, z, v);
            }
        }
        let mut at = 0;
        while at < self.lit.len() {
            let (x, y, z) = self.lit[at];
            at += 1;
            let l = w.light(x, y, z);
            if dim(l, 1) == 0 {
                continue;
            }
            for (dx, dy, dz) in DIR {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(Y_MIN..Y_MAX).contains(&ny) || !w.loaded(nx, nz) {
                    continue;
                }
                let a = r.absorb[id_of(w.state(nx, ny, nz)) as usize];
                if a >= 15 {
                    continue;
                }
                let old = w.light(nx, ny, nz);
                let v = brighter(old, dim(l, a.max(1)));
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
    use crate::worldgen::{Generator, column::generate};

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
        for (seed, cx, cz) in [(1, 0, 0), (77, 12, -40), isle_column()] {
            let g = Generator::new(seed);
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
                        assert_eq!(got, want(x as i32, y, z as i32), "seed {seed} at {x},{y},{z} block {}", reg().def(cols[4].get(x, y, z)).name);
                    }
                }
            }
        }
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
                        r.lit.push((x, y, z));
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
