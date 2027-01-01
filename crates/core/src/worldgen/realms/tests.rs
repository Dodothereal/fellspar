use super::*;
use crate::block::{id_of, meta_of};
use crate::chunk::*;
use crate::player::{Intent, Mode, Player};
use crate::sim::{Event, Sim};
use crate::world::{Loaded, World};
use crate::worldgen::{column::generate, far, ruins};
use std::sync::Arc;

#[test]
fn bounded_sky_and_shade_scans_match_full_columns() {
    // Alternate dimensions on the same thread, including bridges, the mine,
    // overhanging leaves and the open space below a satellite.
    for (cx, cz) in [(0, -2), (1, 0), (-1, -3), (3, 0), (1, -2), (26, -19)] {
        for d in Dimension::ALL {
            let c = generate(&Generator::in_dimension(2026, d), ColPos::new(cx, cz));
            for i in 0..CS2 {
                let (x, z) = (i % CS, i / CS);
                let sky = c.scan_sky(x, z);
                assert_eq!(c.sky[i], sky);
                if d == Dimension::Aether {
                    let roof = (0..sky as i32).find(|&y| reg().absorb[id_of(c.get(x, y, z)) as usize] != 0);
                    let expected = roof.map_or([0, 0], |y| [Y_MIN as i16, y as i16]);
                    assert_eq!(c.shade.as_ref().map_or([0, 0], |s| s[i]), expected);
                }
            }
        }
    }
}

fn load(w: &mut World, x: i32, z: i32) {
    let pos = ColPos::of_block(x, z);
    w.columns.entry(pos).or_insert_with(|| Loaded {
        col: Arc::new(generate(&w.generator, pos)),
        light: Some(Arc::new(std::array::from_fn(|_| Arc::new(Light::Uniform(15))))),
        rev: 0,
        edited: 0,
        unsaved: false,
        shown: 0,
    });
}

#[test]
fn atlas_biomes_and_voxels_are_stable_across_grids_and_worker_reuse() {
    for dimension in [Dimension::Aether, Dimension::Cinder] {
        let g = Generator::in_dimension(2026, dimension);
        let pos = ColPos::new(0, -2);
        let a = generate(&g, pos);
        let _ = generate(&Generator::new(54), ColPos::new(-8, 7));
        let b = generate(&g, pos);
        assert_eq!(a.glow, b.glow);
        assert_eq!(a.shade, b.shade);
        assert_eq!(a.sky, b.sky);
        for s in 0..SY {
            assert!((0..CS3).all(|i| a.blocks[s].get(i) == b.blocks[s].get(i)));
        }
        let fine = g.surface(0.5, -63.5, 1.0, CS + 1);
        let coarse = g.surface(0.5, -63.5, 4.0, 9);
        let other = Generator::in_dimension(23, dimension).surface(0.5, -63.5, 1.0, CS + 1);
        assert_ne!(fine.h, other.h);
        for z in 0..CS {
            for x in 0..CS {
                let k = fine.at(x, z);
                assert_eq!(fine.biome[k], a.biome[z * CS + x]);
                assert_eq!(a.sky[z * CS + x], a.scan_sky(x, z));
                if x % 4 == 0 && z % 4 == 0 {
                    assert_eq!(fine.h[k], coarse.h[coarse.at(x / 4, z / 4)]);
                }
                let y = fine.h[k] as i32;
                if y != Y_MIN {
                    assert_ne!(a.get(x, y - 1, z), id::AIR);
                }
            }
        }
        for level in 1..=far::MAX_LEVEL {
            let f = far::generate_far(&g, level, 0, -1, None);
            let area = far::FW * far::FW;
            assert_eq!(f.blocks.len(), (f.sections * CS + 2) * area);
            assert!(f.blocks[f.blocks.len() - area..].iter().all(|&b| b == 0));
            let sky = dimension == Dimension::Aether;
            assert!(f.blocks[..area].iter().all(|&b| (b == 0) == sky));
            assert!(f.blocks.iter().any(|&b| b != 0));
            assert!(!f.blocks.contains(&(id::WATER as u8)));
            if level <= 3 && sky {
                assert!(f.blocks.contains(&(id::LANTERN_PLANK as u8)));
            }
        }
    }
}

