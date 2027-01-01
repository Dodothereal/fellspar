//! The living things of the Fell, plus drops and missiles.

use crate::block::{State, id, reg};
use crate::item::{Stack, it};
use crate::noise::{mix, unit};
use crate::physics::{Body, Contact};
use crate::world::World;
use crate::worldgen::surface::Biome;
use glam::DVec3;
use rayon::prelude::*;

pub(crate) mod combat;
pub mod vigil;
mod crowd;
mod flow;
mod habitat;
mod steering;
mod wildlife;
pub use crowd::Crowd;
pub use flow::FlowField;

const LAND_GRAVITY: f64 = 26.0;
pub const DROP_LIFETIME: f32 = 300.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Kind {
    /// Slow grazer with a garden growing on its shell.
    Mossback,
    /// Round, hopping ball of down that travels in flocks.
    Tuftling,
    /// Tall wader that strides through fens on stilt legs.
    Stiltstrider,
    /// Schooling fish with a lit stripe.
    Glimmerfin,
    /// Moth that carries its own lamp through dark woods.
    Lanternmoth,
    /// Smoke that remembers having a shape. Comes at night, fades at dawn.
    Gloam,
    /// Many-legged cave crawler armoured in crystal.
    Shardback,
    /// Knotted root that throws barbs.
    Thornling,
    /// Lean hunter from the ember deeps that runs in packs.
    Cinderhound,
    /// Walking ruin, woken with a core.
    Colossus,
    /// Something lying on the ground.
    Drop,
    Arrow,
    Barb,
    /// Loose block on its way down.
    Falling,
    // Keep new kinds at the end so existing saves keep their discriminants.
    /// Watchful woodland deer, 1.15 at the shoulder and 1.9 at the head.
    Bramblehart,
    /// Small, solitary hunter of the snowfields.
    Frostfox,
    /// Broad-winged bird that circles above the canopy.
    Sailwing,
    /// Flat swimmer that glides in long arcs over the seabed.
    Ribbonray,
    /// The six keepers of the bell courts. Never drawn from the wildlife pool.
    Thornback,
    Glasswing,
    Bellkeeper,
    Elderbloom,
    Sunspindle,
    Stormcrown,
    /// A migratory sky whale, called on the western island in Skyreach.
    Moonwake,
    Kilnheart,
}

pub struct Traits {
    pub name: &'static str,
    pub body: Body,
    pub health: f32,
    /// Blocks per second.
    pub speed: f64,
    pub power: f32,
    pub hostile: bool,
    pub flies: bool,
    pub swims: bool,
    /// Seconds between ambient calls, roughly.
    pub voice: f32,
}

impl Kind {
    pub const LIVING: [Kind; 22] = [
        Kind::Mossback,
        Kind::Tuftling,
        Kind::Stiltstrider,
        Kind::Glimmerfin,
        Kind::Lanternmoth,
        Kind::Gloam,
        Kind::Shardback,
        Kind::Thornling,
        Kind::Cinderhound,
        Kind::Colossus,
        Kind::Bramblehart,
        Kind::Frostfox,
        Kind::Sailwing,
        Kind::Ribbonray,
        Kind::Thornback,
        Kind::Glasswing,
        Kind::Bellkeeper,
        Kind::Elderbloom,
        Kind::Sunspindle,
        Kind::Stormcrown,
        Kind::Moonwake,
        Kind::Kilnheart,
    ];

