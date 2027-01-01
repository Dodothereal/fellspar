//! Real-time stereo decoder. All source recordings are 48 kHz stereo. No
//! seeking, allocation, file access or channel traffic on the callback.
use super::Track;
use nanomp3::{Options, SliceReader};

pub(super) struct Stream {
    pub(super) track: &'static Track,
    pub(super) balance: Option<[f32; 2]>,
    reader: SliceReader<'static, f32>,
    pcm: [[f32; 2]; 1152],
    cursor: usize,
    count: usize,
    ratio: f64,
    phase: f64,
    previous: [f32; 2],
    upcoming: [f32; 2],
    ended: bool,
    #[cfg(test)]
    consumed: u64,
    level: f32,
    delta: f32,
}

fn reader(track: &'static Track) -> SliceReader<'static, f32> {
    // skip_scan disables nanomp3's optional heap-allocated seek index.
    SliceReader::with_options(track.data, Options::default().skip_scan(true))
}

impl Stream {
    pub(super) fn new(track: &'static Track, sr: f32) -> Self {
        Self {
            track,
            balance: None,
            reader: reader(track),
            pcm: [[0.0; 2]; 1152],
            cursor: 0,
            count: 0,
            ratio: 48_000.0 / f64::from(sr),
            phase: 1.0,
            previous: [0.0; 2],
            upcoming: [0.0; 2],
            ended: false,
            #[cfg(test)]
            consumed: 0,
            level: 0.0,
            delta: 0.0,
        }
    }

    pub(super) fn rewind(&mut self) {
        self.ended = true;
        #[cfg(test)]
        { self.consumed = 0; }
    }

    pub(super) fn fade(&mut self, step: f32) {
        if self.ended && step > 0.0 {
            self.reader = reader(self.track);
            self.count = 0;
            self.cursor = 0;
            self.phase = 1.0;
            self.upcoming = [0.0; 2];
            self.level = 0.0;
            self.ended = false;
        }
        self.delta = step;
    }

    #[cfg(test)]
    pub(super) fn source_time(&self) -> f64 {
        self.consumed as f64 / 48_000.0
    }

    fn sample(&mut self) -> Option<[f32; 2]> {
        if self.cursor == self.count {
            self.count = self.reader.read(self.pcm.as_flattened_mut()).unwrap_or_default() / 2;
            if self.count == 0 {
                self.ended = true;
                return None;
            }
            self.cursor = 0;
        }
        #[cfg(test)]
        {
            self.consumed += 1;
        }
        self.cursor += 1;
        Some(self.pcm[self.cursor - 1])
    }

    pub(super) fn next(&mut self) -> Option<[f32; 2]> {
        self.level = (self.level + self.delta).clamp(0.0, 1.0);
        if self.level == 0.0 {
            return None;
        }
        let x = self.level;
        let gain = x * x * (3.0 - 2.0 * x) * self.track.gain;
        if self.ratio == 1.0 {
            let [l, r] = self.sample()?;
            return Some([l * gain, r * gain]);
        }
        // Keep the fractional source clock across MP3 and device buffers.
        // On low-rate outputs average the skipped samples before decimating.
        let mut sum = [0.0, 0.0];
        let mut count = 0;
        while self.phase >= 1.0 {
            self.previous = self.upcoming;
            self.upcoming = self.sample()?;
            sum[0] += self.upcoming[0];
            sum[1] += self.upcoming[1];
            count += 1;
            self.phase -= 1.0;
        }
        let frac = self.phase as f32;
        self.phase += self.ratio;
        if self.ratio >= 2.0 {
            let scale = gain / count as f32;
            return Some([sum[0] * scale, sum[1] * scale]);
        }
        Some(std::array::from_fn(|i| {
            let a = self.previous[i];
            (a + frac * (self.upcoming[i] - a)) * gain
        }))
    }
}
