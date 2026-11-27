//! Cliente HTTP limpio (vía PowerShell TLS 1.2 sin ventana) para consultar `/api/estado`
//! y sincronizar los archivos del modo Online (`online.paquete`, `musica.sf2`, `data/text/mundo.txt`)
//! desde `reloadedonline.duckdns.org` exclusivamente bajo acción del usuario.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::SystemTime;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const ONLINE_SITE: &str = "https://reloadedonline.duckdns.org";

#[derive(Debug, Clone)]
pub enum PublicWorldState {
    Idle,
    Checking,
    Online { players: usize, raw: String },
    Error(String),
}

#[derive(Debug, Clone)]
pub enum OnlinePackSyncState {
    Idle,
    Syncing(String),
    Done(String),
    Error(String),
}

fn run_ps_hidden(script: &str) -> Result<String, String> {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar PowerShell: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Error en consulta HTTP.".to_string()
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Parsea el JSON devuelto por `/api/estado` buscando conteo de jugadores conectados.
pub fn parse_estado_json(body: &str) -> (usize, String) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return (0, body.trim().to_string());
    };
    let players = val
        .get("jugadores")
        .or_else(|| val.get("players"))
        .or_else(|| val.get("online"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let status_txt = if players == 0 {
        "Mundo online abierto • nadie conectado ahora".to_string()
    } else if players == 1 {
        "Mundo online abierto • 1 jugador conectado".to_string()
    } else {
        format!("Mundo online abierto • {} jugadores conectados", players)
    };
    (players, status_txt)
}

/// Consulta `GET https://reloadedonline.duckdns.org/api/estado` en segundo plano vía WinHTTP nativo (fallback PowerShell).
pub fn check_public_world_status(state: Arc<Mutex<PublicWorldState>>) {
    if let Ok(mut g) = state.lock() {
        *g = PublicWorldState::Checking;
    }
    thread::spawn(move || {
        let res = crate::win_opt::http_get_https("reloadedonline.duckdns.org", 443, "/api/estado")
            .or_else(|_| {
                let script = format!(
                    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                    (Invoke-WebRequest -Uri '{}/api/estado' -UseBasicParsing -TimeoutSec 10).Content",
                    ONLINE_SITE
                );
                run_ps_hidden(&script)
            });
        let next = match res {
            Ok(body) => {
                let (players, raw) = parse_estado_json(&body);
                PublicWorldState::Online { players, raw }
            }
            Err(e) => PublicWorldState::Error(format!("Sin conexión con servidor público: {}", e)),
        };
        if let Ok(mut g) = state.lock() {
            *g = next;
        }
    });
}

const ONLINE_BIN_DLLS: &[&str] = &[
    "libEGL.dll",
    "libGLESv2.dll",
    "d3dcompiler_47.dll",
    "libz.dll",
    "rosynch7.dll",
];

/// Resuelve la carpeta de ejecutables (`bin/`) asociada al runner configurado.
pub fn resolve_bin_dir(runner_path: &Path) -> PathBuf {
    match runner_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("bin"),
    }
}

/// Ruta esperada del ejecutable oficial OpenGMK Online (`gm8emulator-online.exe`).
pub fn online_engine_path(runner_path: &Path) -> PathBuf {
    resolve_bin_dir(runner_path).join("gm8emulator-online.exe")
}

static PACK_SYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct SyncInFlightGuard;
impl Drop for SyncInFlightGuard {
    fn drop(&mut self) {
        PACK_SYNC_IN_FLIGHT.store(false, Ordering::Release);
    }
}

fn sha256_file_hex(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    Some(reloaded_cleanroom::save::digest_bytes(&bytes).to_string())
}

