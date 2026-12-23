//! Rock, ground, foliage and plants.

use super::brush::*;
use fellspar_core::tex::Tex;
use std::f32::consts::{PI, TAU};

pub fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    Some(match t {
        Fellstone => fellstone(),
        Darkfell => darkfell(),
        Chalk => chalk(),
        Ochrestone => ochrestone(),
        Basalt => basalt(),
        Marble => marble(),
        Underbone => underbone(),
        Cinderrock => cinderrock(),
        Loam => loam(),
        SunSward => sward(pal(0x7F8A34, 0xAFAE48, 0xDCCB6A), 11),
        DuskSward => sward(pal(0x3C4478, 0x5D5F9E, 0x8C86C8), 12),
        EmberSward => sward(pal(0x86402F, 0xB8643A, 0xE39A52), 13),
        MireSward => sward(pal(0x3F4F35, 0x64733F, 0x94985A), 14),
        TealSward => sward(pal(0x22666A, 0x3C9288, 0x79C2A4), 15),
        SunSwardSide => turf_side(pal(0x7F8A34, 0xAFAE48, 0xDCCB6A), 21),
        DuskSwardSide => turf_side(pal(0x3C4478, 0x5D5F9E, 0x8C86C8), 22),
        EmberSwardSide => turf_side(pal(0x86402F, 0xB8643A, 0xE39A52), 23),
        MireSwardSide => turf_side(pal(0x3F4F35, 0x64733F, 0x94985A), 24),
        TealSwardSide => turf_side(pal(0x22666A, 0x3C9288, 0x79C2A4), 25),
        SnowSide => snow_side(),
        GlowmossSide => glowmoss_side(),
        Sand => sand(pal(0xC9AE7F, 0xE4CC9C, 0xF6E6C2), 31),
        OchreSand => sand(pal(0xBC7342, 0xDC9558, 0xF2BC84), 32),
        Salt => salt(),
        Scree => scree(),
        Clay => clay(),
        Mud => mud(),
        Snow => snow(),
        Ice => ice(),
        DeepIce => deep_ice(),
        CoalSeam => seam(fellstone(), pal(0x101218, 0x23262F, 0x5A6070), 0.75, 0.0, 41),
        CopperSeam => seam(fellstone(), pal(0x8C4326, 0xD67C46, 0xFFC08A), 0.7, 0.0, 42),
        IronSeam => seam(fellstone(), pal(0x8D7468, 0xCDB3A2, 0xF5E6DA), 0.6, 0.0, 43),
        SunmetalSeam => seam(darkfell(), pal(0xA8741E, 0xF0B93E, 0xFFEFA0), 0.85, 0.05, 44),
        FellsparSeam => crystal_seam(darkfell(), pal(0x3B63C8, 0x63C6EE, 0xE2FBFF), 0.8, 45),
        StarsteelSeam => star_seam(),
        Glowmoss => glowmoss(),
        LumenStem => lumen_stem(),
        LumenCap => lumen_cap(),
        LumenGill => lumen_gill(),
        CrystalCyan => crystal(pal(0x1C6E9C, 0x46C3DF, 0xDDFCFF), 51),
        CrystalRose => crystal(pal(0x9C2C6B, 0xE969A8, 0xFFE3F2), 52),
        Water => water(),
        Emberflow => emberflow(),
        LanternBark => bark(pal(0x9A8F7E, 0xD2C8B2, 0xF3ECDC), 7, 61),
        DuskBark => bark(pal(0x231D33, 0x41365A, 0x6B5C8A), 9, 62),
        CinderBark => bark(pal(0x45291F, 0x74462F, 0xA56D45), 8, 63),
        RimeBark => bark(pal(0x3A4650, 0x64737D, 0x9BABB2), 10, 64),
        FenBark => bark(pal(0x33382A, 0x59603F, 0x8A8F5E), 6, 65),
        LanternRing => rings(pal(0x9A8F7E, 0xD2C8B2, 0xF3ECDC), pal(0xC49A55, 0xE8C988, 0xF8E6BA)),
        DuskRing => rings(pal(0x231D33, 0x41365A, 0x6B5C8A), pal(0x6C4F7E, 0x9A79A8, 0xC6ABCE)),
        CinderRing => rings(pal(0x45291F, 0x74462F, 0xA56D45), pal(0xA85A38, 0xD28A5A, 0xEDBB8B)),
        RimeRing => rings(pal(0x3A4650, 0x64737D, 0x9BABB2), pal(0x9FA9A2, 0xC9D0C4, 0xE9ECE2)),
        FenRing => rings(pal(0x33382A, 0x59603F, 0x8A8F5E), pal(0x8A8347, 0xB5AD6C, 0xD8D29B)),
        LanternLeaf => leaves(Leaf::Coin, pal(0xB97A1E, 0xEDB53A, 0xFFE58C), 150, 71),
        DuskLeaf => leaves(Leaf::Almond, pal(0x3A2C78, 0x6B55B8, 0xB59AE8), 130, 72),
        CinderLeaf => leaves(Leaf::Star, pal(0x8C1F22, 0xD9482E, 0xFF9A4C), 96, 73),
        RimeLeaf => leaves(Leaf::Needle, pal(0x1F4F57, 0x3F8582, 0x93CDBD), 330, 74),
        FenLeaf => leaves(Leaf::Willow, pal(0x3C5426, 0x6F8A3C, 0xB3BF68), 170, 75),
        SunGrass => blades(pal(0x74802F, 0xB3B047, 0xF0DE80), 26, 0.9, 81),
        DuskGrass => blades(pal(0x363F74, 0x6266AC, 0xA39CE0), 24, 0.85, 82),
        EmberGrass => blades(pal(0x7A3527, 0xBE6839, 0xF2AE62), 24, 0.85, 83),
        TealGrass => blades(pal(0x1D5C62, 0x3D968A, 0x8FD4B2), 26, 0.8, 84),
        FrostTuft => blades(pal(0x7DA0B0, 0xBBD5DE, 0xF6FCFF), 16, 0.55, 85),
        Reed => reed(),
        Sunbell => flower(Bloom::Bell, pal(0xD98B12, 0xFFC93C, 0xFFF3B0), 0x7F8A34, 91),
        Duskbell => flower(Bloom::Bell, pal(0x5A35B8, 0x9A6BF0, 0xE6D2FF), 0x3C4478, 92),
        EmberPoppy => flower(Bloom::Cup, pal(0xA3161E, 0xEA3D2F, 0xFFA06A), 0x86402F, 93),
        Skyflax => flower(Bloom::Spray, pal(0x2B62C4, 0x5AA5F0, 0xD0EBFF), 0x5C8040, 94),
        Moonthistle => flower(Bloom::Thistle, pal(0xA8A4C4, 0xE4E2F2, 0xFFFFFF), 0x5E7A66, 95),
        Glowcap => glowcaps(),
        CaveFern => fern(),
        DryShrub => shrub(),
        SeaRibbon => ribbon(),
        FanCoral => coral(),
        Mirepad => pad(),
        HangingVine => vine(),
        Brambleberry => bramble(),
        CrystalSprig => sprig(),
        Barley0 | Barley1 | Barley2 | Barley3 => barley(t as u16 - Barley0 as u16),
        Emberroot0 | Emberroot1 | Emberroot2 | Emberroot3 => emberroot(t as u16 - Emberroot0 as u16),
        Bluebean0 | Bluebean1 | Bluebean2 | Bluebean3 => bluebean(t as u16 - Bluebean0 as u16),
        TilledTop => tilled(false),
        TilledWet => tilled(true),
        _ => return None,
    })
}

