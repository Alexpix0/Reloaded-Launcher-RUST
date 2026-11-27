use crate::cache::AssetCache;
use crate::config::{ControllerModel, FpsMode, LauncherConfig, ProcessPriority, RendererBackend, ThemePreset};
use crate::controls::{self, ControlBinding, GamepadMonitor, VALID_TARGET_KEYS};
use crate::gamepad_visual::{capture_any_hotkey_name, resolve_visual_kind, GamepadVisualState, VisualControllerKind};
use crate::importer::{GameImporter, ImportProgress};
use crate::lan_server::{self, DiscoveredLanRoom, LanServerHandle, LocalIpEntry, DEFAULT_LAN_PORT};
use crate::mods_manager::{CustomModInfo, ModsManager};
use crate::online_diag;
use crate::online_sync::{self, OnlinePackSyncState, PublicWorldState};
use crate::pkmn_sprites::{self, SpritePackProgress};
use crate::runner::{EngineSupervisor, RunnerEvent, RunnerStatus};
use crate::saves::{BackupFileInfo, SaveFileInfo, SaveManager};
use crate::stats::{append_audit_log, format_duration, LauncherStats};
use crate::trainer_card::{resolve_pokemon_sprite, SpriteAnimatorCache, TrainerSnapshot};
use crate::type_chart::{dual_effectiveness, TYPES};
use crate::ui_widgets::{
    action_pill_button, animated_play_button, animated_progress_bar, animated_toggle, badge_chip,
    draw_nav_badge, draw_poke_emblem, draw_shader_preview_split, section_kicker,
    segmented_control, sidebar_nav_item, status_dot, window_control_button, SidebarIcon,
    ThemePalette, WindowControlKind,
};
use crate::updater::{self, UpdateState};
use crate::win_opt::{self, HardwareInfo};
use crate::win_tray::imp::SystemTray;
use crate::win_tray::TrayAction;
use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, RichText, Stroke, Vec2};
use reloaded_cleanroom::team::{decode as decode_team, DecodeOptions};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Tab {
    Play,
    Saves,
    Online,
    Files,
    Shaders,
    Controls,
    Settings,
}

