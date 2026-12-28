//! Identical native CPU traces on both sealed V3 and runtime V4.
use super::*;
use crate::{player::Intent, physics::tests::stage};
use std::{hash::{Hash, Hasher}, time::Instant};

fn settlement() -> Sim {
    let mut w=stage(3);
    // Hand-built playable 32m village, with narrow alleys, yards, steps,
    // a roof, waterworks and a fence. The rest is an unobstructed plain.
    for x in -18i32..=18 {
        if x.abs()%12<3 {continue;}
        for y in 0..3 {
            w.set(x,y,-14,id::CHALK_BRICK);
            w.set(x,y,14,id::CHALK_BRICK);
        }
    }
    for z in -13i32..14 {
        if z.abs()%9<2 {continue;}
        for y in 0..2 {
            w.set(-11,y,z,id::CHALK_BRICK);
            w.set(11,y,z,id::CHALK_BRICK);
        }
        w.set(-10,3,z,id::LANTERN_PLANK);
    }
    let mut s=Sim::new(w,Player::new(DVec3::new(0.5,0.0,0.5),Mode::Wander));
    s.days=0.91;
    s.weather=Weather { storm:0.97, goal:0.97, cloud:0.9, wind:1.0, until:6000 };
    s
}

fn trace(name: &str, mut s: Sim, n: usize, flood: bool) {
    // All movement, attacks, wildlife, scheduling and block changes use
    // normal simulation primitives; timers exclude hashing and fixture setup.
    let mut times=Vec::with_capacity(n);
    let mut digest=rustc_hash::FxHasher::default();
    let mut distance=0.0;
    let (mut max_herd,mut max_changed,mut max_queued,mut deaths)=(0,0,0,0);
    let mut route_frames=0;
    for i in 0..n {
        if flood && i%160==0 {
            for z in [-24,-8,8,24] { for x in [-31,-15,1,17,33] {
                let state=if i%320==0 {if (x+z)%3==0 {id::EMBERFLOW} else {id::WATER}} else {id::AIR};
                s.world.set(x,3,z,state);
            }}
            // Exercise a live filament circuit and actual deferred devices
            // as water follows the beds around it.
            s.world.set(-5,0,5,with_meta(id::SWITCH,(i%320==0) as u16));
        }
        if s.player.dead {
            deaths+=1;
            s.fall_apart();
            s.player.revive(); // ordinary player-selected respawn
        }
        s.player.yaw=(i as f32 * 0.008).sin()*2.2+i as f32*0.004;
        let old=s.player.pos;
        let at=Instant::now();
        for j in 0..6 {
            let want=Intent { forward:1., jump:i%27==0 && j==0,
                sprint:i%130<45, strafe: if i%131<14 {0.4} else {0.0}, ..Default::default() };
            if let Some(drop)=s.player.travel(&s.world,want,DT/6.) {s.landed(drop);}
        }
        let route = s.tick.wrapping_add(1).is_multiple_of(8) && s.creatures.iter().any(|c| c.kind.traits().hostile);
        s.step();
        times.push((at.elapsed().as_nanos(), route));
        route_frames+=usize::from(route);
        distance+=old.distance(s.player.pos);
        max_herd=max_herd.max(s.creatures.len());
        max_changed=max_changed.max(s.stats.updates);
        max_queued=max_queued.max(s.later.len());
        format!("{:?}/{:?}/{:?}/{:?}",s.player,s.weather,s.events,s.world.changed).hash(&mut digest);
        s.seed.hash(&mut digest);
        for c in &s.creatures {format!("{c:?}").hash(&mut digest);}
        s.events.clear();
    }
    // Include all modified blocks, light values, revisions, column heights,
    // deferred events and world notifications in the independent state hash.
    let mut cols=s.world.columns.iter().collect::<Vec<_>>();
    cols.sort_by_key(|(p,_)| **p);
    for (p,l) in cols {
        p.hash(&mut digest);
        l.rev.hash(&mut digest);
        l.edited.hash(&mut digest);
        l.col.sky.hash(&mut digest);
        for (i,b) in l.col.blocks.iter().enumerate() {
            if l.edited & (1<<i) != 0 {
                for j in 0..CS3 { b.get(j).hash(&mut digest); }
            }
        }
        if l.edited!=0 && let Some(lights)=&l.light {
            for l in lights.iter() { for j in 0..CS3 { l.get(j).hash(&mut digest); } }
        }
    }
    s.later.into_sorted_vec().hash(&mut digest);
    let report=|layer:&str,mut ns:Vec<u128>| {
        if ns.is_empty(){return}
        let sum=ns.iter().sum::<u128>();
        ns.sort_unstable();
        let k=|p:usize|ns[(ns.len()*p/100).min(ns.len()-1)];
        println!("{name} {layer} n={} p50={}ns p95={}ns p99={}ns max={}ns sum={}ns",ns.len(),k(50),k(95),k(99),ns.last().unwrap(),sum);
    };
    report("all",times.iter().map(|t|t.0).collect());
    report("route-cadence",times.iter().filter(|t|t.1).map(|t|t.0).collect());
    println!("{name} state={:016x} travelled={distance:.3}m max_herd={max_herd} route_ticks={route_frames} max_edits={max_changed} max_queued={max_queued} deaths={deaths}",digest.finish());
    assert!(distance>8.0);
    if flood {assert!(max_changed>100&&max_queued>100);} else {assert!(route_frames>30&&max_herd>=50);}
}

