//! Continuous box motion, step clearance and guarded footing.

use super::{Body, Contact, DVec3, World, visit_solids};

type Bounds = (DVec3, DVec3);
const SKIN: f64 = 1e-7;

fn overlaps((lo, hi): Bounds, (l, h): Bounds) -> bool {
    (0..3).all(|a| lo[a] < h[a] - SKIN && hi[a] > l[a] + SKIN)
}

fn footprint(lo: DVec3, hi: DVec3, l: DVec3, h: DVec3) -> bool {
    lo.x < h.x - SKIN && hi.x > l.x + SKIN && lo.z < h.z - SKIN && hi.z > l.z + SKIN
}

fn supported(boxes: &[Bounds], lo: DVec3, hi: DVec3) -> bool {
    boxes.iter().any(|&(l, h)| (h.y - lo.y).abs() <= SKIN && footprint(lo, hi, l, h))
}

/// Shorten a single-axis move. Also used for the lift and landing of a step.
fn clip(boxes: &[Bounds], lo: DVec3, hi: DVec3, axis: usize, mut d: f64) -> f64 {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    for (l, h) in boxes {
        if hi[u] <= l[u] + SKIN || lo[u] >= h[u] - SKIN || hi[v] <= l[v] + SKIN || lo[v] >= h[v] - SKIN {
            continue;
        }
        if d > 0.0 && hi[axis] <= l[axis] + SKIN {
            d = d.min((l[axis] - hi[axis]).max(0.0));
        } else if d < 0.0 && lo[axis] >= h[axis] - SKIN {
            d = d.max((h[axis] - lo[axis]).min(0.0));
        }
        if d == 0.0 {
            break;
        }
    }
    d
}