impl Tab {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Tab::Saves,
            2 => Tab::Online,
            3 => Tab::Files,
            4 => Tab::Shaders,
            5 => Tab::Controls,
            6 => Tab::Settings,
            _ => Tab::Play,
        }
    }

    fn as_u8(self) -> u8 {
        match self {
            Tab::Play => 0,
            Tab::Saves => 1,
            Tab::Online => 2,
            Tab::Files => 3,
            Tab::Shaders => 4,
            Tab::Controls => 5,
            Tab::Settings => 6,
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum SavesSubTab {
    ActiveSlots,
    BackupsHistory,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum SettingsSubTab {
    EngineAndTheme,
    Updates,
}

enum PendingConfirm {
    RestoreBackup {
        backup_path: PathBuf,
        backup_name: String,
        target_slot: u16,
    },
    TrashSave {
        save_path: PathBuf,
        slot: u16,
    },
    ResetSettings,
    ExitDuringImport,
}

struct ToastNotification {
    message: String,
    is_error: bool,
    created_at: Instant,
}

pub struct LauncherApp {
    config: LauncherConfig,
    cache: AssetCache,
    stats: LauncherStats,
    supervisor: EngineSupervisor,
    tray: SystemTray,
    hidden_to_tray: bool,
    force_exit: bool,
    gamepad_monitor: Option<GamepadMonitor>,
    gamepad_visual: GamepadVisualState,
    listening_hotkey: Option<u8>,
    control_bindings: Vec<ControlBinding>,
    cached_game_ok: bool,
    cached_game_exe: Option<PathBuf>,
    cached_runner_found: bool,
    last_fs_probe: Instant,
    update_state: Arc<Mutex<UpdateState>>,
    current_tab: Tab,
    saves_subtab: SavesSubTab,
    settings_subtab: SettingsSubTab,
    saves: Vec<SaveFileInfo>,
    backups: Vec<BackupFileInfo>,
    custom_mods: Vec<CustomModInfo>,
    saves_filter: String,
    clone_target_slot: u16,
    toast: Option<ToastNotification>,
    pending_confirm: Option<PendingConfirm>,
    async_import: Option<Arc<Mutex<ImportProgress>>>,
    shader_split_ratio: f32,
    emblem_angle: f32,
    emblem_spin_until: f64,
    show_type_chart: bool,
    atk_type_idx: usize,
    def1_type_idx: usize,
    def2_type_idx: Option<usize>,
    last_team_report: Option<String>,
    dir_manifest_summary: Option<(usize, String)>,
    net_probe_host: String,
    net_probe_port: String,
    net_probe_result: Option<(String, bool)>,
    lan_server: Option<LanServerHandle>,
    lan_port_input: String,
    local_ips: Vec<LocalIpEntry>,
    discovered_rooms: Vec<DiscoveredLanRoom>,
    public_world_state: Arc<Mutex<PublicWorldState>>,
    online_pack_state: Arc<Mutex<OnlinePackSyncState>>,
    hw_info: HardwareInfo,
    sprite_cache: SpriteAnimatorCache,
    selected_card_slot: Option<u16>,
    tab_fade_until: f64,
    bin_integrity: (usize, usize),
    recorded_bin_pack: bool,
    sprite_pack_state: Arc<Mutex<SpritePackProgress>>,
    cached_pkmn_count: usize,
    lan_op_running: Arc<std::sync::atomic::AtomicBool>,
    async_ui_result: Arc<Mutex<Option<(String, bool, bool)>>>,
    lan_discovery_running: Arc<std::sync::atomic::AtomicBool>,
    lan_discovery_pending: Arc<Mutex<Option<Vec<DiscoveredLanRoom>>>>,
    net_probe_running: Arc<std::sync::atomic::AtomicBool>,
    net_probe_pending: Arc<Mutex<Option<(String, bool)>>>,
    cached_trainer_snapshot: Option<(u16, crate::trainer_card::TrainerSnapshot, Instant)>,
    cached_local_archives: Vec<PathBuf>,
    last_archives_scan: Option<Instant>,
    config_dirty_since: Option<Instant>,
    stats_dirty_since: Option<Instant>,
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

        let config = LauncherConfig::load();
        let palette = ThemePalette::from_preset(config.theme);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        Self::apply_theme(&cc.egui_ctx, &palette);

        let cache = AssetCache::load();
        let stats = LauncherStats::load();
        let saves = SaveManager::scan_saves(&config.game_path);
        let backups = SaveManager::scan_backups(&config.backups_dir);
        let custom_mods = ModsManager::scan_custom_mods(&config.game_path);
        let control_bindings = controls::load_bindings(&config.game_path);
        let current_tab = Tab::from_u8(config.last_tab);
        let tray = SystemTray::start(cc.egui_ctx.clone());
        let (cached_game_ok, cached_game_exe) = GameImporter::check_game_folder(&config.game_path);
        let cached_runner_found = EngineSupervisor::select_runner_for_config(&config).is_some();
        let hw_info = win_opt::probe_hardware();
        let bin_dir = crate::paths::AppPaths::get().default_bin_dir();
        let bin_integrity = cache.verify_bin_hashes_offline(&bin_dir);
        let cached_pkmn_count = pkmn_sprites::count_cached_base_sprites(&pkmn_sprites::sprites_root_dir());

        Self {
            config,
            cache,
            stats,
            supervisor: EngineSupervisor::new(),
            tray,
            hidden_to_tray: false,
            force_exit: false,
            gamepad_monitor: None,
            gamepad_visual: GamepadVisualState::default(),
            listening_hotkey: None,
            control_bindings,
            cached_game_ok,
            cached_game_exe,
            cached_runner_found,
            last_fs_probe: Instant::now(),
            update_state: Arc::new(Mutex::new(UpdateState::Idle)),
            current_tab,
            saves_subtab: SavesSubTab::ActiveSlots,
            settings_subtab: SettingsSubTab::EngineAndTheme,
            saves,
            backups,
            custom_mods,
            saves_filter: String::new(),
            clone_target_slot: 2,
            toast: None,
            pending_confirm: None,
            async_import: None,
            shader_split_ratio: 0.55,
            emblem_angle: 0.0,
            emblem_spin_until: 0.0,
            show_type_chart: false,
            atk_type_idx: 1,
            def1_type_idx: 3,
            def2_type_idx: Some(16),
            last_team_report: None,
            dir_manifest_summary: None,
            net_probe_host: "127.0.0.1".to_string(),
            net_probe_port: "7777".to_string(),
            net_probe_result: None,
            lan_server: None,
            lan_port_input: DEFAULT_LAN_PORT.to_string(),
            local_ips: Vec::new(),
            discovered_rooms: Vec::new(),
            public_world_state: Arc::new(Mutex::new(PublicWorldState::Idle)),
            online_pack_state: Arc::new(Mutex::new(OnlinePackSyncState::Idle)),
            hw_info,
            sprite_cache: SpriteAnimatorCache::default(),
            selected_card_slot: None,
            tab_fade_until: 0.0,
            bin_integrity,
            recorded_bin_pack: false,
            sprite_pack_state: Arc::new(Mutex::new(SpritePackProgress::default())),
            cached_pkmn_count,
            lan_op_running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            async_ui_result: Arc::new(Mutex::new(None)),
            lan_discovery_running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            lan_discovery_pending: Arc::new(Mutex::new(None)),
            net_probe_running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            net_probe_pending: Arc::new(Mutex::new(None)),
            cached_trainer_snapshot: None,
            cached_local_archives: Vec::new(),
            last_archives_scan: None,
            config_dirty_since: None,
            stats_dirty_since: None,
        }
    }

    fn apply_theme(ctx: &egui::Context, p: &ThemePalette) {
        ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
        ctx.set_theme(egui::Theme::Dark);
        let mut visuals = egui::Visuals::dark();
        visuals.dark_mode = true;
        visuals.override_text_color = Some(p.text_primary);
        visuals.panel_fill = p.bg_window;
        visuals.window_fill = p.bg_card;
        visuals.faint_bg_color = p.bg_control;
        visuals.extreme_bg_color = p.bg_control;

        visuals.widgets.noninteractive.bg_fill = p.bg_card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);

        visuals.widgets.inactive.bg_fill = p.bg_control;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);

        visuals.widgets.hovered.bg_fill = p.bg_card;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, p.accent_secondary);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);

        visuals.widgets.active.bg_fill = p.bg_control;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent_primary);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.active.rounding = egui::Rounding::same(6.0);

        visuals.selection.bg_fill = p.accent_primary;
        ctx.set_visuals(visuals);
    }

    fn local_bin_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("bin")))
            .unwrap_or_else(|| PathBuf::from("bin"))
    }

    fn notify(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some(ToastNotification {
            message: msg.into(),
            is_error,
            created_at: Instant::now(),
        });
    }

    fn switch_tab(&mut self, tab: Tab) {
        if self.current_tab != tab {
            self.current_tab = tab;
            self.config.last_tab = tab.as_u8();
            let _ = self.config.save();
            self.tab_fade_until = 0.001; // marcador para iniciar fade en el próximo frame
        }
    }

    fn refresh_all(&mut self) {
        self.saves = SaveManager::scan_saves(&self.config.game_path);
        self.backups = SaveManager::scan_backups(&self.config.backups_dir);
        self.custom_mods = ModsManager::scan_custom_mods(&self.config.game_path);
        self.sprite_cache.clear();
        self.cached_trainer_snapshot = None;
        self.last_archives_scan = None;
        let (ok, exe) = GameImporter::check_game_folder(&self.config.game_path);
        self.cached_game_ok = ok;
        self.cached_game_exe = exe;
        self.cached_runner_found = EngineSupervisor::select_runner_for_config(&self.config).is_some();
        self.last_fs_probe = Instant::now();
    }

    fn get_cached_trainer_snapshot(&mut self, slot: u16) -> crate::trainer_card::TrainerSnapshot {
        let valid = self
            .cached_trainer_snapshot
            .as_ref()
            .map(|(s, _, at)| *s == slot && at.elapsed().as_secs_f32() < 2.0)
            .unwrap_or(false);
        if !valid {
            let snap = TrainerSnapshot::load_for_slot(&self.config.game_path, slot);
            self.cached_trainer_snapshot = Some((slot, snap, Instant::now()));
        }
        self.cached_trainer_snapshot
            .as_ref()
            .expect("snapshot cache initialized")
            .1
            .clone()
    }

    fn get_cached_local_archives(&mut self) -> Vec<PathBuf> {
        let expired = self
            .last_archives_scan
            .map(|t| t.elapsed().as_secs_f32() >= 2.0)
            .unwrap_or(true);
        if expired {
            self.cached_local_archives = std::fs::read_dir(".")
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .filter(|p| {
                            p.extension().map_or(false, |ext| {
                                ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("7z")
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.last_archives_scan = Some(Instant::now());
        }
        self.cached_local_archives.clone()
    }

    fn mark_config_dirty(&mut self) {
        self.config_dirty_since = Some(Instant::now());
    }

    fn flush_dirty_persistence(&mut self, force: bool) {
        let debounce = std::time::Duration::from_millis(400);
        if let Some(since) = self.config_dirty_since {
            if force || since.elapsed() >= debounce {
                if let Err(e) = self.config.save() {
                    crate::logger::log_warn(&format!("Error guardando config: {}", e));
                }
                self.config_dirty_since = None;
            }
        }
        if let Some(since) = self.stats_dirty_since {
            if force || since.elapsed() >= debounce {
                if let Err(e) = self.stats.save() {
                    crate::logger::log_warn(&format!("Error guardando stats: {}", e));
                }
                self.stats_dirty_since = None;
            }
        }
    }

    fn parse_valid_port(raw: &str) -> Option<u16> {
        raw.trim().parse::<u16>().ok().filter(|&p| p > 0)
    }

    fn cached_fs_status(&mut self) -> (bool, Option<PathBuf>, bool) {
        if self.last_fs_probe.elapsed().as_secs_f32() >= 1.5 {
            let (ok, exe) = GameImporter::check_game_folder(&self.config.game_path);
            self.cached_game_ok = ok;
            self.cached_game_exe = exe;
            self.cached_runner_found = EngineSupervisor::select_runner_for_config(&self.config).is_some();
            self.last_fs_probe = Instant::now();
        }
        (self.cached_game_ok, self.cached_game_exe.clone(), self.cached_runner_found)
    }

    fn card_frame(p: &ThemePalette) -> egui::Frame {
        egui::Frame::none()
            .fill(p.bg_card)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(15.0))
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
        self.flush_dirty_persistence(true);
        if self.config.auto_backup_saves {
            let results = SaveManager::backup_all_active_saves(&self.config.game_path, &self.config.backups_dir);
            let ok_count = results.iter().filter(|r| r.is_ok()).count();
            for s in &self.saves {
                self.stats
                    .last_known_save_hashes
                    .insert(s.slot, s.digest_hex.clone());
            }
            let _ = self.stats.save();
            let pruned = SaveManager::prune_old_backups(
                &self.config.backups_dir,
                self.config.backup_retention_limit,
                &self.stats.pinned_backups,
            );
            append_audit_log(
                &self.config.backups_dir,
                &format!("Pre-launch backup={} pruned={}", ok_count, pruned),
            );
        }

        if self.config.online.enabled && !self.config.online.protocol.eq_ignore_ascii_case("zibelan") {
            let srv_addr = self.config.online.normalized().server;
            let is_loopback = srv_addr.starts_with("127.0.0.1:")
                || srv_addr.eq_ignore_ascii_case("localhost")
                || srv_addr.to_ascii_lowercase().starts_with("localhost:");
            if is_loopback && self.lan_server.is_none() {
                self.start_lan_host_and_connect();
            }
        }

        let _ = ModsManager::sync_with_config(&self.config);
        match self.supervisor.launch(&self.config) {
            Ok(()) => {
                crate::logger::log_info("OpenGMK lanzado correctamente");
                append_audit_log(&self.config.backups_dir, "Lanzado OpenGMK");
                let launch_msg = if !self.config.online.enabled {
                    "Abriendo juego directo (Modo Offline)."
                } else if self.config.online.protocol.eq_ignore_ascii_case("zibelan") {
                    "Online verificado (motor64 directo): abriendo Pokémon Reloaded."
                } else {
                    "LAN verificado (gm8emulator directo): abriendo Pokémon Reloaded."
                };
                self.notify(launch_msg, false);
            }
            Err(e) => {
                crate::logger::log_error(&format!("Fallo pre-lanzamiento: {}", e));
                append_audit_log(&self.config.backups_dir, &format!("Error al lanzar: {}", e));
                self.notify(format!("Verificación pre-lanzamiento: {}", e), true);
            }
        }
    }

    fn import_online_exe_or_fetch(&mut self, path: &std::path::Path) {
        match online_sync::import_online_engine_exe(path, &self.config.runner_path) {
            Ok(msg) => {
                self.refresh_all();
                self.notify(msg, false);
            }
            Err(e) if e.starts_with("EXTERNAL_LAUNCHER_GUI:") => {
                let bin_dir = online_sync::resolve_bin_dir(&self.config.runner_path);
                online_sync::sync_online_pack_to_game(
                    self.config.game_path.clone(),
                    bin_dir,
                    Arc::clone(&self.online_pack_state),
                );
                self.notify(
                    "Lanzador GUI detectado: descargando automáticamente los archivos internos reales (motor64 + DLLs + pack).",
                    false,
                );
            }
            Err(e) => self.notify(e, true),
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            let Some(path) = file.path else {
                continue;
            };
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();

            if ext == "zip" || ext == "7z" {
                if self.current_tab == Tab::Shaders {
                    match GameImporter::extract_mod_zip(&path, &self.config.game_path) {
                        Ok(n) => {
                            self.refresh_all();
                            self.notify(format!("Pack de mod extraído en game/mods ({} archivos).", n), false);
                        }
                        Err(e) => self.notify(format!("Error extrayendo mod: {}", e), true),
                    }
                } else {
                    self.switch_tab(Tab::Files);
                    self.async_import = Some(GameImporter::start_async_zip_extract(
                        path,
                        self.config.game_path.clone(),
                    ));
                    self.notify(format!("Extrayendo .{} en segundo plano...", ext), false);
                }
            } else if ext == "sav" {
                let target_slot = self.clone_target_slot.clamp(1, 10);
                match SaveManager::clone_save_slot(&path, &self.config.game_path, target_slot) {
                    Ok(_) => {
                        self.refresh_all();
                        append_audit_log(&self.config.backups_dir, &format!("Importado .sav en ranura #{}", target_slot));
                        self.notify(format!("Partida importada en Ranura #{}.", target_slot), false);
                    }
                    Err(e) => self.notify(format!("Error importando .sav: {}", e), true),
                }
            } else if ext == "team" {
                self.inspect_team_file(&path);
            } else if ext == "paquete" || ext == "sf2" || ext == "txt" {
                match online_sync::import_local_online_file(&path, &self.config.game_path) {
                    Ok(msg) => self.notify(msg, false),
                    Err(e) => self.notify(e, true),
                }
            } else if ext == "exe" {
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if fname.contains("motor") || fname.contains("gm8emulator") || fname.contains("online") {
                    self.import_online_exe_or_fetch(&path);
                } else {
                    self.notify("Si es un motor Online, usa Importador → Importar motor Online (.exe).", false);
                }
            } else {
                self.notify("Formato no soportado al arrastrar (.zip, .7z, .sav, .team, .paquete, .sf2, .exe).", true);
            }
        }
    }

    fn inspect_team_file(&mut self, path: &PathBuf) {
        match std::fs::read(path) {
            Ok(bytes) => match decode_team(&bytes, &DecodeOptions::default()) {
                Ok(res) => {
                    let trainer_name = String::from_utf8_lossy(&res.team.trainer.name).to_string();
                    let active_pkm = res.team.slots.iter().filter(|s| s.species > 0).count();
                    let summary = format!(
                        "Equipo válido (v{}) • Entrenador: {} (ID {}) • Pokémon en equipo: {}/6",
                        res.version, trainer_name, res.team.trainer.id, active_pkm
                    );
                    self.last_team_report = Some(summary.clone());
                    self.notify(summary, false);
                }
                Err(e) => {
                    let err_msg = format!("Archivo .TEAM inválido: {:?}", e.category);
                    self.last_team_report = Some(err_msg.clone());
                    self.notify(err_msg, true);
                }
            },
            Err(e) => self.notify(format!("No se pudo leer .team: {}", e), true),
        }
    }

    fn spawn_lan_discovery(&mut self) {
        if self
            .lan_discovery_running
            .compare_exchange(false, true, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let flag = Arc::clone(&self.lan_discovery_running);
        let pending = Arc::clone(&self.lan_discovery_pending);
        std::thread::spawn(move || {
            let rooms = lan_server::discover_lan_rooms(450);
            if let Ok(mut g) = pending.lock() {
                *g = Some(rooms);
            }
            flag.store(false, std::sync::atomic::Ordering::Release);
            crate::win_tray::imp::wake_launcher_window();
        });
    }

    fn spawn_lan_task<F>(&mut self, start_msg: &str, work: F)
    where
        F: FnOnce() -> (String, bool, bool) + Send + 'static,
    {
        if self
            .lan_op_running
            .compare_exchange(false, true, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire)
            .is_err()
        {
            self.notify("Ya hay una operación LAN en curso...", false);
            return;
        }
        self.notify(start_msg, false);
        let flag = Arc::clone(&self.lan_op_running);
        let out = Arc::clone(&self.async_ui_result);
        std::thread::spawn(move || {
            let res = work();
            if let Ok(mut g) = out.lock() {
                *g = Some(res);
            }
            flag.store(false, std::sync::atomic::Ordering::Release);
            crate::win_tray::imp::wake_launcher_window();
        });
    }

    fn create_desktop_shortcut(&mut self, direct_play: bool) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let Ok(exe_path) = std::env::current_exe() else {
                self.notify("No se pudo resolver la ruta del ejecutable.", true);
                return;
            };
            let clean_path = |p: &std::path::Path| -> String {
                p.to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .replace('\'', "''")
            };
            let work_dir = exe_path
                .parent()
                .map(|p| clean_path(p))
                .unwrap_or_else(|| ".".to_string());

            let (shortcut_name, args, icon_path) = if direct_play {
                let (_, game_exe) = GameImporter::check_game_folder(&self.config.game_path);
                let icon_src = game_exe
                    .map(|p| p.canonicalize().unwrap_or(p))
                    .unwrap_or_else(|| exe_path.clone());
                ("Pokemon Reloaded.lnk", "--play", icon_src)
            } else {
                ("Pokemon Reloaded Launcher.lnk", "", exe_path.clone())
            };

            let script = format!(
                "$ws = New-Object -ComObject WScript.Shell; \
                 $s = $ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) '{}')); \
                 $s.TargetPath = '{}'; \
                 $s.Arguments = '{}'; \
                 $s.WorkingDirectory = '{}'; \
                 $s.IconLocation = '{},0'; \
                 $s.Description = 'Pokemon Reloaded (OpenGMK 64-bit)'; \
                 $s.Save()",
                shortcut_name.replace('\'', "''"),
                clean_path(&exe_path),
                args,
                work_dir,
                clean_path(&icon_path)
            );
            let out_slot = Arc::clone(&self.async_ui_result);
            self.notify("Creando acceso directo en el Escritorio...", false);
            std::thread::spawn(move || {
                let res = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-Command", &script])
                    .creation_flags(0x08000000)
                    .status();
                let msg = match res {
                    Ok(st) if st.success() => (
                        if direct_play {
                            "Acceso 'Pokemon Reloaded' (inicio directo + icono original) creado.".to_string()
                        } else {
                            "Acceso directo del Launcher creado en el Escritorio.".to_string()
                        },
                        false,
                        false,
                    ),
                    _ => (
                        "No se pudo crear el acceso directo en el Escritorio.".to_string(),
                        true,
                        false,
                    ),
                };
                if let Ok(mut g) = out_slot.lock() {
                    *g = Some(msg);
                }
                crate::win_tray::imp::wake_launcher_window();
            });
        }
    }
}

impl eframe::App for LauncherApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let bg = ThemePalette::from_preset(self.config.theme).bg_window;
        [
            (bg.r() as f32) / 255.0,
            (bg.g() as f32) / 255.0,
            (bg.b() as f32) / 255.0,
            1.0,
        ]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let palette = ThemePalette::from_preset(self.config.theme);

        // 0. Acciones de bandeja del sistema (System Tray ^)
        let (game_ok, _game_exe, runner_found) = self.cached_fs_status();
        let is_running_now = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);
        self.tray.set_game_running(is_running_now);
        for tray_act in self.tray.poll_actions() {
            match tray_act {
                TrayAction::ShowLauncher => {
                    self.hidden_to_tray = false;
                    self.tray.set_icon_visible(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::LaunchGame => {
                    if !is_running_now && game_ok && runner_found {
                        self.launch_game();
                    } else {
                        self.hidden_to_tray = false;
                        self.tray.set_icon_visible(false);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                TrayAction::KillGame => {
                    let _ = self.supervisor.terminate_running();
                }
                TrayAction::ExitLauncher => {
                    self.force_exit = true;
                    self.tray.set_icon_visible(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // 0b. Interceptar cierre (× / Alt+F4): proteger extracción activa y gestionar bandeja
        let os_close_req = ctx.input(|i| i.viewport().close_requested());
        if os_close_req && !self.force_exit {
            if self.async_import.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending_confirm = Some(PendingConfirm::ExitDuringImport);
            } else if self.config.minimize_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hidden_to_tray = true;
                self.tray.set_icon_visible(true);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                crate::win_tray::imp::trim_working_set();
            }
        }

        // 1. Eventos del supervisor de OpenGMK
        for event in self.supervisor.poll_events() {
            match event {
                RunnerEvent::Started(pid) => {
                    crate::logger::log_info(&format!("OpenGMK iniciado PID {}", pid));
                    append_audit_log(&self.config.backups_dir, &format!("OpenGMK iniciado PID {}", pid));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    crate::win_tray::imp::trim_working_set();
                }
                RunnerEvent::Exited(code, dur) => {
                    crate::logger::log_info(&format!("OpenGMK exited code={} secs={}", code, dur.as_secs()));
                    self.stats.record_session(dur.as_secs());
                    self.refresh_all();
                    // Verificación post-sesión de archivos vacíos/corruptos
                    if let Some(slot) = self.saves.iter().find(|s| s.file_size == 0).map(|s| s.slot) {
                        self.notify(
                            format!("Advertencia: Ranura #{} quedó en 0 bytes. Puedes restaurarla desde Partidas.", slot),
                            true,
                        );
                    }
                    append_audit_log(
                        &self.config.backups_dir,
                        &format!("Sesión finalizada code={} ({}s)", code, dur.as_secs()),
                    );
                    self.hidden_to_tray = false;
                    self.tray.set_icon_visible(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                RunnerEvent::Crashed(code, _) => {
                    crate::logger::log_error(&format!("OpenGMK crash code={}", code));
                    self.refresh_all();
                    append_audit_log(&self.config.backups_dir, &format!("OpenGMK crash code={}", code));
                    self.hidden_to_tray = false;
                    self.tray.set_icon_visible(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.notify(format!("OpenGMK cerró con código {}.", code), true);
                }
            }
        }

        // 2. Progreso de extracción ZIP asíncrona
        if let Some(arc) = &self.async_import {
            let mut finished_result = None;
            if let Ok(guard) = arc.lock() {
                if let Some(res) = &guard.finished {
                    finished_result = Some(res.clone());
                }
            }
            if let Some(res) = finished_result {
                self.async_import = None;
                match res {
                    Ok((count, hash)) => {
                        if !hash.is_empty() {
                            let _ = self.cache.mark_validated(hash, count);
                        }
                        self.refresh_all();
                        append_audit_log(&self.config.backups_dir, &format!("Importación ZIP completada ({} archivos)", count));
                        self.notify(format!("Instalación completada ({} archivos extraídos).", count), false);
                    }
                    Err(e) => {
                        self.notify(format!("Error extrayendo ZIP: {}", e), true);
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }

        // 2b. Sondeo en vivo de mando cuando estamos en Controles (carga perezosa)
        if self.current_tab == Tab::Controls {
            self.gamepad_monitor
                .get_or_insert_with(GamepadMonitor::new)
                .poll_live();
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        // 2c. Repintado mientras consulta/descarga actualización
        if let Ok(g) = self.update_state.lock() {
            if matches!(*g, UpdateState::Checking | UpdateState::Downloading) {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }

        // 2d. Resultados de tareas en segundo plano (LAN, Firewall, Acceso Directo, Latencia TCP)
        let ui_res = self.async_ui_result.lock().ok().and_then(|mut g| g.take());
        if let Some((msg, is_err, needs_refresh)) = ui_res {
            if needs_refresh {
                self.refresh_all();
            }
            self.notify(msg, is_err);
        }
        let discovered = self.lan_discovery_pending.lock().ok().and_then(|mut g| g.take());
        if let Some(rooms) = discovered {
            self.discovered_rooms = rooms;
            if self.discovered_rooms.is_empty() {
                self.notify("No se detectaron salas LAN activas en el Wi-Fi.", false);
            } else {
                self.notify(
                    format!("{} sala(s) LAN encontrada(s).", self.discovered_rooms.len()),
                    false,
                );
            }
        }
        let probe_res = self.net_probe_pending.lock().ok().and_then(|mut g| g.take());
        if let Some(res) = probe_res {
            self.net_probe_result = Some(res);
        }
        if self.lan_op_running.load(std::sync::atomic::Ordering::Relaxed)
            || self.lan_discovery_running.load(std::sync::atomic::Ordering::Relaxed)
            || self.net_probe_running.load(std::sync::atomic::Ordering::Relaxed)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }

        // 3. Animación de giro del emblema al hacer clic
        let now_sec = ctx.input(|i| i.time);
        if now_sec < self.emblem_spin_until {
            let rem = (self.emblem_spin_until - now_sec) / 0.45;
            self.emblem_angle = ((1.0 - rem) as f32) * std::f32::consts::TAU;
            ctx.request_repaint();
        } else {
            self.emblem_angle = 0.0;
        }

        // 4. Persistencia de tamaño de ventana si cambió
        if self.config.remember_window {
            if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
                let w = rect.width();
                let h = rect.height();
                if (w - self.config.window_size[0]).abs() > 4.0 || (h - self.config.window_size[1]).abs() > 4.0 {
                    self.config.window_size = [w, h];
                    let _ = self.config.save();
                }
            }
        }

        // 5. Atajos de teclado globales (evaluar wants_keyboard_input FUERA de ctx.input para no causar deadlock)
        let is_running = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);
        let wants_kbd = ctx.wants_keyboard_input();

        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                self.pending_confirm = None;
                self.show_type_chart = false;
                self.toast = None;
                self.listening_hotkey = None;
            }
            if i.key_pressed(Key::F5) {
                self.refresh_all();
                self.notify("Partidas y mods actualizados.", false);
            }
            if i.modifiers.matches_exact(Modifiers::CTRL) {
                if i.key_pressed(Key::Num1) {
                    self.switch_tab(Tab::Play);
                } else if i.key_pressed(Key::Num2) {
                    self.switch_tab(Tab::Saves);
                } else if i.key_pressed(Key::Num3) {
                    if self.local_ips.is_empty() {
                        self.local_ips = lan_server::detect_local_ipv4s();
                    }
                    self.switch_tab(Tab::Online);
                } else if i.key_pressed(Key::Num4) {
                    self.switch_tab(Tab::Files);
                } else if i.key_pressed(Key::Num5) {
                    self.switch_tab(Tab::Shaders);
                } else if i.key_pressed(Key::Num6) {
                    self.gamepad_monitor
                        .get_or_insert_with(GamepadMonitor::new)
                        .refresh_pads();
                    self.switch_tab(Tab::Controls);
                } else if i.key_pressed(Key::Num7) {
                    self.switch_tab(Tab::Settings);
                } else if i.key_pressed(Key::Enter) && !is_running && game_ok && runner_found {
                    self.launch_game();
                }
            } else if self.current_tab == Tab::Play
                && !wants_kbd
                && !self.show_type_chart
                && self.pending_confirm.is_none()
                && i.key_pressed(Key::Enter)
                && !is_running
                && game_ok
                && runner_found
            {
                self.launch_game();
            }
        });

        self.handle_dropped_files(ctx);

        // 6. Auto-cierre de Toast tras 4.5s
        if let Some(t) = &self.toast {
            let elapsed = t.created_at.elapsed().as_secs_f32();
            if elapsed >= 4.5 {
                self.toast = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }

        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        // 7. Barra de título minimalista sin bordes nativos
        egui::TopBottomPanel::top("window_titlebar")
            .exact_height(32.0)
            .frame(
                egui::Frame::none()
                    .fill(palette.bg_titlebar)
                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("RELOADED").size(11.5).color(palette.accent_primary).strong());
                    ui.label(RichText::new("/").size(11.0).color(palette.text_muted));
                    ui.label(RichText::new("OPEN GMK x86_64").size(10.5).color(palette.text_muted).strong());

                    let drag_w = (ui.available_width() - 116.0).max(0.0);
                    let (_rect, drag_resp) = ui.allocate_exact_size(Vec2::new(drag_w, 24.0), egui::Sense::click_and_drag());
                    if drag_resp.dragged() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if window_control_button(ui, WindowControlKind::Close, is_maximized, &palette)
                            .on_hover_text(if self.config.minimize_to_tray { "Ocultar en bandeja (^)" } else { "Cerrar" })
                            .clicked()
                        {
                            if self.async_import.is_some() {
                                self.pending_confirm = Some(PendingConfirm::ExitDuringImport);
                            } else if self.config.minimize_to_tray && !self.force_exit {
                                self.hidden_to_tray = true;
                                self.tray.set_icon_visible(true);
                                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                                crate::win_tray::imp::trim_working_set();
                            } else {
                                self.force_exit = true;
                                self.tray.set_icon_visible(false);
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        ui.add_space(2.0);
                        if window_control_button(ui, WindowControlKind::Maximize, is_maximized, &palette)
                            .on_hover_text(if is_maximized { "Restaurar" } else { "Maximizar" })
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }
                        ui.add_space(2.0);
                        if window_control_button(ui, WindowControlKind::Minimize, is_maximized, &palette)
                            .on_hover_text("Minimizar")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });

        // 8. Sidebar izquierdo adaptativo
        let sidebar_w = if ctx.screen_rect().width() < 880.0 { 186.0 } else { 210.0 };
        egui::SidePanel::left("left_sidebar")
            .exact_width(sidebar_w)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(palette.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                    .inner_margin(egui::Margin::symmetric(14.0, 16.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if draw_poke_emblem(ui, 40.0, self.emblem_angle).clicked() {
                        self.emblem_spin_until = ctx.input(|i| i.time) + 0.45;
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("POKÉMON").size(10.5).color(palette.accent_primary).strong());
                        ui.label(RichText::new("RELOADED").size(15.5).color(palette.text_primary).strong());
                        ui.label(RichText::new("Native Client").size(10.5).color(palette.text_muted));
                    });
                });

                ui.add_space(16.0);
                section_kicker(ui, "NAVEGACIÓN", palette.text_muted);
                ui.add_space(6.0);

                if sidebar_nav_item(ui, self.current_tab == Tab::Play, SidebarIcon::Play, "Jugar", "Inicio y pacing", &palette).clicked() {
                    self.switch_tab(Tab::Play);
                }
                ui.add_space(4.0);
                let saves_resp = sidebar_nav_item(ui, self.current_tab == Tab::Saves, SidebarIcon::Saves, "Partidas", "Copias y .TEAM", &palette);
                if !self.saves.is_empty() {
                    let count_str = self.saves.len().to_string();
                    draw_nav_badge(ui, saves_resp.rect, Some(&count_str), palette.accent_secondary, &palette);
                }
                if saves_resp.clicked() {
                    self.switch_tab(Tab::Saves);
                }
                ui.add_space(4.0);
                let online_resp = sidebar_nav_item(ui, self.current_tab == Tab::Online, SidebarIcon::Online, "Online & LAN", "Wi-Fi, Hotspot y Zibelan", &palette);
                if self.lan_server.is_some() {
                    draw_nav_badge(ui, online_resp.rect, Some("LAN"), palette.accent_green, &palette);
                } else if self.config.online.enabled {
                    draw_nav_badge(ui, online_resp.rect, None, palette.accent_primary, &palette);
                }
                if online_resp.clicked() {
                    if self.local_ips.is_empty() {
                        self.local_ips = lan_server::detect_local_ipv4s();
                    }
                    self.switch_tab(Tab::Online);
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Files, SidebarIcon::Import, "Importador", "ZIP, .7z y pack online", &palette).clicked() {
                    self.switch_tab(Tab::Files);
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Shaders, SidebarIcon::Shaders, "Shaders & Mods", "CRT, DMG y packs", &palette).clicked() {
                    self.switch_tab(Tab::Shaders);
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Controls, SidebarIcon::Controls, "Controles", "Mando vivo y teclas", &palette).clicked() {
                    self.gamepad_monitor
                        .get_or_insert_with(GamepadMonitor::new)
                        .refresh_pads();
                    self.switch_tab(Tab::Controls);
                }
                ui.add_space(4.0);
                if sidebar_nav_item(ui, self.current_tab == Tab::Settings, SidebarIcon::Settings, "Ajustes", "Motor, temas y updates", &palette).clicked() {
                    self.switch_tab(Tab::Settings);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::none()
                        .fill(palette.bg_card)
                        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                status_dot(
                                    ui,
                                    if is_running {
                                        palette.accent_primary
                                    } else if runner_found {
                                        palette.accent_green
                                    } else {
                                        palette.accent_red
                                    },
                                );
                                let st_txt = if let Some(pid) = self.supervisor.active_pid() {
                                    format!("Jugando (PID {})", pid)
                                } else if runner_found {
                                    "OpenGMK listo".to_string()
                                } else {
                                    "Falta runner".to_string()
                                };
                                ui.label(
                                    RichText::new(st_txt)
                                        .size(11.5)
                                        .color(if runner_found { palette.text_primary } else { palette.accent_red })
                                        .strong(),
                                );
                            });
                            if is_running {
                                ui.add_space(4.0);
                                if action_pill_button(ui, "Detener juego (PID)", false, &palette).clicked() {
                                    match self.supervisor.terminate_running() {
                                        Ok(()) => self.notify("Proceso OpenGMK terminado.", false),
                                        Err(e) => self.notify(e, true),
                                    }
                                }
                            }
                            ui.label(
                                RichText::new(format!("v{}  •  Ctrl+Enter iniciar", env!("CARGO_PKG_VERSION")))
                                    .size(10.0)
                                    .color(palette.text_muted),
                            );
                        });
                });
            });

        // 9. Panel central
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.bg_window)
                    .inner_margin(egui::Margin::symmetric(20.0, 14.0)),
            )
            .show(ctx, |ui| {
                let now_t = ctx.input(|i| i.time);
                if (self.tab_fade_until - 0.001).abs() < 0.0005 {
                    self.tab_fade_until = now_t + 0.14;
                }
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    match self.current_tab {
                        Tab::Play => self.render_play_tab(ui, runner_found, &palette),
                        Tab::Saves => self.render_saves_tab(ui, &palette),
                        Tab::Online => self.render_settings_online(ui, &palette),
                        Tab::Files => self.render_files_tab(ui, &palette),
                        Tab::Shaders => self.render_shaders_tab(ui, &palette),
                        Tab::Controls => self.render_settings_gamepad(ui, &palette),
                        Tab::Settings => self.render_settings_tab(ui, ctx, &palette),
                    }
                });
                if now_t < self.tab_fade_until {
                    let remain = ((self.tab_fade_until - now_t) / 0.14).clamp(0.0, 1.0) as f32;
                    let fade_col = Color32::from_rgba_unmultiplied(
                        palette.bg_window.r(),
                        palette.bg_window.g(),
                        palette.bg_window.b(),
                        (remain * 115.0) as u8,
                    );
                    ui.painter().rect_filled(ui.max_rect(), 0.0, fade_col);
                    ctx.request_repaint();
                }
            });

        // 10. Toast flotante auto-ocultable en esquina inferior derecha
        let toast_snapshot = self
            .toast
            .as_ref()
            .map(|t| (t.message.clone(), t.is_error, t.created_at.elapsed().as_secs_f32()));
        if let Some((msg, is_error, elapsed)) = toast_snapshot {
            let remain_frac = (1.0 - elapsed / 4.5).clamp(0.0, 1.0);
            let fg = if is_error { palette.accent_red } else { palette.accent_green };
            let bg = crate::ui_widgets::lerp_color(palette.bg_card, fg, 0.14);
            let border = crate::ui_widgets::lerp_color(palette.border_subtle, fg, 0.65);

            egui::Area::new(egui::Id::new("floating_toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -18.0))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(bg)
                        .stroke(Stroke::new(1.2_f32, border))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_max_width(360.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(msg).size(12.0).color(fg).strong());
                                if action_pill_button(ui, "OK", false, &palette).clicked() {
                                    self.toast = None;
                                }
                            });
                            ui.add_space(4.0);
                            let (bar_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.5), egui::Sense::hover());
                            ui.painter().rect_filled(
                                Rect::from_min_size(bar_r.min, Vec2::new(bar_r.width() * remain_frac, 2.5)),
                                1.0,
                                fg,
                            );
                        });
                });
        }

        // 11. Modal de confirmación para acciones destructivas
        self.render_confirm_modal(ctx, &palette);

        // 12. Modal de Tabla de Tipos Pokémon offline
        if self.show_type_chart {
            self.render_type_chart_modal(ctx, &palette);
        }

        // 13. Persistir cambios acumulados con debounce (400 ms)
        self.flush_dirty_persistence(false);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_dirty_persistence(true);
        if let Some(srv) = self.lan_server.take() {
            srv.stop();
        }
        if let Some(arc) = &self.async_import {
            if let Ok(g) = arc.lock() {
                g.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        crate::win_opt::restore_active_power_plan_on_exit();
        crate::logger::log_info("Launcher cerrado limpiamente");
    }
}

