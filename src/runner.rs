use crate::config::LauncherConfig;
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

    /// Lanza el motor de forma desacoplada con supervisión activa
    pub fn launch(&mut self, config: &LauncherConfig) -> Result<(), String> {
        let runner_exe = Self::resolve_runner_path(&config.runner_path)
            .ok_or_else(|| format!("No se encontró el runner OpenGMK (gm8emulator.exe) en: {:?}", config.runner_path))?;

        let game_file = if config.game_path.is_file() {
            config.game_path.clone()
        } else {
            let (_, detected_exe) = GameImporter::check_game_folder(&config.game_path);
            detected_exe.unwrap_or_else(|| config.game_path.clone())
        };

        let mut cmd = Command::new(&runner_exe);
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: Evita que aparezca la ventana negra de consola CMD
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.arg(&game_file);

        if let Some(render_mode) = config.fps_mode.to_arg() {
            cmd.arg("-R").arg(render_mode);
        }

        if config.show_fps {
            cmd.arg("-F");
        }

        if config.strict_data_check {
            cmd.arg("-s");
        }

        // Redirigir stdout y stderr para no bloquear la consola y permitir diagnóstico en caso de crash
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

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

            match child.wait_with_output() {
                Ok(output) => {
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
                            stdout_str.chars().take(1000).collect()
                        };
                        let _ = tx.send(RunnerEvent::Crashed(code, log_sample));
                    }
                }
                Err(e) => {
                    let _ = tx.send(RunnerEvent::Crashed(-1, format!("Fallo durante ejecución: {}", e)));
                }
            }
        });

        Ok(())
    }
}
