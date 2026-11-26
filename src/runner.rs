use crate::config::{LauncherConfig, ProcessPriority};
use crate::importer::GameImporter;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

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
}

impl Default for EngineSupervisor {
    fn default() -> Self {
        Self {
            status: RunnerStatus::Idle,
            event_rx: None,
            last_log: None,
            online_logs: Arc::new(Mutex::new(VecDeque::new())),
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
        } else {
            None
        }
    }

    /// Termina a la fuerza el proceso de OpenGMK en caso de bloqueo
    pub fn terminate_running(&mut self) -> Result<(), String> {
        let Some(pid) = self.active_pid() else {
            return Err("No hay ningún proceso OpenGMK en ejecución.".to_string());
        };
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let status = Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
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

    /// Localiza el binario ejecutable estándar de OpenGMK (`gm8emulator.exe`)
    pub fn resolve_runner_path(cfg_path: &Path) -> Option<PathBuf> {
        let candidates = [
            cfg_path.to_path_buf(),
            PathBuf::from("bin").join("gm8emulator.exe"),
            PathBuf::from("gm8emulator.exe"),
            PathBuf::from("../reloaded-android-1.0.0 TO .EXE/src/OpenGMK/target/release/gm8emulator.exe"),
            PathBuf::from("../reloaded-android-1.0.0 TO .EXE/src/OpenGMK/target/debug/gm8emulator.exe"),
        ];

        candidates.into_iter().find(|p| p.is_file())
    }

    /// Localiza el motor oficial OpenGMK Online (`bin/gm8emulator-online.exe`) si fue descargado o importado.
    pub fn resolve_online_runner_path(cfg_path: &Path) -> Option<PathBuf> {
        let candidates = [
            crate::online_sync::online_engine_path(cfg_path),
            PathBuf::from("bin").join("gm8emulator-online.exe"),
            PathBuf::from("gm8emulator-online.exe"),
        ];

        candidates.into_iter().find(|p| p.is_file())
    }

    /// Elige el motor óptimo: `gm8emulator-online.exe` si el modo Online está activo y disponible; si no, `gm8emulator.exe`.
    pub fn select_runner_for_config(config: &LauncherConfig) -> Option<PathBuf> {
        if config.online.enabled {
            if let Some(online_exe) = Self::resolve_online_runner_path(&config.runner_path) {
                return Some(online_exe);
            }
        }
        Self::resolve_runner_path(&config.runner_path)
    }

    fn resolve_game_file(config: &LauncherConfig) -> PathBuf {
        if config.game_path.is_file() {
            config.game_path.clone()
        } else {
            let (_, detected_exe) = GameImporter::check_game_folder(&config.game_path);
            detected_exe.unwrap_or_else(|| config.game_path.clone())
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
        cmd.arg(game_file);

        let controls_path = crate::controls::controls_conf_path(&config.game_path);
        if controls_path.is_file() {
            cmd.env("OPENGMK_CONTROLS", &controls_path);
        }

        if config.online.enabled {
            let _ = config.online.write_to_game_dir(&config.game_path);
            let game_dir = if config.game_path.is_file() {
                config.game_path.parent().unwrap_or_else(|| Path::new("."))
            } else {
                config.game_path.as_path()
            };
            let paquete = game_dir.join("online.paquete");
            if paquete.is_file() {
                cmd.env("RELOADED_PAQUETE", &paquete);
            }
            let sf2 = game_dir.join("musica.sf2");
            if sf2.is_file() {
                cmd.env("OPENGMK_SOUNDFONT", &sf2);
            }
            if std::env::var_os("OPENGMK_RENDERER").is_none() {
                cmd.env("OPENGMK_RENDERER", "auto");
            }
        } else {
            let _ = config.online.write_to_game_dir(&config.game_path);
        }

        if let Some(render_mode) = config.fps_mode.to_arg() {
            cmd.arg("-R").arg(render_mode);
        }

        if config.show_fps {
            cmd.arg("-F");
        }

        if config.strict_data_check {
            cmd.arg("-s");
        }

        for extra in config.extra_args.split_whitespace() {
            if !extra.is_empty() {
                cmd.arg(extra);
            }
        }

        cmd
    }

    /// Genera vista previa legible de la línea de comandos que se enviará a OpenGMK
    pub fn build_command_preview(config: &LauncherConfig) -> String {
        let runner = Self::select_runner_for_config(config)
            .unwrap_or_else(|| config.runner_path.clone());
        let game_file = if config.game_path.is_file() {
            config.game_path.clone()
        } else {
            let (_, detected_exe) = GameImporter::check_game_folder(&config.game_path);
            detected_exe.unwrap_or_else(|| config.game_path.clone())
        };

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
        let runner_exe = Self::select_runner_for_config(config)
            .ok_or_else(|| format!("No se encontró el runner OpenGMK en: {:?}", config.runner_path))?;
        let game_file = Self::resolve_game_file(config);
        let mut cmd = Self::build_command(&runner_exe, &game_file, config);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Error ejecutando OpenGMK: {}", e))?;
        let pid = child.id();
        let icon_handle = thread::spawn(move || crate::win_icon::imp::apply_game_exe_icon(pid, &game_file));
        let status = child
            .wait()
            .map_err(|e| format!("Error esperando OpenGMK: {}", e))?;
        let _guard = icon_handle.join();
        Ok(status.code().unwrap_or(0))
    }

    /// Lanza el motor de forma desacoplada con supervisión activa y captura de logs en vivo
    pub fn launch(&mut self, config: &LauncherConfig) -> Result<(), String> {
        let runner_exe = Self::select_runner_for_config(config)
            .ok_or_else(|| format!("No se encontró el runner OpenGMK (gm8emulator.exe) en: {:?}", config.runner_path))?;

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

        let (tx, rx): (Sender<RunnerEvent>, Receiver<RunnerEvent>) = channel();
        self.event_rx = Some(rx);
        self.status = RunnerStatus::Starting;
        let logs_buf = Arc::clone(&self.online_logs);

        thread::spawn(move || {
            let start = Instant::now();
            let mut child: Child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(RunnerEvent::Crashed(-1, format!("Error al iniciar proceso OpenGMK: {}", e)));
                    return;
                }
            };

            let pid = child.id();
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
            let icon_thread = thread::spawn(move || crate::win_icon::imp::apply_game_exe_icon(pid, &game_file));

            match child.wait() {
                Ok(status) => {
                    if let Some(h) = out_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = err_handle {
                        let _ = h.join();
                    }
                    let _icon_guard = icon_thread.join();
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
                    let _icon_guard = icon_thread.join();
                    let _ = tx.send(RunnerEvent::Crashed(-1, format!("Fallo durante ejecución: {}", e)));
                    crate::win_tray::imp::wake_launcher_window();
                }
            }
        });

        Ok(())
    }
}
