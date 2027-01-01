//! Inventory portraits use the fully detailed world model. Rasterize at
//! twice the top mip's resolution, then resolve each group of four samples
//! into one premultiplied pixel. No pixel grid is reconstructed from UI runs.

use super::*;
use crate::{
    models::vehicles,
    paint::{
        brush::{Art, SIZE},
        items::{Skin, paint_skin},
        skin_layer,
    },
    render::{
        actors::{Actor, CARD, PANEL, Stage, WHOLE},
        ui::portraits::{HEIGHT, WIDTH, halve},
    },
};
use glam::{Vec3, Vec4, vec3};
use std::sync::OnceLock;

const W: usize = WIDTH * 2;
const H: usize = HEIGHT * 2;

struct Finish {
    art: Option<&'static Art>,
    base: Vec3,
    origin: Vec2,
    span: Vec2,
    /// Extent of a framed panel in tiles.
    frame: Option<Vec2>,
    swap: bool,
    shine: f32,
}

impl Finish {
    /// Use the same axis order, face masks and cropped UVs as actors.wgsl.
    fn face(a: &Actor, axis: usize, side: f32, u: f32, v: f32, normal: Vec3, eye: Vec3) -> Self {
        static SKINS: [OnceLock<Art>; Skin::ALL.len()] = [const { OnceLock::new() }; Skin::ALL.len()];
        let face = axis * 2 + usize::from(side < 0.0);
        let id = (a.layers[face / 3] >> (10 * (face % 3))) & 1023;
        let art = id.checked_sub(skin_layer(Skin::Plain)).and_then(|i| {
            let skin = *Skin::ALL.get(i as usize)?;
            (skin != Skin::Plain).then(|| SKINS[i as usize].get_or_init(|| paint_skin(skin)))
        });
        let (swap, span) = match axis {
            0 => (true, vec2(v, -u)),
            1 => (true, vec2(v, u)),
            _ => (false, vec2(u, -v)),
        };
        let window = vec2(a.uv.z, a.uv.w);
        let mut origin = vec2(a.uv.x, a.uv.y);
        // Face corners run from zero to the full extent of the panel.
        let frame = (a.flags & PANEL != 0).then(|| span.abs() * window);
        let span = if let Some(frame) = frame {
            origin = frame * 0.5;
            span.signum() * frame
        } else if a.flags & WHOLE != 0 {
            origin += window * 0.5;
            span.signum() * window
        } else {
            span * window
        };
        // Broad key on the bonnet and a cooler fill from the side. Keep
        // enamel vivid and leave enough separation between tyres and glass.
        let key = vec3(0.19, 0.78, -0.60).normalize();
        let fill = vec3(0.75, 0.51, 0.41).normalize();
        let gain = 0.46 + 0.72 * normal.dot(key).max(0.0) + 0.22 * normal.dot(fill).max(0.0);
        let light = ((a.flags >> 8) & 255) as f32 / 255.0;
        let [r, g, b, _] = a.tint.to_le_bytes();
        let tint = vec3(r as f32, g as f32, b as f32) / 255.0;
        let base = tint.powf(2.2) * (gain + light);
        let shine = 0.11 * normal.dot((key + eye).normalize()).max(0.0).powi(24);
        Self {
            art,
            base,
            origin,
            span,
            frame,
            swap,
            shine,
        }
    }

    fn sample(&self, uv: Vec2) -> Option<Vec4> {
        let c = if let Some(art) = self.art {
            let uv = if self.swap { vec2(uv.y, uv.x) } else { uv };
            let mut at = self.origin + (uv - 0.5) * self.span;
            if let Some(frame) = self.frame {
                at = framed(at, frame);
            }
            let p = (at.rem_euclid(Vec2::ONE) * SIZE as f32).as_uvec2();
            let index = p.y as usize % SIZE * SIZE + p.x as usize % SIZE;
            if art.alpha[index] < 0.42 {
                return None;
            }
            let albedo = Vec3::from_array(art.rgb[index]);
            // Squaring here approximates decoding the small sRGB tile.
            let sheen = self.shine * art.gloss[index] * art.gloss[index];
            self.base * (albedo * albedo) * (1.0 + art.glow[index]) + Vec3::splat(sheen)
        } else {
            self.base
        };
        Some(c.min(Vec3::ONE).extend(1.0))
    }
}

/// Same nine-slice as `framed` in actors.wgsl.
fn framed(uv: Vec2, span: Vec2) -> Vec2 {
    let n = span * 32.0;
    let p = (uv * 32.0).clamp(Vec2::ZERO, n);
    let rim = if n.min_element() < 15.0 { 3.0 } else { 8.0 };
    let axis = |p: f32, n: f32| {
        let edge = if n < 3.5 { 0.0 } else { (n * 0.5).min(rim) };
        let seam = if n < 7.0 { 1.0 } else { 0.0 };
        if p < edge {
            p + seam
        } else if n - p < edge {
            32.0 - seam - (n - p)
        } else {
            8.0 + (p - rim).rem_euclid(16.0)
        }
    };
    vec2(axis(p.x, n.x), axis(p.y, n.y)) / 32.0
}

