//! Embedded mono effects. Only decode when loading a voice or ambience layer.

struct Clip {
    name: &'static str,
    offset: usize,
    frames: usize,
    looped: bool,
}

include!("../../../../assets/audio/foley.rs");
static BANK: &[u8] = include_bytes!("../../../../assets/audio/foley.ima");
const FRAMES: usize = 1 + (BLOCK - 4) * 2;

// Additional banks use the same decoder, so they can be installed
// independently and rebuilt from just their own original takes.
macro_rules! sound_pack {
    ($module:ident, $name:literal) => {
        pub(super) mod $module {
            use super::Clip;
            include!(concat!("../../../../assets/audio/", $name, "/foley.rs"));
            static BANK: &[u8] = include_bytes!(concat!("../../../../assets/audio/", $name, "/foley.ima"));
            const _: () = assert!(BLOCK == super::BLOCK);

            pub(in crate::audio) fn count(name: &str) -> usize {
                super::group(CLIPS, name).len()
            }

            pub(in crate::audio) fn samples(name: &str, take: usize, rate: f32) -> Option<Vec<f32>> {
                super::read(BANK, super::group(CLIPS, name).get(take)?, RATE, rate)
            }

            #[test]
            fn validates_entire_pack() {
                super::tests::check(BANK, CLIPS, RATE, count, samples);
            }
        }
    };
}

