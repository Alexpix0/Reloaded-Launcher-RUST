//! Auto-actualizador limpio vía GitHub Releases (`Alexpix0/Reloaded-Launcher-RUST`).
//! Usa WinHTTP nativo en streaming (C/Win32) + verificación PE/SHA-256 + rollback `.bak`.

use crate::saves::{rename_with_retry, unique_temp_path_for, TempFileGuard};
use reloaded_cleanroom::save;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub notes: String,
    pub html_url: String,
    pub exe_download_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub is_newer: bool,
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    Result(Result<ReleaseInfo, String>),
    Downloading,
    DownloadError(String),
}

pub fn is_allowed_github_url(url: &str) -> bool {
    let Ok((host, port, _)) = crate::win_opt::parse_https_url(url) else {
        return false;
    };
    if port != 443 {
        return false;
    }
    let h = host.to_ascii_lowercase();
    h == "github.com"
        || h == "api.github.com"
        || h == "objects.githubusercontent.com"
        || h == "release-assets.githubusercontent.com"
        || h.ends_with(".githubusercontent.com")
}

pub fn validate_downloaded_launcher_exe(path: &Path, expected_sha256: Option<&str>) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("No se pudo leer actualización descargada: {}", e))?;
    if bytes.len() < 512 * 1024 {
        return Err(format!(
            "Binario descargado demasiado pequeño ({} bytes); abortando para proteger el launcher.",
            bytes.len()
        ));
    }
    if !bytes.starts_with(b"MZ") {
        return Err("El archivo descargado no es un ejecutable Windows válido (falta cabecera MZ).".to_string());
    }
    if let Some(expected) = expected_sha256 {
        let actual = save::digest_bytes(&bytes).to_string();
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err("El checksum SHA-256 de la actualización no coincide; descarga abortada.".to_string());
        }
    }
    Ok(())
}

fn parse_sha256_from_digest_field(val: &serde_json::Value) -> Option<String> {
    let raw = val["digest"].as_str()?;
    let hex = raw.strip_prefix("sha256:").unwrap_or(raw).trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

fn parse_sha256_from_notes(notes: &str) -> Option<String> {
    for line in notes.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("sha256") {
            for tok in lower.split(|c: char| !c.is_ascii_hexdigit()) {
                if tok.len() == 64 {
                    return Some(tok.to_string());
                }
            }
        }
    }
    None
}

fn parse_semver(tag: &str) -> (u32, u32, u32) {
    let clean = tag.trim().trim_start_matches('v');
    let mut parts = clean.split('.');
    let maj = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let min = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let pat = parts
        .next()
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (maj, min, pat)
}

pub fn check_latest_release(state: Arc<Mutex<UpdateState>>) {
    if let Ok(mut g) = state.lock() {
        *g = UpdateState::Checking;
    }

    thread::spawn(move || {
        let outcome = fetch_latest_sync();
        if let Ok(mut g) = state.lock() {
            *g = UpdateState::Result(outcome);
        }
    });
}

fn fetch_latest_sync() -> Result<ReleaseInfo, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let json_body = crate::win_opt::http_get_https(
            "api.github.com",
            443,
            "/repos/Alexpix0/Reloaded-Launcher-RUST/releases/latest",
        )
        .or_else(|_| {
            let script = "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                          $ProgressPreference = 'SilentlyContinue'; \
                          $r = Invoke-RestMethod -Headers @{ 'User-Agent' = 'ReloadedLauncher' } \
                          -Uri 'https://api.github.com/repos/Alexpix0/Reloaded-Launcher-RUST/releases/latest' -TimeoutSec 10; \
                          $r | ConvertTo-Json -Depth 5 -Compress";

            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", script])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("No se pudo consultar GitHub: {}", e))?;

            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                return Err(format!("Error consultando Releases: {}", err.trim()));
            }
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        })?;

        let val: serde_json::Value = serde_json::from_str(json_body.trim())
            .map_err(|e| format!("Respuesta JSON inválida de GitHub: {}", e))?;

        let tag = val["tag_name"].as_str().unwrap_or("v0.0.0").to_string();
        let notes = val["body"].as_str().unwrap_or("").to_string();
        let html_url = val["html_url"]
            .as_str()
            .unwrap_or("https://github.com/Alexpix0/Reloaded-Launcher-RUST/releases")
            .to_string();

        let mut exe_url = None;
        let mut expected_sha256 = None;
        if let Some(assets) = val["assets"].as_array() {
            for a in assets {
                if let Some(name) = a["name"].as_str() {
                    if name.eq_ignore_ascii_case("Reloaded-Launcher.exe") {
                        exe_url = a["browser_download_url"].as_str().map(|s| s.to_string());
                        expected_sha256 = parse_sha256_from_digest_field(a);
                        break;
                    }
                }
            }
        }
        if expected_sha256.is_none() {
            expected_sha256 = parse_sha256_from_notes(&notes);
        }

        let current_ver = parse_semver(env!("CARGO_PKG_VERSION"));
        let remote_ver = parse_semver(&tag);

        Ok(ReleaseInfo {
            tag,
            notes,
            html_url,
            exe_download_url: exe_url,
            expected_sha256,
            is_newer: remote_ver > current_ver,
        })
    }
    #[cfg(not(windows))]
    {
        Err("Auto-actualización soportada únicamente en Windows.".to_string())
    }
}

