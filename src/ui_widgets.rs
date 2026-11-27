use crate::config::ThemePreset;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_titlebar: Color32,
    pub bg_card: Color32,
    pub bg_control: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent_primary: Color32,
    pub accent_secondary: Color32,
    pub accent_green: Color32,
    pub accent_red: Color32,
    pub hero_tl: Color32,
    pub hero_tr: Color32,
    pub hero_bl: Color32,
    pub hero_br: Color32,
}

impl ThemePalette {
    pub fn from_preset(preset: ThemePreset) -> Self {
        match preset {
            ThemePreset::Obsidian => Self {
                bg_window: Color32::from_rgb(12, 15, 22),
                bg_sidebar: Color32::from_rgb(10, 13, 19),
                bg_titlebar: Color32::from_rgb(9, 11, 17),
                bg_card: Color32::from_rgb(18, 23, 34),
                bg_control: Color32::from_rgb(24, 31, 46),
                border_subtle: Color32::from_rgb(33, 42, 60),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(172, 184, 202),
                text_muted: Color32::from_rgb(116, 130, 152),
                accent_primary: Color32::from_rgb(250, 204, 21),
                accent_secondary: Color32::from_rgb(56, 189, 248),
                accent_green: Color32::from_rgb(74, 222, 128),
                accent_red: Color32::from_rgb(248, 113, 113),
                hero_tl: Color32::from_rgb(19, 29, 48),
                hero_tr: Color32::from_rgb(40, 20, 34),
                hero_bl: Color32::from_rgb(15, 22, 36),
                hero_br: Color32::from_rgb(26, 17, 29),
            },
            ThemePreset::PokeCrimson => Self {
                bg_window: Color32::from_rgb(16, 12, 16),
                bg_sidebar: Color32::from_rgb(13, 10, 13),
                bg_titlebar: Color32::from_rgb(11, 8, 12),
                bg_card: Color32::from_rgb(26, 19, 25),
                bg_control: Color32::from_rgb(36, 25, 33),
                border_subtle: Color32::from_rgb(58, 36, 48),
                text_primary: Color32::from_rgb(248, 244, 246),
                text_secondary: Color32::from_rgb(198, 176, 188),
                text_muted: Color32::from_rgb(142, 118, 130),
                accent_primary: Color32::from_rgb(244, 63, 94),
                accent_secondary: Color32::from_rgb(250, 204, 21),
                accent_green: Color32::from_rgb(74, 222, 128),
                accent_red: Color32::from_rgb(251, 113, 133),
                hero_tl: Color32::from_rgb(44, 16, 26),
                hero_tr: Color32::from_rgb(28, 18, 36),
                hero_bl: Color32::from_rgb(30, 14, 20),
                hero_br: Color32::from_rgb(20, 14, 26),
            },
            ThemePreset::HoennEmerald => Self {
                bg_window: Color32::from_rgb(10, 17, 16),
                bg_sidebar: Color32::from_rgb(8, 14, 13),
                bg_titlebar: Color32::from_rgb(7, 12, 11),
                bg_card: Color32::from_rgb(16, 27, 25),
                bg_control: Color32::from_rgb(22, 37, 34),
                border_subtle: Color32::from_rgb(32, 58, 52),
                text_primary: Color32::from_rgb(238, 248, 244),
                text_secondary: Color32::from_rgb(166, 198, 186),
                text_muted: Color32::from_rgb(106, 142, 130),
                accent_primary: Color32::from_rgb(52, 211, 153),
                accent_secondary: Color32::from_rgb(56, 189, 248),
                accent_green: Color32::from_rgb(74, 222, 128),
                accent_red: Color32::from_rgb(248, 113, 113),
                hero_tl: Color32::from_rgb(14, 40, 34),
                hero_tr: Color32::from_rgb(18, 30, 48),
                hero_bl: Color32::from_rgb(12, 28, 25),
                hero_br: Color32::from_rgb(15, 22, 34),
            },
            ThemePreset::GameBoyDmg => Self {
                bg_window: Color32::from_rgb(19, 25, 16),
                bg_sidebar: Color32::from_rgb(15, 20, 13),
                bg_titlebar: Color32::from_rgb(13, 17, 11),
                bg_card: Color32::from_rgb(28, 37, 22),
                bg_control: Color32::from_rgb(37, 50, 29),
                border_subtle: Color32::from_rgb(62, 84, 46),
                text_primary: Color32::from_rgb(218, 234, 178),
                text_secondary: Color32::from_rgb(164, 192, 114),
                text_muted: Color32::from_rgb(112, 138, 76),
                accent_primary: Color32::from_rgb(155, 188, 15),
                accent_secondary: Color32::from_rgb(186, 218, 56),
                accent_green: Color32::from_rgb(155, 188, 15),
                accent_red: Color32::from_rgb(248, 113, 113),
                hero_tl: Color32::from_rgb(36, 52, 24),
                hero_tr: Color32::from_rgb(26, 38, 19),
                hero_bl: Color32::from_rgb(26, 38, 19),
                hero_br: Color32::from_rgb(20, 29, 15),
            },
            ThemePreset::JohtoGold => Self {
                bg_window: Color32::from_rgb(17, 15, 11),
                bg_sidebar: Color32::from_rgb(13, 11, 8),
                bg_titlebar: Color32::from_rgb(11, 9, 7),
                bg_card: Color32::from_rgb(27, 23, 17),
                bg_control: Color32::from_rgb(38, 32, 23),
                border_subtle: Color32::from_rgb(66, 54, 34),
                text_primary: Color32::from_rgb(250, 244, 228),
                text_secondary: Color32::from_rgb(206, 190, 154),
                text_muted: Color32::from_rgb(144, 130, 102),
                accent_primary: Color32::from_rgb(245, 184, 46),
                accent_secondary: Color32::from_rgb(96, 165, 250),
                accent_green: Color32::from_rgb(74, 222, 128),
                accent_red: Color32::from_rgb(248, 113, 113),
                hero_tl: Color32::from_rgb(46, 34, 16),
                hero_tr: Color32::from_rgb(18, 28, 48),
                hero_bl: Color32::from_rgb(28, 22, 13),
                hero_br: Color32::from_rgb(15, 21, 32),
            },
            ThemePreset::SinnohAether => Self {
                bg_window: Color32::from_rgb(10, 15, 24),
                bg_sidebar: Color32::from_rgb(8, 12, 20),
                bg_titlebar: Color32::from_rgb(7, 10, 17),
                bg_card: Color32::from_rgb(16, 24, 38),
                bg_control: Color32::from_rgb(23, 35, 54),
                border_subtle: Color32::from_rgb(38, 56, 86),
                text_primary: Color32::from_rgb(236, 246, 255),
                text_secondary: Color32::from_rgb(164, 192, 222),
                text_muted: Color32::from_rgb(106, 136, 168),
                accent_primary: Color32::from_rgb(34, 211, 238),
                accent_secondary: Color32::from_rgb(129, 140, 248),
                accent_green: Color32::from_rgb(52, 211, 153),
                accent_red: Color32::from_rgb(248, 113, 113),
                hero_tl: Color32::from_rgb(14, 34, 56),
                hero_tr: Color32::from_rgb(30, 24, 58),
                hero_bl: Color32::from_rgb(12, 22, 38),
                hero_br: Color32::from_rgb(20, 18, 40),
            },
            ThemePreset::KalosPrism => Self {
                bg_window: Color32::from_rgb(15, 12, 22),
                bg_sidebar: Color32::from_rgb(12, 9, 18),
                bg_titlebar: Color32::from_rgb(10, 8, 15),
                bg_card: Color32::from_rgb(24, 19, 35),
                bg_control: Color32::from_rgb(34, 27, 50),
                border_subtle: Color32::from_rgb(58, 44, 84),
                text_primary: Color32::from_rgb(246, 240, 255),
                text_secondary: Color32::from_rgb(196, 176, 228),
                text_muted: Color32::from_rgb(138, 118, 170),
                accent_primary: Color32::from_rgb(192, 132, 252),
                accent_secondary: Color32::from_rgb(244, 114, 182),
                accent_green: Color32::from_rgb(74, 222, 128),
                accent_red: Color32::from_rgb(251, 113, 133),
                hero_tl: Color32::from_rgb(38, 20, 62),
                hero_tr: Color32::from_rgb(56, 18, 46),
                hero_bl: Color32::from_rgb(24, 14, 40),
                hero_br: Color32::from_rgb(34, 14, 30),
            },
            ThemePreset::HighContrast => Self {
                bg_window: Color32::from_rgb(6, 8, 12),
                bg_sidebar: Color32::from_rgb(4, 5, 8),
                bg_titlebar: Color32::from_rgb(4, 5, 8),
                bg_card: Color32::from_rgb(14, 18, 26),
                bg_control: Color32::from_rgb(22, 28, 40),
                border_subtle: Color32::from_rgb(72, 88, 116),
                text_primary: Color32::WHITE,
                text_secondary: Color32::from_rgb(214, 224, 238),
                text_muted: Color32::from_rgb(158, 174, 196),
                accent_primary: Color32::from_rgb(255, 215, 0),
                accent_secondary: Color32::from_rgb(56, 210, 255),
                accent_green: Color32::from_rgb(74, 240, 140),
                accent_red: Color32::from_rgb(255, 96, 96),
                hero_tl: Color32::from_rgb(18, 26, 46),
                hero_tr: Color32::from_rgb(44, 16, 32),
                hero_bl: Color32::from_rgb(12, 16, 28),
                hero_br: Color32::from_rgb(26, 12, 22),
            },
        }
    }
}

