//! A pair of trip hammers in place of pincers. The heads roll about
//! their shafts on the backswing, presenting the broad hot faces on impact.
use super::*;

pub(super) const SHOE: u32 = 0xFFDE74;
const PAD: Vec3 = vec3(0.0, 1.426, -0.947);
const SIZE: Vec3 = vec3(1.056, 1.064, 0.159);

impl Kiln<'_> {
    pub(super) fn arm(&self, s: &mut Stage, shoulder: Vec3, side: f32) {
        let p = self.p;
        let hit = self.hit;
        let raise = self.raise;
        let free = 1.0 - hit - raise;
        let at = |x, y, z| vec3(x * side, y, z);
        let sway = self.gait.drive * side;
        let swing = 0.487 + 0.134 * sway - 0.063 * self.draft;
        let arc = swing * free - (0.472 + 0.159 * side) * raise + FRAC_PI_2 * hit;
        let spread = (0.536 + 0.119 * p.recoil - 0.113 * side) * free + 0.126 * raise;
        let roll = (1.016 + 0.097 * side + 0.12 * self.draft) * free + 0.914 * raise;
        let turn = ry(side * 0.597 * hit) * rz(-side * spread) * rx(-arc) * ry(-side * roll);
        let rest = at(2.613 + 0.072 * self.gait.sway, 2.096 + 0.078 * sway + 0.057 * side, -1.374 - 0.282 * sway);
        let high = at(2.829, 3.654 + 0.125 * side, -0.617 + 0.179 * side);
        // Compute contact from the actual local strike plate. This is
        // independent of stance, body roll and the other arm's timing.
        let up = turn.inverse() * Vec3::Y;
        let clearance = 0.5 * up.abs().dot(SIZE) - up.dot(PAD);
        let down = at(2.292, SIZE.z * 0.5 - PAD.z, -2.251);
        let mut axle = rest * free + high * raise + down * hit;
        // Allow for rounding when the stage converts the rotation to rows.
        axle.y = axle.y.max(clearance + 2.0 * f32::EPSILON);
        let elbow = shoulder.lerp(axle, 0.489) + at(0.516 + 0.134 * raise, 0.179 - 0.552 * raise, 0.507 - 0.344 * hit);
        self.linkage(s, shoulder, elbow, axle, side);
        s.joint(axle, turn, |s| self.mallet(s));
        if !self.far {
            // The outer tether goes slack when the head drops.
            let pin = elbow + at(0.316, 0.0, 0.018);
            let loop_end = axle + turn * vec3(0.0, 0.749, 0.0);
            self.chain(s, pin, loop_end, side);
        }
    }

    fn linkage(&self, s: &mut Stage, shoulder: Vec3, elbow: Vec3, axle: Vec3, side: f32) {
        FORGED.limb(s, shoulder, elbow, 0.512, 0.639, OXIDE);
        FORGED.limb(s, elbow, axle, 0.466, 0.462, IRON);
        block(s, elbow, vec3(0.659, 0.681, 0.744), STEEL);
        if !self.far {
            FORGED.limb(s, shoulder.lerp(elbow, 0.196), shoulder.lerp(elbow, 0.728), 0.656, 0.71, GLAZE);
            FORGED.limb(s, elbow.lerp(axle, 0.272), elbow.lerp(axle, 0.659), 0.527, 0.519, COPPER);
            s.joint(elbow + Vec3::X * (side * 0.299), rx(PI * 0.25), |s| {
                block(s, O, vec3(0.218, 0.539, 0.539), BRONZE);
                block(s, Vec3::X * (side * 0.1), vec3(0.147, 0.368, 0.368), IRON);
                if self.near {
                    lit(s, Vec3::X * (side * 0.173), vec3(0.105, 0.213, 0.213), LAVA, self.heat);
                }
            });
            if self.near {
                let piston = Vec3::Y * 0.302;
                let start = shoulder + piston;
                let end = elbow + piston;
                FORGED.limb(s, start.lerp(end, 0.021), end, 0.168, 0.168, BRONZE);
                FORGED.limb(s, start, start.lerp(end, 0.477), 0.226, 0.219, IRON);
            }
        }
        // The standing trunnion and the revolving collar share an axle.
        block(s, axle, vec3(0.612, 0.644, 0.716), IRON);
        if self.near {
            block(s, axle + vec3(side * 0.301, 0.0, 0.0), vec3(0.131, 0.431, 0.416), BRONZE);
            block(s, axle + Vec3::NEG_Z * 0.351, vec3(0.519, 0.524, 0.078), GLAZE);
            s.joint(axle + Vec3::NEG_Z * 0.391, rz(PI * 0.25), |s| {
                block(s, O, vec3(0.314, 0.314, 0.095), SOOT);
                lit(s, Vec3::NEG_Z * 0.042, vec3(0.176, 0.176, 0.082), BRONZE, self.heat * 0.717);
            });
        }
    }

    fn mallet(&self, s: &mut Stage) {
        let heat = self.heat + 0.297 * self.hit;
        block(s, Vec3::Y * 0.628, vec3(0.349, 1.838, 0.357), STEEL);
        block(s, Vec3::Y * 0.689, vec3(0.431, 0.479, 0.444), COPPER);
        if self.near {
            block(s, Vec3::Y * 0.438, vec3(0.468, 0.14, 0.49), BRONZE);
            block(s, Vec3::Y * 0.841, vec3(0.51, 0.122, 0.518), BRONZE);
        }
        let hub = Vec3::Y * PAD.y;
        block(s, hub, vec3(1.085, 1.042, 1.31), BRONZE);
        block(s, hub + Vec3::Z * 0.653, vec3(0.861, 0.816, 0.344), OXIDE);
        block(s, hub - Vec3::Z * 0.748, vec3(1.172, 1.183, 0.329), COPPER);
        FORGED.hot(s, PAD, SIZE, SHOE, 0.151 + 0.729 * heat);
        block(s, hub, vec3(1.131, 1.116, 0.511), if self.far { GLAZE } else { IRON });
        if !self.far {
            // Emerald cheeks and diamond-shaped caps on both sides.
            block(s, hub, vec3(1.184, 1.139, 0.297), GLAZE);
            s.joint(hub, rx(PI * 0.25), |s| {
                if self.near { block(s, O, vec3(1.223, 0.537, 0.537), OXIDE); }
                block(s, O, vec3(1.272, 0.382, 0.382), BRONZE);
                lit(s, O, vec3(1.327, 0.232, 0.232), MINT, 0.448 + self.raise * 0.461);
            });
            if self.near {
                block(s, hub + Vec3::Z * 0.813, vec3(0.699, 0.671, 0.181), BRONZE);
                block(s, hub + Vec3::Z * 0.885, vec3(0.501, 0.486, 0.105), IRON);
                // The four black keys holding the incandescent shoe
                // stop just short of its flat striking surface.
                for x in [-0.379, 0.379] {
                    for y in [-0.362, 0.362] {
                        block(s, PAD + vec3(x, y, 0.021), vec3(0.389, 0.372, 0.16), OXIDE);
                    }
                }
                for i in [-1.0, 1.0] {
                    block(s, hub + Vec3::Z * (i * 0.534), vec3(1.143, 1.107, 0.107), GOLD);
                    lit(s, hub + vec3(0.0, i * 0.359, -0.706), vec3(1.193, 0.092, 0.284), HONEY, heat);
                }
            }
        }
    }

    fn chain(&self, s: &mut Stage, pin: Vec3, end: Vec3, side: f32) {
        let n = if self.near { 8 } else { 4 };
        let sag = vec3(side * (0.389 + 0.31 * self.hit), -0.656 - 0.343 * self.hit, 0.114 * self.gait.drive);
        let mut prev = pin;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let next = pin.lerp(end, t) + sag * (4.0 * t * (1.0 - t));
            let axis = next - prev;
            let link = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
            let odd = i % 2 == 1;
            s.joint(prev.lerp(next, 0.5), link, |s| {
                let len = axis.length() + 0.049;
                if odd {
                    block(s, O, vec3(0.19, len, 0.121), IRON);
                } else {
                    lit(s, O, vec3(0.117, len, 0.179), COPPER, self.heat * 0.697);
                }
            });
            prev = next;
        }
    }
}
