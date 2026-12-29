//! Independent shipping references for growth and leaf reachability.
use super::*;

impl Sim {
    /// Random growth and decay around the player.
    fn old_grow(&mut self) {
        let c = ColPos::of_block(self.player.pos.x.floor() as i32, self.player.pos.z.floor() as i32);
        for dz in -4..=4 {
            for dx in -4..=4 {
                let p = c.offset(dx, dz);
                if self.world.columns.get(&p).is_none_or(|l| l.light.is_none()) {
                    continue;
                }
                // A few cells near the surface and a few anywhere.
                for k in 0..3 {
                    let h = mix(p.x, k + (self.tick as i32) * 7, p.z, self.seed);
                    let (x, z) = (p.x * 32 + (h & 31) as i32, p.z * 32 + (h >> 5 & 31) as i32);
                    let top = self.world.sky_at(x, z);
                    let y = if k < 2 { top - 1 + (h >> 10 & 3) as i32 - 1 } else { Y_MIN + 6 + (h >> 10) as i32 % (top - Y_MIN).max(8) };
                    self.random_tick(x, y, z, h >> 16);
                }
            }
        }
    }

    /// Whether leaves reach timber within six steps.
    fn old_fed(&self, x: i32, y: i32, z: i32) -> bool {
        let leaf = |s: State| reg().flags(s) & block::F_LEAVES != 0;
        let mut seen = FxHashSet::default();
        let mut q = std::collections::VecDeque::from([((x, y, z), 0)]);
        seen.insert((x, y, z));
        while let Some((p, d)) = q.pop_front() {
            for f in FACE_DIR {
                let n = (p.0 + f[0], p.1 + f[1], p.2 + f[2]);
                let s = self.world.get(n.0, n.1, n.2);
                if recipe::LOGS.contains(&id_of(s)) || id_of(s) == id::UNDERBONE {
                    return true;
                }
                if d < 7 && leaf(s) && seen.insert(n) {
                    q.push_back((n, d + 1));
                }
            }
        }
        false
    }

}

fn homestead() -> Sim {
    // Real generated forest and lighting, including edits and open edges.
    use crate::{light::light_column, world::Loaded, worldgen::column::generate};
    use std::sync::Arc;
    let mut w=World::new(73);
    for z in -5..=5 { for x in -5..=5 {
        let pos=ColPos::new(x,z);
        let col=generate(&w.generator,pos);
        w.columns.insert(pos, Loaded { col:Arc::new(col),light:None,rev:0,edited:0,unsaved:false,shown:0 });
    }}
    for z in -4..=4 { for x in -4..=4 {
        let p=ColPos::new(x,z);
        let light=light_column(&std::array::from_fn(|i| &*w.columns[&p.offset(i as i32%3-1,i as i32/3-1)].col));
        w.columns.get_mut(&p).unwrap().light=Some(Arc::new(light));
    }}
    let mut s=Sim::new(w,Player::new(DVec3::new(0.5,65.,0.5),Mode::Wander));
    for (p,l) in &mut s.world.columns {
        if p.x.abs() <= 2 && p.z.abs() <=2 { l.edited=1; }
    }
    s
}

#[test]
fn regional_turf_spreads_to_lit_loam_and_recedes_under_cover() {
    let mut s = Sim::new(crate::physics::tests::stage(0), Player::new(DVec3::ZERO, Mode::Wander));
    for b in id::HEATHER_SWARD..=id::ASH_SWARD {
        s.world.set(9, -1, 8, b);
        for cover in [id::WATER, id::FELLSTONE] {
            s.world.set(8, -1, 8, id::LOAM);
            // Select the neighbour one block east at the same elevation.
            s.random_tick(8, -1, 8, 2 | (1 << 2) | (1 << 4));
            assert_eq!(s.world.get(8, -1, 8), b);
            s.world.set(8, 0, 8, cover);
            s.random_tick(8, -1, 8, 0);
            assert_eq!(s.world.get(8, -1, 8), id::LOAM);
            s.world.set(8, 0, 8, id::AIR);
        }
    }
}

#[test]
fn regional_leaves_share_support_across_canopies_and_decay_without_timber() {
    let mut s = Sim::new(crate::physics::tests::stage(0), Player::new(DVec3::ZERO, Mode::Wander));
    s.world.set(8, 4, 8, id::LANTERN_LOG);
    s.world.set(9, 4, 8, id::LANTERN_LEAF);
    for b in id::BLOSSOM_LEAF..=id::PLUM_LEAF {
        s.world.set(10, 4, 8, b);
        s.random_tick(10, 4, 8, 0);
        assert_eq!(s.world.get(10, 4, 8), b);
        s.world.set(9, 4, 8, id::AIR);
        s.random_tick(10, 4, 8, 0);
        assert_eq!(s.world.get(10, 4, 8), id::AIR);
        s.world.set(9, 4, 8, id::LANTERN_LEAF);
    }
}

