//! Ticks a large herd on one thread for a few seconds, for profiling.
use fellspar_core::{block::id, chunk::*, creature::*, world::*};
use glam::DVec3;
use std::{sync::Arc, time::Instant};
fn main() {
    let mut w = World::new(1);
    let (rock, air) = (Arc::new(Blocks::Uniform(id::FELLSTONE)), Arc::new(Blocks::Uniform(id::AIR)));
    let (bright, dark) = (Arc::new(Light::Uniform(15)), Arc::new(Light::Uniform(0)));
    for z in -9..=9 { for x in -9..=9 {
        let pos = ColPos::new(x, z);
        let below = |s: usize| (s as i32 + SY_MIN) < 0;
        let col = Column { pos, blocks: std::array::from_fn(|s| if below(s) { rock.clone() } else { air.clone() }), sky: Arc::new([0; CS2]), biome: Arc::new([5; CS2]), wall: 0, glow: Arc::new(vec![]), shade: None };
        let light = std::array::from_fn(|s| if below(s) { dark.clone() } else { bright.clone() });
        w.columns.insert(pos, Loaded { col: Arc::new(col), light: Some(Arc::new(light)), rev: 0, edited: 0, unsaved: false, shown: 0 });
    } }
    rayon::ThreadPoolBuilder::new().num_threads(1).build_global().unwrap();
    let mut flow = FlowField::default();
    flow.rebuild(&w, DVec3::ZERO);
    let n = 10_000;
    let mut all: Vec<Creature> = (0..n).map(|i| {
        let h = |k: u32| (i as u32).wrapping_mul(2_654_435_761).rotate_left(k) as f64 / u32::MAX as f64 - 0.5;
        Creature::new([Kind::Mossback, Kind::Tuftling, Kind::Gloam, Kind::Cinderhound][i % 4], DVec3::new(h(0) * 520.0, 0.0, h(13) * 520.0), i as u32 * 77 + 5)
    }).collect();
    let (t, mut tick) = (Instant::now(), 0u64);
    while t.elapsed().as_secs_f64() < 6.0 {
        tick += 1;
        step_all(&mut all, &Scene { world: &w, player: DVec3::ZERO, prey: true, flow: &flow, night: true, dt: 0.05, tick });
    }
    println!("{:.0} ns per creature per tick, one thread", t.elapsed().as_nanos() as f64 / (tick as f64 * n as f64));
}
