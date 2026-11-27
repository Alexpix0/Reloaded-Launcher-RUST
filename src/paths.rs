//! Resolución centralizada de rutas del Launcher (modo portable con respaldo en `%LOCALAPPDATA%`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

static PROBE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub install_root: PathBuf,
    pub data_root: PathBuf,
}

static APP_PATHS: OnceLock<AppPaths> = OnceLock::new();

fn probe_dir_writable(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let seq = PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(".reloaded_write_probe_{}_{}", std::process::id(), seq));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(f) => {
            drop(f);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn local_app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(v) = std::env::var_os("LOCALAPPDATA") {
            let p = PathBuf::from(v).join("ReloadedLauncher");
            let _ = fs::create_dir_all(&p);
            return p;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let p = PathBuf::from(home).join(".reloaded-launcher");
        let _ = fs::create_dir_all(&p);
        return p;
    }
    std::env::temp_dir().join("ReloadedLauncher")
}

fn looks_like_install_root(dir: &Path) -> bool {
    dir.join("bin").is_dir()
        || dir.join("game").is_dir()
        || dir.join("launcher_config.json").is_file()
}

impl AppPaths {
    pub fn detect() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let cwd = std::env::current_dir().ok();

        let install_root = match (exe_dir.as_ref(), cwd.as_ref()) {
            (Some(ed), _) if looks_like_install_root(ed) => ed.clone(),
            (_, Some(cd)) if looks_like_install_root(cd) => cd.clone(),
            (Some(ed), _) => ed.clone(),
            (None, Some(cd)) => cd.clone(),
            (None, None) => PathBuf::from("."),
        };

        let portable = probe_dir_writable(&install_root);
        let data_root = if portable {
            install_root.clone()
        } else {
            local_app_data_dir()
        };

        Self {
            install_root,
            data_root,
        }
    }

    pub fn get() -> &'static AppPaths {
        APP_PATHS.get_or_init(Self::detect)
    }

    pub fn config_file(&self) -> PathBuf {
        self.data_root.join("launcher_config.json")
    }

    pub fn stats_file(&self) -> PathBuf {
        self.data_root.join("launcher_stats.json")
    }

    pub fn cache_file(&self) -> PathBuf {
        self.data_root.join("launcher_cache.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_root.join("logs")
    }

    pub fn sprites_dir(&self) -> PathBuf {
        self.data_root.join("sprites").join("pokemon")
    }

    pub fn default_bin_dir(&self) -> PathBuf {
        self.install_root.join("bin")
    }

    pub fn resolve_install(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.install_root.join(path)
        }
    }

    pub fn resolve_data(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.data_root.join(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_preserves_absolute_and_anchors_relative() {
        let p = AppPaths {
            install_root: PathBuf::from("C:\\InstallRoot"),
            data_root: PathBuf::from("C:\\DataRoot"),
        };
        assert_eq!(p.resolve_install(Path::new("bin\\gm8.exe")), PathBuf::from("C:\\InstallRoot\\bin\\gm8.exe"));
        assert_eq!(p.resolve_data(Path::new("backups")), PathBuf::from("C:\\DataRoot\\backups"));
        assert_eq!(p.resolve_install(Path::new("D:\\Custom\\g.exe")), PathBuf::from("D:\\Custom\\g.exe"));
        assert_eq!(p.config_file(), PathBuf::from("C:\\DataRoot\\launcher_config.json"));
        assert_eq!(p.sprites_dir(), PathBuf::from("C:\\DataRoot\\sprites\\pokemon"));
    }
}
