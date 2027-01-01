//! Short-bed trail truck. A pale safari roof, pine green belt and copper
//! cab sit above exposed running gear and separate rubber arch extensions.
use super::*;
use wheel::Tyre;

const OCHRE: u32 = 0xCF833B;
const SUN: u32 = 0xE6B056;
const CLAY: u32 = 0xA35734;
const PINE: u32 = 0x254D4F;
const LINEN: u32 = 0xF3E2C3;
const HOOK: u32 = 0xF64B39;

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    carbon(s, vec3(0.0, 0.565, 0.0), vec3(1.198, 0.334, 4.225), INK);
    airframe(s, vec3(0.0, 0.802, 0.0), vec3(1.91, 0.55, 1.796), OCHRE);
    carbon(s, vec3(0.0, 0.993, -0.216), vec3(1.718, 0.162, 1.279), GRAPHITE);
    for z in [-1.483, 1.483] {
        Tyre::Trail.axle(s, VehicleKind::Rover.size().x as f32 * 0.5, z, p, d);
        carbon(s, vec3(0.0, 0.504, z), vec3(0.431, 0.259, 0.274), GRAPHITE);
        for x in SIDES {
            carbon(s, vec3(x * 0.961, 1.074, z), vec3(0.462, 0.119, 1.212), GRAPHITE);
            for edge in SIDES {
                carbon(s, vec3(x * 0.986, 0.941, z + edge * 0.528), vec3(0.386, 0.245, 0.194), GRAPHITE);
                if !d.far {
                    carbon(s, vec3(x * 0.973, 0.745, z + edge * 0.578), vec3(0.351, 0.255, 0.123), INK);
                }
            }
            if d.near {
                carbon(s, vec3(x * 0.951, 0.478, z + 0.584), vec3(0.351, 0.324, 0.06), INK);
                metal(s, vec3(x * 1.19, 1.075, z), vec3(0.02, 0.049, 0.921), STEEL);
                if d.close {
                    for edge in SIDES {
                        metal(s, vec3(x * 1.182, 0.957, z + edge * 0.518), vec3(0.026, 0.046, 0.049), ALLOY);
                    }
                    part(s, vec3(x * 0.952, 0.375, z + 0.616), vec3(0.293, 0.047, 0.016), HOOK);
                }
            }
        }
    }
    bonnet(s, p, d);
    cab(s, p, d);
    bed(s, p, d);
}

