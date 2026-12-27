//! The wind rose. The two stone boxes share one engraving. They expose
//! rows 6..16 above rows 0..12, with the crystal occupying the top six
//! rows of a separate tile. Keep the centre line continuous at the joint.

use super::*;

const SLATE: [u32; 6] = [0x161933, 0x24294A, 0x343960, 0x4C557B, 0x747FA0, 0xA6B0C7];
const SPAR: [u32; 6] = [0x183365, 0x185D96, 0x1A96BC, 0x36D4E1, 0x8FFFF6, 0xEEFFFF];

fn shard(i: usize) -> Px {
    let height = [0.34, 0.38, 0.45, 0.53, 0.58, 0.62][i];
    finish(SPAR[i], height, 0.82).glow([0.06, 0.26, 0.48, 0.65, 0.77, 0.92][i])
}

pub(super) fn base() -> Art {
    detail(|u, v| {
        let (x, y) = (u / 2, v / 2);
        let (a, b) = (edge(x), edge(y));
        let d = a.min(b);
        // The last four rows also wrap the plinth. Brass shoes at the
        // corners, two luminous notches on each of the cardinal axes.
        match (d, a.max(b)) {
            (0, _) => {
                if x + y < 15 {
                    ink(SLATE[4])
                } else {
                    recess(SLATE[0])
                }
            }
            (1, 1) => stud(&BRASS, u, v),
            (1, 2) => metal(BRASS[if x + y < 15 { 4 } else { 2 }]),
            (1, 7) => shard(2),
            (1, _) => ink(SLATE[2]),
            (2, 2) => stud(&BRASS, u, v),
            (2, 6..=7) => shard(if a.max(b) == 7 { 4 } else { 2 }),
            (2, _) => recess(SLATE[0]),
            (3, 5..=6) => metal(BRASS[3]),
            (3, _) => finish(SLATE[if x + y < 15 { 4 } else { 3 }], 0.53, 0.29),
            (4, _) => finish(SLATE[1], 0.32, 0.14),
            (5, 5) => stud(&BRASS, u, v),
            (6.., _) => shard(if x + y < 15 { 3 } else { 2 }),
            _ => ink(SLATE[3]),
        }
    })
}

pub(super) fn rune() -> Art {
    // Stepped compass needle with brass shoulders and a floating central
    // spark. Incised channels have a blue edge even on the unlit faces.
    const NEEDLE: [&[u8; 8]; 16] = [
        b"|..==..|",
        b"|:.=+.:|",
        b"|+.==.+|",
        b"|.++++.|",
        b"|..++..|",
        b"|..::..|",
        b"b..==..b",
        b"|.+=+:.|",
        b"|+=..=+|",
        b"|+.*#.+|",
        b"|:+..+:|",
        b"b.:++:.b",
        b"|..=+..|",
        b"|b.==.b|",
        b"b..==..b",
        b"|..==..|",
    ];
    detail(|x, y| {
        let (u, v) = (x / 2, y / 2);
        let lit = (x + y) % 2 == 0;
        if !(4..12).contains(&u) {
            return match edge(u) {
                0 => ink(SLATE[1]),
                1 => ink(SLATE[3]),
                2 if edge(v) == 2 => metal(BRASS[3]),
                2 => ink(SLATE[2]),
                _ => recess(SLATE[0]),
            };
        }
        match NEEDLE[v as usize][u as usize - 4] {
            b'|' => finish(
                SLATE[match x {
                    8 => 4,
                    9 => 3,
                    22 => 2,
                    _ => 1,
                }],
                if x == 9 || x == 22 { 0.54 } else { 0.41 },
                0.28,
            ),
            b'b' => stud(&BRASS, x, y),
            b':' => shard(1),
            b'+' => shard(3),
            b'=' => shard(if x == 15 || x == 16 { 4 } else { 2 }),
            b'*' => shard(5),
            b'#' => shard(if lit { 4 } else { 3 }),
            _ => recess(SLATE[if (u == 5 || u == 10) && v % 5 < 3 { 2 } else { 1 }]),
        }
    })
}

pub(super) fn crown() -> Art {
    // Side facets taper into the setting. The top cap samples x,y in 6..10.
    const PRISM: [&[u8; 8]; 12] = [
        b"35444321",
        b"24543211",
        b"24432110",
        b"25432110",
        b"25432101",
        b"24432101",
        b"23432112",
        b"13432223",
        b"12433332",
        b"11244321",
        b"b112211b",
        b"bb1111bb",
    ];
    detail(|x, y| {
        if (12..20).contains(&x) && y < 12 {
            let code = PRISM[y as usize][x as usize - 12];
            if code == b'b' {
                return metal(BRASS[if y == 10 { 4 } else { 2 }]);
            }
            return shard((code - b'0') as usize);
        }
        let (u, v) = (edge(x / 2), edge(y / 2));
        let i = match (u.min(v), u.max(v)) {
            (7, _) => 5,
            (6, 7) => 4,
            (6, _) => 3,
            (_, 7) => 3,
            _ if x + y < 26 => 2,
            _ => 1,
        };
        shard(i)
    })
}