/// Raked furrows, dry or dark with water.
fn tilled(wet: bool) -> Art {
    let mut a = loam();
    a.relief = 1.2;
    a.each(|px, u, v| {
        let f = ((v + noise(u, v, 4, 360) * 0.015) * TAU * 4.0).sin() * 0.5 + 0.5;
        let k = if wet { 0.55 } else { 0.95 };
        let gloss = if wet { 0.35 + 0.35 * (1.0 - f) } else { 0.08 };
        Px { c: tone(px.c, k * (0.72 + 0.40 * f)), h: px.h * 0.3 + f * 0.8, gloss, ..px }
    });
    a
}

/// Chunky faceted stone: every voronoi cell is a tilted plane.
fn facets(u: f32, v: f32, n: i32, warp: f32, seed: u32) -> (f32, f32, u32) {
    let wu = u + fbm(u, v, 4, 3, seed + 1) * warp;
    let wv = v + fbm(u, v, 4, 3, seed + 2) * warp;
    let c = cells(wu, wv, n, n, 0.95, seed);
    let a = rnd(c.id as i32, 5, seed) * TAU;
    let tilt = (c.dx * a.cos() + c.dy * a.sin()) * 0.75;
    let edge = step(0.0, 0.16, c.f2 - c.f1);
    (edge, (0.5 + tilt + (rnd(c.id as i32, 9, seed) - 0.5) * 0.35).clamp(0.0, 1.0), c.id)
}

fn fellstone() -> Art {
    let p = pal(0x59617A, 0x7D879F, 0xA6B0C3);
    Art::fill(1.0, |u, v| {
        let (e, f, id) = facets(u, v, 5, 0.09, 100);
        let (e2, f2, _) = facets(u, v, 11, 0.05, 101);
        let g = fbm(u, v, 12, 3, 102) * 0.10;
        let t = 0.18 + f * 0.42 + f2 * 0.18 + g + (rnd(id as i32, 3, 1) - 0.5) * 0.12;
        let c = blend(tone(p[0], 0.72), ramp(&p, t), 0.35 + 0.65 * e);
        Px::new(blend(c, tone(c, 0.88), 1.0 - e2), f * 0.45 * e + 0.35 * e + f2 * 0.10 + e2 * 0.05).gloss(0.18)
    })
}

fn darkfell() -> Art {
    let p = pal(0x262A3D, 0x3A4059, 0x5C6484);
    Art::fill(1.1, |u, v| {
        let (e, f, _) = facets(u, v * 1.0, 4, 0.12, 110);
        let (_, f2, _) = facets(u, v, 10, 0.05, 111);
        let spark = step(0.80, 0.9, noise(u, v, 30, 112) * noise(u, v, 7, 113).abs() * 2.2);
        let c = blend(tone(p[0], 0.7), ramp(&p, 0.1 + f * 0.5 + f2 * 0.22 + fbm(u, v, 10, 2, 114) * 0.1), 0.3 + 0.7 * e);
        Px::new(blend(c, hex(0x8FA6E0), spark * 0.6), f * 0.5 * e + e * 0.35 + f2 * 0.1).gloss(0.32)
    })
}

fn chalk() -> Art {
    let p = pal(0xCBBFA9, 0xE9E1D0, 0xFBF7EC);
    Art::fill(0.8, |u, v| {
        let w = fbm(u, v, 4, 3, 120) * 0.05;
        let bed = ((v + w) * 9.0).fract();
        let row = ((v + w) * 9.0).floor() as i32;
        let line = step(0.0, 0.14, bed) * step(1.0, 0.9, bed);
        let soft = fbm(u, v, 7, 4, 121);
        let flint = step(0.42, 0.5, noise(u * 1.0, v * 1.0, 9, 122) * step(0.2, 0.5, rnd(row.rem_euclid(9), 4, 3)));
        let t = 0.45 + soft * 0.35 + (rnd(row.rem_euclid(9), 1, 7) - 0.5) * 0.35;
        let c = blend(ramp(&p, t - 0.28), ramp(&p, t), line);
        Px::new(blend(c, hex(0x8D8880), flint * 0.55), 0.35 * line + soft * 0.25 + flint * 0.15)
    })
}

fn ochrestone() -> Art {
    let p = pal(0xA3603A, 0xCB8D55, 0xEDBF88);
    Art::fill(0.8, |u, v| {
        let w = fbm(u, v, 3, 3, 130) * 0.07;
        let y = (v + w) * 14.0;
        let row = (y.floor() as i32).rem_euclid(14);
        let f = y.fract();
        let grain = fbm(u, v, 24, 2, 131);
        let pit = step(0.45, 0.6, noise(u, v, 16, 132));
        let t = 0.42 + (rnd(row, 2, 5) - 0.5) * 0.7 + grain * 0.16 + f * 0.12;
        let lip = step(0.0, 0.2, f);
        Px::new(blend(ramp(&p, t), tone(p[0], 0.8), pit * 0.5 + (1.0 - lip) * 0.35), rnd(row, 6, 5) * 0.35 + lip * 0.18 + grain * 0.08 - pit * 0.2)
    })
}

fn basalt() -> Art {
    let p = pal(0x272A31, 0x434853, 0x6B7280);
    Art::fill(1.0, |u, v| {
        // Tall cooling columns split by cross joints.
        let x = (u + noise(u, v, 4, 140) * 0.012) * 8.0;
        let col = (x.floor() as i32).rem_euclid(8);
        let fx = x.fract();
        let y = v * 4.0 + rnd(col, 1, 9) * 4.0;
        let fy = y.fract();
        let joint = step(0.0, 0.05, fy) * step(1.0, 0.95, fy);
        let round = (fx * PI).sin().powf(0.55);
        let g = fbm(u, v, 20, 3, 141);
        let t = 0.18 + round * 0.42 + (rnd(col, (y.floor() as i32).rem_euclid(4), 4) - 0.5) * 0.28 + g * 0.14;
        Px::new(blend(tone(p[0], 0.7), ramp(&p, t), joint * 0.8 + 0.2), round * 0.7 * (0.75 + 0.25 * joint) + g * 0.06).gloss(0.22)
    })
}

fn marble() -> Art {
    let p = pal(0xB9BFCB, 0xE2E6EC, 0xFBFCFE);
    Art::fill(0.35, |u, v| {
        let w = fbm(u, v, 3, 4, 150);
        let vein = |k: f32, s: u32, n: i32| (1.0 - (fbm(u + w * 0.12, v - w * 0.1, n, 3, s) * k).abs()).max(0.0).powf(14.0);
        let a = vein(1.5, 151, 2);
        let b = vein(2.1, 152, 4) * 0.7;
        let c = ramp(&p, 0.62 + w * 0.5);
        let c = blend(c, hex(0xA98B9C), a * 0.75);
        Px::new(blend(c, hex(0xC8B07A), b * 0.4), 0.5 - a * 0.25 + w * 0.08).gloss(0.62)
    })
}

fn underbone() -> Art {
    let p = pal(0x5E574E, 0x8F8577, 0xC7BBA6);
    Art::fill(1.3, |u, v| {
        let c = cells(u, v, 3, 3, 0.6, 160);
        let ang = c.dy.atan2(c.dx);
        // Coiled shells of something enormous.
        let coil = ((c.f1 * 9.0 - ang / TAU * 1.0) * TAU).sin();
        let rib = (ang * 14.0 + c.f1 * 8.0).sin() * step(0.05, 0.3, c.f1);
        let e = step(0.0, 0.14, c.f2 - c.f1);
        let t = 0.40 + coil * 0.24 + rib * 0.08 + fbm(u, v, 14, 2, 161) * 0.15;
        Px::new(blend(tone(p[0], 0.55), ramp(&p, t), e), (coil * 0.25 + 0.4 + rib * 0.06) * e)
    })
}

fn cinderrock() -> Art {
    let p = pal(0x2A1C20, 0x47302F, 0x6A4A42);
    Art::fill(1.2, |u, v| {
        let (e, f, _) = facets(u, v, 5, 0.12, 170);
        let heat = (1.0 - e) * (0.55 + 0.45 * noise(u, v, 4, 171)).clamp(0.0, 1.0);
        let c = blend(ramp(&p, f * 0.8), hex(0xFF8A2A), heat);
        Px::new(c, e * 0.6 + f * 0.3).glow(heat * 0.9)
    })
}

