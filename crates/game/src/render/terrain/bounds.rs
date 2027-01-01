//! Additional back-face rejection for the main opaque pass.
use super::*;
use fellspar_core::tex::Tex;

/// Tight 3D bounding box of a section's quads in section-local block units
/// (`[0, size]` plus any small overhang/wind/fluid margins).
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
    /// Packed eighth-voxel bounds for GPU Hi-Z culling: `(lo + 128) | ((hi + 128) << 16)` per axis.
    pub gpu: [u32; 4],
}

impl Default for Bounds {
    fn default() -> Self {
        Self::full(32.0)
    }
}

impl Bounds {
    pub fn full(size: f32) -> Self {
        let hi = (size * 8.0) as i32;
        Self {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(size + 1.0),
            gpu: Self::pack([-8; 3], [hi + 8; 3], 0),
        }
    }

    fn pack(lo: [i32; 3], hi: [i32; 3], flags: u32) -> [u32; 4] {
        let p = |a: i32, b: i32| {
            let a = (a + 128).clamp(0, 65535) as u32;
            let b = (b + 128).clamp(0, 65535) as u32;
            a | (b << 16)
        };
        [p(lo[0], hi[0]), p(lo[1], hi[1]), p(lo[2], hi[2]), flags]
    }

    pub fn from_mesh(mesh: &SectionMesh, node: Node) -> Self {
        let size = node.size() as f32;
        if mesh.quads.is_empty() {
            return Self::full(size);
        }
        let (bmin, bmax) = if mesh.bounds_min == mesh.bounds_max {
            fellspar_core::mesh::measure_bounds(&mesh.quads)
        } else {
            (mesh.bounds_min, mesh.bounds_max)
        };
        let unit = (1 << node.level) as f32 * 0.125;
        let wind = if mesh.start[G_BLEND] > mesh.start[G_CUTOUT] && node.level == 0 { 2 } else { 0 };
        let fluid = mesh.start[GROUPS] > mesh.start[G_BLEND]
            || mesh.quads[..mesh.start[G_CUTOUT] as usize].iter().any(|q| q.tex() == Tex::Emberflow as u32);
        let fluid_drop = if fluid { 4 } else { 0 };
        let lo8 = [
            bmin[0] as i32 - wind,
            bmin[1] as i32 - wind - fluid_drop,
            bmin[2] as i32 - wind,
        ];
        let hi8 = [
            bmax[0] as i32 + wind,
            bmax[1] as i32 + wind,
            bmax[2] as i32 + wind,
        ];
        let extra_y = if fluid && node.level > 0 { 0.125 } else { 0.0 };
        let min = Vec3::new(lo8[0] as f32 * unit, lo8[1] as f32 * unit - extra_y, lo8[2] as f32 * unit);
        let max = Vec3::new(hi8[0] as f32 * unit, hi8[1] as f32 * unit, hi8[2] as f32 * unit);
        Self { min, max, gpu: Self::pack(lo8, hi8, u32::from(fluid && node.level > 0)) }
    }
}

/// Horizontal components of the perspective rays, including temporal jitter.
/// While the entire lens looks into one half-plane we can omit columns
/// behind it before building the horizon. Keep that half-plane on small
/// turns, to avoid rebuilding an otherwise stationary visibility list.
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) struct Rays {
    centre: Vec2,
    x: Vec2,
    y: Vec2,
}

impl Rays {
    pub fn fits(self, n: Vec2) -> bool {
        n == Vec2::ZERO || n.dot(self.centre) > n.dot(self.x).abs() + n.dot(self.y).abs() + 1e-4
    }

    pub fn forward(self) -> Vec2 {
        let n = self.centre.normalize_or_zero();
        if self.fits(n) { n } else { Vec2::ZERO }
    }
}

