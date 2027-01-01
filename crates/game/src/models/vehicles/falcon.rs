//! Twin-engine interceptor. The wings are built in tapering chord stations,
//! leaving the trailing edge free for independently hinged control surfaces.
use super::*;
use wheel::Tyre;

const PEARL: u32 = 0xD1DDDE;
const SHADOW: u32 = 0x899DA9;
const COBALT: u32 = 0x3E639D;
const NAVY: u32 = 0x223861;
const CYAN: u32 = 0x3CD8E5;
const GOLD: u32 = 0xFFB63D;

pub(super) fn draw(s: &mut Stage, p: &Pose, d: Detail) {
    // Radome, stepped chines and a narrow spine between the turbines.
    carbon(s, vec3(0.0, 1.262, -4.847), vec3(0.151, 0.145, 0.306), GRAPHITE);
    airframe(s, vec3(0.0, 1.262, -4.482), vec3(0.32, 0.309, 0.516), NAVY);
    airframe(s, vec3(0.0, 1.247, -4.063), vec3(0.517, 0.433, 0.475), NAVY);
    airframe(s, vec3(0.0, 1.227, -3.621), vec3(0.692, 0.562, 0.531), PEARL);
    airframe(s, vec3(0.0, 1.184, -2.708), vec3(0.895, 0.674, 1.474), PEARL);
    airframe(s, vec3(0.0, 1.137, -1.571), vec3(1.09, 0.716, 2.612), PEARL);
    airframe(s, vec3(0.0, 0.872, -0.472), vec3(0.869, 0.276, 4.77), SHADOW);
    airframe(s, vec3(0.0, 1.27, 1.246), vec3(1.531, 0.527, 6.312), PEARL);
    airframe(s, vec3(0.0, 1.624, 0.197), vec3(0.76, 0.305, 2.603), COBALT);
    airframe(s, vec3(0.0, 1.565, 1.881), vec3(0.531, 0.214, 1.924), COBALT);
    airframe(s, vec3(0.0, 1.573, 3.111), vec3(0.241, 0.142, 1.495), NAVY);

    if d.close {
        metal(s, vec3(0.0, 1.262, -4.74), vec3(0.195, 0.194, 0.059), ALLOY);
        part(s, vec3(0.0, 1.247, -3.917), vec3(0.536, 0.452, 0.057), GOLD);
        carbon(s, vec3(0.0, 1.51, -3.604), vec3(0.437, 0.029, 0.45), NAVY);
        lens(s, vec3(0.0, 1.527, -3.474), vec3(0.132, 0.024, 0.063), CYAN, 0.36);
        for z in [0.627, 1.067] {
            vent(s, vec3(0.0, 1.777, z), vec3(0.268, 0.022, 0.33));
        }
    }
    cockpit(s, p, d);
    gear(s, p, d);
    for x in SIDES {
        airframe(s, vec3(x * 0.56, 1.109, 1.098), vec3(0.699, 0.678, 5.438), SHADOW);
        airframe(s, vec3(x * 0.577, 1.369, 1.309), vec3(0.634, 0.458, 5.583), PEARL);
        airframe(s, vec3(x * 0.683, 1.127, -1.613), vec3(0.428, 0.514, 0.157), NAVY);
        vent(s, vec3(x * 0.716, 1.134, -1.697), vec3(0.316, 0.401, 0.036));
        if !d.far {
            airframe(s, vec3(x * 0.454, 1.377, -2.671), vec3(0.041, 0.083, 1.512), COBALT);
            airframe(s, vec3(x * 0.554, 1.378, -2.13), vec3(0.047, 0.085, 1.455), COBALT);
            airframe(s, vec3(x * 0.68, 1.637, 2.397), vec3(0.336, 0.102, 2.184), SHADOW);
            part(s, vec3(x * 0.247, 1.785, 0.273), vec3(0.063, 0.029, 2.408), CYAN);
        }
        if d.near {
            for y in [1.046, 1.134, 1.222] {
                carbon(s, vec3(x * 0.714, y, -1.715), vec3(0.278, 0.017, 0.019), GRAPHITE);
            }
            for z in [1.847, 1.991, 2.135, 2.279] {
                airframe(s, vec3(x * 0.684, 1.696, z), vec3(0.241, 0.028, 0.069), NAVY);
            }
        }
        if d.close {
            airframe(s, vec3(x * 0.903, 1.106, -1.175), vec3(0.062, 0.478, 0.682), COBALT);
            vent(s, vec3(x * 0.933, 1.149, -1.258), vec3(0.022, 0.276, 0.282));
            decal(s, vec3(x * 0.936, 0.977, -1.197), ry(x * FRAC_PI_2), vec2(0.366, 0.081), Skin::Chevron);
            for z in [-0.838, -0.65, -0.462] {
                metal(s, vec3(x * 0.613, 1.601, z), vec3(0.262, 0.018, 0.076), SHADOW);
            }
            part(s, vec3(x * 0.551, 1.276, -2.153), vec3(0.03, 0.046, 0.761), GOLD);
            vent(s, vec3(x * 0.697, 1.071, -2.557), vec3(0.037, 0.159, 0.41));
        }
        wing(s, x, p, d);
        tail(s, x, p, d);
        turbine(s, x, p, d);
        airframe(s, vec3(x * 0.564, 1.076, -2.556), vec3(0.274, 0.249, 0.598), SHADOW);
        armament::cannon(s, VehicleKind::Falcon, x, p, d);
    }
}