#[derive(Clone, Copy)]
pub enum WindowControlKind {
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy)]
pub enum SidebarIcon {
    Play,
    Saves,
    Online,
    Import,
    Shaders,
    Controls,
    Settings,
}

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

/// Emblema vectorial Poké-Core interactivo con halo animado y ángulo de rotación opcional al hacer clic.
pub fn draw_poke_emblem(ui: &mut egui::Ui, size: f32, angle_offset: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover().union(Sense::click()));
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.18);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let c = rect.center();
        let r = size * 0.42;

        let glow_alpha = (24.0 + hover_t * 60.0) as u8;
        painter.circle_stroke(
            c,
            r + 2.5 + hover_t * 3.0,
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(250, 204, 21, glow_alpha)),
        );

        let mut top_pts = Vec::with_capacity(18);
        for i in 0..=16 {
            let a = angle_offset + std::f32::consts::PI + (i as f32 / 16.0) * std::f32::consts::PI;
            top_pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
        let top_col = lerp_color(Color32::from_rgb(205, 28, 60), Color32::from_rgb(239, 50, 82), hover_t);
        painter.add(egui::epaint::PathShape::convex_polygon(top_pts, top_col, Stroke::NONE));

        let mut bot_pts = Vec::with_capacity(18);
        for i in 0..=16 {
            let a = angle_offset + (i as f32 / 16.0) * std::f32::consts::PI;
            bot_pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
        let bot_col = lerp_color(Color32::from_rgb(214, 222, 234), Color32::from_rgb(241, 245, 249), hover_t);
        painter.add(egui::epaint::PathShape::convex_polygon(bot_pts, bot_col, Stroke::NONE));

        let band_dx = r * angle_offset.cos();
        let band_dy = r * angle_offset.sin();
        let band_w = (size * 0.09).max(3.0);
        painter.line_segment(
            [Pos2::new(c.x - band_dx, c.y - band_dy), Pos2::new(c.x + band_dx, c.y + band_dy)],
            Stroke::new(band_w, Color32::from_rgb(13, 16, 23)),
        );

        painter.circle_stroke(c, r, Stroke::new(1.5_f32, Color32::from_rgb(28, 35, 50)));

        let core_outer = r * 0.34;
        let core_inner = r * 0.19;
        painter.circle_filled(c, core_outer, Color32::from_rgb(13, 16, 23));
        let core_col = lerp_color(Color32::from_rgb(226, 232, 240), Color32::from_rgb(255, 203, 5), hover_t);
        painter.circle_filled(c, core_inner, core_col);
    }

    resp
}

