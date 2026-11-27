//! Detector en tiempo real de mandos físicos (`gilrs`) y editor de `controls.conf` compatible con OpenGMK.

use crate::config::ControllerModel;
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ControlBinding {
    pub label: &'static str,
    pub pad_hint: &'static str,
    pub source_vk: u8,
    pub default_key: &'static str,
    pub target_key: String,
}

pub const VALID_TARGET_KEYS: &[&str] = &[
    "Z", "X", "C", "V", "A", "S", "D", "W", "B", "M", "O", "E", "Q", "R", "F", "G",
    "SPACE", "ENTER", "ESCAPE", "TAB", "BACKSPACE", "UP", "DOWN", "LEFT", "RIGHT",
];

pub fn default_bindings() -> Vec<ControlBinding> {
    vec![
        ControlBinding { label: "Botón A / Confirmar", pad_hint: "South (A / Cruz)", source_vk: 90, default_key: "Z", target_key: "Z".into() },
        ControlBinding { label: "Botón B / Cancelar", pad_hint: "East (B / Círculo)", source_vk: 88, default_key: "X", target_key: "X".into() },
        ControlBinding { label: "Botón X / Acción 1", pad_hint: "West (X / Cuadrado)", source_vk: 67, default_key: "C", target_key: "C".into() },
        ControlBinding { label: "Botón Y / Acción 2", pad_hint: "North (Y / Triángulo)", source_vk: 86, default_key: "V", target_key: "V".into() },
        ControlBinding { label: "Menú / Pausa", pad_hint: "Start", source_vk: 32, default_key: "SPACE", target_key: "SPACE".into() },
        ControlBinding { label: "Select", pad_hint: "Select / Back", source_vk: 13, default_key: "ENTER", target_key: "ENTER".into() },
        ControlBinding { label: "Gatillo R1 / RB", pad_hint: "R1 / RB", source_vk: 66, default_key: "B", target_key: "B".into() },
        ControlBinding { label: "Gatillo L1 / LB", pad_hint: "L1 / LB", source_vk: 77, default_key: "M", target_key: "M".into() },
        ControlBinding { label: "Gatillo R2 / RT", pad_hint: "R2 / RT", source_vk: 79, default_key: "O", target_key: "O".into() },
        ControlBinding { label: "Gatillo L2 / LT", pad_hint: "L2 / LT", source_vk: 83, default_key: "S", target_key: "S".into() },
        ControlBinding { label: "Stick Izq. Clic", pad_hint: "L3", source_vk: 69, default_key: "E", target_key: "E".into() },
    ]
}

pub fn controls_conf_path(game_path: &Path) -> PathBuf {
    let dir = if game_path.is_file() {
        game_path.parent().unwrap_or(Path::new("game"))
    } else {
        game_path
    };
    dir.join("controls.conf")
}

pub fn load_bindings(game_path: &Path) -> Vec<ControlBinding> {
    let mut bindings = default_bindings();
    let path = controls_conf_path(game_path);
    let Ok(text) = fs::read_to_string(path) else {
        return bindings;
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((code_str, key_str)) = trimmed.split_once('=') else {
            continue;
        };
        let Ok(code) = code_str.trim().parse::<u8>() else {
            continue;
        };
        if let Some(b) = bindings.iter_mut().find(|b| b.source_vk == code) {
            let val = key_str.trim().to_ascii_uppercase();
            if !val.is_empty() {
                b.target_key = val;
            }
        }
    }

    bindings
}

pub fn save_bindings(game_path: &Path, bindings: &[ControlBinding]) -> std::io::Result<PathBuf> {
    let path = controls_conf_path(game_path);
    let mut lines = vec![
        "# Reasignacion de controles para OpenGMK (generado por Reloaded Launcher)".to_string(),
    ];
    for b in bindings {
        let key = b.target_key.trim().to_ascii_uppercase();
        if !key.is_empty() && key != b.default_key {
            lines.push(format!("{}={}", b.source_vk, key));
        }
    }
    crate::saves::atomic_write_file(&path, (lines.join("\n") + "\n").as_bytes())?;
    Ok(path)
}

#[derive(Debug, Clone)]
pub struct ConnectedPadInfo {
    pub name: String,
}

