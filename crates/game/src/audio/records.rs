//! The gramophone shares the score bank with the live soundtrack. Discovery
//! lives in the journal. Nothing in the music player grants a reward.
use super::{
    engine::score as vehicles,
    keepers,
    music::{Track, world},
};
use fellspar_core::{player::Mode, sim::Sim, worldgen::ruins::Ruin};

pub struct Disc {
    pub title: &'static str,
    pub caption: &'static str,
    pub seconds: u16,
    pub gate: Option<Ruin>,
    pub(super) track: &'static Track,
}

impl Disc {
    const fn new(track: &'static Track, caption: &'static str, seconds: u16, gate: Option<Ruin>) -> Self {
        Self {
            title: track.name,
            caption,
            seconds,
            gate,
            track,
        }
    }

    pub fn unlocked(&self, sim: &Sim) -> bool {
        sim.player.mode == Mode::Shape || self.gate.is_none_or(|r| sim.player.journal.cleared(r))
    }
}

pub const DISCS: &[Disc] = &[
    Disc::new(&world::TITLE, "Title theme", 121, None),
    Disc::new(&world::BROOK, "River meadows", 146, None),
    Disc::new(&world::ORCHARD, "Sunlit woods", 155, None),
    Disc::new(&world::FIELDS, "Open plains", 168, None),
    Disc::new(&world::HARBOR, "Coast and islands", 138, None),
    Disc::new(&world::SNOW, "Cold country", 160, None),
    Disc::new(&world::RAIN, "Rainfall", 140, None),
    Disc::new(&world::NOCTURNE, "Nightfall", 157, None),
    Disc::new(&world::STARS, "Moonlit sky", 163, None),
    Disc::new(&world::CAVERN, "Deep caves", 141, None),
    Disc::new(&world::VEIN, "Mineral caverns", 152, None),
    Disc::new(&world::LAVA, "Cinderdeep", 145, None),
    Disc::new(&world::AETHER, "Skyreach", 158, None),
    Disc::new(&world::PERIL, "Danger", 88, None),
    Disc::new(&keepers::THORNBACK, "Thornback", 76, Some(Ruin::BriarRing)),
    Disc::new(&keepers::GLASSWING, "Glasswing", 83, Some(Ruin::MirrorCloister)),
    Disc::new(&keepers::BELLKEEPER, "Bellkeeper", 82, Some(Ruin::ChimeGate)),
    Disc::new(&keepers::ELDERBLOOM, "Elderbloom", 111, Some(Ruin::Heartroot)),
    Disc::new(&keepers::SUNSPINDLE, "Sunspindle", 106, Some(Ruin::BrassMeridian)),
    Disc::new(&keepers::STORMCROWN, "Stormcrown", 113, Some(Ruin::TempestRoost)),
    Disc::new(&keepers::MOONWAKE, "Moonwake", 122, Some(Ruin::StarfallPalace)),
    Disc::new(&keepers::KILNHEART, "Kilnheart", 146, Some(Ruin::Ironworks)),
    Disc::new(&vehicles::ROAD, "On the road", 124, None),
    Disc::new(&vehicles::FLIGHT, "In flight", 134, None),
];

impl super::Audio {
    /// A single atomic snapshot keeps both ears in sync with the stylus.
    pub fn record(&self, next: Option<(usize, [f32; 2])>) {
        self.dials
            .record
            .store(pack(next), std::sync::atomic::Ordering::Relaxed);
    }
}

fn pack(next: Option<(usize, [f32; 2])>) -> u32 {
    let Some((index, [l, r])) = next else { return 0 };
    let channel = |x: f32| (x.clamp(0.0, 1.0) * 4095.0).round() as u32;
    (index as u32 + 1) | (channel(l) << 8) | (channel(r) << 20)
}

pub(super) fn signal(bits: u32) -> Option<(&'static Track, [f32; 2])> {
    let disc = DISCS.get((bits as u8).checked_sub(1)? as usize)?;
    let channel = |x: u32| (x & 4095) as f32 / 4095.0;
    Some((disc.track, [channel(bits >> 8), channel(bits >> 20)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fellspar_core::{player::Player, world::World};
    use glam::DVec3;

    #[test]
    fn one_snapshot_keeps_title_and_stereo_position_together() {
        assert!(signal(pack(None)).is_none());
        assert!(signal(255).is_none());
        for (i, d) in DISCS.iter().enumerate() {
            let (track, [l, r]) = signal(pack(Some((i, [0.373, 1.3])))).unwrap();
            assert!(track == d.track);
            assert!((l - 0.373).abs() < 0.0002);
            assert_eq!(r, 1.0);
        }
    }

    #[test]
    fn the_record_sleeves_match_their_recordings_and_keepers() {
        let mut sim = Sim::new(World::new(67), Player::new(DVec3::ZERO, Mode::Wander));
        assert_eq!(DISCS.iter().filter(|d| d.gate.is_some()).count(), 8);
        for (i, d) in DISCS.iter().enumerate() {
            assert_eq!(d.title, d.track.name);
            assert!(DISCS[..i].iter().all(|other| other.title != d.title));
            assert_eq!(d.unlocked(&sim), d.gate.is_none());
            if let Some(r) = d.gate {
                let k = r.keeper().unwrap();
                assert_eq!(k.traits().name, d.caption);
                assert!(keepers::theme(k) == Some(d.track));
            }
            assert_eq!(d.track.duration(), u64::from(d.seconds));
        }
        sim.player.mode = Mode::Shape;
        assert!(DISCS.iter().all(|d| d.unlocked(&sim)));
    }
}
