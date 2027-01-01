//! Permanent seals travel with the player. A climb, a melody or a fight
//! belongs to one site in one dimension and sleeps with its terrain.

mod playhouse;
pub use playhouse::Trial;
mod siege;
pub use siege::Siege;

use super::*;
use crate::worldgen::ruins::{Ruin, Site, court_at};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    victories: [u16; Ruin::ADVENTURES.len()],
    encores: u16,
    caches: u16,
    /// Selection for a player-built bell, independent of the atlas flag.
    pub rehearsal: Option<Ruin>,
    pub climb_best: Option<u32>,
    pub siege_best: Option<u32>,
    pub arrows: u8,
}

impl Journal {
    fn slot(kind: Ruin) -> Option<usize> {
        Ruin::ADVENTURES.iter().position(|&k| k == kind)
    }

    pub fn wins(&self, kind: Ruin) -> u16 {
        Self::slot(kind).map_or(0, |i| self.victories[i])
    }

    pub fn cleared(&self, kind: Ruin) -> bool {
        self.wins(kind) != 0
    }

    /// The journal and the physical bell always point to the same next fight.
    pub fn prerequisite(&self, kind: Ruin) -> Option<Ruin> {
        if kind == Ruin::StarfallPalace {
            Ruin::COURTS[..6].iter().copied().find(|&r| !self.cleared(r))
        } else {
            kind.prerequisite().filter(|&r| !self.cleared(r))
        }
    }

    pub fn encore(&self, kind: Ruin) -> bool {
        Self::slot(kind).is_some_and(|i| self.encores & (1 << i) != 0)
    }

    pub fn found(&self, kind: Ruin) -> bool {
        Self::slot(kind).is_some_and(|i| self.caches & (1 << i) != 0)
    }

    pub fn cache_count(&self) -> u32 {
        (self.caches & 63).count_ones()
    }

    pub fn mastered(&self) -> bool {
        self.encores & 63 == 63
    }

    fn complete(&mut self, kind: Ruin, encore: bool) {
        if let Some(i) = Self::slot(kind) {
            self.victories[i] = self.victories[i].saturating_add(1);
            if encore { self.encores |= 1 << i; }
        }
    }

    pub(super) fn victory(&mut self, c: &Creature) {
        if let Some(d) = c.vigil.as_ref().filter(|d| d.bound)
            && let Some(kind) = Ruin::ADVENTURES.into_iter().find(|r| r.keeper() == Some(c.kind))
        {
            self.complete(kind, d.encore);
        }
    }
}

fn middle(p: Pos) -> DVec3 {
    DVec3::new(p.0 as f64 + 0.5, p.1 as f64, p.2 as f64 + 0.5)
}

impl Sim {
    pub fn keeper(&self) -> Option<&Creature> {
        self.creatures.iter().find(|c| !c.dead && c.vigil.as_ref().is_some_and(|d| d.bound))
    }

    /// A mounted player's position belongs to the vehicle. Do not start a
    /// second landing at home while the simulation is streaming the cockpit.
    pub fn safe_to_recall(&self) -> bool {
        !self.player.dead && self.fleet.current().is_none() && self.keeper().is_none()
            && self.trial.is_none() && self.siege.is_none() && !self.landing && !self.check_landing
    }

    pub fn recall(&mut self) -> bool {
        if self.player.journal.cache_count() < 6 || !self.safe_to_recall() { return false; }
        self.player.relocate(self.player.spawn);
        self.check_landing = true;
        self.events.push(Event::Teleported);
        true
    }

    /// Clear the fight in the tick that killed the player. There may be
    /// no subsequent tick before the death screen, save or respawn.
    pub(super) fn abandon_court(&mut self) {
        self.trial = None;
        self.siege = None;
        self.creatures.retain(|c| !c.raider && c.volley.is_none() && !c.vigil.as_ref().is_some_and(|d| d.bound));
    }

