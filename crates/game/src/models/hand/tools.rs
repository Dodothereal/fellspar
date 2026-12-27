//! Broad stepped heads with a deep spine, fine cutting edge and long haft.
use super::{PX, Skin, Stage, Tool, part, rgb, sk, vec3};

const BRASS: u32 = 0xDEA554;
const WRAP: u32 = 0x523337;
const SEAM: u32 = 0xF9C477;

const PICK: &[&str] = &[
    "......####......",
    "....##+==+###...",
    "..##+======++##.",
    ".#+==**oo*===+##",
    "#+=**-####-***=#",
    "#=*--#....###-*#",
    "=*-##........##.",
    "*-#.............",
    "-#..............",
];
const AXE: &[&str] = &[
    "....###.........",
    "..##++=####.....",
    ".#+===*++++##...",
    ".#=**=**==oo=##.",
    "#+=*=-**--**-#..",
    "#=**--#######...",
    "#=**--#.........",
    "#+==*-#.........",
    ".#+=**#.........",
    "..#+=*-#........",
    "...####.........",
];
const SPADE: &[&str] = &[
    ".....##.....",
    "....#++#....",
    "...#+==+#...",
    "..#+=**=+#..",
    ".#+=*--*=+#.",
    ".#=*-==-*=#.",
    ".#=*-==-*-#.",
    ".#=*-==-*-#.",
    "..#*-oo--#..",
    "...######...",
];
const BLADE: &[&str] = &[
    "...+...", "..+=#..", "..+=*..", ".+==*#.", ".+=**#.", ".+=--#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.",
    ".+=*-#.", "..=*-..", "..=*-..",
];
const SICKLE: &[&str] = &[
    "....#####.......",
    "..##++++=##.....",
    ".#+=*****=+#....",
    "+==--###-*=+#...",
    "=-##....#--=#...",
    "#........#*=#...",
    ".........#*=#...",
    ".........#o-#...",
    ".........###....",
];

// Outline, shadow, core, light and honed edge.
const METALS: [[u32; 5]; 5] = [
    [0x282535, 0x403E51, 0x605C70, 0x878698, 0xE2DFD7],
    [0x53263A, 0x8B3941, 0xC45A3C, 0xF0874D, 0xFFE1A8],
    [0x293144, 0x465678, 0x7286A0, 0xA6BACA, 0xFFFFF1],
    [0x202B64, 0x2F53AD, 0x228FE4, 0x3DCEE6, 0xF4FFFF],
    [0x32205A, 0x553592, 0x7256CF, 0xA484F5, 0xFFF4FF],
];

pub(super) fn tool(s: &mut Stage, tool: Tool, tier: u8) {
    let metal = METALS[tier.clamp(1, 5) as usize - 1];
    let (rows, socket, top, pitch, collar) = match tool {
        Tool::Pick => (PICK, 8.0, 36.0, 1.65, 26),
        Tool::Axe => (AXE, 10.0, 36.0, 1.65, 24),
        Tool::Blade => (BLADE, 3.5, 43.0, 1.70, 16),
        Tool::Spade => (SPADE, 6.0, 37.0, 1.60, 19),
        Tool::Sickle => (SICKLE, 10.5, 36.0, 1.70, 20),
        Tool::None => return,
    };
    // Extend the handle through the lower edge throughout the swing. The
    // painted light and dark edges follow it all the way to the socket.
    if tool == Tool::Blade {
        part(s, [-2, -28, -2], [4, collar + 28, 4], WRAP);
        for y in [-7, -1, 5, 11] {
            part(s, [-3, y, -3], [6, 2, 6], 0x905238);
        }
        part(s, [-2, 14, -8], [4, 3, 16], metal[1]);
        part(s, [-2, 17, -8], [4, 1, 16], metal[3]);
        for z in [-9, 7] {
            part(s, [-2, 16, z], [4, 4, 2], BRASS);
        }
        part(s, [-3, 14, -3], [6, 5, 6], BRASS);
    } else {
        for (z, depth, dye) in [(-2, 1, 0xE6994F), (-1, 2, 0xB56534), (1, 1, 0x6C392D)] {
            part(s, [-2, -28, z], [4, collar + 28, depth], dye);
        }
        part(s, [-3, collar, -3], [6, 2, 6], WRAP);
        part(s, [-3, collar + 2, -3], [6, 1, 6], BRASS);
        part(s, [-2, collar + 3, -2], [4, 3, 4], metal[1]);
    }
    for (row, line) in rows.iter().enumerate() {
        let line = line.as_bytes();
        let mut start = 0;
        while start < line.len() {
            let code = line[start];
            let mut end = start + 1;
            while end < line.len() && line[end] == code {
                end += 1;
            }
            if code != b'.' {
                let (color, depth) = match code {
                    b'#' => (metal[0], 2.4),
                    b'-' => (metal[1], 3.6),
                    b'*' => (metal[2], 4.0),
                    b'=' => (metal[3], 3.5),
                    b'+' => (metal[4], 2.0),
                    b'o' => (SEAM, 5.5),
                    _ => unreachable!(),
                };
                let z = ((start + end) as f32 * 0.5 - socket) * pitch;
                let mid = vec3(0.0, top - (row as f32 + 0.5) * pitch, z) * PX;
                let size = vec3(depth, pitch, (end - start) as f32 * pitch) * PX;
                let glow = match tier {
                    4 => 0.20,
                    5 => 0.10,
                    _ => 0.0,
                };
                s.lamp(mid, size, sk(Skin::Plain), rgb(color), glow);
            }
            start = end;
        }
    }
}
