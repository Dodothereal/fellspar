//! Listener-local sounds, timed by the simulation even when rendering offline.
use super::{Biome, Cue, DVec3, Dimension, Player, World, id, reg};
use fellspar_core::{block::Shape, mesh::fluid_in};

// Buoyancy can carry the feet briefly above the water between strokes.
const DRY_TIME: f32 = 0.26;

#[derive(Default)]
pub(super) struct Soundscape {
    last: Option<DVec3>,
    dry: f32,
    under: bool,
    crossing: f32,
    crossing_gap: f32,
    water_gap: f32,
    stroke: f32,
    left: bool,
    drawn: bool,
    draw_gap: f32,
    equip_gap: f32,
    probe_in: f32,
    shore: f32,
    forest: f32,
}

impl Soundscape {
    pub(super) fn under(&self) -> bool {
        self.under
    }

    // The camera stays in place on the Fallen screen. Forget the last
    // stroke and equipment change without surfacing before the respawn.
    pub(super) fn fallen(&mut self, p: &Player) {
        if self.last.is_some() {
            *self = Self::default();
        }
        self.under = p.eyes_in == Some(id::WATER);
    }

    // A seat transition is a camera cut. The pilot has fluid contacts,
    // but vehicle motion must never accumulate swimming strokes.
    pub(super) fn seated(&mut self, p: &Player) {
        self.last = None;
        self.under = p.eyes_in == Some(id::WATER);
        self.crossing = 0.0;
        self.stroke = 0.0;
    }

    pub(super) fn wade(&self) -> bool {
        !self.under && self.crossing == 0.0 && self.water_gap <= 0.0
    }

    // Pouring a pail at one's feet and collecting an item in an empty
    // hand have their own cues. Don't double them on the next update.
    pub(super) fn splashed(&mut self) {
        self.water_gap = self.water_gap.max(0.34);
    }

    pub(super) fn picked(&mut self) {
        self.equip_gap = self.equip_gap.max(0.16);
    }

    /// Return at most one water sound, its gain and stereo position.
    pub(super) fn travel(&mut self, p: &Player, dt: f32) -> Option<(Cue, f32, f32)> {
        let below = p.eyes_in == Some(id::WATER);
        let wet = below || p.wading == Some(id::WATER);
        // A cut (including a scripted camera relocation) sets the listener
        // down in the new medium without traversing the intervening water.
        let delta = p.pos - self.last.unwrap_or(p.pos);
        if self.last.is_none() || delta.length_squared() > 64.0 {
            *self = Self { last: Some(p.pos), dry: if wet { 0.0 } else { DRY_TIME }, under: below, equip_gap: 0.16, ..Self::default() };
            return None;
        }
        self.last = Some(p.pos);
        let entered = wet && self.dry >= DRY_TIME;
        self.dry = if wet { 0.0 } else { self.dry + dt };
        self.water_gap -= dt;
        self.crossing_gap -= dt;

        // A bob across the boundary must persist before both the low-pass
        // and the transient change. Allow a little longer to break surface.
        if below != self.under {
            self.crossing += dt;
            self.stroke = 0.0;
            let settle = if below { 0.055 } else { 0.09 };
            if self.crossing < settle {
                return None;
            }
            self.under = below;
            self.crossing = 0.0;
            self.water_gap = 0.42;
            if self.crossing_gap > 0.0 {
                return None;
            }
            self.crossing_gap = 0.38;
            return Some((if below { Cue::Dive } else { Cue::Surface }, 1.0, 0.0));
        }
        self.crossing = 0.0;
        if entered && !p.flying && self.water_gap <= 0.0 {
            self.splashed();
            return Some((Cue::Splash, 0.72, 0.0));
        }

        // Walking in the shallows already produces wet footsteps. Measure
        // actual travel, excluding passive sinking and blocked input.
        if self.dry >= DRY_TIME || (!below && (p.contact.floor || p.flying)) {
            self.stroke = 0.0;
            return None;
        }
        let distance = delta.with_y(if below { delta.y.max(0.0) } else { 0.0 }).length() as f32;
        self.stroke += distance;
        if distance == 0.0 || self.stroke < 1.85 || self.water_gap > 0.0 {
            return None;
        }
        self.stroke %= 1.85;
        self.water_gap = 0.46;
        self.left = !self.left;
        Some((Cue::Swim, if below { 0.78 } else { 0.58 }, if self.left { -0.17 } else { 0.17 }))
    }

