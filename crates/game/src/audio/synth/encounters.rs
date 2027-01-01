//! Combat voices. A call has to read from its opening gesture, a hit has to
//! clear quickly, and a kill leaves the first tenth of a second to the hit.

use super::{Cry, PI, Svf, Take, sine};

/// A throat with uneven vocal folds and breath passing through two moving
/// formants. Pitch is [start, lift at mid-cry, end] in Hz. The mouth opens
/// independently of the pitch, then closes as the breath runs out.
fn growl(t: &mut Take, at: f32, len: f32, gain: f32, pitch: [f32; 3], mouth: [f32; 2], flutter: f32) {
    let sr = t.sr;
    let [start, lift, end] = pitch;
    let [closed, open] = mouth;
    let (mut low, mut high) = (Svf::default(), Svf::default());
    let mut phase = 0.0;
    let offset = t.r.f();
    let breath = 0.46 * (sr / 48_000.0).sqrt();
    t.add(at, len, |x, r| {
        let u = x / len;
        let arch = (PI * u).sin();
        let tremor = sine(flutter * x + offset) + 0.38 * sine(1.67 * flutter * x);
        let hz = (start + (end - start) * u + lift * arch) * (1.0 + 0.056 * tremor);
        phase += hz / sr;
        let fold = sine(phase) / (1.1 + 0.92 * sine(phase + 0.25));
        let source = fold * (0.78 + 0.22 * sine(0.5 * phase)) + breath * r.n();
        let vowel = closed + (open - closed) * arch;
        let chest = low.run(source, vowel, 3.2, sr).1;
        let nose = high.run(source, 860.0 + vowel * 0.83, 4.0, sr).1;
        let pressure = (x * 130.0).min(1.0) * (1.0 - u) * (1.0 + 0.8 * arch);
        gain * pressure * (0.77 + 0.19 * tremor) * (0.53 * fold + 0.76 * chest + 0.32 * nose)
    });
}

pub(super) fn thornback(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // Paired wet snorts. The second catches in the throat as the tusks
    // knock together. A wounded animal jumps straight into a pinched squeal.
    let air = (t.sr / 48_000.0).sqrt();
    let snort = |t: &mut Take, at, len, gain, pitch: [f32; 3]| {
        t.puff(at, gain * 1.8 * air, 0.004, 0.034, 1340.0 * tune, 1.8, 1);
        growl(t, at, len, gain, pitch.map(|v| v * tune), [390.0, 770.0], 24.0 * tune);
    };
    match cry {
        Cry::Call => {
            snort(&mut t, 0.0, 0.123, 0.82, [125.0, 26.0, 84.0]);
            let at = t.r.range(0.156, 0.202);
            t.strike(at, 0.52, 398.0 * tune, &[(1.0, 1.0, 0.019), (3.3, 0.67, 0.012), (5.8, 0.38, 0.008)]);
            snort(&mut t, at + 0.012, 0.34, 1.0, [85.0, 71.0, 63.0]);
            t.done(0.63)
        }
        Cry::Wound => {
            let len = t.r.range(0.127, 0.184);
            let squeal = t.r.range(132.0, 246.0);
            snort(&mut t, 0.0, len, 1.0, [295.0, squeal, 131.0]);
            t.done(0.54)
        }
        Cry::Slain => {
            snort(&mut t, 0.12, 0.54, 1.0, [178.0, 9.0, 53.0]);
            // Shoulder hits the earth and dry spines drag through the leaves.
            t.strike(0.48, 0.93, 79.0 * tune, &[(1.0, 1.0, 0.068), (2.12, 0.55, 0.042)]);
            for i in 0..7 {
                let at = 0.47 + i as f32 * 0.025 + t.r.f() * 0.019;
                let hz = t.r.range(1100.0, 3200.0);
                t.puff(at, 0.64 * air, 0.003, 0.025, hz, 1.2, 1);
            }
            t.done(0.64)
        }
    }
}

