//! A siege belongs to its dimension. Its clock pauses with the terrain,
//! including on the very first frame after a checkpoint or a crossing.
//! Only guards bearing this encounter's flag count toward a wave.

use super::*;

const GATES: [(i32, i32); 8] = [
    (-9, 0), (-6, -6), (0, -9), (6, -6), (9, 0), (6, 6), (0, 9), (-6, 6),
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Siege {
    pub home: DVec3,
    pub ticks: u32,
    pub encore: bool,
    /// 1..=3 are guard waves. Round 4 is the duel.
    pub round: u8,
    /// Non-zero during the intermission before the next round.
    pub wait: u16,
}

impl Siege {
    pub(super) fn new(home: DVec3, encore: bool) -> Self {
        Self { home, ticks: 0, encore, round: 1, wait: 50 }
    }

    fn enemies(&self) -> &'static [Kind] {
        use Kind::*;
        match (self.round, self.encore) {
            (1, false) => &[Cinderhound, Cinderhound],
            (1, true) => &[Cinderhound, Shardback, Cinderhound],
            (2, false) => &[Thornling, Shardback, Thornling],
            (2, true) => &[Thornling, Shardback, Thornling, Shardback],
            (3, false) => &[Cinderhound, Gloam, Shardback, Thornling],
            (3, true) => &[Cinderhound, Gloam, Shardback, Thornling, Cinderhound],
            _ => &[],
        }
    }

    /// The entrances rotate between rounds. HUD beacons use the exact same
    /// offsets as the formation, independent of the order of world updates.
    pub fn gates(&self) -> impl Iterator<Item = (DVec3, Kind)> + '_ {
        let party = self.enemies();
        party.iter().enumerate().map(move |(i, &kind)| {
            let at = (i * GATES.len() / party.len() + self.round as usize) % GATES.len();
            (self.gate(at, 1.0), kind)
        })
    }

    fn gate(&self, n: usize, scale: f64) -> DVec3 {
        let (x, z) = GATES[n];
        self.home + (DVec3::new(x as f64, 0.0, z as f64) * scale).round()
    }

    fn ready(&self, w: &World) -> bool {
        let x = self.home.x.floor() as i32;
        let z = self.home.z.floor() as i32;
        [-11, 11].into_iter().all(|i| [-11, 11].into_iter().all(|j| w.ready(x + i, z + j)))
    }

    /// Try the marked gates first, then spare entrances and two inner
    /// circles. Keep alternatives for earlier guards. A Thornling fits
    /// through a one-block gap that a Shardback cannot use.
    fn formation(&self, s: &Sim) -> Option<Vec<Creature>> {
        // At most five guards. Cache terrain and occupant checks once
        // per candidate so a cramped portable court stays cheap to solve.
        fn reserve(options: &[Vec<DVec3>], places: &mut Vec<DVec3>) -> bool {
            let Some((next, rest)) = options.split_first() else { return true };
            for &at in next {
                if places.iter().any(|p| p.distance_squared(at) <= 3.0) { continue; }
                places.push(at);
                if reserve(rest, places) { return true; }
                places.pop();
            }
            false
        }

        let mut options = Vec::new();
        for (preferred, kind) in self.gates() {
            let body = kind.traits().body;
            let spare = [1.0, 0.62, 0.31].into_iter()
                .flat_map(|scale| (0..GATES.len()).map(move |i| self.gate(i, scale)))
                .filter(|&p| p != preferred);
            let entrances: Vec<_> = std::iter::once(preferred).chain(spare).filter(|&at| {
                at.distance_squared(s.player.pos) > 3.2 * 3.2
                    && s.creatures.iter().all(|c| !c.kind.is_living() || c.dead
                        || !body.overlaps_at(at, &[c.kind.traits().body.bounds(c.pos)]))
                    && body.has_floor(&s.world, at) && !body.stuck(&s.world, at)
                    && body.fluid(&s.world, at).is_none()
            }).collect();
            if entrances.is_empty() { return None; }
            options.push(entrances);
        }

        let mut places = Vec::with_capacity(options.len());
        if !reserve(&options, &mut places) { return None; }
        let mut group = Vec::with_capacity(places.len());
        for (&kind, pos) in self.enemies().iter().zip(places) {
            let mut c = Creature::new(kind, pos, birth_seed(pos, s.tick));
            let to = s.player.pos - pos;
            c.yaw = to.x.atan2(-to.z) as f32;
            c.last_yaw = c.yaw;
            c.raider = true;
            c.contact.floor = true;
            c.mood = crate::creature::Mood::Hunt;
            c.cooldown = 0.72;
            group.push(c);
        }
        Some(group)
    }
}

