use super::*;
use crate::light::light_column;
use crate::physics::tests::stage;
use crate::world::Loaded;
use crate::worldgen::column::generate;
use std::sync::Arc;

/// Real terrain with the same lighting border as a streamed world. Moving
/// this window keeps the population alive while its old terrain unloads.
fn load(w: &mut World, x: i32, z: i32) {
    let centre = ColPos::of_block(x, z);
    w.columns.retain(|p, _| (p.x - centre.x).abs() <= 2 && (p.z - centre.z).abs() <= 2);
    for dz in -2..=2 {
        for dx in -2..=2 {
            let p = centre.offset(dx, dz);
            w.columns.entry(p).or_insert_with(|| Loaded {
                col: Arc::new(generate(&w.generator, p)), light: None, rev: 0, edited: 0, unsaved: false, shown: 0,
            });
        }
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            let p = centre.offset(dx, dz);
            if w.columns[&p].light.is_some() { continue; }
            let light = light_column(&std::array::from_fn(|i| &*w.columns[&p.offset(i as i32 % 3 - 1, i as i32 / 3 - 1)].col));
            w.columns.get_mut(&p).unwrap().light = Some(Arc::new(light));
        }
    }
}

fn visible(s: &Sim, c: &Creature) -> bool {
    let eye = s.player.eye();
    let centre = c.pos + DVec3::Y * c.kind.traits().body.height * 0.65;
    let d = centre - eye;
    !c.kind.traits().hostile && d.length() < 36.0 && d.normalize().dot(s.player.look()) > 0.80 && physics::player_sight(&s.world, eye, centre)
}

fn advance(s: &mut Sim, ticks: usize) {
    for _ in 0..ticks {
        s.step();
        assert!(s.creatures.iter().filter(|c| c.kind.is_living()).count() <= s.rules.crowd);
        for c in s.creatures.iter().filter(|c| c.age == 0.0 && c.kind.is_living()) {
            let p = c.pos.floor().as_ivec3();
            let t = c.kind.traits();
            assert!(s.world.ready(p.x, p.z));
            assert!(!t.body.stuck(&s.world, c.pos));
            let clearance = if t.hostile { 26.0 } else if s.tick == 1 { 10.0 } else { 20.0 };
            assert!((c.pos - s.player.pos).with_y(0.0).length() >= clearance);
            assert_eq!(t.body.fluid(&s.world, c.pos).map(|v| v.0), t.swims.then_some(id::WATER));
            if !t.swims && !t.flies {
                assert!(reg().solid(s.world.get(p.x, p.y - 1, p.z)));
            }
            assert!(!t.hostile || s.player.mode == Mode::Wander);
        }
    }
}

#[test]
fn player_visibility_respects_foliage_and_fluid_height_without_changing_ai_sight() {
    let mut w = stage(0);
    let eye = DVec3::new(2.5, 1.5, 4.5);
    let target = eye.with_x(10.5);
    w.set(3, 1, 4, id::GLASS);
    w.set(4, 1, 4, id::CAVE_FERN);
    assert!(physics::player_sight(&w, eye, target));
    for block in [id::DUSK_LEAF, id::WATER, id::SEA_RIBBON, id::EMBERFLOW, with_meta(id::WATER, 1)] {
        w.set(6, 1, 4, block);
        assert!(physics::sight(&w, eye, target));
        assert!(!physics::player_sight(&w, eye, target), "block {block}");
    }
    // The last cell is flowing water, six eighths of a block tall.
    assert!(physics::player_sight(&w, eye.with_y(1.8), target.with_y(1.8)));
}

#[test]
fn hidden_residents_do_not_satisfy_the_forward_survey() {
    let mut player = Player::new(DVec3::new(0.5, 0.0, 0.5), Mode::Shape);
    player.yaw = 0.0;
    let mut s = Sim::new(stage(1), player);
    s.tick = 10;
    s.rules.crowd = 12; // Four nearby residents meet the local target, with room for two more.
    for z in [-5, -6] {
        for y in 0..=1 {
            s.world.set(0, y, z, id::DUSK_LEAF);
        }
    }
    for z in [-9, -12, -15, -18] {
        s.creatures.push(Creature::new(Kind::Tuftling, DVec3::new(0.5, 0.0, z as f64 + 0.5), 1));
    }
    assert!(!s.creatures.iter().any(|c| visible(&s, c)));
    s.populate();
    assert!(s.creatures.iter().any(|c| visible(&s, c)));
    assert!((5..=6).contains(&s.creatures.len()));
}