/// Botón vectorial de ventana (Minimizar / Maximizar / Cerrar).
pub fn window_control_button(
    ui: &mut egui::Ui,
    kind: WindowControlKind,
    is_maximized: bool,
    palette: &ThemePalette,
) -> egui::Response {
    let size = Vec2::new(34.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg_hover = match kind {
            WindowControlKind::Close => palette.accent_red,
            _ => lerp_color(palette.bg_control, palette.border_subtle, 0.45),
        };
        let bg = lerp_color(Color32::TRANSPARENT, bg_hover, hover_t);
        painter.rect_filled(rect, 5.0, bg);

        let fg = lerp_color(palette.text_secondary, Color32::WHITE, hover_t);
        let stroke = Stroke::new(1.4_f32, fg);
        let c = rect.center();

        match kind {
            WindowControlKind::Close => {
                let d = 4.2;
                painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
                painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
            }
            WindowControlKind::Minimize => {
                let w = 4.8;
                painter.line_segment([Pos2::new(c.x - w, c.y + 1.0), Pos2::new(c.x + w, c.y + 1.0)], stroke);
            }
            WindowControlKind::Maximize => {
                if is_maximized {
                    let front = Rect::from_center_size(Pos2::new(c.x - 1.2, c.y + 1.2), Vec2::splat(7.2));
                    let back = Rect::from_center_size(Pos2::new(c.x + 1.2, c.y - 1.2), Vec2::splat(7.2));
                    painter.rect_stroke(back, 1.0, stroke);
                    painter.rect_filled(front, 1.0, lerp_color(palette.bg_window, bg_hover, hover_t));
                    painter.rect_stroke(front, 1.0, stroke);
                } else {
                    let box_rect = Rect::from_center_size(c, Vec2::splat(8.5));
                    painter.rect_stroke(box_rect, 1.0, stroke);
                }
            }
        }
    }

    resp
}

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

