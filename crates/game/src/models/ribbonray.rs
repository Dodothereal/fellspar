//! A broad, swept disc. The paired rows of lights run out to the wingtips
//! and the longer, slower wave continues down the ribbon behind the disc.
use super::{Pose, Skin, Stage, Vec3, close, ease, rgb, rx, ry, rz, sk, vec3};

struct Swim {
    beat: f32,
    stroke: f32,
    turn: f32,
    breath: f32,
    flash: f32,
    mantle: u32,
    pearl: u32,
    detail: bool,
}

pub(super) fn draw(s: &mut Stage, p: &Pose) {
    // Stride adds beats as the ray accelerates without resetting the phase
    // when it coasts. At rest the tips keep sculling to hold depth.
    let beat = p.age * 2.45 + p.stride * 1.65;
    let glide = ease(((p.age * 1.19).sin() - 0.30) * 1.6);
    let pace = p.pace.min(1.0);
    // As the body turns into its velocity, bank down on the inside and
    // let the pennant trail to the outside of the turn.
    let turn = (p.track.x * 3.0).clamp(-1.0, 1.0) * pace;
    let (mantle, pearl) = [(0x30487E, 0x7BFFEF), (0x4C438F, 0x8DEAFF), (0x1C5971, 0x9EFFCF), (0x374C99, 0xBCD4FF)][(p.seed >> 9 & 3) as usize];
    let swim = Swim {
        beat,
        stroke: (0.50 + 0.50 * pace) * (1.0 - 0.54 * glide) * (1.0 - 0.25 * p.recoil - 0.23 * turn.abs()),
        turn,
        breath: p.age * 3.35 + p.stride * 0.62,
        flash: p.age * 2.18 - 0.7,
        mantle: rgb(mantle),
        pearl: rgb(pearl),
        detail: close(s),
    };
    let pitch = p.pitch.clamp(-0.32, 0.32) * 0.8 + beat.cos() * swim.stroke * 0.026 + p.recoil * 0.07;
    let bank = (p.age * 1.37).sin() * 0.040 * (1.0 - turn.abs()) + 0.081 * turn + p.recoil * 0.046;
    let lift = 0.182 - (beat - 0.8).sin() * 0.012 * swim.stroke;
    s.joint(Vec3::Y * lift, rx(pitch) * rz(bank), |s| {
        disc(s, p, &swim);
        for side in [-1.0, 1.0] {
            wing(s, p, &swim, side);
            face(s, p, &swim, side);
        }
        ribbon(s, p, &swim, pitch);
    });
}

fn disc(s: &mut Stage, p: &Pose, swim: &Swim) {
    let scales = sk(Skin::Scales);
    let plain = sk(Skin::Plain);
    let belly = rgb(0xC5EBE4);
    s.cube(vec3(0.0, 0.0, -0.035), vec3(0.278, 0.101, 0.314), scales, swim.mantle);
    s.cube(vec3(0.0, 0.0, -0.164), vec3(0.237, 0.083, 0.114), scales, swim.mantle);
    s.cube(vec3(0.0, 0.002, 0.106), vec3(0.173, 0.083, 0.186), scales, swim.mantle);
    s.cube(vec3(0.0, 0.0, 0.209), vec3(0.101, 0.055, 0.081), scales, rgb(0x24639A));
    s.cube(vec3(0.0, -0.049, -0.046), vec3(0.232, 0.041, 0.286), plain, belly);
    if !swim.detail { return }

    // A diamond of light set into the raised midline, ahead of the sail.
    s.cube(vec3(0.0, 0.047, -0.019), vec3(0.155, 0.043, 0.284), scales, rgb(0x243766));
    s.joint(vec3(0.0, 0.069, -0.056), ry(std::f32::consts::FRAC_PI_4), |s| {
        s.lamp(Vec3::ZERO, vec3(0.069, 0.008, 0.069), plain, swim.pearl, 0.61 + 0.21 * swim.flash.sin());
        s.cube(Vec3::Y * 0.004, vec3(0.047, 0.006, 0.047), plain, rgb(0x192956));
        s.lamp(Vec3::Y * 0.007, vec3(0.023, 0.005, 0.023), plain, rgb(0xFFBD6E), 0.85);
    });
    s.joint(vec3(0.0, 0.042, 0.117), rx(0.55 + 0.11 * swim.beat.cos()), |s| {
        s.cube(vec3(0.0, 0.021, 0.015), vec3(0.024, 0.070, 0.079), scales, rgb(0x276491));
        s.lamp(vec3(0.0, 0.057, 0.028), vec3(0.019, 0.014, 0.051), plain, swim.pearl, 0.46);
    });

    // A pale lower jaw parts with each intake. The five pairs of gill
    // slits below the shoulders open in sequence on the outflow.
    let intake = (0.5 + 0.5 * swim.breath.sin()) * (1.0 - p.recoil);
    let gape = 0.009 + 0.019 * intake;
    s.cube(vec3(0.0, -0.010 - gape * 0.5, -0.220), vec3(0.131, gape, 0.009), plain, rgb(0x121C42));
    s.cube(vec3(0.0, -0.016 - gape, -0.204), vec3(0.151, 0.016, 0.044), plain, belly);
    for side in [-1.0, 1.0] {
        s.joint(vec3(side * 0.127, -0.008, 0.113), ry(-side * 0.66) * rx(0.13 * (swim.beat - 1.8).sin()), |s| {
            s.cube(Vec3::ZERO, vec3(0.088, 0.044, 0.164), scales, swim.mantle);
        });
        for (x, z, size) in [(0.048, 0.006, 0.019), (0.028, 0.041, 0.012)] {
            s.lamp(vec3(side * x, 0.069, z), vec3(size, 0.006, size), plain, swim.pearl, 0.63 + 0.25 * (swim.flash - 0.8).sin());
        }
        for i in 0..5 {
            let k = i as f32;
            let open = 0.5 - 0.5 * (swim.breath - k * 0.32).sin();
            s.joint(vec3(side * (0.069 - 0.004 * k), -0.069, -0.122 + k * 0.039), ry(side * 0.32), |s| {
                s.cube(Vec3::ZERO, vec3(0.071 - 0.006 * k, 0.006, 0.006 + 0.010 * open), plain, rgb(0x30546E));
            });
        }
    }
}

