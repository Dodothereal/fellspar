//! The bell stands on the near lip of each arena. Walk around either side
//! to enter the ring or take the longer route up and behind the skyline.

mod heartroot;
mod meridian;
mod roost;
#[cfg(test)]
mod tests;

use super::Ruin;
use crate::block::reg;
use crate::noise::mix;

type Put<'a> = dyn FnMut(i32, i32, i32, u16) + 'a;

pub(super) fn coffer(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::Heartroot => (-5, 0, -14),
        Ruin::BrassMeridian => (5, 0, -15),
        Ruin::TempestRoost => (4, 0, -13),
        _ => unreachable!(),
    }
}

pub(super) fn secret(kind: Ruin) -> (i32, i32, i32) {
    match kind {
        Ruin::Heartroot => (0, 9, 16),
        Ruin::BrassMeridian => (0, 10, 15),
        Ruin::TempestRoost => (0, 11, 16),
        _ => unreachable!(),
    }
}

pub(super) fn build(kind: Ruin, hash: u32, put: &mut dyn FnMut(i32, i32, i32, u16)) {
    let h = mix(17, 107, 31, hash);
    match kind {
        Ruin::Heartroot => heartroot::build(h, put),
        Ruin::BrassMeridian => meridian::build(h, put),
        Ruin::TempestRoost => roost::build(h, put),
        _ => unreachable!(),
    }
}

// One slab then one full tread per rise. The half-step works in every
// rotation without facing metadata. The stringers enclose a two-wide lane.
// Keep the soffit open for the rooms and paths beneath the flights.
fn flight(
    put: &mut Put<'_>,
    base: i32,
    rise: i32,
    tread: u16,
    trim: u16,
    at: impl Fn(i32, i32) -> (i32, i32),
) {
    let slab = reg().slab_of(tread).unwrap();
    let rail = reg().fence_of(trim).unwrap();
    for t in 0..2 * rise {
        let y = base + t / 2;
        for lane in -1..=2 {
            let (x, z) = at(t, lane);
            if lane == -1 || lane == 2 {
                if y > 0 && t % 2 == 0 {
                    put(x, y - 1, z, trim);
                }
                put(x, y, z, trim);
                put(x, y + 1, z, rail);
            } else {
                if y > 0 && t % 2 == 0 {
                    put(x, y - 1, z, tread);
                }
                put(x, y, z, if t % 2 == 0 { slab } else { tread });
            }
        }
    }
}