#[test]
fn distant_islands_keep_their_rock_without_inflating_crystals_and_bridges() {
    let g = Generator::in_dimension(2026, Dimension::Aether);
    for step in [4, 8, 16, 32] {
        let mut rock = 0;
        for z in (-256..256).step_by(step as usize) {
            for x in (-256..256).step_by(step as usize) {
                let (x, z) = (x + step / 2, z + step / 2);
                let p = coarse(&g, x, z, step);
                if step > 8 { assert!(p.bridge.is_none()); }
                p.paint(&g, x, z, step, |_, b| {
                    assert!(!matches!(b, id::CRYSTAL_CYAN | id::CRYSTAL_ROSE | id::FELLSPAR_SEAM));
                    if matches!(b, id::CHALK | id::FELLSTONE) { rock += 1; }
                });
            }
        }
        assert!(rock > 0, "missing island skirts at step {step}");
    }
}

#[test]
fn wander_can_walk_the_crossings_both_ways_and_reach_loot() {
    for dimension in [Dimension::Cinder, Dimension::Aether] {
        for seed in [0, 1, 2026, u64::MAX - 42] {
            let mut w = World::in_dimension(seed, dimension);
            let start = w.generator.arrival();
            let y = start.y as i32;
            for x in [-1, 1] {
                for j in -4..=0 {
                    load(&mut w, x, j * 32);
                }
            }
            for x in -2..=4 {
                for z in -2..=2 {
                    assert!(reg().opaque(w.get(x, y - 1, z)));
                    assert!((y..y + 3).all(|v| w.get(x, v, z) == id::AIR));
                }
            }
            let mut p = Player::new(start, Mode::Wander);
            let end = if dimension == Dimension::Cinder { -72 } else { -104 };
            for (yaw, target) in [(0.0, end), (std::f32::consts::PI, 0)] {
                p.yaw = yaw;
                for _ in 0..3600 {
                    p.travel(&w, Intent { forward: 1.0, ..Default::default() }, 1.0 / 120.0);
                    assert!(p.pos.y >= start.y - 6.0 && p.wading.is_none());
                    if p.pos.z.floor() as i32 == target {
                        break;
                    }
                }
                assert_eq!(p.pos.z.floor() as i32, target, "{dimension:?} seed {seed} at {:?}", p.pos);
            }
            let y = if dimension == Dimension::Cinder { 18 } else { 140 };
            assert_eq!(w.get(3, y, end + 2), id::COFFER);
            assert!(ruins::loot(&w.generator, 3, y, end + 2).is_some_and(|v| !v.is_empty()));
        }
    }
}

#[test]
fn geode_has_a_dry_entrance_and_the_lava_passes_below_the_viaduct() {
    for seed in [0, 17, 100, 2026, 81329, 0xDEAD_BEEF] {
        let mut w = World::in_dimension(seed, Dimension::Cinder);
        for (x, z) in [(0, 0), (32, 0), (0, -34)] {
            load(&mut w, x, z);
        }
        assert_eq!(w.get(0, -1, -40), id::EMBERFLOW);
        assert_eq!(w.get(0, 17, -40), id::BASALT_BRICK);
        for x in 0..=34 {
            assert!(reg().solid(w.get(x, 17, 8)));
            assert!((18..=19).all(|y| !reg().solid(w.get(x, y, 8))));
        }
        assert_eq!(w.get(37, 18, 10), id::COFFER);
        assert!(ruins::loot(&w.generator, 37, 18, 10).unwrap().iter().any(|s| s.id == it::IRON_PICK));
    }
}

#[test]
fn open_sky_and_operating_carillon() {
    let mut w = World::in_dimension(2026, Dimension::Aether);
    load(&mut w, 0, -40);
    assert_eq!(w.sky_at(12, -40), Y_MIN);
    assert!((Y_MIN..Y_MAX).all(|y| w.get(12, y, -40) == id::AIR));
    assert_eq!(w.get(0, Y_MIN, -40), id::AIR);
    let Site { x, y, z, .. } = aether::site(w.generator.seed, 1, 0).unwrap();
    for x in [x - 6, x + 6] {
        load(&mut w, x, z);
    }
    let p = Player::new(DVec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5), Mode::Wander);
    let mut sim = Sim::new(w, p);
    sim.rules.spawns = false;
    let mut voices = std::collections::HashSet::new();
    for u in (-5..=5).step_by(2) {
        sim.player.pos.x = (x + u) as f64 + 0.5;
        for _ in 0..6 {
            sim.step();
        }
        let bell = sim.world.get(x + u, y, z - 1);
        assert_eq!((id_of(bell), meta_of(bell)), (id::CHIME, 1));
        assert_eq!(sim.world.get(x + u, y, z + 1), id::LAMP_ON);
        for e in sim.events.drain(..) {
            if let Event::Chime { wood, .. } = e {
                voices.insert(reg().def(wood).sound);
            }
        }
    }
    assert_eq!(voices.len(), 6);
}