/// Travel to the first face along the actual segment, then slide the remainder
/// along it. Each impact removes one axis, even at simultaneous corner hits.
fn sweep(boxes: &[Bounds], lo: DVec3, hi: DVec3, mut d: DVec3) -> DVec3 {
    let mut moved = DVec3::ZERO;
    for _ in 0..3 {
        let (lo, hi) = (lo + moved, hi + moved);
        if d == DVec3::ZERO {
            break;
        }
        if d.x == 0.0 && d.z == 0.0 {
            moved.y += clip(boxes, lo, hi, 1, d.y);
            break;
        }
        if d.y == 0.0 && (d.x == 0.0 || d.z == 0.0) {
            let a = if d.z == 0.0 { 0 } else { 2 };
            moved[a] += clip(boxes, lo, hi, a, d[a]);
            break;
        }

        let inv = d.recip();
        let mut first = 1.0;
        let mut normal = 0;
        let mut gap = 0.0;
        'obstacle: for &(l, h) in boxes {
            let (mut enter, mut exit, mut axis, mut distance) = (-1.0, 1.0_f64, 0, 0.0);
            for a in [1, 0, 2] {
                let delta = if hi[a] <= l[a] + SKIN {
                    if d[a] <= 0.0 { continue 'obstacle; }
                    (l[a] - hi[a]).max(0.0)
                } else if lo[a] >= h[a] - SKIN {
                    if d[a] >= 0.0 { continue 'obstacle; }
                    (h[a] - lo[a]).min(0.0)
                } else {
                    // Already overlapping on this axis. Only the exit matters.
                    if d[a] > 0.0 {
                        exit = exit.min((h[a] - lo[a]) * inv[a]);
                    } else if d[a] < 0.0 {
                        exit = exit.min((l[a] - hi[a]) * inv[a]);
                    }
                    continue;
                };
                let t = delta * inv[a];
                if t >= first { continue 'obstacle; }
                if t > enter {
                    (enter, axis, distance) = (t, a, delta);
                }
                let far = if d[a] > 0.0 { h[a] - lo[a] } else { l[a] - hi[a] };
                exit = exit.min(far * inv[a]);
            }
            if enter >= 0.0 && enter < exit {
                (first, normal, gap) = (enter, axis, distance);
                if first == 0.0 { break; }
            }
        }
        if first == 1.0 {
            return moved + d;
        }
        let mut part = d * first;
        part[normal] = gap;
        moved += part;
        d -= part;
        d[normal] = 0.0;
    }
    moved
}

fn blocked(m: DVec3, d: DVec3) -> bool {
    (m.x - d.x).abs() > 1e-9 || (m.z - d.z).abs() > 1e-9
}

/// Try the actual risers in ascending order. Lifting straight to the maximum
/// step height can hit a lintel even though there is room on the tread.
fn step_up(boxes: &[Bounds], lo: DVec3, hi: DVec3, d: DVec3, step: f64, mut best: DVec3) -> DVec3 {
    let clearance = clip(boxes, lo, hi, 1, step);
    let mut rise = 0.0;
    while blocked(best, d) {
        let next = boxes.iter().map(|(_, h)| h.y - lo.y)
            .filter(|&y| y > rise + SKIN && y <= clearance + SKIN)
            .min_by(f64::total_cmp);
        let Some(y) = next else { break };
        rise = y;
        let lift = DVec3::Y * rise;
        let mut m = lift + sweep(boxes, lo + lift, hi + lift, d.with_y(0.0));
        if m.with_y(0.0).length_squared() > best.with_y(0.0).length_squared() + 1e-16 {
            m.y += clip(boxes, lo + m, hi + m, 1, -rise);
            best = m;
        }
    }
    best
}

/// Keep as much tangential motion as possible at a drop. Only consider
/// surfaces already underfoot, and leave a positive overlap for the next tick.
fn guard_edge(boxes: &[Bounds], lo: DVec3, hi: DVec3, m: DVec3, step: f64) -> DVec3 {
    let mut best = DVec3::ZERO;
    for &(l, h) in boxes {
        if h.y > lo.y + SKIN || h.y < lo.y - step || !footprint(lo, hi, l, h) {
            continue;
        }
        let mut candidate = m.with_y(0.0);
        for a in [0, 2] {
            let min = (l[a] - hi[a] + 2.0 * SKIN).min(0.0);
            let max = (h[a] - lo[a] - 2.0 * SKIN).max(0.0);
            candidate[a] = m[a].clamp(min, max);
        }
        if candidate.length_squared() > best.length_squared() {
            best = candidate;
        }
    }
    // The projected path can approach a different corner than the original.
    let mut safe = sweep(boxes, lo, hi, best);
    safe.y = clip(boxes, lo + safe, hi + safe, 1, -step);
    safe
}

impl Body {
    pub(crate) fn has_floor(&self, w: &World, p: DVec3) -> bool {
        let (lo, hi) = self.bounds(p);
        let mut floor = false;
        visit_solids(w, lo - DVec3::Y * SKIN, hi.with_y(lo.y), |l, h| {
            floor |= (h.y - lo.y).abs() <= SKIN && footprint(lo, hi, l, h);
        });
        floor
    }

    pub(crate) fn overlaps_at(&self, p: DVec3, boxes: &[Bounds]) -> bool {
        let bounds = self.bounds(p);
        boxes.iter().any(|&b| overlaps(bounds, b))
    }

    /// A closing door or moving block can enter an otherwise stationary body.
    /// Try the nearest clear face, never crossing another solid to get there.
    pub(crate) fn clear_overlap(&self, w: &World, p: DVec3, boxes: &[Bounds]) -> Option<DVec3> {
        let (lo, hi) = self.bounds(p);
        let mut best = None;
        let mut limit = self.half + 0.5 + SKIN;
        for &(l, h) in boxes {
            if !overlaps((lo, hi), (l, h)) { continue; }
            for a in [0, 2, 1] {
                for shift in [h[a] - lo[a], l[a] - hi[a]] {
                    if shift.abs() >= limit { continue; }
                    let mut d = DVec3::ZERO;
                    d[a] = shift;
                    let path = (lo.min(lo + d), hi.max(hi + d));
                    let mut blocked = false;
                    visit_solids(w, path.0, path.1, |x, y| {
                        blocked |= overlaps((lo + d, hi + d), (x, y))
                            || (!overlaps((lo, hi), (x, y)) && overlaps(path, (x, y)));
                    });
                    if !blocked {
                        best = Some(p + d);
                        limit = shift.abs();
                    }
                }
            }
        }
        best
    }

    /// Whether the box overlaps anything solid, without allocating a scratch list.
    pub fn stuck(&self, w: &World, p: DVec3) -> bool {
        let bounds = self.bounds(p);
        let mut stuck = false;
        visit_solids(w, bounds.0, bounds.1, |l, h| stuck |= overlaps(bounds, (l, h)));
        stuck
    }

    /// Slide by `d`, stepping up small ledges when grounded.
    pub fn slide(&self, w: &World, p: DVec3, d: DVec3, grounded: bool, scratch: &mut Vec<Bounds>) -> (DVec3, Contact) {
        self.advance(w, p, d, grounded, false, scratch)
    }

    pub(crate) fn sneak(&self, w: &World, mut p: DVec3, d: DVec3, scratch: &mut Vec<Bounds>) -> (DVec3, Contact) {
        // A knockback can span several blocks. Check support along the way,
        // even if the far bank would have supported the final position.
        let n = (d.x.abs().max(d.z.abs()) * 8.0).ceil().max(1.0) as usize;
        let mut contact = Contact::default();
        for _ in 0..n {
            let (next, c) = self.advance(w, p, d / n as f64, true, true, scratch);
            contact = Contact { wall: contact.wall || c.wall, ..c };
            if next == p { break; }
            p = next;
        }
        (p, contact)
    }

    fn advance(&self, w: &World, p: DVec3, mut d: DVec3, grounded: bool, guard: bool, scratch: &mut Vec<Bounds>) -> (DVec3, Contact) {
        let (lo, hi) = self.bounds(p);
        let step = if grounded && d.y <= 0.0 { self.step } else { 0.0 };
        let below = if guard { step } else { 0.0 };
        let from = lo + d.min(DVec3::ZERO) - DVec3::Y * below - SKIN;
        let to = hi + d.max(DVec3::ZERO) + DVec3::Y * step + SKIN;
        scratch.clear();
        visit_solids(w, from, to, |l, h| scratch.push((l, h)));
        if scratch.is_empty() {
            return (p + d, Contact::default());
        }

        let on_floor = grounded && d.y <= 0.0 && supported(scratch, lo, hi);
        if on_floor {
            if d.x == 0.0 && d.z == 0.0 {
                return (p, Contact { floor: true, ..Contact::default() });
            }
            d.y = 0.0;
        }
        let mut m = sweep(scratch, lo, hi, d);
        if on_floor && step > 0.0 && blocked(m, d) {
            m = step_up(scratch, lo, hi, d, step, m);
        }
        let wall = blocked(m, d);
        if guard && on_floor && m.y <= 0.0 {
            m.y = clip(scratch, lo + m, hi + m, 1, -step);
            if m.y == -step && !supported(scratch, lo + m, hi + m) {
                m = guard_edge(scratch, lo, hi, m, step);
            }
        }
        let ceiling = d.y > 0.0 && m.y < d.y - 1e-9;
        // A jump into a flush ceiling never broke contact with the floor.
        let floor = (on_floor || d.y < 0.0 || (ceiling && m.y == 0.0)) && supported(scratch, lo + m, hi + m);
        (p + m, Contact { floor, ceiling, wall })
    }
}