fn loam() -> Art {
    let p = pal(0x4A2F27, 0x74503E, 0x9C7355);
    let mut a = Art::fill(0.9, |u, v| {
        let g = fbm(u, v, 8, 4, 180);
        let c = cells(u, v, 13, 13, 0.9, 181);
        let clod = step(0.62, 0.2, c.f1);
        let t = 0.36 + g * 0.4 + clod * 0.16 + (rnd(c.id as i32, 1, 2) - 0.5) * 0.16;
        Px::new(ramp(&p, t), clod * 0.35 + g * 0.3)
    });
    let mut d = Dice(0x5EED1);
    for _ in 0..26 {
        let (x, y, r) = (d.f(), d.f(), d.range(0.010, 0.026));
        let k = d.f();
        pebble(&mut a, x, y, r, blend(hex(0x8C7F78), hex(0xC2AE98), k), 0.55);
    }
    for _ in 0..9 {
        let (x, y, ang, len) = (d.f(), d.f(), d.f() * TAU, d.range(0.06, 0.16));
        a.stroke([x, y], [x + ang.cos() * len, y + ang.sin() * len], d.range(-0.3, 0.3), 0.006, 0.002, true, |_, _| Px::new(hex(0xB08C68), 0.6));
    }
    a
}

fn pebble(a: &mut Art, x: f32, y: f32, r: f32, c: Rgb, h: f32) {
    a.stamp(x, y, r * 1.1, true, |dx, dy| {
        let d = (dx * dx + dy * dy * 1.5).sqrt() / r;
        (d < 1.0).then(|| {
            let dome = (1.0 - d * d).sqrt();
            (step(1.0, 0.82, d), Px::new(tone(c, 0.72 + 0.4 * dome - dy / r * 0.12), h + dome * 0.35).gloss(0.25))
        })
    });
}

/// Turf seen from above: overlapping short strokes in three tones.
fn sward(p: [Rgb; 3], seed: u32) -> Art {
    let mut a = Art::fill(0.75, |u, v| Px::new(blend(p[0], p[1], 0.45 + fbm(u, v, 5, 3, seed) * 0.8), 0.1).gloss(0.06));
    let mut d = Dice(seed * 7919 + 1);
    for i in 0..620 {
        let (x, y) = (d.f(), d.f());
        // Neighbouring strokes lean the same way, so the turf looks combed.
        let ang = noise(x, y, 3, seed + 9) * 3.2 + d.range(-0.45, 0.45) - 0.9;
        let len = d.range(0.035, 0.075);
        let patch = fbm(x, y, 4, 2, seed + 4) * 0.55;
        let t = 0.18 + 0.62 * (i as f32 / 620.0) + d.range(-0.16, 0.16) + patch;
        let c = ramp(&p, t.clamp(0.0, 1.0));
        let h = 0.15 + i as f32 / 620.0 * 0.5;
        a.stroke([x, y], [x + ang.cos() * len, y + ang.sin() * len], d.range(-0.3, 0.3), 0.0085, 0.002, true, |k, s| {
            Px::new(tone(c, 0.86 + 0.24 * k - s.abs() * 0.08), h + 0.12 * k - s.abs() * 0.06).gloss(0.06)
        });
    }
    a
}

/// Loam with turf hanging over the top edge.
fn turf_side(p: [Rgb; 3], seed: u32) -> Art {
    let mut a = loam();
    a.each(|px, u, v| {
        let hang = 0.24 + 0.08 * noise(u, 0.3, 5, seed) + 0.04 * noise(u, 0.7, 13, seed + 1);
        let k = step(hang + 0.02, hang - 0.02, v);
        let shade = step(hang + 0.12, hang, v) * (1.0 - k);
        let turf = Px::new(blend(p[0], p[1], 0.5 + fbm(u, v, 9, 2, seed + 2)), 0.75);
        Px { c: blend(tone(px.c, 1.0 - shade * 0.35), turf.c, k), h: lerp(px.h * 0.7, turf.h, k), ..px }
    });
    let mut d = Dice(seed * 104_729 + 3);
    for i in 0..110 {
        let x = i as f32 / 110.0 + d.range(-0.01, 0.01);
        let y = d.range(-0.02, 0.14);
        let len = d.range(0.10, 0.24);
        let c = ramp(&p, d.range(0.25, 1.0));
        a.stroke([x, y], [x + d.range(-0.025, 0.025), y + len], d.range(-0.2, 0.2), 0.010, 0.002, true, |k, s| {
            Px::new(tone(c, 1.08 - 0.34 * k - s.abs() * 0.1), 0.95 - 0.1 * k - s.abs() * 0.1)
        });
    }
    // Wrapped strokes would show at the bottom edge; paint soil back over it.
    let clean = loam();
    for y in SIZE * 7 / 8..SIZE {
        for x in 0..SIZE {
            let i = y * SIZE + x;
            a.rgb[i] = clean.rgb[i];
            a.height[i] = clean.height[i] * 0.7;
        }
    }
    a
}

fn snow() -> Art {
    let p = pal(0xC6D6EA, 0xE9F1FA, 0xFFFFFF);
    Art::fill(0.45, |u, v| {
        let g = fbm(u, v, 4, 4, 190);
        let sp = step(0.62, 0.72, noise(u, v, 40, 191));
        Px::new(ramp(&p, 0.62 + g * 0.6), g * 0.6 + 0.4).gloss(0.25 + sp * 0.6)
    })
}

fn snow_side() -> Art {
    let mut a = loam();
    let s = snow();
    let base = a.clone();
    a.each(|px, u, v| {
        let i = (v * SIZE as f32) as usize * SIZE + (u * SIZE as f32) as usize;
        let hang = 0.26 + 0.07 * noise(u, 0.2, 4, 192) + 0.035 * noise(u, 0.6, 11, 193);
        let k = step(hang + 0.012, hang - 0.012, v);
        let lip = step(hang + 0.09, hang, v) * (1.0 - k);
        let round = step(hang, hang - 0.10, v);
        let _ = px;
        Px { c: blend(tone(base.rgb[i], 1.0 - lip * 0.45), tone(s.rgb[i], 0.88 + 0.12 * round), k), a: 1.0, h: lerp(base.height[i] * 0.5, 0.75 + round * 0.4, k), gloss: 0.2, glow: 0.0 }
    });
    a
}

fn sand(p: [Rgb; 3], seed: u32) -> Art {
    Art::fill(0.55, |u, v| {
        let w = fbm(u, v, 3, 3, seed) * 0.06;
        // Wind ripples with uneven spacing.
        let r = ((v + w + noise(u, v, 2, seed + 1) * 0.04) * TAU * 8.0).sin();
        let r = r * 0.5 + 0.5;
        let g = noise(u, v, 60, seed + 2);
        let t = 0.32 + r * 0.32 + g * 0.12 + fbm(u, v, 5, 2, seed + 3) * 0.3;
        Px::new(ramp(&p, t), r * 0.45 + g * 0.05).gloss(0.14)
    })
}

fn salt() -> Art {
    let p = pal(0xD3C7C4, 0xF1EBE6, 0xFFFFFF);
    Art::fill(0.9, |u, v| {
        let c = cells(u + fbm(u, v, 6, 2, 200) * 0.02, v, 4, 4, 0.8, 201);
        let ridge = step(0.13, 0.02, c.f2 - c.f1);
        let g = fbm(u, v, 18, 3, 202);
        let t = 0.42 + g * 0.35 + ridge * 0.5 + (rnd(c.id as i32, 1, 1) - 0.5) * 0.14;
        Px::new(ramp(&p, t), ridge * 0.6 + g * 0.15).gloss(0.3 + ridge * 0.25)
    })
}

