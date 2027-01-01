//! A twin-turbine scout with a glazed nose, high tail boom, fixed skids
//! and a four-blade main rotor. The mast is aft of the cabin centre.
use super::*;

const SEA: u32 = 0x327D7A;
const MINT: u32 = 0x60AF97;
const DEEP: u32 = 0x254D5E;
const FOAM: u32 = 0xDFEADB;
const ORANGE: u32 = 0xFF6732;
const MAST: Vec3 = vec3(0.0, 3.17, -0.92);

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    // Layered keel, floor, cabin bulkhead and aft equipment bay.
    carbon(s, vec3(0.0, 0.694, -1.361), vec3(1.307, 0.389, 3.354), GRAPHITE);
    airframe(s, vec3(0.0, 0.848, -1.242), vec3(1.793, 0.496, 3.947), DEEP);
    airframe(s, vec3(0.0, 1.073, -1.382), vec3(1.924, 0.401, 3.643), SEA);
    airframe(s, vec3(0.0, 1.579, -0.67), vec3(1.84, 0.949, 2.094), DEEP);
    airframe(s, vec3(0.0, 1.544, 0.407), vec3(1.532, 1.189, 0.984), SEA);
    airframe(s, vec3(0.0, 1.534, 0.903), vec3(1.113, 0.899, 0.603), MINT);
    airframe(s, vec3(0.0, 2.139, -0.997), vec3(1.926, 0.243, 2.777), SEA);
    airframe(s, vec3(0.0, 2.351, -0.724), vec3(1.265, 0.372, 1.931), DEEP);
    for x in SIDES {
        skid(s, x, d);
        equipment(s, x, p, d);
    }
    cockpit(s, p, d);
    tail(s, p, d);
    rotor(s, p, d);
}

fn skid(s: &mut Stage, x: f32, d: Detail) {
    let u = x * 1.074;
    carbon(s, vec3(u, 0.068, -0.741), vec3(0.142, 0.136, 3.611), GRAPHITE);
    bar(s, vec3(u, 0.068, -2.539), vec3(u, 0.283, -3.008), 0.132, GRAPHITE);
    airframe(s, vec3(u, 0.296, -3.044), vec3(0.14, 0.13, 0.161), ORANGE);
    for z in [-2.143, 0.282] {
        bar(s, vec3(u, 0.092, z), vec3(x * 0.641, 0.736, z), 0.117, STEEL);
        if !d.far {
            carbon(s, vec3(u, 0.125, z), vec3(0.183, 0.105, 0.239), INK);
            part(s, vec3(u, 0.149, z), vec3(0.189, 0.057, 0.107), AMBER);
        }
    }
    if d.near {
        // Milled step with raised grip bars, clear of the two clamps.
        metal(s, vec3(u, 0.166, -0.955), vec3(0.223, 0.039, 1.193), STEEL);
        for z in [-1.335, -1.145, -0.955, -0.765, -0.575] {
            part(s, vec3(u, 0.19, z), vec3(0.187, 0.019, 0.063), INK);
        }
        for z in [-1.482, -0.428] {
            carbon(s, vec3(u, 0.138, z), vec3(0.167, 0.071, 0.122), INK);
        }
    }
}

