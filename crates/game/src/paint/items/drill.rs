//! Ember Drill. The pocket silhouette and the working model share the
//! colours of Kilnheart's scorched ironwork, enamel and glowing crucible.
use super::{Art, EMBER, Grid, ramp};

pub(crate) const IRON: [u32; 6] = [0x191521, 0x30293A, 0x4F485C, 0x788099, 0xAECBD3, 0xEDFFF2];
pub(crate) const JADE: [u32; 6] = [0x102935, 0x104A51, 0x08776D, 0x18C1A1, 0x5CDEBB, 0x90FFE2];
pub(crate) const BRASS: [u32; 6] = [0x502832, 0x89402C, 0xC56C30, 0xE79742, 0xFFD383, 0xFFF0AE];
pub(crate) const HEAT: [u32; 6] = EMBER.colors;

// One logical pixel per pair of texels. Keep the knuckle guard open on
// the right and the alternating light and dark facets of the auger clear.
#[rustfmt::skip]
const BODY: [&str; 14] = [
    ".............5",
    "...........541",
    "..........5214",
    ".....F...4321",
    "....EDed21542",
    "....C31bd4B1",
    "...d1###1fDC",
    "..E1#####1B",
    ".EDC1###1cB",
    ".DeeC1#dA.e",
    "..DB1a....d",
    "..d21....d",
    ".32b....d",
    "ec.bcecc",
];

pub(super) fn paint() -> Art {
    let inks = [ramp(IRON).finish(0.69, 0.0), ramp(JADE).finish(0.63, 0.0), ramp(BRASS).finish(0.58, 0.0)];
    let mut grid = Grid::new();
    grid.draw(1, 1, &BODY);
    let mut art = grid.render(&inks, true);
    // Ink the filament at full resolution inside the dark window. Use
    // the original stencil to keep the surrounding silhouette cold.
    art.each(|px, u, v| {
        let (x, y) = ((u * 32.0) as usize, (v * 32.0) as usize);
        // Taper the outline at the carbide point by a single texel. These
        // half-covered cells also keep the slot mip's interior opaque when
        // the cutout baker matches the silhouette's coverage.
        if y == 0 || (x == 31 && y < 4) {
            px.alpha(0.0)
        } else if grid.0[y / 2][x / 2] == b'#' {
            let shade = match (2 * y + 32 - x) % 9 {
                0 | 1 => 5,
                2 | 3 => 4,
                4 => 3,
                5 => 2,
                _ => 0,
            };
            EMBER.pixel(shade)
        } else {
            px
        }
    });
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::bake;

    #[test]
    fn small_slot_keeps_the_grip_glowing_core_and_dark_border() {
        let layer = bake(&paint());
        let full = layer.color[0].as_chunks::<4>().0;
        assert_eq!(full[24 * 32 + 8][3], 255, "grip must be opaque at full size");
        let pixels = layer.color[1].as_chunks::<4>().0;
        let surface = layer.surface[1].as_chunks::<4>().0;
        assert_eq!(pixels[12 * 16 + 4][3], 255, "grip faded in small slot");
        assert_eq!(pixels[12 * 16 + 7][3], 0, "guard filled in");
        assert!(surface.iter().filter(|p| p[3] > 64).count() >= 5);
        let border = pixels.iter().enumerate().filter(|(_, p)| p[3] == 255 && p[..3] == [0x22, 0x1e, 0x2e]);
        assert!(border.clone().count() > 20);
        for (i, _) in border {
            assert_eq!(surface[i][3], 0);
        }
    }
}
