# Reglas del Proyecto: Reloaded-Launcher-RUST

## 1. Identidad y Stack Exacto
- **Stack:** Rust 2021 (`stable-x86_64-pc-windows-gnu`, `rustc 1.100`, `eframe`/`egui 0.29` con `glow`, `w64devkit` GCC 13.2) nativo para Windows 10 y 11 (64 bits).
- **Propósito:** Lanzador nativo v1.1.3, supervisor desacoplado (`CREATE_NO_WINDOW`), System Tray Win32 (solo al cerrar hacia bandeja / ocultar), módulo nativo C (`native/win_opt.c` DXGI/WinHTTP/Hz/Alto Rendimiento), gestor de partidas atómicas con Ficha Viva 3×2 y 1025 sprites Pokémon, detector/mapeador visual de mandos (`gilrs` + `controls.conf`), importador `.zip`/`.7z`/`.exe`, auto-actualizador GitHub Releases, Relay LAN Wi-Fi/Hotspot compatible 100% ROZ (`lan_server.rs`), selector gráfico ANGLE/WGPU y SoundFont `.sf2`, Menú Rápido In-Game + Speedhack (`OPENGMK_*`), sincronizador Online SHA-256 y diagnóstico offline (`runner.rs` / `online_diag.rs`).

## 2. Mapa de Arquitectura
- `native/`: `win_opt.c` (sonda GPU DXGI, WinHTTP streaming a archivo, `EnumDisplaySettingsW`, energía Win32).
- `src/`:
  - `main.rs` & `build.rs` & `app_icon.rs`: Entry point (`--play`), instancia única Win32, icono multi-resolución Poké-Core embebido por `windres` y cargado en `ViewportBuilder::with_icon`.
  - `paths.rs` & `logger.rs`: Rutas portables / `%LOCALAPPDATA%` y logger rotativo (`logs/launcher.log`).
  - `win_opt.rs`, `win_icon.rs` & `win_tray.rs`: Bindings de `win_opt.c`, extracción de icono del `.exe` del juego (`WM_SETICON`) y bandeja del sistema Win32 (`Shell_NotifyIconW`).
  - `ui.rs` & `ui_widgets.rs`: Interfaz principal con 5 temas visuales, sidebar fijo, Hero Banner GPU, atajos (`Ctrl+Enter`, `Ctrl+1..7`, `F5`), Drag & Drop (`.zip`/`.7z`/`.sav`/`.team`), modal de confirmación, Tabla de Tipos Pokémon y vistas laterales (`Jugar`, `Partidas`, `Online & LAN`, `Importador`, `Shaders & Mods`, `Controles`, `Ajustes`).
  - `controls.rs` & `gamepad_visual.rs`: Detector/calibración de mandos `gilrs`, diagramas interactivos en vivo (`Xbox`/`PS5`/`PS4`/`Switch Pro`/`Genérico`) + `controls.conf` + configuración de teclas del Menú Rápido y Turbo Directo.
  - `lan_server.rs` & `online_sync.rs` & `online_diag.rs` & `updater.rs`: Servidor Relay LAN TCP/UDP discovery, sync `/api/estado` & pack SHA-256, diagnóstico offline `reloaded-cleanroom` y actualizador vía GitHub Releases.
  - `pkmn_sprites.rs` & `trainer_card.rs`: Caché de sprites Pokémon y lector de Ficha Viva 3×2 por ranura (`launcher_card_{slot}.json`).
  - `runner.rs`: Supervisor en segundo plano del motor OpenGMK (`bin/gm8emulator.exe`) con prioridad configurable, consola debug opcional, flags extra y terminación por PID.
  - `saves.rs` & `stats.rs` & `type_chart.rs`: Detección de `.sav`, backups atómicos SHA-256, historial/auditoría y tabla de 18 tipos.
  - `importer.rs`, `cache.rs`, `mods_manager.rs` & `config.rs`: Extracción asíncrona, caché CRC32, autodetección de mods `mod.ini`, parámetros CRT/DMG y persistencia atómica en `launcher_config.json`.
- `crates/reloaded-cleanroom/`: Lógica cleanroom compartida (guardados atómicos, SHA-256 y utilidades).
- `ROAD.md` & `docs/`: Roadmap oficial (`ROAD.md`), hoja de ruta del motor (`docs/ROADMAP-OPENGMK.md`), reglas globales (`docs/GEMINI.global.md`) y del motor (`docs/GEMINI.engine.md`).

## 3. Convenciones Locales
- **Cero dependencias pesadas:** Prohibido Electron, WebView2 o runtimes web. Mantener binario único nativo en Rust con repintado bajo demanda (0% CPU/GPU al ocultarse jugando).
- **Cero emojis rotos:** Todo indicador de estado, control de ventana (`─`, `✕`) y emblema debe dibujarse con geometría vectorial (`egui::Painter`) y tipografía nativa (`Segoe UI`).
- **Clean-room estricto:** Nunca subir `game/`, `.zip`, `.7z`, `.sav`, `backups/`, `bin/*.exe` ni `*.exe` al repositorio Git; los ejecutables compilados se distribuyen vía GitHub Releases.
- **Integridad de saves:** Antes de lanzar el juego, generar un backup atómico con snapshot y timestamp en `/backups`.

## 4. Comandos de Validación y Empaquetado
- `cargo check`: Chequeo rápido incremental de tipos (~1s).
- `cargo build`: Compilación `dev` rápida (~7.8s incremental tras cambios de UI).
- `cargo clippy -- -D warnings`: Linter de calidad de código Rust.
- `cargo build --release`: Generación del ejecutable `.exe` optimizado (`lto = "off"`, `codegen-units = 16`, `strip = true`) únicamente para empaquetado final.
- `cargo test`: Pruebas de importación, validación de assets y gestión de saves.

## 5. Rendimiento y Reglas Operativas
- **Validación instantánea:** Usar `cargo check` o `cargo build` (`dev`) durante desarrollo; reservar `--release` para generar el `.exe` distribuible.
- **Procesos desacoplados:** Jamás correr GUIs interactivas bloqueando la terminal; usar `Start-Process` independiente.