fn cockpit(s: &mut Stage, p: &Pose, d: Detail) {
    airframe(s, vec3(0.0, 1.479, -1.965), vec3(1.027, 0.131, 2.353), NAVY);
    carbon(s, vec3(0.0, 1.518, -1.961), vec3(0.838, 0.109, 1.948), GRAPHITE);
    airframe(s, vec3(0.0, 1.734, -0.921), vec3(0.829, 0.468, 0.503), COBALT);
    airframe(s, vec3(0.0, 2.071, -1.153), vec3(0.761, 0.281, 0.338), NAVY);
    if !d.far {
        seat(s, vec3(0.0, 1.469, -1.807), GOLD, p.occupied, p, d);
        if d.near {
            flight::panel(s, vec3(0.0, 1.651, -2.347));
            if d.close {
                for x in SIDES {
                    carbon(s, vec3(x * 0.302, 1.592, -1.973), vec3(0.121, 0.128, 0.719), INK);
                    metal(s, vec3(x * 0.305, 1.686, -2.008), vec3(0.042, 0.093, 0.043), STEEL);
                    part(s, vec3(x * 0.305, 1.738, -2.008), vec3(0.061, 0.048, 0.092), GOLD);
                }
            }
        }
    }
    // A cutout windscreen and side windows inside a dark, faceted canopy.
    s.joint(vec3(0.0, 1.866, -2.592), rx(0.924), |s| {
        glass(s, O, vec3(0.707, 1.118, 0.028));
        for x in SIDES {
            airframe(s, vec3(0.366 * x, 0.0, 0.0), vec3(0.067, 1.146, 0.079), NAVY);
        }
        part(s, vec3(0.0, 0.503, 0.0), vec3(0.748, 0.083, 0.046), 0x69CBE5);
    });
    part(s, vec3(0.0, 2.192, -1.696), vec3(0.742, 0.062, 0.959), 0x276C9D);
    for x in SIDES {
        // Reverse the diagonal glints to keep them off the pilot's visor.
        s.joint(vec3(x * 0.383, 1.881, -1.677), ry(PI), |s| {
            glass(s, O, vec3(0.026, 0.557, 0.999));
        });
        carbon(s, vec3(x * 0.388, 1.864, -2.166), vec3(0.043, 0.553, 0.047), NAVY);
        part(s, vec3(x * 0.391, 1.603, -1.832), vec3(0.053, 0.125, 1.532), 0x295880);
        airframe(s, vec3(x * 0.365, 2.157, -1.694), vec3(0.061, 0.095, 0.952), NAVY);
        if d.close {
            carbon(s, vec3(x * 0.414, 1.685, -1.876), vec3(0.021, 0.042, 0.975), INK);
            for z in [-2.276, -1.995, -1.714, -1.433] {
                metal(s, vec3(x * 0.42, 1.607, z), vec3(0.024, 0.051, 0.051), ALLOY);
            }
            decal(s, vec3(x * 0.517, 1.49, -2.65), ry(x * FRAC_PI_2), vec2(0.27, 0.068), Skin::Chevron);
        }
        if !d.far {
            part(s, vec3(x * 0.351, 2.216, -1.77), vec3(0.073, 0.046, 0.696), CYAN);
            airframe(s, vec3(x * 0.388, 1.921, -1.399), vec3(0.062, 0.558, 0.063), NAVY);
        }
    }
}

