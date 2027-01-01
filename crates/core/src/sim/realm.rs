//! Compact simulation snapshots for the places a traveller leaves behind.
//! A sleeping dimension keeps no streamed columns, meshes or worker threads.

use super::*;
use crate::creature::Mood;
use crate::worldgen::Dimension;
use std::sync::Arc;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ReturnPoint {
    pos: DVec3,
    spawn: DVec3,
    yaw: f32,
    pitch: f32,
    flying: bool,
}

/// Ordinary arrows end at a crossing. Keeper shots belong to a timed
/// pattern and must resume at the same instant as the keeper.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Resident {
    kind: Kind,
    pos: DVec3,
    velocity: DVec3,
    yaw: f32,
    age: f32,
    health: f32,
    item: Stack,
    #[serde(default)]
    lost: bool,
    seed: u32,
    #[serde(default)]
    appearance: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    summoned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    behavior: Option<Behavior>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    volley: Option<Kind>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    raider: bool,
}

/// Only living residents have a gait and decisions in progress. Contact
/// drives both the first pose and steering before the next collision sweep.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Behavior {
    mood: Mood,
    mull: f32,
    alert: f32,
    attention: f32,
    stride: f32,
    hurt: f32,
    cooldown: f32,
    attack_age: f32,
    floor: bool,
    wall: bool,
    ceiling: bool,
    in_fluid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vigil: Option<Box<crate::creature::vigil::Duel>>,
}

