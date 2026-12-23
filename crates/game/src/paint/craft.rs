//! Worked stone, timber, metal, glass, furniture and machines.

use super::brush::*;
use fellspar_core::tex::Tex;
use std::f32::consts::{PI, TAU};

pub fn paint(t: Tex) -> Option<Art> {
    use Tex::*;
    let fell = pal(0x59617A, 0x7D879F, 0xA6B0C3);
    let copper = pal(0x8F4A2C, 0xD07F4C, 0xFFC698);
    let iron = pal(0x6B7078, 0xA3A9B1, 0xDDE2E6);
    Some(match t {
        Rubble => rubble(),
        FellBrick => bricks(fell, 4, 2, 0.030, 0x4A5066, 401),
        FellTile => tiles(fell, 2, 402),
        FellCarved => carved(fell),
        DarkBrick => bricks(pal(0x262A3D, 0x3F465F, 0x646D8E), 4, 2, 0.030, 0x1B1E2C, 403),
        ChalkBrick => bricks(pal(0xC4B8A2, 0xE6DECC, 0xFBF7EC), 4, 2, 0.026, 0xA69C88, 404),
        OchreBrick => bricks(pal(0xA3603A, 0xCF925A, 0xEDBF88), 4, 2, 0.030, 0x7E4A30, 405),
        BasaltBrick => bricks(pal(0x272A31, 0x454A55, 0x6B7280), 5, 2, 0.026, 0x17191E, 406),
        CinderBrick => cinder_brick(),
        MossyBrick => mossy(),
        BasaltPillar => pillar(),
        BasaltPillarEnd => pillar_end(),
        MarbleTile => marble_tile(),
        MarblePolished => frame(super::paint(Marble), 0.045, hex(0xC8B07A), 0.8),
        LanternPlank => planks(pal(0xC49A55, 0xE6C585, 0xF8E6BA), 411),
        DuskPlank => planks(pal(0x5C4270, 0x8A6A9A, 0xBBA0C6), 412),
        CinderPlank => planks(pal(0x934A2C, 0xC27A4A, 0xE6AC78), 413),
        RimePlank => planks(pal(0x8D9892, 0xBCC5BA, 0xE4E9DE), 414),
        FenPlank => planks(pal(0x737038, 0xA39D5E, 0xD0CA90), 415),
        Glass => glass(hex(0xDDF2F4), 0.10),
        GlassAmber => glass(hex(0xF2A93C), 0.50),
        GlassTeal => glass(hex(0x2FB3A8), 0.50),
        GlassRose => glass(hex(0xE2689B), 0.50),
        Thatch => thatch(),
        CopperPlate => plate(copper, 0.62, 421),
        CopperPatina => plate(pal(0x2F7A6C, 0x5DB39B, 0xA9E0C4), 0.35, 422),
        IronPlate => plate(iron, 0.7, 423),
        SunmetalPlate => plate(pal(0xB27A1E, 0xF0BE48, 0xFFF0B0), 0.8, 424),
        StarsteelPlate => starsteel(),
        FeltWhite => felt(0xEDE8DE, 431),
        FeltGrey => felt(0x8F939C, 432),
        FeltInk => felt(0x2B2E3D, 433),
        FeltRed => felt(0xB5383A, 434),
        FeltOchre => felt(0xD9983C, 435),
        FeltMoss => felt(0x6C8A42, 436),
        FeltTeal => felt(0x2E8C88, 437),
        FeltIndigo => felt(0x474A9E, 438),
        BenchTop => bench_top(),
        BenchSide => frame(planks(pal(0xB08A4C, 0xD4B070, 0xEBD6A4), 441), 0.07, hex(0x8A6638), 0.15),
        KilnSide => bricks(pal(0x7A4438, 0xB06A52, 0xD79A7C), 5, 3, 0.022, 0x4E3230, 442),
        KilnTop => kiln_top(),
        KilnFront => kiln_front(false),
        KilnFrontLit => kiln_front(true),
        AnvilTop => plate(pal(0x33373F, 0x5A606B, 0x99A1AD), 0.75, 443),
        AnvilSide => Art::fill(0.4, |u, v| {
            let g = fbm(u, v, 14, 3, 444);
            Px::new(blend(hex(0x33373F), hex(0x6B717D), 0.45 + g * 0.5 - v * 0.15), g * 0.4).gloss(0.6)
        }),
        CofferSide => coffer(false),
        CofferFront => coffer(true),
        CofferTop => coffer_top(),
        BedrollTop => bedroll_top(),
        BedrollSide => felt(0x9C4650, 445),
        LoomSide => loom(),
        WickBody => wick(),
        LanternWarm => lantern(0xFFB54A, 0xFFF3C8),
        LanternCyan => lantern(0x3FD0F0, 0xE4FCFF),
        LanternRose => lantern(0xF0589C, 0xFFE6F2),
        LanternGreen => lantern(0x74DE58, 0xF0FFDC),
        LanternCap => plate(pal(0x3A3630, 0x6B6356, 0xA89C86), 0.5, 446),
        DoorLantern => door(),
        DoorIron => door_iron(),
        HatchWood => hatch(),
        Ladder => ladder(),
        WaystoneBase => frame(tiles(pal(0x3C425A, 0x5E6785, 0x8D97B5), 1, 447), 0.07, hex(0xC8B07A), 0.7),
        WaystoneRune => runes(0x5FE3F7),
        WaystoneCrown => Art::fill(0.6, |u, v| {
            let f = ((u - v) * TAU * 1.5).sin() * 0.5 + 0.5;
            Px::new(blend(hex(0x46C3DF), hex(0xF2FFFF), f), f * 0.5).gloss(0.95).glow(0.75)
        }),
        FilamentOff => filament(false),
        FilamentOn => filament(true),
        CellTop => Art::fill(0.7, |u, v| {
            let c = cells(u, v, 5, 5, 0.9, 451);
            let k = step(0.0, 0.2, c.f2 - c.f1);
            Px::new(blend(hex(0xE8FDFF), hex(0x4AA8E8), k * 0.8), k * 0.5).gloss(0.95).glow(0.75 - k * 0.25)
        }),
        SwitchBase => tiles(fell, 1, 452),
        SwitchArm => planks(pal(0x934A2C, 0xC27A4A, 0xE6AC78), 453),
        Treadle => frame(super::paint(Fellstone), 0.16, hex(0x4A5066), 0.2),
        LampOff => lamp(false),
        LampOn => lamp(true),
        LogicTop => logic_top(false),
        LogicTopOn => logic_top(true),
        LogicSide => tiles(fell, 1, 454),
        PusherSide => pusher_side(),
        PusherFace => frame(planks(pal(0xB08A4C, 0xD4B070, 0xEBD6A4), 455), 0.10, hex(0x7C838E), 0.7),
        PusherBack => pusher_back(),
        ChimeSide => chime(),
        EchoTop => echo_top(false),
        EchoTopOn => echo_top(true),
        Crack0 | Crack1 | Crack2 | Crack3 | Crack4 | Crack5 | Crack6 | Crack7 => crack(t as u16 - Crack0 as u16),
        _ => return None,
    })
}

