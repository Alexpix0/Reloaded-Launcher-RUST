use crate::cache::AssetCache;
use crate::config::{FpsMode, LauncherConfig};
use crate::importer::GameImporter;
use crate::runner::{EngineSupervisor, RunnerEvent, RunnerStatus};
use crate::saves::{SaveFileInfo, SaveManager};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::PathBuf;

#[derive(PartialEq, Eq, Clone, Copy)]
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
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Tema visual oscuro estilo Material 3 Expressive (inspirado en el port Android)
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(Color32::from_rgb(241, 245, 249));
        visuals.panel_fill = Color32::from_rgb(13, 17, 23); // Fondo profundo
        visuals.window_fill = Color32::from_rgb(18, 22, 31);
        visuals.faint_bg_color = Color32::from_rgb(24, 29, 41);
        visuals.extreme_bg_color = Color32::from_rgb(9, 11, 16);

        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(22, 27, 38);
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 64));
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);

        visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 32, 45);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(42, 52, 73));
        visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);

        visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 47, 66);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.2_f32, Color32::from_rgb(56, 189, 248)); // Sky Blue
        visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);

        visuals.widgets.active.bg_fill = Color32::from_rgb(48, 60, 84);
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, Color32::from_rgb(255, 203, 5)); // Gold accent
        visuals.widgets.active.rounding = egui::Rounding::same(8.0);

        visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
        cc.egui_ctx.set_visuals(visuals);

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

    /// Marco contenedor para tarjetas estilizadas (estilo Material 3 Expressive)
    fn card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(Color32::from_rgb(20, 24, 34))
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(35, 42, 60)))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(16.0))
    }

    /// Pestaña de navegación tipo 'Pill'
    fn nav_pill(ui: &mut egui::Ui, current: &mut Tab, target: Tab, icon: &str, label: &str) {
        let is_selected = *current == target;
        let (bg, border, text_color) = if is_selected {
            (
                Color32::from_rgb(30, 41, 62),
                Color32::from_rgb(56, 189, 248), // Borde celeste activo
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(18, 22, 31),
                Color32::from_rgb(30, 37, 52),
                Color32::from_rgb(148, 163, 184),
            )
        };

        let btn = egui::Button::new(
            RichText::new(format!("{} {}", icon, label))
                .size(13.0)
                .color(text_color)
                .strong(),
        )
        .fill(bg)
        .stroke(egui::Stroke::new(if is_selected { 1.5_f32 } else { 1.0_f32 }, border))
        .rounding(egui::Rounding::same(8.0))
        .min_size(Vec2::new(0.0, 32.0));

        if ui.add(btn).clicked() {
            *current = target;
        }
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Consultar eventos del supervisor en background
        for event in self.supervisor.poll_events() {
            match event {
                RunnerEvent::Started(_) => {
                    // Ocultar completamente la ventana mientras el juego corre (0% de recursos consumidos)
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                RunnerEvent::Exited(..) | RunnerEvent::Crashed(..) => {
                    // Restaurar visibilidad y enfocar cuando el juego termine
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }

        // Repintado suave durante arranque o juego activo
        match self.supervisor.status() {
            RunnerStatus::Running { .. } | RunnerStatus::Starting => {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            _ => {}
        }

        // Encabezado y barra superior de pestañas
        egui::TopBottomPanel::top("top_header")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(14, 17, 24))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 48)))
                    .inner_margin(egui::Margin::symmetric(18.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new("⚡ Pokémon Reloaded Launcher")
                            .size(20.0)
                            .color(Color32::from_rgb(255, 203, 5)) // Gold
                            .strong(),
                    );
                    ui.label(
                        RichText::new("OpenGMK 64-bit")
                            .size(11.0)
                            .color(Color32::from_rgb(56, 189, 248))
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("v0.1.2").size(11.0).color(Color32::GRAY));
                    });
                });

                ui.add_space(8.0);

                // Barra de pestañas redondeadas tipo pills
                ui.horizontal(|ui| {
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Play, "▶", "Jugar");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Saves, "💾", "Partidas");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Files, "📦", "Importador");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Shaders, "🎨", "Shaders y Mods");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Settings, "⚙", "Ajustes");
                });
            });

        // Contenido principal
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(15, 18, 26))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                // Banner de notificación/estado si existe
                if let Some((msg, is_error)) = &self.status_message {
                    let bg = if *is_error { Color32::from_rgb(60, 20, 25) } else { Color32::from_rgb(20, 50, 35) };
                    let text_color = if *is_error { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(74, 222, 128) };
                    egui::Frame::none()
                        .fill(bg)
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).color(text_color).strong());
                        });
                    ui.add_space(10.0);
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
        let (game_ok, game_exe) = GameImporter::check_game_folder(&self.config.game_path);
        let runner_found = EngineSupervisor::resolve_runner_path(&self.config.runner_path).is_some();

        // 1. Tarjeta de Estado de Instalación
        Self::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("📁 Estado de la Instalación").strong().size(15.0));
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                if game_ok {
                    ui.label(RichText::new("🟢").size(12.0));
                    ui.label(RichText::new("Archivos del Juego Listos").color(Color32::from_rgb(74, 222, 128)).strong());
                    if let Some(exe) = game_exe {
                        ui.label(RichText::new(format!("({:?})", exe.file_name().unwrap_or_default())).size(11.0).color(Color32::GRAY));
                    }
                } else {
                    ui.label(RichText::new("🔴").size(12.0));
                    ui.label(RichText::new("No se detectaron archivos de juego").color(Color32::from_rgb(248, 113, 113)).strong());
                    ui.label(RichText::new("(Ve a la pestaña 'Importador' para cargar tu .zip)").size(11.0).color(Color32::GRAY));
                }
            });

            ui.horizontal(|ui| {
                if runner_found {
                    ui.label(RichText::new("⚡").size(12.0));
                    ui.label("Motor OpenGMK x86_64:");
                    ui.label(RichText::new("Preparado (Nativo en Rust)").color(Color32::from_rgb(74, 222, 128)).strong());
                } else {
                    ui.label(RichText::new("⚠️").size(12.0));
                    ui.label("Motor OpenGMK:");
                    ui.label(RichText::new("gm8emulator.exe no encontrado en /bin").color(Color32::from_rgb(248, 113, 113)).strong());
                }
            });

            ui.horizontal(|ui| {
                ui.label(RichText::new("🛡️").size(12.0));
                ui.label("Respaldo atómico de partidas:");
                ui.label(RichText::new("Activo con SHA-256 antes de cada sesión").color(Color32::from_rgb(148, 163, 184)));
            });
        });

        ui.add_space(12.0);

        // 2. Tarjeta de Rendimiento y FPS
        Self::card_frame().show(ui, |ui| {
            ui.label(RichText::new("⚡ Pacing y Tasa de Refresco (OpenGMK)").strong().size(15.0));
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Tasa de Cuadros:");
                let modes = [
                    (FpsMode::Native30, "30 FPS (Classic)"),
                    (FpsMode::Fps60, "60 FPS (Recomendado)"),
                    (FpsMode::Fps120, "120 FPS (Alta Fluidez)"),
                    (FpsMode::AutoVsync, "Auto (VSync)"),
                    (FpsMode::Uncapped, "Sin Límite"),
                ];

                for (mode, label) in modes {
                    let is_active = self.config.fps_mode == mode;
                    let (bg, border, text_color) = if is_active {
                        (Color32::from_rgb(37, 99, 235), Color32::from_rgb(96, 165, 250), Color32::WHITE)
                    } else {
                        (Color32::from_rgb(26, 31, 44), Color32::from_rgb(42, 50, 72), Color32::from_rgb(148, 163, 184))
                    };

                    let btn = egui::Button::new(RichText::new(label).size(12.0).color(text_color).strong())
                        .fill(bg)
                        .stroke(egui::Stroke::new(1.0_f32, border))
                        .rounding(egui::Rounding::same(6.0));

                    if ui.add(btn).clicked() {
                        self.config.fps_mode = mode;
                        let _ = self.config.save();
                    }
                }
            });

            ui.add_space(6.0);
            if ui.checkbox(&mut self.config.show_fps, "Mostrar contador de FPS en pantalla (-F)").changed() {
                let _ = self.config.save();
            }
        });

        ui.add_space(20.0);

        // 3. Botón Gigante Call-to-Action (Play Button)
        let is_running = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);

        let button_text = if is_running {
            "⚡ JUEGO EN EJECUCIÓN (EN SEGUNDO PLANO) ⚡"
        } else {
            "🎮  ▶  INICIAR POKÉMON RELOADED"
        };

        let play_btn = egui::Button::new(
            RichText::new(button_text)
                .size(17.0)
                .color(Color32::WHITE)
                .strong(),
        )
        .min_size(Vec2::new(380.0, 52.0))
        .fill(Color32::from_rgb(225, 29, 72)) // Crimson Poké-Red
        .stroke(egui::Stroke::new(1.5_f32, Color32::from_rgb(255, 203, 5))) // Borde dorado
        .rounding(egui::Rounding::same(14.0));

        ui.vertical_centered(|ui| {
            if ui.add_enabled(!is_running && game_ok && runner_found, play_btn).clicked() {
                // 1. Backup de partidas antes de jugar
                if self.config.auto_backup_saves {
                    let backups_dir = PathBuf::from("backups");
                    let _ = SaveManager::backup_all_active_saves(&self.config.game_path, &backups_dir);
                }

                // 2. Sincronizar shaders en game/mods/
                let _ = crate::mods_manager::ModsManager::sync_with_config(&self.config);

                // 3. Lanzar motor desacoplado sin ventana negra
                if let Err(e) = self.supervisor.launch(&self.config) {
                    self.status_message = Some((format!("Error al lanzar: {}", e), true));
                } else {
                    self.status_message = Some(("Iniciando OpenGMK... el launcher se ocultará en segundo plano.".to_string(), false));
                }
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new("ℹ Al iniciar, el launcher se oculta automáticamente (0% de CPU/GPU) y reaparece al salir del juego.")
                    .size(11.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
        });

        ui.add_space(10.0);

        // Diagnóstico en caso de cierre o fallo
        if let RunnerStatus::Crashed { exit_code, error_summary } = self.supervisor.status() {
            Self::card_frame().show(ui, |ui| {
                ui.label(RichText::new(format!("⚠️ El juego se cerró de forma inesperada (Código: {})", exit_code)).color(Color32::from_rgb(248, 113, 113)).strong());
                ui.add_space(4.0);
                ui.label("Diagnóstico técnico:");
                egui::ScrollArea::vertical().max_height(80.0).show(ui, |ui| {
                    ui.monospace(error_summary);
                });
            });
        }
    }

    fn render_saves_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.heading("💾 Gestión de Partidas y Copias de Seguridad");
            ui.label(RichText::new("Respaldos atómicos con hash SHA-256 y marca de tiempo.").color(Color32::GRAY));

            ui.add_space(8.0);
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

            ui.add_space(6.0);
            if ui.checkbox(&mut self.config.auto_backup_saves, "Crear backup automático antes de cada partida").changed() {
                let _ = self.config.save();
            }
        });

        ui.add_space(12.0);

        if self.saves.is_empty() {
            Self::card_frame().show(ui, |ui| {
                ui.label(RichText::new("No se detectaron archivos de guardado (.sav) en la carpeta del juego.").italics());
            });
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for save in &self.saves {
                    Self::card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("🎮 Ranura #{}", save.slot)).strong().color(Color32::from_rgb(56, 189, 248)));
                            ui.label(format!("Tamaño: {} KB", save.file_size / 1024));
                            ui.label(RichText::new(format!("SHA-256: {}", &save.digest_hex[..8])).size(11.0).color(Color32::GRAY));
                        });
                        ui.label(RichText::new(format!("{:?}", save.path)).size(11.0).color(Color32::DARK_GRAY));
                    });
                    ui.add_space(6.0);
                }
            });
        }
    }

    fn render_files_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.heading("📦 Importador de Archivos y Caché");
            ui.label(RichText::new("Importa Pokémon Reloaded directamente desde su archivo .zip oficial.").color(Color32::GRAY));

            ui.add_space(10.0);

            // Detectar ZIP local en la raíz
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
                    ui.label(RichText::new("📦 ZIP en la raíz:").color(Color32::from_rgb(74, 222, 128)).strong());
                    ui.label(RichText::new(zip_file.file_name().unwrap_or_default().to_string_lossy()).size(12.0));
                });
                ui.add_space(4.0);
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
                ui.add_space(6.0);
            }

            if ui.button("📂 Seleccionar otro archivo .ZIP del juego...").clicked() {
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

        ui.add_space(12.0);

        Self::card_frame().show(ui, |ui| {
            ui.label(RichText::new("⚡ Estado de la Caché CRC32").strong().size(15.0));
            ui.add_space(4.0);
            ui.label(format!("Último hash registrado: {}", if self.cache.last_zip_or_dir_hash.is_empty() { "Ninguno" } else { &self.cache.last_zip_or_dir_hash }));
            ui.label(format!("Archivos verificados: {}", self.cache.asset_count));
            ui.label(format!("Validación previa activa: {}", if self.cache.is_validated { "Sí (Arranque ultra-rápido)" } else { "No" }));

            ui.add_space(6.0);
            if ui.button("🔍 Forzar Verificación Completa de Assets (-S)").clicked() {
                self.cache.is_validated = false;
                let _ = self.cache.save();
                self.status_message = Some(("Se programó verificación completa para el próximo inicio".to_string(), false));
            }
        });
    }

    fn render_shaders_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.heading("🎨 Filtros Visuales y Shaders Retro (OpenGMK)");
            ui.label(RichText::new("Los shaders se aplican en tiempo real mediante el motor OpenGMK usando la arquitectura de mods.").size(12.0).color(Color32::GRAY));
        });

        ui.add_space(12.0);

        // Tarjeta CRT
        Self::card_frame().show(ui, |ui| {
            ui.checkbox(&mut self.config.crt_enabled, RichText::new("📺 Filtro CRT Retro (Tubo Catódico)").strong().size(15.0));

            if self.config.crt_enabled {
                ui.add_space(6.0);
                ui.label(RichText::new("Añade scanlines, ligera curvatura y resplandor arcade característico de pantallas CRT.").size(12.0).color(Color32::LIGHT_GRAY));

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Curvatura:");
                    ui.add(egui::Slider::new(&mut self.config.crt_curvature, 0.0..=0.10).step_by(0.005));
                });

                ui.horizontal(|ui| {
                    ui.label("Intensidad Scanlines:");
                    ui.add(egui::Slider::new(&mut self.config.crt_scanline, 0.0..=0.80).step_by(0.05));
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Presets Rápidos:");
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

        ui.add_space(12.0);

        // Tarjeta Game Boy
        Self::card_frame().show(ui, |ui| {
            ui.checkbox(&mut self.config.gb_enabled, RichText::new("🟢 Filtro Game Boy Clásico (DMG Monocromo)").strong().size(15.0));
            if self.config.gb_enabled {
                ui.add_space(4.0);
                ui.label(RichText::new("Transforma la paleta de colores del juego a los 4 tonos verdosos originales de Game Boy.").size(12.0).color(Color32::LIGHT_GRAY));
            }
        });

        ui.add_space(16.0);

        if ui.button(RichText::new("💾 Guardar y Aplicar Shaders").size(15.0).strong()).clicked() {
            let _ = self.config.save();
            match crate::mods_manager::ModsManager::sync_with_config(&self.config) {
                Ok(_) => {
                    self.status_message = Some(("Shaders sincronizados en game/mods/".to_string(), false));
                }
                Err(e) => {
                    self.status_message = Some((format!("Error aplicando shaders: {}", e), true));
                }
            }
        }
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.heading("⚙ Ajustes del Launcher");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("Ruta de datos del juego:");
                let mut str_val = self.config.game_path.to_string_lossy().to_string();
                if ui.text_edit_singleline(&mut str_val).changed() {
                    self.config.game_path = PathBuf::from(str_val);
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Ruta del runner OpenGMK:");
                let mut str_val = self.config.runner_path.to_string_lossy().to_string();
                if ui.text_edit_singleline(&mut str_val).changed() {
                    self.config.runner_path = PathBuf::from(str_val);
                }
            });

            ui.add_space(6.0);
            ui.checkbox(&mut self.config.strict_data_check, "Modo estricto de integridad (-s)");

            ui.add_space(12.0);
            if ui.button("💾 Guardar Configuración").clicked() {
                if let Err(e) = self.config.save() {
                    self.status_message = Some((format!("Error guardando configuración: {}", e), true));
                } else {
                    self.status_message = Some(("Configuración guardada correctamente.".to_string(), false));
                }
            }
        });
    }
}
