//! Playhouses face down -Z. The caller turns the entire plan, including the
//! sockets, together. Looking into the building, the player's left is +X.

mod ascent;
mod loom;
mod songwell;
#[cfg(test)]
mod tests;

use super::Ruin;
use crate::block::{id, reg};
use crate::noise::mix;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;
type Point = (i32, i32, i32);

pub(super) fn coffer(kind: Ruin) -> Point {
    match kind {
        Ruin::Songwell => (4, 0, -10),
        Ruin::LanternAscent => (-4, 0, -10),
        Ruin::StarLoom => (-4, 0, -9),
        _ => unreachable!(),
    }
}

/// The conductor's and weaver's marks are both at (0, 0, -6), two paces
/// beyond the bell. Keep these orders in player space, even after turning.
pub(super) fn keys(kind: Ruin) -> &'static [Point] {
    match kind {
        Ruin::Songwell => &[(2, 1, -3), (1, 1, -3), (-1, 1, -3), (-2, 1, -3)],
        Ruin::LanternAscent => &ascent::LAMPS,
        Ruin::StarLoom => &[
            (1, 2, -3),
            (0, 2, -3),
            (-1, 2, -3),
            (1, 1, -3),
            (0, 1, -3),
            (-1, 1, -3),
            (1, 0, -3),
            (0, 0, -3),
            (-1, 0, -3),
        ],
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    let h = mix(73, 123, 17, hash);
    match kind {
        Ruin::Songwell => songwell::build(h, put),
        Ruin::LanternAscent => ascent::build(h, put),
        Ruin::StarLoom => loom::build(h, put),
        _ => unreachable!(),
    }
}

fn post(put: &mut Put<'_>, x: i32, z: i32, foot: i32, top: i32, b: u16) {
    for y in foot..=top {
        put(x, y, z, b);
    }
}

// A sun in a dark ring marks the bell, even where the paving changes.
// Both bypasses stay flat so it's possible to walk up and start playing.
fn approach(put: &mut Put<'_>, ground: u16, border: u16, stripe: u16) {
    for z in -14i32..=-6 {
        for x in -2i32..=2 {
            let r = x.abs() + (z + 8).abs();
            let b = match r {
                0 => id::SUNBELL_MOSAIC,
                1 => id::BASALT_BRICK,
                2 if x == 0 || z == -8 => id::COPPER_PLATE,
                _ if x.abs() == 2 => border,
                _ if x == 0 => stripe,
                _ => ground,
            };
            put(x, -1, z, b);
        }
    }
}

// Half steps work in all four rotations without metadata on the blocks.
fn stair(put: &mut Put<'_>, x: i32, z: i32, step: i32, plank: u16) {
    let y = step / 2;
    post(put, x, z, 0, y - 1, id::DUSK_PLANK);
    let tread = if step % 2 == 0 {
        reg().slab_of(plank).unwrap()
    } else {
        plank
    };
    put(x, y, z, tread);
}