pub(super) fn glasswing(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // Scythes crossing, then two vibrating panes. Both the carrier and
    // the wing beats climb on the warning and lose speed on a break.
    let shard = |t: &mut Take, at, gain, hz| {
        t.strike(at, gain, hz, &[(1.0, 1.0, 0.056), (1.62, 0.45, 0.039), (2.34, 0.28, 0.023)]);
    };
    let (at, len, from, to, peak) = match cry {
        Cry::Call => {
            shard(&mut t, 0.0, 0.67, 1470.0 * tune);
            shard(&mut t, 0.048, 0.56, 2050.0 * tune);
            (0.082, 0.32, 815.0, 1630.0, 0.44)
        }
        Cry::Wound => {
            let hz = t.r.range(1840.0, 2340.0) * tune;
            shard(&mut t, 0.0, 0.82, hz);
            (0.0, t.r.range(0.085, 0.136), 1890.0, 704.0, 0.46)
        }
        Cry::Slain => {
            let mut at = 0.25;
            for i in 0..13 {
                let hz = t.r.range(1190.0, 3050.0);
                shard(&mut t, at, 0.53 * 0.89f32.powi(i), hz);
                at += t.r.range(0.014, 0.042) + 0.002 * i as f32;
            }
            (0.11, 0.45, 1370.0, 375.0, 0.48)
        }
    };
    let sr = t.sr;
    let mut phase = 0.0;
    let mut wing = 0.0;
    let mut hiss = Svf::default();
    let split = t.r.range(1.013, 1.026);
    t.add(at, len, |x, r| {
        let u = x / len;
        let hz = (from + (to - from) * u) * tune;
        wing += (12.0 + 0.034 * hz) / sr;
        phase += hz * (1.0 + 0.019 * sine(wing)) / sr;
        let bow = 0.62 + 0.38 * sine(wing);
        let edge = hiss.run(r.n(), hz * 1.6, 2.4, sr).1;
        let panes = sine(phase) + 0.37 * sine(phase * split);
        (0.66 * panes + 0.29 * edge) * bow * (PI * u).sin()
    });
    t.done(peak)
}

pub(super) fn bellkeeper(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // Hammer knock and bronze modes: hum, prime, minor third, fifth,
    // a split nominal and a bright lip that dies away before the body.
    let bell = |t: &mut Take, at, gain, hz: f32, decay: f32| {
        t.puff(at, gain * (t.sr / 48_000.0).sqrt(), 0.001, 0.013, 2260.0, 1.1, 1);
        t.strike(
            at,
            gain,
            hz * tune,
            &[
                (0.50, 0.75, decay),
                (1.0, 1.0, decay * 0.93),
                (1.2, 0.57, decay * 0.81),
                (1.5, 0.21, decay * 0.69),
                (2.0, 0.51, decay * 0.58),
                (2.017, 0.36, decay * 0.52),
                (2.74, 0.29, decay * 0.38),
                (4.11, 0.22, decay * 0.17),
            ],
        );
    };
    match cry {
        Cry::Call => {
            t.strike(0.0, 0.89, 276.0 * tune, &[(1.0, 1.0, 0.034), (3.12, 0.58, 0.019), (7.2, 0.41, 0.012)]);
            let at = t.r.range(0.054, 0.083);
            bell(&mut t, at, 1.0, 299.0, 0.186);
            t.done(0.68)
        }
        Cry::Wound => {
            let plate = t.r.range(398.0, 532.0);
            let rebound = t.r.range(0.034, 0.072);
            bell(&mut t, 0.0, 1.0, plate, 0.038);
            bell(&mut t, rebound, 0.33, 710.0, 0.021);
            t.done(0.56)
        }
        Cry::Slain => {
            bell(&mut t, 0.12, 1.0, 199.0, 0.31);
            // The breastplate pitches over. The clapper bounces twice.
            for (at, gain, hz) in [(0.51, 0.61, 138.0), (0.79, 0.35, 241.0), (0.94, 0.16, 241.0)] {
                bell(&mut t, at, gain, hz, 0.12);
            }
            t.done(0.72)
        }
    }
}

