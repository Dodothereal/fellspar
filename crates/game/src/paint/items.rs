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
pub(crate) struct Ramp {
    pub(crate) colors: [u32; 6],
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

    pub(crate) fn emission(self, shade: u8) -> f32 {
        self.glow * (shade as f32 / 5.0)
    }

    fn pixel(self, shade: u8) -> Px {
        let light = shade as f32 / 5.0;
        Px::new(hex(self.colors[shade as usize]), 0.12 + light * 0.18)
            .gloss(self.gloss)
            .glow(self.emission(shade))
    }
}

// The first ink doubles as the cut edge. Keep its local hue even in
// shadow, with room for a brighter facet on the metal and crystal ramps.
const FLINT: Ramp = ramp([0x24232B, 0x373542, 0x4B4857, 0x615F70, 0x85838F, 0xBDB9B6]).finish(0.13, 0.0);
const COPPER: Ramp = ramp([0x39252B, 0x6E3E35, 0x965037, 0xBA6B46, 0xD88B59, 0xEFB984]).finish(0.31, 0.0);
pub(crate) const IRON: Ramp = ramp([0x232831, 0x3E4652, 0x5E6870, 0x858B8B, 0xABB4AF, 0xDCDCCC]).finish(0.36, 0.0);
const SPAR: Ramp = ramp([0x202C42, 0x2C496A, 0x386F96, 0x4F9DB4, 0x84CDC9, 0xC5E7D6]).finish(0.4, 0.17);
const STAR: Ramp = ramp([0x292233, 0x493A60, 0x6B538A, 0x8974AF, 0xB6A3CC, 0xE6D7DD]).finish(0.42, 0.13);
const GOLD: Ramp = ramp([0x3F2B27, 0x80502F, 0xAE712F, 0xD29A3C, 0xE7BB5D, 0xF5DC98]).finish(0.34, 0.04);
pub(crate) const BRASS: Ramp = ramp([0x382629, 0x684433, 0x976438, 0xC7904E, 0xDEB26D, 0xF0D799]).finish(0.3, 0.0);
pub(crate) const HIDE: Ramp = ramp([0x362329, 0x593332, 0x7B4537, 0x9E5E42, 0xBD8054, 0xD5A06F]).finish(0.07, 0.0);
pub(crate) const WOOD: Ramp = ramp([0x35252A, 0x583931, 0x805336, 0xA97950, 0xC99563, 0xDFB882]).finish(0.06, 0.0);
const TEAL: Ramp = ramp([0x202E33, 0x2D4949, 0x426B63, 0x5D9181, 0x88BCA0, 0xB9D2AC]).finish(0.14, 0.0);
pub(crate) const IVORY: Ramp = ramp([0x3B3030, 0x6E5246, 0xA47E5B, 0xC7A47A, 0xE1C597, 0xF2E2BD]).finish(0.09, 0.0);
const LEAF: Ramp = ramp([0x242E29, 0x354A39, 0x536F45, 0x758F58, 0x9FAE62, 0xC7CC82]).finish(0.04, 0.0);
const EMBER: Ramp = ramp([0x37232B, 0x7E3730, 0xBB4A2C, 0xE07332, 0xF1A744, 0xFADA85]).finish(0.16, 0.62);

// Icons and the articulated first-person models dress each tier alike.
pub(crate) const TOOL_METALS: [Ramp; 5] = [FLINT, COPPER, IRON, SPAR, STAR];
pub(crate) const TOOL_BINDINGS: [Ramp; 5] = [IVORY, TEAL, BRASS, GOLD, SPAR];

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

    fn render(&self, inks: &[Ramp]) -> Art {
        // One logical pixel of ink, keeping diagonal corners open. Use the
        // original grid for the neighbour test so the stroke never spreads.
        let edge = Px::new(hex(inks[0].colors[0]), 0.08).gloss(0.04);
        Art::fill(0.1, |u, v| {
            let (x, y) = ((u * 16.0) as usize, (v * 16.0) as usize);
            let mark = self.0[y][x];
            if mark == b'.'
                && ((x > 0 && self.0[y][x - 1] != b'.')
                    || (x < 15 && self.0[y][x + 1] != b'.')
                    || (y > 0 && self.0[y - 1][x] != b'.')
                    || (y < 15 && self.0[y + 1][x] != b'.'))
            {
                return edge;
            }
            ink(mark, inks)
        })
    }
}

/// Centre the drawing vertically in the 14-pixel field inside the outline.
fn icon(inks: &[Ramp], rows: &[&str]) -> Art {
    let mut grid = Grid::new();
    grid.draw(1, (16 - rows.len()) / 2, rows);
    grid.render(inks)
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
