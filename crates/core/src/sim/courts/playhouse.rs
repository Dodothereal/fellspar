//! The playhouses share a bell, a local set of sockets and a saved clock.
//! Both hands-on puzzles use the same controls in their play and replay.

use super::*;

#[cfg(test)]
mod tests;

const ALL_STARS: u16 = 0x1ff;
const FIRST_NOTE: u32 = 26;
const TEMPO: u32 = 14;
const LOADING: &str = "The court is still loading. Try again in a moment.";

enum Controls {
    Loading,
    Broken,
    Intact,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trial {
    pub site: Site,
    pub ticks: u32,
    pub progress: usize,
    pub lights: u16,
    notes: [u8; 6],
    length: usize,
}

/// Toggle a thread and the nearest strand in each cardinal direction.
fn cross(i: usize) -> u16 {
    let mut mask = 1 << i;
    if !i.is_multiple_of(3) { mask |= 1 << (i - 1); }
    if i % 3 < 2 { mask |= 1 << (i + 1); }
    if i >= 3 { mask |= 1 << (i - 3); }
    if i < 6 { mask |= 1 << (i + 3); }
    mask
}

fn scramble(presses: u16) -> u16 {
    (0..9).filter(|i| presses & (1 << i) != 0).fold(ALL_STARS, |lit, i| lit ^ cross(i))
}

impl Trial {
    pub(super) fn new(site: Site, wins: u16) -> Self {
        let hash = mix(site.x, wins as i32, site.z, site.hash);
        // Work backwards from the solution. Reject particularly short
        // solutions even for the first visit. Later rounds use more moves.
        let mut presses = (hash as u16) & ALL_STARS;
        let need = 3 + u32::from(wins.min(3));
        if presses.count_ones() < need || presses.count_ones() > need + 1 {
            presses = 0;
            let start = (hash >> 12) % 9;
            let stride = [1, 2, 4, 5, 7, 8][(hash as usize >> 20) % 6];
            for i in 0..need { presses |= 1 << ((start + i * stride) % 9); }
        }
        let mut notes = [0; 6];
        notes[0] = (hash & 3) as u8;
        for i in 1..notes.len() {
            notes[i] = (notes[i - 1] + 1 + ((hash >> (i * 4)) % 3) as u8) % 4;
        }
        Self {
            site, ticks: 0, progress: 0, lights: scramble(presses), notes,
            length: 4 + usize::from(wins.min(2)),
        }
    }

    pub fn notes(&self) -> &[u8] {
        &self.notes[..self.length.min(self.notes.len())]
    }

    pub fn listening(&self) -> bool {
        self.site.kind == Ruin::Songwell && self.ticks < FIRST_NOTE + self.notes().len() as u32 * TEMPO
    }

    /// The mural shows the matching note even with the mixer muted.
    pub fn playing(&self) -> Option<usize> {
        if !self.listening() { return None; }
        let t = self.ticks.checked_sub(FIRST_NOTE)?;
        (t % TEMPO < TEMPO - 3).then(|| self.notes()[(t / TEMPO) as usize] as usize).filter(|&n| n < 4)
    }

    pub fn next_lamp(&self) -> Option<Pos> {
        (self.site.kind == Ruin::LanternAscent).then(|| self.site.keys().nth(self.progress)).flatten()
    }

    fn columns_ready(&self, world: &World) -> bool {
        self.site.keys().all(|(x, _, z)| world.ready(x, z))
    }

    fn controls(&self, world: &World) -> Controls {
        // Loading takes precedence even if an earlier socket was edited.
        // Inspect blocks only once the entire board can be read and written.
        if !self.columns_ready(world) { return Controls::Loading; }
        let r = self.site.kind;
        for (i, (x, y, z)) in self.site.keys().enumerate() {
            let b = id_of(world.get(x, y, z));
            let valid = match r {
                Ruin::LanternAscent => matches!(b, id::NOTE_AMBER | id::NOTE_GREEN),
                Ruin::StarLoom => matches!(b, id::STAR_DARK | id::STAR_LIT),
                _ => b == r.instrument(i),
            };
            if !valid { return Controls::Broken; }
        }
        Controls::Intact
    }

