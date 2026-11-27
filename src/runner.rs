use crate::config::{LauncherConfig, ProcessPriority};
use crate::importer::GameImporter;
use crate::online_sync::{inspect_engine_binary, EngineBinaryKind};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::net::{TcpStream, ToSocketAddrs};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Tokeniza argumentos extra respetando comillas simples o dobles y espacios internos.
pub fn parse_extra_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;

    for ch in raw.chars() {
        match quote {
            Some(q) if ch == q => {
                quote = None;
            }
            Some(_) => {
                cur.push(ch);
                in_token = true;
            }
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                in_token = true;
            }
            None if ch.is_whitespace() => {
                if in_token {
                    args.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            None => {
                cur.push(ch);
                in_token = true;
            }
        }
    }
    if in_token {
        args.push(cur);
    }
    args
}

const MAX_ENGINE_LOGS: usize = 120;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum RunnerStatus {
    Idle,
    Starting,
    Running { pid: u32, started_at: Instant },
    Finished { exit_code: i32, duration: Duration },
    Crashed { exit_code: i32, error_summary: String },
}

#[derive(Debug, Clone)]
pub enum RunnerEvent {
    Started(u32),
    Exited(i32, Duration),
    Crashed(i32, String),
}

pub struct EngineSupervisor {
    status: RunnerStatus,
    event_rx: Option<Receiver<RunnerEvent>>,
    last_log: Option<String>,
    online_logs: Arc<Mutex<VecDeque<String>>>,
    shared_pid: Arc<Mutex<Option<u32>>>,
}

impl Default for EngineSupervisor {
    fn default() -> Self {
        Self {
            status: RunnerStatus::Idle,
            event_rx: None,
            last_log: None,
            online_logs: Arc::new(Mutex::new(VecDeque::new())),
            shared_pid: Arc::new(Mutex::new(None)),
        }
    }
}

fn push_log_line(buf: &Arc<Mutex<VecDeque<String>>>, line: String) {
    if let Ok(mut q) = buf.lock() {
        if q.len() >= MAX_ENGINE_LOGS {
            q.pop_front();
        }
        q.push_back(line);
    }
}

