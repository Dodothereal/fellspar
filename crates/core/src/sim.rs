//! The running world: time, weather, machines, growth and everything alive.

pub mod courts;
mod population;
mod relics;
mod realm;
pub use realm::Realm;

use crate::block::{self, FACE_DIR, Model, Shape, State, id, id_of, is_sward, meta_of, reg, with_meta};
use crate::chunk::*;
use crate::creature::{Creature, Deed, FlowField, Kind, Scene, birth_seed, step_all};
use crate::fluid;
use crate::inventory::Inventory;
use crate::item::{self, Stack, Use, it};
use crate::noise::{mix, unit};
use crate::physics::{self, Hit};
use crate::player::{Mode, Player, REACH};
use crate::recipe::{self, Recipe, Station};
use crate::resonance::{self, Effect, Pos};
use crate::world::World;
use crate::worldgen::Dimension;
use glam::DVec3;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const TICKS_PER_SECOND: f64 = 20.0;
pub const DT: f64 = 1.0 / TICKS_PER_SECOND;
/// Real seconds in one day.
pub const DAY_SECONDS: f64 = 1440.0;

/// Something the presentation layer may want to show or play.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    Broke { at: Pos, state: State },
    Placed { at: Pos, state: State },
    Dug { at: Pos, face: usize, state: State },
    Step { state: State, loud: bool },
    Landed { drop: f64 },
    Hurt,
    Died,
    Ate(Stack),
    Drank(Stack),
    Picked(Stack),
    ToolBroke,
    Voice { kind: Kind, at: DVec3 },
    VigilStrike { attack: crate::creature::vigil::Attack, at: DVec3 },
    VigilBell { at: DVec3 },
    Drill { at: Pos },
    Wounded { kind: Kind, at: DVec3 },
    Slain { kind: Kind, at: DVec3 },
    Faded { at: DVec3 },
    Slam { at: DVec3 },
    Chime { at: Pos, note: u8, wood: u16 },
    Click { at: Pos },
    Opened { at: Pos },
    Splash { at: DVec3 },
    Swung,
    Shot { at: DVec3 },
    Quench { at: Pos },
    Thunder { at: DVec3 },
    Teleported,
    Vehicle(crate::vehicle::Effect),
    /// A short line for the player.
    Say(&'static str),
}

/// Blocks with contents.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Machine {
    Coffer(Inventory),
    Kiln { slots: Inventory, burn: f32, burn_max: f32, done: f32 },
    Waystone(String),
}

pub const KILN_IN: usize = 0;
pub const KILN_FUEL: usize = 1;
pub const KILN_OUT: usize = 2;

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Weather {
    /// 0 clear to 1 storm, eased toward `goal`.
    pub storm: f32,
    pub goal: f32,
    pub cloud: f32,
    pub wind: f32,
    /// Ticks until the sky changes its mind.
    pub until: u32,
}

/// Progress on the block being mined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mining {
    pub at: [i32; 3],
    pub state: State,
    pub done: f32,
}

/// Events whose terrain has streamed out. Kept off the active tick heap
/// so a distant flood cannot starve the player's machines every tick.
#[derive(Default)]
struct SleepingColumn {
    ticks: Vec<Pos>,
    neighbours: Vec<Pos>,
}

