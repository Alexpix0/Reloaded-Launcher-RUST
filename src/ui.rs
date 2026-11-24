use crate::cache::AssetCache;
use crate::config::{FpsMode, LauncherConfig};
use crate::importer::GameImporter;
use crate::runner::{EngineSupervisor, RunnerStatus};
use crate::saves::{SaveFileInfo, SaveManager};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::PathBuf;

#[derive(PartialEq, Eq)]
pub enum Tab {
    Play,
    Saves,
    Files,
    Shaders,
    Settings,
}

pub struct LauncherApp {
    config: LauncherConfig,
    cache: AssetCache,
    supervisor: EngineSupervisor,
    current_tab: Tab,
    saves: Vec<SaveFileInfo>,
    status_message: Option<(String, bool)>, // (mensaje, es_error)
}

impl LauncherApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let config = LauncherConfig::load();
        let cache = AssetCache::load();
        let saves = SaveManager::scan_saves(&config.game_path);

        Self {
            config,
            cache,
            supervisor: EngineSupervisor::new(),
            current_tab: Tab::Play,
            saves,
            status_message: None,
        }
    }

    fn refresh_saves(&mut self) {
        self.saves = SaveManager::scan_saves(&self.config.game_path);
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Consultar eventos del proceso en background
        self.supervisor.poll_events();

        // Solicitar repintado continuo si el juego está corriendo o arrancando
        match self.supervisor.status() {
            RunnerStatus::Running { .. } | RunnerStatus::Starting => {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            _ => {}
        }

        egui::TopBottomPanel::top("top_header").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("⚡ Reloaded Launcher (Rust 64-bit)").size(20.0).color(Color32::from_rgb(230, 200, 70)));
                ui.label(RichText::new("v0.1.0").color(Color32::GRAY));
            });
            ui.add_space(4.0);

            // Barra de pestañas
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.current_tab, Tab::Play, "▶ Jugar");
                ui.selectable_value(&mut self.current_tab, Tab::Saves, "💾 Partidas (Saves)");
                ui.selectable_value(&mut self.current_tab, Tab::Files, "📦 Importador y Caché");
                ui.selectable_value(&mut self.current_tab, Tab::Shaders, "🎨 Shaders y Mods");
                ui.selectable_value(&mut self.current_tab, Tab::Settings, "⚙ Ajustes");
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // Mensaje de estado global si existe
            if let Some((msg, is_error)) = &self.status_message {
                let color = if *is_error { Color32::from_rgb(235, 90, 90) } else { Color32::from_rgb(90, 220, 110) };
                ui.label(RichText::new(msg).color(color));
                ui.separator();
            }

            match self.current_tab {
                Tab::Play => self.render_play_tab(ui),
                Tab::Saves => self.render_saves_tab(ui),
                Tab::Files => self.render_files_tab(ui),
                Tab::Shaders => self.render_shaders_tab(ui),
                Tab::Settings => self.render_settings_tab(ui),
            }
        });
    }
}

impl LauncherApp {
    fn render_play_tab(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);

        let (game_ok, game_exe) = GameImporter::check_game_folder(&self.config.game_path);
        let runner_found = EngineSupervisor::resolve_runner_path(&self.config.runner_path).is_some();

