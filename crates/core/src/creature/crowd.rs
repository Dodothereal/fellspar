//! Per-tick read-only positions for separation and missile collisions.

use super::{Body, Creature, DVec3, Kind, Mood, World, angle, combat};

/// Spatial hash of living creatures. Indices always refer to the original herd.
pub struct Crowd {
    cells: Vec<u32>,
    spots: Vec<Spot>,
    max_half: f64,
    // Sorted by original index. Keep pose data off the separation path.
    harts: Vec<(u32, combat::HartPose)>,
}

// Keep this at 32 bytes. Body dimensions already live in the traits table.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    x: f64,
    z: f64,
    y: f32,
    who: u32,
    pub yaw: f32,
    pub kind: Kind,
    pub alarm: bool,
    pub moving: bool,
}

#[inline]
fn cell(x: f64) -> i32 {
    (x * 0.5).floor() as i32
}

#[inline]
fn bucket(x: i32, z: i32, mask: usize) -> usize {
    // The stride is 5 mod 32, so even the smallest table hashes a local
    // 4x4 neighbourhood to distinct buckets (including across zero).
    (x as u32).wrapping_add((z as u32).wrapping_mul(0x9e37_79a5)) as usize & mask
}

impl Crowd {
    pub fn new(all: &[Creature]) -> Crowd {
        // Scale the counting sort to the herd. A small scene used to clear,
        // prefix-sum and copy a full 16K table even with nothing to simulate.
        let n = all.len().clamp(16, 32768).next_power_of_two() * 2;
        let key = |p: DVec3| bucket(cell(p.x), cell(p.z), n - 1);
        let living = || all.iter().enumerate().filter(|(_, c)| c.kind.is_living() && !c.dead);
        let mut cells = vec![0u32; n + 1];
        let mut harts = Vec::new();
        for (i, c) in living() {
            cells[key(c.pos)] += 1;
            if c.kind == Kind::Bramblehart {
                harts.push((i as u32, combat::HartPose::new(c)));
            }
        }
        let mut count = 0;
        for end in &mut cells {
            count += *end;
            *end = count;
        }
        // Fill from each end backwards to leave starts in the same array
        // and preserve herd order within each bucket.
        let empty = Spot { x: 0.0, z: 0.0, y: 0.0, who: 0, yaw: 0.0, kind: Kind::Mossback, alarm: false, moving: false };
        let mut spots = vec![empty; count as usize];
        let mut max_half = 0.0f64;
        for (i, c) in living().rev() {
            let b = &mut cells[key(c.pos)];
            *b -= 1;
            let body = c.kind.traits().body;
            max_half = max_half.max(body.half);
            // A companion may see the alarm before the animal finishes
            // turning. Follow the escape direction, not its old gaze.
            let yaw = match c.mood {
                Mood::Panic { from } if from != c.pos => angle((c.pos.x - from.x) as f32, (from.z - c.pos.z) as f32),
                _ => c.yaw,
            };
            spots[*b as usize] = Spot {
                x: c.pos.x, z: c.pos.z, y: c.pos.y as f32, who: i as u32,
                yaw, kind: c.kind, moving: c.mood != Mood::Idle,
                // A short, second-hand fright must not start another stampede.
                alarm: c.mood == Mood::Hunt || (matches!(c.mood, Mood::Panic { .. }) && c.mull > 1.5),
            };
        }
        Crowd { cells, spots, max_half, harts }
    }

    #[inline]
    fn at(&self, x: i32, z: i32) -> &[Spot] {
        let b = bucket(x, z, self.cells.len() - 2);
        &self.spots[self.cells[b] as usize..self.cells[b + 1] as usize]
    }