pub struct Sim {
    pub world: World,
    pub player: Player,
    /// One exploration record per dimension, in 64-block cells.
    pub chart_seen: FxHashSet<(i32, i32)>,
    /// A player marker in this dimension, stored in block coordinates.
    pub pin: Option<(i32, i32)>,
    pub trial: Option<courts::Trial>,
    pub siege: Option<courts::Siege>,
    pub(crate) away: Vec<Realm>,
    /// First landing still needs to choose a safe floor. Also saved if the
    /// game closes while the first columns are streaming.
    pub landing: bool,
    /// Recheck a return point or waystone when its terrain arrives, even
    /// if the game closed during transit. This is not a new spawn.
    pub check_landing: bool,
    pub creatures: Vec<Creature>,
    pub fleet: crate::vehicle::Fleet,
    pub machines: FxHashMap<Pos, Machine>,
    pub days: f64,
    pub tick: u64,
    pub weather: Weather,
    pub events: Vec<Event>,
    pub mining: Option<Mining>,
    /// Seconds until the player may swing or place again.
    pub busy: f32,
    /// Suppress repeated fullness messages while the button stays down.
    last_food_use: Option<u64>,
    pub draw: f32,
    pub rules: Rules,
    flow: FlowField,
    later: BinaryHeap<Reverse<(u64, Pos)>>,
    queued: FxHashSet<Pos>,
    sleeping: FxHashMap<ColPos, SleepingColumn>,
    seed: u32,
    pub stats: SimStats,
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub spawns: bool,
    pub weather: bool,
    pub clock: bool,
    /// Most creatures alive near the player.
    pub crowd: usize,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { spawns: true, weather: true, clock: true, crowd: 70 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SimStats {
    pub updates: u32,
    pub creatures: u32,
    pub micros: u32,
}

/// No mutation occurs during this query. Interior positions can share one
/// column borrow for the centre, six faces and eight slope neighbours.
fn resonance_near(w: &World, p: Pos) -> bool {
    let (lx,lz) = (p.0 as usize & (CS-1), p.2 as usize & (CS-1));
    let local = if (1..CS-1).contains(&lx) && (1..CS-1).contains(&lz) { w.column(p.0,p.2) } else { None };
    let get = |x:i32,y:i32,z:i32| {
        if let Some(c) = local {
            id_of(c.col.get((lx as i32+x) as usize,p.1+y,(lz as i32+z) as usize))
        } else {
            id_of(w.get(p.0+x,p.1+y,p.2+z))
        }
    };
    block::resonant(get(0,0,0))
        || FACE_DIR.iter().any(|d| block::resonant(get(d[0],d[1],d[2])))
        || [(1,0),(-1,0),(0,1),(0,-1)].iter().any(|&(x,z)| [-1,1].iter().any(|&y| get(x,y,z)==id::FILAMENT))
}

impl Sim {
    pub fn new(world: World, player: Player) -> Sim {
        let seed = world.generator.seed ^ 0xD1CE;
        Sim {
            world,
            player,
            chart_seen: FxHashSet::default(),
            pin: None,
            trial: None,
            siege: None,
            away: Vec::new(),
            landing: false,
            check_landing: false,
            creatures: Vec::new(),
            fleet: crate::vehicle::Fleet::default(),
            machines: FxHashMap::default(),
            days: 0.34,
            tick: 0,
            weather: Weather { cloud: 0.40, wind: 0.6, until: 9000, ..Default::default() },
            events: Vec::new(),
            mining: None,
            busy: 0.0,
            last_food_use: None,
            draw: 0.0,
            rules: Rules::default(),
            flow: FlowField::default(),
            later: BinaryHeap::new(),
            queued: FxHashSet::default(),
            sleeping: FxHashMap::default(),
            seed,
            stats: SimStats::default(),
        }
    }

    fn roll(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        unit(self.seed.wrapping_mul(0x9E37_79B1))
    }

    pub fn night(&self) -> bool {
        let h = self.days.fract();
        !(0.235..0.775).contains(&h)
    }

    fn schedule(&mut self, p: Pos, after: u64) {
        if self.queued.insert(p) {
            self.later.push(Reverse((self.tick + after, p)));
        }
    }

    /// Advance one twentieth of a second.
    pub fn step(&mut self) {
        let t0 = std::time::Instant::now();
        self.world.begin_edit_marks();
        self.tick += 1;
        if self.rules.clock {
            self.days += DT / DAY_SECONDS;
        }
        self.change_weather();
        self.busy = (self.busy - DT as f32).max(0.0);

        if !self.sleeping.is_empty() && self.tick.is_multiple_of(5) {
            self.wake_columns();
        }
        self.react();
        self.run_later();
        self.advance_courts();
        self.grow();
        self.run_machines();
        self.tick_fleet();
        self.live();
        // A tick-zero save may already have residents or uncollected loot.
        // Only give an empty world the extra arrival pass.
        if self.rules.spawns && (self.tick.is_multiple_of(10) || (self.tick == 1 && self.creatures.is_empty())) {
            self.populate();
        }
        if self.player.endure(DT as f32) {
            if self.player.dead { self.abandon_court(); }
            self.events.push(if self.player.dead { Event::Died } else { Event::Hurt });
        }
        if self.tick.is_multiple_of(5) {
            self.tread();
        }
        self.world.end_edit_marks();
        self.stats.creatures = self.creatures.len() as u32;
        self.stats.micros = t0.elapsed().as_micros() as u32;
    }

    fn change_weather(&mut self) {
        if !self.rules.weather || self.dimension() == Dimension::Cinder {
            return;
        }
        let w = &mut self.weather;
        w.storm += (w.goal - w.storm) * 0.004;
        w.cloud += (0.38 + w.goal * 0.55 - w.cloud) * 0.004;
        w.wind += (0.5 + w.goal * 0.9 - w.wind) * 0.004;
        w.until = w.until.saturating_sub(1);
        if w.until == 0 {
            let (a, b) = (self.roll(), self.roll());
            let w = &mut self.weather;
            // Mostly fair, sometimes wet.
            w.goal = if w.goal > 0.1 || a < 0.68 { 0.0 } else { 0.55 + b * 0.45 };
            w.until = 4000 + (b * 14_000.0) as u32;
        }
        if self.weather.storm > 0.72 && self.roll() < 0.0022 {
            let (a, d) = (self.roll() as f64 * std::f64::consts::TAU, 60.0 + self.roll() as f64 * 240.0);
            let at = self.player.pos + DVec3::new(a.cos() * d, 40.0, a.sin() * d);
            self.events.push(Event::Thunder { at });
        }
    }

    /// Restore work when the corresponding columns are resident again.
    fn wake_columns(&mut self) {
        self.sleeping.retain(|col, events| {
            if !self.world.ready(col.x * 32, col.z * 32) { return true; }
            self.world.changed.append(&mut events.neighbours);
            self.later.extend(events.ticks.iter().map(|&p| Reverse((self.tick, p))));
            false
        });
    }

    /// Follow up on blocks that changed since the last tick.
    fn react(&mut self) {
        let changed = std::mem::take(&mut self.world.changed);
        self.stats.updates = changed.len() as u32;
        let mut fx = Vec::new();
        for &p in &changed {
            if !self.world.ready(p.0, p.2) {
                self.sleeping.entry(ColPos::of_block(p.0, p.2)).or_default().neighbours.push(p);
                continue;
            }
            for d in [[0, 0, 0]].iter().chain(FACE_DIR.iter()) {
                let q = (p.0 + d[0], p.1 + d[1], p.2 + d[2]);
                let s = self.world.get(q.0, q.1, q.2);
                self.support(q, s);
                if let Some(f) = crate::mesh::fluid_in(s) {
                    self.schedule(q, fluid::pace(f));
                } else if id_of(s) == id::AIR && d == &[0, 0, 0] {
                    // A fresh gap: neighbouring fluid may want in.
                    let wet = FACE_DIR.iter().find_map(|d| crate::mesh::fluid_in(self.world.get(q.0 + d[0], q.1 + d[1], q.2 + d[2])));
                    if let Some(f) = wet {
                        self.schedule(q, fluid::pace(f));
                    }
                } else if s != 0 && fluid::floods(s) {
                    self.schedule(q, 5);
                }
            }
            if resonance_near(&self.world, p) {
                resonance::update_around(&mut self.world, p, &mut fx, |q, state| {
                    self.fleet.blocks(q, state) || obstructed(&self.player, &self.creatures, q, state)
                });
            }
        }
        self.effects(fx);
    }

    fn effects(&mut self, fx: Vec<Effect>) {
        for e in fx {
            match e {
                Effect::Later(p, d) => self.schedule(p, d),
                Effect::Click(p) => self.events.push(Event::Click { at: p }),
                Effect::Chime(p) => {
                    let note = (meta_of(self.world.get(p.0, p.1, p.2)) >> 1) as u8;
                    let wood = id_of(self.world.get(p.0, p.1 - 1, p.2));
                    self.events.push(Event::Chime { at: p, note, wood });
                }
            }
        }
    }

    /// Drop things that lost what they stood on.
    fn support(&mut self, p: Pos, s: State) {
        if s == 0 { return; }
        let r = reg();
        let d = r.def(s);
        let i = id_of(s);
        // The huge majority of changed neighbours are ordinary terrain,
        // solid construction or fluid; none of those has a support rule.
        // Return before even looking up their column or the block below.
        if !d.falls && !d.needs_floor
            && !matches!(d.shape, Shape::Model(Model::Ladder | Model::Wick | Model::Door))
            && !matches!(i, id::WAYSTONE | id::WAYSTONE_TOP | id::MIREPAD)
        { return; }
        if !self.world.ready(p.0, p.2) { return; }
        let below = self.world.get(p.0, p.1 - 1, p.2);
        if d.falls && !r.solid(below) && !matches!(r.def(below).shape, Shape::Leaves) {
            self.world.set(p.0, p.1, p.2, id::AIR);
            let c = Creature { item: Stack::new(id_of(s), 1), ..Creature::new(Kind::Falling, DVec3::new(p.0 as f64 + 0.5, p.1 as f64, p.2 as f64 + 0.5), 1) };
            self.creatures.push(c);
            return;
        }
        let holds = if d.needs_floor {
            match i {
                id::HANGING_VINE => id_of(self.world.get(p.0, p.1 + 1, p.2)) == i || r.solid(self.world.get(p.0, p.1 + 1, p.2)),
                id::BARLEY | id::EMBERROOT | id::BLUEBEAN => matches!(id_of(below), id::TILLED | id::TILLED_WET),
                id::REED | id::SEA_RIBBON => id_of(below) == i || r.solid(below),
                _ => r.solid(below) && !matches!(r.def(below).shape, Shape::Fence),
            }
        } else {
            match (d.shape, i) {
                (Shape::Model(Model::Ladder), _) => {
                    let f = FACE_DIR[block::FACING_FACE[(meta_of(s) & 3) as usize] ^ 1];
                    r.opaque(self.world.get(p.0 + f[0], p.1 + f[1], p.2 + f[2]))
                }
                (Shape::Model(Model::Wick), _) => match meta_of(s) {
                    m @ 1..=4 => {
                        let f = FACE_DIR[block::FACING_FACE[(m - 1) as usize] ^ 1];
                        r.solid(self.world.get(p.0 + f[0], p.1 + f[1], p.2 + f[2]))
                    }
                    _ => r.solid(below),
                },
                (Shape::Model(Model::Door), _) => {
                    let upper = meta_of(s) & 8 != 0;
                    let other = self.world.get(p.0, if upper { p.1 - 1 } else { p.1 + 1 }, p.2);
                    id_of(other) == i && (upper || r.solid(below))
                }
                (_, id::WAYSTONE) => id_of(self.world.get(p.0, p.1 + 1, p.2)) == id::WAYSTONE_TOP,
                (_, id::WAYSTONE_TOP) => id_of(below) == id::WAYSTONE,
                (_, id::MIREPAD) => crate::mesh::fluid_in(below) == Some(id::WATER) || r.solid(below),
                _ => true,
            }
        };
        if !holds {
            self.shatter(p, s, &Stack::EMPTY, true);
        }
    }

    /// Remove a block and scatter what it yields.
    fn shatter(&mut self, p: Pos, s: State, tool: &Stack, yields: bool) {
        self.take_block(p, s, tool, yields);
        self.events.push(Event::Broke { at: p, state: s });
    }

    fn take_block(&mut self, p: Pos, s: State, tool: &Stack, yields: bool) {
        // Water plants leave their water behind.
        let left = if crate::mesh::submerged(id_of(s)) { id::WATER } else { id::AIR };
        self.world.set(p.0, p.1, p.2, left);
        if yields {
            let mut h = mix(p.0, p.1, p.2, self.tick as u32);
            let list = item::drops(s, tool, || {
                h = h.wrapping_mul(0x5851_F42D).wrapping_add(0x1405_7B7F);
                unit(h.rotate_left(9))
            });
            for d in list {
                self.spill(d, DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.35, p.2 as f64 + 0.5));
            }
        }
        if id_of(s) == id::COFFER && !self.machines.contains_key(&p) {
            for st in crate::worldgen::ruins::loot(&self.world.generator, p.0, p.1, p.2).unwrap_or_default() {
                self.spill(st, DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.5, p.2 as f64 + 0.5));
            }
        }
        if let Some(Machine::Coffer(inv) | Machine::Kiln { slots: inv, .. }) = self.machines.remove(&p) {
            for st in inv.slots {
                if !st.is_empty() {
                    self.spill(st, DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.5, p.2 as f64 + 0.5));
                }
            }
        }
    }

    /// Put an item on the ground.
    pub fn spill(&mut self, s: Stack, at: DVec3) {
        self.drop_stack(s, at, false);
    }

    fn drop_stack(&mut self, s: Stack, at: DVec3, lost: bool) {
        if s.is_empty() {
            return;
        }
        let (a, v) = (self.roll() as f64 * std::f64::consts::TAU, 1.0 + self.roll() as f64);
        let vel = DVec3::new(a.cos() * v, 3.2, a.sin() * v);
        let seed = birth_seed(at, self.tick) ^ self.seed;
        self.creatures.push(Creature { lost, ..Creature::drop(s, at, vel, seed) });
    }

    fn run_later(&mut self) {
        let mut fx = Vec::new();
        // Bounded, so a burst of flooding spreads over ticks instead of stalling.
        for _ in 0..6000 {
            let Some(&Reverse((due, p))) = self.later.peek() else { break };
            if due > self.tick {
                break;
            }
            self.later.pop();
            if !self.world.ready(p.0, p.2) {
                self.sleeping.entry(ColPos::of_block(p.0, p.2)).or_default().ticks.push(p);
                continue;
            }
            self.queued.remove(&p);
            let s = self.world.get(p.0, p.1, p.2);
            if id_of(s) == id::TREADLE {
                self.release_treadle(p, s);
                continue;
            }
            if block::resonant(id_of(s)) && resonance::tick_around(&mut self.world, p, &mut fx, |q, state| {
                self.fleet.blocks(q, state) || obstructed(&self.player, &self.creatures, q, state)
            }) {
                continue;
            }
            let hot = id_of(s) == id::EMBERFLOW;
            // Only wet emberflow can turn solid. Retry the cell on its normal
            // clock so moving the hull or draining the water needs no edit.
            if hot && self.fleet.blocks(p, if meta_of(s) == 0 { id::BASALT } else { id::CINDERROCK })
                && FACE_DIR.iter().any(|d| crate::mesh::fluid_in(self.world.get(p.0 + d[0], p.1 + d[1], p.2 + d[2])) == Some(id::WATER))
            {
                self.schedule(p, fluid::pace(id::EMBERFLOW));
                continue;
            }
            if fluid::update(&mut self.world, p.0, p.1, p.2) {
                let now = self.world.get(p.0, p.1, p.2);
                if hot && reg().solid(now) {
                    self.events.push(Event::Quench { at: p });
                } else if crate::mesh::fluid_in(now).is_some() && crate::mesh::fluid_in(s).is_none() && s != 0 {
                    // Washed away.
                    let mut f = || 0.5;
                    for d in item::drops(s, &Stack::EMPTY, &mut f) {
                        self.spill(d, DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.4, p.2 as f64 + 0.5));
                    }
                }
            }
        }
        self.effects(fx);
    }

    /// Follow the original tick and position order. Most random draws simply
    /// hit rock, air or healthy ground cover. Inspect consecutive no-op draws
    /// from a single borrowed column. Reacquire after a real update: its
    /// height map or even the PRNG seed may have changed.
    fn grow(&mut self) {
        let c = ColPos::of_block(self.player.pos.x.floor() as i32, self.player.pos.z.floor() as i32);
        let r = reg();
        for dz in -4..=4 {
            for dx in -4..=4 {
                let p = c.offset(dx, dz);
                let mut k = 0;
                while k < 3 {
                    let Some(loaded) = self.world.columns.get(&p).filter(|l| l.light.is_some()) else { break };
                    let col = &loaded.col;
                    let update = (k..3).find_map(|sample| {
                        k = sample + 1;
                        let h = mix(p.x, sample + self.tick as i32 * 7, p.z, self.seed);
                        let (lx, lz) = ((h & 31) as usize, (h >> 5 & 31) as usize);
                        let top = col.sky[lz * CS + lx] as i32;
                        let y = if sample < 2 { top - 1 + (h >> 10 & 3) as i32 - 1 } else { Y_MIN + 6 + (h >> 10) as i32 % (top - Y_MIN).max(8) };
                        let i = id_of(col.get(lx, y, lz));
                        let needs_update = match i {
                            id::BARLEY | id::EMBERROOT | id::BLUEBEAN | id::TILLED | id::TILLED_WET => true,
                            id::LOAM => r.absorb[id_of(col.get(lx, y+1, lz)) as usize] == 0,
                            i if is_sward(i) => {
                                let up = col.get(lx, y+1, lz);
                                r.opaque(up) || crate::mesh::fluid_in(up).is_some()
                            },
                            _ => loaded.edited != 0 && r.flags(i) & block::F_LEAVES != 0,
                        };
                        needs_update.then_some((p.x * 32 + lx as i32, y, p.z * 32 + lz as i32, h >> 16))
                    });
                    if let Some((x,y,z,h)) = update { self.random_tick(x,y,z,h); }
                }
            }
        }
    }

    pub fn random_tick(&mut self, x: i32, y: i32, z: i32, h: u32) {
        let s = self.world.get(x, y, z);
        let up = self.world.get(x, y + 1, z);
        let r = reg();
        match id_of(s) {
            id::BARLEY | id::EMBERROOT | id::BLUEBEAN => {
                let stage = meta_of(s) & 7;
                let l = self.world.light_at(x, y, z);
                let bright = (l & 15).max(l >> 4 & 15).max(l >> 8 & 15).max(l >> 12);
                let wet = id_of(self.world.get(x, y - 1, z)) == id::TILLED_WET;
                if stage < 7 && bright >= 9 && (wet || h & 3 == 0) {
                    self.world.set(x, y, z, with_meta(id_of(s), stage + 1));
                }
            }
            i @ (id::TILLED | id::TILLED_WET) => {
                let wet = (-4..=4).any(|dx| (-4..=4).any(|dz| crate::mesh::fluid_in(self.world.get(x + dx, y, z + dz)) == Some(id::WATER)))
                    || (self.weather.storm > 0.3 && y + 1 >= self.world.sky_at(x, z));
                let crop = matches!(id_of(up), id::BARLEY | id::EMBERROOT | id::BLUEBEAN);
                if r.opaque(up) || (!wet && i == id::TILLED && !crop && h & 7 == 0) {
                    self.world.set(x, y, z, id::LOAM);
                } else if wet != (i == id::TILLED_WET) {
                    self.world.set(x, y, z, if wet { id::TILLED_WET } else { id::TILLED });
                }
            }
            // Turf creeps over bare loam and dies in the dark.
            id::LOAM if self.world.light_at(x, y + 1, z) & 15 >= 9 && r.absorb[id_of(up) as usize] == 0 => {
                let (dx, dy, dz) = ((h & 3) as i32 - 1, (h >> 2 & 3) as i32 - 1, (h >> 4 & 3) as i32 - 1);
                let n = id_of(self.world.get(x + dx, y + dy, z + dz));
                if is_sward(n) {
                    self.world.set(x, y, z, n);
                }
            }
            i if is_sward(i) && (r.opaque(up) || crate::mesh::fluid_in(up).is_some()) => {
                self.world.set(x, y, z, id::LOAM);
            }
            _ if r.flags(s) & block::F_LEAVES != 0 && self.world.column(x, z).is_some_and(|c| c.edited != 0)
                && !self.leaf_is_fed(x, y, z) => {
                self.shatter((x, y, z), s, &Stack::EMPTY, true);
            }
            _ => {}
        }
    }

    /// An edited leaf survives if timber (or the unknown world boundary)
    /// touches any of the leaves reachable in seven steps. Mark each queried
    /// cell, including empty cells, before reading it. The bounded diamond
    /// holds 575 queue entries; the one-cell apron also fits in 17³ bits.
    fn leaf_is_fed(&self, x: i32, y: i32, z: i32) -> bool {
        const SIDE: usize = 17;
        const PLANE: usize = SIDE * SIDE;
        const CENTER: usize = 8 * (1 + SIDE + PLANE);
        let mut seen = [0u64; (SIDE * PLANE).div_ceil(64)];
        let mut queue = [0u16; 575];
        queue[0] = CENTER as u16;
        seen[CENTER / 64] |= 1 << (CENTER & 63);
        let (mut begin, mut end) = (0, 1);
        // 17×17 horizontal extent spans at most four 32×32 columns.
        let base = ColPos::of_block(x.wrapping_sub(8), z.wrapping_sub(8));
        let far = ColPos::of_block(x.wrapping_add(8), z.wrapping_add(8));
        let cols: [Option<&Column>; 4] = std::array::from_fn(|i| {
            let p = ColPos::new(if i & 1 == 0 { base.x } else { far.x }, if i < 2 { base.z } else { far.z });
            self.world.columns.get(&p).map(|l| l.col.as_ref())
        });
        let r = reg();
        for depth in 0..=7 {
            let count = end;
            for k in begin..count {
                let p = queue[k] as usize;
                for n in [p+1,p-1,p+SIDE,p-SIDE,p+PLANE,p-PLANE] {
                    let bit = 1u64 << (n & 63);
                    if seen[n / 64] & bit != 0 { continue; }
                    seen[n / 64] |= bit;
                    let u = x.wrapping_add((n % SIDE) as i32 - 8);
                    let v = z.wrapping_add((n / PLANE) as i32 - 8);
                    let j = y.wrapping_add((n / SIDE % SIDE) as i32 - 8);
                    let col = usize::from((u >> 5) != base.x) | (usize::from((v >> 5) != base.z) << 1);
                    let s = if j >= Y_MAX { id::AIR } else {
                        cols[col].map_or(id::UNDERBONE, |c| c.get((u & 31) as usize,j,(v & 31) as usize))
                    };
                    if id_of(s) == id::UNDERBONE || recipe::LOGS.contains(&id_of(s)) { return true; }
                    if depth < 7 && r.flags(s) & block::F_LEAVES != 0 {
                        queue[end] = n as u16;
                        end += 1;
                    }
                }
            }
            if end == count { break; }
            begin = count;
        }
        false
    }

    fn run_machines(&mut self) {
        let mut flips = Vec::new();
        for (&p, m) in self.machines.iter_mut() {
            let Machine::Kiln { slots, burn, burn_max, done } = m else { continue };
            let was = *burn > 0.0;
            let input = slots.slots[KILN_IN];
            // Kilns keep cooking in unloaded columns. Reconcile their light
            // after streaming back in, even if the fire went out while away.
            let sync = self.tick.is_multiple_of(20);
            if input.is_empty() && !was && *done == 0.0 && !sync { continue; }
            let result = recipe::smelt(input.id).filter(|_| !input.is_empty());
            let out = slots.slots[KILN_OUT];
            let fits = result.is_some_and(|(r, _)| out.is_empty() || (out.id == r && out.n < out.def().stack));
            if *burn <= 0.0 && fits {
                let f = slots.slots[KILN_FUEL];
                if let Some(t) = recipe::fuel(f.id).filter(|_| !f.is_empty()) {
                    *burn = t;
                    *burn_max = t;
                    let s = &mut slots.slots[KILN_FUEL];
                    s.n -= 1;
                    if s.n == 0 {
                        // The pail survives its contents.
                        *s = if f.id == it::PAIL_EMBER { Stack::new(it::PAIL, 1) } else { Stack::EMPTY };
                    }
                }
            }
            if *burn > 0.0 {
                *burn = (*burn - DT as f32).max(0.0);
                if let (true, Some((r, time))) = (fits, result) {
                    *done += DT as f32 / time;
                    if *done >= 1.0 {
                        *done = 0.0;
                        slots.slots[KILN_IN].n -= 1;
                        if slots.slots[KILN_IN].n == 0 {
                            slots.slots[KILN_IN] = Stack::EMPTY;
                        }
                        let o = &mut slots.slots[KILN_OUT];
                        *o = Stack::new(r, if o.is_empty() { 1 } else { o.n + 1 });
                    }
                } else {
                    *done = 0.0;
                }
            } else {
                *done = (*done - DT as f32 * 0.5).max(0.0);
            }
            let lit = *burn > 0.0;
            if was != lit || (sync && self.world.ready(p.0, p.2) && (id_of(self.world.get(p.0, p.1, p.2)) == id::KILN_LIT) != lit) {
                flips.push((p, lit));
            }
        }
        for (p, lit) in flips {
            let s = self.world.get(p.0, p.1, p.2);
            if matches!(id_of(s), id::KILN | id::KILN_LIT) {
                self.world.set(p.0, p.1, p.2, with_meta(if lit { id::KILN_LIT } else { id::KILN }, meta_of(s)));
            }
        }
    }

    fn live(&mut self) {
        // Keep guards, the keeper and both sides' projectiles on the same
        // clock while a checkpoint or portal restores the arena.
        if self.siege_loading() { return; }
        if self.tick.is_multiple_of(8) && self.creatures.iter().any(|c| c.kind.traits().hostile) {
            self.flow.rebuild_if_changed(&self.world, self.player.pos);
        }
        let deeds = {
            let s = Scene {
                world: &self.world,
                player: self.player.pos,
                prey: !self.player.dead && self.player.mode == Mode::Wander,
                flow: &self.flow,
                night: self.night(),
                dt: DT,
                tick: self.tick,
            };
            step_all(&mut self.creatures, &s)
        };
        if !self.fleet.is_empty() {
            for c in self.creatures.iter_mut().filter(|c| !c.dead && c.kind.is_living()) {
                c.pos = self.fleet.guard_walk(&self.world, c.kind.traits().body, c.last, c.pos, &mut c.contact);
            }
        }
        for d in deeds {
            match d {
                Deed::Strike { at, power } => {
                    if self.player.harm(power, true) {
                        let push = (self.player.pos - at).with_y(0.0).normalize_or_zero();
                        self.player.vel += push * 6.5 + DVec3::Y * 3.6;
                        self.events.push(if self.player.dead { Event::Died } else { Event::Hurt });
                    }
                }
                Deed::Volley { kind, from, vel } => {
                    let yaw = vel.x.atan2(-vel.z) as f32;
                    let pitch = vel.y.atan2(vel.x.hypot(vel.z)) as f32;
                    self.creatures.push(Creature {
                        vel, yaw, last_yaw: yaw, pitch, volley: Some(kind),
                        ..Creature::new(Kind::Barb, from, birth_seed(from, self.tick))
                    });
                    use crate::creature::vigil::Attack;
                    // A fan of shards makes a single sound at release.
                    if !self.events.iter().rev().take(2).any(|e| matches!(e,
                        Event::Shot { at } | Event::VigilStrike { attack: Attack::Shards, at } if *at == from
                    )) {
                        self.events.push(if kind == Kind::Glasswing {
                            Event::VigilStrike { attack: Attack::Shards, at: from }
                        } else {
                            Event::Shot { at: from }
                        });
                    }
                }
                Deed::Throw { from, vel } => {
                    let seed = birth_seed(from, self.tick);
                    self.creatures.push(Creature { vel, ..Creature::new(Kind::Barb, from, seed) });
                    self.events.push(Event::Shot { at: from });
                }
                Deed::Voice { kind, at } => self.events.push(Event::Voice { kind, at }),
                Deed::VigilStrike { attack, at } => self.events.push(Event::VigilStrike { attack, at }),
                Deed::Fade { at } => self.events.push(Event::Faded { at }),
                Deed::Slam { at } => self.events.push(Event::Slam { at }),
                Deed::Pierce { target, power, push } => {
                    // Later missiles still refer to the original creature indices.
                    self.apply_wound(target, power, push, self.player.pos);
                }
                Deed::Land { at, state } => self.come_to_rest(at, state),
            }
        }
        // Keep projectile target indices stable until the last deed, then
        // discard a failed attempt before awarding any simultaneous kills.
        if self.player.dead {
            self.abandon_court();
        } else {
            // Collect what the player is standing on.
            let mid = self.player.pos + DVec3::Y * 0.8;
            for c in &mut self.creatures {
                if c.kind == Kind::Drop && c.age > 0.6 && !c.dead && (c.pos - mid).length_squared() < 1.7 {
                    let left = self.player.pack.add(c.item);
                    if left < c.item.n {
                        self.events.push(Event::Picked(Stack { n: c.item.n - left, ..c.item }));
                    }
                    c.item.n = left;
                    c.dead = left == 0;
                }
            }
        }
        self.reap();
    }

    pub(crate) fn reap(&mut self) {
        let mut spoils = Vec::new();
        let mut settled = false;
        for c in &mut self.creatures {
            if c.dead && c.kind.is_living() && c.health <= 0.0 && c.hurt > 0.0 {
                self.events.push(Event::Slain { kind: c.kind, at: c.pos });
                if c.vigil.as_ref().is_some_and(|d| d.bound) {
                    self.player.journal.victory(c);
                    if c.kind == Kind::Kilnheart && let Some(siege) = self.siege.take() {
                        let best = &mut self.player.journal.siege_best;
                        *best = Some(best.map_or(siege.ticks, |t| t.min(siege.ticks)));
                    }
                    settled = true;
                }
                for s in c.spoils() {
                    spoils.push((s, c.pos + DVec3::Y * 0.4));
                }
            }
        }
        self.creatures.retain(|c| !c.dead && !(settled && c.volley.is_some()));
        for (s, at) in spoils {
            self.spill(s, at);
        }
    }

    fn come_to_rest(&mut self, at: DVec3, state: State) {
        let p = (at.x.floor() as i32, (at.y + 0.1).floor() as i32, at.z.floor() as i32);
        let s = self.world.get(p.0, p.1, p.2);
        if reg().def(s).replaceable && !self.fleet.blocks(p, state) {
            self.world.set(p.0, p.1, p.2, state);
            self.events.push(Event::Placed { at: p, state });
        } else {
            self.spill(Stack::new(id_of(state), 1), at + DVec3::Y * 0.4);
        }
    }

    /// An attack between ticks can be followed immediately by a save or a
    /// crossing. Turn the kill into ordinary drops before either can happen.
    pub fn wound(&mut self, i: usize, power: f32, push: DVec3, from: DVec3) {
        if !self.siege_loading() && self.apply_wound(i, power, push, from) {
            self.reap();
        }
    }

    /// Returns whether this hit killed the target, without moving any indices.
    pub(crate) fn apply_wound(&mut self, i: usize, power: f32, push: DVec3, from: DVec3) -> bool {
        let Some(c) = self.creatures.get_mut(i) else { return false };
        if c.dead || !c.kind.is_living() || c.hurt > 0.25 {
            return false;
        }
        c.harm(power, push, from);
        self.events.push(Event::Wounded { kind: c.kind, at: c.pos });
        c.dead
    }

    /// Nearest standable (or swimmable) cell at or below `y`.
    fn footing(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        let r = reg();
        for yy in (y - 24..=y).rev() {
            if yy <= Y_MIN + 5 {
                break;
            }
            let s = self.world.get(x, yy, z);
            if crate::mesh::fluid_in(s) == Some(id::WATER) && crate::mesh::fluid_in(self.world.get(x, yy - 1, z)) == Some(id::WATER) {
                return Some(yy);
            }
            let below = self.world.get(x, yy - 1, z);
            if !r.solid(s) && !r.solid(self.world.get(x, yy + 1, z)) && r.solid(below) && r.flags(below) & block::F_LEAVES == 0 && crate::mesh::fluid_in(s).is_none() {
                return Some(yy);
            }
        }
        None
    }

    /// Treadles sink under anything heavy.
    fn tread(&mut self) {
        let mut spots: Vec<Pos> = Vec::new();
        let mut look = |p: DVec3, w: &World| {
            let c = (p.x.floor() as i32, (p.y + 0.05).floor() as i32, p.z.floor() as i32);
            if w.get(c.0, c.1, c.2) == id::TREADLE {
                spots.push(c);
            }
        };
        look(self.player.pos, &self.world);
        for c in &self.creatures {
            look(c.pos, &self.world);
        }
        for p in spots {
            if self.world.get(p.0, p.1, p.2) == id::TREADLE {
                self.world.set(p.0, p.1, p.2, with_meta(id::TREADLE, 1));
                self.events.push(Event::Click { at: p });
                self.queued.remove(&p);
                self.schedule(p, 12);
            }
        }
    }

    fn release_treadle(&mut self, p: Pos, s: State) {
        if meta_of(s) & 1 == 0 {
            return;
        }
        let on = |q: DVec3| q.x.floor() as i32 == p.0 && q.z.floor() as i32 == p.2 && (q.y - p.1 as f64).abs() < 0.4;
        if on(self.player.pos) || self.creatures.iter().any(|c| on(c.pos)) {
            self.schedule(p, 6);
        } else {
            self.world.set(p.0, p.1, p.2, id::TREADLE);
            self.events.push(Event::Click { at: p });
        }
    }

    // --- What the player does -------------------------------------------------

    /// The block under the crosshair.
    pub fn target(&self) -> Option<Hit> {
        let reach = if self.player.mode == Mode::Shape { REACH + 2.0 } else { REACH };
        physics::raycast(&self.world, self.player.eye(), self.player.look(), reach, false)
    }

    /// The creature under the crosshair, if nearer than any block.
    pub fn target_creature(&self) -> Option<usize> {
        self.creature_at(self.target().as_ref())
    }

    /// Use a block pick taken from this same player/world state, so the HUD and
    /// outline share one ray without letting attacks use stale results.
    pub fn creature_at(&self, block: Option<&Hit>) -> Option<usize> {
        let limit = self.melee_limit(block);
        let (eye, d) = (self.player.eye(), self.player.look() * limit);
        let mut best: Option<(f64, usize)> = None;
        for (i, c) in self.creatures.iter().enumerate() {
            if c.dead || !c.kind.is_living() {
                continue;
            }
            if let Some(near) = c.melee_entry(&self.world, eye, d)
                && best.is_none_or(|b| near < b.0)
            {
                best = Some((near, i));
            }
        }
        best.map(|b| b.1)
    }

    /// Primary button. `fresh` is true on the first frame it goes down.
    pub fn strike(&mut self, dt: f32, fresh: bool) {
        if self.player.dead || self.siege_loading() {
            return;
        }
        let target = self.target();
        if let Some(i) = self.creature_at(target.as_ref()) {
            self.mining = None;
            // Keep the hold on the creature. Never tunnel into the wall
            // behind it between the initial hit and button release.
            if !fresh || self.busy > 0.0 { return; }
            self.busy = 0.42;
            self.events.push(Event::Swung);
            let held = self.player.holding();
            let falling = !self.player.contact.floor && self.player.vel.y < -1.0;
            let power = item::attack_power(&held) * if falling { 1.4 } else { 1.0 };
            let push = self.player.look().with_y(0.0).normalize_or_zero() * 7.0 + DVec3::Y * 3.8;
            self.melee(i, target.as_ref(), power, push);
            self.use_up();
            self.player.exhaust(0.05);
            return;
        }
        // A miss still moves the arm, without consuming food, durability
        // or a combat cooldown. Mining starts on this very same frame.
        if fresh { self.events.push(Event::Swung); }
        // A column awaiting lighting can be picked but rejects edits.
        let Some(h) = target.filter(|h| self.world.ready(h.block[0], h.block[2])) else {
            self.mining = None;
            return;
        };
        let p = (h.block[0], h.block[1], h.block[2]);
        let s = self.world.get(p.0, p.1, p.2);
        if self.player.mode == Mode::Shape {
            if (fresh || self.busy <= 0.0) && reg().def(s).hardness >= 0.0 {
                self.busy = 0.18;
                if !fresh { self.events.push(Event::Swung); }
                self.break_block(p, s, false);
            }
            return;
        }
        let held = self.player.holding();
        let Some(mut time) = item::break_time(s, &held) else {
            self.mining = None;
            return;
        };
        if self.player.eyes_in.is_some() {
            time *= 2.5;
        }
        if !self.player.contact.floor && !self.player.flying && self.player.wading.is_none() {
            time *= 1.8;
        }
        let m = self.mining.filter(|m| m.at == h.block && m.state == s).unwrap_or(Mining { at: h.block, state: s, done: 0.0 });
        // Charge only time actually spent digging. A good tool saves food
        // even on a partial dig, and an instant harvest is free.
        let work = dt.min((1.0 - m.done) * time);
        self.player.exhaust(work * 0.02);
        let before = (m.done * time / 0.22) as i32;
        let done = m.done + dt / time.max(1e-3);
        let chip = (done * time / 0.22) as i32 != before;
        // One motor, even when the face cuts nine blocks or the tool breaks.
        if held.id == it::EMBER_DRILL && work > 0.0 && (m.done == 0.0 || chip || done >= 1.0) {
            self.events.push(Event::Drill { at: p });
        }
        if chip {
            self.events.push(Event::Dug { at: p, face: h.face, state: s });
        }
        if done >= 1.0 {
            self.mining = None;
            if self.break_block(p, s, true) && reg().def(s).hardness > 0.0 {
                self.use_up();
                self.player.exhaust(0.01);
                if held.id == it::EMBER_DRILL && !self.player.sneaking {
                    self.drill_face(p, s, h.face);
                }
            }
        } else {
            self.mining = Some(Mining { done, ..m });
        }
    }

    fn use_up(&mut self) {
        if self.player.mode == Mode::Wander {
            let slot = self.player.held;
            if self.player.pack.wear(slot) {
                self.events.push(Event::ToolBroke);
            }
        }
    }

    fn break_block(&mut self, p: Pos, s: State, yields: bool) -> bool {
        if self.remove_pair(p, s, yields) == 0 {
            return false;
        }
        self.events.push(Event::Broke { at: p, state: s });
        true
    }

    /// Disassemble exactly as for mining, including paired blocks and the
    /// contents of machines. A blast reports one impact for the whole area.
    /// Return the number of blocks actually removed.
    pub(crate) fn remove_pair(&mut self, p: Pos, s: State, yields: bool) -> u16 {
        if id_of(s) == id::AIR || section_of(p.1).is_none() || !self.world.ready(p.0, p.2) || self.world.get(p.0, p.1, p.2) != s {
            return 0;
        }
        let m = meta_of(s);
        let partner = match id_of(s) {
            id::DOOR | id::DOOR_IRON => Some(((p.0, if m & 8 != 0 { p.1 - 1 } else { p.1 + 1 }, p.2), with_meta(id_of(s), m ^ 8))),
            id::WAYSTONE => Some(((p.0, p.1 + 1, p.2), id::WAYSTONE_TOP)),
            id::WAYSTONE_TOP => Some(((p.0, p.1 - 1, p.2), id::WAYSTONE)),
            id::PUSHER if m & 8 != 0 => {
                let d = FACE_DIR[(m & 7) as usize % 6];
                Some(((p.0 + d[0], p.1 + d[1], p.2 + d[2]), with_meta(id::PUSHER_HEAD, m & 7)))
            }
            id::PUSHER_HEAD => {
                let d = FACE_DIR[(m & 7) as usize % 6];
                Some(((p.0 - d[0], p.1 - d[1], p.2 - d[2]), with_meta(id::PUSHER, m & 7 | 8)))
            }
            _ => None,
        };
        let held = self.player.holding();
        let mut removed = 1;
        if let Some((q, expected)) = partner {
            // Unlit columns can be read but reject writes. Missing columns
            // hide the partner entirely. Check both before edits or drops.
            if !self.world.ready(q.0, q.2) {
                return 0;
            }
            if self.world.get(q.0, q.1, q.2) == expected {
                self.take_block(q, expected, &held, yields);
                removed += 1;
            }
        }
        self.take_block(p, s, &held, yields);
        removed
    }

    /// Stop mining.
    pub fn rest(&mut self) {
        self.mining = None;
    }

    /// Secondary button. Returns a machine position when one was opened.
    pub fn interact(&mut self) -> Option<Pos> {
        self.use_button(true)
    }

    /// Instrument keys are edge-triggered. Holding a mouse button while
    /// listening must not enter a second note or keep resetting the puzzle.
    pub fn use_button(&mut self, fresh: bool) -> Option<Pos> {
        if self.player.dead || self.busy > 0.0 {
            return None;
        }
        let held = self.player.holding();
        let hit = self.target();
        if let Some(h) = hit {
            let p = (h.block[0], h.block[1], h.block[2]);
            if !self.player.sneaking && !fresh && matches!(id_of(self.world.get(p.0, p.1, p.2)),
                id::GRAMOPHONE | id::VIGIL_BELL | id::RELIQUARY | id::NOTE_AMBER..=id::STAR_LIT)
            {
                return None;
            }
            if !self.player.sneaking
                && let Some(r) = self.touch(p) {
                self.busy = 0.22;
                return r;
            }
        }
        if held.is_empty() {
            return None;
        }
        match held.def().does {
            Use::Place(b) => {
                if let Some(h) = hit {
                    self.place(b, h);
                }
            }
            Use::Food { .. } => {
                let previous = self.last_food_use.replace(self.tick);
                if let Some(serving) = self.player.eat() {
                    // The hand and audio respond on press. The same busy
                    // gate as placement paces repeat servings while held.
                    let drink = matches!(serving.id, it::TONIC | it::STEW);
                    self.busy = if drink { 1.0 } else if serving.id == it::BRAMBLEBERRIES { 0.55 } else { 0.75 };
                    self.events.push(if drink { Event::Drank(serving) } else { Event::Ate(serving) });
                } else if self.player.mode == Mode::Wander && previous.is_none_or(|t| self.tick.saturating_sub(t) > 30) {
                    self.events.push(Event::Say(if held.id == it::TONIC { "Already at full health." } else { "You're full." }));
                }
            }
            Use::Seed(crop) => {
                let soil = hit.filter(|h| h.face == 2 && matches!(id_of(self.world.get(h.block[0], h.block[1], h.block[2])), id::TILLED | id::TILLED_WET));
                if let Some(h) = soil {
                    let p = (h.block[0], h.block[1] + 1, h.block[2]);
                    if self.world.get(p.0, p.1, p.2) == id::AIR {
                        self.world.set(p.0, p.1, p.2, crop);
                        self.events.push(Event::Placed { at: p, state: crop });
                        self.spend(1);
                        self.busy = 0.2;
                    }
                }
            }
            Use::Wear { slot, .. } => {
                let g = slot as usize;
                std::mem::swap(&mut self.player.gear[g], &mut self.player.pack.slots[self.player.held]);
                self.busy = 0.3;
            }
            Use::Tool { tool: block::Tool::Spade | block::Tool::Sickle, .. } => {
                if let Some(h) = hit.filter(|h| h.face != 3) {
                    let s = self.world.get(h.block[0], h.block[1], h.block[2]);
                    let over = self.world.get(h.block[0], h.block[1] + 1, h.block[2]);
                    let ground = id_of(s);
                    let soil = ground == id::LOAM || (is_sward(ground) && ground != id::SNOW_SWARD);
                    if soil && (over == id::AIR || reg().def(over).replaceable) {
                        if over != id::AIR {
                            self.shatter((h.block[0], h.block[1] + 1, h.block[2]), over, &Stack::EMPTY, true);
                        }
                        self.world.set(h.block[0], h.block[1], h.block[2], id::TILLED);
                        self.events.push(Event::Placed { at: (h.block[0], h.block[1], h.block[2]), state: id::TILLED });
                        self.use_up();
                        self.player.exhaust(0.02);
                        self.busy = 0.3;
                    }
                }
            }
            Use::Pail(id::AIR) => {
                let h = physics::raycast(&self.world, self.player.eye(), self.player.look(), REACH, true);
                if let Some(h) = h {
                    let p = (h.block[0], h.block[1], h.block[2]);
                    let s = self.world.get(p.0, p.1, p.2);
                    let full = match s {
                        id::WATER => it::PAIL_WATER,
                        id::EMBERFLOW => it::PAIL_EMBER,
                        _ => return None,
                    };
                    self.world.set(p.0, p.1, p.2, id::AIR);
                    self.spend(1);
                    self.give(Stack::new(full, 1));
                    self.events.push(Event::Splash { at: h.point });
                    self.busy = 0.25;
                }
            }
            Use::Pail(f) => {
                if let Some(h) = hit {
                    let d = FACE_DIR[h.face];
                    let here = self.world.get(h.block[0], h.block[1], h.block[2]);
                    let p = if reg().def(here).replaceable { (h.block[0], h.block[1], h.block[2]) } else { (h.block[0] + d[0], h.block[1] + d[1], h.block[2] + d[2]) };
                    if reg().def(self.world.get(p.0, p.1, p.2)).replaceable {
                        self.world.set(p.0, p.1, p.2, f);
                        if self.player.mode == Mode::Wander {
                            self.spend(1);
                            self.give(Stack::new(it::PAIL, 1));
                        }
                        self.events.push(Event::Splash { at: h.point });
                        self.busy = 0.25;
                    }
                }
            }
            Use::Material if held.id == it::OLD_CORE => {
                // A core set on carved stone wakes what sleeps beneath.
                if let Some(h) = hit.filter(|h| id_of(self.world.get(h.block[0], h.block[1], h.block[2])) == id::FELL_CARVED) {
                    let near = DVec3::new(h.block[0] as f64 + 0.5, h.block[1] as f64 + 1.0, h.block[2] as f64 + 0.5);
                    if self.wake_colossus(near) {
                        self.spend(1);
                    }
                    self.busy = 1.0;
                }
            }
            _ => {}
        }
        None
    }

    pub fn wake_colossus(&mut self, near: DVec3) -> bool {
        for k in 0..12 {
            let a = k as f64 * 0.52;
            let p = near + DVec3::new(a.cos() * 7.0, 0.0, a.sin() * 7.0);
            let Some(y) = self.footing(p.x.floor() as i32, p.y as i32 + 6, p.z.floor() as i32) else { continue };
            let q = DVec3::new(p.x, y as f64, p.z);
            if !Kind::Colossus.traits().body.stuck(&self.world, q) {
                self.creatures.push(Creature::new(Kind::Colossus, q, birth_seed(q, self.tick)));
                self.events.push(Event::Slam { at: q });
                self.events.push(Event::Say("The ground remembers how to walk."));
                return true;
            }
        }
        self.events.push(Event::Say("There is no room for it to rise here."));
        false
    }

    fn spend(&mut self, n: u16) {
        if self.player.mode == Mode::Shape {
            return;
        }
        let s = &mut self.player.pack.slots[self.player.held];
        s.n = s.n.saturating_sub(n);
        if s.n == 0 {
            *s = Stack::EMPTY;
        }
    }

    /// Give the player an item, dropping what does not fit.
    pub fn give(&mut self, s: Stack) {
        let left = self.player.pack.add(s);
        if left > 0 {
            self.toss(Stack { n: left, ..s });
        }
    }

    /// Throw a stack forward.
    pub fn toss(&mut self, s: Stack) {
        if s.is_empty() {
            return;
        }
        let vel = self.player.look() * 6.0 + DVec3::Y * 1.6;
        let at = self.player.eye() - DVec3::Y * 0.3;
        let mut c = Creature::drop(s, at, vel, birth_seed(at, self.tick));
        // Long enough that it is not picked straight back up.
        c.age = -1.2;
        self.creatures.push(c);
    }

    /// Release a drawn bow. `pull` is 0..1.
    pub fn loose(&mut self, pull: f32) {
        if self.player.dead || self.siege_loading() || pull < 0.15 || !matches!(self.player.holding().def().does, Use::Bow) {
            return;
        }
        if !self.take_arrow() {
            self.events.push(Event::Say("No arrows left."));
            return;
        }
        let at = self.player.eye() + self.player.look() * 0.4 - DVec3::Y * 0.08;
        let vel = self.player.look() * (10.0 + 30.0 * pull as f64) + self.player.vel * 0.4;
        self.shoot(at, vel);
        if self.player.holding().id == it::PRISM_BOW {
            // Use the bow's right vector even when firing vertically.
            let (sin, cos) = (self.player.yaw as f64).sin_cos();
            let right = DVec3::new(cos, 0.0, sin);
            for side in [-1.0, 1.0] {
                self.shoot(at, vel * 0.985 + right * (vel.length() * 0.165 * side));
            }
        }
        self.use_up();
        self.player.exhaust(0.04 * pull);
        self.events.push(Event::Shot { at });
    }

    /// Right-click on a block that does something. Outer `None` means it does not.
    fn touch(&mut self, p: Pos) -> Option<Option<Pos>> {
        let s = self.world.get(p.0, p.1, p.2);
        let m = meta_of(s);
        match id_of(s) {
            b @ (id::VIGIL_BELL | id::RELIQUARY | id::NOTE_AMBER..=id::STAR_LIT) => {
                self.court_action(p, b);
                Some(None)
            }
            id::DOOR => {
                let base = if m & 8 != 0 { (p.0, p.1 - 1, p.2) } else { p };
                let halves = [base, (base.0, base.1 + 1, base.2)];
                if halves.iter().any(|&q| {
                    let t = self.world.get(q.0, q.1, q.2);
                    id_of(t) == id::DOOR && self.fleet.blocks(q, with_meta(id::DOOR, meta_of(t) ^ 4))
                }) { return Some(None); }
                for q in halves {
                    let t = self.world.get(q.0, q.1, q.2);
                    if id_of(t) == id::DOOR {
                        self.world.set(q.0, q.1, q.2, with_meta(id::DOOR, meta_of(t) ^ 4));
                    }
                }
                self.events.push(Event::Opened { at: p });
                Some(None)
            }
            id::HATCH => {
                let state = with_meta(id::HATCH, m ^ 4);
                if self.fleet.blocks(p, state) { return Some(None); }
                self.world.set(p.0, p.1, p.2, state);
                self.events.push(Event::Opened { at: p });
                Some(None)
            }
            id::SWITCH => {
                self.world.set(p.0, p.1, p.2, with_meta(id::SWITCH, m ^ 1));
                self.events.push(Event::Click { at: p });
                Some(None)
            }
            id::BUTTON => {
                if m & 1 == 0 {
                    self.world.set(p.0, p.1, p.2, with_meta(id::BUTTON, 1));
                    self.schedule(p, 16);
                    self.events.push(Event::Click { at: p });
                }
                Some(None)
            }
            id::ECHO => {
                // Four delays, shown by the block's own metadata.
                self.world.set(p.0, p.1, p.2, with_meta(id::ECHO, m & 7 | (((m >> 3) + 1) & 3) << 3));
                self.events.push(Event::Click { at: p });
                Some(None)
            }
            id::CHIME => {
                let note = ((m >> 1) + 1) % 25;
                self.world.set(p.0, p.1, p.2, with_meta(id::CHIME, note << 1 | m & 1));
                let wood = id_of(self.world.get(p.0, p.1 - 1, p.2));
                self.events.push(Event::Chime { at: p, note: note as u8, wood });
                Some(None)
            }
            id::COFFER => {
                if !self.machines.contains_key(&p) {
                    let mut inv = Inventory::with_size(30);
                    // Coffers the world came with hold what their makers left.
                    for s in crate::worldgen::ruins::loot(&self.world.generator, p.0, p.1, p.2).unwrap_or_default() {
                        inv.add(s);
                    }
                    self.machines.insert(p, Machine::Coffer(inv));
                }
                self.events.push(Event::Opened { at: p });
                Some(Some(p))
            }
            id::KILN | id::KILN_LIT => {
                self.machines.entry(p).or_insert_with(|| Machine::Kiln { slots: Inventory::with_size(3), burn: 0.0, burn_max: 1.0, done: 0.0 });
                Some(Some(p))
            }
            id::GRAMOPHONE | id::WORKBENCH | id::ANVIL | id::LOOM => Some(Some(p)),
            id::WAYSTONE | id::WAYSTONE_TOP => {
                let base = if id_of(s) == id::WAYSTONE_TOP { (p.0, p.1 - 1, p.2) } else { p };
                self.machines.entry(base).or_insert_with(|| Machine::Waystone(waystone_name(base)));
                Some(Some(base))
            }
            id::BEDROLL => {
                self.player.spawn = DVec3::new(p.0 as f64 + 0.5, p.1 as f64 + 0.4, p.2 as f64 + 0.5);
                if self.night() {
                    let danger = self.creatures.iter().any(|c| c.kind.traits().hostile && c.pos.distance(self.player.pos) < 14.0);
                    if danger {
                        self.events.push(Event::Say("Too restless to sleep with something nearby."));
                    } else {
                        self.days = self.days.floor() + if self.days.fract() > 0.5 { 1.27 } else { 0.27 };
                        self.weather.goal = 0.0;
                        self.weather.storm *= 0.2;
                        self.events.push(Event::Say("You wake with the light."));
                    }
                } else {
                    self.events.push(Event::Say("This is home now. You will wake here."));
                }
                Some(None)
            }
            id::BRAMBLEBERRY => {
                self.give(Stack::new(it::BRAMBLEBERRIES, 2));
                self.world.set(p.0, p.1, p.2, id::DRY_SHRUB);
                self.events.push(Event::Broke { at: p, state: s });
                Some(None)
            }
            _ => None,
        }
    }

    /// Set a block against the face that was hit.
    fn place(&mut self, b: u16, h: Hit) {
        let r = reg();
        let d = r.def(b);
        let on = self.world.get(h.block[0], h.block[1], h.block[2]);
        let f = FACE_DIR[h.face];
        let inside = r.def(on).replaceable && on != id::AIR;
        let mut p = if inside { (h.block[0], h.block[1], h.block[2]) } else { (h.block[0] + f[0], h.block[1] + f[1], h.block[2] + f[2]) };

        // Two slabs make a whole.
        if d.shape == Shape::Slab {
            let top = |q: Pos, w: &World| (id_of(w.get(q.0, q.1, q.2)) == b).then(|| meta_of(w.get(q.0, q.1, q.2)) & 1);
            let same = (h.block[0], h.block[1], h.block[2]);
            let fills = top(same, &self.world).is_some_and(|m| (m == 0 && h.face == 2) || (m == 1 && h.face == 3));
            let q = if fills { Some(same) } else { top(p, &self.world).map(|_| p) };
            if let Some(q) = q {
                if self.fleet.blocks(q, d.base) { return; }
                self.finish_place(q, d.base);
                return;
            }
        }
        if !r.def(self.world.get(p.0, p.1, p.2)).replaceable || p.1 >= Y_MAX - 1 || p.1 <= Y_MIN {
            return;
        }
        // Facing toward the player: +Z, +X, -Z, -X.
        let l = self.player.look();
        let facing = if l.x.abs() > l.z.abs() { if l.x > 0.0 { 3 } else { 1 } } else if l.z > 0.0 { 2 } else { 0 };
        let upper = h.face == 3 || (h.face != 2 && h.point.y - h.point.y.floor() > 0.5);
        let under = self.world.get(p.0, p.1 - 1, p.2);
        let mut meta = 0u16;
        match d.shape {
            Shape::Slab => meta = upper as u16,
            Shape::Stair => meta = facing | (upper as u16) << 2,
            Shape::Model(Model::Wick) => {
                if h.face != 2 && !inside {
                    if h.face == 3 {
                        return;
                    }
                    meta = 1 + block::FACING_FACE.iter().position(|&k| k == h.face).unwrap() as u16;
                } else if !r.solid(under) {
                    return;
                }
            }
            Shape::Model(Model::Lantern) => meta = (h.face == 3) as u16,
            Shape::Model(Model::Ladder) => {
                let Some(k) = block::FACING_FACE.iter().position(|&k| k == h.face) else { return };
                if !r.opaque(on) {
                    return;
                }
                meta = k as u16;
            }
            Shape::Model(Model::Door) => {
                let above = self.world.get(p.0, p.1 + 1, p.2);
                if !r.solid(under) || !r.def(above).replaceable {
                    return;
                }
                meta = facing;
            }
            _ if b == id::WAYSTONE => {
                if !r.def(self.world.get(p.0, p.1 + 1, p.2)).replaceable {
                    return;
                }
            }
            _ if b == id::PUSHER => {
                let v = [l.x, l.y, l.z];
                let a = (0..3).max_by(|&a, &b| v[a].abs().total_cmp(&v[b].abs())).unwrap();
                // Pushes away from whoever set it.
                meta = (a * 2 + (v[a] < 0.0) as usize) as u16;
            }
            _ if d.axis => meta = [1, 1, 0, 0, 2, 2][h.face],
            _ if matches!(d.shape, Shape::Model(Model::Logic)) => meta = (facing + 2) % 4,
            _ if d.faces_player => meta = facing,
            _ => {}
        }
        if d.needs_floor && !r.solid(under) && !(b == id::HANGING_VINE || (matches!(b, id::REED | id::SEA_RIBBON) && id_of(under) == b)) {
            return;
        }
        if b == id::MIREPAD {
            if let Some(w) = physics::raycast(&self.world, self.player.eye(), self.player.look(), REACH, true) {
                p = (w.block[0], w.block[1] + 1, w.block[2]);
            }
            if crate::mesh::fluid_in(self.world.get(p.0, p.1 - 1, p.2)) != Some(id::WATER) || self.world.get(p.0, p.1, p.2) != id::AIR {
                return;
            }
        }
        let state = with_meta(b, meta);
        if self.fleet.blocks(p, state) || obstructed(&self.player, &self.creatures, p, state) {
            return;
        }
        let crown = match b {
            id::DOOR | id::DOOR_IRON => with_meta(b, meta | 8),
            id::WAYSTONE => id::WAYSTONE_TOP,
            _ => id::AIR,
        };
        let above = (p.0, p.1 + 1, p.2);
        if crown != id::AIR && (self.fleet.blocks(above, crown) || obstructed(&self.player, &self.creatures, above, crown)) {
            return;
        }
        self.finish_place(p, state);
        match id_of(state) {
            id::DOOR | id::DOOR_IRON => {
                self.world.set(p.0, p.1 + 1, p.2, with_meta(b, meta | 8));
            }
            id::COFFER => {
                self.machines.insert(p, Machine::Coffer(Inventory::with_size(30)));
            }
            id::WAYSTONE => {
                self.world.set(p.0, p.1 + 1, p.2, id::WAYSTONE_TOP);
                self.machines.insert(p, Machine::Waystone(waystone_name(p)));
            }
            _ => {}
        }
    }

    fn finish_place(&mut self, p: Pos, state: State) {
        self.world.set(p.0, p.1, p.2, state);
        self.events.push(Event::Placed { at: p, state });
        self.spend(1);
        self.busy = 0.2;
    }

    /// Crafting stations within arm's reach.
    pub fn stations(&self) -> Vec<Station> {
        let c = self.player.pos.floor().as_ivec3();
        let mut found = vec![Station::Hand];
        let mut visit = |state: State| {
            let station = match id_of(state) {
                id::WORKBENCH => Station::Bench,
                id::LOOM => Station::Loom,
                id::ANVIL => Station::Anvil,
                _ => return false,
            };
            if !found.contains(&station) { found.push(station); }
            found.len() == 4
        };
        // Scan the same y/z/x order as before, but resolve each short row
        // only at column boundaries. Uniform runs can contain at most one
        // station type, and absent columns/out-of-world cells contain none.
        for y in c.y - 2..=c.y + 3 {
            let Some(section) = section_of(y) else { continue };
            for z in c.z - 5..=c.z + 5 {
                let mut x = c.x - 5;
                while x <= c.x + 5 {
                    let end = (x | 31).min(c.x + 5);
                    if let Some(col) = self.world.column(x, z) {
                        let base = vi((x & 31) as usize, (y & 31) as usize, (z & 31) as usize);
                        let range = base..base + (end - x + 1) as usize;
                        let all = match col.col.blocks[section].as_ref() {
                            Blocks::Uniform(state) => visit(*state),
                            Blocks::Byte(blocks) => blocks[range].iter().any(|&s| visit(s as State)),
                            Blocks::Wide(blocks) => blocks[range].iter().any(|&s| visit(s)),
                        };
                        if all { return found; }
                    }
                    x = end + 1;
                }
            }
        }
        found
    }

    pub fn craft(&mut self, r: &Recipe) -> bool {
        (self.player.mode == Mode::Shape && { self.give(r.out); true }) || (self.stations().contains(&r.at) && r.craft(&mut self.player.pack))
    }

    /// Every waystone the player has raised or touched.
    pub fn waystones(&self) -> Vec<(Pos, String)> {
        let mut v: Vec<_> = self.machines.iter().filter_map(|(p, m)| if let Machine::Waystone(n) = m { Some((*p, n.clone())) } else { None }).collect();
        v.sort_by_key(|(p, _)| *p);
        v
    }

    pub fn travel_to(&mut self, p: Pos) {
        self.player.relocate(DVec3::new(p.0 as f64 + 1.5, p.1 as f64 + 0.05, p.2 as f64 + 0.5));
        self.events.push(Event::Teleported);
    }

    /// Damage from a landing, called with the distance fallen.
    pub fn landed(&mut self, drop: f64) {
        self.events.push(Event::Landed { drop });
        let below = self.player.pos.floor().as_ivec3();
        let soft = matches!(id_of(self.world.get(below.x, below.y - 1, below.z)), id::THATCH | id::SNOW | id::LUMEN_CAP) || reg().flags(self.world.get(below.x, below.y - 1, below.z)) & block::F_LEAVES != 0;
        let gift = if self.player.journal.cleared(crate::worldgen::ruins::Ruin::LanternAscent) { 4.0 } else { 0.0 };
        let boots = if self.player.gale_boots() { 8.0 } else { 0.0 };
        let hurt = (drop - gift - boots - if soft { 9.0 } else { 3.6 }) as f32;
        if hurt > 0.0 && self.player.harm(hurt, false) {
            if self.player.dead { self.abandon_court(); }
            self.events.push(if self.player.dead { Event::Died } else { Event::Hurt });
        }
    }

    /// Scatter the pack and equipment. Recovery markers follow actual drops:
    /// items may slide, fall, burn or be picked up one pile at a time.
    pub fn fall_apart(&mut self) {
        self.abandon_court();
        for slot in 0..self.player.pack.slots.len() {
            let item = std::mem::take(&mut self.player.pack.slots[slot]);
            self.lose(item);
        }
        for slot in 0..self.player.gear.len() {
            let item = std::mem::take(&mut self.player.gear[slot]);
            self.lose(item);
        }
    }

    pub fn lose(&mut self, stack: Stack) {
        self.drop_stack(stack, self.player.pos + DVec3::Y * 0.6, true);
    }

    pub fn lost_pack(&self) -> Option<&Creature> {
        self.creatures.iter()
            .filter(|c| c.lost && !c.dead && c.kind == Kind::Drop && !c.item.is_empty())
            .min_by(|a, b| {
                let d = |c: &Creature| c.pos.distance_squared(self.player.pos);
                d(a).total_cmp(&d(b))
            })
    }
}

