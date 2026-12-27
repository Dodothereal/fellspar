//! Player preferences and where files live.

use crate::render::Quality;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Full-detail radius in 32-block columns.
    pub detail: f64,
    /// How far the land reaches, in blocks.
    pub horizon: f64,
    /// 0 off, then 1024, 2048 and 4096 texel maps.
    pub shadows: u8,
    pub scale: f32,
    pub smoothing: bool,
    pub bloom: bool,
    pub vsync: bool,
    pub show_fps: bool,
    pub brightness: f32,
    pub fov: f32,
    pub sensitivity: f32,
    pub invert: bool,
    pub bob: bool,
    pub volume: f32,
    pub music: f32,
    pub zoom: f32,
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            detail: 9.0,
            horizon: 8192.0,
            shadows: 2,
            scale: 1.0,
            smoothing: true,
            bloom: true,
            vsync: true,
            show_fps: true,
            brightness: 1.0,
            fov: 74.0,
            sensitivity: 1.0,
            invert: false,
            bob: true,
            volume: 0.8,
            music: 0.55,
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
        self.scale = self.scale.clamp(0.4, 1.5);
        self.fov = self.fov.clamp(50.0, 110.0);
        self.brightness = self.brightness.clamp(0.5, 2.0);
        self.sensitivity = self.sensitivity.clamp(0.1, 4.0);
        self.volume = self.volume.clamp(0.0, 1.0);
        self.music = self.music.clamp(0.0, 1.0);
        self.zoom = self.zoom.clamp(0.7, 1.5);
        self
    }

    pub fn save(&self, root: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(root)?;
        fellspar_core::save::write_safely(&root.join("settings.json"), &serde_json::to_vec_pretty(self)?)
    }

    pub fn quality(&self) -> Quality {
        Quality { shadow_size: [0, 1024, 2048, 4096][self.shadows as usize], cascades: 4, taa: self.smoothing, bloom: self.bloom, scale: self.scale }
    }
}
