use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

/// Interpolación lineal suave entre dos colores para transiciones de hover y estado.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp_u8 = |x: u8, y: u8| -> u8 { ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp_u8(a.r(), b.r()),
        lerp_u8(a.g(), b.g()),
        lerp_u8(a.b(), b.b()),
        lerp_u8(a.a(), b.a()),
    )
}

/// Dibuja el emblema vectorial Poké-Core interactivo con halo animado al pasar el cursor.
pub fn draw_poke_emblem(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover().union(Sense::click()));
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.18);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let c = rect.center();
        let r = size * 0.42;

        // Halo exterior sutil animado
        let glow_alpha = (22.0 + hover_t * 50.0) as u8;
        painter.circle_stroke(
            c,
            r + 2.5 + hover_t * 3.0,
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(250, 204, 21, glow_alpha)),
        );

        // Semicírculo superior (Carmesí)
        let mut top_pts = Vec::with_capacity(18);
        for i in 0..=16 {
            let angle = std::f32::consts::PI + (i as f32 / 16.0) * std::f32::consts::PI;
            top_pts.push(Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin()));
        }
        let top_col = lerp_color(Color32::from_rgb(205, 28, 60), Color32::from_rgb(239, 50, 82), hover_t);
        painter.add(egui::epaint::PathShape::convex_polygon(top_pts, top_col, Stroke::NONE));

        // Semicírculo inferior (Slate claro)
        let mut bot_pts = Vec::with_capacity(18);
        for i in 0..=16 {
            let angle = (i as f32 / 16.0) * std::f32::consts::PI;
            bot_pts.push(Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin()));
        }
        let bot_col = lerp_color(Color32::from_rgb(214, 222, 234), Color32::from_rgb(241, 245, 249), hover_t);
        painter.add(egui::epaint::PathShape::convex_polygon(bot_pts, bot_col, Stroke::NONE));

        // Banda central divisoria
        let band_h = (size * 0.09).max(3.0);
        let band_rect = Rect::from_center_size(c, Vec2::new(r * 2.02, band_h));
        painter.rect_filled(band_rect, 0.0, Color32::from_rgb(13, 16, 23));

        // Contorno limpio
        painter.circle_stroke(c, r, Stroke::new(1.5_f32, Color32::from_rgb(28, 35, 50)));

        // Núcleo central interactivo
        let core_outer = r * 0.34;
        let core_inner = r * 0.19;
        painter.circle_filled(c, core_outer, Color32::from_rgb(13, 16, 23));
        let core_col = lerp_color(Color32::from_rgb(226, 232, 240), Color32::from_rgb(255, 203, 5), hover_t);
        painter.circle_filled(c, core_inner, core_col);
    }

    resp
}

/// Botón de control de ventana (Minimizar / Cerrar) dibujado con líneas vectoriales exactas.
pub fn window_control_button(ui: &mut egui::Ui, is_close: bool) -> egui::Response {
    let size = Vec2::new(34.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg_hover = if is_close {
            Color32::from_rgb(220, 38, 38)
        } else {
            Color32::from_rgb(32, 41, 58)
        };
        let bg = lerp_color(Color32::TRANSPARENT, bg_hover, hover_t);
        painter.rect_filled(rect, 5.0, bg);

        let fg = lerp_color(
            Color32::from_rgb(148, 163, 184),
            Color32::WHITE,
            hover_t,
        );
        let stroke = Stroke::new(1.5_f32, fg);
        let c = rect.center();

        if is_close {
            let d = 4.2;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
        } else {
            let w = 4.8;
            painter.line_segment([Pos2::new(c.x - w, c.y + 1.0), Pos2::new(c.x + w, c.y + 1.0)], stroke);
        }
    }

    resp
}

/// Punto indicador circular vectorial con halo suave.
pub fn status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let center = rect.center();
        ui.painter().circle_filled(center, 3.5, color);
        ui.painter().circle_stroke(
            center,
            5.2,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65)),
        );
    }
}