fn rock_grain(u: f32, v: f32, seed: u32) -> f32 {
    fbm(u, v, 10, 4, seed) * 0.8 + noise(u, v, 40, seed + 7) * 0.12
}

/// Running-bond masonry with rounded, individually toned blocks.
fn bricks(p: [Rgb; 3], rows: i32, per: i32, gap: f32, mortar: u32, seed: u32) -> Art {
    let m = hex(mortar);
    Art::fill(1.1, |u, v| {
        let y = v * rows as f32;
        let row = y.floor() as i32;
        let x = u * per as f32 + if row & 1 == 0 { 0.0 } else { 0.5 };
        let col = (x.floor() as i32).rem_euclid(per);
        let (fx, fy) = (x.fract() / per as f32, y.fract() / rows as f32);
        let (w, h) = (1.0 / per as f32, 1.0 / rows as f32);
        // Distance to the block's edge, wobbled so joints are not ruled lines.
        let wob = noise(u, v, 12, seed) * 0.008;
        let d = fx.min(w - fx).min(fy).min(h - fy) - gap * 0.5 + wob;
        let corner = {
            let r = 0.035;
            let (cx, cy) = ((r - fx.min(w - fx)).max(0.0), (r - fy.min(h - fy)).max(0.0));
            r - (cx * cx + cy * cy).sqrt() - gap * 0.35 + wob
        };
        let d = d.min(corner);
        let face = step(0.0, 0.022, d);
        let g = rock_grain(u, v, seed + 3);
        let t = 0.48 + (rnd(col, row, seed) - 0.5) * 0.42 + g * 0.26 - (fy / h - 0.5) * 0.10;
        Px::new(blend(tone(m, 0.9 + g * 0.2), ramp(&p, t), face), face * 0.75 + g * 0.12).gloss(0.16)
    })
}

fn mossy() -> Art {
    let mut a = bricks(pal(0x4C5568, 0x747E92, 0x9FA9BA), 4, 2, 0.034, 0x3E4A3C, 460);
    let moss = super::paint(Tex::TealSward);
    a.each(|px, u, v| {
        let i = (v * SIZE as f32) as usize * SIZE + (u * SIZE as f32) as usize;
        // Moss settles into joints and low corners first.
        let k = step(0.10, 0.34, fbm(u, v, 4, 3, 461) + (0.55 - px.h) * 0.45);
        Px { c: blend(px.c, moss.rgb[i], k), h: px.h + k * (0.12 + moss.height[i] * 0.2), ..px }
    });
    a
}

fn cinder_brick() -> Art {
    let mut a = bricks(pal(0x3A2428, 0x5E3B38, 0x8A5C50), 4, 2, 0.034, 0xFF7A2A, 462);
    a.each(|px, u, v| {
        let hot = step(0.35, 0.1, px.h) * (0.6 + 0.4 * noise(u, v, 5, 463));
        Px { glow: hot * 0.8, ..px }
    });
    a
}

