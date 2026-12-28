//! Player preferences and where files live.

use crate::render::Quality;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Slider stops in FPS. Custom caps between these limits also work in settings.json.
pub const FRAME_CAPS: &[u32] = &[15, 30, 40, 45, 50, 60, 72, 75, 90, 100, 120, 144, 165, 180, 240, 360];
pub const AUTO_FPS: &[u32] = &[0, 30, 40, 45, 60, 75, 90, 120, 144, 165, 180, 240];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Full-detail radius in 32-block columns.
    pub detail: f64,
    /// How far the land reaches, in blocks.
    pub horizon: f64,
    /// 0 off, then 1024, 2048 and 4096 texel maps.
    pub shadows: u8,
    /// Water reflections: sky, screen, world.
    pub reflections: u8,
    /// Population budget for natural spawns.
    pub wildlife: u32,
    pub particles: f32,
    /// Manual resolution, also the upper limit for automatic resolution.
    pub scale: f32,
    /// Frame rate to aim for when adapting resolution. Zero keeps a fixed scale.
    pub auto_fps: u32,
    pub smoothing: bool,
    pub bloom: bool,
    pub sunbeams: bool,
    pub vsync: bool,
    /// Frames per second during play. Zero removes the cap.
    pub frame_limit: u32,
    pub show_fps: bool,
    pub brightness: f32,
    /// Extra ambient sky light on the Surface at night.
    pub night_fill: f32,
    pub fov: f32,
    /// Optical zoom while holding Z, independent of interface size.
    pub magnification: f32,
    pub sensitivity: f32,
    pub invert: bool,
    pub bob: bool,
    pub hand_motion: f32,
    pub volume: f32,
    pub music: f32,
    pub effects: f32,
    pub ambience: f32,
    pub zoom: f32,
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            detail: 9.0,
            horizon: 8192.0,
            shadows: 2,
            reflections: 2,
            wildlife: 70,
            particles: 1.0,
            scale: 1.0,
            auto_fps: 0,
            smoothing: true,
            bloom: true,
            sunbeams: true,
            vsync: true,
            frame_limit: 0,
            show_fps: true,
            brightness: 1.0,
            night_fill: 0.0,
            fov: 74.0,
            magnification: 3.5,
            sensitivity: 1.0,
            invert: false,
            bob: true,
            hand_motion: 1.0,
            volume: 0.8,
            music: 0.55,
            effects: 1.0,
            ambience: 1.0,
            zoom: 1.0,
            fullscreen: false,
        }
    }
}

/// Per-user folder for worlds and settings.
pub fn home() -> PathBuf {
    if let Some(p) = std::env::var_os("FELLSPAR_HOME") {
        return p.into();
    }
    let h = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_else(|| ".".into()));
    if cfg!(target_os = "macos") {
        h.join("Library/Application Support/Fellspar")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map_or(h, PathBuf::from).join("Fellspar")
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or(h.join(".local/share"), PathBuf::from).join("fellspar")
    }
}

impl Settings {
    pub fn load(root: &std::path::Path) -> Settings {
        std::fs::read(root.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<Settings>(&b).ok()).unwrap_or_default().sane()
    }

    /// Keep hand-edited files within limits the engine supports.
    fn sane(mut self) -> Settings {
        self.detail = self.detail.clamp(4.0, 20.0);
        self.horizon = self.horizon.clamp(512.0, 32_768.0);
        self.shadows = self.shadows.min(3);
        self.reflections = self.reflections.min(2);
        self.wildlife = self.wildlife.min(140);
        self.particles = self.particles.clamp(0.0, 1.0);
        if self.frame_limit != 0 {
            self.frame_limit = self.frame_limit.clamp(FRAME_CAPS[0], FRAME_CAPS[FRAME_CAPS.len() - 1]);
        }
        self.scale = self.scale.clamp(0.4, 1.5);
        if self.auto_fps != 0 {
            self.auto_fps = self.auto_fps.clamp(AUTO_FPS[1], AUTO_FPS[AUTO_FPS.len() - 1]);
        }
        self.fov = self.fov.clamp(50.0, 110.0);
        self.magnification = self.magnification.clamp(1.5, 8.0);
        self.hand_motion = self.hand_motion.clamp(0.0, 1.0);
        self.brightness = self.brightness.clamp(0.5, 2.0);
        self.night_fill = self.night_fill.clamp(0.0, 1.0);
        self.sensitivity = self.sensitivity.clamp(0.1, 4.0);
        self.volume = self.volume.clamp(0.0, 1.0);
        self.music = self.music.clamp(0.0, 1.0);
        self.effects = self.effects.clamp(0.0, 1.0);
        self.ambience = self.ambience.clamp(0.0, 1.0);
        self.zoom = self.zoom.clamp(0.7, 1.5);
        self
    }

