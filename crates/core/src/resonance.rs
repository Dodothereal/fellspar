//! Resonance: signals carried by copper filament.
//!
//! A signal is simply ringing or silent and does not fade with distance.
//! Filaments that touch form one line; a line rings while anything feeding it
//! rings. Gates read their back and sides and answer at the front.

use crate::block::{FACE_DIR, FACING_FACE, State, id, id_of, meta_of, reg, resonant, with_meta};
use crate::chunk::section_of;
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

fn step(p: Pos, f: usize) -> Pos {
    let d = FACE_DIR[f];
    (p.0 + d[0], p.1 + d[1], p.2 + d[2])
}
fn at(w: &World, p: Pos) -> State {
    w.get(p.0, p.1, p.2)
}

/// A silent output is still a connected input to an All Gate. A receiver
/// or the side of another gate has no output on this face.
fn output(s: State, f: usize) -> Option<bool> {
    let m = meta_of(s);
    match id_of(s) {
        id::CELL => Some(true),
        id::FILAMENT | id::SWITCH | id::BUTTON | id::TREADLE => Some(m & 1 != 0),
        id::LOGIC_ANY | id::LOGIC_ALL | id::LOGIC_NOT | id::LOGIC_ODD | id::ECHO => (FACING_FACE[(m & 3) as usize] == f).then_some(m & 4 != 0),
        _ => None,
    }
}

/// Signal arriving at `p` through its face `f`, from a filament or a direct feed.
fn arriving(w: &World, p: Pos, f: usize) -> bool {
    output(at(w, step(p, f)), f ^ 1) == Some(true)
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
    update_around(w, p, fx, |_, _| false);
}

/// Immediate reactions, like delayed pusher strokes, can change solid geometry.
pub(crate) fn update_around(w: &mut World, p: Pos, fx: &mut Vec<Effect>, occupied: impl Fn(Pos, State) -> bool) {
    let mut seen: FxHashSet<Pos> = FxHashSet::default();
    let mut wires = Vec::new();
    let mut devices = Vec::new();
    for q in std::iter::once(p).chain((0..6).map(|f| step(p, f))) {
        let i = id_of(at(w, q));
        if i == id::FILAMENT {
            wires.push(q);
        } else if resonant(i) {
            devices.push(q);
        }
    }
    // Slopes: filament one up or down beside the change.
    line_neighbours(w, p, |q| {
        if q.1 != p.1 {
            wires.push(q);
        }
    });

    let mut line = Vec::new();
    for start in wires {
        if !seen.insert(start) {
            continue;
        }
        // Collect the whole line and see whether anything feeds it.
        line.clear();
        line.push(start);
        let mut i = 0;
        let mut ringing = false;
        while i < line.len() {
            let q = line[i];
            i += 1;
            if !ringing {
                ringing = (0..6).any(|f| {
                    let n = at(w, step(q, f));
                    id_of(n) != id::FILAMENT && output(n, f ^ 1) == Some(true)
                });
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
                let signal = with_meta(id::FILAMENT, meta_of(s) ^ 1);
                if w.set(q.0, q.1, q.2, signal).is_none() {
                    // This column has blocks but its light is still streaming.
                    w.changed.push(q);
                    continue;
                }
                // Consume just this metadata notification here. We deliver it
                // to every receiver below. Replaying it in Sim would walk the
                // entire line once per changed wire on the following tick.
                debug_assert_eq!(w.changed.last(), Some(&q));
                w.changed.pop();
                for f in 0..6 {
                    let n = step(q, f);
                    let i = id_of(at(w, n));
                    if i != id::FILAMENT && resonant(i) {
                        devices.push(n);
                    }
                }
            }
        }
    }
    devices.sort_unstable();
    devices.dedup();
    for d in devices {
        react(w, d, fx, &occupied);
    }
}

/// A device looks at its inputs and decides what to do.
fn react(w: &mut World, p: Pos, fx: &mut Vec<Effect>, occupied: &impl Fn(Pos, State) -> bool) {
    if !w.ready(p.0, p.2) {
        w.changed.push(p);
        return;
    }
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
            iron_door(w, p, m, fx, occupied);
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
        id::PUSHER if pusher_wants(w, p, m) != (m & 8 != 0) => fx.push(Effect::Later(p, 2)),
        _ => {}
    }
}