/// Every waystone has a name grown from where it stands.
pub fn waystone_name(p: Pos) -> String {
    const A: [&str; 16] = ["Ash", "Bracken", "Cairn", "Dusk", "Ember", "Fallow", "Gale", "Hollow", "Iron", "Lark", "Moss", "Rime", "Salt", "Thorn", "Umber", "Wick"];
    const B: [&str; 12] = ["mere", "reach", "hold", "watch", "fell", "stead", "gate", "rest", "barrow", "crest", "ford", "light"];
    let h = mix(p.0, p.1, p.2, 0x3A7E);
    format!("{}{}", A[(h & 15) as usize], B[(h >> 8) as usize % 12])
}

/// Placement and powered machinery use the same sub-block collision test.
fn obstructed(player: &Player, creatures: &[Creature], p: Pos, state: State) -> bool {
    if !reg().solid(state) {
        return false;
    }
    let base = DVec3::new(p.0 as f64, p.1 as f64, p.2 as f64);
    let shapes = block::cuboids(state, 0);
    let hits = |(lo, hi): (DVec3, DVec3)| {
        if hi.x <= base.x || lo.x >= base.x + 1.0 || hi.z <= base.z || lo.z >= base.z + 1.0 {
            return false;
        }
        shapes.as_slice().iter().any(|c| {
            let a = base + DVec3::from_array(c.min.map(|v| v as f64 / 8.0));
            let b = base + DVec3::from_array(c.max.map(|v| v as f64 / 8.0));
            (0..3).all(|k| lo[k] < b[k] - 1e-6 && hi[k] > a[k] + 1e-6)
        })
    };
    (!player.dead && hits(player.body().bounds(player.pos)))
        || creatures.iter().any(|c| !c.dead && c.kind.is_living() && hits(c.kind.traits().body.bounds(c.pos)))
}

