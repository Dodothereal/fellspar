//! Icons for everything that is not a block. The same art is used in the
//! interface, in the hand and on the ground.

use super::brush::*;
use fellspar_core::item::{FIRST_ITEM, it};
use std::f32::consts::{PI, TAU};

type Pal = [Rgb; 3];

fn metals(tier: u16) -> (Pal, f32, f32) {
    match tier {
        0 => (pal(0x33363F, 0x5E6470, 0xA7AEBA), 0.35, 0.0),
        1 => (pal(0x8F4A2C, 0xD98A55, 0xFFD0A4), 0.65, 0.0),
        2 => (pal(0x6B7078, 0xB4BAC2, 0xF2F5F7), 0.75, 0.0),
        3 => (pal(0x2F5FC4, 0x6FD2F2, 0xF0FDFF), 0.95, 0.35),
        _ => (pal(0x3D447A, 0x8790D6, 0xEEF1FF), 0.95, 0.22),
    }
}
const WOOD: (u32, u32, u32) = (0x6B4628, 0xA9793F, 0xDDB276);

fn blank(under: Rgb) -> Art {
    let mut a = Art::blank();
    a.relief = 0.7;
    a.each(|p, _, _| Px { c: under, ..p });
    a
}

/// Fill a closed outline. `f` maps a point inside to paint, given its distance
/// to the edge (in tile units).
fn shape(a: &mut Art, pts: &[[f32; 2]], f: impl Fn(f32, f32, f32) -> Px) {
    let n = pts.len();
    a.each(|p, u, v| {
        let mut inside = false;
        let mut d = f32::MAX;
        for i in 0..n {
            let (q, r) = (pts[i], pts[(i + 1) % n]);
            if (q[1] > v) != (r[1] > v) && u < (r[0] - q[0]) * (v - q[1]) / (r[1] - q[1]) + q[0] {
                inside = !inside;
            }
            let (ex, ey) = (r[0] - q[0], r[1] - q[1]);
            let t = (((u - q[0]) * ex + (v - q[1]) * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
            d = d.min(((u - q[0] - ex * t).powi(2) + (v - q[1] - ey * t).powi(2)).sqrt());
        }
        if inside { f(u, v, d) } else { p }
    });
}

/// Metal with a bright bevel facing the light.
fn cast(p: Pal, gloss: f32, glow: f32) -> impl Fn(f32, f32, f32) -> Px {
    move |u, v, d| {
        let bevel = step(0.045, 0.0, d);
        let sheen = ((u - v) * 9.0).sin() * 0.10;
        let t = 0.42 + sheen + (1.0 - v) * 0.22 + bevel * 0.32 - step(0.008, 0.0, d) * 0.55;
        Px::new(ramp(&p, t.clamp(0.0, 1.0)), 0.5 + (d * 9.0).min(0.5)).gloss(gloss).glow(glow * (0.5 + 0.5 * t))
    }
}

fn haft(a: &mut Art, x0: f32, y0: f32, x1: f32, y1: f32, w: f32) {
    let p = pal(WOOD.0, WOOD.1, WOOD.2);
    a.stroke([x0, y0], [x1, y1], 0.02, w, w * 0.88, false, move |t, s| Px::new(ramp(&p, 0.52 - s * 0.38 + (t * 60.0).sin() * 0.05), 0.6 - s * s * 0.3).gloss(0.2));
    // Cord wrapped at the grip
    for i in 0..5 {
        let t = 0.06 + i as f32 * 0.045;
        let (x, y) = (lerp(x0, x1, t), lerp(y0, y1, t));
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = (-dy / l * w * 1.15, dx / l * w * 1.15);
        a.stroke([x - nx, y - ny], [x + nx, y + ny], 0.0, 0.013, 0.013, false, |_, s| Px::new(tone(hex(0xD9C08C), 0.9 - s * 0.25), 0.9));
    }
}

fn tool(kind: u16, tier: u16) -> Art {
    let (p, gloss, glow) = metals(tier);
    let mut a = blank(p[1]);
    let m = cast(p, gloss, glow);
    match kind {
        0 => {
            haft(&mut a, 0.20, 0.86, 0.66, 0.34, 0.034);
            // A long curved beak and a short spike
            shape(&mut a, &[[0.30, 0.13], [0.48, 0.12], [0.66, 0.18], [0.80, 0.30], [0.90, 0.48], [0.93, 0.68], [0.84, 0.56], [0.74, 0.42], [0.66, 0.36], [0.60, 0.30], [0.46, 0.24]], m);
        }
        1 => {
            haft(&mut a, 0.22, 0.90, 0.70, 0.16, 0.034);
            // Bearded blade sweeping down the haft
            shape(&mut a, &[[0.60, 0.16], [0.44, 0.10], [0.26, 0.16], [0.16, 0.30], [0.15, 0.46], [0.24, 0.56], [0.36, 0.56], [0.42, 0.46], [0.56, 0.40], [0.72, 0.30]], m);
        }
        2 => {
            haft(&mut a, 0.16, 0.88, 0.62, 0.40, 0.034);
            shape(&mut a, &[[0.56, 0.32], [0.66, 0.18], [0.82, 0.10], [0.92, 0.08], [0.91, 0.20], [0.83, 0.35], [0.70, 0.46], [0.62, 0.46], [0.55, 0.40]], m);
        }
        3 => {
            // Leaf-shaped blade, cross-guard, wrapped grip
            shape(&mut a, &[[0.92, 0.07], [0.90, 0.22], [0.76, 0.44], [0.46, 0.70], [0.32, 0.58], [0.58, 0.28], [0.78, 0.11]], m);
            a.stroke([0.84, 0.15], [0.44, 0.58], 0.0, 0.012, 0.012, false, |_, _| Px::new(p[0], 0.4).gloss(gloss));
            a.stroke([0.24, 0.52], [0.52, 0.78], 0.18, 0.034, 0.034, false, |_, s| Px::new(tone(hex(0xC98A4E), 1.0 - s * 0.3), 1.0).gloss(0.6));
            haft(&mut a, 0.13, 0.90, 0.37, 0.65, 0.036);
            a.stamp(0.12, 0.90, 0.06, false, |dx, dy| ((dx * dx + dy * dy).sqrt() < 0.05).then(|| (1.0, Px::new(tone(hex(0xC98A4E), 1.0 - dy * 6.0), 1.0).gloss(0.6))));
        }
        _ => {
            haft(&mut a, 0.30, 0.92, 0.42, 0.56, 0.036);
            // Crescent
            a.each(|px, u, v| {
                let (x, y) = (u - 0.52, v - 0.40);
                let outer = 0.36 - (x * x + y * y).sqrt();
                let (x2, y2) = (u - 0.60, v - 0.45);
                let inner = (x2 * x2 + y2 * y2).sqrt() - 0.285;
                let d = outer.min(inner);
                let keep = d > 0.0 && !(u > 0.62 && v > 0.52);
                if keep { cast(p, gloss, glow)(u, v, d) } else { px }
            });
        }
    }
    a
}

fn bar(p: Pal, gloss: f32, glow: f32) -> Art {
    let mut a = blank(p[1]);
    for (x, y) in [(0.0f32, 0.17f32), (0.08, -0.02)] {
        let top = [[0.18 + x, 0.44 + y], [0.62 + x, 0.30 + y], [0.80 + x, 0.40 + y], [0.36 + x, 0.56 + y]];
        let side = [[0.10 + x, 0.58 + y], [0.18 + x, 0.44 + y], [0.36 + x, 0.56 + y], [0.32 + x, 0.74 + y]];
        let front = [[0.32 + x, 0.74 + y], [0.36 + x, 0.56 + y], [0.80 + x, 0.40 + y], [0.86 + x, 0.54 + y]];
        shape(&mut a, &front, |u, _, d| Px::new(tone(ramp(&p, 0.35 + u * 0.15), 1.0 - step(0.01, 0.0, d) * 0.3), 0.4).gloss(gloss).glow(glow * 0.4));
        shape(&mut a, &side, |_, _, d| Px::new(tone(ramp(&p, 0.18), 1.0 - step(0.01, 0.0, d) * 0.3), 0.3).gloss(gloss).glow(glow * 0.3));
        shape(&mut a, &top, |u, v, d| Px::new(ramp(&p, 0.82 + ((u - v) * 14.0).sin() * 0.10 + step(0.02, 0.0, d) * 0.15), 0.9).gloss(gloss).glow(glow));
    }
    a
}

/// A cluster of rounded stones.
fn lump(p: Pal, gloss: f32, glow: f32, seed: u32) -> Art {
    let mut a = blank(p[1]);
    let mut d = Dice(seed * 911 + 3);
    for (x, y, r) in [(0.36f32, 0.62f32, 0.24f32), (0.66, 0.60, 0.22), (0.50, 0.38, 0.22), (0.76, 0.40, 0.12)] {
        let (sk, t0) = (d.range(-0.25, 0.25), d.range(-0.08, 0.08));
        a.stamp(x, y, r * 1.2, false, |dx, dy| {
            let q = (((dx + dy * sk) / r).abs().powf(2.3) + (dy / r).abs().powf(2.3)).powf(1.0 / 2.3);
            (q < 1.0).then(|| {
                let c = cells(x + dx, y + dy, 9, 9, 0.9, seed);
                let facet = (rnd(c.id as i32, 1, seed) - 0.5) * 0.35;
                let t = 0.62 - (dx + dy) / r * 0.28 + facet + t0 - step(0.86, 1.0, q) * 0.5;
                (1.0, Px::new(ramp(&p, t.clamp(0.0, 1.0)), 0.9 - q * q * 0.5).gloss(gloss).glow(glow * t.max(0.0)))
            })
        });
    }
    a
}

fn shards(p: Pal, glow: f32) -> Art {
    let mut a = blank(p[1]);
    for pts in [
        [[0.20, 0.80], [0.14, 0.52], [0.26, 0.34], [0.38, 0.50], [0.36, 0.84]],
        [[0.62, 0.86], [0.60, 0.56], [0.76, 0.40], [0.88, 0.58], [0.80, 0.84]],
        [[0.36, 0.90], [0.32, 0.36], [0.48, 0.08], [0.66, 0.34], [0.64, 0.90]],
    ] {
        let mid = (pts[2][0] + (pts[0][0] + pts[4][0]) * 0.5) * 0.5;
        shape(&mut a, &pts, move |u, v, d| {
            let face = if u < mid - 0.03 { 0.88 } else if u < mid + 0.06 { 0.55 } else { 0.25 };
            Px::new(ramp(&p, face + (1.0 - v) * 0.15 + step(0.012, 0.0, d) * 0.3), 0.5 + face * 0.4).gloss(0.95).glow(glow * (0.4 + face * 0.6))
        });
    }
    a
}

fn hood(p: Pal, gloss: f32, glow: f32) -> Art {
    let mut a = blank(p[1]);
    shape(&mut a, &[[0.50, 0.12], [0.72, 0.20], [0.86, 0.42], [0.88, 0.78], [0.68, 0.84], [0.66, 0.54], [0.50, 0.44], [0.34, 0.54], [0.32, 0.84], [0.12, 0.78], [0.14, 0.42], [0.28, 0.20]], cast(p, gloss, glow));
    a.stroke([0.50, 0.13], [0.50, 0.44], 0.0, 0.022, 0.018, false, |_, s| Px::new(ramp(&p, 0.8 - s * 0.3), 1.1).gloss(gloss));
    a
}
fn coat(p: Pal, gloss: f32, glow: f32) -> Art {
    let mut a = blank(p[1]);
    shape(&mut a, &[[0.34, 0.12], [0.50, 0.20], [0.66, 0.12], [0.90, 0.24], [0.92, 0.52], [0.76, 0.54], [0.76, 0.88], [0.50, 0.92], [0.24, 0.88], [0.24, 0.54], [0.08, 0.52], [0.10, 0.24]], cast(p, gloss, glow));
    a.stroke([0.25, 0.70], [0.75, 0.70], 0.03, 0.030, 0.030, false, |_, s| Px::new(tone(hex(0x7A5232), 1.0 - s * 0.3), 1.0));
    a.stamp(0.50, 0.71, 0.06, false, |dx, dy| (dx.abs().max(dy.abs()) < 0.042).then(|| (1.0, Px::new(hex(0xE9C46A), 1.1).gloss(0.8))));
    a
}
fn boots(p: Pal, gloss: f32, glow: f32) -> Art {
    let mut a = blank(p[1]);
    for x in [0.0, 0.44] {
        shape(&mut a, &[[0.10 + x, 0.16], [0.34 + x, 0.16], [0.35 + x, 0.56], [0.48 + x, 0.68], [0.49 + x, 0.84], [0.10 + x, 0.84]], cast(p, gloss, glow));
        a.stroke([0.10 + x, 0.85], [0.49 + x, 0.85], 0.0, 0.026, 0.026, false, |_, s| Px::new(tone(hex(0x4A3222), 1.0 - s * 0.3), 0.8));
    }
    a
}

fn pail(fill: Option<(u32, u32, f32)>) -> Art {
    let p = pal(0x6B7078, 0xB4BAC2, 0xF2F5F7);
    let mut a = blank(p[1]);
    a.stroke([0.16, 0.36], [0.84, 0.36], -0.62, 0.016, 0.016, false, |_, s| Px::new(ramp(&p, 0.5 - s * 0.3), 0.8).gloss(0.7));
    shape(&mut a, &[[0.14, 0.36], [0.86, 0.36], [0.74, 0.90], [0.26, 0.90]], |u, v, d| Px::new(ramp(&p, 0.72 - (u - 0.35).abs() * 1.1 - step(0.012, 0.0, d) * 0.3 + ((v * 30.0).sin() * 0.03)), 0.7).gloss(0.7));
    a.stamp(0.50, 0.36, 0.38, false, |dx, dy| {
        let q = ((dx / 0.36).powi(2) + (dy / 0.105).powi(2)).sqrt();
        (q < 1.0).then(|| {
            let (c, g) = match fill {
                Some((lo, hi, g)) => (blend(hex(lo), hex(hi), 0.5 + (dx * 30.0 + dy * 40.0).sin() * 0.3), g),
                None => (hex(0x3A3E46), 0.0),
            };
            if q > 0.86 { (1.0, Px::new(p[2], 1.0).gloss(0.8)) } else { (1.0, Px::new(c, 0.3).gloss(0.9).glow(g)) }
        })
    });
    a
}

pub fn count() -> usize {
    (it::PAIL_EMBER - FIRST_ITEM + 1) as usize
}

pub fn paint(id: u16) -> Art {
    let hide = pal(0x5E3F2A, 0x9A6E48, 0xD0A678);
    match id {
        it::HAFT => {
            let mut a = blank(hex(WOOD.1));
            haft(&mut a, 0.18, 0.84, 0.82, 0.16, 0.042);
            a
        }
        it::FLINT => shards(pal(0x23262E, 0x4E5460, 0xAEB6C4), 0.0),
        it::COAL => lump(pal(0x0E1014, 0x2B2F39, 0x737C90), 0.7, 0.0, 1),
        it::RAW_COPPER => lump(pal(0x7A3A22, 0xCB7446, 0xFFC292), 0.45, 0.0, 2),
        it::COPPER_BAR => bar(pal(0x8F4A2C, 0xD98A55, 0xFFD0A4), 0.7, 0.0),
        it::RAW_IRON => lump(pal(0x7C6256, 0xC2A595, 0xF2E0D4), 0.35, 0.0, 3),
        it::IRON_BAR => bar(pal(0x6B7078, 0xB4BAC2, 0xF2F5F7), 0.8, 0.0),
        it::RAW_SUNMETAL => lump(pal(0x9A6716, 0xEBB138, 0xFFEB9A), 0.8, 0.05, 4),
        it::SUNMETAL_BAR => bar(pal(0xB27A1E, 0xF4C44E, 0xFFF4BE), 0.9, 0.08),
        it::FELLSPAR => shards(pal(0x3563D0, 0x6FD2F2, 0xF2FEFF), 0.55),
        it::RAW_STARSTEEL => lump(pal(0x2A2F58, 0x6D77BE, 0xE6EAFF), 0.9, 0.25, 5),
        it::STARSTEEL_BAR => bar(pal(0x3D447A, 0x8790D6, 0xEEF1FF), 0.95, 0.20),
        it::FIBRE => {
            let p = pal(0x6F7A34, 0xA9B054, 0xE2DE94);
            let mut a = blank(p[1]);
            let mut d = Dice(77);
            for _ in 0..26 {
                let x = d.range(0.22, 0.78);
                a.stroke([0.5 + (x - 0.5) * 0.35, 0.92], [x + d.range(-0.12, 0.12), d.range(0.08, 0.30)], (x - 0.5) * 0.9, 0.013, 0.004, false, |t, s| Px::new(ramp(&p, 0.2 + t * 0.6 - s * 0.1), 0.5));
            }
            a.stroke([0.36, 0.66], [0.64, 0.64], 0.1, 0.030, 0.030, false, |_, s| Px::new(tone(hex(0xD9C08C), 1.0 - s * 0.3), 1.0));
            a
        }
        it::CORD => {
            let mut a = blank(hex(0xCDB07A));
            for i in 0..5 {
                let r = 0.36 - i as f32 * 0.055;
                a.each(|px, u, v| {
                    let (x, y) = (u - 0.5, (v - 0.52) * 1.25);
                    let q = ((x * x + y * y).sqrt() - r).abs();
                    if q > 0.026 {
                        return px;
                    }
                    let tw = ((y.atan2(x) * 22.0 + q * 60.0).sin()) * 0.5 + 0.5;
                    Px::new(blend(hex(0x8F7444), hex(0xEBD6A4), tw), 0.6 + tw * 0.3)
                });
            }
            a
        }
        it::HIDE => {
            let mut a = blank(hide[1]);
            shape(&mut a, &[[0.22, 0.10], [0.36, 0.18], [0.64, 0.18], [0.78, 0.10], [0.86, 0.30], [0.76, 0.44], [0.80, 0.70], [0.90, 0.88], [0.68, 0.84], [0.50, 0.92], [0.32, 0.84], [0.10, 0.88], [0.20, 0.70], [0.24, 0.44], [0.14, 0.30]], |u, v, d| {
                let g = fbm(u, v, 7, 3, 9) * 0.3;
                Px::new(ramp(&hide, 0.5 + g - step(0.03, 0.0, d) * 0.4), 0.5 + g)
            });
            a
        }
        it::DOWN => {
            let mut a = blank(hex(0xF0EEE8));
            let p = pal(0xB9BCC8, 0xEDECE8, 0xFFFFFF);
            for i in 0..34 {
                let t = i as f32 / 33.0;
                let (x, y) = (lerp(0.24, 0.72, t), lerp(0.86, 0.16, t));
                let l = 0.22 * (t * PI).sin().powf(0.6) + 0.02;
                for s in [-1.0, 1.0] {
                    a.stroke([x, y], [x + s * l * 0.9 + 0.05, y - l * 0.25 + s * l * 0.35], s * 0.25, 0.014, 0.004, false, |k, _| Px::new(ramp(&p, 0.35 + k * 0.5), 0.5));
                }
            }
            a.stroke([0.20, 0.92], [0.74, 0.14], 0.05, 0.012, 0.005, false, |_, _| Px::new(hex(0xC9B48C), 0.9));
            a
        }
        it::LUMEN_DUST => {
            let mut a = blank(hex(0x5FE8D8));
            let mut d = Dice(4242);
            for i in 0..90 {
                let k = i as f32 / 90.0;
                let (x, y) = (0.5 + d.range(-0.36, 0.36) * (1.0 - k * 0.5), 0.86 - k * 0.5 * d.f() - 0.05);
                let r = d.range(0.018, 0.045);
                a.stamp(x, y, r, false, |dx, dy| {
                    let q = (dx * dx + dy * dy).sqrt() / r;
                    (q < 1.0).then(|| (step(1.0, 0.7, q), Px::new(blend(hex(0xF2FFFA), hex(0x35B8AC), q), 0.8).glow(0.95 - q * 0.4)))
                });
            }
            a
        }
        it::CARAPACE => {
            let p = pal(0x20283E, 0x465884, 0x9FD8F0);
            let mut a = blank(p[1]);
            for i in (0..4).rev() {
                let y = 0.24 + i as f32 * 0.17;
                a.stamp(0.5, y, 0.40, false, |dx, dy| {
                    let q = ((dx / (0.38 - i as f32 * 0.03)).powi(2) + (dy / 0.19).powi(2)).sqrt();
                    (q < 1.0 && dy < 0.12).then(|| (1.0, Px::new(ramp(&p, 0.75 - q * 0.6 - dy * 1.5), 0.9 - q * 0.4).gloss(0.85)))
                });
            }
            a
        }
        it::GLOAM_WISP => {
            let mut a = blank(hex(0x3A2E5E));
            a.each(|px, u, v| {
                let w = noise(u, v, 5, 3) * 0.10 + (v * 9.0).sin() * 0.05;
                let q = ((u - 0.5 + w) / (0.10 + 0.26 * v)).abs();
                if q > 1.0 || !(0.08..0.94).contains(&v) {
                    return px;
                }
                let core = step(0.9, 0.0, q);
                Px::new(blend(hex(0x2A2148), hex(0xB99CFF), core * (1.0 - v * 0.5)), core).glow(core * 0.6)
            });
            a
        }
        it::EMBER_HEART => {
            let mut a = lump(pal(0x7A1E12, 0xF0642A, 0xFFE08A), 0.4, 0.95, 6);
            a.relief = 1.0;
            a
        }
        it::OLD_CORE => {
            let mut a = blank(hex(0x59617A));
            a.stamp(0.5, 0.5, 0.42, false, |dx, dy| {
                let r = (dx * dx + dy * dy).sqrt();
                let ang = dy.atan2(dx);
                let teeth = 0.385 + 0.03 * (ang * 8.0).cos().signum();
                (r < teeth).then(|| {
                    let ring = step(0.30, 0.28, r);
                    let rune = step(0.018, 0.008, (r - 0.20).abs()) + step(0.05, 0.0, ((ang * 3.0).sin()).abs()) * step(0.21, 0.19, r) * step(0.06, 0.09, r);
                    let eye = step(0.085, 0.06, r);
                    let k = (rune + eye).clamp(0.0, 1.0);
                    let stone = blend(hex(0x59617A), hex(0x9AA4BA), 0.6 - (dx + dy) * 0.9);
                    (1.0, Px::new(blend(tone(stone, 0.7 + 0.3 * (1.0 - ring)), hex(0x9AF2FF), k), 0.8 - ring * 0.3).glow(k))
                })
            });
            a
        }
        it::BRAMBLEBERRIES => {
            let mut a = blank(hex(0xC22C62));
            a.stroke([0.50, 0.08], [0.50, 0.40], 0.1, 0.016, 0.012, false, |_, _| Px::new(hex(0x4C7A3E), 0.5));
            for (x, y) in [(0.34f32, 0.52f32), (0.64, 0.50), (0.50, 0.70)] {
                for k in 0..9 {
                    let ang = k as f32 * 2.4;
                    let rr = 0.042 * (k as f32).sqrt();
                    a.stamp(x + ang.cos() * rr, y + ang.sin() * rr, 0.06, false, |dx, dy| {
                        let q = (dx * dx + dy * dy).sqrt() / 0.052;
                        (q < 1.0).then(|| (1.0, Px::new(blend(hex(0xFFA8C0), hex(0x8E1440), (q + (dx + dy) * 7.0).clamp(0.0, 1.0)), 0.9 - q * 0.4).gloss(0.85)))
                    });
                }
            }
            a
        }
        it::RAW_HAUNCH | it::ROAST_HAUNCH => {
            let p = if id == it::RAW_HAUNCH { pal(0xA8424A, 0xE0787A, 0xFBC0B4) } else { pal(0x6E3518, 0xB5692F, 0xEBB268) };
            let mut a = blank(p[1]);
            a.stroke([0.60, 0.62], [0.88, 0.90], 0.0, 0.036, 0.030, false, |_, s| Px::new(tone(hex(0xF1E8D8), 1.0 - s * 0.2), 0.7));
            for (x, y) in [(0.86f32, 0.93f32), (0.93, 0.86)] {
                a.stamp(x, y, 0.06, false, |dx, dy| ((dx * dx + dy * dy).sqrt() < 0.05).then(|| (1.0, Px::new(hex(0xF1E8D8), 0.8))));
            }
            a.stamp(0.42, 0.42, 0.40, false, |dx, dy| {
                let (x, y) = ((dx + dy) * 0.707, (dy - dx) * 0.707);
                let q = ((x / 0.36).powi(2) + (y / 0.27).powi(2)).sqrt();
                (q < 1.0).then(|| (1.0, Px::new(ramp(&p, 0.65 - (dx + dy) * 0.8 - q * q * 0.3 + (y * 60.0).sin() * 0.05), 1.0 - q * q * 0.6).gloss(0.45)))
            });
            a
        }
        it::RAW_FIN | it::SMOKED_FIN => {
            let p = if id == it::RAW_FIN { pal(0x2C5E8C, 0x5FB0CE, 0xD8F6FA) } else { pal(0x6E4420, 0xB87E3E, 0xF0CE90) };
            let mut a = blank(p[1]);
            shape(&mut a, &[[0.80, 0.50], [0.96, 0.28], [0.92, 0.50], [0.96, 0.74]], |_, _, d| Px::new(ramp(&p, 0.4 + d * 3.0), 0.5));
            a.stamp(0.45, 0.51, 0.40, false, |dx, dy| {
                let k = dx / 0.38;
                let half = 0.20 * (1.0 - k * k).max(0.0).sqrt() * (1.0 - 0.25 * k);
                (k.abs() < 1.0 && dy.abs() < half).then(|| {
                    let sc = (((dx * 26.0).sin() * (dy * 34.0 + (dx * 13.0).floor()).sin()) * 0.5 + 0.5) * 0.18;
                    let stripe = step(0.022, 0.010, (dy + 0.01).abs()) * step(-0.24, -0.16, dx);
                    let c = ramp(&p, 0.62 - dy * 2.0 + sc - 0.1);
                    let g = if id == it::RAW_FIN { stripe * 0.8 } else { 0.0 };
                    (1.0, Px::new(blend(c, p[2], stripe * 0.8), 0.7).gloss(0.6).glow(g))
                })
            });
            a.stamp(0.19, 0.47, 0.03, false, |dx, dy| ((dx * dx + dy * dy).sqrt() < 0.022).then(|| (1.0, Px::new(hex(0x14161C), 1.0).gloss(1.0))));
            a
        }
        it::BARLEY_LOAF => {
            let p = pal(0x8A5424, 0xCF9148, 0xF6D694);
            let mut a = blank(p[1]);
            a.stamp(0.5, 0.54, 0.44, false, |dx, dy| {
                let q = ((dx / 0.42).powi(2) + (dy / 0.27).powi(2)).sqrt();
                (q < 1.0).then(|| {
                    let cut = step(0.030, 0.0, (((dx * 3.2 + dy * 1.4) * 1.6).rem_euclid(0.5) - 0.25).abs()) * step(0.9, 0.6, q);
                    (1.0, Px::new(blend(ramp(&p, 0.70 - dy * 1.4 - q * q * 0.4), hex(0xFBEBC4), cut * 0.8), 1.0 - q * q * 0.6 - cut * 0.2))
                })
            });
            a
        }
        it::ROOT | it::ROAST_ROOT => {
            let p = if id == it::ROOT { pal(0xA32E1C, 0xEE6A34, 0xFFC27A) } else { pal(0x5E2C18, 0xA85A2C, 0xE0A060) };
            let mut a = blank(p[1]);
            if id == it::ROOT {
                for x in [-0.14f32, 0.0, 0.14] {
                    a.stroke([0.5, 0.34], [0.5 + x * 1.7, 0.06], x, 0.020, 0.008, false, |t, _| Px::new(blend(hex(0x5E2A38), hex(0xB8584E), t), 0.5));
                }
            }
            a.stamp(0.5, 0.58, 0.36, false, |dx, dy| {
                let half = 0.27 * (1.0 - ((dy + 0.06) / 0.33).powi(2)).max(0.0).sqrt() * (1.0 - (dy + 0.27) * 0.55);
                (dx.abs() < half && dy > -0.27).then(|| (1.0, Px::new(ramp(&p, 0.72 - (dx.abs() / half) * 0.4 - dx * 0.5 - step(0.03, 0.0, ((dy * 11.0).fract() - 0.5).abs()) * 0.25), 0.9 - (dx / half).powi(2) * 0.4).gloss(0.3).glow(if id == it::ROOT { 0.18 } else { 0.0 })))
            });
            a
        }
        it::BEANS => {
            let mut a = blank(hex(0x3E6FE0));
            for (x, y, r0) in [(0.34f32, 0.36f32, 0.5f32), (0.64, 0.46, -0.6), (0.42, 0.70, 1.5), (0.72, 0.74, 0.3)] {
                a.stamp(x, y, 0.18, false, |dx, dy| {
                    let (u, v) = (dx * r0.cos() + dy * r0.sin(), dy * r0.cos() - dx * r0.sin());
                    let v2 = v + u * u * 3.2 - 0.03;
                    let q = ((u / 0.15).powi(2) + (v2 / 0.085).powi(2)).sqrt();
                    (q < 1.0).then(|| (1.0, Px::new(blend(hex(0xCFE2FF), hex(0x2A4FB4), (q * 0.8 + (dx + dy) * 2.6).clamp(0.0, 1.0)), 0.9 - q * 0.4).gloss(0.8)))
                });
            }
            a
        }
        it::STEW => {
            let mut a = blank(hex(0xA9793F));
            shape(&mut a, &[[0.10, 0.46], [0.90, 0.46], [0.78, 0.80], [0.62, 0.88], [0.38, 0.88], [0.22, 0.80]], |u, v, d| Px::new(ramp(&pal(WOOD.0, WOOD.1, WOOD.2), 0.66 - (u - 0.4).abs() * 0.8 + (v * 50.0).sin() * 0.04 - step(0.012, 0.0, d) * 0.3), 0.6));
            a.stamp(0.5, 0.46, 0.42, false, |dx, dy| {
                let q = ((dx / 0.40).powi(2) + (dy / 0.13).powi(2)).sqrt();
                (q < 1.0).then(|| {
                    if q > 0.88 {
                        return (1.0, Px::new(hex(WOOD.2), 1.0));
                    }
                    let c = cells(0.5 + dx, 0.5 + dy * 2.4, 8, 8, 0.9, 12);
                    let bit = step(0.34, 0.26, c.f1);
                    let tint = [hex(0xE07A3A), hex(0x5AA0E8), hex(0xB5692F), hex(0x8FB04A)][(c.id >> 5) as usize & 3];
                    (1.0, Px::new(blend(hex(0xB5602A), tint, bit), 0.4 + bit * 0.3).gloss(0.7))
                })
            });
            a
        }
        it::TONIC => {
            let mut a = blank(hex(0xBFE8EE));
            a.stroke([0.50, 0.10], [0.50, 0.22], 0.0, 0.070, 0.070, false, |_, s| Px::new(tone(hex(0xA9793F), 1.0 - s * 0.3), 0.9));
            a.stamp(0.5, 0.56, 0.40, false, |dx, dy| {
                let neck = dx.abs() < 0.075 && (-0.36..-0.16).contains(&dy);
                let r = (dx * dx + (dy - 0.06).powi(2)).sqrt();
                (neck || r < 0.29).then(|| {
                    let rim = if neck { step(0.05, 0.07, dx.abs()) } else { step(0.25, 0.285, r) };
                    let fill = dy > -0.02 + (dx * 20.0).sin() * 0.008;
                    let c = if fill { blend(hex(0xF4F0FF), hex(0xA89CE8), (dy * 2.0 + 0.3).clamp(0.0, 1.0)) } else { hex(0xD8F2F4) };
                    let hi = step(0.05, 0.0, ((dx + 0.12).powi(2) + (dy - 0.02).powi(2)).sqrt());
                    (1.0, Px::new(blend(blend(c, hex(0x8FB6C4), rim), hex(0xFFFFFF), hi), 0.8 - rim * 0.3).gloss(1.0).glow(if fill { 0.25 } else { 0.0 }))
                })
            });
            a
        }
        it::BARLEY_SEED => {
            let mut a = blank(hex(0xD9B25A));
            let mut d = Dice(818);
            for _ in 0..15 {
                let (x, y, r0) = (d.range(0.20, 0.80), d.range(0.28, 0.82), d.f() * PI);
                a.stamp(x, y, 0.09, false, |dx, dy| {
                    let (u, v) = (dx * r0.cos() + dy * r0.sin(), dy * r0.cos() - dx * r0.sin());
                    let q = ((u / 0.082).powi(2) + (v / 0.036).powi(2)).sqrt();
                    (q < 1.0).then(|| (1.0, Px::new(blend(hex(0xFBE6A8), hex(0x9A6C22), (q * 0.7 + v * 9.0 + 0.1).clamp(0.0, 1.0)), 0.9 - q * 0.4)))
                });
            }
            a
        }
        it::BARLEY_SHEAF => {
            let p = pal(0xA8741E, 0xE4B04A, 0xFFE9A8);
            let mut a = blank(p[1]);
            let mut d = Dice(515);
            for i in 0..18 {
                let x = 0.18 + i as f32 / 17.0 * 0.64;
                let top = 0.10 + (x - 0.5).abs() * 0.35 + d.range(0.0, 0.06);
                a.stroke([0.5 + (x - 0.5) * 0.45, 0.94], [x, top], (x - 0.5) * 0.4, 0.012, 0.007, false, |t, s| Px::new(ramp(&p, 0.15 + t * 0.4 - s * 0.1), 0.5));
                for k in 0..5 {
                    let y = top + k as f32 * 0.036;
                    for s in [-1.0, 1.0] {
                        a.stroke([x, y + 0.02], [x + s * 0.028, y - 0.010], 0.0, 0.013, 0.007, false, |t, _| Px::new(ramp(&p, 0.5 + 0.5 * t), 0.9));
                    }
                }
            }
            a.stroke([0.34, 0.64], [0.66, 0.64], 0.12, 0.034, 0.034, false, |_, s| Px::new(tone(hex(0xB5383A), 1.05 - s * 0.3), 1.1));
            a
        }
        it::FLINT_PICK..=it::STARSTEEL_SICKLE => {
            let k = id - it::FLINT_PICK;
            tool(k % 5, k / 5)
        }
        it::HIDE_HOOD => hood(hide, 0.12, 0.0),
        it::HIDE_COAT => coat(hide, 0.12, 0.0),
        it::HIDE_BOOTS => boots(hide, 0.12, 0.0),
        it::COPPER_HOOD..=it::STARSTEEL_BOOTS => {
            let k = id - it::COPPER_HOOD;
            let (p, g, l) = metals([1, 2, 4][(k / 3) as usize]);
            [hood, coat, boots][(k % 3) as usize](p, g, l * 0.6)
        }
        it::BOW => {
            let mut a = blank(hex(WOOD.1));
            a.stroke([0.22, 0.10], [0.90, 0.78], 0.0, 0.007, 0.007, false, |_, _| Px::new(hex(0xEDE3CC), 0.6));
            let p = pal(WOOD.0, WOOD.1, WOOD.2);
            a.stroke([0.22, 0.10], [0.90, 0.78], 0.40, 0.030, 0.030, false, |t, s| Px::new(ramp(&p, 0.55 - s * 0.35 + (t * 40.0).sin() * 0.05), 0.8));
            a.stroke([0.24, 0.52], [0.48, 0.76], 0.05, 0.042, 0.042, false, |t, s| Px::new(tone(hex(0x9C4650), 1.0 - s * 0.3 + (t * 70.0).sin() * 0.08), 1.0));
            a
        }
        it::ARROW => {
            let mut a = blank(hex(WOOD.1));
            a.stroke([0.14, 0.86], [0.80, 0.20], 0.0, 0.018, 0.018, false, |_, s| Px::new(tone(hex(WOOD.2), 1.0 - s * 0.3), 0.7));
            shape(&mut a, &[[0.93, 0.07], [0.88, 0.32], [0.80, 0.27], [0.73, 0.20], [0.68, 0.12]], cast(metals(0).0, 0.4, 0.0));
            for k in 0..4 {
                let t = k as f32 * 0.045;
                for s in [-1.0f32, 1.0] {
                    let (x, y) = (0.18 + t, 0.82 - t);
                    a.stroke([x, y], [x - 0.02 + s * 0.085 - 0.04, y + 0.04 + s * 0.085], 0.1, 0.020, 0.006, false, |q, _| Px::new(blend(hex(0xF4F1EA), hex(0xC7B7D8), q), 0.6));
                }
            }
            a
        }
        it::PAIL => pail(None),
        it::PAIL_WATER => pail(Some((0x1F7C92, 0x7ED8E0, 0.0))),
        it::PAIL_EMBER => pail(Some((0xD8481A, 0xFFDC7A, 0.95))),
        _ => Art::fill(0.0, |u, _| Px::new(if u < 0.5 { hex(0xFF00AA) } else { hex(0x101010) }, 0.0)),
    }
}

/// Surfaces for creatures and effects, painted after the item icons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Skin {
    /// Flat white, tinted by whoever uses it.
    Plain,
    Fluff,
    Pelt,
    Shell,
    Smoke,
    Chitin,
    Wing,
    Scales,
    Feather,
    Charcoal,
    Sleeve,
    Spark,
    Puff,
}

impl Skin {
    pub const ALL: [Skin; 13] = [Skin::Plain, Skin::Fluff, Skin::Pelt, Skin::Shell, Skin::Smoke, Skin::Chitin, Skin::Wing, Skin::Scales, Skin::Feather, Skin::Charcoal, Skin::Sleeve, Skin::Spark, Skin::Puff];
}

pub fn paint_skin(s: Skin) -> Art {
    match s {
        Skin::Plain => Art::fill(0.0, |_, _| Px::new([1.0; 3], 0.0)),
        Skin::Fluff => {
            let mut a = Art::fill(0.8, |u, v| Px::new(tone([1.0; 3], 0.70 + fbm(u, v, 5, 2, 501) * 0.2), 0.1));
            let mut d = Dice(99);
            for i in 0..380 {
                let (x, y, g) = (d.f(), d.f(), d.f() * TAU);
                let k = i as f32 / 380.0;
                a.stroke([x, y], [x + g.cos() * 0.05, y + g.sin() * 0.03 + 0.04], d.range(-0.5, 0.5), 0.013, 0.003, true, |t, _| Px::new(tone([1.0; 3], 0.72 + 0.28 * k + 0.10 * t), 0.2 + k * 0.5));
            }
            a
        }
        Skin::Pelt => {
            let mut a = Art::fill(0.6, |u, v| Px::new(tone([1.0; 3], 0.62 + fbm(u, v, 4, 3, 502) * 0.25), 0.1));
            let mut d = Dice(199);
            for i in 0..700 {
                let (x, y) = (d.f(), d.f());
                let k = i as f32 / 700.0;
                a.stroke([x, y], [x + d.range(-0.02, 0.02), y + d.range(0.04, 0.08)], 0.1, 0.007, 0.002, true, |t, _| Px::new(tone([1.0; 3], 0.60 + 0.34 * k + 0.08 * t), 0.2 + k * 0.4));
            }
            a
        }
        Skin::Shell => Art::fill(1.0, |u, v| {
            let c = cells(u, v, 3, 3, 0.35, 503);
            let e = step(0.03, 0.18, c.f2 - c.f1);
            let ring = ((c.f1 * 26.0).sin() * 0.5 + 0.5) * 0.18;
            Px::new(blend(hex(0x3E4436), blend(hex(0x7A7A5C), hex(0xA9A580), 1.0 - c.f1 + ring), e), e * (0.9 - c.f1 * 0.5) + ring * 0.3).gloss(0.25)
        }),
        Skin::Smoke => Art::fill(0.4, |u, v| {
            let n = fbm(u, v, 4, 5, 504);
            let holes = step(-0.20, -0.02, n + (v - 0.55) * -0.35);
            Px::new(blend(hex(0x7E93AE), hex(0xE6F0F6), 0.5 + n * 0.9), n).alpha(holes).gloss(0.1).glow(0.10 + step(0.25, 0.55, n) * 0.25)
        }),
        Skin::Chitin => Art::fill(0.9, |u, v| {
            let y = v * 5.0;
            let f = y.fract();
            let g = fbm(u, v, 9, 3, 505) * 0.2;
            Px::new(blend(hex(0x1C2236), hex(0x55689A), (f * 0.8 + g).clamp(0.0, 1.0)), f * 0.7).gloss(0.85)
        }),
        Skin::Wing => {
            let mut a = Art::blank();
            a.each(|px, u, v| {
                // One wing: hinge at the left edge.
                let (x, y) = (u, v - 0.42);
                let half = 0.40 * (x * PI * 0.62).sin().max(0.0) * (1.0 - 0.18 * (x * 9.0).cos());
                let low = v > 0.55 && ((x - 0.30) / 0.30).powi(2) + ((v - 0.66) / 0.28).powi(2) < 1.0;
                if !(y.abs() < half || low) {
                    return Px { c: hex(0x7A68C8), ..px };
                }
                let eye = (((x - 0.62) / 0.13).powi(2) + ((v - 0.34) / 0.13).powi(2)).sqrt();
                let vein = step(0.06, 0.0, ((y.atan2(x) * 9.0).sin()).abs());
                let c = blend(blend(hex(0x3C2F78), hex(0xC3A8F4), x), hex(0x2A2058), vein * 0.6);
                let c = if eye < 1.0 { blend(hex(0xFFE9A0), hex(0xF08A3C), eye) } else { c };
                Px::new(c, 0.5).glow(if eye < 1.0 { 0.75 } else { 0.06 })
            });
            a
        }
        Skin::Scales => Art::fill(0.8, |u, v| {
            let y = v * 9.0;
            let row = y.floor() as i32;
            let x = u * 9.0 + if row & 1 == 0 { 0.0 } else { 0.5 };
            let (fx, fy) = (x.fract() - 0.5, y.fract());
            let d = (fx * fx * 2.4 + (fy - 0.1).powi(2)).sqrt();
            Px::new(tone([1.0; 3], 1.02 - d * 0.55), 1.0 - d).gloss(0.8)
        }),
        Skin::Feather => {
            let mut a = Art::fill(0.7, |_, _| Px::new(tone([1.0; 3], 0.66), 0.0));
            for row in 0..8 {
                for col in 0..6 {
                    let x = (col as f32 + if row % 2 == 0 { 0.25 } else { 0.75 }) / 6.0;
                    let y = row as f32 / 8.0;
                    a.stamp(x, y, 0.17, true, |dx, dy| {
                        let q = ((dx / 0.092).powi(2) + (dy / 0.15).powi(2)).sqrt();
                        (q < 1.0 && dy > -0.06).then(|| (step(1.0, 0.9, q), Px::new(tone([1.0; 3], 0.78 + 0.24 * (1.0 - q) - step(0.007, 0.0, dx.abs()) * 0.12), 0.6 + dy)))
                    });
                }
            }
            a
        }
        Skin::Charcoal => Art::fill(1.0, |u, v| {
            let c = cells(u + fbm(u, v, 4, 2, 506) * 0.08, v, 5, 5, 0.95, 507);
            let e = step(0.0, 0.13, c.f2 - c.f1);
            let hot = (1.0 - e) * (0.45 + 0.55 * noise(u, v, 3, 508)).clamp(0.0, 1.0);
            Px::new(blend(blend(hex(0x1B1618), hex(0x3E3230), rnd(c.id as i32, 1, 5)), hex(0xFF7A24), hot), e * 0.6).glow(hot)
        }),
        Skin::Sleeve => Art::fill(0.5, |u, v| {
            let knit = ((u * 16.0 * PI).sin() * (v * 16.0 * PI + (u * 16.0).floor()).sin()) * 0.5 + 0.5;
            let cuff = step(0.86, 0.88, v);
            Px::new(blend(tone(hex(0x2E6F78), 0.75 + knit * 0.35), hex(0xD9A860), cuff), knit * 0.5).gloss(0.05)
        }),
        Skin::Spark => Art::fill(0.0, |u, v| {
            let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
            Px::new([1.0; 3], 0.0).alpha(step(1.0, 0.7, r)).glow(1.0)
        }),
        Skin::Puff => Art::fill(0.0, |u, v| {
            let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0 + fbm(u, v, 4, 3, 509) * 0.35;
            Px::new([1.0; 3], 0.0).alpha(step(0.9, 0.6, r))
        }),
    }
}
