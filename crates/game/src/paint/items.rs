//! Pocket-sized pixel art. Icons share the very same silhouette in a slot,
//! in the player's hand and as drops on the ground.

use super::brush::{Art, Px, hex};
use fellspar_core::item::{FIRST_ITEM, it};

mod gear;
mod provisions;
mod relics;
pub(crate) mod drill;
mod resources;
mod skins;

pub(crate) use relics::relic_colors;
pub use skins::{Skin, paint_skin};

/// Six hand-picked inks from deepest shadow to glint. Only the light end of
/// a luminous ramp burns brightly, so even a glowing blade keeps its facets.
#[derive(Clone, Copy)]
struct Ramp {
    colors: [u32; 6],
    gloss: f32,
    glow: f32,
}

const fn ramp(colors: [u32; 6]) -> Ramp {
    Ramp {
        colors,
        gloss: 0.1,
        glow: 0.0,
    }
}

impl Ramp {
    const fn finish(self, gloss: f32, glow: f32) -> Self {
        Self { gloss, glow, ..self }
    }

    fn pixel(self, shade: u8) -> Px {
        let light = shade as f32 / 5.0;
        Px::new(hex(self.colors[shade as usize]), 0.12 + light * 0.18)
            .gloss(self.gloss)
            .glow(self.glow * light)
    }
}

const FLINT: Ramp = ramp([0x282535, 0x403E51, 0x605C70, 0x878698, 0xAFB1BE, 0xE2DFD7]).finish(0.26, 0.0);
const COPPER: Ramp = ramp([0x53263A, 0x8B3941, 0xC45A3C, 0xF0874D, 0xFFB968, 0xFFE1A8]).finish(0.54, 0.0);
const IRON: Ramp = ramp([0x293144, 0x465678, 0x7286A0, 0xA6BACA, 0xDBE9E9, 0xFFFFF1]).finish(0.64, 0.0);
const SPAR: Ramp = ramp([0x202B64, 0x2F53AD, 0x228FE4, 0x3DCEE6, 0x95FFF3, 0xF4FFFF]).finish(0.72, 0.32);
const STAR: Ramp = ramp([0x32205A, 0x553592, 0x7256CF, 0xA484F5, 0xDCBCFF, 0xFFF4FF]).finish(0.77, 0.24);
const GOLD: Ramp = ramp([0x64313C, 0xA5522D, 0xDA8125, 0xFFB637, 0xFFE572, 0xFFFAC9]).finish(0.56, 0.05);
const HIDE: Ramp = ramp([0x462334, 0x713238, 0x98482F, 0xBE693B, 0xDF9252, 0xF8BF76]);
const WOOD: Ramp = ramp([0x482733, 0x73402F, 0xA46239, 0xD2904D, 0xF5BD72, 0xFFE1A1]);
const TEAL: Ramp = ramp([0x1C2841, 0x1D4553, 0x22676A, 0x409891, 0x7BD4BB, 0xBFF8D6]);
const IVORY: Ramp = ramp([0x4B3741, 0x826058, 0xB89273, 0xE2C497, 0xFFE5B6, 0xFFF7DB]);
const LEAF: Ramp = ramp([0x26373C, 0x305846, 0x47804D, 0x84AD47, 0xC2D95B, 0xF4F99E]);
const EMBER: Ramp = ramp([0x542336, 0x9E2931, 0xE14222, 0xFF7C28, 0xFFCB46, 0xFFF4A2]).finish(0.3, 0.84);

// Stencils use 0-5 for the main material, A-F and a-f for two accent
// materials. Dots leave earlier paint intact. # cuts a dark inner seam.
fn ink(mark: u8, inks: &[Ramp]) -> Px {
    match mark {
        b'0'..=b'5' => inks[0].pixel(mark - b'0'),
        b'A'..=b'F' => inks[1].pixel(mark - b'A'),
        b'a'..=b'f' => inks[2].pixel(mark - b'a'),
        b'#' => Px::new(hex(0x221E2E), 0.04),
        b'.' => Px::new(hex(0x221E2E), 0.0).alpha(0.0),
        _ => panic!("unknown stencil mark {}", mark as char),
    }
}