    pub fn traits(self) -> &'static Traits {
        const fn t(name: &'static str, half: f64, height: f64, health: f32, speed: f64, power: f32) -> Traits {
            Traits { name, body: Body { half, height, step: 0.6 }, health, speed, power, hostile: false, flies: false, swims: false, voice: 14.0 }
        }
        const fn foe(mut t: Traits) -> Traits {
            t.hostile = true;
            t.voice = 9.0;
            t
        }
        static T: [Traits; 26] = [
            t("Mossback", 0.72, 1.35, 16.0, 1.5, 0.0),
            t("Tuftling", 0.27, 0.55, 4.0, 2.6, 0.0),
            t("Stiltstrider", 0.38, 2.5, 14.0, 2.3, 0.0),
            Traits { swims: true, ..t("Glimmerfin", 0.22, 0.35, 3.0, 2.4, 0.0) },
            Traits { flies: true, voice: 40.0, ..t("Lanternmoth", 0.2, 0.35, 3.0, 1.9, 0.0) },
            foe(t("Gloam", 0.32, 1.85, 20.0, 3.0, 3.5)),
            foe(t("Shardback", 0.62, 0.8, 18.0, 3.4, 3.0)),
            foe(t("Thornling", 0.3, 1.15, 14.0, 2.2, 2.5)),
            foe(t("Cinderhound", 0.4, 0.95, 16.0, 4.9, 4.0)),
            foe(t("Colossus", 1.25, 4.4, 260.0, 2.2, 9.0)),
            t("Drop", 0.13, 0.26, 1.0, 0.0, 0.0),
            t("Arrow", 0.08, 0.16, 1.0, 0.0, 4.5),
            t("Barb", 0.08, 0.16, 1.0, 0.0, 2.5),
            t("Falling block", 0.48, 0.96, 1.0, 0.0, 2.0),
            t("Bramblehart", 0.50, 2.45, 14.0, 3.8, 0.0),
            Traits { voice: 24.0, ..t("Frostfox", 0.35, 0.82, 7.0, 3.3, 0.0) },
            Traits { flies: true, voice: 19.0, ..t("Sailwing", 0.32, 0.58, 5.0, 5.2, 0.0) },
            Traits { swims: true, voice: 32.0, ..t("Ribbonray", 0.55, 0.38, 6.0, 2.1, 0.0) },
            foe(t("Thornback", 0.95, 2.0, 108.0, 3.2, 4.0)),
            foe(t("Glasswing", 0.73, 2.55, 114.0, 4.4, 3.5)),
            foe(t("Bellkeeper", 0.83, 3.05, 136.0, 2.7, 5.0)),
            foe(t("Elderbloom", 1.6, 5.3, 280.0, 1.3, 5.0)),
            foe(t("Sunspindle", 1.8, 3.6, 308.0, 3.0, 6.0)),
            Traits { flies: true, ..foe(t("Stormcrown", 1.5, 4.7, 340.0, 4.5, 6.0)) },
            Traits { flies: true, ..foe(t("Moonwake", 2.3, 4.5, 460.0, 4.8, 6.5)) },
            foe(t("Kilnheart", 1.99, 5.2, 308.0, 3.2, 6.5)),
        ];
        &T[self as usize]
    }

    pub fn is_living(self) -> bool {
        !matches!(self, Kind::Drop | Kind::Arrow | Kind::Barb | Kind::Falling)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Mood {
    Idle,
    Roam { heading: f32 },
    /// Running from something.
    Panic { from: DVec3 },
    Hunt,
}

#[derive(Clone, Debug)]
pub struct Creature {
    pub kind: Kind,
    pub pos: DVec3,
    pub last: DVec3,
    pub vel: DVec3,
    pub yaw: f32,
    pub last_yaw: f32,
    pub last_vel: glam::Vec3,
    /// Identity for transient in-flight tracking. Save records carry no locks.
    pub instance: u64,
    /// Immutable visual variation, independent of AI randomness.
    pub appearance: u32,
    /// Seconds since an actual strike or projectile release.
    pub attack_age: f32,
    pub pitch: f32,
    pub health: f32,
    /// Seconds of red flash left after a hit.
    pub hurt: f32,
    pub mood: Mood,
    /// Seconds until the mood is reconsidered.
    pub mull: f32,
    /// Time left watching a visible visitor before returning to forage.
    pub alert: f32,
    /// Blend from a relaxed stance to watching a visitor. Unlike the
    /// perception timer this never jumps when sight is refreshed.
    pub attention: f32,
    /// Seconds until it can strike again.
    pub cooldown: f32,
    pub age: f32,
    /// Distance walked, which drives the gait.
    pub stride: f32,
    pub contact: Contact,
    pub in_fluid: bool,
    /// Drops: what is lying here. Falling blocks: the block, in `id`.
    pub item: Stack,
    /// Placed with /call. The natural population budget leaves these alone.
    pub summoned: bool,
    /// A stack from a fallen player, tracked until picked up or destroyed.
    pub lost: bool,
    pub seed: u32,
    pub dead: bool,
    /// Who threw this: missiles never hit their owner.
    pub friendly: bool,
    /// A named projectile shares arrow physics but carries its own art.
    pub volley: Option<Kind>,
    /// A living combatant in the current Ironworks wave.
    pub raider: bool,
    /// Keep encounter state off the hot path for ordinary wildlife and drops.
    pub vigil: Option<Box<vigil::Duel>>,
}

/// Things a creature did that the rest of the game should hear about.
#[derive(Clone, Copy, Debug)]
pub enum Deed {
    Strike { at: DVec3, power: f32 },
    Throw { from: DVec3, vel: DVec3 },
    Volley { kind: Kind, from: DVec3, vel: DVec3 },
    Voice { kind: Kind, at: DVec3 },
    /// Keep the sound tied to the move even if another tick runs before presentation.
    VigilStrike { attack: vigil::Attack, at: DVec3 },
    Fade { at: DVec3 },
    /// A missile landed on another creature.
    Pierce { target: usize, power: f32, push: DVec3 },
    Slam { at: DVec3 },
    Land { at: DVec3, state: State },
}

/// Read-only surroundings for a round of thinking.
pub struct Scene<'a> {
    pub world: &'a World,
    pub player: DVec3,
    /// The player can be hunted: alive and not just building.
    pub prey: bool,
    pub flow: &'a FlowField,
    pub night: bool,
    pub dt: f64,
    pub tick: u64,
}