/// Square slabs with a chamfer.
fn tiles(p: [Rgb; 3], n: i32, seed: u32) -> Art {
    Art::fill(1.0, |u, v| {
        let (x, y) = (u * n as f32, v * n as f32);
        let (fx, fy) = (x.fract(), y.fract());
        let id = rnd(x as i32, y as i32, seed);
        let d = fx.min(1.0 - fx).min(fy).min(1.0 - fy) / n as f32;
        let bevel = step(0.008, 0.045, d);
        let g = rock_grain(u, v, seed + 1);
        let t = 0.50 + (id - 0.5) * 0.25 + g * 0.22 + (1.0 - bevel) * 0.05;
        Px::new(blend(tone(p[0], 0.6), ramp(&p, t), step(0.0, 0.014, d)), bevel * 0.7 + g * 0.08).gloss(0.28)
    })
}

/// A spiral sun relief cut into a slab.
fn carved(p: [Rgb; 3]) -> Art {
    let base = tiles(p, 1, 464);
    let mut a = base.clone();
    a.each(|px, u, v| {
        let (x, y) = (u - 0.5, v - 0.5);
        let r = (x * x + y * y).sqrt();
        let ang = y.atan2(x);
        let spiral = step(0.35, 0.75, ((r * 26.0 - ang).sin() + 1.0) * 0.5) * step(0.27, 0.25, r);
        let rays = step(0.2, 0.6, (ang * 12.0).cos()) * step(0.29, 0.31, r) * step(0.41, 0.39, r);
        let cut = spiral.max(rays);
        Px { c: tone(px.c, 1.08 - 0.34 * cut), h: px.h - cut * 0.4, ..px }
    });
    a
}

fn rubble() -> Art {
    let p = pal(0x4C5468, 0x788299, 0xA2ACBE);
    Art::fill(1.3, |u, v| {
        let w = 0.02;
        let c = cells(u + noise(u, v, 6, 465) * w, v + noise(u, v, 6, 466) * w, 4, 4, 0.75, 467);
        let e = step(0.02, 0.22, c.f2 - c.f1);
        let dome = (1.0 - (c.f1 * 1.15).powi(2)).max(0.0);
        let g = rock_grain(u, v, 468);
        let warm = rnd(c.id as i32, 4, 9);
        let t = 0.26 + dome * 0.34 + (rnd(c.id as i32, 1, 8) - 0.5) * 0.36 + g * 0.18;
        let col = blend(ramp(&p, t), hex(0xA49A8C), if warm > 0.72 { 0.45 } else { 0.0 });
        Px::new(blend(hex(0x2F3444), col, e), e * (0.35 + dome * 0.55) + g * 0.06).gloss(0.15)
    })
}

fn pillar() -> Art {
    let p = pal(0x272A31, 0x4A505C, 0x767E8C);
    Art::fill(1.0, |u, v| {
        let f = ((u * 6.0).fract() * PI).sin().powf(0.6);
        let g = rock_grain(u, v, 469);
        let band = step(0.055, 0.045, v.min(1.0 - v));
        let c = ramp(&p, 0.12 + f * 0.55 + g * 0.14);
        Px::new(blend(c, ramp(&p, 0.72 + g * 0.2), band), lerp(f * 0.6, 0.85, band)).gloss(0.3)
    })
}

fn pillar_end() -> Art {
    let p = pal(0x272A31, 0x4A505C, 0x767E8C);
    Art::fill(0.9, |u, v| {
        let (x, y) = (u - 0.5, v - 0.5);
        let r = (x * x + y * y).sqrt() * (1.0 + 0.03 * (y.atan2(x) * 12.0).cos());
        let ring = step(0.44, 0.42, r);
        let inner = step(0.30, 0.32, r) * ring;
        let g = rock_grain(u, v, 470);
        Px::new(ramp(&p, 0.30 + ring * 0.2 + inner * 0.18 + g * 0.2), ring * 0.5 + inner * 0.25).gloss(0.35)
    })
}

fn marble_tile() -> Art {
    let m = super::paint(Tex::Marble);
    let mut a = m.clone();
    a.relief = 0.8;
    a.each(|px, u, v| {
        let (x, y) = ((u * 2.0).fract(), (v * 2.0).fract());
        let dark = ((u * 2.0) as i32 + (v * 2.0) as i32) & 1 == 1;
        let d = x.min(1.0 - x).min(y).min(1.0 - y);
        let line = step(0.035, 0.012, d);
        let c = if dark { blend(tone(px.c, 0.62), hex(0x6B6480), 0.45) } else { px.c };
        Px { c: blend(c, hex(0xC8B07A), line), h: 0.6 - line * 0.25, gloss: 0.7, ..px }
    });
    a
}

/// Wrap a border strip around another painting.
fn frame(mut a: Art, w: f32, c: Rgb, gloss: f32) -> Art {
    a.each(|px, u, v| {
        let d = u.min(1.0 - u).min(v).min(1.0 - v);
        let k = step(w + 0.008, w - 0.008, d);
        let round = (d / w * PI).sin().max(0.0);
        let g = noise(u, v, 24, 471) * 0.08;
        Px { c: blend(px.c, tone(c, 0.72 + 0.36 * round + g), k), h: lerp(px.h * 0.6, 0.55 + round * 0.4, k), gloss: lerp(px.gloss, gloss, k), ..px }
    });
    a
}

