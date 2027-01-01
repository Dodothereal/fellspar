use super::*;
use crate::render::actors::Actor;
use fellspar_core::sim::courts::Siege;

fn centre(a: &Actor) -> Vec3 {
    Vec3::from_array(a.rows.map(|row| row.w))
}

#[test]
fn siege_uses_the_duel_music_from_the_bell_and_ends_with_the_drill_recipe() {
    use fellspar_core::{chunk::Light, world::Loaded, worldgen::column::generate};

    // Keep the entire court in a loaded, lit column. Damage is suspended
    // when the checkpoint is still waiting for any gate to stream in.
    let mut world = World::new(725);
    let pos = ColPos::new(0, 0);
    let col = Arc::new(generate(&world.generator, pos));
    let light = std::array::from_fn(|_| Arc::new(Light::Uniform(15)));
    world.columns.insert(pos, Loaded { col, light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
    let home = DVec3::new(16.5, 144.0, 16.5);
    let player = Player::new(home + DVec3::X * 8.0, Mode::Wander);
    let settings = Settings::default();
    let mut session = Session::assemble(Sim::new(world, player), None, String::new(), 725, &settings, false);
    let score = |session: &mut Session| {
        let (audio, mut mix) = Audio::offscreen();
        audio.mix_levels(1.0, 1.0, 0.0, 0.0, false);
        let mut audio = Some(audio);
        session.present(1.0 / 60.0, &mut audio, &settings);
        // Include the half-second opening rest, then hear one full second
        // of the 48 kHz stereo score before any guards would arrive.
        let mut samples = vec![0.0; 48_000 * 3];
        mix(&mut samples);
        samples
    };
    let ordinary = score(&mut session);
    let mut battle = Siege { home, ticks: 0, round: 1, wait: 50, encore: false };
    session.sim.siege = Some(battle);
    let opening = score(&mut session);
    assert!(opening.iter().zip(ordinary).any(|(x, y)| (x - y).abs() > 0.025));
    battle.round = 4;
    battle.wait = 0;
    session.sim.siege = Some(battle);
    let mut kiln = Creature::new(Kind::Kilnheart, home, 92);
    kiln.vigil.as_mut().unwrap().bound = true;
    session.sim.creatures.push(kiln);
    assert!(opening == score(&mut session));
    session.sim.wound(0, 3000.0, DVec3::ZERO, session.sim.player.pos);
    session.hear(&mut None);
    assert!(session.sim.siege.is_none());
    let note = session.note.unwrap().0;
    for hint in ["Ember Drill", "anvil", "crest", "5 Iron Bars", "2 Ember Hearts"] {
        assert!(note.contains(hint), "{note}");
    }
}

#[test]
fn summons_give_way_to_actual_guards_and_then_the_duel() {
    let home = DVec3::new(1089.5, 47.0, -8412.5);
    let mut sim = Sim::new(World::new(725), Player::new(home, Mode::Shape));
    let mut battle = Siege { home, ticks: 80, round: 1, wait: 50, encore: true };
    let mut s = Stage::default();
    for round in 1..=4 {
        s.clear();
        battle.round = round;
        siege::draw(&mut s, &sim, &battle, home, 0.4);
        let keystone = |at: DVec3| s.list.iter().any(|a| {
            let p = centre(a) - (at - home).as_vec3();
            p.y > 1.8 && p.with_y(0.0).length() < 0.01
        });
        assert_eq!(keystone(home), round == 4);
        for (at, _) in battle.gates() { assert!(keystone(at)); }
    }

    battle.wait = 0;
    battle.round = 2;
    let mut guard = Creature::new(Kind::Cinderhound, home + DVec3::X * 4.0, 14);
    guard.raider = true;
    guard.last += DVec3::X;
    sim.creatures.push(guard);
    sim.creatures.push(Creature::new(Kind::Gloam, home, 72));
    s.clear();
    siege::draw(&mut s, &sim, &battle, home, 0.25);
    assert!(!s.list.is_empty());
    assert!(s.list.iter().all(|a| (centre(a).x - 4.75).abs() < 1e-4));
    sim.creatures[0].dead = true;
    s.clear();
    siege::draw(&mut s, &sim, &battle, home, 0.25);
    assert!(s.list.is_empty());
    battle.round = 4;
    siege::draw(&mut s, &sim, &battle, home, 0.25);
    assert!(s.list.is_empty());
}

fn check_mark(s: &mut Stage, pattern: &Pattern, mark: Mark) {
    s.clear();
    let (length, radius) = match mark {
        Mark::Line { a, b, half } => {
            let length = a.distance(b) as f32;
            pattern.lane(s, length, half as f32);
            (length, half as f32)
        }
        Mark::Ring { inner, outer, .. } => {
            pattern.ring(s, inner as f32, outer as f32);
            (0.0, outer as f32)
        }
    };
    assert_eq!(s.at, Mat4::IDENTITY);
    assert!(s.list.iter().any(|a| centre(a).y > 0.18), "{:?}", pattern.attack);
    for actor in &s.list {
        let [x, y, z] = actor.rows.map(|row| row.truncate());
        assert!(x.dot(y.cross(z)) > 0.0);
        // Test all eight corners, allowing the width of the outlined
        // stroke at the collision boundary.
        for i in 0..8 {
            let k = |bit| if i & bit == 0 { -0.5 } else { 0.5 };
            let corner = vec3(k(1), k(2), k(4));
            let p = centre(actor) + vec3(x.dot(corner), y.dot(corner), z.dot(corner));
            let edge = Vec3::Z * p.z.clamp(0.0, length);
            assert!(p.with_y(0.0).distance(edge) <= radius + 0.20, "{:?} at {p:?}", pattern.attack);
        }
    }
}

#[test]
fn kilnheart_effects_keep_safe_gaps_open() {
    let mut duel = Creature::new(Kind::Kilnheart, DVec3::ZERO, 12).vigil.unwrap();
    let mut s = Stage::default();
    for attack in [Attack::Chains, Attack::Bellows, Attack::Forge, Attack::Slag] {
        duel.attack = attack;
        for encore in [false, true] {
            duel.encore = encore;
            for beat in [Beat::Tell, Beat::Strike] {
                duel.beat = beat;
                let mut pattern = Pattern::new(&duel, 0.0);
                for frame in 0..=20 {
                    pattern.t = frame as f32 / 20.0;
                    duel.marks(0.0, |mark| check_mark(&mut s, &pattern, mark));
                }
            }
        }
    }
}
