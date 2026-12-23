//! Resonance: signals carried by copper filament.
//!
//! A signal is simply ringing or silent and does not fade with distance.
//! Filaments that touch form one line; a line rings while anything feeding it
//! rings. Gates read their back and sides and answer at the front.

use crate::block::{FACE_DIR, FACING_FACE, State, id, id_of, meta_of, resonant, with_meta};
use crate::world::World;
use rustc_hash::FxHashSet;

pub type Pos = (i32, i32, i32);

/// Things other parts of the simulation must do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Effect {
    /// Look at this block again after some ticks.
    Later(Pos, u64),
    Chime(Pos),
    Click(Pos),
}

const LONGEST_LINE: usize = 4096;

fn step(p: Pos, f: usize) -> Pos {
    let d = FACE_DIR[f];
    (p.0 + d[0], p.1 + d[1], p.2 + d[2])
}
fn at(w: &World, p: Pos) -> State {
    w.get(p.0, p.1, p.2)
}

/// Is the block at `p` ringing toward its face `f`?
fn feeds(w: &World, p: Pos, f: usize) -> bool {
    let s = at(w, p);
    let m = meta_of(s);
    match id_of(s) {
        id::CELL => true,
        id::SWITCH | id::BUTTON | id::TREADLE => m & 1 != 0,
        id::LOGIC_ANY | id::LOGIC_ALL | id::LOGIC_NOT | id::LOGIC_ODD | id::ECHO => m & 4 != 0 && FACING_FACE[(m & 3) as usize] == f,
        _ => false,
    }
}

/// Signal arriving at `p` through its face `f`, from a filament or a direct feed.
fn arriving(w: &World, p: Pos, f: usize) -> bool {
    let n = step(p, f);
    let s = at(w, n);
    (id_of(s) == id::FILAMENT && meta_of(s) & 1 != 0) || feeds(w, n, f ^ 1)
}

/// Filaments also climb one block up or down slopes.
fn line_neighbours(w: &World, p: Pos, mut f: impl FnMut(Pos)) {
    for side in [0, 1, 4, 5] {
        let n = step(p, side);
        if id_of(at(w, n)) == id::FILAMENT {
            f(n);
        }
        for dy in [-1, 1] {
            let q = (n.0, n.1 + dy, n.2);
            if id_of(at(w, q)) == id::FILAMENT {
                f(q);
            }
        }
    }
}

/// Re-evaluate everything affected by a change at `p`.
pub fn update(w: &mut World, p: Pos, fx: &mut Vec<Effect>) {
    let mut seen: FxHashSet<Pos> = FxHashSet::default();
    let mut wires = Vec::new();
    let mut near = vec![p];
    for f in 0..6 {
        near.push(step(p, f));
    }
    for q in near.clone() {
        if id_of(at(w, q)) == id::FILAMENT {
            wires.push(q);
        }
    }
    // Slopes: filament one up or down beside the change.
    line_neighbours(w, p, |q| wires.push(q));
    let mut devices: Vec<Pos> = near.into_iter().filter(|&q| resonant(id_of(at(w, q)))).collect();

    for start in wires {
        if !seen.insert(start) {
            continue;
        }
        // Collect the whole line and see whether anything feeds it.
        let mut line = vec![start];
        let mut i = 0;
        let mut ringing = false;
        while i < line.len() && line.len() < LONGEST_LINE {
            let q = line[i];
            i += 1;
            for f in 0..6 {
                ringing |= feeds(w, step(q, f), f ^ 1);
            }
            line_neighbours(w, q, |n| {
                if seen.insert(n) {
                    line.push(n);
                }
            });
        }
        for &q in &line {
            let s = at(w, q);
            if (meta_of(s) & 1 != 0) != ringing {
                w.set(q.0, q.1, q.2, with_meta(id::FILAMENT, ringing as u16));
                for f in 0..6 {
                    let n = step(q, f);
                    if resonant(id_of(at(w, n))) && id_of(at(w, n)) != id::FILAMENT {
                        devices.push(n);
                    }
                }
            }
        }
    }
    devices.sort_unstable();
    devices.dedup();
    for d in devices {
        react(w, d, fx);
    }
}