impl Creature {
    pub fn new(kind: Kind, pos: DVec3, seed: u32) -> Creature {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let yaw = unit(seed) * std::f32::consts::TAU;
        Creature {
            kind,
            pos,
            last: pos,
            vel: DVec3::ZERO,
            yaw,
            last_yaw: yaw,
            last_vel: glam::Vec3::ZERO,
            instance: NEXT.fetch_add(1, Ordering::Relaxed),
            appearance: seed,
            attack_age: 100.0,
            pitch: 0.0,
            health: kind.traits().health,
            hurt: 0.0,
            mood: if kind.traits().flies || kind.traits().swims { Mood::Roam { heading: yaw } } else { Mood::Idle },
            mull: unit(seed.rotate_left(7)) * 3.0,
            alert: 0.0,
            attention: 0.0,
            cooldown: 0.0,
            age: 0.0,
            stride: 0.0,
            contact: Contact::default(),
            in_fluid: false,
            item: Stack::EMPTY,
            summoned: false,
            lost: false,
            seed: seed | 1,
            dead: false,
            friendly: false,
            volley: None,
            raider: false,
            vigil: vigil::Duel::new(kind, pos).map(Box::new),
        }
    }

    pub fn drop(item: Stack, pos: DVec3, vel: DVec3, seed: u32) -> Creature {
        Creature { item, vel, ..Creature::new(Kind::Drop, pos, seed) }
    }

    fn roll(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        unit(self.seed)
    }

    /// Wound it. `push` is knock-back in blocks per second.
    pub fn harm(&mut self, power: f32, push: DVec3, from: DVec3) {
        if self.dead || self.hurt > 0.25 {
            return;
        }
        let multiplier = self.vigil.as_ref().map_or(1.0, |d| d.damage_multiplier());
        self.health -= power * multiplier;
        self.hurt = 0.45;
        let weight = if self.kind == Kind::Colossus || self.vigil.is_some() { 0.08 } else { 1.0 };
        self.vel += push * weight;
        if self.health <= 0.0 {
            self.dead = true;
        } else if !self.kind.traits().hostile {
            self.mood = Mood::Panic { from };
            self.mull = 4.0;
            self.alert = 0.0;
        } else {
            self.mood = Mood::Hunt;
            self.mull = 12.0;
        }
    }

    /// What it leaves behind.
    pub fn spoils(&mut self) -> Vec<Stack> {
        let mut out = Vec::new();
        let mut give = |s: &mut Self, i: u16, lo: u16, hi: u16| {
            let n = lo + (s.roll() * (hi - lo + 1) as f32) as u16;
            if n > 0 {
                out.push(Stack::new(i, n.min(hi)));
            }
        };
        match self.kind {
            Kind::Mossback => {
                give(self, it::RAW_HAUNCH, 1, 3);
                give(self, it::HIDE, 1, 3);
                give(self, it::FIBRE, 0, 2);
            }
            Kind::Tuftling => {
                give(self, it::DOWN, 1, 3);
                give(self, it::RAW_HAUNCH, 0, 1);
            }
            Kind::Stiltstrider => {
                give(self, it::HIDE, 1, 2);
                give(self, it::DOWN, 1, 3);
                give(self, it::RAW_HAUNCH, 1, 2);
            }
            Kind::Glimmerfin => give(self, it::RAW_FIN, 1, 1),
            Kind::Lanternmoth => give(self, it::LUMEN_DUST, 1, 2),
            Kind::Bramblehart => {
                give(self, it::RAW_HAUNCH, 1, 3);
                give(self, it::HIDE, 1, 2);
            }
            Kind::Frostfox => give(self, it::HIDE, 1, 2),
            Kind::Sailwing => give(self, it::DOWN, 2, 4),
            Kind::Ribbonray => give(self, it::RAW_FIN, 1, 3),
            Kind::Gloam => give(self, it::GLOAM_WISP, 0, 2),
            Kind::Shardback => {
                give(self, it::CARAPACE, 0, 2);
                give(self, it::FELLSPAR, 0, 1);
            }
            Kind::Thornling => {
                give(self, it::HAFT, 0, 2);
                give(self, it::FIBRE, 1, 3);
            }
            Kind::Cinderhound => {
                give(self, it::COAL, 0, 2);
                give(self, it::EMBER_HEART, 0, 1);
            }
            k if k.keeper() && self.vigil.as_ref().is_some_and(|d| d.bound) => {
                let crest = k.crest().unwrap();
                // One trophy and one forging blank. Encores pay double.
                out.push(Stack::new(crest, if self.vigil.as_ref().unwrap().encore { 4 } else { 2 }));
                let (material, n) = match k {
                    Kind::Thornback => (it::CORD, 3),
                    Kind::Glasswing => (it::ARROW, 24),
                    Kind::Bellkeeper => (it::COPPER_BAR, 5),
                    Kind::Elderbloom => (it::FELLSPAR, 5),
                    Kind::Sunspindle => (it::SUNMETAL_BAR, 4),
                    Kind::Stormcrown => (it::DOWN, 8),
                    Kind::Moonwake => (it::STARSTEEL_BAR, 5),
                    Kind::Kilnheart => (it::EMBER_HEART, 4),
                    _ => unreachable!(),
                };
                out.push(Stack::new(material, n));
            }
            Kind::Colossus => {
                give(self, it::OLD_CORE, 1, 1);
                give(self, it::STARSTEEL_BAR, 4, 8);
                give(self, it::FELLSPAR, 6, 12);
            }
            _ => {}
        }
        out
    }

