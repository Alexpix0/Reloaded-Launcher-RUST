//! Visor gráfico interactivo de mandos (Xbox Series, PS5 DualSense, PS4, Switch Pro y Genérico)
//! con iluminación en tiempo real vía `gilrs` y reasignación directa en 1 clic.

use crate::config::ControllerModel;
use crate::controls::{ControlBinding, GamepadMonitor};
use crate::ui_widgets::ThemePalette;
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Vec2};
use gilrs::Button;
use std::collections::HashMap;
use std::io::Cursor;

const XBOX_PNG: &[u8] = include_bytes!("../assets/controllers/xbox.png");
const PS5_PNG: &[u8] = include_bytes!("../assets/controllers/ps5.png");
const PS4_PNG: &[u8] = include_bytes!("../assets/controllers/ps4.png");
const SWITCH_PNG: &[u8] = include_bytes!("../assets/controllers/switch.png");
const GENERIC_PNG: &[u8] = include_bytes!("../assets/controllers/generic.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VisualControllerKind {
    Xbox,
    Ps5,
    Ps4,
    SwitchPro,
    Generic,
}

impl VisualControllerKind {
    pub fn label(self) -> &'static str {
        match self {
            VisualControllerKind::Xbox => "Xbox Series X|S",
            VisualControllerKind::Ps5 => "PS5 DualSense",
            VisualControllerKind::Ps4 => "PS4 DualShock",
            VisualControllerKind::SwitchPro => "Nintendo Switch Pro",
            VisualControllerKind::Generic => "Mando Genérico PC",
        }
    }

    fn png_bytes(self) -> &'static [u8] {
        match self {
            VisualControllerKind::Xbox => XBOX_PNG,
            VisualControllerKind::Ps5 => PS5_PNG,
            VisualControllerKind::Ps4 => PS4_PNG,
            VisualControllerKind::SwitchPro => SWITCH_PNG,
            VisualControllerKind::Generic => GENERIC_PNG,
        }
    }
}