fn scree() -> Art {
    let mut a = Art::fill(1.0, |u, v| Px::new(blend(hex(0x3F434F), hex(0x5A6070), 0.5 + fbm(u, v, 12, 3, 210)), 0.0));
    let mut d = Dice(0xBEEF01);
    for i in 0..150 {
        let (x, y) = (d.f(), d.f());
        let r = d.range(0.028, 0.062) * (1.0 - i as f32 / 300.0);
        let c = [hex(0x808A9E), hex(0x969CA8), hex(0x6C7488), hex(0xA9A298), hex(0x8D8378)][(d.f() * 5.0) as usize % 5];
        let (ca, sa, sq) = ((d.f() * TAU).cos(), (d.f() * TAU).sin(), d.range(0.6, 1.0));
        a.stamp(x, y, r * 1.25, true, |dx, dy| {
            let (px, py) = (dx * ca + dy * sa, (dy * ca - dx * sa) * (1.0 + sq * 0.6));
            // Super-ellipse: rounded, slightly squared stones.
            let q = ((px / r).abs().powf(2.6) + (py / r).abs().powf(2.6)).powf(1.0 / 2.6);
            (q < 1.0).then(|| {
                let dome = (1.0 - q * q).max(0.0).sqrt();
                (step(1.0, 0.88, q), Px::new(tone(c, 0.55 + 0.5 * dome - dy / r * 0.14), 0.3 + dome * 0.6).gloss(0.2))
            })
        });
    }
    a
}

fn clay() -> Art {
    let p = pal(0x85809A, 0xAEA9BD, 0xD2CDDA);
    Art::fill(0.5, |u, v| {
        let w = fbm(u, v, 3, 3, 220);
        let band = ((v * 5.0 + w * 1.6) * TAU).sin();
        Px::new(ramp(&p, 0.48 + band * 0.10 + w * 0.35 + noise(u, v, 34, 221) * 0.05), w * 0.4 + band * 0.08).gloss(0.38)
    })
}

fn mud() -> Art {
    let p = pal(0x322A25, 0x54473A, 0x7B6A52);
    Art::fill(0.9, |u, v| {
        let g = fbm(u, v, 5, 4, 230);
        let pool = step(-0.05, -0.28, g);
        let t = 0.45 + g * 0.7;
        Px::new(blend(ramp(&p, t), hex(0x3C4038), pool * 0.7), if pool > 0.5 { 0.2 } else { 0.35 + g * 0.5 }).gloss(0.35 + pool * 0.55)
    })
}

fn ice() -> Art {
    let p = pal(0x7FB6D6, 0xB4DDF0, 0xF2FCFF);
    Art::fill(0.4, |u, v| {
        let c = cells(u + fbm(u, v, 3, 3, 240) * 0.10, v + fbm(u, v, 3, 3, 241) * 0.10, 3, 3, 1.0, 242);
        let crack = step(0.045, 0.0, c.f2 - c.f1);
        let g = fbm(u, v, 5, 4, 243);
        Px::new(blend(ramp(&p, 0.45 + g * 0.6), hex(0xFFFFFF), crack * 0.8), g * 0.3 - crack * 0.3).gloss(0.9).alpha(0.78 + crack * 0.2)
    })
}

fn deep_ice() -> Art {
    let p = pal(0x4C93BE, 0x86C4E0, 0xD8F3FC);
    Art::fill(0.7, |u, v| {
        let (e, f, _) = facets(u, v, 4, 0.10, 250);
        let b = ((v + fbm(u, v, 3, 2, 251) * 0.1) * TAU * 3.0).sin() * 0.1;
        Px::new(blend(hex(0xE9FAFF), ramp(&p, 0.15 + f * 0.7 + b), 0.35 + e * 0.65), f * 0.5 + e * 0.2).gloss(0.75)
    })
}

/// Rounded nuggets pushed into a host rock.
fn seam(mut a: Art, p: [Rgb; 3], gloss: f32, glow: f32, seed: u32) -> Art {
    let mut d = Dice(seed * 6151 + 5);
    for _ in 0..13 {
        let (cx, cy) = (d.f(), d.f());
        for _ in 0..(3.0 + d.f() * 5.0) as i32 {
            let (x, y, r) = (cx + d.range(-0.06, 0.06), cy + d.range(-0.045, 0.045), d.range(0.018, 0.044));
            let sk = d.range(-0.5, 0.5);
            let t0 = d.f();
            a.stamp(x, y, r * 1.5, true, |dx, dy| {
                let q = (((dx + dy * sk) / r).powi(2) + (dy / r * 1.2).powi(2)).sqrt();
                (q < 1.12).then(|| {
                    if q > 0.86 {
                        // Dark socket where the nugget meets the stone.
                        return (step(1.12, 0.95, q) * 0.75, Px::new(tone(p[0], 0.42), 0.12));
                    }
                    let dome = (1.0 - q * q).max(0.0).sqrt();
                    let hi = step(0.35, 0.05, ((dx / r + 0.32).powi(2) + (dy / r + 0.36).powi(2)).sqrt());
                    (1.0, Px::new(blend(ramp(&p, 0.12 + dome * 0.55 + t0 * 0.18), p[2], hi * 0.8), 0.5 + dome * 0.6).gloss(gloss).glow(glow))
                })
            });
        }
    }
    a
}

/// Angular shards for crystal-bearing rock.
fn shard(a: &mut Art, x: f32, y: f32, ang: f32, len: f32, w: f32, p: [Rgb; 3], glow: f32) {
    let (ca, sa) = (ang.cos(), ang.sin());
    a.stamp(x, y, len * 1.1, true, |dx, dy| {
        let (l, s) = ((dx * ca + dy * sa) / len, (dy * ca - dx * sa) / w);
        // Six-sided prism with pointed ends.
        let half = (1.0 - ((l.abs() - 0.55) / 0.45).max(0.0)).clamp(0.0, 1.0);
        let d = half - s.abs();
        (d > -0.12 && l.abs() < 1.0).then(|| {
            if d < 0.0 {
                return (0.7, Px::new(tone(p[0], 0.4), 0.2));
            }
            let face = if s < -0.25 { 0.92 } else if s < 0.35 { 0.55 } else { 0.22 };
            let rim = step(0.10, 0.0, d);
            (1.0, Px::new(blend(ramp(&p, face + l * 0.12), p[2], rim * 0.5), 0.5 + half * 0.5 - s.abs() * 0.4).gloss(0.95).glow(glow * (0.55 + 0.45 * face)))
        })
    });
}

fn crystal_seam(mut a: Art, p: [Rgb; 3], glow: f32, seed: u32) -> Art {
    let mut d = Dice(seed * 6151 + 5);
    for _ in 0..8 {
        let (cx, cy, base) = (d.f(), d.f(), d.f() * TAU);
        for _ in 0..4 {
            let ang = base + d.range(-0.9, 0.9);
            let len = d.range(0.05, 0.10);
            shard(&mut a, cx + ang.cos() * len * 0.6, cy + ang.sin() * len * 0.6, ang, len, len * 0.30, p, glow);
        }
    }
    a
}

fn star_seam() -> Art {
    let mut a = darkfell();
    let mut d = Dice(0x57A8);
    for _ in 0..22 {
        let (x, y, r) = (d.f(), d.f(), d.range(0.020, 0.060));
        let rot = d.f() * PI;
        a.stamp(x, y, r, true, |dx, dy| {
            let (px, py) = (dx * rot.cos() + dy * rot.sin(), dy * rot.cos() - dx * rot.sin());
            let q = (px.abs() / r).sqrt() + (py.abs() / r).sqrt();
            (q < 1.0).then(|| (step(1.0, 0.8, q), Px::new(blend(hex(0x8E9CD8), hex(0xF4F7FF), 1.0 - q), 0.7).gloss(1.0).glow((1.0 - q) * 0.8)))
        });
    }
    a
}

