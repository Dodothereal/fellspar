//! Axle-local wheels. Steering is outside the roll joint, so the caliper
//! turns with the upright while the hub, spokes and tread spin inside it.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tyre {
    Sport,
    Trail,
    Nose,
    Main,
}

impl Tyre {
    pub(super) fn radius(self) -> f32 {
        match self {
            Self::Sport => 0.35,
            Self::Trail => 0.50,
            Self::Nose => 0.18,
            Self::Main => 0.225,
        }
    }

    fn width(self) -> f32 {
        match self {
            Self::Sport => 0.302,
            Self::Trail => 0.396,
            Self::Nose => 0.121,
            Self::Main => 0.161,
        }
    }

    pub(super) fn axle(self, s: &mut Stage, half_width: f32, z: f32, p: &Pose, d: Detail) {
        let steer = if z < 0.0 { p.steer } else { 0.0 };
        let r = self.radius();
        // Keep the outside shoulder inside the collision width at full
        // lock. The track is unchanged until the tread reaches the flare.
        let (sin, cos) = steer.sin_cos();
        let shoulder = self.width() * 0.545 * cos.abs() + r * sin.abs();
        let track = half_width - shoulder.max(self.width() * 0.5 + 0.077);
        metal(s, vec3(0.0, r, z), vec3(track * 2.0, 0.115, 0.116), GRAPHITE);
        for side in SIDES {
            s.joint(vec3(side * track, r, z), ry(steer), |s| {
                self.draw(s, side, p.roll, d);
            });
        }
    }

    pub(super) fn draw(self, s: &mut Stage, side: f32, roll: f32, d: Detail) {
        let (r, w) = (self.radius(), self.width());
        let trail = self == Self::Trail;
        let road = trail || self == Self::Sport;
        let rim = if trail { 0xD6A465 } else { ALLOY };
        // A stepped tyre carcass gives the bottom a flat contact patch
        // through a full revolution. Only the raised shoulders rotate.
        let wall = sk(Skin::Carbon);
        let tread = sk(Skin::Tread);
        let faces = crate::render::actors::faces([wall, wall, tread, tread, tread, tread]);
        for (width, height, depth) in [(0.96, 2.0, 0.54), (0.98, 1.53, 1.31), (1.0, 0.69, 1.90)] {
            s.push(O, vec3(w * width, r * height, r * depth), faces, rgb(0x373947), Vec4::new(0.0, 0.0, 1.0, 1.0), WHOLE);
        }
        let face = side * w * 0.5;
        let hub = vec3(face, 0.0, 0.0);
        if d.far {
            part(s, hub, vec3(0.10 * w, r, r), rim);
            return;
        }

        let bore = if trail { r * 0.50 } else { r * 0.63 };
        // Four chords form an octagon. Offset the faces slightly so the
        // recessed brake disc and the rim never compete for the same pixel.
        for i in 0..4 {
            s.joint(hub, rx(i as f32 * PI * 0.25), |s| {
                let bevel = i as f32 * 0.005;
                metal(s, O, vec3(w * (0.067 + bevel), 1.86 * bore, 0.77 * bore), rim);
                carbon(s, Vec3::X * (face * 0.064), vec3(w * (0.042 + bevel), 1.51 * bore, 0.625 * bore), GRAPHITE);
            });
        }
        if d.near && self == Self::Sport {
            part(s, vec3(face * 1.094, 0.0, -0.51 * bore), vec3(0.014, 0.147, 0.064), 0xFF6337);
        }

        s.joint(O, rx(roll), |s| {
            if d.near {
                let count = if road { 12 } else { 8 };
                for i in 0..count {
                    let offset = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let lug = if trail { 0.17 } else { 0.105 };
                    let colour = if trail && i % 2 == 0 { 0x505664 } else { 0x383B48 };
                    s.joint(O, rx(i as f32 * TAU / count as f32), |s| {
                        // One of the four chevrons per tread block. Its raised
                        // shoulder and sidewall markings roll with the wheel.
                        let c = vec3(w * offset * 0.036, r * (0.98 - lug * 0.5), 0.0);
                        s.push(c, vec3(w * 1.015, r * lug, r * 0.332), faces, rgb(colour), Vec4::new(0.0, 0.0, 1.0, 0.25), WHOLE);
                        if d.close && road && i % 3 == 0 {
                            part(s, vec3(face * 1.015, r * 0.715, 0.0), vec3(w * 0.052, r * 0.052, r * 0.198), if trail { 0xBCA675 } else { 0x8597AB });
                        }
                    });
                }
            }

            let n = if road && d.near { if trail { 6 } else { 5 } } else { 3 };
            for i in 0..n {
                s.joint(hub, rx(TAU * i as f32 / n as f32), |s| {
                    metal(s, vec3(face * 0.138, bore * 0.423, 0.0), vec3(w * 0.048, bore * 0.759, bore * 0.165), rim);
                    if road && d.close {
                        part(s, vec3(face * 0.188, bore * 0.369, 0.0), vec3(w * 0.044, bore * 0.103, bore * 0.103), INK);
                        if trail {
                            part(s, vec3(face * 0.088, bore * 0.849, 0.0), vec3(0.016, bore * 0.084, bore * 0.093), ALLOY);
                        } else {
                            part(s, vec3(face * 0.166, bore * 0.593, bore * 0.042), vec3(0.012, bore * 0.313, bore * 0.041), ICE);
                        }
                    }
                });
            }
            metal(s, vec3(face * 1.169, 0.0, 0.0), vec3(w * 0.066, bore * 0.51, bore * 0.51), INK);
            if road && d.near {
                enamel(s, vec3(face * 1.237, 0.0, 0.0), vec3(0.015, bore * 0.28, bore * 0.28), AMBER);
            }
        });
    }
}
