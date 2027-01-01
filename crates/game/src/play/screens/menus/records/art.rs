//! Record jackets, the gramophone and its moving parts. A point on the
//! platter follows a projected circle. Browsing changes only the sleeve
//! and the light outside, leaving the disc under the needle alone.

use super::*;
use std::sync::OnceLock;
mod covers;
mod room;

const KEYS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+=!?@#%^&*()[]{};:,.<>~|_/-";
#[rustfmt::skip]
const SWATCHES: [u32; KEYS.len()] = [
    0x2C375D, 0x384A7D, 0x4D69A0, 0x8489B5, 0xDA91A2, 0xFEAB79, 0xFFD48A, 0xFFF7CD, // 01234567
    0xA26A87, 0x62527F, 0x373D68, 0x282B50, 0x223556, 0x21203C, 0x19172E, 0x151027, // 89abcdef
    0x352135, 0x552839, 0x793437, 0xA44932, 0xCE682F, 0xF18B35, 0xFFB742, 0xFFDA64, // ghijklmn
    0xFFF595, 0xFFFCD9, 0x533237, 0x794139, 0xAE6840, 0xDA9351, 0x102836, 0x15404A, // opqrstuv
    0x176065, 0x258580, 0x43C39E, 0xA7FFBE, 0x57A9BA, 0x7DDFF5, 0xC8FCFF, 0xFFFFFF, // wxyzABCD
    0x261829, 0x432135, 0x692938, 0x933648, 0xB64B49, 0xE76848, 0xF78746, 0xFFAE54, // EFGHIJKL
    0xFFDFA4, 0xFFEFDB, 0x2C2A43, 0x413149, 0x533954, 0x755379, 0xA6687C, 0xED9586, // MNOPQRST
    0x234255, 0x285569, 0x338999, 0x3B758B, 0x8299AE, 0xBDBCCC, 0x9DCB5C, 0x4E9551, // UVWXYZ+=
    0x612767, 0xA02876, 0xE44889, 0xFF8EB1, 0xD99CF5, 0x964AED, 0xFBD0EE, 0x6373F3, // !?@#%^&*
    0x9F9AF7, 0x4547A6, 0x555C33, 0x717C38, 0x88AA3B, 0xFFDE59, 0x0E80C4, 0x1899DF, // ()[]{};:
    0x62CAFF, 0xA4DFFF, 0xE5FAFF, 0x85B561, 0x382055, 0x4151A5, 0x367A62, 0x5D2646, // ,.<>~|_/
    0xD7AD6E, // -
];

const fn inks() -> [Ink; 128] {
    let mut map = [Ink(0); 128];
    let mut i = 0;
    while i < KEYS.len() {
        map[KEYS[i] as usize] = Ink::rgb(SWATCHES[i]);
        i += 1;
    }
    map
}
const INKS: [Ink; 128] = inks();

struct Block {
    x: u8,
    y: u8,
    w: u8,
    h: u8,
    key: u8,
}

struct Print<const W: usize, const H: usize> {
    rows: &'static [&'static [u8; W]; H],
    blocks: OnceLock<Vec<Block>>,
}

impl<const W: usize, const H: usize> Print<W, H> {
    const fn new(rows: &'static [&'static [u8; W]; H]) -> Self {
        Self { rows, blocks: OnceLock::new() }
    }

    // Fuse adjacent runs once. Keep the ink index so the sky can change
    // without building a new picture for every record or scale.
    fn blocks(&self) -> &[Block] {
        self.blocks.get_or_init(|| {
            let mut out: Vec<Block> = Vec::new();
            let mut above = [usize::MAX; W];
            for (y, row) in self.rows.iter().enumerate() {
                let mut x = 0;
                while x < W {
                    let key = row[x];
                    let mut right = x + 1;
                    while right < W && row[right] == key { right += 1; }
                    let w = (right - x) as u8;
                    if let Some(b) = out.get_mut(above[x])
                        && b.key == key && b.w == w && (b.y + b.h) as usize == y
                    {
                        b.h += 1;
                    } else {
                        above[x] = out.len();
                        out.push(Block { x: x as u8, y: y as u8, w, h: 1, key });
                    }
                    x = right;
                }
            }
            out
        })
    }

    fn draw(&self, ui: &mut Ui, at: Vec2, px: f32, palette: &[Ink; 128]) {
        for b in self.blocks() {
            ui.rect(Rect::new(at.x + b.x as f32 * px, at.y + b.y as f32 * px,
                b.w as f32 * px, b.h as f32 * px), palette[b.key as usize]);
        }
    }
}

pub(super) fn jacket(ui: &mut Ui, at: Vec2, side: f32, track: usize) {
    covers::COVERS[track].draw(ui, at, side / 20.0, &INKS);
}

#[test]
fn all_prints_reproduce_their_pixels() {
    fn verify<const W: usize, const H: usize>(print: &Print<W, H>) {
        let mut pixels = [[0; W]; H];
        for b in print.blocks() {
            assert_ne!(INKS[b.key as usize].0, 0);
            for row in &mut pixels[b.y as usize..(b.y + b.h) as usize] {
                row[b.x as usize..(b.x + b.w) as usize].fill(b.key);
            }
        }
        for (row, source) in pixels.iter().zip(print.rows) { assert_eq!(row, *source); }
    }
    verify(&room::ROOM);
    for (i, jacket) in covers::COVERS.iter().enumerate() {
        verify(jacket);
        assert!(covers::COVERS[..i].iter().all(|other| other.rows != jacket.rows));
        assert!(window(i)[b'0' as usize..=b'9' as usize].iter().all(|ink| ink.0 != 0));
    }
}

