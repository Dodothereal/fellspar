//! Low, open targa. Twin ivory stripes run past the roll hoop
//! onto the engine cover. The tail foil doubles as an air brake.
use super::*;
use wheel::Tyre;

const RED: u32 = 0xCA4A43;
const CHERRY: u32 = 0x8F303B;
const CORAL: u32 = 0xDF6853;
const CREAM: u32 = 0xF1E0BD;
/// Centre and width, either side of the badge.
const STRIPES: [(f32, f32); 2] = [(-0.137, 0.149), (0.137, 0.149)];

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    // Narrow the pan between the tyres. The full-width sections stop
    // either side of the wheel wells instead of swallowing the wheels.
    carbon(s, vec3(0.0, 0.275, 0.0), vec3(1.13, 0.21, 4.02), INK);
    enamel(s, vec3(0.0, 0.414, 0.0), vec3(1.88, 0.42, 1.86), CHERRY);
    carbon(s, vec3(0.0, 0.627, 0.04), vec3(1.76, 0.125, 1.82), GRAPHITE);
    for z in [-1.32, 1.32] {
        Tyre::Sport.axle(s, VehicleKind::Roadster.size().x as f32 * 0.5, z, p, d);
        enamel(s, vec3(0.0, 0.575, z), vec3(1.17, 0.423, 1.053), RED);
        for x in SIDES {
            enamel(s, vec3(0.81 * x, 0.787, z), vec3(0.49, 0.104, 0.987), RED);
            enamel(s, vec3(0.843 * x, 0.841, z), vec3(0.359, 0.079, 0.708), CORAL);
            if !d.far {
                for edge in SIDES {
                    enamel(s, vec3(0.843 * x, 0.703, z + edge * 0.397), vec3(0.373, 0.144, 0.199), RED);
                }
            }
        }
    }

    nose(s, p, d);
    cabin(s, p, d);
    tail(s, p, d);
}

fn nose(s: &mut Stage, p: &Pose, d: Detail) {
    enamel(s, vec3(0.0, 0.466, -1.945), vec3(1.92, 0.487, 0.383), RED);
    carbon(s, vec3(0.0, 0.208, -1.969), vec3(1.994, 0.092, 0.462), INK);
    vent(s, vec3(0.0, 0.414, -2.131), vec3(0.976, 0.237, 0.09));
    enamel(s, vec3(0.0, 0.721, -1.939), vec3(1.381, 0.094, 0.342), CORAL);
    enamel(s, vec3(0.0, 0.79, -1.233), vec3(1.367, 0.092, 1.085), RED);
    enamel(s, vec3(0.0, 0.829, -0.835), vec3(1.629, 0.10, 0.41), CHERRY);
    for (x, w) in STRIPES {
        part(s, vec3(x, 0.842, -1.405), vec3(w, 0.018, 0.746), CREAM);
        part(s, vec3(x, 0.774, -1.937), vec3(w, 0.017, 0.341), CREAM);
        if d.near {
            part(s, vec3(x, 0.629, -2.138), vec3(w, 0.169, 0.015), CREAM);
        }
    }
    for x in SIDES {
        launcher(s, x, d);
        armament::cannon(s, VehicleKind::Roadster, x, p, d);
        carbon(s, vec3(x * 0.729, 0.624, -2.101), vec3(0.455, 0.164, 0.133), INK);
        lens(s, vec3(x * 0.724, 0.653, -2.17), vec3(0.362, 0.061, 0.031), ICE, if p.occupied { 0.93 } else { 0.25 });
        if !d.far {
            lens(s, vec3(x * 0.864, 0.589, -2.173), vec3(0.085, 0.078, 0.024), ICE, 0.42);
            lens(s, vec3(x * 0.963, 0.582, -1.952), vec3(0.035, 0.047, 0.164), AMBER, 0.34);
        }
        if d.near {
            vent(s, vec3(x * 0.515, 0.835, -1.274), vec3(0.175, 0.014, 0.279));
            for z in [-1.363, -1.273, -1.183] {
                carbon(s, vec3(0.515 * x, 0.845, z), vec3(0.181, 0.019, 0.031), GRAPHITE);
            }
        }
    }
    if d.near {
        for x in -2..=2 {
            carbon(s, vec3(x as f32 * 0.17, 0.407, -2.178), vec3(0.026, 0.208, 0.019), GRAPHITE);
        }
        s.joint(vec3(0.0, 0.636, -2.143), rz(PI * 0.25), |s| part(s, O, vec3(0.074, 0.074, 0.023), AMBER));
    }
}

