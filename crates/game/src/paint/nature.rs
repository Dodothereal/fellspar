//! Natural materials combine 16 by 16 masses with 32 by 32 fragments,
//! bevels, roots and leaves. The same drawings supply the relief maps.

use super::brush::{Art, Px, SIZE, hex};
use fellspar_core::tex::Tex;
use pixel::*;

mod caves;
mod crops;
mod ground;
mod minerals;
mod pixel;
mod plants;
mod stone;
mod trees;
mod wilds;

pub fn paint(t: Tex) -> Option<Art> {
    ground::paint(t)
        .or_else(|| wilds::paint(t))
        .or_else(|| minerals::paint(t))
        .or_else(|| stone::paint(t))
        .or_else(|| trees::paint(t))
        .or_else(|| plants::paint(t))
        .or_else(|| crops::paint(t))
        .or_else(|| caves::paint(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Tex::*;

    #[test]
    fn natural_faces_have_distinct_drawings_and_expected_coverage() {
        let mut images = std::collections::HashSet::new();
        let wilds = &Tex::ALL[HeatherSward as usize..=Agave as usize];
        for &t in Tex::ALL[Fellstone as usize..=TilledWet as usize].iter().chain(wilds) {
            if matches!(t, LanternPlank | DuskPlank | CinderPlank | RimePlank | FenPlank) {
                continue;
            }
            let a = paint(t).unwrap_or_else(|| panic!("missing {t:?}"));
            let count = a.alpha.iter().filter(|&&alpha| alpha > 0.42).count();
            let leaf = matches!(t, LanternLeaf | DuskLeaf | CinderLeaf | RimeLeaf | FenLeaf)
                || (BlossomLeaf..=PlumLeaf).contains(&t);
            if leaf {
                assert!((SIZE * SIZE / 2..SIZE * SIZE).contains(&count), "{t:?}");
            } else if (SunGrass..=Bluebean3).contains(&t) || (Heather..=Agave).contains(&t) {
                assert!((1..SIZE * SIZE).contains(&count), "{t:?}");
                if !matches!(t, HangingVine | Mirepad) {
                    assert!(a.alpha[SIZE * (SIZE - 1)..].contains(&1.0), "floating {t:?}");
                }
            } else {
                assert_eq!(count, SIZE * SIZE, "hole in {t:?}");
            }
            assert!(images.insert(a.bake().0), "duplicate {t:?}");
        }
    }

    #[test]
    fn wilds_cutouts_keep_their_silhouettes_at_eight_pixels() {
        let mut silhouettes = std::collections::HashSet::new();
        for &t in &Tex::ALL[BlossomLeaf as usize..=Agave as usize] {
            let material = crate::paint::material(t);
            let leaf = t <= PlumLeaf;
            assert_eq!(material.sway, if leaf { 2.0 } else { 1.0 }, "{t:?}");
            assert!(material.sheer > 0.0, "{t:?}");
            let layer = crate::paint::bake(&crate::paint::paint(t));
            let mask = layer.color[2].as_chunks::<4>().0.iter().map(|px| px[3] > 127).collect::<Vec<_>>();
            let covered = mask.iter().filter(|&&b| b).count();
            let expected = if leaf { 32..64 } else { 10..48 };
            assert!(expected.contains(&covered), "{t:?} covers {covered}/64");
            assert!(silhouettes.insert(mask), "duplicate silhouette for {t:?}");
        }
    }

    #[test]
    fn small_facets_preserve_cutouts_and_emission() {
        let p = palette([0x9898CD; 7]);
        let mut a = Art::blank();
        fine(&mut a, &p.map(|px| px.glow(0.7)), 31, 31, &[".3", "2"]);
        let previous = a.clone();
        trace(&mut a, &palette([0xFEFFFF; 7]), 31, 31, &["66", "66"]);
        assert_eq!(a.glow, previous.glow);
        assert_eq!(a.alpha, previous.alpha);
        for i in 0..SIZE * SIZE {
            assert_eq!(a.rgb[i] != previous.rgb[i], previous.alpha[i] != 0.0);
        }
    }

    #[test]
    fn ground_clusters_survive_at_eight_pixels_per_block() {
        // At this mip, a single pixel covers a four-by-four patch. Check
        // the contrast of whole patches so isolated glints cannot pass.
        for t in [
            Fellstone, Darkfell, Chalk, Ochrestone, Basalt, Loam, Sand, OchreSand, Scree,
            SunSward, DuskSward, EmberSward, MireSward, TealSward,
            HeatherSward, SageSward, RoseSward, MossSward, AmberSward, AshSward,
            Rosestone, Verdigris, Pumice, Shale, Travertine, Jasper,
        ] {
            let layer = crate::paint::bake(&crate::paint::paint(t));
            let mip = &layer.color[2];
            let brightness = || mip.as_chunks::<4>().0.iter().map(|p| {
                0.21 * p[0] as f32 + 0.72 * p[1] as f32 + 0.07 * p[2] as f32
            });
            let n = (mip.len() / 4) as f32;
            let mean = brightness().sum::<f32>() / n;
            let deviation = (brightness().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
            assert!((7.0..22.0).contains(&deviation), "{t:?} contrast {deviation}");
        }
    }

    #[test]
    fn mirrored_cliffs_do_not_form_chevrons() {
        // Compare both diagonals one coarse paint cell apart. If one
        // direction is much smoother, mirroring joins those lines into Vs.
        for t in [Basalt, Darkfell, Fellstone, Loam, Scree] {
            let a = crate::paint::paint(t);
            let luma = |i: usize| {
                let [r, g, b] = a.rgb[i];
                0.21 * r + 0.72 * g + 0.07 * b
            };
            let difference = |dx: usize| {
                (0..SIZE * SIZE).map(|i| {
                    let x = (i % SIZE + dx) % SIZE;
                    let y = (i / SIZE + 2) % SIZE;
                    (luma(i) - luma(y * SIZE + x)).abs()
                }).sum::<f32>()
            };
            let (left, right) = (difference(SIZE - 2), difference(2));
            assert!(left.max(right) < 1.3 * left.min(right), "{t:?} diagonal bias {left} / {right}");
        }
    }

    #[test]
    fn exposed_banks_and_seams_keep_their_host_material() {
        let soil = paint(Loam).unwrap();
        for t in [
            SunSwardSide, DuskSwardSide, EmberSwardSide, MireSwardSide, TealSwardSide, SnowSide,
            HeatherSwardSide, SageSwardSide, RoseSwardSide, MossSwardSide, AmberSwardSide, AshSwardSide,
        ] {
            let bank = paint(t).unwrap();
            let below_roots = 20 * SIZE..;
            assert_eq!(bank.rgb[below_roots.clone()], soil.rgb[below_roots.clone()], "{t:?}");
            assert_eq!(bank.height[below_roots.clone()], soil.height[below_roots], "{t:?}");
        }
        for (host, ores) in [(Fellstone, [CoalSeam, CopperSeam, IronSeam]), (Darkfell, [FellsparSeam, StarsteelSeam, SunmetalSeam])] {
            let rock = paint(host).unwrap();
            for ore in ores {
                let vein = paint(ore).unwrap();
                let intact = (0..SIZE * SIZE).filter(|&i| vein.rgb[i] == rock.rgb[i] && vein.height[i] == rock.height[i]).count();
                assert!((SIZE * SIZE / 2..SIZE * SIZE).contains(&intact), "{ore:?} host pixels {intact}");
                assert_eq!(vein.glow.iter().any(|&g| g > 0.0), host == Darkfell, "{ore:?}");
            }
        }
    }

    #[test]
    fn crops_fill_out_at_each_stage() {
        for stages in [
            [Barley0, Barley1, Barley2, Barley3],
            [Emberroot0, Emberroot1, Emberroot2, Emberroot3],
            [Bluebean0, Bluebean1, Bluebean2, Bluebean3],
        ] {
            let coverage = stages.map(|t| paint(t).unwrap().alpha.iter().filter(|&&x| x > 0.42).count());
            assert!(coverage.windows(2).all(|pair| pair[0] < pair[1]), "{stages:?} {coverage:?}");
        }
    }
}