fn glowmoss() -> Art {
    let p = pal(0x0F4A4C, 0x1F8F80, 0x7CF0C4);
    let mut a = sward(p, 260);
    let mut d = Dice(0x61055);
    for _ in 0..70 {
        let (x, y, r) = (d.f(), d.f(), d.range(0.008, 0.018));
        a.stamp(x, y, r * 2.2, true, |dx, dy| {
            let q = (dx * dx + dy * dy).sqrt() / r;
            (q < 2.2).then(|| (step(2.2, 0.4, q), Px::new(hex(0xB9FFE0), 0.9).glow(step(1.8, 0.0, q))))
        });
    }
    a.each(|px, _, _| Px { glow: px.glow.max(0.10), ..px });
    a
}

fn glowmoss_side() -> Art {
    let rock = darkfell();
    let moss = glowmoss();
    let mut a = rock.clone();
    a.each(|px, u, v| {
        let i = (v * SIZE as f32) as usize * SIZE + (u * SIZE as f32) as usize;
        let hang = 0.20 + 0.09 * noise(u, 0.4, 5, 262) + 0.05 * noise(u, 0.1, 13, 263);
        let k = step(hang + 0.02, hang - 0.02, v);
        Px { c: blend(px.c, moss.rgb[i], k), h: lerp(px.h * 0.6, 0.6 + moss.height[i] * 0.4, k), glow: moss.glow[i] * k, ..px }
    });
    a
}

fn lumen_stem() -> Art {
    let p = pal(0x9FB3AC, 0xD6E2D4, 0xF6FBEF);
    Art::fill(0.7, |u, v| {
        let f = ((u + noise(u, v, 3, 270) * 0.02) * TAU * 9.0).sin();
        let ring = step(0.04, 0.0, (v - 0.5 - noise(u, 0.0, 4, 271) * 0.03).abs());
        Px::new(blend(ramp(&p, 0.5 + f * 0.25 + noise(u, v, 8, 272) * 0.15), hex(0x7FE8DA), ring * 0.4), f * 0.25 + 0.4 + ring * 0.2).glow(ring * 0.35)
    })
}

fn lumen_cap() -> Art {
    let p = pal(0x0E5F78, 0x1FA3B4, 0x86F2EA);
    let mut a = Art::fill(0.6, |u, v| {
        let g = fbm(u, v, 4, 3, 280);
        Px::new(ramp(&p, 0.42 + g * 0.6), 0.4 + g * 0.3).gloss(0.5).glow(0.30 + g * 0.15)
    });
    let mut d = Dice(0xCA95);
    for _ in 0..16 {
        let (x, y, r) = (d.f(), d.f(), d.range(0.03, 0.075));
        a.stamp(x, y, r * 1.2, true, |dx, dy| {
            let q = (dx * dx + dy * dy).sqrt() / r;
            (q < 1.0).then(|| (step(1.0, 0.85, q), Px::new(blend(hex(0xE8FFF6), hex(0x9FF5E6), q), 0.85).gloss(0.4).glow(0.9 - q * 0.3)))
        });
    }
    a
}

fn lumen_gill() -> Art {
    Art::fill(0.8, |u, v| {
        let f = ((u + noise(u, v, 2, 281) * 0.02) * TAU * 14.0).sin() * 0.5 + 0.5;
        Px::new(blend(hex(0x4FA9A8), hex(0xE0FFF4), f), f * 0.5).glow(0.35 + f * 0.4)
    })
}

fn crystal(p: [Rgb; 3], seed: u32) -> Art {
    Art::fill(0.9, |u, v| {
        let (e, f, id) = facets(u, v, 4, 0.02, seed);
        let (_, f2, _) = facets(u, v, 9, 0.01, seed + 1);
        let t = 0.10 + f * 0.65 + f2 * 0.2 + (rnd(id as i32, 1, 2) - 0.5) * 0.3;
        Px::new(blend(p[2], ramp(&p, t), 0.25 + 0.75 * e), f * 0.7 + e * 0.1).gloss(0.95).glow(0.22 + 0.4 * f * e)
    })
}

fn water() -> Art {
    // Only the relief matters; the water shader supplies colour.
    Art::fill(0.6, |u, v| {
        let h = fbm(u, v, 4, 4, 290);
        Px::new(blend(hex(0x2B7F96), hex(0x6FC7CC), 0.5 + h * 0.6), h * 0.5 + 0.5).gloss(1.0).alpha(0.7)
    })
}

fn emberflow() -> Art {
    Art::fill(0.8, |u, v| {
        let w = fbm(u, v, 3, 3, 300) * 0.14;
        let c = cells(u + w, v - w, 4, 4, 0.9, 301);
        let crust = step(0.10, 0.42, c.f2 - c.f1) * step(-0.35, 0.15, noise(u, v, 3, 302) + 0.2);
        let hot = blend(hex(0xFF6A1E), hex(0xFFD86A), step(0.25, 0.0, c.f2 - c.f1));
        Px::new(blend(hot, hex(0x5A1F18), crust * 0.82), crust * 0.5).glow(1.0 - crust * 0.75)
    })
}

fn bark(p: [Rgb; 3], ridges: i32, seed: u32) -> Art {
    Art::fill(1.2, |u, v| {
        // Interlocking vertical plates.
        let w = fbm(u, v, 3, 3, seed) * 0.05;
        let c = cells(u + w, v + rnd((u * ridges as f32) as i32, 3, seed) * 0.0, ridges, 3, 0.85, seed + 1);
        let e = step(0.0, 0.22, c.f2 - c.f1);
        let grain = noise(u, v * 0.25, 30, seed + 2) * 0.5 + noise(u + w, v, 16, seed + 3) * 0.2;
        let t = 0.40 + grain * 0.35 + (rnd(c.id as i32, 1, 3) - 0.5) * 0.3 - c.dx * 0.25;
        Px::new(blend(tone(p[0], 0.6), ramp(&p, t), 0.15 + 0.85 * e), e * 0.6 + grain * 0.15)
    })
}

