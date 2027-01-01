//! Conservative receiver bounds for cascades 2 and 3. No dependence on
//! the set of loaded sections, their visibility, or the chosen water level.
use super::CASCADE_REACH;
use glam::{Mat4, Vec3, Vec4};

const SHIFT: f32 = 24.0;
const CENTRE: Vec3 = Vec3::new(0.0, 0.0, 0.5);
const CORE: Vec3 = Vec3::new(0.73, 0.73, 0.44);

/// Four directions of the wider of the two lenses in real camera space.
/// Keep the lens in sync with reflection::Capture::new. Also enclose
/// the main view with a half-pixel of jitter at any target resolution.
pub(super) fn rays(look: Mat4, fov: f32, w: u32, h: u32) -> [Vec3; 4] {
    let (w, h) = (w as f32, h as f32);
    let t = (0.5 * fov).tan();
    let mirror = super::reflection::guard(t);
    let x = look.row(0).truncate() * (mirror.max(t * (1.0 + 1.0 / w)) * (w / h));
    let y = look.row(1).truncate() * mirror.max(t * (1.0 + 1.0 / h));
    let z = -look.row(2).truncate();
    [z + x + y, z + x - y, z - x + y, z - x - y]
}

#[derive(Clone, Copy)]
pub(super) struct Clip {
    // Inward normals of a four-sided cone, one plane per SIMD lane.
    x: Vec4,
    y: Vec4,
    z: Vec4,
    along: Vec4,
    pad: f32,
    // At a cascade-3 redraw, the actual cascade-2 transform relative
    // to the cascade-3 eye. May already be cached at another origin.
    inner: Option<(Mat4, Vec3)>,
}

impl Clip {
    pub(super) fn new(c: usize, rays: &[Vec3; 4], light: Vec3, size: u32, inner: Option<Mat4>) -> Option<Self> {
        if c < 2 {
            return None;
        }
        let front = (rays[0] + rays[3]).with_y(0.0).try_normalize()?;
        let right = front.cross(Vec3::Y);
        let mut a = 0.0f32;
        let mut b = 0.0f32;
        for &r in rays {
            let d = front.dot(r);
            if d <= 0.001 {
                return None;
            } // Includes zenith or nadir.
            a = a.max(right.dot(r).abs() / d);
            b = b.max(r.y.abs() / d);
        }
        let (a, b) = (a.atan() + 0.14, b.atan() + 0.14);
        if a.max(b) >= 1.57 {
            return None;
        }
        let planes = [
            front * a.sin() + right * a.cos(),
            front * a.sin() - right * a.cos(),
            front * b.sin() + Vec3::Y * b.cos(),
            front * b.sin() - Vec3::Y * b.cos(),
        ];
        let x = Vec4::from_array(planes.map(|p| p.x));
        let y = Vec4::from_array(planes.map(|p| p.y));
        let z = Vec4::from_array(planes.map(|p| p.z));
        let along = x * light.x + y * light.y + z * light.z;
        if along.max_element() <= 0.001 {
            return None;
        }
        // 1.6 normal + 0.6 light + 1.35 PCF radius + bilinear footprint
        // (sqrt(2) texels). Extra world-space margin for roundoff.
        let pad = 1.0 + 6.0 * (2.0 * CASCADE_REACH[c] / size as f32);
        Some(Self {
            x,
            y,
            z,
            along,
            pad,
            inner: inner.filter(|_| c == 3 && size >= 512).map(|m| (m, m.transform_vector3(-light))),
        })
    }

    fn distances(&self, p: Vec3) -> Vec4 {
        self.x * p.x + self.y * p.y + self.z * p.z
    }