    /// Decide and move. Touches nothing but itself, so creatures run in parallel.
    fn step(&mut self, me: usize, s: &Scene, crowd: &Crowd, buf: &mut Vec<(DVec3, DVec3)>, deeds: &mut Vec<Deed>) {
        if self.dead {
            return;
        }
        self.last = self.pos;
        self.last_yaw = self.yaw;
        self.last_vel = self.vel.as_vec3();
        let dt = s.dt;
        self.age += dt as f32;
        self.attack_age += dt as f32;
        self.hurt = (self.hurt - dt as f32).max(0.0);
        self.cooldown = (self.cooldown - dt as f32).max(0.0);
        // Despawn timers keep running even after the column streams out.
        let expired = match self.kind {
            Kind::Drop => self.age > DROP_LIFETIME,
            Kind::Arrow | Kind::Barb => self.age > if self.contact.floor { 40.0 } else { 60.0 },
            _ => false,
        };
        if expired {
            self.dead = true;
            return;
        }
        if !s.world.ready(self.pos.x.floor() as i32, self.pos.z.floor() as i32) {
            return;
        }
        match self.kind {
            Kind::Drop => self.drift(s, buf),
            Kind::Arrow | Kind::Barb => self.fly(s, crowd, deeds),
            Kind::Falling => self.tumble(s, buf, deeds),
            _ if self.vigil.is_some() => self.duel(s, buf, deeds),
            // Siege guards defend their posts even in Shape or under the
            // open sky at a portable bell. Player harm still respects mode.
            _ if self.raider => self.live(me, &Scene { prey: true, night: true, ..*s }, crowd, buf, deeds),
            _ => self.live(me, s, crowd, buf, deeds),
        }
        if self.pos.y < crate::chunk::Y_MIN as f64 - 20.0 {
            self.dead = true;
        }
    }

    fn drift(&mut self, s: &Scene, buf: &mut Vec<(DVec3, DVec3)>) {
        let b = &self.kind.traits().body;
        let wet = b.fluid(s.world, self.pos);
        self.in_fluid = wet.is_some();
        let to = s.player + DVec3::Y * 0.7 - self.pos;
        let drawn = self.age > 0.7 && s.prey && to.length_squared() < 2.6 * 2.6;
        if let Some((f, depth)) = wet {
            if f == id::EMBERFLOW {
                self.dead = true;
                return;
            }
            self.vel.y += (if depth > 0.2 { 5.0 } else { -4.0 }) * s.dt;
            self.vel *= 1.0 - 2.6 * s.dt;
        } else {
            // Resting on a full cube needs no box sweep. Recheck support,
            // fluid and attraction every tick so edits and pickups wake it.
            if !drawn && self.contact.floor && self.vel.length_squared() < 1e-8 && self.pos.y.fract() == 0.0 {
                let p = self.pos.floor().as_ivec3();
                let below = s.world.get(p.x, p.y - 1, p.z);
                if matches!(reg().def(below).shape, crate::block::Shape::Cube | crate::block::Shape::Glass | crate::block::Shape::Leaves) {
                    self.vel = DVec3::ZERO;
                    return;
                }
            }
            self.vel.y -= 22.0 * s.dt;
        }
        if drawn {
            let d = to.length();
            self.vel += to / d.max(0.1) * 46.0 * s.dt * (1.0 - d / 2.8);
        }
        if self.contact.floor {
            self.vel.x *= 0.72;
            self.vel.z *= 0.72;
        }
        let (p, c) = b.slide(s.world, self.pos, self.vel * s.dt, false, buf);
        self.settle(p, c, s.dt);
    }

    fn settle(&mut self, p: DVec3, c: Contact, dt: f64) {
        let moved = p - self.pos;
        self.contact = c;
        self.pos = p;
        if c.floor || c.ceiling {
            self.vel.y = 0.0;
        }
        if c.wall {
            self.vel.x = moved.x / dt;
            self.vel.z = moved.z / dt;
        }
    }

    fn tumble(&mut self, s: &Scene, buf: &mut Vec<(DVec3, DVec3)>, deeds: &mut Vec<Deed>) {
        self.vel.y -= 24.0 * s.dt;
        let (p, c) = self.kind.traits().body.slide(s.world, self.pos, self.vel * s.dt, false, buf);
        self.settle(p, c, s.dt);
        // A streamed-out block can be minutes old before it next moves.
        // Only a physical landing can turn it back into terrain.
        if c.floor {
            deeds.push(Deed::Land { at: self.pos, state: self.item.id });
            self.dead = true;
        }
    }

