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
        // Cargar fuente nativa Segoe UI de Windows si está presente para tipografía de alta fidelidad
        let mut fonts = egui::FontDefinitions::default();
        if let Ok(font_bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts.font_data.insert(
                "segoeui".to_owned(),
                egui::FontData::from_owned(font_bytes),
            );
            if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                prop.insert(0, "segoeui".to_owned());
            }
        }
        cc.egui_ctx.set_fonts(fonts);

        // Tema visual de alto contraste oscuro / gaming moderno (Obsidian + Gold + Sky Blue)
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(Color32::from_rgb(241, 245, 249));
        visuals.panel_fill = Color32::from_rgb(11, 15, 23); // Fondo profundo
        visuals.window_fill = Color32::from_rgb(15, 20, 30);
        visuals.faint_bg_color = Color32::from_rgb(20, 26, 38);
        visuals.extreme_bg_color = Color32::from_rgb(8, 11, 18);

        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(18, 24, 36);
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(32, 42, 60));
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);

        visuals.widgets.inactive.bg_fill = Color32::from_rgb(22, 29, 44);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(38, 50, 72));
        visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);

        visuals.widgets.hovered.bg_fill = Color32::from_rgb(32, 44, 66);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.2_f32, Color32::from_rgb(56, 189, 248)); // Sky Blue
        visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);

        visuals.widgets.active.bg_fill = Color32::from_rgb(40, 56, 84);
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

    /// Dibuja un punto indicador geométrico antialiased con halo (reemplazo nativo sin emojis rotos)
    pub fn draw_status_dot(ui: &mut egui::Ui, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), egui::Sense::hover());
        let center = rect.center();
        ui.painter().circle_filled(center, 3.5, color);
        ui.painter().circle_stroke(
            center,
            5.0,
            egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65)),
        );
    }

    /// Marco estándar para tarjetas
    fn card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(Color32::from_rgb(17, 23, 35))
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 62)))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
    }

    /// Marco destacado con resplandor suave para tarjetas hero
    fn hero_card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(Color32::from_rgb(19, 27, 43))
            .stroke(egui::Stroke::new(1.2_f32, Color32::from_rgb(46, 62, 92)))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::symmetric(18.0, 14.0))
    }

    /// Pestaña de navegación tipo 'Pill'
    fn nav_pill(ui: &mut egui::Ui, current: &mut Tab, target: Tab, icon: &str, label: &str) {
        let is_selected = *current == target;
        let (bg, border, text_color) = if is_selected {
            (
                Color32::from_rgb(28, 38, 58),
                Color32::from_rgb(255, 203, 5), // Borde dorado activo
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(16, 21, 31),
                Color32::from_rgb(28, 36, 52),
                Color32::from_rgb(148, 163, 184),
            )
        };

        let title = if icon.is_empty() {
            label.to_string()
        } else {
            format!("{} {}", icon, label)
        };

        let btn = egui::Button::new(
            RichText::new(title)
                .size(12.5)
                .color(text_color)
                .strong(),
        )
        .fill(bg)
        .stroke(egui::Stroke::new(if is_selected { 1.5_f32 } else { 1.0_f32 }, border))
        .rounding(egui::Rounding::same(6.0))
        .min_size(Vec2::new(0.0, 30.0));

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

        // 1. Barra de título personalizada para ventana sin bordes de Windows (sin emojis)
        egui::TopBottomPanel::top("window_titlebar")
            .exact_height(34.0)
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(8, 12, 19))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(24, 32, 48)))
                    .inner_margin(egui::Margin::symmetric(14.0, 5.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Marca e identidad izquierda
                    ui.label(
                        RichText::new("POKÉMON RELOADED")
                            .size(13.0)
                            .color(Color32::from_rgb(255, 203, 5))
                            .strong(),
                    );
                    egui::Frame::none()
                        .fill(Color32::from_rgb(14, 116, 144))
                        .rounding(egui::Rounding::same(4.0))
                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("OPEN GMK 64-BIT")
                                    .size(9.5)
                                    .color(Color32::from_rgb(224, 242, 254))
                                    .strong(),
                            );
                        });

                    // Espacio central arrastrable para mover la ventana
                    let available_w = (ui.available_width() - 74.0).max(0.0);
                    let (_rect, drag_resp) = ui.allocate_exact_size(Vec2::new(available_w, 24.0), egui::Sense::drag());
                    if drag_resp.dragged() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }

                    // Botones de control de ventana a la derecha
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_btn = egui::Button::new(
                            RichText::new("✕").size(12.0).color(Color32::from_rgb(203, 213, 225)).strong(),
                        )
                        .fill(Color32::from_rgb(24, 30, 44))
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                        .rounding(egui::Rounding::same(4.0))
                        .min_size(Vec2::new(28.0, 22.0));

                        if ui.add(close_btn).on_hover_text("Cerrar Launcher").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        let min_btn = egui::Button::new(
                            RichText::new("─").size(12.0).color(Color32::from_rgb(148, 163, 184)).strong(),
                        )
                        .fill(Color32::from_rgb(24, 30, 44))
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 70)))
                        .rounding(egui::Rounding::same(4.0))
                        .min_size(Vec2::new(28.0, 22.0));

                        if ui.add(min_btn).on_hover_text("Minimizar").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });

        // 2. Encabezado de navegación por pestañas estilo gamer
        egui::TopBottomPanel::top("top_header")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(13, 17, 26))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(26, 35, 52)))
                    .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Play, "▶", "Jugar");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Saves, "", "Partidas");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Files, "", "Importador");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Shaders, "", "Shaders & Mods");
                    Self::nav_pill(ui, &mut self.current_tab, Tab::Settings, "", "Ajustes");

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("v0.1.4").size(11.0).color(Color32::from_rgb(100, 116, 139)));
                    });
                });
            });

        // 3. Contenido principal
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(11, 15, 23))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(24, 32, 48)))
                    .inner_margin(egui::Margin::symmetric(18.0, 14.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    // Banner de notificación/estado si existe
                    if let Some((msg, is_error)) = &self.status_message {
                        let bg = if *is_error { Color32::from_rgb(60, 20, 25) } else { Color32::from_rgb(20, 50, 35) };
                        let text_color = if *is_error { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(74, 222, 128) };
                        let border_color = if *is_error { Color32::from_rgb(120, 30, 40) } else { Color32::from_rgb(30, 90, 50) };
                        egui::Frame::none()
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, border_color))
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
            });
    }
}

