//! Short-range ambient occlusion under moving bodies. The shader receives
//! the actual foot positions after animation and clips against scene depth.

use super::*;
use fellspar_core::creature::Kind;

pub(super) const CAPACITY: usize = 2048;

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub(crate) struct Contact {
    pub centre: Vec4,
    pub axes: Vec4,
}

impl Stage {
    pub(crate) fn vehicle_shade(&mut self, kind: fellspar_core::vehicle::VehicleKind, feet: Vec3, yaw: f32) {
        use fellspar_core::vehicle::VehicleKind::*;
        if self.contacts.len() >= CAPACITY { return; }
        let (width, length) = match kind {
            Roadster => (1.45, 2.60),
            Rover => (1.58, 2.84),
            Falcon => (1.75, 4.20),
            Kestrel => (1.84, 3.18),
        };
        let (s, c) = yaw.sin_cos();
        let fade = ((60.0 - feet.length()) * 0.06).min(1.0);
        self.contacts.push(Contact {
            centre: feet.extend(0.43 * fade),
            axes: Vec4::new(c * width, s * width, -s * length, c * length),
        });
    }

    pub(crate) fn ground_shade(&mut self, kind: Kind, feet: Vec3, yaw: f32, first: usize) {
        let t = kind.traits();
        if t.flies || t.swims || !kind.is_living() || self.contacts.len() >= CAPACITY { return; }
        let distance2 = feet.length_squared();
        let apparent = distance2 * self.lens_scale2;
        if apparent >= 38.0 * 38.0 || distance2 >= 90.0 * 90.0 { return; }
        let fade = ((38.0 - apparent.sqrt()) / 12.0).clamp(0.0, 1.0)
            * ((90.0 - distance2.sqrt()) * 0.05).clamp(0.0, 1.0);
        let (width, length) = match kind {
            Kind::Bramblehart => (0.76, 1.29),
            Kind::Frostfox => (0.49, 0.86),
            Kind::Stiltstrider => (0.55, 0.73),
            Kind::Cinderhound => (0.62, 1.03),
            _ => (t.body.half as f32 * 1.54, t.body.half as f32 * 1.76),
        };
        let (s, c) = yaw.sin_cos();
        self.contacts.push(Contact {
            centre: feet.extend(0.28 * fade),
            axes: Vec4::new(c * width, s * width, -s * length, c * length),
        });
        if apparent >= 16.0 * 16.0 { return; }
        // A stance changes even with the body at rest. Find the low,
        // narrow boxes of this pose and let each contact lift off as its
        // leg swings. This also follows a grazing animal's lowered muzzle.
        let near = ((16.0 - apparent.sqrt()) * 0.17).clamp(0.0, 1.0);
        let mut left = (CAPACITY - self.contacts.len()).min(6);
        for a in &self.list[first..] {
            if left == 0 { break; }
            let [x, y, z] = a.rows;
            let bottom = y.w - y.truncate().abs().element_sum() * 0.5;
            let rise = bottom - feet.y;
            if !(-0.15..0.18).contains(&rise) { continue; }
            let size = (x.truncate().length_squared() + z.truncate().length_squared()) * 0.5;
            if !(0.003..0.15).contains(&size) { continue; }
            let strength = 0.37 * near * fade * (1.0 - rise.max(0.0) / 0.18);
            let r = size.sqrt() * 0.75 + 0.11;
            self.contacts.push(Contact {
                centre: Vec4::new(x.w, bottom.max(feet.y), z.w, strength),
                axes: Vec4::new(r, 0.0, 0.0, r),
            });
            left -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_grounded_animals_get_individual_contacts_and_zoom_preserves_them() {
        let mut s = Stage::default();
        for (kind, d, lens, range) in [
            (Kind::Frostfox, 5.0, 1.0, 3..=7),
            (Kind::Bramblehart, 7.0, 1.0, 3..=7),
            (Kind::Frostfox, 23.0, 1.0, 1..=1),
            (Kind::Bramblehart, 24.0, 3.5, 3..=7),
            (Kind::Frostfox, 42.0, 1.0, 0..=0),
            (Kind::Sailwing, 3.0, 1.0, 0..=0),
            (Kind::Ribbonray, 3.0, 1.0, 0..=0),
        ] {
            s.clear();
            assert!(s.contacts.is_empty());
            let pos = Vec3::new(-1.0, -1.6, -d);
            s.at = Mat4::from_translation(pos);
            s.lens_scale2 = 1.0 / (lens * lens);
            crate::models::draw(&mut s, kind, &Default::default());
            s.ground_shade(kind, pos, 0.0, 0);
            assert!(range.contains(&s.contacts.len()), "{kind:?} at {d}, {lens}x has {} contacts", s.contacts.len());
        }
    }
}
