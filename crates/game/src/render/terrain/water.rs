//! Pick the largest visible pool in projected area, including a player-built
//! pool at an arbitrary elevation. Other elevations use screen reflections.
use super::*;
use crate::render::reflection::View;
use fellspar_core::tex::Tex;

#[derive(Clone, Copy, Default)]
pub(super) struct Level {
    height: f32,
    area: f32,
    // Bounds of the horizontal faces at this height, in section-local blocks.
    min: Vec2,
    max: Vec2,
}

impl Level {
    /// A visible section may contain a pool entirely behind the observer.
    /// Test the flat rectangle against the camera planes, then measure to
    /// its nearest point, not the corner of the entire section.
    fn distance2(&self, xz: Vec2, y: f32, f: &Frustum) -> Option<f32> {
        let half = (self.max - self.min) * 0.5;
        let mid = xz + self.min + half;
        let p = Vec3::new(mid.x, self.height - y, mid.y);
        let side = f.x * p.x + f.y * p.y + f.z * p.z + f.w + f.x.abs() * half.x + f.z.abs() * half.y;
        if side.cmplt(Vec4::ZERO).any()
            || f.depth.truncate().dot(p) + f.depth.w + f.depth.x.abs() * half.x + f.depth.z.abs() * half.y < 0.0 {
            return None;
        }
        Some((mid.abs() - half).max(Vec2::ZERO).length_squared() + p.y * p.y)
    }
}

/// Most sections are dry or intersect exactly one lake. Only pay for a
/// list when more than one surface is present, for example on terraces.
#[derive(Clone, Default)]
pub(super) enum Pool {
    #[default]
    Dry,
    Sides,
    Flat(Level),
    Layers(Box<[Level]>),
}

impl Pool {
    /// Measured while the packed quads are still on the CPU. Flowing sides,
    /// glass, ice and the submerged faces of a lake never request a capture.
    pub fn from_mesh(mesh: &SectionMesh, node: Node, sy: i32) -> Self {
        let scale = (1 << node.level) as f32 * 0.125;
        let mut first = Level::default();
        let mut water = false;
        let mut rest = Vec::<Level>::new();
        for q in &mesh.quads[mesh.start[G_BLEND] as usize..] {
            if q.tex() != Tex::Water as u32 { continue; }
            water = true;
            if q.face() != 2 { continue; }
            let [x, y, z] = q.origin();
            let height = (sy * node.size()) as f32 + y as f32 * scale
                - if node.level > 0 { 0.125 } else { 0.0 };
            let (w, h) = q.size();
            let area = (w * h) as f32 * scale * scale;
            let min = Vec2::new(x as f32, z as f32) * scale;
            let max = min + Vec2::new(w as f32, h as f32) * scale;
            if first.area == 0.0 {
                first = Level { height, area, min, max };
                continue;
            }
            let level = if first.height == height {
                &mut first
            } else if let Some(other) = rest.iter_mut().find(|p| p.height == height) {
                other
            } else {
                rest.push(Level { height, area, min, max });
                continue;
            };
            level.area += area;
            level.min = level.min.min(min);
            level.max = level.max.max(max);
        }
        if first.area == 0.0 { return if water { Self::Sides } else { Self::Dry }; }
        if rest.is_empty() { return Self::Flat(first); }
        rest.push(first);
        Self::Layers(rest.into_boxed_slice())
    }

    pub(super) fn has_water(&self) -> bool { !matches!(self, Self::Dry) }

    fn levels(&self) -> &[Level] {
        match self {
            Self::Dry | Self::Sides => &[],
            Self::Flat(level) => std::slice::from_ref(level),
            Self::Layers(levels) => levels,
        }
    }
}

/// Picks the surface to mirror among the visible pools.
#[derive(Default)]
struct Choice {
    plane: Option<f32>,
    best: f32,
    near: Vec<f32>,
}

impl Choice {
    fn add(&mut self, height: f32, area: f32, d2: f32) {
        if d2 < 24.0 * 24.0 && !self.near.contains(&height) { self.near.push(height); }
        let area = area / (d2 + area * 0.25);
        if area > self.best {
            self.best = area;
            self.plane = Some(height);
        }
    }

    /// Close visible water needs the actual moving virtual eye. Far pools
    /// reuse the guarded cached image. A nearby puddle at another height
    /// never samples this mirror, so it must not force a new capture of
    /// the chosen plane on every frame.
    fn close(&self) -> bool {
        self.plane.is_some_and(|h| self.near.contains(&h))
    }
}