fn window(track: usize) -> [Ink; 128] {
    // Day, snow, showers, moonlit hills, fire, high sky, verdant courts.
    let keys = match track {
        1..=4 | 22 => b"1;:,.CpDXV",
        5 | 19 => b"0123YB<D31",
        6 | 9 | 10 => b"db0UVXYC1b",
        7 | 8 | 20 => b"ed~a|*(peb",
        11 | 13 | 21 => b"fgGHIKmpgh",
        12 | 15 | 23 => b")*(:,B<D31",
        14 | 17 => b"uvwxz+opVv",
        _ => b"0123456789",
    };
    let mut palette = INKS;
    for (i, &key) in keys.iter().enumerate() {
        palette[b'0' as usize + i] = INKS[key as usize];
    }
    palette
}

pub(super) fn player(ui: &mut Ui, at: Vec2, selected: usize, playing: Option<usize>, clock: f32) {
    room::ROOM.draw(ui, at, 4.0, &window(selected));
    jacket(ui, at + vec2(28.0, 172.0), 160.0, selected);

    let mut tile = |x: i32, y: i32, w: i32, h: i32, color: Ink| {
        ui.rect(Rect::new(at.x + (x * 4) as f32, at.y + (y * 4) as f32,
            (w * 4) as f32, (h * 4) as f32), color);
    };
    let dark = INKS[b'e' as usize];
    let gold = INKS[b'n' as usize];
    let ivory = INKS[b'p' as usize];
    let brass = INKS[b'k' as usize];
    let active = playing.is_some();
    let angle = if active { clock * 3.49 } else { 0.0 };
    let orbit = |rx: f32, ry: f32, phase: f32| {
        let (s, c) = (angle + phase).sin_cos();
        (85 + (c * rx).round() as i32, 55 + (s * ry).round() as i32)
    };

    // The grooves reflect the stationary window. Marks on the
    // outer edge and the asymmetric label reveal the platter turning.
    let labels = b"mB+=,CJTKyml%InzL@lB7Kmx";
    let label = INKS[labels[playing.unwrap_or(selected)] as usize];
    tile(78, 54, 15, 3, label);
    tile(77, 55, 17, 1, label);
    tile(80, 53, 11, 1, label.mix(ink::WHITE, 0.35));
    tile(80, 57, 11, 1, label.mix(dark, 0.42));
    for (phase, w, ink) in [(0.0, 3, dark), (std::f32::consts::PI, 2, ink::WHITE)] {
        let (x, y) = orbit(5.5, 1.5, phase);
        tile(x - 1, y, w, 1, ink);
    }
    for phase in [0.0, 0.21, 3.6] {
        let (x, y) = orbit(27.5, 7.0, phase);
        tile(x - 1, y, 2, 1, label.mix(ink::WHITE, 0.28));
    }
    tile(84, 53, 3, 3, dark);
    tile(84, 53, 1, 2, ivory);
    tile(85, 53, 1, 1, gold);

    // Park the sound box at the rest or lower it onto the outer grooves.
    let (x, y) = if active { (100, 54) } else { (114, 59) };
    for (dy, h, color) in [(-2, 4, dark), (-1, 2, brass), (-1, 1, gold)] {
        for d in 0..=8 {
            let u = 115 + ((x - 115) * d) / 8;
            let v = 50 + ((y - 51) * d) / 8;
            tile(u - 1, v + dy, 3, h, color);
        }
    }
    tile(x - 2, y - 2, 5, 4, dark);
    tile(x - 1, y - 3, 3, 6, dark);
    tile(x - 1, y - 2, 3, 3, gold);
    tile(x, y - 1, 2, 2, brass);
    tile(x - 1, y + 2, 1, 2, ink::PAPER);
    if active {
        for i in 0..3 {
            let t = (clock * 0.43 + i as f32 / 3.0).fract();
            let x = 42 - (t * 26.0).round() as i32;
            let y = 27 - (t * 18.0 + (t * 9.0).sin() * 3.0).round() as i32;
            let color = if i == 1 { ivory } else { gold };
            tile(x - 2, y, 5, 2, dark);
            tile(x + 1, y - 4, 2, 4, dark);
            tile(x + 1, y - 5, 4, 3, dark);
            tile(x, y - 1, 2, 1, ivory);
            tile(x - 1, y, 3, 1, color);
            tile(x + 1, y - 5, 1, 5, color);
            tile(x + 2, y - 5, 2, 1, color);
            if i == 1 {
                tile(x + 4, y - 5, 2, 5, dark);
                tile(x + 2, y - 1, 4, 2, dark);
                tile(x + 4, y - 5, 1, 5, color);
                tile(x + 2, y - 1, 3, 1, color);
            } else {
                tile(x + 3, y - 4, 1, 1, color);
            }
        }
    }
}
