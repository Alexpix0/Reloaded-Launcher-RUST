#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_icon;
mod cache;
mod config;
mod controls;
mod importer;
mod lan_server;
mod mods_manager;
mod online_diag;
mod online_sync;
mod pkmn_sprites;
mod runner;
mod saves;
mod stats;
mod trainer_card;
mod type_chart;
mod ui;
mod ui_widgets;
mod updater;
mod win_icon;
mod win_opt;
mod win_tray;

use config::LauncherConfig;
use eframe::egui::Vec2;
use runner::EngineSupervisor;
use saves::SaveManager;
use stats::{append_audit_log, LauncherStats};
use std::time::Instant;
use ui::LauncherApp;

fn run_direct_play_mode() -> i32 {
    let config = LauncherConfig::load();
    let mut stats = LauncherStats::load();

    if config.auto_backup_saves {
        let _ = SaveManager::backup_all_active_saves(&config.game_path, &config.backups_dir);
        let _ = SaveManager::prune_old_backups(
            &config.backups_dir,
            config.backup_retention_limit,
            &stats.pinned_backups,
        );
    }
    let _ = mods_manager::ModsManager::sync_with_config(&config);
    append_audit_log(&config.backups_dir, "Inicio directo (--play)");

    let started = Instant::now();
    match EngineSupervisor::launch_direct_blocking(&config) {
        Ok(code) => {
            let secs = started.elapsed().as_secs();
            stats.record_session(secs);
            append_audit_log(&config.backups_dir, &format!("Salida directa code={} ({}s)", code, secs));
            code
        }
        Err(_) => 1,
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--play") {
        std::process::exit(run_direct_play_mode());
    }

    let config = LauncherConfig::load();
    let initial_size = if config.remember_window {
        Vec2::new(config.window_size[0].max(820.0), config.window_size[1].max(560.0))
    } else {
        Vec2::new(920.0, 620.0)
    };

    let icon_data = std::sync::Arc::new(eframe::egui::IconData {
        rgba: app_icon::generate_rgba(64),
        width: 64,
        height: 64,
    });

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_transparent(false)
            .with_icon(icon_data)
            .with_inner_size(initial_size)
            .with_min_inner_size(Vec2::new(820.0, 560.0))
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
