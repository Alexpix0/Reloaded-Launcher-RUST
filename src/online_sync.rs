//! Cliente HTTP limpio (vía PowerShell TLS 1.2 sin ventana) para consultar `/api/estado`
//! y sincronizar los archivos del modo Online (`online.paquete`, `musica.sf2`, `data/text/mundo.txt`)
//! desde `reloadedonline.duckdns.org` exclusivamente bajo acción del usuario.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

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

/// Consulta `GET https://reloadedonline.duckdns.org/api/estado` en segundo plano.
pub fn check_public_world_status(state: Arc<Mutex<PublicWorldState>>) {
    if let Ok(mut g) = state.lock() {
        *g = PublicWorldState::Checking;
    }
    thread::spawn(move || {
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
            (Invoke-WebRequest -Uri '{}/api/estado' -UseBasicParsing -TimeoutSec 10).Content",
            ONLINE_SITE
        );
        let next = match run_ps_hidden(&script) {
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

/// Descarga y verifica por SHA-256 `online.paquete`, `musica.sf2` y `mundo.txt` desde `/api/pc/latest`.
pub fn sync_online_pack_to_game(game_path: PathBuf, state: Arc<Mutex<OnlinePackSyncState>>) {
    if let Ok(mut g) = state.lock() {
        *g = OnlinePackSyncState::Syncing("Consultando manifiesto /api/pc/latest...".to_string());
    }
    thread::spawn(move || {
        let game_dir = if game_path.is_file() {
            game_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
        } else {
            game_path
        };

        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
            $json = (Invoke-WebRequest -Uri '{site}/api/pc/latest' -UseBasicParsing -TimeoutSec 15).Content; \
            $obj = $json | ConvertFrom-Json; \
            $iny = $obj.inyectado; \
            if (-not $iny) {{ throw 'El manifiesto no incluye bloque inyectado.' }}; \
            $dir = '{dir}'; \
            $txtDir = Join-Path $dir 'data\\text'; \
            New-Item -ItemType Directory -Path $dir, $txtDir -Force | Out-Null; \
            $dl = {{ param($item, $dest) \
                if (-not $item -or -not $item.url) {{ return }}; \
                $u = if ($item.url -match '^https?://') {{ $item.url }} else {{ '{site}' + $item.url }}; \
                $tmp = $dest + '.tmp'; \
                Invoke-WebRequest -Uri $u -OutFile $tmp -UseBasicParsing -TimeoutSec 60; \
                if ($item.sha256) {{ \
                    $h = (Get-FileHash -Path $tmp -Algorithm SHA256).Hash.ToLower(); \
                    if ($h -ne $item.sha256.ToLower()) {{ Remove-Item $tmp -Force; throw ('SHA256 inválido en ' + $dest) }} \
                }}; \
                Move-Item $tmp $dest -Force \
            }}; \
            & $dl $iny.paquete (Join-Path $dir 'online.paquete'); \
            & $dl $iny.musica (Join-Path $dir 'musica.sf2'); \
            & $dl $iny.mundo (Join-Path $txtDir 'mundo.txt'); \
            Write-Output ('Build ' + $iny.build + ' sincronizado')",
            site = ONLINE_SITE,
            dir = game_dir.to_string_lossy().replace('\'', "''")
        );

        let next = match run_ps_hidden(&script) {
            Ok(msg) => OnlinePackSyncState::Done(format!("Paquete Online listo ({}).", msg)),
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
}
