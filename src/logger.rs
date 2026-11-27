//! Logger rotativo offline para diagnósticos del Launcher (`logs/launcher.log`, máx 1 MB × 2).

use reloaded_cleanroom::save::Timestamp;
use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(test)]
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_LOG_BYTES: u64 = 1024 * 1024;
static LOG_MUTEX: Mutex<()> = Mutex::new(());

fn write_log_line(level: &str, msg: &str) {
    let _guard = LOG_MUTEX.lock();
    let logs_dir = crate::paths::AppPaths::get().logs_dir();
    if fs::create_dir_all(&logs_dir).is_err() {
        return;
    }
    let cur = logs_dir.join("launcher.log");
    let rotated = logs_dir.join("launcher.log.1");
    if let Ok(meta) = fs::metadata(&cur) {
        if meta.len() >= MAX_LOG_BYTES {
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&cur, &rotated);
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&cur) {
        let ts = Timestamp::now().0;
        let clean = msg.replace('\r', " ").replace('\n', " ");
        let _ = writeln!(file, "[{}] [{}] {}", ts, level, clean);
    }
}

pub fn log_info(msg: &str) {
    write_log_line("INFO", msg);
}

pub fn log_warn(msg: &str) {
    write_log_line("WARN", msg);
}

pub fn log_error(msg: &str) {
    write_log_line("ERROR", msg);
}

#[cfg(test)]
pub fn write_rotated_log_at(cur: &PathBuf, msg: &str, max_bytes: u64) {
    let rotated = cur.with_extension("log.1");
    if let Ok(meta) = fs::metadata(cur) {
        if meta.len() >= max_bytes {
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(cur, &rotated);
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(cur) {
        let _ = writeln!(file, "{}", msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_log_when_threshold_exceeded() {
        let dir = std::env::temp_dir().join(format!("reloaded_logger_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cur = dir.join("launcher.log");
        write_rotated_log_at(&cur, &"A".repeat(80), 64);
        write_rotated_log_at(&cur, "SECOND_LINE", 64);
        assert!(dir.join("launcher.log.1").is_file());
        assert!(fs::read_to_string(&cur).unwrap().contains("SECOND_LINE"));
        let _ = fs::remove_dir_all(&dir);
    }
}