/// Elemento de navegación del sidebar con barra lateral dorada animada y desplazamiento suave al hover.
pub fn sidebar_nav_item(ui: &mut egui::Ui, active: bool, label: &str, subtitle: &str) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.13);
    let active_t = ui.ctx().animate_bool_with_time(resp.id.with("active"), active, 0.16);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();

        // Fondo interpolado
        let base_bg = Color32::from_rgba_unmultiplied(22, 29, 44, 0);
        let hover_bg = Color32::from_rgb(24, 31, 46);
        let active_bg = Color32::from_rgb(29, 39, 58);
        let bg = lerp_color(lerp_color(base_bg, hover_bg, hover_t), active_bg, active_t);
        painter.rect_filled(rect, 8.0, bg);

        // Borde sutil en hover/activo
        let border_alpha = ((hover_t * 0.4 + active_t * 0.8).min(1.0) * 90.0) as u8;
        if border_alpha > 0 {
            let border_col = lerp_color(
                Color32::from_rgba_unmultiplied(56, 189, 248, border_alpha),
                Color32::from_rgba_unmultiplied(255, 203, 5, border_alpha + 40),
                active_t,
            );
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, border_col));
        }

        // Barra indicadora vertical animada en el borde izquierdo
        let bar_h = (hover_t * 10.0).max(active_t * 22.0);
        if bar_h > 1.0 {
            let bar_col = lerp_color(Color32::from_rgb(56, 189, 248), Color32::from_rgb(255, 203, 5), active_t);
            let bar_rect = Rect::from_center_size(
                Pos2::new(rect.left() + 5.0, rect.center().y),
                Vec2::new(3.0, bar_h),
            );
            painter.rect_filled(bar_rect, 1.5, bar_col);
        }

        // Desplazamiento horizontal táctil del texto
        let shift_x = 15.0 + active_t.max(hover_t * 0.7) * 4.0;
        let title_col = lerp_color(Color32::from_rgb(168, 180, 198), Color32::WHITE, active_t.max(hover_t * 0.85));
        let sub_col = lerp_color(Color32::from_rgb(94, 108, 130), Color32::from_rgb(148, 163, 184), active_t.max(hover_t));

        painter.text(
            Pos2::new(rect.left() + shift_x, rect.center().y - 7.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.5),
            title_col,
        );
        painter.text(
            Pos2::new(rect.left() + shift_x, rect.center().y + 8.5),
            egui::Align2::LEFT_CENTER,
            subtitle,
            egui::FontId::proportional(10.5),
            sub_col,
        );
    }

    resp
}