pub(super) fn elderbloom(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // Three throats with different mouths, breath rhythms and pitch bends.
    // They fan up from the root, recoil together, or wilt from the top down.
    let air = (t.sr / 48_000.0).sqrt();
    let (at, gap, len, peak) = match cry {
        Cry::Call => (0.0, t.r.range(0.088, 0.110), 0.49, 0.73),
        Cry::Wound => (0.0, t.r.range(0.009, 0.028), t.r.range(0.128, 0.165), 0.60),
        Cry::Slain => (0.122, 0.236, 0.79, 0.72),
    };
    for (i, (hz, lift, vowel)) in [(68.0, 34.0, 338.0), (102.0, 75.0, 701.0), (154.0, 125.0, 1070.0)].into_iter().enumerate() {
        let head = i as f32;
        let (offset, pitch) = match cry {
            Cry::Call => (head, [hz, lift, hz * 1.36]),
            Cry::Wound => (head, [hz * 2.7, lift, hz * 1.36]),
            Cry::Slain => (2.0 - head, [hz * 1.52, -0.22 * lift, hz * 0.64]),
        };
        let start = at + offset * gap;
        let gain = 1.0 - head * 0.14;
        t.puff(start, air * gain * 1.22, 0.004, len * 0.12, 880.0 + 550.0 * head, 1.5, 1);
        growl(&mut t, start, len, gain, pitch.map(|v| v * tune), [vowel * 0.61, vowel], 12.0 + head * 3.2);
    }
    if matches!(cry, Cry::Slain) {
        // Stems splitting under the weight of the last head.
        for (at, gain) in [(0.86, 0.47), (0.95, 0.62), (1.02, 0.86)] {
            t.strike(at, gain, 68.0 * tune, &[(1.0, 1.0, 0.10), (2.42, 0.55, 0.033), (6.2, 0.34, 0.016)]);
            t.puff(at, gain * air, 0.003, 0.071, 1320.0, 1.0, 1);
        }
    }
    t.done(peak)
}

pub(super) fn sunspindle(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // Alternating teeth of the escapement against a spinning, buzzing rotor.
    // A hit jams the spring. On defeat the gaps widen until it clicks shut.
    let (at, len, from, to, count, mut gap, ratio, peak) = match cry {
        Cry::Call => (0.0, 0.52, 194.0, 683.0, 10, 0.086, 0.85, 0.59),
        Cry::Wound => (0.0, t.r.range(0.107, 0.152), 861.0, 213.0, 3, t.r.range(0.023, 0.043), 1.21, 0.53),
        Cry::Slain => (0.11, 1.08, 551.0, 62.0, 13, 0.023, 1.19, 0.64),
    };
    let mut tick = at;
    for i in 0..count {
        let hz = if i % 2 == 0 { 525.0 } else { 794.0 };
        t.strike(tick, 0.62, hz * tune, &[(1.0, 1.0, 0.017), (2.65, 0.68, 0.010), (4.37, 0.37, 0.006)]);
        t.puff(tick, 0.72 * (t.sr / 48_000.0).sqrt(), 0.001, 0.009, 2560.0, 1.2, 1);
        tick += gap;
        gap *= ratio;
    }
    let sr = t.sr;
    let mut phase = 0.0;
    t.add(at, len, |x, _| {
        let u = x / len;
        phase += (from + (to - from) * u) * tune / sr;
        let teeth = sine(phase * 0.125);
        let rotor = sine(phase + 0.16 * sine(2.04 * phase)) + 0.36 * sine(phase * 1.5);
        rotor * (0.39 + 0.18 * teeth) * (PI * u).sin()
    });
    if matches!(cry, Cry::Slain) {
        t.strike(tick, 0.59, 141.0 * tune, &[(1.0, 1.0, 0.057), (3.03, 0.54, 0.035), (9.13, 0.34, 0.018)]);
    }
    t.done(peak)
}

pub(super) fn stormcrown(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // A hollow owl interval over a much larger, answering throat. Rime
    // cracks along the wings and the final note trails off into wind.
    let air = (t.sr / 48_000.0).sqrt();
    let hoot = |p| sine(p) + 0.19 * sine(3.0 * p);
    let (at, len, from, to, peak) = match cry {
        Cry::Call => {
            t.slide(0.0, 0.142, 0.85, 326.0 * tune, 254.0 * tune, 0.037, 9.0, hoot);
            t.puff(0.0, air, 0.007, 0.042, 1660.0, 1.4, 1);
            (t.r.range(0.185, 0.228), 0.46, 471.0, 238.0, 0.58)
        }
        Cry::Wound => (0.0, t.r.range(0.131, 0.169), t.r.range(641.0, 808.0), 317.0, 0.53),
        Cry::Slain => (0.116, 1.17, 394.0, 92.0, 0.60),
    };
    t.slide(at, len, 0.8, from * tune, to * tune, 0.049, 6.3, hoot);
    growl(&mut t, at, len, 0.82, [from * 0.25 * tune, 22.0, to * 0.25 * tune], [292.0, 463.0], 8.6);
    t.puff(at, air * 1.76, 0.006, len * 0.21, 530.0, 1.7, 0);
    for i in 0..5 {
        let hz = t.r.range(1340.0, 2980.0);
        let delay = i as f32 * len * 0.16;
        t.strike(at + delay, 0.20, hz, &[(1.0, 1.0, len * 0.078), (1.87, 0.41, len * 0.043)]);
    }
    t.done(peak)
}

