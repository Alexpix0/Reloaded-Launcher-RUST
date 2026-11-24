#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cache;
mod config;
mod importer;
mod mods_manager;
mod runner;
mod saves;
mod ui;

use eframe::egui::Vec2;
use ui::LauncherApp;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(Vec2::new(760.0, 560.0))
            .with_min_inner_size(Vec2::new(640.0, 480.0))
            .with_title("Reloaded Launcher - OpenGMK (Windows 64-bit)"),
        ..Default::default()
    };

    eframe::run_native(
        "reloaded_launcher",
        native_options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    )
}