fn face(s: &mut Stage, p: &Pose, swim: &Swim, side: f32) {
    let plain = sk(Skin::Plain);
    let ink = rgb(0x0F1733);
    // The intake lobes splay while feeding, then roll in to streamline
    // the head during a burst. Each curled end turns about the first fin.
    let fan = (1.0 - p.pace.min(1.0) * 0.75) * (1.0 - p.recoil);
    let spread = 0.065 + fan * (0.35 + 0.15 * swim.breath.sin());
    let tilt = -0.18 + 0.13 * swim.breath.cos() + p.recoil * 0.34;
    s.joint(vec3(side * 0.088, -0.008, -0.204), ry(-side * spread) * rx(tilt), |s| {
        s.cube(vec3(0.0, 0.0, -0.035), vec3(0.044, 0.038, 0.099), sk(Skin::Scales), rgb(0x287EA1));
        s.joint(vec3(0.0, 0.0, -0.077), ry(side * (0.24 + 0.39 * fan)) * rx(0.38 + 0.27 * p.recoil), |s| {
            s.lamp(vec3(0.0, 0.0, -0.028), vec3(0.029, 0.025, 0.067), plain, swim.pearl, 0.48);
        });
    });
    if !swim.detail { return }

    s.joint(vec3(side * 0.113, 0.035, -0.184), ry(-side * 0.72), |s| {
        s.cube(Vec3::ZERO, vec3(0.054, 0.049, 0.056), plain, ink);
        s.lamp(vec3(0.0, 0.003, -0.025), vec3(0.043, 0.037, 0.016), plain, rgb(0xFFB756), 0.71);
        let look = 0.005 * (p.age * 1.37).sin();
        s.cube(vec3(look, 0.004, -0.033), vec3(0.024, 0.026, 0.008), plain, ink);
        s.lamp(vec3(look - 0.007, 0.013, -0.037), Vec3::splat(0.009), plain, !0, 0.75);
    });
    s.cube(vec3(side * 0.102, 0.051, -0.113), vec3(0.021, 0.006, 0.028 + 0.009 * swim.breath.cos()), plain, ink);
}

// Each swept section lists its leading and trailing edges, thickness and
// colour. The short outer chords curl back up into a fine point.
const FIN: [(f32, f32, f32, u32); 8] = [
    (0.002, 0.214, 0.084, 0x314F86),
    (-0.006, 0.241, 0.071, 0x30578F),
    (-0.009, 0.247, 0.059, 0x2A6497),
    (-0.008, 0.199, 0.049, 0x277BA6),
    (-0.003, 0.149, 0.040, 0x278FB0),
    (0.004, 0.113, 0.032, 0x32A3B5),
    (0.015, 0.090, 0.025, 0x4ABAC2),
    (0.033, 0.070, 0.017, 0x7BE1D6),
];

