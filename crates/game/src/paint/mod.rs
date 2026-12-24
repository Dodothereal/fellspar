//! Procedural art. Every texture in the game is painted here at start-up.

pub mod brush;
mod craft;
pub mod items;
mod nature;

use brush::*;
use fellspar_core::tex::Tex;
use rayon::prelude::*;

/// Shading hints for the terrain shader, indexed by texture layer.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Material {
    /// Texture repeats per block.
    pub scale: f32,
    /// 0 still, 1 plant rooted at the bottom, 2 foliage, 3 hanging.
    pub sway: f32,
    /// Light passing through from behind.
    pub sheer: f32,
    /// Per-block brightness variation.
    pub vary: f32,
}

/// Natural ground repeats every two blocks to hide tiling.
fn is_broad(t: Tex) -> bool {
    use Tex::*;
    matches!(
        t,
        Fellstone | Darkfell | Chalk | Ochrestone | Basalt | Marble | Underbone | Cinderrock | Loam | SunSward | DuskSward | EmberSward
            | MireSward | TealSward | Sand | OchreSand | Salt | Scree | Clay | Mud | Snow | Ice | DeepIce | Glowmoss | Water | Emberflow
            | CoalSeam | CopperSeam | IronSeam | FellsparSeam | StarsteelSeam | SunmetalSeam
    )
}

pub fn material(t: Tex) -> Material {
    use Tex::*;
    let scale = if is_broad(t) { 0.5 } else { 1.0 };
    let (sway, sheer) = match t {
        SunGrass | DuskGrass | EmberGrass | TealGrass | FrostTuft | Reed | Sunbell | Duskbell | EmberPoppy | Skyflax | Moonthistle
        | CaveFern | Brambleberry | Barley0 | Barley1 | Barley2 | Barley3 | Emberroot0 | Emberroot1 | Emberroot2 | Emberroot3
        | Bluebean0 | Bluebean1 | Bluebean2 | Bluebean3 | SeaRibbon | FanCoral => (1.0, 0.7),
        LanternLeaf | DuskLeaf | CinderLeaf | RimeLeaf | FenLeaf => (2.0, 0.55),
        HangingVine => (3.0, 0.5),
        _ => (0.0, 0.0),
    };
    let vary = match t {
        SunSward | DuskSward | EmberSward | MireSward | TealSward | Loam => 0.05,
        Fellstone | Darkfell | Chalk | Ochrestone | Basalt | Marble | Scree | Sand | OchreSand => 0.04,
        LanternLeaf | DuskLeaf | CinderLeaf | RimeLeaf | FenLeaf => 0.16,
        SunGrass | DuskGrass | EmberGrass | TealGrass => 0.12,
        FellBrick | ChalkBrick | OchreBrick | DarkBrick | BasaltBrick | Rubble | MossyBrick => 0.04,
        _ => 0.0,
    };
    Material { scale, sway, sheer, vary }
}

pub fn paint(t: Tex) -> Art {
    nature::paint(t).or_else(|| craft::paint(t)).unwrap_or_else(|| {
        // Loud placeholder so a missing painting is obvious.
        Art::fill(0.0, |u, v| Px::new(if (u < 0.5) ^ (v < 0.5) { hex(0xFF00AA) } else { hex(0x101010) }, 0.0))
    })
}

/// All mip levels of one layer: colour and surface map.
pub struct Layer {
    pub color: Vec<Vec<u8>>,
    pub surface: Vec<Vec<u8>>,
}

pub fn mip_count() -> u32 {
    SIZE.trailing_zeros() + 1
}

pub fn bake(art: &Art) -> Layer {
    let (c, s) = art.bake();
    let cutout = art.alpha.iter().any(|&a| a < 0.02);
    let (mut color, mut surface) = (vec![c], vec![s]);
    let cover = |m: &[u8], k: f32| m.chunks_exact(4).filter(|p| p[3] as f32 * k > 127.0).count() as f32 / (m.len() / 4) as f32;
    let target = cover(&color[0], 1.0);
    let mut size = SIZE;
    while size > 1 {
        let half = size / 2;
        let (pc, ps) = (color.last().unwrap(), surface.last().unwrap());
        let (mut nc, mut ns) = (Vec::with_capacity(half * half * 4), Vec::with_capacity(half * half * 4));
        for y in 0..half {
            for x in 0..half {
                let idx = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| ((y * 2 + dy) * size + x * 2 + dx) * 4);
                let wsum: f32 = idx.iter().map(|&i| pc[i + 3] as f32 + 0.5).sum();
                for ch in 0..3 {
                    // Average in linear light, weighted by coverage.
                    let l: f32 = idx.iter().map(|&i| (pc[i + ch] as f32 / 255.0).powf(2.2) * (pc[i + 3] as f32 + 0.5)).sum::<f32>() / wsum;
                    nc.push((l.powf(1.0 / 2.2) * 255.0 + 0.5) as u8);
                }
                nc.push((idx.iter().map(|&i| pc[i + 3] as u32).sum::<u32>() / 4) as u8);
                for ch in 0..4 {
                    ns.push((idx.iter().map(|&i| ps[i + ch] as u32).sum::<u32>() as f32 / 4.0 + 0.5) as u8);
                }
            }
        }
        if cutout && half >= 2 {
            // Keep foliage as dense in the distance as it is up close.
            let (mut lo, mut hi) = (0.5f32, 6.0f32);
            for _ in 0..12 {
                let mid = (lo + hi) * 0.5;
                if cover(&nc, mid) < target { lo = mid } else { hi = mid }
            }
            for p in nc.chunks_exact_mut(4) {
                p[3] = (p[3] as f32 * hi).min(255.0) as u8;
            }
        }
        color.push(nc);
        surface.push(ns);
        size = half;
    }
    Layer { color, surface }
}

