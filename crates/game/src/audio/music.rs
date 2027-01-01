//! The score follows the player. A change of scenery must persist for a few
//! seconds, but a fight can interrupt immediately. Suspended recordings keep
//! their place so briefly visiting a cave never restarts the same opening.

mod stream;
#[cfg(test)]
mod tests;

use super::{Air, Shuffle};
use fellspar_core::worldgen::Dimension;
use stream::Stream;

pub(super) mod world {
    use super::Track;
    include!("../../../../assets/audio/score.rs");
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Day,
    Night,
    Deep,
    Danger,
}

pub(super) struct Track {
    pub(super) name: &'static str,
    data: &'static [u8],
    gain: f32,
}

impl Track {
    #[cfg(test)]
    pub(super) fn duration(&self) -> u64 {
        nanomp3::SliceReader::<f32>::new(self.data).total_samples().unwrap() / 48_000
    }

    pub(super) const fn new(name: &'static str, bank: &'static [u8], start: usize, len: usize, gain: f32) -> Self {
        let (_, tail) = bank.split_at(start);
        let (data, _) = tail.split_at(len);
        Self { name, data, gain }
    }
}

impl PartialEq for Track {
    fn eq(&self, other: &Self) -> bool { self.name == other.name }
}

impl Eq for Track {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scene {
    Title,
    Day,
    Shore,
    Snow,
    Rain,
    Night,
    Deep,
    Cinder,
    Aether,
    Peril,
    Featured(&'static Track),
    Record(&'static Track),
}

impl Scene {
    pub(super) fn landscape(mood: Mood, dimension: Dimension, air: Air, cold: bool) -> Self {
        match (mood, dimension) {
            (Mood::Danger, _) => Self::Peril,
            (_, Dimension::Cinder) => Self::Cinder,
            (_, Dimension::Aether) => Self::Aether,
            (Mood::Deep, _) => Self::Deep,
            _ if air.rain > 0.26 => Self::Rain,
            (Mood::Night, _) => Self::Night,
            _ if cold => Self::Snow,
            _ if air.shore > 0.57 => Self::Shore,
            _ => Self::Day,
        }
    }

    fn urgent(self) -> bool {
        matches!(self, Self::Peril | Self::Featured(_) | Self::Record(_))
    }

    fn settle(self, previous: Option<Self>) -> f32 {
        if matches!(self, Self::Title | Self::Featured(_) | Self::Record(_)) || matches!(previous, Some(Self::Record(_))) {
            return 0.0;
        }
        if self == Self::Peril {
            // Don't start a second battle cue during the post-victory calm timer.
            return if matches!(previous, Some(Self::Featured(_))) { 5.2 } else { 0.26 };
        }
        match previous {
            None => 2.2, // Leave space for the first steps and weather.
            Some(Self::Title | Self::Peril | Self::Featured(_)) => 0.45,
            _ if matches!(self, Self::Cinder | Self::Aether) => 0.75,
            _ => 5.5,
        }
    }
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}

pub(super) struct Composer {
    pub(super) journey: Option<&'static Track>,
    pub(super) encounter: Option<&'static Track>,
    pub(super) record: Option<(&'static Track, [f32; 2])>,
    sr: f32,
    rng: Rng,
    // Shuffle each biome independently, including across interruptions.
    pools: [Shuffle; 3],
    paused: [Option<usize>; 3],
    requested: Scene,
    current: Option<Scene>,
    settle: u32,
    rest: u32,
    // Only the active tracks are visited per sample. A silent track keeps
    // just the decoder and one frame of PCM, regardless of its duration.
    streams: Vec<Stream>,
    audible: u64,
    lead: Option<usize>,
}

impl Composer {
    pub(super) fn new(sr: f32, seed: u32) -> Self {
        Self {
            journey: None,
            encounter: None,
            record: None,
            sr,
            rng: Rng(seed | 1),
            pools: std::array::from_fn(|_| Shuffle::default()),
            paused: [None; 3],
            requested: Scene::Day,
            current: None,
            settle: (Scene::Day.settle(None) * sr) as u32,
            rest: 0,
            streams: Vec::with_capacity(64),
            audible: 0,
            lead: None,
        }
    }

    pub(super) fn listen(&mut self, mood: Mood, dimension: Dimension, air: Air, title: bool, cold: bool) {
        let scene = if title {
            Scene::Title
        } else if let Some(track) = self.encounter.or(self.journey) {
            Scene::Featured(track)
        } else if let Some((track, _)) = self.record {
            Scene::Record(track)
        } else {
            Scene::landscape(mood, dimension, air, cold)
        };
        self.request(scene);
    }

    fn request(&mut self, scene: Scene) {
        if scene == self.requested { return; }
        self.requested = scene;
        self.settle = (scene.settle(self.current) * self.sr) as u32;
        // A brief chase after a boss falls should not extend its battle music.
        if scene == Scene::Peril && matches!(self.current, Some(Scene::Featured(_))) {
            self.fade_out(1.45);
        }
    }

    fn pick(&mut self, pool: usize, n: usize) -> usize {
        *self.paused[pool].get_or_insert_with(|| self.pools[pool].draw(n, self.rng.next()))
    }

    fn choose(&mut self) -> &'static Track {
        use world::*;
        match self.requested {
            Scene::Day => [&BROOK, &ORCHARD, &FIELDS][self.pick(0, 3)],
            Scene::Night => [&NOCTURNE, &STARS][self.pick(1, 2)],
            Scene::Deep => [&CAVERN, &VEIN][self.pick(2, 2)],
            Scene::Shore => &HARBOR,
            Scene::Title => &TITLE,
            Scene::Snow => &SNOW,
            Scene::Rain => &RAIN,
            Scene::Cinder => &LAVA,
            Scene::Aether => &AETHER,
            Scene::Peril => &PERIL,
            Scene::Featured(track) | Scene::Record(track) => track,
        }
    }

    fn fade_out(&mut self, seconds: f32) {
        if let Some(i) = self.lead.take() {
            self.streams[i].fade(-1.0 / (self.sr * seconds));
        }
    }

    fn change(&mut self) {
        let track = self.choose();
        let urgent = self.requested.urgent();
        let leaving = self.current.is_some_and(Scene::urgent);
        let record = matches!(self.requested, Scene::Record(_));
        self.fade_out(if record || matches!(self.current, Some(Scene::Record(_))) {
            0.35
        } else if urgent {
            0.65
        } else if leaving {
            1.65
        } else {
            2.8
        });
        // The needle and the score may be playing the same piece. Give
        // them independent cursors so neither can skip or rewind the other.
        let i = self.streams.iter().position(|v| v.track == track && v.balance.is_some() == record).unwrap_or_else(|| {
            // The complete score fits in the initial allocation.
            let i = self.streams.len();
            assert!(i < 64);
            self.streams.push(Stream::new(track, self.sr));
            i
        });
        let fade_in = if urgent { 0.26 } else if self.current.is_none() { 0.9 } else { 2.4 };
        if record && self.audible & (1 << i) == 0 {
            self.streams[i].rewind();
            self.streams[i].balance = Some(self.record.map_or([1.0; 2], |(_, b)| b));
        }
        self.streams[i].fade(1.0 / (self.sr * fade_in));
        self.audible |= 1 << i;
        self.current = Some(self.requested);
        self.lead = Some(i);
        self.rest = 0;
    }

    pub(super) fn next(&mut self) -> (f32, f32) {
        if self.current != Some(self.requested) {
            if self.settle == 0 { self.change(); } else { self.settle -= 1; }
        } else if self.lead.is_none() {
            if self.rest == 0 { self.change(); } else { self.rest -= 1; }
        }
        let (mut l, mut r) = (0.0, 0.0);
        let mut active = self.audible;
        while active != 0 {
            let i = active.trailing_zeros() as usize;
            active &= active - 1;
            if let Some([a, b]) = self.streams[i].next() {
                // A fading record keeps its last position. Resetting it to
                // centre as we walk out of earshot would cause a loud swell.
                if let Some(balance) = &mut self.streams[i].balance {
                    if self.lead == Some(i) && let Some((_, target)) = self.record && *balance != target {
                        for (ear, goal) in balance.iter_mut().zip(target) {
                            *ear += (goal - *ear).clamp(-5.0 / self.sr, 5.0 / self.sr);
                        }
                    }
                    l += a * balance[0];
                    r += b * balance[1];
                } else {
                    l += a;
                    r += b;
                }
            } else {
                self.audible &= !(1 << i);
                if self.lead == Some(i) {
                    self.lead = None;
                    match self.current {
                        Some(Scene::Day) => self.paused[0] = None,
                        Some(Scene::Night) => self.paused[1] = None,
                        Some(Scene::Deep) => self.paused[2] = None,
                        _ => {}
                    }
                    // Let the natural soundscape breathe between longer pieces.
                    let seconds = match self.current {
                        Some(Scene::Peril | Scene::Featured(_)) => 0.35,
                        Some(Scene::Title) => 4.0,
                        Some(Scene::Record(_)) => 1.0,
                        _ => 16.0 + self.rng.f() * 18.0,
                    };
                    self.rest = (seconds * self.sr) as u32;
                }
            }
        }
        (l, r)
    }
}

const ROOM_DELAYS_MS: [f32; 8] = [41.3, 47.9, 53.7, 61.1, 68.3, 74.9, 83.1, 91.7];

/// A feedback network of eight delays: a large, soft room.
pub struct Room {
    lines: [Vec<f32>; 8],
    at: [usize; 8],
    damp: [f32; 8],
    cutoff: f32,
}

impl Room {
    pub fn new(sr: f32) -> Room {
        Room { lines: ROOM_DELAYS_MS.map(|m| vec![0.0; (m * 0.001 * sr) as usize + 1]), at: [0; 8], damp: [0.0; 8], cutoff: 1.0 - 0.58_f32.powf(44_100.0 / sr) }
    }
    pub fn run(&mut self, l: f32, r: f32, decay: f32) -> (f32, f32) {
        let mut v = [0.0f32; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            let x = self.lines[i][self.at[i]];
            let y = self.damp[i] + (x - self.damp[i]) * self.cutoff;
            // Keep a long silent tail out of subnormal arithmetic.
            self.damp[i] = if y.abs() < 1e-20 { 0.0 } else { y };
            v[i] = self.damp[i];
            sum += v[i];
        }
        let sum = sum * 0.25;
        for i in 0..8 {
            // Householder mixing keeps energy constant before decay.
            let input = if i & 1 == 0 { l } else { r };
            let line = &mut self.lines[i];
            line[self.at[i]] = input * 0.5 + (v[i] - sum) * decay;
            self.at[i] += 1;
            if self.at[i] == line.len() {
                self.at[i] = 0;
            }
        }
        ((v[0] + v[2] - v[4] + v[6]) * 0.5, (v[1] + v[3] - v[5] + v[7]) * 0.5)
    }
}

/// Three independent rooms share a delay clock. Pack effects, environment
/// and score into SIMD lanes; there is no mixing between sources. The
/// fourth lane stays zero. Feedback sums retain the original tap order,
/// and each source still has exactly the same delay lengths and damping.
pub(super) struct MixerRoom {
    lines: [Vec<glam::Vec4>; 8],
    at: [usize; 8],
    damp: [glam::Vec4; 8],
    cutoff: f32,
}

impl MixerRoom {
    pub(super) fn new(sr: f32) -> Self {
        Self {
            lines: ROOM_DELAYS_MS.map(|m| vec![glam::Vec4::ZERO; (m * 0.001 * sr) as usize + 1]),
            at: [0; 8],
            damp: [glam::Vec4::ZERO; 8],
            cutoff: 1.0 - 0.58_f32.powf(44_100.0 / sr),
        }
    }

    pub(super) fn run(&mut self, l: glam::Vec4, r: glam::Vec4, decay: f32) -> (glam::Vec4, glam::Vec4) {
        use glam::Vec4;
        let mut sum = Vec4::ZERO;
        for i in 0..8 {
            let x = self.lines[i][self.at[i]];
            let y = self.damp[i] + (x - self.damp[i]) * self.cutoff;
            self.damp[i] = Vec4::select(y.abs().cmplt(Vec4::splat(1e-20)), Vec4::ZERO, y);
            sum += self.damp[i];
        }
        let sum = sum * 0.25;
        for i in 0..8 {
            let input = if i & 1 == 0 { l } else { r };
            let line = &mut self.lines[i];
            line[self.at[i]] = input * 0.5 + (self.damp[i] - sum) * decay;
            self.at[i] += 1;
            if self.at[i] == line.len() {
                self.at[i] = 0;
            }
        }
        let v = self.damp;
        ((v[0] + v[2] - v[4] + v[6]) * 0.5, (v[1] + v[3] - v[5] + v[7]) * 0.5)
    }
}

#[cfg(test)]
pub(super) fn check_album(bank: &[u8], tracks: &[&Track]) {
    let mut offset = 0;
    for (i, track) in tracks.iter().enumerate() {
        let name = track.name;
        assert!(!name.is_empty() && tracks[..i].iter().all(|other| other.name != name));
        assert_eq!(track.data.as_ptr(), bank[offset..].as_ptr(), "{name}");
        offset += track.data.len();
        let mut reader = nanomp3::SliceReader::<f32>::with_options(track.data, nanomp3::Options::default().skip_scan(true));
        assert_eq!(reader.channels(), Some(nanomp3::Channels::Stereo), "{name}");
        assert_eq!(reader.sample_rate(), 48_000);
        let mut sum = [0.0_f64; 2];
        let mut frames = 0;
        let mut peak = 0.0_f32;
        while let Some(pcm) = reader.read_frame().unwrap() {
            for pair in pcm.as_chunks::<2>().0 {
                let (l, r) = (pair[0] * track.gain, pair[1] * track.gain);
                peak = peak.max(l.abs()).max(r.abs());
                sum[0] += ((l + r) as f64).powi(2);
                sum[1] += ((l - r) as f64).powi(2);
            }
            frames += pcm.len() / 2;
        }
        assert_eq!(reader.total_samples(), Some(frames as u64), "{name}");
        assert!(track.duration() >= 70, "{name}");
        let rms = ((sum[0] + sum[1]) / (frames * 4) as f64).sqrt();
        assert!((0.022..0.14).contains(&rms) && peak < 0.98, "{name}: RMS {rms}, peak {peak}");
        assert!(sum[1] > 0.04 * sum[0], "{name} lost its stereo image");
    }
    assert_eq!(offset, bank.len());
}
