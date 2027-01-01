//! The reticle and the projectile use the same target. Candidates must be
//! visible. Once launched, a rocket can follow its target but cannot switch.
use super::*;
use crate::creature::Creature;

const LOCK_TIME: f64 = 0.32;
const LOCK_RANGE: f64 = 138.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Creature(u64),
    Vehicle(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub name: &'static str,
    pub centre: DVec3,
    /// Radius for the lock brackets, in blocks. Zoom scales the brackets too.
    pub radius: f64,
    pub progress: f64,
    pub(super) velocity: DVec3,
    target: Target,
}

impl Track {
    pub fn locked(self) -> bool {
        self.progress >= 1.0
    }

    fn living(c: &Creature) -> Self {
        let t = c.kind.traits();
        Self {
            name: t.name,
            target: Target::Creature(c.instance),
            progress: 0.0,
            centre: c.pos + DVec3::Y * (t.body.height * 0.52),
            velocity: c.vel,
            radius: t.body.half.max(t.body.height * 0.54),
        }
    }

    fn parked(v: &Vehicle) -> Self {
        let local = dvec3(0.0, v.kind.size().y * 0.47, if v.kind == Kestrel { -1.12 } else { 0.0 });
        Self {
            name: v.kind.name(),
            target: Target::Vehicle(v.serial),
            centre: v.at.point(local),
            radius: v.kind.size().x * 0.58,
            velocity: v.vel,
            progress: 0.0,
        }
    }

    /// Loot collection moves indices and two creatures can share the same
    /// appearance seed. A rocket stays bound to the exact original target.
    pub(super) fn refresh(self, sim: &Sim) -> Option<Self> {
        let mut next = match self.target {
            Target::Vehicle(serial) => sim
                .fleet
                .vehicles
                .iter()
                .enumerate()
                .find(|(i, v)| !sim.fleet.occupied(*i) && v.serial == serial)
                .map(|(_, v)| Self::parked(v))?,
            Target::Creature(instance) => sim
                .creatures
                .iter()
                .find(|c| !c.dead && c.instance == instance)
                .map(Self::living)?,
        };
        if next.centre.distance_squared(self.centre) > 36.0 {
            return None;
        }
        next.progress = self.progress;
        Some(next)
    }
}

impl Sim {
    pub(super) fn acquire(&mut self, v: &Vehicle, eye: DVec3, bore: DVec3, visible: f64, dt: f64) {
        let old = self.fleet.track;
        let living = self.creatures.iter().filter(|c| !c.dead && c.kind.is_living()).map(Track::living);
        let parked = self.fleet.vehicles.iter().enumerate().filter(|(i, _)| !self.fleet.occupied(*i)).map(|(_, v)| Track::parked(v));
        let mut best = None;
        let mut score = -1.0;
        for mut candidate in living.chain(parked) {
            let from_pilot = candidate.centre - v.at.pos;
            if !(3.0..LOCK_RANGE * LOCK_RANGE).contains(&from_pilot.length_squared()) || from_pilot.dot(bore) <= 0.0 {
                continue;
            }
            let d = candidate.centre - eye;
            let alignment = d.normalize_or_zero().dot(bore);
            let held = old.filter(|last| last.target == candidate.target && last.centre.distance_squared(candidate.centre) < 36.0);
            // Keep a little margin on a moving lock to avoid flicker.
            let cone = if held.is_some() { 0.986 } else { 0.995 };
            if alignment < visible.max(cone) {
                continue;
            }
            let rank = alignment + if held.is_some() { 0.0015 } else { 0.0 };
            if rank <= score || physics::solid_ray(&self.world, eye, d, d.length()).is_some() {
                continue;
            }
            if self.fleet.vehicles.iter().enumerate().any(|(i, other)| {
                !self.fleet.occupied(i) && candidate.target != Target::Vehicle(other.serial) && other.ray(eye, d).is_some()
            }) {
                continue;
            }
            candidate.progress = (held.map_or(0.0, |h| h.progress) + dt / LOCK_TIME).min(1.0);
            best = Some(candidate);
            score = rank;
        }
        if best.is_some_and(Track::locked) && old.is_none_or(|t| !t.locked()) {
            self.events.push(Event::Vehicle(Effect::Locked));
        }
        self.fleet.track = best;
    }
}
