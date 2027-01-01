//! Challenge courts. Local -Z is the approach. The caller places the three
//! interactables after projecting the plan, so leave their sockets empty.

mod briar;
mod chime;
mod mirror;

use super::Ruin;
use crate::block::reg;
use crate::noise::mix;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::BriarRing => (-5, 0, -11),
        Ruin::MirrorCloister => (4, 0, -12),
        Ruin::ChimeGate => (-5, 0, -11),
        _ => unreachable!(),
    }
}

pub(super) fn secret(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::BriarRing => (0, 4, 12),
        Ruin::MirrorCloister => (-12, 7, -11),
        Ruin::ChimeGate => (-11, 9, -4),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    let h = mix(52, 97, 13, hash);
    match kind {
        Ruin::BriarRing => briar::build(put, h),
        Ruin::MirrorCloister => mirror::build(put, h),
        Ruin::ChimeGate => chime::build(put, h),
        _ => unreachable!(),
    }
}

fn post(put: &mut Put<'_>, x: i32, z: i32, foot: i32, top: i32, b: u16) {
    for y in foot..=top {
        put(x, y, z, b);
    }
}

// One column of a flight, indexed from zero. Alternate slabs and full blocks
// so ordinary walking works even after rotation (terrain has no facing bits).
fn tread(put: &mut Put<'_>, x: i32, z: i32, step: i32, surface: u16, base: u16) {
    let y = step / 2;
    post(put, x, z, 0, y - 1, base);
    let b = if step % 2 == 0 {
        reg().slab_of(surface).unwrap()
    } else {
        surface
    };
    put(x, y, z, b);
}

#[cfg(test)]
mod tests;