fn cockpit(s: &mut Stage, p: &Pose, d: Detail) {
    airframe(s, vec3(0.0, 1.065, -3.225), vec3(1.417, 0.411, 0.528), MINT);
    airframe(s, vec3(0.0, 1.162, -3.473), vec3(1.102, 0.27, 0.285), SEA);
    airframe(s, vec3(0.0, 1.32, -3.094), vec3(1.752, 0.183, 0.477), DEEP);
    airframe(s, vec3(0.0, 2.094, -2.41), vec3(1.724, 0.213, 0.748), MINT);
    airframe(s, vec3(0.0, 2.022, -2.757), vec3(1.786, 0.105, 0.221), DEEP);

    if d.near {
        airframe(s, vec3(0.0, 1.312, -2.791), vec3(1.441, 0.185, 0.443), DEEP);
    }
    armament::cannon(s, VehicleKind::Kestrel, 0.0, p, d);
    // Chin sensor and gimballed searchlight.
    s.joint(vec3(0.0, 0.636, -3.282), ry(0.48 * p.steer) * rx(-0.102), |s| {
        carbon(s, O, vec3(0.498, 0.375, 0.448), GRAPHITE);
        carbon(s, vec3(0.0, 0.0, -0.217), vec3(0.369, 0.231, 0.116), INK);
        if d.close {
            for x in SIDES {
                metal(s, vec3(x * 0.249, 0.0, 0.024), vec3(0.056, 0.222, 0.159), STEEL);
                part(s, vec3(x * 0.278, 0.0, 0.024), vec3(0.015, 0.105, 0.104), ORANGE);
            }
        }
        lens(s, vec3(0.0, 0.0, -0.265), vec3(0.238, 0.15, 0.072), ICE, if p.occupied { 0.98 } else { 0.18 });
    });
    s.joint(vec3(0.0, 1.672, -3.027), rx(0.706), |s| {
        glass(s, O, vec3(1.577, 0.926, 0.033));
        for x in [-1.0, 0.0, 1.0] {
            airframe(s, vec3(0.804 * x, 0.0, 0.0), vec3(0.077, 0.951, 0.089), DEEP);
        }
        part(s, vec3(0.0, 0.385, 0.0), vec3(1.652, 0.129, 0.062), 0x327791);
        if d.near {
            for x in SIDES {
                bar(s, vec3(0.717 * x, -0.372, -0.037), vec3(0.227 * x, -0.245, -0.037), 0.033, INK);
            }
        }
    });

    for x in SIDES {
        let u = x * 0.39;
        airframe(s, vec3(x * 0.872, 1.443, -2.296), vec3(0.134, 0.253, 1.401), SEA);
        part(s, vec3(x * 0.87, 1.746, -1.757), vec3(0.115, 0.75, 0.156), FOAM);
        glass(s, vec3(x * 0.866, 1.764, -2.276), vec3(0.039, 0.515, 0.954));
        carbon(s, vec3(x * 0.869, 1.789, -2.738), vec3(0.059, 0.479, 0.048), DEEP);
        bar(s, vec3(x * 0.858, 1.436, -2.989), vec3(x * 0.85, 2.068, -2.716), 0.065, DEEP);
        part(s, vec3(x * 0.954, 1.264, -2.383), vec3(0.058, 0.11, 1.344), FOAM);
        if d.close {
            carbon(s, vec3(x * 0.897, 1.566, -2.332), vec3(0.049, 0.042, 0.939), GRAPHITE);
            metal(s, vec3(x * 0.931, 1.433, -2.665), vec3(0.052, 0.086, 0.109), STEEL);
            for z in [-2.939, -2.743, -2.547] {
                metal(s, vec3(x * 0.963, 1.122, z), Vec3::splat(0.038), ALLOY);
            }
            vent(s, vec3(x * 0.957, 1.082, -2.315), vec3(0.029, 0.156, 0.285));
            lens(s, vec3(x * 0.466, 1.17, -3.612), vec3(0.087, 0.086, 0.032), ICE, 0.49);
        }
        if d.far {
            continue;
        }
        seat(s, vec3(u, 1.281, -2.054), ORANGE, x < 0.0 && p.occupied, p, d);
        if d.near {
            flight::panel(s, vec3(u, 1.443, -2.65));
            carbon(s, vec3(x * 0.967, 1.39, -1.98), vec3(0.082, 0.05, 0.221), INK);
            airframe(s, vec3(x * 0.51, 1.277, -3.59), vec3(0.161, 0.068, 0.076), ORANGE);
        }
    }
}