/// A section can straddle the eye along an axis even when every ray in
/// the lens points the same way along it. Exclude the opposing faces once
/// per view. A flowing fluid's +Y triangles can slope, so always allow +Y.
pub(super) fn view_faces([a, b, _, d]: [Vec4; 4]) -> (u32, Rays) {
    // Only a perspective lens centred on the eye has this ray cone.
    let all = ((1 << G_CUTOUT) - 1, Rays::default());
    if a.w != 0.0 || b.w != 0.0 || d.w != 0.0 { return all; }
    let (a, b, d) = (a.truncate(), b.truncate(), d.truncate());
    // Invert the three rows for clip X, Y, W up to a positive scale.
    // At W=1 the extrema are at the four corners, including camera roll.
    let x = b.cross(d);
    let y = d.cross(a);
    let det = a.dot(x);
    if !det.is_finite() || det.abs() < 1e-6 { return all; }
    let centre = a.cross(b) * det.signum();
    // Temporal jitter is at most half a pixel. Even on the smallest
    // 16-pixel target that is only 1/16 in normalized device coordinates.
    let widen = 1.0 + 1.0 / 16.0;
    let radius = (x.abs() + y.abs()) * widen + 1e-4;
    let lo = centre - radius;
    let hi = centre + radius;
    let possible = [lo.x <= 0.0, hi.x >= 0.0, true, hi.y >= 0.0, lo.z <= 0.0, hi.z >= 0.0];
    let faces = possible.iter().enumerate().fold(0, |m, (i, &on)| m | (on as u32) << i);
    let horiz = |v: Vec3| Vec2::new(v.x, v.z);
    (faces, Rays { centre: horiz(centre), x: horiz(x) * widen, y: horiz(y) * widen })
}

/// Only large cutout groups justify splitting a contiguous GPU run.
const MIN_CUTOUTS: u32 = BATCH / 2;

#[derive(Default)]
pub(super) struct Cutouts {
    #[cfg(test)]
    pub(super) unpruned: bool,
    // Indexed by the committed section slot. Small groups never read this
    // table, even when reusing the slot of a previously larger section.
    ends: Vec<[u32; G_CUTOUT]>,
}

impl Cutouts {
    pub fn set(&mut self, slot: u32, mesh: &SectionMesh) {
        let mut at = mesh.start[G_CUTOUT];
        let end = mesh.start[G_FOLIAGE];
        if end - at < MIN_CUTOUTS { return; }
        let i = slot as usize;
        if i >= self.ends.len() { self.ends.resize(i + 1, [0; G_CUTOUT]); }
        // The mesher emits leaves in face order, followed by arbitrary
        // models. Only partition the prefix that actually follows that
        // order. A door, pad or other unsorted tail stays intact.
        self.ends[i] = std::array::from_fn(|face| {
            while at < end {
                let q = &mesh.quads[at as usize];
                // The section's facing test only bounds planes within it.
                // Leave protruding models and non-planar surfaces in the tail.
                if q.face() != face as u32 || !(0..=256).contains(&q.origin()[face / 2])
                    || q.tex() == Tex::Water as u32 || q.tex() == Tex::Emberflow as u32 { break; }
                at += 1;
            }
            at
        });
    }

    #[inline]
    pub fn push_far(&self, data: &mut Batches, out: &mut u32, it: &Item, faces: u32) {
        #[cfg(test)]
        if self.unpruned {
            return push_faces(data, out, it, faces | (1 << G_CUTOUT));
        }
        let end = it.start[G_FOLIAGE];
        if end - it.start[G_CUTOUT] < MIN_CUTOUTS || it.slot as usize >= self.ends.len() {
            return push_faces(data, out, it, faces | (1 << G_CUTOUT));
        }
        // Far leaves are solid, stationary and back-face culled by the
        // opaque pipeline. Near leaves and all shadow passes are two-sided.
        let mut start = [0; 2 * G_CUTOUT + 2];
        start[..=G_CUTOUT].copy_from_slice(&it.start[..=G_CUTOUT]);
        start[G_CUTOUT + 1..=2 * G_CUTOUT].copy_from_slice(&self.ends[it.slot as usize]);
        start[2 * G_CUTOUT + 1] = end;
        let mask = faces | (faces << G_CUTOUT) | (1 << (2 * G_CUTOUT));
        push_selected(data, out, it, &start, mask);
    }

    /// Push only face-culled canopy cutouts (groups G_CUTOUT..G_FOLIAGE) for solid
    /// distant shadow cascades and strictly-above-water reflection clip passes.
    #[inline]
    pub fn push_far_cutouts(&self, data: &mut Batches, out: &mut u32, it: &Item, faces: u32) {
        let begin = it.start[G_CUTOUT];
        let end = it.start[G_FOLIAGE];
        if begin == end { return; }
        #[cfg(test)]
        if self.unpruned {
            return push(data, out, it, G_CUTOUT, G_FOLIAGE);
        }
        if end - begin < MIN_CUTOUTS || it.slot as usize >= self.ends.len() {
            return push(data, out, it, G_CUTOUT, G_FOLIAGE);
        }
        let mut start = [0; G_CUTOUT + 2];
        start[0] = begin;
        start[1..=G_CUTOUT].copy_from_slice(&self.ends[it.slot as usize]);
        start[G_CUTOUT + 1] = end;
        let mask = faces | (1 << G_CUTOUT);
        push_selected(data, out, it, &start, mask);
    }
}
