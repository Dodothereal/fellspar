//! Cached planar reflections of the streamed landscape. The virtual camera
//! looks back from across the surface. Its view has a guard band so that
//! turning, ripples and small translations need only a new texture lookup.
use super::{FrameData, Scene, look_along, perspective, terrain::Frustum};
use glam::{DVec3, Mat4, Vec3, Vec4};

/// Half-angle tangent including room for camera rotation and ripples.
pub(super) fn guard(tangent: f32) -> f32 {
    tangent * 1.21 + 0.045
}

/// Maximum vertical component of a normalized ray in the guarded lens.
/// The zenith can lie inside the image. Otherwise the extremum lies on
/// one of two edges, chosen by the signs of the camera's right and up.
fn highest_ray(scene: &Scene, tangent: f32, aspect: f32) -> f32 {
    let vertical = scene.view(scene.forward()).y_axis;
    let (a, b, c) = (-vertical.z, vertical.x.abs(), vertical.y.abs());
    let (x, y) = (tangent * aspect, tangent);
    if b <= a * x && c <= a * y { return 1.0; }
    // Maximize (intercept + slope * t) / sqrt(radius2 + t * t).
    let edge = |intercept: f32, slope: f32, radius2: f32, end: f32| {
        let t = if intercept > 0.0 { (slope * radius2 / intercept).min(end) } else { end };
        (intercept + slope * t) / (radius2 + t * t).sqrt()
    };
    edge(a + b * x, c, 1.0 + x * x, y).max(edge(a + c * y, b, 1.0 + y * y, x))
}

#[derive(Clone, Copy)]
pub(super) struct Capture {
    eye: DVec3,
    projection: Mat4,
    plane: f32,
    underwater: bool,
    tangent: f32,
    clock: f32,
    days: f64,
    weather: Vec4,
}

/// Used only on the frame where the reflection needs a redraw. All coordinates
/// here, including the frustum, are relative to the *real* camera.
#[derive(Clone, Copy)]
pub(super) struct View {
    pub eye: Vec3,
    pub frustum: Frustum,
    pub plane: f32,
    pub window: bool,
}

impl Capture {
    fn new(scene: &Scene, plane: f32, aspect: f32) -> Self {
        let forward = scene.forward();
        let tangent = (0.5 * scene.fov_y).tan();
        let up = Vec3::Y * scene.roll.cos() + forward.cross(Vec3::Y).normalize_or_zero() * scene.roll.sin();
        let flip = Vec3::new(1.0, -1.0, 1.0);
        // Keep the winding order and flip the texture's vertical axis.
        let look = look_along(forward * flip, -up * flip);
        let fov = 2.0 * guard(tangent).atan();
        Self {
            eye: scene.eye.with_y(2.0 * plane as f64 - scene.eye.y),
            projection: perspective(fov, aspect, 0.05) * look,
            tangent,
            plane,
            underwater: scene.submerged == 1,
            clock: scene.clock,
            days: scene.days,
            weather: Vec4::new(scene.clouds, scene.rain, scene.snow, scene.flash),
        }
    }

    /// The direction of the centre ray alone misses almost all yaw motion
    /// near the poles. A perspective image is a convex cone, so all four
    /// corners inside it guarantee coverage of every intermediate flat ray.
    fn covers(&self, scene: &Scene, aspect: f32, tangent: f32) -> bool {
        let basis = scene.view(scene.forward()).transpose();
        let reflected = self.projection * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0)) * basis;
        // Leave room for waves and the half-pixel temporal offset.
        let x = reflected.x_axis * (tangent * aspect * 1.035);
        let y = reflected.y_axis * (tangent * 1.035);
        let d = -reflected.z_axis;
        [d + x + y, d + x - y, d - x + y, d - x - y].iter()
            .all(|p| p.x.abs().max(p.y.abs()) < p.w)
    }

    fn stale(&self, scene: &Scene, plane: f32, aspect: f32, dirty: bool, close: bool) -> bool {
        let age = (scene.clock - self.clock).abs();
        let tangent = (scene.fov_y * 0.5).tan();
        let shift = scene.eye - self.eye.with_y(2.0 * self.plane as f64 - self.eye.y);
        // The inverse-depth correction is an approximation at silhouettes.
        // When walking right beside a reflecting pool, even a quarter block
        // is a large parallax error, before the next capture snaps into place.
        // Use the moving virtual eye for close water. Retain the old budget
        // for distant pools and the expensive underwater Snell capture.
        let tolerance = if close { 0.0001 } else { 0.26 + (scene.eye.y - plane as f64).abs() * 0.036 };
        plane != self.plane
            || self.underwater != (scene.submerged == 1)
            || tangent < self.tangent * 0.64
            || (close && (tangent - self.tangent).abs() > 0.0001 * self.tangent.max(1.0))
            || shift.length_squared() > tolerance * tolerance
            || (scene.days - self.days).abs() > 0.00055
            || self.weather.distance_squared(Vec4::new(scene.clouds, scene.rain, scene.snow, scene.flash)) > 0.0025
            || (dirty && age >= 0.07)
            || age >= 0.32
            || !self.covers(scene, aspect, tangent)
    }
}