impl Sim {
    /// Use the same readiness check for the clock and the combatants.
    /// The player may be one column beyond the gates when a save resumes.
    pub(crate) fn siege_loading(&self) -> bool {
        self.siege.is_some_and(|b| {
            let at = self.player.pos.floor().as_ivec3();
            !self.world.ready(at.x, at.z) || !b.ready(&self.world)
        })
    }

    pub fn raiders(&self) -> impl Iterator<Item = &Creature> {
        self.creatures.iter().filter(|c| c.raider && !c.dead)
    }

    pub(super) fn advance_siege(&mut self) {
        let mut battle = self.siege.unwrap();
        if self.player.dead || self.player.pos.distance_squared(battle.home) > 26.0 * 26.0 {
            self.abandon_court();
            if !self.player.dead && (battle.round < 4 || battle.wait > 0) {
                self.events.push(Event::Say("You left the Ironworks. Ring the bell to try again."));
            }
            return;
        }
        if self.siege_loading() { return; }
        battle.ticks = battle.ticks.saturating_add(1);
        if battle.wait > 0 {
            battle.wait -= 1;
            if battle.wait == 0 {
                if battle.round == 4 {
                    let body = Kind::Kilnheart.traits().body;
                    if body.stuck(&self.world, battle.home) || !body.has_floor(&self.world, battle.home)
                        || body.fluid(&self.world, battle.home).is_some()
                    {
                        self.abandon_court();
                        self.events.push(Event::Say("Kilnheart needs a dry floor. Clear the central grate and ring again."));
                        return;
                    }
                    if self.player.pos.distance_squared(battle.home) < (body.half + 0.75).powi(2)
                        || body.overlaps_at(battle.home, &[self.player.body().bounds(self.player.pos)])
                    {
                        self.events.push(Event::Say("Step off the central grate to let Kilnheart rise."));
                        battle.wait = 20;
                    } else {
                        self.raise_keeper(Kind::Kilnheart, battle.home, battle.encore);
                    }
                } else if let Some(guards) = battle.formation(self) {
                    for guard in guards {
                        self.events.push(Event::Slam { at: guard.pos });
                        self.creatures.push(guard);
                    }
                } else {
                    self.abandon_court();
                    self.events.push(Event::Say("The gates are blocked. Clear the floor or try a roomier arena."));
                    return;
                }
            }
        } else if battle.round < 4 {
            // A guard lost to a player-dug pit cannot lock the encounter.
            self.creatures.retain(|c| !c.raider || (c.pos.y >= battle.home.y - 5.0
                && c.pos.distance_squared(battle.home) < 32.0 * 32.0));
            if self.raiders().next().is_none() {
                self.creatures.retain(|c| c.volley != Some(Kind::Kilnheart));
                battle.round += 1;
                battle.wait = if battle.encore { 35 } else { 60 };
                self.events.push(Event::Chime { at: battle.home.floor().as_ivec3().into(),
                    note: battle.round * 4 + 3, wood: id::COPPER_PLATE });
            }
        } else if self.keeper().is_none() {
            self.siege = None;
            return;
        }
        self.siege = Some(battle);
    }
}

#[cfg(test)]
mod tests;
