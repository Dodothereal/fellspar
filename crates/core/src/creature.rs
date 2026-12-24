//! The living things of the Fell, plus drops and missiles.

use crate::block::{State, id, reg};
use crate::item::{Stack, it};
use crate::noise::{mix, unit};
use crate::physics::{Body, Contact};
use crate::world::World;
use crate::worldgen::surface::Biome;
use glam::DVec3;
use rayon::prelude::*;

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
    pub const LIVING: [Kind; 10] = [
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
        static T: [Traits; 14] = [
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
        ];
        &T[self as usize]
    }

    pub fn is_living(self) -> bool {
        (self as u8) < Kind::Drop as u8
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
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
    pub pitch: f32,
    pub health: f32,
    /// Seconds of red flash left after a hit.
    pub hurt: f32,
    pub mood: Mood,
    /// Seconds until the mood is reconsidered.
    pub mull: f32,
    /// Seconds until it can strike again.
    pub cooldown: f32,
    pub age: f32,
    /// Distance walked, which drives the gait.
    pub stride: f32,
    pub contact: Contact,
    pub in_fluid: bool,
    /// Drops: what is lying here. Falling blocks: the block, in `id`.
    pub item: Stack,
    pub seed: u32,
    pub dead: bool,
    /// Who threw this: missiles never hit their owner.
    pub friendly: bool,
}