struct Grid([[u8; 16]; 16]);

impl Grid {
    fn new() -> Self {
        Self([[b'.'; 16]; 16])
    }

    fn draw(&mut self, x: usize, y: usize, rows: &[&str]) {
        for (dy, row) in rows.iter().enumerate() {
            for (dx, mark) in row.bytes().enumerate() {
                if mark != b'.' {
                    self.0[y + dy][x + dx] = mark;
                }
            }
        }
    }

    fn render(&self, inks: &[Ramp], outline: bool) -> Art {
        // One logical pixel of ink, keeping diagonal corners open. Use the
        // original grid for the neighbour test so the stroke never spreads.
        Art::fill(0.16, |u, v| {
            let (x, y) = ((u * 16.0) as usize, (v * 16.0) as usize);
            let mark = self.0[y][x];
            if outline
                && mark == b'.'
                && ((x > 0 && self.0[y][x - 1] != b'.')
                    || (x < 15 && self.0[y][x + 1] != b'.')
                    || (y > 0 && self.0[y - 1][x] != b'.')
                    || (y < 15 && self.0[y + 1][x] != b'.'))
            {
                return ink(b'#', inks);
            }
            ink(mark, inks)
        })
    }
}

/// Centre the drawing vertically in the 14-pixel field inside the outline.
fn icon(inks: &[Ramp], rows: &[&str]) -> Art {
    let mut grid = Grid::new();
    grid.draw(1, (16 - rows.len()) / 2, rows);
    grid.render(inks, true)
}

pub fn count() -> usize {
    (it::EMBER_DRILL - FIRST_ITEM + 1) as usize
}

pub fn paint(id: u16) -> Art {
    match id {
        it::HAFT..=it::OLD_CORE => resources::paint(id),
        it::BRAMBLEBERRIES..=it::BARLEY_SHEAF => provisions::paint(id),
        it::FLINT_PICK..=it::PAIL_EMBER => gear::paint(id),
        it::BRIAR_CLEAVER..=it::STAR_MANTLE => relics::paint(id),
        it::EMBER_DRILL => drill::paint(),
        _ => Art::fill(0.0, |u, _| Px::new(if u < 0.5 { hex(0xFF00AA) } else { hex(0x101010) }, 0.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::brush::SIZE;
    use fellspar_core::item::{Use, catalogue, item};

    #[test]
    fn icons_are_unique_cutouts_with_a_common_tool_grip() {
        let ids = catalogue().into_iter().filter(|&id| id >= FIRST_ITEM);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            let art = paint(id);
            let (pixels, _) = art.bake();
            assert!(seen.insert(pixels), "duplicate icon for {id}");
            assert!(art.alpha.contains(&0.0) && art.alpha.contains(&1.0), "invalid icon for {id}");
            if matches!(item(id).does, Use::Tool { .. }) {
                let grip = (12 * SIZE / 16) * SIZE + 4 * SIZE / 16;
                assert_eq!(art.alpha[grip], 1.0, "missing grip for {id}");
            }
        }
        assert_eq!(seen.len(), count());
    }

    #[test]
    fn skin_layers_match_their_indices_and_only_masks_have_holes() {
        for (index, skin) in Skin::ALL.iter().copied().enumerate() {
            assert_eq!(skin as usize, index);
            let art = paint_skin(skin);
            assert!(art.alpha.contains(&1.0));
            let mask = matches!(skin, Skin::Wing | Skin::Smoke | Skin::Spark | Skin::Puff | Skin::Canopy | Skin::Roundel);
            assert_eq!(art.alpha.contains(&0.0), mask, "{skin:?}");
        }
    }
}
