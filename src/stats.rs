use reloaded_cleanroom::save::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LauncherStats {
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
    const STATS_FILE: &'static str = "launcher_stats.json";

    pub fn load() -> Self {
        if Path::new(Self::STATS_FILE).exists() {
            if let Ok(data) = fs::read_to_string(Self::STATS_FILE) {
                if let Ok(stats) = serde_json::from_str(&data) {
                    return stats;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        crate::saves::atomic_write_file(Path::new(Self::STATS_FILE), json.as_bytes())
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
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let ts = Timestamp::now().0;
        let _ = writeln!(file, "[{}] {}", ts, event);
    }
}