impl EngineSupervisor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self) -> &RunnerStatus {
        &self.status
    }

    #[allow(dead_code)]
    pub fn last_log(&self) -> Option<&str> {
        self.last_log.as_deref()
    }

    /// Devuelve las líneas recientes capturadas en tiempo real de stdout/stderr del motor.
    pub fn recent_logs(&self) -> Vec<String> {
        self.online_logs
            .lock()
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear_logs(&self) {
        if let Ok(mut q) = self.online_logs.lock() {
            q.clear();
        }
    }

    pub fn active_pid(&self) -> Option<u32> {
        if let RunnerStatus::Running { pid, .. } = self.status {
            Some(pid)
        } else if matches!(self.status, RunnerStatus::Starting) {
            self.shared_pid.lock().ok().and_then(|g| *g)
        } else {
            None
        }
    }

    /// Termina a la fuerza el árbol de procesos de OpenGMK en caso de bloqueo
    pub fn terminate_running(&mut self) -> Result<(), String> {
        let Some(pid) = self.active_pid() else {
            return Err("No hay ningún proceso OpenGMK en ejecución.".to_string());
        };
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let status = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("Error ejecutando taskkill: {}", e))?;
            if !status.success() {
                return Err(format!("No se pudo finalizar el proceso PID {}", pid));
            }
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
        }
        Ok(())
    }

    /// Actualiza el estado leyendo los eventos del canal asíncrono y los devuelve
    pub fn poll_events(&mut self) -> Vec<RunnerEvent> {
        let mut events = Vec::new();
        if let Some(ref rx) = self.event_rx {
            while let Ok(event) = rx.try_recv() {
                match &event {
                    RunnerEvent::Started(pid) => {
                        self.status = RunnerStatus::Running {
                            pid: *pid,
                            started_at: Instant::now(),
                        };
                    }
                    RunnerEvent::Exited(code, dur) => {
                        self.status = RunnerStatus::Finished {
                            exit_code: *code,
                            duration: *dur,
                        };
                    }
                    RunnerEvent::Crashed(code, summary) => {
                        self.last_log = Some(summary.clone());
                        self.status = RunnerStatus::Crashed {
                            exit_code: *code,
                            error_summary: summary.clone(),
                        };
                    }
                }
                events.push(event);
            }
        }
        events
    }

    /// Localiza el binario ejecutable estándar de OpenGMK (`gm8emulator.exe`),
    /// rechazando cualquier ejecutable que sea un lanzador GUI externo.
    pub fn resolve_runner_path(cfg_path: &Path) -> Option<PathBuf> {
        let paths = crate::paths::AppPaths::get();
        let candidates = [
            paths.resolve_install(cfg_path),
            paths.default_bin_dir().join("gm8emulator.exe"),
            paths.install_root.join("gm8emulator.exe"),
            PathBuf::from("bin").join("gm8emulator.exe"),
            PathBuf::from("gm8emulator.exe"),
            PathBuf::from("../reloaded-android-1.0.0 TO .EXE/src/OpenGMK/target/release/gm8emulator.exe"),
            PathBuf::from("../reloaded-android-1.0.0 TO .EXE/src/OpenGMK/target/debug/gm8emulator.exe"),
        ];

        candidates.into_iter().find(|p| {
            matches!(
                inspect_engine_binary(p),
                EngineBinaryKind::CleanroomMotor | EngineBinaryKind::OfficialOnlineMotor
            )
        })
    }

    /// Localiza el motor directo oficial OpenGMK Online (`bin/gm8emulator-online.exe`),
    /// verificando estrictamente que sea un motor real (`motor64`) y nunca un lanzador externo.
    pub fn resolve_online_runner_path(cfg_path: &Path) -> Option<PathBuf> {
        let paths = crate::paths::AppPaths::get();
        let resolved_cfg = paths.resolve_install(cfg_path);
        let candidates = [
            crate::online_sync::online_engine_path(&resolved_cfg),
            paths.default_bin_dir().join("gm8emulator-online.exe"),
            PathBuf::from("bin").join("gm8emulator-online.exe"),
            PathBuf::from("gm8emulator-online.exe"),
        ];

        candidates
            .into_iter()
            .find(|p| inspect_engine_binary(p) == EngineBinaryKind::OfficialOnlineMotor)
    }

    /// Devuelve verdadero si existe un ejecutable GUI inválido ocupando `gm8emulator-online.exe`.
    pub fn has_invalid_online_launcher_stub(cfg_path: &Path) -> bool {
        let paths = crate::paths::AppPaths::get();
        let resolved_cfg = paths.resolve_install(cfg_path);
        [
            crate::online_sync::online_engine_path(&resolved_cfg),
            paths.default_bin_dir().join("gm8emulator-online.exe"),
            PathBuf::from("bin").join("gm8emulator-online.exe"),
        ]
        .iter()
        .any(|p| inspect_engine_binary(p) == EngineBinaryKind::ExternalLauncherGui)
    }

    /// Elige el motor correcto según el modo:
    /// - Offline: `gm8emulator.exe` directo
    /// - LAN / Hotspot: `gm8emulator.exe` limpio (lee `reloaded-online.json` -> Sala LAN)
    /// - Zibelan Público: `gm8emulator-online.exe` oficial (lee `online.paquete` + `mundo.txt`)
    pub fn select_runner_for_config(config: &LauncherConfig) -> Option<PathBuf> {
        if config.online.enabled && config.online.protocol.eq_ignore_ascii_case("zibelan") {
            Self::resolve_online_runner_path(&config.runner_path)
        } else {
            Self::resolve_runner_path(&config.runner_path)
        }
    }

    fn resolve_game_file(config: &LauncherConfig) -> PathBuf {
        let game_path = config.effective_game_path();
        if game_path.is_file() {
            game_path
        } else {
            let (_, detected_exe) = GameImporter::check_game_folder(&game_path);
            detected_exe.unwrap_or(game_path)
        }
    }

    fn check_tcp_reachable(server: &str, timeout_ms: u64) -> Result<(), String> {
        let addr = server
            .trim()
            .to_socket_addrs()
            .map_err(|e| format!("Dirección de servidor inválida '{}': {}", server, e))?
            .next()
            .ok_or_else(|| format!("Sin dirección válida para '{}'.", server))?;
        TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms))
            .map(|_| ())
            .map_err(|e| format!("No responde {} ({})", server, e))
    }

    /// Verificación íntegra previa al lanzamiento según modo:
    /// Offline (directo), LAN (motor directo + `reloaded-online.json` + TCP LAN vivo)
    /// u Online Público (motor64 oficial verificado + `online.paquete` + `mundo.txt` + TCP Zibelan).
    pub fn verify_launch_integrity(config: &LauncherConfig) -> Result<PathBuf, String> {
        let game_file = Self::resolve_game_file(config);
        if !game_file.is_file() {
            return Err(format!(
                "No se encontró el ejecutable del juego en: {:?}",
                config.game_path
            ));
        }

        let eff_game = config.effective_game_path();
        let game_dir = if eff_game.is_file() {
            eff_game.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
        } else {
            eff_game
        };

        if !config.online.enabled {
            let runner = Self::resolve_runner_path(&config.runner_path).ok_or_else(|| {
                format!(
                    "No se encontró un motor OpenGMK válido en: {:?}",
                    config.runner_path
                )
            })?;
            let _ = config.online.write_to_game_dir(&game_dir);
            return Ok(runner);
        }

        let norm = config.online.normalized();
        if norm.protocol.eq_ignore_ascii_case("zibelan") {
            if Self::has_invalid_online_launcher_stub(&config.runner_path) {
                return Err("Se detectó un lanzador GUI externo en bin/gm8emulator-online.exe. Ve a Online & LAN y pulsa 'Descargar Todo Online Oficial' para instalar motor64 real.".to_string());
            }
            let runner = Self::resolve_online_runner_path(&config.runner_path).ok_or_else(|| {
                "Falta el motor oficial gm8emulator-online.exe (motor64). Pulsa 'Descargar Todo Online Oficial' en Online & LAN.".to_string()
            })?;
            let pack = game_dir.join("online.paquete");
            let pack_ok = std::fs::metadata(&pack).map(|m| m.len() >= 1024).unwrap_or(false);
            if !pack_ok {
                return Err("Falta o está corrupto game/online.paquete. Sincroniza el Pack Online primero.".to_string());
            }
            if !game_dir.join("data").join("text").join("mundo.txt").is_file() {
                return Err("Falta game/data/text/mundo.txt. Sincroniza el Pack Online primero.".to_string());
            }
            Self::check_tcp_reachable(&norm.server, 1800).map_err(|e| {
                format!(
                    "Zibelan Público no responde ({}). Revisa internet o usa modo LAN / Offline.",
                    e
                )
            })?;
            let _ = norm.write_to_game_dir(&game_dir);
            Ok(runner)
        } else {
            let runner = Self::resolve_runner_path(&config.runner_path).ok_or_else(|| {
                format!(
                    "No se encontró un motor OpenGMK válido para LAN en: {:?}",
                    config.runner_path
                )
            })?;
            Self::check_tcp_reachable(&norm.server, 450).map_err(|_| {
                format!(
                    "No hay Sala LAN activa en {}. Inicia 'Host LAN (Wi-Fi)' o revisa la IP y el Firewall (7777).",
                    norm.server
                )
            })?;
            let _ = norm.write_to_game_dir(&game_dir);
            Ok(runner)
        }
    }

    fn build_command(runner_exe: &Path, game_file: &Path, config: &LauncherConfig) -> Command {
        let mut cmd = Command::new(runner_exe);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x00008000;
            let mut flags = 0u32;
            if !config.show_console {
                flags |= CREATE_NO_WINDOW;
            }
            if config.process_priority == ProcessPriority::AboveNormal {
                flags |= ABOVE_NORMAL_PRIORITY_CLASS;
            }
            if flags != 0 {
                cmd.creation_flags(flags);
            }
        }
        let game_dir = if config.game_path.is_file() {
            config.game_path.parent().unwrap_or_else(|| Path::new("."))
        } else {
            config.game_path.as_path()
        };
        if game_dir.is_dir() {
            cmd.current_dir(game_dir);
        }
        cmd.arg(game_file);

        let controls_path = crate::controls::controls_conf_path(&config.game_path);
        if controls_path.is_file() {
            cmd.env("OPENGMK_CONTROLS", &controls_path);
        }

        let norm = config.online.normalized();
        let _ = norm.write_to_game_dir(&config.game_path);

        // Audio SoundFont oficial (musica.sf2 o personalizado) disponible en Offline, LAN y Online
        if config.soundfont_enabled {
            let custom_sf = config.custom_soundfont.as_ref().filter(|p| p.is_file()).cloned();
            let default_sf = game_dir.join("musica.sf2");
            let chosen_sf = custom_sf.or_else(|| default_sf.is_file().then_some(default_sf));
            if let Some(sf2) = chosen_sf {
                cmd.env("OPENGMK_SOUNDFONT", sf2);
            }
        } else {
            cmd.env_remove("OPENGMK_SOUNDFONT");
        }

        // Backend gráfico unificado (aprovecha DLLs ANGLE en bin/ o DX12/Vulkan/OpenGL)
        let (rend, wgpu_backend) = config.renderer_backend.env_pair();
        if std::env::var_os("OPENGMK_RENDERER").is_none() {
            cmd.env("OPENGMK_RENDERER", rend);
        }
        if let Some(wb) = wgpu_backend {
            if std::env::var_os("OPENGMK_WGPU_BACKEND").is_none() {
                cmd.env("OPENGMK_WGPU_BACKEND", wb);
            }
        }

        // Solo el modo Zibelan Público inyecta RELOADED_PAQUETE al motor64 oficial;
        // Offline y LAN corren directo sobre gm8emulator.exe sin cargar paquete público.
        if norm.enabled && norm.protocol.eq_ignore_ascii_case("zibelan") {
            let paquete = game_dir.join("online.paquete");
            if paquete.is_file() {
                cmd.env("RELOADED_PAQUETE", &paquete);
            }
        } else {
            cmd.env_remove("RELOADED_PAQUETE");
        }

        if let Some(render_mode) = config.fps_mode.to_arg() {
            cmd.arg("-R").arg(render_mode);
        }
        let hz = crate::win_opt::display_refresh_hz();
        if std::env::var_os("OPENGMK_RENDER_HZ").is_none() {
            cmd.env("OPENGMK_RENDER_HZ", hz.to_string());
        }
        if !config.quick_menu_key.trim().is_empty() {
            cmd.env("OPENGMK_QUICKMENU_KEY", config.quick_menu_key.trim());
        }
        if !config.turbo_key.trim().is_empty() {
            cmd.env("OPENGMK_SPEED_KEY", config.turbo_key.trim());
        }
        cmd.env(
            "OPENGMK_TURBO_MULT",
            format!("{:.2}", config.default_turbo_mult.clamp(1.0, 20.0)),
        );

        if config.show_fps {
            cmd.arg("-F");
        }

        if config.strict_data_check {
            cmd.arg("-s");
        }

        for extra in parse_extra_args(&config.extra_args) {
            if !extra.is_empty() {
                cmd.arg(extra);
            }
        }

        cmd
    }

    /// Genera vista previa legible de la línea de comandos que se enviará a OpenGMK
    pub fn build_command_preview(config: &LauncherConfig) -> String {
        let runner = Self::select_runner_for_config(config)
            .unwrap_or_else(|| config.effective_runner_path());
        let game_file = Self::resolve_game_file(config);

        let mut parts = vec![
            format!("\"{}\"", runner.display()),
            format!("\"{}\"", game_file.display()),
        ];
        if let Some(m) = config.fps_mode.to_arg() {
            parts.push(format!("-R {}", m));
        }
        if config.show_fps {
            parts.push("-F".to_string());
        }
        if config.strict_data_check {
            parts.push("-s".to_string());
        }
        if !config.extra_args.trim().is_empty() {
            parts.push(config.extra_args.trim().to_string());
        }
        parts.join(" ")
    }

    /// Lanza el motor directamente en modo bloqueante (para CLI `--play`)
    pub fn launch_direct_blocking(config: &LauncherConfig) -> Result<i32, String> {
        let runner_exe = Self::verify_launch_integrity(config)?;
        let game_file = Self::resolve_game_file(config);
        let mut cmd = Self::build_command(&runner_exe, &game_file, config);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Error ejecutando OpenGMK: {}", e))?;
        let pid = child.id();
        let stop_icon = Arc::new(AtomicBool::new(false));
        let stop_icon_w = Arc::clone(&stop_icon);
        let icon_handle = thread::spawn(move || crate::win_icon::imp::apply_game_exe_icon(pid, &game_file, stop_icon_w));
        let status = child
            .wait()
            .map_err(|e| format!("Error esperando OpenGMK: {}", e))?;
        stop_icon.store(true, Ordering::Relaxed);
        let _guard = icon_handle.join();
        Ok(status.code().unwrap_or(0))
    }

    /// Lanza el motor de forma desacoplada con supervisión activa y captura de logs en vivo
    pub fn launch(&mut self, config: &LauncherConfig) -> Result<(), String> {
        if matches!(self.status, RunnerStatus::Starting | RunnerStatus::Running { .. }) {
            return Err("OpenGMK ya está iniciándose o en ejecución.".to_string());
        }
        let runner_exe = Self::verify_launch_integrity(config)?;
        let _ = crate::win_opt::pin_high_perf_gpu_for_exe(&runner_exe);
        let game_file = Self::resolve_game_file(config);
        let mut cmd = Self::build_command(&runner_exe, &game_file, config);
        if !config.show_console {
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
        }

        self.clear_logs();
        let motor_name = runner_exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("gm8emulator.exe")
            .to_string();
        push_log_line(&self.online_logs, format!("[launcher] Motor: {}", motor_name));

        if let Ok(mut sp) = self.shared_pid.lock() {
            *sp = None;
        }
        let (tx, rx): (Sender<RunnerEvent>, Receiver<RunnerEvent>) = channel();
        self.event_rx = Some(rx);
        self.status = RunnerStatus::Starting;
        let logs_buf = Arc::clone(&self.online_logs);
        let shared_pid = Arc::clone(&self.shared_pid);

        thread::spawn(move || {
            let power_guard = crate::win_opt::enable_temp_high_performance();
            crate::win_opt::register_active_power_plan(&power_guard);
            let start = Instant::now();
            let mut child: Child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    crate::win_opt::clear_active_power_plan();
                    drop(power_guard);
                    let _ = tx.send(RunnerEvent::Crashed(-1, format!("Error al iniciar proceso OpenGMK: {}", e)));
                    return;
                }
            };

            let pid = child.id();
            if let Ok(mut sp) = shared_pid.lock() {
                *sp = Some(pid);
            }
            let _ = tx.send(RunnerEvent::Started(pid));

            let stderr_tail = Arc::new(Mutex::new(Vec::<String>::new()));
            let stdout_tail = Arc::new(Mutex::new(Vec::<String>::new()));

            let out_handle = child.stdout.take().map(|pipe| {
                let logs = Arc::clone(&logs_buf);
                let tail = Arc::clone(&stdout_tail);
                thread::spawn(move || {
                    for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                        let clean = line.trim_end().to_string();
                        if !clean.is_empty() {
                            push_log_line(&logs, clean.clone());
                            if let Ok(mut t) = tail.lock() {
                                if t.len() >= 40 {
                                    t.remove(0);
                                }
                                t.push(clean);
                            }
                        }
                    }
                })
            });

            let err_handle = child.stderr.take().map(|pipe| {
                let logs = Arc::clone(&logs_buf);
                let tail = Arc::clone(&stderr_tail);
                thread::spawn(move || {
                    for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                        let clean = line.trim_end().to_string();
                        if !clean.is_empty() {
                            push_log_line(&logs, format!("[stderr] {}", clean));
                            if let Ok(mut t) = tail.lock() {
                                if t.len() >= 40 {
                                    t.remove(0);
                                }
                                t.push(clean);
                            }
                        }
                    }
                })
            });

            // Aplicar el icono del .exe original a la ventana de OpenGMK en cuanto aparezca
            let stop_icon = Arc::new(AtomicBool::new(false));
            let stop_icon_w = Arc::clone(&stop_icon);
            let icon_thread = thread::spawn(move || crate::win_icon::imp::apply_game_exe_icon(pid, &game_file, stop_icon_w));

            match child.wait() {
                Ok(status) => {
                    stop_icon.store(true, Ordering::Relaxed);
                    if let Ok(mut sp) = shared_pid.lock() {
                        *sp = None;
                    }
                    if let Some(h) = out_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = err_handle {
                        let _ = h.join();
                    }
                    let _icon_guard = icon_thread.join();
                    crate::win_opt::clear_active_power_plan();
                    drop(power_guard);
                    let duration = start.elapsed();
                    let code = status.code().unwrap_or(-1);

                    if status.success() {
                        let _ = tx.send(RunnerEvent::Exited(code, duration));
                    } else {
                        let errs = stderr_tail.lock().map(|g| g.join("\n")).unwrap_or_default();
                        let outs = stdout_tail.lock().map(|g| g.join("\n")).unwrap_or_default();
                        let log_sample = if !errs.trim().is_empty() {
                            errs
                        } else {
                            outs.chars().take(1200).collect()
                        };
                        let _ = tx.send(RunnerEvent::Crashed(code, log_sample));
                    }
                    crate::win_tray::imp::wake_launcher_window();
                }
                Err(e) => {
                    stop_icon.store(true, Ordering::Relaxed);
                    if let Ok(mut sp) = shared_pid.lock() {
                        *sp = None;
                    }
                    let _icon_guard = icon_thread.join();
                    crate::win_opt::clear_active_power_plan();
                    drop(power_guard);
                    let _ = tx.send(RunnerEvent::Crashed(-1, format!("Fallo durante ejecución: {}", e)));
                    crate::win_tray::imp::wake_launcher_window();
                }
            }
        });

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::TcpListener;

    fn make_temp_setup(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&base);
        let bin = base.join("bin");
        let game = base.join("game");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(game.join("data").join("text")).unwrap();

        let clean_exe = bin.join("gm8emulator.exe");
        let online_exe = bin.join("gm8emulator-online.exe");
        let game_exe = game.join("Proyecto Reloaded.exe");
        fs::write(&clean_exe, b"MZ...gm8emulator...reloaded-online.json").unwrap();
        fs::write(&online_exe, b"MZ...gm8emulator...RELOADED_PAQUETE").unwrap();
        fs::write(&game_exe, b"MZ_GAME").unwrap();
        (base, clean_exe, online_exe, game)
    }

    #[test]
    fn verify_launch_integrity_routes_offline_lan_and_public_cleanly() {
        let (base, clean_exe, online_exe, game) = make_temp_setup("reloaded_runner_verify_v09");

        // 1. Offline: usa gm8emulator.exe directo sin requerir red ni paquete
        let mut cfg = LauncherConfig::default();
        cfg.runner_path = clean_exe.clone();
        cfg.game_path = game.clone();
        cfg.online.enabled = false;
        assert_eq!(
            EngineSupervisor::verify_launch_integrity(&cfg).unwrap(),
            clean_exe
        );

        // 2. LAN: usa gm8emulator.exe limpio (NO el motor público), exige TCP LAN vivo
        cfg.online.enabled = true;
        cfg.online.protocol = "relay".to_string();
        cfg.online.server = "127.0.0.1:9".to_string();
        assert!(EngineSupervisor::verify_launch_integrity(&cfg).is_err());

        let lan_srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let lan_port = lan_srv.local_addr().unwrap().port();
        cfg.online.server = format!("127.0.0.1:{}", lan_port);
        assert_eq!(
            EngineSupervisor::verify_launch_integrity(&cfg).unwrap(),
            clean_exe
        );

        // 3. Zibelan Público: bloquea launcher GUI externo aunque exista en bin/
        cfg.online.protocol = "zibelan".to_string();
        cfg.online.server = format!("127.0.0.1:{}", lan_port);
        fs::write(
            &online_exe,
            b"MZ...WebView2Loader...Lanzador de Pokemon Reloaded Online",
        )
        .unwrap();
        assert!(EngineSupervisor::has_invalid_online_launcher_stub(&cfg.runner_path));
        assert!(EngineSupervisor::verify_launch_integrity(&cfg).is_err());

        // Restaurar motor64 real y archivos de pack + mundo.txt
        fs::write(&online_exe, b"MZ...gm8emulator...RELOADED_PAQUETE").unwrap();
        fs::write(game.join("online.paquete"), vec![1u8; 2048]).unwrap();
        fs::write(game.join("data").join("text").join("mundo.txt"), b"127.0.0.1\n5000\n").unwrap();
        assert_eq!(
            EngineSupervisor::verify_launch_integrity(&cfg).unwrap(),
            online_exe
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn parse_extra_args_and_double_launch_guard() {
        assert_eq!(
            parse_extra_args(r#"-D "C:\My Games\Pokemon" --flag 'a b' simple"#),
            vec!["-D", r"C:\My Games\Pokemon", "--flag", "a b", "simple"]
        );

        let mut sup = EngineSupervisor::new();
        sup.status = RunnerStatus::Running {
            pid: 99999,
            started_at: Instant::now(),
        };
        let cfg = LauncherConfig::default();
        let err = sup.launch(&cfg).unwrap_err();
        assert!(err.contains("ejecución") || err.contains("iniciándose"));
    }
}