#[cfg(test)]
mod food;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

    fn sim() -> Sim {
        let mut s = Sim::new(stage(2), Player::new(DVec3::new(10.5, 0.0, 10.5), Mode::Wander));
        s.rules = Rules { spawns: false, weather: false, ..Default::default() };
        s.player.contact.floor = true;
        s
    }
    fn aim(s: &mut Sim, at: DVec3) {
        let d = at - s.player.eye();
        s.player.yaw = d.x.atan2(-d.z) as f32;
        s.player.pitch = (d.y / d.length()).asin() as f32;
    }

    fn unbatched_stations(s: &Sim) -> Vec<Station> {
        let c = s.player.pos.floor().as_ivec3();
        let mut found = vec![Station::Hand];
        for y in -2..=3 {
            for z in -5..=5 {
                for x in -5..=5 {
                    let i = id_of(s.world.get(c.x+x, c.y+y, c.z+z));
                    for station in [Station::Bench, Station::Loom, Station::Anvil] {
                        if station.block() == Some(i) && !found.contains(&station) { found.push(station); }
                    }
                }
            }
        }
        found
    }

    #[test]
    fn nearby_station_spans_keep_exact_scan_order() {
        let mut s = sim();
        let kinds = [id::ANVIL, id::WORKBENCH, id::LOOM];
        for i in -28i32..36 {
            let x = i * 2;
            let y = i.rem_euclid(5) - 2;
            let z = i * 7 % 33;
            s.world.set(x, y, z, with_meta(kinds[i.rem_euclid(3) as usize], i.rem_euclid(4) as u16));
        }
        // Force a uniform section, mixed byte and wide sections, unlit and
        // absent columns, and the world edge. Preserve world.get semantics
        // (even unlit columns can contain a station).
        s.world.columns.get_mut(&ColPos::new(1,-1)).unwrap().col = {
            let mut col = (*s.world.columns[&ColPos::new(1,-1)].col).clone();
            col.blocks[section_of(0).unwrap()] = std::sync::Arc::new(Blocks::Uniform(id::LOOM));
            std::sync::Arc::new(col)
        };
        s.world.columns.get_mut(&ColPos::new(-1,0)).unwrap().light = None;
        s.world.columns.remove(&ColPos::new(0,0));
        for z in [-70.0,-32.1,-31.0,-0.01,0.2,15.2,31.9,32.1,70.0] {
            for x in [-70.2,-32.1,-0.001,0.2,17.4,31.2,32.1,40.5,72.0] {
                for y in [Y_MIN as f64, -32.0,-2.0,0.4,3.8,31.3,Y_MAX as f64] {
                    s.player.pos = DVec3::new(x,y,z);
                    assert_eq!(s.stations(), unbatched_stations(&s), "station discovery at {}", s.player.pos);
                }
            }
        }
    }

    #[test]
    #[ignore = "isolated paired station query measurement"]
    fn measure_station_spans() {
        let mut s = sim();
        s.player.pos = DVec3::new(31.5, 0.0, 31.5);
        for (x,y,z,block) in [(31,1,29,id::ANVIL),(32,0,31,id::WORKBENCH),(27,2,35,id::LOOM)] {
            s.world.set(x,y,z,block);
        }
        for pass in 0..4 {
            for retained in if pass % 2 == 0 { [false,true] } else { [true,false] } {
                let mut time = Vec::new();
                for i in 0..1002 {
                    s.player.pos.x = 29.5 + (i % 7) as f64;
                    let start = std::time::Instant::now();
                    std::hint::black_box(if retained { s.stations() } else { unbatched_stations(&s) });
                    if i >= 2 { time.push(start.elapsed().as_nanos()); }
                }
                time.sort_unstable();
                println!("stations pass={pass} spans={retained} p50_us={:.3} p99_us={:.3}", time[500] as f64/1000., time[990] as f64/1000.);
            }
        }
    }

    #[test]
    fn bramblehart_aim_and_strike_follow_the_neck_and_muzzle() {
        let mut s = sim();
        let feet = DVec3::new(13.5, 0.0, 11.5);
        let mut hart = Creature::new(Kind::Bramblehart, feet, 0);
        hart.contact.floor = true;
        s.creatures.push(hart);
        // Broadside shots, perpendicular to a hart facing -Z. Measure
        // forward from its feet, including points beyond its movement box.
        let sight = |s: &mut Sim, forward: f64, height: f64| {
            s.player.pos.z = feet.z - forward;
            aim(s, feet + DVec3::new(0.0, height, -forward));
            s.target_creature()
        };
        assert_eq!(sight(&mut s, 0.66, 1.42), Some(0)); // neck
        assert_eq!(sight(&mut s, 1.10, 1.65), Some(0)); // nose
        assert_eq!(sight(&mut s, 0.70, 2.20), None); // antler fork
        assert_eq!(sight(&mut s, -0.95, 1.70), None);
        s.creatures[0].yaw = std::f32::consts::PI;
        assert_eq!(sight(&mut s, 1.10, 1.65), None);
        assert_eq!(sight(&mut s, -1.10, 1.65), Some(0));

        s.creatures[0].yaw = 0.0;
        s.creatures[0].age = 3.875; // halfway down, muzzle at maximum reach
        assert_eq!(sight(&mut s, 1.48, 0.90), Some(0));
        assert_eq!(sight(&mut s, 1.10, 1.65), None);
        s.creatures[0].age = 5.0;
        s.creatures[0].vel = DVec3::NEG_Z * Kind::Bramblehart.traits().speed;
        assert_eq!(sight(&mut s, 1.28, 1.50), Some(0)); // running suppresses grazing
        assert_eq!(sight(&mut s, 1.19, 0.10), None);
        s.creatures[0].vel = DVec3::ZERO;
        assert_eq!(sight(&mut s, 0.2, 1.70), None); // above the back
        assert_eq!(sight(&mut s, 1.10, 1.65), None);
        assert_eq!(sight(&mut s, 1.19, 0.10), Some(0));
        s.world.set(12, 0, 10, id::GLASS);
        assert_eq!(s.target_creature(), None);
        s.world.set(12, 0, 10, id::AIR);
        s.strike(0.016, true);
        assert!(s.creatures[0].health < Kind::Bramblehart.traits().health);
    }

    #[test]
    fn lethal_strike_keeps_one_reward_through_instant_save_and_crossing() {
        let mut s = sim();
        let pos = s.player.pos + DVec3::X * 3.0;
        let boss = Creature { health: 1.0, ..Creature::new(Kind::Colossus, pos, 17) };
        let expected = boss.clone().spoils();
        assert!(expected.contains(&Stack::new(it::OLD_CORE, 1)));
        s.creatures.push(boss);
        aim(&mut s, pos + DVec3::Y * 2.0);
        s.strike(0.016, true);
        assert_eq!(s.target_creature(), None);
        assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Slain { kind: Kind::Colossus, .. })).count(), 1);
        s.events.clear();

        // The atlas can pause play here, before the next simulation tick.
        let saved = serde_json::to_vec(&Realm::snapshot(&s, false)).unwrap();
        let loaded = serde_json::from_slice::<Realm>(&saved).unwrap().resume(1, s.player.clone());
        let mut aether = s.crossing(1, Dimension::Aether).unwrap();
        assert!(aether.creatures.is_empty());
        assert_eq!(aether.away[0].stacks().copied().collect::<Vec<_>>(), expected);
        aether.landing = false;
        let returned = aether.crossing(1, Dimension::Surface).unwrap();
        for mut run in [s, loaded, returned] {
            run.world = stage(0);
            run.step();
            run.step();
            assert!(!run.events.iter().any(|e| matches!(e, Event::Slain { .. })));
            assert!(run.creatures.iter().all(|c| c.kind == Kind::Drop && !c.lost));
            assert_eq!(run.creatures.iter().map(|c| c.item).collect::<Vec<_>>(), expected);
            for c in &mut run.creatures {
                c.age = 1.0;
                c.pos = run.player.pos + DVec3::Y * 0.8;
            }
            run.step();
            assert_eq!(run.player.pack.count(it::OLD_CORE), 1);
            assert!(Realm::snapshot(&run, false).stacks().next().is_none());
        }
    }

    #[test]
    fn simultaneous_arrows_keep_target_indices_and_reward_each_kill_once() {
        let mut s = sim();
        for z in [8.5, 12.5] {
            let pos = DVec3::new(13.5, 0.0, z);
            s.creatures.push(Creature { health: 1.0, ..Creature::new(Kind::Glimmerfin, pos, 17) });
        }
        // Removing the first victim early would move the second out of both shots.
        for z in [8.5, 12.5, 12.5] {
            s.creatures.push(Creature {
                vel: DVec3::X * 40.0,
                friendly: true,
                ..Creature::new(Kind::Arrow, DVec3::new(12.0, 0.2, z), 11)
            });
        }
        s.step();
        assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Slain { .. })).count(), 2);
        assert_eq!(s.creatures.iter().map(|c| c.item).collect::<Vec<_>>(), [Stack::new(it::RAW_FIN, 1); 2]);
    }

    #[test]
    fn summoning_only_spends_a_core_if_the_colossus_can_rise() {
        let mut s = sim();
        s.player.pack.slots[0] = Stack::new(it::OLD_CORE, 1);
        // An isolated carved stone high above the floor has no nearby footing.
        for (y, remaining) in [(30, 1), (0, 0)] {
            s.player.pos.y = y as f64;
            s.world.set(12, y, 10, id::FELL_CARVED);
            aim(&mut s, DVec3::new(12.5, y as f64 + 0.5, 10.5));
            s.busy = 0.0;
            s.interact();
            assert!(s.busy > 0.0);
            assert_eq!(s.creatures.iter().any(|c| c.kind == Kind::Colossus), remaining == 0);
            assert_eq!(s.player.pack.count(it::OLD_CORE), remaining);
        }
    }

    #[test]
    fn recovery_follows_only_unclaimed_belongings_across_saves() {
        let mut s = sim();
        let pos = s.player.pos;
        s.spill(Stack::new(id::MARBLE, 2), pos);
        assert!(s.lost_pack().is_none());
        s.player.pack.slots[0] = Stack::new(it::FLINT_PICK, 1);
        s.player.gear[1] = Stack::new(id::SKYFLAX, 1);
        s.fall_apart();
        s.lose(Stack::new(id::RUBBLE, 30));
        assert_eq!(s.creatures.iter().filter(|c| c.lost).count(), 3);
        s.creatures[1].pos.x += 7.0;
        s.creatures[2].dead = true;
        let saved = serde_json::to_string(&Realm::snapshot(&s, false)).unwrap();
        let mut s = serde_json::from_str::<Realm>(&saved).unwrap().resume(2026, s.player);
        s.world = stage(2);
        let nearest = s.lost_pack().unwrap();
        assert_eq!(nearest.item, Stack::new(id::RUBBLE, 30));
        for c in &mut s.creatures { c.age = 1.0; }
        s.live();
        assert_eq!(s.player.pack.count(id::RUBBLE), 30);
        assert_eq!(s.lost_pack().unwrap().item.id, it::FLINT_PICK);
        for c in &mut s.creatures { c.age = crate::creature::DROP_LIFETIME; }
        s.live();
        assert!(s.lost_pack().is_none());
    }

    #[test]
    fn echo_delays_survive_neighbour_and_fluid_scheduling() {
        let mut s = sim();
        for delay in 0..4 {
            s.world.set(5, 0, 4 + delay * 3, with_meta(id::ECHO, 1 | (delay as u16) << 3));
            s.world.set(4, 0, 4 + delay * 3, id::CELL);
        }
        s.react();
        for t in 1..=16 {
            s.tick = t;
            s.run_later();
            s.react();
            for delay in 0..4 {
                let on = meta_of(s.world.get(5, 0, 4 + delay * 3)) & 4 != 0;
                assert_eq!(on, t >= 4 + delay as u64 * 4, "delay {delay}, tick {t}");
            }
        }
    }

    #[test]
    fn pushers_wait_for_people_and_creatures_to_clear_the_row() {
        let mut s = sim();
        s.world.set(8, 0, 10, id::PUSHER);
        s.world.set(9, 0, 10, id::MARBLE);
        s.world.set(7, 0, 10, id::CELL);
        s.react();
        s.tick = 2;
        s.run_later();
        assert_eq!(s.world.get(9, 0, 10), id::MARBLE);
        s.creatures.push(Creature::new(Kind::Mossback, s.player.pos, 11));
        s.player.pos.x += 3.0;
        s.tick = 6;
        s.run_later();
        assert_eq!(s.world.get(10, 0, 10), id::AIR);
        s.creatures[0].pos.z += 3.0;
        s.tick = 10;
        s.run_later();
        assert_eq!(s.world.get(10, 0, 10), id::MARBLE);
        assert_eq!(id_of(s.world.get(9, 0, 10)), id::PUSHER_HEAD);
    }

    #[test]
    fn primary_press_moves_the_arm_immediately_without_wearing_tools_on_air() {
        let mut s = sim();
        s.player.pack.slots[0] = Stack::new(it::FLINT_PICK, 1);
        aim(&mut s, DVec3::new(10.5, 8.0, 6.0));
        s.strike(0.008, true);
        s.strike(0.008, false);
        assert!(matches!(s.events.as_slice(), [Event::Swung]));
        assert_eq!(s.busy, 0.0);
        assert_eq!(s.player.pack.slots[0].wear, 0);
        s.events.clear();
        s.world.set(12, 0, 10, id::FELLSTONE);
        aim(&mut s, DVec3::new(12.1, 0.5, 10.5));
        s.strike(0.008, true);
        assert!(s.mining.is_some());
        assert!(matches!(s.events.as_slice(), [Event::Swung]));
        s.player.mode = Mode::Shape;
        s.events.clear();
        s.strike(0.008, true);
        assert!(s.events.iter().any(|e| matches!(e, Event::Swung)));
        assert_eq!(s.world.get(12, 0, 10), id::AIR);
    }

    #[test]
    fn a_living_target_shields_blocks_and_a_dead_one_cannot_be_hit_again() {
        let mut s = sim();
        let pos = DVec3::new(12.5, 0.0, 10.5);
        s.creatures.push(Creature::new(Kind::Mossback, pos, 17));
        for y in 0..3 { s.world.set(14, y, 10, id::FELLSTONE); }
        aim(&mut s, pos + DVec3::Y * 0.95);
        assert_eq!(s.target_creature(), Some(0));
        s.strike(0.016, true);
        for _ in 0..60 { s.strike(0.016, false); }
        assert!(s.mining.is_none());
        s.creatures[0].dead = true;
        s.creatures[0].hurt = 0.0;
        s.events.clear();
        s.wound(0, 1.0, DVec3::ZERO, pos);
        assert!(s.events.is_empty());
        assert_eq!(s.target_creature(), None);
        s.strike(0.016, true);
        assert!(s.mining.is_some());
    }

    #[test]
    fn unloaded_updates_sleep_and_survive_serialization() {
        let mut s = sim();
        let p = (43, 0, 3);
        s.world.set(p.0, p.1, p.2, with_meta(id::TREADLE, 1));
        s.schedule(p, 1);
        let pos = ColPos::of_block(p.0, p.2);
        let away = s.world.columns.remove(&pos).unwrap();
        s.step();
        assert_eq!(s.sleeping[&pos].ticks, [p]);
        assert!(s.sleeping[&pos].neighbours.contains(&p));
        assert!(s.later.is_empty() && s.queued.contains(&p));
        let saved = serde_json::to_vec(&Realm::snapshot(&s, false)).unwrap();
        let mut t = serde_json::from_slice::<Realm>(&saved).unwrap().resume(1, s.player);
        t.rules.spawns = false;
        t.step();
        assert_eq!(t.sleeping[&pos].ticks, [p]);
        t.world.columns.insert(pos, away);
        for _ in 0..15 { t.step(); }
        assert!(t.sleeping.is_empty());
        assert_eq!(t.world.get(p.0, p.1, p.2), id::TREADLE);
        assert!(t.events.iter().any(|e| matches!(e, Event::Click { at } if *at == p)));
    }

    #[test]
    fn kiln_does_not_glow_forever_after_streaming_away() {
        let mut s = sim();
        let p = (43, 0, 3);
        s.world.set(p.0, p.1, p.2, id::KILN_LIT);
        s.machines.insert(p, Machine::Kiln { slots: Inventory::with_size(3), burn: 0.05, burn_max: 1.0, done: 0.0 });
        let pos = ColPos::of_block(p.0, p.2);
        let away = s.world.columns.remove(&pos).unwrap();
        s.step();
        s.world.columns.insert(pos, away);
        for _ in 0..20 { s.step(); }
        assert_eq!(id_of(s.world.get(p.0, p.1, p.2)), id::KILN);
    }

    #[test]
    fn mining_takes_time_and_drops_what_it_should() {
        let mut s = sim();
        s.world.set(12, 0, 10, id::FELLSTONE);
        s.player.pack.slots[0] = Stack::new(it::FLINT_PICK, 1);
        aim(&mut s, DVec3::new(12.1, 0.5, 10.5));
        let mut t = 0.0;
        while s.world.get(12, 0, 10) == id::FELLSTONE {
            s.strike(0.05, t == 0.0);
            t += 0.05;
            assert!(t < 10.0);
        }
        assert!((0.7..1.1).contains(&t), "took {t}");
        assert_eq!(s.player.pack.slots[0].wear, 1);
        s.player.pos = DVec3::new(12.0, 0.0, 10.5);
        for _ in 0..40 {
            s.step();
        }
        assert_eq!(s.player.pack.count(id::RUBBLE), 1);
    }

    #[test]
    fn building_respects_bodies_and_spends_blocks() {
        let mut s = sim();
        s.player.pack.slots[0] = Stack::new(id::MARBLE, 5);
        aim(&mut s, DVec3::new(12.5, 0.0, 10.5));
        s.interact();
        assert_eq!(s.world.get(12, 0, 10), id::MARBLE);
        assert_eq!(s.player.pack.slots[0].n, 4);
        s.busy = 0.0;
        // Straight down is where the player is standing.
        s.player.pitch = -1.57;
        s.interact();
        assert_eq!(s.world.get(10, 0, 10), id::AIR);
        assert_eq!(s.player.pack.slots[0].n, 4);
    }

    #[test]
    fn a_kiln_smelts_and_then_goes_out() {
        let mut s = sim();
        s.world.set(12, 0, 10, id::KILN);
        aim(&mut s, DVec3::new(12.1, 0.5, 10.5));
        let p = s.interact().expect("opens");
        if let Some(Machine::Kiln { slots, .. }) = s.machines.get_mut(&p) {
            slots.slots[KILN_IN] = Stack::new(it::RAW_COPPER, 3);
            slots.slots[KILN_FUEL] = Stack::new(it::HAFT, 9);
        }
        s.step();
        assert_eq!(id_of(s.world.get(12, 0, 10)), id::KILN_LIT);
        for _ in 0..20 * 45 {
            s.step();
        }
        let Some(Machine::Kiln { slots, .. }) = s.machines.get(&p) else { panic!() };
        assert_eq!(slots.slots[KILN_OUT], Stack::new(it::COPPER_BAR, 3));
        assert!(slots.slots[KILN_IN].is_empty());
        assert_eq!(id_of(s.world.get(12, 0, 10)), id::KILN);
    }

    #[test]
    fn sand_falls_and_doors_stand_or_fall_together() {
        let mut s = sim();
        s.world.set(5, 8, 5, id::SAND);
        for _ in 0..60 {
            s.step();
        }
        assert_eq!(s.world.get(5, 0, 5), id::SAND);
        s.player.pack.slots[0] = Stack::new(id::DOOR, 1);
        aim(&mut s, DVec3::new(12.5, 0.0, 10.5));
        s.interact();
        assert_eq!(id_of(s.world.get(12, 0, 10)), id::DOOR);
        assert_eq!(id_of(s.world.get(12, 1, 10)), id::DOOR);
        s.world.set(12, -1, 10, id::AIR);
        for _ in 0..10 {
            s.step();
        }
        assert_eq!((s.world.get(12, 0, 10), s.world.get(12, 1, 10)), (id::AIR, id::AIR));
        let doors: u16 = s.creatures.iter().filter(|c| c.item.id == id::DOOR).map(|c| c.item.n).sum();
        assert_eq!(doors, 1);
    }

    #[test]
    fn regional_swards_can_be_tilled_and_sown_but_snow_stays_frozen() {
        let mut s = sim();
        aim(&mut s, DVec3::new(12.5, 0.0, 10.5));
        for tool in [it::FLINT_SPADE, it::FLINT_SICKLE] {
            for b in id::HEATHER_SWARD..=id::ASH_SWARD {
                s.world.set(12, -1, 10, b);
                s.busy = 0.0;
                s.player.pack.slots[0] = Stack::new(tool, 1);
                s.interact();
                assert_eq!(s.world.get(12, -1, 10), id::TILLED);
                assert_eq!(s.player.holding().wear, 1);
                s.busy = 0.0;
                s.player.pack.slots[0] = Stack::new(it::BARLEY_SEED, 1);
                s.interact();
                assert_eq!(s.world.get(12, 0, 10), id::BARLEY);
                assert!(s.player.holding().is_empty());
                s.world.set(12, 0, 10, id::AIR);
            }
            s.world.set(12, -1, 10, id::SNOW_SWARD);
            s.player.pack.slots[0] = Stack::new(tool, 1);
            s.busy = 0.0;
            s.interact();
            assert_eq!(s.world.get(12, -1, 10), id::SNOW_SWARD);
            assert_eq!(s.player.holding().wear, 0);
        }
    }

    #[test]
    fn crops_ripen_on_watered_ground() {
        let mut s = sim();
        s.world.set(8, -1, 8, id::TILLED);
        s.world.set(9, -1, 8, id::WATER);
        s.world.set(8, 0, 8, id::BARLEY);
        for k in 0..200 {
            s.random_tick(8, -1, 8, k);
            s.random_tick(8, 0, 8, k);
        }
        assert_eq!(id_of(s.world.get(8, -1, 8)), id::TILLED_WET);
        assert_eq!(meta_of(s.world.get(8, 0, 8)), 7);
    }

    #[test]
    fn slabs_join_into_a_full_block() {
        let mut s = sim();
        let slab = reg().slab_of(id::CHALK_BRICK).unwrap();
        s.player.pack.slots[0] = Stack::new(slab, 2);
        aim(&mut s, DVec3::new(12.5, 0.0, 10.5));
        s.interact();
        s.busy = 0.0;
        aim(&mut s, DVec3::new(12.5, 0.5, 10.5));
        s.interact();
        assert_eq!(s.world.get(12, 0, 10), id::CHALK_BRICK);
        assert!(s.player.pack.slots[0].is_empty());
    }
}

#[cfg(test)]
mod growth_tests;

#[cfg(test)]
mod runtime_v4_tests;
