//! Mounts use the same local datum as the simulation. The socket remains
//! attached to the vehicle during recoil, including the shallow bumper guns.
use super::*;

pub(super) const SEEKER: u32 = 0x78E5FA;

pub(super) fn cannon(s: &mut Stage, kind: VehicleKind, side: f32, p: &Pose, d: Detail) {
    let muzzle = cannon_port(kind, side);
    let aircraft = kind.aircraft();
    let kick = p.firing * if aircraft { 0.085 } else { 0.012 };
    s.joint(muzzle, Quat::IDENTITY, |s| {
        if aircraft {
            metal(s, vec3(0.0, 0.0, 0.548), vec3(0.192, 0.191, 0.478), GRAPHITE);
            carbon(s, vec3(0.0, 0.0, 0.191 + kick), vec3(0.094, 0.09, 0.382), INK);
            if d.near {
                metal(s, vec3(0.0, 0.0, 0.071 + kick), vec3(0.125, 0.119, 0.076), STEEL);
                metal(s, vec3(0.0, 0.0, 0.312 + kick), vec3(0.137, 0.131, 0.059), ALLOY);
            }
            if d.close {
                for z in [0.14, 0.195, 0.25] {
                    metal(s, vec3(0.0, 0.0, z + kick), vec3(0.105, 0.107, 0.021), STEEL);
                }
            }
        } else {
            carbon(s, vec3(0.0, 0.0, 0.064), vec3(0.305, 0.173, 0.094), INK);
            if d.close {
                for x in SIDES {
                    vent(s, vec3(x * 0.108, 0.0, 0.019), vec3(0.058, 0.123, 0.011));
                }
            }
        }
        if !d.far {
            metal(s, vec3(0.0, 0.0, 0.018 + kick), vec3(0.112, 0.111, 0.036), ALLOY);
            part(s, vec3(0.0, 0.0, 0.001 + kick), vec3(0.073, 0.073, 0.009), 0x0A1021);
        }
        let f = p.firing;
        if f > 0.0 {
            let centre = vec3(0.0, 0.0, kick - 0.189 * f);
            lamp(s, centre, vec3(0.137, 0.134, 0.387) * f, 0xFFF9B2, 1.0);
            lamp(s, centre - Vec3::Z * (0.25 * f), vec3(0.072, 0.071, 0.264) * f, AMBER, 1.0);
            if !d.far {
                s.joint(centre, rz(PI * 0.25 + 0.6 * f), |s| {
                    for size in [vec3(0.39, 0.048, 0.092), vec3(0.048, 0.39, 0.092)] {
                        lamp(s, O, size * f, 0xFFAC42, 0.94);
                    }
                });
            }
        }
    });
}

/// Separate lips around a recessed bore leave a visible gap around the
/// rocket, with its seeker at the launch datum and its collar further in.
pub(super) fn tube(s: &mut Stage, c: Vec3, width: f32, d: Detail) {
    metal(s, c + Vec3::Z * 0.079, vec3(width, width, 0.067), STEEL);
    part(s, c + Vec3::Z * 0.047, vec3(width * 0.83, width * 0.83, 0.013), 0x080E1C);
    if d.close {
        for side in SIDES {
            let offset = width * side * 0.437;
            metal(s, c + vec3(offset, 0.0, 0.041), vec3(width * 0.151, width * 0.774, 0.056), ALLOY);
            metal(s, c + vec3(0.0, offset, 0.046), vec3(width * 0.79, width * 0.143, 0.059), ALLOY);
        }
        part(s, c + Vec3::Z * 0.039, vec3(width * 0.516, width * 0.516, 0.03), 0xFFF0CB);
    }
    if d.near {
        enamel(s, c + Vec3::Z * 0.027, vec3(width * 0.389, width * 0.389, 0.034), 0xFF6536);
        lens(s, c + Vec3::Z * 0.008, vec3(width * 0.209, width * 0.209, 0.016), SEEKER, 0.41);
    }
}
