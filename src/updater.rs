//! Auto-actualizador limpio vía GitHub Releases (`Alexpix0/Reloaded-Launcher-RUST`).
//! Usa PowerShell TLS 1.2 nativo de Windows en hilo separado sin añadir librerías SSL pesadas.

use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub notes: String,
    pub html_url: String,
    pub exe_download_url: Option<String>,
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
        if let Some(assets) = val["assets"].as_array() {
            for a in assets {
                if let Some(name) = a["name"].as_str() {
                    if name.eq_ignore_ascii_case("Reloaded-Launcher.exe") {
                        exe_url = a["browser_download_url"].as_str().map(|s| s.to_string());
                        break;
                    }
                }
            }
        }

        let current_ver = parse_semver(env!("CARGO_PKG_VERSION"));
        let remote_ver = parse_semver(&tag);

        Ok(ReleaseInfo {
            tag,
            notes,
            html_url,
            exe_download_url: exe_url,
            is_newer: remote_ver > current_ver,
        })
    }
    #[cfg(not(windows))]
    {
        Err("Auto-actualización soportada únicamente en Windows.".to_string())
    }
}

/// Descarga el nuevo `Reloaded-Launcher.exe`, programa el reemplazo atómico y reinicia la app.
pub fn download_and_install_update(url: String, state: Arc<Mutex<UpdateState>>) {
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
            let dl_cmd = format!(
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                 $ProgressPreference = 'SilentlyContinue'; \
                 Invoke-WebRequest -Uri '{}' -OutFile '{}' -TimeoutSec 60",
                url.replace('\'', "''"),
                new_exe.to_string_lossy().replace('\'', "''")
            );
            let dl = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", &dl_cmd])
                .creation_flags(CREATE_NO_WINDOW)
                .status();

            match dl {
                Ok(st) if st.success() && new_exe.is_file() => {
                    let swap_cmd = format!(
                        "Start-Sleep -Milliseconds 800; Move-Item -LiteralPath '{}' -Destination '{}' -Force; Start-Process -FilePath '{}'",
                        new_exe.to_string_lossy().replace('\'', "''"),
                        cur_exe.to_string_lossy().replace('\'', "''"),
                        cur_exe.to_string_lossy().replace('\'', "''")
                    );
                    let _ = std::process::Command::new("powershell")
                        .args(["-NoProfile", "-Command", &swap_cmd])
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                    std::process::exit(0);
                }
                _ => {
                    if let Ok(mut g) = state.lock() {
                        *g = UpdateState::DownloadError("Fallo descargando la actualización desde GitHub.".to_string());
                    }
                }
            }
        }
    });
}