fn bonnet(s: &mut Stage, p: &Pose, d: Detail) {
    airframe(s, vec3(0.0, 0.898, -1.516), vec3(1.314, 0.389, 1.242), CLAY);
    airframe(s, vec3(0.0, 1.167, -1.584), vec3(1.902, 0.21, 1.32), OCHRE);
    enamel(s, vec3(0.0, 1.279, -1.554), vec3(1.258, 0.097, 1.285), SUN);
    airframe(s, vec3(0.0, 0.936, -2.104), vec3(1.972, 0.53, 0.224), PINE);
    vent(s, vec3(0.0, 0.92, -2.219), vec3(1.11, 0.344, 0.062));
    carbon(s, vec3(0.0, 0.594, -2.247), vec3(2.162, 0.21, 0.246), GRAPHITE);
    metal(s, vec3(0.0, 0.539, -2.368), vec3(0.676, 0.145, 0.064), STEEL);
    for x in SIDES {
        launcher(s, x, d);
        armament::cannon(s, VehicleKind::Rover, x, p, d);
        let c = vec3(x * 0.761, 0.952, -2.239);
        carbon(s, c, vec3(0.34, 0.346, 0.085), INK);
        lens(s, c - Vec3::Z * 0.051, vec3(0.227, 0.228, 0.049), 0xFFF3BA, if p.occupied { 0.95 } else { 0.22 });
        if !d.far {
            lens(s, vec3(x * 0.991, 0.957, -2.122), vec3(0.054, 0.135, 0.141), AMBER, 0.42);
            metal(s, vec3(x * 0.482, 0.766, -2.311), vec3(0.078, 0.415, 0.101), STEEL);
            if d.close {
                for edge in SIDES {
                    metal(s, c + vec3(0.137 * edge, 0.0, -0.051), vec3(0.019, 0.281, 0.042), STEEL);
                    part(s, c + vec3(0.0, 0.137 * edge, -0.049), vec3(0.284, 0.021, 0.041), STEEL);
                }
                metal(s, vec3(x * 0.969, 0.595, -2.363), vec3(0.147, 0.188, 0.039), GRAPHITE);
                decal(s, vec3(x * 0.969, 0.59, -2.385), ry(PI), vec2(0.127, 0.102), Skin::Chevron);
                metal(s, vec3(x * 0.437, 1.316, -1.152), vec3(0.083, 0.052, 0.154), STEEL);
            }
        }
    }
    if d.far {
        return;
    }
    metal(s, vec3(0.0, 0.967, -2.308), vec3(1.044, 0.074, 0.093), STEEL);
    airframe(s, vec3(0.0, 1.332, -1.444), vec3(0.619, 0.104, 0.519), PINE);
    vent(s, vec3(0.0, 1.339, -1.701), vec3(0.516, 0.052, 0.021));
    if d.close {
        for x in [-0.173, 0.0, 0.173] {
            metal(s, vec3(x, 1.382, -1.444), vec3(0.024, 0.021, 0.402), STEEL);
        }
        part(s, vec3(0.0, 0.97, -2.36), vec3(0.255, 0.139, 0.041), PINE);
        decal(s, vec3(0.0, 0.97, -2.383), ry(PI), vec2(0.219, 0.208), Skin::Roundel);
    }
    if d.near {
        for i in -3..=3 {
            carbon(s, vec3(i as f32 * 0.128, 0.921, -2.251), vec3(0.035, 0.309, 0.047), GRAPHITE);
        }
        // Winch, fairlead, recovery loop and an angled skid plate.
        carbon(s, vec3(0.0, 0.749, -2.308), vec3(0.417, 0.109, 0.117), INK);
        carbon(s, vec3(0.0, 0.54, -2.398), vec3(0.393, 0.044, 0.013), INK);
        part(s, vec3(0.108, 0.491, -2.392), vec3(0.051, 0.119, 0.032), HOOK);
        part(s, vec3(0.155, 0.432, -2.381), vec3(0.137, 0.039, 0.046), HOOK);
        s.joint(vec3(0.0, 0.439, -2.119), rx(-0.88), |s| {
            s.cube(O, vec3(1.016, 0.43, 0.063), Tex::IronPlate as u32, rgb(0xBEC5D2));
        });
    }
}

// Two side-by-side tubes per side. The outer cell is the launch datum.
fn launcher(s: &mut Stage, x: f32, d: Detail) {
    let c = launch_port(VehicleKind::Rover, x);
    s.joint(c - Vec3::X * (0.103 * x), Quat::IDENTITY, |s| {
        carbon(s, vec3(0.0, -0.133, 0.576), vec3(0.412, 0.123, 0.839), INK);
        airframe(s, vec3(0.0, 0.0, 0.603), vec3(0.481, 0.258, 0.961), PINE);
        if d.far {
            return;
        }
        carbon(s, vec3(0.0, 0.0, 0.107), vec3(0.468, 0.244, 0.113), GRAPHITE);
        enamel(s, vec3(0.0, 0.123, 0.582), vec3(0.429, 0.062, 0.861), OCHRE);
        for side in SIDES {
            armament::tube(s, Vec3::X * (0.103 * side), 0.175, d);
        }
        if d.close {
            for z in [0.246, 0.935] {
                metal(s, vec3(0.0, 0.0, z), vec3(0.501, 0.333, 0.068), STEEL);
                metal(s, vec3(0.246 * x, 0.0, z), vec3(0.035, 0.053, 0.049), ALLOY);
            }
            vent(s, vec3(0.0, 0.0, 1.078), vec3(0.382, 0.157, 0.039));
            decal(s, vec3(0.0, 0.157, 0.39), rx(-FRAC_PI_2), vec2(0.336, 0.119), Skin::Chevron);
            vent(s, vec3(x * 0.239, 0.0, 0.697), vec3(0.026, 0.149, 0.291));
            lens(s, vec3(x * 0.242, 0.003, 0.406), vec3(0.023, 0.044, 0.102), AMBER, 0.52);
        }
    });
}