/// A device looks at its inputs and decides what to do.
fn react(w: &mut World, p: Pos, fx: &mut Vec<Effect>) {
    let s = at(w, p);
    let m = meta_of(s);
    let any = |w: &World| (0..6).any(|f| arriving(w, p, f));
    match id_of(s) {
        i @ (id::LAMP | id::LAMP_ON) => {
            let want = if any(w) { id::LAMP_ON } else { id::LAMP };
            if want != i {
                w.set(p.0, p.1, p.2, want);
            }
        }
        id::DOOR_IRON => {
            let base = if m & 8 != 0 { (p.0, p.1 - 1, p.2) } else { p };
            let head = (base.0, base.1 + 1, base.2);
            let open = (0..6).any(|f| arriving(w, base, f) || arriving(w, head, f));
            if (m & 4 != 0) != open {
                for q in [base, head] {
                    let t = at(w, q);
                    if id_of(t) == id::DOOR_IRON {
                        w.set(q.0, q.1, q.2, with_meta(id::DOOR_IRON, meta_of(t) & !4 | (open as u16) << 2));
                    }
                }
                fx.push(Effect::Click(p));
            }
        }
        id::CHIME => {
            let now = any(w);
            if now && m & 1 == 0 {
                fx.push(Effect::Chime(p));
            }
            if now != (m & 1 != 0) {
                w.set(p.0, p.1, p.2, with_meta(id::CHIME, m & !1 | now as u16));
            }
        }
        // Gates answer one tick later, which also keeps loops from locking up.
        id::LOGIC_ANY | id::LOGIC_ALL | id::LOGIC_NOT | id::LOGIC_ODD => {
            if gate_wants(w, p, s) != (m & 4 != 0) {
                fx.push(Effect::Later(p, 2));
            }
        }
        id::ECHO => {
            if gate_wants(w, p, s) != (m & 4 != 0) {
                fx.push(Effect::Later(p, 4 + 4 * (m >> 3 & 3) as u64));
            }
        }
        id::PUSHER => fx.push(Effect::Later(p, 2)),
        _ => {}
    }
}

fn gate_wants(w: &World, p: Pos, s: State) -> bool {
    let front = FACING_FACE[(meta_of(s) & 3) as usize];
    let back = arriving(w, p, front ^ 1);
    let (l, r) = if front < 2 { (4, 5) } else { (0, 1) };
    let (a, b) = (arriving(w, p, l), arriving(w, p, r));
    match id_of(s) {
        id::LOGIC_ANY => back || a || b,
        id::LOGIC_ALL => {
            // Every connected side must ring, and at least one must exist.
            let wired = |f: usize| resonant(id_of(at(w, step(p, f)))) && step(p, f) != step(p, front);
            let sides = [front ^ 1, l, r];
            sides.iter().any(|&f| wired(f)) && sides.iter().all(|&f| !wired(f) || arriving(w, p, f))
        }
        id::LOGIC_NOT => !(back || a || b),
        id::LOGIC_ODD => back ^ a ^ b,
        id::ECHO => back,
        _ => false,
    }
}

/// Run a delayed reaction. Returns `true` if the block changed.
pub fn tick(w: &mut World, p: Pos, fx: &mut Vec<Effect>) -> bool {
    let s = at(w, p);
    let m = meta_of(s);
    match id_of(s) {
        id::LOGIC_ANY | id::LOGIC_ALL | id::LOGIC_NOT | id::LOGIC_ODD | id::ECHO => {
            let on = gate_wants(w, p, s);
            if on != (m & 4 != 0) {
                w.set(p.0, p.1, p.2, with_meta(id_of(s), m & !4 | (on as u16) << 2));
                return true;
            }
        }
        id::BUTTON if m & 1 != 0 => {
            w.set(p.0, p.1, p.2, with_meta(id::BUTTON, m & !1));
            fx.push(Effect::Click(p));
            return true;
        }
        id::PUSHER => return push(w, p, s, fx),
        _ => {}
    }
    false
}

/// Longest row a pusher can move.
const PUSH_LIMIT: usize = 12;

