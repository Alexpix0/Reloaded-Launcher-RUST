# Reglas del Proyecto: Reloaded-Launcher-RUST

## 1. Identidad y Stack Exacto
- **Stack:** Rust 2021 (`stable-x86_64-pc-windows-gnu`, `rustc 1.100`, `eframe`/`egui 0.29` con `glow`, `w64devkit` GCC 13.2) nativo para Windows 10 y 11 (64 bits).
- **Propósito:** Lanzador nativo v0.9.1, supervisor desacoplado (`CREATE_NO_WINDOW`), System Tray Win32 (`^`), gestor de partidas atómicas con restauración y retención, estadísticas de sesiones, detector/mapeador de mandos (`gilrs` + `controls.conf`), importador `.zip`/`.7z`/`.exe` asíncrono con bloqueo anti-launcher GUI, auto-actualizador GitHub Releases, Relay LAN Wi-Fi/Hotspot compatible 100% ROZ (`lan_server.rs`), selector gráfico ANGLE/WGPU y SoundFont `.sf2`, sincronizador Online SHA-256 + verificación íntegra pre-vuelo (`runner.rs`) sobre OpenGMK con auto-LAN.

## 2. Mapa de Arquitectura
- `src/`:
  - `main.rs` & `build.rs` & `app_icon.rs`: Entry point (`--play`), icono multi-resolución Poké-Core embebido por `windres` y cargado en `ViewportBuilder::with_icon`.
  - `win_icon.rs` & `win_tray.rs`: Extracción en tiempo de ejecución del icono del `.exe` original del juego (`WM_SETICON`) y bandeja del sistema Win32 (`Shell_NotifyIconW`).
  - `ui.rs` & `ui_widgets.rs`: Interfaz principal con 5 temas visuales, sidebar fijo, Hero Banner GPU, atajos (`Ctrl+Enter`, `Ctrl+1..5`, `F5`), Drag & Drop (`.zip`/`.7z`/`.sav`/`.team`), modal de confirmación, Tabla de Tipos Pokémon y sub-pestañas de Ajustes (`General`, `Mando y Controles`, `Online y LAN`, `Actualizaciones`).
  - `controls.rs` & `lan_server.rs` & `online_sync.rs` & `online_diag.rs` & `updater.rs`: Detector de mandos `gilrs` + `controls.conf`, servidor Relay LAN TCP/UDP discovery, sync `/api/estado` & pack SHA-256, diagnóstico offline `reloaded-cleanroom` y actualizador vía GitHub Releases.
  - `runner.rs`: Supervisor en segundo plano del motor OpenGMK (`bin/gm8emulator.exe`) con prioridad configurable, consola debug opcional, flags extra y terminación por PID.
  - `saves.rs`: Detección de `.sav`, backups atómicos SHA-256, restauración con pre-restore snapshot, clonado, papelera segura (`/backups/trash/`), política de retención y exportación portátil `.zip`.
  - `stats.rs`: Historial de sesiones, notas por ranura, backups protegidos (`pin`) y registro `launcher_audit.log`.
  - `type_chart.rs`: Matriz offline de 18 tipos Pokémon para consultas rápidas.
  - `importer.rs` & `cache.rs`: Extracción asíncrona con progreso de archivos `.zip`, packs de mods y verificación CRC32.
  - `mods_manager.rs` & `config.rs`: Autodetección de mods en `game/mods/*/mod.ini`, parámetros completos CRT/DMG y persistencia atómica en `launcher_config.json`.
- `crates/reloaded-cleanroom/`: Lógica cleanroom compartida (guardados atómicos, SHA-256 y utilidades).
- `docs/`: Respaldo de reglas globales (`GEMINI.global.md`) y reglas del motor (`GEMINI.engine.md`).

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
