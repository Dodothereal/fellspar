//! Bell fights run on the simulation clock. The same locked geometry feeds the
//! warning marks, contact tests and save file. A dodge during the wind-up
//! remains a dodge, even if the player crosses a chunk boundary or reloads.

use super::{Creature, DVec3, Deed, Kind, LAND_GRAVITY, Mood, Scene, combat, heading};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, TAU};

const VOLLEY_SPEED: f64 = 18.0;
const SECOND_WAVE: u16 = 15;
const WAVE_CLEARANCE: f64 = 0.58;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Beat {
    Stalk,
    Tell,
    Strike,
    Recover,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Attack {
    Rush,
    Tusk,
    Quills,
    Shards,
    Scissors,
    Toll,
    Hammer,
    Spores,
    Briars,
    Bloom,
    Sundial,
    Sting,
    Pincers,
    Dive,
    Squall,
    Fork,
    Eclipse,
    Undertow,
    Starfall,
    Drift,
    Bellfire,
    Chains,
    Slag,
    Bellows,
    Forge,
}

impl Attack {
    /// Attack-specific advice is also a non-auditory warning.
    pub fn warning(self) -> &'static str {
        use Attack::*;
        match self {
            Rush => "Tusk rush  /  Step sideways",
            Tusk => "Gore  /  Back away",
            Quills => "Briar spray  /  Dodge the thorns",
            Shards => "Glass fan  /  Dodge between shards",
            Scissors => "Shear  /  Leave the cross",
            Toll => "Great toll  /  Jump the wave",
            Hammer => "Clapper fall  /  Leave the circle",
            Spores => "Spore volley  /  Keep moving",
            Briars => "Rootsnare  /  Leave the flowers",
            Bloom => "Petal storm  /  Get close",
            Sundial => "Sun dial  /  Stand between rays",
            Sting => "Sting  /  Cross the beams",
            Pincers => "Pincers  /  Stay in the middle",
            Dive => "Sky dive  /  Step sideways",
            Squall => "Sleet front  /  Jump both waves",
            Fork => "Thunderheads  /  Leave the circles",
            Eclipse => "Eclipse  /  Stand in the gap between rings",
            Undertow => "Undertow  /  Jump the inward wave",
            Starfall => "Starfall  /  Run clear of the comets",
            Drift => "Moon drift  /  Follow the moving gaps",
            Bellfire => "Bellfire  /  Leave the burning circle",
            Chains => "Chain sweep  /  Turn with the arms",
            Slag => "Slag rain  /  Step between the craters",
            Bellows => "Furnace breath  /  Get behind the grate",
            Forge => "Twin hammers  /  Stay in the middle",
        }
    }

    /// Ticks spent telegraphing, attacking, and vulnerable after a move.
    fn timing(self) -> (u16, u16, u16) {
        use Attack::*;
        match self {
            Rush => (18, 12, 31),
            Tusk => (16, 5, 17),
            Quills => (18, 8, 24),
            Shards => (17, 7, 16),
            Scissors => (21, 5, 22),
            Toll => (19, 34, 24),
            Hammer => (18, 6, 25),
            Spores => (20, 15, 23),
            Briars => (22, 16, 16),
            Bloom => (31, 7, 30),
            Sundial => (24, 9, 17),
            Sting => (16, 10, 20),
            Pincers => (18, 8, 24),
            Dive => (21, 13, 36),
            Squall => (21, 43, 26),
            Fork => (19, 10, 21),
            Eclipse => (32, 9, 30),
            Undertow => (22, 31, 32),
            Starfall => (24, 10, 21),
            Drift => (24, 24, 25),
            Bellfire => (23, 7, 22),
            Chains => (25, 40, 30),
            Slag => (22, 12, 21),
            Bellows => (24, 21, 28),
            Forge => (22, 9, 25),
        }
    }

    pub fn is_wave(self) -> bool {
        matches!(self, Self::Toll | Self::Squall | Self::Undertow)
    }

    pub fn is_charge(self) -> bool {
        matches!(self, Self::Rush | Self::Dive)
    }

    pub fn is_volley(self) -> bool {
        matches!(self, Self::Quills | Self::Shards | Self::Spores)
    }
}

