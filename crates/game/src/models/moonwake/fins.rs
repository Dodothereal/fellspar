//! The stroke travels down the length of each fin. Every detail level
//! integrates the same lengths, so a change of distance never moves a tip.
use super::*;

pub(super) const FIN_TIP: u32 = 0xFFE9A2;
pub(super) const FLUKE_TIP: u32 = 0xCEFBFF;

impl Whale<'_> {
    pub(super) fn pectoral(&self, s: &mut Stage, root: Vec3, side: f32) {
        const SPAN: f32 = 0.687;
        // Front edge, chord and thickness. Small white knobs along the
        // scalloped leading edge are a humpback's tubercles.
        const FOIL: [(f32, f32, f32); 8] = [
            (-0.674, 1.342, 0.596), (-0.744, 1.583, 0.486),
            (-0.796, 1.817, 0.405), (-0.722, 1.857, 0.362),
            (-0.563, 1.636, 0.308), (-0.363, 1.352, 0.264),
            (-0.147, 0.992, 0.198), (0.117, 0.601, 0.139),
        ];
        let pace = self.p.pace.min(1.0);
        let beat = self.beat + 0.123 * side;
        let mut hinge = root;
        let floor = -(root.y - 0.319) / (FOIL.len() as f32 * SPAN);
        for (i, (front, chord, thick)) in FOIL.into_iter().enumerate() {
            let u = (i as f32 + 0.5) / FOIL.len() as f32;
            let wave = (beat - 2.71 * u).sin();
            let stroke = (0.142 + 0.273 * u) * wave * (1.0 - 0.69 * self.wind);
            let bend = 0.076 + (u - 0.5) * 0.281 + self.roll * side + stroke
                + 0.551 * self.wind - 0.319 * self.dive + 0.371 * self.release
                + 0.142 * self.p.recoil + 0.163 * self.p.fury * u;
            let sweep = 0.216 + 0.411 * u + 0.104 * pace + 0.537 * self.dive - 0.117 * self.wind;
            let feather = 0.139 * (beat - u * 2.93).cos() + self.pitch * (1.0 - u) + 0.119 * self.wind;
            let turn = ry(-side * sweep) * rz(side * bend.clamp(floor, 0.879)) * rx(feather);
            s.joint(hinge, turn, |s| {
                let x = side * SPAN * 0.5;
                let mid = front + chord * 0.5;
                let tint = match i {
                    0 | 1 => self.back,
                    2 | 3 => self.flank,
                    4 | 5 => self.violet,
                    6 => self.fire,
                    _ => FIN_TIP,
                };
                let skin = vec3(SPAN + 0.097, thick, chord);
                if i < 6 {
                    block(s, vec3(x, 0.0, mid), skin, tint);
                } else {
                    lit(s, vec3(x, 0.0, mid), skin, tint, 0.201 + 0.478 * self.wind);
                }
                let light = 0.409 + 0.204 * wave + 0.313 * self.call;
                if self.near {
                    let edge = if i < 6 { self.ice } else { SNOW };
                    lit(s, vec3(x, -0.269 * thick, front + 0.036), vec3(0.682, thick * 0.413, 0.157), edge, light);
                } else if matches!(i, 1 | 3 | 5) {
                    // Combine the glowing leading edge and the pale
                    // underside of two neighbouring sections.
                    let size = vec3(1.267, thick * 0.433, chord * 0.816);
                    let at = vec3(x - side * 0.253, -thick * 0.4, front + size.z * 0.5 - 0.043);
                    lit(s, at, size, self.belly, light * 0.45);
                }
                if self.near && i < 7 {
                    block(s, vec3(x, -thick * 0.417, mid + 0.058), vec3(SPAN + 0.028, thick * 0.43, chord * 0.803), self.belly);
                    let spot = 0.097 + 0.04 * (3.0 * u).sin();
                    block(s, vec3(x - side * 0.147, 0.234 * thick, front - 0.036), vec3(spot, thick * 0.56 + 0.07, spot), SNOW);
                    s.joint(vec3(x, 0.0, mid + 0.018), ry(PI * 0.25), |s| {
                        lit(s, O, vec3(0.192, thick + 0.134, 0.192), if i % 3 == 0 { GOLD } else { SNOW }, light);
                    });
                }
            });
            hinge += turn * (Vec3::X * (side * SPAN));
        }
    }

    pub(super) fn tail(&self, s: &mut Stage, root: Vec3) {
        // The narrow wrist trails the hips by nearly a full beat. Segment
        // angles are absolute tangents, avoiding accumulated spin on turns.
        let mut hinge = root;
        let mut rudder = 0.0;
        let mut lift = 0.0;
        let mut twist = 0.0;
        const STOCK: [(f32, f32, f32); 5] = [
            (3.112, 2.165, 0.781), (2.479, 1.817, 0.779), (1.794, 1.372, 0.752),
            (1.108, 0.948, 0.696), (0.739, 0.639, 0.664),
        ];
        for (i, (width, height, span)) in STOCK.into_iter().enumerate() {
            let u = (i as f32 + 0.5) / STOCK.len() as f32;
            let phase = self.beat - 4.971 * u;
            let stroke = (0.185 + 0.356 * u) * phase.sin();
            lift = self.pitch * (1.0 - u) - 0.157 + stroke + 0.109 * self.wind
                - 0.259 * self.dive + 0.106 * self.release;
            rudder = 0.248 * u * (phase * 0.749 + 0.512).cos() + 0.208 * self.p.track.x * u;
            twist = self.roll + u * (0.374 * phase.cos() + 0.234 * self.p.recoil);
            // A rolled section also drops its outside corner. Reserve
            // clearance for that edge before advancing to the next joint.
            let depth = height * 0.523 + 0.5 * width * twist.sin().abs();
            lift = lift.min(((hinge.y - depth - 0.063) / (span + 0.158)).max(0.0));
            let turn = ry(rudder) * rx(lift) * rz(twist);
            s.joint(hinge, turn, |s| {
                let z = span * 0.5;
                let stripe = if i == 4 { GOLD } else { self.belly };
                block(s, Vec3::Z * z, vec3(width, height * 0.857, span + 0.316), if i < 2 { self.flank } else { self.back });
                block(s, vec3(0.0, -0.346 * height, z), vec3(width * 0.814, height * 0.348, span + 0.207), stripe);
                if !self.far {
                    let light = 0.412 + 0.118 * phase.cos() + 0.37 * self.p.fury;
                    lit(s, vec3(0.0, -height * 0.149, z), vec3(width + 0.047, 0.081, span + 0.065), self.ice, light);
                }
                if self.near {
                    let band = height * 0.223;
                    s.joint(vec3(0.0, band, z - 0.112), rx(PI * 0.25), |s| {
                        lit(s, O, vec3(width + 0.081, 0.161, 0.161), LEMON, 0.549);
                    });
                    block(s, vec3(0.0, band + 0.019, z + 0.147), vec3(width + 0.059, 0.078, 0.079), SNOW);
                    block(s, vec3(0.0, 0.407 * height, z), vec3(width * 0.633, height * 0.207, span + 0.179), self.violet);
                }
                // A swept dorsal hook breaks the line of the back.
                if i == 1 {
                    s.joint(vec3(0.0, height * 0.37, z), rx(0.766), |s| {
                        block(s, Vec3::Y * 0.398, vec3(0.406, 0.981, 0.56), DEEP);
                        lit(s, Vec3::Y * 0.947, vec3(0.237, 0.477, 0.274), self.fire, 0.41);
                    });
                }
            });
            hinge += turn * Vec3::Z * span;
        }
        // Near the limits of the stroke the flukes feather level before
        // reversing. The tail remains one unbroken chain through the turn.
        let room = ((hinge.y - 0.393).min(6.6 - hinge.y) * 0.511).clamp(0.0, 1.0);
        let turn = ry(rudder * 0.47) * rx(lift * 0.674 * room) * rz(twist * 0.787 * room);
        s.joint(hinge, turn, |s| self.flukes(s));
    }
}

