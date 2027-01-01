//! Let the theme continue through gear changes, camera cuts and takeoff.
use super::Drive;
use crate::audio::music::Track;

include!("../../../../../assets/audio/fleet/score.rs");

pub(in crate::audio) fn theme(motor: u64) -> Option<&'static Track> {
    let drive = Drive::unpack(motor)?;
    Some(if drive.kind.aircraft() { &FLIGHT } else { &ROAD })
}