/// Texture layer of an item's icon.
pub fn item_layer(id: u16) -> u32 {
    Tex::COUNT as u32 + (id - fellspar_core::item::FIRST_ITEM) as u32
}
/// Texture layer of a creature surface.
pub fn skin_layer(s: items::Skin) -> u32 {
    (Tex::COUNT + items::count()) as u32 + s as u32
}

/// Everything there is to paint: blocks, then items, then skins.
fn easel(i: usize) -> Art {
    if i < Tex::COUNT {
        paint(Tex::ALL[i])
    } else if i < Tex::COUNT + items::count() {
        items::paint((i - Tex::COUNT) as u16 + fellspar_core::item::FIRST_ITEM)
    } else {
        items::paint_skin(items::Skin::ALL[i - Tex::COUNT - items::count()])
    }
}

pub fn layer_count() -> usize {
    Tex::COUNT + items::count() + items::Skin::ALL.len()
}

pub fn materials() -> Vec<Material> {
    (0..layer_count()).map(|i| if i < Tex::COUNT { material(Tex::ALL[i]) } else { Material { scale: 1.0, sway: 0.0, sheer: 0.0, vary: 0.0 } }).collect()
}

/// Paint every texture, in layer order.
pub fn paint_all() -> Vec<Layer> {
    (0..layer_count()).into_par_iter().map(|i| bake(&easel(i))).collect()
}

/// The application icon: a fellspar crystal rising from layered ground.
pub fn icon(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            // Rounded tile with a margin
            let q = [(u - 0.5).abs() - 0.41 + 0.19, (v - 0.5).abs() - 0.41 + 0.19];
            let d = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt() + q[0].max(q[1]).min(0.0) - 0.19;
            let cover = (0.5 - d * n as f32).clamp(0.0, 1.0);
            let mut c = blend(hex(0x1C2A52), hex(0xE58A6C), step(0.12, 0.66, v));
            c = blend(c, hex(0xF6C98A), step(0.30, 0.0, ((u - 0.5).powi(2) + (v - 0.60).powi(2)).sqrt()) * 0.55);
            // Strata, each a little uneven
            for (k, (h, col)) in [(0.66, 0x3C9288), (0.71, 0x74503E), (0.78, 0xCB8D55), (0.85, 0x5A6482)].iter().enumerate() {
                let edge = h + 0.012 * (u * 17.0 + k as f32 * 2.0).sin() + 0.006 * (u * 41.0 + k as f32).sin();
                c = blend(c, tone(hex(*col), 1.05 - (v - h) * 1.2), ((v - edge) * n as f32 + 0.5).clamp(0.0, 1.0));
            }
            let mut glow = 0.0f32;
            for (cx, base, top, w, lean) in [(0.36f32, 0.72f32, 0.42f32, 0.055f32, -0.10f32), (0.65, 0.73, 0.38, 0.060, 0.09), (0.50, 0.76, 0.16, 0.095, 0.0)] {
                let t = (base - v) / (base - top);
                let mid = cx + lean * t;
                let half = w * (1.0 - ((t - 0.72) / 0.28).max(0.0)).clamp(0.0, 1.0);
                glow = glow.max((1.0 - ((u - mid) / (w * 2.6)).powi(2) - ((t - 0.5) / 0.75).powi(2)).max(0.0));
                if t > 0.0 && t < 1.0 {
                    let s = (u - mid) / half.max(1e-4);
                    let k = ((half - (u - mid).abs()) * n as f32 + 0.5).clamp(0.0, 1.0);
                    let face = if s < -0.25 { 0.92 } else if s < 0.35 { 0.58 } else { 0.24 };
                    c = blend(c, ramp(&pal(0x3563D0, 0x6FD2F2, 0xF6FFFF), face + (t - 0.5) * 0.22), k);
                }
            }
            c = blend(c, hex(0xBFF4FF), glow * 0.16);
            out.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            out.push((cover * 255.0) as u8);
        }
    }
    out
}

/// A labelled grid of every texture for eyeballing. Returns width, height, RGBA.
pub fn contact_sheet(cols: usize, from: usize) -> (u32, u32, Vec<u8>) {
    let art: Vec<Art> = (from..layer_count()).into_par_iter().map(easel).collect();
    let cell = SIZE + 6;
    let rows = art.len().div_ceil(cols);
    let (w, h) = (cols * cell, rows * cell);
    let mut out = vec![40u8; w * h * 4];
    for (i, a) in art.iter().enumerate() {
        let (ox, oy) = (i % cols * cell + 3, i / cols * cell + 3);
        let (c, s) = a.bake();
        for y in 0..SIZE {
            for x in 0..SIZE {
                let j = (y * SIZE + x) * 4;
                let o = ((oy + y) * w + ox + x) * 4;
                // Light the relief from the upper left over a grey backdrop.
                let nx = s[j] as f32 / 127.5 - 1.0;
                let ny = s[j + 1] as f32 / 127.5 - 1.0;
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let lit = (0.62 + 0.62 * (nx * -0.45 + ny * 0.55 + nz * 0.7).max(0.0) + s[j + 3] as f32 / 255.0 * 0.5).min(1.6);
                let al = c[j + 3] as f32 / 255.0;
                let back = if (x / 16 + y / 16) & 1 == 0 { 70.0 } else { 90.0 };
                for ch in 0..3 {
                    out[o + ch] = (c[j + ch] as f32 * lit * al + back * (1.0 - al)).min(255.0) as u8;
                }
                out[o + 3] = 255;
            }
        }
    }
    for p in out.chunks_exact_mut(4) {
        p[3] = 255;
    }
    (w as u32, h as u32, out)
}