pub fn resolve_visual_kind(
    model: ControllerModel,
    monitor: &GamepadMonitor,
    ps4_variant: bool,
) -> VisualControllerKind {
    match model {
        ControllerModel::Xbox => VisualControllerKind::Xbox,
        ControllerModel::PlayStation => {
            if ps4_variant {
                VisualControllerKind::Ps4
            } else {
                VisualControllerKind::Ps5
            }
        }
        ControllerModel::SwitchPro => VisualControllerKind::SwitchPro,
        ControllerModel::Generic => VisualControllerKind::Generic,
        ControllerModel::Auto => {
            let (det, is_ps5) = monitor.detected_model();
            match det {
                ControllerModel::PlayStation => {
                    if is_ps5 {
                        VisualControllerKind::Ps5
                    } else {
                        VisualControllerKind::Ps4
                    }
                }
                ControllerModel::SwitchPro => VisualControllerKind::SwitchPro,
                ControllerModel::Generic => VisualControllerKind::Generic,
                ControllerModel::Xbox | ControllerModel::Auto => VisualControllerKind::Xbox,
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ButtonHotspot {
    button: Button,
    source_vk: Option<u8>,
    tag: &'static str,
    u: f32,
    v: f32,
    radius_w: f32,
}

struct ControllerGeometry {
    hotspots: &'static [ButtonHotspot],
    left_stick: (f32, f32),
    right_stick: (f32, f32),
    lt_bar: (f32, f32),
    rt_bar: (f32, f32),
}

const XBOX_HOTSPOTS: &[ButtonHotspot] = &[
    ButtonHotspot { button: Button::South, source_vk: Some(90), tag: "A", u: 0.747, v: 0.508, radius_w: 0.036 },
    ButtonHotspot { button: Button::East, source_vk: Some(88), tag: "B", u: 0.810, v: 0.415, radius_w: 0.036 },
    ButtonHotspot { button: Button::West, source_vk: Some(67), tag: "X", u: 0.680, v: 0.415, radius_w: 0.036 },
    ButtonHotspot { button: Button::North, source_vk: Some(86), tag: "Y", u: 0.747, v: 0.318, radius_w: 0.036 },
    ButtonHotspot { button: Button::LeftTrigger, source_vk: Some(77), tag: "LB", u: 0.245, v: 0.145, radius_w: 0.044 },
    ButtonHotspot { button: Button::RightTrigger, source_vk: Some(66), tag: "RB", u: 0.755, v: 0.145, radius_w: 0.044 },
    ButtonHotspot { button: Button::LeftTrigger2, source_vk: Some(83), tag: "LT", u: 0.245, v: 0.072, radius_w: 0.040 },
    ButtonHotspot { button: Button::RightTrigger2, source_vk: Some(79), tag: "RT", u: 0.755, v: 0.072, radius_w: 0.040 },
    ButtonHotspot { button: Button::Select, source_vk: Some(13), tag: "Select", u: 0.427, v: 0.422, radius_w: 0.026 },
    ButtonHotspot { button: Button::Start, source_vk: Some(32), tag: "Start", u: 0.573, v: 0.422, radius_w: 0.026 },
    ButtonHotspot { button: Button::Mode, source_vk: None, tag: "Menú", u: 0.500, v: 0.285, radius_w: 0.038 },
    ButtonHotspot { button: Button::LeftThumb, source_vk: Some(69), tag: "L3", u: 0.252, v: 0.415, radius_w: 0.052 },
    ButtonHotspot { button: Button::RightThumb, source_vk: None, tag: "R3", u: 0.628, v: 0.628, radius_w: 0.052 },
    ButtonHotspot { button: Button::DPadUp, source_vk: None, tag: "↑", u: 0.375, v: 0.585, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadDown, source_vk: None, tag: "↓", u: 0.375, v: 0.695, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadLeft, source_vk: None, tag: "←", u: 0.338, v: 0.640, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadRight, source_vk: None, tag: "→", u: 0.412, v: 0.640, radius_w: 0.024 },
];

const PS5_HOTSPOTS: &[ButtonHotspot] = &[
    ButtonHotspot { button: Button::South, source_vk: Some(90), tag: "✕", u: 0.794, v: 0.558, radius_w: 0.035 },
    ButtonHotspot { button: Button::East, source_vk: Some(88), tag: "○", u: 0.862, v: 0.480, radius_w: 0.035 },
    ButtonHotspot { button: Button::West, source_vk: Some(67), tag: "□", u: 0.725, v: 0.480, radius_w: 0.035 },
    ButtonHotspot { button: Button::North, source_vk: Some(86), tag: "△", u: 0.794, v: 0.405, radius_w: 0.035 },
    ButtonHotspot { button: Button::LeftTrigger, source_vk: Some(77), tag: "L1", u: 0.190, v: 0.205, radius_w: 0.044 },
    ButtonHotspot { button: Button::RightTrigger, source_vk: Some(66), tag: "R1", u: 0.810, v: 0.205, radius_w: 0.044 },
    ButtonHotspot { button: Button::LeftTrigger2, source_vk: Some(83), tag: "L2", u: 0.190, v: 0.120, radius_w: 0.038 },
    ButtonHotspot { button: Button::RightTrigger2, source_vk: Some(79), tag: "R2", u: 0.810, v: 0.120, radius_w: 0.038 },
    ButtonHotspot { button: Button::Select, source_vk: Some(13), tag: "Select", u: 0.280, v: 0.355, radius_w: 0.025 },
    ButtonHotspot { button: Button::Start, source_vk: Some(32), tag: "Start", u: 0.720, v: 0.355, radius_w: 0.025 },
    ButtonHotspot { button: Button::Mode, source_vk: None, tag: "PS", u: 0.500, v: 0.610, radius_w: 0.032 },
    ButtonHotspot { button: Button::LeftThumb, source_vk: Some(69), tag: "L3", u: 0.352, v: 0.645, radius_w: 0.052 },
    ButtonHotspot { button: Button::RightThumb, source_vk: None, tag: "R3", u: 0.648, v: 0.645, radius_w: 0.052 },
    ButtonHotspot { button: Button::DPadUp, source_vk: None, tag: "↑", u: 0.188, v: 0.415, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadDown, source_vk: None, tag: "↓", u: 0.188, v: 0.545, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadLeft, source_vk: None, tag: "←", u: 0.140, v: 0.480, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadRight, source_vk: None, tag: "→", u: 0.236, v: 0.480, radius_w: 0.024 },
];

const PS4_HOTSPOTS: &[ButtonHotspot] = &[
    ButtonHotspot { button: Button::South, source_vk: Some(90), tag: "✕", u: 0.792, v: 0.562, radius_w: 0.035 },
    ButtonHotspot { button: Button::East, source_vk: Some(88), tag: "○", u: 0.858, v: 0.478, radius_w: 0.035 },
    ButtonHotspot { button: Button::West, source_vk: Some(67), tag: "□", u: 0.725, v: 0.478, radius_w: 0.035 },
    ButtonHotspot { button: Button::North, source_vk: Some(86), tag: "△", u: 0.792, v: 0.395, radius_w: 0.035 },
    ButtonHotspot { button: Button::LeftTrigger, source_vk: Some(77), tag: "L1", u: 0.208, v: 0.205, radius_w: 0.044 },
    ButtonHotspot { button: Button::RightTrigger, source_vk: Some(66), tag: "R1", u: 0.792, v: 0.205, radius_w: 0.044 },
    ButtonHotspot { button: Button::LeftTrigger2, source_vk: Some(83), tag: "L2", u: 0.208, v: 0.120, radius_w: 0.038 },
    ButtonHotspot { button: Button::RightTrigger2, source_vk: Some(79), tag: "R2", u: 0.792, v: 0.120, radius_w: 0.038 },
    ButtonHotspot { button: Button::Select, source_vk: Some(13), tag: "Share", u: 0.318, v: 0.348, radius_w: 0.025 },
    ButtonHotspot { button: Button::Start, source_vk: Some(32), tag: "Options", u: 0.682, v: 0.348, radius_w: 0.025 },
    ButtonHotspot { button: Button::Mode, source_vk: None, tag: "PS", u: 0.500, v: 0.612, radius_w: 0.032 },
    ButtonHotspot { button: Button::LeftThumb, source_vk: Some(69), tag: "L3", u: 0.355, v: 0.625, radius_w: 0.052 },
    ButtonHotspot { button: Button::RightThumb, source_vk: None, tag: "R3", u: 0.645, v: 0.625, radius_w: 0.052 },
    ButtonHotspot { button: Button::DPadUp, source_vk: None, tag: "↑", u: 0.190, v: 0.422, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadDown, source_vk: None, tag: "↓", u: 0.190, v: 0.558, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadLeft, source_vk: None, tag: "←", u: 0.142, v: 0.490, radius_w: 0.024 },
    ButtonHotspot { button: Button::DPadRight, source_vk: None, tag: "→", u: 0.238, v: 0.490, radius_w: 0.024 },
];

const SWITCH_HOTSPOTS: &[ButtonHotspot] = &[
    ButtonHotspot { button: Button::South, source_vk: Some(90), tag: "B (Abajo)", u: 0.713, v: 0.410, radius_w: 0.034 },
    ButtonHotspot { button: Button::East, source_vk: Some(88), tag: "A (Der.)", u: 0.761, v: 0.322, radius_w: 0.034 },
    ButtonHotspot { button: Button::West, source_vk: Some(67), tag: "Y (Izq.)", u: 0.665, v: 0.322, radius_w: 0.034 },
    ButtonHotspot { button: Button::North, source_vk: Some(86), tag: "X (Arr.)", u: 0.713, v: 0.235, radius_w: 0.034 },
    ButtonHotspot { button: Button::LeftTrigger, source_vk: Some(77), tag: "L", u: 0.268, v: 0.105, radius_w: 0.044 },
    ButtonHotspot { button: Button::RightTrigger, source_vk: Some(66), tag: "R", u: 0.732, v: 0.105, radius_w: 0.044 },
    ButtonHotspot { button: Button::LeftTrigger2, source_vk: Some(83), tag: "ZL", u: 0.268, v: 0.045, radius_w: 0.038 },
    ButtonHotspot { button: Button::RightTrigger2, source_vk: Some(79), tag: "ZR", u: 0.732, v: 0.045, radius_w: 0.038 },
    ButtonHotspot { button: Button::Select, source_vk: Some(13), tag: "-", u: 0.396, v: 0.228, radius_w: 0.024 },
    ButtonHotspot { button: Button::Start, source_vk: Some(32), tag: "+", u: 0.604, v: 0.228, radius_w: 0.024 },
    ButtonHotspot { button: Button::Mode, source_vk: None, tag: "Home", u: 0.558, v: 0.322, radius_w: 0.026 },
    ButtonHotspot { button: Button::LeftThumb, source_vk: Some(69), tag: "L3", u: 0.264, v: 0.320, radius_w: 0.052 },
    ButtonHotspot { button: Button::RightThumb, source_vk: None, tag: "R3", u: 0.608, v: 0.515, radius_w: 0.052 },
    ButtonHotspot { button: Button::DPadUp, source_vk: None, tag: "↑", u: 0.376, v: 0.435, radius_w: 0.023 },
    ButtonHotspot { button: Button::DPadDown, source_vk: None, tag: "↓", u: 0.376, v: 0.555, radius_w: 0.023 },
    ButtonHotspot { button: Button::DPadLeft, source_vk: None, tag: "←", u: 0.338, v: 0.495, radius_w: 0.023 },
    ButtonHotspot { button: Button::DPadRight, source_vk: None, tag: "→", u: 0.414, v: 0.495, radius_w: 0.023 },
];

const GENERIC_HOTSPOTS: &[ButtonHotspot] = &[
    ButtonHotspot { button: Button::South, source_vk: Some(90), tag: "2", u: 0.756, v: 0.481, radius_w: 0.034 },
    ButtonHotspot { button: Button::East, source_vk: Some(88), tag: "3", u: 0.819, v: 0.386, radius_w: 0.034 },
    ButtonHotspot { button: Button::West, source_vk: Some(67), tag: "1", u: 0.694, v: 0.386, radius_w: 0.034 },
    ButtonHotspot { button: Button::North, source_vk: Some(86), tag: "4", u: 0.756, v: 0.290, radius_w: 0.034 },
    ButtonHotspot { button: Button::LeftTrigger, source_vk: Some(77), tag: "LB", u: 0.250, v: 0.115, radius_w: 0.044 },
    ButtonHotspot { button: Button::RightTrigger, source_vk: Some(66), tag: "RB", u: 0.750, v: 0.115, radius_w: 0.044 },
    ButtonHotspot { button: Button::LeftTrigger2, source_vk: Some(83), tag: "LT", u: 0.250, v: 0.050, radius_w: 0.038 },
    ButtonHotspot { button: Button::RightTrigger2, source_vk: Some(79), tag: "RT", u: 0.750, v: 0.050, radius_w: 0.038 },
    ButtonHotspot { button: Button::Select, source_vk: Some(13), tag: "Select", u: 0.416, v: 0.376, radius_w: 0.026 },
    ButtonHotspot { button: Button::Start, source_vk: Some(32), tag: "Start", u: 0.584, v: 0.376, radius_w: 0.026 },
    ButtonHotspot { button: Button::Mode, source_vk: None, tag: "Home", u: 0.500, v: 0.348, radius_w: 0.030 },
    ButtonHotspot { button: Button::LeftThumb, source_vk: Some(69), tag: "L3", u: 0.369, v: 0.600, radius_w: 0.050 },
    ButtonHotspot { button: Button::RightThumb, source_vk: None, tag: "R3", u: 0.631, v: 0.600, radius_w: 0.050 },
    ButtonHotspot { button: Button::DPadUp, source_vk: None, tag: "↑", u: 0.244, v: 0.365, radius_w: 0.023 },
    ButtonHotspot { button: Button::DPadDown, source_vk: None, tag: "↓", u: 0.244, v: 0.473, radius_w: 0.023 },
    ButtonHotspot { button: Button::DPadLeft, source_vk: None, tag: "←", u: 0.206, v: 0.419, radius_w: 0.023 },
    ButtonHotspot { button: Button::DPadRight, source_vk: None, tag: "→", u: 0.282, v: 0.419, radius_w: 0.023 },
];

fn geometry_for(kind: VisualControllerKind) -> ControllerGeometry {
    match kind {
        VisualControllerKind::Xbox => ControllerGeometry {
            hotspots: XBOX_HOTSPOTS,
            left_stick: (0.252, 0.415),
            right_stick: (0.628, 0.628),
            lt_bar: (0.245, 0.050),
            rt_bar: (0.755, 0.050),
        },
        VisualControllerKind::Ps5 => ControllerGeometry {
            hotspots: PS5_HOTSPOTS,
            left_stick: (0.352, 0.645),
            right_stick: (0.648, 0.645),
            lt_bar: (0.190, 0.085),
            rt_bar: (0.810, 0.085),
        },
        VisualControllerKind::Ps4 => ControllerGeometry {
            hotspots: PS4_HOTSPOTS,
            left_stick: (0.355, 0.625),
            right_stick: (0.645, 0.625),
            lt_bar: (0.208, 0.085),
            rt_bar: (0.792, 0.085),
        },
        VisualControllerKind::SwitchPro => ControllerGeometry {
            hotspots: SWITCH_HOTSPOTS,
            left_stick: (0.264, 0.320),
            right_stick: (0.608, 0.515),
            lt_bar: (0.268, 0.035),
            rt_bar: (0.732, 0.035),
        },
        VisualControllerKind::Generic => ControllerGeometry {
            hotspots: GENERIC_HOTSPOTS,
            left_stick: (0.369, 0.600),
            right_stick: (0.631, 0.600),
            lt_bar: (0.250, 0.038),
            rt_bar: (0.750, 0.038),
        },
    }
}

#[derive(Default)]
pub struct GamepadVisualState {
    textures: HashMap<VisualControllerKind, TextureHandle>,
    pub selected_vk: Option<u8>,
    pub ps4_variant: bool,
    pub listening_key: bool,
}

impl GamepadVisualState {
    fn texture(&mut self, ctx: &egui::Context, kind: VisualControllerKind) -> Option<&TextureHandle> {
        if !self.textures.contains_key(&kind) {
            if let Some(img) = decode_embedded_png(kind.png_bytes()) {
                let handle = ctx.load_texture(
                    format!("ctrl_vis_{:?}", kind),
                    img,
                    TextureOptions::LINEAR,
                );
                self.textures.insert(kind, handle);
            }
        }
        self.textures.get(&kind)
    }

    /// Dibuja el mando interactivo, ilumina botones y ejes en vivo y retorna `Some(source_vk)` al hacer clic.
    pub fn draw_interactive(
        &mut self,
        ui: &mut egui::Ui,
        kind: VisualControllerKind,
        monitor: &GamepadMonitor,
        bindings: &[ControlBinding],
        p: &ThemePalette,
    ) {
        let avail_w = ui.available_width().clamp(300.0, 560.0);
        let canvas_h = (avail_w * (420.0 / 640.0)).round();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, canvas_h), egui::Sense::hover());

        // Fondo sutil de cabina para el mando
        if ui.is_rect_visible(rect) {
            ui.painter().rect_filled(rect, 12.0, p.bg_control.gamma_multiply(0.75));
            ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0_f32, p.border_subtle));
        }

        let inner = rect.shrink2(Vec2::new(10.0, 8.0));
        if let Some(tex) = self.texture(ui.ctx(), kind) {
            ui.painter().image(
                tex.id(),
                inner,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        let geom = geometry_for(kind);

        // Barras analógicas superiores para LT / RT (L2 / R2)
        for &(bx, by, val, lbl) in &[
            (geom.lt_bar.0, geom.lt_bar.1, monitor.left_trigger, "L2/LT"),
            (geom.rt_bar.0, geom.rt_bar.1, monitor.right_trigger, "R2/RT"),
        ] {
            let bar_w = inner.width() * 0.13;
            let bar_h = 8.0;
            let bar_r = Rect::from_center_size(
                Pos2::new(inner.left() + inner.width() * bx, inner.top() + inner.height() * by),
                Vec2::new(bar_w, bar_h),
            );
            ui.painter().rect_filled(bar_r, 4.0, Color32::from_rgba_unmultiplied(15, 20, 28, 210));
            ui.painter().rect_stroke(bar_r, 4.0, Stroke::new(1.0_f32, p.border_subtle));
            if val > 0.03 {
                let fill_r = Rect::from_min_size(bar_r.min, Vec2::new(bar_w * val.clamp(0.0, 1.0), bar_h));
                ui.painter().rect_filled(fill_r, 4.0, p.accent_primary);
                ui.painter().text(
                    Pos2::new(bar_r.center().x, bar_r.top() - 7.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("{} {}%", lbl, (val * 100.0).round() as i32),
                    egui::FontId::proportional(9.5),
                    p.accent_primary,
                );
            }
        }

        // Sticks analógicos en vivo (L3 / R3 + desplazamiento XY)
        for &((su, sv), stick_xy, btn) in &[
            (geom.left_stick, monitor.left_stick, Button::LeftThumb),
            (geom.right_stick, monitor.right_stick, Button::RightThumb),
        ] {
            let center = Pos2::new(inner.left() + inner.width() * su, inner.top() + inner.height() * sv);
            let max_r = inner.width() * 0.038;
            let mag = (stick_xy[0] * stick_xy[0] + stick_xy[1] * stick_xy[1]).sqrt();
            let clamped = if mag > 1.0 { [stick_xy[0] / mag, stick_xy[1] / mag] } else { stick_xy };
            let dot = Pos2::new(center.x + clamped[0] * max_r, center.y - clamped[1] * max_r);
            let clicked_stick = monitor.raw_held.contains(&btn);
            if mag > 0.12 || clicked_stick {
                let glow_col = if clicked_stick { p.accent_primary } else { p.accent_secondary };
                ui.painter().circle_filled(dot, 12.0, glow_col.gamma_multiply(0.32));
                ui.painter().line_segment([center, dot], Stroke::new(2.0_f32, glow_col));
                ui.painter().circle_filled(dot, 5.5, glow_col);
                ui.painter().circle_stroke(center, max_r * 1.1, Stroke::new(1.4_f32, glow_col.gamma_multiply(0.65)));
            } else {
                ui.painter().circle_filled(center, 3.0, Color32::from_rgba_unmultiplied(180, 190, 210, 75));
            }
        }

        // Hotspots iluminados e interactivos para cada botón
        for hs in geom.hotspots {
            let pos = Pos2::new(inner.left() + inner.width() * hs.u, inner.top() + inner.height() * hs.v);
            let rad = inner.width() * hs.radius_w;
            let hit_rect = Rect::from_center_size(pos, Vec2::splat((rad * 2.0).max(20.0)));
            let id = ui.make_persistent_id(("ctrl_hs", kind, hs.tag, hs.u.to_bits()));
            let resp = ui.interact(hit_rect, id, if hs.source_vk.is_some() { egui::Sense::click() } else { egui::Sense::hover() });

            let held_digital = monitor.raw_held.contains(&hs.button)
                || match hs.button {
                    Button::DPadLeft => monitor.left_stick[0] < -0.45,
                    Button::DPadRight => monitor.left_stick[0] > 0.45,
                    Button::DPadUp => monitor.left_stick[1] > 0.45,
                    Button::DPadDown => monitor.left_stick[1] < -0.45,
                    _ => false,
                };
            let is_selected = hs.source_vk.is_some() && hs.source_vk == self.selected_vk;
            let assigned_key = hs
                .source_vk
                .and_then(|vk| bindings.iter().find(|b| b.source_vk == vk))
                .map(|b| (b.label, b.target_key.as_str()));

            if resp.clicked() {
                if let Some(vk) = hs.source_vk {
                    self.selected_vk = Some(vk);
                    self.listening_key = true;
                }
            }

            if held_digital {
                ui.painter().circle_filled(pos, rad * 1.65, p.accent_green.gamma_multiply(0.28));
                ui.painter().circle_filled(pos, rad * 1.15, p.accent_green.gamma_multiply(0.55));
                ui.painter().circle_stroke(pos, rad * 1.25, Stroke::new(2.2_f32, Color32::WHITE));
            } else if is_selected {
                ui.painter().circle_filled(pos, rad * 1.35, p.accent_primary.gamma_multiply(0.32));
                ui.painter().circle_stroke(pos, rad * 1.25, Stroke::new(2.2_f32, p.accent_primary));
            } else if resp.hovered() && hs.source_vk.is_some() {
                ui.painter().circle_filled(pos, rad * 1.2, p.accent_secondary.gamma_multiply(0.26));
                ui.painter().circle_stroke(pos, rad * 1.1, Stroke::new(1.5_f32, p.accent_secondary));
            }

            // Etiqueta compacta con la tecla asignada en OpenGMK (ej. "Z", "X", "SPACE")
            if let Some((_, tgt)) = assigned_key {
                if held_digital || is_selected || resp.hovered() {
                    let short = short_key_badge(tgt);
                    let chip_r = Rect::from_center_size(Pos2::new(pos.x, pos.y + rad + 8.0), Vec2::new((short.len() as f32 * 6.5 + 10.0).max(20.0), 15.0));
                    ui.painter().rect_filled(chip_r, 4.0, p.bg_window);
                    ui.painter().rect_stroke(
                        chip_r,
                        4.0,
                        Stroke::new(1.0_f32, if held_digital { p.accent_green } else { p.accent_primary }),
                    );
                    ui.painter().text(
                        chip_r.center(),
                        egui::Align2::CENTER_CENTER,
                        short,
                        egui::FontId::proportional(9.5),
                        Color32::WHITE,
                    );
                }
            }

            if let Some((lbl, tgt)) = assigned_key {
                resp.on_hover_text(format!("{} ({}) → Tecla [{}]\nClic para reasignar", lbl, hs.tag, tgt));
            } else {
                resp.on_hover_text(hs.tag);
            }
        }
    }

    pub fn poll_captured_key(&mut self, ctx: &egui::Context) -> Option<(u8, String)> {
        if !self.listening_key {
            return None;
        }
        let vk = self.selected_vk?;
        let key = capture_pressed_target_key(ctx)?;
        self.listening_key = false;
        Some((vk, key))
    }
}

fn short_key_badge(k: &str) -> &str {
    match k {
        "SPACE" => "SPC",
        "ENTER" => "ENT",
        "ESCAPE" => "ESC",
        "BACKSPACE" => "BSP",
        "RIGHT" => "DER",
        "LEFT" => "IZQ",
        "UP" => "ARR",
        "DOWN" => "ABJ",
        other => other,
    }
}

fn capture_pressed_target_key(ctx: &egui::Context) -> Option<String> {
    let key = capture_any_hotkey_name(ctx)?;
    if crate::controls::VALID_TARGET_KEYS.contains(&key.as_str()) {
        Some(key)
    } else {
        None
    }
}

pub fn capture_any_hotkey_name(ctx: &egui::Context) -> Option<String> {
    use egui::Key;
    const MAP: &[(Key, &str)] = &[
        (Key::F1, "F1"), (Key::F2, "F2"), (Key::F3, "F3"), (Key::F4, "F4"),
        (Key::F5, "F5"), (Key::F6, "F6"), (Key::F7, "F7"), (Key::F8, "F8"),
        (Key::F9, "F9"), (Key::F10, "F10"), (Key::F11, "F11"), (Key::F12, "F12"),
        (Key::A, "A"), (Key::B, "B"), (Key::C, "C"), (Key::D, "D"),
        (Key::E, "E"), (Key::F, "F"), (Key::G, "G"), (Key::H, "H"),
        (Key::I, "I"), (Key::J, "J"), (Key::K, "K"), (Key::L, "L"),
        (Key::M, "M"), (Key::N, "N"), (Key::O, "O"), (Key::P, "P"),
        (Key::Q, "Q"), (Key::R, "R"), (Key::S, "S"), (Key::T, "T"),
        (Key::U, "U"), (Key::V, "V"), (Key::W, "W"), (Key::X, "X"),
        (Key::Y, "Y"), (Key::Z, "Z"),
        (Key::Num0, "0"), (Key::Num1, "1"), (Key::Num2, "2"), (Key::Num3, "3"),
        (Key::Num4, "4"), (Key::Num5, "5"), (Key::Num6, "6"), (Key::Num7, "7"),
        (Key::Num8, "8"), (Key::Num9, "9"),
        (Key::Space, "SPACE"), (Key::Enter, "ENTER"), (Key::Escape, "ESCAPE"),
        (Key::Tab, "TAB"), (Key::Backspace, "BACKSPACE"),
        (Key::Insert, "INSERT"), (Key::Delete, "DELETE"),
        (Key::Home, "HOME"), (Key::End, "END"),
        (Key::PageUp, "PAGEUP"), (Key::PageDown, "PAGEDOWN"),
        (Key::ArrowUp, "UP"), (Key::ArrowDown, "DOWN"),
        (Key::ArrowLeft, "LEFT"), (Key::ArrowRight, "RIGHT"),
    ];
    ctx.input(|i| {
        for &(k, name) in MAP {
            if i.key_pressed(k) {
                return Some(name.to_string());
            }
        }
        None
    })
}

fn decode_embedded_png(bytes: &[u8]) -> Option<ColorImage> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        _ => return None,
    };
    Some(ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &rgba))
}