fn draw_sidebar_icon(painter: &egui::Painter, center: Pos2, kind: SidebarIcon, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    match kind {
        SidebarIcon::Play => {
            let pts = vec![
                Pos2::new(center.x - 3.5, center.y - 5.0),
                Pos2::new(center.x - 3.5, center.y + 5.0),
                Pos2::new(center.x + 5.0, center.y),
            ];
            painter.add(egui::epaint::PathShape::convex_polygon(pts, color, Stroke::NONE));
        }
        SidebarIcon::Saves => {
            let r = Rect::from_center_size(center, Vec2::new(10.5, 11.0));
            painter.rect_stroke(r, 1.5, stroke);
            painter.line_segment(
                [Pos2::new(r.left() + 2.5, r.top() + 3.5), Pos2::new(r.right() - 2.5, r.top() + 3.5)],
                stroke,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(center.x, r.bottom() - 3.0), Vec2::new(5.0, 3.0)),
                0.5,
                color,
            );
        }
        SidebarIcon::Online => {
            painter.circle_stroke(center, 5.2, stroke);
            painter.line_segment([Pos2::new(center.x - 5.0, center.y), Pos2::new(center.x + 5.0, center.y)], stroke);
            painter.line_segment([Pos2::new(center.x, center.y - 5.0), Pos2::new(center.x, center.y + 5.0)], stroke);
        }
        SidebarIcon::Controls => {
            let r = Rect::from_center_size(center, Vec2::new(12.5, 8.0));
            painter.rect_stroke(r, 3.0, stroke);
            painter.line_segment([Pos2::new(center.x - 4.0, center.y), Pos2::new(center.x - 1.5, center.y)], stroke);
            painter.line_segment([Pos2::new(center.x - 2.75, center.y - 1.25), Pos2::new(center.x - 2.75, center.y + 1.25)], stroke);
            painter.circle_filled(Pos2::new(center.x + 3.0, center.y - 1.0), 1.0, color);
            painter.circle_filled(Pos2::new(center.x + 1.5, center.y + 1.2), 1.0, color);
        }
        SidebarIcon::Import => {
            let r = Rect::from_center_size(Pos2::new(center.x, center.y + 2.0), Vec2::new(11.0, 6.5));
            painter.rect_stroke(r, 1.0, stroke);
            painter.line_segment([Pos2::new(center.x, center.y - 6.0), Pos2::new(center.x, center.y + 1.0)], stroke);
            painter.line_segment([Pos2::new(center.x - 3.0, center.y - 2.0), Pos2::new(center.x, center.y + 1.0)], stroke);
            painter.line_segment([Pos2::new(center.x + 3.0, center.y - 2.0), Pos2::new(center.x, center.y + 1.0)], stroke);
        }
        SidebarIcon::Shaders => {
            let r = Rect::from_center_size(Pos2::new(center.x, center.y - 1.0), Vec2::new(12.0, 8.5));
            painter.rect_stroke(r, 1.5, stroke);
            painter.line_segment([Pos2::new(center.x - 3.5, center.y + 5.2), Pos2::new(center.x + 3.5, center.y + 5.2)], stroke);
            painter.line_segment([Pos2::new(r.left() + 2.0, center.y - 1.0), Pos2::new(r.right() - 2.0, center.y - 1.0)], stroke);
        }
        SidebarIcon::Settings => {
            painter.circle_stroke(center, 4.3, stroke);
            painter.circle_filled(center, 1.6, color);
            for i in 0..4 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dx = 5.8 * a.cos();
                let dy = 5.8 * a.sin();
                painter.line_segment(
                    [Pos2::new(center.x - dx, center.y - dy), Pos2::new(center.x + dx, center.y + dy)],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 140)),
                );
            }
        }
    }
}