pub fn normalize_trigger_value(raw: f32, is_signed_range: &mut bool) -> f32 {
    if raw < -0.05 {
        *is_signed_range = true;
    }
    if *is_signed_range {
        ((raw + 1.0) * 0.5).clamp(0.0, 1.0)
    } else {
        raw.clamp(0.0, 1.0)
    }
}

pub struct GamepadMonitor {
    gilrs: Option<Gilrs>,
    pub pads: Vec<ConnectedPadInfo>,
    pub selected_pad_idx: usize,
    pad_ids: Vec<GamepadId>,
    signed_trigger_axes: HashMap<(usize, u8), bool>,
    pub held_buttons: HashSet<String>,
    pub raw_held: HashSet<Button>,
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub last_event_label: Option<String>,
}

impl GamepadMonitor {
    pub fn new() -> Self {
        let mut monitor = Self {
            gilrs: Gilrs::new().ok(),
            pads: Vec::new(),
            selected_pad_idx: 0,
            pad_ids: Vec::new(),
            signed_trigger_axes: HashMap::new(),
            held_buttons: HashSet::new(),
            raw_held: HashSet::new(),
            left_stick: [0.0, 0.0],
            right_stick: [0.0, 0.0],
            left_trigger: 0.0,
            right_trigger: 0.0,
            last_event_label: None,
        };
        monitor.refresh_pads();
        monitor
    }

    pub fn detected_model(&self) -> (ControllerModel, bool) {
        let Some(first) = self
            .pads
            .get(self.selected_pad_idx)
            .or_else(|| self.pads.first())
        else {
            return (ControllerModel::Xbox, false);
        };
        let n = first.name.to_ascii_lowercase();
        if n.contains("dualsense") || n.contains("ps5") {
            (ControllerModel::PlayStation, true)
        } else if n.contains("dualshock") || n.contains("ps4") || n.contains("sony") || n.contains("playstation") {
            (ControllerModel::PlayStation, false)
        } else if n.contains("switch") || n.contains("nintendo") || n.contains("joy-con") {
            (ControllerModel::SwitchPro, false)
        } else if n.contains("xbox") || n.contains("xinput") || n.contains("microsoft") {
            (ControllerModel::Xbox, false)
        } else {
            (ControllerModel::Generic, false)
        }
    }

    pub fn refresh_pads(&mut self) {
        Self::sync_pads_from(
            self.gilrs.as_ref(),
            &mut self.pads,
            &mut self.pad_ids,
            &mut self.selected_pad_idx,
        );
    }

    fn sync_pads_from(
        gilrs: Option<&Gilrs>,
        pads: &mut Vec<ConnectedPadInfo>,
        pad_ids: &mut Vec<GamepadId>,
        selected_pad_idx: &mut usize,
    ) {
        pads.clear();
        pad_ids.clear();
        let Some(g) = gilrs else {
            *selected_pad_idx = 0;
            return;
        };
        for (id, pad) in g.gamepads() {
            if pad.is_connected() {
                pad_ids.push(id);
                pads.push(ConnectedPadInfo {
                    name: pad.name().to_string(),
                });
            }
        }
        if *selected_pad_idx >= pads.len() {
            *selected_pad_idx = 0;
        }
    }

    pub fn select_pad(&mut self, idx: usize) {
        if idx < self.pads.len() && idx != self.selected_pad_idx {
            self.selected_pad_idx = idx;
            self.held_buttons.clear();
            self.raw_held.clear();
            self.left_stick = [0.0, 0.0];
            self.right_stick = [0.0, 0.0];
            self.left_trigger = 0.0;
            self.right_trigger = 0.0;
        }
    }

