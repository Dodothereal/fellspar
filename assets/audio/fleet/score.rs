// Original 48 kHz stereo performances, in bank order. Each comment records the
// ElevenLabs Music v2.5 generation, measured and target integrated LUFS.
static BANK: &[u8] = include_bytes!("score.pack");

// l0g3XVo9X1ZSHNo700hq  -14.4 -> -22.5
pub(in crate::audio) static ROAD: Track = Track::new("Redline Ridge", BANK, 0, 2994514, 0.393550);
// RYGOPdPaNMBs4wDDbYZP  -11.7 -> -19.5
pub(in crate::audio) static FLIGHT: Track = Track::new("Through the Thermals", BANK, 2994514, 3234706, 0.407379);

#[cfg(test)]
#[test]
fn all_fleet_tracks_decode() {
    crate::audio::music::check_album(BANK, &[
        &ROAD, &FLIGHT,
    ]);
}