    /// Sample a bounded neighbourhood from the same snapshot used for shoves.
    pub(super) fn nearby(&self, p: DVec3, me: usize, radius: f64, mut visit: impl FnMut(&Spot, DVec3)) {
        if self.spots.len() < 2 {
            return;
        }
        for z in cell(p.z - radius)..=cell(p.z + radius) {
            for x in cell(p.x - radius)..=cell(p.x + radius) {
                for s in self.at(x, z).iter().take(8) {
                    if s.who == me as u32 || cell(s.x) != x || cell(s.z) != z {
                        continue;
                    }
                    let delta = DVec3::new(s.x, s.y as f64, s.z) - p;
                    if delta.y.abs() < 2.5 && delta.length_squared() < radius * radius {
                        visit(s, delta);
                    }
                }
            }
        }
    }

    pub(super) fn shove(&self, p: DVec3, body: Body, me: usize) -> DVec3 {
        if self.spots.len() < 2 {
            return DVec3::ZERO;
        }
        let mut push = DVec3::ZERO;
        let (y, top) = (p.y as f32, (p.y + body.height) as f32);
        let reach = body.half + self.max_half;
        for z in cell(p.z - reach)..=cell(p.z + reach) {
            for x in cell(p.x - reach)..=cell(p.x + reach) {
                // A dense pile only needs a sample to spread out. Missiles
                // below must examine every candidate, even in a pile.
                for s in self.at(x, z).iter().take(12) {
                    let (dx, dz) = ((p.x - s.x) as f32, (p.z - s.z) as f32);
                    let d2 = dx * dx + dz * dz;
                    if d2 >= (reach * reach) as f32 || s.who == me as u32 || s.y >= top {
                        continue;
                    }
                    let other = s.kind.traits().body;
                    let gap = body.half as f32 + other.half as f32;
                    if d2 >= gap * gap || s.y + other.height as f32 <= y {
                        continue;
                    }
                    let l = d2.sqrt();
                    let away = if l > 1e-4 {
                        DVec3::new((dx / l) as f64, 0.0, (dz / l) as f64)
                    } else {
                        DVec3::new((me % 7) as f64 - 3.0, 0.0, (me % 5) as f64 - 2.0).normalize_or(DVec3::X)
                    };
                    push += away * ((gap - l) / gap * 4.0) as f64;
                }
            }
        }
        push
    }

    /// Exact entry along the segment, as a fraction of this tick's move.
    pub(super) fn hit(&self, w: &World, p: DVec3, d: DVec3) -> Option<(f64, usize)> {
        let mut best = None;
        let mut test = |s: &Spot| {
            let feet = DVec3::new(s.x, s.y as f64, s.z);
            if s.kind == Kind::Bramblehart {
                let i = self.harts.binary_search_by_key(&s.who, |(who, _)| *who).unwrap();
                if let Some(t) = self.harts[i].1.entry(w, feet, p, d) {
                    let candidate = (t, s.who as usize);
                    if best.is_none_or(|b| candidate < b) {
                        best = Some(candidate);
                    }
                }
                return;
            }
            let (lo, hi) = s.kind.traits().body.bounds(feet);
            let pad = DVec3::new(0.15, 0.1, 0.15);
            let Some(near) = combat::box_entry(p, d, lo - pad, hi + pad) else { return };
            let candidate = (near, s.who as usize);
            if best.is_none_or(|b| candidate < b) && combat::padding_clear(w, p + d * near, (lo, hi)) {
                best = Some(candidate);
            }
        };

        // Include both ends and the widest possible target. For very long
        // sweeps (or tiny herds), a single linear scan is cheaper.
        let reach = if self.harts.is_empty() { self.max_half + 0.15 } else { (self.max_half + 0.15).max(combat::HartPose::REACH) };
        let lo = p.min(p + d) - reach;
        let hi = p.max(p + d) + reach;
        if self.spots.len() <= 12 || d.x.abs().max(d.z.abs()) > 8.0 {
            self.spots.iter().for_each(test);
        } else {
            for z in cell(lo.z)..=cell(hi.z) {
                for x in cell(lo.x)..=cell(hi.x) {
                    self.at(x, z).iter().for_each(&mut test);
                }
            }
        }
        best
    }
}
