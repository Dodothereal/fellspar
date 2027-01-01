//! Test what reaches the sampler, after contact shade, quantization and
//! mip filtering. Thresholds and visual examples live in docs/TEXTURES.md.
use super::book::{Family, family};
use super::*;
use Tex::*;

// First 8-bit alpha to pass the terrain cutout threshold of 0.42.
const VISIBLE: u8 = 108;

#[test]
fn the_atlas_has_one_painting_per_layer_and_complete_mips() {
    for &t in Tex::ALL {
        let painters = u8::from(nature::paint(t).is_some()) + u8::from(craft::paint(t).is_some());
        assert_eq!(painters, u8::from(t != Missing), "{t:?} painters");
    }
    let atlas = paint_all();
    let mut seen = std::collections::HashSet::new();
    for (index, layer) in atlas.iter().enumerate() {
        assert!(seen.insert(&layer.color[0]), "duplicate colour layer {index}");
        assert_eq!(layer.color.len(), mip_count() as usize);
        assert_eq!(layer.surface.len(), layer.color.len());
        for (mip, (color, surface)) in layer.color.iter().zip(&layer.surface).enumerate() {
            assert_eq!(color.len(), (SIZE >> mip).pow(2) * 4);
            assert_eq!(surface.len(), color.len());
        }
    }
}

#[test]
fn transparent_pigment_cannot_tint_a_mip_or_grow_a_silhouette() {
    let mut art = Art::fill(0.0, |_, _| Px::new(hex(0xFF00AA), 0.0).alpha(0.0));
    art.rgb[0] = hex(0x547448);
    art.alpha[0] = 1.0;
    let layer = bake(&art);
    let texels = layer.color[0].as_chunks::<4>().0;
    assert_eq!(texels[0], [0x54, 0x74, 0x48, 255]);
    assert!(texels[1..].iter().all(|p| p[3] == 0));
    for at in [1, SIZE, SIZE - 1, SIZE * SIZE - 1] {
        assert_eq!(texels[at], [0x54, 0x74, 0x48, 0], "edge {at}");
    }
    assert_eq!(texels[2], [255, 0, 170, 0], "padding spread beyond one texel");
    assert_eq!(&layer.color[1][..3], &[0x54, 0x74, 0x48]);
}

fn luma(p: &[u8; 4]) -> f32 {
    0.21 * p[0] as f32 + 0.72 * p[1] as f32 + 0.07 * p[2] as f32
}

fn contrast(mip: &[u8]) -> f32 {
    let pixels = mip.as_chunks::<4>().0;
    let values = pixels.iter().filter(|p| p[3] >= VISIBLE).map(luma);
    let count = values.clone().count() as f32;
    let mean = values.clone().sum::<f32>() / count;
    (values.map(|v| (v - mean).powi(2)).sum::<f32>() / count).sqrt()
}

// Include both joins. Ignore silhouette edges, which are deliberate.
fn edges(mip: &[u8], side: usize) -> [f32; 2] {
    let px = mip.as_chunks::<4>().0;
    std::array::from_fn(|axis| {
        let mut sum = 0.0;
        let mut count = 0;
        for (i, p) in px.iter().enumerate() {
            let (x, y) = (i % side, i / side);
            let q = &px[if axis == 0 { y * side + (x + 1) % side } else { (i + side) % px.len() }];
            if p[3] >= VISIBLE && q[3] >= VISIBLE {
                sum += (luma(p) - luma(q)).abs();
                count += 1;
            }
        }
        sum / count as f32
    })
}

// A one-pixel fleck is brighter (or darker) than *all* four neighbours.
// Check across the wrap and allow connected strokes, even high-contrast ones.
fn flecks(pixels: &[[u8; 4]]) -> usize {
    let mut count = 0;
    for (i, p) in pixels.iter().enumerate() {
        let (x, y) = (i % SIZE, i / SIZE);
        let adjacent = [
            y * SIZE + (x + 1) % SIZE,
            y * SIZE + (x + SIZE - 1) % SIZE,
            (i + SIZE) % pixels.len(),
            (i + pixels.len() - SIZE) % pixels.len(),
        ].map(|j| luma(p) - luma(&pixels[j]));
        if adjacent.iter().all(|&d| d > 20.0) || adjacent.iter().all(|&d| d < -20.0) {
            count += 1;
        }
    }
    count
}