fn wing(s: &mut Stage, x: f32, p: &Pose, d: Detail) {
    let count = if d.far { 4 } else { 8 };
    let span = 3.12 / count as f32;
    for i in 0..count {
        let t = i as f32 / (count - 1) as f32;
        let y = 1.248 + t * 0.035;
        let u = (0.826 + span * (i as f32 + 0.5)) * x;
        let leading = -1.096 + t * 2.245;
        let length = 2.057 - leading;
        let thick = 0.246 - t * 0.124;
        let colour = if t < 0.26 {
            PEARL
        } else if t > 0.94 {
            NAVY
        } else {
            COBALT
        };
        airframe(s, vec3(u, y, leading + length * 0.5), vec3(span, thick, length), colour);
        if !d.far {
            // The paint wraps just past the edges so the faces on each
            // step stay clear of the underlying wing, including from below.
            part(s, vec3(u, y, leading + 0.03), vec3(span + 0.008, thick + 0.014, 0.171), if t > 0.8 { GOLD } else { NAVY });
            part(s, vec3(u, y, leading + 0.278), vec3(span + 0.008, thick + 0.015, 0.167), if t > 0.25 { CYAN } else { COBALT });
        }
    }
    let steer = p.steer.clamp(-0.65, 0.65);
    let flap = 0.28 * p.gear + if p.brake { 0.37 } else { 0.0 };
    for (u, w, a) in [(1.631, 1.49, flap), (3.127, 1.438, x * steer)] {
        s.joint(vec3(x * u, 1.251, 2.043), rx(a), |s| {
            airframe(s, vec3(0.0, 0.0, 0.144), vec3(w, 0.117, 0.288), NAVY);
            if !d.far {
                airframe(s, vec3(0.0, 0.0, 0.257), vec3(w - 0.09, 0.128, 0.057), PEARL);
            }
        });
    }
    airframe(s, vec3(3.916 * x, 1.284, 1.604), vec3(0.12, 0.166, 1.201), NAVY);
    flight::nav(s, vec3(3.959 * x, 1.312, 1.095), x);
    if d.near {
        // The small plate bridges the step between chord stations.
        enamel(s, vec3(x * 2.612, 1.357, 1.233), vec3(0.887, 0.036, 0.634), NAVY);
        decal(s, vec3(x * 2.612, 1.377, 1.233), rx(-FRAC_PI_2), vec2(0.831, 0.836), Skin::Roundel);
    }
    if d.close {
        for u in [1.113, 2.155, 2.657, 3.682] {
            metal(s, vec3(x * u, 1.317, 2.032), vec3(0.096, 0.087, 0.151), SHADOW);
        }
        // A narrow non-slip walkway, vents and lift points at the roots.
        carbon(s, vec3(x * 1.051, 1.371, 0.522), vec3(0.255, 0.018, 2.046), 0x586886);
        for z in [-0.312, 0.934] {
            part(s, vec3(x * 1.051, 1.383, z), vec3(0.203, 0.013, 0.041), GOLD);
        }
        vent(s, vec3(x * 1.408, 1.368, 0.338), vec3(0.26, 0.022, 0.55));
        for z in [0.956, 1.148, 1.34] {
            part(s, vec3(x * 1.414, 1.368, z), vec3(0.184, 0.02, 0.069), NAVY);
        }
    }
    // The central launch rail sits between two swept-back reserve pylons.
    let port = launch_port(VehicleKind::Falcon, x);
    for station in [-1.0, 0.0, 1.0] {
        if station != 0.0 && d.far {
            continue;
        }
        let offset = vec3(x * 0.78, 0.0, 0.628) * station;
        s.joint(port + offset, Quat::IDENTITY, |s| store(s, station, d));
    }
}