fn planks(p: [Rgb; 3], seed: u32) -> Art {
    Art::fill(0.8, |u, v| {
        let y = v * 4.0;
        let row = y.floor() as i32;
        let fy = y.fract();
        let shift = rnd(row, 1, seed);
        let x = (u + shift).fract();
        let seam = step(0.012, 0.004, x.min(1.0 - x));
        let gap = step(0.0, 0.06, fy) * step(1.0, 0.94, fy) * (1.0 - seam);
        // Grain flows around the odd knot.
        let (kx, ky) = (rnd(row, 2, seed), 0.3 + 0.4 * rnd(row, 3, seed));
        let (dx, dy) = ((u - kx + 0.5).rem_euclid(1.0) - 0.5, (fy - ky) * 0.25);
        let kd = (dx * dx * 0.35 + dy * dy).sqrt();
        let has = rnd(row, 4, seed) > 0.35;
        let knot = if has { step(0.030, 0.0, kd) } else { 0.0 };
        let flow = fy * 9.0 + noise(u, v, 3, seed + 5) * 1.6 + if has { 0.10 / (kd + 0.035) } else { 0.0 };
        let grain = (flow * TAU * 0.5).sin();
        let fine = noise(u * 1.0, v, 50, seed + 6) * 0.10;
        let nail = {
            let (nx, ny) = (x - 0.045, (fy - 0.5) * 0.25);
            step(0.013, 0.008, (nx * nx + ny * ny).sqrt())
        };
        let t = 0.48 + (rnd(row, 5, seed) - 0.5) * 0.36 + grain * 0.10 + fine - knot * 0.45;
        let c = blend(tone(p[0], 0.5), ramp(&p, t), gap);
        Px::new(blend(c, hex(0x3A3C44), nail * 0.8), gap * 0.6 + grain * 0.05 - knot * 0.15 + nail * 0.1).gloss(0.2 + nail * 0.4)
    })
}

fn glass(c: Rgb, body: f32) -> Art {
    Art::fill(0.5, |u, v| {
        let d = u.min(1.0 - u).min(v).min(1.0 - v);
        let rim = step(0.050, 0.030, d);
        let streak = step(0.035, 0.0, ((u + v) - 0.62).abs()) + step(0.016, 0.0, ((u + v) - 0.74).abs());
        let streak = streak * step(0.10, 0.18, d);
        Px::new(blend(c, hex(0xFFFFFF), streak * 0.5 + rim * 0.25), rim * 0.5).gloss(1.0).alpha((body + rim * 0.55 + streak * 0.22).min(0.95))
    })
}

fn thatch() -> Art {
    let p = pal(0x8A6A32, 0xC9A458, 0xF0DA98);
    let mut a = Art::fill(1.0, |u, v| Px::new(blend(p[0], p[1], 0.4 + noise(u, v, 8, 472) * 0.3), 0.1));
    let mut d = Dice(4729);
    for i in 0..420 {
        let (x, y) = (d.f(), d.f());
        let layer = (y * 4.0).fract();
        let c = ramp(&p, 0.2 + 0.6 * d.f() - layer * 0.15);
        a.stroke([x, y], [x + d.range(-0.04, 0.04), y + d.range(0.10, 0.20)], 0.0, 0.007, 0.004, true, |t, s| Px::new(tone(c, 1.05 - 0.25 * t - s.abs() * 0.1), 0.2 + i as f32 / 420.0 * 0.6 - t * 0.1));
    }
    a
}

fn plate(p: [Rgb; 3], gloss: f32, seed: u32) -> Art {
    Art::fill(0.9, |u, v| {
        let d = u.min(1.0 - u).min(v).min(1.0 - v);
        let rim = step(0.075, 0.055, d);
        let brush = noise(u * 0.3, v, 70, seed) * 0.10 + fbm(u, v, 5, 3, seed + 1) * 0.28;
        let mut rivet = 0.0f32;
        let mut hi = 0.0f32;
        for (x, y) in [(0.13, 0.13), (0.87, 0.13), (0.13, 0.87), (0.87, 0.87)] {
            let (dx, dy) = (u - x, v - y);
            let q = (dx * dx + dy * dy).sqrt() / 0.036;
            rivet = rivet.max((1.0 - q * q).max(0.0).sqrt());
            hi = hi.max(step(0.6, 0.0, ((dx + 0.011).powi(2) + (dy + 0.013).powi(2)).sqrt() / 0.036));
        }
        let t = 0.44 + brush + rim * 0.16 + rivet * 0.18 + hi * rivet * 0.4;
        let groove = step(0.012, 0.0, (d - 0.068).abs());
        Px::new(tone(ramp(&p, t), 1.0 - groove * 0.35), 0.45 + rim * 0.25 + rivet * 0.5 - groove * 0.3).gloss(gloss)
    })
}