#[test]
fn broad_materials_read_at_eight_pixels_without_speckle_up_close() {
    for &t in Tex::ALL {
        // Min and max standard deviation at 8x8, then max mean edge
        // contrast at full size. Allow extra contrast for cut leaves
        // and the lines that separate boards and courses of masonry.
        let (range, limit) = match family(t) {
            Family::Ground => (3.0..11.5, 8.5),
            Family::Canopy => (6.0..17.0, 11.0),
            Family::Masonry => (3.0..16.0, 12.0),
            Family::Fabric if t != WovenRushes && t != Thatch => (1.0..5.5, 2.5),
            _ if matches!(t, LanternPlank | DuskPlank | CinderPlank | RimePlank | FenPlank) => (4.0..12.0, 9.0),
            _ => continue,
        };
        let layer = bake(&paint(t));
        let coarse = contrast(&layer.color[2]);
        assert!(range.contains(&coarse), "{t:?} 8px contrast {coarse}");
        let [x, y] = edges(&layer.color[0], SIZE);
        assert!((x + y) * 0.5 <= limit, "{t:?} busy edges ({x}, {y})");
        if family(t) == Family::Ground {
            let pixels = layer.color[0].as_chunks::<4>().0;
            let sat = pixels.iter().map(|p| {
                let hi = *p[..3].iter().max().unwrap();
                (hi - p[..3].iter().min().unwrap()) as f32 / hi.max(1) as f32
            }).sum::<f32>() / pixels.len() as f32;
            assert!(sat <= 0.60, "{t:?} saturation {sat}");
            assert!(contrast(&layer.color[0]) <= 16.0, "{t:?} harsh contrast");
            let isolated = flecks(pixels);
            assert!(isolated <= 12, "{t:?} has {isolated} isolated flecks");
        }
    }
}

fn average(t: Tex) -> [f32; 3] {
    let layer = bake(&paint(t));
    let px = layer.color[0].as_chunks::<4>().0.iter().filter(|p| p[3] >= VISIBLE);
    std::array::from_fn(|c| px.clone().map(|p| p[c] as f32).sum::<f32>() / px.clone().count() as f32)
}

fn check_pair(a: Tex, b: Tex, limit: f32) {
    for (x, y) in average(a).into_iter().zip(average(b)) {
        assert!((x - y).abs() <= limit, "{a:?} and {b:?} diverged ({x}, {y})");
    }
}

#[test]
fn field_colours_belong_together_and_worked_materials_keep_their_pigment() {
    for (a, b) in [
        (SunSward, SunGrass), (DuskSward, DuskGrass), (EmberSward, EmberGrass), (TealSward, TealGrass),
        (Fellstone, FellBrick), (Darkfell, DarkBrick), (Chalk, ChalkBrick), (Ochrestone, OchreBrick),
        (Basalt, BasaltBrick), (Marble, MarblePolished), (Rosestone, RoseBrick),
        (LanternRing, LanternPlank), (DuskRing, DuskPlank), (CinderRing, CinderPlank),
        (RimeRing, RimePlank), (FenRing, FenPlank),
    ] {
        check_pair(a, b, 13.0);
    }
    // These meet in an unusually exposed transition at the orchard inn.
    check_pair(DuskSward, EmberSward, 32.0);
    let [r, g, b] = average(Fellstone);
    assert!((r - b).abs() < 12.0 && (r - g).abs() < 8.0, "stone lost its neutral base");
    for (light, dark) in [(FeltWhite, FeltGrey), (FeltGrey, FeltInk)] {
        let brightness = |t| {
            let [r, g, b] = average(t);
            0.21 * r + 0.72 * g + 0.07 * b
        };
        assert!(brightness(light) > brightness(dark) + 32.0, "{light:?} and {dark:?} too close");
    }
}

#[test]
fn distant_marble_landmarks_stay_pale_against_rock_and_trees() {
    // At the range of playtest's tower, individual checks merge. Compare
    // the actual last mip so a dark inlay cannot swallow the whole face.
    let distant = |t| {
        let layer = bake(&paint(t));
        luma(layer.color.last().unwrap().first_chunk().unwrap())
    };
    let marbles = [Marble, MarblePolished, MarbleTile].map(|t| (t, distant(t)));
    for backdrop in [Fellstone, SunSward, DuskSward, EmberSward, LanternLeaf, DuskLeaf] {
        let ground = distant(backdrop);
        for (stone, brightness) in marbles {
            let gap = brightness - ground;
            assert!(gap >= 32.0, "{stone:?} fades into {backdrop:?} at 1px (gap {gap:.1})");
        }
    }
}

#[test]
fn rings_boards_and_ore_have_different_greyscale_signatures() {
    for (ring, plank) in [
        (LanternRing, LanternPlank), (DuskRing, DuskPlank), (CinderRing, CinderPlank),
        (RimeRing, RimePlank), (FenRing, FenPlank),
    ] {
        let [x, y] = edges(&bake(&paint(plank)).color[0], SIZE);
        assert!(y > 2.0 * x, "{plank:?} lost the grain");
        let [x, y] = edges(&bake(&paint(ring)).color[0], SIZE);
        assert!(x.max(y) < 1.5 * x.min(y), "{ring:?} lost the rounded cut");
    }
    for &t in Tex::ALL {
        if family(t) == Family::Seam {
            let coarse = contrast(&bake(&paint(t)).color[2]);
            assert!(coarse > 12.0, "{t:?} disappears into plain rock");
        }
    }
}