    fn live(&mut self, me: usize, s: &Scene, crowd: &Crowd, buf: &mut Vec<(DVec3, DVec3)>, deeds: &mut Vec<Deed>) {
        let t = self.kind.traits();
        let w = s.world;
        let to = s.player - self.pos;
        let flat = DVec3::new(to.x, 0.0, to.z);
        let dist2 = to.length_squared();

        // Mind. A Colossus must not lose interest in the same tick it
        // spots a player between the normal leash and its longer sight range.
        self.mull -= s.dt as f32;
        let sight = if self.kind == Kind::Colossus { 48.0_f64 } else { 26.0 };
        let leash = sight.max(44.0);
        let phase = s.tick.wrapping_add(me as u64);
        let sees = t.hostile && s.prey && dist2 < sight * sight;
        if sees && self.mood != Mood::Hunt && phase.is_multiple_of(8) {
            let eye = self.pos + DVec3::Y * t.body.height * 0.85;
            if dist2 < 7.0 * 7.0 || crate::physics::sight(w, eye, s.player + DVec3::Y * 1.5) {
                self.mood = Mood::Hunt;
                self.mull = 10.0;
                deeds.push(Deed::Voice { kind: self.kind, at: self.pos });
            }
        }
        if self.mood == Mood::Hunt {
            if !s.prey || dist2 > leash * leash {
                self.mood = Mood::Idle;
            } else {
                self.mull = self.mull.max(2.0);
            }
        }
        if !t.hostile {
            self.attention = self.attention_at(s.dt as f32);
            self.wildlife(s, me, crowd, phase, dist2);
            if self.alert > 0.0 {
                self.face(flat, s.dt);
            }
        } else if self.mull <= 0.0 {
            self.mood = if self.roll() < 0.55 { Mood::Roam { heading: self.roll() * std::f32::consts::TAU } } else { Mood::Idle };
            self.mull = 2.0 + self.roll() * 5.0;
        }
        if self.roll() < s.dt as f32 / t.voice {
            deeds.push(Deed::Voice { kind: self.kind, at: self.pos });
        }

        // Gloams unravel in daylight.
        if self.kind == Kind::Gloam && !s.night {
            let c = self.pos.floor().as_ivec3();
            if w.light_at(c.x, c.y + 1, c.z) & 15 >= 12 {
                self.health -= 7.0 * s.dt as f32;
                if self.health <= 0.0 {
                    self.dead = true;
                    deeds.push(Deed::Fade { at: self.pos });
                    return;
                }
            }
        }

        let shove = crowd.shove(self.pos, t.body, me);
        // Keep checking the floor periodically even at rest. A new shove or
        // knockback must wake a creature immediately.
        if self.mood == Mood::Idle && !t.flies && !t.swims && self.contact.floor && !self.in_fluid
            && self.hurt <= 0.0 && self.vel.length_squared() < 1e-3 && shove == DVec3::ZERO
            && !phase.is_multiple_of(4)
        {
            self.vel = DVec3::ZERO;
            return;
        }

        // Resolve lethal contact before the creature can throw or strike.
        let wet = t.body.fluid(w, self.pos);
        self.in_fluid = wet.is_some();
        if wet.is_some_and(|f| f.0 == id::EMBERFLOW) && self.kind != Kind::Cinderhound {
            self.harm(4.0, DVec3::ZERO, self.pos);
            if self.dead {
                return;
            }
        }

        // Direction.
        let mut pace = t.speed;
        let mut dir = match self.mood {
            Mood::Idle => DVec3::ZERO,
            Mood::Roam { heading: h } => {
                pace *= if t.hostile { 0.6 } else { self.roam(s, h) };
                heading(h)
            }
            Mood::Panic { from } => {
                pace *= 1.7;
                (self.pos - from).with_y(0.0).normalize_or(heading(self.yaw))
            }
            Mood::Hunt => self.hunt(s, flat, dist2, deeds),
        };

        if t.swims {
            self.swim(s, dir, pace, wet, shove);
        } else if t.flies {
            self.flight(s, dir, pace, shove);
        } else {
            let swim = wet.filter(|&(f, depth)| {
                !t.hostile && f == id::WATER && (self.kind != Kind::Stiltstrider || depth > 1.0)
            });
            if let Some((_, depth)) = swim {
                dir = self.seek_bank(w, dir, phase, depth);
                pace = t.speed;
            }
            let hop = if self.contact.wall { 8.4 } else if swim.is_some() { 0.0 } else { self.hop() };
            dir = self.steer(w, dir, pace, hop);
            let grip = if self.contact.floor { 11.0 } else { 2.4 };
            let want = dir * pace * if wet.is_some() { 0.55 } else { 1.0 };
            self.vel.x += (want.x - self.vel.x) * (grip * s.dt).min(1.0) + shove.x * s.dt * 9.0;
            self.vel.z += (want.z - self.vel.z) * (grip * s.dt).min(1.0) + shove.z * s.dt * 9.0;
            if let Some((_, depth)) = wet {
                self.vel.y += (if depth > t.body.height * 0.55 { 11.0 } else { -8.0 }) * s.dt;
                self.vel.y *= 1.0 - 2.0 * s.dt;
                if swim.is_some() && self.contact.wall && depth < t.body.height && dir != DVec3::ZERO {
                    self.vel.y = self.vel.y.max(7.5);
                }
            } else {
                self.vel.y -= LAND_GRAVITY * s.dt;
            }
            // Hop obstacles; tuftlings hop everywhere.
            if self.contact.floor && hop > 0.0 && dir != DVec3::ZERO {
                self.vel.y = hop;
            } else if self.contact.wall && matches!(self.mood, Mood::Roam { .. }) && self.roll() < 0.08 {
                self.mood = Mood::Roam { heading: self.yaw + 2.0 };
            }
            // Shardbacks scale walls on the hunt.
            if self.kind == Kind::Shardback && self.contact.wall && self.mood == Mood::Hunt {
                self.vel.y = self.vel.y.max(3.2);
            }
        }

        // Teeth.
        let reach = t.body.half + 1.05;
        if self.mood == Mood::Hunt && s.prey && self.kind != Kind::Thornling && self.cooldown <= 0.0
            && flat.length_squared() < reach * reach && to.y.abs() < t.body.height.max(1.9)
            && combat::can_strike(w, self.pos + DVec3::Y * (t.body.height * 0.65), s.player + DVec3::Y * 0.9)
        {
            self.cooldown = if self.kind == Kind::Colossus { 1.9 } else { 0.95 };
            self.attack_age = 0.0;
            deeds.push(Deed::Strike { at: self.pos, power: t.power });
            if self.kind == Kind::Colossus {
                deeds.push(Deed::Slam { at: self.pos });
            }
        }

        let face = if self.mood == Mood::Hunt && dist2 < 8.0 * 8.0 { flat } else { self.vel.with_y(0.0) };
        if self.alert <= 0.0 {
            self.face(face, s.dt);
        }
        let grounded = self.contact.floor && self.vel.y <= 0.0;
        let (p, c) = t.body.slide(w, self.pos, self.vel * s.dt, grounded, buf);
        self.stride += (p - self.pos).with_y(0.0).length() as f32;
        self.settle(p, c, s.dt);
    }

