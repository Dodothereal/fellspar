//! Single-threaded world generation probe. Run with `--near [rounds]` for just
//! columns, or `--hash` to compare terrain across builds on the same toolchain.
use fellspar_core::{
    block,
    chunk::*,
    worldgen::{Dimension, Generator, column::generate, far::generate_far, surface::*},
};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let _ = block::reg();
    match std::env::args().nth(1).as_deref() {
        Some("--near") => {
            let rounds = std::env::args().nth(2).map_or(1, |s| s.parse().unwrap());
            for _ in 0..rounds {
                near();
            }
            return;
        }
        Some("--hash") => return hashes(true),
        Some("--legacy-hash") => return hashes(false),
        None => (),
        _ => panic!("usage: gen_probe [--near [rounds] | --hash | --legacy-hash]"),
    }
    let g = Generator::new(2026);
    // Biome census over a wide area.
    let mut count = [0usize; Biome::ALL.len()];
    let mut hs = vec![];
    for i in 0..400 {
        let s = surface(g.seed, (i % 20) as f64 * 900.0 - 9000.0, (i / 20) as f64 * 900.0 - 9000.0, 28.0, 33);
        for (b, h) in s.biome.iter().zip(&s.h) {
            count[*b as usize] += 1;
            hs.push(*h);
        }
    }
    let total: usize = count.iter().sum();
    for b in Biome::ALL {
        println!("{:16} {:5.1}%", b.name(), 100.0 * count[b as usize] as f64 / total as f64);
    }
    hs.sort_by(|a, b| a.total_cmp(b));
    println!(
        "height min {:.0} 5% {:.0} 50% {:.0} 90% {:.0} 99% {:.0} max {:.0}",
        hs[0], hs[hs.len() / 20], hs[hs.len() / 2], hs[hs.len() * 9 / 10], hs[hs.len() * 99 / 100], hs[hs.len() - 1]
    );
    let t = Instant::now();
    for i in 0..400 {
        black_box(surface(g.seed, i as f64 * 320.0, 77.0, 1.0, 49));
    }
    println!("surface 49x49: {:.0} us", t.elapsed().as_micros() as f64 / 400.0);
    near();
    for l in 1..=7 {
        let t = Instant::now();
        for i in 0..100 {
            black_box(generate_far(&g, l, i, 3, None));
        }
        println!("far level {l}: {:.0} us", t.elapsed().as_micros() as f64 / 100.0);
    }
}

fn near() {
    for d in Dimension::ALL {
        let g = Generator::in_dimension(2026, d);
        black_box(generate(&g, ColPos::new(0, 0)));
        for (label, stride, offset) in [("spawn", [1, 1], -10), ("spread", [11, 13], 0)] {
            let t = Instant::now();
            let mut bytes = 0;
            for i in 0..400 {
                let pos = ColPos::new(i % 20 * stride[0] + offset, i / 20 * stride[1] + offset);
                bytes += black_box(generate(&g, pos)).heap_bytes();
            }
            let us = t.elapsed().as_secs_f64() * 1e6 / 400.0;
            println!("{} {label}: {us:.1} us/column, {} KiB", d.name(), bytes / 400 / 1024);
        }
    }
}

fn hashes(expanded: bool) {
    for seed in [0, 2026, 0xDEAD_1234_CAFE_0008] {
        let mut sums = [DefaultHasher::new(), DefaultHasher::new(), DefaultHasher::new()];
        // Alternate dimensions on the same scratch buffer. Include landmarks,
        // boundaries at negative coordinates and large world coordinates.
        for i in 0..192 {
            let pos = if i < 64 {
                ColPos::new(i % 8 - 4, i / 8 - 4)
            } else {
                ColPos::new((i - 128) * 9187, (i * 43 % 127 - 63) * 9011)
            };
            for (d, h) in Dimension::ALL.into_iter().zip(&mut sums) {
                let mut g = Generator::in_dimension(seed, d);
                g.expanded = expanded;
                let c = generate(&g, pos);
                for b in &c.blocks {
                    match &**b {
                        Blocks::Uniform(state) => state.hash(h),
                        Blocks::Byte(bytes) => h.write(&bytes[..]),
                        Blocks::Wide(states) => states.hash(h),
                    }
                }
                c.sky.hash(h);
                c.shade.hash(h);
                c.biome.hash(h);
                c.glow.hash(h);
                c.wall.hash(h);
            }
        }
        for (d, h) in Dimension::ALL.into_iter().zip(sums) {
            println!("{seed:016x} {} {:016x}", d.name(), h.finish());
        }
    }
}
