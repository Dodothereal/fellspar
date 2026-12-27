//! Compact simulation snapshots for the places a traveller leaves behind.
//! A sleeping dimension keeps no streamed columns, meshes or worker threads.

use super::*;
use crate::worldgen::Dimension;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ReturnPoint {
    pos: DVec3,
    spawn: DVec3,
    yaw: f32,
    pitch: f32,
    flying: bool,
}

/// Save tangible entities, including drops scattered on death. A projectile
/// already in flight ends at the crossing.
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Realm {
    #[serde(default)]
    pub dimension: Dimension,
    pub days: f64,
    tick: u64,
    #[serde(default)]
    random_state: Option<u32>,
    weather: Weather,
    machines: Vec<(Pos, Machine)>,
    #[serde(default)]
    residents: Vec<Resident>,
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

impl Realm {
    pub(crate) fn snapshot(s: &Sim, leaving: bool) -> Self {
        let p = &s.player;
        Self {
            dimension: s.dimension(),
            days: s.days,
            tick: s.tick,
            random_state: Some(s.seed),
            weather: s.weather,
            machines: s.machines.iter().map(|(p, m)| (*p, m.clone())).collect(),
            residents: s.creatures.iter()
                .filter(|c| !c.dead && !matches!(c.kind, Kind::Arrow | Kind::Barb))
                .map(|c| Resident {
                    kind: c.kind, pos: c.pos, velocity: c.vel, yaw: c.yaw, age: c.age,
                    health: c.health, item: c.item, lost: c.lost, seed: c.seed, appearance: Some(c.appearance),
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
        self.residents.retain(|r| r.kind.is_living() || !r.item.is_empty());
    }

    pub(crate) fn resume(self, seed: u64, mut player: Player) -> Sim {
        if let Some(point) = self.return_point {
            player.spawn = point.spawn;
            player.relocate(point.pos);
            player.yaw = point.yaw;
            player.pitch = point.pitch;
            player.flying = point.flying && player.mode == Mode::Shape;
        }
        let mut sim = Sim::new(World::in_dimension(seed, self.dimension), player);
        sim.days = self.days;
        sim.tick = self.tick;
        if let Some(state) = self.random_state { sim.seed = state; }
        sim.weather = self.weather;
        sim.machines.extend(self.machines);
        sim.chart_seen = self.chart;
        sim.pin = self.pin;
        sim.landing = self.landing;
        sim.check_landing = self.check_landing;
        sim.world.changed = self.changed;
        for (tick, pos) in self.pending {
            if sim.queued.insert(pos) {
                sim.later.push(Reverse((tick, pos)));
            }
        }
        for r in self.residents {
            sim.creatures.push(Creature {
                // A new creature normalizes its starting seed. Preserve the
                // exact random state already reached by a returning resident.
                seed: r.seed, vel: r.velocity, yaw: r.yaw, last_yaw: r.yaw, age: r.age, health: r.health, item: r.item, lost: r.lost,
                last_vel: r.velocity.as_vec3(), appearance: r.appearance.unwrap_or(r.seed),
                ..Creature::new(r.kind, r.pos, r.seed)
            });
        }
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
        if dimension == self.dimension() || self.player.dead || self.landing {
            return None;
        }
        let mut player = self.player.clone();
        let mut next = if let Some(realm) = self.away.iter().find(|r| r.dimension == dimension) {
            realm.clone().resume(seed, player)
        } else {
            let world = World::in_dimension(seed, dimension);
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