    fn face(&mut self, face: DVec3, dt: f64) {
        if face.length_squared() > 0.04 {
            let goal = angle(face.x as f32, -face.z as f32);
            // The shorter way round, without a division.
            let mut d = goal - self.yaw;
            while d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            while d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            self.yaw += d * (8.0 * dt as f32).min(1.0);
            // A soaring bird may circle for hours. Remove whole revolutions
            // from both ends of the render interpolation together.
            if self.yaw.abs() > std::f32::consts::TAU {
                let turn = std::f32::consts::TAU.copysign(self.yaw);
                self.yaw -= turn;
                self.last_yaw -= turn;
            }
        }
    }
}

fn heading(yaw: f32) -> DVec3 {
    let (sin, cos) = (yaw as f64).sin_cos();
    DVec3::new(sin, 0.0, -cos)
}

/// Angle of a direction, accurate to a thousandth of a radian.
#[inline]
fn angle(y: f32, x: f32) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (ax, ay) = (x.abs(), y.abs());
    let t = ax.min(ay) / ax.max(ay).max(1e-20);
    let s = t * t;
    let a = ((-0.046_496_473 * s + 0.159_314_22) * s - 0.327_622_76) * s * t + t;
    let a = if ay > ax { FRAC_PI_2 - a } else { a };
    let a = if x < 0.0 { PI - a } else { a };
    if y < 0.0 { -a } else { a }
}

/// Advance everything by one tick, spread over all cores.
#[expect(clippy::ptr_arg, reason = "Keep the public step_all function signature compatible")]
pub fn step_all(all: &mut Vec<Creature>, s: &Scene) -> Vec<Deed> {
    if all.is_empty() {
        return Vec::new();
    }
    let crowd = Crowd::new(all);
    if all.len() <= 256 {
        let (mut buf, mut out) = (Vec::new(), Vec::new());
        for (i, c) in all.iter_mut().enumerate() {
            c.step(i, s, &crowd, &mut buf, &mut out);
        }
        out
    } else {
        all.par_chunks_mut(256)
            .enumerate()
            .map(|(k, part)| {
                let (mut buf, mut out) = (Vec::new(), Vec::new());
                for (i, c) in part.iter_mut().enumerate() {
                    c.step(k * 256 + i, s, &crowd, &mut buf, &mut out);
                }
                out
            })
            .reduce(Vec::new, |mut a, b| {
                a.extend(b);
                a
            })
    }
}