pub(super) fn moonwake(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    // Two voices on one breath. The chest sounds through the whole bend,
    // while the higher whistle peels away from its harmonics. The fifth
    // in the warning returns in the long upper line of the finale.
    let sr = t.sr;
    let air = (sr / 48_000.0).sqrt();
    let (at, len, low, high, peak) = match cry {
        Cry::Call => {
            // A pair of close sonar clicks cuts through the wind before the swell.
            t.strike(0.0, 0.63, 173.0 * tune, &[(1.0, 1.0, 0.048), (3.4, 0.54, 0.022), (7.2, 0.30, 0.009)]);
            let reply = t.r.range(0.035, 0.061);
            t.strike(reply, 0.40, 353.0 * tune, &[(1.0, 1.0, 0.025), (3.7, 0.32, 0.012)]);
            (0.0, t.r.range(0.78, 0.82), [93.0, 62.0, 49.0], [248.0, 372.0, 553.0], 0.48)
        }
        Cry::Wound => {
            t.puff(0.0, 1.24 * air, 0.002, 0.018, 1670.0, 1.1, 1);
            t.strike(0.0, 0.64, 259.0 * tune, &[(1.0, 1.0, 0.027), (2.76, 0.40, 0.017)]);
            let crest = t.r.range(640.0, 935.0);
            (0.0, t.r.range(0.15, 0.20), [184.0, 231.0, 84.0], [473.0, crest, 217.0], 0.50)
        }
        Cry::Slain => {
            // The body sinks away. Only the climbing whistle and a few slow
            // reflections between the spires remain above it.
            for (at, hz, gain) in [(0.80, 331.0, 0.22), (1.01, 497.0, 0.20), (1.23, 662.0, 0.17), (1.40, 993.0, 0.10)] {
                t.strike(at, gain, hz * tune, &[(1.0, 1.0, 0.18), (2.01, 0.34, 0.11), (3.0, 0.11, 0.076)]);
            }
            (0.12, 1.48, [124.0, 72.0, 38.0], [248.0, 332.0, 994.0], 0.49)
        }
    };
    let bend = t.r.range(0.32, 0.47);
    let drift = t.r.range(3.1, 4.7);
    let (mut chest, mut song) = (0.0, 0.0);
    let mut breath = Svf::default();
    t.add(at, len, |x, r| {
        let u = x / len;
        let curve = |[a, b, c]: [f32; 3]| {
            let (start, end, v) = if u < bend { (a, b, u / bend) } else { (b, c, (u - bend) / (1.0 - bend)) };
            (start + (end - start) * v * v * (3.0 - 2.0 * v)) * tune
        };
        let pulse = sine(x * drift);
        chest += curve(low) * (1.0 + 0.026 * pulse) / sr;
        song += curve(high) * (1.0 - 0.013 * pulse + 0.006 * sine(x * 8.3)) / sr;
        let swell = (PI * u).sin();
        let body = sine(chest) + 0.61 * sine(chest * 2.0) + 0.34 * sine(chest * 3.0);
        let whistle = sine(song) + 0.25 * sine(song * 2.0 + 0.10 * pulse);
        let mist = breath.run(r.n(), 330.0 + 820.0 * swell, 2.7, sr).1 * air;
        let attack = (x * 90.0).min(1.0);
        let fall = if matches!(cry, Cry::Slain) { (1.0 - u).powi(2) } else { 1.0 - u };
        let lift = if matches!(cry, Cry::Wound) { 0.69 } else { 0.36 };
        (0.62 + 0.38 * swell) * body * attack * fall + (lift * whistle + 0.26 * mist) * swell * (0.88 + 0.12 * pulse)
    });
    t.done(peak)
}

