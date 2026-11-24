use crate::config::LauncherConfig;
use std::fs;
use std::path::Path;

pub struct ModsManager;

impl ModsManager {
    /// Sincroniza la configuración de shaders y mods con el sistema nativo de OpenGMK (game/mods/)
    pub fn sync_with_config(config: &LauncherConfig) -> Result<(), std::io::Error> {
        let game_dir = if config.game_path.is_file() {
            config.game_path.parent().unwrap_or(Path::new("game"))
        } else {
            config.game_path.as_path()
        };

        let mods_dir = game_dir.join("mods");
        fs::create_dir_all(&mods_dir)?;

        let any_mod_enabled = config.crt_enabled || config.gb_enabled;

        if any_mod_enabled {
            fs::write(mods_dir.join("enabled.flag"), "")?;
            let _ = fs::remove_file(mods_dir.join("disabled.flag"));
        } else {
            fs::write(mods_dir.join("disabled.flag"), "")?;
            let _ = fs::remove_file(mods_dir.join("enabled.flag"));
        }

        // Mod CRT Retro
        let crt_dir = mods_dir.join("crt");
        fs::create_dir_all(&crt_dir)?;
        let crt_ini = format!(
            "[mod]\nname=Filtro CRT Retro\nenabled={}\neffect=crt\ncurvature={:.3}\nscanline={:.3}\nscanline_count=240.0\nmask=0.15\naberration=0.002\nvignette=0.12\nbrightness=1.05\nsaturation=1.0\ncorner=0.02\n",
            if config.crt_enabled { "true" } else { "false" },
            config.crt_curvature,
            config.crt_scanline
        );
        fs::write(crt_dir.join("mod.ini"), crt_ini)?;

        // Mod Game Boy Clásico
        let gb_dir = mods_dir.join("gameboy");
        fs::create_dir_all(&gb_dir)?;
        let gb_ini = format!(
            "[mod]\nname=Filtro Game Boy Clasico\nenabled={}\neffect=gb\nstrength=1.0\ncontrast=1.0\nbrightness=1.0\ndither=1.0\n",
            if config.gb_enabled { "true" } else { "false" }
        );
        fs::write(gb_dir.join("mod.ini"), gb_ini)?;

        Ok(())
    }
}