impl Terrain {
    pub(super) fn dominant_pool(&self, v: &ViewSet) -> (Option<f32>, bool, bool) {
        let y = v.cam_block.y as f32 + v.cam_frac.y;
        let mut choice = Choice::default();
        let mut local = false;
        for &(_, i) in self.visibility.blend.iter().rev() {
            let item = &self.items[i as usize];
            let levels = self.pools[item.slot as usize].levels();
            if levels.is_empty() { continue; }
            let lo = (item.origin - v.cam_block).as_vec3() - v.cam_frac;
            for pool in levels {
                match v.reflect {
                    Reflection::Above if pool.height < y => {}
                    Reflection::Below(surface) if pool.height == surface => {}
                    _ => continue,
                }
                let Some(d2) = pool.distance2(Vec2::new(lo.x, lo.z), y, &v.main) else { continue };
                // Wildlife is drawn within 150 blocks. A distant sea cannot
                // reflect any of it, so it needs no dynamic layer.
                local |= d2 < 156.0 * 156.0;
                choice.add(pool.height, pool.area, d2);
            }
        }
        (choice.plane, local, choice.close())
    }
}

/// Four perspective views meet at the zenith. Keep this optional set
/// atomic even on devices with a small visibility buffer.
pub(super) fn window(items: &[Item], cutouts: &bounds::Cutouts, v: &ViewSet, view: View, data: &mut Batches, out: &mut u32) -> Option<[Run; 4]> {
    let start = *out;
    let commands = data.entries.len();
    let mut runs = [Run::default(); 4];
    for (side, run) in runs.iter_mut().enumerate() {
        let Some(list) = append(items, cutouts, v, view, Some(side), data, out) else {
            data.entries.truncate(commands);
            *out = start;
            return None;
        };
        *run = list;
    }
    Some(runs)
}

/// Split planar reflection geometry into:
/// - `opaque`: sections strictly on the visible side of `view.plane`, opaque faces only
///   (zero `discard` in fragment shader -> full hardware Early-Z/HSR, sorted front-to-back).
/// - `clip`: water-straddling sections plus all cutout faces (drawn after `opaque`).
pub(super) fn append_reflection(
    items: &[Item],
    cutouts: &bounds::Cutouts,
    v: &ViewSet,
    view: View,
    data: &mut Batches,
    out: &mut u32,
) -> Option<(Run, Run)> {
    let start_all = *out;
    let commands = data.entries.len();
    let eye = view.eye;
    let underwater = eye.y > 0.0;
    let mut visible: Vec<(f32, usize, u32, bool)> = Vec::with_capacity(512);
    for (idx, it) in items.iter().enumerate() {
        let b = it.bounds;
        #[cfg(test)]
        let b = if cutouts.unpruned { bounds::Bounds::full(it.size) } else { b };
        if underwater {
            if it.origin.y as f32 + b.min.y > view.plane { continue; }
        } else if it.origin.y as f32 + b.max.y < view.plane { continue; }
        let origin = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
        let lo = origin + b.min;
        let hi = origin + b.max;
        if !view.frustum.touches_box(lo, hi) { continue; }
        let d2 = eye.distance_squared(eye.clamp(lo, hi));
        if underwater && d2 > 128.0 * 128.0 { continue; }
        let facing = [lo.x < eye.x, hi.x > eye.x, lo.y < eye.y, hi.y > eye.y, lo.z < eye.z, hi.z > eye.z];
        let mask = facing.iter().enumerate().fold(0u32, |m, (i, &on)| m | (on as u32) << i);
        let strict = if underwater {
            it.origin.y as f32 + b.max.y <= view.plane
        } else {
            it.origin.y as f32 + b.min.y >= view.plane
        };
        visible.push((d2, idx, mask, strict));
    }
    visible.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

    let opq_start = *out;
    for &(_, idx, mask, strict) in &visible {
        if strict {
            push_faces(data, out, &items[idx], mask);
            if data.clipped {
                data.entries.truncate(commands);
                data.clipped = false;
                *out = start_all;
                return None;
            }
        }
    }
    let opaque = Run { start: opq_start, count: *out - opq_start };

    let clip_start = *out;
    for &(_, idx, mask, strict) in &visible {
        let it = &items[idx];
        if strict {
            cutouts.push_far_cutouts(data, out, it, mask);
        } else {
            cutouts.push_far(data, out, it, mask);
        }
        if data.clipped {
            data.entries.truncate(commands);
            data.clipped = false;
            *out = start_all;
            return None;
        }
    }
    let clip = Run { start: clip_start, count: *out - clip_start };
    Some((opaque, clip))
}

