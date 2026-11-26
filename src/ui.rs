use crate::cache::AssetCache;
use crate::config::{FpsMode, LauncherConfig};
use crate::importer::GameImporter;
use crate::runner::{EngineSupervisor, RunnerEvent, RunnerStatus};
use crate::saves::{SaveFileInfo, SaveManager};
use crate::ui_widgets::{
    action_pill_button, animated_play_button, animated_toggle, draw_poke_emblem, draw_shader_preview,
    section_kicker, sidebar_nav_item, status_dot, window_control_button,
};
use eframe::egui::{self, Color32, Pos2, RichText, Stroke, Vec2};
use std::path::PathBuf;
use std::time::SystemTime;

const BG_WINDOW: Color32 = Color32::from_rgb(12, 15, 22);
const BG_SIDEBAR: Color32 = Color32::from_rgb(10, 13, 19);
const BG_TITLEBAR: Color32 = Color32::from_rgb(9, 11, 17);
const BG_CARD: Color32 = Color32::from_rgb(18, 23, 34);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(32, 41, 58);

const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(168, 180, 198);
const TEXT_MUTED: Color32 = Color32::from_rgb(112, 126, 148);

const ACCENT_GOLD: Color32 = Color32::from_rgb(250, 204, 21);
const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const ACCENT_GREEN: Color32 = Color32::from_rgb(74, 222, 128);
const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);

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
    status_message: Option<(String, bool)>,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        if let Ok(font_bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("segoeui".to_owned(), egui::FontData::from_owned(font_bytes));
            if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                prop.insert(0, "segoeui".to_owned());
            }
        }
        cc.egui_ctx.set_fonts(fonts);

        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(TEXT_PRIMARY);
        visuals.panel_fill = BG_WINDOW;
        visuals.window_fill = BG_CARD;
        visuals.faint_bg_color = Color32::from_rgb(22, 28, 42);
        visuals.extreme_bg_color = Color32::from_rgb(7, 9, 14);

        // Garantiza alto contraste en labels, checkboxes y widgets estándar
        visuals.widgets.noninteractive.bg_fill = BG_CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);

        visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 31, 46);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(42, 54, 78));
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
        visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);

        visuals.widgets.hovered.bg_fill = Color32::from_rgb(34, 44, 65);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, ACCENT_CYAN);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);

        visuals.widgets.active.bg_fill = Color32::from_rgb(42, 56, 84);
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, ACCENT_GOLD);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.active.rounding = egui::Rounding::same(6.0);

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

    fn card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(16.0))
    }

    fn format_relative_time(time: Option<SystemTime>) -> String {
        let Some(t) = time else {
            return "Fecha desconocida".to_string();
        };
        let Ok(elapsed) = SystemTime::now().duration_since(t) else {
            return "Reciente".to_string();
        };
        let secs = elapsed.as_secs();
        if secs < 60 {
            "Hace unos segundos".to_string()
        } else if secs < 3600 {
            format!("Hace {} min", secs / 60)
        } else if secs < 86_400 {
            format!("Hace {} h", secs / 3600)
        } else {
            format!("Hace {} días", secs / 86_400)
        }
    }

    fn launch_game(&mut self) {
        if self.config.auto_backup_saves {
            let backups_dir = PathBuf::from("backups");
            let _ = SaveManager::backup_all_active_saves(&self.config.game_path, &backups_dir);
        }
        let _ = crate::mods_manager::ModsManager::sync_with_config(&self.config);
        match self.supervisor.launch(&self.config) {
            Ok(()) => {
                self.status_message = Some((
                    "Iniciando OpenGMK. El launcher permanecerá en segundo plano hasta que salgas del juego.".to_string(),
                    false,
                ));
            }
            Err(e) => {
                self.status_message = Some((format!("Error al lanzar el motor: {}", e), true));
            }
        }
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        for event in self.supervisor.poll_events() {
            match event {
                RunnerEvent::Started(_) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                RunnerEvent::Exited(..) | RunnerEvent::Crashed(..) => {
                    self.refresh_saves();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }

        if matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting) {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }

        // 1. Barra de título minimalista sin bordes nativos
        egui::TopBottomPanel::top("window_titlebar")
            .exact_height(32.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_TITLEBAR)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 30, 44)))
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("RELOADED").size(11.5).color(ACCENT_GOLD).strong());
                    ui.label(RichText::new("/").size(11.0).color(TEXT_MUTED));
                    ui.label(RichText::new("OPEN GMK x86_64").size(10.5).color(TEXT_MUTED).strong());

                    let drag_w = (ui.available_width() - 78.0).max(0.0);
                    let (_rect, drag_resp) = ui.allocate_exact_size(Vec2::new(drag_w, 24.0), egui::Sense::drag());
                    if drag_resp.dragged() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if window_control_button(ui, true).on_hover_text("Cerrar").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ui.add_space(2.0);
                        if window_control_button(ui, false).on_hover_text("Minimizar").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });

        // 2. Sidebar izquierdo de identidad y navegación
        let runner_found = EngineSupervisor::resolve_runner_path(&self.config.runner_path).is_some();
        egui::SidePanel::left("left_sidebar")
            .exact_width(206.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 30, 44)))
                    .inner_margin(egui::Margin::symmetric(14.0, 16.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_poke_emblem(ui, 40.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("POKÉMON").size(10.5).color(ACCENT_GOLD).strong());
                        ui.label(RichText::new("RELOADED").size(15.5).color(TEXT_PRIMARY).strong());
                        ui.label(RichText::new("Native Client").size(10.5).color(TEXT_MUTED));
                    });
                });

                ui.add_space(18.0);
                section_kicker(ui, "NAVEGACIÓN", TEXT_MUTED);
                ui.add_space(6.0);

                if sidebar_nav_item(ui, self.current_tab == Tab::Play, "Jugar", "Inicio y pacing").clicked() {
                    self.current_tab = Tab::Play;
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Saves, "Partidas", "Copias atómicas").clicked() {
                    self.current_tab = Tab::Saves;
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Files, "Importador", "ZIP y caché CRC32").clicked() {
                    self.current_tab = Tab::Files;
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Shaders, "Shaders & Mods", "CRT y Game Boy").clicked() {
                    self.current_tab = Tab::Shaders;
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Settings, "Ajustes", "Rutas y motor").clicked() {
                    self.current_tab = Tab::Settings;
                }

                // Pie del sidebar con estado vivo del motor
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(15, 19, 28))
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                status_dot(ui, if runner_found { ACCENT_GREEN } else { ACCENT_RED });
                                ui.label(
                                    RichText::new(if runner_found { "OpenGMK listo" } else { "Falta runner" })
                                        .size(11.5)
                                        .color(if runner_found { TEXT_PRIMARY } else { ACCENT_RED })
                                        .strong(),
                                );
                            });
                            ui.label(RichText::new("v0.2.0  •  Windows 64-bit").size(10.0).color(TEXT_MUTED));
                        });
                });
            });

        // 3. Panel central
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_WINDOW)
                    .inner_margin(egui::Margin::symmetric(20.0, 16.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    if let Some((msg, is_error)) = self.status_message.clone() {
                        let (bg, border, fg) = if is_error {
                            (Color32::from_rgb(56, 20, 26), Color32::from_rgb(140, 38, 48), ACCENT_RED)
                        } else {
                            (Color32::from_rgb(18, 46, 36), Color32::from_rgb(34, 108, 72), ACCENT_GREEN)
                        };
                        egui::Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, border))
                            .rounding(egui::Rounding::same(8.0))
                            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(msg).size(12.5).color(fg).strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if action_pill_button(ui, "Ocultar", false).clicked() {
                                            self.status_message = None;
                                        }
                                    });
                                });
                            });
                        ui.add_space(12.0);
                    }

                    match self.current_tab {
                        Tab::Play => self.render_play_tab(ui, runner_found),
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
    fn draw_hero_banner(&mut self, ui: &mut egui::Ui, game_ok: bool, game_exe: &Option<PathBuf>, runner_found: bool) {
        let width = ui.available_width();
        let height = 104.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();

            // Fondo con gradiente GPU suave (azul noche -> carmesí oscuro sutil)
            let mut mesh = egui::Mesh::default();
            let tl = Color32::from_rgb(19, 29, 48);
            let tr = Color32::from_rgb(40, 20, 34);
            let bl = Color32::from_rgb(15, 22, 36);
            let br = Color32::from_rgb(26, 17, 29);

            let idx = mesh.vertices.len() as u32;
            mesh.colored_vertex(rect.left_top(), tl);
            mesh.colored_vertex(rect.right_top(), tr);
            mesh.colored_vertex(rect.right_bottom(), br);
            mesh.colored_vertex(rect.left_bottom(), bl);
            mesh.add_triangle(idx, idx + 1, idx + 2);
            mesh.add_triangle(idx, idx + 2, idx + 3);
            painter.add(egui::Shape::mesh(mesh));

            // Línea de acento superior dorada sutil
            painter.line_segment(
                [Pos2::new(rect.left() + 1.0, rect.top() + 1.0), Pos2::new(rect.right() - 1.0, rect.top() + 1.0)],
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(250, 204, 21, 90)),
            );
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(44, 54, 78)));
        }

        // Contenido superpuesto dentro del rect del Hero
        let inner = rect.shrink2(Vec2::new(18.0, 14.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("EDICIÓN NATIVA CLEANROOM").size(10.5).color(ACCENT_GOLD).strong());
                    ui.add_space(2.0);
                    ui.label(RichText::new("Pokémon Reloaded").size(22.0).color(TEXT_PRIMARY).strong());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        status_dot(ui, if game_ok { ACCENT_GREEN } else { ACCENT_RED });
                        let exe_text = if let Some(exe) = game_exe {
                            exe.file_name().unwrap_or_default().to_string_lossy().to_string()
                        } else {
                            "No se encontró ejecutable en /game".to_string()
                        };
                        ui.label(
                            RichText::new(exe_text)
                                .size(12.0)
                                .color(if game_ok { TEXT_SECONDARY } else { ACCENT_RED }),
                        );
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.add_space(22.0);
                        if !game_ok {
                            if action_pill_button(ui, "Ir a Importar .ZIP", true).clicked() {
                                self.current_tab = Tab::Files;
                            }
                        } else {
                            let ready = game_ok && runner_found;
                            let (badge_bg, badge_border, badge_fg, badge_txt) = if ready {
                                (Color32::from_rgb(18, 62, 42), Color32::from_rgb(34, 197, 94), Color32::from_rgb(187, 247, 208), "LISTO PARA JUGAR")
                            } else {
                                (Color32::from_rgb(68, 22, 26), Color32::from_rgb(239, 68, 68), Color32::from_rgb(254, 202, 202), "FALTA RUNNER")
                            };
                            egui::Frame::none()
                                .fill(badge_bg)
                                .stroke(Stroke::new(1.0_f32, badge_border))
                                .rounding(egui::Rounding::same(6.0))
                                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(badge_txt).size(10.5).color(badge_fg).strong());
                                });
                        }
                    });
                });
            });
        });
    }

    fn render_play_tab(&mut self, ui: &mut egui::Ui, runner_found: bool) {
        let (game_ok, game_exe) = GameImporter::check_game_folder(&self.config.game_path);

        self.draw_hero_banner(ui, game_ok, &game_exe, runner_found);
        ui.add_space(12.0);

        // Fila simétrica de 2 columnas (50% / 50%) con altura fija compacta para dejar el botón Play siempre visible
        let active_save = self.saves.iter().max_by_key(|s| s.last_modified).cloned();
        ui.columns(2, |cols| {
            // Columna Izquierda: Ficha de Entrenador y Caché
            Self::card_frame().show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(192.0);

                section_kicker(ui, "FICHA DE ENTRENADOR", ACCENT_CYAN);
                ui.add_space(8.0);

                if let Some(save) = active_save {
                    ui.horizontal(|ui| {
                        status_dot(ui, ACCENT_CYAN);
                        ui.label(
                            RichText::new(format!("Ranura #{}", save.slot))
                                .size(15.0)
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!("({} KB)", (save.file_size + 1023) / 1024))
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Último guardado: {}", Self::format_relative_time(save.last_modified)))
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                    );
                    let preview_hash = if save.digest_hex.len() >= 12 {
                        &save.digest_hex[..12]
                    } else {
                        &save.digest_hex
                    };
                    ui.label(
                        RichText::new(format!("SHA-256: {}...", preview_hash))
                            .size(11.0)
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if action_pill_button(ui, "Respaldar", false).clicked() {
                            let backups_dir = PathBuf::from("backups");
                            match SaveManager::create_automatic_backup(&save.path, &backups_dir) {
                                Ok(p) => {
                                    self.status_message = Some((
                                        format!("Copia creada: {}", p.file_name().unwrap_or_default().to_string_lossy()),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    self.status_message = Some((format!("Error en respaldo: {}", e), true));
                                }
                            }
                        }
                        if action_pill_button(ui, "Ver todas", false).clicked() {
                            self.current_tab = Tab::Saves;
                        }
                    });
                    ui.add_space(10.0);
                } else {
                    ui.horizontal(|ui| {
                        status_dot(ui, ACCENT_GOLD);
                        ui.label(RichText::new("Nueva aventura").size(14.5).color(TEXT_PRIMARY).strong());
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Aún no hay partidas (.sav) en la carpeta del juego. Al guardar por primera vez se activará el respaldo atómico.")
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                    );
                    ui.add_space(34.0);
                }

                ui.horizontal(|ui| {
                    status_dot(ui, if self.cache.is_validated { ACCENT_GREEN } else { ACCENT_GOLD });
                    let cache_txt = if self.cache.is_validated {
                        format!("Caché CRC32 lista ({} recursos)", self.cache.asset_count)
                    } else {
                        "Caché CRC32: verificación en próximo inicio".to_string()
                    };
                    ui.label(RichText::new(cache_txt).size(11.0).color(TEXT_MUTED));
                });
            });

            // Columna Derecha: Pacing y Shaders Rápidos
            Self::card_frame().show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(192.0);

                section_kicker(ui, "RENDIMIENTO OPEN GMK", ACCENT_GOLD);
                ui.add_space(8.0);

                let row1 = [(FpsMode::Native30, "30 FPS"), (FpsMode::Fps60, "60 FPS (Rec.)"), (FpsMode::Fps120, "120 FPS")];
                ui.horizontal(|ui| {
                    for (mode, label) in row1 {
                        if action_pill_button(ui, label, self.config.fps_mode == mode).clicked() {
                            self.config.fps_mode = mode;
                            let _ = self.config.save();
                        }
                    }
                });
                ui.add_space(4.0);
                let row2 = [(FpsMode::AutoVsync, "Auto VSync"), (FpsMode::Uncapped, "Sin Límite")];
                ui.horizontal(|ui| {
                    for (mode, label) in row2 {
                        if action_pill_button(ui, label, self.config.fps_mode == mode).clicked() {
                            self.config.fps_mode = mode;
                            let _ = self.config.save();
                        }
                    }
                });

                ui.add_space(10.0);
                if animated_toggle(ui, &mut self.config.show_fps, "Mostrar contador FPS (-F)", None) {
                    let _ = self.config.save();
                }

                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    let shader_label = match (self.config.crt_enabled, self.config.gb_enabled) {
                        (true, true) => "Filtros: CRT + DMG",
                        (true, false) => "Filtro: CRT Retro",
                        (false, true) => "Filtro: Game Boy DMG",
                        (false, false) => "Filtros: Desactivados",
                    };
                    ui.label(RichText::new(shader_label).size(11.0).color(TEXT_MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_pill_button(ui, "Configurar", false).clicked() {
                            self.current_tab = Tab::Shaders;
                        }
                    });
                });
            });
        });

        ui.add_space(14.0);

        // Dock inferior de lanzamiento
        let is_running = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);
        let can_launch = !is_running && game_ok && runner_found;
        let btn_label = if is_running {
            "JUEGO EN EJECUCIÓN (SEGUNDO PLANO)"
        } else if !game_ok {
            "IMPORTA EL JUEGO PARA INICIAR"
        } else if !runner_found {
            "FALTA BINARIO OPENGMK EN /BIN"
        } else {
            "INICIAR POKÉMON RELOADED"
        };

        if animated_play_button(ui, can_launch, is_running, btn_label).clicked() && can_launch {
            self.launch_game();
        }

        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Al iniciar, el launcher libera CPU y GPU automáticamente en segundo plano y reaparece al salir.")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        });

        if let RunnerStatus::Crashed { exit_code, error_summary } = self.supervisor.status() {
            ui.add_space(12.0);
            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("El proceso finalizó con código de error {}", exit_code))
                        .color(ACCENT_RED)
                        .strong(),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(80.0).show(ui, |ui| {
                    ui.label(RichText::new(error_summary).monospace().size(11.5).color(TEXT_SECONDARY));
                });
            });
        }
    }

    fn render_saves_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "GESTIÓN DE PARTIDAS", ACCENT_CYAN);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Copias atómicas con verificación SHA-256 y respaldo automático previo a cada sesión.")
                    .size(12.5)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if action_pill_button(ui, "Actualizar lista", false).clicked() {
                    self.refresh_saves();
                }
                if action_pill_button(ui, "Abrir /game", false).clicked() {
                    let _ = std::process::Command::new("explorer").arg(&self.config.game_path).spawn();
                }
                if action_pill_button(ui, "Abrir /backups", false).clicked() {
                    let _ = std::fs::create_dir_all("backups");
                    let _ = std::process::Command::new("explorer").arg("backups").spawn();
                }
                if action_pill_button(ui, "Respaldar todo ahora", true).clicked() {
                    let backups_dir = PathBuf::from("backups");
                    let results = SaveManager::backup_all_active_saves(&self.config.game_path, &backups_dir);
                    let count = results.iter().filter(|r| r.is_ok()).count();
                    self.status_message = Some((format!("Se crearon {} copias de seguridad en /backups.", count), false));
                }
            });

            ui.add_space(10.0);
            if animated_toggle(
                ui,
                &mut self.config.auto_backup_saves,
                "Respaldo automático antes de iniciar",
                Some("Guarda una copia íntegra en /backups cada vez que presionas Iniciar"),
            ) {
                let _ = self.config.save();
            }
        });

        ui.add_space(12.0);

        if self.saves.is_empty() {
            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("No se detectaron archivos .sav en la carpeta del juego configurada.")
                        .size(12.5)
                        .color(TEXT_SECONDARY),
                );
            });
        } else {
            for save in self.saves.clone() {
                Self::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        status_dot(ui, ACCENT_CYAN);
                        ui.label(RichText::new(format!("Ranura #{}", save.slot)).strong().size(14.0).color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!(
                                "•  {} KB  •  {}",
                                (save.file_size + 1023) / 1024,
                                Self::format_relative_time(save.last_modified)
                            ))
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if action_pill_button(ui, "Respaldar ranura", false).clicked() {
                                let backups_dir = PathBuf::from("backups");
                                match SaveManager::create_automatic_backup(&save.path, &backups_dir) {
                                    Ok(p) => {
                                        self.status_message = Some((
                                            format!("Backup creado: {}", p.file_name().unwrap_or_default().to_string_lossy()),
                                            false,
                                        ));
                                    }
                                    Err(e) => {
                                        self.status_message = Some((format!("Error: {}", e), true));
                                    }
                                }
                            }
                        });
                    });
                    ui.add_space(2.0);
                    let preview = if save.digest_hex.len() >= 16 { &save.digest_hex[..16] } else { &save.digest_hex };
                    ui.label(
                        RichText::new(format!("SHA-256: {}...  |  {}", preview, save.path.to_string_lossy()))
                            .size(11.0)
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                });
                ui.add_space(8.0);
            }
        }
    }

    fn render_files_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "IMPORTADOR DE ARCHIVOS", ACCENT_GOLD);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Extrae tu copia oficial de Pokémon Reloaded (.zip) en la carpeta aislada del launcher.")
                    .size(12.5)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(10.0);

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
                    status_dot(ui, ACCENT_GREEN);
                    ui.label(RichText::new("Archivo ZIP detectado en raíz:").color(ACCENT_GREEN).strong());
                    ui.label(
                        RichText::new(zip_file.file_name().unwrap_or_default().to_string_lossy())
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    );
                });
                ui.add_space(6.0);
                if action_pill_button(ui, "Extraer e instalar este ZIP", true).clicked() {
                    match GameImporter::extract_game_zip(zip_file, &self.config.game_path, &mut self.cache) {
                        Ok(count) => {
                            self.status_message = Some((format!("Instalación completada ({} archivos extraídos).", count), false));
                            self.refresh_saves();
                        }
                        Err(e) => {
                            self.status_message = Some((format!("Error extrayendo ZIP: {}", e), true));
                        }
                    }
                }
                ui.add_space(8.0);
            }

            if action_pill_button(ui, "Seleccionar otro archivo .ZIP...", false).clicked() {
                if let Some(file_path) = rfd::FileDialog::new()
                    .add_filter("Archivo comprimido", &["zip"])
                    .pick_file()
                {
                    match GameImporter::extract_game_zip(&file_path, &self.config.game_path, &mut self.cache) {
                        Ok(count) => {
                            self.status_message = Some((format!("Extracción completada ({} archivos extraídos).", count), false));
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
            ui.set_width(ui.available_width());
            section_kicker(ui, "CACHÉ DE INTEGRIDAD CRC32", ACCENT_CYAN);
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Último hash: {}",
                    if self.cache.last_zip_or_dir_hash.is_empty() { "Ninguno" } else { &self.cache.last_zip_or_dir_hash }
                ))
                .size(12.0)
                .monospace()
                .color(TEXT_SECONDARY),
            );
            ui.label(RichText::new(format!("Recursos verificados: {}", self.cache.asset_count)).size(12.5).color(TEXT_SECONDARY));
            ui.label(
                RichText::new(format!(
                    "Arranque rápido activo: {}",
                    if self.cache.is_validated { "Sí" } else { "No" }
                ))
                .size(12.5)
                .color(TEXT_SECONDARY),
            );
            ui.add_space(8.0);
            if action_pill_button(ui, "Forzar verificación completa (-S)", false).clicked() {
                self.cache.is_validated = false;
                let _ = self.cache.save();
                self.status_message = Some(("Verificación completa programada para el próximo arranque.".to_string(), false));
            }
        });
    }

    fn render_shaders_tab(&mut self, ui: &mut egui::Ui) {
        draw_shader_preview(
            ui,
            self.config.crt_enabled,
            self.config.crt_curvature,
            self.config.crt_scanline,
            self.config.gb_enabled,
        );
        ui.add_space(12.0);

        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "FILTRO CRT RETRO", ACCENT_CYAN);
            ui.add_space(4.0);
            animated_toggle(
                ui,
                &mut self.config.crt_enabled,
                "Activar efecto de tubo catódico (CRT)",
                Some("Añade scanlines, curvatura de pantalla y resplandor arcade en tiempo real"),
            );

            if self.config.crt_enabled {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Curvatura:").size(12.5).color(TEXT_SECONDARY));
                    ui.add(egui::Slider::new(&mut self.config.crt_curvature, 0.0..=0.10).step_by(0.005));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Scanlines:").size(12.5).color(TEXT_SECONDARY));
                    ui.add(egui::Slider::new(&mut self.config.crt_scanline, 0.0..=0.80).step_by(0.05));
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Presets:").size(12.5).color(TEXT_MUTED));
                    if action_pill_button(ui, "Sutil", false).clicked() {
                        self.config.crt_curvature = 0.02;
                        self.config.crt_scanline = 0.20;
                    }
                    if action_pill_button(ui, "TV Clásica", false).clicked() {
                        self.config.crt_curvature = 0.04;
                        self.config.crt_scanline = 0.35;
                    }
                    if action_pill_button(ui, "Arcade", false).clicked() {
                        self.config.crt_curvature = 0.07;
                        self.config.crt_scanline = 0.55;
                    }
                });
            }
        });

        ui.add_space(10.0);

        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "PALETA RETRO PORTÁTIL", ACCENT_GREEN);
            ui.add_space(4.0);
            animated_toggle(
                ui,
                &mut self.config.gb_enabled,
                "Filtro Game Boy Clásico (DMG Monocromo)",
                Some("Convierte la imagen a los 4 tonos verde oliva de la portátil original"),
            );
        });

        ui.add_space(12.0);
        if action_pill_button(ui, "Guardar y aplicar shaders", true).clicked() {
            let _ = self.config.save();
            match crate::mods_manager::ModsManager::sync_with_config(&self.config) {
                Ok(_) => {
                    self.status_message = Some(("Shaders sincronizados en game/mods/.".to_string(), false));
                }
                Err(e) => {
                    self.status_message = Some((format!("Error aplicando shaders: {}", e), true));
                }
            }
        }
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "RUTAS Y COMPORTAMIENTO DEL MOTOR", ACCENT_GOLD);
            ui.add_space(10.0);

            ui.label(RichText::new("Carpeta de datos del juego").size(12.0).color(TEXT_SECONDARY));
            ui.horizontal(|ui| {
                let mut str_val = self.config.game_path.to_string_lossy().to_string();
                let edit = egui::TextEdit::singleline(&mut str_val).desired_width(ui.available_width() - 105.0);
                if ui.add(edit).changed() {
                    self.config.game_path = PathBuf::from(str_val);
                }
                if action_pill_button(ui, "Examinar...", false).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.config.game_path = dir;
                        self.refresh_saves();
                    }
                }
            });

            ui.add_space(10.0);
            ui.label(RichText::new("Ejecutable OpenGMK (gm8emulator.exe)").size(12.0).color(TEXT_SECONDARY));
            ui.horizontal(|ui| {
                let mut str_val = self.config.runner_path.to_string_lossy().to_string();
                let edit = egui::TextEdit::singleline(&mut str_val).desired_width(ui.available_width() - 105.0);
                if ui.add(edit).changed() {
                    self.config.runner_path = PathBuf::from(str_val);
                }
                if action_pill_button(ui, "Examinar...", false).clicked() {
                    if let Some(file) = rfd::FileDialog::new().add_filter("Ejecutable", &["exe"]).pick_file() {
                        self.config.runner_path = file;
                    }
                }
            });

            ui.add_space(12.0);
            animated_toggle(
                ui,
                &mut self.config.strict_data_check,
                "Verificación estricta de integridad (-s)",
                Some("Valida todos los recursos antes de arrancar en lugar de usar arranque rápido"),
            );

            ui.add_space(14.0);
            if action_pill_button(ui, "Guardar configuración", true).clicked() {
                if let Err(e) = self.config.save() {
                    self.status_message = Some((format!("Error guardando configuración: {}", e), true));
                } else {
                    self.refresh_saves();
                    self.status_message = Some(("Configuración guardada correctamente.".to_string(), false));
                }
            }
        });
    }
}