impl Resident {
    fn resume(self) -> Creature {
        // Start interpolation at the saved pose. Keep the exact random state
        // reached by the resident, even if the constructor normalizes its seed.
        let mut c = Creature {
            seed: self.seed, vel: self.velocity, yaw: self.yaw, age: self.age,
            last_yaw: self.yaw, last_vel: self.velocity.as_vec3(),
            health: self.health, item: self.item, lost: self.lost, volley: self.volley, raider: self.raider,
            appearance: self.appearance.unwrap_or(self.seed), summoned: self.summoned,
            ..Creature::new(self.kind, self.pos, self.seed)
        };
        if let Some(b) = self.behavior.filter(|_| self.kind.is_living()) {
            c.mood = b.mood;
            c.mull = b.mull;
            c.alert = b.alert;
            c.attention = b.attention;
            c.stride = b.stride;
            c.hurt = b.hurt;
            c.cooldown = b.cooldown;
            c.attack_age = b.attack_age;
            c.contact = physics::Contact { floor: b.floor, wall: b.wall, ceiling: b.ceiling };
            c.in_fluid = b.in_fluid;
            if c.vigil.is_some() && b.vigil.is_some() {
                c.vigil = b.vigil;
            }
        } else if let Mood::Roam { heading } = &mut c.mood {
            // Older saves only recorded facing. Fly or swim along that
            // bearing instead of turning toward the constructor's random yaw.
            *heading = c.yaw;
        }
        c
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Realm {
    #[serde(default)]
    pub dimension: Dimension,
    /// Missing in older saves, whose unedited terrain must regenerate as before.
    #[serde(default)]
    pub expanded: bool,
    /// Pre-court worlds retain both their landmarks and their old terrain.
    #[serde(default)]
    pub vigils: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trial: Option<courts::Trial>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    siege: Option<courts::Siege>,
    pub days: f64,
    tick: u64,
    #[serde(default)]
    random_state: Option<u32>,
    weather: Weather,
    machines: Vec<(Pos, Machine)>,
    #[serde(default)]
    residents: Vec<Resident>,
    #[serde(default, skip_serializing_if = "crate::vehicle::Fleet::is_empty")]
    fleet: crate::vehicle::Fleet,
    #[serde(default)]
    chart: FxHashSet<(i32, i32)>,
    #[serde(default)]
    pin: Option<(i32, i32)>,
    #[serde(default)]
    pending: Vec<(u64, Pos)>,
    #[serde(default)]
    changed: Vec<Pos>,
    #[serde(default)]
    landing: bool,
    #[serde(default)]
    check_landing: bool,
    #[serde(default)]
    return_point: Option<ReturnPoint>,
}

// Set the terrain version before sampling even the arrival position.
fn realm_world(seed: u64, dimension: Dimension, expanded: bool, vigils: bool) -> World {
    let mut world = World::in_dimension(seed, dimension);
    let generator = Arc::make_mut(&mut world.generator);
    generator.expanded = expanded;
    generator.vigils = expanded && vigils;
    world
}

impl Realm {
    pub(crate) fn snapshot(s: &Sim, leaving: bool) -> Self {
        let p = &s.player;
        Self {
            dimension: s.dimension(),
            expanded: s.world.generator.expanded,
            vigils: s.world.generator.has_vigils(),
            trial: if p.dead { None } else { s.trial.clone() },
            siege: if p.dead { None } else { s.siege },
            days: s.days,
            tick: s.tick,
            random_state: Some(s.seed),
            weather: s.weather,
            fleet: s.fleet.snapshot(),
            machines: s.machines.iter().map(|(p, m)| (*p, m.clone())).collect(),
            residents: s.creatures.iter()
                .filter(|c| !c.dead && match c.kind {
                    Kind::Arrow => false,
                    Kind::Barb => !p.dead && c.volley.is_some(),
                    _ => !(p.dead && (c.raider || c.vigil.as_ref().is_some_and(|d| d.bound))),
                })
                .map(|c| Resident {
                    kind: c.kind, pos: c.pos, velocity: c.vel, yaw: c.yaw, age: c.age,
                    health: c.health, item: c.item, lost: c.lost, seed: c.seed, appearance: Some(c.appearance),
                    summoned: c.summoned, volley: c.volley, raider: c.raider,
                    behavior: c.kind.is_living().then_some(Behavior {
                        mood: c.mood, mull: c.mull, alert: c.alert, attention: c.attention,
                        stride: c.stride, hurt: c.hurt, cooldown: c.cooldown, attack_age: c.attack_age,
                        floor: c.contact.floor, wall: c.contact.wall, ceiling: c.contact.ceiling,
                        in_fluid: c.in_fluid,
                        vigil: c.vigil.clone(),
                    }),
                }).collect(),
            chart: s.chart_seen.clone(),
            pin: s.pin,
            pending: s.later.iter().map(|e| e.0)
                .chain(s.sleeping.values().flat_map(|c| c.ticks.iter().map(|&p| (s.tick, p)))).collect(),
            changed: s.world.changed.iter().copied()
                .chain(s.sleeping.values().flat_map(|c| c.neighbours.iter().copied())).collect(),
            landing: s.landing,
            check_landing: s.check_landing,
            return_point: leaving.then_some(ReturnPoint {
                pos: p.pos, spawn: p.spawn, yaw: p.yaw, pitch: p.pitch, flying: p.flying,
            }),
        }
    }

    pub(crate) fn stacks(&self) -> impl Iterator<Item = &Stack> {
        self.machines.iter().flat_map(|(_, m)| match m {
            Machine::Coffer(i) | Machine::Kiln { slots: i, .. } => i.slots.as_slice(),
            Machine::Waystone(_) => &[],
        }).chain(self.residents.iter().map(|r| &r.item))
    }

    pub(crate) fn remap(&mut self, fix: impl Fn(&mut Stack)) {
        for (_, machine) in &mut self.machines {
            let (inventory, expected) = match machine {
                Machine::Kiln { slots, .. } => (slots, 3),
                Machine::Coffer(slots) => (slots, 30),
                Machine::Waystone(_) => continue,
            };
            inventory.slots.resize(expected, Stack::EMPTY);
            inventory.slots.iter_mut().for_each(&fix);
        }
        for r in &mut self.residents {
            fix(&mut r.item);
        }
        self.residents.retain(|r| r.kind.is_living() || !r.item.is_empty()
            || (r.kind == Kind::Barb && r.volley.is_some_and(Kind::keeper)));
    }

    pub(crate) fn resume(self, seed: u64, mut player: Player) -> Sim {
        if let Some(point) = self.return_point {
            player.spawn = point.spawn;
            player.relocate(point.pos);
            player.yaw = point.yaw;
            player.pitch = point.pitch;
            player.flying = point.flying && player.mode == Mode::Shape;
        }
        let mut sim = Sim::new(realm_world(seed, self.dimension, self.expanded, self.vigils), player);
        sim.days = self.days;
        sim.tick = self.tick;
        if let Some(state) = self.random_state { sim.seed = state; }
        sim.weather = self.weather;
        sim.fleet = self.fleet;
        sim.fleet.resume(&sim.player);
        sim.machines.extend(self.machines);
        sim.chart_seen = self.chart;
        sim.pin = self.pin;
        sim.trial = self.trial;
        sim.siege = self.siege;
        sim.landing = self.landing;
        sim.check_landing = self.check_landing;
        sim.world.changed = self.changed;
        for (tick, pos) in self.pending {
            if sim.queued.insert(pos) {
                sim.later.push(Reverse((tick, pos)));
            }
        }
        sim.creatures.extend(self.residents.into_iter().map(Resident::resume));
        sim
    }
}

impl Sim {
    pub fn dimension(&self) -> Dimension {
        self.world.generator.dimension
    }

    pub fn visited(&self, dimension: Dimension) -> bool {
        self.dimension() == dimension || self.away.iter().any(|r| r.dimension == dimension)
    }

    /// Build the destination without consuming the running simulation. The
    /// caller commits the transition only after both saves have succeeded.
    pub fn crossing(&self, seed: u64, dimension: Dimension) -> Option<Sim> {
        if dimension == self.dimension() || self.player.dead || self.landing || self.fleet.current().is_some() {
            return None;
        }
        let mut player = self.player.clone();
        let mut next = if let Some(realm) = self.away.iter().find(|r| r.dimension == dimension) {
            realm.clone().resume(seed, player)
        } else {
            let world = realm_world(seed, dimension, self.world.generator.expanded, self.world.generator.vigils);
            let start = world.generator.arrival();
            player.spawn = start;
            player.relocate(start);
            player.yaw = 0.0;
            player.pitch = -8f32.to_radians();
            player.flying = false;
            let mut sim = Sim::new(world, player);
            sim.landing = true;
            sim
        };
        next.away.extend(self.away.iter().filter(|r| r.dimension != dimension).cloned());
        next.away.push(Realm::snapshot(self, true));
        next.rules = self.rules;
        next.check_landing = !next.landing;
        next.events.push(Event::Teleported);
        Some(next)
    }
}
