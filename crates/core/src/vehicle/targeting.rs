//! The reticle and the projectile use the same target. Candidates must be
//! visible. Once launched, a rocket can follow its target but cannot switch.
use super::*;
use crate::creature::Creature;

const LOCK_TIME: f64 = 0.32;
const LOCK_RANGE: f64 = 138.0;
const HOLD_CONE: f64 = 0.986;
// Includes the padded top corners of a Colossus measured from its feet.
const BODY_REACH: f64 = 5.0;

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
                .find(|c| !c.dead && c.instance == instance && c.kind.is_living())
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
    // Test the same segment and padded hitboxes as a projectile. Even a
    // creature whose centre lies outside the lock cone can cover the ray.
    fn creature_blocks_lock(&self, c: &Creature, eye: DVec3, d: DVec3) -> bool {
        let Some(t) = c.melee_entry(&self.world, eye, d) else { return false };
        // A door or pane may shield the body behind its hit margin.
        let at = eye + d * t;
        let (lo, hi) = c.kind.traits().body.bounds(c.pos);
        let inside = at.clamp(lo + 1e-5, hi - 1e-5) - at;
        inside.length_squared() < 1e-12 || physics::solid_ray(&self.world, at, inside, inside.length()).is_none()
    }

    pub(super) fn acquire(&mut self, v: &Vehicle, eye: DVec3, bore: DVec3, visible: f64, dt: f64) {
        let old = self.fleet.track;
        // Cull once against the widest possible cone, expanded to include
        // bodies reaching into it. Test near blockers first in dense groups.
        let slope = (1.0 / (HOLD_CONE * HOLD_CONE) - 1.0).sqrt();
        let mut living = Vec::new();
        for c in &self.creatures {
            if c.dead || !c.kind.is_living() {
                continue;
            }
            let offset = c.pos - eye;
            let depth = offset.dot(bore);
            let width = BODY_REACH / HOLD_CONE + depth.max(0.0) * slope;
            if depth >= -BODY_REACH && offset.length_squared() - depth * depth <= width * width {
                living.push((depth, c));
            }
        }
        living.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let bodies = living.iter().map(|&(_, c)| Track::living(c));
        let parked = self.fleet.vehicles.iter().enumerate().filter(|(i, _)| !self.fleet.occupied(*i)).map(|(_, v)| Track::parked(v));
        // A well-centred existing lock can win outright, but still has to
        // pass the same visibility tests on every frame, including launch.
        let prior = old.and_then(|t| t.refresh(self));
        let others = bodies.chain(parked).filter(|t| prior.is_none_or(|p| p.target != t.target));
        let mut best = None;
        let mut score = -1.0;
        for mut candidate in prior.into_iter().chain(others) {
            let from_pilot = candidate.centre - v.at.pos;
            if !(3.0..LOCK_RANGE * LOCK_RANGE).contains(&from_pilot.length_squared()) || from_pilot.dot(bore) <= 0.0 {
                continue;
            }
            let d = candidate.centre - eye;
            let held = old.filter(|last| last.target == candidate.target && last.centre.distance_squared(candidate.centre) < 36.0);
            // Keep a little margin on a moving lock to avoid flicker.
            let cone = visible.max(if held.is_some() { HOLD_CONE } else { 0.995 });
            let along = d.dot(bore);
            let square = d.length_squared();
            if along <= 0.0 || along * along < cone * cone * square {
                continue;
            }
            let distance = square.sqrt();
            let rank = along / distance + if held.is_some() { 0.0015 } else { 0.0 };
            if rank <= score {
                continue;
            }
            let mut ahead = living.iter().take_while(|(depth, _)| *depth <= along + BODY_REACH);
            if ahead.any(|&(_, c)| candidate.target != Target::Creature(c.instance) && self.creature_blocks_lock(c, eye, d)) {
                continue;
            }
            if physics::solid_ray(&self.world, eye, d, distance).is_some() {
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
            if score > 1.0 {
                break;
            }
        }
        if best.is_some_and(Track::locked) && old.is_none_or(|t| !t.locked()) {
            self.events.push(Event::Vehicle(Effect::Locked));
        }
        self.fleet.track = best;
    }
}