/// Elemento de navegación del sidebar con icono vectorial, barra dorada animada y desplazamiento suave al hover.
pub fn sidebar_nav_item(
    ui: &mut egui::Ui,
    active: bool,
    icon: SidebarIcon,
    label: &str,
    subtitle: &str,
    palette: &ThemePalette,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.13);
    let active_t = ui.ctx().animate_bool_with_time(resp.id.with("active"), active, 0.16);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();

        let base_bg = Color32::from_rgba_unmultiplied(palette.bg_control.r(), palette.bg_control.g(), palette.bg_control.b(), 0);
        let hover_bg = palette.bg_card;
        let active_bg = palette.bg_control;
        let bg = lerp_color(lerp_color(base_bg, hover_bg, hover_t), active_bg, active_t);
        painter.rect_filled(rect, 8.0, bg);

        let border_alpha = ((hover_t * 0.4 + active_t * 0.8).min(1.0) * 110.0) as u8;
        if border_alpha > 0 {
            let border_col = lerp_color(
                Color32::from_rgba_unmultiplied(palette.accent_secondary.r(), palette.accent_secondary.g(), palette.accent_secondary.b(), border_alpha),
                Color32::from_rgba_unmultiplied(palette.accent_primary.r(), palette.accent_primary.g(), palette.accent_primary.b(), (border_alpha + 40).min(255)),
                active_t,
            );
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, border_col));
        }

        let bar_h = (hover_t * 10.0).max(active_t * 22.0);
        if bar_h > 1.0 {
            let bar_col = lerp_color(palette.accent_secondary, palette.accent_primary, active_t);
            let bar_rect = Rect::from_center_size(
                Pos2::new(rect.left() + 5.0, rect.center().y),
                Vec2::new(3.0, bar_h),
            );
            painter.rect_filled(bar_rect, 1.5, bar_col);
        }

        let shift_x = active_t.max(hover_t * 0.7) * 3.0;
        let icon_col = lerp_color(palette.text_muted, palette.accent_primary, active_t.max(hover_t * 0.6));
        draw_sidebar_icon(painter, Pos2::new(rect.left() + 20.0 + shift_x, rect.center().y), icon, icon_col);

        let text_x = rect.left() + 34.0 + shift_x;
        let title_col = lerp_color(palette.text_secondary, palette.text_primary, active_t.max(hover_t * 0.85));
        let sub_col = lerp_color(palette.text_muted, palette.text_secondary, active_t.max(hover_t * 0.6));

        painter.text(
            Pos2::new(text_x, rect.center().y - 7.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            title_col,
        );
        painter.text(
            Pos2::new(text_x, rect.center().y + 8.0),
            egui::Align2::LEFT_CENTER,
            subtitle,
            egui::FontId::proportional(10.0),
            sub_col,
        );
    }

    resp
}

/// Interruptor tipo toggle animado.
pub fn animated_toggle(ui: &mut egui::Ui, value: &mut bool, label: &str, hint: Option<&str>, palette: &ThemePalette) -> bool {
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
                Color32::from_rgba_unmultiplied(palette.bg_control.r(), palette.bg_control.g(), palette.bg_control.b(), (hover_t * 140.0) as u8),
            );
        }

        let title_col = lerp_color(palette.text_secondary, palette.text_primary, hover_t.max(on_t * 0.7));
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
                palette.text_muted,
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

        let track_size = Vec2::new(38.0, 20.0);
        let track_rect = Rect::from_center_size(
            Pos2::new(rect.right() - track_size.x * 0.5 - 2.0, rect.center().y),
            track_size,
        );
        let track_col = lerp_color(palette.bg_control, palette.accent_secondary, on_t);
        let border_col = lerp_color(
            palette.border_subtle,
            palette.accent_secondary,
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
fn contrast_on(bg: Color32) -> Color32 {
    let luma = 0.299 * (bg.r() as f32) + 0.587 * (bg.g() as f32) + 0.114 * (bg.b() as f32);
    if luma > 158.0 {
        Color32::from_rgb(16, 20, 28)
    } else {
        Color32::WHITE
    }
}

pub fn animated_play_button(
    ui: &mut egui::Ui,
    enabled: bool,
    is_running: bool,
    label: &str,
    palette: &ThemePalette,
) -> egui::Response {
    let width = ui.available_width();
    let size = Vec2::new(width, 62.0);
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
                Color32::from_rgb(24, 74, 56),
                palette.accent_green,
                Color32::WHITE,
                Color32::from_rgb(187, 247, 208),
            )
        } else if !enabled {
            (
                palette.bg_control,
                palette.bg_control,
                palette.border_subtle,
                palette.border_subtle,
                palette.text_muted,
            )
        } else {
            let base = lerp_color(palette.accent_primary, palette.accent_secondary, 0.22);
            let deep = lerp_color(base, Color32::from_rgb(10, 12, 18), 0.18);
            let bright = lerp_color(base, Color32::WHITE, 0.12);
            (
                deep,
                bright,
                lerp_color(palette.accent_secondary, Color32::WHITE, 0.25),
                palette.accent_secondary,
                contrast_on(base),
            )
        };

        if enabled && hover_t > 0.01 {
            painter.rect_stroke(
                draw_rect.expand(2.0),
                12.0,
                Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(palette.accent_primary.r(), palette.accent_primary.g(), palette.accent_primary.b(), (hover_t * 75.0) as u8)),
            );
        }

        let fill = lerp_color(bg_base, bg_hover, hover_t);
        let border = lerp_color(border_base, border_hover, hover_t);
        painter.rect_filled(draw_rect, 10.0, fill);

        if enabled && !is_running {
            let sheen = Rect::from_min_max(
                Pos2::new(draw_rect.left() + 8.0, draw_rect.top() + 1.5),
                Pos2::new(draw_rect.right() - 8.0, draw_rect.top() + 3.0),
            );
            painter.rect_filled(sheen, 1.0, Color32::from_rgba_unmultiplied(255, 255, 255, (24.0 + hover_t * 28.0) as u8));
        }

        painter.rect_stroke(draw_rect, 10.0, Stroke::new(1.5 + hover_t * 0.5, border));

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

