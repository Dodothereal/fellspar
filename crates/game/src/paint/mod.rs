//! Procedural art. Every texture in the game is painted here at start-up.

pub mod book;
pub mod brush;
mod craft;
mod field;
pub use field::noise_rgba;
pub mod items;
mod nature;
mod pigments;
#[cfg(test)]
mod review;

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
    /// Per-block brightness variation. A negative sign marks natural
    /// surfaces whose pixels can be mirrored independently in each cell.
    pub vary: f32,
}

pub fn material(t: Tex) -> Material {
    use Tex::*;
    // Slow the repeat across unbroken ice. At two blocks per tile,
    // a fine fracture has the same width as a 16-cell brushstroke.
    let scale = if matches!(t, Ice | DeepIce) { 0.5 } else { 1.0 };
    let (sway, sheer) = match t {
        SunGrass | DuskGrass | EmberGrass | TealGrass | FrostTuft | Reed | Sunbell | Duskbell | EmberPoppy | Skyflax | Moonthistle
        | CaveFern | Brambleberry | Barley0 | Barley1 | Barley2 | Barley3 | Emberroot0 | Emberroot1 | Emberroot2 | Emberroot3
        | Bluebean0 | Bluebean1 | Bluebean2 | Bluebean3 | SeaRibbon | FanCoral => (1.0, 0.7),
        Heather | Fireweed | CottonGrass | Starflower | Agave => (1.0, 0.7),
        LanternLeaf | DuskLeaf | CinderLeaf | RimeLeaf | FenLeaf
        | BlossomLeaf | GoldLeaf | WillowLeaf | SilverLeaf | PlumLeaf => (2.0, 0.55),
        HangingVine => (3.0, 0.5),
        _ => (0.0, 0.0),
    };
    // Keep block-to-block shifts below the contrast in the painting.
    // Larger patches come from a continuous field in terrain_tone.
    let vary = match t {
        SunSward | DuskSward | EmberSward | MireSward | TealSward | Loam
        | HeatherSward | SageSward | RoseSward | MossSward | AmberSward | AshSward => -0.035,
        SunSwardSide | DuskSwardSide | EmberSwardSide | MireSwardSide | TealSwardSide
        | HeatherSwardSide | SageSwardSide | RoseSwardSide | MossSwardSide | AmberSwardSide | AshSwardSide => 0.035,
        Fellstone | Darkfell | Chalk | Ochrestone | Basalt | Cinderrock | Underbone | Scree | Pumice | Verdigris => -0.045,
        Sand | OchreSand | Snow | Mud | Salt | Clay => -0.025,
        Marble | CoalSeam | CopperSeam | IronSeam | FellsparSeam | SunmetalSeam | StarsteelSeam
        | Rosestone | Shale | Travertine | Jasper => 0.045,
        LanternLeaf | DuskLeaf | CinderLeaf | RimeLeaf | FenLeaf
        | BlossomLeaf | GoldLeaf | WillowLeaf | SilverLeaf | PlumLeaf => 0.065,
        Heather | Fireweed | CottonGrass | Starflower | Agave => 0.045,
        SunGrass | DuskGrass | EmberGrass | TealGrass => 0.055,
        FellBrick | ChalkBrick | OchreBrick | DarkBrick | BasaltBrick | Rubble | MossyBrick
        | ClayRoof | SlateShingle | RiverPaving | RoseBrick => 0.025,
        LimePlaster | WovenRushes => 0.016,
        _ => 0.0,
    };
    Material { scale, sway, sheer, vary }
}

pub fn paint(t: Tex) -> Art {
    let mut art = nature::paint(t).or_else(|| craft::paint(t)).unwrap_or_else(|| {
        // Loud placeholder so a missing painting is obvious.
        Art::fill(0.0, |u, v| Px::new(if (u < 0.5) ^ (v < 0.5) { hex(0xFF00AA) } else { hex(0x101010) }, 0.0))
    });
    if material(t).sheer == 0.0 && art.relief > 0.0 && art.alpha.iter().all(|&a| a >= 0.995) {
        art.contact_shade();
    }
    art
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
    static LINEAR: std::sync::LazyLock<[f32; 256]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2)));
    let linear = &*LINEAR;
    let (c, s) = art.bake();
    let cutout = art.alpha.iter().any(|&a| a < 0.02);
    let (mut color, mut surface) = (vec![c], vec![s]);
    let cover = |m: &[u8], k: f32| m.as_chunks::<4>().0.iter().filter(|p| p[3] as f32 * k > 127.0).count() as f32 / (m.len() / 4) as f32;
    let target = cover(&color[0], 1.0);
    let mut size = SIZE;
    while size > 1 {
        let half = size / 2;
        let (pc, ps) = (color.last().unwrap(), surface.last().unwrap());
        let (mut nc, mut ns) = (Vec::with_capacity(half * half * 4), Vec::with_capacity(half * half * 4));
        for y in 0..half {
            for x in 0..half {
                let idx = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| ((y * 2 + dy) * size + x * 2 + dx) * 4);
                let coverage = idx.iter().map(|&i| pc[i + 3] as u32).sum::<u32>();
                for ch in 0..3 {
                    // Average in linear light, weighted by coverage.
                    let l = idx.iter().map(|&i| linear[pc[i + ch] as usize] * pc[i + 3] as f32).sum::<f32>() / coverage.max(1) as f32;
                    nc.push((l.powf(1.0 / 2.2) * 255.0 + 0.5) as u8);
                }
                nc.push((coverage / 4) as u8);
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
            for p in nc.as_chunks_mut::<4>().0 {
                p[3] = (p[3] as f32 * hi).min(255.0) as u8;
            }
        }
        color.push(nc);
        surface.push(ns);
        size = half;
    }
    if cutout {
        for (level, mip) in color.iter_mut().enumerate() {
            pad_cutout_edges(mip.as_chunks_mut::<4>().0, SIZE >> level);
        }
    }
    Layer { color, surface }
}

// Bilinear filtering samples RGB on both sides of the alpha test. Extend
// the pigment one texel into transparent space at every resolution so
// leaves and slender blades keep their colour instead of a black fringe.
// The sampler repeats. Only covered pixels can be sources, so this pass
// is independent of traversal order and never changes the silhouette.
fn pad_cutout_edges(pixels: &mut [[u8; 4]], size: usize) {
    for i in 0..pixels.len() {
        if pixels[i][3] != 0 { continue; }
        let (x, y) = (i % size, i / size);
        let (l, r) = ((x + size - 1) % size, (x + 1) % size);
        let (u, d) = ((y + size - 1) % size, (y + 1) % size);
        for (a, b) in [(l, y), (r, y), (x, u), (x, d), (l, u), (r, u), (l, d), (r, d)] {
            let [red, green, blue, alpha] = pixels[b * size + a];
            if alpha > 0 {
                pixels[i] = [red, green, blue, 0];
                break;
            }
        }
    }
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
    for p in out.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    (w as u32, h as u32, out)
}