fn equipment(s: &mut Stage, x: f32, p: &Pose, d: Detail) {
    // Sliding door with inset quarter window and a vertical rescue stripe.
    airframe(s, vec3(x * 0.944, 1.545, -0.996), vec3(0.094, 0.947, 1.286), SEA);
    carbon(s, vec3(x * 0.991, 1.761, -1.027), vec3(0.048, 0.438, 0.874), INK);
    part(s, vec3(x * 1.013, 1.766, -1.027), vec3(0.032, 0.356, 0.776), 0x2B5475);
    part(s, vec3(x * 0.987, 1.265, -1.039), vec3(0.05, 0.112, 1.353), FOAM);
    airframe(s, vec3(x * 0.918, 1.55, -0.156), vec3(0.114, 1.047, 0.336), ORANGE);
    if !d.far {
        glass(s, vec3(x * 1.033, 1.768, -1.027), vec3(0.013, 0.354, 0.773));
        airframe(s, vec3(x * 0.986, 1.982, -0.96), vec3(0.084, 0.059, 1.447), DEEP);
        carbon(s, vec3(x * 1.021, 1.469, -0.618), vec3(0.087, 0.058, 0.267), INK);
    }
    if d.close {
        for z in [-1.629, -0.365] {
            part(s, vec3(x * 0.989, 1.643, z), vec3(0.022, 0.652, 0.031), DEEP);
            metal(s, vec3(x * 1.024, 1.991, z), Vec3::splat(0.066), ALLOY);
        }
        part(s, vec3(x * 1.041, 1.766, -1.024), vec3(0.023, 0.374, 0.038), DEEP);
        part(s, vec3(x * 0.986, 1.58, -0.167), vec3(0.025, 0.437, 0.087), FOAM);
        part(s, vec3(x * 0.987, 1.579, -0.167), vec3(0.028, 0.084, 0.279), FOAM);
        vent(s, vec3(x * 0.919, 1.597, 0.185), vec3(0.037, 0.375, 0.237));
        metal(s, vec3(x * 0.776, 1.592, 0.684), vec3(0.049, 0.412, 0.329), DEEP);
        for y in [1.476, 1.592, 1.708] {
            part(s, vec3(x * 0.803, y, 0.685), vec3(0.036, 0.037, 0.24), MINT);
        }
    }
    // Turbine intakes face forward, hot ducts exhaust over the boom.
    airframe(s, vec3(0.646 * x, 2.323, -0.654), vec3(0.531, 0.436, 1.796), MINT);
    airframe(s, vec3(0.651 * x, 2.318, -1.553), vec3(0.425, 0.327, 0.113), DEEP);
    vent(s, vec3(0.654 * x, 2.318, -1.601), vec3(0.348, 0.231, 0.069));
    s.joint(vec3(x * 0.626, 2.326, 0.255), ry(x * 0.252) * rx(-0.156), |s| {
        metal(s, O, vec3(0.384, 0.356, 0.518), STEEL);
        carbon(s, vec3(0.0, 0.0, 0.271), vec3(0.343, 0.319, 0.223), GRAPHITE);
        if d.close {
            metal(s, vec3(0.0, 0.0, 0.319), vec3(0.386, 0.361, 0.051), ALLOY);
            for x in SIDES {
                metal(s, vec3(0.171 * x, 0.0, 0.343), vec3(0.039, 0.141, 0.116), STEEL);
            }
        }
        lens(s, vec3(0.0, 0.0, 0.389), vec3(0.271, 0.245, 0.038), if p.power > 0.34 { 0xF57C32 } else { INK }, p.power * 0.72);
    });
    if d.near {
        enamel(s, vec3(0.917 * x, 2.336, -1.062), vec3(0.034, 0.279, 0.626), DEEP);
        decal(s, vec3(0.936 * x, 2.336, -1.062), ry(x * FRAC_PI_2), vec2(0.526, 0.431), Skin::Roundel);
        if d.close {
            vent(s, vec3(0.651 * x, 2.542, -0.37), vec3(0.381, 0.027, 0.734));
            for z in [-1.214, -0.956] {
                metal(s, vec3(0.651 * x, 2.539, z), vec3(0.316, 0.036, 0.077), DEEP);
            }
        }
        for z in [-0.498, -0.358, -0.218, -0.078] {
            airframe(s, vec3(x * 0.921, 2.326, z), vec3(0.044, 0.23, 0.069), DEEP);
        }
        for y in [2.251, 2.342] {
            metal(s, vec3(0.652 * x, y, -1.638), vec3(0.33, 0.026, 0.021), STEEL);
        }
    }
    // Stub wing, outboard navigation light and stacked twin-cell pod.
    airframe(s, vec3(x * 1.17, 1.143, -1.261), vec3(0.631, 0.145, 0.81), DEEP);
    flight::nav(s, vec3(1.457 * x, 1.216, -1.547), x);
    s.joint(launch_port(VehicleKind::Kestrel, x), Quat::IDENTITY, |s| {
        carbon(s, vec3(0.0, -0.088, 0.81), vec3(0.361, 0.407, 1.454), GRAPHITE);
        carbon(s, vec3(0.0, -0.084, 0.111), vec3(0.389, 0.396, 0.092), INK);
        enamel(s, vec3(0.0, -0.088, 0.233), vec3(0.399, 0.429, 0.091), ORANGE);
        if d.far {
            return;
        }
        armament::tube(s, O, 0.153, d);
        armament::tube(s, vec3(0.0, -0.18, 0.0), 0.153, d);
        metal(s, vec3(0.0, -0.086, 1.451), vec3(0.398, 0.416, 0.097), STEEL);
        vent(s, vec3(0.0, -0.086, 1.538), vec3(0.309, 0.33, 0.063));
        if d.near {
            airframe(s, vec3(x * 0.179, -0.111, 0.818), vec3(0.029, 0.284, 1.121), DEEP);
            for z in [0.902, 1.051, 1.2] {
                metal(s, vec3(x * 0.194, -0.103, z), vec3(0.011, 0.168, 0.062), STEEL);
            }
            decal(s, vec3(x * 0.196, -0.109, 0.551), ry(x * FRAC_PI_2), vec2(0.291, 0.136), Skin::Chevron);
        }
        if d.close {
            for dx in SIDES {
                vent(s, vec3(dx * 0.142, -0.087, 0.061), vec3(0.047, 0.305, 0.028));
                for y in [0.068, -0.242] {
                    metal(s, vec3(dx * 0.146, y, 0.049), Vec3::splat(0.029), ALLOY);
                }
            }
            for z in [0.488, 1.013] {
                metal(s, vec3(0.0, 0.156, z), vec3(0.27, 0.049, 0.086), STEEL);
            }
        }
    });
}