pub fn action_pill_button(ui: &mut egui::Ui, text: &str, active: bool, palette: &ThemePalette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(12.5),
        Color32::WHITE,
    );
    let desired = Vec2::new(galley.size().x + 26.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (bg, border, fg) = if active {
            let base = lerp_color(palette.accent_primary, palette.bg_control, 0.14);
            let hover = lerp_color(palette.accent_primary, Color32::WHITE, 0.12);
            let fill = lerp_color(base, hover, hover_t);
            (
                fill,
                lerp_color(palette.accent_primary, palette.accent_secondary, 0.45),
                contrast_on(fill),
            )
        } else {
            (
                lerp_color(
                    palette.bg_control,
                    lerp_color(palette.bg_card, palette.accent_secondary, 0.14),
                    hover_t,
                ),
                lerp_color(palette.border_subtle, palette.accent_secondary, hover_t * 0.7),
                lerp_color(palette.text_secondary, palette.text_primary, hover_t),
            )
        };
        painter.rect_filled(rect, 8.0, bg);
        painter.rect_stroke(rect, 8.0, Stroke::new(if active { 1.2 } else { 1.0_f32 }, border));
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

pub fn animated_progress_bar(ui: &mut egui::Ui, fraction: f32, caption: &str, palette: &ThemePalette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, palette.bg_control);
        painter.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, palette.border_subtle));
        let fill_w = (rect.width() * fraction.clamp(0.0, 1.0)).max(6.0);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        painter.rect_filled(fill_rect, 6.0, palette.accent_secondary);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            caption,
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );
    }
}

