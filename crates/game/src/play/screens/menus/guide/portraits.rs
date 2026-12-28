//! Field marks in the colours of the in-world animals. Mirror each half
//! across the centre of the well, drawing on the same grid as the landscapes.
use super::{Ink, Rect, Ui};

pub(super) struct Portrait {
    inks: [u32; 5],
    left: [&'static [u8; 8]; 16],
}

impl Portrait {
    pub(super) fn draw(&self, ui: &mut Ui, slot: Rect) {
        ui.well(slot, false, false);
        ui.rect(slot.inset(3.0), Ink::rgb(0x293841));
        for (row, cells) in self.left.iter().enumerate() {
            for (col, &cell) in cells.iter().enumerate() {
                if cell == b'.' { continue; }
                let ink = Ink::rgb(self.inks[(cell - b'0') as usize]);
                for x in [col, 15 - col] {
                    ui.rect(Rect::new(slot.x + 4.0 + x as f32 * 5.0, slot.y + 4.0 + row as f32 * 5.0, 5.0, 5.0), ink);
                }
            }
        }
    }
}

pub(super) const HART: Portrait = Portrait {
    inks: [0x211923, 0x844732, 0xD17B44, 0xF5AE5F, 0xFFEAC1],
    left: [
        b".4......", b".3..4...", b".33.3...", b"..333.4.",
        b"....313.", b".....1..", b"233..122", b".1422233",
        b"..122232", b"....2432", b"....1022", b"....1223",
        b".....143", b".....240", b"......14", b"......12",
    ],
};

pub(super) const FOX: Portrait = Portrait {
    inks: [0x162039, 0x415780, 0x81A6D0, 0xC6E3FF, 0xFFFAED],
    left: [
        b"........", b".3......", b".33.....", b".313....",
        b".3103223", b".3102324", b".2233334", b".3332234",
        b"23230034", b".2444234", b"34444444", b".2444440",
        b"....3441", b".....244", b"......23", b"........",
    ],
};

pub(super) const BIRD: Portrait = Portrait {
    inks: [0x171C35, 0x587BA3, 0x42B9C1, 0xF48B40, 0xFFF0C9],
    left: [
        b"........", b"........", b"1.......", b"01......",
        b".022....", b"101222.3", b".0133224", b"10141320",
        b".0144434", b"..1..443", b"......12", b"......21",
        b".....211", b".....01.", b"........", b"........",
    ],
};

pub(super) const RAY: Portrait = Portrait {
    inks: [0x1C2758, 0x365398, 0x5279C1, 0x7BFFEF, 0xFFBD6E],
    left: [
        b"........", b"......22", b".....212", b"....2311",
        b"..221103", b".2310314", b"31031113", b".2111211",
        b"..212301", b"....2101", b".....212", b"......21",
        b".......2", b".......3", b".......2", b".......3",
    ],
};