/// Descarga en streaming el nuevo `Reloaded-Launcher.exe`, valida MZ/SHA-256 y programa swap con respaldo `.bak`.
pub fn download_and_install_update(
    url: String,
    expected_sha256: Option<String>,
    state: Arc<Mutex<UpdateState>>,
) {
    if !is_allowed_github_url(&url) {
        if let Ok(mut g) = state.lock() {
            *g = UpdateState::DownloadError("URL de actualización rechazada: solo se permiten dominios oficiales de GitHub HTTPS.".to_string());
        }
        return;
    }

    if let Ok(mut g) = state.lock() {
        *g = UpdateState::Downloading;
    }

    thread::spawn(move || {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;

            let Ok(cur_exe) = std::env::current_exe() else {
                if let Ok(mut g) = state.lock() {
                    *g = UpdateState::DownloadError("No se pudo localizar el ejecutable actual.".to_string());
                }
                return;
            };
            let new_exe = cur_exe.with_file_name("Reloaded-Launcher.new.exe");
            let tmp_dl = unique_temp_path_for(&new_exe);
            let mut dl_guard = TempFileGuard::new(tmp_dl.clone());

            if let Err(e) = crate::win_opt::http_download_to_file(&url, &tmp_dl, 64 * 1024 * 1024, None) {
                if let Ok(mut g) = state.lock() {
                    *g = UpdateState::DownloadError(format!("Fallo descargando actualización: {}", e));
                }
                return;
            }
            if let Err(e) = validate_downloaded_launcher_exe(&tmp_dl, expected_sha256.as_deref()) {
                if let Ok(mut g) = state.lock() {
                    *g = UpdateState::DownloadError(e);
                }
                return;
            }
            if let Err(e) = rename_with_retry(&tmp_dl, &new_exe) {
                if let Ok(mut g) = state.lock() {
                    *g = UpdateState::DownloadError(format!("No se pudo preparar archivo de actualización: {}", e));
                }
                return;
            }
            dl_guard.defuse();

            let bak_exe = cur_exe.with_file_name("Reloaded-Launcher.exe.bak");
            let swap_cmd = format!(
                "$cur = '{}'; $new = '{}'; $bak = '{}'; \
                 for ($i = 0; $i -lt 12; $i++) {{ \
                   Start-Sleep -Milliseconds 450; \
                   try {{ \
                     if (Test-Path -LiteralPath $cur) {{ Copy-Item -LiteralPath $cur -Destination $bak -Force }}; \
                     Move-Item -LiteralPath $new -Destination $cur -Force; \
                     Start-Process -FilePath $cur; \
                     exit 0 \
                   }} catch {{ \
                     if (Test-Path -LiteralPath $bak -and -not (Test-Path -LiteralPath $cur)) {{ \
                       Move-Item -LiteralPath $bak -Destination $cur -Force -ErrorAction SilentlyContinue \
                     }} \
                   }} \
                 }}; \
                 if (Test-Path -LiteralPath $bak -and -not (Test-Path -LiteralPath $cur)) {{ Move-Item -LiteralPath $bak -Destination $cur -Force -ErrorAction SilentlyContinue }}; \
                 if (Test-Path -LiteralPath $cur) {{ Start-Process -FilePath $cur }}",
                cur_exe.to_string_lossy().replace('\'', "''"),
                new_exe.to_string_lossy().replace('\'', "''"),
                bak_exe.to_string_lossy().replace('\'', "''"),
            );
            crate::win_opt::restore_active_power_plan_on_exit();
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", &swap_cmd])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
            std::process::exit(0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_url_allowlist_and_exe_validation_work() {
        assert!(is_allowed_github_url("https://github.com/owner/repo/releases/download/v1.0/Reloaded-Launcher.exe"));
        assert!(is_allowed_github_url("https://objects.githubusercontent.com/github-production-release-asset/123"));
        assert!(!is_allowed_github_url("http://github.com/owner/repo"));
        assert!(!is_allowed_github_url("https://github.com.evil.example/payload.exe"));
        assert!(!is_allowed_github_url("https://evil.com/Reloaded-Launcher.exe"));

        let dir = std::env::temp_dir().join(format!("reloaded_upd_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let small = dir.join("small.exe");
        fs::write(&small, b"MZtiny").unwrap();
        assert!(validate_downloaded_launcher_exe(&small, None).is_err());

        let bad_hdr = dir.join("bad.exe");
        fs::write(&bad_hdr, vec![b'X'; 600 * 1024]).unwrap();
        assert!(validate_downloaded_launcher_exe(&bad_hdr, None).is_err());

        let valid = dir.join("valid.exe");
        let mut payload = vec![0u8; 600 * 1024];
        payload[0] = b'M';
        payload[1] = b'Z';
        fs::write(&valid, &payload).unwrap();
        let good_sha = reloaded_cleanroom::save::digest_bytes(&payload).to_string();
        assert!(validate_downloaded_launcher_exe(&valid, Some(&good_sha)).is_ok());
        assert!(validate_downloaded_launcher_exe(&valid, Some(&"0".repeat(64))).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