/// Mini monitor interactivo "Antes / Después": arrastra la línea divisoria vertical para comparar Nativo vs Shaders.
pub fn draw_shader_preview_split(
    ui: &mut egui::Ui,
    crt_enabled: bool,
    curvature: f32,
    scanline: f32,
    vignette: f32,
    brightness: f32,
    gb_enabled: bool,
    split_ratio: &mut f32,
    palette: &ThemePalette,
) {
    let width = ui.available_width();
    let (outer_rect, resp) = ui.allocate_exact_size(Vec2::new(width, 134.0), Sense::click_and_drag());

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            *split_ratio = ((pos.x - outer_rect.left()) / outer_rect.width()).clamp(0.1, 0.9);
        }
    }

    if ui.is_rect_visible(outer_rect) {
        let painter = ui.painter();
        let bezel_rounding = if crt_enabled { 12.0 + curvature * 90.0 } else { 8.0 };

        painter.rect_filled(outer_rect, 10.0, palette.bg_titlebar);
        painter.rect_stroke(outer_rect, 10.0, Stroke::new(1.0_f32, palette.border_subtle));

        let screen = outer_rect.shrink2(Vec2::new(10.0, 10.0));
        let split_x = screen.left() + screen.width() * (*split_ratio);

        let draw_scene = |p: &egui::Painter, is_shader_side: bool| {
            let apply_gb = is_shader_side && gb_enabled;
            let apply_crt = is_shader_side && crt_enabled;
            let bright_scale = if is_shader_side && crt_enabled { brightness.clamp(0.6, 1.4) } else { 1.0 };

            let scale_col = |c: Color32| -> Color32 {
                let f = |v: u8| -> u8 { ((v as f32) * bright_scale).clamp(0.0, 255.0) as u8 };
                Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
            };

            let (sky, grass, top_ball, bot_ball, accent) = if apply_gb {
                (
                    Color32::from_rgb(155, 188, 15),
                    Color32::from_rgb(48, 98, 48),
                    Color32::from_rgb(15, 56, 15),
                    Color32::from_rgb(139, 172, 15),
                    Color32::from_rgb(15, 56, 15),
                )
            } else {
                (
                    scale_col(Color32::from_rgb(26, 58, 102)),
                    scale_col(Color32::from_rgb(22, 101, 52)),
                    scale_col(Color32::from_rgb(220, 38, 38)),
                    scale_col(Color32::from_rgb(241, 245, 249)),
                    scale_col(Color32::from_rgb(250, 204, 21)),
                )
            };

            p.rect_filled(screen, bezel_rounding, sky);
            let horizon = Rect::from_min_max(Pos2::new(screen.left(), screen.center().y + 10.0), screen.max);
            p.rect_filled(horizon, bezel_rounding * 0.5, grass);

            let c = Pos2::new(screen.center().x, screen.center().y - 4.0);
            let r = 22.0;
            let mut top_pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let a = std::f32::consts::PI + (i as f32 / 12.0) * std::f32::consts::PI;
                top_pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            p.add(egui::epaint::PathShape::convex_polygon(top_pts, top_ball, Stroke::NONE));

            let mut bot_pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let a = (i as f32 / 12.0) * std::f32::consts::PI;
                bot_pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            p.add(egui::epaint::PathShape::convex_polygon(bot_pts, bot_ball, Stroke::NONE));
            p.rect_filled(Rect::from_center_size(c, Vec2::new(r * 2.0, 3.0)), 0.0, Color32::from_rgb(15, 20, 28));
            p.circle_filled(c, 5.0, accent);

            if apply_crt && scanline > 0.01 {
                let alpha = (scanline.clamp(0.0, 0.9) * 165.0) as u8;
                let line_col = Color32::from_rgba_unmultiplied(0, 0, 0, alpha);
                let mut y = screen.top() + 2.0;
                while y < screen.bottom() - 2.0 {
                    p.line_segment(
                        [Pos2::new(screen.left() + 2.0, y), Pos2::new(screen.right() - 2.0, y)],
                        Stroke::new(1.0_f32, line_col),
                    );
                    y += 4.0;
                }
            }

            if apply_crt && vignette > 0.01 {
                let vig_alpha = (vignette.clamp(0.0, 0.6) * 180.0) as u8;
                p.rect_stroke(
                    screen.shrink(2.0),
                    bezel_rounding,
                    Stroke::new(6.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, vig_alpha)),
                );
            }
        };

        // Lado izquierdo: Nativo sin filtros
        let left_clip = Rect::from_min_max(screen.min, Pos2::new(split_x, screen.bottom()));
        draw_scene(&painter.with_clip_rect(left_clip), false);

        // Lado derecho: Con shaders en vivo
        let right_clip = Rect::from_min_max(Pos2::new(split_x, screen.top()), screen.max);
        draw_scene(&painter.with_clip_rect(right_clip), true);

        painter.rect_stroke(screen, bezel_rounding, Stroke::new(2.0_f32, Color32::from_rgb(20, 26, 38)));

        // Divisor interactivo vertical
        painter.line_segment(
            [Pos2::new(split_x, screen.top()), Pos2::new(split_x, screen.bottom())],
            Stroke::new(1.5_f32, palette.accent_primary),
        );
        painter.circle_filled(Pos2::new(split_x, screen.center().y), 6.5, palette.accent_primary);

        painter.text(
            Pos2::new(screen.left() + 10.0, screen.top() + 12.0),
            egui::Align2::LEFT_CENTER,
            "NATIVO",
            egui::FontId::monospace(10.0),
            Color32::WHITE,
        );
        painter.text(
            Pos2::new(screen.right() - 10.0, screen.top() + 12.0),
            egui::Align2::RIGHT_CENTER,
            "CON SHADERS (ARRASTRA)",
            egui::FontId::monospace(10.0),
            if gb_enabled { Color32::from_rgb(15, 56, 15) } else { palette.accent_primary },
        );
    }
}

pub fn section_kicker(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).size(10.5).color(color).strong());
}

