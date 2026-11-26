use crate::config::{LauncherConfig, ProcessPriority};
use crate::importer::GameImporter;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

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
}

impl Default for EngineSupervisor {
    fn default() -> Self {
        Self {
            status: RunnerStatus::Idle,
            event_rx: None,
            last_log: None,
        }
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

    /// Localiza el binario ejecutable de OpenGMK (gm8emulator.exe)
    pub fn resolve_runner_path(cfg_path: &Path) -> Option<PathBuf> {
        let candidates = [
            cfg_path.to_path_buf(),
            PathBuf::from("bin").join("gm8emulator.exe"),
            PathBuf::from("gm8emulator.exe"),
            PathBuf::from("../reloaded-android-1.0.0 TO .EXE/src/OpenGMK/target/release/gm8emulator.exe"),
            PathBuf::from("../reloaded-android-1.0.0 TO .EXE/src/OpenGMK/target/debug/gm8emulator.exe"),
        ];

        for p in candidates {
            if p.is_file() {
                return Some(p);
            }
        }
        None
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
        let runner = Self::resolve_runner_path(&config.runner_path)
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
        let runner_exe = Self::resolve_runner_path(&config.runner_path)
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

    /// Lanza el motor de forma desacoplada con supervisión activa
    pub fn launch(&mut self, config: &LauncherConfig) -> Result<(), String> {
        let runner_exe = Self::resolve_runner_path(&config.runner_path)
            .ok_or_else(|| format!("No se encontró el runner OpenGMK (gm8emulator.exe) en: {:?}", config.runner_path))?;

        let game_file = Self::resolve_game_file(config);
        let mut cmd = Self::build_command(&runner_exe, &game_file, config);
        if !config.show_console {
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
        }

        let (tx, rx): (Sender<RunnerEvent>, Receiver<RunnerEvent>) = channel();
        self.event_rx = Some(rx);
        self.status = RunnerStatus::Starting;

        thread::spawn(move || {
            let start = Instant::now();
            let child: Child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(RunnerEvent::Crashed(-1, format!("Error al iniciar proceso OpenGMK: {}", e)));
                    return;
                }
            };

            let pid = child.id();
            let _ = tx.send(RunnerEvent::Started(pid));

            // Aplicar el icono del .exe original a la ventana de OpenGMK en cuanto aparezca
            let icon_thread = thread::spawn(move || crate::win_icon::imp::apply_game_exe_icon(pid, &game_file));

            match child.wait_with_output() {
                Ok(output) => {
                    let _icon_guard = icon_thread.join();
                    let duration = start.elapsed();
                    let code = output.status.code().unwrap_or(-1);

                    if output.status.success() {
                        let _ = tx.send(RunnerEvent::Exited(code, duration));
                    } else {
                        let stderr_str = String::from_utf8_lossy(&output.stderr);
                        let stdout_str = String::from_utf8_lossy(&output.stdout);
                        let log_sample = if !stderr_str.trim().is_empty() {
                            stderr_str.to_string()
                        } else {
                            stdout_str.chars().take(1200).collect()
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