fn wing(s: &mut Stage, p: &Pose, swim: &Swim, side: f32) {
    let step = if swim.detail { 1 } else { 2 };
    let span = 0.063 * step as f32;
    s.joint(vec3(side * 0.107, 0.0, -0.170), ry(-side * 0.495), |s| {
        let mut hinge = Vec3::ZERO;
        for i in (0..FIN.len()).step_by(step) {
            let (front, back, thick, color) = FIN[i];
            let u = (i as f32 + 0.5 * step as f32) / FIN.len() as f32;
            let wave = (swim.beat - 3.4 * u).sin();
            let slope = (0.090 + 0.535 * u) * wave * swim.stroke + u * (0.065 + p.recoil * 0.045);
            let turn = rz(side * slope);
            let mid = side * span * 0.5;
            let chord = back - front;
            // Share the centre of each hinge. A small allowance on either
            // end keeps the thick edges closed even on the return stroke.
            s.joint(hinge, turn, |s| {
                s.cube(vec3(mid, 0.0, front + chord * 0.5), vec3(span + 0.009, thick, chord), sk(Skin::Scales), rgb(color));
                if i == 0 { return }
                let glow = 0.62 + 0.21 * (swim.flash - 4.3 * u).sin() + 0.15 * p.recoil;
                let size = 0.016 + 0.016 * (u * super::PI).sin();
                // Inlaid through the fin so the lights follow both faces.
                s.lamp(vec3(mid, 0.0, front + 0.32 * chord), vec3(span * 0.67, thick + 0.006, size), sk(Skin::Plain), swim.pearl, glow);
                if swim.detail && (2..7).contains(&i) {
                    let spot = size * 0.66;
                    s.lamp(vec3(mid - side * 0.013, 0.0, front + 0.69 * chord), vec3(spot, thick + 0.005, spot), sk(Skin::Plain), rgb(0xFFCB82), glow * 0.8);
                }
            });
            hinge += turn * (Vec3::X * (side * span));
        }
    });
}

fn ribbon(s: &mut Stage, p: &Pose, swim: &Swim, pitch: f32) {
    // The narrow whip flares into a twisting pennant. Advance along each
    // tangent so the tail keeps its length even at maximum deflection.
    const WIDTH: [f32; 10] = [0.072, 0.052, 0.036, 0.028, 0.024, 0.038, 0.063, 0.074, 0.049, 0.018];
    let step = if swim.detail { 1 } else { 2 };
    let span = 0.057 * step as f32;
    let mut hinge = vec3(0.0, 0.0, 0.226);
    for i in (0..WIDTH.len()).step_by(step) {
        let u = (i as f32 + 0.5 * step as f32) / WIDTH.len() as f32;
        let phase = swim.beat * 0.83 - u * 5.2;
        let sweep = (0.22 + 0.60 * u) * phase.sin() + (p.recoil * 0.30 + swim.turn * 0.41) * u;
        let lift = 0.20 * (phase - 1.1).cos() - pitch * 1.45;
        let turn = ry(sweep) * rx(lift) * rz(0.94 * u * phase.cos());
        let width = WIDTH[i];
        let thick = 0.012 + 0.026 * (1.0 - u).powi(3);
        s.joint(hinge, turn, |s| {
            let center = Vec3::Z * (span * 0.5);
            if swim.detail {
                s.cube(center, vec3(width, thick, span + 0.010), sk(Skin::Scales), swim.mantle);
            }
            let light = 0.65 + 0.27 * (swim.flash - 5.2 * u).sin();
            let color = if u > 0.8 { rgb(0xFFBC77) } else { swim.pearl };
            let stripe = if swim.detail { width * 0.43 } else { width };
            s.lamp(center, vec3(stripe, thick + 0.005, span + 0.004), sk(Skin::Plain), color, light);
        });
        hinge += turn * (Vec3::Z * span);
    }
}

#[test]
fn swimming_and_recoil_keep_both_wings_inside_the_body_bounds() {
    let mut s = Stage::default();
    for distance in [0.0, 36.0] {
        s.at.w_axis.z = -distance;
        let root = s.at;
        let mut tail_range = [0.0f32; 2];
        for i in 0..180 {
            let age = i as f32 * 0.093;
            for (pace, pitch, recoil) in [(0.0, 0.0, 0.0), (1.3, 0.44, 0.0), (1.3, -0.44, 0.0), (1.3, -0.44, 1.0), (1.3, 0.44, 1.0)] {
                s.clear();
                let track = super::vec2((age * 1.48).sin(), 0.0);
                draw(&mut s, &Pose { age, pace, pitch, recoil, track, stride: age * pace * 2.1, ..Default::default() });
                assert_eq!(s.at, root);
                for a in &s.list {
                    let [x, y, z] = a.rows;
                    assert!(x.w.abs() + 0.5 * x.truncate().abs().element_sum() <= 0.55);
                    assert!((y.w - 0.19).abs() + 0.5 * y.truncate().abs().element_sum() <= 0.19);
                    // Only the free end of the ribbon reaches this far aft.
                    if z.w + distance > 0.64 {
                        tail_range[0] = tail_range[0].min(x.w);
                        tail_range[1] = tail_range[1].max(x.w);
                    }
                }
            }
        }
        assert!(tail_range[0] < -0.07 && tail_range[1] > 0.07);
    }
}