/// Pick something that belongs here. `light` is the brightest nibble at the spot.
pub fn who_lives_here(b: Biome, y: i32, sky: u16, light: u16, night: bool, water: bool, roll: u32) -> Option<Kind> {
    let r = roll & 0xFF;
    if water {
        // Rays skim the bed beneath the kelp. Smaller fins school among
        // the coral fans and in the shallows around willow roots.
        let rays = match b {
            Biome::KelpForest => 144,
            Biome::PrismReef => 40,
            Biome::WillowMarsh => 16,
            _ => 82,
        };
        return (sky > 3 || (b.is_water() && y < 0)).then_some(if r < rays { Kind::Ribbonray } else { Kind::Glimmerfin });
    }
    if sky < 4 {
        if light > 6 {
            return None;
        }
        return Some(if y < -140 {
            if r < 170 { Kind::Cinderhound } else { Kind::Shardback }
        } else if r < 200 {
            Kind::Shardback
        } else {
            Kind::Gloam
        });
    }
    if night && light < 6 {
        return Some(match b {
            Biome::Duskwood | Biome::Mirefen | Biome::WillowMarsh | Biome::CloudForest | Biome::MossKarst if r < 90 => Kind::Thornling,
            Biome::Duskwood if r < 130 => Kind::Lanternmoth,
            Biome::MoonGrove if r < 160 => Kind::Lanternmoth,
            Biome::GlassDesert | Biome::AshBarrens if r < 64 => Kind::Shardback,
            _ => Kind::Gloam,
        });
    }
    // Weight groups 4:3:1. The survey reuses this roll for each member
    // so a flock can follow a strip of suitable terrain.
    let residents = |common, regular, rare| match r {
        0..=127 => common,
        128..=223 => regular,
        _ => rare,
    };
    Some(match b {
        Biome::Sunmead | Biome::Emberfall | Biome::Highlands => match r {
            0..=83 => Kind::Bramblehart,
            84..=158 => Kind::Mossback,
            159..=219 => Kind::Tuftling,
            _ => Kind::Sailwing,
        },
        Biome::Duskwood => match r {
            0..=76 => Kind::Lanternmoth,
            77..=169 => Kind::Bramblehart,
            170..=217 => Kind::Mossback,
            _ => Kind::Frostfox,
        },
        Biome::Mirefen => if r < 165 { Kind::Stiltstrider } else { Kind::Lanternmoth },
        Biome::Beach | Biome::River | Biome::Abyss | Biome::Shelf | Biome::Shoals | Biome::KelpForest | Biome::PrismReef => {
            if r < 160 { Kind::Stiltstrider } else { Kind::Sailwing }
        }
        Biome::Frostfell | Biome::Whitecrown | Biome::Crags => match r {
            0..=123 => Kind::Frostfox,
            124..=199 => Kind::Tuftling,
            _ => Kind::Sailwing,
        },
        Biome::OchreDunes | Biome::Saltpans | Biome::Stairlands => {
            if r < 134 { Kind::Tuftling } else { Kind::Sailwing }
        }
        Biome::BlossomVale => residents(Kind::Tuftling, Kind::Bramblehart, Kind::Lanternmoth),
        Biome::Amberwood => residents(Kind::Bramblehart, Kind::Mossback, Kind::Tuftling),
        Biome::WillowMarsh => match r {
            0..=199 => Kind::Stiltstrider,
            200..=235 => Kind::Lanternmoth,
            _ => Kind::Mossback,
        },
        Biome::HeatherMoors => residents(Kind::Tuftling, Kind::Bramblehart, Kind::Frostfox),
        Biome::CloudForest => residents(Kind::Bramblehart, Kind::Lanternmoth, Kind::Mossback),
        Biome::MoonGrove => residents(Kind::Lanternmoth, Kind::Bramblehart, Kind::Frostfox),
        Biome::Sunsteppe => residents(Kind::Tuftling, Kind::Sailwing, Kind::Bramblehart),
        Biome::RedCanyon | Biome::GlassDesert | Biome::AshBarrens => {
            if r < 168 { Kind::Sailwing } else { Kind::Tuftling }
        }
        Biome::SilverTaiga => residents(Kind::Frostfox, Kind::Tuftling, Kind::Bramblehart),
        Biome::GlacierBasin => residents(Kind::Frostfox, Kind::Sailwing, Kind::Tuftling),
        Biome::ChalkDowns => residents(Kind::Mossback, Kind::Tuftling, Kind::Sailwing),
        Biome::MossKarst => residents(Kind::Mossback, Kind::Bramblehart, Kind::Lanternmoth),
    })
}

/// Seed for a creature born at a place and time.
pub fn birth_seed(p: DVec3, tick: u64) -> u32 {
    mix(p.x as i32, p.y as i32, p.z as i32, tick as u32) | 1
}

#[cfg(test)]
mod regression;

