//! The aimed block has already paid its normal mining cost. Cut the rest
//! of the face only when tunnelling through natural ground.

use super::*;

// Use the save-stable terrain groups. A pick can also harvest worked stone,
// machines and court mechanisms, which must be targeted individually.
fn terrain(s: State) -> bool {
    matches!(id_of(s),
        id::FELLSTONE..=id::MARBLE | id::CINDERROCK..=id::GLOWMOSS
        | id::CRYSTAL_CYAN | id::CRYSTAL_ROSE | id::HEATHER_SWARD..=id::JASPER)
}

impl Sim {
    pub(in crate::sim) fn drill_face(&mut self, (x, y, z): Pos, centre: State, face: usize) {
        if !terrain(centre) { return; }

        // Cut the four edges before the corners if the drill is nearly spent.
        for (u, v) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)] {
            let held = self.player.holding();
            if held.is_empty() { break; }
            let p = match face {
                0 | 1 => (x, y + v, z + u),
                2 | 3 => (x + u, y, z + v),
                _ => (x + u, y + v, z),
            };
            if !self.world.ready(p.0, p.2) || self.machines.contains_key(&p) { continue; }
            let s = self.world.get(p.0, p.1, p.2);
            if !terrain(s) || reg().def(s).hardness <= 0.0 || !item::harvests(s, &held) { continue; }
            self.break_block(p, s, true);
            self.use_up();
            self.player.exhaust(0.01);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{physics::tests::stage, player::Intent};

    fn miner() -> Sim {
        let mut p = Player::new(DVec3::new(0.5, 0.0, 11.5), Mode::Wander);
        p.held = 4;
        p.pack.slots[p.held] = Stack::new(it::EMBER_DRILL, 1);
        p.yaw = 0.0;
        p.pitch = 0.0;
        p.contact.floor = true;
        let mut s = Sim::new(stage(1), p);
        s.rules.spawns = false;
        s
    }

    // The left edge is across a column boundary at negative x.
    fn wall() -> Sim {
        let mut s = miner();
        for x in -1..=1 {
            for y in 0..=2 {
                s.world.set(x, y, 8, id::FELLSTONE);
            }
        }
        s.world.changed.clear();
        assert_eq!(s.target().unwrap().block, [0, 1, 8]);
        s
    }

    #[test]
    fn holding_primary_cuts_exactly_one_layer_on_each_of_the_six_faces() {
        for (face, normal) in FACE_DIR.into_iter().enumerate() {
            let mut s = miner();
            let look = -DVec3::from_array(normal.map(f64::from));
            s.player.pos = DVec3::splat(8.5) - look * 4.0 - DVec3::Y * s.player.eye_height();
            s.player.yaw = look.x.atan2(-look.z) as f32;
            s.player.pitch = look.y.asin() as f32;
            for x in 7..=9 {
                for y in 7..=9 {
                    for z in 7..=9 {
                        s.world.set(x, y, z, id::FELLSTONE);
                    }
                }
            }
            s.world.changed.clear();
            let h = s.target().unwrap();
            assert_eq!(h.face, face);
            s.strike(0.05, true);
            assert!(s.mining.is_some() && s.world.changed.is_empty());
            assert_eq!(s.player.holding().wear, 0);
            for _ in 0..20 {
                if s.mining.is_none() { break; }
                s.strike(0.05, false);
            }
            assert!(s.mining.is_none());
            assert_eq!(s.player.holding().wear, 9);
            assert_eq!(s.world.changed.len(), 9);
            assert_eq!(s.events.iter().filter(|e| matches!(e, Event::Broke { .. })).count(), 9);
            for x in 7..=9 {
                for y in 7..=9 {
                    for z in 7..=9 {
                        let front = [x, y, z][face / 2] == h.block[face / 2];
                        assert_eq!(s.world.get(x, y, z), if front { id::AIR } else { id::FELLSTONE });
                    }
                }
            }
        }
    }

    #[test]
    fn a_forged_drill_follows_the_hit_face_even_at_a_shallow_angle() {
        let mut s = wall();
        s.world.set(1, 0, 8, id::ANVIL);
        s.world.set(0, 2, 8, id::RUBBLE);
        s.world.set(-1, 1, 8, id::AIR);
        s.world.changed.clear();
        s.player.pack.remove(it::EMBER_DRILL, 1);
        let plan = recipe::RECIPES.iter().find(|r| r.out.id == it::EMBER_DRILL).unwrap();
        for need in &plan.needs { s.give(Stack::new(need.any[0], need.n)); }
        assert!(s.craft(plan));
        s.player.held = s.player.pack.slots.iter().position(|v| v.id == it::EMBER_DRILL).unwrap();

        // The ray travels farther along X but enters the wall through +Z.
        s.player.pos = DVec3::new(4.0, 0.0, 11.0);
        s.player.yaw = (-3.5_f32).atan2(2.0);
        let h = s.target().unwrap();
        assert_eq!((h.block, h.face), ([0, 1, 8], 4));
        s.strike(0.2, true);
        assert_eq!(s.world.changed.len(), 6);
        assert_eq!(s.player.holding().wear, 6);
        assert_eq!(s.creatures.len(), 6);
        assert_eq!(s.world.get(1, 0, 8), id::ANVIL);
        assert_eq!(s.world.get(0, 2, 8), id::RUBBLE);
    }

    #[test]
    fn terrain_yields_normal_pickups_and_charges_only_the_work_done() {
        let mut s = wall();
        s.world.set(-1, 0, 8, id::STARSTEEL_SEAM);
        s.world.set(0, 2, 8, id::ASH_SWARD);
        s.world.set(1, 2, 8, id::JASPER);
        s.world.set(0, 0, 8, id::CRYSTAL_ROSE);
        let seconds = item::break_time(id::FELLSTONE, &s.player.holding()).unwrap();
        let before = s.player.hunger;
        s.strike(1.0, true);
        assert!((before - s.player.hunger - (seconds * 0.02 + 9.0 * 0.01)).abs() < 0.00002);
        assert_eq!(s.creatures.len(), 9);
        for c in &mut s.creatures {
            assert_eq!(c.kind, Kind::Drop);
            c.age = 1.0;
            c.pos = s.player.pos + DVec3::Y * 0.8;
        }
        s.step();
        assert_eq!(s.player.pack.count(id::RUBBLE), 5);
        for b in [it::RAW_STARSTEEL, id::LOAM, id::JASPER, id::CRYSTAL_ROSE] {
            assert_eq!(s.player.pack.count(b), 1);
        }
    }

    #[test]
    fn crouching_at_completion_other_picks_and_shape_stay_single_block() {
        for (tool, sneak, mode) in [
            (it::EMBER_DRILL, true, Mode::Wander),
            (it::STARSTEEL_PICK, false, Mode::Wander),
            (it::EMBER_DRILL, false, Mode::Shape),
        ] {
            let mut s = wall();
            s.player.mode = mode;
            s.player.pack.slots[s.player.held] = Stack::new(tool, 1);
            if sneak {
                s.strike(0.05, true);
                s.player.travel(&s.world, Intent { sneak: true, ..Default::default() }, DT);
                assert!(s.player.sneaking && s.mining.is_some());
            }
            s.strike(1.0, !sneak);
            assert_eq!(s.world.changed, [(0, 1, 8)]);
            assert_eq!(s.player.holding().wear, u16::from(mode == Mode::Wander));
            assert_eq!(s.creatures.len(), usize::from(mode == Mode::Wander));
        }
    }

    #[test]
    fn one_use_per_block_stopping_immediately_when_the_drill_breaks() {
        for remaining in 1..=9 {
            let mut s = wall();
            s.player.pack.slots[s.player.held].wear = s.player.holding().def().wear - remaining;
            s.strike(1.0, true);
            assert!(s.player.holding().is_empty());
            assert_eq!(s.world.changed[0], (0, 1, 8));
            assert_eq!(s.world.changed.len(), remaining as usize);
            assert_eq!(s.creatures.len(), remaining as usize);
            assert_eq!(s.events.iter().filter(|e| matches!(e, Event::ToolBroke)).count(), 1);
            assert!(matches!(s.events.last(), Some(Event::ToolBroke)));
        }
    }

    #[test]
    fn unbreakable_and_worked_blocks_and_machine_contents_are_safe() {
        let mut s = wall();
        let protected = [
            (-1, 0, id::UNDERBONE), (-1, 1, with_meta(id::COFFER, 2)), (-1, 2, id::FELL_BRICK),
            (0, 0, id::WAYSTONE), (0, 2, id::KILN_CREST),
            (1, 0, id::EMBERFLOW), (1, 1, with_meta(id::KILN_LIT, 1)), (1, 2, id::PUSHER),
        ];
        for (x, y, state) in protected { s.world.set(x, y, 8, state); }
        let mut inv = Inventory::with_size(1);
        inv.slots[0] = Stack::new(it::FELLSPAR, 3);
        s.machines.insert((-1, 1, 8), Machine::Coffer(inv));
        s.world.changed.clear();
        s.strike(1.0, true);
        assert_eq!(s.world.changed, [(0, 1, 8)]);
        for (x, y, state) in protected { assert_eq!(s.world.get(x, y, 8), state); }
        let Machine::Coffer(inv) = &s.machines[&(-1, 1, 8)] else { panic!() };
        assert_eq!(inv.count(it::FELLSPAR), 3);
        assert_eq!(s.player.holding().wear, 1);
        assert_eq!(s.creatures.len(), 1);
        assert_eq!(s.creatures[0].item, Stack::new(id::RUBBLE, 1));
    }

    #[test]
    fn targeting_a_building_or_plant_cannot_trigger_a_free_excavation() {
        for centre in [id::FELL_BRICK, id::SUN_GRASS, id::UNDERBONE] {
            let mut s = wall();
            s.world.set(0, 1, 8, centre);
            s.world.changed.clear();
            s.strike(1.0, true);
            if centre == id::UNDERBONE {
                assert!(s.world.changed.is_empty() && s.creatures.is_empty());
            } else {
                assert_eq!(s.world.changed, [(0, 1, 8)]);
            }
            assert_eq!(s.player.holding().wear, u16::from(centre == id::FELL_BRICK));
        }
    }

    #[test]
    fn missing_or_unlit_columns_cannot_produce_phantom_drops_or_wear() {
        for missing in [false, true] {
            let mut s = wall();
            let left = ColPos::of_block(-1, 8);
            if missing {
                s.world.columns.remove(&left);
            } else {
                s.world.columns.get_mut(&left).unwrap().light = None;
            }
            s.strike(1.0, true);
            assert_eq!(s.world.changed.len(), 6);
            assert_eq!(s.creatures.len(), 6);
            assert_eq!(s.player.holding().wear, 6);
            if !missing {
                for y in 0..=2 { assert_eq!(s.world.get(-1, y, 8), id::FELLSTONE); }
            }
        }
        let mut s = wall();
        s.world.columns.get_mut(&ColPos::of_block(0, 8)).unwrap().light = None;
        assert!(s.target().is_some());
        s.strike(1.0, true);
        assert!(s.mining.is_none() && s.world.changed.is_empty() && s.creatures.is_empty());
        assert_eq!(s.player.holding().wear, 0);
    }
}