#[derive(Default)]
pub(super) struct Mirror {
    image: Option<Capture>,
    dirty: bool,
    has_window: bool,
}

impl Mirror {
    pub fn invalidate(&mut self) {
        self.image = None;
        self.dirty = false;
        self.has_window = false;
    }

    pub fn changed(&mut self) {
        self.dirty = true;
    }

    pub fn update(&mut self, scene: &Scene, plane: Option<f32>, aspect: f32, near_water: bool) -> Option<View> {
        let Some(plane) = plane else {
            self.invalidate();
            return None;
        };
        let close = near_water && scene.submerged == 0 && (scene.eye.y - plane as f64).abs() < 6.0;
        if self.image.is_some_and(|p| !p.stale(scene, plane, aspect, self.dirty, close)) {
            return None;
        }
        let mut capture = Capture::new(scene, plane, aspect);
        // Translation changes the reflection origin, not the guard-band
        // orientation. Keep the existing lens while it still covers the
        // current view, avoiding a texture-grid jump on every bob or turn.
        if close && let Some(previous) = self.image
            && previous.plane == plane && !previous.underwater
            // The guard can retain orientation, not a wider optical lens.
            // A zoom change needs the new projection even at a fixed eye.
            && (capture.tangent - previous.tangent).abs() <= 0.0001 * previous.tangent.max(1.0)
            && previous.covers(scene, aspect, capture.tangent)
        {
            capture.projection = previous.projection;
            capture.tangent = previous.tangent;
        }
        let eye = (capture.eye - scene.eye).as_vec3();
        let frustum = Frustum::new(&(capture.projection * Mat4::from_translation(-eye)));
        self.image = Some(capture);
        self.dirty = false;
        // A ray must rise at least 41 degrees to leave the water. Cover
        // the cached lens, including its corners and a margin for ripples.
        let window = capture.underwater && highest_ray(scene, guard(capture.tangent), aspect) > 0.63;
        Some(View { eye, frustum, plane, window })
    }

    pub fn uniforms(&mut self, scene: &Scene, data: &mut FrameData, redraw: bool, window: bool) {
        if let Some(c) = self.image {
            data.reflection = c.projection;
            if redraw {
                data.inv_reflection = c.projection.inverse();
                self.has_window = window;
            }
            if self.has_window { data.frame_index[3] |= 16; }
            data.mirror_eye = (c.eye - scene.eye).as_vec3().extend(c.plane);
        } else {
            data.cam_block[3] = data.cam_block[3].min(1);
            data.mirror_eye = Vec4::ZERO;
        }
    }
}

impl super::Renderer {
    /// Landscape, wildlife and the view through the surface each keep their
    /// own colour. Depth is only needed within a pass, so all three can
    /// reuse one transient attachment and discard it after rendering.
    pub(super) fn capture_pass<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        label: &str,
        target: &wgpu::TextureView,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> wgpu::RenderPass<'a> {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.targets.reflected_depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.frame_bind, &[]);
        pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_window_uses_the_actual_guarded_lens_including_roll() {
        let mut scene = Scene { submerged: 1, pitch: -15f32.to_radians(), ..Default::default() };
        let needs = |s: &Scene| Mirror::default().update(s, Some(-0.125), 16. / 9., false).unwrap().window;
        assert!(!needs(&scene));
        scene.pitch = 60f32.to_radians();
        assert!(needs(&scene));
        for i in 0..160 {
            scene.pitch = (i as f32 * 0.61).sin() * 1.55;
            scene.yaw = i as f32 * 0.278;
            scene.roll = i as f32 * 0.24;
            let aspect = [0.6, 1.0, 1.78, 2.4][i % 4];
            let y = [0.1, 0.7, 1.6][i % 3];
            let max = highest_ray(&scene, y, aspect);
            let rays = scene.view(scene.forward()).transpose();
            let mut observed = -1.0f32;
            for u in -32..=32 {
                for v in -32..=32 {
                    let ray = Vec3::new(u as f32 * y * aspect / 32.0, v as f32 * y / 32.0, -1.0);
                    observed = observed.max(rays.transform_vector3(ray).normalize().y);
                }
            }
            assert!(observed <= max + 1e-5 && max <= observed + 0.003, "{max} vs {observed}");
        }
    }