fn rings(b: [Rgb; 3], w: [Rgb; 3]) -> Art {
    Art::fill(0.6, |u, v| {
        let (x, y) = (u - 0.5, v - 0.5);
        let wob = noise(u, v, 4, 310) * 0.025;
        let d = (x.abs().powf(2.8) + y.abs().powf(2.8)).powf(1.0 / 2.8) + wob;
        let rim = step(0.415, 0.44, d);
        let r = (d * 58.0).sin();
        let ang = y.atan2(x);
        let split = step(0.03, 0.0, (ang - 0.7 + d * 0.6).abs()) * step(0.03, 0.2, d) + step(0.02, 0.0, (ang + 2.1).abs()) * step(0.1, 0.3, d);
        let wood = blend(ramp(&w, 0.55 + r * 0.22 - d * 0.35), w[0], split * 0.6);
        let bark = ramp(&b, 0.35 + noise(u, v, 18, 311) * 0.4);
        Px::new(blend(wood, bark, rim), 0.4 + r * 0.08 - split * 0.2 + rim * 0.3)
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Leaf {
    Coin,
    Almond,
    Star,
    Needle,
    Willow,
}

/// Outline of a leaf: `l` runs -1..1 along it, `s` across. Positive inside.
fn outline(kind: Leaf, l: f32, s: f32) -> f32 {
    match kind {
        Leaf::Coin => 1.0 - (l * l + s * s * 1.15).sqrt(),
        Leaf::Almond => (1.0 - l * l) * (1.0 - 0.25 * l) - s.abs() * 1.9,
        Leaf::Star => {
            let r = (l * l + s * s).sqrt();
            let a = s.atan2(l);
            0.58 + 0.42 * (a * 5.0).cos() - r
        }
        Leaf::Needle => (1.0 - l.abs()) * 0.9 + 0.1 - s.abs() * 7.0,
        Leaf::Willow => (1.0 - l * l) - s.abs() * 3.6,
    }
}

fn leaves(kind: Leaf, p: [Rgb; 3], count: usize, seed: u32) -> Art {
    let mut a = Art::blank();
    a.relief = 0.8;
    a.each(|px, _, _| Px { c: tone(p[0], 0.7), gloss: 0.2, ..px });
    let mut d = Dice(seed * 7351 + 17);
    let r0 = match kind {
        Leaf::Coin => 0.058,
        Leaf::Almond => 0.075,
        Leaf::Star => 0.088,
        Leaf::Needle => 0.085,
        Leaf::Willow => 0.095,
    };
    for i in 0..count {
        let k = i as f32 / count as f32;
        let (x, y) = (d.f(), d.f());
        let ang = match kind {
            Leaf::Needle => noise(x, y, 3, seed) * 2.6 + d.range(-0.7, 0.7) + 0.8,
            Leaf::Willow => PI * 0.5 + d.range(-0.5, 0.5),
            _ => d.f() * TAU,
        };
        let r = r0 * d.range(0.8, 1.2);
        let (ca, sa) = (ang.cos(), ang.sin());
        // Later leaves lie on top and catch more light.
        let base = 0.10 + 0.62 * k + d.range(-0.14, 0.14);
        a.stamp(x, y, r * 1.15, true, |dx, dy| {
            let (l, s) = ((dx * ca + dy * sa) / r, (dy * ca - dx * sa) / r);
            let o = outline(kind, l, s);
            (o > 0.0).then(|| {
                let vein = if kind == Leaf::Needle { 0.0 } else { step(0.07, 0.0, s.abs()) };
                let half = if s > 0.0 { 0.06 } else { -0.05 };
                let c = ramp(&p, (base + half + vein * 0.16 + l * 0.06).clamp(0.0, 1.0));
                let rim = step(0.0, 0.16, o);
                (1.0, Px::new(tone(c, 0.80 + 0.20 * rim), 0.2 + k * 0.6 + o * 0.15).gloss(0.28))
            })
        });
    }
    a
}

/// A tuft of tapering blades rooted along the bottom edge.
fn blades(p: [Rgb; 3], count: usize, tall: f32, seed: u32) -> Art {
    let mut a = Art::blank();
    a.relief = 0.5;
    a.each(|px, _, _| Px { c: p[1], ..px });
    let mut d = Dice(seed * 3571 + 29);
    for i in 0..count {
        let k = i as f32 / count as f32;
        let x = 0.12 + 0.76 * ((i * 7 % count) as f32 / count as f32) + d.range(-0.03, 0.03);
        let len = tall * d.range(0.45, 1.0) * (1.0 - (x - 0.5).abs() * 0.5);
        let lean = (x - 0.5) * 0.5 + d.range(-0.14, 0.14);
        let c0 = 0.12 + 0.55 * k;
        let w = d.range(0.014, 0.024);
        a.stroke([x, 1.02], [(x + lean * len).clamp(0.03, 0.97), 1.0 - len], lean * 0.4, w, 0.003, false, |t, s| {
            Px::new(tone(ramp(&p, (c0 + t * 0.5 + s * 0.08).clamp(0.0, 1.0)), 0.8 + 0.2 * t), 0.5 - s.abs() * 0.3)
        });
    }
    a
}

fn reed() -> Art {
    let mut a = blades(pal(0x4A5E2E, 0x7C8E46, 0xC0C276), 12, 0.95, 320);
    let mut d = Dice(991);
    for _ in 0..5 {
        let x = d.range(0.2, 0.8);
        let top = d.range(0.04, 0.25);
        a.stroke([x, 1.0], [x + d.range(-0.04, 0.04), top], 0.05, 0.010, 0.007, false, |_, _| Px::new(hex(0x8C9150), 0.5));
        a.stroke([x, top + 0.24], [x, top + 0.03], 0.0, 0.026, 0.022, false, |t, s| Px::new(tone(hex(0x7A4A30), 0.8 + 0.3 * t - s * 0.2), 0.8));
    }
    a
}

#[derive(Clone, Copy, PartialEq)]
enum Bloom {
    Bell,
    Cup,
    Spray,
    Thistle,
}

fn flower(kind: Bloom, p: [Rgb; 3], stem: u32, seed: u32) -> Art {
    let mut a = Art::blank();
    a.relief = 0.5;
    a.each(|px, _, _| Px { c: p[1], ..px });
    let g = hex(stem);
    let mut d = Dice(seed * 4391 + 7);
    let heads: &[(f32, f32, f32)] = match kind {
        Bloom::Bell => &[(0.34, 0.30, 0.11), (0.64, 0.20, 0.13), (0.50, 0.48, 0.10)],
        Bloom::Cup => &[(0.36, 0.26, 0.15), (0.68, 0.42, 0.13)],
        Bloom::Spray => &[(0.28, 0.34, 0.08), (0.44, 0.20, 0.09), (0.62, 0.28, 0.085), (0.76, 0.42, 0.075), (0.54, 0.46, 0.075), (0.36, 0.52, 0.07)],
        Bloom::Thistle => &[(0.40, 0.26, 0.13), (0.68, 0.38, 0.11)],
    };
    for &(x, y, _) in heads {
        a.stroke([0.5 + (x - 0.5) * 0.25, 1.02], [x, y], (x - 0.5) * 0.5, 0.014, 0.009, false, |t, s| Px::new(tone(g, 0.75 + 0.45 * t - s * 0.12), 0.4));
    }
    for _ in 0..6 {
        let (x, y) = (d.range(0.40, 0.60), d.range(0.62, 0.95));
        let dir = if d.f() < 0.5 { -1.0 } else { 1.0 };
        a.stroke([x, y], [x + dir * d.range(0.12, 0.26), y - d.range(0.02, 0.16)], dir * -0.3, 0.030, 0.004, false, |t, s| Px::new(tone(g, 0.9 + 0.35 * t - s.abs() * 0.2), 0.5));
    }
    for &(x, y, r) in heads {
        match kind {
            Bloom::Bell => {
                // Nodding bells: a flared skirt with scalloped hem.
                a.stamp(x, y, r * 1.4, false, |dx, dy| {
                    let t = (dy / r + 0.9) / 1.9;
                    let half = 0.30 + 0.62 * t.clamp(0.0, 1.0).powf(1.6);
                    let hem = 1.0 + 0.10 * (dx / r * 9.0).cos();
                    (t > 0.0 && t < hem && dx.abs() / r < half).then(|| {
                        let s = dx / r / half;
                        let glow = if p[1][2] > 0.8 { 0.35 + 0.5 * t } else { 0.0 };
                        (1.0, Px::new(tone(ramp(&p, 0.25 + 0.65 * t - s * 0.2), 0.95), 0.9 - s * s * 0.4).glow(glow))
                    })
                });
            }
            Bloom::Cup => {
                for k in 0..7 {
                    let ang = k as f32 / 7.0 * TAU + 0.3;
                    let (px, py) = (x + ang.cos() * r * 0.5, y + ang.sin() * r * 0.42);
                    a.stamp(px, py, r * 0.75, false, |dx, dy| {
                        let q = (dx * dx + dy * dy * 1.3).sqrt() / (r * 0.66);
                        (q < 1.0).then(|| (step(1.0, 0.9, q), Px::new(ramp(&p, 0.30 + 0.5 * q + (k % 2) as f32 * 0.12), 0.7 + 0.2 * (1.0 - q))))
                    });
                }
                a.stamp(x, y, r * 0.35, false, |dx, dy| {
                    let q = (dx * dx + dy * dy).sqrt() / (r * 0.30);
                    (q < 1.0).then(|| (1.0, Px::new(blend(hex(0xFFE27A), hex(0x3A1A16), step(0.35, 0.7, q)), 1.0)))
                });
            }
            Bloom::Spray => {
                for k in 0..5 {
                    let ang = k as f32 / 5.0 * TAU - 0.4;
                    let (px, py) = (x + ang.cos() * r * 0.58, y + ang.sin() * r * 0.58);
                    a.stamp(px, py, r * 0.62, false, |dx, dy| {
                        let q = (dx * dx + dy * dy).sqrt() / (r * 0.52);
                        (q < 1.0).then(|| (step(1.0, 0.88, q), Px::new(ramp(&p, 0.35 + 0.5 * q), 0.7)))
                    });
                }
                a.stamp(x, y, r * 0.3, false, |dx, dy| ((dx * dx + dy * dy).sqrt() < r * 0.24).then(|| (1.0, Px::new(hex(0xFFF0A8), 1.0))));
            }
            Bloom::Thistle => {
                for k in 0..34 {
                    let ang = -PI * 0.5 + (k as f32 / 33.0 - 0.5) * 3.7;
                    let l = r * d.range(0.8, 1.15);
                    a.stroke([x, y + r * 0.25], [x + ang.cos() * l, y + r * 0.25 + ang.sin() * l], 0.0, 0.008, 0.003, false, |t, _| Px::new(ramp(&p, 0.1 + 0.9 * t), 0.6 + 0.4 * t));
                }
                a.stamp(x, y + r * 0.38, r * 0.5, false, |dx, dy| {
                    let q = (dx * dx * 1.2 + dy * dy).sqrt() / (r * 0.42);
                    (q < 1.0).then(|| (1.0, Px::new(tone(g, 1.0 - dy / r * 0.6), 0.9)))
                });
            }
        }
    }
    a
}

fn glowcaps() -> Art {
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: hex(0x5FE8D8), ..px });
    for (x, y, r) in [(0.34f32, 0.44f32, 0.17f32), (0.66, 0.60, 0.14), (0.50, 0.76, 0.10), (0.20, 0.78, 0.08)] {
        a.stroke([x, 1.02], [x, y], 0.03, r * 0.20, r * 0.15, false, |t, s| Px::new(tone(hex(0xCFE9DC), 0.7 + 0.3 * t - s * 0.15), 0.5).glow(0.15 + t * 0.25));
        a.stamp(x, y, r * 1.15, false, |dx, dy| {
            let (q, up) = (((dx / r).powi(2) + (dy / r * 1.5).powi(2)).sqrt(), dy < r * 0.16);
            (q < 1.0 && up).then(|| {
                let spot = step(0.55, 0.75, noise(dx * 2.0 + 0.5, dy * 2.0 + 0.5, 9, 330));
                (1.0, Px::new(blend(blend(hex(0x1C8E9A), hex(0x7FF5E4), 0.9 - q * 0.7), hex(0xF4FFF8), spot), 0.9 - q * q * 0.4).glow(0.55 + 0.4 * (1.0 - q)))
            })
        });
    }
    a
}

fn fern() -> Art {
    let p = pal(0x123C3E, 0x2C7A66, 0x7CC79A);
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: p[1], ..px });
    for k in 0..7 {
        let f = k as f32 / 6.0 - 0.5;
        let (ex, ey) = (0.5 + f * 0.92, 0.30 + f.abs() * 0.75);
        for i in 1..12 {
            let t = i as f32 / 12.0;
            let (x, y) = (lerp(0.5, ex, t), lerp(1.0, ey, t) - (t * (1.0 - t)) * 0.45);
            let l = 0.11 * (1.0 - t * 0.75);
            for side in [-1.0, 1.0] {
                a.stroke([x, y], [x + side * l * 0.7 + f * 0.06, y - l * 0.55 + side * f * 0.05], 0.1, 0.012, 0.003, false, |s, _| Px::new(ramp(&p, 0.25 + t * 0.35 + s * 0.4), 0.5));
            }
        }
    }
    a
}

