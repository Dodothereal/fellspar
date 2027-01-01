//! An individual arrangement for each keeper. The siege starts Kilnheart's
//! march during the waves, then hands off to the same uninterrupted track.

use super::music::Track;
use fellspar_core::creature::Kind;

include!("../../../../assets/audio/adventures/score.rs");

pub(super) fn theme(kind: Kind) -> Option<&'static Track> {
    Some(match kind {
        Kind::Thornback => &THORNBACK,
        Kind::Glasswing => &GLASSWING,
        Kind::Bellkeeper => &BELLKEEPER,
        Kind::Elderbloom => &ELDERBLOOM,
        Kind::Sunspindle => &SUNSPINDLE,
        Kind::Stormcrown => &STORMCROWN,
        Kind::Moonwake => &MOONWAKE,
        Kind::Kilnheart => &KILNHEART,
        _ => return None,
    })
}

#[test]
fn keepers_each_have_a_distinct_performance() {
    for (i, kind) in super::synth::ENCOUNTERS.iter().copied().enumerate() {
        let own = theme(kind).unwrap();
        assert!(super::synth::ENCOUNTERS[..i].iter().all(|k| theme(*k) != Some(own)));
    }
    assert!(theme(Kind::Gloam).is_none());
}
