//! Reproducible dry/near/far detail replay at ordinary walking/turning speed.
//! All scene geometry is production streaming/mesh/material data. The chart
//! is built from ordinary placed blocks; no asset or settings substitution.
use super::*;
use fellspar_core::{block::id,stream::SceneEvent};
use std::collections::BTreeMap;

fn canonicalize(st:&mut Studio) {
    let mut nodes=BTreeMap::new();
    for e in std::mem::take(&mut st.stream.events) {
        match e {
            SceneEvent::Put(n,p)=>{nodes.insert(n,p);}
            SceneEvent::Drop(n)=>{nodes.remove(&n);}
            SceneEvent::PutSection(n,y,m)=>{
                if let Some(p)=nodes.get_mut(&n) {
                    if let Some((_,old))=p.iter_mut().find(|(sy,_)|*sy==y){*old=m;}else{p.push((y,m));}
                } else {
                    nodes.insert(n,vec![(y,m)]);
                }
            }
        }
    }
    st.stream.events=nodes.into_iter().map(|(n,mut p)|{
        p.sort_by_key(|(sy,_)|*sy); SceneEvent::Put(n,p)
    }).collect();
}

#[test]
#[ignore = "native graphics QA; serial full quality blur and temporal detail replay"]
fn detail_motion_replay() {
    // At 2x output with smoothing disabled, a spatial supersampled
    // reference provides a sharper comparison than the aliased raw frame.
    let size=std::env::var("FELLSPAR_DETAIL_SIZE").unwrap_or("1920x1080".into());
    let (a,b)=size.split_once('x').unwrap();
    let (w,h)=(a.parse::<u32>().unwrap(),b.parse::<u32>().unwrap());
    let mode=std::env::var("FELLSPAR_DETAIL_MODE").unwrap_or("taa".into());
    let quality=Quality {taa:mode=="taa",..Quality::default()};
    let selected=std::env::var("FELLSPAR_DETAIL_SCENE").unwrap_or("all".into());
    let capture=std::env::var("FELLSPAR_DETAIL_CAPTURE").unwrap_or("sample".into());
    let frames=std::env::var("FELLSPAR_DETAIL_FRAMES").map_or(Ok(120),|s|s.parse::<usize>()).unwrap();
    let output=std::env::var_os("FELLSPAR_DETAIL_SHOTS").map(std::path::PathBuf::from);
    if let Some(out)=&output{std::fs::create_dir_all(out).unwrap();}
    let config=StreamConfig::default();
    for name in ["chart","natural","shore"] {
        if selected!="all"&&selected!=name{continue;}
        let mut st=Studio::new(2026,w,h,config,quality);
        let mut base=Scene{eye:match name {
            "shore"=>DVec3::new(-319.5,1.55,-895.5),
            _=>DVec3::new(0.5,200.0,0.5),
        },yaw:0.0,pitch:-0.19,days:0.38,clock:30.,clouds:0.42,horizon:config.horizon as f32,fov_y:74f32.to_radians(),..Default::default()};
        st.settle(&base);
        if name=="chart" {
            // Build over already-loaded terrain using real persisted block
            // types in a disposable world. Near pillars reveal far walls.
            let mut y=-1000;
            for x in -9..=9 {for z in -27..=4 {y=y.max(st.world.sky_at(x,z));}}
            let y=y+2;
            base.eye.y=y as f64+2.6;
            for x in -9..=9 {for z in -27..=4 {
                st.world.set(x,y,z,if (x+z)&1==0 {id::FELL_TILE}else{id::FELL_CARVED}).unwrap();
            }}
            for x in -9..=9 {for yy in 1..=6 {
                st.world.set(x,y+yy,-18,if (x+yy)&1==0 {id::CHALK_BRICK}else{id::DARK_BRICK}).unwrap();
            }}
            for x in [-3,2] {for yy in 1..=4 {
                st.world.set(x,y+yy,-6,if x<0{id::BASALT_PILLAR}else{id::MARBLE_TILE}).unwrap();
            }}
            for x in -2..=2 {for yy in 1..=3 {
                st.world.set(x,y+yy,-11,if (x+yy)&1==0{id::FELT_INK}else{id::FELT_WHITE}).unwrap();
            }}
            st.settle(&base);
            base.pitch = -0.08;
        } else if name=="natural" {
            base.eye.y=st.world.sky_at(0,0) as f64+1.75;
            base.yaw=0.28;
        } else {
            assert_eq!(base.in_world(&st.world).submerged,0,"camera begins above water");
        }
        // Canonicalize only initial uploader ordering, leaving all actual
        // geometry, lighting, draw lists, streaming and shading unchanged.
        canonicalize(&mut st);
        let mut timing=Vec::new();
        let mut checksum=0u64;
        for i in 0..(48+frames) {
            let frame=i.saturating_sub(48);
            let t=frame as f64/60.0;
            let drift=(t*2.7).min(5.6);
            let mut scene=Scene {
                eye:base.eye+DVec3::new(drift,if name=="shore"{0.04*(t*7.0).sin()}else{0.045*(t*10.0).sin()},-0.65*t),
                yaw:base.yaw+(0.045*(t*2.5).sin()+0.16*t) as f32,
                pitch:base.pitch+0.013*(t*3.1).sin() as f32,
                roll:0.005*(t*7.0).sin() as f32,
                clock:base.clock+i as f32/60.0,
                days:base.days+i as f64/144000.0,
                ..base
            };
            scene=scene.in_world(&st.world);
            let start=Instant::now();
            st.frame(&scene);st.wait();
            if i>=48{timing.push(start.elapsed().as_secs_f64()*1000.0);}
            let stats=&st.renderer.terrain.stats;
            assert!(!stats.clipped);
            checksum=checksum.wrapping_add(stats.quads_drawn as u64);
            let snap=if capture=="movie"{i>=48&&frame%2==0}else{
                i==47 || (i>=48&&[0,1,2,3,4,5,6,7,8,9,10,11,30,31,32,60,61,62,90,119].contains(&frame))
            };
            if let Some(out)=&output && snap {
                let px=read_pixels(&st.renderer.gpu,&st.target);
                crate::save_png(out.join(format!("{name}-{i:03}.png")).to_str().unwrap(),w,h,&px);
            }
        }
        timing.sort_by(f64::total_cmp);
        let n=timing.len();let med=timing[n/2];let tail=timing[(n*99/100).min(n-1)];
        println!("DETAIL,{name},{mode},{w},{h},{n},{:.4},{med:.4},{tail:.4},{checksum},eye_y={:.3}",n as f64*1000./timing.iter().sum::<f64>(),base.eye.y);
    }
}
