//! The Vigils' weapons ride the usual tool pivots. Their small moving parts
//! trail the stroke and come to rest before the next mining swing.
use super::{PX, Skin, Stage, it, part, pulse, rgb, rx, sk, vec3};
use crate::paint::items::relic_colors;
use glam::Vec3;
use std::f32::consts::TAU;

mod prism;
pub(super) use prism::prism_bow;

#[cfg(test)]
mod tests;

fn facet(s: &mut Stage, center: Vec3, size: Vec3, color: u32, glow: f32) {
    s.lamp(center * PX, size * PX, sk(Skin::Plain), rgb(color), glow);
}

fn shaft(s: &mut Stage, neck: i32, wood: [u32; 6], band: [u32; 6]) {
    for (z, width, shade) in [(-2, 1, 3), (-1, 2, 2), (1, 1, 1)] {
        part(s, [-2, -32, z], [4, neck + 32, width], wood[shade]);
    }
    for y in [-12, 5, neck - 4] {
        part(s, [-3, y, -3], [6, 2, 6], band[1]);
        part(s, [-3, y + 2, -3], [6, 1, 6], band[4]);
    }
    for y in [-7.0, -3.0, 1.0] {
        s.joint(Vec3::Y * (y * PX), rx(-0.42), |s| {
            facet(s, Vec3::ZERO, vec3(4.5, 1.4, 4.7), wood[1], 0.0);
        });
    }
    part(s, [-3, neck - 1, -3], [6, 1, 6], band[2]);
}

// Each run in the side elevation becomes one solid. Thin polished edges
// stand clear of the fuller, spine and raised inlay in an oblique view.
fn profile(s: &mut Stage, rows: &[&str], socket: f32, top: f32, pitch: f32, metal: impl Fn(u8) -> (u32, f32, f32)) {
    let mut y = top;
    for strip in rows.chunk_by(|a, b| a == b) {
        let height = strip.len() as f32 * pitch;
        let mut z = -socket * pitch;
        for run in strip[0].as_bytes().chunk_by(|a, b| a == b) {
            let width = run.len() as f32 * pitch;
            if run[0] != b'.' {
                let (color, depth, glow) = metal(run[0]);
                facet(s, vec3(0.0, y - height * 0.5, z + width * 0.5), vec3(depth, height, width), color, glow);
            }
            z += width;
        }
        y -= height;
    }
}

pub(super) fn cleaver(s: &mut Stage, swing: f32) {
    let [bark, tusk, moss] = relic_colors(it::BRIAR_CLEAVER);
    shaft(s, 27, bark, moss);
    let head = &[
        "..........v",
        "...++=..vvw......+=",
        "..+==***wvww....+=-",
        ".+=***rrwww****==-",
        ".+=*rrr::rr**rr:-",
        "+=*rr:vw::rrrr::",
        "+=*r:vw::---:::",
        "+=r:ww--....--",
        "==r::--",
        ".=r:-",
        ".==-",
        "..+=..+",
        "...+++=",
    ];
    profile(s, head, 12.5, 36.5, 1.55, |mark| match mark {
        b'+' => (tusk[5], 2.0, 0.16),
        b'=' => (tusk[3], 3.1, 0.05),
        b'*' => (bark[4], 4.2, 0.08),
        b'r' => (bark[3], 5.0, 0.0),
        b':' => (bark[2], 5.3, 0.0),
        b'-' => (bark[0], 4.0, 0.0),
        b'v' => (moss[4], 5.7, 0.20),
        b'w' => (moss[2], 6.0, 0.0),
        _ => unreachable!(),
    });
    // The branch carries the bronze eye through both cheeks of the axe.
    part(s, [-4, 27, -2], [8, 5, 4], bark[1]);
    facet(s, vec3(0.0, 29.5, 0.0), vec3(8.6, 2.5, 2.5), moss[5], 0.26);
    let sway = 0.30 * pulse(swing, 0.10, 0.32, 0.54) - 0.19 * pulse(swing, 0.36, 0.53, 0.73);
    s.joint(vec3(0.0, 25.0, 2.0) * PX, rx(-0.75 + sway), |s| {
        part(s, [-1, -6, -1], [2, 7, 2], moss[1]);
        part(s, [-2, -8, -2], [4, 4, 4], moss[2]);
        part(s, [-2, -6, 2], [4, 4, 2], moss[3]);
        part(s, [-1, -5, 4], [2, 2, 2], moss[4]);
        part(s, [-1, -10, -1], [2, 3, 2], moss[4]);
    });
    for i in 0..4 {
        part(s, [-3, 13 + i * 2, i - 2], [6, 2, 2], moss[2 + (i % 2) as usize]);
    }
}

