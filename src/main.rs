#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cache;
mod config;
mod importer;
mod mods_manager;
mod runner;
mod saves;
mod ui;
mod ui_widgets;

use eframe::egui::Vec2;
use ui::LauncherApp;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_inner_size(Vec2::new(880.0, 580.0))
            .with_min_inner_size(Vec2::new(800.0, 540.0))
            .with_resizable(true)
            .with_title("Pokémon Reloaded Launcher (OpenGMK 64-bit)"),
        ..Default::default()
    };

    eframe::run_native(
        "reloaded_launcher",
        native_options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    )
}
