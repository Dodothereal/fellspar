//! Fittings shared by both aircraft.
use super::*;

pub(super) fn nav(s: &mut Stage, c: Vec3, side: f32) {
    let colour = if side < 0.0 { 0xFF3935 } else { 0x41FF9D };
    lens(s, c, vec3(0.082, 0.085, 0.153), colour, 0.94);
}

pub(super) fn panel(s: &mut Stage, c: Vec3) {
    carbon(s, c, vec3(0.502, 0.203, 0.193), INK);
    for x in SIDES {
        console(s, c + vec3(x * 0.116, 0.0, 0.097), vec3(0.166, 0.153, 0.017));
        metal(s, c + vec3(x * 0.207, 0.0, 0.098), vec3(0.023, 0.151, 0.021), STEEL);
    }
    glass(s, c + vec3(0.0, 0.162, 0.0), vec3(0.247, 0.173, 0.024));
    lamp(s, c + vec3(0.0, 0.159, 0.015), vec3(0.108, 0.013, 0.016), 0x86FFB3, 0.73);
}