fn store(s: &mut Stage, station: f32, d: Detail) {
    airframe(s, vec3(0.0, 0.249, 1.718), vec3(0.123, 0.348, 0.692), NAVY);
    enamel(s, vec3(0.0, 0.0, 1.124), vec3(0.179, 0.178, 1.955), PEARL);
    carbon(s, vec3(0.0, 0.0, 0.121), vec3(0.119, 0.123, 0.176), GRAPHITE);
    if d.far {
        return;
    }
    part(s, vec3(0.0, 0.0, 0.425), vec3(0.191, 0.189, 0.114), if station == 0.0 { GOLD } else { COBALT });
    metal(s, vec3(0.0, 0.104, 1.451), vec3(0.183, 0.069, 1.139), STEEL);
    airframe(s, vec3(0.0, 0.0, 1.943), vec3(0.463, 0.052, 0.296), SHADOW);
    airframe(s, vec3(0.0, -0.07, 1.94), vec3(0.051, 0.251, 0.287), SHADOW);
    carbon(s, vec3(0.0, 0.0, 2.107), vec3(0.127, 0.129, 0.056), GRAPHITE);
    if d.near {
        lens(s, vec3(0.0, 0.0, 0.025), vec3(0.076, 0.078, 0.05), armament::SEEKER, 0.63);
        metal(s, vec3(0.0, 0.0, 0.197), vec3(0.187, 0.184, 0.064), STEEL);
    }
    if d.close {
        part(s, vec3(0.0, 0.0, 1.622), vec3(0.186, 0.181, 0.062), GOLD);
        carbon(s, vec3(0.0, 0.0, 1.715), vec3(0.185, 0.182, 0.044), NAVY);
        metal(s, vec3(0.0, 0.0, 0.722), vec3(0.351, 0.035, 0.181), ALLOY);
        part(s, vec3(0.0, 0.0, 2.133), vec3(0.082, 0.083, 0.009), INK);
    }
}

fn tail(s: &mut Stage, x: f32, p: &Pose, d: Detail) {
    let steer = p.steer.clamp(-0.65, 0.65);
    // The fins cant outboard. Both rudders pivot in the local fin frame.
    s.joint(vec3(0.577 * x, 1.491, 3.676), rz(-x * 0.243), |s| {
        for (i, l) in [1.714, 1.429, 1.153, 0.881].into_iter().enumerate() {
            airframe(s, vec3(0.0, 0.158 + 0.309 * i as f32, 0.64 - l * 0.5), vec3(0.182 - 0.019 * i as f32, 0.315, l), if i == 0 { NAVY } else { COBALT });
        }
        part(s, vec3(0.0, 1.277, 0.282), vec3(0.124, 0.105, 0.798), GOLD);
        if !d.far {
            s.joint(vec3(0.073 * x, 0.777, 0.051), rx(0.64), |s| {
                part(s, O, vec3(0.032, 0.745, 0.161), CYAN);
                airframe(s, vec3(0.0, -0.094, 0.157), vec3(0.027, 0.491, 0.072), PEARL);
            });
        }
        if d.close {
            enamel(s, vec3(x * 0.083, 0.547, 0.331), vec3(0.035, 0.281, 0.463), NAVY);
            decal(s, vec3(x * 0.103, 0.547, 0.331), ry(x * FRAC_PI_2), vec2(0.412, 0.413), Skin::Roundel);
            for y in [0.344, 0.803, 1.126] {
                metal(s, vec3(x * 0.055, y, 0.643), vec3(0.059, 0.046, 0.113), SHADOW);
            }
        }
        s.joint(vec3(0.0, 0.702, 0.633), ry(-steer * 0.74), |s| {
            airframe(s, vec3(0.0, 0.0, 0.105), vec3(0.092, 1.034, 0.21), NAVY);
        });
    });
    s.joint(vec3(x * 0.616, 1.344, 3.654), rx(-0.064 + 0.37 * steer * x + 0.158 * p.gear), |s| {
        airframe(s, vec3(x * 0.346, 0.0, 0.465), vec3(0.719, 0.156, 1.413), PEARL);
        airframe(s, vec3(x * 0.99, 0.0, 0.824), vec3(0.587, 0.116, 0.912), COBALT);
        if !d.far {
            part(s, vec3(x * 1.22, 0.0, 0.871), vec3(0.119, 0.127, 0.823), CYAN);
        }
    });
}