// Two low single launchers faired into the tops of the fenders. The
// nose of the rocket sits proud of the bezel even with the ignition off.
fn launcher(s: &mut Stage, x: f32, d: Detail) {
    s.joint(launch_port(VehicleKind::Roadster, x), Quat::IDENTITY, |s| {
        enamel(s, vec3(0.0, -0.164, 0.284), vec3(0.287, 0.207, 0.411), CHERRY);
        carbon(s, vec3(0.0, -0.036, 0.539), vec3(0.293, 0.174, 0.944), GRAPHITE);
        enamel(s, vec3(0.0, 0.042, 0.558), vec3(0.257, 0.137, 0.861), RED);
        if d.far {
            return;
        }
        carbon(s, vec3(0.0, 0.0, 0.096), vec3(0.252, 0.231, 0.086), INK);
        armament::tube(s, O, 0.184, d);
        enamel(s, vec3(0.0, 0.006, 1.032), vec3(0.231, 0.159, 0.143), CORAL);
        part(s, vec3(0.0, 0.11, 0.583), vec3(0.053, 0.018, 0.79), CREAM);
        if d.close {
            for z in [0.219, 0.84] {
                metal(s, vec3(0.0, 0.0, z), vec3(0.305, 0.244, 0.046), STEEL);
                part(s, vec3(x * 0.152, -0.003, z), Vec3::splat(0.021), ALLOY);
            }
            vent(s, vec3(0.0, 0.005, 1.101), vec3(0.153, 0.105, 0.014));
            decal(s, vec3(x * 0.149, -0.034, 0.379), ry(x * FRAC_PI_2), vec2(0.189, 0.067), Skin::Chevron);
            lens(s, vec3(x * 0.148, -0.021, 0.708), vec3(0.013, 0.031, 0.085), ICE, 0.41);
        }
    });
}

fn cabin(s: &mut Stage, p: &Pose, d: Detail) {
    // The top of the windscreen and the padded rear hoop frame an open roof.
    s.joint(vec3(0.0, 1.115, -0.535), rx(0.815), |s| {
        glass(s, O, vec3(1.50, 0.747, 0.028));
        if d.close {
            carbon(s, vec3(0.0, -0.329, 0.0), vec3(1.517, 0.041, 0.062), INK);
            bar(s, vec3(-0.299, -0.319, -0.026), vec3(0.269, -0.226, -0.027), 0.022, GRAPHITE);
            carbon(s, vec3(0.0, 0.319, 0.061), vec3(0.029, 0.096, 0.075), INK);
            metal(s, vec3(0.0, 0.279, 0.104), vec3(0.247, 0.069, 0.037), 0xA7CFDD);
        }
        carbon(s, vec3(0.0, 0.376, 0.0), vec3(1.641, 0.074, 0.092), INK);
        for x in SIDES {
            enamel(s, vec3(0.775 * x, 0.0, 0.0), vec3(0.083, 0.751, 0.088), RED);
        }
    });
    enamel(s, vec3(0.0, 1.398, 0.571), vec3(1.614, 0.104, 0.213), RED);
    carbon(s, vec3(0.0, 0.907, 0.685), vec3(1.569, 0.219, 0.221), GRAPHITE);
    if !d.far {
        // A split rear screen. One low pane would stretch the glints flat.
        for x in SIDES {
            glass(s, vec3(x * 0.357, 1.181, 0.636), vec3(0.714, 0.354, 0.03));
        }
        if d.near {
            dashboard(s, vec3(0.0, 0.921, -0.358), p, d);
        }
    }

    for x in SIDES {
        enamel(s, vec3(x * 0.741, 1.113, 0.571), vec3(0.127, 0.515, 0.191), RED);
        enamel(s, vec3(x * 0.907, 0.613, 0.0), vec3(0.196, 0.491, 1.846), RED);
        carbon(s, vec3(x * 0.91, 0.283, 0.0), vec3(0.251, 0.154, 1.833), INK);
        part(s, vec3(x * 1.005, 0.398, -0.09), vec3(0.029, 0.063, 1.606), CREAM);
        enamel(s, vec3(x * 0.862, 0.876, -0.078), vec3(0.144, 0.051, 1.57), CHERRY);
        if !d.far {
            seat(s, vec3(x * 0.36, 0.64, 0.089), CHERRY, x < 0.0 && p.occupied, p, d);
            bar(s, vec3(x * 0.735, 1.354, 0.608), vec3(x * 0.818, 0.924, 1.208), 0.129, CHERRY);
            carbon(s, vec3(x * 0.927, 0.933, -0.542), vec3(0.175, 0.09, 0.066), INK);
            enamel(s, vec3(x * 1.017, 0.987, -0.563), vec3(0.166, 0.108, 0.149), CORAL);
            s.joint(vec3(x * 1.006, 0.581, 0.631), rx(0.366), |s| {
                vent(s, O, vec3(0.035, 0.292, 0.243));
                if d.near {
                    for z in [-0.061, 0.028] {
                        metal(s, vec3(x * 0.02, 0.0, z), vec3(0.032, 0.272, 0.025), STEEL);
                    }
                }
            });
        }
        if d.near {
            metal(s, vec3(x * 1.022, 0.99, -0.486), vec3(0.129, 0.069, 0.02), 0xA9E1E9);
            enamel(s, vec3(x * 1.009, 0.784, 0.271), vec3(0.031, 0.036, 0.185), CHERRY);
            door(s, x, d);
        }
    }
}

