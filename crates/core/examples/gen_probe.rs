use fellspar_core::{block, chunk::*, worldgen::{*, column::generate, far::generate_far, surface::*}};
use std::time::Instant;
fn main() {
    let g = Generator::new(2026);
    // biome census over a wide area
    let mut count = [0usize; 16];
    let mut hs = vec![];
    for i in 0..400 {
        let s = surface(g.seed, (i % 20) as f64 * 900.0 - 9000.0, (i / 20) as f64 * 900.0 - 9000.0, 28.0, 33);
        for (b, h) in s.biome.iter().zip(&s.h) { count[*b as usize] += 1; hs.push(*h); }
    }
    let total: usize = count.iter().sum();
    for b in Biome::ALL { println!("{:16} {:5.1}%", b.name(), 100.0 * count[b as usize] as f64 / total as f64); }
    hs.sort_by(|a, b| a.total_cmp(b));
    println!("height min {:.0} 5% {:.0} 50% {:.0} 90% {:.0} 99% {:.0} max {:.0}", hs[0], hs[hs.len()/20], hs[hs.len()/2], hs[hs.len()*9/10], hs[hs.len()*99/100], hs[hs.len()-1]);
    let t = Instant::now();
    for i in 0..400 { std::hint::black_box(surface(g.seed, i as f64 * 320.0, 77.0, 1.0, 49)); }
    println!("surface 48x48: {:.0} us", t.elapsed().as_micros() as f64 / 400.0);
    let t = Instant::now();
    let mut bytes = 0;
    let n = 400;
    for i in 0..n { let c = generate(&g, ColPos::new(i % 20 * 11, i / 20 * 13)); bytes += c.heap_bytes(); }
    println!("column: {:.0} us single thread, {} KB each", t.elapsed().as_micros() as f64 / n as f64, bytes / n as usize / 1024);
    for l in 1..=7 {
        let t = Instant::now();
        for i in 0..100 { std::hint::black_box(generate_far(&g, l, i, 3, None)); }
        println!("far level {l}: {:.0} us", t.elapsed().as_micros() as f64 / 100.0);
    }
    let _ = block::reg();
}