fn group(clips: &'static [Clip], name: &str) -> &'static [Clip] {
    let tail = &clips[clips.partition_point(|c| c.name < name)..];
    &tail[..tail.partition_point(|c| c.name == name)]
}

pub(super) fn count(name: &str) -> usize {
    group(CLIPS, name).len()
}

pub(super) fn samples(name: &str, take: usize, rate: f32) -> Option<Vec<f32>> {
    read(BANK, group(CLIPS, name).get(take)?, RATE, rate)
}

fn read(bank: &[u8], clip: &Clip, source_rate: usize, rate: f32) -> Option<Vec<f32>> {
    if !(1.0..=768_000.0).contains(&rate) {
        return None;
    }
    let bytes = clip.frames.div_ceil(FRAMES) * BLOCK;
    let data = bank.get(clip.offset..clip.offset + bytes)?;
    let mut pcm = Vec::with_capacity(clip.frames + 3);
    for block in data.as_chunks::<BLOCK>().0 {
        decode(block, (clip.frames - pcm.len()).min(FRAMES), &mut pcm);
    }
    let len = (clip.frames as f64 * rate as f64 / source_rate as f64).round() as usize;
    if len == 0 {
        return None;
    }
    if len != pcm.len() {
        pcm = resample(pcm, len, clip.looped);
    }
    // ADPCM prediction and cubic interpolation can each overshoot the master.
    // Preserve the waveform by attenuating the whole take in that case.
    let peak = pcm.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
    if peak > 0.75 {
        let scale = 0.7499 / peak;
        for v in &mut pcm {
            *v *= scale;
        }
    }
    Some(pcm)
}

sound_pack!(adventures, "adventures");

// Mono IMA WAV blocks store one full sample and step index, followed by
// two differences per byte, low nibble first. Discard final block padding.
fn decode(block: &[u8], frames: usize, out: &mut Vec<f32>) {
    const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    const STEP: [i32; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97,
        107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
        876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871,
        5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623,
        27086, 29794, 32767,
    ];
    let mut sample = i16::from_le_bytes([block[0], block[1]]) as i32;
    let mut index = block[2] as i32;
    out.push(sample as f32 / 32768.0);
    for code in block[4..].iter().flat_map(|b| [b & 15, b >> 4]).take(frames - 1) {
        let step = STEP[index as usize];
        let mut delta = step >> 3;
        if code & 1 != 0 {
            delta += step >> 2;
        }
        if code & 2 != 0 {
            delta += step >> 1;
        }
        if code & 4 != 0 {
            delta += step;
        }
        sample = (sample + if code & 8 == 0 { delta } else { -delta }).clamp(-32768, 32767);
        index = (index + INDEX[(code & 7) as usize]).clamp(0, 88);
        out.push(sample as f32 / 32768.0);
    }
}

fn resample(mut x: Vec<f32>, len: usize, looped: bool) -> Vec<f32> {
    // Catmull-Rom interpolation. Fit exactly one period to the rounded
    // output length and wrap the filter taps across the loop boundary.
    let n = x.len();
    let before = if looped { x[n - 1] } else { 0.0 };
    if looped {
        x.extend_from_within(..2);
    } else {
        x.extend([0.0, 0.0]);
    }
    let step = n as f64 / len as f64;
    let mut out = Vec::with_capacity(len);
    for j in 0..len {
        let at = j as f64 * step;
        let i = at as usize;
        let t = (at - i as f64) as f32;
        let a = if i == 0 { before } else { x[i - 1] };
        let [b, c, d] = [x[i], x[i + 1], x[i + 2]];
        let u = 2.0 * a - 5.0 * b + 4.0 * c - d;
        let v = 3.0 * (b - c) + d - a;
        out.push(b + 0.5 * t * (c - a + t * (u + t * v)));
    }
    out
}

sound_pack!(fleet, "fleet");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ima_matches_ffmpeg() {
        // Reference decode of a block exercising all nibbles and saturation.
        let mut out = Vec::new();
        decode(
            &[
                0x34, 0x12, 42, 0, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe, 0xff, 0x77,
            ],
            21,
            &mut out,
        );
        let expected = [
            4660, 4711, 4849, 5059, 5326, 5639, 6102, 6904, 8546, 8312, 7673, 6703, 5470, 4028, 1894, -1798, -9346,
            -25526, -32768, 28668, 32767,
        ];
        assert_eq!(out, expected.map(|s| s as f32 / 32768.0));
    }

    #[test]
    fn lookup_and_rates() {
        assert_eq!(count(""), 0);
        assert!(samples("unknown", 0, 48000.0).is_none());
        let name = CLIPS[0].name;
        assert!(samples(name, count(name), 48000.0).is_none());
        for rate in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MAX] {
            assert!(samples(name, 0, rate).is_none());
        }
        for rate in [24000.0, 32000.0, 44100.0, 48000.0, 96000.0] {
            let pcm = samples(name, 0, rate).unwrap();
            assert_eq!(pcm.len(), (CLIPS[0].frames * rate as usize + RATE / 2) / RATE);
        }
    }

    #[test]
    fn every_take_decodes_with_headroom_and_smooth_edges() {
        check(BANK, CLIPS, RATE, count, samples);
    }

    pub(super) fn check(
        data: &[u8],
        entries: &[Clip],
        rate: usize,
        count: fn(&str) -> usize,
        samples: fn(&str, usize, f32) -> Option<Vec<f32>>,
    ) {
        assert!(!data.is_empty());
        assert!(entries.windows(2).all(|pair| pair[0].name <= pair[1].name));
        let mut offset = 0;
        for clips in entries.chunk_by(|a, b| a.name == b.name) {
            assert_eq!(count(clips[0].name), clips.len());
            for (take, clip) in clips.iter().enumerate() {
                let name = clip.name;
                assert_eq!(clip.offset, offset);
                offset += clip.frames.div_ceil(FRAMES) * BLOCK;
                let x = samples(name, take, 48000.0).unwrap();
                assert_eq!(x.len(), (clip.frames * 48000 + rate / 2) / rate);
                assert!(x.iter().all(|v| v.abs() <= 0.75), "{name} {take}");
                assert!(x.iter().any(|v| v.abs() > 0.05), "{name} {take}");
                let mean = x.iter().sum::<f32>() / x.len() as f32;
                assert!(mean.abs() < 0.01, "{name} {take}");
                let last = x[x.len() - 1];
                if clip.looped {
                    assert!((x[0] - last).abs() < 0.04, "{name} {take}");
                } else {
                    assert!(x[0] == 0.0 && last.abs() < 0.01, "{name} {take}");
                }
            }
        }
        assert_eq!(offset, data.len());
    }
}