#[test]
fn schools_spawn_below_the_surface_but_only_count_for_a_submerged_viewer() {
    let mut w = stage(1);
    for loaded in w.columns.values_mut() {
        let col = Arc::make_mut(&mut loaded.col);
        col.blocks[section_of(0).unwrap()] = Arc::new(Blocks::Uniform(id::WATER));
        col.sky = Arc::new([CS as i16; CS2]);
    }
    w.set(0, 31, 0, id::FELLSTONE);
    let mut s = Sim::new(w, Player::new(DVec3::new(0.5, 32.0, 0.5), Mode::Shape));
    s.tick = 1;
    s.nearby(1, 6, true, true);
    assert!(s.creatures.is_empty());
    s.nearby(1, 6, true, false);
    assert!(!s.creatures.is_empty());
    assert!(s.creatures.iter().all(|c| c.kind.traits().swims && !visible(&s, c)));

    s.creatures.clear();
    s.player.relocate(DVec3::new(0.5, 29.0, 0.5));
    s.nearby(1, 6, true, true);
    assert!(s.creatures.iter().any(|c| visible(&s, c)));
}

#[test]
fn first_view_has_visible_wildlife_in_each_realm() {
    // Surface coordinates after the game's find_start and finish_landing.
    for (seed, sx, sz) in [(2026, -56, -10), (1, 3, -40), (42, -149, 39), (0, -236, -4), (77, -18, 66)] {
        for dimension in Dimension::ALL {
            let mut w = World::in_dimension(seed, dimension);
            let (x, z) = if dimension == Dimension::Surface { (sx, sz) } else { (0, 0) };
            load(&mut w, x, z);
            let pos = DVec3::new(x as f64 + 0.5, w.ground(x, z).unwrap() as f64 + 0.02, z as f64 + 0.5);
            for mode in [Mode::Wander, Mode::Shape] {
                for night in [false, true] {
                    let mut player = Player::new(pos, mode);
                    if dimension != Dimension::Surface {
                        player.yaw = 0.0;
                        player.pitch = -8f32.to_radians();
                    }
                    let mut s = Sim::new(w, player);
                    s.days = if night { 0.9 } else { 0.34 };
                    advance(&mut s, 1);
                    let seen = s.creatures.iter().filter(|c| visible(&s, c)).count();
                    let species: FxHashSet<_> = s.creatures.iter().map(|c| c.kind).collect();
                    assert!(seen >= 2 && s.creatures.len() >= 3, "{seed} {dimension:?} {mode:?} night={night}, {seen} visible");
                    assert!(species.len() >= 2, "{seed} {dimension:?} {mode:?} night={night}: {species:?}");
                    assert!(s.creatures.iter().all(|c| !c.kind.traits().hostile));
                    if seed == 2026 {
                        advance(&mut s, 60);
                        assert!(s.creatures.iter().any(|c| visible(&s, c)));
                    }
                    w = s.world;
                }
            }
        }
    }
}

#[test]
fn new_terrain_keeps_receiving_animals_with_a_full_crowd() {
    for dimension in Dimension::ALL {
        let mut w = World::in_dimension(2026, dimension);
        let start = if dimension == Dimension::Surface { DVec3::new(-55.5, 5.02, -9.5) } else { w.generator.arrival() };
        let (x, z) = (start.x.floor() as i32, start.z.floor() as i32);
        for mode in [Mode::Shape, Mode::Wander] {
            for night in [false, true] {
                load(&mut w, x, z);
                let mut player = Player::new(start, mode);
                player.yaw = 0.0;
                let mut s = Sim::new(w, player);
                s.rules.crowd = 24;
                s.days = if night { 0.9 } else { 0.34 };
                advance(&mut s, 140);
                let mut sightings = 0;
                for dz in [24, 48, 64, 90] {
                    load(&mut s.world, x, z - dz);
                    // The foundry path passes under a high roof.
                    let y = if dimension == Dimension::Cinder && dz <= 72 { 18 } else { s.world.ground(x, z - dz).unwrap() };
                    s.player.relocate(DVec3::new(start.x, y as f64 + 0.02, start.z - dz as f64));
                    advance(&mut s, 20);
                    assert!(s.creatures.iter().any(|c| !c.kind.traits().hostile && c.pos.distance(s.player.pos) < 36.0));
                    sightings += usize::from(s.creatures.iter().any(|c| visible(&s, c)));
                }
                assert!(sightings >= 2, "{dimension:?} {mode:?} night={night}, wildlife visible at {sightings}/4 stops");
                w = s.world;
            }
        }
    }
}

#[test]
fn cold_forests_wetlands_and_oceans_have_distinct_residents() {
    for (x, z, expected) in [
        (-3000, 51, Kind::Ribbonray),
        (-459, 509, Kind::Frostfox),
        (-3000, -2661, Kind::Bramblehart),
        (-3000, 2085, Kind::Stiltstrider),
        (-1870, -3000, Kind::Sailwing),
    ] {
        let mut w = World::new(2026);
        load(&mut w, x, z);
        let y = w.ground(x, z).unwrap().max(-2);
        let pos = DVec3::new(x as f64 + 0.5, y as f64 + 0.02, z as f64 + 0.5);
        let mut s = Sim::new(w, Player::new(pos, Mode::Shape));
        advance(&mut s, 60);
        let kinds: FxHashSet<_> = s.creatures.iter().map(|c| c.kind).collect();
        assert!(kinds.contains(&expected), "expected {expected:?} at {pos:?}, found {kinds:?}");
        if expected == Kind::Ribbonray {
            assert!(kinds.contains(&Kind::Glimmerfin));
            assert!(kinds.contains(&Kind::Sailwing));
            for c in &s.creatures {
                let t = c.kind.traits();
                let fluid = t.body.fluid(&s.world, c.pos).map(|v| v.0);
                if c.kind == Kind::Sailwing {
                    assert!(c.pos.y > SEA as f64 && fluid.is_none());
                } else {
                    assert!(t.swims && fluid == Some(id::WATER));
                }
            }
        }
    }
}

