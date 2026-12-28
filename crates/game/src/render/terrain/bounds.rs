//! Additional back-face rejection for the main opaque pass.
use super::*;
use fellspar_core::tex::Tex;

/// Empty space below and above the mesh, in blocks. An 8192-block
/// horizon includes sections several thousand blocks tall containing
/// only a thin layer of land. Their unused sky can otherwise peek over
/// every intervening hill.
#[derive(Clone, Copy, Default)]
pub(super) struct Trim {
    pub bottom: f32,
    pub top: f32,
}

impl Trim {
    pub fn from_mesh(mesh: &SectionMesh, node: Node) -> Self {
        let [bottom, top] = mesh.empty_y;
        let unit = (1 << node.level) as f32 * 0.125;
        // Sloping liquid corners can drop three sublayers and the
        // shader lowers all distant water by a further eighth block.
        Self { bottom: ((bottom as f32 - 3.0) * unit - 0.125).max(0.0), top: top as f32 * unit }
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
}