fn starsteel() -> Art {
    let mut a = plate(pal(0x39406B, 0x6D78B4, 0xC9D3FF), 0.9, 473);
    a.each(|px, u, v| {
        let s = step(0.70, 0.86, noise(u, v, 22, 474) * noise(u, v, 5, 475).abs() * 2.4);
        Px { c: blend(px.c, hex(0xFFFFFF), s), glow: s * 0.7 + 0.03, ..px }
    });
    a
}

fn felt(c: u32, seed: u32) -> Art {
    let c = hex(c);
    Art::fill(0.45, |u, v| {
        // A soft knit: offset little arches.
        let y = v * 14.0;
        let row = y.floor() as i32;
        let x = u * 14.0 + if row & 1 == 0 { 0.0 } else { 0.5 };
        let (fx, fy) = (x.fract() - 0.5, y.fract() - 0.5);
        let loopy = 1.0 - ((fx * fx * 2.6 + fy * fy * 2.0) as f32).sqrt();
        let g = fbm(u, v, 6, 3, seed) * 0.12 + noise(u, v, 46, seed + 1) * 0.06;
        Px::new(tone(c, 0.80 + loopy * 0.26 + g), loopy * 0.5).gloss(0.04)
    })
}

fn bench_top() -> Art {
    let mut a = frame(planks(pal(0xB08A4C, 0xD8B676, 0xF0DCAC), 476), 0.055, hex(0x8A6638), 0.2);
    // A saw kerf, a square and a scatter of tool marks.
    for i in 0..9 {
        let y = 0.30 + i as f32 * 0.05;
        a.stroke([0.62, y], [0.62 + if i % 2 == 0 { 0.13 } else { 0.08 }, y], 0.0, 0.0045, 0.0045, false, |_, _| Px::new(hex(0x5E4426), 0.3));
    }
    a.stroke([0.60, 0.26], [0.60, 0.74], 0.0, 0.006, 0.006, false, |_, _| Px::new(hex(0x5E4426), 0.3));
    a.stroke([0.20, 0.72], [0.46, 0.72], 0.0, 0.020, 0.020, false, |_, s| Px::new(tone(hex(0x9AA3AE), 1.0 - s * 0.2), 0.9).gloss(0.7));
    a.stroke([0.21, 0.72], [0.21, 0.34], 0.0, 0.020, 0.020, false, |_, s| Px::new(tone(hex(0x9AA3AE), 1.0 - s * 0.2), 0.9).gloss(0.7));
    a
}

fn kiln_top() -> Art {
    let mut a = bricks(pal(0x7A4438, 0xB06A52, 0xD79A7C), 5, 3, 0.022, 0x4E3230, 477);
    a.each(|px, u, v| {
        let (x, y) = (u - 0.5, v - 0.5);
        let r = (x * x + y * y).sqrt();
        let hole = step(0.22, 0.20, r);
        let ring = step(0.30, 0.28, r) * (1.0 - hole);
        Px { c: blend(blend(px.c, hex(0x5A6070), ring), hex(0x15110F), hole), h: lerp(px.h + ring * 0.4, 0.0, hole), ..px }
    });
    a
}

fn kiln_front(lit: bool) -> Art {
    let mut a = bricks(pal(0x7A4438, 0xB06A52, 0xD79A7C), 5, 3, 0.022, 0x4E3230, 442);
    a.each(|px, u, v| {
        // An arched mouth with a stone surround.
        let (x, y) = ((u - 0.5) / 0.28, (0.86 - v) / 0.46);
        let arch = if y < 0.55 { x.abs().max(-y * 8.0) } else { (x * x + ((y - 0.55) / 0.62).powi(2)).sqrt() };
        let arch = if y < 0.0 { 2.0 } else { arch };
        let mouth = step(1.0, 0.94, arch);
        let lip = step(1.28, 1.22, arch) * (1.0 - mouth);
        let flame = if lit { (step(0.95, 0.15, y + 0.25 * noise(u, v, 8, 478)) * mouth).clamp(0.0, 1.0) } else { 0.0 };
        let c = blend(px.c, tone(hex(0x7D879F), 0.9 + 0.2 * noise(u, v, 14, 479)), lip);
        let c = blend(c, hex(0x120D0C), mouth);
        let c = blend(c, blend(hex(0xFF7A1E), hex(0xFFE38A), 1.0 - y), flame);
        Px { c, h: lerp(px.h + lip * 0.4, 0.0, mouth), glow: flame, ..px }
    });
    if !lit {
        for i in 0..4 {
            let x = 0.30 + i as f32 * 0.10;
            a.stroke([x, 0.83], [x + 0.10, 0.76], 0.0, 0.020, 0.016, false, |_, s| Px::new(tone(hex(0x5A4334), 1.0 - s * 0.3), 0.3));
        }
    }
    a
}

