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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    Obsidian,
    PokeCrimson,
    HoennEmerald,
    GameBoyDmg,
    JohtoGold,
    SinnohAether,
    KalosPrism,
    HighContrast,
}

impl Default for ThemePreset {
    fn default() -> Self {
        ThemePreset::Obsidian
    }
}

impl ThemePreset {
    pub fn label(&self) -> &'static str {
        match self {
            ThemePreset::Obsidian => "Obsidiana",
            ThemePreset::PokeCrimson => "Kanto Carmesí",
            ThemePreset::HoennEmerald => "Hoenn Esmeralda",
            ThemePreset::GameBoyDmg => "Game Boy DMG",
            ThemePreset::JohtoGold => "Johto Oro",
            ThemePreset::SinnohAether => "Sinnoh Éter",
            ThemePreset::KalosPrism => "Kalos Prisma",
            ThemePreset::HighContrast => "Alto Contraste",
        }
    }

    pub const ALL: [ThemePreset; 8] = [
        ThemePreset::Obsidian,
        ThemePreset::PokeCrimson,
        ThemePreset::HoennEmerald,
        ThemePreset::GameBoyDmg,
        ThemePreset::JohtoGold,
        ThemePreset::SinnohAether,
        ThemePreset::KalosPrism,
        ThemePreset::HighContrast,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessPriority {
    Normal,
    AboveNormal,
}

impl Default for ProcessPriority {
    fn default() -> Self {
        ProcessPriority::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RendererBackend {
    Auto,
    Angle,
    Dx12,
    Vulkan,
    OpenGl,
}

impl Default for RendererBackend {
    fn default() -> Self {
        RendererBackend::Auto
    }
}

impl RendererBackend {
    pub const ALL: [RendererBackend; 5] = [
        RendererBackend::Auto,
        RendererBackend::Angle,
        RendererBackend::Dx12,
        RendererBackend::Vulkan,
        RendererBackend::OpenGl,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RendererBackend::Auto => "Auto (Rec.)",
            RendererBackend::Angle => "ANGLE D3D11",
            RendererBackend::Dx12 => "DX12 WGPU",
            RendererBackend::Vulkan => "Vulkan WGPU",
            RendererBackend::OpenGl => "OpenGL",
        }
    }

    pub fn env_pair(self) -> (&'static str, Option<&'static str>) {
        match self {
            RendererBackend::Auto => ("auto", None),
            RendererBackend::Angle => ("angle", None),
            RendererBackend::Dx12 => ("wgpu", Some("dx12")),
            RendererBackend::Vulkan => ("wgpu", Some("vulkan")),
            RendererBackend::OpenGl => ("opengl", None),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_online_protocol() -> String {
    "relay".to_string()
}

fn default_online_server() -> String {
    "127.0.0.1:7777".to_string()
}

fn default_online_name() -> String {
    "Jugador".to_string()
}

fn default_online_room() -> String {
    "mundo".to_string()
}

fn default_zibelan_mode() -> String {
    "world".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnlineEngineConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_online_protocol")]
    pub protocol: String,
    #[serde(default = "default_online_protocol")]
    pub mode: String,
    #[serde(default = "default_zibelan_mode")]
    pub zibelan_mode: String,
    #[serde(default = "default_online_server")]
    pub server: String,
    #[serde(default = "default_online_name")]
    pub name: String,
    #[serde(default = "default_online_room")]
    pub room: String,
    #[serde(default)]
    pub bridge_upstream: String,
}

impl Default for OnlineEngineConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            protocol: default_online_protocol(),
            mode: "zibelan".to_string(),
            zibelan_mode: default_zibelan_mode(),
            server: default_online_server(),
            name: default_online_name(),
            room: default_online_room(),
            bridge_upstream: String::new(),
        }
    }
}

impl OnlineEngineConfig {
    pub fn normalized(&self) -> Self {
        let proto = if self.protocol.eq_ignore_ascii_case("zibelan") {
            "zibelan".to_string()
        } else {
            "relay".to_string()
        };
        let fallback = if proto == "zibelan" {
            "64.177.48.215:5000"
        } else {
            "127.0.0.1:7777"
        };
        let srv = self.server.trim();
        let server = if srv.is_empty() {
            fallback.to_string()
        } else {
            srv.to_string()
        };
        let name = if self.name.trim().is_empty() {
            "Jugador".to_string()
        } else {
            self.name.trim().to_string()
        };
        let room = if self.room.trim().is_empty() {
            "mundo".to_string()
        } else {
            self.room.trim().to_string()
        };
        Self {
            enabled: self.enabled,
            protocol: proto,
            // OpenGMK usa `mode: "zibelan"` + `zibelan_mode: "world"` para conectar por TCP tanto a LAN como a servidor público
            mode: "zibelan".to_string(),
            zibelan_mode: "world".to_string(),
            server,
            name,
            room,
            bridge_upstream: self.bridge_upstream.trim().to_string(),
        }
    }

    pub fn write_to_game_dir(&self, game_path: &Path) -> Result<PathBuf, std::io::Error> {
        let dir = if game_path.is_file() {
            game_path.parent().unwrap_or_else(|| Path::new("."))
        } else {
            game_path
        };
        let target = dir.join("reloaded-online.json");
        let json = serde_json::to_string_pretty(&self.normalized())
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        crate::saves::atomic_write_file(&target, json.as_bytes())?;
        Ok(target)
    }
}
fn default_schema_v1() -> u32 {
    1
}
fn default_crt_aberration() -> f32 {
    0.002
}
fn default_crt_vignette() -> f32 {
    0.12
}
fn default_crt_brightness() -> f32 {
    1.05
}
fn default_crt_saturation() -> f32 {
    1.0
}
fn default_quick_menu_key() -> String {
    "F11".to_string()
}
fn default_turbo_key() -> String {
    "F8".to_string()
}
fn default_turbo_mult() -> f32 {
    2.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerModel {
    Auto,
    Xbox,
    PlayStation,
    SwitchPro,
    Generic,
}

impl Default for ControllerModel {
    fn default() -> Self {
        ControllerModel::Auto
    }
}

impl ControllerModel {
    pub const ALL: [ControllerModel; 5] = [
        ControllerModel::Auto,
        ControllerModel::Xbox,
        ControllerModel::PlayStation,
        ControllerModel::SwitchPro,
        ControllerModel::Generic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ControllerModel::Auto => "Auto",
            ControllerModel::Xbox => "Xbox Series",
            ControllerModel::PlayStation => "PS4 / PS5",
            ControllerModel::SwitchPro => "Switch Pro",
            ControllerModel::Generic => "Genérico",
        }
    }
}
fn default_retention() -> usize {
    15
}
fn default_backups_dir() -> PathBuf {
    PathBuf::from("backups")
}
fn default_window_size() -> [f32; 2] {
    [920.0, 620.0]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherConfig {
    #[serde(default = "default_schema_v1")]
    pub schema_version: u32,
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

    #[serde(default)]
    pub theme: ThemePreset,
    #[serde(default)]
    pub process_priority: ProcessPriority,
    #[serde(default)]
    pub show_console: bool,
    #[serde(default)]
    pub extra_args: String,
    #[serde(default = "default_crt_aberration")]
    pub crt_aberration: f32,
    #[serde(default = "default_crt_vignette")]
    pub crt_vignette: f32,
    #[serde(default = "default_crt_brightness")]
    pub crt_brightness: f32,
    #[serde(default = "default_crt_saturation")]
    pub crt_saturation: f32,
    #[serde(default = "default_retention")]
    pub backup_retention_limit: usize,
    #[serde(default = "default_backups_dir")]
    pub backups_dir: PathBuf,
    #[serde(default = "default_true")]
    pub remember_window: bool,
    #[serde(default = "default_window_size")]
    pub window_size: [f32; 2],
    #[serde(default)]
    pub last_tab: u8,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub renderer_backend: RendererBackend,
    #[serde(default = "default_true")]
    pub soundfont_enabled: bool,
    #[serde(default)]
    pub custom_soundfont: Option<PathBuf>,
    #[serde(default)]
    pub online: OnlineEngineConfig,
    #[serde(default)]
    pub controller_model: ControllerModel,
    #[serde(default = "default_quick_menu_key")]
    pub quick_menu_key: String,
    #[serde(default = "default_turbo_key")]
    pub turbo_key: String,
    #[serde(default = "default_turbo_mult")]
    pub default_turbo_mult: f32,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            schema_version: default_schema_v1(),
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
            theme: ThemePreset::Obsidian,
            process_priority: ProcessPriority::Normal,
            show_console: false,
            extra_args: String::new(),
            crt_aberration: default_crt_aberration(),
            crt_vignette: default_crt_vignette(),
            crt_brightness: default_crt_brightness(),
            crt_saturation: default_crt_saturation(),
            backup_retention_limit: default_retention(),
            backups_dir: default_backups_dir(),
            remember_window: true,
            window_size: default_window_size(),
            last_tab: 0,
            minimize_to_tray: true,
            renderer_backend: RendererBackend::default(),
            soundfont_enabled: true,
            custom_soundfont: None,
            online: OnlineEngineConfig::default(),
            controller_model: ControllerModel::Auto,
            quick_menu_key: default_quick_menu_key(),
            turbo_key: default_turbo_key(),
            default_turbo_mult: default_turbo_mult(),
        }
    }
}

impl LauncherConfig {
    pub fn config_path() -> PathBuf {
        crate::paths::AppPaths::get().config_file()
    }

    pub fn effective_runner_path(&self) -> PathBuf {
        crate::paths::AppPaths::get().resolve_install(&self.runner_path)
    }

    pub fn effective_game_path(&self) -> PathBuf {
        crate::paths::AppPaths::get().resolve_install(&self.game_path)
    }

    pub fn effective_backups_dir(&self) -> PathBuf {
        crate::paths::AppPaths::get().resolve_data(&self.backups_dir)
    }

    pub fn load_from_path(path: &Path) -> Self {
        let bak_path = path.with_extension("json.bak");
        for cand in [path, bak_path.as_path()] {
            if cand.is_file() {
                if let Ok(data) = fs::read_to_string(cand) {
                    if let Ok(mut cfg) = serde_json::from_str::<Self>(&data) {
                        if cfg.schema_version == 0 {
                            cfg.schema_version = default_schema_v1();
                        }
                        return cfg;
                    }
                }
            }
        }
        Self::default()
    }

    pub fn load() -> Self {
        Self::load_from_path(&Self::config_path())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), std::io::Error> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        if path.is_file() {
            if let Ok(existing) = fs::read(path) {
                if serde_json::from_slice::<Self>(&existing).is_ok() {
                    let _ = crate::saves::atomic_write_file(&path.with_extension("json.bak"), &existing);
                }
            }
        }
        crate::saves::atomic_write_file(path, json.as_bytes())
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        self.save_to_path(&Self::config_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_json_deserializes_and_recovers_from_bak() {
        let legacy_json = r#"{
            "runner_path": "bin\\gm8emulator.exe",
            "game_path": "game",
            "fps_mode": "Fps60",
            "show_fps": false,
            "auto_backup_saves": true,
            "strict_data_check": false,
            "crt_enabled": false,
            "crt_curvature": 0.03,
            "crt_scanline": 0.25,
            "gb_enabled": false
        }"#;
        let cfg: LauncherConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(cfg.schema_version, 1);
        assert_eq!(cfg.quick_menu_key, default_quick_menu_key());
        assert_eq!(cfg.turbo_key, default_turbo_key());
        assert_eq!(cfg.default_turbo_mult, default_turbo_mult());

        let dir = std::env::temp_dir().join(format!("reloaded_cfg_bak_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_file = dir.join("launcher_config.json");
        let mut custom = LauncherConfig::default();
        custom.fps_mode = FpsMode::Fps120;
        custom.save_to_path(&cfg_file).unwrap();
        custom.fps_mode = FpsMode::AutoVsync;
        custom.save_to_path(&cfg_file).unwrap();
        // Corromper primario y verificar recuperación automática desde .json.bak
        fs::write(&cfg_file, "{corrupt_json").unwrap();
        let recovered = LauncherConfig::load_from_path(&cfg_file);
        assert_eq!(recovered.fps_mode, FpsMode::Fps120);
        let _ = fs::remove_dir_all(&dir);
    }
}