fn door(s: &mut Stage, x: f32, d: Detail) {
    // Mirrored panels, upright number on either side.
    s.joint(vec3(1.008 * x, 0.636, -0.198), ry(x * FRAC_PI_2), |s| {
        part(s, O, vec3(0.336, 0.294, 0.017), CHERRY);
        part(s, vec3(0.0, 0.0, 0.01), vec3(0.309, 0.265, 0.014), CREAM);
        part(s, vec3(0.0, 0.077, 0.018), vec3(0.172, 0.038, 0.014), INK);
        s.joint(vec3(0.024, -0.011, 0.019), rz(-0.505), |s| part(s, O, vec3(0.047, 0.193, 0.016), INK));
    });
    if d.close {
        for z in [-0.472, 0.079] {
            for i in 0..4 {
                let y = if i % 2 == 0 { 0.607 } else { 0.66 };
                part(s, vec3(1.009 * x, y, z + 0.053 * (i as f32 - 1.5)), vec3(0.017, 0.054, 0.054), CREAM);
            }
        }
        for z in [-0.771, 0.391] {
            part(s, vec3(x * 1.006, 0.644, z), vec3(0.009, 0.428, 0.021), CHERRY);
        }
        carbon(s, vec3(x * 1.007, 0.857, -0.152), vec3(0.024, 0.027, 1.318), GRAPHITE);
        metal(s, vec3(x * 1.026, 0.791, 0.267), vec3(0.016, 0.019, 0.142), ALLOY);
        part(s, vec3(x * 1.033, 0.298, -0.09), vec3(0.013, 0.022, 1.594), RED);
        decal(s, vec3(1.01 * x, 0.665, -0.675), ry(x * FRAC_PI_2), vec2(0.166, 0.177), Skin::Roundel);
    }
}

fn tail(s: &mut Stage, p: &Pose, d: Detail) {
    enamel(s, vec3(0.0, 0.572, 1.935), vec3(1.95, 0.601, 0.374), CHERRY);
    enamel(s, vec3(0.0, 0.868, 1.432), vec3(1.779, 0.133, 1.329), RED);
    for (x, w) in STRIPES {
        part(s, vec3(x, 0.938, 1.444), vec3(w, 0.017, 1.29), CREAM);
    }
    carbon(s, vec3(0.0, 0.684, 2.118), vec3(1.871, 0.186, 0.065), INK);
    carbon(s, vec3(0.0, 0.304, 2.02), vec3(1.786, 0.17, 0.359), GRAPHITE);
    let lift = if p.brake { 1.0 } else { p.power * 0.45 };
    for x in SIDES {
        brake_light(s, vec3(x * 0.624, 0.713, 2.153), vec3(0.543, 0.065, 0.03), p.brake);
        carbon(s, vec3(x * 0.638, 0.999, 1.891), vec3(0.066, 0.154 + 0.104 * lift, 0.132), INK);
        metal(s, vec3(x * 0.676, 0.388, 2.135), vec3(0.274, 0.139, 0.126), ALLOY);
        lens(s, vec3(x * 0.676, 0.388, 2.195), vec3(0.208, 0.083, 0.01), if p.power > 0.7 { 0xFA7C3A } else { INK }, p.power * p.power * 0.57);
        if !d.far {
            brake_light(s, vec3(x * 0.745, 0.642, 2.151), vec3(0.302, 0.04, 0.029), p.brake);
            vent(s, vec3(x * 0.581, 0.934, 1.329), vec3(0.314, 0.017, 0.576));
            for z in [1.124, 1.26, 1.396, 1.532] {
                carbon(s, vec3(x * 0.581, 0.942, z), vec3(0.282, 0.032, 0.073), GRAPHITE);
            }
        }
        if d.near {
            if d.close {
                for u in [0.452, 0.561, 0.67, 0.779] {
                    part(s, vec3(x * u, 0.716, 2.166), vec3(0.017, 0.076, 0.012), CHERRY);
                }
                metal(s, vec3(x * 0.676, 0.388, 2.196), vec3(0.02, 0.118, 0.009), ALLOY);
                vent(s, vec3(x * 0.372, 0.51, 2.121), vec3(0.23, 0.102, 0.022));
                part(s, vec3(x * 0.95, 0.531, 1.947), vec3(0.074, 0.049, 0.212), AMBER);
            }
            for u in [0.153, 0.368] {
                carbon(s, vec3(x * u, 0.267, 2.032), vec3(0.041, 0.164, 0.334), INK);
            }
        }
    }
    if !d.far {
        plate(s, vec3(0.0, 0.516, 2.128), CREAM, d);
        decal(s, vec3(0.0, 0.682, 2.154), Quat::IDENTITY, vec2(0.253, 0.238), Skin::Roundel);
        brake_light(s, vec3(0.0, 1.393, 0.681), vec3(0.654, 0.034, 0.027), p.brake);
    }
    s.joint(vec3(0.0, 1.082 + 0.052 * lift, 1.894), rx(-0.075 - 0.51 * lift), |s| {
        carbon(s, O, vec3(1.86, 0.065, 0.228), INK);
        for x in SIDES {
            enamel(s, vec3(0.93 * x, 0.018, 0.0), vec3(0.057, 0.104, 0.27), CORAL);
        }
    });
}