fn shrub() -> Art {
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: hex(0x7A5A3E), ..px });
    let mut d = Dice(7741);
    fn twig(a: &mut Art, d: &mut Dice, x: f32, y: f32, ang: f32, len: f32, w: f32, n: i32) {
        let (ex, ey) = (x + ang.cos() * len, y + ang.sin() * len);
        a.stroke([x, y], [ex, ey], d.range(-0.15, 0.15), w, w * 0.6, false, |t, s| Px::new(tone(hex(0x94704C), 0.7 + 0.4 * t - s * 0.2), 0.5));
        if n > 0 {
            for _ in 0..2 + (d.f() * 1.6) as i32 {
                let na = ang + d.range(-0.85, 0.85);
                let l = len * d.range(0.55, 0.85);
                twig(a, d, ex, ey, na, l, w * 0.62, n - 1);
            }
        }
    }
    for s in [-0.5, 0.0, 0.5] {
        twig(&mut a, &mut d, 0.5 + s * 0.1, 1.0, -PI * 0.5 + s, 0.26, 0.017, 3);
    }
    a
}

fn ribbon() -> Art {
    let p = pal(0x1C5A4E, 0x3C9A72, 0x9ADB9A);
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: p[1], ..px });
    // Runs edge to edge so stacked blocks join up.
    for (x, w, s) in [(0.30f32, 0.055f32, 1.0f32), (0.55, 0.065, -1.0), (0.76, 0.045, 1.0)] {
        a.each(|px, u, v| {
            let cx = x + (v * TAU).sin() * 0.05 * s;
            let q = (u - cx) / w;
            if q.abs() > 1.0 {
                return px;
            }
            let frill = 0.82 + 0.18 * (v * TAU * 6.0 + q).sin();
            if q.abs() > frill {
                return px;
            }
            Px::new(ramp(&p, 0.35 + 0.35 * (1.0 - q.abs()) + 0.2 * (v * TAU).cos()), 0.6 - q * q * 0.3)
        });
    }
    a
}

fn coral() -> Art {
    let p = pal(0xA32B5E, 0xF0608C, 0xFFC4CE);
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: p[1], ..px });
    let mut d = Dice(8123);
    fn limb(a: &mut Art, d: &mut Dice, p: &[Rgb; 3], x: f32, y: f32, ang: f32, len: f32, w: f32, n: i32) {
        let (ex, ey) = (x + ang.cos() * len, y + ang.sin() * len);
        a.stroke([x, y], [ex, ey], d.range(-0.1, 0.1), w, w * 0.8, false, |t, s| Px::new(ramp(p, 0.25 + 0.15 * (3 - n) as f32 + 0.2 * t - s * 0.15), 0.6).glow(0.08 + 0.10 * (3 - n) as f32));
        if n > 0 {
            for k in [-0.42, 0.42] {
                let j = d.range(-0.15, 0.15);
                limb(a, d, p, ex, ey, ang + k + j, len * 0.80, w * 0.74, n - 1);
            }
        }
    }
    for s in [-0.55, 0.0, 0.55] {
        limb(&mut a, &mut d, &p, 0.5, 1.0, -PI * 0.5 + s, 0.25, 0.036, 3);
    }
    a
}

fn pad() -> Art {
    let p = pal(0x2E5A3A, 0x55894A, 0xA9C46A);
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: p[1], ..px });
    a.stamp(0.5, 0.5, 0.48, false, |dx, dy| {
        let r = (dx * dx + dy * dy).sqrt();
        let ang = dy.atan2(dx);
        let notch = (ang - 0.9).abs() < 0.16 && r > 0.05;
        (r < 0.45 && !notch).then(|| {
            let vein = step(0.10, 0.0, ((ang * 5.0).sin()).abs()) * step(0.03, 0.12, r);
            let rim = step(0.40, 0.44, r);
            (1.0, Px::new(blend(ramp(&p, 0.40 + vein * 0.35 + r * 0.4), hex(0xC26A6A), rim * 0.7), 0.4 + rim * 0.4 - vein * 0.1).gloss(0.6))
        })
    });
    a
}