impl Whale<'_> {
    fn flukes(&self, s: &mut Stage) {
        // Two lobes with a deep central notch. Curve the leading edge
        // forwards first, then sweep the tips aft and up.
        const LOBE: [(f32, f32, f32); 5] = [
            (-0.373, 0.926, 0.419), (-0.256, 1.174, 0.337),
            (-0.029, 1.332, 0.283), (0.353, 1.492, 0.21), (0.902, 1.668, 0.152),
        ];
        block(s, vec3(0.0, 0.0, 0.061), vec3(0.991, 0.476, 0.81), self.flank);
        for side in [-1.0, 1.0] {
            let at = |x, y, z| vec3(x * side, y, z);
            for (j, (front, back, thick)) in LOBE.into_iter().enumerate() {
                let i = j + 1;
                let x = 0.237 + i as f32 * 0.463;
                let rise = 0.013 * (i * i) as f32;
                let tint = match i {
                    0..=2 => self.flank,
                    3 => self.violet,
                    4 => self.fire,
                    _ => FLUKE_TIP,
                };
                let z = (front + back) * 0.5;
                block(s, at(x, rise, z), vec3(0.517, thick, back - front), tint);
                if !self.far {
                    lit(s, at(x, rise, back - 0.098), vec3(0.446, thick + 0.036, 0.245), self.ice, 0.481 + self.call * 0.431);
                }
                if self.near {
                    block(s, at(x, rise - thick * 0.399, z - 0.061), vec3(0.468, thick * 0.459, (back - front) * 0.647), self.belly);
                    s.joint(at(x, rise, z - 0.115), ry(PI * 0.25), |s| {
                        lit(s, O, vec3(0.139, thick + 0.164, 0.139), if i % 2 == 0 { GOLD } else { SNOW }, 0.57);
                    });
                }
            }
        }
    }
}