/// Control segmentado tipo cápsula unificada con indicador animado suave.
pub fn segmented_control(
    ui: &mut egui::Ui,
    id_salt: &str,
    options: &[&str],
    selected: usize,
    palette: &ThemePalette,
) -> Option<usize> {
    if options.is_empty() {
        return None;
    }
    let font = egui::FontId::proportional(12.0);
    let widths: Vec<f32> = options
        .iter()
        .map(|s| {
            let tw = ui
                .painter()
                .layout_no_wrap((*s).to_string(), font.clone(), Color32::WHITE)
                .size()
                .x;
            (tw + 22.0).max(56.0)
        })
        .collect();
    let total_w: f32 = widths.iter().sum::<f32>() + 6.0;
    let h = 36.0;
    let (track, _) = ui.allocate_exact_size(Vec2::new(total_w, h), Sense::hover());

    let safe_sel = selected.min(options.len() - 1);
    let mut target_x = track.left() + 3.0;
    for (i, w) in widths.iter().enumerate() {
        if i == safe_sel {
            break;
        }
        target_x += *w;
    }
    let target_w = widths[safe_sel];

    let state_id = egui::Id::new((id_salt, "seg_anim"));
    let (mut cur_x, mut cur_w): (f32, f32) = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or(state_id, (target_x, target_w)));
    if (cur_x - target_x).abs() > 0.5 || (cur_w - target_w).abs() > 0.5 {
        // Si cambió de ancho o posición bruscamente (resize/scroll), saltamos si distancia es enorme.
        if (cur_x - target_x).abs() > track.width() {
            cur_x = target_x;
            cur_w = target_w;
        } else {
            cur_x += (target_x - cur_x) * 0.28;
            cur_w += (target_w - cur_w) * 0.28;
            ui.ctx().request_repaint();
        }
    } else {
        cur_x = target_x;
        cur_w = target_w;
    }
    ui.ctx().data_mut(|d| d.insert_temp(state_id, (cur_x, cur_w)));

    let pill_fill = lerp_color(palette.accent_primary, palette.accent_secondary, 0.20);
    if ui.is_rect_visible(track) {
        let p = ui.painter();
        p.rect_filled(track, 9.0, palette.bg_control);
        p.rect_stroke(track, 9.0, Stroke::new(1.0_f32, palette.border_subtle));

        let pill_rect = Rect::from_min_size(
            Pos2::new(cur_x, track.top() + 3.0),
            Vec2::new(cur_w, h - 6.0),
        );
        p.rect_filled(pill_rect, 7.0, pill_fill);
    }

    let mut clicked = None;
    let mut item_x = track.left() + 3.0;
    let pill_fg = contrast_on(pill_fill);
    for (i, (&opt, &w)) in options.iter().zip(widths.iter()).enumerate() {
        let seg_rect =
            Rect::from_min_size(Pos2::new(item_x, track.top() + 3.0), Vec2::new(w, h - 6.0));
        let resp = ui.interact(seg_rect, ui.make_persistent_id((id_salt, i)), Sense::click());
        if resp.clicked() {
            clicked = Some(i);
        }
        if ui.is_rect_visible(seg_rect) {
            let hover_t = ui.ctx().animate_bool(resp.id, resp.hovered());
            let fg = if i == safe_sel {
                pill_fg
            } else {
                lerp_color(palette.text_secondary, palette.text_primary, hover_t)
            };
            ui.painter().text(
                seg_rect.center(),
                egui::Align2::CENTER_CENTER,
                opt,
                font.clone(),
                fg,
            );
        }
        item_x += w;
    }

    clicked
}

/// Etiqueta compacta translúcida para metadatos (Ubicación, Pokédex, Nivel, Shiny).
pub fn badge_chip(ui: &mut egui::Ui, text: &str, accent: Color32, palette: &ThemePalette) {
    let font = egui::FontId::proportional(10.5);
    let tw = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(tw + 14.0, 20.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = lerp_color(palette.bg_card, accent, 0.16);
        let brd = lerp_color(palette.border_subtle, accent, 0.45);
        let fg = lerp_color(accent, Color32::WHITE, 0.28);
        p.rect_filled(rect, 10.0, bg);
        p.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, brd));
        p.text(rect.center(), egui::Align2::CENTER_CENTER, text, font, fg);
    }
}

/// Indicador compacto al extremo derecho de un ítem del sidebar.
pub fn draw_nav_badge(
    ui: &egui::Ui,
    item_rect: Rect,
    text: Option<&str>,
    color: Color32,
    palette: &ThemePalette,
) {
    if !ui.is_rect_visible(item_rect) {
        return;
    }
    let p = ui.painter();
    if let Some(txt) = text {
        let font = egui::FontId::proportional(9.5);
        let tw = p.layout_no_wrap(txt.to_string(), font.clone(), color).size().x;
        let badge_w = (tw + 10.0).max(18.0);
        let r = Rect::from_center_size(
            Pos2::new(item_rect.right() - badge_w * 0.5 - 8.0, item_rect.center().y),
            Vec2::new(badge_w, 16.0),
        );
        p.rect_filled(r, 8.0, lerp_color(palette.bg_control, color, 0.24));
        p.rect_stroke(
            r,
            8.0,
            Stroke::new(1.0_f32, lerp_color(palette.border_subtle, color, 0.55)),
        );
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            txt,
            font,
            lerp_color(color, Color32::WHITE, 0.25),
        );
    } else {
        let c = Pos2::new(item_rect.right() - 13.0, item_rect.center().y);
        p.circle_filled(
            c,
            5.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 45),
        );
        p.circle_filled(c, 3.0, color);
    }
}
