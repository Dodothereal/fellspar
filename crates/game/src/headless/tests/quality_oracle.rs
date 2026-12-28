//! Deterministic full-quality motion test for before/after renderer comparison.
//! Offscreen native GPU; no player profile, no automatic graphics changes.
//! FELLSPAR_MOTION_SHOTS=<dir> saves RGB/RGBA frames at fixed frame numbers.
//! FELLSPAR_MOTION_SIZE=widthxheight selects equal-size A/B workload.
use super::*;
use crate::{models::{self, Pose}, render::actors::{rgb, UNLIT}};
use fellspar_core::creature::Kind;
use glam::{Mat4, Vec3, Vec4};

#[test]
#[ignore = "native Metal render / image evidence; run serially"]
fn full_quality_motion_oracle() {
    let size = std::env::var("FELLSPAR_MOTION_SIZE").unwrap_or("1920x1080".into());
    let (a,b) = size.split_once('x').unwrap();
    let (w,h) = (a.parse::<u32>().unwrap(), b.parse::<u32>().unwrap());
    let out = std::env::var_os("FELLSPAR_MOTION_SHOTS").map(std::path::PathBuf::from);
    if let Some(p) = &out { std::fs::create_dir_all(p).unwrap(); }
    let frames: usize = std::env::var("FELLSPAR_MOTION_FRAMES").map_or(Ok(240), |s| s.parse()).unwrap();
    let config = StreamConfig::default();
    println!("full quality, original 8 km horizon, {w}x{h}, {} workers",config.workers);
    for (name, start, yaw, pitch) in [
        ("open-sea", DVec3::new(-319.5, 4.0, -895.5), 0.0, -0.13),
        ("submerged", DVec3::new(-319.5, -2.5, -895.5), 0.0, 0.87),
        ("overlook", DVec3::new(1280.5, 300.0, -511.5), 1.0, -0.22),
    ] {
        let mut st=Studio::new(2026,w,h,config,Quality::default());
        let base=Scene { eye:start, yaw, pitch, clock:5.0, days:0.38, horizon:config.horizon as f32, ..Default::default() };
        st.settle(&base);
        // A settled initial snapshot is order-independent while the GPU heap
        // addresses depend on worker completion order. Canonicalize only
        // this fixture (not the game or production performance benchmark)
        // so overdraw/ties and TAA cannot amplify scheduling noise.
        use fellspar_core::stream::SceneEvent;
        let mut final_nodes = std::collections::BTreeMap::new();
        for e in std::mem::take(&mut st.stream.events) {
            match e {
                SceneEvent::Put(n, parts) => { final_nodes.insert(n, parts); }
                SceneEvent::Drop(n) => { final_nodes.remove(&n); }
                SceneEvent::PutSection(n, y, mesh) => {
                    let parts = final_nodes.get_mut(&n).expect("initial mesh before edit");
                    if let Some((_, old)) = parts.iter_mut().find(|(sy, _)| *sy == y) {
                        *old = mesh;
                    } else { parts.push((y, mesh)); }
                }
            }
        }
        st.stream.events = final_nodes.into_iter().map(|(n, mut parts)| {
            parts.sort_by_key(|(sy, _)| *sy);
            SceneEvent::Put(n, parts)
        }).collect();
        let mut durations=Vec::new();
        let mut checksum=0u64;
        for i in 0..(32+frames) {
            let time=i as f32 /120.0;
            let mut s=Scene {
                eye:base.eye+DVec3::new(0.35*(time as f64),0.14*(time*1.6).sin() as f64,0.28*(time as f64)),
                yaw:base.yaw+0.12*(time*0.8).sin(), pitch:base.pitch+0.04*(time*1.8).sin(),
                clock:base.clock+time, days:base.days+f64::from(time)/2400.0,
                clouds:0.42+0.18*(time*1.25).sin(), rain:0.12*(1.0+(time*0.8).sin()),
                ..base
            };
            s=s.in_world(&st.world);
            st.stage.clear();
            // The wildlife and sunlit panel move throughout the trace, making
            // color history and world reflection/occlusion paths observable.
            st.stage.light=Vec4::X;
            st.stage.at=Mat4::from_translation(Vec3::new(1.7*(time*1.8).sin(),0.35,-4.5));
            models::draw(&mut st.stage,Kind::Lanternmoth,&Pose{ age:time, air:1.0, seed:23, ..Default::default()});
            st.stage.at=Mat4::IDENTITY;
            st.stage.flags=UNLIT;
            st.stage.cube(Vec3::new(-1.3+0.2*(time*1.4).cos(),1.1,-5.7),Vec3::new(0.7,0.6,0.15),crate::paint::skin_layer(crate::paint::items::Skin::Plain),rgb(0x33a0a9));
            st.stage.world_end=st.stage.list.len() as u32;
            let began=Instant::now();
            st.frame(&s); st.wait();
            if i>=32 {durations.push(began.elapsed().as_secs_f64()*1000.0);}
            let stats=&st.renderer.terrain.stats;
            assert!(!stats.clipped);
            checksum=checksum.wrapping_add(stats.quads_drawn as u64);
            // Capture first frame/history warmup/steady movement. Capture
            // runs separately from performance runs, never times readback.
            if let Some(out)=&out && [0,5,16,31,47,63,95,127,159,223].contains(&i) {
                let px=read_pixels(&st.renderer.gpu,&st.target);
                let path=out.join(format!("{name}-{i:03}.png"));
                crate::save_png(path.to_str().unwrap(),w,h,&px);
            }
        }
        durations.sort_by(f64::total_cmp);
        let n=durations.len();
        let p=|q:usize|durations[(n*q).div_ceil(100).saturating_sub(1)];
        let tail=&durations[n-n.div_ceil(100)..];
        let fps=1000.0*n as f64/durations.iter().sum::<f64>();
        let low=1000.0*tail.len() as f64/tail.iter().sum::<f64>();
        println!("MOTION,{name},{w},{h},{n},{fps:.6},{:.6},{:.6},{:.6},{low:.6},{checksum}",p(50),p(95),p(99));
        println!("{:?}",st.renderer.times);
    }
}