#[test]
fn leaf_search_matches_v2_on_timber_boundaries_and_disconnected_canopies() {
    let mut w=crate::physics::tests::stage(1);
    // Construct a solid canopy to exercise the exact 575-point queue maximum.
    let mut put=|x:i32,y:i32,z:i32,state| {
        let col=std::sync::Arc::make_mut(&mut w.columns.get_mut(&ColPos::of_block(x,z)).unwrap().col);
        let sec=section_of(y).unwrap();
        std::sync::Arc::make_mut(&mut col.blocks[sec]).set(vi((x&31)as usize,(y&31)as usize,(z&31)as usize),state);
    };
    for z in -13..=13 { for y in 4..=30 { for x in -13..=13 { put(x,y,z,id::DUSK_LEAF); }}}
    for (x,y,z) in [(12,15,12),(-11,14,9),(-9,11,-8)] { put(x,y,z,recipe::LOGS[0]); }
    let s=Sim::new(w,Player::new(DVec3::ZERO, Mode::Wander));
    for z in (-13..=13).step_by(2) { for x in (-13..=13).step_by(2) { for y in [4,12,17,25,30] {
        assert_eq!(s.leaf_is_fed(x,y,z),s.old_fed(x,y,z),"{x} {y} {z}");
    }}}
}

#[test]
fn random_growth_and_real_edits_match_v2_as_camera_travels() {
    let (mut a,mut b)=(homestead(),homestead());
    for i in 1..=700 {
        for s in [&mut a,&mut b] {
            s.tick=i;
            let (x,z)=((i as f64*0.022).sin()*60.,(i as f64*0.011).cos()*50.);
            s.player.pos=DVec3::new(x,65.,z);
            if i%7==0 {
                let (x,z)=(x as i32,z as i32);
                let y=s.world.sky_at(x,z);
                let block=[id::BARLEY,id::DUSK_LEAF,id::TILLED_WET,id::SUN_SWARD,id::LOAM][(i%5) as usize];
                s.world.set(x,y,z,block);
            }
        }
        a.old_grow(); b.grow();
        assert_eq!(a.world.changed,b.world.changed,"tick {i} mutation order");
        assert_eq!(a.seed,b.seed);
        assert_eq!(a.creatures.len(),b.creatures.len());
    }
    for (p,l) in &a.world.columns {
        let b=&b.world.columns[p];
        assert_eq!(l.rev,b.rev);
        assert_eq!(l.col.sky,b.col.sky);
        for (sec,(x,y)) in l.col.blocks.iter().zip(b.col.blocks.iter()).enumerate() {
            if l.edited!=0 && l.rev>0 {
                for n in 0..CS3 { assert_eq!(x.get(n),y.get(n),"{p:?}/{sec}/{n}"); }
            }
        }
    }
}

#[test]
#[ignore = "serialize native timing trials"]
fn time_travelling_growth_ticks() {
    use std::time::Instant;
    for old in [true,false,false,true,false,true,true,false] {
        let mut s=homestead();
        let mut times=Vec::new();
        for i in 1..=2400 {
            s.tick=i;
            s.player.pos=DVec3::new((i as f64*0.022).sin()*60.,65.,(i as f64*0.011).cos()*50.);
            let st=Instant::now();
            if old { s.old_grow() } else { s.grow() }
            times.push(st.elapsed().as_nanos());
        }
        times.sort_unstable();
        println!("growth v2={old} p50={}ns p95={}ns p99={}ns sum={}ns changed={}",times[1200],times[2280],times[2376],times.iter().sum::<u128>(),s.world.changed.len());
    }
}

#[test]
#[ignore = "real 120 Hz player movement / 20 Hz simulation A/B; invoke identically in V2 and V3"]
fn trace_walking_native() {
    use crate::player::Intent;
    use std::{hash::{Hash,Hasher}, time::Instant};
    let mut s=homestead();
    let ground=s.world.sky_at(0,0) as f64;
    s.player.pos=DVec3::new(0.5,ground+0.1,0.5);
    s.player.spawn=s.player.pos;
    let mut times=Vec::new();
    let mut digest=rustc_hash::FxHasher::default();
    let mut distance=0.;
    let mut max_creatures=0;
    for i in 0..1800 {
        // Exercise the same travel, collision, player and 20 Hz world step as play.
        s.player.yaw=(i as f32 * 0.006).sin() * 2.4 + i as f32 * 0.001;
        let old=s.player.pos;
        let st=Instant::now();
        for j in 0..6 {
            let want=Intent { forward:1., jump:i%19==0 && j==0, sprint:i%170<55, ..Default::default() };
            if let Some(drop)=s.player.travel(&s.world,want,DT/6.) { s.landed(drop); }
        }
        s.step();
        times.push(st.elapsed().as_nanos());
        distance+=old.distance(s.player.pos);
        max_creatures=max_creatures.max(s.creatures.len());
        format!("{:?}/{:?}/{:?}",s.player,s.weather,s.events).hash(&mut digest);
        for c in &s.creatures { format!("{c:?}").hash(&mut digest); }
        s.events.clear();
    }
    times.sort_unstable();
    println!("full sim+travel p50={}ns p95={}ns p99={}ns sum={}ns distance={:.3}m max_creatures={} state={:016x}", times[900],times[1710],times[1782],times.iter().sum::<u128>(),distance,max_creatures,digest.finish());
    assert!(distance>8. && max_creatures>=3);
}