    #[test]
    fn close_walk_tracks_virtual_eye_without_reorienting_the_lens() {
        let mut m = Mirror::default();
        let plane = -0.125;
        let aspect = 16.0 / 9.0;
        let mut scene = Scene { eye: DVec3::new(0.0,2.4,0.0), pitch: -0.2, ..Default::default() };
        assert!(m.update(&scene, Some(plane), aspect, true).is_some());
        let lens = m.image.unwrap().projection;
        for i in 1..=12 {
            scene.eye.x += 0.073;
            scene.yaw += 0.003;
            scene.clock = i as f32 / 60.0;
            assert!(m.update(&scene, Some(plane), aspect, true).is_some());
            let c = m.image.unwrap();
            assert_eq!(c.eye, scene.eye.with_y(2.0 * plane as f64 - scene.eye.y));
            assert_eq!(c.projection, lens);
        }
        assert!(m.update(&scene, Some(plane), aspect, true).is_none());
        scene.fov_y *= 0.82;
        scene.clock += 1.0 / 60.0;
        assert!(m.update(&scene, Some(plane), aspect, true).is_some());
        assert_ne!(m.image.unwrap().projection, lens);
        assert_eq!(m.image.unwrap().tangent, (0.5 * scene.fov_y).tan());
        let mut far = Mirror::default();
        assert!(far.update(&scene, Some(plane), aspect, false).is_some());
        scene.eye.x += 0.073;
        scene.clock += 1.0 / 60.0;
        assert!(far.update(&scene, Some(plane), aspect, false).is_none());
    }

    #[test]
    fn cache_tracks_the_edges_of_the_lens_and_lightning() {
        for (fov, pitch, turn, roll) in [
            (74.0_f32, -1.553, 90.0_f32, 0.0),
            (110.0, -0.07, 8.0, 0.0),
            (74.0, 0.0, 0.0, 0.25),
        ] {
            let mut s = Scene { pitch, fov_y: fov.to_radians(), ..Default::default() };
            let mut m = Mirror::default();
            let mut redraw = |s: &Scene| m.update(s, Some(-0.125), 16.0 / 9.0, false).is_some();
            assert!(redraw(&s));
            assert!(!redraw(&s));
            s.yaw += turn.to_radians();
            s.roll += roll;
            assert!(redraw(&s), "uncovered edge at {fov} degrees");
            assert!(!redraw(&s));
            s.flash = 1.0;
            assert!(redraw(&s));
            s.flash = 0.0;
            assert!(redraw(&s));
        }
    }

    #[test]
    fn real_and_mirrored_sight_lines_meet_on_the_same_plane() {
        for y in [-0.125, 31.875] {
            for pitch in [-1.4, -0.5, 0.1] {
                let s = Scene {
                    eye: DVec3::new(1_000_000.2, 43.8, -999_999.8),
                    pitch, yaw: 2.3, roll: 0.02, ..Default::default()
                };
                let c = Capture::new(&s, y, 16.0 / 9.0);
                let d = Vec3::new(0.7, -0.45, 0.38).normalize();
                let hit = s.eye + d.as_dvec3() * ((y as f64 - s.eye.y) / d.y as f64);
                let direct = (hit - c.eye).as_vec3().normalize();
                assert!(d.with_y(-d.y).distance(direct) < 1e-5);
                let ray = c.projection * direct.extend(0.0);
                let pos = c.projection * (hit - c.eye).as_vec3().extend(1.0);
                assert!((ray.truncate() / ray.w).with_z(0.0).distance((pos.truncate() / pos.w).with_z(0.0)) < 1e-5);
            }
        }
    }

    #[test]
    fn capture_is_reused_and_invalidated_on_crossings_and_turns() {
        let mut m = Mirror::default();
        let mut s = Scene::default();
        assert!(m.update(&s, None, 1.5, false).is_none());
        assert!(m.update(&s, Some(-0.125), 1.5, false).is_some());
        s.yaw += 0.01;
        assert!(m.update(&s, Some(-0.125), 1.5, false).is_none());
        s.yaw += 0.5;
        assert!(m.update(&s, Some(-0.125), 1.5, false).is_some());
        assert!(m.update(&s, Some(12.875), 1.5, false).is_some());
        m.changed();
        s.clock += 0.1;
        assert!(m.update(&s, Some(12.875), 1.5, false).is_some());
        assert!(m.update(&s, None, 1.5, false).is_none() && m.image.is_none());
        s.eye.y = -0.10;
        assert!(m.update(&s, Some(-0.125), 1.5, false).unwrap().eye.y < 0.0);
        s.eye.y = -0.15;
        s.submerged = 1;
        assert!(m.update(&s, Some(-0.125), 1.5, false).unwrap().eye.y > 0.0);
        assert!(m.update(&s, Some(-0.125), 1.5, false).is_none());
    }
}