pub(super) fn maul(s: &mut Stage, swing: f32) {
    let [red, brass, bone] = relic_colors(it::CHIME_MAUL);
    shaft(s, 20, red, brass);
    // Turn the bell on its side. The shoulder flares into a square,
    // hollow mouth, leaving the clapper free to swing past the rim.
    for (z, len, radius, dye) in [
        (-10, 2, 7, brass[2]), (-8, 2, 6, brass[4]), (-6, 2, 6, red[1]),
        (4, 2, 5, brass[3]), (6, 2, 4, red[1]), (8, 2, 3, brass[2]),
    ] {
        part(s, [-radius, 25 - radius, z], [radius * 2, radius * 2, len], dye);
    }
    part(s, [-5, 22, -4], [10, 6, 8], red[2]);
    for side in [-1, 1] {
        part(s, [-6, 24 + side * 7, -13], [12, 2, 3], if side > 0 { brass[5] } else { brass[2] });
        part(s, [side * 7 - 1, 19, -13], [2, 12, 3], brass[3]);
        part(s, [-5, 24 + side * 4, -4], [10, 2, 8], if side > 0 { red[4] } else { red[1] });
        part(s, [-2, 31, side * 2 - 1], [4, 3, 2], brass[3]);
    }
    part(s, [-2, 30, -3], [4, 1, 6], brass[1]);
    part(s, [-2, 34, -3], [4, 1, 6], brass[4]);
    part(s, [-6, 19, -11], [12, 12, 1], red[0]);
    for y in [22.0, 28.0] {
        facet(s, vec3(0.0, y, -11.5), vec3(16.6, 2.0, 1.7), red[1], 0.0);
    }
    let ring = pulse(swing, 0.08, 0.35, 0.50) - 0.75 * pulse(swing, 0.38, 0.52, 0.70);
    s.joint(vec3(0.0, 25.0, -10.0) * PX, rx(0.46 * ring), |s| {
        part(s, [-1, -1, -5], [2, 2, 5], brass[1]);
        part(s, [-2, -2, -7], [4, 4, 3], brass[3]);
        part(s, [-1, -1, -8], [2, 2, 1], bone[5]);
    });
    s.joint(vec3(0.0, 25.0, 0.0) * PX, rx(TAU / 8.0), |s| {
        part(s, [-6, -3, -3], [12, 6, 6], brass[4]);
        part(s, [-7, -2, -2], [14, 4, 4], red[0]);
        facet(s, Vec3::ZERO, vec3(14.5, 2.5, 2.5), red[4], 0.26 + 0.35 * ring.abs());
    });
    s.joint(vec3(0.0, 23.0, 8.0) * PX, rx(-0.14 - ring * 0.42), |s| {
        part(s, [-1, -5, -1], [2, 6, 2], red[3]);
        part(s, [-2, -7, -2], [4, 2, 4], brass[4]);
        part(s, [-2, -12, 0], [4, 5, 2], red[2]);
        part(s, [-1, -14, -2], [2, 7, 2], red[4]);
    });
}

