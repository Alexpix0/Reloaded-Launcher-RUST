use reloaded_cleanroom::save::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

fn default_schema_v1() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LauncherStats {
    #[serde(default = "default_schema_v1")]
    pub schema_version: u32,
    pub total_play_seconds: u64,
    pub session_count: u32,
    pub last_session_seconds: u64,
    pub last_played_ts: i64,
    #[serde(default)]
    pub slot_notes: BTreeMap<u16, String>,
    #[serde(default)]
    pub pinned_backups: HashSet<String>,
    #[serde(default)]
    pub last_known_save_hashes: BTreeMap<u16, String>,
}

impl LauncherStats {
    pub fn stats_path() -> PathBuf {
        crate::paths::AppPaths::get().stats_file()
    }

    pub fn load_from_path(path: &Path) -> Self {
        let bak_path = path.with_extension("json.bak");
        for cand in [path, bak_path.as_path()] {
            if cand.is_file() {
                if let Ok(data) = fs::read_to_string(cand) {
                    if let Ok(mut stats) = serde_json::from_str::<Self>(&data) {
                        if stats.schema_version == 0 {
                            stats.schema_version = default_schema_v1();
                        }
                        return stats;
                    }
                }
            }
        }
        Self {
            schema_version: default_schema_v1(),
            ..Self::default()
        }
    }

    pub fn load() -> Self {
        Self::load_from_path(&Self::stats_path())
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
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

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to_path(&Self::stats_path())
    }

    pub fn record_session(&mut self, duration_secs: u64) {
        self.total_play_seconds = self.total_play_seconds.saturating_add(duration_secs);
        self.session_count = self.session_count.saturating_add(1);
        self.last_session_seconds = duration_secs;
        self.last_played_ts = Timestamp::now().0;
        let _ = self.save();
    }

    pub fn toggle_pin_backup(&mut self, file_name: &str) -> bool {
        let now_pinned = if self.pinned_backups.contains(file_name) {
            self.pinned_backups.remove(file_name);
            false
        } else {
            self.pinned_backups.insert(file_name.to_string());
            true
        };
        let _ = self.save();
        now_pinned
    }
}

pub fn format_duration(secs: u64) -> String {
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

pub fn append_audit_log(backups_dir: &Path, event: &str) {
    let _ = fs::create_dir_all(backups_dir);
    let log_path = backups_dir.join("launcher_audit.log");
    let rotated = backups_dir.join("launcher_audit.log.1");
    if let Ok(meta) = fs::metadata(&log_path) {
        if meta.len() >= 512 * 1024 {
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&log_path, &rotated);
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let ts = Timestamp::now().0;
        let _ = writeln!(file, "[{}] {}", ts, event);
    }
}