    pub(super) fn advance_courts(&mut self) {
        let p = self.player.pos;
        let mut fled = false;
        // Check the leash even when the court has streamed out. Otherwise a
        // single teleport could leave the entire world locked to a lost fight.
        for c in &mut self.creatures {
            if let Some(d) = &c.vigil {
                let left = p.distance_squared(d.home) > 26.0 * 26.0;
                let fell = c.pos.y < d.home.y - 5.0;
                if d.bound && (left || fell || self.player.dead) {
                    c.dead = true;
                    fled = true;
                } else if !d.bound && p.distance_squared(d.home) > 136.0 * 136.0 {
                    c.dead = true;
                }
            }
        }
        if fled {
            self.creatures.retain(|c| !c.dead && c.volley.is_none());
            if !self.player.dead {
                self.events.push(Event::Say("The court falls silent. Ring its bell to try again."));
            }
        }
        if self.trial.is_some() { self.advance_trial(); }
        if self.siege.is_some() { self.advance_siege(); }
    }

    pub(super) fn court_action(&mut self, p: Pos, block: u16) {
        let site = court_at(&self.world.generator, p.0, p.2);
        if block == id::VIGIL_BELL {
            if self.keeper().is_some() || self.siege.is_some() {
                self.events.push(Event::Say("A keeper is already awake. Leave the court to withdraw."));
                return;
            }
            if let Some(s) = site.filter(|s| s.bell() == Some(p)) {
                if let Some(kind) = s.kind.keeper() {
                    let home = middle((s.x, s.y, s.z));
                    self.call_keeper(s.kind, kind, home);
                } else {
                    self.start_trial(s);
                }
                if self.pin == Some((p.0, p.2)) && (self.keeper().is_some() || self.siege.is_some() || self.trial.as_ref().is_some_and(|t| t.site == s)) {
                    self.pin = None;
                }
            } else {
                self.field_bell(p);
            }
        } else if block == id::RELIQUARY {
            if let Some(s) = site.filter(|s| s.secret() == Some(p)) {
                self.claim_cache(s, p);
            } else {
                self.events.push(Event::Chime { at: p, note: 20, wood: id::CRYSTAL_CYAN });
                self.events.push(Event::Say("This reliquary is far from its court."));
            }
        } else if let Some(s) = site
            && let Some(i) = s.keys().position(|q| q == p)
        {
            self.play_key(s, i);
        } else if matches!(block, id::STAR_DARK | id::STAR_LIT) {
            self.world.set(p.0, p.1, p.2, if block == id::STAR_DARK { id::STAR_LIT } else { id::STAR_DARK });
            self.events.push(Event::Click { at: p });
        } else {
            self.play_note(p, (block - id::NOTE_AMBER) as usize);
        }
    }

    fn claim_cache(&mut self, site: Site, at: Pos) {
        let kind = site.kind;
        let book = &mut self.player.journal;
        if book.found(kind) {
            self.events.push(Event::Say("You have already taken this court's seal."));
            return;
        }
        book.caches |= 1 << Journal::slot(kind).unwrap();
        let home = book.cache_count() == 6;
        self.events.push(Event::Chime { at, note: 21, wood: id::CRYSTAL_CYAN });
        self.award(Stack::new(it::STARSTEEL_BAR, 2));
        self.award(Stack::new(it::TONIC, 2));
        self.events.push(Event::Say(if home {
            "All six seals found. Press J to return home from the wilds."
        } else {
            "A hidden seal. Find one in each keeper's court to unlock the journey home."
        }));
    }