    /// Only write to verified sockets. Never repair a player's edits when
    /// replaying a puzzle or leaving it half-finished.
    fn show(&self, world: &mut World) {
        for (i, (x, y, z)) in self.site.keys().enumerate() {
            let b = match self.site.kind {
                Ruin::StarLoom => if self.lights & (1 << i) == 0 { id::STAR_DARK } else { id::STAR_LIT },
                Ruin::LanternAscent => if i < self.progress { id::NOTE_GREEN } else { id::NOTE_AMBER },
                _ => continue,
            };
            world.set(x, y, z, b);
        }
    }
}

impl Sim {
    pub(super) fn start_trial(&mut self, site: Site) {
        let trial = Trial::new(site, self.player.journal.wins(site.kind));
        match trial.controls(&self.world) {
            Controls::Loading => {
                self.events.push(Event::Say(LOADING));
                return;
            }
            Controls::Broken => {
                self.events.push(Event::Say("A control is missing. Restore the court or try another site."));
                return;
            }
            Controls::Intact => {}
        }
        trial.show(&mut self.world);
        self.trial = Some(trial);
        self.events.push(Event::Chime { at: site.bell().unwrap(), note: 12, wood: id::COPPER_PLATE });
        self.events.push(Event::Say(match site.kind {
            Ruin::LanternAscent => "Climb the lantern and tap all six gold lights in order.",
            Ruin::Songwell => "Watch the bars, then play the same notes. Ring the bell to listen again.",
            _ => "Light all nine stars. Each tap flips a star and its four neighbours.",
        }));
    }

    pub(super) fn play_note(&mut self, at: Pos, index: usize) {
        self.events.push(Event::Chime { at, note: [7, 12, 16, 19][index % 4], wood: id::CRYSTAL_CYAN });
    }

    pub(super) fn advance_trial(&mut self) {
        let t = self.trial.as_mut().unwrap();
        let delta = self.player.pos - middle((t.site.x, t.site.y, t.site.z));
        if self.player.dead || delta.with_y(0.0).length_squared() > 25.0 * 25.0 || delta.y.abs() > 42.0 {
            self.trial = None;
            if !self.player.dead {
                self.events.push(Event::Say("You left the trial. Ring its bell to restart."));
            }
            return;
        }
        // The climb time and the Songwell cues share this clock.
        if !t.columns_ready(&self.world) { return; }
        t.ticks = t.ticks.saturating_add(1);
        if let Some(i) = t.playing()
            && (t.ticks - FIRST_NOTE).is_multiple_of(TEMPO)
            && let Some(p) = t.site.keys().nth(i)
        {
            self.play_note(p, i);
        }
    }

    pub(super) fn play_key(&mut self, site: Site, index: usize) {
        let Some(t) = self.trial.as_ref().filter(|t| t.site == site) else {
            self.events.push(Event::Say("Ring the gold bell at the entrance first."));
            return;
        };
        match t.controls(&self.world) {
            Controls::Loading => {
                self.events.push(Event::Say(LOADING));
                return;
            }
            Controls::Broken => {
                self.trial = None;
                self.events.push(Event::Say("The circuit is broken. Restore its blocks and ring the bell again."));
                return;
            }
            Controls::Intact => {}
        }
        let mut t = self.trial.take().unwrap();
        let at = site.keys().nth(index).unwrap();
        let complete = match site.kind {
            Ruin::Songwell if t.listening() => false,
            Ruin::Songwell => {
                self.play_note(at, index);
                if t.notes().get(t.progress).copied() == Some(index as u8) {
                    t.progress += 1;
                } else {
                    t.progress = 0;
                    t.ticks = 0;
                    self.events.push(Event::Say("Listen again. The marked bars show each note."));
                }
                t.progress == t.notes().len()
            }
            Ruin::LanternAscent => {
                if index == t.progress {
                    t.progress += 1;
                    t.show(&mut self.world);
                    self.events.push(Event::Chime { at, note: 6 + index as u8 * 3, wood: id::LANTERN_LOG });
                } else {
                    self.events.push(Event::Say("Follow the gold lights up the stairs in order."));
                }
                t.progress == site.keys().count()
            }
            Ruin::StarLoom => {
                t.lights ^= cross(index);
                t.progress = t.progress.saturating_add(1);
                t.show(&mut self.world);
                self.events.push(Event::Chime { at, note: 6 + 2 * t.lights.count_ones() as u8, wood: id::CRYSTAL_ROSE });
                t.lights == ALL_STARS
            }
            _ => false,
        };
        if !complete {
            self.trial = Some(t);
            return;
        }

        let book = &mut self.player.journal;
        let first = !book.cleared(site.kind);
        book.complete(site.kind, false);
        if site.kind == Ruin::LanternAscent {
            book.climb_best = Some(t.ticks.min(book.climb_best.unwrap_or(u32::MAX)));
        }
        self.events.push(Event::Chime { at, note: 24, wood: id::COPPER_PLATE });
        if first {
            let (reward, line) = match site.kind {
                Ruin::Songwell => (Stack::new(id::CRYSTAL_CYAN, 4), "Songwell's gift. Your breath now lasts twice as long underwater."),
                Ruin::LanternAscent => (Stack::new(it::DOWN, 8), "Light feet. You can now fall four extra blocks safely."),
                _ => (Stack::new(it::ARROW, 24), "The loom remembers. Every third arrow returns to your quiver."),
            };
            self.award(reward);
            self.events.push(Event::Say(line));
        } else {
            self.events.push(Event::Say("Trial complete. Your journal records the result."));
        }
    }
}