fn tail(s: &mut Stage, p: &Pose, d: Detail) {
    airframe(s, vec3(0.0, 1.582, 1.355), vec3(0.811, 0.664, 1.115), SEA);
    airframe(s, vec3(0.0, 1.666, 2.234), vec3(0.557, 0.486, 1.248), MINT);
    airframe(s, vec3(0.0, 1.741, 3.092), vec3(0.357, 0.352, 1.029), DEEP);
    airframe(s, vec3(0.0, 1.839, 3.531), vec3(0.247, 0.661, 0.538), SEA);
    airframe(s, vec3(0.0, 2.241, 3.357), vec3(0.211, 0.598, 0.727), SEA);
    airframe(s, vec3(0.0, 2.644, 3.396), vec3(0.157, 0.416, 0.531), ORANGE);
    part(s, vec3(0.0, 2.892, 3.446), vec3(0.158, 0.124, 0.446), FOAM);
    lens(s, vec3(0.0, 2.994, 3.57), vec3(0.119, 0.09, 0.158), 0xFF3825, 0.74);
    airframe(s, vec3(0.0, 1.894, 2.306), vec3(1.503, 0.097, 0.422), DEEP);
    if !d.far {
        for x in SIDES {
            airframe(s, vec3(0.69 * x, 1.913, 2.328), vec3(0.133, 0.107, 0.423), ORANGE);
            part(s, vec3(0.411 * x, 1.576, 1.512), vec3(0.037, 0.123, 0.768), FOAM);
        }
        if d.close {
            for x in SIDES {
                airframe(s, vec3(x * 0.413, 1.586, 1.48), vec3(0.043, 0.339, 0.52), DEEP);
                decal(s, vec3(x * 0.437, 1.586, 1.48), ry(x * FRAC_PI_2), vec2(0.476, 0.456), Skin::Roundel);
                decal(s, vec3(x * 0.108, 2.353, 3.389), ry(x * FRAC_PI_2), vec2(0.471, 0.148), Skin::Chevron);
            }
            metal(s, vec3(0.0, 1.935, 1.358), vec3(0.219, 0.071, 0.944), STEEL);
            carbon(s, vec3(0.0, 1.956, 1.371), vec3(0.109, 0.063, 0.869), INK);
        }
        for z in [2.137, 2.509] {
            part(s, vec3(0.0, 1.668, z), vec3(0.572, 0.498, 0.132), FOAM);
        }
    }

    metal(s, vec3(0.237, 2.367, 3.181), vec3(0.624, 0.152, 0.162), STEEL);
    // Whole-number drive ratio keeps the tail phase continuous when the
    // main shaft angle wraps. Both rotors clear the tailplane.
    s.joint(vec3(0.506, 2.367, 3.181), rx(-4.0 * p.rotor), |s| {
        for i in 0..3 {
            s.joint(O, rx(i as f32 * TAU / 3.0), |s| {
                carbon(s, vec3(0.0, 0.27, 0.0), vec3(0.058, 0.543, 0.111), INK);
                airframe(s, vec3(0.0, 0.573, 0.0), vec3(0.061, 0.081, 0.116), ORANGE);
            });
        }
        part(s, O, vec3(0.152, 0.154, 0.157), FOAM);
        if d.close {
            metal(s, vec3(0.079, 0.0, 0.0), vec3(0.038, 0.102, 0.099), STEEL);
        }
    });
}

