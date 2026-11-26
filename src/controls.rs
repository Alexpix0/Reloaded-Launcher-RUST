//! Detector en tiempo real de mandos físicos (`gilrs`) y editor de `controls.conf` compatible con OpenGMK.

use gilrs::{Button, EventType, Gilrs};
use std::collections::HashSet;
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

pub struct GamepadMonitor {
    gilrs: Option<Gilrs>,
    pub pads: Vec<ConnectedPadInfo>,
    pub held_buttons: HashSet<String>,
    pub last_event_label: Option<String>,
}

impl GamepadMonitor {
    pub fn new() -> Self {
        let mut monitor = Self {
            gilrs: Gilrs::new().ok(),
            pads: Vec::new(),
            held_buttons: HashSet::new(),
            last_event_label: None,
        };
        monitor.refresh_pads();
        monitor
    }

    pub fn refresh_pads(&mut self) {
        self.pads.clear();
        let Some(g) = &self.gilrs else {
            return;
        };
        for (_id, pad) in g.gamepads() {
            if pad.is_connected() {
                self.pads.push(ConnectedPadInfo {
                    name: pad.name().to_string(),
                });
            }
        }
    }

    /// Lee eventos en vivo para probar el mando desde Ajustes; retorna `true` si hubo actividad.
    pub fn poll_live(&mut self) -> bool {
        let Some(g) = self.gilrs.as_mut() else {
            return false;
        };
        let mut changed = false;
        while let Some(ev) = g.next_event() {
            match ev.event {
                EventType::ButtonPressed(btn, _) => {
                    let name = format_button(btn);
                    self.held_buttons.insert(name.clone());
                    self.last_event_label = Some(format!("Pulsado: {}", name));
                    changed = true;
                }
                EventType::ButtonReleased(btn, _) => {
                    let name = format_button(btn);
                    self.held_buttons.remove(&name);
                    changed = true;
                }
                EventType::Connected | EventType::Disconnected => {
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            self.refresh_pads();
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
}