    /// Check BEFORE reusing either map, even between scheduled updates.
    /// A mirror capture sees a point above the pool from below it. Relative
    /// to the real eye, its vertical displacement is bounded by the absolute
    /// vertical displacement along the reflected ray. Include both signs.
    pub(super) fn covers(&self, rays: &[Vec3; 4], delta: Vec3, inner: Option<Mat4>) -> bool {
        if self.distances(delta).min_element() < -SHIFT {
            return false;
        }
        for &r in rays {
            let side = self.x * r.x + self.z * r.z - (self.y * r.y).abs();
            if side.min_element() < 0.0 {
                return false;
            }
        }
        if let Some((old, _)) = self.inner {
            let Some(current) = inner else { return false };
            // Both inputs use the stored cascade-3 eye. The entire saved
            // core must still fit inside cascade 2 at worst dither (0.89)
            // and after bias (2.2 texels at >=512 px). Check depth too.
            let m = current * old.inverse();
            let extent = m.x_axis.truncate().abs() * CORE.x + m.y_axis.truncate().abs() * CORE.y + m.z_axis.truncate().abs() * CORE.z;
            let peak = (m.transform_point3(CENTRE) - CENTRE).abs() + extent;
            return peak.cmplt(Vec3::new(0.88, 0.88, 0.49)).all();
        }
        true
    }

    /// For every possible receiver P, a contributing caster C satisfies
    /// P = C - t*light + error for t >= 0. Only planes facing the light
    /// give upper bounds on t. Never truncate the length of a shadow.
    #[cfg(test)]
    #[inline]
    pub(super) fn keeps(&self, p: Vec3, half: f32) -> bool {
        self.keeps_box(p, Vec3::splat(half))
    }

