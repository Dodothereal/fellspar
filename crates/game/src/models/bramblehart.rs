//! A spotted woodland hart. The hooves and the reach of the muzzle are
//! measured from the ground, independent of the roll of the rib cage.
use super::{Gait, O, Pose, Skin, Stage, Vec2, Vec3, close, ease, limb, pulse, rgb, rx, ry, rz, sk, vec3};

const STRIDE: f32 = 1.52;
const NECK: f32 = 0.82;
const HOOF: u32 = 0x34252A;
const NOSE: u32 = 0x281E25;

struct Hart<'a> {
    p: &'a Pose,
    gait: Gait,
    run: f32,
    breath: f32,
    graze: f32,
    coat: u32,
    near: bool,
    far: bool,
}

pub(super) fn draw(s: &mut Stage, p: &Pose) {
    let hart = Hart {
        p,
        gait: Gait::new(p, STRIDE, 0.53),
        run: ease((p.pace - 0.44) * 2.0),
        breath: (p.age * 2.1).sin(),
        graze: p.rest() * pulse(p.age % 11.7 - 3.2, 1.35, 3.82, 4.77),
        coat: rgb([0xDA874A, 0xC67546, 0xE69957, 0xBB673D][(p.seed >> 6 & 3) as usize]),
        near: close(s),
        far: s.distance_squared() >= 60.0 * 60.0,
    };
    let g = &hart.gait;
    let catch = 4.0 * p.air * (1.0 - p.air);
    let height = 0.902 + hart.breath * 0.007 + g.rise * 0.065 - 0.036 * hart.graze - 0.064 * catch;
    let center = vec3(-0.022 * g.sway, height, 0.052 * p.recoil - 0.023 * hart.graze);
    let pitch = p.pitch * p.air * 0.8 - 0.082 * hart.graze + 0.069 * p.recoil + g.drive * 0.021;
    let back = rz(0.038 * g.sway) * rx(pitch);

    for (side, phase) in [(-1.0, 0.0), (1.0, 0.5)] {
        let shoulder = center + back * vec3(0.132 * side, 0.032, -0.386);
        let hip = center + back * vec3(0.133 * side, 0.049, 0.377);
        hart.leg(s, shoulder, vec3(0.15 * side, 0.11, -0.412), phase);
        hart.leg(s, hip, vec3(0.158 * side, 0.11, 0.435), phase + 0.50);
    }
    s.joint(center, back, |s| hart.body(s));
    hart.neck(s, center + back * vec3(0.0, 0.119, -0.43));
}