fn cab(s: &mut Stage, p: &Pose, d: Detail) {
    enamel(s, vec3(0.0, 1.929, -0.129), vec3(1.958, 0.106, 1.486), LINEN);
    airframe(s, vec3(0.0, 1.858, -0.123), vec3(1.897, 0.069, 1.419), PINE);
    airframe(s, vec3(0.0, 1.193, 0.491), vec3(1.871, 0.364, 0.123), OCHRE);
    glass(s, vec3(0.0, 1.603, 0.483), vec3(1.726, 0.485, 0.024));
    s.joint(vec3(0.0, 1.558, -0.88), rx(0.339), |s| {
        glass(s, O, vec3(1.687, 0.614, 0.033));
        for x in SIDES {
            airframe(s, vec3(x * 0.86, 0.0, 0.0), vec3(0.103, 0.648, 0.091), OCHRE);
        }
        if d.near {
            for x in SIDES {
                bar(s, vec3(x * 0.39 - 0.197, -0.207, -0.024), vec3(x * 0.39 + 0.207, -0.119, -0.024), 0.026, INK);
            }
        }
    });

    for x in SIDES {
        airframe(s, vec3(0.884 * x, 1.586, 0.431), vec3(0.132, 0.566, 0.216), OCHRE);
        airframe(s, vec3(0.922 * x, 1.015, -0.181), vec3(0.135, 0.622, 1.47), OCHRE);
        airframe(s, vec3(0.985 * x, 1.192, -0.183), vec3(0.04, 0.135, 1.471), PINE);
        carbon(s, vec3(1.026 * x, 0.506, -0.004), vec3(0.23, 0.093, 1.656), INK);
        carbon(s, vec3(0.77 * x, 2.04, -0.12), vec3(0.079, 0.15, 1.264), GRAPHITE);
        if d.far {
            continue;
        }
        seat(s, vec3(x * 0.36, 1.084, -0.027), PINE, x < 0.0 && p.occupied, p, d);
        glass(s, vec3(0.881 * x, 1.575, -0.218), vec3(0.029, 0.507, 1.107));
        carbon(s, vec3(1.01 * x, 1.383, -0.739), vec3(0.243, 0.057, 0.12), GRAPHITE);
        carbon(s, vec3(1.118 * x, 1.474, -0.694), vec3(0.164, 0.208, 0.098), INK);
        metal(s, vec3(1.118 * x, 1.474, -0.641), vec3(0.125, 0.164, 0.029), 0xA7CED6);
        enamel(s, vec3(0.991 * x, 1.197, 0.176), vec3(0.081, 0.052, 0.185), LINEN);
        if d.near {
            enamel(s, vec3(1.006 * x, 1.09, -0.189), vec3(0.029, 0.038, 1.463), LINEN);
            airframe(s, vec3(1.004 * x, 0.857, 0.434), vec3(0.041, 0.441, 0.047), CLAY);
            if d.close {
                door(s, x);
            }
            for y in [0.755, 1.038] {
                metal(s, vec3(1.008 * x, y, -0.784), vec3(0.079, 0.075, 0.142), STEEL);
            }
            for z in [-0.523, 0.0, 0.523] {
                panel(s, vec3(1.045 * x, 0.553, z), vec3(0.163, 0.029, 0.347), Skin::Tread, ALLOY);
            }
        }
    }

    carbon(s, vec3(0.0, 2.079, -0.726), vec3(1.621, 0.142, 0.145), INK);
    for x in [-0.55, -0.194, 0.194, 0.55] {
        lens(s, vec3(x, 2.083, -0.805), vec3(0.245, 0.092, 0.041), 0xFFDB8C, if p.occupied { 0.92 } else { 0.16 });
    }
    if !d.far {
        // Raised air intake on the passenger side.
        carbon(s, vec3(0.989, 1.525, -1.038), vec3(0.103, 0.729, 0.114), INK);
        carbon(s, vec3(0.983, 1.907, -1.082), vec3(0.155, 0.126, 0.207), GRAPHITE);
        vent(s, vec3(0.982, 1.907, -1.193), vec3(0.115, 0.081, 0.025));
    }
    if d.near {
        airframe(s, vec3(0.0, 1.131, -0.746), vec3(1.472, 0.153, 0.402), PINE);
        dashboard(s, vec3(0.0, 1.343, -0.479), p, d);
        for z in [-0.365, -0.005, 0.355] {
            metal(s, vec3(0.0, 2.046, z), vec3(1.541, 0.071, 0.081), STEEL);
        }
    }
}

