//! Worked surfaces for the eight bell keepers. Bevels, bolts and growth
//! rings keep one texel size over a whole rig, whatever the box behind them.
use super::*;

/// Texels are `density` tiles of 32 to the block.
#[derive(Clone, Copy)]
pub(super) struct Cladding {
    pub skin: Skin,
    pub density: f32,
}

impl Cladding {
    pub(super) const fn plate(density: f32) -> Self {
        Self { skin: Skin::Plate, density }
    }

    pub(super) const fn husk(density: f32) -> Self {
        Self { skin: Skin::Husk, density }
    }

    pub(super) fn block(self, s: &mut Stage, at: Vec3, size: Vec3, color: u32) {
        s.panel(at, size, sk(self.skin), rgb(color), self.density, 0.0);
    }

    /// Live coals, glass and eyes. The rim holds a shape in full glow.
    pub(super) fn lit(self, s: &mut Stage, at: Vec3, size: Vec3, color: u32, light: f32) {
        s.panel(at, size, sk(Skin::Ember), rgb(color), self.density, light.clamp(0.0, 1.0));
    }

    /// A working face under heat. It keeps its bolts and hammer marks.
    pub(super) fn hot(self, s: &mut Stage, at: Vec3, size: Vec3, color: u32, light: f32) {
        s.panel(at, size, sk(self.skin), rgb(color), self.density, light.clamp(0.0, 1.0));
    }

    pub(super) fn limb(self, s: &mut Stage, a: Vec3, b: Vec3, width: f32, depth: f32, color: u32) {
        wildlife::span(s, a, b, width, depth, |s, size| self.block(s, O, size, color));
    }
}

#[test]
fn every_keeper_wears_framed_surfaces_at_one_density() {
    use crate::render::actors::PANEL;
    for kind in KEEPERS {
        let mut s = Stage::default();
        draw(&mut s, kind, &Pose { fury: 0.5, ..Default::default() });
        let framed: Vec<_> = s.list.iter().filter(|a| a.flags & PANEL != 0).collect();
        assert!(framed.len() * 2 > s.list.len(), "{kind:?}: {} of {}", framed.len(), s.list.len());
        assert!(framed.iter().all(|a| a.uv == framed[0].uv && a.uv.z == a.uv.w && a.uv.z >= 1.0), "{kind:?}");
        for a in &framed {
            let skin = Skin::ALL[((a.layers[0] & 1023) - sk(Skin::Plain)) as usize];
            assert!(crate::paint::items::paint_skin(skin).alpha.iter().all(|&v| v == 1.0), "{skin:?} casts a solid shadow");
        }
        // Nothing large is left as flat white.
        for a in &s.list {
            let size = Vec3::from_array([0, 1, 2].map(|k| Vec3::from_array(a.rows.map(|r| r[k])).length()));
            assert!(a.layers[0] & 1023 != sk(Skin::Plain) || size.max_element() < 0.3, "{kind:?} bare box {size}");
        }
    }
}

#[cfg(test)]
const KEEPERS: [Kind; 8] = [
    Kind::Thornback, Kind::Glasswing, Kind::Bellkeeper, Kind::Elderbloom,
    Kind::Sunspindle, Kind::Stormcrown, Kind::Moonwake, Kind::Kilnheart,
];

/// Turntable of all the keepers on a plain floor under an open sky.
#[test]
#[ignore = "requires a graphics adapter"]
fn keeper_stills() {
    use crate::{headless::Studio, models::preview::check_still, render::{Quality, Scene, read_pixels}};
    use fellspar_core::stream::StreamConfig;
    use glam::Mat4;
    let (w, h) = (1200, 800);
    let config = StreamConfig { detail: 2.0, horizon: 640.0, workers: 2 };
    let mut st = Studio::new(2026, w, h, config, Quality { shadow_size: 1024, cascades: 2, ..Default::default() });
    let mut scene = Scene { fov_y: 35_f32.to_radians(), clock: 10.0, horizon: config.horizon as f32, ..Scene::default() };
    scene.eye.y = 260.0;
    st.settle(&scene);
    // KEEPER=Sunspindle limits a review to one model.
    let only = std::env::var("KEEPER").ok();
    for kind in KEEPERS.into_iter().filter(|k| only.as_ref().is_none_or(|n| format!("{k:?}") == *n)) {
        let tall = kind.traits().body.height.max(2.2) as f32;
        let (back, focus) = match kind {
            Kind::Moonwake => (17.0, 2.6),
            Kind::Stormcrown => (14.0, 2.4),
            Kind::Kilnheart => (15.0, 2.5),
            Kind::Sunspindle => (13.5, 2.1),
            _ => (tall * 2.9, tall * 0.48),
        };
        let guard = Pose { age: 2.0, ..Default::default() };
        let tell = Pose { age: 2.3, windup: 1.0, fury: 1.0, ..Default::default() };
        for (name, turn, pitch, near, pose) in [
            ("front", PI - 0.36, -0.16, 1.0, &guard),
            ("side", 1.34, -0.2, 1.0, &guard),
            ("rear", -0.62, -0.3, 1.0, &guard),
            ("fury", PI + 0.42, -0.1, 1.0, &tell),
            ("close", PI - 0.5, -0.12, 0.52, &guard),
        ] {
            scene.pitch = pitch;
            st.stage.clear();
            let offset = scene.forward() * (back * near) - ry(turn) * (Vec3::Y * focus);
            st.stage.at = Mat4::from_translation(offset) * Mat4::from_rotation_y(turn);
            st.stage.cube(vec3(0.0, -0.106, 0.0), vec3(46.0, 0.21, 46.0), sk(Skin::Plain), rgb(0x798692));
            draw(&mut st.stage, kind, pose);
            st.stage.world_end = st.stage.list.len() as u32;
            st.renderer.cut();
            for _ in 0..10 {
                st.frame(&scene);
            }
            let pixels = read_pixels(&st.renderer.gpu, &st.target);
            check_still(&format!("keeper-{kind:?}-{name}"), w, h, &pixels);
        }
    }
}