/// Things a creature did that the rest of the game should hear about.
#[derive(Clone, Copy, Debug)]
pub enum Deed {
    Strike { at: DVec3, power: f32 },
    Throw { from: DVec3, vel: DVec3 },
    Voice { kind: Kind, at: DVec3 },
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
        let yaw = unit(seed) * std::f32::consts::TAU;
        Creature {
            kind,
            pos,
            last: pos,
            vel: DVec3::ZERO,
            yaw,
            last_yaw: yaw,
            pitch: 0.0,
            health: kind.traits().health,
            hurt: 0.0,
            mood: Mood::Idle,
            mull: unit(seed.rotate_left(7)) * 3.0,
            cooldown: 0.0,
            age: 0.0,
            stride: 0.0,
            contact: Contact::default(),
            in_fluid: false,
            item: Stack::EMPTY,
            seed: seed | 1,
            dead: false,
            friendly: false,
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
        if self.hurt > 0.25 {
            return;
        }
        self.health -= power;
        self.hurt = 0.45;
        let weight = if self.kind == Kind::Colossus { 0.08 } else { 1.0 };
        self.vel += push * weight;
        if self.health <= 0.0 {
            self.dead = true;
        } else if !self.kind.traits().hostile {
            self.mood = Mood::Panic { from };
            self.mull = 4.0;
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
        self.last = self.pos;
        self.last_yaw = self.yaw;
        let dt = s.dt;
        self.age += dt as f32;
        self.hurt = (self.hurt - dt as f32).max(0.0);
        self.cooldown = (self.cooldown - dt as f32).max(0.0);
        if !s.world.ready(self.pos.x.floor() as i32, self.pos.z.floor() as i32) {
            return;
        }
        match self.kind {
            Kind::Drop => self.drift(s, buf),
            Kind::Arrow | Kind::Barb => self.fly(me, s, crowd, deeds),
            Kind::Falling => self.tumble(s, buf, deeds),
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
        if let Some((f, depth)) = wet {
            if f == id::EMBERFLOW {
                self.dead = true;
                return;
            }
            self.vel.y += (if depth > 0.2 { 5.0 } else { -4.0 }) * s.dt;
            self.vel *= 1.0 - 2.6 * s.dt;
        } else {
            self.vel.y -= 22.0 * s.dt;
        }
        // Drawn to a nearby player once it has settled.
        let to = s.player + DVec3::Y * 0.7 - self.pos;
        let d = to.length();
        if self.age > 0.7 && d < 2.6 && s.prey {
            self.vel += to / d.max(0.1) * 46.0 * s.dt * (1.0 - d / 2.8);
        }
        if self.contact.floor {
            self.vel.x *= 0.72;
            self.vel.z *= 0.72;
        }
        let (p, c) = b.slide(s.world, self.pos, self.vel * s.dt, false, buf);
        self.settle(p, c, s.dt);
        if self.age > 300.0 {
            self.dead = true;
        }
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

    fn fly(&mut self, me: usize, s: &Scene, crowd: &Crowd, deeds: &mut Vec<Deed>) {
        if self.contact.floor {
            // Stuck in something.
            if self.age > 40.0 {
                self.dead = true;
            }
            return;
        }
        self.vel.y -= 14.0 * s.dt;
        self.vel *= 1.0 - 0.12 * s.dt;
        let d = self.vel * s.dt;
        let len = d.length().max(1e-6);
        self.yaw = (d.x).atan2(-d.z) as f32;
        self.pitch = (d.y / len).asin() as f32;
        let power = self.kind.traits().power * (self.vel.length() as f32 / 26.0).clamp(0.4, 1.4);
        // Creatures in the way come before walls behind them.
        if self.friendly {
            if let Some(t) = crowd.hit(self.pos, d, me) {
                deeds.push(Deed::Pierce { target: t, power: power * 2.2, push: d / len * 5.0 });
                self.dead = true;
                return;
            }
        } else if s.prey {
            let c = s.player + DVec3::Y * 0.9;
            let t = ((c - self.pos).dot(d) / (len * len)).clamp(0.0, 1.0);
            let near = self.pos + d * t - c;
            if near.x.hypot(near.z) < 0.45 && near.y.abs() < 1.0 {
                deeds.push(Deed::Strike { at: self.pos, power });
                self.dead = true;
                return;
            }
        }
        if let Some(h) = crate::physics::raycast(s.world, self.pos, d, len, false) {
            self.pos = h.point - d / len * 0.05;
            self.contact.floor = true;
            self.vel = DVec3::ZERO;
            self.age = 0.0;
            if !self.friendly {
                self.dead = true;
            }
        } else {
            self.pos += d;
        }
        if self.age > 60.0 {
            self.dead = true;
        }
    }

    fn tumble(&mut self, s: &Scene, buf: &mut Vec<(DVec3, DVec3)>, deeds: &mut Vec<Deed>) {
        self.vel.y -= 24.0 * s.dt;
        let (p, c) = self.kind.traits().body.slide(s.world, self.pos, self.vel * s.dt, false, buf);
        self.settle(p, c, s.dt);
        if c.floor || self.age > 30.0 {
            deeds.push(Deed::Land { at: self.pos, state: self.item.id });
            self.dead = true;
        }
    }

    fn live(&mut self, me: usize, s: &Scene, crowd: &Crowd, buf: &mut Vec<(DVec3, DVec3)>, deeds: &mut Vec<Deed>) {
        let t = self.kind.traits();
        let w = s.world;
        let to = s.player - self.pos;
        let flat = DVec3::new(to.x, 0.0, to.z);
        let dist = to.length();

        // Mind.
        self.mull -= s.dt as f32;
        let sees = t.hostile && s.prey && dist < if self.kind == Kind::Colossus { 48.0 } else { 26.0 };
        if sees && self.mood != Mood::Hunt && (s.tick + me as u64) % 8 == 0 {
            let eye = self.pos + DVec3::Y * t.body.height * 0.85;
            if dist < 7.0 || crate::physics::sight(w, eye, s.player + DVec3::Y * 1.5) {
                self.mood = Mood::Hunt;
                self.mull = 10.0;
                deeds.push(Deed::Voice { kind: self.kind, at: self.pos });
            }
        }
        if self.mood == Mood::Hunt {
            if !s.prey || dist > 44.0 {
                self.mood = Mood::Idle;
            } else {
                self.mull = self.mull.max(2.0);
            }
        }
        if self.mull <= 0.0 {
            let r = self.roll();
            let restless = if matches!(self.kind, Kind::Glimmerfin | Kind::Lanternmoth) { 0.95 } else { 0.55 };
            self.mood = if r < restless { Mood::Roam { heading: self.roll() * std::f32::consts::TAU } } else { Mood::Idle };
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

        // Direction.
        let heading = |h: f32| DVec3::new((h as f64).sin(), 0.0, -(h as f64).cos());
        let mut pace = t.speed;
        let mut dir = match self.mood {
            Mood::Idle => DVec3::ZERO,
            Mood::Roam { heading: h } => {
                pace *= 0.6;
                heading(h)
            }
            Mood::Panic { from } => {
                pace *= 1.7;
                (self.pos - from).with_y(0.0).normalize_or(heading(self.yaw))
            }
            Mood::Hunt => match self.kind {
                Kind::Thornling => {
                    // Keeps its distance and throws.
                    if self.cooldown <= 0.0 && dist < 18.0 && crate::physics::sight(w, self.pos + DVec3::Y, s.player + DVec3::Y * 1.4) {
                        let from = self.pos + DVec3::Y * 0.95;
                        let aim = s.player + DVec3::Y * 1.1 - from;
                        let time = aim.length() / 17.0;
                        deeds.push(Deed::Throw { from, vel: aim / time.max(0.05) + DVec3::Y * 7.0 * time });
                        self.cooldown = 1.7 + self.roll();
                    }
                    if dist < 6.0 { -flat.normalize_or_zero() } else if dist > 13.0 { s.flow.toward(self.pos).unwrap_or(flat.normalize_or_zero()) } else { DVec3::ZERO }
                }
                _ => s.flow.toward(self.pos).unwrap_or(flat.normalize_or_zero()),
            },
        };

        // Something standing at ease stays put: the ground under it only needs a
        // look every few ticks, unless a neighbour leans on it.
        let ease = self.mood == Mood::Idle && self.contact.floor && self.hurt <= 0.0 && self.vel.x * self.vel.x + self.vel.z * self.vel.z < 1e-3;
        if ease && !t.flies && !t.swims && (s.tick + me as u64) % 4 != 0 && crowd.shove(self.pos, t.body.half, me) == DVec3::ZERO {
            self.vel = DVec3::ZERO;
            return;
        }

        // Bodies.
        let wet = t.body.fluid(w, self.pos);
        self.in_fluid = wet.is_some();
        if wet.is_some_and(|f| f.0 == id::EMBERFLOW) && self.kind != Kind::Cinderhound {
            self.harm(4.0, DVec3::ZERO, self.pos);
        }
        // Keep a little room from the neighbours.
        let shove = crowd.shove(self.pos, t.body.half, me);

        if t.flies || t.swims {
            let bob = (self.age * 1.3 + self.seed as f32 % 7.0).sin() as f64;
            let mut goal = dir * pace + DVec3::Y * bob * 0.5;
            if t.swims {
                if wet.is_none() {
                    goal = DVec3::new(self.vel.x, self.vel.y - 18.0 * s.dt, self.vel.z);
                } else {
                    let up = self.pos + DVec3::Y * 0.8;
                    let ahead = self.pos + dir * 0.9;
                    let water = |p: DVec3| crate::mesh::fluid_in(w.get(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)) == Some(id::WATER);
                    if !water(up) {
                        goal.y = goal.y.min(-0.5);
                    }
                    if !water(ahead) {
                        self.mood = Mood::Roam { heading: self.yaw + 2.2 };
                        goal = -dir * pace * 0.4;
                    }
                }
            } else {
                // Moths hover above whatever is below them.
                let c = self.pos.floor().as_ivec3();
                let low = (1..=3).any(|d| reg().solid(w.get(c.x, c.y - d, c.z)));
                goal.y += if low { 0.9 } else { -0.7 };
                if self.contact.wall {
                    self.mood = Mood::Roam { heading: self.yaw + 1.9 };
                }
            }
            self.vel += (goal - self.vel) * (3.0 * s.dt).min(1.0) + shove * s.dt * 6.0;
        } else {
            // Look before stepping: avoid cliffs and water unless hunting.
            if dir != DVec3::ZERO && self.contact.floor && self.mood != Mood::Hunt && (s.tick + me as u64) % 3 == 0 {
                let a = self.pos + dir * (t.body.half + 0.7);
                let (ax, ay, az) = (a.x.floor() as i32, self.pos.y.floor() as i32, a.z.floor() as i32);
                let drop = (1..=4).take_while(|d| !reg().solid(w.get(ax, ay - d, az))).count();
                let pool = crate::mesh::fluid_in(w.get(ax, ay - 1, az)).is_some() && self.kind != Kind::Stiltstrider;
                if drop >= 3 || pool {
                    let turn = 1.6 + self.roll();
                    self.mood = Mood::Roam { heading: self.yaw + turn };
                    dir = DVec3::ZERO;
                }
            }
            let grip = if self.contact.floor { 11.0 } else { 2.4 };
            let want = dir * pace * if wet.is_some() { 0.55 } else { 1.0 };
            self.vel.x += (want.x - self.vel.x) * (grip * s.dt).min(1.0) + shove.x * s.dt * 9.0;
            self.vel.z += (want.z - self.vel.z) * (grip * s.dt).min(1.0) + shove.z * s.dt * 9.0;
            if let Some((_, depth)) = wet {
                self.vel.y += (if depth > t.body.height * 0.55 { 11.0 } else { -8.0 }) * s.dt;
                self.vel.y *= 1.0 - 2.0 * s.dt;
            } else {
                self.vel.y -= 26.0 * s.dt;
            }
            // Hop obstacles; tuftlings hop everywhere.
            let bounce = self.kind == Kind::Tuftling && dir != DVec3::ZERO;
            if self.contact.floor && (bounce || (self.contact.wall && dir != DVec3::ZERO)) {
                self.vel.y = if bounce && !self.contact.wall { 5.2 } else { 8.4 };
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
        if self.mood == Mood::Hunt && self.kind != Kind::Thornling && self.cooldown <= 0.0 && flat.length() < reach && to.y.abs() < t.body.height.max(1.9) {
            self.cooldown = if self.kind == Kind::Colossus { 1.9 } else { 0.95 };
            deeds.push(Deed::Strike { at: self.pos, power: t.power });
            if self.kind == Kind::Colossus {
                deeds.push(Deed::Slam { at: self.pos });
            }
        }

        let face = if self.mood == Mood::Hunt && dist < 8.0 { flat } else { self.vel.with_y(0.0) };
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
            self.yaw += d * (8.0 * s.dt as f32).min(1.0);
        }
        let grounded = self.contact.floor && self.vel.y <= 0.0;
        let (p, c) = t.body.slide(w, self.pos, self.vel * s.dt, grounded, buf);
        self.stride += (p - self.pos).with_y(0.0).length() as f32;
        self.settle(p, c, s.dt);
    }
}

/// Spatial hash of everyone's position, rebuilt every tick.
pub struct Crowd {
    /// Where each bucket starts in `spots`.
    cells: Vec<u32>,
    /// Everyone, bucket by bucket, so neighbours are read in one sweep.
    spots: Vec<Spot>,
}

#[derive(Clone, Copy, Default)]
struct Spot {
    x: f64,
    z: f64,
    y: f32,
    half: f32,
    tall: f32,
    /// Index in the herd, with the top bit set for things that are not alive.
    who: u32,
}
const LIFELESS: u32 = 1 << 31;

const BUCKETS: usize = 1 << 14;

#[inline(always)]
fn bucket(x: i32, z: i32) -> usize {
    ((x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77)) as usize >> 18
}

impl Crowd {
    pub fn new(all: &[Creature]) -> Crowd {
        // Counting sort into buckets of 2×2 blocks.
        let cell = |p: DVec3| bucket((p.x * 0.5).floor() as i32, (p.z * 0.5).floor() as i32);
        let mut cells = vec![0u32; BUCKETS + 1];
        for c in all {
            cells[cell(c.pos) + 1] += 1;
        }
        for i in 0..BUCKETS {
            cells[i + 1] += cells[i];
        }
        let mut fill = cells.clone();
        let mut spots = vec![Spot::default(); all.len()];
        for (i, c) in all.iter().enumerate() {
            let b = cell(c.pos);
            let t = &c.kind.traits().body;
            let who = i as u32 | if c.kind.is_living() { 0 } else { LIFELESS };
            spots[fill[b] as usize] = Spot { x: c.pos.x, z: c.pos.z, y: c.pos.y as f32, half: t.half as f32, tall: t.height as f32, who };
            fill[b] += 1;
        }
        Crowd { cells, spots }
    }

    #[inline]
    fn near(&self, p: DVec3, mut f: impl FnMut(&Spot)) {
        let (cx, cz) = ((p.x * 0.5).floor() as i32, (p.z * 0.5).floor() as i32);
        for z in cz - 1..=cz + 1 {
            for x in cx - 1..=cx + 1 {
                let b = bucket(x, z);
                // Dense heaps only need a sample to spread out.
                for s in self.spots[self.cells[b] as usize..self.cells[b + 1] as usize].iter().take(12) {
                    f(s);
                }
            }
        }
    }

    fn shove(&self, p: DVec3, half: f64, me: usize) -> DVec3 {
        let mut push = DVec3::ZERO;
        let (y, half) = (p.y as f32, half as f32);
        self.near(p, |s| {
            let (dx, dz) = ((p.x - s.x) as f32, (p.z - s.z) as f32);
            let gap = half + s.half;
            let d2 = dx * dx + dz * dz;
            if d2 >= gap * gap || s.who == me as u32 || s.who & LIFELESS != 0 || (s.y - y).abs() > s.tall {
                return;
            }
            let l = d2.sqrt();
            let away = if l > 1e-4 { DVec3::new((dx / l) as f64, 0.0, (dz / l) as f64) } else { DVec3::new((me % 7) as f64 - 3.0, 0.0, (me % 5) as f64 - 2.0).normalize_or(DVec3::X) };
            push += away * ((gap - l) / gap * 4.0) as f64;
        });
        push
    }

    /// First living thing along a short move.
    fn hit(&self, p: DVec3, d: DVec3, me: usize) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        self.near(p + d * 0.5, |s| {
            if s.who == me as u32 || s.who & LIFELESS != 0 {
                return;
            }
            let (wide, y, tall) = (s.half as f64 + 0.15, s.y as f64, s.tall as f64);
            for k in 0..4 {
                let t = k as f64 / 3.0;
                let q = p + d * t;
                if (q.x - s.x).abs() < wide && (q.z - s.z).abs() < wide && q.y > y - 0.1 && q.y < y + tall + 0.1 {
                    if best.is_none_or(|b| t < b.0) {
                        best = Some((t, s.who as usize));
                    }
                    break;
                }
            }
        });
        best.map(|b| b.1)
    }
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

/// Walking distances to the player over a square of ground. Computed once and
/// shared by every hunter, however many there are.
pub struct FlowField {
    origin: [i32; 3],
    dist: Vec<u8>,
}

const FN: i32 = 64;
const FH: i32 = 24;

impl Default for FlowField {
    fn default() -> Self {
        FlowField { origin: [0; 3], dist: vec![255; (FN * FN * FH) as usize] }
    }
}

impl FlowField {
    #[inline(always)]
    fn index(x: i32, y: i32, z: i32) -> usize {
        ((y * FN + z) * FN + x) as usize
    }

    pub fn rebuild(&mut self, w: &World, player: DVec3) {
        let c = player.floor().as_ivec3();
        self.origin = [c.x - FN / 2, c.y - FH / 2, c.z - FN / 2];
        self.dist.fill(255);
        let [ox, oy, oz] = self.origin;
        let r = reg();
        let solid = |x: i32, y: i32, z: i32| r.solid(w.get(ox + x, oy + y, oz + z));
        // A walkable cell has floor below and headroom for something tall.
        let open = |x: i32, y: i32, z: i32| !solid(x, y, z) && !solid(x, y + 1, z);
        let mut q = std::collections::VecDeque::new();
        let mut y = FH / 2;
        while y > 1 && !solid(FN / 2, y - 1, FN / 2) {
            y -= 1;
        }
        self.dist[Self::index(FN / 2, y, FN / 2)] = 0;
        q.push_back((FN / 2, y, FN / 2));
        while let Some((x, y, z)) = q.pop_front() {
            let d = self.dist[Self::index(x, y, z)];
            if d >= 60 {
                continue;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if !(0..FN).contains(&nx) || !(0..FN).contains(&nz) {
                    continue;
                }
                // Hunters travel the other way, so they may climb one block or
                // drop up to three to get from there to here.
                for ny in [y, y - 1, y + 1, y + 2, y + 3] {
                    if !(1..FH - 2).contains(&ny) || self.dist[Self::index(nx, ny, nz)] != 255 {
                        continue;
                    }
                    let footing = solid(nx, ny - 1, nz) || crate::mesh::fluid_in(w.get(ox + nx, oy + ny - 1, oz + nz)).is_some();
                    if footing && open(nx, ny, nz) && (ny <= y || !solid(x, ny + 1, z)) {
                        self.dist[Self::index(nx, ny, nz)] = d + 1;
                        q.push_back((nx, ny, nz));
                        break;
                    }
                }
            }
        }
    }

    /// Unit step toward the player, or `None` off the map.
    pub fn toward(&self, p: DVec3) -> Option<DVec3> {
        let [ox, oy, oz] = self.origin;
        let c = p.floor().as_ivec3();
        let (x, z) = (c.x - ox, c.z - oz);
        if !(1..FN - 1).contains(&x) || !(1..FN - 1).contains(&z) {
            return None;
        }
        let at = |x: i32, y: i32, z: i32| if (0..FH).contains(&y) { self.dist[Self::index(x, y, z)] } else { 255 };
        let y = (c.y - oy - 2..=c.y - oy + 1).rev().find(|&y| at(x, y, z) != 255)?;
        let here = at(x, y, z);
        if here <= 1 {
            return None;
        }
        let mut best = (here, DVec3::ZERO);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            for ny in [y, y + 1, y - 1, y - 2, y - 3] {
                let d = at(x + dx, ny, z + dz);
                // Diagonals must not cut through a corner.
                let clear = dx == 0 || dz == 0 || (at(x + dx, y, z) != 255 && at(x, y, z + dz) != 255);
                if d < best.0 && clear {
                    // Aim for the middle of the next cell.
                    let goal = DVec3::new((ox + x + dx) as f64 + 0.5 - p.x, 0.0, (oz + z + dz) as f64 + 0.5 - p.z);
                    best = (d, goal.normalize_or_zero());
                }
            }
        }
        (best.1 != DVec3::ZERO).then_some(best.1)
    }
}

/// Advance everything by one tick, spread over all cores.
pub fn step_all(all: &mut Vec<Creature>, s: &Scene) -> Vec<Deed> {
    let crowd = Crowd::new(all);
    let deeds = if all.len() < 64 {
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
    };
    deeds
}

/// Pick something that belongs here. `light` is the brightest nibble at the spot.
pub fn who_lives_here(b: Biome, y: i32, sky: u16, light: u16, night: bool, water: bool, roll: u32) -> Option<Kind> {
    let r = roll & 0xFF;
    if water {
        return (sky > 3 && y < 0).then_some(Kind::Glimmerfin);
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
            Biome::Duskwood | Biome::Mirefen if r < 90 => Kind::Thornling,
            Biome::Duskwood if r < 130 => Kind::Lanternmoth,
            _ => Kind::Gloam,
        });
    }
    if night {
        return None;
    }
    Some(match b {
        Biome::Sunmead | Biome::Emberfall => if r < 120 { Kind::Mossback } else { Kind::Tuftling },
        Biome::Highlands => if r < 70 { Kind::Mossback } else { Kind::Tuftling },
        Biome::Duskwood => if r < 90 { Kind::Lanternmoth } else { Kind::Mossback },
        Biome::Mirefen | Biome::Beach | Biome::River => Kind::Stiltstrider,
        Biome::Frostfell => Kind::Tuftling,
        _ => return None,
    })
}

/// Seed for a creature born at a place and time.
pub fn birth_seed(p: DVec3, tick: u64) -> u32 {
    mix(p.x as i32, p.y as i32, p.z as i32, tick as u32) | 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

    fn scene<'a>(w: &'a World, player: DVec3, flow: &'a FlowField, tick: u64) -> Scene<'a> {
        Scene { world: w, player, prey: true, flow, night: true, dt: 0.05, tick }
    }

    #[test]
    fn quick_angles_agree_with_exact_ones() {
        for i in 0..4000 {
            let a = (i as f32 / 4000.0 - 0.5) * 6.28;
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
