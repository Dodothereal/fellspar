//! The wind rose. Above the plinth the model stacks rows 6..16 of the
//! carving over rows 0..12, with the crystal in a separate setting.

use super::*;

const SLATE: [u32; 5] = [0x272934, 0x393947, 0x4C4D59, 0x626671, 0x82858A];
const SPAR: [u32; 6] = [0x274358, 0x345E70, 0x468893, 0x65ADAD, 0x92CDC0, 0xCAE4CC];

fn shard(i: usize) -> Px {
    let h = [0.36, 0.39, 0.43, 0.46, 0.49, 0.51][i];
    finish(SPAR[i], h, 0.31).glow([0.09, 0.22, 0.38, 0.58, 0.78, 0.88][i])
}

pub(super) fn base() -> Art {
    detail(|x, y| {
        let (u, v) = (edge(x / 2), edge(y / 2));
        let (d, a) = (u.min(v), u.max(v));
        // At ground level only the last eight pixels wrap the block.
        // Set the four points of the compass between bronze shoes.
        match (d, a) {
            (1, 7) | (2..=3, 6) => shard(2),
            (2..=3, 7) => shard(if d == 2 { 4 } else { 3 }),
            (1, 1..=3) | (2, 2) => finish(BRASS[if y < 16 { 3 } else { 2 }], 0.48, 0.29),
            (0, _) => finish(SLATE[1], 0.38, 0.10),
            (1, _) => finish(SLATE[3], 0.47, 0.13),
            (3, _) => finish(SLATE[1], 0.39, 0.10),
            (4, _) => finish(SLATE[0], 0.33, 0.11),
            (5.., 7) => shard(2),
            _ => finish(SLATE[2], 0.44, 0.12),
        }
    })
}

pub(super) fn rune() -> Art {
    // Two open kites frame the shaft. Its bright spine crosses the join
    // unbroken, with one pair of brass fins either side of the compass.
    const NEEDLE: [&[u8; 16]; 16] = [
        b"......2332......",
        b"......2332......",
        b"bb....2332....bb",
        b"..bb..2442..bb..",
        b"....bb2442bb....",
        b"......2332......",
        b"......2332......",
        b"....233..332....",
        b"..233..44..332..",
        b"..23..4554..32..",
        b"....23.44.32....",
        b"......2332......",
        b"......2332......",
        b"....bb2442bb....",
        b"..bb..2442..bb..",
        b"......2332......",
    ];
    detail(|x, y| {
        if (8..24).contains(&x) {
            let code = NEEDLE[(y / 2) as usize][(x - 8) as usize];
            match code {
                b'b' => return finish(BRASS[3], 0.47, 0.29),
                b'2'..=b'5' => return shard((code - b'0') as usize),
                _ => {}
            }
        }
        let i = match (x, y) {
            (8..=9, 12..=17) => 4,
            (8..=9, _) | (10..=11, 0..=4 | 20..=25) => 3,
            (22..=23, _) => 1,
            (10..=21, _) => 0,
            (5..=7 | 24..=26, _) => 1,
            (2..=4, 6..=21) => 3,
            _ => 2,
        };
        finish(SLATE[i], if i == 0 { 0.34 } else { 0.46 }, 0.12)
    })
}

pub(super) fn crown() -> Art {
    // The thin profile needs a luminous plane and shaded return even
    // where it narrows into the brass claws. The cap uses x,y in 12..20.
    const PRISM: [&[u8; 8]; 12] = [
        b"34554421",
        b"34554321",
        b"34443211",
        b"34443211",
        b"24443211",
        b"24432111",
        b"24432112",
        b"14432223",
        b"13443332",
        b"12344321",
        b"b122221b",
        b"bb1111bb",
    ];
    detail(|x, y| {
        if (12..20).contains(&x) && y < 12 {
            let code = PRISM[y as usize][(x - 12) as usize];
            if code == b'b' {
                return finish(BRASS[if y == 10 { 3 } else { 2 }], 0.50, 0.33);
            }
            return shard((code - b'0') as usize);
        }
        let (u, v) = (edge(x / 2), edge(y / 2));
        let i = match (u.min(v), u.max(v)) {
            (7, _) => 5,
            (6, 7) if x + y < 31 => 4,
            (6, _) => 3,
            _ if x + y < 31 => 2,
            _ => 1,
        };
        shard(i)
    })
}