fn door(s: &mut Stage, x: f32) {
    // Drop glass on a rubber channel with a fixed quarter light.
    carbon(s, vec3(0.899 * x, 1.566, -0.568), vec3(0.064, 0.524, 0.04), GRAPHITE);
    carbon(s, vec3(0.924 * x, 1.322, -0.229), vec3(0.093, 0.043, 1.283), INK);
    enamel(s, vec3(1.021 * x, 1.394, -0.728), vec3(0.109, 0.094, 0.158), OCHRE);
    for y in [0.755, 1.038] {
        metal(s, vec3(x * 1.049, y, -0.821), vec3(0.021, 0.114, 0.038), ALLOY);
        part(s, vec3(x * 1.048, y, -0.761), Vec3::splat(0.026), INK);
    }
    part(s, vec3(0.986 * x, 0.723, -0.157), vec3(0.037, 0.027, 1.146), CLAY);
    for i in 0..3 {
        let z = -0.572 + 0.063 * i as f32;
        carbon(s, vec3(0.992 * x, 0.898, z), vec3(0.017, 0.123, 0.033), PINE);
    }
    part(s, vec3(x * 0.993, 0.905, -0.077), vec3(0.027, 0.258, 0.431), CLAY);
    enamel(s, vec3(x * 1.007, 0.905, -0.077), vec3(0.02, 0.233, 0.407), PINE);
    decal(s, vec3(x * 1.019, 0.905, -0.077), ry(x * FRAC_PI_2), vec2(0.367, 0.334), Skin::Roundel);
    for z in [-0.528, 0.528] {
        metal(s, vec3(x * 1.137, 0.509, z), vec3(0.025, 0.057, 0.169), STEEL);
    }
}