/// A band with round end caps or an annulus. Radii describe the safe boundary
/// for the centre of the traveller's feet. Y is the surface of the court.
#[derive(Clone, Copy, Debug)]
pub enum Mark {
    Line { a: DVec3, b: DVec3, half: f64 },
    Ring { at: DVec3, inner: f64, outer: f64 },
}

impl Mark {
    pub fn contains(self, point: DVec3) -> bool {
        match self {
            Mark::Line { a, b, half } => {
                let d = b - a;
                let t = ((point - a).dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0);
                (point - a - d * t).with_y(0.0).length_squared() <= half * half
            }
            Mark::Ring { at, inner, outer } => {
                let d = (point - at).with_y(0.0).length_squared();
                (inner * inner..=outer * outer).contains(&d)
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Duel {
    pub home: DVec3,
    /// Only a keeper called by an actual court earns a journal seal.
    pub bound: bool,
    pub encore: bool,
    pub beat: Beat,
    pub attack: Attack,
    /// Both positions are locked when the tell starts.
    origin: DVec3,
    target: DVec3,
    direction: DVec3,
    index: u32,
    age: u16,
    duration: u16,
    /// One bit per wave. A runner can still be alongside the first one
    /// when the next one leaves the keeper.
    hits: u8,
    enraged: bool,
    rage_ticks: u16,
}

impl Kind {
    pub fn crest(self) -> Option<u16> {
        use crate::block::id;
        Some(match self {
            Self::Thornback => id::THORN_CREST,
            Self::Glasswing => id::GLASS_CREST,
            Self::Bellkeeper => id::CHIME_CREST,
            Self::Elderbloom => id::BLOOM_CREST,
            Self::Sunspindle => id::SUN_CREST,
            Self::Stormcrown => id::STORM_CREST,
            Self::Moonwake => id::MOON_CREST,
            Self::Kilnheart => id::KILN_CREST,
            _ => return None,
        })
    }

    pub fn keeper(self) -> bool {
        self.crest().is_some()
    }

    pub fn sovereign(self) -> bool {
        matches!(self, Self::Elderbloom | Self::Sunspindle | Self::Stormcrown | Self::Moonwake | Self::Kilnheart)
    }
}

fn spun(v: DVec3, angle: f64) -> DVec3 {
    let (sin, cos) = angle.sin_cos();
    DVec3::new(v.x * cos - v.z * sin, 0.0, v.x * sin + v.z * cos)
}

impl Duel {
    pub(super) fn new(kind: Kind, home: DVec3) -> Option<Self> {
        if !kind.keeper() { return None; }
        Some(Self {
            home,
            bound: false,
            encore: false,
            beat: Beat::Stalk,
            attack: Self::pattern(kind, 0, false),
            origin: home,
            target: home,
            direction: DVec3::X,
            index: 0,
            age: 0,
            duration: 24,
            hits: 0,
            enraged: false,
            rage_ticks: 0,
        })
    }

    fn pattern(kind: Kind, index: u32, fierce: bool) -> Attack {
        use Attack::*;
        let cycle: &[Attack] = match (kind, fierce) {
            (Kind::Thornback, false) => &[Rush, Tusk, Rush],
            (Kind::Thornback, true) => &[Rush, Rush, Tusk, Rush],
            (Kind::Glasswing, false) => &[Shards, Scissors],
            (Kind::Glasswing, true) => &[Scissors, Shards, Shards],
            (Kind::Bellkeeper, false) => &[Toll, Hammer, Hammer],
            (Kind::Bellkeeper, true) => &[Hammer, Toll, Hammer, Toll],
            (Kind::Elderbloom, false) => &[Briars, Spores, Bloom, Spores],
            (Kind::Elderbloom, true) => &[Bloom, Briars, Spores, Briars],
            (Kind::Sunspindle, false) => &[Sundial, Sting, Pincers],
            (Kind::Sunspindle, true) => &[Pincers, Sundial, Sting, Sundial],
            (Kind::Stormcrown, false) => &[Dive, Fork, Squall],
            (Kind::Stormcrown, true) => &[Squall, Dive, Fork, Dive],
            (Kind::Moonwake, false) => &[Drift, Undertow, Eclipse, Starfall],
            (Kind::Moonwake, true) => &[Starfall, Eclipse, Drift, Starfall, Undertow],
            (Kind::Kilnheart, false) => &[Slag, Chains, Forge, Bellows],
            (Kind::Kilnheart, true) => &[Bellows, Forge, Slag, Chains, Slag],
            _ => unreachable!("only keepers have a duel"),
        };
        cycle[index as usize % cycle.len()]
    }

    /// Guarding during a tell makes dodging a useful investment. Even a
    /// glancing arrow can finish a fight, and the long opening after a
    /// charge rewards a player who stays within reach.
    pub(super) fn damage_multiplier(&self) -> f32 {
        if !self.bound { return 1.0; }
        match self.beat {
            Beat::Stalk => 0.45,
            Beat::Tell => 0.25,
            Beat::Strike => 0.20,
            Beat::Recover => 1.35,
        }
    }

    pub fn fury(&self) -> f32 {
        (self.rage_ticks as f32 / 12.0).min(1.0)
    }

    pub fn windup(&self, alpha: f32) -> f32 {
        if self.beat == Beat::Tell { self.fraction(alpha) } else { 0.0 }
    }

    pub fn fraction(&self, alpha: f32) -> f32 {
        ((self.age as f32 + alpha) / self.duration.max(1) as f32).clamp(0.0, 1.0)
    }

    /// Do not change the pattern, spacing or number of blows in an attack
    /// already on the ground when the keeper loses its last half-heart.
    fn fierce(&self) -> bool {
        self.enraged || self.encore
    }

    fn begin(&mut self, beat: Beat, duration: u16) {
        self.beat = beat;
        self.age = 0;
        self.duration = duration;
        self.hits = 0;
    }

    fn advance(&mut self, c: &mut Creature, s: &Scene, deeds: &mut Vec<Deed>) {
        match self.beat {
            Beat::Stalk => {
                self.enraged |= c.health <= c.kind.traits().health * if self.encore { 0.75 } else { 0.5 };
                let floor = self.home.y;
                self.origin = c.pos.with_y(floor);
                self.target = s.player.with_y(floor);
                self.direction = (self.target - self.origin).normalize_or(heading(c.yaw));
                self.attack = Self::pattern(c.kind, self.index, self.fierce());
                // Keep an archer on the gallery under pressure. A keeper at
                // the edge of its own floor cannot start an outward charge.
                let distance = self.origin.distance(self.target);
                // Reserve Bellfire for high galleries and dugouts. A
                // normal jump still gets the keeper's usual pattern.
                if !(-0.9..=3.5).contains(&(s.player.y - floor)) {
                    self.attack = Attack::Bellfire;
                } else if distance > 14.0 || (self.attack.is_charge() && self.charge_length() < 1.0) {
                    self.attack = match c.kind {
                        Kind::Thornback => Attack::Quills,
                        Kind::Glasswing => Attack::Shards,
                        Kind::Bellkeeper => Attack::Hammer,
                        Kind::Elderbloom => Attack::Briars,
                        Kind::Sunspindle => Attack::Sting,
                        Kind::Moonwake => Attack::Starfall,
                        Kind::Kilnheart => Attack::Slag,
                        _ => Attack::Fork,
                    };
                } else if self.attack == Attack::Tusk && distance > 4.5 {
                    self.attack = Attack::Quills;
                }
                // The fan's floor marks use the horizontal direction above.
                // Lock elevation too so moving during the tell can dodge it.
                if self.attack == Attack::Bellfire || self.attack.is_volley() {
                    self.target = s.player;
                }
                let lead = self.attack.timing().0;
                self.begin(Beat::Tell, lead - if self.encore { 3 } else { 0 });
                deeds.push(Deed::Voice { kind: c.kind, at: c.pos });
            }
            Beat::Tell => {
                self.begin(Beat::Strike, self.attack.timing().1);
                c.attack_age = 0.0;
                if !self.attack.is_volley() && !self.attack.is_charge() {
                    let at = if matches!(self.attack, Attack::Briars | Attack::Hammer | Attack::Fork | Attack::Scissors | Attack::Starfall | Attack::Bellfire | Attack::Slag) {
                        self.target
                    } else { self.origin };
                    deeds.push(Deed::VigilStrike { attack: self.attack, at });
                }
            }
            Beat::Strike => {
                self.index = self.index.wrapping_add(1);
                let rest = self.attack.timing().2;
                self.begin(Beat::Recover, if self.encore { rest * 3 / 4 } else { rest });
                if self.attack.is_charge() {
                    deeds.push(Deed::Slam { at: c.pos });
                }
            }
            Beat::Recover => {
                let pace = if self.fierce() { 10 } else { 17 };
                self.begin(Beat::Stalk, pace);
            }
        }
    }

    fn spread(&self) -> (i32, f64) {
        match self.attack {
            Attack::Quills => (if self.fierce() { 2 } else { 1 }, 0.24),
            Attack::Shards => (if self.fierce() { 3 } else { 2 }, 0.31),
            _ => (if self.fierce() { 2 } else { 1 }, 0.43),
        }
    }

    fn volley_range(&self) -> f64 {
        (self.target - self.origin).with_y(0.0).length()
    }

    fn volley_lift(&self, from: DVec3, dt: f64) -> f64 {
        // fly applies gravity, then drag, then moves. After n ticks an
        // initial velocity contributes dt * (q + q² + ... + qⁿ) times
        // itself to displacement. Invert that sum for the locked range.
        let q = 1.0 - combat::PROJECTILE_DRAG * dt;
        let travel = (self.volley_range() / VOLLEY_SPEED).max(0.1);
        let ticks = (1.0 - travel * combat::PROJECTILE_DRAG / q).ln() / q.ln();
        let terminal = combat::PROJECTILE_GRAVITY * q / combat::PROJECTILE_DRAG;
        let drop = terminal * (ticks * dt - travel);
        (self.target.y + 1.0 - from.y + drop) / travel
    }

    /// The line ends at the far edge of the available fighting floor,
    /// regardless of where the keeper starts a run.
    fn charge_length(&self) -> f64 {
        let r: f64 = if self.attack == Attack::Dive { 8.0 } else { 6.0 };
        let v = self.origin - self.home;
        let b = v.dot(self.direction);
        ((b * b + r * r - v.length_squared()).max(0.0).sqrt() - b).max(0.0)
    }

    fn double_wave(&self) -> bool {
        self.attack == Attack::Squall || (self.attack == Attack::Toll && self.fierce())
    }

    /// None draws the stationary preview. Live rings and the jump cue
    /// share the same width, travel and delay between crests.
    fn wave_rings(&self, tick: Option<f64>) -> impl Iterator<Item = Mark> {
        (0..=u8::from(self.double_wave())).filter_map(move |i| {
            let radius = if self.attack == Attack::Undertow {
                15.6 - tick.unwrap_or(0.0).min(30.0) * 0.5
            } else if let Some(t) = tick {
                let elapsed = t - f64::from(i) * f64::from(SECOND_WAVE);
                if elapsed < 0.0 { return None; }
                0.6 + elapsed * 0.5
            } else {
                1.6 + f64::from(i) * 1.8
            };
            Some(Mark::Ring { at: self.origin, inner: radius - 0.52, outer: radius + 0.52 })
        })
    }

    /// A short, colour-independent warning for danger below the camera.
    pub fn evade(&self, p: DVec3) -> Option<&'static str> {
        if self.attack.is_wave() {
            if !(-0.9..=WAVE_CLEARANCE).contains(&(p.y - self.home.y)) { return None; }
            // Count down through the end of Tell. Look five ticks ahead
            // for the first damaging edge, including a crest born underfoot.
            let (next, duration) = match self.beat {
                Beat::Tell => (i32::from(self.age) - i32::from(self.duration), self.attack.timing().1),
                Beat::Strike => (i32::from(self.age), self.duration),
                _ => return None,
            };
            let last = (next + 5).min(i32::from(duration) - 1);
            let imminent = (next.max(0)..=last).any(|tick| {
                self.wave_rings(Some(f64::from(tick))).enumerate()
                    .any(|(i, ring)| self.hits & (1 << i) == 0 && ring.contains(p))
            });
            return imminent.then_some("Jump");
        }
        if self.beat != Beat::Tell { return None; }
        if self.attack == Attack::Bellfire && (p.y - self.target.y).abs() > 2.5 { return None; }
        let mut danger = false;
        self.marks(0.0, |m| danger |= m.contains(p));
        danger.then_some(match self.attack {
            Attack::Rush | Attack::Dive | Attack::Sting => "Sidestep",
            Attack::Bloom => "Move closer",
            Attack::Tusk => "Back away",
            Attack::Drift => "Sidestep",
            Attack::Chains => "Turn",
            Attack::Bellows => "Get behind",
            Attack::Forge => "Move inward",
            Attack::Eclipse if (p - self.origin).with_y(0.0).length() < self.halo() => "Back away",
            Attack::Eclipse => "Move closer",
            _ => "Dodge",
        })
    }

    // Put the safe lane within a short sprint of the locked position.
    // Aim inside when the traveller is far away, outside for melee.
    fn halo(&self) -> f64 {
        let reach = self.origin.distance(self.target);
        if reach < 5.0 { reach + 3.5 } else { (reach - 3.5).max(3.0) }
    }

    pub fn marks(&self, alpha: f32, mut emit: impl FnMut(Mark)) {
        if !matches!(self.beat, Beat::Tell | Beat::Strike) { return; }
        let start = self.origin;
        let end = self.target;
        let dir = self.direction;
        let side = spun(dir, FRAC_PI_2);
        let fierce = self.fierce();
        let live = self.beat == Beat::Strike;
        let disc = |at, outer| Mark::Ring { at, inner: 0.0, outer };
        let line = |a, b, half| Mark::Line { a, b, half };
        use Attack::*;
        match self.attack {
            Rush | Dive => emit(line(start, start + dir * self.charge_length(), if self.attack == Dive { 1.9 } else { 1.25 })),
            Tusk => emit(disc(start + dir * 1.45, if fierce { 2.8 } else { 2.25 })),
            Bellfire => emit(disc(end, if fierce { 2.5 } else { 2.1 })),
            Chains => {
                let sign = if self.index.is_multiple_of(2) { -1.0 } else { 1.0 };
                let sweep = if live { self.fraction(alpha) as f64 * FRAC_PI_2 } else { 0.0 };
                let n = if fierce { 4 } else { 3 };
                for i in 0..n {
                    let arm = spun(dir, sign * sweep + TAU * i as f64 / n as f64);
                    emit(line(start + arm * 1.6, start + arm * 11.0, 0.64));
                }
            }
            Slag => {
                emit(disc(end, 2.15));
                // Leave alternate openings in two offset arcs.
                for i in 0..if fierce { 8 } else { 5 } {
                    let ring = if i % 2 == 0 { 4.4 } else { 6.8 };
                    emit(disc(end + spun(dir, i as f64 * 2.4) * ring, 1.65));
                }
            }
            Bellows => {
                let width = if fierce { 3 } else { 2 };
                for i in -width..=width {
                    let jet = spun(dir, 0.32 * i as f64);
                    emit(line(start + jet, start + jet * 12.0, 1.06));
                }
            }
            Forge => {
                for side in [side, -side] {
                    let at = start + side * 3.65 + dir * 2.5;
                    emit(line(at, at + dir * 5.2, if fierce { 2.55 } else { 2.15 }));
                }
                if fierce { emit(disc(start - dir * 2.7, 2.4)); }
            }
            Quills | Shards | Spores => {
                let (n, spread) = self.spread();
                let range = self.volley_range().max(12.0);
                let half_step = if live && self.attack == Spores { 0.5 } else { 0.0 };
                for i in -n..=n {
                    let ray = spun(dir, (i as f64 + half_step) * spread);
                    emit(line(start, start + ray * range, combat::PLAYER_HIT_RADIUS));
                }
            }
            Scissors => {
                for a in [-0.62, 0.62] {
                    let axis = spun(dir, a) * 5.7;
                    emit(line(end - axis, end + axis, if fierce { 1.1 } else { 0.78 }));
                }
            }
            Eclipse => {
                let r = self.halo();
                let gap = if fierce { 1.15 } else { 1.65 };
                emit(disc(start, r - gap));
                emit(Mark::Ring { at: start, inner: r + gap, outer: 16.0 });
            }
            Undertow | Toll | Squall => {
                self.wave_rings(live.then_some(self.age as f64 + alpha as f64)).for_each(emit);
            }
            Drift => {
                // Three oblique tides advance together. Each opening is wider
                // than a body and moves slower than an ordinary walking pace.
                let sign = if self.index.is_multiple_of(2) { 1.0 } else { -1.0 };
                let tangent = spun(dir, sign * 0.57);
                let travel = if live { 3.7 * self.fraction(alpha) as f64 } else { 0.0 };
                let normal = spun(tangent, sign * FRAC_PI_2);
                for i in -2..=2 {
                    let center = end + normal * (5.0 * i as f64 + travel);
                    emit(line(center - tangent * 14.0, center + tangent * 14.0, if fierce { 1.2 } else { 0.9 }));
                }
            }
            Starfall => {
                emit(disc(end, 2.1));
                for i in -2..=2 {
                    if i != 0 {
                        emit(disc(end + side * (i as f64 * 3.6), 1.6));
                    }
                }
                if fierce {
                    for i in [-1.0, 1.0] { emit(disc(end + dir * (i * 5.2), 1.8)); }
                }
            }
            Hammer => {
                emit(disc(end, if fierce { 2.45 } else { 2.05 }));
                if fierce { emit(disc(start, 2.0)); }
            }
            Briars | Fork => {
                let forks = self.attack == Fork;
                let n = if fierce { 5 } else { 3 };
                emit(disc(end, if forks { 1.9 } else { 2.2 }));
                for i in 0..n {
                    let axis = spun(dir, TAU * i as f64 / n as f64 + if forks { 0.6 } else { 0.0 });
                    emit(disc(end + axis * 4.6, if forks { 1.75 } else { 1.55 }));
                }
            }
            Bloom => emit(Mark::Ring { at: start, inner: if fierce { 3.8 } else { 4.7 }, outer: 14.5 }),
            Sundial => {
                let n = if fierce { 9 } else { 6 };
                for i in 0..n {
                    emit(line(start, start + spun(dir, TAU * i as f64 / n as f64) * 15.0, 0.74));
                }
            }
            Sting => {
                emit(line(start, start + dir * end.distance(start).max(17.0), 1.0));
                if fierce {
                    emit(line(end - side * 4.0, end + side * 4.0, 0.85));
                }
            }
            Pincers => {
                for offset in [-1.0, 1.0] {
                    let k = side * offset;
                    emit(line(start + k * 2.2, start + k * 2.2 + dir * 10.0, 1.28));
                }
            }
        }
    }

    fn attack(&mut self, c: &mut Creature, s: &Scene, deeds: &mut Vec<Deed>) {
        if self.beat != Beat::Strike { return; }
        if self.attack.is_volley() {
            if self.age == 0 || (self.attack == Attack::Spores && self.age == 10) {
                let from = c.pos + DVec3::Y * c.kind.traits().body.height * 0.64;
                let (n, spread) = self.spread();
                let vy = self.volley_lift(from, s.dt);
                for i in -n..=n {
                    let angle = (i as f64 + if self.age == 0 { 0.0 } else { 0.5 }) * spread;
                    let vel = (spun(self.direction, angle) * VOLLEY_SPEED).with_y(vy);
                    deeds.push(Deed::Volley { kind: c.kind, from, vel });
                }
            }
            return;
        }
        // Each blow lands at most once, even across a save/load boundary.
        let wave = self.attack.is_wave();
        if self.age == SECOND_WAVE && self.double_wave() {
            deeds.push(Deed::VigilStrike { attack: self.attack, at: self.origin });
        }
        if (!wave && self.hits != 0) || !s.prey { return; }
        let high = self.attack == Attack::Bellfire;
        let in_reach = if high {
            (s.player.y - self.target.y).abs() <= 2.5
        } else {
            let ceiling = if wave { WAVE_CLEARANCE } else { 3.5 };
            (-0.9..=ceiling).contains(&(s.player.y - self.home.y))
        };
        if !in_reach { return; }
        let mut hits = 0;
        if self.attack.is_charge() {
            let at = c.pos.with_y(self.home.y);
            let half = if self.attack == Attack::Dive { 1.9 } else { 1.25 };
            let swept = Mark::Line { a: c.last.with_y(at.y), b: at, half };
            hits = u8::from(swept.contains(s.player));
        } else {
            let mut bit = 1;
            self.marks(0.0, |mark| {
                if mark.contains(s.player) { hits |= bit; }
                if wave { bit <<= 1; }
            });
        }
        let source = c.pos + DVec3::Y * c.kind.traits().body.height.min(2.4) * 0.65;
        if hits & !self.hits == 0 { return; }
        // Falling attacks can reach an archer looking over a parapet.
        // Full cover must still block both lines of sight.
        let overhead = matches!(self.attack, Attack::Bellfire | Attack::Starfall | Attack::Fork | Attack::Slag);
        let exposed = combat::can_strike(s.world, source, s.player + DVec3::Y * 0.9)
            || (overhead && combat::can_strike(s.world, c.pos + DVec3::Y * c.kind.traits().body.height * 0.9,
                s.player + DVec3::Y * 1.6));
        if exposed {
            self.hits |= hits;
            let scale = if self.encore { 1.35 } else if self.enraged { 1.13 } else { 1.0 };
            deeds.push(Deed::Strike { at: c.pos, power: c.kind.traits().power * scale });
        }
    }
}

impl Creature {
    pub(super) fn duel(&mut self, s: &Scene, buf: &mut Vec<(DVec3, DVec3)>, deeds: &mut Vec<Deed>) {
        let mut d = self.vigil.take().expect("only keepers enter a duel");
        let body = self.kind.traits().body;
        let towards = (s.player - self.pos).with_y(0.0);
        let direction = towards.normalize_or(heading(self.yaw));
        let in_reach = s.player.distance_squared(d.home) < 27.0 * 27.0;
        // A Shape player can stage an entire fight at a bell. Ordinary
        // console-spawned models stay at rest in Shape, like other animals.
        let engaged = (d.bound || s.prey) && in_reach;
        let mut pace = DVec3::ZERO;
        let mut lift = 0.0;
        if engaged {
            self.mood = Mood::Hunt;
            if d.age >= d.duration {
                d.advance(self, s, deeds);
            }
            if d.fierce() {
                d.rage_ticks = d.rage_ticks.saturating_add(1);
            }
            let speed = self.kind.traits().speed;
            let turn = if d.index.is_multiple_of(2) { 1.0 } else { -1.0 };
            if d.beat == Beat::Stalk {
                let approach = direction * (towards.length() - body.half - 1.3).clamp(-1.0, 1.0);
                pace = match self.kind {
                    Kind::Glasswing => spun(direction, turn * FRAC_PI_2) * 0.95
                        + direction * (towards.length() - 6.0).clamp(-0.45, 0.45),
                    Kind::Stormcrown => spun(direction, turn * 1.15),
                    Kind::Moonwake => {
                        let inward = (d.home - self.pos).with_y(0.0).clamp_length_max(1.0);
                        spun(direction, turn * FRAC_PI_2) * 0.75 + inward * 0.52
                    }
                    Kind::Elderbloom => (d.home - self.pos).with_y(0.0).clamp_length_max(1.0),
                    Kind::Sunspindle => spun(approach, turn * 0.64),
                    Kind::Kilnheart => spun(approach, turn * 0.4) - (self.pos - d.home).with_y(0.0) * 0.09,
                    _ => approach,
                } * speed;
            }
            if d.beat == Beat::Strike && d.attack.is_charge() {
                let distance = d.charge_length();
                pace = d.direction * (distance / (s.dt * f64::from(d.duration)));
            }
            if self.kind == Kind::Moonwake {
                lift = match d.beat {
                    Beat::Tell => 1.8 + 1.2 * d.fraction(0.0) as f64,
                    Beat::Strike => 1.5 * (1.0 - d.fraction(0.0) as f64),
                    Beat::Recover => 0.10,
                    Beat::Stalk => 1.7 + 0.42 * (self.age as f64 * 1.8).sin(),
                };
            } else if self.kind == Kind::Stormcrown {
                lift = match (d.beat, d.attack) {
                    (Beat::Tell, Attack::Dive) => 2.4,
                    (Beat::Strike, Attack::Dive) => 2.4 * (1.0 - d.fraction(0.0) as f64).powi(3),
                    (Beat::Recover, _) => 0.0,
                    _ => 1.15 + 0.34 * (self.age as f64 * 3.2).sin(),
                };
            } else if self.kind == Kind::Glasswing && d.beat == Beat::Stalk && d.age == 1 && self.contact.floor {
                self.vel.y = 5.6;
            }
            let face = if matches!(d.beat, Beat::Tell | Beat::Strike) { d.direction } else { direction };
            self.face(face, s.dt);
        } else {
            self.mood = Mood::Idle;
            d.begin(Beat::Stalk, 24);
        }

        // Stay inside the paved ring even if a player draws the fight toward
        // a staircase, and still sweep the real terrain for edits and walls.
        let leash = if self.kind == Kind::Moonwake { 4.0 } else if self.kind.sovereign() { 8.0 } else { 6.0 };
        let offset = (self.pos - d.home).with_y(0.0);
        let desired = (offset + pace * s.dt).clamp_length_max(leash);
        self.vel = ((desired - offset) / s.dt).with_y(if self.kind.traits().flies {
            ((d.home.y + lift - self.pos.y) * 8.0).clamp(-12.0, 8.0)
        } else { (self.vel.y - LAND_GRAVITY * s.dt).max(-60.0) });
        let (p, contact) = body.slide(s.world, self.pos, self.vel * s.dt, self.contact.floor, buf);
        self.stride += (p - self.pos).with_y(0.0).length() as f32;
        self.settle(p, contact, s.dt);
        if engaged {
            d.attack(self, s, deeds);
            d.age = d.age.saturating_add(1);
        }
        self.vigil = Some(d);
    }
}

#[cfg(test)]
mod tests;