/// Capture the underside of overhangs as well as objects outside the main
/// frustum. The camera's list cannot supply those faces. No water, transparent
/// sheets or tiny grass blades enter this pass.
pub(super) fn append(items: &[Item], cutouts: &bounds::Cutouts, v: &ViewSet, view: View, side: Option<usize>, data: &mut Batches, out: &mut u32) -> Option<Run> {
    let start = *out;
    let commands = data.entries.len();
    // Through the surface the entire upper hemisphere can fit into one
    // view. Its centre lies midway between the real eye and the mirror.
    let eye = if side.is_some() { view.eye * 0.5 } else { view.eye };
    let underwater = side.is_none() && eye.y > 0.0;
    for it in items {
        let b = it.bounds;
        #[cfg(test)]
        let b = if cutouts.unpruned { bounds::Bounds::full(it.size) } else { b };
        if underwater {
            if it.origin.y as f32 + b.min.y > view.plane { continue; }
        } else if it.origin.y as f32 + b.max.y < view.plane { continue; }
        let origin = (it.origin - v.cam_block).as_vec3() - v.cam_frac;
        let lo = origin + b.min;
        let hi = origin + b.max;
        if let Some(side) = side {
            // A sample always belongs to the dominant horizontal axis,
            // in +X, -X, +Z, -Z order. Keep a margin for filtering.
            let far = [hi.x, -lo.x, hi.z, -lo.z][side];
            let across = if side < 2 { lo.z.max(-hi.z) } else { lo.x.max(-hi.x) };
            if far < -1.0 || far + 2.0 + it.size * 0.03 < across { continue; }
        } else if !view.frustum.touches_box(lo, hi) { continue; }
        // Less than 0.5% of even the least-absorbed channel returns.
        if underwater && eye.distance_squared(eye.clamp(lo, hi)) > 128.0 * 128.0 { continue; }
        let facing = [lo.x < eye.x, hi.x > eye.x, lo.y < eye.y, hi.y > eye.y, lo.z < eye.z, hi.z > eye.z];
        let mask = facing.iter().enumerate().fold(0u32, |m, (i, &on)| m | (on as u32) << i);
        cutouts.push_far(data, out, it, mask);
        if data.clipped {
            // This optional pass comes last. Roll back only its commands
            // so that no partial landscape is drawn or cached.
            data.entries.truncate(commands);
            data.clipped = false;
            *out = start;
            return None;
        }
    }
    Some(Run { start, count: *out - start })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fellspar_core::mesh::Quad;

    #[test]
    fn water_behind_the_camera_cannot_steal_a_visible_pools_reflection() {
        let node = Node { level: 0, x: 0, z: 0 };
        let water = |x, y, z, w, h| Quad::new(x, y, z, w, h, 2, Tex::Water as u32, 0, [15; 4]);
        let mesh = SectionMesh { quads: vec![water(0, 7, 136, 256, 120), water(112, 39, 72, 32, 48)], ..Default::default() };
        let pools = Pool::from_mesh(&mesh, node, 0);
        let scene = crate::render::Scene { pitch: -0.5, ..Default::default() };
        let view = scene.frustum(1.7);
        let origin = Vec2::splat(-16.0);
        let sea = pools.levels().iter().find(|l| l.height < 1.0).unwrap();
        let pool = pools.levels().iter().find(|l| l.height > 4.0).unwrap();
        assert_eq!(sea.distance2(origin, 6.0, &view), None);
        assert_eq!(pool.distance2(origin, 6.0, &view), Some(1.0 + 1.125 * 1.125));
    }

    #[test]
    fn a_puddle_at_another_height_does_not_make_the_mirrored_sea_close() {
        let mut c = Choice::default();
        c.add(3.875, 1.0, 20.0 * 20.0);
        c.add(-0.125, 1024.0, 40.0 * 40.0);
        assert_eq!((c.plane, c.close()), (Some(-0.125), false));
        // Another section of the same sea reaches the observer.
        c.add(-0.125, 16.0, 23.0 * 23.0);
        assert_eq!((c.plane, c.close()), (Some(-0.125), true));
        assert!(!Choice::default().close());
    }

    #[test]
    fn separate_terraces_accumulate_even_when_their_faces_are_interleaved() {
        let tile = |x, y, side| Quad::new(x, y, 0, side, side, 2, Tex::Water as u32, 0, [15; 4]);
        let mesh = SectionMesh { quads: vec![tile(0, 7, 32), tile(32, 39, 24), tile(80, 95, 48), tile(56, 39, 24)], ..Default::default() };
        let pool = Pool::from_mesh(&mesh, Node { level: 0, x: 0, z: 0 }, 0);
        let widest = |eye: f32| pool.levels().iter().filter(|l| l.height < eye)
            .max_by(|a, b| a.area.total_cmp(&b.area)).map(|l| (l.height, l.area));
        assert_eq!(widest(3.0), Some((0.875, 16.0)));
        assert_eq!(widest(8.0), Some((4.875, 18.0)));
        assert_eq!(widest(16.0), Some((11.875, 36.0)));
    }

    #[test]
    fn merged_water_and_distant_water_agree_at_the_shore() {
        let mut mesh = SectionMesh::default();
        let tile = |y, f, tex: Tex| Quad::new(0, y, 0, 256, 256, f, tex as u32, 0, [15; 4]);
        let node = Node { level: 0, x: -3, z: 1 };
        mesh.quads = vec![tile(192, 2, Tex::Ice), tile(160, 4, Tex::Water)];
        assert!(Pool::from_mesh(&mesh, node, -1).levels().is_empty());
        mesh.quads.push(tile(255, 2, Tex::Water));
        let near = Pool::from_mesh(&mesh, node, -1).levels()[0];
        assert_eq!((near.height, near.area), (-0.125, 1024.0));
        mesh.quads[2] = tile(256, 2, Tex::Water);
        let far = Pool::from_mesh(&mesh, Node { level: 3, ..node }, -1).levels()[0];
        assert_eq!((far.height, far.area), (near.height, near.area * 64.0));
    }
}