    /// A portable bell lets old worlds meet the keepers without replacing a
    /// single block of existing terrain. In new worlds it stages rematches.
    fn field_bell(&mut self, p: Pos) {
        let Some(ruin) = self.player.journal.rehearsal.filter(|r| r.keeper().is_some()) else {
            self.events.push(Event::Say("Choose a keeper in the journal with J first."));
            return;
        };
        if self.world.generator.has_vigils() && self.player.mode == Mode::Wander && !self.player.journal.cleared(ruin) {
            self.events.push(Event::Say("Win at the keeper's own bell before calling it here."));
            return;
        }
        let kind = ruin.keeper().unwrap();
        let (sin, cos) = (self.player.yaw as f64).sin_cos();
        let dir = DVec3::new(sin, 0.0, -cos);
        let q = middle(p) + (dir * if kind.sovereign() { 10.0 } else { 8.0 }).round();
        let floor = q.floor().as_ivec3();
        for x in -2..=2 {
            for z in -2..=2 {
                let (u, v) = (floor.x + x, floor.z + z);
                if !self.world.ready(u, v) || !reg().solid(self.world.get(u, floor.y - 1, v)) {
                    self.events.push(Event::Say("Face level ground. The keeper needs a floor 8 to 10 blocks ahead."));
                    return;
                }
            }
        }
        self.call_keeper(ruin, kind, q);
    }

    fn call_keeper(&mut self, site: Ruin, kind: Kind, home: DVec3) {
        let book = &self.player.journal;
        if let Some(first) = book.prerequisite(site) && self.player.mode == Mode::Wander {
            self.events.push(Event::Say(match first {
                _ if site == Ruin::StarfallPalace => "The six surface keepers must fall before Moonwake will answer. Press J.",
                Ruin::BriarRing => "Defeat Thornback at Briar Ring first. Press J for the route.",
                Ruin::MirrorCloister => "Defeat Glasswing at Mirror Cloister first. Press J for the route.",
                _ => "Defeat Bellkeeper at Chime Gate first. Press J for the route.",
            }));
            return;
        }
        let body = kind.traits().body;
        let q = home.floor().as_ivec3();
        if self.fleet.intersects(body.bounds(home)) {
            self.events.push(Event::Say("Move the vehicle away from the centre of the court first."));
            return;
        }
        if !self.world.ready(q.x, q.z) || !body.has_floor(&self.world, home)
            || body.stuck(&self.world, home) || body.fluid(&self.world, home).is_some()
            || self.player.pos.distance_squared(home) < (body.half + 0.5).powi(2)
        {
            self.events.push(Event::Say("The keeper needs a dry, clear floor in the centre of the court."));
            return;
        }
        let held = self.player.holding();
        let encore = book.cleared(site) && !held.is_empty() && kind.crest() == Some(held.id);
        self.trial = None;
        if kind == Kind::Kilnheart {
            self.siege = Some(Siege::new(home, encore));
            self.events.push(Event::VigilBell { at: home });
            self.events.push(Event::Say("Ember Siege. Survive three waves, then bring down Kilnheart."));
        } else {
            self.raise_keeper(kind, home, encore);
        }
    }

    fn raise_keeper(&mut self, kind: Kind, home: DVec3, encore: bool) {
        let delta = self.player.pos - home;
        let yaw = delta.x.atan2(-delta.z) as f32;
        let mut c = Creature::new(kind, home, birth_seed(home, self.tick));
        c.yaw = yaw;
        c.last_yaw = yaw;
        c.contact.floor = true;
        let duel = c.vigil.as_mut().unwrap();
        duel.bound = true;
        duel.encore = encore;
        self.creatures.push(c);
        // The Ironworks bell was already struck before the opening wave.
        self.events.push(if kind == Kind::Kilnheart { Event::Slam { at: home } } else { Event::VigilBell { at: home } });
        self.events.push(Event::Say(if encore {
            "Encore. The keeper begins furious and leaves four crests."
        } else {
            "Dodge the marks. Strike when the keeper drops its guard."
        }));
    }

    fn award(&mut self, stack: Stack) {
        let left = self.player.pack.add(stack);
        if left < stack.n {
            self.events.push(Event::Picked(Stack { n: stack.n - left, ..stack }));
        }
        if left > 0 {
            self.spill(Stack { n: left, ..stack }, self.player.pos + DVec3::Y * 0.7);
        }
    }
}

#[cfg(test)]
mod tests;