#[test]
#[ignore="native paired timing; serialize other benchmarks"]
fn walk_at_night() {
    let mut s=settlement();
    use std::f64::consts::TAU;
    for i in 0..70 {
        let kind=if i<29 {
            [Kind::Shardback,Kind::Cinderhound,Kind::Thornling][i%3]
        } else {
            [Kind::Mossback,Kind::Tuftling,Kind::Bramblehart,Kind::Frostfox,Kind::Lanternmoth,Kind::Sailwing][i%6]
        };
        let a=i as f64*TAU/70.0;
        let r=22.0+(i%7) as f64*3.0;
        let c=Creature::new(kind,DVec3::new(a.sin()*r,0.0,a.cos()*r),(i as u32+1)*19);
        s.creatures.push(c);
    }
    trace("settlement-night-walk",s,1200,false);
}

#[test]
#[ignore="native paired timing; serialize other benchmarks"]
fn waterworks_walk() {
    let mut s=settlement();
    for x in -4..=6 { s.world.set(x,0,5,id::FILAMENT); }
    s.world.set(7,0,5,id::LAMP);
    s.player.mode=Mode::Shape;
    trace("settlement-waterworks",s,480,true);
}

#[test]
fn local_resonance_queries_match_v3_at_every_face_and_slope() {
    fn old(w:&World,p:Pos)->bool {
        block::resonant(id_of(w.get(p.0,p.1,p.2)))
        || FACE_DIR.iter().any(|d| block::resonant(id_of(w.get(p.0+d[0],p.1+d[1],p.2+d[2]))))
        || [(1,0),(-1,0),(0,1),(0,-1)].iter().any(|&(x,z)| [-1,1].iter().any(|&y| id_of(w.get(p.0+x,p.1+y,p.2+z))==id::FILAMENT))
    }
    let mut w=stage(1);
    let bases=[(-32,0,-1),(-1,0,0),(0,0,31),(31,31,31),(32,32,1),(63,Y_MAX-1,63),(1,Y_MIN,1),(17,0,19)];
    for p in bases {
        let offsets=[(0,0,0),(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1),
            (1,1,0),(-1,1,0),(0,1,1),(0,1,-1),(1,-1,0),(-1,-1,0),(0,-1,1),(0,-1,-1)];
        for (dx,dy,dz) in offsets {
            let at=(p.0+dx,p.1+dy,p.2+dz);
            for s in [id::FILAMENT,id::CELL,id::LAMP,id::WATER,id::FELLSTONE,id::AIR] {
                w.set(at.0,at.1,at.2,s);
                assert_eq!(resonance_near(&w,p),old(&w,p),"{p:?}/{at:?}/{s}");
            }
            w.set(at.0,at.1,at.2,id::AIR);
        }
    }
    // Both missing and loaded but unlit neighbours remain readable.
    w.columns.get_mut(&ColPos::new(0,0)).unwrap().light=None;
    for x in -2..2 {for z in -2..2 {
        let p=(x,Y_MAX,z);
        assert_eq!(resonance_near(&w,p),old(&w,p));
    }}
}

#[test]
#[ignore="instrumented waterworks outlier analysis"]
fn waterworks_breakdown() {
    let mut s=settlement();
    for x in -4..=6 { s.world.set(x,0,5,id::FILAMENT); }
    s.world.set(7,0,5,id::LAMP);
    s.player.mode=Mode::Shape;
    for i in 0..480 {
        if i%160==0 {
            for z in [-24,-8,8,24] { for x in [-31,-15,1,17,33] {
                let state=if i%320==0 {if (x+z)%3==0 {id::EMBERFLOW} else {id::WATER}} else {id::AIR};
                s.world.set(x,3,z,state);
            }}
            s.world.set(-5,0,5,with_meta(id::SWITCH,(i%320==0) as u16));
        }
        s.player.yaw=(i as f32 * 0.008).sin()*2.2+i as f32*0.004;
        let begin=Instant::now();
        for j in 0..6 {
            let want=Intent { forward:1., jump:i%27==0 && j==0,
                sprint:i%130<45, strafe: if i%131<14 {0.4} else {0.0}, ..Default::default() };
            if let Some(drop)=s.player.travel(&s.world,want,DT/6.) {s.landed(drop);}
        }
        let travel=begin.elapsed().as_micros();
        // Instrument the same Sim::step sequence explicitly to locate the
        // expensive phase. Production method itself is not instrumented.
        let begin=Instant::now();
        s.tick+=1;
        if s.rules.clock {s.days+=DT/DAY_SECONDS;}
        s.change_weather();
        s.busy=(s.busy-DT as f32).max(0.0);
        if !s.sleeping.is_empty() && s.tick.is_multiple_of(5) {s.wake_columns();}
        let a=Instant::now();
        s.react();
        let react=a.elapsed().as_micros();
        let a=Instant::now();
        let pending=s.later.len();
        s.run_later();
        let later=a.elapsed().as_micros();
        let a=Instant::now();
        s.grow();
        s.run_machines();
        let growth=a.elapsed().as_micros();
        let a=Instant::now();
        s.live();
        if s.rules.spawns && (s.tick.is_multiple_of(10)||(s.tick==1&&s.creatures.is_empty())) {s.populate();}
        if s.player.endure(DT as f32) {s.events.push(if s.player.dead{Event::Died}else{Event::Hurt});}
        if s.tick.is_multiple_of(5){s.tread();}
        let alive=a.elapsed().as_micros();
        s.stats.creatures=s.creatures.len() as u32;
        s.stats.micros=begin.elapsed().as_micros() as u32;
        if s.stats.micros>1000 {
            println!("waterworks tick={} total={}us travel={travel} react={react} later={later} growth={growth} live={alive} changed={} pending={pending} events={}",s.tick,s.stats.micros,s.stats.updates,s.events.len());
        }
        s.events.clear();
    }
}