/// Retry at the base so either half's notifications share one saved tick.
/// Recheck the live circuit each time: a short pulse may have ended by now.
fn iron_door(w: &mut World, p: Pos, m: u16, fx: &mut Vec<Effect>, occupied: &impl Fn(Pos, State) -> bool) -> bool {
    let base = if m & 8 != 0 { (p.0, p.1 - 1, p.2) } else { p };
    let head = (base.0, base.1 + 1, base.2);
    let open = (0..6).any(|f| arriving(w, base, f) || arriving(w, head, f));
    // A feed across a column boundary can still be streaming after a load.
    // Absence of terrain isn't evidence that the circuit has gone silent.
    if !open && [0, 1, 4, 5].into_iter().any(|f| {
        let q = step(base, f);
        w.column(q.0, q.2).is_none()
    }) {
        fx.push(Effect::Later(base, 10));
        return false;
    }
    if (m & 4 != 0) == open || !w.ready(base.0, base.2) {
        return false;
    }
    let halves = [(base, m & !8), (head, m | 8)];
    if halves.iter().any(|&(q, bits)| at(w, q) != with_meta(id::DOOR_IRON, bits)) {
        return false;
    }
    let next = halves.map(|(q, bits)| (q, with_meta(id::DOOR_IRON, bits ^ 4)));
    if next.iter().any(|&(q, state)| occupied(q, state)) {
        fx.push(Effect::Later(base, 4));
        return false;
    }
    for (q, state) in next {
        w.set(q.0, q.1, q.2, state);
    }
    fx.push(Effect::Click(p));
    true
}

fn gate_wants(w: &World, p: Pos, s: State) -> bool {
    let front = FACING_FACE[(meta_of(s) & 3) as usize];
    if id_of(s) == id::ECHO {
        return arriving(w, p, front ^ 1);
    }
    let (l, r) = if front < 2 { (4, 5) } else { (0, 1) };
    let inputs = [front ^ 1, l, r].map(|f| output(at(w, step(p, f)), f ^ 1));
    let any = inputs.contains(&Some(true));
    match id_of(s) {
        id::LOGIC_ANY => any,
        id::LOGIC_ALL => any && !inputs.contains(&Some(false)),
        id::LOGIC_NOT => !any,
        id::LOGIC_ODD => inputs.into_iter().flatten().fold(false, |a, b| a ^ b),
        _ => false,
    }
}

/// Run a delayed reaction. Returns `true` if the block changed.
pub fn tick(w: &mut World, p: Pos, fx: &mut Vec<Effect>) -> bool {
    tick_around(w, p, fx, |_, _| false)
}

/// The world knows about blocks, while the simulation owns moving bodies.
/// Check the complete stroke against both before moving even one block.
pub(crate) fn tick_around(w: &mut World, p: Pos, fx: &mut Vec<Effect>, occupied: impl Fn(Pos, State) -> bool) -> bool {
    let s = at(w, p);
    let m = meta_of(s);
    match id_of(s) {
        id::LOGIC_ANY | id::LOGIC_ALL | id::LOGIC_NOT | id::LOGIC_ODD | id::ECHO => {
            let on = gate_wants(w, p, s);
            if on != (m & 4 != 0) {
                return w.set(p.0, p.1, p.2, with_meta(id_of(s), m ^ 4)).is_some();
            }
        }
        id::BUTTON if m & 1 != 0 => {
            if w.set(p.0, p.1, p.2, with_meta(id::BUTTON, m & !1)).is_some() {
                fx.push(Effect::Click(p));
                return true;
            }
        }
        id::DOOR_IRON => return iron_door(w, p, m, fx, &occupied),
        id::PUSHER => return push(w, p, s, fx, occupied),
        _ => {}
    }
    false
}

/// Longest row a pusher can move.
const PUSH_LIMIT: usize = 12;

fn pusher_wants(w: &World, p: Pos, m: u16) -> bool {
    let dir = (m & 7) as usize % 6;
    (0..6).any(|f| f != dir && arriving(w, p, f))
}

fn fixed(s: State) -> bool {
    // Inventories and release timers belong to positions. Multi-block
    // structures cannot be split by moving just the half in this row.
    match id_of(s) {
        id::PUSHER_HEAD | id::DOOR | id::DOOR_IRON | id::WAYSTONE | id::WAYSTONE_TOP | id::COFFER | id::KILN | id::KILN_LIT => true,
        id::PUSHER => meta_of(s) & 8 != 0,
        id::BUTTON | id::TREADLE => meta_of(s) & 1 != 0,
        _ => reg().def(s).hardness < 0.0,
    }
}

