use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsMode {
    Native30,
    AutoVsync,
    Fps60,
    Fps120,
    Uncapped,
}

impl FpsMode {
    pub fn to_arg(&self) -> Option<&'static str> {
        match self {
            FpsMode::Native30 => Some("native"),
            FpsMode::AutoVsync => Some("auto"),
            FpsMode::Fps60 => Some("60"),
            FpsMode::Fps120 => Some("120"),
            FpsMode::Uncapped => Some("uncapped"),
        }
    }

    #[allow(dead_code)]
    pub fn display_label(&self) -> &'static str {
        match self {
            FpsMode::Native30 => "30 FPS (Original GM8)",
            FpsMode::AutoVsync => "Auto (VSync fluido)",
            FpsMode::Fps60 => "60 FPS (Interpolación recomendada)",
            FpsMode::Fps120 => "120 FPS (Alta tasa de refresco)",
            FpsMode::Uncapped => "Sin Límite (Máximo rendimiento)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub runner_path: PathBuf,
    pub game_path: PathBuf,
    pub fps_mode: FpsMode,
    pub show_fps: bool,
    pub auto_backup_saves: bool,
    pub strict_data_check: bool,
    pub crt_enabled: bool,
    pub crt_curvature: f32,
    pub crt_scanline: f32,
    pub gb_enabled: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            runner_path: PathBuf::from("bin").join("gm8emulator.exe"),
            game_path: PathBuf::from("game"),
            fps_mode: FpsMode::Fps60,
            show_fps: false,
            auto_backup_saves: true,
            strict_data_check: false,
            crt_enabled: false,
            crt_curvature: 0.03,
            crt_scanline: 0.25,
            gb_enabled: false,
        }
    }
}

impl LauncherConfig {
    const CONFIG_FILE: &'static str = "launcher_config.json";

    pub fn load() -> Self {
        if Path::new(Self::CONFIG_FILE).exists() {
            if let Ok(data) = fs::read_to_string(Self::CONFIG_FILE) {
                if let Ok(cfg) = serde_json::from_str(&data) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(Self::CONFIG_FILE, json)
    }
}