    pub fn save(&self, root: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(root)?;
        fellspar_core::save::write_safely(&root.join("settings.json"), &serde_json::to_vec_pretty(self)?)
    }

    pub fn quality(&self) -> Quality {
        Quality {
            shadow_size: [0, 1024, 2048, 4096][self.shadows as usize],
            cascades: 4,
            taa: self.smoothing,
            bloom: self.bloom,
            sunbeams: self.sunbeams,
            reflections: self.reflections,
            scale: self.scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_files_keep_existing_preferences_and_gain_the_new_defaults() {
        let root = std::env::temp_dir().join(format!("fellspar-preferences-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let old = br#"{
            "detail":6,"horizon":2048,"shadows":1,"scale":0.8,"smoothing":false,
            "bloom":false,"vsync":false,"show_fps":false,"brightness":1.1,"fov":90,
            "sensitivity":2,"invert":true,"bob":false,"volume":0.6,"music":0.2,
            "zoom":1.25,"fullscreen":true
        }"#;
        std::fs::write(root.join("settings.json"), old).unwrap();
        let prefs = Settings::load(&root);
        assert_eq!(prefs, Settings {
            detail: 6.0, horizon: 2048.0, shadows: 1, scale: 0.8, smoothing: false,
            bloom: false, sunbeams: true, vsync: false, show_fps: false, brightness: 1.1, fov: 90.0,
            sensitivity: 2.0, invert: true, bob: false, volume: 0.6, music: 0.2, effects: 1.0, ambience: 1.0,
            zoom: 1.25, fullscreen: true, auto_fps: 0, night_fill: 0.0,
            magnification: 3.5, reflections: 2, wildlife: 70, hand_motion: 1.0, particles: 1.0, frame_limit: 0,
        });
        let changed = Settings {
            magnification: 6.0, reflections: 1, wildlife: 0, hand_motion: 0.25, particles: 0.0, frame_limit: 59,
            auto_fps: 75, night_fill: 0.6, effects: 0.25, ambience: 0.0, sunbeams: false, ..prefs
        };
        changed.save(&root).unwrap();
        let loaded = Settings::load(&root);
        assert_eq!(loaded, changed);
        assert_eq!(loaded.quality().reflections, 1);
        assert!(!loaded.quality().sunbeams);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hand_edited_preferences_respect_limits() {
        let high = Settings {
            magnification: 12.0, reflections: 99, wildlife: 900, hand_motion: 1.2, particles: 2.0, frame_limit: 5000, auto_fps: 5000,
            effects: 1.1, ambience: 4.0,
            ..Settings::default()
        }.sane();
        assert_eq!((high.magnification, high.reflections, high.wildlife), (8.0, 2, 140));
        assert_eq!((high.hand_motion, high.particles, high.frame_limit), (1.0, 1.0, 360));
        assert_eq!((high.effects, high.ambience), (1.0, 1.0));
        let low = Settings {
            magnification: -1.0, reflections: 0, wildlife: 0, hand_motion: -1.0, particles: -0.5, frame_limit: 1, auto_fps: 1,
            effects: -0.1, ambience: -5.0,
            ..Settings::default()
        }.sane();
        assert_eq!((low.magnification, low.quality().reflections, low.wildlife), (1.5, 0, 0));
        assert_eq!((low.hand_motion, low.particles, low.frame_limit), (0.0, 0.0, 15));
        assert_eq!((low.effects, low.ambience), (0.0, 0.0));
        assert_eq!(Settings::default().sane().frame_limit, 0);
        assert_eq!((low.auto_fps, high.auto_fps, Settings::default().sane().auto_fps), (30, 240, 0));
    }
}
