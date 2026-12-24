//! Where do quads come from, by detail level and face group?
use fellspar_core::{mesh::*, stream::*, world::World};
use std::{collections::BTreeMap, sync::Arc, time::Duration};
fn main() {
    for (name, x, z) in [("overlook", 1280.0, -511.0), ("meadow", -50.0, -20.0)] {
        let mut w = World::new(2026);
        let mut s = Streamer::new(StreamConfig::default(), w.generator.clone(), Arc::new(|_| 0));
        let mut by: BTreeMap<u8, (usize, [usize; GROUPS])> = BTreeMap::new();
        loop {
            s.update(&mut w, x, z);
            for e in std::mem::take(&mut s.events) {
                if let SceneEvent::Put(n, m) = e {
                    let b = by.entry(n.level).or_default();
                    b.0 += 1;
                    for (_, m) in m { for g in 0..GROUPS { b.1[g] += (m.start[g + 1] - m.start[g]) as usize; } }
                }
            }
            if s.settled() { break; }
            std::thread::sleep(Duration::from_micros(300));
        }
        println!("{name}");
        for (l, (n, g)) in by {
            let t: usize = g.iter().sum();
            println!("  level {l}: {n:4} nodes, {:7} quads, {:5}/node   top {:5} sides {:6} leaf {:5} foliage {:5} blend {:4}", t, t / n, g[2] / n, (g[0] + g[1] + g[4] + g[5]) / n, g[G_CUTOUT] / n, g[G_FOLIAGE] / n, g[G_BLEND] / n);
        }
    }
}