pub(super) fn kilnheart(mut t: Take, cry: Cry, tune: f32) -> Vec<f32> {
    let sr = t.sr;
    let air = (sr / 48_000.0).sqrt();
    // A thick bronze head against the hollow shell. The hinge damps the
    // high modes almost immediately, leaving the low plate flexing.
    let hammer = |t: &mut Take, at, hz: f32, gain| {
        t.strike(at, gain, hz * tune, &[(1.0, 1.0, 0.066), (2.43, 0.65, 0.048), (5.71, 0.56, 0.031), (9.13, 0.4, 0.018)]);
        t.puff(at, gain * air, 0.001, 0.012, 2350.0, 1.4, 1);
    };
    let (at, len, start, end, peak) = match cry {
        Cry::Call => {
            // Both hammers lock back. Three links skip through the grate
            // before the fire catches. A hard stop leaves the slam clear.
            hammer(&mut t, 0.0, 182.0, 0.84);
            let lock = t.r.range(0.113, 0.135);
            hammer(&mut t, lock, 121.0, 1.0);
            for delay in [0.07, 0.108, 0.137] {
                let hz = t.r.range(1330.0, 1790.0);
                t.strike(lock + delay, 0.38, hz, &[(1.0, 1.0, 0.016), (1.72, 0.48, 0.011)]);
            }
            hammer(&mut t, 0.734, 147.0, 0.48);
            (0.206, 0.55, 60.0, 103.0, 0.63)
        }
        Cry::Wound => {
            // A dent, a loose rivet jumping and steam through a split pipe.
            let hz = t.r.range(310.0, 438.0);
            hammer(&mut t, 0.0, hz, 1.0);
            let bounce = t.r.range(0.038, 0.067);
            t.strike(bounce, 0.39, hz * 3.8, &[(1.0, 1.0, 0.026), (1.76, 0.42, 0.014)]);
            t.puff(0.018, 1.54 * air, 0.016, 0.038, 2180.0 * tune, 1.5, 1);
            t.slide(0.0, 0.114, 0.82, 195.0 * tune, 69.0, 0.0, 0.0, sine);
            return t.done(0.54);
        }
        Cry::Slain => {
            // The draught reverses, the arms drop out of step and the
            // shell hits the floor. A last fan of slag cools to a hiss.
            t.puff(0.116, 1.58 * air, 0.014, 0.19, 695.0, 1.4, 1);
            hammer(&mut t, 0.58, 121.0, 0.75);
            hammer(&mut t, 0.794, 182.0, 0.66);
            hammer(&mut t, 0.975, 82.0, 0.97);
            t.slide(0.966, 0.31, 0.85, 79.0, 39.0, 0.024, 11.0, sine);
            t.puff(1.0, 1.37 * air, 0.045, 0.14, 1460.0, 1.2, 1);
            for i in 0..8 {
                let delay = i as f32 * 0.063 + t.r.f() * 0.039;
                let hz = t.r.range(1240.0, 3030.0);
                t.strike(1.04 + delay, 0.34 - 0.5 * delay, hz, &[(1.0, 1.0, 0.024)]);
            }
            (0.114, 0.91, 123.0, 42.0, 0.65)
        }
    };
    // A pair of flues beating against the fundamental of the firebox.
    // Its air intake opens with the pitch, then chokes as the grate closes.
    let (mut core, mut pipe) = (0.0, 0.0);
    let mut grate = Svf::default();
    let flutter = t.r.range(8.0, 12.0);
    t.add(at, len, |x, r| {
        let u = x / len;
        let pulse = sine(x * flutter + 0.09 * sine(3.0 * x));
        let hz = (start + (end - start) * u + 3.8 * pulse) * tune;
        core += hz / sr;
        pipe += (hz * 3.0 + 5.3) / sr;
        let pressure = (x * 19.0).min(1.0) * ((len - x) * 9.0).min(1.0) * (0.85 + 0.15 * pulse);
        let fire = grate.run(r.n(), 4.7 * hz + 490.0 * u, 1.9, sr).1 * air;
        let drone = sine(core) + 0.62 * sine(2.0 * core) + 0.36 * (sine(pipe) + sine(3.0 * core));
        pressure * (0.71 * drone + 1.36 * fire)
    });
    t.done(peak)
}