fn coffer(front: bool) -> Art {
    let mut a = planks(pal(0x7E5A34, 0xB4884E, 0xDDB77C), 480);
    a.each(|px, u, v| {
        let band = step(0.055, 0.045, (u - 0.20).abs()) + step(0.055, 0.045, (u - 0.80).abs());
        let k = band.clamp(0.0, 1.0);
        let r = noise(u, v, 26, 481) * 0.1;
        Px { c: blend(px.c, tone(hex(0xC98A4E), 0.85 + r), k), h: px.h + k * 0.3, gloss: lerp(px.gloss, 0.6, k), ..px }
    });
    if front {
        a.stamp(0.5, 0.46, 0.13, false, |dx, dy| {
            let d = (dx.abs() - 0.055).max(dy.abs() - 0.075);
            (d < 0.02).then(|| {
                let hole = ((dx * dx + dy * dy).sqrt() < 0.018) || (dx.abs() < 0.008 && dy > 0.0 && dy < 0.05);
                (step(0.02, 0.012, d), Px::new(if hole { hex(0x1A1410) } else { tone(hex(0xF0BE48), 0.95 - dy * 2.0) }, if hole { 0.4 } else { 1.1 }).gloss(0.8))
            })
        });
    }
    a
}

fn coffer_top() -> Art {
    let mut a = planks(pal(0x7E5A34, 0xB4884E, 0xDDB77C), 482);
    a.each(|px, u, v| {
        let d = u.min(1.0 - u).min(v).min(1.0 - v);
        let k = step(0.085, 0.07, d).max(step(0.055, 0.045, (u - 0.5).abs()));
        Px { c: blend(px.c, tone(hex(0xC98A4E), 0.9 + noise(u, v, 26, 483) * 0.12), k), h: px.h + k * 0.3, gloss: lerp(px.gloss, 0.6, k), ..px }
    });
    a
}

fn bedroll_top() -> Art {
    let mut a = felt(0x9C4650, 484);
    a.each(|px, _, v| {
        let stripe = step(0.02, 0.012, ((v * 4.0).fract() - 0.5).abs() * 0.25);
        let edge = step(0.86, 0.88, v);
        Px { c: blend(blend(px.c, hex(0xF0D9A8), stripe), hex(0xD9983C), edge), ..px }
    });
    a
}

fn loom() -> Art {
    let mut a = Art::fill(0.6, |u, _| {
        let warp = ((u * 22.0) * PI).sin().abs();
        Px::new(tone(hex(0xE8DEC8), 0.65 + 0.35 * warp), warp * 0.4)
    });
    a.each(|px, u, v| {
        if v < 0.55 {
            return px;
        }
        let row = ((v - 0.55) * 26.0) as i32;
        let c = [hex(0x2E8C88), hex(0xD9983C), hex(0xB5383A), hex(0x474A9E)][(row / 2) as usize % 4];
        let zig = ((u * 11.0).fract() - 0.5).abs() * 2.0 > ((v * 13.0).fract());
        Px { c: tone(if zig { c } else { hex(0xEDE8DE) }, 0.85 + 0.2 * ((u * 22.0) * PI).sin().abs()), h: 0.6, ..px }
    });
    frame(a, 0.10, hex(0xA87C44), 0.2)
}

/// Painted in the middle of the tile, where the small model samples it.
fn wick() -> Art {
    let mut a = planks(pal(0x5A3A24, 0x8A6040, 0xB88C60), 485);
    a.each(|px, u, v| {
        if v > 0.52 {
            return px;
        }
        let hot = step(0.52, 0.40, v);
        let f = 1.0 - ((u - 0.5) / 0.14).abs().min(1.0);
        Px { c: blend(px.c, blend(hex(0xFF7E22), hex(0xFFF2B8), f), hot), glow: hot, h: 0.5, ..px }
    });
    a
}