fn turbine(s: &mut Stage, x: f32, p: &Pose, d: Detail) {
    s.joint(vec3(x * 0.401, 1.237, 4.063), Quat::IDENTITY, |s| {
        metal(s, O, vec3(0.747, 0.688, 0.834), STEEL);
        carbon(s, vec3(0.0, 0.0, 0.531), vec3(0.631, 0.608, 0.572), GRAPHITE);
        carbon(s, vec3(0.0, 0.0, 0.795), vec3(0.547, 0.536, 0.168), INK);
        if !d.far {
            for a in 0..8 {
                s.joint(O, rz(a as f32 * PI * 0.25), |s| {
                    metal(s, vec3(0.0, 0.301, 0.741), vec3(0.217, 0.065, 0.388), if a % 2 == 0 { STEEL } else { GRAPHITE });
                    if d.close {
                        metal(s, vec3(0.0, 0.334, 0.693), vec3(0.053, 0.028, 0.265), ALLOY);
                        part(s, vec3(0.0, 0.237, 0.902), vec3(0.174, 0.034, 0.057), 0x835340);
                    }
                });
            }
        }
        let heat = p.power;
        let colour = if heat > 0.72 { 0x65E7FF } else { 0xFA7A32 };
        lamp(s, vec3(0.0, 0.0, 0.879), vec3(0.435, 0.438, 0.069), if heat > 0.02 { colour } else { INK }, heat);
        if heat > 0.1 {
            let length = heat * heat * (0.91 + 0.073 * (p.roll * 2.0).sin());
            // Bright core, a cooler expanding shock and a tapered tail.
            let blue = heat > 0.72;
            let edge = if blue { 0x378DF9 } else { 0xF64C24 };
            let core = if blue { ICE } else { 0xFFF4A1 };
            for (at, diameter, len, tint) in [
                (0.157, 0.335, 0.326, edge),
                (0.418, 0.261, 0.254, colour),
                (0.62, 0.184, 0.231, core),
                (0.815, 0.214, 0.191, colour),
                (1.019, 0.126, 0.243, edge),
                (1.253, 0.061, 0.251, colour),
            ] {
                lamp(s, vec3(0.0, 0.0, 0.91 + length * at), vec3(diameter, diameter, len * length), tint, heat);
            }
            if d.close {
                for j in 0..4 {
                    let phase = (p.roll * 3.0 + j as f32 * 2.46 + x).sin();
                    s.joint(O, rz(FRAC_PI_2 * j as f32), |s| {
                        let len = length * (0.309 + 0.107 * phase);
                        lamp(s, vec3(0.0, 0.156, 0.91 + 0.5 * len), vec3(0.079, 0.054, len), core, heat);
                    });
                }
            }
        }
    });
}

fn gear(s: &mut Stage, p: &Pose, d: Detail) {
    // Nose leg folds aft, main legs forward. The doors open before the
    // tyres leave the bays, then follow the struts down to the stops.
    for x in [-1.0, 0.0, 1.0] {
        let nose = x == 0.0;
        let tyre = if nose { Tyre::Nose } else { Tyre::Main };
        let z = if nose { -2.307 } else { 1.166 };
        let pivot = vec3(x * 0.693, 0.968, z);
        let direction = if nose { -1.0 } else { 1.0 };
        let length = pivot.y - tyre.radius();
        let side = if nose { 1.0 } else { x };
        let door = vec3(pivot.x + side * 0.144, if nose { 0.732 } else { 0.765 }, z - direction * length * 0.5);
        s.joint(door, rz(side * (p.gear * 4.0).min(1.0) * 1.249), |s| {
            airframe(s, vec3(-side * 0.142, 0.0, 0.0), vec3(0.284, 0.046, length + 0.382), SHADOW);
        });
        if p.gear <= 0.0 {
            continue;
        }
        s.joint(pivot, rx(direction * (1.0 - p.gear) * FRAC_PI_2), |s| {
            let fork = vec3(-side * 0.097, -length * 0.5, 0.0);
            metal(s, fork, vec3(0.069, length, 0.076), ALLOY);
            metal(s, fork + vec3(0.0, 0.095, 0.0), vec3(0.105, length * 0.428, 0.125), STEEL);
            let hub = vec3(0.0, -length, 0.0);
            carbon(s, hub, vec3(0.224, 0.083, 0.079), GRAPHITE);
            if !d.far {
                bar(s, vec3(-side * 0.096, -0.121, direction * 0.322), fork, 0.049, STEEL);
                if d.close {
                    for dy in [-0.09, 0.198] {
                        metal(s, fork + Vec3::Y * dy, vec3(0.123, 0.038, 0.132), GRAPHITE);
                    }
                    if nose {
                        lens(s, fork - Vec3::Z * 0.076, vec3(0.106, 0.111, 0.053), ICE, 0.68);
                    }
                }
            }
            s.joint(hub, ry(if nose { p.steer } else { 0.0 }), |s| tyre.draw(s, side, p.roll, d));
        });
    }
}