    #[inline]
    pub(super) fn keeps_box(&self, p: Vec3, half: Vec3) -> bool {
        // Four blocks cover first-person items in their separate lens.
        let r = self.x.abs() * half.x + self.y.abs() * half.y + self.z.abs() * half.z;
        let d = self.distances(p) + r + (SHIFT + 4.0 + self.pad);
        let active = self.along.cmpgt(Vec4::splat(0.001));
        if (d.cmplt(Vec4::ZERO) & active).any() {
            return false;
        }
        let Some((m, dir)) = self.inner else { return true };
        let t = Vec4::select(active, d / self.along.max(Vec4::splat(0.001)), Vec4::splat(f32::INFINITY)).min_element();
        let a = m.transform_point3(p) - CENTRE;
        let b = a + t * dir;
        let h = half + self.pad;
        let radius = m.x_axis.truncate().abs() * h.x + m.y_axis.truncate().abs() * h.y + m.z_axis.truncate().abs() * h.z;
        // Only cascade 3 can skip overlaps. Both far_shadow (including
        // reflections) and sun_shadow must have used a smaller map first.
        !(a.abs().max(b.abs()) + radius).cmplt(CORE).all()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{cascade_matrix, look_along};
    use super::*;
    use glam::DVec3;

    fn view(yaw: f32, degrees: f32) -> [Vec3; 4] {
        let fwd = Vec3::new(yaw.sin(), -0.25, -yaw.cos()).normalize();
        rays(look_along(fwd, Vec3::Y), degrees.to_radians(), 1920, 1080)
    }

    #[test]
    fn lenses_turns_and_independent_map_origins_must_fit_the_cached_clip() {
        let dirs = view(0., 70.);
        let eye = DVec3::new(1_987_654_321.625, 210., -1_987_654_321.25);
        let light = Vec3::new(0.1, 0.8, -0.6).normalize();
        let m = cascade_matrix(eye, -Vec3::Z, light, 290., 2048);
        let g = Clip::new(3, &dirs, light, 2048, Some(m)).unwrap();
        assert!(g.covers(&view(0.04, 70.), Vec3::new(0.5, -0.5, -2.), Some(m)));
        assert!(!g.covers(&view(0.6, 70.), Vec3::ZERO, Some(m)));
        assert!(!g.covers(&view(0., 110.), Vec3::ZERO, Some(m)));
        assert!(!g.covers(&dirs, Vec3::Z * 64., Some(m)));
        for delta in [Vec3::X * 100., light * 100.] {
            let at = eye + delta.as_dvec3();
            let moved = cascade_matrix(at, -Vec3::Z, light, 290., 2048) * Mat4::from_translation((eye - at).as_vec3());
            assert!(!g.covers(&dirs, Vec3::ZERO, Some(moved)));
        }
    }

    #[test]
    fn upstream_casters_and_the_handover_stay_in_the_list() {
        let dirs = view(0., 70.);
        let light = Vec3::new(0.65, 0.73, -0.2).normalize();
        let m = cascade_matrix(DVec3::ZERO, -Vec3::Z, light, 290., 2048);
        let g = Clip::new(2, &dirs, light, 2048, None).unwrap();
        assert!(!g.keeps(Vec3::Z * 300., 17.));
        for r in dirs {
            for y in [-r.y, 0., r.y] {
                assert!(g.keeps(r.with_y(y) * 100. + light * 2800., 17.));
            }
        }
        let wide = Clip::new(3, &dirs, light, 2048, Some(m)).unwrap();
        assert!(!wide.keeps(-Vec3::Z * 100., 17.));
        let p = m.inverse().transform_point3(Vec3::new(0.89, 0., 0.5));
        assert!(wide.keeps(p, 17.));
    }
}

/// Replay the same camera path with and without the caster test. The maps
/// update at the same instants, including coverage failures between normal
/// redraws. Both the main and reflected landscape contribute to the image.
#[test]
#[ignore = "requires a GPU"]
fn pruned_shadows_match_complete_maps_in_motion() {
    use crate::{headless::Studio, render::{Quality, Scene, read_pixels}};
    use glam::DVec3;
    let q = Quality { taa: false, bloom: false, shadow_size: 1024, ..Default::default() };
    let mut st = Studio::new(2026, 640, 360, Default::default(), q);
    let mut total = [0u64; 2];
    for (eye, yaw, days) in [
        (DVec3::new(-319.5, 4.0, -895.5), 0.0, 0.38),
        (DVec3::new(520.5, 210.0, -207.5), 1.19, 0.40),
        (DVec3::new(1280.5, 300.0, -511.5), 1.0, 0.69),
    ] {
        let start = Scene { eye, yaw, days, pitch: -0.21, ..Default::default() };
        st.settle(&start);
        st.frame(&start);
        let mut path = |unpruned| {
            st.renderer.cut();
            st.renderer.unpruned_shadows = unpruned;
            st.renderer.frame = 0;
            let mut images = Vec::new();
            for frame in 0..28 {
                let t = frame as f32;
                let s = Scene {
                    clock: 10.0 + t / 90.0,
                    yaw: yaw + t * 0.01 + if frame >= 16 { 1.15 } else { 0.0 },
                    pitch: start.pitch + 0.14 * (t * 0.30).sin(),
                    roll: 0.03 * (t * 0.8).cos(),
                    fov_y: (if (7..14).contains(&frame) { 22.0f32 } else { 74.0 }).to_radians(),
                    ..start
                };
                st.frame(&s);
                total[unpruned as usize] += u64::from(st.renderer.terrain.stats.quads_shadow);
                let stats = st.renderer.terrain.stats;
                assert!(!stats.clipped, "missing terrain at {eye:?} frame {frame}, unpruned={unpruned}, {stats:?}");
                images.push(read_pixels(&st.renderer.gpu, &st.target));
            }
            images
        };
        let expected = path(true);
        for (frame, (a, b)) in path(false).iter().zip(expected).enumerate() {
            let mismatch = a.iter().zip(b).filter(|(l, r)| l.abs_diff(*r) > 1).count();
            assert_eq!(mismatch, 0, "shadow contribution at {eye:?} frame {frame}");
        }
    }
    println!("pruned {} of {} submitted shadow quads", total[1] - total[0], total[1]);
    assert!(total[0] < total[1]);
}
