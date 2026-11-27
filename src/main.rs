#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_icon;
mod cache;
mod config;
mod controls;
mod gamepad_visual;
mod importer;
mod lan_server;
mod logger;
mod mods_manager;
mod online_diag;
mod online_sync;
mod paths;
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

#[cfg(windows)]
mod single_instance {
    use std::ffi::c_void;

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(lpMutexAttributes: *mut c_void, bInitialOwner: i32, lpName: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(hObject: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lpEnumFunc: extern "system" fn(*mut c_void, isize) -> i32, lParam: isize) -> i32;
        fn GetWindowTextW(hWnd: *mut c_void, lpString: *mut u16, nMaxCount: i32) -> i32;
        fn GetClassNameW(hWnd: *mut c_void, lpClassName: *mut u16, nMaxCount: i32) -> i32;
        fn ShowWindow(hWnd: *mut c_void, nCmdShow: i32) -> i32;
        fn IsIconic(hWnd: *mut c_void) -> i32;
        fn SetForegroundWindow(hWnd: *mut c_void) -> i32;
    }

    extern "system" fn focus_existing_cb(hwnd: *mut c_void, _lparam: isize) -> i32 {
        unsafe {
            let mut cls = [0u16; 64];
            let clen = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
            if clen > 0 {
                let cname = String::from_utf16_lossy(&cls[..clen as usize]);
                if cname == "ConsoleWindowClass" || cname == "ReloadedLauncherTrayClass" {
                    return 1;
                }
            }
            let mut buf = [0u16; 160];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title == "Pokémon Reloaded Launcher (OpenGMK 64-bit)"
                    || title.starts_with("Pokémon Reloaded Launcher")
                {
                    if IsIconic(hwnd) != 0 {
                        ShowWindow(hwnd, SW_RESTORE);
                    } else {
                        ShowWindow(hwnd, SW_SHOW);
                    }
                    SetForegroundWindow(hwnd);
                    return 0;
                }
            }
            1
        }
    }

    pub struct SingleInstanceGuard {
        handle: *mut c_void,
    }

    impl SingleInstanceGuard {
        pub fn acquire_or_focus_existing() -> Option<Self> {
            let name: Vec<u16> = "Local\\ReloadedLauncher_SingleInstance_v1"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                let handle = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
                if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                    EnumWindows(focus_existing_cb, 0);
                    CloseHandle(handle);
                    return None;
                }
                Some(Self { handle })
            }
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }
}

fn run_direct_play_mode() -> i32 {
    let app_paths = paths::AppPaths::get();
    let _ = std::env::set_current_dir(&app_paths.install_root);
    let config = LauncherConfig::load();
    let mut stats = LauncherStats::load();
    let game_path = config.effective_game_path();
    let backups_dir = config.effective_backups_dir();

    if config.auto_backup_saves {
        let _ = SaveManager::backup_all_active_saves(&game_path, &backups_dir);
        let _ = SaveManager::prune_old_backups(
            &backups_dir,
            config.backup_retention_limit,
            &stats.pinned_backups,
        );
    }
    let _ = mods_manager::ModsManager::sync_with_config(&config);
    append_audit_log(&backups_dir, "Inicio directo (--play)");

    let started = Instant::now();
    match EngineSupervisor::launch_direct_blocking(&config) {
        Ok(code) => {
            let secs = started.elapsed().as_secs();
            stats.record_session(secs);
            append_audit_log(&backups_dir, &format!("Salida directa code={} ({}s)", code, secs));
            code
        }
        Err(_) => 1,
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--play") {
        std::process::exit(run_direct_play_mode());
    }

    #[cfg(windows)]
    let _single_instance = match single_instance::SingleInstanceGuard::acquire_or_focus_existing() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let app_paths = paths::AppPaths::get();
    let _ = std::env::set_current_dir(&app_paths.install_root);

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