#[test]
fn edit_over_void_has_no_wall_and_monuments_are_not_player_edits() {
    for (d, z) in [(Dimension::Cinder, -72), (Dimension::Aether, -104)] {
        let g = Generator::in_dimension(2026, d);
        let c = generate(&g, ColPos::of_block(0, z));
        assert!(far::Skyline::of(&g, &c).is_none());
    }
    let mut w = World::in_dimension(2026, Dimension::Aether);
    let (x, y, z) = (13i32, 96, -39i32);
    load(&mut w, x, z);
    assert_eq!(w.sky_at(x, z), Y_MIN);
    w.set(x, y, z, id::FELT_RED);
    let c = &w.column(x, z).unwrap().col;
    let changes = far::Overlay::default();
    let line = far::Skyline::of(&w.generator, c).unwrap();
    assert_eq!(line.top.iter().filter(|&&v| v != far::UNCHANGED).count(), 1);
    changes.write().unwrap().insert(c.pos, Arc::new(line));
    let f = far::generate_far(&w.generator, 1, 0, -1, Some(&changes));
    assert_eq!(f.blocks.iter().filter(|&&b| b == id::FELT_RED as u8).count(), 1);
}

#[test]
fn surface_keeps_its_seed_and_all_entrances_are_grounded() {
    assert_eq!(Dimension::default(), Dimension::Surface);
    assert_eq!(Dimension::ALL.map(Dimension::name), ["Surface", "Cinderdeep", "Skyreach"]);
    for seed in [0, 3, 42, 2026, 0xDEAD_1234_CAFE_0008] {
        assert_eq!(Generator::new(seed).seed, (seed ^ seed >> 32) as u32 ^ 0x5EED_F311);
        let mut seeds = std::collections::HashSet::new();
        for d in Dimension::ALL {
            let g = Generator::in_dimension(seed, d);
            assert!(seeds.insert(g.seed));
            let (x, y, z) = g.arrival().floor().as_ivec3().into();
            let c = generate(&g, ColPos::of_block(x, z));
            let cell = |y| c.get((x & 31) as usize, y, (z & 31) as usize);
            assert!(reg().opaque(cell(y - 1)));
            assert_eq!(cell(y), id::AIR);
            assert_eq!(cell(y + 1), id::AIR);
            for &p in c.glow.iter() {
                let (x, y, z) = unpack_local(p);
                assert_ne!(reg().emitted(c.get(x, y, z)), 0);
            }
        }
    }
}

#[test]
fn the_palace_reaches_every_bridge_in_skyreach_without_changing_old_worlds() {
    use ruins::Ruin;
    for seed in 0..64 {
        let mut g = Generator::in_dimension(seed, Dimension::Aether);
        let s = g.starfall().unwrap();
        assert_eq!(s.kind, Ruin::StarfallPalace);
        let mut map = Vec::new();
        g.landmarks(s.x, s.z, 0, |x, z, name| map.push((x, z, name)));
        assert_eq!(map, [(s.x, s.z, s.kind.name())]);
        assert_eq!(ruins::nearest(&g, s.kind, 0, 0), Some(s));
        for x in -18..=18 {
            for z in -18..=18 {
                let p = sample(&g, s.x + x, s.z + z);
                assert!(p.bottom <= s.y - 3 && p.top == s.y && p.bridge.is_none());
            }
        }
        let mut h = s.y;
        for x in s.x..=0 {
            let path = sample(&g, x, s.z).height();
            assert!((h - path).abs() <= 1, "seed {seed} step at {x} from {h} to {path}");
            h = path;
        }
        g.vigils = false;
        assert_eq!(g.starfall(), None);
        assert!(ruins::nearest(&g, s.kind, 0, 0).is_none());
        let mut names = Vec::new();
        g.landmarks(s.x, s.z, 0, |_, _, name| names.push(name));
        assert_eq!(names.len(), usize::from(aether::site(g.seed, -1, 0).is_some()));
        assert!(!names.contains(&s.kind.name()));
    }
}