impl LauncherApp {
    fn render_play_tab(&mut self, ui: &mut egui::Ui) {
        let (game_ok, game_exe) = GameImporter::check_game_folder(&self.config.game_path);
        let runner_found = EngineSupervisor::resolve_runner_path(&self.config.runner_path).is_some();

        // 1. Tarjeta Hero / Estado General del Motor
        Self::hero_card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("ESTADO DEL SISTEMA").size(11.0).color(Color32::from_rgb(255, 203, 5)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if runner_found && game_ok {
                        egui::Frame::none()
                            .fill(Color32::from_rgb(20, 83, 45))
                            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(34, 197, 94)))
                            .rounding(egui::Rounding::same(4.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new("LISTO PARA JUGAR").size(10.0).color(Color32::from_rgb(187, 247, 208)).strong());
                            });
                    } else {
                        egui::Frame::none()
                            .fill(Color32::from_rgb(88, 28, 28))
                            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(239, 68, 68)))
                            .rounding(egui::Rounding::same(4.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new("ACCIÓN REQUERIDA").size(10.0).color(Color32::from_rgb(254, 202, 202)).strong());
                            });
                    }
                });
            });

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let dot_color = if game_ok { Color32::from_rgb(74, 222, 128) } else { Color32::from_rgb(248, 113, 113) };
                Self::draw_status_dot(ui, dot_color);
                ui.label(RichText::new("Archivos del Juego:").strong());
                if game_ok {
                    if let Some(exe) = &game_exe {
                        ui.label(RichText::new(exe.file_name().unwrap_or_default().to_string_lossy()).color(Color32::from_rgb(74, 222, 128)).strong());
                    }
                } else {
                    ui.label(RichText::new("Archivos no detectados").color(Color32::from_rgb(248, 113, 113)).strong());
                    ui.label(RichText::new("(Ve a la pestaña 'Importador' para extraer tu .zip)").size(11.0).color(Color32::GRAY));
                }
            });

            ui.horizontal(|ui| {
                let dot_color = if runner_found { Color32::from_rgb(56, 189, 248) } else { Color32::from_rgb(248, 113, 113) };
                Self::draw_status_dot(ui, dot_color);
                ui.label(RichText::new("Motor OpenGMK x86_64:").strong());
                if runner_found {
                    ui.label(RichText::new("Nativo en Rust (Cleanroom, cero emulación)").color(Color32::from_rgb(56, 189, 248)));
                } else {
                    ui.label(RichText::new("gm8emulator.exe no encontrado en /bin").color(Color32::from_rgb(248, 113, 113)).strong());
                }
            });

            ui.horizontal(|ui| {
                let dot_color = if self.cache.is_validated { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(250, 204, 21) };
                Self::draw_status_dot(ui, dot_color);
                ui.label(RichText::new("Caché de Assets CRC32:").strong());
                if self.cache.is_validated {
                    ui.label(RichText::new(format!("Validada ({} recursos) • Arranque instantáneo", self.cache.asset_count)).color(Color32::from_rgb(148, 163, 184)));
                } else {
                    ui.label(RichText::new("Pendiente de verificación (-S en próximo arranque)").color(Color32::from_rgb(250, 204, 21)));
                }
            });
        });

        ui.add_space(8.0);

        // 2. Ficha de Entrenador (Guardado Activo y Progreso)
        Self::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("FICHA DE GUARDADO (PROGRESO)").strong().size(12.5).color(Color32::from_rgb(203, 213, 225)));
            });
            ui.add_space(6.0);

            if let Some(active_save) = self.saves.iter().max_by_key(|s| s.last_modified) {
                ui.horizontal(|ui| {
                    Self::draw_status_dot(ui, Color32::from_rgb(56, 189, 248));
                    ui.label(
                        RichText::new(format!("Ranura #{}", active_save.slot))
                            .size(13.0)
                            .color(Color32::from_rgb(56, 189, 248))
                            .strong(),
                    );
                    ui.label(format!("•  {} KB", (active_save.file_size + 1023) / 1024));
                    let preview_hash = if active_save.digest_hex.len() >= 12 {
                        &active_save.digest_hex[..12]
                    } else {
                        &active_save.digest_hex
                    };
                    ui.label(RichText::new(format!("•  SHA-256: {}...", preview_hash)).size(11.0).color(Color32::GRAY));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Respaldar Ahora").clicked() {
                            let backups_dir = PathBuf::from("backups");
                            match SaveManager::create_automatic_backup(&active_save.path, &backups_dir) {
                                Ok(p) => {
                                    self.status_message = Some((format!("Backup creado: {:?}", p.file_name().unwrap_or_default()), false));
                                }
                                Err(e) => {
                                    self.status_message = Some((format!("Error en backup: {}", e), true));
                                }
                            }
                        }
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    Self::draw_status_dot(ui, Color32::from_rgb(250, 204, 21));
                    ui.label(RichText::new("Nueva Aventura:").size(12.5).color(Color32::from_rgb(250, 204, 21)).strong());
                    ui.label(RichText::new("Sin partidas previas detectadas. Se protegerá automáticamente al guardar.").color(Color32::from_rgb(148, 163, 184)).size(12.0));
                });
            }
        });

        ui.add_space(8.0);

        // 3. Tarjeta de Rendimiento e Interpolación de FPS
        Self::card_frame().show(ui, |ui| {
            ui.label(RichText::new("PACING Y TASA DE REFRESCO").strong().size(12.5).color(Color32::from_rgb(203, 213, 225)));
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Tasa de Cuadros:").color(Color32::from_rgb(203, 213, 225)).size(12.5));
                let modes = [
                    (FpsMode::Native30, "30 FPS", "Classic"),
                    (FpsMode::Fps60, "60 FPS", "Recomendado"),
                    (FpsMode::Fps120, "120 FPS", "Ultra"),
                    (FpsMode::AutoVsync, "Auto", "VSync"),
                    (FpsMode::Uncapped, "Sin Límite", "Max"),
                ];

                for (mode, label, sub) in modes {
                    let is_active = self.config.fps_mode == mode;
                    let (bg, border, text_color) = if is_active {
                        (Color32::from_rgb(37, 99, 235), Color32::from_rgb(96, 165, 250), Color32::WHITE)
                    } else {
                        (Color32::from_rgb(22, 28, 42), Color32::from_rgb(36, 46, 68), Color32::from_rgb(148, 163, 184))
                    };

                    let btn_text = format!("{} ({})", label, sub);
                    let btn = egui::Button::new(RichText::new(btn_text).size(12.0).color(text_color).strong())
                        .fill(bg)
                        .stroke(egui::Stroke::new(if is_active { 1.5_f32 } else { 1.0_f32 }, border))
                        .rounding(egui::Rounding::same(6.0))
                        .min_size(Vec2::new(0.0, 28.0));

                    if ui.add(btn).clicked() {
                        self.config.fps_mode = mode;
                        let _ = self.config.save();
                    }
                }
            });

            ui.add_space(6.0);
            if ui.checkbox(&mut self.config.show_fps, "Mostrar medidor de FPS en pantalla (-F)").changed() {
                let _ = self.config.save();
            }
        });

        ui.add_space(14.0);

        // 4. Botón Call-to-Action Hero (Play Button)
        let is_running = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);

        let button_text = if is_running {
            "JUEGO EN EJECUCIÓN (SEGUNDO PLANO)"
        } else {
            "▶   INICIAR POKÉMON RELOADED"
        };

        let play_btn = egui::Button::new(
            RichText::new(button_text)
                .size(16.5)
                .color(Color32::WHITE)
                .strong(),
        )
        .min_size(Vec2::new(400.0, 50.0))
        .fill(Color32::from_rgb(225, 29, 72)) // Poké Crimson
        .stroke(egui::Stroke::new(2.0_f32, Color32::from_rgb(255, 203, 5))) // Borde dorado eléctrico
        .rounding(egui::Rounding::same(10.0));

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
                RichText::new("El launcher se oculta automáticamente (0% de CPU/GPU) y reaparece al salir del juego.")
                    .size(11.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
        });

        ui.add_space(10.0);

        // Diagnóstico en caso de cierre o fallo
        if let RunnerStatus::Crashed { exit_code, error_summary } = self.supervisor.status() {
            Self::card_frame().show(ui, |ui| {
                ui.label(RichText::new(format!("El juego se cerró de forma inesperada (Código: {})", exit_code)).color(Color32::from_rgb(248, 113, 113)).strong());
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
            ui.heading("Gestión de Partidas y Copias de Seguridad");
            ui.label(RichText::new("Respaldos atómicos con hash SHA-256 y marca de tiempo.").color(Color32::GRAY));

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Actualizar Lista").clicked() {
                    self.refresh_saves();
                }
                if ui.button("Abrir Carpeta del Juego").clicked() {
                    let _ = std::process::Command::new("explorer").arg(&self.config.game_path).spawn();
                }
                if ui.button("Crear Backup Manual de Todo").clicked() {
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
            for save in &self.saves {
                Self::card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        Self::draw_status_dot(ui, Color32::from_rgb(56, 189, 248));
                        ui.label(RichText::new(format!("Ranura #{}", save.slot)).strong().size(13.5).color(Color32::from_rgb(56, 189, 248)));
                        ui.label(format!("•  {} KB", (save.file_size + 1023) / 1024));
                        let preview = if save.digest_hex.len() >= 12 { &save.digest_hex[..12] } else { &save.digest_hex };
                        ui.label(RichText::new(format!("•  SHA-256: {}...", preview)).size(11.0).color(Color32::GRAY));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Respaldar Ranura").clicked() {
                                let backups_dir = PathBuf::from("backups");
                                match SaveManager::create_automatic_backup(&save.path, &backups_dir) {
                                    Ok(p) => {
                                        self.status_message = Some((format!("Backup creado para ranura #{}: {:?}", save.slot, p.file_name().unwrap_or_default()), false));
                                    }
                                    Err(e) => {
                                        self.status_message = Some((format!("Error: {}", e), true));
                                    }
                                }
                            }
                        });
                    });
                    ui.label(RichText::new(format!("{:?}", save.path)).size(10.5).color(Color32::DARK_GRAY));
                });
                ui.add_space(6.0);
            }
        }
    }

    fn render_files_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.heading("Importador de Archivos y Caché");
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
                    Self::draw_status_dot(ui, Color32::from_rgb(74, 222, 128));
                    ui.label(RichText::new("ZIP en la raíz:").color(Color32::from_rgb(74, 222, 128)).strong());
                    ui.label(RichText::new(zip_file.file_name().unwrap_or_default().to_string_lossy()).size(12.0));
                });
                ui.add_space(4.0);
                if ui.button("Extraer e Instalar este ZIP automáticamente").clicked() {
                    match GameImporter::extract_game_zip(zip_file, &self.config.game_path, &mut self.cache) {
                        Ok(count) => {
                            self.status_message = Some((format!("Instalación completada ({} archivos extraídos)", count), false));
                            self.refresh_saves();
                        }
                        Err(e) => {
                            self.status_message = Some((format!("Error extrayendo ZIP: {}", e), true));
                        }
                    }
                }
                ui.add_space(6.0);
            }

            if ui.button("Seleccionar otro archivo .ZIP del juego...").clicked() {
                if let Some(file_path) = rfd::FileDialog::new()
                    .add_filter("Archivo comprimido", &["zip"])
                    .pick_file()
                {
                    match GameImporter::extract_game_zip(&file_path, &self.config.game_path, &mut self.cache) {
                        Ok(count) => {
                            self.status_message = Some((format!("Extracción completada con éxito ({} archivos extraídos)", count), false));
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
            ui.label(RichText::new("Estado de la Caché CRC32").strong().size(14.0));
            ui.add_space(4.0);
            ui.label(format!("Último hash registrado: {}", if self.cache.last_zip_or_dir_hash.is_empty() { "Ninguno" } else { &self.cache.last_zip_or_dir_hash }));
            ui.label(format!("Archivos verificados: {}", self.cache.asset_count));
            ui.label(format!("Validación previa activa: {}", if self.cache.is_validated { "Sí (Arranque ultra-rápido)" } else { "No" }));

            ui.add_space(6.0);
            if ui.button("Forzar Verificación Completa de Assets (-S)").clicked() {
                self.cache.is_validated = false;
                let _ = self.cache.save();
                self.status_message = Some(("Se programó verificación completa para el próximo inicio".to_string(), false));
            }
        });
    }

    fn render_shaders_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.heading("Filtros Visuales y Shaders Retro (OpenGMK)");
            ui.label(RichText::new("Los shaders se aplican en tiempo real mediante el motor OpenGMK usando la arquitectura de mods.").size(12.0).color(Color32::GRAY));
        });

        ui.add_space(12.0);

        // Tarjeta CRT
        Self::card_frame().show(ui, |ui| {
            ui.checkbox(&mut self.config.crt_enabled, RichText::new("Filtro CRT Retro (Tubo Catódico)").strong().size(14.0));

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
            ui.checkbox(&mut self.config.gb_enabled, RichText::new("Filtro Game Boy Clásico (DMG Monocromo)").strong().size(14.0));
            if self.config.gb_enabled {
                ui.add_space(4.0);
                ui.label(RichText::new("Transforma la paleta de colores del juego a los 4 tonos verdosos originales de Game Boy.").size(12.0).color(Color32::LIGHT_GRAY));
            }
        });

        ui.add_space(16.0);

        if ui.button(RichText::new("Guardar y Aplicar Shaders").size(14.0).strong()).clicked() {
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
            ui.heading("Ajustes del Launcher");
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
            if ui.button("Guardar Configuración").clicked() {
                if let Err(e) = self.config.save() {
                    self.status_message = Some((format!("Error guardando configuración: {}", e), true));
                } else {
                    self.status_message = Some(("Configuración guardada correctamente.".to_string(), false));
                }
            }
        });
    }
}
