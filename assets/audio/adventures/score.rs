// Original 48 kHz stereo performances, in bank order. Each comment records the
// ElevenLabs Music v2.5 generation, measured and target integrated LUFS.
static BANK: &[u8] = include_bytes!("score.pack");

// reFYpQR8shYKjapA4Bqi  -16.1 -> -20.5
pub(in crate::audio) static THORNBACK: Track = Track::new("Bramble Rush", BANK, 0, 1842514, 0.602560);
// 6Bg0TA2jINq0VIET1qta  -17.0 -> -20.5
pub(in crate::audio) static GLASSWING: Track = Track::new("A Thousand Reflections", BANK, 1842514, 2010706, 0.668344);
// c2T7uGSTXii9bnpLQguN  -13.6 -> -20.5
pub(in crate::audio) static BELLKEEPER: Track = Track::new("A Bronze Oath", BANK, 3853220, 1986514, 0.451856);
// Xv6RiwaTYJb2typKucsu  -12.9 -> -20.5
pub(in crate::audio) static ELDERBLOOM: Track = Track::new("The Orchard Rises", BANK, 5839734, 2682322, 0.416869);
// WwbLHcET6E1xEpQfhAF0  -15.1 -> -20.5
pub(in crate::audio) static SUNSPINDLE: Track = Track::new("A Clock That Eats the Sun", BANK, 8522056, 2562514, 0.537032);
// rz3CFjQuffMe4SmN5b6n  -12.1 -> -20.5
pub(in crate::audio) static STORMCROWN: Track = Track::new("Crown of the Gale", BANK, 11084570, 2730706, 0.380189);
// FVja0ThhXZxRvaIHkAAt  -11.7 -> -20.5
pub(in crate::audio) static MOONWAKE: Track = Track::new("Low Tide in the Heavens", BANK, 13815276, 2946706, 0.363078);
// kJciIXf4r6weYTkzvNpE  -12.8 -> -20.5
pub(in crate::audio) static KILNHEART: Track = Track::new("The Furnace March", BANK, 16761982, 3522706, 0.412098);

#[cfg(test)]
#[test]
fn all_adventures_tracks_decode() {
    crate::audio::music::check_album(BANK, &[
        &THORNBACK, &GLASSWING, &BELLKEEPER, &ELDERBLOOM, &SUNSPINDLE,
        &STORMCROWN, &MOONWAKE, &KILNHEART,
    ]);
}