#[test]
fn reject_obstructed_or_unsafe_habitat_even_at_the_edge_of_a_body() {
    let mut s = Sim::new(stage(0), Player::new(DVec3::new(16.5, 0.0, 16.5), Mode::Shape));
    let pick = |s: &Sim, roll| s.habitat(3, 5, 3, roll, true).map(|a| a.kind);
    assert_eq!(pick(&s, 110), Some(Kind::Mossback));
    s.world.set(2, 0, 3, id::EMBERFLOW);
    assert_eq!(pick(&s, 110), None);
    s.world.set(2, 0, 3, id::AIR);
    s.world.set(3, 2, 3, id::GLASS);
    assert_eq!(pick(&s, 0), None);
    s.world.set(3, 2, 3, id::AIR);
    s.world.set(3, 0, 3, id::WATER);
    assert_eq!(pick(&s, 0), None);
    s.world.set(3, 1, 3, id::WATER);
    assert_eq!(pick(&s, 110), Some(Kind::Glimmerfin));
    assert_eq!(pick(&s, 0), None);
    for x in 2..=4 {
        for z in 2..=4 {
            s.world.set(x, 0, z, id::WATER);
            s.world.set(x, 1, z, id::WATER);
        }
    }
    assert_eq!(pick(&s, 0), Some(Kind::Ribbonray));
    s.world.set(4, 1, 3, with_meta(id::WATER, 7));
    assert_eq!(pick(&s, 0), None);
    assert!(s.habitat(31, 0, 6, 110, true).is_none());
    s.world.columns.get_mut(&ColPos::new(0, 0)).unwrap().light = None;
    assert_eq!(pick(&s, 110), None);
}

#[test]
fn limits_apply_per_member_and_hunters_keep_their_own_budget() {
    let mut s = Sim::new(stage(4), Player::new(DVec3::ZERO, Mode::Wander));
    s.days = 0.9;
    s.rules.spawns = false;
    advance(&mut s, 10);
    assert!(s.creatures.is_empty());
    s.rules.spawns = true;
    s.rules.crowd = 1;
    advance(&mut s, 30);
    assert_eq!(s.creatures.len(), 1);
    assert!(!s.creatures[0].kind.traits().hostile);
    s.rules.crowd = 140;
    advance(&mut s, 220);
    let hunters = s.creatures.iter().filter(|c| c.kind.traits().hostile).count();
    assert!((1..=35).contains(&hunters));
    for n in [7, 2, 0] {
        s.rules.crowd = n;
        // A live setting change takes effect on the next half-second survey.
        for _ in 0..10 { s.step(); }
        assert!(s.creatures.len() <= n);
    }
}

#[test]
fn walking_into_new_columns_can_disable_and_restore_wildlife() {
    use crate::player::Intent;

    let start = DVec3::new(-55.5, 5.02, -9.5);
    let mut s = Sim::new(World::new(2026), Player::new(start, Mode::Wander));
    let mut loaded = None;
    for density in [24, 0, 7] {
        s.rules.crowd = density;
        let mut seen = 0;
        let mut near = 0;
        for i in 0..240 {
            let p = s.player.pos.floor().as_ivec3();
            let col = ColPos::of_block(p.x, p.z);
            if loaded != Some(col) {
                load(&mut s.world, p.x, p.z);
                loaded = Some(col);
            }
            // Same six movement substeps per world tick as a 120 Hz session.
            for _ in 0..6 {
                let jump = s.player.contact.wall || s.player.wading.is_some();
                let walk = Intent { forward: 1.0, jump, ..Intent::default() };
                if let Some(drop) = s.player.travel(&s.world, walk, DT / 6.0) {
                    s.landed(drop);
                }
            }
            s.events.clear();
            s.step();
            if i < 10 { continue; } // Allow a survey to apply the new budget.
            let mut wildlife = s.creatures.iter().filter(|c| c.kind.is_living() && !c.kind.traits().hostile);
            if density == 0 {
                assert!(wildlife.next().is_none());
                assert!(!s.events.iter().any(|e| matches!(e, Event::Voice { .. })));
            } else {
                near += usize::from(wildlife.clone().any(|c| c.pos.distance(s.player.pos) < NEAR));
                seen += usize::from(wildlife.any(|c| visible(&s, c)));
            }
        }
        if density > 0 {
            assert!(near > 180 && seen > 20, "density {density}, {near} nearby ticks, {seen} visible ticks");
        }
    }
    assert!(s.player.pos.distance(start) > 90.0 && !s.player.dead);
}
