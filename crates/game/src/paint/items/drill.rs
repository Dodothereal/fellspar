//! Ember Drill. The pocket silhouette and the working model share the
//! colours of Kilnheart's scorched ironwork, enamel and glowing crucible.
use super::{Art, EMBER, Grid, ramp};

pub(crate) const IRON: [u32; 6] = [0x221E2E, 0x343542, 0x535762, 0x858B8B, 0xA6B4AE, 0xDEDCCD];
pub(crate) const JADE: [u32; 6] = [0x1B3035, 0x254648, 0x326A62, 0x4B9481, 0x7AC1A1, 0xB0D5BB];
pub(crate) const BRASS: [u32; 6] = super::BRASS.colors;
pub(crate) const HEAT: [u32; 6] = EMBER.colors;

// One logical pixel per pair of texels. Keep the knuckle guard open on
// the right and the alternating light and dark facets of the auger clear.
#[rustfmt::skip]
const BODY: [&str; 14] = [
    ".............5",
    "...........451",
    "..........3214",
    ".....e...4432",
    "....EDee21342",
    "...EDD#bd321",
    "...Dd###1DCc",
    "..Ec#####CB",
    ".EDC1###1cb",
    ".Dddc1#DB.d",
    "..CC1a....d",
    "..431....d",
    ".32b....d",
    "dc.bcdcc",
];

// Two turns of the hot wire. The narrow yellow ridges sit inside the
// orange bands, with a strip of cold crucible between them.
const COIL: [&[u8; 10]; 10] = [
    b"0000210000",
    b"0000320000",
    b"0045432100",
    b"0024554300",
    b"1111234553",
    b"4321111232",
    b"0054321100",
    b"0034554300",
    b"0000340000",
    b"0000120000",
];

pub(super) fn paint() -> Art {
    let inks = [ramp(IRON).finish(0.33, 0.0), ramp(JADE).finish(0.23, 0.0), super::BRASS];
    let mut grid = Grid::new();
    grid.draw(1, 1, &BODY);
    let mut art = grid.render(&inks);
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
            EMBER.pixel(COIL[y - 12][x - 10] - b'0')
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
