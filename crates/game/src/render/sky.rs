//! Time of day: where the sun and moons are and what colour the light is.

use glam::Vec3;
use fellspar_core::worldgen::Dimension;

/// Lighting for one moment, in linear colour.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub sun: Vec3,
    pub moon_a: Vec3,
    pub moon_b: Vec3,
    /// 0 at night, 1 in full day.
    pub day: f32,
    pub night: f32,
    pub light_dir: Vec3,
    pub light: Vec3,
    pub shadow: f32,
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub glow: Vec3,
    pub up: Vec3,
    pub down: Vec3,
}

fn lin(c: u32) -> Vec3 {
    let f = |v: u32| ((v & 255) as f32 / 255.0).powf(2.2);
    Vec3::new(f(c >> 16), f(c >> 8), f(c))
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn arc(turn: f32, tilt: f32) -> Vec3 {
    let a = (turn - 0.25) * std::f32::consts::TAU;
    Vec3::new(a.cos(), a.sin() * tilt.cos(), a.sin() * tilt.sin()).normalize()
}

/// `time` counts days: the fraction is the hour (0 midnight, 0.5 noon).
fn sky(time: f64, storm: f32, fill: f32) -> Sky {
    let hour = time.fract() as f32;
    let sun = arc(hour, 0.42);
    // The big moon keeps an eight-day phase, the small one drifts faster.
    let moon_a = arc((hour + 0.5 + (time / 8.0).fract() as f32).fract(), -0.34);
    let moon_b = arc((hour + 0.31 + (time / 3.0).fract() as f32).fract(), 0.62);

    let e = sun.y;
    let day = ease(-0.06, 0.22, e);
    let night = 1.0 - ease(-0.20, 0.02, e);
    // Peaks while the sun crosses the horizon.
    let dusk = ease(-0.20, 0.0, e) * (1.0 - ease(0.05, 0.42, e));

    let mix = |n: Vec3, k: Vec3, d: Vec3| n.lerp(d, day).lerp(k, dusk * 0.85);
    // The original deep night at zero, up to 0.2's brighter night for
    // navigation. Only the sky supplies this light, so torches, direct
    // moonlight, midday and sealed interiors retain their own exposure.
    let dome = lin(0x070B22).lerp(lin(0x131C40), fill);
    let rim = lin(0x17233F).lerp(lin(0x3E507E), fill);
    let mut zenith = mix(dome, lin(0x2C3E86), lin(0x2277B4)) * (0.35 + 0.75 * day + 0.25 * dusk);
    let mut horizon = mix(rim, lin(0xE58A6C), lin(0xB9DDE6)) * (0.40 + 0.72 * day + 0.12 * dusk);
    let glow = lin(0xFFF0CC).lerp(lin(0xFF8A3C), dusk) * (0.25 + 0.9 * day + 0.9 * dusk) * (1.0 - night);

    let sun_color = lin(0xFFF3DC).lerp(lin(0xFF9A55), (1.0 - ease(0.02, 0.38, e)).clamp(0.0, 1.0));
    let sun_power = 3.5 * ease(-0.03, 0.20, e);
    let moon_power = 0.16 * ease(0.02, 0.18, moon_a.y) * (1.0 - ease(-0.16, -0.05, e));
    let (light_dir, mut light, shadow) = if sun_power > 0.0 {
        (sun, sun_color * sun_power, ease(-0.03, 0.05, e))
    } else {
        (moon_a, lin(0xA9BEFF) * moon_power, if moon_power > 0.0 { 1.0 } else { 0.0 })
    };
    let overhead = (lin(0x2A3A72) * 0.20).lerp(lin(0x536BA4) * 0.58, fill);
    let bounce = (lin(0x1C2444) * 0.16).lerp(lin(0x394765) * 0.36, fill);
    let mut up = mix(overhead, lin(0xB08AB0) * 0.85, lin(0xBCDDF2) * 1.02);
    let mut down = mix(bounce, lin(0x8A5F5A) * 0.45, lin(0xB9A98F) * 0.62);

    if storm > 0.0 {
        let grey = |c: Vec3, k: f32| {
            let l = c.dot(Vec3::new(0.21, 0.72, 0.07));
            c.lerp(Vec3::new(l * 0.92, l, l * 1.06) * k, storm * 0.85)
        };
        zenith = grey(zenith, 0.62);
        horizon = grey(horizon, 0.55);
        up = grey(up, 0.72);
        down = grey(down, 0.65);
        light *= 1.0 - 0.82 * storm;
    }
    Sky { sun, moon_a, moon_b, day, night, light_dir, light, shadow, zenith, horizon, glow: glow * (1.0 - 0.8 * storm), up, down }
}

/// The ember sea lights Cinderdeep from below, even at midnight. In
/// Skyreach, light bounces back up from the clouds beneath the islands.
pub fn in_dimension(dimension: Dimension, time: f64, storm: f32, night_fill: f32) -> Sky {
    let mut s = sky(time, storm, if dimension == Dimension::Surface { night_fill } else { 1.0 });
    match dimension {
        Dimension::Surface => {}
        Dimension::Cinder => {
            let dawn = s.day;
            s.zenith = lin(0x291332).lerp(lin(0x57243B), dawn);
            s.horizon = lin(0xC34532).lerp(lin(0xFF9858), dawn) * 0.88;
            s.glow = lin(0xFFA34C) * (0.32 + dawn * 0.95);
            s.up = lin(0x937997).lerp(lin(0xE0B4A7), dawn) * 0.76;
            s.down = lin(0xFF602C) * 0.65;
            s.light *= Vec3::new(0.90, 0.68, 0.55);
        }
        Dimension::Aether => {
            let day = s.day;
            s.zenith = lin(0x251A58).lerp(lin(0x4F67C4), day) * (0.50 + day * 0.55);
            s.horizon = lin(0x5953A2).lerp(lin(0xBDF4FF), day) * (0.50 + day * 0.68);
            s.up = s.up.lerp(lin(0xBBABFF) * (0.08 + day * 0.95), 0.42);
            // The upper terraces use pale quartz and sunlit gold. Leave
            // headroom in the highlights for their cut faces and inlays.
            s.light *= 1.0 - 0.34 * day;
            s.up *= 1.0 - 0.18 * day;
            s.down = lin(0xB9D7FC) * (0.10 + day * 0.59);
            s.glow = s.glow.lerp(lin(0xFFD8F5) * (0.16 + day * 0.95), 0.7);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_uses_original_sun_and_night_light_and_can_lift_darkness() {
        let at = |time, fill| in_dimension(Dimension::Surface, time, 0.0, fill);
        let midnight = at(0.0, 0.0);
        let lit = at(0.0, 1.0);
        assert!(midnight.up.abs_diff_eq(lin(0x2A3A72) * 0.20, 1e-6));
        assert!(midnight.zenith.abs_diff_eq(lin(0x070B22) * 0.35, 1e-6));
        assert!(lit.up.abs_diff_eq(lin(0x536BA4) * 0.58, 1e-6));
        assert_eq!(midnight.light, lit.light);
        assert!(at(0.5, 0.0).light.abs_diff_eq(lin(0xFFF3DC) * 3.5, 1e-6));
        assert!(at(0.5, 0.0).up.abs_diff_eq(at(0.5, 1.0).up, 1e-6));
    }

    #[test]
    fn light_never_jumps() {
        let mut last = sky(0.0, 0.0, 0.0);
        for i in 1..=20_000 {
            let s = sky(i as f64 / 10_000.0, 0.0, 0.0);
            assert!((s.light - last.light).length() < 0.05, "light jumps at {i}");
            assert!((s.up - last.up).length() < 0.02 && (s.horizon - last.horizon).length() < 0.02);
            // The shadow source may only swap while it is dark.
            if (s.light_dir - last.light_dir).length() > 0.1 {
                assert!(s.light.length() < 0.02 && last.light.length() < 0.05);
            }
            last = s;
        }
    }
}