pub(super) fn reaper(s: &mut Stage, swing: f32) {
    let [jade, rose, gold] = relic_colors(it::BLOOM_REAPER);
    shaft(s, 27, jade, rose);
    let crescent = &[
        ".......+++++",
        ".....++=====++",
        "...++==******=+",
        "..+=***::::::*=+",
        ".+=*::--....-:*=",
        ".=*:-........-:*",
        "+*:-..........-:",
        "=:-",
        "=-",
        "+",
    ];
    profile(s, crescent, 15.0, 36.5, 1.65, |mark| match mark {
        b'+' => (jade[5], 1.6, 0.32),
        b'=' => (jade[4], 2.4, 0.21),
        b'*' => (jade[3], 3.2, 0.11),
        b':' => (jade[2], 4.0, 0.0),
        b'-' => (jade[0], 3.2, 0.0),
        _ => unreachable!(),
    });
    // Five stepped petals unfurl in sequence around a fixed golden throat.
    let bloom = vec3(0.0, 28.0, 0.0) * PX;
    for n in 0..5 {
        let open = pulse(swing, 0.09 + n as f32 * 0.03, 0.36 + n as f32 * 0.03, 0.74);
        s.joint(bloom, rx(TAU * n as f32 / 5.0 + 0.10 * open), |s| {
            let depth = 5.4 + 0.15 * n as f32;
            facet(s, vec3(0.0, 3.0, 0.0), vec3(depth, 5.0, 3.4), rose[2], 0.06);
            facet(s, vec3(0.0, 5.0 + open, 0.0), vec3(depth + 0.8, 3.0, 4.0), rose[3], 0.14);
            facet(s, vec3(0.0, 7.0 + open, 0.0), vec3(5.0, 1.0, 2.3), rose[4], 0.24 + 0.18 * open);
        });
    }
    part(s, [-4, 26, -2], [8, 4, 4], gold[2]);
    facet(s, vec3(0.0, 28.0, 0.0), vec3(8.5, 2.6, 2.6), gold[5], 0.48);
    for side in [-1.0, 1.0] {
        s.joint(Vec3::Y * (15.0 * PX), rx(side * 0.69), |s| {
            facet(s, Vec3::Y * 4.0, vec3(3.2, 6.5, 3.2), jade[3], 0.04);
            facet(s, Vec3::Y * 8.0, vec3(2.0, 2.5, 1.7), jade[4], 0.15);
        });
    }
}

pub(super) fn lance(s: &mut Stage, swing: f32) {
    let [gold, lapis, ivory] = relic_colors(it::SOLAR_LANCE);
    shaft(s, 21, lapis, gold);
    let point = &[
        "...+...",
        "..+=*..",
        "..+=*..",
        ".+==**.",
        ".+=o**.",
        ".+=o**.",
        "+==Oo**",
        "+==Oo**",
        ".+=Oo*.",
        ".+=Oo*.",
        "..=o*..",
        "..=o*..",
        "..=**..",
        "..=**..",
    ];
    profile(s, point, 3.5, 50.0, 1.8, |mark| match mark {
        b'+' => (ivory[5], 1.5, 0.38),
        b'=' => (gold[4], 2.6, 0.18),
        b'*' => (gold[2], 3.0, 0.04),
        b'O' => (lapis[4], 3.8, 0.40),
        b'o' => (lapis[2], 3.7, 0.08),
        _ => unreachable!(),
    });
    // The escapement turns one tooth and winds back as the pincers close.
    let close = pulse(swing, 0.08, 0.39, 0.73);
    for side in [-1.0, 1.0] {
        s.joint(vec3(0.0, 19.0, side * 3.0) * PX, rx(-side * 0.16 * close), |s| {
            facet(s, vec3(0.0, 1.6, side * 2.0), vec3(4.0, 3.4, 6.0), gold[2], 0.0);
            facet(s, vec3(0.0, 4.6, side * 5.0), vec3(3.2, 7.0, 3.0), gold[3], 0.11);
            facet(s, vec3(0.0, 9.0, side * 4.0), vec3(2.4, 3.0, 3.0), gold[4], 0.20);
            facet(s, vec3(0.0, 11.0, side * 3.0), vec3(1.6, 2.0, 1.6), gold[5], 0.30);
        });
    }
    let hub = vec3(0.0, 21.0, 0.0) * PX;
    for n in 0..8 {
        s.joint(hub, rx((n as f32 + close) * TAU / 8.0), |s| {
            part(s, [-3, 3, -1], [6, 4, 2], gold[4]);
        });
    }
    s.joint(hub, rx(close * TAU / 8.0), |s| {
        facet(s, Vec3::ZERO, vec3(6.4, 8.0, 8.0), gold[2], 0.0);
        s.joint(Vec3::ZERO, rx(TAU / 8.0), |s| {
            facet(s, Vec3::ZERO, vec3(6.8, 8.0, 8.0), gold[3], 0.10);
        });
    });
    part(s, [-4, 18, -3], [8, 6, 6], lapis[1]);
    s.joint(hub, rx(TAU / 8.0), |s| {
        facet(s, Vec3::ZERO, vec3(9.0, 4.0, 4.0), lapis[3], 0.29);
        facet(s, Vec3::ZERO, vec3(9.4, 2.0, 2.0), gold[5], 0.50 + 0.35 * close);
    });
}