/// Interruptor tipo toggle animado para opciones booleanas (reemplaza checkboxes básicos).
pub fn animated_toggle(ui: &mut egui::Ui, value: &mut bool, label: &str, hint: Option<&str>) -> bool {
    let mut changed = false;
    let width = ui.available_width();
    let height = if hint.is_some() { 38.0 } else { 28.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    if resp.clicked() {
        *value = !*value;
        changed = true;
    }

    let on_t = ui.ctx().animate_bool_with_time(resp.id.with("on"), *value, 0.14);
    let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hover_t > 0.01 {
            painter.rect_filled(
                rect.expand2(Vec2::new(4.0, 2.0)),
                6.0,
                Color32::from_rgba_unmultiplied(30, 41, 59, (hover_t * 110.0) as u8),
            );
        }

        let title_col = lerp_color(Color32::from_rgb(226, 232, 240), Color32::WHITE, hover_t);
        if let Some(hint_txt) = hint {
            painter.text(
                Pos2::new(rect.left(), rect.center().y - 7.0),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(13.0),
                title_col,
            );
            painter.text(
                Pos2::new(rect.left(), rect.center().y + 8.5),
                egui::Align2::LEFT_CENTER,
                hint_txt,
                egui::FontId::proportional(11.0),
                Color32::from_rgb(148, 163, 184),
            );
        } else {
            painter.text(
                Pos2::new(rect.left(), rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(13.0),
                title_col,
            );
        }

        // Pista del interruptor a la derecha
        let track_size = Vec2::new(38.0, 20.0);
        let track_rect = Rect::from_center_size(
            Pos2::new(rect.right() - track_size.x * 0.5 - 2.0, rect.center().y),
            track_size,
        );
        let track_col = lerp_color(Color32::from_rgb(38, 48, 68), Color32::from_rgb(37, 99, 235), on_t);
        let border_col = lerp_color(
            Color32::from_rgb(56, 70, 96),
            Color32::from_rgb(96, 165, 250),
            on_t.max(hover_t * 0.6),
        );
        painter.rect_filled(track_rect, 10.0, track_col);
        painter.rect_stroke(track_rect, 10.0, Stroke::new(1.0_f32, border_col));

        let thumb_x = egui::lerp((track_rect.left() + 10.0)..=(track_rect.right() - 10.0), on_t);
        let thumb_r = 7.0 + hover_t * 0.6;
        painter.circle_filled(Pos2::new(thumb_x, track_rect.center().y), thumb_r, Color32::WHITE);
    }

    changed
}

/// Botón principal de acción con degradado GPU, borde luminoso dorado y triángulo animado.
pub fn animated_play_button(
    ui: &mut egui::Ui,
    enabled: bool,
    is_running: bool,
    label: &str,
) -> egui::Response {
    let width = ui.available_width();
    let size = Vec2::new(width, 52.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let hover_t = if enabled {
        ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14)
    } else {
        0.0
    };
    let press_t = if enabled {
        ui.ctx().animate_bool_with_time(resp.id.with("prs"), resp.is_pointer_button_down_on(), 0.08)
    } else {
        0.0
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let draw_rect = rect.shrink(press_t * 1.5);

        let (bg_base, bg_hover, border_base, border_hover, txt_col) = if is_running {
            (
                Color32::from_rgb(20, 62, 48),
                Color32::from_rgb(20, 62, 48),
                Color32::from_rgb(34, 197, 94),
                Color32::from_rgb(74, 222, 128),
                Color32::from_rgb(187, 247, 208),
            )
        } else if !enabled {
            (
                Color32::from_rgb(27, 34, 48),
                Color32::from_rgb(27, 34, 48),
                Color32::from_rgb(44, 54, 74),
                Color32::from_rgb(44, 54, 74),
                Color32::from_rgb(130, 145, 168),
            )
        } else {
            (
                Color32::from_rgb(190, 22, 58),
                Color32::from_rgb(225, 32, 74),
                Color32::from_rgb(234, 179, 8),
                Color32::from_rgb(255, 220, 70),
                Color32::WHITE,
            )
        };

        // Halo exterior dorado sutil al pasar el mouse
        if enabled && hover_t > 0.01 {
            painter.rect_stroke(
                draw_rect.expand(2.0),
                12.0,
                Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 203, 5, (hover_t * 70.0) as u8)),
            );
        }

        let fill = lerp_color(bg_base, bg_hover, hover_t);
        let border = lerp_color(border_base, border_hover, hover_t);
        painter.rect_filled(draw_rect, 10.0, fill);

        // Brillo superior interior sutil (sin aspecto plástico)
        if enabled && !is_running {
            let sheen = Rect::from_min_max(
                Pos2::new(draw_rect.left() + 8.0, draw_rect.top() + 1.5),
                Pos2::new(draw_rect.right() - 8.0, draw_rect.top() + 3.0),
            );
            painter.rect_filled(sheen, 1.0, Color32::from_rgba_unmultiplied(255, 255, 255, (24.0 + hover_t * 28.0) as u8));
        }

        painter.rect_stroke(draw_rect, 10.0, Stroke::new(1.5 + hover_t * 0.5, border));

        // Texto + triángulo vectorial centrado
        let font_id = egui::FontId::proportional(16.0);
        let galley = painter.layout_no_wrap(label.to_string(), font_id, txt_col);
        let tri_space = if !is_running && enabled { 22.0 } else { 0.0 };
        let total_w = galley.size().x + tri_space;
        let start_x = draw_rect.center().x - total_w * 0.5;

        if !is_running && enabled {
            let tri_x = start_x + hover_t * 3.0;
            let cy = draw_rect.center().y;
            let tri = vec![
                Pos2::new(tri_x, cy - 6.5),
                Pos2::new(tri_x, cy + 6.5),
                Pos2::new(tri_x + 11.0, cy),
            ];
            painter.add(egui::epaint::PathShape::convex_polygon(tri, txt_col, Stroke::NONE));
        }

        painter.galley(
            Pos2::new(start_x + tri_space, draw_rect.center().y - galley.size().y * 0.5),
            galley,
            txt_col,
        );
    }

    resp
}

/// Botón estilizado para tarjetas y acciones secundarias con hover animado.
pub fn action_pill_button(ui: &mut egui::Ui, text: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(12.5),
        Color32::WHITE,
    );
    let desired = Vec2::new(galley.size().x + 22.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (bg, border, fg) = if active {
            (
                lerp_color(Color32::from_rgb(37, 99, 235), Color32::from_rgb(59, 130, 246), hover_t),
                Color32::from_rgb(96, 165, 250),
                Color32::WHITE,
            )
        } else {
            (
                lerp_color(Color32::from_rgb(24, 31, 46), Color32::from_rgb(34, 44, 65), hover_t),
                lerp_color(Color32::from_rgb(42, 54, 78), Color32::from_rgb(56, 189, 248), hover_t),
                lerp_color(Color32::from_rgb(186, 198, 214), Color32::WHITE, hover_t),
            )
        };
        painter.rect_filled(rect, 6.0, bg);
        painter.rect_stroke(rect, 6.0, Stroke::new(if active { 1.3 } else { 1.0_f32 }, border));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(12.5),
            fg,
        );
    }

    resp
}