fn rotor(s: &mut Stage, p: &Pose, d: Detail) {
    airframe(s, vec3(0.0, 2.598, MAST.z), vec3(0.747, 0.221, 0.718), SEA);
    metal(s, vec3(0.0, 2.893, MAST.z), vec3(0.198, 0.514, 0.191), STEEL);
    carbon(s, vec3(0.0, 2.946, MAST.z), vec3(0.458, 0.103, 0.433), GRAPHITE);
    if !d.far {
        for x in SIDES {
            bar(s, vec3(0.327 * x, 2.534, MAST.z), vec3(0.108 * x, 2.978, MAST.z), 0.069, ALLOY);
        }
    }
    if d.close {
        metal(s, vec3(0.0, 2.748, MAST.z), vec3(0.433, 0.097, 0.401), STEEL);
        metal(s, vec3(0.0, 2.995, MAST.z), vec3(0.315, 0.064, 0.315), ALLOY);
    }
    s.joint(MAST, ry(p.rotor), |s| {
        for i in 0..4 {
            s.joint(O, ry(i as f32 * FRAC_PI_2), |s| {
                metal(s, vec3(0.407, 0.0, 0.0), vec3(0.527, 0.12, 0.163), STEEL);
                if !d.far {
                    bar(s, vec3(0.163, -0.184, 0.094), vec3(0.387, -0.031, 0.094), 0.044, ALLOY);
                }
                if d.close {
                    carbon(s, vec3(0.397, 0.0, 0.0), vec3(0.167, 0.148, 0.224), GRAPHITE);
                    metal(s, vec3(0.393, 0.071, 0.0), vec3(0.097, 0.051, 0.096), ALLOY);
                    enamel(s, vec3(0.656, 0.0, 0.0), vec3(0.123, 0.126, 0.242), ORANGE);
                }
                // Vary collective without changing the horizontal sweep.
                s.joint(O, rx(0.048 + 0.205 * p.power), |s| {
                    carbon(s, vec3(2.314, 0.0, 0.0), vec3(3.553, 0.073, 0.227), INK);
                    airframe(s, vec3(4.186, 0.0, 0.0), vec3(0.224, 0.075, 0.226), ORANGE);
                    if !d.far {
                        part(s, vec3(3.977, 0.0, 0.0), vec3(0.138, 0.086, 0.231), FOAM);
                        carbon(s, vec3(2.338, 0.0, -0.106), vec3(3.134, 0.067, 0.048), GRAPHITE);
                    }
                });
            });
        }
        carbon(s, O, vec3(0.359, 0.168, 0.357), GRAPHITE);
        airframe(s, vec3(0.0, 0.089, 0.0), vec3(0.229, 0.082, 0.231), ORANGE);
    });
}