fn download_verified_item(
    item: &serde_json::Value,
    dest: &Path,
) -> Result<(), String> {
    let Some(raw_url) = item.get("url").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let expected_sha = item
        .get("sha256")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    if dest.is_file() {
        if let Some(ref exp) = expected_sha {
            if sha256_file_hex(dest).as_deref() == Some(exp.as_str()) {
                return Ok(());
            }
        }
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear {:?}: {}", parent, e))?;
    }

    let full_url = if raw_url.starts_with("https://") || raw_url.starts_with("http://") {
        raw_url.to_string()
    } else if raw_url.starts_with('/') {
        format!("{}{}", ONLINE_SITE, raw_url)
    } else {
        format!("{}/{}", ONLINE_SITE, raw_url)
    };

    let _ = crate::win_opt::parse_https_url(&full_url)?;
    let tmp = crate::saves::unique_temp_path_for(dest);
    let mut guard = crate::saves::TempFileGuard::new(tmp.clone());

    crate::win_opt::http_download_to_file(&full_url, &tmp, 128 * 1024 * 1024, None)?;

    if let Some(ref exp) = expected_sha {
        let got = sha256_file_hex(&tmp)
            .ok_or_else(|| format!("No se pudo leer descarga temporal para {:?}", dest))?;
        if got != *exp {
            return Err(format!(
                "SHA-256 inválido en {} (esperado {}..., recibido {}...)",
                dest.file_name().and_then(|n| n.to_str()).unwrap_or("archivo"),
                &exp[..exp.len().min(12)],
                &got[..got.len().min(12)]
            ));
        }
    }

    crate::saves::rename_with_retry(&tmp, dest)
        .map_err(|e| format!("Error moviendo {:?}: {}", dest, e))?;
    guard.defuse();
    Ok(())
}