impl LauncherApp {
    fn draw_hero_banner(
        &mut self,
        ui: &mut egui::Ui,
        game_ok: bool,
        game_exe: &Option<PathBuf>,
        runner_found: bool,
        is_running: bool,
        p: &ThemePalette,
    ) {
        let width = ui.available_width();
        let height = 98.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let mut mesh = egui::Mesh::default();
            let (tl, tr, bl, br) = if is_running {
                (
                    Color32::from_rgb(14, 46, 36),
                    Color32::from_rgb(18, 34, 48),
                    Color32::from_rgb(12, 32, 26),
                    Color32::from_rgb(14, 24, 34),
                )
            } else {
                (p.hero_tl, p.hero_tr, p.hero_bl, p.hero_br)
            };

            let idx = mesh.vertices.len() as u32;
            mesh.colored_vertex(rect.left_top(), tl);
            mesh.colored_vertex(rect.right_top(), tr);
            mesh.colored_vertex(rect.right_bottom(), br);
            mesh.colored_vertex(rect.left_bottom(), bl);
            mesh.add_triangle(idx, idx + 1, idx + 2);
            mesh.add_triangle(idx, idx + 2, idx + 3);
            painter.add(egui::Shape::mesh(mesh));

            painter.line_segment(
                [Pos2::new(rect.left() + 1.0, rect.top() + 1.0), Pos2::new(rect.right() - 1.0, rect.top() + 1.0)],
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(p.accent_primary.r(), p.accent_primary.g(), p.accent_primary.b(), 100)),
            );
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, p.border_subtle));
        }

        let inner = rect.shrink2(Vec2::new(16.0, 12.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("EDICIÓN NATIVA CLEANROOM").size(10.0).color(p.accent_primary).strong());
                    ui.add_space(1.0);
                    ui.label(RichText::new("Pokémon Reloaded").size(21.0).color(p.text_primary).strong());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        status_dot(ui, if is_running { p.accent_primary } else if game_ok { p.accent_green } else { p.accent_red });
                        let exe_text = if let Some(exe) = game_exe {
                            exe.file_name().unwrap_or_default().to_string_lossy().to_string()
                        } else {
                            "Arrastra un archivo .ZIP aquí o ve al Importador".to_string()
                        };
                        ui.label(RichText::new(exe_text).size(12.0).color(if game_ok { p.text_secondary } else { p.accent_red }));
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if action_pill_button(ui, "Tabla de Tipos", false, p).clicked() {
                                self.show_type_chart = !self.show_type_chart;
                            }
                            if !game_ok {
                                if action_pill_button(ui, "Importar .ZIP", true, p).clicked() {
                                    self.switch_tab(Tab::Files);
                                }
                            } else {
                                let ready = game_ok && runner_found;
                                let (badge_bg, badge_border, badge_fg, badge_txt) = if is_running {
                                    (Color32::from_rgb(18, 56, 44), Color32::from_rgb(34, 197, 94), Color32::from_rgb(187, 247, 208), "EN EJECUCIÓN")
                                } else if ready {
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
        });
    }

    fn render_play_tab(&mut self, ui: &mut egui::Ui, runner_found: bool, p: &ThemePalette) {
        let (game_ok, game_exe, _) = self.cached_fs_status();
        let is_running = matches!(self.supervisor.status(), RunnerStatus::Running { .. } | RunnerStatus::Starting);

        self.draw_hero_banner(ui, game_ok, &game_exe, runner_found, is_running, p);
        ui.add_space(10.0);

        if !game_ok {
            Self::card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_kicker(ui, "PRIMEROS PASOS (ONBOARDING 1-2-3)", p.accent_primary);
                ui.add_space(4.0);
                ui.label(RichText::new("1. Arrastra tu archivo .zip oficial de Pokémon Reloaded sobre esta ventana o ábrelo en Importador.").size(12.0).color(p.text_secondary));
                ui.label(RichText::new("2. Elige tu tasa de FPS preferida (60 FPS recomendado o 120 FPS).").size(12.0).color(p.text_secondary));
                ui.label(RichText::new("3. Presiona INICIAR: tus partidas se respaldan automáticamente antes de abrir el juego.").size(12.0).color(p.text_secondary));
            });
            ui.add_space(10.0);
        }

        let mut sorted_saves = self.saves.clone();
        sorted_saves.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
        let active_save = self
            .selected_card_slot
            .and_then(|slot| sorted_saves.iter().find(|s| s.slot == slot).cloned())
            .or_else(|| sorted_saves.first().cloned());

        let wide_play = ui.available_width() >= 640.0;
        let card_min_h = (ui.available_height() - 102.0).clamp(320.0, 384.0);
        let col_count = if wide_play { 2 } else { 1 };
        ui.columns(col_count, |cols| {
            // Columna Izquierda: Ficha Viva de Entrenador (retrato grande + cuadrícula 3x2 de equipo)
            Self::card_frame(p).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                if wide_play {
                    ui.set_min_height(card_min_h);
                }

                ui.horizontal(|ui| {
                    section_kicker(ui, "FICHA DE ENTRENADOR", p.accent_secondary);
                    if sorted_saves.len() > 1 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let cur_slot = active_save.as_ref().map(|s| s.slot).unwrap_or(1);
                            let idx = sorted_saves.iter().position(|s| s.slot == cur_slot).unwrap_or(0);
                            if ui.small_button("▶").on_hover_text("Siguiente ranura").clicked() {
                                let next = (idx + 1) % sorted_saves.len();
                                self.selected_card_slot = Some(sorted_saves[next].slot);
                                self.cached_trainer_snapshot = None;
                                self.sprite_cache.reset_play_once();
                            }
                            if ui.small_button("◀").on_hover_text("Ranura anterior").clicked() {
                                let prev = if idx == 0 { sorted_saves.len() - 1 } else { idx - 1 };
                                self.selected_card_slot = Some(sorted_saves[prev].slot);
                                self.cached_trainer_snapshot = None;
                                self.sprite_cache.reset_play_once();
                            }
                            ui.label(RichText::new(format!("Ranura #{}", cur_slot)).size(11.0).color(p.text_muted));
                        });
                    }
                });
                ui.add_space(8.0);

                if let Some(save) = active_save {
                    let unsaved_changes = self
                        .stats
                        .last_known_save_hashes
                        .get(&save.slot)
                        .map(|h| h != &save.digest_hex)
                        .unwrap_or(true);
                    let snap = self.get_cached_trainer_snapshot(save.slot);
                    let now_t = ui.ctx().input(|i| i.time);

                    ui.horizontal(|ui| {
                        // Avatar grande del entrenador a la izquierda (.gif pausado en último frame o .png vivo)
                        let avatar_size = Vec2::new(108.0, 108.0);
                        let (av_rect, av_resp) = ui.allocate_exact_size(avatar_size, egui::Sense::hover());
                        if ui.is_rect_visible(av_rect) {
                            ui.painter().rect_filled(av_rect, 12.0, p.bg_control);
                            ui.painter().rect_stroke(av_rect, 12.0, Stroke::new(1.4_f32, p.accent_secondary.gamma_multiply(0.55)));
                        }
                        if let Some(ref sp_path) = snap.trainer_sprite_path {
                            if let Some((tex_id, sz, anim_on)) =
                                self.sprite_cache.get_texture(ui.ctx(), sp_path, now_t, false)
                            {
                                let inner = av_rect.shrink(6.0);
                                let aspect = (sz[0] as f32).max(1.0) / (sz[1] as f32).max(1.0);
                                let draw_sz = if aspect >= 1.0 {
                                    Vec2::new(inner.width(), (inner.width() / aspect).min(inner.height()))
                                } else {
                                    Vec2::new((inner.height() * aspect).min(inner.width()), inner.height())
                                };
                                let img_rect = Rect::from_center_size(inner.center(), draw_sz);
                                ui.painter().image(
                                    tex_id,
                                    img_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                if anim_on {
                                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
                                }
                            }
                        } else {
                            let c = av_rect.center();
                            ui.painter().circle_stroke(c, 24.0, Stroke::new(1.6_f32, p.border_subtle));
                            ui.painter().text(
                                c,
                                egui::Align2::CENTER_CENTER,
                                format!("#{}", save.slot),
                                egui::FontId::proportional(20.0),
                                p.accent_secondary,
                            );
                            av_resp.on_hover_text("Inicia esta partida una vez para capturar el sprite real de tu entrenador.");
                        }

                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                status_dot(ui, p.accent_secondary);
                                ui.label(RichText::new(&snap.trainer_name).size(18.0).color(p.text_primary).strong());
                                badge_chip(ui, &format!("Ranura #{}", save.slot), p.accent_secondary, p);
                                if unsaved_changes {
                                    badge_chip(ui, "Sin copia", p.accent_primary, p);
                                }
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if !snap.location.trim().is_empty() {
                                    badge_chip(ui, &snap.location, p.accent_green, p);
                                }
                                if let Some(caught) = snap.pokedex_caught {
                                    let seen_txt = snap
                                        .pokedex_seen
                                        .map(|s| format!("Pokédex {}/{}", caught, s))
                                        .unwrap_or_else(|| format!("Pokédex {}", caught));
                                    badge_chip(ui, &seen_txt, p.accent_primary, p);
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "Guardado: {}  •  {} KB",
                                    Self::format_relative_time(save.last_modified),
                                    (save.file_size + 1023) / 1024
                                ))
                                .size(11.5)
                                .color(p.text_muted),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if action_pill_button(ui, "Respaldar", false, p).clicked() {
                                    match SaveManager::create_automatic_backup(&save.path, &self.config.backups_dir) {
                                        Ok(bk) => {
                                            self.stats.last_known_save_hashes.insert(save.slot, save.digest_hex.clone());
                                            let _ = self.stats.save();
                                            self.backups = SaveManager::scan_backups(&self.config.backups_dir);
                                            self.notify(format!("Backup creado: {}", bk.file_name().unwrap_or_default().to_string_lossy()), false);
                                        }
                                        Err(e) => self.notify(format!("Error en respaldo: {}", e), true),
                                    }
                                }
                                if action_pill_button(ui, "Partidas", false, p).clicked() {
                                    self.switch_tab(Tab::Saves);
                                }
                                if self.cached_pkmn_count < pkmn_sprites::MAX_DEX_ID as usize {
                                    let label = format!("Sprites {}/1025", self.cached_pkmn_count);
                                    if action_pill_button(ui, &label, false, p).clicked() {
                                        pkmn_sprites::start_bulk_download_1025(Arc::clone(&self.sprite_pack_state));
                                        self.switch_tab(Tab::Files);
                                    }
                                }
                            });
                        });
                    });

                    // Cuadrícula 3x2 (3 arriba + 3 abajo = 6) para mostrar los Pokémon mucho más grandes
                    ui.add_space(10.0);
                    let data_dir = if self.config.game_path.is_file() {
                        self.config.game_path.parent().unwrap_or(self.config.game_path.as_path()).join("data")
                    } else {
                        self.config.game_path.join("data")
                    };
                    if !snap.party.is_empty() {
                        let pairs: Vec<(i32, bool)> = snap.party.iter().map(|m| (m.species, m.shiny)).collect();
                        pkmn_sprites::ensure_party_sprites_async(&pairs);

                        let avail_w = ui.available_width();
                        let col_gap = 8.0;
                        let slot_w = ((avail_w - col_gap * 2.0) / 3.0).clamp(84.0, 175.0);
                        let slot_h = 72.0;

                        for row in 0..2 {
                            if row == 1 {
                                ui.add_space(6.0);
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;
                                for col in 0..3 {
                                    let idx = row * 3 + col;
                                    let slot_sz = Vec2::new(slot_w, slot_h);
                                    let (r, resp) = ui.allocate_exact_size(slot_sz, egui::Sense::hover());

                                    if let Some(mon) = snap.party.get(idx) {
                                        if ui.is_rect_visible(r) {
                                            let brd_col = if mon.shiny { p.accent_primary } else { p.border_subtle };
                                            ui.painter().rect_filled(r, 10.0, p.bg_control);
                                            ui.painter().rect_stroke(r, 10.0, Stroke::new(1.2_f32, brd_col));
                                            ui.painter().text(
                                                Pos2::new(r.left() + 8.0, r.top() + 8.0),
                                                egui::Align2::LEFT_TOP,
                                                format!("#{}", mon.species),
                                                egui::FontId::proportional(9.5),
                                                p.text_muted,
                                            );
                                            if mon.shiny {
                                                ui.painter().text(
                                                    Pos2::new(r.right() - 8.0, r.top() + 8.0),
                                                    egui::Align2::RIGHT_TOP,
                                                    "★",
                                                    egui::FontId::proportional(11.0),
                                                    p.accent_primary,
                                                );
                                            }
                                        }
                                        let beat = ((now_t * 3.4 + (idx as f64) * 0.35) % 1.0) < 0.45;
                                        let hop_y = if beat { -2.5 } else { 0.5 };
                                        if let Some(pk_path) = resolve_pokemon_sprite(&data_dir, mon.species, mon.shiny) {
                                            if let Some((tid, _, _)) =
                                                self.sprite_cache.get_texture(ui.ctx(), &pk_path, now_t, true)
                                            {
                                                let img_sz = (slot_h - 18.0).min(slot_w - 18.0).min(56.0);
                                                let img_r = Rect::from_center_size(
                                                    Pos2::new(r.center().x, r.top() + 28.0 + hop_y),
                                                    Vec2::splat(img_sz),
                                                );
                                                ui.painter().image(
                                                    tid,
                                                    img_r,
                                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                    Color32::WHITE,
                                                );
                                            }
                                        }
                                        if mon.level > 0 {
                                            ui.painter().text(
                                                Pos2::new(r.center().x, r.bottom() - 9.0),
                                                egui::Align2::CENTER_CENTER,
                                                format!("Nv. {}", mon.level),
                                                egui::FontId::proportional(10.5),
                                                if mon.shiny { p.accent_primary } else { p.text_primary },
                                            );
                                        }
                                        resp.on_hover_text(format!(
                                            "Especie #{}{}  •  Nivel {}",
                                            mon.species,
                                            if mon.shiny { " ★ Shiny" } else { "" },
                                            mon.level.max(1)
                                        ));
                                    } else if ui.is_rect_visible(r) {
                                        ui.painter().rect_filled(r, 10.0, p.bg_control.gamma_multiply(0.55));
                                        ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, p.border_subtle.gamma_multiply(0.5)));
                                        ui.painter().circle_stroke(r.center(), 10.0, Stroke::new(1.0_f32, p.border_subtle.gamma_multiply(0.45)));
                                    }
                                }
                            });
                        }
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(85));
                    } else {
                        egui::Frame::none()
                            .fill(p.bg_control)
                            .stroke(Stroke::new(1.0_f32, p.border_subtle))
                            .rounding(egui::Rounding::same(8.0))
                            .inner_margin(egui::Margin::symmetric(12.0, 16.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Inicia partida una vez para capturar tu personaje exacto y tus 6 Pokémon.")
                                        .size(11.5)
                                        .color(p.text_secondary),
                                );
                            });
                    }
                    ui.add_space(8.0);
                } else {
                    ui.horizontal(|ui| {
                        status_dot(ui, p.accent_primary);
                        ui.label(RichText::new("Nueva aventura").size(15.5).color(p.text_primary).strong());
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Sin archivos .sav aún. Al guardar dentro del juego se activará la protección atómica.")
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add_space(36.0);
                }

                let play_summary = if self.stats.session_count > 0 {
                    format!(
                        "Tiempo jugado: {} ({} ses.)",
                        format_duration(self.stats.total_play_seconds),
                        self.stats.session_count
                    )
                } else {
                    "Sin sesiones aún".to_string()
                };
                let net_summary = if let Some(srv) = &self.lan_server {
                    let s = srv.snapshot();
                    format!("Red: Sala LAN :{} ({} jug.)", s.port, s.player_names.len())
                } else if self.config.online.enabled {
                    format!("Red: {} ({})", self.config.online.protocol, self.config.online.server)
                } else {
                    "Red: Modo local offline".to_string()
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(play_summary).size(11.0).color(p.text_muted));
                    ui.label(RichText::new("•").size(11.0).color(p.text_muted));
                    ui.label(
                        RichText::new(net_summary)
                            .size(11.0)
                            .color(if self.lan_server.is_some() { p.accent_green } else { p.text_muted }),
                    );
                });
            });

            // Columna Derecha: Pacing y Perfiles Rápidos con controles segmentados amplios
            let right_idx = if wide_play { 1 } else { 0 };
            if !wide_play {
                cols[0].add_space(10.0);
            }
            Self::card_frame(p).show(&mut cols[right_idx], |ui| {
                ui.set_width(ui.available_width());
                if wide_play {
                    ui.set_min_height(card_min_h);
                }

                section_kicker(ui, "RENDIMIENTO OPEN GMK", p.accent_primary);
                ui.add_space(10.0);

                let fps_idx = match self.config.fps_mode {
                    FpsMode::Native30 => 0,
                    FpsMode::Fps60 => 1,
                    FpsMode::Fps120 => 2,
                    FpsMode::AutoVsync => 3,
                    FpsMode::Uncapped => 4,
                };
                if let Some(pick) = segmented_control(
                    ui,
                    "play_fps_seg",
                    &["30 FPS", "60 FPS", "120 FPS", "VSync", "Libre"],
                    fps_idx,
                    p,
                ) {
                    self.config.fps_mode = match pick {
                        0 => FpsMode::Native30,
                        1 => FpsMode::Fps60,
                        2 => FpsMode::Fps120,
                        3 => FpsMode::AutoVsync,
                        _ => FpsMode::Uncapped,
                    };
                    let _ = self.config.save();
                }

                ui.add_space(14.0);
                if animated_toggle(ui, &mut self.config.show_fps, "Mostrar contador FPS (-F)", None, p) {
                    let _ = self.config.save();
                }

                ui.add_space(12.0);
                section_kicker(ui, "PERFIL VISUAL", p.text_muted);
                ui.add_space(6.0);
                let prof_idx = if !self.config.crt_enabled && !self.config.gb_enabled && self.config.fps_mode == FpsMode::Fps120 {
                    0
                } else if self.config.crt_enabled && !self.config.gb_enabled {
                    1
                } else {
                    2
                };
                if let Some(pick) = segmented_control(
                    ui,
                    "play_profile_seg",
                    &["Fluido 120 FPS", "Retro CRT", "Custom"],
                    prof_idx,
                    p,
                ) {
                    match pick {
                        0 => {
                            self.config.fps_mode = FpsMode::Fps120;
                            self.config.crt_enabled = false;
                            self.config.gb_enabled = false;
                            let _ = self.config.save();
                            let _ = ModsManager::sync_with_config(&self.config);
                            self.notify("Perfil Fluido 120 FPS aplicado.", false);
                        }
                        1 => {
                            self.config.fps_mode = FpsMode::Fps60;
                            self.config.crt_enabled = true;
                            self.config.gb_enabled = false;
                            let _ = self.config.save();
                            let _ = ModsManager::sync_with_config(&self.config);
                            self.notify("Perfil Retro CRT aplicado.", false);
                        }
                        _ => {}
                    }
                }

                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    let shader_label = match (self.config.crt_enabled, self.config.gb_enabled) {
                        (true, true) => "Filtros: CRT + DMG",
                        (true, false) => "Filtro: CRT Retro",
                        (false, true) => "Filtro: Game Boy DMG",
                        (false, false) => "Filtros: Nativos",
                    };
                    badge_chip(ui, shader_label, p.accent_secondary, p);
                    badge_chip(ui, self.config.renderer_backend.label(), p.accent_primary, p);
                });
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if action_pill_button(ui, "Configurar Shaders", false, p).clicked() {
                        self.switch_tab(Tab::Shaders);
                    }
                    if action_pill_button(ui, "Ajustes PC / Motor", false, p).clicked() {
                        self.switch_tab(Tab::Settings);
                    }
                });
            });
        });

        ui.add_space(12.0);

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

        if animated_play_button(ui, can_launch, is_running, btn_label, p).clicked() && can_launch {
            self.launch_game();
        }

        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Ctrl+Enter para iniciar • Arrastra .zip, .sav o .team aquí en cualquier momento")
                    .size(11.0)
                    .color(p.text_muted),
            );
        });

        if let RunnerStatus::Crashed { exit_code, error_summary } = self.supervisor.status().clone() {
            ui.add_space(10.0);
            Self::card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("OpenGMK finalizó con código {}", exit_code))
                            .color(p.accent_red)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_pill_button(ui, "Copiar reporte", false, p).clicked() {
                            let full_report = format!(
                                "Launcher v{} | ExitCode: {} | Cmd: {}\n\n{}",
                                env!("CARGO_PKG_VERSION"),
                                exit_code,
                                EngineSupervisor::build_command_preview(&self.config),
                                error_summary
                            );
                            ui.ctx().copy_text(full_report);
                            self.notify("Reporte técnico copiado al portapapeles.", false);
                        }
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(72.0).show(ui, |ui| {
                    ui.label(RichText::new(error_summary).monospace().size(11.0).color(p.text_secondary));
                });
            });
        }
    }

    fn render_saves_tab(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "PARTIDAS, BACKUPS Y EQUIPO CLEAN-ROOM", p.accent_secondary);
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                let bk_label = format!("Historial /backups ({})", self.backups.len());
                let cur_sub = if self.saves_subtab == SavesSubTab::ActiveSlots { 0 } else { 1 };
                if let Some(pick) = segmented_control(ui, "saves_subtab_seg", &["Ranuras activas", &bk_label], cur_sub, p) {
                    if pick == 1 {
                        self.backups = SaveManager::scan_backups(&self.config.backups_dir);
                        self.saves_subtab = SavesSubTab::BackupsHistory;
                    } else {
                        self.saves_subtab = SavesSubTab::ActiveSlots;
                    }
                }
                if action_pill_button(ui, "Respaldar todo", false, p).clicked() {
                    let res = SaveManager::backup_all_active_saves(&self.config.game_path, &self.config.backups_dir);
                    let ok = res.iter().filter(|r| r.is_ok()).count();
                    for s in &self.saves {
                        self.stats.last_known_save_hashes.insert(s.slot, s.digest_hex.clone());
                    }
                    let _ = self.stats.save();
                    self.backups = SaveManager::scan_backups(&self.config.backups_dir);
                    self.notify(format!("Se crearon {} copias en /backups.", ok), false);
                }
                if action_pill_button(ui, "Exportar .ZIP portátil", false, p).clicked() {
                    if let Some(out) = rfd::FileDialog::new()
                        .set_file_name("reloaded_partidas_portatil.zip")
                        .add_filter("ZIP", &["zip"])
                        .save_file()
                    {
                        match SaveManager::export_portable_saves_zip(&self.config.game_path, &self.config.backups_dir, &out) {
                            Ok(n) => self.notify(format!("Paquete exportado con {} archivos.", n), false),
                            Err(e) => self.notify(format!("Error exportando: {}", e), true),
                        }
                    }
                }
                if action_pill_button(ui, "Importar .sav", false, p).clicked() {
                    if let Some(src) = rfd::FileDialog::new().add_filter("Partida", &["sav"]).pick_file() {
                        let slot = self.clone_target_slot.clamp(1, 10);
                        match SaveManager::clone_save_slot(&src, &self.config.game_path, slot) {
                            Ok(_) => {
                                self.refresh_all();
                                self.notify(format!("Partida importada en Ranura #{}.", slot), false);
                            }
                            Err(e) => self.notify(format!("Error importando: {}", e), true),
                        }
                    }
                }
                if action_pill_button(ui, "Validar .TEAM", false, p).clicked() {
                    if let Some(src) = rfd::FileDialog::new().add_filter("Equipo Reloaded", &["team", "TEAM"]).pick_file() {
                        self.inspect_team_file(&src);
                    }
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Filtro:").size(12.0).color(p.text_muted));
                ui.add(egui::TextEdit::singleline(&mut self.saves_filter).desired_width(180.0).hint_text("Ranura, nota o hash..."));
                ui.add_space(8.0);
                ui.label(RichText::new("Ranura destino:").size(12.0).color(p.text_muted));
                ui.add(egui::DragValue::new(&mut self.clone_target_slot).range(1..=10));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_pill_button(ui, "Abrir /backups", false, p).clicked() {
                        let _ = std::fs::create_dir_all(&self.config.backups_dir);
                        let _ = std::process::Command::new("explorer").arg(&self.config.backups_dir).spawn();
                    }
                    if action_pill_button(ui, "Abrir /game", false, p).clicked() {
                        let _ = std::process::Command::new("explorer").arg(&self.config.game_path).spawn();
                    }
                });
            });

            if let Some(team_msg) = &self.last_team_report {
                ui.add_space(6.0);
                ui.label(RichText::new(team_msg).size(12.0).color(p.accent_primary).strong());
            }

            ui.add_space(6.0);
            if animated_toggle(
                ui,
                &mut self.config.auto_backup_saves,
                "Respaldo atómico automático antes de iniciar",
                None,
                p,
            ) {
                let _ = self.config.save();
            }
        });

        ui.add_space(10.0);
        let q = self.saves_filter.trim().to_lowercase();

        match self.saves_subtab {
            SavesSubTab::ActiveSlots => {
                if self.saves.is_empty() {
                    Self::card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("No hay archivos .sav en la carpeta del juego.").size(12.5).color(p.text_secondary));
                    });
                } else {
                    for save in self.saves.clone() {
                        let note = self.stats.slot_notes.get(&save.slot).cloned().unwrap_or_default();
                        if !q.is_empty()
                            && !format!("ranura {}", save.slot).contains(&q)
                            && !save.digest_hex.to_lowercase().contains(&q)
                            && !note.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        let stripe_col = match save.slot % 4 {
                            1 => p.accent_secondary,
                            2 => p.accent_primary,
                            3 => p.accent_green,
                            _ => Color32::from_rgb(192, 132, 252),
                        };

                        Self::card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                status_dot(ui, stripe_col);
                                ui.label(RichText::new(format!("Ranura #{}", save.slot)).strong().size(14.0).color(p.text_primary));
                                ui.label(
                                    RichText::new(format!(
                                        "•  {} KB  •  {}",
                                        (save.file_size + 1023) / 1024,
                                        Self::format_relative_time(save.last_modified)
                                    ))
                                    .size(12.0)
                                    .color(p.text_secondary),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if action_pill_button(ui, "Papelera", false, p).clicked() {
                                        self.pending_confirm = Some(PendingConfirm::TrashSave {
                                            save_path: save.path.clone(),
                                            slot: save.slot,
                                        });
                                    }
                                    if action_pill_button(ui, &format!("Clonar a #{}", self.clone_target_slot), false, p).clicked() {
                                        match SaveManager::clone_save_slot(&save.path, &self.config.game_path, self.clone_target_slot) {
                                            Ok(_) => {
                                                self.refresh_all();
                                                self.notify(format!("Ranura #{} clonada en Ranura #{}.", save.slot, self.clone_target_slot), false);
                                            }
                                            Err(e) => self.notify(format!("Error clonando: {}", e), true),
                                        }
                                    }
                                    if action_pill_button(ui, "Respaldar", true, p).clicked() {
                                        match SaveManager::create_automatic_backup(&save.path, &self.config.backups_dir) {
                                            Ok(bk) => {
                                                self.stats.last_known_save_hashes.insert(save.slot, save.digest_hex.clone());
                                                let _ = self.stats.save();
                                                self.backups = SaveManager::scan_backups(&self.config.backups_dir);
                                                self.notify(format!("Backup creado: {}", bk.file_name().unwrap_or_default().to_string_lossy()), false);
                                            }
                                            Err(e) => self.notify(format!("Error: {}", e), true),
                                        }
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Nota:").size(11.5).color(p.text_muted));
                                let mut edit_note = note;
                                if ui.add(egui::TextEdit::singleline(&mut edit_note).desired_width(260.0).hint_text("Ej. Antes de Liga Pokémon...")).changed() {
                                    self.stats.slot_notes.insert(save.slot, edit_note);
                                    let _ = self.stats.save();
                                }
                                let preview = if save.digest_hex.len() >= 14 { &save.digest_hex[..14] } else { &save.digest_hex };
                                ui.label(RichText::new(format!("SHA-256: {}...", preview)).size(11.0).monospace().color(p.text_muted));
                            });
                        });
                        ui.add_space(8.0);
                    }
                }
            }
            SavesSubTab::BackupsHistory => {
                if self.backups.is_empty() {
                    Self::card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Todavía no hay copias en /backups.").size(12.5).color(p.text_secondary));
                    });
                } else {
                    for bk in self.backups.clone() {
                        if !q.is_empty()
                            && !bk.file_name.to_lowercase().contains(&q)
                            && !bk.digest_hex.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        let is_pinned = self.stats.pinned_backups.contains(&bk.file_name);
                        Self::card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                status_dot(ui, if is_pinned { p.accent_primary } else { p.accent_green });
                                ui.label(RichText::new(&bk.file_name).size(12.5).color(p.text_primary).strong());
                                ui.label(
                                    RichText::new(format!(
                                        "({} KB • {})",
                                        (bk.file_size + 1023) / 1024,
                                        Self::format_relative_time(bk.last_modified)
                                    ))
                                    .size(11.5)
                                    .color(p.text_secondary),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let slot = bk.inferred_slot.unwrap_or(self.clone_target_slot).clamp(1, 10);
                                    let btn_lbl = if bk.inferred_slot.is_some() {
                                        format!("Restaurar a #{}", slot)
                                    } else {
                                        format!("Restaurar en destino #{}", slot)
                                    };
                                    if action_pill_button(ui, &btn_lbl, false, p)
                                        .on_hover_text(if bk.inferred_slot.is_some() {
                                            "Restaura en su ranura original detectada."
                                        } else {
                                            "No se detectó ranura en el nombre; usará la 'Ranura destino' seleccionada arriba."
                                        })
                                        .clicked()
                                    {
                                        self.pending_confirm = Some(PendingConfirm::RestoreBackup {
                                            backup_path: bk.path.clone(),
                                            backup_name: bk.file_name.clone(),
                                            target_slot: slot,
                                        });
                                    }
                                    if action_pill_button(ui, if is_pinned { "Protegido" } else { "Proteger" }, is_pinned, p).clicked() {
                                        let now_pin = self.stats.toggle_pin_backup(&bk.file_name);
                                        self.notify(
                                            if now_pin { "Backup protegido contra limpieza automática." } else { "Protección retirada." },
                                            false,
                                        );
                                    }
                                });
                            });
                            let preview = if bk.digest_hex.len() >= 16 { &bk.digest_hex[..16] } else { &bk.digest_hex };
                            ui.label(RichText::new(format!("SHA-256: {}...", preview)).size(10.5).monospace().color(p.text_muted));
                        });
                        ui.add_space(6.0);
                    }
                }
            }
        }
    }

    fn render_files_tab(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "IMPORTADOR ASÍNCRONO (.ZIP Y .7Z)", p.accent_primary);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Extrae tu archivo .zip o .7z oficial de Pokémon Reloaded sin congelar el launcher o suéltalo directamente sobre la ventana.")
                    .size(12.5)
                    .color(p.text_secondary),
            );
            ui.add_space(10.0);

            if let Some(arc) = &self.async_import {
                let mut cancel_req = false;
                if let Ok(guard) = arc.lock() {
                    let (frac, cap) = if guard.total_files > 0 {
                        let f = guard.done_files as f32 / guard.total_files as f32;
                        (
                            f,
                            format!(
                                "Extrayendo {}/{} ({:.0}%) — {}",
                                guard.done_files,
                                guard.total_files,
                                f * 100.0,
                                guard.current_file
                            ),
                        )
                    } else {
                        (
                            0.5,
                            format!(
                                "Extrayendo archivo {} — {}",
                                guard.done_files,
                                guard.current_file
                            ),
                        )
                    };
                    animated_progress_bar(ui, frac, &cap, p);
                    ui.add_space(6.0);
                    let already_canceling = guard.cancel.load(std::sync::atomic::Ordering::Relaxed);
                    if action_pill_button(
                        ui,
                        if already_canceling { "Cancelando..." } else { "Cancelar extracción" },
                        false,
                        p,
                    )
                    .clicked()
                        && !already_canceling
                    {
                        cancel_req = true;
                    }
                    if cancel_req {
                        guard.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                ui.add_space(10.0);
            } else {
                let local_archives = self.get_cached_local_archives();

                for arch in local_archives.iter().take(3) {
                    ui.horizontal(|ui| {
                        status_dot(ui, p.accent_green);
                        ui.label(RichText::new(arch.file_name().unwrap_or_default().to_string_lossy()).size(12.5).color(p.text_primary).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if action_pill_button(ui, "Extraer en /game", true, p).clicked() {
                                self.async_import = Some(GameImporter::start_async_zip_extract(
                                    arch.clone(),
                                    self.config.game_path.clone(),
                                ));
                            }
                        });
                    });
                    ui.add_space(4.0);
                }

                ui.add_space(4.0);
                if action_pill_button(ui, "Seleccionar archivo .ZIP o .7Z...", false, p).clicked() {
                    if let Some(file_path) = rfd::FileDialog::new()
                        .add_filter("Archivos comprimidos", &["zip", "7z"])
                        .pick_file()
                    {
                        self.async_import = Some(GameImporter::start_async_zip_extract(
                            file_path,
                            self.config.game_path.clone(),
                        ));
                    }
                }
            }
        });

        ui.add_space(12.0);

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "CACHÉ E INTEGRIDAD DE ARCHIVOS", p.accent_secondary);
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Hash registrado: {}",
                    if self.cache.last_zip_or_dir_hash.is_empty() { "Ninguno" } else { &self.cache.last_zip_or_dir_hash }
                ))
                .size(12.0)
                .monospace()
                .color(p.text_secondary),
            );
            ui.label(RichText::new(format!("Recursos validados: {}", self.cache.asset_count)).size(12.5).color(p.text_secondary));
            if let Some((cnt, crc)) = &self.dir_manifest_summary {
                ui.label(RichText::new(format!("Escaneo en /game: {} archivos • Manifiesto CRC {}", cnt, crc)).size(12.0).color(p.accent_green));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if action_pill_button(ui, "Verificar manifiesto /game", false, p).clicked() {
                    let (cnt, crc) = GameImporter::compute_dir_manifest_crc(&self.config.game_path);
                    self.dir_manifest_summary = Some((cnt, crc.clone()));
                    let _ = self.cache.mark_validated(crc, cnt);
                    self.notify(format!("Carpeta /game verificada ({} archivos).", cnt), false);
                }
                if action_pill_button(ui, "Invalidar caché", false, p).clicked() {
                    self.cache.is_validated = false;
                    let _ = self.cache.save();
                    self.notify("Caché reiniciada.", false);
                }
            });
        });

        ui.add_space(12.0);

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "PAQUETE Y MOTOR ONLINE / LAN", p.accent_green);
            ui.add_space(6.0);
            let game_dir = if self.config.game_path.is_file() {
                self.config.game_path.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf()
            } else {
                self.config.game_path.clone()
            };
            let bin_dir = online_sync::resolve_bin_dir(&self.config.runner_path);
            let has_motor = EngineSupervisor::resolve_online_runner_path(&self.config.runner_path).is_some();
            let has_pack = game_dir.join("online.paquete").is_file();
            let has_world = game_dir.join("data/text/mundo.txt").is_file();
            let has_sfx = game_dir.join("musica.sf2").is_file();
            ui.label(
                RichText::new(format!(
                    "Estado: motor64 [{}] • online.paquete [{}] • mundo.txt [{}] • musica.sf2 [{}]",
                    if has_motor { "OK" } else { "Falta" },
                    if has_pack { "OK" } else { "Falta" },
                    if has_world { "OK" } else { "Falta" },
                    if has_sfx { "OK" } else { "Opcional" }
                ))
                .size(12.0)
                .color(if has_motor && has_pack && has_world { p.accent_green } else { p.text_secondary }),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if action_pill_button(ui, "Importar motor Online (.exe)...", false, p).clicked() {
                    if let Some(src) = rfd::FileDialog::new()
                        .add_filter("Motor / Ejecutable Online (.exe)", &["exe"])
                        .pick_file()
                    {
                        self.import_online_exe_or_fetch(&src);
                    }
                }
                if action_pill_button(ui, "Importar archivo (.paquete / .txt / .sf2)...", false, p).clicked() {
                    if let Some(src) = rfd::FileDialog::new()
                        .add_filter("Archivos Online", &["paquete", "txt", "sf2"])
                        .pick_file()
                    {
                        match online_sync::import_local_online_file(&src, &self.config.game_path) {
                            Ok(msg) => self.notify(msg, false),
                            Err(e) => self.notify(e, true),
                        }
                    }
                }
                if action_pill_button(ui, "Descargar Pack + Motor (SHA-256)", true, p).clicked() {
                    online_sync::sync_online_pack_to_game(
                        self.config.game_path.clone(),
                        bin_dir,
                        Arc::clone(&self.online_pack_state),
                    );
                }
            });

            let mut sync_finished = false;
            if let Ok(st) = self.online_pack_state.lock() {
                match &*st {
                    OnlinePackSyncState::Idle => {}
                    OnlinePackSyncState::Syncing(m) => {
                        self.recorded_bin_pack = false;
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
                        ui.label(RichText::new(m).size(11.5).color(p.accent_secondary));
                    }
                    OnlinePackSyncState::Done(m) => {
                        sync_finished = true;
                        ui.label(RichText::new(m).size(11.5).color(p.accent_green).strong());
                    }
                    OnlinePackSyncState::Error(e) => {
                        ui.label(RichText::new(e).size(11.5).color(p.accent_red));
                    }
                }
            }
            if sync_finished && !self.recorded_bin_pack {
                let bdir = Self::local_bin_dir();
                let n = self.cache.record_bin_hashes(&bdir);
                if n > 0 {
                    let _ = self.cache.save();
                }
                self.bin_integrity = self.cache.verify_bin_hashes_offline(&bdir);
                self.recorded_bin_pack = true;
            }
        });

        ui.add_space(10.0);
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "SPRITES POKÉMON PROPIOS DEL LAUNCHER (1..=1025)", p.accent_primary);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Descarga y guarda los 1,025 sprites Pokémon locales en sprites/pokemon/ para mostrar tu equipo en Ficha de Entrenador sin depender de archivos externos.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
            ui.add_space(8.0);
            let prog = self.sprite_pack_state.lock().map(|g| g.clone()).unwrap_or_default();
            if prog.running {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
                let frac = (prog.done as f32 / (prog.total.max(1) as f32)).clamp(0.0, 1.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui(egui::vec2((ui.available_width() - 96.0).max(160.0), 26.0), |ui| {
                        animated_progress_bar(
                            ui,
                            frac,
                            &format!("Descargando {}/{} sprites Pokémon ({:.0}%)...", prog.done, prog.total, frac * 100.0),
                            p,
                        );
                    });
                    if action_pill_button(ui, "Cancelar", false, p).clicked() {
                        prog.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        self.notify("Cancelando descarga de sprites...", false);
                    }
                });
            } else {
                if prog.finished_msg.is_some() {
                    self.cached_pkmn_count =
                        pkmn_sprites::count_cached_base_sprites(&pkmn_sprites::sprites_root_dir());
                }
                ui.horizontal_wrapped(|ui| {
                    badge_chip(
                        ui,
                        &format!("En caché local: {}/1025", self.cached_pkmn_count),
                        if self.cached_pkmn_count >= 1025 { p.accent_green } else { p.accent_primary },
                        p,
                    );
                    if action_pill_button(ui, "Descargar Pack 1025 Sprites Pokémon", true, p).clicked() {
                        pkmn_sprites::start_bulk_download_1025(Arc::clone(&self.sprite_pack_state));
                    }
                    if action_pill_button(ui, "Abrir sprites/", false, p).clicked() {
                        let root = pkmn_sprites::sprites_root_dir();
                        let _ = std::fs::create_dir_all(&root);
                        let _ = std::process::Command::new("explorer").arg(root).spawn();
                    }
                });
                if let Some(msg) = &prog.finished_msg {
                    ui.add_space(4.0);
                    ui.label(RichText::new(msg).size(11.5).color(p.accent_green).strong());
                }
            }
        });
    }

    fn render_shaders_tab(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        draw_shader_preview_split(
            ui,
            self.config.crt_enabled,
            self.config.crt_curvature,
            self.config.crt_scanline,
            self.config.crt_vignette,
            self.config.crt_brightness,
            self.config.gb_enabled,
            &mut self.shader_split_ratio,
            p,
        );
        ui.add_space(10.0);

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "FILTRO CRT RETRO (OPENGMK)", p.accent_secondary);
            ui.add_space(4.0);
            animated_toggle(
                ui,
                &mut self.config.crt_enabled,
                "Activar efecto CRT Retro",
                Some("Arrastra el divisor del monitor de arriba para comparar Nativo vs CRT"),
                p,
            );

            if self.config.crt_enabled {
                ui.add_space(8.0);
                ui.columns(2, |cols| {
                    cols[0].horizontal(|ui| {
                        ui.label(RichText::new("Curvatura:").size(12.0).color(p.text_secondary));
                        ui.add(egui::Slider::new(&mut self.config.crt_curvature, 0.0..=0.10).step_by(0.005));
                    });
                    cols[1].horizontal(|ui| {
                        ui.label(RichText::new("Scanlines:").size(12.0).color(p.text_secondary));
                        ui.add(egui::Slider::new(&mut self.config.crt_scanline, 0.0..=0.80).step_by(0.05));
                    });
                });
                ui.columns(2, |cols| {
                    cols[0].horizontal(|ui| {
                        ui.label(RichText::new("Viñeta:").size(12.0).color(p.text_secondary));
                        ui.add(egui::Slider::new(&mut self.config.crt_vignette, 0.0..=0.50).step_by(0.02));
                    });
                    cols[1].horizontal(|ui| {
                        ui.label(RichText::new("Brillo:").size(12.0).color(p.text_secondary));
                        ui.add(egui::Slider::new(&mut self.config.crt_brightness, 0.70..=1.35).step_by(0.05));
                    });
                });
                ui.columns(2, |cols| {
                    cols[0].horizontal(|ui| {
                        ui.label(RichText::new("Aberración:").size(12.0).color(p.text_secondary));
                        ui.add(egui::Slider::new(&mut self.config.crt_aberration, 0.0..=0.01).step_by(0.0005));
                    });
                    cols[1].horizontal(|ui| {
                        ui.label(RichText::new("Saturación:").size(12.0).color(p.text_secondary));
                        ui.add(egui::Slider::new(&mut self.config.crt_saturation, 0.50..=1.50).step_by(0.05));
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Presets:").size(12.0).color(p.text_muted));
                    if action_pill_button(ui, "Sutil", false, p).clicked() {
                        self.config.crt_curvature = 0.02;
                        self.config.crt_scanline = 0.20;
                        self.config.crt_vignette = 0.08;
                        self.config.crt_brightness = 1.05;
                        self.mark_config_dirty();
                    }
                    if action_pill_button(ui, "TV Clásica", false, p).clicked() {
                        self.config.crt_curvature = 0.04;
                        self.config.crt_scanline = 0.35;
                        self.config.crt_vignette = 0.14;
                        self.config.crt_brightness = 1.08;
                        self.mark_config_dirty();
                    }
                    if action_pill_button(ui, "Arcade", false, p).clicked() {
                        self.config.crt_curvature = 0.07;
                        self.config.crt_scanline = 0.55;
                        self.config.crt_vignette = 0.24;
                        self.config.crt_brightness = 1.12;
                        self.mark_config_dirty();
                    }
                    if action_pill_button(ui, "Streaming Limpio", false, p).clicked() {
                        self.config.crt_enabled = false;
                        self.config.gb_enabled = false;
                        self.config.fps_mode = FpsMode::Fps60;
                        self.mark_config_dirty();
                    }
                });
            }
        });

        ui.add_space(10.0);

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "PALETA RETRO Y MODS EN GAME/MODS/", p.accent_green);
            ui.add_space(4.0);
            animated_toggle(
                ui,
                &mut self.config.gb_enabled,
                "Filtro Game Boy Clásico (DMG Monocromo)",
                Some("Convierte la paleta de salida a los 4 tonos verde oliva clásicos"),
                p,
            );

            ui.add_space(8.0);
            if !self.custom_mods.is_empty() {
                ui.label(RichText::new("Mods adicionales detectados:").size(12.0).color(p.text_secondary).strong());
                ui.add_space(4.0);
                for mut m in self.custom_mods.clone() {
                    if animated_toggle(ui, &mut m.enabled, &m.display_name, Some(&m.folder_name), p) {
                        let _ = ModsManager::set_custom_mod_enabled(&m.mod_ini_path, m.enabled);
                        self.custom_mods = ModsManager::scan_custom_mods(&self.config.game_path);
                    }
                }
                ui.add_space(6.0);
            }

            ui.horizontal(|ui| {
                if action_pill_button(ui, "Guardar y aplicar shaders", true, p).clicked() {
                    let _ = self.config.save();
                    match ModsManager::sync_with_config(&self.config) {
                        Ok(_) => self.notify("Shaders y mods sincronizados en game/mods/.", false),
                        Err(e) => self.notify(format!("Error aplicando shaders: {}", e), true),
                    }
                }
                if action_pill_button(ui, "Importar mod .ZIP / .7Z", false, p).clicked() {
                    if let Some(zip) = rfd::FileDialog::new().add_filter("Mod Pack", &["zip", "7z"]).pick_file() {
                        match GameImporter::extract_mod_zip(&zip, &self.config.game_path) {
                            Ok(n) => {
                                self.custom_mods = ModsManager::scan_custom_mods(&self.config.game_path);
                                self.notify(format!("Pack de mod instalado ({} archivos).", n), false);
                            }
                            Err(e) => self.notify(format!("Error instalando mod: {}", e), true),
                        }
                    }
                }
                if action_pill_button(ui, "Abrir game/mods/", false, p).clicked() {
                    let dir = ModsManager::mods_root(&self.config.game_path);
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(dir).spawn();
                }
            });
        });
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &ThemePalette) {
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let cur_sub = if self.settings_subtab == SettingsSubTab::EngineAndTheme { 0 } else { 1 };
            if let Some(pick) = segmented_control(ui, "settings_subtab_seg", &["General y Motor", "Actualizaciones"], cur_sub, p) {
                self.settings_subtab = if pick == 0 {
                    SettingsSubTab::EngineAndTheme
                } else {
                    SettingsSubTab::Updates
                };
            }
        });
        ui.add_space(10.0);

        match self.settings_subtab {
            SettingsSubTab::EngineAndTheme => self.render_settings_general(ui, ctx, p),
            SettingsSubTab::Updates => self.render_settings_updates(ui, p),
        }
    }

    fn render_settings_general(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &ThemePalette) {
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "APARIENCIA Y TEMA", p.accent_primary);
            ui.add_space(8.0);

            let labels: Vec<&str> = ThemePreset::ALL.iter().map(|t| t.label()).collect();
            let cur_idx = ThemePreset::ALL
                .iter()
                .position(|&t| t == self.config.theme)
                .unwrap_or(0);
            if let Some(pick) = segmented_control(ui, "theme_preset_seg", &labels, cur_idx, p) {
                let preset = ThemePreset::ALL[pick];
                self.config.theme = preset;
                let new_pal = ThemePalette::from_preset(preset);
                Self::apply_theme(ctx, &new_pal);
                let _ = self.config.save();
            }
        });

        ui.add_space(10.0);

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "DIAGNÓSTICO DE HARDWARE NATIVO (WIN32 / DXGI)", p.accent_green);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                badge_chip(ui, &format!("{} hilos CPU", self.hw_info.cpu_threads), p.accent_secondary, p);
                let avail_gb = (self.hw_info.avail_ram_mb as f32) / 1024.0;
                let total_gb = (self.hw_info.total_ram_mb as f32) / 1024.0;
                badge_chip(ui, &format!("RAM libre {:.1} / {:.1} GB", avail_gb, total_gb), p.accent_green, p);
                if self.hw_info.vram_mb > 0 {
                    badge_chip(ui, &format!("VRAM {} MB", self.hw_info.vram_mb), p.accent_primary, p);
                }
                if self.hw_info.is_dedicated_gpu {
                    badge_chip(ui, "GPU Dedicada OK", p.accent_green, p);
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("GPU detectada: {}", self.hw_info.gpu_name))
                        .size(12.0)
                        .color(p.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_pill_button(ui, "Auto-configurar según mi PC", true, p).clicked() {
                        let (fps, backend, reason) = self.hw_info.recommend_profile();
                        self.config.fps_mode = fps;
                        self.config.renderer_backend = backend;
                        let _ = self.config.save();
                        self.notify(reason, false);
                    }
                });
            });
        });

        ui.add_space(10.0);

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "RUTAS Y MOTOR OPENGMK", p.accent_secondary);
            ui.add_space(8.0);

            ui.label(RichText::new("Carpeta de datos del juego").size(12.0).color(p.text_secondary));
            ui.horizontal(|ui| {
                let mut str_val = self.config.game_path.to_string_lossy().to_string();
                let edit = egui::TextEdit::singleline(&mut str_val).desired_width(ui.available_width() - 108.0);
                if ui.add(edit).changed() {
                    self.config.game_path = PathBuf::from(str_val);
                }
                if action_pill_button(ui, "Examinar...", false, p).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.config.game_path = dir;
                        self.refresh_all();
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(RichText::new("Ejecutable OpenGMK (gm8emulator.exe)").size(12.0).color(p.text_secondary));
            ui.horizontal(|ui| {
                let mut str_val = self.config.runner_path.to_string_lossy().to_string();
                let edit = egui::TextEdit::singleline(&mut str_val).desired_width(ui.available_width() - 108.0);
                if ui.add(edit).changed() {
                    self.config.runner_path = PathBuf::from(str_val);
                }
                if action_pill_button(ui, "Examinar...", false, p).clicked() {
                    if let Some(file) = rfd::FileDialog::new().add_filter("Ejecutable", &["exe"]).pick_file() {
                        self.config.runner_path = file;
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(RichText::new("Carpeta de copias de seguridad (/backups)").size(12.0).color(p.text_secondary));
            ui.horizontal(|ui| {
                let mut str_val = self.config.backups_dir.to_string_lossy().to_string();
                let edit = egui::TextEdit::singleline(&mut str_val).desired_width(ui.available_width() - 108.0);
                if ui.add(edit).changed() {
                    self.config.backups_dir = PathBuf::from(str_val);
                }
                if action_pill_button(ui, "Examinar...", false, p).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.config.backups_dir = dir;
                        self.refresh_all();
                    }
                }
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Prioridad en Windows:").size(12.0).color(p.text_secondary));
                let prio_idx = if self.config.process_priority == ProcessPriority::AboveNormal { 1 } else { 0 };
                if let Some(pick) = segmented_control(ui, "win_prio_seg", &["Normal", "Alta (Above Normal)"], prio_idx, p) {
                    self.config.process_priority = if pick == 1 {
                        ProcessPriority::AboveNormal
                    } else {
                        ProcessPriority::Normal
                    };
                }
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Motor Gráfico:").size(12.0).color(p.text_secondary));
                let backends: Vec<&str> = RendererBackend::ALL.iter().map(|b| b.label()).collect();
                let b_idx = RendererBackend::ALL
                    .iter()
                    .position(|&b| b == self.config.renderer_backend)
                    .unwrap_or(0);
                if let Some(pick) = segmented_control(ui, "gfx_backend_seg", &backends, b_idx, p) {
                    self.config.renderer_backend = RendererBackend::ALL[pick];
                    let _ = self.config.save();
                }
            });

            ui.add_space(6.0);
            animated_toggle(
                ui,
                &mut self.config.soundfont_enabled,
                "Audio MIDI mejorado (musica.sf2 oficial)",
                Some("Inyecta musica.sf2 o SoundFont .sf2 personalizado vía OPENGMK_SOUNDFONT en todos los modos"),
                p,
            );
            if self.config.soundfont_enabled {
                ui.horizontal_wrapped(|ui| {
                    let sf_txt = if let Some(ref custom) = self.config.custom_soundfont {
                        format!(
                            "SoundFont activo: {}",
                            custom.file_name().and_then(|n| n.to_str()).unwrap_or("personalizado.sf2")
                        )
                    } else {
                        let gdir = if self.config.game_path.is_file() {
                            self.config.game_path.parent().unwrap_or_else(|| std::path::Path::new("."))
                        } else {
                            self.config.game_path.as_path()
                        };
                        if gdir.join("musica.sf2").is_file() {
                            "SoundFont activo: game/musica.sf2 (Oficial)".to_string()
                        } else {
                            "Falta musica.sf2 (descárgalo en Online & LAN o elige un .sf2)".to_string()
                        }
                    };
                    ui.label(RichText::new(sf_txt).size(11.5).color(p.text_muted));
                    if action_pill_button(ui, "Elegir .sf2...", false, p).clicked() {
                        if let Some(sf) = rfd::FileDialog::new().add_filter("SoundFont (.sf2)", &["sf2"]).pick_file() {
                            self.config.custom_soundfont = Some(sf);
                            let _ = self.config.save();
                            self.notify("SoundFont .sf2 personalizado asignado.", false);
                        }
                    }
                    if self.config.custom_soundfont.is_some()
                        && action_pill_button(ui, "Usar oficial", false, p).clicked()
                    {
                        self.config.custom_soundfont = None;
                        let _ = self.config.save();
                    }
                });
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Retención máxima de backups por ranura:").size(12.0).color(p.text_secondary));
                ui.add(egui::Slider::new(&mut self.config.backup_retention_limit, 5..=50));
            });

            ui.add_space(6.0);
            if animated_toggle(ui, &mut self.config.minimize_to_tray, "Al cerrar (×), ocultar en bandeja del sistema (^)", None, p) {
                let _ = self.config.save();
            }
            animated_toggle(ui, &mut self.config.strict_data_check, "Verificación estricta de integridad (-s)", None, p);
            animated_toggle(ui, &mut self.config.show_console, "Mostrar consola técnica de OpenGMK (debug)", None, p);
            animated_toggle(ui, &mut self.config.remember_window, "Recordar tamaño y última pestaña", None, p);

            ui.add_space(6.0);
            ui.label(RichText::new("Flags adicionales para OpenGMK (opcional)").size(12.0).color(p.text_secondary));
            ui.add(egui::TextEdit::singleline(&mut self.config.extra_args).desired_width(ui.available_width()).hint_text("Ej. -S -v"));

            ui.add_space(8.0);
            let cmd_preview = EngineSupervisor::build_command_preview(&self.config);
            ui.label(RichText::new(format!("Comando: {}", cmd_preview)).size(10.5).monospace().color(p.text_muted));

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if action_pill_button(ui, "Guardar configuración", true, p).clicked() {
                    match self.config.save() {
                        Ok(()) => {
                            self.refresh_all();
                            self.notify("Configuración guardada.", false);
                        }
                        Err(e) => self.notify(format!("Error guardando: {}", e), true),
                    }
                }
                if action_pill_button(ui, "Acceso Launcher", false, p).clicked() {
                    self.create_desktop_shortcut(false);
                }
                if action_pill_button(ui, "Acceso Jugar Directo (Icono original)", false, p).clicked() {
                    self.create_desktop_shortcut(true);
                }
                if action_pill_button(ui, "Restablecer valores", false, p).clicked() {
                    self.pending_confirm = Some(PendingConfirm::ResetSettings);
                }
            });
        });
    }

    fn render_settings_gamepad(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        // Capturar pulsación directa de teclado si el usuario está remapeando en 1 clic
        if let Some((vk, new_key)) = self.gamepad_visual.poll_captured_key(ui.ctx()) {
            if let Some(b) = self.control_bindings.iter_mut().find(|b| b.source_vk == vk) {
                b.target_key = new_key.clone();
                let lbl = b.label;
                let _ = controls::save_bindings(&self.config.game_path, &self.control_bindings);
                self.notify(format!("{} → [{}] guardado en controls.conf", lbl, new_key), false);
            }
        }

        // Tarjeta 1: Visor Gráfico Interactivo con Iluminación en Tiempo Real
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_kicker(ui, "VISOR DE MANDO EN VIVO (XBOX / PS4-5 / SWITCH / GENÉRICO)", p.accent_green);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_pill_button(ui, "Reescanear", false, p).clicked() {
                        if let Some(m) = self.gamepad_monitor.as_mut() {
                            m.refresh_pads();
                        }
                    }
                });
            });
            ui.add_space(6.0);

            let (pads_list, sel_idx, resolved_kind, held_str, last_lbl) = {
                let monitor = self.gamepad_monitor.get_or_insert_with(GamepadMonitor::new);
                let kind = resolve_visual_kind(self.config.controller_model, monitor, self.gamepad_visual.ps4_variant);
                let held: Vec<String> = monitor.held_buttons.iter().cloned().collect();
                (
                    monitor.pads.iter().map(|g| g.name.clone()).collect::<Vec<_>>(),
                    monitor.selected_pad_idx,
                    kind,
                    held.join(" + "),
                    monitor.last_event_label.clone(),
                )
            };

            ui.horizontal(|ui| {
                if pads_list.is_empty() {
                    status_dot(ui, p.accent_primary);
                    ui.label(RichText::new("Sin mando conectado (puedes previsualizar y mapear haciendo clic abajo).").size(12.0).color(p.text_secondary));
                } else {
                    status_dot(ui, p.accent_green);
                    let active_name = pads_list.get(sel_idx).cloned().unwrap_or_default();
                    ui.label(RichText::new(format!("Conectado: {}  •  {}", active_name, resolved_kind.label())).size(12.0).color(p.text_primary).strong());
                }
            });

            if pads_list.len() > 1 {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Mando activo:").size(11.5).color(p.text_muted));
                    for (idx, name) in pads_list.iter().enumerate() {
                        let short: String = name.chars().take(20).collect();
                        if action_pill_button(ui, &format!("#{} {}", idx + 1, short), idx == sel_idx, p).clicked() {
                            if let Some(m) = self.gamepad_monitor.as_mut() {
                                m.select_pad(idx);
                            }
                        }
                    }
                });
            }

            ui.add_space(8.0);
            let cur_model_idx = ControllerModel::ALL
                .iter()
                .position(|&m| m == self.config.controller_model)
                .unwrap_or(0);
            let labels: Vec<&str> = ControllerModel::ALL.iter().map(|m| m.label()).collect();
            if let Some(pick) = segmented_control(ui, "ctrl_model_seg", &labels, cur_model_idx, p) {
                self.config.controller_model = ControllerModel::ALL[pick];
                let _ = self.config.save();
            }

            if self.config.controller_model == ControllerModel::PlayStation
                || matches!(resolved_kind, VisualControllerKind::Ps4 | VisualControllerKind::Ps5)
            {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Estilo PlayStation:").size(11.5).color(p.text_muted));
                    let ps_idx = if self.gamepad_visual.ps4_variant { 1 } else { 0 };
                    if let Some(pick) = segmented_control(ui, "ctrl_ps_ver", &["PS5 DualSense", "PS4 DualShock"], ps_idx, p) {
                        self.gamepad_visual.ps4_variant = pick == 1;
                    }
                });
            }

            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                let monitor = self.gamepad_monitor.get_or_insert_with(GamepadMonitor::new);
                self.gamepad_visual.draw_interactive(ui, resolved_kind, monitor, &self.control_bindings, p);
            });

            ui.add_space(6.0);
            if !held_str.is_empty() {
                ui.label(RichText::new(format!("Botones activos ahora: {}", held_str)).size(12.0).color(p.accent_green).strong());
            } else if let Some(last) = last_lbl {
                ui.label(RichText::new(last).size(11.5).color(p.text_muted));
            } else {
                ui.label(RichText::new("Pulsa botones, sticks o gatillos de tu mando para iluminarlos; haz clic sobre un botón para reasignarlo.").size(11.5).color(p.text_muted));
            }

            if let Some(sel_vk) = self.gamepad_visual.selected_vk {
                if let Some(pos_idx) = self.control_bindings.iter().position(|b| b.source_vk == sel_vk) {
                    ui.add_space(8.0);
                    egui::Frame::none()
                        .fill(p.bg_control)
                        .stroke(Stroke::new(1.2_f32, p.accent_primary))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let lbl = self.control_bindings[pos_idx].label;
                            let cur_k = self.control_bindings[pos_idx].target_key.clone();
                            ui.horizontal_wrapped(|ui| {
                                badge_chip(ui, lbl, p.accent_primary, p);
                                ui.label(
                                    RichText::new(if self.gamepad_visual.listening_key {
                                        format!("Actual: [{}]  •  Presiona una tecla en tu teclado o elige abajo:", cur_k)
                                    } else {
                                        format!("Asignado a [{}]", cur_k)
                                    })
                                    .size(11.5)
                                    .color(p.text_primary),
                                );
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                for &k in VALID_TARGET_KEYS.iter().take(16) {
                                    let active = cur_k == k;
                                    if action_pill_button(ui, k, active, p).clicked() {
                                        self.control_bindings[pos_idx].target_key = k.to_string();
                                        self.gamepad_visual.listening_key = false;
                                        let _ = controls::save_bindings(&self.config.game_path, &self.control_bindings);
                                        self.notify(format!("{} → [{}] guardado.", lbl, k), false);
                                    }
                                }
                            });
                        });
                }
            }
        });

        ui.add_space(10.0);

        // Tarjeta 2: Menú Rápido In-Game y Speedhack
        if let Some(target_kind) = self.listening_hotkey {
            if let Some(key_name) = capture_any_hotkey_name(ui.ctx()) {
                self.listening_hotkey = None;
                if key_name != "ESCAPE" {
                    if target_kind == 0 {
                        self.config.quick_menu_key = key_name.clone();
                        self.notify(format!("Tecla Menú In-Game cambiada a [{}].", key_name), false);
                    } else {
                        self.config.turbo_key = key_name.clone();
                        self.notify(format!("Tecla Speedhack Turbo cambiada a [{}].", key_name), false);
                    }
                    let _ = self.config.save();
                }
            }
        }

        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "MENÚ RÁPIDO IN-GAME & SPEEDHACK (OPEN GMK)", p.accent_primary);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Abre el menú flotante dentro del juego para activar Speedhack (x2..x10 / custom), cambiar FPS/Shaders al instante o hacer backup rápido (también con Select + Start en mando).")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Tecla Menú In-Game:").size(12.0).color(p.text_primary));
                let qm_opts = ["HOME", "F11", "INSERT", "TAB"];
                if let Some(qm_idx) = qm_opts.iter().position(|&k| k.eq_ignore_ascii_case(&self.config.quick_menu_key)) {
                    if let Some(pick) = segmented_control(ui, "qm_hotkey_seg", &qm_opts, qm_idx, p) {
                        self.config.quick_menu_key = qm_opts[pick].to_string();
                        self.listening_hotkey = None;
                        let _ = self.config.save();
                    }
                } else {
                    badge_chip(ui, &format!("Personalizada: {}", self.config.quick_menu_key), p.accent_primary, p);
                }
                let wait_qm = self.listening_hotkey == Some(0);
                let btn_lbl = if wait_qm {
                    "Presiona cualquier tecla... (Esc)"
                } else {
                    "Elegir otra tecla"
                };
                if action_pill_button(ui, btn_lbl, wait_qm, p).clicked() {
                    self.listening_hotkey = if wait_qm { None } else { Some(0) };
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Tecla Turbo Directo:").size(12.0).color(p.text_primary));
                let sp_opts = ["PAGEUP", "F8", "PAGEDOWN", "END"];
                if let Some(sp_idx) = sp_opts.iter().position(|&k| k.eq_ignore_ascii_case(&self.config.turbo_key)) {
                    if let Some(pick) = segmented_control(ui, "sp_hotkey_seg", &sp_opts, sp_idx, p) {
                        self.config.turbo_key = sp_opts[pick].to_string();
                        self.listening_hotkey = None;
                        let _ = self.config.save();
                    }
                } else {
                    badge_chip(ui, &format!("Personalizada: {}", self.config.turbo_key), p.accent_primary, p);
                }
                let wait_sp = self.listening_hotkey == Some(1);
                let btn_lbl = if wait_sp {
                    "Presiona cualquier tecla... (Esc)"
                } else {
                    "Elegir otra tecla"
                };
                if action_pill_button(ui, btn_lbl, wait_sp, p).clicked() {
                    self.listening_hotkey = if wait_sp { None } else { Some(1) };
                }
            });

            let is_game_fkey = |k: &str| {
                matches!(
                    k.to_ascii_uppercase().as_str(),
                    "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F9" | "F10" | "F12"
                )
            };
            if self.config.quick_menu_key.eq_ignore_ascii_case(&self.config.turbo_key) {
                ui.add_space(4.0);
                badge_chip(ui, "Aviso: Menú In-Game y Turbo usan la misma tecla — elige teclas diferentes.", p.accent_red, p);
            } else if is_game_fkey(&self.config.quick_menu_key) || is_game_fkey(&self.config.turbo_key) {
                ui.add_space(4.0);
                badge_chip(ui, "Nota: F1–F10 y F12 tienen funciones propias en Pokémon Reloaded / GM8; se recomienda HOME, F11, PageUp o F8.", p.accent_secondary, p);
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Turbo Speedhack:").size(12.0).color(p.text_primary));
                let mult_vals = [2.0_f32, 4.0, 8.0, 10.0];
                let mult_lbls = ["x2", "x4", "x8", "x10"];
                let mult_idx = mult_vals
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| ((*a - self.config.default_turbo_mult).abs()).total_cmp(&((*b - self.config.default_turbo_mult).abs())))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                if let Some(pick) = segmented_control(ui, "turbo_mult_seg", &mult_lbls, mult_idx, p) {
                    self.config.default_turbo_mult = mult_vals[pick];
                    self.mark_config_dirty();
                }
                if ui.add(egui::Slider::new(&mut self.config.default_turbo_mult, 1.0..=20.0).step_by(0.5).suffix("x")).changed() {
                    self.mark_config_dirty();
                }
            });

            ui.add_space(8.0);
            egui::Frame::none()
                .fill(p.bg_control)
                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_kicker(ui, "ATAJOS ORIGINALES (RELOADED F1–F12 Y LAUNCHER)", p.accent_secondary);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("• Launcher: Enter / Ctrl+Enter = Iniciar juego  |  Ctrl+1..7 = Cambiar pestaña  |  F5 = Refrescar\n• Juego (F1–F12): Todas las teclas F1–F10 y F12 conservan su función original intacta dentro de Pokémon Reloaded\n• In-Game OpenGMK: Select+Start / Guía (mando) o tu tecla (HOME/F11) = Menú Rápido  |  PAGEUP/F8 = Turbo ON/OFF")
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                });
        });

        ui.add_space(10.0);

        // Tarjeta 3: Tabla detallada de reasignación (controls.conf)
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "LISTADO COMPLETO DE TECLAS (CONTROLS.CONF)", p.accent_secondary);
            ui.add_space(6.0);

            for b in &mut self.control_bindings {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{:<22}", b.label)).size(12.0).color(p.text_primary));
                    ui.label(RichText::new(format!("[{}]", b.pad_hint)).size(11.0).color(p.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt(format!("key_map_{}", b.source_vk))
                            .selected_text(&b.target_key)
                            .width(96.0)
                            .show_ui(ui, |ui| {
                                for &k in VALID_TARGET_KEYS {
                                    ui.selectable_value(&mut b.target_key, k.to_string(), k);
                                }
                            });
                    });
                });
                ui.add_space(2.0);
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if action_pill_button(ui, "Guardar controls.conf", true, p).clicked() {
                    match controls::save_bindings(&self.config.game_path, &self.control_bindings) {
                        Ok(path) => self.notify(format!("Controles guardados en {}.", path.display()), false),
                        Err(e) => self.notify(format!("Error guardando controles: {}", e), true),
                    }
                }
                if action_pill_button(ui, "Restablecer predeterminados", false, p).clicked() {
                    self.control_bindings = controls::default_bindings();
                    let _ = controls::save_bindings(&self.config.game_path, &self.control_bindings);
                    self.notify("Controles restablecidos al mapeo estándar.", false);
                }
            });
        });
    }

    fn apply_online_profile(&mut self, enabled: bool, protocol: &str, server: &str, room: Option<&str>) {
        self.config.online.enabled = enabled;
        self.config.online.protocol = protocol.to_string();
        self.config.online.mode = protocol.to_string();
        if protocol.eq_ignore_ascii_case("zibelan") {
            self.config.online.zibelan_mode = "world".to_string();
        }
        if !server.is_empty() {
            self.config.online.server = server.to_string();
        }
        if let Some(rm) = room {
            self.config.online.room = rm.to_string();
        }
        self.config.online = self.config.online.normalized();
        let _ = self.config.save();
        let _ = self.config.online.write_to_game_dir(&self.config.game_path);
    }

    fn start_lan_host_and_connect(&mut self) {
        let Some(port) = Self::parse_valid_port(&self.lan_port_input) else {
            self.notify("Puerto LAN inválido: introduce un número entre 1 y 65535.", true);
            return;
        };
        let gdir = if self.config.game_path.is_file() {
            self.config.game_path.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf()
        } else {
            self.config.game_path.clone()
        };
        let bin_dir = online_sync::resolve_bin_dir(&self.config.runner_path);
        match LanServerHandle::start(
            port,
            self.config.online.room.clone(),
            self.config.online.name.clone(),
            Some(gdir),
            Some(bin_dir),
            true,
        ) {
            Ok(handle) => {
                let p_num = handle.port;
                self.lan_server = Some(handle);
                self.local_ips = lan_server::detect_local_ipv4s();
                self.apply_online_profile(true, "relay", &format!("127.0.0.1:{}", p_num), None);
                self.notify(format!("Sala LAN abierta en puerto {} y conectada.", p_num), false);
            }
            Err(e) => self.notify(e, true),
        }
    }

    fn render_settings_online(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        let game_dir = if self.config.game_path.is_file() {
            self.config.game_path.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf()
        } else {
            self.config.game_path.clone()
        };
        let bin_dir = online_sync::resolve_bin_dir(&self.config.runner_path);
        let has_online_motor = EngineSupervisor::resolve_online_runner_path(&self.config.runner_path).is_some();
        let has_legacy_motor = EngineSupervisor::resolve_runner_path(&self.config.runner_path).is_some();
        let invalid_stub = EngineSupervisor::has_invalid_online_launcher_stub(&self.config.runner_path);
        let has_pack = game_dir.join("online.paquete").is_file();
        let has_world = game_dir.join("data/text/mundo.txt").is_file();
        let has_sfx = game_dir.join("musica.sf2").is_file();
        let has_save = !self.saves.is_empty();
        let has_json = game_dir.join("reloaded-online.json").is_file() && self.config.online.enabled;
        let is_zibelan = self.config.online.protocol.eq_ignore_ascii_case("zibelan");

        // Tarjeta 0: Checklist Pre-Vuelo Online (5 comprobaciones reales por modo)
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "VERIFICACIÓN PRE-VUELO POR MODO (5 CHECKS)", p.accent_green);
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                let (m_color, m_txt) = if !self.config.online.enabled {
                    if has_legacy_motor {
                        (p.accent_green, "Motor Directo [OK]")
                    } else {
                        (p.accent_red, "Motor [Falta]")
                    }
                } else if !is_zibelan {
                    if has_legacy_motor {
                        (p.accent_green, "Motor LAN (gm8emulator) [OK]")
                    } else {
                        (p.accent_red, "Motor LAN [Falta]")
                    }
                } else if has_online_motor {
                    (p.accent_green, "Motor Online64 [OK]")
                } else if invalid_stub {
                    (p.accent_red, "Launcher GUI detectado [Inválido]")
                } else {
                    (p.accent_red, "Motor Online64 [Falta]")
                };
                status_dot(ui, m_color);
                ui.label(RichText::new(m_txt).size(11.5).color(m_color).strong());
                ui.add_space(10.0);

                if !self.config.online.enabled {
                    status_dot(ui, p.accent_green);
                    ui.label(
                        RichText::new("Modo Offline [Juego directo]")
                            .size(11.5)
                            .color(p.accent_green)
                            .strong(),
                    );
                } else if !is_zibelan {
                    status_dot(ui, p.accent_green);
                    ui.label(
                        RichText::new("Protocolo LAN ROZ [Sin internet OK]")
                            .size(11.5)
                            .color(p.accent_green)
                            .strong(),
                    );
                } else {
                    let pm_ok = has_pack && has_world;
                    let pm_col = if pm_ok { p.accent_green } else { p.accent_red };
                    status_dot(ui, pm_col);
                    ui.label(
                        RichText::new(if pm_ok { "Pack + Mundo [OK]" } else { "Pack / Mundo [Falta]" })
                            .size(11.5)
                            .color(pm_col)
                            .strong(),
                    );
                }
                ui.add_space(10.0);

                let sv_col = if has_save { p.accent_green } else { p.accent_primary };
                status_dot(ui, sv_col);
                ui.label(
                    RichText::new(if has_save { "Partida .sav [OK]" } else { "Partida .sav [Crea en juego]" })
                        .size(11.5)
                        .color(sv_col),
                );
                ui.add_space(10.0);

                let js_col = if !self.config.online.enabled || has_json {
                    p.accent_green
                } else {
                    p.accent_primary
                };
                status_dot(ui, js_col);
                ui.label(
                    RichText::new(if !self.config.online.enabled {
                        "Online JSON [Apagado]"
                    } else if has_json {
                        "Config JSON [Activo]"
                    } else {
                        "Config JSON [Al iniciar]"
                    })
                    .size(11.5)
                    .color(js_col),
                );
                ui.add_space(10.0);

                let (net_col, net_txt) = if !self.config.online.enabled {
                    (p.text_muted, "Red [Offline]".to_string())
                } else if let Some(srv) = &self.lan_server {
                    (p.accent_green, format!("Host LAN :{}", srv.port))
                } else if is_zibelan {
                    (p.accent_secondary, "Red [Zibelan Público]".to_string())
                } else {
                    (p.accent_primary, "Red [Cliente LAN]".to_string())
                };
                status_dot(ui, net_col);
                ui.label(RichText::new(net_txt).size(11.5).color(net_col));
            });

            if invalid_stub || (is_zibelan && !(has_online_motor && has_pack && has_world)) {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if action_pill_button(ui, "Descargar Todo Online Oficial (Motor64 + DLLs + Pack)", true, p).clicked() {
                        online_sync::sync_online_pack_to_game(
                            self.config.game_path.clone(),
                            bin_dir.clone(),
                            Arc::clone(&self.online_pack_state),
                        );
                    }
                    ui.label(
                        RichText::new(if invalid_stub {
                            "Aviso: bin/gm8emulator-online.exe contenía el launcher GUI externo. Reemplázalo con un clic."
                        } else {
                            "Requerido solo para servidor público Zibelan (para LAN con tu pareja no necesitas descargarlo)."
                        })
                        .size(11.0)
                        .color(if invalid_stub { p.accent_red } else { p.text_muted }),
                    );
                });
            }
        });

        ui.add_space(10.0);

        // Tarjeta 1: Modos Rápidos + Configuración de modo Online / LAN (reloaded-online.json)
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "MODO DE JUEGO Y CONEXIÓN (1-CLICK)", p.accent_primary);
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Perfil rápido:").size(12.0).color(p.text_secondary));
                let cur_mode = if !self.config.online.enabled {
                    0
                } else if !is_zibelan && self.lan_server.is_some() {
                    1
                } else if !is_zibelan {
                    2
                } else {
                    3
                };

                if let Some(pick) = segmented_control(
                    ui,
                    "online_profile_seg",
                    &["Offline", "Host LAN (Wi-Fi)", "Cliente LAN", "Zibelan Público"],
                    cur_mode,
                    p,
                ) {
                    match pick {
                        0 => {
                            self.lan_server = None;
                            self.apply_online_profile(false, "relay", "", None);
                            self.notify("Modo Offline activado.", false);
                        }
                        1 => {
                            if self.lan_server.is_none() {
                                self.start_lan_host_and_connect();
                            } else if let Some(srv) = &self.lan_server {
                                let p_num = srv.port;
                                self.apply_online_profile(true, "relay", &format!("127.0.0.1:{}", p_num), None);
                                self.notify("Conectado como Host LAN.", false);
                            }
                        }
                        2 => {
                            self.lan_server = None;
                            self.apply_online_profile(true, "relay", "", None);
                            self.spawn_lan_discovery();
                            self.notify("Modo Cliente LAN listo. Buscando salas en la red...", false);
                        }
                        _ => {
                            self.lan_server = None;
                            self.apply_online_profile(true, "zibelan", "64.177.48.215:5000", Some("mundo"));
                            online_sync::check_public_world_status(Arc::clone(&self.public_world_state));
                            self.notify("Zibelan Público configurado (64.177.48.215:5000).", false);
                        }
                    }
                }
            });

            ui.add_space(6.0);
            let mut changed = false;
            if animated_toggle(
                ui,
                &mut self.config.online.enabled,
                "Activar modo Online / LAN al iniciar el juego",
                Some("Offline/LAN usa gm8emulator directo • Zibelan usa motor64 + pack (cero launchers externos)"),
                p,
            ) {
                changed = true;
            }

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Servidor (IP:Puerto)").size(11.0).color(p.text_muted));
                    if ui.add(egui::TextEdit::singleline(&mut self.config.online.server).desired_width(175.0)).changed() {
                        changed = true;
                    }
                });
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tu Nombre").size(11.0).color(p.text_muted));
                    if ui.add(egui::TextEdit::singleline(&mut self.config.online.name).desired_width(115.0)).changed() {
                        changed = true;
                    }
                });
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Sala").size(11.0).color(p.text_muted));
                    if ui.add(egui::TextEdit::singleline(&mut self.config.online.room).desired_width(95.0)).changed() {
                        changed = true;
                    }
                });
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if action_pill_button(ui, "Guardar configuración Online", false, p).clicked() {
                    self.config.online = self.config.online.normalized();
                    let _ = self.config.save();
                    match self.config.online.write_to_game_dir(&self.config.game_path) {
                        Ok(path) => self.notify(format!("Guardado en {:?}", path.file_name().unwrap_or_default()), false),
                        Err(e) => self.notify(format!("No se pudo escribir reloaded-online.json: {}", e), true),
                    }
                }
                if action_pill_button(ui, "Sincronizar Pack + Motor (SHA-256)", false, p).clicked() {
                    online_sync::sync_online_pack_to_game(
                        self.config.game_path.clone(),
                        bin_dir.clone(),
                        Arc::clone(&self.online_pack_state),
                    );
                }
                if action_pill_button(ui, "Ver jugadores online", false, p).clicked() {
                    online_sync::check_public_world_status(Arc::clone(&self.public_world_state));
                }
                let (ok_bins, tot_bins) = self.bin_integrity;
                if tot_bins > 0 {
                    badge_chip(
                        ui,
                        &format!("Caché bin/ {}/{}", ok_bins, tot_bins),
                        if ok_bins == tot_bins { p.accent_green } else { p.accent_primary },
                        p,
                    );
                }
                if action_pill_button(ui, "Verificar bin/", false, p).clicked() {
                    let bdir = Self::local_bin_dir();
                    let recorded = self.cache.record_bin_hashes(&bdir);
                    if recorded > 0 {
                        let _ = self.cache.save();
                    }
                    self.bin_integrity = self.cache.verify_bin_hashes_offline(&bdir);
                    self.notify(
                        format!(
                            "Integridad bin/ offline verificada ({}/{}).",
                            self.bin_integrity.0, self.bin_integrity.1
                        ),
                        false,
                    );
                }
            });

            let mut sync_finished = false;
            if let Ok(st) = self.online_pack_state.lock() {
                match &*st {
                    OnlinePackSyncState::Idle => {}
                    OnlinePackSyncState::Syncing(m) => {
                        self.recorded_bin_pack = false;
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
                        ui.label(RichText::new(m).size(11.5).color(p.accent_secondary));
                    }
                    OnlinePackSyncState::Done(m) => {
                        sync_finished = true;
                        ui.label(RichText::new(m).size(11.5).color(p.accent_green).strong());
                    }
                    OnlinePackSyncState::Error(e) => {
                        ui.label(RichText::new(e).size(11.5).color(p.accent_red));
                    }
                }
            }
            if sync_finished && !self.recorded_bin_pack {
                let bdir = Self::local_bin_dir();
                let n = self.cache.record_bin_hashes(&bdir);
                if n > 0 {
                    let _ = self.cache.save();
                }
                self.bin_integrity = self.cache.verify_bin_hashes_offline(&bdir);
                self.recorded_bin_pack = true;
            }
            if let Ok(ws) = self.public_world_state.lock() {
                match &*ws {
                    PublicWorldState::Idle => {}
                    PublicWorldState::Checking => {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
                        ui.label(RichText::new("Consultando /api/estado...").size(11.5).color(p.accent_secondary));
                    }
                    PublicWorldState::Online { players, raw } => {
                        ui.label(
                            RichText::new(raw)
                                .size(11.5)
                                .color(if *players > 0 { p.accent_green } else { p.text_secondary })
                                .strong(),
                        );
                    }
                    PublicWorldState::Error(e) => {
                        ui.label(RichText::new(e).size(11.5).color(p.text_muted));
                    }
                }
            }

            if changed {
                let _ = self.config.save();
            }
        });

        ui.add_space(10.0);

        // Tarjeta 2: Mini-Servidor LAN 1-Click + Auto-Descubrimiento Wi-Fi / Hotspot
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "SALA LAN / HOTSPOT (1-CLICK, SIN INTERNET)", p.accent_green);
            ui.add_space(6.0);
            ui.label(
                RichText::new("Para jugar de a 2 en el mismo Wi-Fi (con o sin internet) o compartiendo Hotspot. Comparte pack y motor directo por LAN.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
            ui.add_space(8.0);

            if let Some((snap, mut share_save)) = self.lan_server.as_ref().map(|s| (s.snapshot(), s.share_coop_save())) {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));

                ui.horizontal(|ui| {
                    status_dot(ui, p.accent_green);
                    ui.label(
                        RichText::new(format!("Sala LAN activa en TCP :{}  •  {} jugador(es)", snap.port, snap.player_names.len()))
                            .size(13.0)
                            .color(p.accent_green)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_pill_button(ui, "Detener Sala LAN", false, p).clicked() {
                            self.lan_server = None;
                            self.notify("Sala LAN detenida.", false);
                        }
                        if action_pill_button(ui, "Conectar este PC (127.0.0.1)", true, p).clicked() {
                            self.apply_online_profile(true, "relay", &format!("127.0.0.1:{}", snap.port), None);
                            self.notify("Este PC apuntando a tu Sala LAN local.", false);
                        }
                    });
                });

                ui.add_space(6.0);
                if self.local_ips.is_empty() {
                    self.local_ips = lan_server::detect_local_ipv4s();
                }
                if !self.local_ips.is_empty() {
                    ui.label(RichText::new("Comparte una de estas direcciones con el otro PC:").size(11.5).color(p.text_muted));
                    for entry in self.local_ips.clone() {
                        let target = format!("{}:{}", entry.ip, snap.port);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("• {}:", entry.label)).size(11.5).color(p.text_secondary));
                            ui.label(RichText::new(&target).size(12.0).color(p.text_primary).strong());
                            if action_pill_button(ui, "Copiar", false, p).clicked() {
                                ui.ctx().copy_text(target.clone());
                                self.notify(format!("Copiado {}", target), false);
                            }
                        });
                    }
                }

                if !snap.player_names.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Conectados: {}", snap.player_names.join(", ")))
                            .size(11.5)
                            .color(p.accent_secondary),
                    );
                }

                ui.add_space(6.0);
                if animated_toggle(
                    ui,
                    &mut share_save,
                    "Permitir que el otro PC copie mi última partida co-op",
                    Some("Opt-in seguro: el cliente recibe tu último .sav + respaldo automático previo"),
                    p,
                ) {
                    if let Some(srv) = &self.lan_server {
                        srv.set_share_coop_save(share_save);
                    }
                }

                let host_ip_port = self
                    .local_ips
                    .first()
                    .map(|e| format!("{}:{}", e.ip, snap.port))
                    .unwrap_or_else(|| format!("127.0.0.1:{}", snap.port));
                ui.add_space(4.0);
                if action_pill_button(ui, "Exportar Kit LAN Portátil (.zip)", false, p).clicked() {
                    if let Some(out) = rfd::FileDialog::new()
                        .set_file_name("Reloaded-Kit-LAN-Jugador2.zip")
                        .add_filter("ZIP", &["zip"])
                        .save_file()
                    {
                        match GameImporter::export_portable_lan_bundle(
                            &out,
                            &self.config,
                            &bin_dir,
                            &host_ip_port,
                        ) {
                            Ok(n) => self.notify(format!("Kit LAN portátil creado ({} archivos).", n), false),
                            Err(e) => self.notify(e, true),
                        }
                    }
                }

                if !snap.logs.is_empty() {
                    ui.add_space(6.0);
                    let tail: Vec<String> = snap.logs.iter().rev().take(5).cloned().collect::<Vec<_>>().into_iter().rev().collect();
                    egui::Frame::none()
                        .fill(p.bg_control)
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for line in tail {
                                ui.label(RichText::new(line).size(11.0).color(p.text_muted));
                            }
                        });
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Puerto LAN:").size(12.0).color(p.text_secondary));
                    ui.add(egui::TextEdit::singleline(&mut self.lan_port_input).desired_width(64.0));
                    let lan_port_ok = Self::parse_valid_port(&self.lan_port_input).is_some();
                    if !lan_port_ok {
                        ui.label(RichText::new("(1–65535)").size(11.0).color(p.accent_red));
                    }
                    if action_pill_button(ui, "Iniciar Sala LAN (1-Click)", true, p).clicked() {
                        self.start_lan_host_and_connect();
                    }

                    let discovering = self.lan_discovery_running.load(std::sync::atomic::Ordering::Relaxed);
                    let scan_lbl = if discovering { "Buscando..." } else { "Buscar Salas en Wi-Fi / LAN" };
                    if action_pill_button(ui, scan_lbl, false, p).clicked() && !discovering {
                        self.spawn_lan_discovery();
                    }

                    if action_pill_button(ui, "Refrescar IPs", false, p).clicked() {
                        self.local_ips = lan_server::detect_local_ipv4s();
                    }

                    if action_pill_button(ui, "Abrir Firewall (7777/7778)", false, p).clicked() {
                        let port = self.lan_port_input.trim().parse::<u16>().unwrap_or(DEFAULT_LAN_PORT);
                        self.spawn_lan_task("Abriendo puertos LAN en Firewall de Windows...", move || {
                            match online_sync::open_lan_firewall_ports(port, lan_server::LAN_DISCOVERY_PORT) {
                                Ok(msg) => (msg, false, false),
                                Err(e) => (e, true, false),
                            }
                        });
                    }
                });

                if !self.discovered_rooms.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Salas detectadas en la red:").size(12.0).color(p.accent_green).strong());
                    for rm in self.discovered_rooms.clone() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("{} — Sala '{}' ({} jug.) [{}]", rm.host_name, rm.room, rm.players, rm.addr))
                                    .size(12.0)
                                    .color(p.text_primary),
                            );
                            if action_pill_button(ui, "Unirse", true, p).clicked() {
                                self.apply_online_profile(true, "relay", &rm.addr, Some(&rm.room));

                                if !has_pack || !has_world || !has_online_motor || !has_sfx {
                                    let addr = rm.addr.clone();
                                    let host_name = rm.host_name.clone();
                                    let gp = self.config.effective_game_path();
                                    let bd = bin_dir.clone();
                                    self.spawn_lan_task(
                                        &format!("Unido a {} — descargando recursos Online por LAN...", rm.host_name),
                                        move || match lan_server::fetch_online_assets_from_lan(&addr, &gp, &bd) {
                                            Ok(transfer_msg) => (
                                                format!("Unido a {} — {}", host_name, transfer_msg),
                                                false,
                                                true,
                                            ),
                                            Err(e) => (
                                                format!("Unido a {}, aviso pack LAN: {}", host_name, e),
                                                true,
                                                false,
                                            ),
                                        },
                                    );
                                } else {
                                    self.notify(format!("Conectado a sala de {} ({}).", rm.host_name, rm.addr), false);
                                }
                            }
                            if action_pill_button(ui, "Sync Mods LAN", false, p).clicked() {
                                let addr = rm.addr.clone();
                                let gp = self.config.effective_game_path();
                                self.spawn_lan_task("Sincronizando mods desde host LAN...", move || {
                                    match lan_server::sync_mods_from_lan(&addr, &gp) {
                                        Ok(msg) => (msg, false, true),
                                        Err(e) => (e, true, false),
                                    }
                                });
                            }
                            if action_pill_button(ui, "Recibir Save Co-op", false, p).clicked() {
                                let addr = rm.addr.clone();
                                let gp = self.config.effective_game_path();
                                let bk = self.config.effective_backups_dir();
                                self.spawn_lan_task("Recibiendo partida co-op desde host LAN...", move || {
                                    match lan_server::fetch_coop_save_from_lan(&addr, &gp, &bk) {
                                        Ok(msg) => (msg, false, true),
                                        Err(e) => (e, true, false),
                                    }
                                });
                            }
                        });
                    }
                }
            }
        });

        ui.add_space(10.0);

        // Tarjeta 3: Logs en vivo del motor Online (stdout / stderr en tiempo real)
        let engine_logs = self.supervisor.recent_logs();
        if self.supervisor.active_pid().is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(350));
        }
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_kicker(ui, "LOGS EN VIVO DEL MOTOR ONLINE", p.accent_secondary);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_pill_button(ui, "Limpiar", false, p).clicked() {
                        self.supervisor.clear_logs();
                    }
                    if action_pill_button(ui, "Copiar logs", false, p).clicked() {
                        ui.ctx().copy_text(engine_logs.join("\n"));
                        self.notify("Logs copiados al portapapeles.", false);
                    }
                });
            });
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(p.bg_control)
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if engine_logs.is_empty() {
                        ui.label(
                            RichText::new("Sin salida aún. Al iniciar el juego verás aquí los eventos [online] / WOK / Zibelan en tiempo real.")
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .max_height(130.0)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                for line in &engine_logs {
                                    let low = line.to_ascii_lowercase();
                                    let color = if low.contains("error") || low.contains("[stderr]") || low.contains("rejected") {
                                        p.accent_red
                                    } else if low.contains("[online]") || low.contains("wok") || low.contains("[reloaded-online]") {
                                        p.accent_green
                                    } else {
                                        p.text_secondary
                                    };
                                    ui.label(RichText::new(line).size(11.0).monospace().color(color));
                                }
                            });
                    }
                });
        });

        ui.add_space(10.0);

        // Tarjeta 4: Diagnóstico Clean-Room y Latencia TCP (colapsable para mantener limpia la vista)
        let specs = online_diag::get_cleanroom_summary();
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::CollapsingHeader::new(
                RichText::new("Herramientas técnicas Clean-Room y Probe TCP")
                    .size(12.5)
                    .color(p.accent_secondary)
                    .strong(),
            )
            .default_open(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Módulos activos: WCFG ({} campos) • Trade ({} campos) • Guardia Z063 ({} líneas)",
                        specs.wcfg_fields, specs.trade_fields, specs.sec_secret_lines
                    ))
                    .size(12.0)
                    .color(p.text_secondary),
                );
                ui.label(
                    RichText::new("Todas las pruebas de red son manuales y offline por defecto.")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.add_space(8.0);

                if action_pill_button(ui, "Ejecutar auto-test Loopback TCP (127.0.0.1)", true, p).clicked() {
                    match online_diag::run_local_loopback_selftest() {
                        Ok(msg) => {
                            self.net_probe_result = Some((msg.clone(), false));
                            self.notify(msg, false);
                        }
                        Err(e) => {
                            self.net_probe_result = Some((e.clone(), true));
                            self.notify(e, true);
                        }
                    }
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Host:").size(12.0).color(p.text_secondary));
                    ui.add(egui::TextEdit::singleline(&mut self.net_probe_host).desired_width(160.0));
                    ui.label(RichText::new("Puerto:").size(12.0).color(p.text_secondary));
                    ui.add(egui::TextEdit::singleline(&mut self.net_probe_port).desired_width(60.0));
                    let probing = self.net_probe_running.load(std::sync::atomic::Ordering::Relaxed);
                    let probe_lbl = if probing { "Probando..." } else { "Probar latencia TCP" };
                    if action_pill_button(ui, probe_lbl, false, p).clicked() && !probing {
                        match self.net_probe_port.trim().parse::<u16>() {
                            Ok(port) if port > 0 && !self.net_probe_host.trim().is_empty() => {
                                if self
                                    .net_probe_running
                                    .compare_exchange(
                                        false,
                                        true,
                                        std::sync::atomic::Ordering::AcqRel,
                                        std::sync::atomic::Ordering::Acquire,
                                    )
                                    .is_ok()
                                {
                                    let host = self.net_probe_host.trim().to_string();
                                    let flag = Arc::clone(&self.net_probe_running);
                                    let out = Arc::clone(&self.net_probe_pending);
                                    std::thread::spawn(move || {
                                        let res = match online_diag::probe_tcp_endpoint(&host, port) {
                                            Ok(msg) => (msg, false),
                                            Err(e) => (e, true),
                                        };
                                        if let Ok(mut g) = out.lock() {
                                            *g = Some(res);
                                        }
                                        flag.store(false, std::sync::atomic::Ordering::Release);
                                        crate::win_tray::imp::wake_launcher_window();
                                    });
                                }
                            }
                            _ => {
                                self.net_probe_result = Some((
                                    "Host o puerto TCP inválido (usa 1..=65535).".to_string(),
                                    true,
                                ));
                            }
                        }
                    }
                });

                if let Some((msg, is_err)) = &self.net_probe_result {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(msg)
                            .size(12.0)
                            .color(if *is_err { p.accent_red } else { p.accent_green })
                            .strong(),
                    );
                }
            });
        });
    }

    fn render_settings_updates(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        Self::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_kicker(ui, "ACTUALIZACIONES (GITHUB RELEASES)", p.accent_primary);
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Versión instalada: v{}", env!("CARGO_PKG_VERSION")))
                    .size(13.5)
                    .color(p.text_primary)
                    .strong(),
            );
            ui.label(
                RichText::new("Incluye: capa nativa Win32/WinHTTP streaming, persistencia atómica con backups automáticos, Ficha Viva de Entrenador (.gif + cuadrícula 3×2), visor gráfico de mando en vivo, Menú Rápido/Speedhack in-game, caché SHA-256 en bin/ y Sala LAN / Zibelan.")
                    .size(11.5)
                    .color(p.text_secondary),
            );
            ui.add_space(8.0);

            let state_snapshot = self.update_state.lock().map(|g| g.clone()).unwrap_or(UpdateState::Idle);
            match state_snapshot {
                UpdateState::Idle => {
                    if action_pill_button(ui, "Buscar actualizaciones en GitHub", true, p).clicked() {
                        updater::check_latest_release(Arc::clone(&self.update_state));
                    }
                }
                UpdateState::Checking => {
                    ui.label(RichText::new("Consultando última versión en GitHub...").size(12.5).color(p.accent_secondary));
                }
                UpdateState::Downloading => {
                    ui.label(RichText::new("Descargando e instalando nueva versión...").size(12.5).color(p.accent_primary));
                }
                UpdateState::DownloadError(err) => {
                    ui.label(RichText::new(err).size(12.0).color(p.accent_red));
                    ui.add_space(6.0);
                    if action_pill_button(ui, "Reintentar", false, p).clicked() {
                        updater::check_latest_release(Arc::clone(&self.update_state));
                    }
                }
                UpdateState::Result(Err(err)) => {
                    ui.label(RichText::new(err).size(12.0).color(p.accent_red));
                    ui.add_space(6.0);
                    if action_pill_button(ui, "Reintentar", false, p).clicked() {
                        updater::check_latest_release(Arc::clone(&self.update_state));
                    }
                }
                UpdateState::Result(Ok(info)) => {
                    if info.is_newer {
                        ui.label(RichText::new(format!("Nueva versión disponible: {}", info.tag)).size(14.0).color(p.accent_green).strong());
                        if !info.notes.trim().is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&info.notes).size(11.5).color(p.text_secondary));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if let Some(url) = info.exe_download_url {
                                if action_pill_button(ui, &format!("Descargar e instalar {}", info.tag), true, p).clicked() {
                                    updater::download_and_install_update(
                                        url,
                                        info.expected_sha256.clone(),
                                        Arc::clone(&self.update_state),
                                    );
                                }
                            }
                            if action_pill_button(ui, "Abrir en navegador", false, p).clicked() {
                                if info.html_url.starts_with("https://") {
                                    let _ = std::process::Command::new("explorer").arg(&info.html_url).spawn();
                                } else {
                                    self.notify("URL de release inválida (debe usar HTTPS).", true);
                                }
                            }
                        });
                    } else {
                        ui.label(RichText::new(format!("Ya tienes la versión más reciente ({}).", info.tag)).size(12.5).color(p.accent_green));
                        ui.add_space(6.0);
                        if action_pill_button(ui, "Comprobar de nuevo", false, p).clicked() {
                            updater::check_latest_release(Arc::clone(&self.update_state));
                        }
                    }
                }
            }
        });
    }

    fn render_confirm_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let Some(action) = self.pending_confirm.take() else {
            return;
        };
        let mut keep_open = true;
        let (title, body) = match &action {
            PendingConfirm::RestoreBackup { backup_name, target_slot, .. } => (
                "Confirmar restauración",
                format!(
                    "Se restaurará '{}' sobre Ranura #{}.\nAntes se guardará automáticamente un snapshot de seguridad de tu partida actual.",
                    backup_name, target_slot
                ),
            ),
            PendingConfirm::TrashSave { slot, .. } => (
                "Mover partida a papelera",
                format!("La Ranura #{} se moverá a /backups/trash/ para poder recuperarla después.", slot),
            ),
            PendingConfirm::ResetSettings => (
                "Restablecer ajustes",
                "Se restaurarán la configuración visual, FPS y rutas recomendadas por defecto.".to_string(),
            ),
            PendingConfirm::ExitDuringImport => (
                "Extracción en curso",
                "Hay un archivo .zip/.7z extrayéndose ahora mismo.\n¿Deseas cancelar la extracción y salir del Launcher?".to_string(),
            ),
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(Self::card_frame(p))
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.label(RichText::new(body).size(12.5).color(p.text_secondary));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if action_pill_button(ui, "Confirmar", true, p).clicked() {
                        keep_open = false;
                        match &action {
                            PendingConfirm::RestoreBackup { backup_path, target_slot, .. } => {
                                match SaveManager::restore_backup(
                                    backup_path,
                                    &self.config.game_path,
                                    *target_slot,
                                    &self.config.backups_dir,
                                ) {
                                    Ok(_) => {
                                        self.refresh_all();
                                        append_audit_log(&self.config.backups_dir, &format!("Restaurado backup en Ranura #{}", target_slot));
                                        self.notify(format!("Partida restaurada en Ranura #{}.", target_slot), false);
                                    }
                                    Err(e) => self.notify(format!("Error restaurando: {}", e), true),
                                }
                            }
                            PendingConfirm::TrashSave { save_path, slot } => {
                                match SaveManager::move_save_to_trash(save_path, &self.config.backups_dir) {
                                    Ok(_) => {
                                        self.refresh_all();
                                        append_audit_log(&self.config.backups_dir, &format!("Movida Ranura #{} a papelera", slot));
                                        self.notify(format!("Ranura #{} movida a /backups/trash/.", slot), false);
                                    }
                                    Err(e) => self.notify(format!("Error moviendo a papelera: {}", e), true),
                                }
                            }
                            PendingConfirm::ResetSettings => {
                                self.config = LauncherConfig::default();
                                let new_pal = ThemePalette::from_preset(self.config.theme);
                                Self::apply_theme(ctx, &new_pal);
                                let _ = self.config.save();
                                self.refresh_all();
                                self.notify("Ajustes restablecidos.", false);
                            }
                            PendingConfirm::ExitDuringImport => {
                                if let Some(arc) = &self.async_import {
                                    if let Ok(g) = arc.lock() {
                                        g.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                                    }
                                }
                                self.force_exit = true;
                                self.tray.set_icon_visible(false);
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                    if action_pill_button(ui, "Cancelar", false, p).clicked() {
                        keep_open = false;
                    }
                });
            });

        if keep_open {
            self.pending_confirm = Some(action);
        }
    }

    fn render_type_chart_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let mut open = true;
        egui::Window::new("Tabla de Efectividades Pokémon (Offline)")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(Self::card_frame(p))
            .show(ctx, |ui| {
                ui.set_min_width(470.0);
                let mult = dual_effectiveness(self.atk_type_idx, self.def1_type_idx, self.def2_type_idx);
                let (mult_txt, mult_col) = if mult >= 3.9 {
                    ("4×  Súper eficaz doble", p.accent_green)
                } else if mult >= 1.9 {
                    ("2×  Súper eficaz", p.accent_green)
                } else if mult == 0.0 {
                    ("0×  Inmune (Sin efecto)", p.text_muted)
                } else if mult <= 0.3 {
                    ("1/4×  Muy resistente", p.accent_red)
                } else if mult < 0.9 {
                    ("1/2×  Poco eficaz", p.accent_red)
                } else {
                    ("1×  Daño neutro", p.text_primary)
                };

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Resultado:").size(13.0).color(p.text_secondary));
                    ui.label(RichText::new(mult_txt).size(15.0).color(mult_col).strong());
                });
                ui.add_space(8.0);

                ui.label(RichText::new("Tipo Atacante:").size(11.5).color(p.text_muted));
                ui.horizontal_wrapped(|ui| {
                    for (idx, (name, _)) in TYPES.iter().enumerate() {
                        if action_pill_button(ui, name, self.atk_type_idx == idx, p).clicked() {
                            self.atk_type_idx = idx;
                        }
                    }
                });
                ui.add_space(8.0);

                ui.label(RichText::new("Tipo Defensor 1:").size(11.5).color(p.text_muted));
                ui.horizontal_wrapped(|ui| {
                    for (idx, (name, _)) in TYPES.iter().enumerate() {
                        if action_pill_button(ui, name, self.def1_type_idx == idx, p).clicked() {
                            self.def1_type_idx = idx;
                        }
                    }
                });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Tipo Defensor 2 (opcional):").size(11.5).color(p.text_muted));
                    if action_pill_button(ui, "Ninguno", self.def2_type_idx.is_none(), p).clicked() {
                        self.def2_type_idx = None;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (idx, (name, _)) in TYPES.iter().enumerate() {
                        if action_pill_button(ui, name, self.def2_type_idx == Some(idx), p).clicked() {
                            self.def2_type_idx = Some(idx);
                        }
                    }
                });
            });

        if !open {
            self.show_type_chart = false;
        }
    }
}