#[cfg(test)]
mod wildlife_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

    pub(super) fn scene<'a>(w: &'a World, player: DVec3, flow: &'a FlowField, tick: u64) -> Scene<'a> {
        Scene { world: w, player, prey: true, flow, night: true, dt: 0.05, tick }
    }

    #[test]
    fn surface_residents_stay_peaceful_by_day_and_swimmers_favour_their_habitat() {
        for b in Biome::ALL {
            let mut kinds = std::collections::HashSet::new();
            for roll in 0..256 {
                let kind = who_lives_here(b, 5, 15, 0, false, false, roll).unwrap();
                assert!(!kind.traits().hostile && !kind.traits().swims, "{b:?}: {kind:?}");
                kinds.insert(kind);
            }
            assert!(kinds.len() >= 2, "{b:?}");
        }
        let rays = |b| (0..256).filter(|&roll| {
            let kind = who_lives_here(b, -8, 0, 0, true, true, roll).unwrap();
            assert!(kind.traits().swims);
            kind == Kind::Ribbonray
        }).count();
        assert!(rays(Biome::KelpForest) > rays(Biome::Shelf));
        assert!(rays(Biome::PrismReef) < rays(Biome::Shelf));
        assert_eq!(who_lives_here(Biome::WillowMarsh, -8, 0, 0, true, true, 0), None);
    }

    #[test]
    fn quick_angles_agree_with_exact_ones() {
        for i in 0..4000 {
            // Sample bin centres to avoid comparing opposite representations of pi.
            let a = ((i as f32 + 0.5) / 4000.0 - 0.5) * std::f32::consts::TAU;
            let e = (angle(a.sin() * 3.0, a.cos() * 3.0) - a).abs();
            assert!(e < 1.5e-3, "off by {e} at {a}");
        }
    }

    #[test]
    fn resting_creatures_still_fall_when_the_ground_goes() {
        let mut w = stage(1);
        let flow = FlowField::default();
        let mut all = vec![Creature::new(Kind::Mossback, DVec3::new(8.5, 0.0, 8.5), 3)];
        let go = |all: &mut Vec<Creature>, w: &World, from: u64| {
            for t in from..from + 40 {
                all[0].mood = Mood::Idle;
                all[0].mull = 9.0;
                let mut s = scene(w, DVec3::new(500.0, 0.0, 0.0), &flow, t);
                s.prey = false;
                step_all(all, &s);
            }
        };
        go(&mut all, &w, 0);
        assert!(all[0].pos.y.abs() < 1e-6 && all[0].contact.floor);
        for x in 5..12 {
            for z in 5..12 {
                w.set(x, -1, z, id::AIR);
                w.set(x, -2, z, id::AIR);
            }
        }
        go(&mut all, &w, 40);
        assert!((all[0].pos.y + 2.0).abs() < 1e-6, "hangs at {}", all[0].pos.y);
    }

    #[test]
    fn hunters_walk_around_a_wall() {
        let mut w = stage(1);
        // A long wall with one gap far from the straight line.
        for z in 2..28 {
            if z != 25 {
                for y in 0..4 {
                    w.set(12, y, z, id::BASALT);
                }
            }
        }
        for x in 0..=12 {
            for y in 0..4 {
                w.set(x, y, 2, id::BASALT);
            }
        }
        let player = DVec3::new(5.5, 0.0, 6.5);
        let mut flow = FlowField::default();
        flow.rebuild(&w, player);
        let mut all = vec![Creature::new(Kind::Gloam, DVec3::new(20.5, 0.0, 6.5), 7)];
        // Already on the trail; the wall hides the player, so only routing helps.
        all[0].mood = Mood::Hunt;
        all[0].mull = 10.0;
        let mut struck = false;
        for t in 0..900 {
            let deeds = step_all(&mut all, &scene(&w, player, &flow, t));
            struck |= deeds.iter().any(|d| matches!(d, Deed::Strike { .. }));
            if struck {
                break;
            }
        }
        assert!(struck, "gloam ended at {}", all[0].pos);
    }

    #[test]
    fn crowds_spread_out_and_stay_on_the_ground() {
        let w = stage(2);
        let flow = FlowField::default();
        let mut all: Vec<Creature> = (0..300).map(|i| Creature::new(Kind::Mossback, DVec3::new(10.0 + (i % 5) as f64 * 0.1, 0.0, 10.0), i * 77 + 1)).collect();
        for t in 0..400 {
            let mut s = scene(&w, DVec3::new(500.0, 0.0, 0.0), &flow, t);
            s.prey = false;
            step_all(&mut all, &s);
        }
        assert!(all.iter().all(|c| c.pos.y >= -1e-6 && c.pos.y < 3.0));
        let far = all.iter().filter(|c| c.pos.distance(DVec3::new(10.0, 0.0, 10.0)) > 4.0).count();
        assert!(far > 150, "only {far} moved apart");
    }

    #[test]
    fn arrows_pierce_the_first_creature_in_line() {
        let w = stage(1);
        let flow = FlowField::default();
        let mut all = vec![Creature::new(Kind::Mossback, DVec3::new(10.5, 0.0, 5.5), 3)];
        let mut a = Creature::new(Kind::Arrow, DVec3::new(3.0, 1.0, 5.5), 9);
        a.vel = DVec3::new(30.0, 1.0, 0.0);
        a.friendly = true;
        all.push(a);
        let mut hit = None;
        for t in 0..30 {
            for d in step_all(&mut all, &scene(&w, DVec3::new(-50.0, 0.0, 0.0), &flow, t)) {
                if let Deed::Pierce { target, power, .. } = d {
                    hit = Some((target, power));
                }
            }
        }
        assert!(matches!(hit, Some((0, p)) if p > 4.0), "{hit:?}");
    }
}
