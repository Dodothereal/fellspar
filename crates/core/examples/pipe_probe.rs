//! Times each stage of the near-terrain pipeline on one thread.
use fellspar_core::{chunk::*, light::light_column, mesh::*, worldgen::{*, column::generate, far::generate_far}};
use std::time::Instant;
fn main() {
    let g = Generator::new(2026);
    for (name, ox, oz) in [("origin", 0, 0), ("far east", 400, 90), ("south", -120, 700)] {
        let n = 14i32;
        let t = Instant::now();
        let cols: Vec<Column> = (0..n * n).map(|i| generate(&g, ColPos::new(ox + i % n, oz + i / n))).collect();
        let tg = t.elapsed().as_micros() as f64 / (n * n) as f64;
        let m = n - 2;
        let at = |x: i32, z: i32| &cols[(z * n + x) as usize];
        let t = Instant::now();
        let mut lights = vec![];
        for z in 1..=m { for x in 1..=m {
            lights.push(light_column(&std::array::from_fn(|i| at(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1))));
        } }
        let tl = t.elapsed().as_micros() as f64 / (m * m) as f64;
        let k = m - 2;
        let lat = |x: i32, z: i32| &lights[((z - 1) * m + x - 1) as usize];
        let mut v = Volume::default();
        let (mut quads, mut sections, mut skipped, mut tga, mut tme) = (0usize, 0usize, 0usize, 0u128, 0u128);
        let mut groups = [0usize; 8];
        for z in 2..2 + k { for x in 2..2 + k {
            let p = Patch { blocks: std::array::from_fn(|i| &at(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1).blocks), light: std::array::from_fn(|i| lat(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1)) };
            for s in 0..SY {
                let t = Instant::now();
                let some = v.gather(&p, at(x, z).pos, s);
                tga += t.elapsed().as_nanos();
                if !some { skipped += 1; continue; }
                let t = Instant::now();
                let m = mesh(&v);
                tme += t.elapsed().as_nanos();
                sections += 1;
                quads += m.quads.len();
                for g in 0..8 { groups[g] += (m.start[g + 1] - m.start[g]) as usize; }
            }
        } }
        let kk = (k * k) as f64;
        println!("{name:9} gen {tg:.0} us  light {tl:.0} us  gather {:.0} us  mesh {:.0} us per column | {:.1} sections/col ({:.0} us each), {:.0} quads/col, skipped {:.1}/col", tga as f64 / kk / 1e3, tme as f64 / kk / 1e3, sections as f64 / kk, tme as f64 / sections as f64 / 1e3, quads as f64 / kk, skipped as f64 / kk);
        println!("          groups/col {:?}", groups.map(|q| (q as f64 / kk) as u32));
    }
    for l in 1..=7u32 {
        let (mut q, mut tm) = (0, 0u128);
        for i in 0..60 { let f = generate_far(&g, l, i % 8 - 4, i / 8 - 4, None); let t = Instant::now(); q += mesh_far(&f).iter().map(|m| m.1.quads.len()).sum::<usize>(); tm += t.elapsed().as_micros(); }
        println!("far {l}: {} quads/col, mesh {} us", q / 60, tm / 60);
    }
}