/// Extend or retract a pusher. Metadata is the facing, plus 8 when extended.
fn push(w: &mut World, p: Pos, s: State, fx: &mut Vec<Effect>, occupied: impl Fn(Pos, State) -> bool) -> bool {
    let m = meta_of(s);
    let dir = (m & 7) as usize % 6;
    let out = m & 8 != 0;
    if pusher_wants(w, p, m) == out || !w.ready(p.0, p.2) {
        return false;
    }
    let ready = |w: &World, q: Pos, fx: &mut Vec<Effect>| {
        if w.ready(q.0, q.2) {
            return true;
        }
        // A pending light pass can finish without another block edit. Keep
        // the powered stroke pending, without polling empty world borders.
        if out || w.column(q.0, q.2).is_some() {
            fx.push(Effect::Later(p, 10));
        }
        false
    };
    let front = step(p, dir);
    if out {
        if !ready(w, front, fx) {
            return false;
        }
        w.set(p.0, p.1, p.2, with_meta(id::PUSHER, m & !8));
        if at(w, front) == with_meta(id::PUSHER_HEAD, dir as u16) {
            w.set(front.0, front.1, front.2, id::AIR);
        }
        fx.push(Effect::Click(p));
        return true;
    }
    // Check every destination before the first write. Unlit terrain and
    // space above the ceiling can read as air but reject World::set.
    let mut count = 0;
    let mut q = front;
    let mut incoming = with_meta(id::PUSHER_HEAD, dir as u16);
    loop {
        if section_of(q.1).is_none() || !ready(w, q, fx) {
            return false;
        }
        if occupied(q, incoming) {
            // Moving away needn't cause any block change. Retry as long as
            // the circuit remains powered, at a modest rate.
            fx.push(Effect::Later(p, 4));
            return false;
        }
        let b = at(w, q);
        incoming = b;
        if reg().def(b).replaceable {
            break;
        }
        if count == PUSH_LIMIT || fixed(b) {
            return false;
        }
        count += 1;
        q = step(q, dir);
    }
    while q != front {
        let from = step(q, dir ^ 1);
        w.set(q.0, q.1, q.2, at(w, from));
        q = from;
    }
    w.set(p.0, p.1, p.2, with_meta(id::PUSHER, m | 8));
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

    #[test]
    fn all_gate_only_counts_connections_that_can_feed_it() {
        let mut w = stage(0);
        let p = (5, 0, 5);
        let gate = with_meta(id::LOGIC_ALL, 1);
        w.set(5, 0, 5, gate);
        w.set(4, 0, 5, id::CELL);
        w.set(5, 0, 4, id::LAMP);
        w.set(5, 0, 6, with_meta(id::ECHO, 1));
        assert!(gate_wants(&w, p, gate));
        w.set(5, 0, 6, with_meta(id::ECHO, 2));
        assert!(!gate_wants(&w, p, gate), "a connected silent Echo still counts");
        w.set(5, 0, 6, with_meta(id::ECHO, 2 | 4));
        assert!(gate_wants(&w, p, gate));
        w.set(5, 0, 6, id::AIR);
        w.set(4, 0, 5, id::AIR);
        assert!(!gate_wants(&w, p, gate));
    }

    #[test]
    fn echo_preserves_its_delay_and_rechecks_the_input_before_firing() {
        let mut w = stage(0);
        let p = (5, 0, 5);
        for delay in 0..4 {
            let echo = with_meta(id::ECHO, 1 | (delay << 3));
            w.set(5, 0, 5, echo);
            w.set(4, 0, 5, id::CELL);
            let mut fx = Vec::new();
            update(&mut w, p, &mut fx);
            assert_eq!(fx, [Effect::Later(p, 4 + 4 * u64::from(delay))]);
            w.set(4, 0, 5, id::AIR);
            assert!(!tick(&mut w, p, &mut fx));
            w.set(4, 0, 5, id::CELL);
            assert!(tick(&mut w, p, &mut fx));
            assert_eq!(at(&w, p), with_meta(id::ECHO, meta_of(echo) | 4));
        }
    }

    #[test]
    fn a_large_connected_floor_rings_and_goes_silent_as_one_line() {
        let mut w = stage(1);
        for x in -16..49 {
            for z in -16..49 {
                w.set(x, 0, z, id::FILAMENT);
            }
        }
        let switch = (-17, 0, -16);
        w.set(49, 0, 48, id::CHIME);
        for on in [1, 0] {
            w.set(switch.0, switch.1, switch.2, with_meta(id::SWITCH, on));
            w.changed.clear();
            let other = (3, 3, 3);
            w.set(other.0, other.1, other.2, with_meta(id::SWITCH, on));
            let mut fx = Vec::new();
            update(&mut w, switch, &mut fx);
            assert_eq!(meta_of(w.get(48, 0, 48)), on);
            assert_eq!(meta_of(w.get(49, 0, 48)), on);
            assert_eq!(fx.len(), on as usize);
            assert_eq!(w.changed, [other, (49, 0, 48)], "only wire notifications were consumed");
        }
    }

    #[test]
    fn a_full_row_moves_once_in_each_direction_and_never_duplicates() {
        let p = (16, 16, 16);
        for dir in 0..6 {
            let mut w = stage(0);
            let mut fx = Vec::new();
            let source = step(p, dir ^ 1);
            w.set(source.0, source.1, source.2, id::CELL);
            w.set(p.0, p.1, p.2, with_meta(id::PUSHER, dir as u16));
            let mut q = p;
            let mut row = Vec::new();
            for i in 0..PUSH_LIMIT {
                q = step(q, dir);
                let s = with_meta(id::BASALT_PILLAR, i as u16 % 3);
                w.set(q.0, q.1, q.2, s);
                row.push((step(q, dir), s));
            }
            let end = step(q, dir);
            w.set(end.0, end.1, end.2, id::MARBLE);
            w.changed.clear();
            assert!(!tick(&mut w, p, &mut fx));
            assert!(w.changed.is_empty() && fx.is_empty());
            w.set(end.0, end.1, end.2, id::AIR);
            assert!(tick(&mut w, p, &mut fx));
            assert_eq!(at(&w, step(p, dir)), with_meta(id::PUSHER_HEAD, dir as u16));
            assert!(!tick(&mut w, p, &mut fx));
            w.set(source.0, source.1, source.2, id::AIR);
            assert!(tick(&mut w, p, &mut fx));
            assert_eq!(at(&w, step(p, dir)), id::AIR);
            assert_eq!(fx, [Effect::Click(p), Effect::Click(p)]);
            for (dest, s) in row {
                assert_eq!(at(&w, dest), s);
            }
            assert_eq!(at(&w, step(end, dir)), id::AIR);
        }
    }

    #[test]
    fn pusher_checks_the_last_gap_before_moving_anything() {
        use crate::chunk::{ColPos, Y_MAX};
        let mut w = stage(1);
        w.set(29, 0, 5, id::CELL);
        w.set(30, 0, 5, id::PUSHER);
        w.set(31, 0, 5, id::MARBLE);
        let col = ColPos::new(1, 0);
        let light = w.columns.get_mut(&col).unwrap().light.take();
        let mut fx = Vec::new();
        w.changed.clear();
        assert!(!tick(&mut w, (30, 0, 5), &mut fx));
        assert_eq!(fx, [Effect::Later((30, 0, 5), 10)]);
        assert!(w.changed.is_empty());
        w.columns.get_mut(&col).unwrap().light = light;
        assert!(tick(&mut w, (30, 0, 5), &mut fx));
        assert_eq!(w.get(32, 0, 5), id::MARBLE);

        w.set(5, Y_MAX - 3, 5, id::CELL);
        w.set(5, Y_MAX - 2, 5, with_meta(id::PUSHER, 2));
        w.set(5, Y_MAX - 1, 5, id::BASALT);
        w.changed.clear();
        fx.clear();
        assert!(!tick(&mut w, (5, Y_MAX - 2, 5), &mut fx));
        assert!(fx.is_empty() && w.changed.is_empty());
    }

    #[test]
    fn retraction_waits_for_the_head_and_leaves_an_opposing_head_alone() {
        use crate::chunk::ColPos;
        let mut w = stage(1);
        let p = (31, 0, 5);
        w.set(31, 0, 5, with_meta(id::PUSHER, 8));
        w.set(32, 0, 5, id::PUSHER_HEAD);
        let col = ColPos::new(1, 0);
        let away = w.columns.remove(&col).unwrap();
        let mut fx = Vec::new();
        assert!(!tick(&mut w, p, &mut fx));
        assert_eq!(fx, [Effect::Later(p, 10)]);
        assert_eq!(at(&w, p), with_meta(id::PUSHER, 8));
        w.columns.insert(col, away);
        assert!(tick(&mut w, p, &mut fx));
        assert_eq!(w.get(32, 0, 5), id::AIR);
        w.set(31, 0, 5, with_meta(id::PUSHER, 8));
        w.set(32, 0, 5, with_meta(id::PUSHER_HEAD, 1));
        assert!(tick(&mut w, p, &mut fx));
        assert_eq!(w.get(32, 0, 5), with_meta(id::PUSHER_HEAD, 1));
    }

    #[test]
    fn pusher_does_not_split_doors_or_displace_machine_contents() {
        let mut w = stage(0);
        w.set(4, 0, 5, id::CELL);
        w.set(5, 0, 5, id::PUSHER);
        w.set(6, 0, 5, id::MARBLE);
        for fixed in [
            id::DOOR, with_meta(id::DOOR_IRON, 8), id::WAYSTONE, id::KILN_LIT, id::COFFER, with_meta(id::PUSHER, 8), id::PUSHER_HEAD,
            with_meta(id::BUTTON, 1), with_meta(id::TREADLE, 1),
        ] {
            w.set(7, 0, 5, fixed);
            w.changed.clear();
            let mut fx = Vec::new();
            assert!(!tick(&mut w, (5, 0, 5), &mut fx), "{fixed}");
            assert!(fx.is_empty() && w.changed.is_empty());
        }
    }
}