        // Tarjeta de estado de archivos
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label("Estado del juego:");
                if game_ok {
                    ui.label(RichText::new("✓ Archivos detectados").color(Color32::from_rgb(100, 220, 100)));
                    if let Some(exe) = game_exe {
                        ui.label(RichText::new(format!("({:?})", exe.file_name().unwrap_or_default())).size(11.0).color(Color32::GRAY));
                    }
                } else {
                    ui.label(RichText::new("✗ No se encontraron datos del juego").color(Color32::from_rgb(230, 100, 100)));
                }
            });

            ui.horizontal(|ui| {
                ui.label("Motor OpenGMK (64-bit):");
                if runner_found {
                    ui.label(RichText::new("✓ Preparado").color(Color32::from_rgb(100, 220, 100)));
                } else {
                    ui.label(RichText::new("✗ gm8emulator.exe no encontrado").color(Color32::from_rgb(230, 100, 100)));
                }
            });

            ui.horizontal(|ui| {
                ui.label("Caché de assets:");
                if self.cache.is_validated {
                    ui.label(RichText::new("✓ Optimizado (inicio instantáneo)").color(Color32::from_rgb(100, 220, 100)));
                } else {
                    ui.label(RichText::new("Pendiente de validación").color(Color32::from_rgb(230, 180, 70)));
                }
            });
        });

        ui.add_space(15.0);

        // Selector rápido de rendimiento
        ui.group(|ui| {
            ui.label(RichText::new("Configuración de Rendimiento (OpenGMK 64-bit)").strong());
            ui.horizontal(|ui| {
                ui.label("Modo de FPS:");
                egui::ComboBox::from_id_salt("fps_combo")
                    .selected_text(self.config.fps_mode.display_label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.config.fps_mode, FpsMode::Native30, FpsMode::Native30.display_label());
                        ui.selectable_value(&mut self.config.fps_mode, FpsMode::AutoVsync, FpsMode::AutoVsync.display_label());
                        ui.selectable_value(&mut self.config.fps_mode, FpsMode::Fps60, FpsMode::Fps60.display_label());
                        ui.selectable_value(&mut self.config.fps_mode, FpsMode::Fps120, FpsMode::Fps120.display_label());
                        ui.selectable_value(&mut self.config.fps_mode, FpsMode::Uncapped, FpsMode::Uncapped.display_label());
                    });
            });

            ui.checkbox(&mut self.config.show_fps, "Mostrar contador de FPS en pantalla (-F)");
        });

        ui.add_space(20.0);

        // Estado del runner y Botón principal
        let is_running = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);

        let button_text = if is_running {
            "⚡ JUEGO EN EJECUCIÓN ⚡"
        } else {
            "▶ INICIAR POKÉMON RELOADED"
        };

        let play_btn = egui::Button::new(RichText::new(button_text).size(18.0).strong())
            .min_size(Vec2::new(320.0, 50.0));

        ui.vertical_centered(|ui| {
            if ui.add_enabled(!is_running && game_ok && runner_found, play_btn).clicked() {
                // Sugerencia 1: Backup automático de partidas antes de lanzar
                if self.config.auto_backup_saves {
                    let backups_dir = PathBuf::from("backups");
                    let _ = SaveManager::backup_all_active_saves(&self.config.game_path, &backups_dir);
                }

                // Sincronizar shaders y mods configurados en game/mods/
                let _ = crate::mods_manager::ModsManager::sync_with_config(&self.config);

                // Sugerencia 2: Lanzar proceso supervisado y desacoplado
                if let Err(e) = self.supervisor.launch(&self.config) {
                    self.status_message = Some((format!("Error al lanzar: {}", e), true));
                } else {
                    self.status_message = Some(("Iniciando OpenGMK...".to_string(), false));
                }
            }
        });

        ui.add_space(15.0);

        // Visualización de estado del proceso / Crashes
        match self.supervisor.status() {
            RunnerStatus::Idle => {}
            RunnerStatus::Starting => {
                ui.label(RichText::new("Arrancando proceso OpenGMK...").color(Color32::from_rgb(100, 180, 240)));
            }
            RunnerStatus::Running { pid, started_at } => {
                let elapsed = started_at.elapsed().as_secs();
                ui.label(RichText::new(format!("Juego activo | PID: {} | Tiempo: {}s", pid, elapsed)).color(Color32::from_rgb(90, 220, 100)));
            }
            RunnerStatus::Finished { exit_code, duration } => {
                ui.label(format!("Juego finalizado normalmente (Código: {}, Duración: {}s)", exit_code, duration.as_secs()));
            }
            RunnerStatus::Crashed { exit_code, error_summary } => {
                ui.group(|ui| {
                    ui.label(RichText::new(format!("⚠️ El juego se cerró de forma inesperada (Código: {})", exit_code)).color(Color32::from_rgb(240, 90, 90)).strong());
                    ui.add_space(4.0);
                    ui.label("Diagnóstico / Registro:");
                    egui::ScrollArea::vertical().max_height(100.0).show(ui, |ui| {
                        ui.monospace(error_summary);
                    });
                });
            }
        }
    }

    fn render_saves_tab(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.heading("Gestión de Partidas (Cleanroom Engine)");
        ui.label("Backups atómicos con timestamp para evitar corrupción de partidas.");
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if ui.button("🔄 Actualizar lista").clicked() {
                self.refresh_saves();
            }
            if ui.button("📁 Abrir carpeta del juego").clicked() {
                let _ = std::process::Command::new("explorer").arg(&self.config.game_path).spawn();
            }
            if ui.button("🛡 Crear Backup Manual de Todo").clicked() {
                let backups_dir = PathBuf::from("backups");
                let results = SaveManager::backup_all_active_saves(&self.config.game_path, &backups_dir);
                let count = results.iter().filter(|r| r.is_ok()).count();
                self.status_message = Some((format!("Se crearon {} copias de seguridad en /backups", count), false));
            }
        });

        ui.add_space(10.0);
        ui.checkbox(&mut self.config.auto_backup_saves, "Crear backup automático antes de cada partida");

        ui.separator();

        if self.saves.is_empty() {
            ui.label(RichText::new("No se detectaron archivos de guardado (.sav) en la carpeta del juego.").italics());
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for save in &self.saves {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Ranura #{}", save.slot)).strong());
                            ui.label(format!("Tamaño: {} KB", save.file_size / 1024));
                            ui.label(RichText::new(format!("Hash: {}", &save.digest_hex[..8])).size(11.0).color(Color32::GRAY));
                        });
                        ui.label(RichText::new(format!("{:?}", save.path)).size(11.0).color(Color32::DARK_GRAY));
                    });
                }
            });
        }
    }

    fn render_files_tab(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.heading("Importador de Archivos y Caché");
        ui.label("Importa el juego desde el .zip oficial o una carpeta existente sin recompilar.");
        ui.add_space(10.0);

        ui.group(|ui| {
            ui.label(RichText::new("Importar archivo .ZIP del juego").strong());

            // Detectar si hay un zip en la carpeta raíz del launcher
            let local_zips: Vec<PathBuf> = std::fs::read_dir(".")
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .filter(|p| p.extension().map_or(false, |ext| ext.eq_ignore_ascii_case("zip")))
                        .collect()
                })
                .unwrap_or_default();

            if let Some(zip_file) = local_zips.first() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("📦 ZIP detectado:").color(Color32::from_rgb(100, 220, 100)).strong());
                    ui.label(RichText::new(zip_file.file_name().unwrap_or_default().to_string_lossy()).size(12.0));
                });
                if ui.button("⚡ Extraer e Instalar este ZIP automáticamente").clicked() {
                    match GameImporter::extract_game_zip(zip_file, &self.config.game_path, &mut self.cache) {
                        Ok(count) => {
                            self.status_message = Some((format!("¡Instalación completada! ({} archivos extraídos)", count), false));
                            self.refresh_saves();
                        }
                        Err(e) => {
                            self.status_message = Some((format!("Error extrayendo ZIP: {}", e), true));
                        }
                    }
                }
                ui.separator();
            }

            if ui.button("📂 Seleccionar otro archivo ZIP...").clicked() {
                if let Some(file_path) = rfd::FileDialog::new()
                    .add_filter("Archivo comprimido", &["zip"])
                    .pick_file()
                {
                    match GameImporter::extract_game_zip(&file_path, &self.config.game_path, &mut self.cache) {
                        Ok(count) => {
                            self.status_message = Some((format!("¡Extracción completada con éxito! ({} archivos extraídos)", count), false));
                            self.refresh_saves();
                        }
                        Err(e) => {
                            self.status_message = Some((format!("Error extrayendo ZIP: {}", e), true));
                        }
                    }
                }
            }
        });

        ui.add_space(10.0);

        // Sugerencia 3: Caché de assets
        ui.group(|ui| {
            ui.label(RichText::new("Estado de la Caché de Integridad").strong());
            ui.label(format!("Último hash registrado: {}", if self.cache.last_zip_or_dir_hash.is_empty() { "Ninguno" } else { &self.cache.last_zip_or_dir_hash }));
            ui.label(format!("Archivos verificados: {}", self.cache.asset_count));
            ui.label(format!("Validación previa activa: {}", if self.cache.is_validated { "Sí (Omitiendo escaneo lento -S)" } else { "No" }));

            if ui.button("🔍 Forzar Verificación Completa de Assets (-S)").clicked() {
                self.cache.is_validated = false;
                let _ = self.cache.save();
                self.status_message = Some(("Se programó una verificación completa de assets para el próximo inicio".to_string(), false));
            }
        });
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.heading("Ajustes del Launcher");

        ui.horizontal(|ui| {
            ui.label("Ruta de datos del juego:");
            let mut str_val = self.config.game_path.to_string_lossy().to_string();
            if ui.text_edit_singleline(&mut str_val).changed() {
                self.config.game_path = PathBuf::from(str_val);
            }
        });

        ui.horizontal(|ui| {
            ui.label("Ruta del runner OpenGMK:");
            let mut str_val = self.config.runner_path.to_string_lossy().to_string();
            if ui.text_edit_singleline(&mut str_val).changed() {
                self.config.runner_path = PathBuf::from(str_val);
            }
        });

        ui.checkbox(&mut self.config.strict_data_check, "Modo estricto de integridad (-s)");

        ui.add_space(15.0);
        if ui.button("💾 Guardar Configuración").clicked() {
            if let Err(e) = self.config.save() {
                self.status_message = Some((format!("Error guardando configuración: {}", e), true));
            } else {
                self.status_message = Some(("Configuración guardada correctamente.".to_string(), false));
            }
        }
    }

    fn render_shaders_tab(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.heading("Filtros Visuales, Shaders y Mods (OpenGMK)");
        ui.label(RichText::new("Los shaders se aplican en tiempo real mediante el motor OpenGMK usando la arquitectura de mods.").size(12.0).color(Color32::GRAY));

        ui.add_space(10.0);

        // Grupo Filtro CRT
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.config.crt_enabled, RichText::new("📺 Filtro CRT Retro (Tubo Catódico)").strong());
            });

            if self.config.crt_enabled {
                ui.add_space(5.0);
                ui.label(RichText::new("Añade scanlines, ligera curvatura y resplandor arcade característico de pantallas CRT.").size(11.0).color(Color32::LIGHT_GRAY));

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Curvatura:");
                    ui.add(egui::Slider::new(&mut self.config.crt_curvature, 0.0..=0.10).step_by(0.005));
                });

                ui.horizontal(|ui| {
                    ui.label("Intensidad Scanlines:");
                    ui.add(egui::Slider::new(&mut self.config.crt_scanline, 0.0..=0.80).step_by(0.05));
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Presets:");
                    if ui.button("Sutil").clicked() {
                        self.config.crt_curvature = 0.02;
                        self.config.crt_scanline = 0.20;
                    }
                    if ui.button("Clásico TV").clicked() {
                        self.config.crt_curvature = 0.04;
                        self.config.crt_scanline = 0.35;
                    }
                    if ui.button("Arcade Intenso").clicked() {
                        self.config.crt_curvature = 0.07;
                        self.config.crt_scanline = 0.55;
                    }
                });
            }
        });

        ui.add_space(15.0);

        // Grupo Filtro Game Boy
        ui.group(|ui| {
            ui.checkbox(&mut self.config.gb_enabled, RichText::new("🟢 Filtro Game Boy Clásico (DMG Monocromo)").strong());
            if self.config.gb_enabled {
                ui.add_space(4.0);
                ui.label(RichText::new("Transforma la paleta de colores del juego a los 4 tonos verdosos originales de Game Boy.").size(11.0).color(Color32::LIGHT_GRAY));
            }
        });

        ui.add_space(20.0);

        if ui.button(RichText::new("💾 Guardar y Aplicar Shaders").size(15.0).strong()).clicked() {
            let _ = self.config.save();
            match crate::mods_manager::ModsManager::sync_with_config(&self.config) {
                Ok(_) => {
                    self.status_message = Some(("Shaders guardados y sincronizados en game/mods/".to_string(), false));
                }
                Err(e) => {
                    self.status_message = Some((format!("Error aplicando shaders: {}", e), true));
                }
            }
        }
    }
}