fn vine() -> Art {
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: hex(0x3FA88E), ..px });
    let mut d = Dice(5557);
    for (x, len) in [(0.22f32, 0.85f32), (0.42, 0.6), (0.60, 0.95), (0.80, 0.7)] {
        a.stroke([x, -0.02], [x + 0.03, len], 0.06, 0.012, 0.006, false, |t, _| Px::new(blend(hex(0x1E5F56), hex(0x49B697), t), 0.4).glow(0.05));
        let mut y = 0.08;
        while y < len {
            let r = d.range(0.018, 0.034);
            let ox = d.range(-0.04, 0.04);
            a.stamp(x + ox, y, r * 1.2, false, |dx, dy| {
                let q = (dx * dx + dy * dy).sqrt() / r;
                (q < 1.0).then(|| (step(1.0, 0.8, q), Px::new(blend(hex(0xE4FFF0), hex(0x54E0C0), q), 0.8).glow(0.95 - q * 0.4)))
            });
            y += d.range(0.09, 0.16);
        }
    }
    a
}

fn bramble() -> Art {
    let mut a = leaves(Leaf::Almond, pal(0x2A4A2E, 0x4C7A3E, 0x9CB85C), 90, 340);
    a.each(|px, u, v| {
        let r = (((u - 0.5) / 0.47).powi(2) + ((v - 0.58) / 0.43).powi(2)).sqrt() + noise(u, v, 6, 341) * 0.12;
        if r > 1.0 { px.alpha(0.0) } else { px }
    });
    let mut d = Dice(3391);
    for _ in 0..15 {
        let (x, y) = (d.range(0.18, 0.82), d.range(0.28, 0.88));
        for (ox, oy) in [(0.0, 0.0), (0.020, 0.006), (0.009, 0.021), (-0.012, 0.014)] {
            a.stamp(x + ox, y + oy, 0.022, false, |dx, dy| {
                let q = (dx * dx + dy * dy).sqrt() / 0.018;
                (q < 1.0).then(|| (1.0, Px::new(blend(hex(0xFF8FA8), hex(0x9C1B4C), (q + dy * 20.0).clamp(0.0, 1.0)), 0.9).gloss(0.8)))
            });
        }
    }
    a
}

fn sprig() -> Art {
    let mut a = Art::blank();
    a.each(|px, _, _| Px { c: hex(0x7FD8F5), ..px });
    let p = pal(0x3B63C8, 0x63C6EE, 0xE2FBFF);
    for (x, ang, len) in [(0.36f32, -2.0f32, 0.26f32), (0.64, -1.15, 0.24), (0.5, -1.55, 0.40), (0.24, -2.4, 0.16), (0.78, -0.75, 0.15)] {
        let (cx, cy) = (x + ang.cos() * len * 0.5, 0.98 + ang.sin() * len);
        let (ca, sa) = (ang.cos(), ang.sin());
        let w = len * 0.24;
        a.stamp(cx, cy, len * 1.1, false, |dx, dy| {
            let (l, s) = ((dx * ca + dy * sa) / len, (dy * ca - dx * sa) / w);
            let half = (1.0 - ((l - 0.45) / 0.55).max(0.0)).clamp(0.0, 1.0);
            (l.abs() < 1.0 && s.abs() < half).then(|| {
                let face = if s < -0.2 { 0.9 } else if s < 0.4 { 0.5 } else { 0.2 };
                (1.0, Px::new(ramp(&p, face + l * 0.15), 0.6).gloss(0.95).glow(0.4 + 0.4 * face))
            })
        });
    }
    a
}

fn barley(stage: u16) -> Art {
    let s = stage as f32 / 3.0;
    let mut a = Art::blank();
    let green = pal(0x5F7A34, 0x8FA648, 0xC6CC6C);
    let gold = pal(0xB07A24, 0xE4B04A, 0xFFE59A);
    let p = [0, 1, 2].map(|i| blend(green[i], gold[i], s * s));
    a.each(|px, _, _| Px { c: p[1], ..px });
    let mut d = Dice(6007);
    for i in 0..9 {
        let x = 0.10 + i as f32 * 0.10 + d.range(-0.02, 0.02);
        let len = (0.16 + 0.66 * s) * d.range(0.85, 1.1);
        let top = 1.0 - len;
        let lean = d.range(-0.05, 0.05);
        a.stroke([x, 1.02], [x + lean, top], 0.05, 0.011, 0.007, false, |t, _| Px::new(ramp(&p, 0.2 + 0.5 * t), 0.5));
        a.stroke([x, 0.98], [x + d.range(-0.10, 0.10), 1.0 - len * 0.6], 0.3, 0.014, 0.003, false, |t, _| Px::new(ramp(&p, 0.1 + 0.6 * t), 0.4));
        if stage >= 2 {
            for k in 0..6 {
                let y = top + k as f32 * 0.030;
                for side in [-1.0, 1.0] {
                    a.stroke([x + lean, y + 0.02], [x + lean + side * 0.034, y - 0.012], 0.0, 0.013, 0.007, false, |t, _| Px::new(ramp(&p, 0.45 + 0.5 * t), 0.9));
                }
            }
            a.stroke([x + lean, top], [x + lean * 1.4, top - 0.10], 0.0, 0.004, 0.002, false, |_, _| Px::new(p[2], 0.9));
        }
    }
    a
}

fn emberroot(stage: u16) -> Art {
    let s = stage as f32 / 3.0;
    let mut a = blades(pal(0x4A2A3A, 0x8A3F4A, 0xE07A5A), 8 + stage as usize * 4, 0.24 + 0.42 * s, 350);
    if stage >= 2 {
        for (x, r) in [(0.30f32, 0.11f32), (0.68, 0.12), (0.50, 0.09)] {
            let r = r * (0.6 + 0.4 * s);
            a.stamp(x, 0.97, r * 1.2, false, |dx, dy| {
                let q = (dx * dx + dy * dy * 0.8).sqrt() / r;
                (q < 1.0).then(|| {
                    let line = step(0.25, 0.0, ((dx / r * 9.0).sin()).abs());
                    (1.0, Px::new(blend(blend(hex(0xFFB05A), hex(0xC43A22), q), hex(0xFFE09A), line * 0.35), 0.9 - q * 0.4).glow(0.25 * s * (1.0 - q)))
                })
            });
        }
    }
    a
}

fn bluebean(stage: u16) -> Art {
    let s = stage as f32 / 3.0;
    let mut a = Art::blank();
    let p = pal(0x2C5A44, 0x4C8E62, 0x9AD08A);
    a.each(|px, _, _| Px { c: p[1], ..px });
    let mut d = Dice(4243);
    for x in [0.26f32, 0.52, 0.76] {
        let len = 0.22 + 0.68 * s;
        a.stroke([x, 1.02], [x + d.range(-0.06, 0.06), 1.0 - len], 0.18, 0.012, 0.006, false, |t, _| Px::new(ramp(&p, 0.2 + 0.4 * t), 0.4));
        let n = 2 + stage as i32 * 2;
        for k in 0..n {
            let t = (k as f32 + 0.6) / n as f32;
            let y = 1.0 - len * t;
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            a.stamp(x + side * 0.07, y, 0.075, false, |dx, dy| {
                let q = (dx * dx * 0.8 + dy * dy * 1.8).sqrt() / 0.058;
                (q < 1.0).then(|| (1.0, Px::new(ramp(&p, 0.40 + 0.35 * (1.0 - q) - dy * 3.0), 0.6)))
            });
            if stage == 3 && k % 2 == 1 {
                a.stroke([x + 0.05, y + 0.03], [x + 0.08, y + 0.17], 0.25, 0.017, 0.010, false, |t, s| Px::new(tone(blend(hex(0x3E6FE0), hex(0xA9CBFF), t), 1.0 - s * 0.2), 0.9).gloss(0.6));
            }
        }
    }
    a
}