    /// Follow the actual hand swap and bow tension, so slot scrolling,
    /// stack wear, dry clicks and a held full draw cannot repeat a cue.
    pub(super) fn hands(&mut self, dt: f32, lift: bool, draw: f32) -> Option<Cue> {
        self.equip_gap -= dt;
        self.draw_gap -= dt;
        let tense = draw >= 0.08;
        let start = tense && !self.drawn;
        self.drawn = tense;
        self.last?;
        if start && self.draw_gap <= 0.0 {
            self.draw_gap = 0.32;
            return Some(Cue::Draw);
        }
        if lift && draw == 0.0 && self.equip_gap <= 0.0 {
            self.equip_gap = 0.22;
            return Some(Cue::Equip);
        }
        None
    }

    pub(super) fn outdoors(&mut self, world: &World, eye: DVec3, dt: f32, sky: f32, night: bool) -> (f32, f32) {
        self.probe_in -= dt;
        if self.probe_in <= 0.0 {
            self.probe_in = 0.25;
            (self.shore, self.forest) = surroundings(world, eye);
        }
        let daylight = if night { 0.35 } else { 1.0 };
        (self.shore * sky, self.forest * sky * daylight)
    }
}

/// Read the highest light-absorbing block from already lit columns. This
/// includes player-built ponds and trees without scanning vertical shafts.
/// The mixer crossfades the targets between these sparse probes.
fn surroundings(world: &World, eye: DVec3) -> (f32, f32) {
    if world.generator.dimension != Dimension::Surface {
        return (0.0, 0.0);
    }
    let [x, _, z] = eye.floor().as_ivec3().to_array();
    let mut water = 0.0;
    let mut woods = 0.0;
    let mut sample = |dx, dz, weight: f32| {
        let (x, z) = (x + dx, z + dz);
        if !world.ready(x, z) {
            return;
        }
        let top = world.sky_at(x, z);
        let distance = (eye.y - top as f64).abs() as f32;
        let near = weight * (1.0 - (distance - 4.0).max(0.0) / 18.0).max(0.0);
        if near == 0.0 {
            return;
        }
        let block = world.get(x, top - 1, z);
        let biome = world.biome_at(x, z);
        if fluid_in(block) == Some(id::WATER) {
            // Still pools and kelp beds shelter the surface. Breakers
            // carry farther along the exposed edge of a reef.
            water += near * match biome {
                Biome::WillowMarsh => 0.24,
                Biome::KelpForest => 0.43,
                Biome::PrismReef => 1.15,
                _ if biome.is_water() => 1.0,
                _ => 0.65,
            };
        } else {
            let grove = match biome {
                Biome::CloudForest => 0.90,
                Biome::Duskwood | Biome::Emberfall | Biome::Amberwood => 0.75,
                Biome::WillowMarsh | Biome::MoonGrove => 0.64,
                Biome::BlossomVale => 0.56,
                Biome::Mirefen => 0.52,
                Biome::SilverTaiga | Biome::MossKarst => 0.42,
                Biome::HeatherMoors => 0.24,
                Biome::Highlands | Biome::Frostfell | Biome::Sunmead => 0.18,
                Biome::ChalkDowns | Biome::Sunsteppe => 0.10,
                _ => 0.0,
            };
            let leaves = reg().def(block).shape == Shape::Leaves;
            woods += near * if leaves { 1.0 } else { grove };
        }
    };
    sample(0, 0, 1.0);
    for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        sample(dx * 3, dz * 3, 0.75);
        sample((dx - dz) * 5, (dx + dz) * 5, 0.5);
        sample(dx * 11, dz * 11, 0.25);
    }
    // A bank with half the probes on water should already have clear surf.
    ((water / 4.0).min(1.0), woods / 7.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fellspar_core::{
        chunk::{Blocks, CS2, ColPos, Column, Light, SY_MIN, Y_MIN},
        player::{Intent, Mode},
        world::Loaded,
    };
    use std::sync::Arc;

    #[test]
    fn boarding_and_disembarking_reset_the_listening_medium_without_swimming() {
        let mut p = Player::new(DVec3::ZERO, Mode::Shape);
        let mut sounds = Soundscape::default();
        p.eyes_in = Some(id::WATER);
        assert!(sounds.travel(&p, 0.1).is_none());
        assert!(sounds.under());
        p.eyes_in = None;
        sounds.seated(&p);
        assert!(!sounds.under());
        p.eyes_in = Some(id::WATER);
        sounds.seated(&p);
        assert!(sounds.under());
        p.eyes_in = None;
        assert!(sounds.travel(&p, 0.1).is_none());
        assert!(!sounds.under());
    }

    fn patch(block: u16, biome: Biome) -> World {
        let mut world = World::new(2026);
        let pos = ColPos::new(0, 0);
        let col = Column {
            pos,
            blocks: std::array::from_fn(|i| Arc::new(Blocks::Uniform(if i as i32 + SY_MIN < 0 { block } else { id::AIR }))),
            sky: Arc::new([0; CS2]),
            biome: Arc::new([biome as u8; CS2]),
            glow: Arc::default(),
            wall: Y_MIN as i16,
            shade: None,
        };
        let light = std::array::from_fn(|_| Arc::new(Light::Uniform(15)));
        world.columns.insert(pos, Loaded { col: Arc::new(col), light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
        world
    }

    #[test]
    fn shelter_changes_the_surf_and_canopy_mix() {
        let eye = DVec3::new(16.5, 1.6, 16.5);
        let surf = |b| surroundings(&patch(id::WATER, b), eye).0;
        let canopy = |b| surroundings(&patch(id::LOAM, b), eye).1;
        assert!(0.0 < surf(Biome::WillowMarsh) && surf(Biome::WillowMarsh) < surf(Biome::KelpForest));
        assert!(surf(Biome::KelpForest) < surf(Biome::PrismReef));
        assert!(canopy(Biome::Sunsteppe) < canopy(Biome::BlossomVale));
        assert!(canopy(Biome::BlossomVale) < canopy(Biome::CloudForest));
        assert_eq!(canopy(Biome::AshBarrens), 0.0);
        assert_eq!(surroundings(&patch(id::PLUM_LEAF, Biome::MoonGrove), eye), (0.0, 1.0));
    }

    #[test]
    fn loaded_water_and_canopy_fade_with_distance_and_shelter() {
        let eye = DVec3::new(16.5, 1.6, 16.5);
        let mut sounds = Soundscape::default();
        let mut bay = patch(id::WATER, Biome::Shoals);
        let trees = patch(id::DUSK_LEAF, Biome::Sunmead);
        assert_eq!(sounds.outdoors(&bay, eye, 0.01, 1.0, false), (1.0, 0.0));
        assert_eq!(sounds.outdoors(&trees, eye, 0.1, 1.0, false), (1.0, 0.0));
        assert_eq!(sounds.outdoors(&trees, eye, 0.2, 1.0, false), (0.0, 1.0));
        assert_eq!(sounds.outdoors(&trees, eye, 0.1, 0.0, false), (0.0, 0.0));
        assert!(sounds.outdoors(&trees, eye, 0.1, 1.0, true).1 < 0.5);
        assert!(surroundings(&patch(id::LOAM, Biome::Emberfall), eye).1 > 0.5);
        assert_eq!(surroundings(&patch(id::EMBERFLOW, Biome::Beach), eye), (0.0, 0.0));
        assert_eq!(surroundings(&bay, eye + DVec3::Y * 30.0), (0.0, 0.0));
        let bank = surroundings(&bay, eye.with_x(-2.0)).0;
        assert!(bank > 0.0 && bank < 1.0);
        assert_eq!(bay.columns.len(), 1);
        bay.columns.values_mut().next().unwrap().light = None;
        assert_eq!(surroundings(&bay, eye), (0.0, 0.0));
    }

    #[test]
    fn drowning_keeps_the_listener_underwater_until_respawn() {
        let mut sounds = Soundscape::default();
        let mut p = Player::new(DVec3::ZERO, Mode::Wander);
        p.eyes_in = Some(id::WATER);
        sounds.travel(&p, 0.1);
        p.dead = true;
        for _ in 0..3 {
            sounds.fallen(&p);
            assert!(sounds.under());
            assert_eq!(sounds.hands(0.5, true, 0.0), None);
        }
        p.dead = false;
        p.eyes_in = None;
        assert_eq!(sounds.travel(&p, 0.1), None);
        assert!(!sounds.under());
    }

    #[test]
    fn stepping_in_diving_and_resurfacing_are_distinct() {
        let world = patch(id::WATER, Biome::River);
        let mut p = Player::new(DVec3::new(15.5, 0.4, 15.5), Mode::Wander);
        let mut sounds = Soundscape::default();
        let mut cues = Vec::new();
        for tick in 0..960 {
            let input = Intent { jump: tick >= 180, ..Intent::default() };
            p.travel(&world, input, 1.0 / 120.0);
            if let Some((cue, ..)) = sounds.travel(&p, 1.0 / 120.0) {
                cues.push(cue);
                assert!(!sounds.wade());
            }
        }
        assert_eq!(cues, [Cue::Splash, Cue::Dive, Cue::Swim, Cue::Surface]);
        assert!(!sounds.under());
    }

    #[test]
    fn cuts_idle_sinking_and_boundary_flicker_have_no_transients() {
        let mut sounds = Soundscape::default();
        let mut p = Player::new(DVec3::ZERO, Mode::Wander);
        p.wading = Some(id::WATER);
        p.eyes_in = p.wading;
        assert_eq!(sounds.travel(&p, 0.02), None);
        for i in 0..100 {
            p.pos.y -= 0.025;
            p.eyes_in = (i % 3 == 0).then_some(id::WATER);
            assert_eq!(sounds.travel(&p, 0.02), None);
            assert!(sounds.under());
        }
        p.relocate(DVec3::X * 100.0);
        assert_eq!(sounds.travel(&p, 0.02), None);
        assert!(!sounds.under());
        sounds.splashed();
        p.wading = Some(id::WATER);
        p.contact.floor = true;
        for _ in 0..50 {
            p.pos.x += 0.05;
            assert_eq!(sounds.travel(&p, 0.02), None);
        }
        assert!(sounds.wade());
        p.eyes_in = Some(id::EMBERFLOW);
        p.wading = p.eyes_in;
        assert_eq!(sounds.travel(&p, 0.1), None);
        assert!(!sounds.under());
    }

    #[test]
    fn strokes_follow_distance_with_alternating_pan_and_a_speed_limit() {
        for hz in [30, 60, 120] {
            let mut sounds = Soundscape::default();
            let mut p = Player::new(DVec3::ZERO, Mode::Wander);
            p.eyes_in = Some(id::WATER);
            let dt = 1.0 / hz as f32;
            sounds.travel(&p, dt);
            let mut pans = Vec::new();
            for _ in 0..hz * 4 {
                p.pos.x += 2.5 / hz as f64;
                if let Some((cue, _, pan)) = sounds.travel(&p, dt) {
                    assert_eq!(cue, Cue::Swim);
                    pans.push(pan);
                }
            }
            assert_eq!(pans.len(), 5);
            assert!(pans.windows(2).all(|pair| pair[0] * pair[1] < 0.0));
            p.pos.x += 3.0;
            assert_eq!(sounds.travel(&p, dt), None);
            for _ in 0..hz {
                assert_eq!(sounds.travel(&p, dt), None);
            }
        }
    }

    #[test]
    fn only_a_real_lift_or_new_tension_sounds() {
        let mut sounds = Soundscape::default();
        let p = Player::new(DVec3::ZERO, Mode::Wander);
        sounds.travel(&p, 0.02);
        assert_eq!(sounds.hands(0.02, true, 0.0), None);
        assert_eq!(sounds.hands(0.2, true, 0.0), Some(Cue::Equip));
        assert_eq!(sounds.hands(0.1, true, 0.0), None);
        sounds.picked();
        assert_eq!(sounds.hands(0.13, true, 0.0), None);
        assert_eq!(sounds.hands(0.1, true, 0.04), None);
        assert_eq!(sounds.hands(0.05, false, 0.1), Some(Cue::Draw));
        for pull in [0.0, 0.1, 0.5, 1.0, 1.0, 0.0] {
            assert_eq!(sounds.hands(0.1, false, pull), None);
        }
        assert_eq!(sounds.hands(0.1, true, 0.1), Some(Cue::Draw));
    }

    #[test]
    fn bow_reaches_the_offscreen_mix_and_obeys_master_volume() {
        use super::super::{Audio, Session, Settings, Sim, Stack, it};
        let render = |pull, volume| {
            let set = Settings::default();
            let mut p = Player::new(DVec3::new(16.5, 0.0, 16.5), Mode::Shape);
            p.pack.slots[p.held] = Stack::new(it::BOW, 1);
            let sim = Sim::new(patch(id::LOAM, Biome::Sunmead), p);
            let mut s = Session::assemble(sim, None, "Bow".into(), 2026, &set, false);
            let (audio, mut mix) = Audio::offscreen();
            audio.levels(volume, 0.0, false);
            s.sounds.travel(&s.sim.player, 0.02);
            s.bow(pull, pull, 0.1);
            s.present(0.1, &mut Some(audio), &set);
            let mut stereo = vec![0.0; 24_000];
            mix(&mut stereo);
            stereo
        };
        let quiet = render(false, 1.0);
        let drawn = render(true, 1.0);
        assert!(drawn.iter().zip(quiet).any(|(a, b)| (a - b).abs() > 0.01));
        assert!(render(true, 0.0).iter().all(|&s| s == 0.0));
    }
}