/// Extend or retract a pusher. Metadata is the facing, plus 8 when extended.
fn push(w: &mut World, p: Pos, s: State, fx: &mut Vec<Effect>) -> bool {
    let m = meta_of(s);
    let dir = (m & 7) as usize % 6;
    let out = m & 8 != 0;
    let on = (0..6).any(|f| f != dir && arriving(w, p, f));
    if on == out {
        return false;
    }
    let front = step(p, dir);
    if out {
        w.set(p.0, p.1, p.2, with_meta(id::PUSHER, dir as u16));
        if id_of(at(w, front)) == id::PUSHER_HEAD {
            w.set(front.0, front.1, front.2, id::AIR);
        }
        fx.push(Effect::Click(p));
        return true;
    }
    // Find the row of blocks to shove and the gap at its end.
    let mut row = Vec::new();
    let mut q = front;
    loop {
        let b = at(w, q);
        let d = crate::block::reg().def(b);
        if d.replaceable || crate::block::reg().fluid(b) {
            break;
        }
        let fixed = d.hardness < 0.0 || matches!(id_of(b), id::PUSHER_HEAD | id::WAYSTONE | id::WAYSTONE_TOP | id::COFFER | id::KILN | id::KILN_LIT) || (id_of(b) == id::PUSHER && meta_of(b) & 8 != 0);
        if fixed || row.len() == PUSH_LIMIT || !w.ready(q.0, q.2) {
            return false;
        }
        row.push(b);
        q = step(q, dir);
    }
    for (i, &b) in row.iter().enumerate().rev() {
        let mut to = front;
        for _ in 0..=i {
            to = step(to, dir);
        }
        w.set(to.0, to.1, to.2, b);
    }
    w.set(p.0, p.1, p.2, with_meta(id::PUSHER, dir as u16 | 8));
    w.set(front.0, front.1, front.2, with_meta(id::PUSHER_HEAD, dir as u16));
    fx.push(Effect::Click(p));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::stage;

    /// Run the network until nothing is pending.
    fn run(w: &mut World, ticks: u64) -> usize {
        let mut queue: Vec<(u64, Pos)> = Vec::new();
        let mut chimes = 0;
        for t in 0..ticks {
            let mut fx = Vec::new();
            let due: Vec<Pos> = queue.iter().filter(|q| q.0 <= t).map(|q| q.1).collect();
            queue.retain(|q| q.0 > t);
            for p in due {
                tick(w, p, &mut fx);
            }
            for p in std::mem::take(&mut w.changed) {
                update(w, p, &mut fx);
            }
            for e in fx {
                match e {
                    Effect::Later(p, d) => {
                        if !queue.iter().any(|q| q.1 == p) {
                            queue.push((t + d, p));
                        }
                    }
                    Effect::Chime(_) => chimes += 1,
                    Effect::Click(_) => {}
                }
            }
        }
        chimes
    }

    #[test]
    fn long_lines_carry_a_switch_to_a_lamp() {
        let mut w = stage(2);
        w.set(0, 0, 0, id::SWITCH);
        for x in 1..60 {
            w.set(x, 0, 0, id::FILAMENT);
        }
        w.set(60, 0, 0, id::LAMP);
        run(&mut w, 5);
        assert_eq!(w.get(60, 0, 0), id::LAMP);
        w.set(0, 0, 0, with_meta(id::SWITCH, 1));
        run(&mut w, 5);
        assert_eq!(w.get(60, 0, 0), id::LAMP_ON);
        w.set(30, 0, 0, id::AIR);
        run(&mut w, 5);
        assert_eq!(w.get(60, 0, 0), id::LAMP);
        assert_eq!(meta_of(w.get(29, 0, 0)), 1);
    }

    #[test]
    fn gates_follow_their_truth_tables() {
        // Gate faces +X: back is -X, sides are +Z and -Z.
        for (gate, table) in [(id::LOGIC_ANY, [0, 1, 1, 1]), (id::LOGIC_ALL, [0, 0, 0, 1]), (id::LOGIC_NOT, [1, 0, 0, 0]), (id::LOGIC_ODD, [0, 1, 1, 0])] {
            for bits in 0..4u16 {
                let mut w = stage(1);
                w.set(5, 0, 4, with_meta(id::SWITCH, bits & 1));
                w.set(5, 0, 6, with_meta(id::SWITCH, bits >> 1));
                w.set(5, 0, 5, with_meta(gate, 1));
                w.set(6, 0, 5, id::FILAMENT);
                w.set(7, 0, 5, id::LAMP);
                run(&mut w, 12);
                let lit = w.get(7, 0, 5) == id::LAMP_ON;
                assert_eq!(lit, table[bits as usize] == 1, "{gate} with inputs {bits:02b}");
            }
        }
    }

    #[test]
    fn a_hush_gate_loop_keeps_time() {
        let mut w = stage(1);
        // The gate feeds itself through a loop of filament, so it oscillates.
        w.set(5, 0, 5, with_meta(id::LOGIC_NOT, 1));
        for (x, z) in [(6, 5), (6, 6), (6, 7), (5, 7), (4, 7), (4, 6), (4, 5)] {
            w.set(x, 0, z, id::FILAMENT);
        }
        w.set(7, 0, 5, id::CHIME);
        let rings = run(&mut w, 100);
        assert!((15..=35).contains(&rings), "{rings} rings");
    }

    #[test]
    fn pushers_move_a_row_and_let_go() {
        let mut w = stage(1);
        w.set(5, 0, 5, with_meta(id::PUSHER, 0));
        w.set(6, 0, 5, id::MARBLE);
        w.set(7, 0, 5, id::BASALT);
        w.set(4, 0, 5, id::SWITCH);
        run(&mut w, 6);
        w.set(4, 0, 5, with_meta(id::SWITCH, 1));
        run(&mut w, 8);
        assert_eq!([6, 7, 8].map(|x| id_of(w.get(x, 0, 5))), [id::PUSHER_HEAD, id::MARBLE, id::BASALT]);
        w.set(4, 0, 5, id::SWITCH);
        run(&mut w, 8);
        assert_eq!([6, 7, 8].map(|x| id_of(w.get(x, 0, 5))), [id::AIR, id::MARBLE, id::BASALT]);
    }
}
