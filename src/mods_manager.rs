use crate::config::LauncherConfig;
use crate::saves::atomic_write_file;
use std::fs;
use std::path::{Path, PathBuf};

fn write_if_changed(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Ok(existing) = fs::read(path) {
        if existing == content {
            return Ok(());
        }
    }
    atomic_write_file(path, content)
}

#[derive(Debug, Clone)]
pub struct CustomModInfo {
    pub folder_name: String,
    pub display_name: String,
    pub enabled: bool,
    pub mod_ini_path: PathBuf,
}

pub struct ModsManager;

impl ModsManager {
    pub fn mods_root(game_path: &Path) -> PathBuf {
        let resolved = crate::paths::AppPaths::get().resolve_install(game_path);
        let game_dir = if resolved.is_file() {
            resolved.parent().unwrap_or(Path::new("game")).to_path_buf()
        } else {
            resolved
        };
        game_dir.join("mods")
    }

    /// Escanea todos los mods de `game/mods/*/mod.ini` (excluyendo los integrados `crt` y `gameboy`)
    pub fn scan_custom_mods(game_path: &Path) -> Vec<CustomModInfo> {
        let mods_dir = Self::mods_root(game_path);
        let mut result = Vec::new();

        let Ok(entries) = fs::read_dir(mods_dir) else {
            return result;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let folder_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            if folder_name.eq_ignore_ascii_case("crt") || folder_name.eq_ignore_ascii_case("gameboy") {
                continue;
            }
            let mod_ini = path.join("mod.ini");
            if !mod_ini.is_file() {
                continue;
            }
            let content = fs::read_to_string(&mod_ini).unwrap_or_default();
            let mut display_name = folder_name.clone();
            let mut enabled = false;
            for line in content.lines() {
                let trimmed = line.trim();
                if let Some(val) = trimmed.strip_prefix("name=") {
                    if !val.trim().is_empty() {
                        display_name = val.trim().to_string();
                    }
                } else if let Some(val) = trimmed.strip_prefix("enabled=") {
                    enabled = val.trim().eq_ignore_ascii_case("true") || val.trim() == "1";
                }
            }

            result.push(CustomModInfo {
                folder_name,
                display_name,
                enabled,
                mod_ini_path: mod_ini,
            });
        }

        result.sort_by(|a, b| a.folder_name.cmp(&b.folder_name));
        result
    }

    pub fn set_custom_mod_enabled(mod_ini_path: &Path, enabled: bool) -> std::io::Result<()> {
        let content = fs::read_to_string(mod_ini_path)?;
        let target_val = if enabled { "enabled=true" } else { "enabled=false" };
        let mut found = false;
        let mut out_lines: Vec<String> = content
            .lines()
            .map(|line| {
                if line.trim_start().starts_with("enabled=") {
                    found = true;
                    target_val.to_string()
                } else {
                    line.to_string()
                }
            })
            .collect();
        if !found {
            out_lines.push(target_val.to_string());
        }
        write_if_changed(mod_ini_path, (out_lines.join("\n") + "\n").as_bytes())
    }

    /// Sincroniza la configuración de shaders y mods con el sistema nativo de OpenGMK (`game/mods/`)
    pub fn sync_with_config(config: &LauncherConfig) -> Result<(), std::io::Error> {
        let mods_dir = Self::mods_root(&config.game_path);
        fs::create_dir_all(&mods_dir)?;

        let custom_active = Self::scan_custom_mods(&config.game_path)
            .iter()
            .any(|m| m.enabled);
        let any_mod_enabled = config.crt_enabled || config.gb_enabled || custom_active;

        if any_mod_enabled {
            write_if_changed(&mods_dir.join("enabled.flag"), b"")?;
            let _ = fs::remove_file(mods_dir.join("disabled.flag"));
        } else {
            write_if_changed(&mods_dir.join("disabled.flag"), b"")?;
            let _ = fs::remove_file(mods_dir.join("enabled.flag"));
        }

        // Mod CRT Retro con todos los parámetros acotados a rangos seguros
        let crt_dir = mods_dir.join("crt");
        fs::create_dir_all(&crt_dir)?;
        let crt_ini = format!(
            "[mod]\nname=Filtro CRT Retro\nenabled={}\neffect=crt\ncurvature={:.3}\nscanline={:.3}\nscanline_count=240.0\nmask=0.15\naberration={:.4}\nvignette={:.3}\nbrightness={:.2}\nsaturation={:.2}\ncorner=0.02\n",
            if config.crt_enabled { "true" } else { "false" },
            config.crt_curvature.clamp(0.0, 0.10),
            config.crt_scanline.clamp(0.0, 0.90),
            config.crt_aberration.clamp(0.0, 0.02),
            config.crt_vignette.clamp(0.0, 0.60),
            config.crt_brightness.clamp(0.50, 1.50),
            config.crt_saturation.clamp(0.0, 2.00)
        );
        write_if_changed(&crt_dir.join("mod.ini"), crt_ini.as_bytes())?;

        // Mod Game Boy Clásico
        let gb_dir = mods_dir.join("gameboy");
        fs::create_dir_all(&gb_dir)?;
        let gb_ini = format!(
            "[mod]\nname=Filtro Game Boy Clasico\nenabled={}\neffect=gb\nstrength=1.0\ncontrast=1.0\nbrightness=1.0\ndither=1.0\n",
            if config.gb_enabled { "true" } else { "false" }
        );
        write_if_changed(&gb_dir.join("mod.ini"), gb_ini.as_bytes())?;

        Ok(())
    }
}