fn lantern(c: u32, core: u32) -> Art {
    let (c, core) = (hex(c), hex(core));
    Art::fill(0.8, |u, v| {
        let bar = step(0.055, 0.045, ((u * 2.0).fract() - 0.5).abs() * 0.5 + 0.0).max(step(0.40, 0.42, (v - 0.70).abs()));
        let bar = if (0.25..0.75).contains(&u) { bar * 0.0 + step(0.026, 0.018, (u - 0.5).abs()).max(step(0.268, 0.258, u)).max(step(0.732, 0.742, u)) } else { bar };
        let band = step(0.028, 0.018, (v - 0.40).abs()).max(step(0.965, 0.975, v));
        let k = bar.max(band).clamp(0.0, 1.0);
        let (dx, dy) = ((u - 0.5) / 0.30, (v - 0.70) / 0.36);
        let heart = (1.0 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
        Px::new(blend(blend(c, core, heart), hex(0x3A332B), k), k * 0.7).gloss(0.6).glow((0.65 + 0.35 * heart) * (1.0 - k))
    })
}

fn door() -> Art {
    let base = planks(pal(0xA87C44, 0xD0A666, 0xEED3A0), 486);
    let mut a = base.clone();
    // Upright boards: sample the plank painting sideways.
    a.each(|px, u, v| {
        let i = (u * SIZE as f32) as usize * SIZE + (v * SIZE as f32) as usize;
        let d = u.min(1.0 - u);
        let rail = step(0.10, 0.085, d).max(step(0.07, 0.06, (v - 0.5).abs()));
        let c = blend(base.rgb[i], tone(hex(0x8A6234), 0.9 + noise(u, v, 20, 487) * 0.15), rail);
        Px { c, a: 1.0, h: base.height[i] * 0.6 + rail * 0.35, ..px }
    });
    a.stamp(0.84, 0.52, 0.04, false, |dx, dy| {
        let q = (dx * dx + dy * dy).sqrt() / 0.032;
        (q < 1.0).then(|| (step(1.0, 0.85, q), Px::new(tone(hex(0xF0BE48), 1.1 - q * 0.5), 1.2).gloss(0.8)))
    });
    a
}

fn door_iron() -> Art {
    let mut a = plate(pal(0x565C66, 0x8B929C, 0xC8CED4), 0.65, 488);
    a.each(|px, u, v| {
        let slit = step(0.10, 0.09, (v - 0.28).abs()) * step(0.24, 0.23, (u - 0.5).abs()) * step(0.25, 0.4, ((u * 14.0).fract() - 0.5).abs() * 2.0);
        px.alpha(1.0 - slit)
    });
    a
}

fn hatch() -> Art {
    let mut a = frame(planks(pal(0xA87C44, 0xD0A666, 0xEED3A0), 489), 0.09, hex(0x8A6234), 0.2);
    a.stroke([0.38, 0.80], [0.62, 0.80], 0.35, 0.018, 0.018, false, |_, s| Px::new(tone(hex(0x6B7078), 1.1 - s * 0.3), 1.0).gloss(0.7));
    a
}

fn ladder() -> Art {
    let mut a = Art::blank();
    let p = pal(0x7E5A34, 0xB98E52, 0xE2C088);
    a.each(|px, _, _| Px { c: p[1], ..px });
    for x in [0.17f32, 0.83] {
        a.stroke([x, -0.02], [x, 1.02], 0.0, 0.052, 0.052, false, |t, s| Px::new(ramp(&p, 0.5 - s * 0.35 + (t * 40.0).sin() * 0.05), 0.5 - s * s * 0.3));
    }
    for i in 0..4 {
        let y = 0.125 + i as f32 * 0.25;
        a.stroke([0.08, y], [0.92, y], 0.0, 0.036, 0.036, false, |t, s| Px::new(ramp(&p, 0.62 - s * 0.4 + (t * 30.0).sin() * 0.05), 0.9 - s * s * 0.4));
    }
    a
}

fn runes(c: u32) -> Art {
    let mut a = Art::fill(0.9, |u, v| {
        let g = rock_grain(u, v, 490);
        Px::new(blend(hex(0x3C425A), hex(0x747E9E), 0.45 + g * 0.5), 0.6 + g * 0.15).gloss(0.3)
    });
    let c = hex(c);
    let mut d = Dice(0xA11CE);
    // Invented angular script: each glyph is a stem with random limbs.
    for row in 0..3 {
        for col in 0..2 {
            let (x, y) = (0.36 + col as f32 * 0.27, 0.10 + row as f32 * 0.31);
            let mut cut = |ax: f32, ay: f32, bx: f32, by: f32| {
                a.stroke([x + ax * 0.10, y + ay * 0.22], [x + bx * 0.10, y + by * 0.22], 0.0, 0.0105, 0.0105, false, |_, _| Px::new(blend(c, hex(0xFFFFFF), 0.35), 0.2).glow(0.95));
            };
            cut(0.0, 0.0, 0.0, 1.0);
            for _ in 0..3 {
                let (s, t) = (d.range(0.0, 0.9), if d.f() < 0.5 { -1.0 } else { 1.0 });
                cut(0.0, s, t, (s + d.range(-0.3, 0.3)).clamp(0.0, 1.0));
            }
        }
    }
    a
}

fn filament(on: bool) -> Art {
    let p = if on { pal(0xFF9A3C, 0xFFD27A, 0xFFF8DC) } else { pal(0x8F4A2C, 0xC87A4A, 0xF0B486) };
    Art::fill(0.8, |u, v| {
        let twist = (((u + v) * 16.0) * PI).sin().abs();
        Px::new(ramp(&p, 0.2 + twist * 0.7), twist * 0.6).gloss(0.7).glow(if on { 0.85 } else { 0.0 })
    })
}

fn lamp(on: bool) -> Art {
    let a = Art::fill(0.7, |u, v| {
        let c = cells(u, v, 3, 3, 0.35, 491);
        let e = step(0.03, 0.14, c.f2 - c.f1);
        let hot = (1.0 - c.f1).clamp(0.0, 1.0);
        let col = if on { blend(hex(0xFFC45A), hex(0xFFF9E4), hot) } else { blend(hex(0x54423A), hex(0x9A806A), hot) };
        Px::new(blend(tone(col, 0.55), col, e), e * 0.5 + hot * 0.2).gloss(0.8).glow(if on { 0.6 + 0.4 * hot } else { 0.0 })
    });
    frame(a, 0.065, hex(0xB87446), 0.7)
}

/// Arrow plate shared by the logic pieces; the front edge is the output.
fn logic_top(on: bool) -> Art {
    let mut a = tiles(pal(0x59617A, 0x8791A6, 0xB4BDCE), 1, 492);
    let c = if on { hex(0xFFD27A) } else { hex(0x9C5A38) };
    let g = if on { 0.9 } else { 0.0 };
    for (p, q) in [([0.10, 0.5], [0.34, 0.5]), ([0.90, 0.5], [0.66, 0.5]), ([0.5, 0.12], [0.5, 0.88]), ([0.5, 0.90], [0.36, 0.74]), ([0.5, 0.90], [0.64, 0.74])] {
        a.stroke(p, q, 0.0, 0.030, 0.030, false, |_, _| Px::new(c, 0.9).gloss(0.7).glow(g));
    }
    a
}

fn echo_top(on: bool) -> Art {
    let mut a = tiles(pal(0x59617A, 0x8791A6, 0xB4BDCE), 1, 493);
    let c = if on { hex(0x9FF3FF) } else { hex(0x4A7C98) };
    a.each(|px, u, v| {
        let (x, y) = (u - 0.5, v - 0.30);
        let r = (x * x + y * y).sqrt();
        let wave = step(0.022, 0.012, ((r * 7.0).fract() - 0.5).abs() / 7.0) * step(0.02, 0.05, y) * step(0.62, 0.55, r);
        Px { c: blend(px.c, c, wave), h: px.h + wave * 0.2, glow: if on { wave } else { 0.0 }, ..px }
    });
    a
}

fn pusher_side() -> Art {
    let mut a = tiles(pal(0x59617A, 0x7D879F, 0xA6B0C3), 1, 494);
    a.each(|px, u, v| {
        let slot = step(0.09, 0.075, (u - 0.5).abs()) * step(0.34, 0.325, (v - 0.5).abs());
        let rod = step(0.05, 0.04, (u - 0.5).abs()) * slot;
        let c = blend(px.c, hex(0x20232E), slot);
        Px { c: blend(c, tone(hex(0xA3A9B1), 1.1 - ((u - 0.5) * 20.0).abs() * 0.5), rod), h: lerp(px.h, 0.1 + rod * 0.3, slot), gloss: lerp(px.gloss, 0.7, rod), ..px }
    });
    a
}

fn pusher_back() -> Art {
    let mut a = tiles(pal(0x59617A, 0x7D879F, 0xA6B0C3), 1, 495);
    a.stamp(0.5, 0.5, 0.24, false, |dx, dy| {
        let q = (dx * dx + dy * dy).sqrt() / 0.20;
        (q < 1.0).then(|| (step(1.0, 0.94, q), Px::new(if q > 0.7 { hex(0xC98A4E) } else { hex(0x2A2D3A) }, if q > 0.7 { 1.0 } else { 0.2 }).gloss(0.6)))
    });
    a
}

fn chime() -> Art {
    let mut a = frame(planks(pal(0x5C4270, 0x8A6A9A, 0xBBA0C6), 496), 0.075, hex(0xC98A4E), 0.6);
    // Five hanging tubes of falling length.
    for i in 0..5 {
        let x = 0.24 + i as f32 * 0.13;
        let len = 0.56 - i as f32 * 0.075;
        a.stroke([x, 0.20], [x, 0.20 + len], 0.0, 0.034, 0.034, false, |t, s| Px::new(blend(hex(0xE9C98A), hex(0x8E6A34), (s * 0.5 + 0.5).clamp(0.0, 1.0) * 0.8 + t * 0.1), 1.0 - s * s * 0.5).gloss(0.85));
    }
    a
}

/// Spreading fractures drawn over a block while it is being mined.
fn crack(stage: u16) -> Art {
    let mut a = Art::blank();
    a.relief = 0.0;
    a.each(|px, _, _| Px { c: hex(0x0A0A10), ..px });
    let mut d = Dice(0xC2AC4);
    let k = (stage + 1) as f32 / 8.0;
    for i in 0..9 {
        let mut ang = i as f32 / 9.0 * TAU + d.range(-0.3, 0.3);
        let (mut x, mut y) = (0.5, 0.5);
        let total = d.range(0.35, 0.62);
        let mut gone = 0.0;
        while gone < total {
            let l = d.range(0.05, 0.11);
            ang += d.range(-0.6, 0.6);
            let (nx, ny) = (x + ang.cos() * l, y + ang.sin() * l);
            let fork = d.f();
            let (fa, fl) = (ang + d.range(-1.2, 1.2), d.range(0.05, 0.13));
            if gone < total * k {
                let w = 0.013 * (1.0 - gone / total * 0.7) * (0.6 + 0.5 * k);
                a.stroke([x, y], [nx, ny], 0.0, w, w * 0.8, false, |_, _| Px::new(hex(0x0A0A10), 0.0).alpha(0.80));
                if fork < k * 0.6 {
                    a.stroke([nx, ny], [nx + fa.cos() * fl, ny + fa.sin() * fl], 0.0, w * 0.6, w * 0.3, false, |_, _| Px::new(hex(0x0A0A10), 0.0).alpha(0.65));
                }
            }
            (x, y) = (nx, ny);
            gone += l;
        }
    }
    a
}
