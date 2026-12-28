// Temporary native QA fixture: enabled only with an explicit isolated profile.
// It is applied to diagnostic binaries, never included in the shipped app.
use super::{Game, Screen, Window, Instant};
use fellspar_core::{block::id, player::Mode};
use glam::DVec3;
use winit::{dpi::LogicalSize, keyboard::KeyCode};

#[derive(Default)]
pub(super) struct Probe {
    phase: u8,
    warm: usize,
    frames: usize,
    start: Option<Instant>,
    origin: DVec3,
}

impl Probe {
    pub fn start(game:&mut Game) -> Option<Self> {
        std::env::var_os("FELLSPAR_NATIVE_WATER_PROBE")?;
        assert!(std::env::var_os("FELLSPAR_HOME").is_some(), "QA requires an isolated explicit home");
        assert!(game.root.to_string_lossy().contains("/perf-evidence/runtime-v5/profiles/"),"QA home must be our disposable profile");
        assert_eq!(game.settings, crate::play::settings::Settings::default());
        game.create("Native shoreline QA", "2026",Mode::Shape).unwrap();
        Some(Self::default())
    }

    pub fn before(&mut self, g:&mut Game, window:&Window) -> bool {
        if g.screen!=Screen::Play { return false; }
        let s=&mut g.session;
        match self.phase {
            0 if s.stream.settled() => {
                let p=&mut s.sim.player;
                p.relocate(DVec3::new(-319.5,4.,-895.5));
                p.flying=true;
                s.sim.creatures.clear();
                s.sim.rules.spawns=false;
                s.sim.days=0.38;
                g.renderer.cut();
                self.phase=1;
            }
            1 if s.stream.settled() => {
                // A flat deck one step over the open sea, and a patterned
                // boathouse-like structure across the water. Geometry is
                // real voxel data and the subsequent walk uses real input.
                for x in -336..=-301 {
                    for z in -897..=-893 {
                        s.sim.world.set(x,-1,z,id::DUSK_PLANK).unwrap();
                        s.sim.world.set(x,0,z,id::AIR).unwrap();
                        s.sim.world.set(x,1,z,id::AIR).unwrap();
                    }
                }
                for x in -333..=-303 {
                    for y in 0..=7 {
                        if x%5==0 || y==7 || y==0 {
                            s.sim.world.set(x,y,-903,if (x+y)%2==0{id::LANTERN_PLANK}else{id::CHALK_BRICK}).unwrap();
                        }
                    }
                }
                let p=&mut s.sim.player;
                self.origin=DVec3::new(-334.5,0.,-895.5);
                p.relocate(self.origin);
                p.flying=false;
                p.yaw=0.;
                p.pitch=-22f32.to_radians();
                s.sim.weather.storm=0.;
                s.sim.weather.goal=0.;
                s.sim.weather.cloud=0.4;
                g.renderer.cut();
                if std::env::var_os("FELLSPAR_NATIVE_ODD_SIZE").is_some() {
                    let _=window.request_inner_size(LogicalSize::new(1367.,793.));
                }
                self.phase=2;
            }
            2 if s.stream.settled() => {
                self.warm+=1;
                if self.warm>=60 {
                    let p=&mut s.sim.player;
                    self.origin=p.pos;
                    g.input.key(KeyCode::KeyD,true);
                    self.start=Some(Instant::now());
                    self.phase=3;
                    println!("native-water-start inner={}x{} dpi={} configured setting scale={} vsync={} smoothing={} reflections={} auto={} at={:?}",window.inner_size().width,window.inner_size().height,window.scale_factor(),g.settings.scale,g.settings.vsync,g.settings.smoothing,g.settings.reflections,g.settings.auto_fps,p.pos);
                }
            }
            _=>{}
        }
        self.phase==3
    }

    pub fn after(&mut self,g:&mut Game, window:&Window, size:(u32,u32), render:(u32,u32), texture:wgpu::Extent3d, dt:f32, acquire:f32, frame:f32) {
        if self.phase!=3 {return;}
        let s=&g.session;
        let eye=s.camera(0.,&g.settings).eye;
        let p=&s.sim.player;
        let inner=window.inner_size();
        let displacement=(p.pos-self.origin).length();
        println!("native-water,{},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{},{},{},{},{:.4},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9}",self.frames,dt*1000.,acquire,frame,g.prepared_ms,inner.width,inner.height,size.0,size.1,texture.width,texture.height,render.0,render.1,g.renderer.quality.scale,p.pos.x,p.pos.y,p.pos.z,eye.x,eye.y,eye.z);
        let m=g.renderer.probe_mirror;
        println!("native-reflect,{},{},{},{},{},{},{},{},{:.9},{:.9},{:.9}",self.frames,m[0],m[1],m[2],m[3],m[4],m[5],m[6],m[7],m[8],m[9]);
        self.frames+=1;
        if self.frames==240 || displacement>=27.5 {
            println!("native-water-end frames={} distance={displacement:.6} elapsed={:.4} floor={} eye={:?}",self.frames,self.start.unwrap().elapsed().as_secs_f32(),p.contact.floor,eye);
            assert!(displacement>8.0 && p.contact.floor && p.pos.y.abs()<0.1);
            g.input.key(KeyCode::KeyD,false);
            g.quit=true;
            self.phase=4;
        }
    }
}