fn bed(s: &mut Stage, p: &Pose, d: Detail) {
    airframe(s, vec3(0.0, 0.867, 1.392), vec3(1.253, 0.339, 1.592), CLAY);
    carbon(s, vec3(0.0, 1.051, 1.424), vec3(1.818, 0.094, 1.784), GRAPHITE);
    airframe(s, vec3(0.0, 0.999, 2.189), vec3(1.977, 0.669, 0.226), OCHRE);
    carbon(s, vec3(0.0, 0.597, 2.231), vec3(2.136, 0.19, 0.338), GRAPHITE);
    airframe(s, vec3(0.0, 1.201, 2.31), vec3(1.779, 0.128, 0.039), PINE);
    carbon(s, vec3(0.0, 1.206, 2.334), vec3(0.29, 0.065, 0.043), INK);
    for x in SIDES {
        enamel(s, vec3(0.914 * x, 1.19, 1.405), vec3(0.174, 0.305, 1.727), SUN);
        airframe(s, vec3(1.002 * x, 1.193, 1.407), vec3(0.031, 0.132, 1.702), PINE);
        carbon(s, vec3(0.909 * x, 1.371, 1.406), vec3(0.194, 0.073, 1.742), INK);
        carbon(s, vec3(0.832 * x, 0.987, 2.314), vec3(0.222, 0.477, 0.068), INK);
        brake_light(s, vec3(0.832 * x, 1.046, 2.35), vec3(0.162, 0.227, 0.029), p.brake);
        if !d.far {
            lens(s, vec3(0.832 * x, 0.857, 2.354), vec3(0.162, 0.092, 0.03), AMBER, 0.26);
            bar(s, vec3(x * 0.795, 1.802, 0.533), vec3(x * 0.833, 1.347, 1.264), 0.091, GRAPHITE);
            part(s, vec3(0.573 * x, 0.591, 2.389), vec3(0.095, 0.124, 0.022), HOOK);
        }
    }
    if d.far {
        return;
    }

    if d.close {
        for x in SIDES {
            for z in [0.727, 1.957] {
                metal(s, vec3(x * 1.01, 1.329, z), vec3(0.048, 0.167, 0.069), STEEL);
                part(s, vec3(x * 1.034, 1.382, z), Vec3::splat(0.031), ALLOY);
            }
            metal(s, vec3(x * 0.446, 0.751, 2.311), vec3(0.237, 0.069, 0.047), STEEL);
            metal(s, vec3(x * 0.446, 0.772, 2.332), vec3(0.123, 0.067, 0.034), ALLOY);
            airframe(s, vec3(x * 0.464, 0.975, 2.302), vec3(0.39, 0.191, 0.022), SUN);
            decal(s, vec3(x * 0.821, 0.597, 2.402), Quat::IDENTITY, vec2(0.287, 0.099), Skin::Chevron);
        }
        // Straps wrap around both ends of the case. Its handle folds flat.
        for z in [1.207, 1.788] {
            for x in [0.338, 0.77] {
                part(s, vec3(x, 1.318, z), vec3(0.021, 0.436, 0.061), AMBER);
                metal(s, vec3(x, 1.428, z), vec3(0.049, 0.103, 0.083), ALLOY);
            }
        }
        metal(s, vec3(0.554, 1.528, 1.504), vec3(0.086, 0.028, 0.245), STEEL);
        carbon(s, vec3(0.554, 1.551, 1.504), vec3(0.057, 0.036, 0.161), INK);
        metal(s, vec3(-0.228, 1.568, 1.181), vec3(0.125, 0.049, 0.142), ALLOY);
        part(s, vec3(-0.228, 1.594, 1.181), vec3(0.069, 0.02, 0.097), HOOK);
    }
    // Strapped spare lies face-up beside a latched field case.
    s.joint(vec3(-0.228, 1.298, 1.422), rz(FRAC_PI_2), |s| Tyre::Trail.draw(s, 1.0, 0.0, d));
    airframe(s, vec3(0.554, 1.278, 1.503), vec3(0.421, 0.387, 0.918), PINE);
    airframe(s, vec3(0.554, 1.492, 1.503), vec3(0.453, 0.072, 0.952), 0x368578);
    plate(s, vec3(0.0, 0.857, 2.313), LINEN, d);
    metal(s, vec3(-0.646, 0.446, 2.218), vec3(0.185, 0.131, 0.333), STEEL);
    lens(s, vec3(-0.646, 0.446, 2.387), vec3(0.129, 0.086, 0.017), INK, p.power * 0.47);
    if d.near {
        for z in [1.207, 1.788] {
            part(s, vec3(0.554, 1.526, z), vec3(0.462, 0.041, 0.074), AMBER);
        }
        airframe(s, vec3(-0.228, 1.556, 1.422), vec3(0.085, 0.027, 1.122), CLAY);
        for z in [0.861, 1.983] {
            airframe(s, vec3(-0.228, 1.327, z), vec3(0.086, 0.465, 0.038), CLAY);
        }
    }
}
