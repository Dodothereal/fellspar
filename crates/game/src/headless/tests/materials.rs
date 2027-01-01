//! A repeatable daylight proof. Each patch is nine real blocks, including
//! cross-chunk joins. Keep ordinary exposure, shadows, bloom and reflections.

use super::*;
use fellspar_core::block::id::*;

const SWATCH: usize = 192;
type Board = [[u16; 6]; 6];

#[test]
#[ignore = "requires a GPU"]
fn material_boards_in_full_sun() {
    proof("material-board.png", [
        [SUN_SWARD, DUSK_SWARD, EMBER_SWARD, MIRE_SWARD, TEAL_SWARD, LOAM],
        [FELLSTONE, DARKFELL, BASALT, CHALK, SAND, SNOW],
        [LANTERN_PLANK, DUSK_PLANK, CINDER_PLANK, RIME_PLANK, FEN_PLANK, FELL_BRICK],
        [LIME_PLASTER, MARBLE_POLISHED, SALT, THATCH, FELT_WHITE, FELT_RED],
        [LANTERN_LOG, DUSK_LOG, CINDER_LOG, RIME_LOG, FEN_LOG, CLAY_ROOF],
        [COAL_SEAM, COPPER_SEAM, IRON_SEAM, FELLSPAR_SEAM, STARSTEEL_SEAM, SUNMETAL_SEAM],
    ]);
    proof("workshop-board.png", [
        [FELT_WHITE, FELT_GREY, FELT_INK, FELT_RED, FELT_OCHRE, FELT_MOSS],
        [FELT_TEAL, FELT_INDIGO, WOVEN_RUSHES, PARQUET, BOUND_BEAM, TIMBER_FRAME],
        [COPPER_PLATE, COPPER_PATINA, IRON_PLATE, STARSTEEL_PLATE, SUNMETAL_PLATE, KILN],
        [RUBBLE, MOSSY_BRICK, FELL_TILE, FELL_CARVED, ROSE_BRICK, CINDER_BRICK],
        [CHALK_BRICK, OCHRE_BRICK, DARK_BRICK, BASALT_BRICK, BASALT_PILLAR, SLATE_SHINGLE],
        [RIVER_PAVING, MARBLE_TILE, AZURE_TILE, SUNBELL_MOSAIC, BOOKSHELF, WICKLIGHT],
    ]);
    proof("wilds-board.png", [
        [HEATHER_SWARD, SAGE_SWARD, ROSE_SWARD, MOSS_SWARD, AMBER_SWARD, ASH_SWARD],
        [ROSESTONE, VERDIGRIS, PUMICE, SHALE, TRAVERTINE, JASPER],
        [OCHRESTONE, MARBLE, UNDERBONE, CINDERROCK, OCHRE_SAND, SCREE],
        [CLAY, MUD, TILLED, TILLED_WET, DEEP_ICE, ICE],
        [LANTERN_LEAF, DUSK_LEAF, CINDER_LEAF, RIME_LEAF, FEN_LEAF, BLOSSOM_LEAF],
        [GOLD_LEAF, WILLOW_LEAF, SILVER_LEAF, PLUM_LEAF, GLOWMOSS, LUMEN_CAP],
    ]);
}

fn proof(file: &str, board: Board) {
    let (w, h) = ((board[0].len() * SWATCH) as u32, (board.len() * SWATCH) as u32);
    let cfg = StreamConfig { detail: 3.0, horizon: 768.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, cfg, Quality::default());
    let mut scene = Scene {
        eye: DVec3::new(0.0, 100.0, 0.0),
        // Look almost vertically down. Keep north at the top even
        // when cos(pi / 2) rounds to a slightly negative number.
        pitch: -std::f32::consts::FRAC_PI_2 + 0.0001,
        fov_y: 2.0 * 0.60_f32.atan(),
        horizon: cfg.horizon as f32,
        days: 0.46,
        clouds: 0.0,
        ..Default::default()
    };
    st.settle(&scene);
    let mut y = 0;
    for z in -9..9 {
        for x in -9..9 {
            y = y.max(st.world.sky_at(x, z) + 3);
        }
    }
    for z in -9..9 {
        for x in -9..9 {
            let block = board[(z + 9) as usize / 3][(x + 9) as usize / 3];
            // A common dark backing makes holes in the canopies visible.
            if fellspar_core::block::reg().flags(block) & fellspar_core::block::F_LEAVES != 0 {
                st.world.set(x, y - 1, z, DARKFELL).unwrap();
            }
            st.world.set(x, y, z, block).unwrap();
        }
    }
    scene.eye.y = f64::from(y + 16);
    st.settle(&scene);
    st.renderer.cut();
    for _ in 0..24 {
        st.frame(&scene);
    }
    let pixels = read_pixels(&st.renderer.gpu, &st.target);
    if let Some(dir) = std::env::var_os("FELLSPAR_STILLS") {
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::PathBuf::from(dir).join(file);
        crate::save_png(path.to_str().unwrap(), w, h, &pixels);
    }
    for (row, blocks) in board.iter().enumerate() {
        for (column, &block) in blocks.iter().enumerate() {
            let mut rgb = [0.0; 3];
            let (mut sum, mut squares, mut hot, mut n) = (0.0, 0.0, 0.0, 0.0);
            let inset = 6..SWATCH - 6;
            for y in inset.clone() {
                for x in inset.clone() {
                    let i = (row * SWATCH + y) * w as usize + column * SWATCH + x;
                    let p = &pixels[4 * i..4 * i + 3];
                    if p.iter().any(|&v| v >= 250) { hot += 1.0; }
                    for c in 0..3 { rgb[c] += f64::from(p[c]); }
                    let l = 0.21 * f64::from(p[0]) + 0.72 * f64::from(p[1]) + 0.07 * f64::from(p[2]);
                    sum += l;
                    squares += l * l;
                    n += 1.0;
                }
            }
            let [r, g, b] = rgb.map(|c| c / n);
            let sd = (squares / n - (sum / n).powi(2)).sqrt();
            let name = &fellspar_core::block::reg().def(block).name;
            println!("{name} [{r:.0}, {g:.0}, {b:.0}] deviation {sd:.1}, hot {:.1}%", 100.0 * hot / n);
            // Leave room for backend differences and individual glints.
            // Snow and cloth sit close to white. A vein should pull focus
            // from the quiet rock around it, even in a greyscale capture.
            let min_sd = match block {
                FELT_WHITE..=FELT_INDIGO => 1.0,
                SNOW | LIME_PLASTER | MARBLE | MARBLE_POLISHED | SALT | CHALK | SAND | ICE => 2.0,
                COAL_SEAM | COPPER_SEAM | IRON_SEAM | FELLSPAR_SEAM | STARSTEEL_SEAM | SUNMETAL_SEAM => 17.0,
                _ => 6.0,
            };
            assert!(sd > min_sd, "{name} lost detail in the sun ({sd:.1})");
            let max_hot = if block == WICKLIGHT { 0.65 } else { 0.35 };
            assert!(hot < n * max_hot, "{name} has {:.1}% near-white or saturated highlights", hot * 100.0 / n);
            if matches!(block, SUN_SWARD | DUSK_SWARD | EMBER_SWARD | MIRE_SWARD | TEAL_SWARD) {
                assert!(r.max(g).max(b) < 225.0, "{name} overwhelms other materials in full sun");
            }
        }
    }
}