impl Hart<'_> {
    fn leg(&self, s: &mut Stage, hip: Vec3, rest: Vec3, phase: f32) {
        let p = self.p;
        let fore = rest.z < 0.0;
        // Reverse the lead on a retreat. Only advance the return swing
        // as the walk gathers into diagonal pairs in a fast trot.
        let lead = if fore { 0.0 } else if p.track == Vec2::ZERO { 1.0 } else { p.track.y };
        let advance = (0.06 - 0.15 * self.run) * lead;
        let (mut step, toe) = self.gait.timed_foot(phase + 0.10 * lead, 0.135 + 0.085 * self.run, advance);
        // A sharp turn can leave the ground moving almost straight across
        // the body. Keep each hoof on its own side until the torso catches up.
        let side = rest.x.signum();
        step.x = (side * step.x).clamp(-0.094, 0.287) * side;
        let climb = p.pitch * 4.0;
        let leap = if fore {
            vec3(0.0, 0.185 + 0.09 * climb, 0.205 * climb - 0.042)
        } else {
            vec3(0.0, 0.162 - 0.039 * climb, 0.196 * climb + 0.067)
        };
        let ankle = rest + step + leap * p.air;

        // Elbow behind the chest, stifle forward under the flank. The
        // carpus folds forwards and the hock backwards as the leg shortens.
        let axis = hip - ankle;
        let aft = vec3(0.0, -axis.z, axis.y).normalize();
        let fold = ankle.y - rest.y;
        let elbow = hip.lerp(ankle, 0.34) + aft * if fore { 0.053 } else { -0.122 - fold * 0.22 };
        let knee = hip.lerp(ankle, 0.64) + aft * if fore { -0.016 - fold * 0.69 } else { 0.092 + fold * 0.30 };
        let fur = sk(Skin::Pelt);
        let plain = sk(Skin::Plain);
        let sock = rgb(0x56332B);
        limb(s, hip, elbow + (elbow - hip) * 0.09, if fore { 0.119 } else { 0.142 }, if fore { 0.151 } else { 0.217 }, fur, self.coat);
        limb(s, elbow, knee + (knee - elbow) * 0.06, 0.082, if fore { 0.088 } else { 0.101 }, fur, rgb(0xBA6B3C));
        limb(s, knee, ankle, 0.055, 0.061, fur, sock);
        if self.near {
            s.cube(knee, vec3(0.079, 0.082, 0.085), fur, rgb(0x865037));
        }
        s.joint(ankle, rx(1.13 * toe - p.air * (0.32 + 0.39 * climb)), |s| {
            let hoof = rgb(HOOF);
            if self.far {
                s.cube(vec3(0.0, -0.049, -0.023), vec3(0.085, 0.122, 0.127), plain, hoof);
                return;
            }
            s.cube(vec3(0.0, -0.021, 0.0), vec3(0.069, 0.083, 0.071), fur, sock);
            if self.near {
                for x in [-0.022, 0.022] {
                    s.joint(vec3(x, -0.077, -0.023), ry(-x * 2.6), |s| s.cube(O, vec3(0.041, 0.066, 0.127), plain, hoof));
                }
            } else {
                s.cube(vec3(0.0, -0.077, -0.023), vec3(0.085, 0.066, 0.127), plain, hoof);
            }
        });
    }

    fn body(&self, s: &mut Stage) {
        let fur = sk(Skin::Pelt);
        let pale = rgb(0xFFE4AD);
        let line = rgb(0x75402D);
        let rib = 0.389 + self.breath * 0.009;
        s.cube(vec3(0.0, 0.025, -0.017), vec3(rib, 0.347, 0.94), fur, self.coat);
        s.cube(vec3(0.0, -0.003, -0.329), vec3(0.414, 0.444, 0.416), fur, self.coat);
        s.cube(vec3(0.0, 0.031, 0.36), vec3(0.429, 0.389, 0.397), fur, self.coat);
        if !self.far {
            s.cube(vec3(0.0, -0.155, -0.046), vec3(0.358, 0.121, 0.637), fur, pale);
            s.cube(vec3(0.0, -0.012, 0.531), vec3(0.338, 0.261, 0.086), sk(Skin::Fluff), pale);
        }
        if self.near {
            // Saddle, dark dorsal stripe, then two broken rows of light
            // spots. Each mark passes through to both sides of the coat.
            s.cube(vec3(0.0, 0.201, 0.008), vec3(0.302, 0.065, 0.99), fur, rgb(0xA25637));
            s.cube(vec3(0.0, 0.229, 0.018), vec3(0.078, 0.028, 1.012), fur, line);
            let slant = rx(0.59);
            for (z, y, size) in [
                (-0.278, 0.135, 0.042), (-0.172, 0.09, 0.051), (-0.068, 0.113, 0.039), (0.04, 0.128, 0.058),
                (0.128, 0.104, 0.043), (0.242, 0.121, 0.059), (0.352, 0.098, 0.046), (0.441, 0.069, 0.034),
                (-0.022, 0.025, 0.036), (0.094, 0.021, 0.041), (0.292, 0.008, 0.048), (0.403, -0.024, 0.036),
            ] {
                let width = if z < -0.12 { 0.414 } else if z > 0.16 { 0.429 } else { rib };
                s.joint(vec3(0.0, y, z), slant, |s| s.cube(O, vec3(width + 0.009, size, size * 0.8), sk(Skin::Plain), pale));
            }
        }
        // Expose the white underside as a flag when the herd bolts.
        let twitch = pulse(self.p.age % 4.73 - 1.2, 0.14, 0.19, 0.49);
        let lift = self.run.max(self.p.air).max(self.p.recoil);
        let swish = 0.13 * self.gait.drive + 0.48 * twitch;
        s.joint(vec3(0.0, 0.144, 0.525), ry(swish) * rx(1.09 - 1.93 * lift - 0.47 * twitch), |s| {
            s.cube(vec3(0.0, 0.005, 0.098), vec3(0.108, 0.089, 0.232), fur, line);
            s.cube(vec3(0.0, -0.033, 0.126), vec3(0.096, 0.063, 0.222), sk(Skin::Fluff), pale);
        });
    }

    fn neck(&self, s: &mut Stage, root: Vec3) {
        let p = self.p;
        let browse = self.graze;
        let nibble = if browse > 0.0 { (p.age * 8.5).sin() } else { 0.0 };
        let listen = p.attention + p.rest() * pulse(p.age % 11.7 - 8.05, 0.28, 1.63, 2.48);
        let look = (p.age * 0.84).sin() * (0.18 * p.rest() + 0.025) * (1.0 - 0.65 * browse) + 0.14 * listen;
        // Pivot the entire neck. Solve for a low bite at full extension
        // so breathing and a shift of weight don't bury the nose.
        let mut tilt = -0.46 - 0.29 * self.run - self.gait.rise * 0.086 + 0.1 * listen + 0.14 * p.recoil;
        if browse > 0.0 {
            let low = -((0.407 + 0.012 * nibble - root.y) / NECK).clamp(-1.0, 1.0).acos();
            tilt += (low - tilt) * browse;
        }
        let neck = ry(look * 0.37) * rx(tilt);
        let fur = sk(Skin::Pelt);
        // Reverse the arch while browsing. The halves bend equally about
        // the centreline so that the poll still meets the back of the skull.
        let arch = 0.19 - 0.32 * browse;
        s.joint(root, neck * rx(-arch), |s| {
            s.cube(vec3(0.0, 0.154, 0.0), vec3(0.304, 0.516, 0.326), fur, self.coat);
            if self.near {
                s.cube(vec3(0.0, 0.28, -0.149), vec3(0.114, 0.248, 0.059), sk(Skin::Fluff), rgb(0xEDBF84));
                s.cube(vec3(0.0, 0.141, 0.147), vec3(0.197, 0.389, 0.108), fur, rgb(0xA95F37));
            }
        });
        let skull = root + neck * Vec3::Y * NECK;
        s.joint(skull, neck * rx(arch), |s| {
            s.cube(vec3(0.0, -0.218, 0.0), vec3(0.218, 0.481, 0.242), fur, self.coat);
            s.cube(vec3(0.0, -0.234, -0.108), vec3(0.158, 0.357, 0.067), sk(Skin::Fluff), rgb(0xFFDEAA));
            if self.near {
                s.cube(vec3(0.0, -0.238, 0.119), vec3(0.098, 0.434, 0.067), fur, rgb(0x874732));
            }
        });
        let nod = -0.16 + 0.029 * self.breath - 0.066 * self.gait.rise + 0.16 * listen + 0.21 * p.recoil;
        let turn = ry(look) * rx(nod + (-1.02 - nod) * browse + p.pitch * p.air * 0.7);
        s.joint(skull, turn, |s| self.head(s, listen, nibble));
    }

    fn head(&self, s: &mut Stage, listen: f32, nibble: f32) {
        let p = self.p;
        let fur = sk(Skin::Pelt);
        let plain = sk(Skin::Plain);
        let pale = rgb(0xFFE4AD);
        let ink = rgb(NOSE);
        s.cube(vec3(0.0, 0.009, -0.028), vec3(0.259, 0.25, 0.286), fur, self.coat);
        s.joint(vec3(0.0, 0.012, -0.127), rx(-0.27), |s| {
            s.cube(vec3(0.0, -0.012, -0.077), vec3(0.177, 0.139, 0.211), fur, self.coat);
        });
        if !self.far {
            s.cube(vec3(0.0, -0.076, -0.284), vec3(0.166, 0.094, 0.118), fur, pale);
        }
        s.cube(vec3(0.0, -0.065, -0.334), vec3(0.132, 0.069, 0.065), plain, ink);
        let blink = pulse(p.age % 3.83 - 1.6, 0.063, 0.082, 0.18).max(p.recoil);
        if self.near {
            let chew = self.graze * (nibble + 1.0);
            s.joint(vec3(0.0, -0.091, -0.085), rx(-0.067 - 0.061 * chew), |s| {
                s.cube(vec3(0.0, -0.016, -0.107), vec3(0.131, 0.055, 0.237), fur, pale);
            });
            s.joint(vec3(0.0, 0.063, -0.169), rz(std::f32::consts::FRAC_PI_4), |s| s.cube(O, vec3(0.059, 0.059, 0.018), fur, pale));
        }
        for side in [-1.0, 1.0] {
            if !self.far {
                let eye = vec3(side * 0.117, 0.029, -0.158);
                s.joint(eye, ry(-side * 0.56), |s| {
                    s.cube(O, vec3(0.049, 0.062 - 0.053 * blink, 0.077), plain, rgb(0x221820));
                    if self.near {
                        s.cube(vec3(0.0, 0.048, 0.004), vec3(0.046, 0.024, 0.083), fur, pale);
                        s.cube(vec3(-0.002 * side, -0.046, 0.018), vec3(0.048, 0.025, 0.074), fur, rgb(0x925135));
                        if blink < 0.55 {
                            s.cube(vec3(side * 0.024, 0.011, -0.032), Vec3::splat(0.016), plain, !0);
                        }
                    }
                });
            }
            // Each ear swivels on its own, then both prick at a sound.
            let flick = pulse((p.age + side + 1.0) % 4.31 - 1.0, 0.09, 0.15, 0.42);
            let sweep = 0.35 + 0.45 * self.run + 0.3 * p.recoil + 0.44 * flick - 0.39 * listen;
            let spread = 1.07 + 0.26 * flick + 0.28 * self.run - 0.18 * listen;
            s.joint(vec3(side * 0.105, 0.047, 0.061), ry(-side * sweep) * rz(-side * spread), |s| {
                s.cube(vec3(0.0, 0.093, 0.0), vec3(0.113, 0.209, 0.057), fur, rgb(0x8B4734));
                if self.near {
                    s.cube(vec3(0.0, 0.102, -0.023), vec3(0.072, 0.146, 0.033), sk(Skin::Fluff), rgb(0xFFC796));
                    s.cube(vec3(0.0, 0.206, 0.0), vec3(0.063, 0.054, 0.041), fur, rgb(0x55302B));
                }
            });
            self.antler(s, side);
        }
    }

    fn antler(&self, s: &mut Stage, side: f32) {
        let branch = |s: &mut Stage, base: Vec3, tip: Vec3, width, tint| {
            // Bury each new tine a little way into the parent beam.
            limb(s, tip, base - (tip - base).normalize() * (width * 0.32), width, width, sk(Skin::Plain), rgb(tint));
        };
        let at = |x, y, z| vec3(x * side, y, z);
        let burr = at(0.113, 0.201, 0.012);
        let fork = at(0.368, 0.436, 0.166);
        let beam = if self.far { burr.lerp(fork, 0.55) } else { at(0.262, 0.316, 0.112) };
        let honey = 0xCF9658;
        let ivory = 0xFFE1A6;
        branch(s, at(0.072, 0.105, 0.0), burr, 0.064, 0x74412C);
        if self.far {
            branch(s, burr, fork, 0.055, honey);
        } else {
            branch(s, burr, beam, 0.058, 0x9E6038);
            branch(s, beam, fork, 0.049, honey);
            branch(s, burr, at(0.153, 0.388, -0.173), 0.038, honey);
        }
        branch(s, fork, at(0.402, 0.668, 0.096), 0.035, ivory);
        branch(s, beam, at(0.203, 0.576, -0.055), 0.038, ivory);
        if self.near {
            branch(s, fork, at(0.303, 0.561, 0.297), 0.03, ivory);
            branch(s, at(0.069, 0.119, 0.0), at(0.091, 0.153, 0.006), 0.084, 0x58372B);
            // One bramble caught in a fork, on a stable side per animal.
            if (side > 0.0) == (self.p.seed & 1 == 0) {
                s.joint(beam, rz(-side * 1.24) * rx(-0.61), |s| {
                    s.cube(vec3(0.0, 0.043, 0.0), vec3(0.064, 0.114, 0.032), sk(Skin::Pelt), rgb(0x9AC346));
                });
                s.joint(beam, rz(side * 1.22) * rx(-0.25), |s| {
                    s.cube(vec3(0.0, 0.046, 0.0), vec3(0.056, 0.107, 0.029), sk(Skin::Pelt), rgb(0x699941));
                });
                s.cube(beam + at(0.019, -0.026, -0.026), Vec3::splat(0.055), sk(Skin::Plain), rgb(0xDC3454));
                s.cube(beam + at(-0.021, -0.051, -0.008), Vec3::splat(0.044), sk(Skin::Plain), rgb(0x9D2349));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::actors::Actor;
    use glam::Mat4;

    fn bottom(a: &Actor) -> f32 {
        let y = a.rows[1];
        y.w - 0.5 * y.truncate().abs().element_sum()
    }

    #[test]
    fn grazing_reaches_the_grass_at_every_detail_level() {
        let mut s = Stage::default();
        let mut count = usize::MAX;
        for distance in [3.0, 40.0, 80.0] {
            let root = Mat4::from_translation(Vec3::NEG_Z * distance);
            s.at = root;
            let mut height = 0.0f32;
            for i in 0..234 {
                let age = i as f32 * 0.05;
                s.clear();
                draw(&mut s, &Pose { age, ..Default::default() });
                assert_eq!(s.at, root);
                for a in &s.list {
                    let [x, y, _] = a.rows;
                    assert!(x.w.abs() + 0.5 * x.truncate().abs().element_sum() <= 0.5);
                    height = height.max(y.w + 0.5 * y.truncate().abs().element_sum());
                    if a.tint == rgb(HOOF) {
                        assert!(bottom(a).abs() < 1e-5);
                    } else {
                        assert!(bottom(a) > 0.0);
                    }
                }
                if (4.6..7.0).contains(&age) {
                    let nose = s.list.iter().find(|a| a.tint == rgb(NOSE)).unwrap();
                    assert!((0.01..0.065).contains(&bottom(nose)));
                }
            }
            assert!((2.42..2.49).contains(&height));
            assert!(s.list.len() < count);
            count = s.list.len();
        }
    }

    #[test]
    fn supporting_diagonal_stays_planted_through_acceleration_and_retreat() {
        let mut s = Stage::default();
        for track in [Vec2::Y, Vec2::NEG_Y] {
            let mut planted = None;
            for i in 0..=24 {
                let t = i as f32 / 24.0;
                let stride = STRIDE * (0.22 + t * 0.09);
                s.clear();
                s.at = Mat4::from_translation(Vec3::NEG_Z * stride * track.y);
                draw(&mut s, &Pose { stride, track, pace: 0.38 + t * 0.62, ..Default::default() });
                let toes: Vec<_> = s.list.iter().filter(|a| a.tint == rgb(HOOF) && bottom(a).abs() < 1e-5).map(|a| a.rows[2].w).collect();
                assert_eq!(toes.len(), 4);
                let anchors = planted.get_or_insert_with(|| toes.clone());
                assert!(toes.iter().zip(anchors.iter()).all(|(z, anchor)| (z - anchor).abs() < 1e-5));
            }
        }
    }
}