    /// Lee eventos en vivo para el visor iluminado del mando en Controles; retorna `true` si hubo actividad.
    pub fn poll_live(&mut self) -> bool {
        let Some(g) = self.gilrs.as_mut() else {
            return false;
        };
        let mut active_id = self
            .pad_ids
            .get(self.selected_pad_idx)
            .copied()
            .or_else(|| g.gamepads().find(|(_, p)| p.is_connected()).map(|(id, _)| id));

        let mut changed = false;
        while let Some(ev) = g.next_event() {
            let match_pad = active_id.map_or(true, |aid| ev.id == aid);
            match ev.event {
                EventType::ButtonPressed(btn, _) if match_pad => {
                    let name = format_button(btn);
                    self.held_buttons.insert(name.clone());
                    self.raw_held.insert(btn);
                    self.last_event_label = Some(format!("Pulsado: {}", name));
                    changed = true;
                }
                EventType::ButtonReleased(btn, _) if match_pad => {
                    let name = format_button(btn);
                    self.held_buttons.remove(&name);
                    self.raw_held.remove(&btn);
                    changed = true;
                }
                EventType::AxisChanged(_, _, _) if match_pad => {
                    changed = true;
                }
                EventType::Connected | EventType::Disconnected => {
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            Self::sync_pads_from(
                Some(&*g),
                &mut self.pads,
                &mut self.pad_ids,
                &mut self.selected_pad_idx,
            );
            active_id = self.pad_ids.get(self.selected_pad_idx).copied();
        }
        if let Some(id) = active_id {
            let pad = g.gamepad(id);
            let id_num: usize = id.into();
            self.left_stick = [
                pad.value(Axis::LeftStickX),
                pad.value(Axis::LeftStickY),
            ];
            self.right_stick = [
                pad.value(Axis::RightStickX),
                pad.value(Axis::RightStickY),
            ];
            let lt_axis = pad
                .axis_data(Axis::LeftZ)
                .map(|d| {
                    let entry = self.signed_trigger_axes.entry((id_num, 0)).or_insert(false);
                    normalize_trigger_value(d.value(), entry)
                })
                .unwrap_or(0.0);
            let rt_axis = pad
                .axis_data(Axis::RightZ)
                .map(|d| {
                    let entry = self.signed_trigger_axes.entry((id_num, 1)).or_insert(false);
                    normalize_trigger_value(d.value(), entry)
                })
                .unwrap_or(0.0);
            self.left_trigger = if pad.is_pressed(Button::LeftTrigger2) {
                1.0
            } else {
                lt_axis
            };
            self.right_trigger = if pad.is_pressed(Button::RightTrigger2) {
                1.0
            } else {
                rt_axis
            };
        } else {
            self.left_stick = [0.0, 0.0];
            self.right_stick = [0.0, 0.0];
            self.left_trigger = 0.0;
            self.right_trigger = 0.0;
        }
        changed
    }
}

fn format_button(btn: Button) -> String {
    match btn {
        Button::South => "A / South (Z)".into(),
        Button::East => "B / East (X)".into(),
        Button::West => "X / West (C)".into(),
        Button::North => "Y / North (V)".into(),
        Button::Start => "Start (Space)".into(),
        Button::Select => "Select (Enter)".into(),
        Button::RightTrigger => "R1 / RB (B)".into(),
        Button::LeftTrigger => "L1 / LB (M)".into(),
        Button::RightTrigger2 => "R2 / RT (O)".into(),
        Button::LeftTrigger2 => "L2 / LT (S)".into(),
        Button::LeftThumb => "L3 (E)".into(),
        Button::DPadUp => "D-Pad Arriba".into(),
        Button::DPadDown => "D-Pad Abajo".into(),
        Button::DPadLeft => "D-Pad Izquierda".into(),
        Button::DPadRight => "D-Pad Derecha".into(),
        other => format!("{:?}", other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_conf_round_trip() {
        let dir = std::env::temp_dir().join("reloaded_controls_test");
        fs::create_dir_all(&dir).unwrap();
        let mut list = default_bindings();
        list[0].target_key = "A".to_string();
        let saved = save_bindings(&dir, &list).unwrap();
        assert!(saved.is_file());

        let loaded = load_bindings(&dir);
        assert_eq!(loaded[0].target_key, "A");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn trigger_normalization_calibrates_unipolar_and_bipolar_axes() {
        let mut signed_unipolar = false;
        assert_eq!(normalize_trigger_value(0.0, &mut signed_unipolar), 0.0);
        assert!(!signed_unipolar);
        assert!((normalize_trigger_value(0.75, &mut signed_unipolar) - 0.75).abs() < 1e-5);

        let mut signed_bipolar = false;
        assert_eq!(normalize_trigger_value(-1.0, &mut signed_bipolar), 0.0);
        assert!(signed_bipolar);
        assert!((normalize_trigger_value(0.0, &mut signed_bipolar) - 0.5).abs() < 1e-5);
        assert_eq!(normalize_trigger_value(1.0, &mut signed_bipolar), 1.0);
    }
}

