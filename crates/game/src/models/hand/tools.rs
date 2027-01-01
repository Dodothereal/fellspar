//! Broad stepped heads with a deep spine, fine cutting edge and long haft.
use super::{PX, Skin, Stage, Tool, part, rgb, sk, vec3};
use crate::paint::items::{BRASS, HIDE, TOOL_BINDINGS, TOOL_METALS, WOOD};

const WRAP: u32 = HIDE.colors[1];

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
    "...+...", "..+=#..", "..+=#..", "..+=*..", ".+==*#.", ".+==*#.", ".+=**#.", ".+=**#.",
    ".+=**#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.",
    ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=*-#.", ".+=**#.", ".+==*#.", "..=*#..", "..=*#..",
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

/// The same bound wood under the tool heads, the wick and a loose haft.
pub(super) fn haft(s: &mut Stage, height: i32) {
    for (z, depth, dye) in [(-2, 1, WOOD.colors[4]), (-1, 2, WOOD.colors[3]), (1, 1, WOOD.colors[1])] {
        part(s, [-2, -32, z], [4, height + 32, depth], dye);
    }
    for (y, trim) in [(-12, BRASS.colors[3]), (6, HIDE.colors[2])] {
        part(s, [-3, y, -3], [6, 2, 6], WRAP);
        part(s, [-3, y + 2, -3], [6, 1, 6], trim);
    }
}

pub(super) fn tool(s: &mut Stage, tool: Tool, tier: u8) {
    let tier = tier.clamp(1, 5) as usize - 1;
    let metal = TOOL_METALS[tier];
    let trim = TOOL_BINDINGS[tier];
    let (rows, socket, top, pitch, collar) = match tool {
        Tool::Pick => (PICK, 8.0, 36.0, 1.65, 26),
        Tool::Axe => (AXE, 10.0, 36.0, 1.65, 24),
        Tool::Blade => (BLADE, 3.5, 50.0, 1.65, 9),
        Tool::Spade => (SPADE, 6.0, 37.0, 1.60, 19),
        Tool::Sickle => (SICKLE, 10.5, 36.0, 1.70, 20),
        Tool::None => return,
    };
    // The wrapped handle runs out through the bottom of the view.
    if tool == Tool::Blade {
        part(s, [-2, -32, -2], [4, 41, 4], WRAP);
        for y in [-18, -12, -6, 0, 6] {
            part(s, [-3, y, -3], [6, 2, 6], HIDE.colors[2]);
        }
        part(s, [-2, 8, -8], [4, 2, 16], metal.colors[1]);
        part(s, [-2, 10, -8], [4, 1, 16], metal.colors[3]);
        for z in [-10, 7] {
            part(s, [-2, 9, z], [4, 3, 3], trim.colors[3]);
            part(s, [-2, 12, z], [4, 1, 3], trim.colors[4]);
        }
        part(s, [-3, 7, -3], [6, 5, 6], trim.colors[3]);
        part(s, [-4, 8, -1], [8, 3, 2], metal.colors[3]);
    } else {
        haft(s, collar);
        part(s, [-3, collar, -3], [6, 2, 6], WRAP);
        part(s, [-3, collar + 2, -3], [6, 1, 6], trim.colors[3]);
        part(s, [-2, collar + 3, -2], [4, 3, 4], metal.colors[1]);
    }
    // Identical rows along the blade share a single span of each colour.
    let mut y = top;
    for strip in rows.chunk_by(|a, b| a == b) {
        let line = strip[0].as_bytes();
        let height = pitch * strip.len() as f32;
        let mut start = 0;
        while start < line.len() {
            let code = line[start];
            let mut end = start + 1;
            while end < line.len() && line[end] == code {
                end += 1;
            }
            if code != b'.' {
                let (ink, shade, depth) = match code {
                    b'#' => (metal, 0, 2.4),
                    b'-' => (metal, 1, 3.6),
                    b'*' => (metal, 2, 4.0),
                    b'=' => (metal, 3, 3.5),
                    b'+' => (metal, 5, 2.0),
                    b'o' => (trim, 4, 5.5),
                    _ => unreachable!(),
                };
                let z = ((start + end) as f32 * 0.5 - socket) * pitch;
                let mid = vec3(0.0, y - height * 0.5, z) * PX;
                let size = vec3(depth, height, (end - start) as f32 * pitch) * PX;
                s.lamp(mid, size, sk(Skin::Plain), rgb(ink.colors[shade as usize]), ink.emission(shade));
            }
            start = end;
        }
        y -= height;
    }
}