/// Mini monitor vectorial en tiempo real para visualizar la configuración de Shaders CRT / Game Boy DMG.
pub fn draw_shader_preview(
    ui: &mut egui::Ui,
    crt_enabled: bool,
    curvature: f32,
    scanline: f32,
    gb_enabled: bool,
) {
    let width = ui.available_width();
    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(width, 130.0), Sense::hover());

    if ui.is_rect_visible(outer_rect) {
        let painter = ui.painter();
        let bezel_rounding = if crt_enabled { 12.0 + curvature * 90.0 } else { 8.0 };

        // Marco del monitor
        painter.rect_filled(outer_rect, 10.0, Color32::from_rgb(10, 13, 20));
        painter.rect_stroke(outer_rect, 10.0, Stroke::new(1.0_f32, Color32::from_rgb(32, 42, 62)));

        let screen = outer_rect.shrink2(Vec2::new(10.0, 10.0));
        let (sky, grass, top_ball, bot_ball, accent) = if gb_enabled {
            (
                Color32::from_rgb(155, 188, 15), // DMG lightest
                Color32::from_rgb(48, 98, 48),   // DMG dark olive
                Color32::from_rgb(15, 56, 15),   // DMG darkest
                Color32::from_rgb(139, 172, 15), // DMG mid
                Color32::from_rgb(15, 56, 15),
            )
        } else {
            (
                Color32::from_rgb(24, 54, 96),
                Color32::from_rgb(22, 101, 52),
                Color32::from_rgb(220, 38, 38),
                Color32::from_rgb(241, 245, 249),
                Color32::from_rgb(250, 204, 21),
            )
        };

        // Escena retro esquemática (cielo + pradera + silueta)
        painter.rect_filled(screen, bezel_rounding, sky);
        let horizon = Rect::from_min_max(
            Pos2::new(screen.left(), screen.center().y + 10.0),
            screen.max,
        );
        painter.rect_filled(horizon, bezel_rounding * 0.5, grass);

        // Sol/Emblema
        let c = Pos2::new(screen.center().x, screen.center().y - 4.0);
        let r = 22.0;
        let mut top_pts = Vec::with_capacity(14);
        for i in 0..=12 {
            let a = std::f32::consts::PI + (i as f32 / 12.0) * std::f32::consts::PI;
            top_pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
        painter.add(egui::epaint::PathShape::convex_polygon(top_pts, top_ball, Stroke::NONE));

        let mut bot_pts = Vec::with_capacity(14);
        for i in 0..=12 {
            let a = (i as f32 / 12.0) * std::f32::consts::PI;
            bot_pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
        painter.add(egui::epaint::PathShape::convex_polygon(bot_pts, bot_ball, Stroke::NONE));
        painter.rect_filled(
            Rect::from_center_size(c, Vec2::new(r * 2.0, 3.0)),
            0.0,
            Color32::from_rgb(15, 20, 28),
        );
        painter.circle_filled(c, 5.0, accent);

        // Scanlines CRT en tiempo real
        if crt_enabled && scanline > 0.01 {
            let alpha = (scanline.clamp(0.0, 0.9) * 165.0) as u8;
            let line_col = Color32::from_rgba_unmultiplied(0, 0, 0, alpha);
            let mut y = screen.top() + 2.0;
            while y < screen.bottom() - 2.0 {
                painter.line_segment(
                    [Pos2::new(screen.left() + 2.0, y), Pos2::new(screen.right() - 2.0, y)],
                    Stroke::new(1.0_f32, line_col),
                );
                y += 4.0;
            }
        }

        painter.rect_stroke(screen, bezel_rounding, Stroke::new(2.0_f32, Color32::from_rgb(20, 26, 38)));

        // Etiqueta discreta de modo activo
        let tag = match (crt_enabled, gb_enabled) {
            (true, true) => "PREVIEW: CRT + DMG",
            (true, false) => "PREVIEW: CRT RETRO",
            (false, true) => "PREVIEW: GAME BOY DMG",
            (false, false) => "PREVIEW: NATIVO",
        };
        painter.text(
            Pos2::new(screen.left() + 10.0, screen.top() + 12.0),
            egui::Align2::LEFT_CENTER,
            tag,
            egui::FontId::monospace(10.0),
            if gb_enabled { Color32::from_rgb(15, 56, 15) } else { Color32::from_rgb(226, 232, 240) },
        );
    }
}

/// Dibuja un encabezado compacto de sección en mayúsculas con alto contraste.
pub fn section_kicker(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).size(10.5).color(color).strong());
}