/// Descarga y verifica por SHA-256 `online.paquete`, `musica.sf2`, `mundo.txt`,
/// `gm8emulator-online.exe` (`motor64`) y las DLLs ANGLE requeridas desde `/api/pc/latest`
/// en Rust nativo con WinHTTP streaming (cero scripts PowerShell).
pub fn sync_online_pack_to_game(
    game_path: PathBuf,
    bin_dir: PathBuf,
    state: Arc<Mutex<OnlinePackSyncState>>,
) {
    if PACK_SYNC_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    if let Ok(mut g) = state.lock() {
        *g = OnlinePackSyncState::Syncing(
            "Consultando /api/pc/latest (pack + motor online + DLLs)...".to_string(),
        );
    }
    thread::spawn(move || {
        let _guard = SyncInFlightGuard;
        let resolved_game = crate::paths::AppPaths::get().resolve_install(&game_path);
        let game_dir = if resolved_game.is_file() {
            resolved_game.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
        } else {
            resolved_game
        };
        let resolved_bin = crate::paths::AppPaths::get().resolve_install(&bin_dir);
        let txt_dir = game_dir.join("data").join("text");

        let res: Result<String, String> = (|| {
            let manifest_json = crate::win_opt::http_get_https(
                "reloadedonline.duckdns.org",
                443,
                "/api/pc/latest",
            )?;
            let obj: serde_json::Value = serde_json::from_str(&manifest_json)
                .map_err(|e| format!("Manifiesto JSON inválido: {}", e))?;
            let iny = obj
                .get("inyectado")
                .ok_or_else(|| "El manifiesto no incluye bloque 'inyectado'.".to_string())?;

            let targets: [(&str, PathBuf); 9] = [
                ("paquete", game_dir.join("online.paquete")),
                ("musica", game_dir.join("musica.sf2")),
                ("mundo", txt_dir.join("mundo.txt")),
                ("motor64", resolved_bin.join("gm8emulator-online.exe")),
                ("angle_egl", resolved_bin.join("libEGL.dll")),
                ("angle_gles", resolved_bin.join("libGLESv2.dll")),
                ("d3dcompiler", resolved_bin.join("d3dcompiler_47.dll")),
                ("angle_zlib", resolved_bin.join("libz.dll")),
                ("angle_win7", resolved_bin.join("rosynch7.dll")),
            ];

            for (idx, (key, dest)) in targets.iter().enumerate() {
                if let Some(item) = iny.get(key).filter(|v| !v.is_null()) {
                    if let Ok(mut g) = state.lock() {
                        *g = OnlinePackSyncState::Syncing(format!(
                            "Sincronizando {}/{}: {}...",
                            idx + 1,
                            targets.len(),
                            dest.file_name().and_then(|n| n.to_str()).unwrap_or(key)
                        ));
                    }
                    download_verified_item(item, dest)?;
                }
            }

            let build_str = iny
                .get("build")
                .and_then(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .unwrap_or_else(|| "latest".to_string());
            Ok(format!("Build {} + Motor64 verificados", build_str))
        })();

        let next = match res {
            Ok(msg) => OnlinePackSyncState::Done(format!("Online 100% listo ({}).", msg)),
            Err(e) => OnlinePackSyncState::Error(format!("Error sincronizando Online: {}", e)),
        };
        if let Ok(mut g) = state.lock() {
            *g = next;
        }
    });
}

/// Abre regla de entrada en el Firewall de Windows (perfil Privado) para TCP 7777 y UDP 7778.
#[cfg(windows)]
pub fn open_lan_firewall_ports(tcp_port: u16, udp_port: u16) -> Result<String, String> {
    let ps = format!(
        "Start-Process -FilePath 'netsh' -ArgumentList 'advfirewall firewall delete rule name=\"Reloaded LAN TCP\"' -Verb RunAs -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue; \
         $p1 = Start-Process -FilePath 'netsh' -ArgumentList 'advfirewall firewall add rule name=\"Reloaded LAN TCP\" dir=in action=allow protocol=TCP localport={tcp} profile=private,domain' -Verb RunAs -WindowStyle Hidden -Wait -PassThru; \
         $p2 = Start-Process -FilePath 'netsh' -ArgumentList 'advfirewall firewall add rule name=\"Reloaded LAN UDP\" dir=in action=allow protocol=UDP localport={udp} profile=private,domain' -Verb RunAs -WindowStyle Hidden -Wait -PassThru; \
         if ($p1.ExitCode -ne 0 -or $p2.ExitCode -ne 0) {{ exit 1 }}",
        tcp = tcp_port,
        udp = udp_port
    );
    let _ = fs::metadata("C:\\Windows\\System32\\netsh.exe");
    run_ps_hidden(&ps)?;
    Ok(format!(
        "Firewall actualizado: TCP {} y UDP {} permitidos en red Privada.",
        tcp_port, udp_port
    ))
}

#[cfg(not(windows))]
pub fn open_lan_firewall_ports(_tcp_port: u16, _udp_port: u16) -> Result<String, String> {
    Ok("No requerido fuera de Windows.".to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineBinaryKind {
    OfficialOnlineMotor,
    CleanroomMotor,
    ExternalLauncherGui,
    MissingOrInvalid,
}

type BinCacheKey = (PathBuf, u64, Option<SystemTime>);

fn engine_kind_cache() -> &'static Mutex<HashMap<BinCacheKey, EngineBinaryKind>> {
    static CACHE: OnceLock<Mutex<HashMap<BinCacheKey, EngineBinaryKind>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn scan_binary_markers(path: &Path) -> std::io::Result<EngineBinaryKind> {
    use std::io::Read;
    const CHUNK: usize = 64 * 1024;
    const OVERLAP: usize = 48;
    const UTF16_LAUNCHER: &[u8] =
        b"L\x00a\x00n\x00z\x00a\x00d\x00o\x00r\x00 \x00d\x00e\x00 \x00P\x00o\x00k\x00e\x00m\x00o\x00n";

    let mut file = fs::File::open(path)?;
    let mut buf = vec![0u8; OVERLAP + CHUNK];
    let mut tail_len = 0usize;
    let mut has_gm8 = false;
    let mut has_online = false;

    loop {
        let n = file.read(&mut buf[tail_len..tail_len + CHUNK])?;
        if n == 0 {
            break;
        }
        let total = tail_len + n;
        let window = &buf[..total];
        if contains_bytes(window, b"WebView2Loader")
            || contains_bytes(window, b"pokemon-reloaded-online-updater")
            || contains_bytes(window, b"Lanzador de Pokemon Reloaded Online")
            || contains_bytes(window, UTF16_LAUNCHER)
        {
            return Ok(EngineBinaryKind::ExternalLauncherGui);
        }
        if !has_gm8 && contains_bytes(window, b"gm8emulator") {
            has_gm8 = true;
        }
        if !has_online
            && (contains_bytes(window, b"RELOADED_PAQUETE")
                || contains_bytes(window, b"paquete_online.rs"))
        {
            has_online = true;
        }
        let keep = total.min(OVERLAP);
        if keep > 0 {
            buf.copy_within(total - keep..total, 0);
        }
        tail_len = keep;
    }

    Ok(if !has_gm8 {
        EngineBinaryKind::MissingOrInvalid
    } else if has_online {
        EngineBinaryKind::OfficialOnlineMotor
    } else {
        EngineBinaryKind::CleanroomMotor
    })
}

/// Inspecciona un `.exe` en bloques de 64 KB (con caché por tamaño y mtime) para distinguir
/// motores OpenGMK directos (`gm8emulator`) de lanzadores GUI externos (`WebView2`).
pub fn inspect_engine_binary(path: &Path) -> EngineBinaryKind {
    let Ok(meta) = fs::metadata(path) else {
        return EngineBinaryKind::MissingOrInvalid;
    };
    if !meta.is_file() {
        return EngineBinaryKind::MissingOrInvalid;
    }
    let key = (path.to_path_buf(), meta.len(), meta.modified().ok());
    if let Ok(cache) = engine_kind_cache().lock() {
        if let Some(&kind) = cache.get(&key) {
            return kind;
        }
    }

    let kind = scan_binary_markers(path).unwrap_or(EngineBinaryKind::MissingOrInvalid);

    if let Ok(mut cache) = engine_kind_cache().lock() {
        if cache.len() > 32 {
            cache.clear();
        }
        cache.insert(key, kind);
    }
    kind
}

/// Importa manualmente un motor `.exe` directo (`Pokemon-Reloaded-Online-motor-windows-64.exe`),
/// bloqueando lanzadores GUI externos (`Pokemon-Reloaded-Online-Launcher-*.exe`).
pub fn import_online_engine_exe(src: &Path, runner_path: &Path) -> Result<String, String> {
    if !src.is_file() {
        return Err(format!("No existe el archivo: {:?}", src));
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "exe" {
        return Err("Selecciona un archivo ejecutable .exe válido.".to_string());
    }

    match inspect_engine_binary(src) {
        EngineBinaryKind::ExternalLauncherGui => {
            return Err("EXTERNAL_LAUNCHER_GUI: Ese .exe es el lanzador externo de Pokemon Reloaded Online, no el motor del juego.".to_string());
        }
        EngineBinaryKind::MissingOrInvalid => {
            return Err("El archivo .exe seleccionado no contiene el motor OpenGMK (gm8emulator).".to_string());
        }
        EngineBinaryKind::OfficialOnlineMotor | EngineBinaryKind::CleanroomMotor => {}
    }

    let bin_dir = resolve_bin_dir(runner_path);
    fs::create_dir_all(&bin_dir).map_err(|e| format!("No se pudo crear {:?}: {}", bin_dir, e))?;
    let dest = online_engine_path(runner_path);

    let bytes = fs::read(src).map_err(|e| format!("Error leyendo {:?}: {}", src, e))?;
    crate::saves::atomic_write_file(&dest, &bytes)
        .map_err(|e| format!("Error guardando {:?}: {}", dest, e))?;

    let mut copied_dlls = 0usize;
    if let Some(src_dir) = src.parent() {
        for dll in ONLINE_BIN_DLLS {
            let src_dll = src_dir.join(dll);
            let dst_dll = bin_dir.join(dll);
            if src_dll.is_file() && !dst_dll.exists() {
                if let Ok(dll_bytes) = fs::read(&src_dll) {
                    if crate::saves::atomic_write_file(&dst_dll, &dll_bytes).is_ok() {
                        copied_dlls += 1;
                    }
                }
            }
        }
    }

    Ok(format!(
        "Motor Online directo instalado en {:?} ({:.1} MB, {} DLLs adjuntas).",
        dest,
        bytes.len() as f64 / (1024.0 * 1024.0),
        copied_dlls
    ))
}

/// Importa manualmente `online.paquete`, `mundo.txt` o `musica.sf2` a la carpeta del juego.
pub fn import_local_online_file(src: &Path, game_path: &Path) -> Result<String, String> {
    let game_dir = if game_path.is_file() {
        game_path.parent().unwrap_or_else(|| Path::new("."))
    } else {
        game_path
    };
    let fname = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let dest = if fname.ends_with(".paquete") || fname == "online.paquete" {
        game_dir.join("online.paquete")
    } else if fname == "mundo.txt" || fname.ends_with(".txt") {
        let txt_dir = game_dir.join("data").join("text");
        fs::create_dir_all(&txt_dir).map_err(|e| format!("Error creando data/text: {}", e))?;
        txt_dir.join("mundo.txt")
    } else if fname.ends_with(".sf2") {
        game_dir.join("musica.sf2")
    } else {
        return Err("Formato no reconocido. Selecciona online.paquete, mundo.txt o musica.sf2.".to_string());
    };

    let bytes = fs::read(src).map_err(|e| format!("No se pudo leer {:?}: {}", src, e))?;
    crate::saves::atomic_write_file(&dest, &bytes)
        .map_err(|e| format!("Error guardando {:?}: {}", dest, e))?;
    Ok(format!(
        "Importado {} ({:.1} KB).",
        dest.file_name().and_then(|n| n.to_str()).unwrap_or("archivo"),
        bytes.len() as f64 / 1024.0
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_estado_counts_players_cleanly() {
        assert_eq!(parse_estado_json(r#"{"jugadores":0}"#).0, 0);
        let (n, msg) = parse_estado_json(r#"{"jugadores":7}"#);
        assert_eq!(n, 7);
        assert!(msg.contains("7 jugadores conectados"));
    }

    #[test]
    fn import_online_engine_copies_exe_and_adjacent_dlls() {
        let base = std::env::temp_dir().join("reloaded_online_engine_import_test");
        let _ = fs::remove_dir_all(&base);
        let src_dir = base.join("downloads");
        let bin_dir = base.join("bin");
        fs::create_dir_all(&src_dir).unwrap();

        let src_exe = src_dir.join("Pokemon-Reloaded-Online-motor-windows-64.exe");
        fs::write(&src_exe, b"MZ...gm8emulator...RELOADED_PAQUETE").unwrap();
        fs::write(src_dir.join("libEGL.dll"), b"FAKE_EGL").unwrap();

        let runner_cfg = bin_dir.join("gm8emulator.exe");
        let msg = import_online_engine_exe(&src_exe, &runner_cfg).unwrap();
        assert!(msg.contains("1 DLLs"));
        assert_eq!(
            inspect_engine_binary(&bin_dir.join("gm8emulator-online.exe")),
            EngineBinaryKind::OfficialOnlineMotor
        );
        assert_eq!(fs::read(bin_dir.join("libEGL.dll")).unwrap(), b"FAKE_EGL");

        // Bloquear importación si alguien pasa el lanzador externo GUI en lugar del motor
        let bad_launcher = src_dir.join("Pokemon-Reloaded-Online-Launcher-1.6.0.exe");
        fs::write(&bad_launcher, b"MZ...WebView2Loader...Lanzador de Pokemon Reloaded Online").unwrap();
        let err = import_online_engine_exe(&bad_launcher, &runner_cfg).unwrap_err();
        assert!(err.starts_with("EXTERNAL_LAUNCHER_GUI:"));

        let _ = fs::remove_dir_all(&base);
    }
}