pub(super) fn paint(ui: &mut Ui, gpu: &Gpu, kind: VehicleKind, r: Rect) {
    ui.portrait(gpu, kind as usize, r, || render(kind));
}

fn render(kind: VehicleKind) -> Vec<Vec4> {
    let mut stage = Stage::default();
    vehicles::draw(
        &mut stage,
        kind,
        &vehicles::Pose {
            rotor: 0.26,
            ..Default::default()
        },
    );
    let front = match kind {
        Roadster => vec3(0.79, 0.41, -0.64),
        Rover => vec3(0.80, 0.38, -0.61),
        Falcon => vec3(0.82, 0.72, -0.57),
        Kestrel => vec3(0.82, 0.43, -0.57),
    }
    .normalize();
    let right = front.cross(Vec3::Y).normalize();
    let down = front.cross(right);
    let project = |p: Vec3| vec3(p.dot(right), p.dot(down), p.dot(front));
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = -lo;
    let mut faces = Vec::new();
    for a in &stage.list {
        let centre = Vec3::from_array(a.rows.map(|r| r.w));
        let axis = |k: usize| Vec3::from_array(a.rows.map(|r| r[k]));
        for k in 0..3 {
            if k != 2 && a.flags & CARD != 0 {
                continue;
            }
            let side = axis(k).dot(front).signum();
            let normal = axis(k).normalize_or_zero() * side;
            let u = project(axis((k + 1) % 3));
            let v = project(axis((k + 2) % 3));
            if u.truncate().perp_dot(v.truncate()).abs() < 1e-8 {
                continue;
            }
            let o = project(centre + axis(k) * side * 0.5) - (u + v) * 0.5;
            let min = o.truncate() + u.truncate().min(Vec2::ZERO) + v.truncate().min(Vec2::ZERO);
            let max = o.truncate() + u.truncate().max(Vec2::ZERO) + v.truncate().max(Vec2::ZERO);
            lo = lo.min(min);
            hi = hi.max(max);
            let finish = Finish::face(a, k, side, u.length(), v.length(), normal, front);
            faces.push((o, u, v, min, max, finish));
        }
    }

    let size = vec2(W as f32, H as f32);
    let scale = ((size - 16.0) / (hi - lo)).min_element();
    let origin = (size - (hi + lo) * scale) * 0.5;
    let mut depth = vec![f32::NEG_INFINITY; W * H];
    let mut pixels = vec![Vec4::ZERO; W * H];
    // Near faces first to avoid shading the backs of nested panels.
    faces.sort_unstable_by(|a, b| {
        let z = |o: Vec3, u: Vec3, v: Vec3| o.z + (u.z + v.z) * 0.5;
        z(b.0, b.1, b.2).total_cmp(&z(a.0, a.1, a.2))
    });
    for (o, u, v, min, max, finish) in faces {
        let a = (origin + min * scale).floor().max(Vec2::ZERO).as_uvec2();
        let b = (origin + max * scale).ceil().min(size).as_uvec2();
        let det = u.truncate().perp_dot(v.truncate());
        for y in a.y..b.y {
            for x in a.x..b.x {
                let p = (vec2(x as f32, y as f32) + 0.5 - origin) / scale - o.truncate();
                let s = p.perp_dot(v.truncate()) / det;
                let t = u.truncate().perp_dot(p) / det;
                if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let z = o.z + u.z * s + v.z * t;
                let i = y as usize * W + x as usize;
                if z > depth[i]
                    && let Some(color) = finish.sample(vec2(s, t))
                {
                    depth[i] = z;
                    pixels[i] = color;
                }
            }
        }
    }
    halve(&mut pixels, W);
    pixels
}

#[test]
fn the_chassis_and_airframes_are_continuous_down_to_the_inventory_size() {
    for k in VehicleKind::ALL {
        let mut px = render(k);
        for w in [WIDTH, WIDTH / 2, WIDTH / 4] {
            let h = px.len() / w;
            assert!(
                px.iter()
                    .all(|c| c.is_finite() && c.max_element() <= 1.0 && c.min_element() >= 0.0)
            );
            assert!(px.iter().any(|c| c.w > 0.0 && c.w < 1.0));
            let area: f32 = px.iter().map(|p| p.w).sum();
            assert!(area > (w * h) as f32 * 0.13, "{k:?}: {area}");
            // No background streaks are allowed through the central fuselage.
            for y in h * 48 / 100..h * 61 / 100 {
                let row = &px[y * w..(y + 1) * w];
                let covered = row[w * 44 / 100..w * 56 / 100].iter().filter(|p| p.w > 0.9).count();
                assert!(covered >= w / 16, "{k:?} incomplete at {y}/{h}");
            }
            halve(&mut px, w);
        }
    }
}
