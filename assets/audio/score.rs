// Original 48 kHz stereo performances, in bank order. Each comment records the
// ElevenLabs Music v2.5 generation, measured and target integrated LUFS.
static BANK: &[u8] = include_bytes!("score.pack");

// kt5CkoBYFkSRWwi9R1YF  -17.9 -> -18.7
pub(in crate::audio) static TITLE: Track = Track::new("Fellspar", BANK, 0, 2922514, 0.912011);
// SbcU99ORYzaME37YTpVC  -14.4 -> -23.0
pub(in crate::audio) static BROOK: Track = Track::new("Letters From the Brook", BANK, 2922514, 3522706, 0.371535);
// NHvCDKWAYfIamvoJnna1  -13.2 -> -23.0
pub(in crate::audio) static ORCHARD: Track = Track::new("Orchard in the Sun", BANK, 6445220, 3738706, 0.323594);
// BOqfgpLHkZVDb5oMBasj  -15.8 -> -23.0
pub(in crate::audio) static FIELDS: Track = Track::new("In the Long Grass", BANK, 10183926, 4050322, 0.436516);
// e7cgbe9CNtjeGr1g9cvZ  -13.0 -> -23.0
pub(in crate::audio) static HARBOR: Track = Track::new("Glass Harbour", BANK, 14234248, 3330322, 0.316228);
// Cfyfd7SXroXieQ7uuhx6  -20.9 -> -23.0
pub(in crate::audio) static SNOW: Track = Track::new("Between Two Winters", BANK, 17564570, 3858514, 0.785236);
// P9Tg1wt02yciSObvcx1z  -20.0 -> -23.0
pub(in crate::audio) static RAIN: Track = Track::new("Tin Roof", BANK, 21423084, 3378706, 0.707946);
// v46e7SJ4YVwtyjvKyV5l  -15.8 -> -24.1
pub(in crate::audio) static NOCTURNE: Track = Track::new("The Windows Still Glow", BANK, 24801790, 3786514, 0.384592);
// hYqV9I14k8hy5TfyEr8o  -11.5 -> -24.1
pub(in crate::audio) static STARS: Track = Track::new("After the Last Lantern", BANK, 28588304, 3930514, 0.234423);
// pxrAqrUuiareCDNNhRPI  -19.4 -> -24.1
pub(in crate::audio) static CAVERN: Track = Track::new("A Map of Echoes", BANK, 32518818, 3402322, 0.582103);
// HaCRcvtf0prZR83hdVOq  -22.1 -> -24.4
pub(in crate::audio) static VEIN: Track = Track::new("Gold in the Seams", BANK, 35921140, 3666706, 0.767361);
// 88E0lESBsB43n2Iyf6ny  -17.4 -> -22.9
pub(in crate::audio) static LAVA: Track = Track::new("Vents of the Cinderdeep", BANK, 39587846, 3498514, 0.530884);
// cNIXEGpqWR4EbeNRbhvW  -12.6 -> -22.1
pub(in crate::audio) static AETHER: Track = Track::new("An Ocean Above", BANK, 43086360, 3810706, 0.334965);
// vBcYWsWDnPNXKCSasrRw  -15.8 -> -22.0
pub(in crate::audio) static PERIL: Track = Track::new("Beyond the Lamplight", BANK, 46897066, 2130514, 0.489779);

#[cfg(test)]
#[test]
fn all_world_tracks_decode() {
    crate::audio::music::check_album(BANK, &[
        &TITLE, &BROOK, &ORCHARD, &FIELDS, &HARBOR,
        &SNOW, &RAIN, &NOCTURNE, &STARS, &CAVERN,
        &VEIN, &LAVA, &AETHER, &PERIL,
    ]);
}
