# Roadmap Oficial — Reloaded Launcher & Motor OpenGMK (`v0.9.1` → `v1.4.0`)

Documento vivo de versiones, hitos funcionales y deuda técnica guardado en la raíz del proyecto (`ROAD.md`). Complementado con la hoja de ruta específica del motor en [docs/ROADMAP-OPENGMK.md](docs/ROADMAP-OPENGMK.md).

```mermaid
flowchart LR
    V91["v0.9.1 ✓ COMPLETADA<br/>LAN Zero-Clicks & Etiquetas<br/>(Ideas 1–5)"] --> V101["v1.0.0 / v1.0.1 ✓ COMPLETADA<br/>Capa C/Win32, Ficha Viva 3x2,<br/>Sprites 1025 & Estética<br/>(Ideas 6–10)"]
    V101 --> V113["v1.1.0 → v1.1.3 ✓ COMPLETADA<br/>Fix FPS, Mando Visual Pro,<br/>Menú Responsivo, F1-F9 & Auditoría<br/>(Ideas 11–13)"]
    V113 --> V120["v1.2.0 ★ SIGUIENTE<br/>Lobby LAN Vivo, Ping/Jitter<br/>y Chat Directo (Ideas 14–18)"]
    V120 --> V130["v1.3.0<br/>Perfiles Co-op, Equipo 6P .TEAM<br/>e IPC Desktop (Ideas 19–23)"]
    V130 --> V140["v1.4.0<br/>Refactor UI, IShellLinkW,<br/>Parches OpenGMK & Updater SHA-256<br/>(Ideas 24–28)"]
```

---

## Fase 1 (`v0.9.1`) — LAN Zero-Clicks & Base Autónoma *(Completada)*

1. **[x] Auto-conexión LAN directa al cargar partida (`OpenGMK`)**: `ReloadedOnline::is_lan_configured()` conecta directo sin abrir `Multijugador → Mundo online (Zibelan)`.
2. **[x] Etiquetas dinámicas LAN vs Zibelan en juego**: aviso en tiempo real (`Sala LAN (<IP>)`, `LAN listo (<IP>) — carga partida`).
3. **[x] Backends gráficos unificados (`runner.rs`)**: selector `Auto`, `ANGLE D3D11`, `DX12 WGPU`, `Vulkan WGPU`, `OpenGL`.
4. **[x] SoundFont oficial `musica.sf2` activo en todos los modos (`OPENGMK_SOUNDFONT`)**.
5. **[x] Reconexión automática LAN + limpieza de peers muertos (`WDEL` / `WSYNC`)**.

---

## Fase 2 (`v1.0.0` → `v1.0.1`) — Capa Nativa C/Win32, Ficha Viva 3×2 & Estética *(Completada)*

6. **[x] Ficha Viva de Entrenador por Ranura (`saves.rs`, `trainer_card.rs`, `OpenGMK/game.rs`)**:
   - Exportación exacta por slot desde el motor (`launcher_card_{slot}.json` + `launcher_trainer_{slot}.png`) al abrir `SAVC`, mostrando avatar `.gif` reproducido una vez y pausado en el último frame, ubicación, Pokédex y últimos datos reales.
   - **Caché propio de 1025 sprites Pokémon (`src/pkmn_sprites.rs`)**: descarga binaria por C `WinHTTP` a `sprites/pokemon/{id}.png` (`+ shiny/`), renderizado en cuadrícula **3×2 grande** con animación clásica de salto y retrato ampliado (`108×108`) a la izquierda.
7. **[x] Rediseño Estético Moderno (`ui_widgets.rs`, `ui.rs`)**: controles segmentados (`segmented_control`), botón de inicio prominente, badges en sidebar, opacidad sólida y jerarquía de botones coherente por tema.
8. **[x] Micro-módulo nativo C + Win32 (`native/win_opt.c`, `src/win_opt.rs`)**: sonda DXGI/RAM/CPU `< 1 ms`, Plan Alto Rendimiento temporal sin UAC (`powrprof.dll`), `GpuPreference=2` en HKCU y cliente HTTPS binario `WinHTTP`.
9. **[x] Extractor/sincronizador limpio de componentes internos (`online_sync.rs`, `cache.rs`)**: caché SHA-256 local en `bin/` y bloqueo de stubs GUI externos.
10. **[x] Sync P2P LAN de mods/shaders/co-op + Bundle `.zip` portátil (`lan_server.rs`, `importer.rs`)**.

---

## Fase 3 (`v1.1.0` → `v1.1.3`) — Rendimiento Ultra-Fluido, Mapeo Visual de Mando, Menú In-Game & Fidelidad Original *(Completada)*

11. **[x] Estabilización de Caídas y Tirones a 60 / 120 / Sin Límite (`OpenGMK` + `Launcher`)**:
   - *Sleep híbrido + spin-wait* (`hybrid_sleep_until` en `game.rs`) reemplazando `std::thread::sleep` en `RenderMode::Fixed` y `Native`.
   - *Zero-reallocation en OpenGL* (`gl::DYNAMIC_DRAW` + `gl::BufferSubData` para UBO y *buffer orphaning* en `commands_vbo` en `render/opengl.rs`).
   - *Frecuencia Hz real del monitor por C/Win32 + Anti-EcoQoS Win11*: `winopt_display_refresh_hz()` (`EnumDisplaySettingsW`) inyectado vía `OPENGMK_RENDER_HZ`, `WinTimerGuard` (`timeBeginPeriod`/`timeEndPeriod`), `THREAD_PRIORITY_ABOVE_NORMAL` y desactivación de `ProcessPowerThrottling`.
   - *Fix anti-ralentizaciones en Speedhack tras varios segundos (`v1.1.1`)*: caché de título `last_window_title` para no llamar `SetWindowTextW` 300 veces/s, omisión de `export_desktop_trainer_card` (`glReadPixels` + PNG) durante turbo > `1.25x` y presupuesto máximo por lote de 11 ms (`over_budget`) para evitar espiral de CPU en `x8/x10`.
12. **[x] Mapeo Visual God de Mando con Iluminación en Vivo (`gamepad_visual.rs`, `controls.rs`, `assets/controllers/`)**:
   - Pack unificado `640×420` de **Xbox Series**, **PS5 DualSense**, **PS4 DualShock**, **Nintendo Switch Pro** y **Mando Genérico PC** embebidos en el binario.
   - Iluminación en tiempo real de botones, D-Pad, sticks analógicos (`L/R`) y barras porcentuales `L2/R2` vía `gilrs`, con reasignación en 1 clic directo sobre el diagrama (`controls.conf`).
13. **[x] Menú Rápido In-Game (`OpenGMK` + `Launcher`) + Speedhack Nativo Estilo Cheat Engine**:
   - Overlay nativo OpenGL rediseñado (`v1.1.1`) adaptado dinámicamente al viewport real del juego, botones cápsula con ancho proporcional al texto, codificación `CP1252` (`Windows-1252`) sin errores, paso automático por encima de `x10` hasta `x20` con `+` o flecha derecha (`▶`) y guía de atajos respetando las teclas originales de Pokémon Reloaded (`F1–F10` y `F12`).
   - **Selección libre de tecla propia (`v1.1.1`)**: tanto la tecla del **Menú In-Game** (`F11` por defecto / `Ctrl+Shift+M` / `Select+Start`) como la tecla **Turbo Directo** (`F8` por defecto) permiten elegir **cualquier tecla** desde el Launcher (`A..Z`, `0..9`, `F1..F12`, `Tab`, `Insert`, `Delete`, `Home`, etc.).
   - Speedhack nativo (`x0.5 | x1 | x2 | x4 | x8 | x10 | personalizado ±0.5x hasta x20`) con bloqueo automático en `x1.0` dentro de **Zibelan Público**, cambio en vivo de FPS/Shaders, overlay `FPS + ms` y respaldo rápido de `.sav`.
   - **Endurecimiento Integral & Auditoría Técnica (`v1.1.1`)**: streaming WinHTTP C sin truncado (`winopt_http_download_to_file`), Sync Online 100% Rust con verificación SHA-256, `AppPaths` portable/`%LOCALAPPDATA%`, instancia única Win32, guardias RAII/backups `.bak` atómicos, cachés UI con TTL + debounce, calibración unipolar/bipolar de gatillos `LT/RT`, logger rotativo (`logs/launcher.log`), relay LAN acotado y `275/275` tests offline aprobados.
   - **Hotfix OpenGMK (`v1.1.2`)**: renderizado nítido `1.0x` con fuente Arimo integrada y paleta BGR real en el Menú Rápido in-game, y soporte nativo completo de **Pantalla Completa (`F4` / `Alt+Enter` / `window_set_fullscreen` / `action_fullscreen`)** preservando tamaño y estado maximizado de ventana.
   - **Parche `v1.1.3` — Fidelidad Original *The Last Beta* & Menú Rápido Responsivo**:
     - Restauración fiel de los atajos nativos de GM8 / *Pokémon Reloaded: The Last Beta*: **`F1`** (`help_dialog.info` integrado del `.exe`), **`F2`** (reiniciar partida), **`F3`** (desbloqueado del antiguo secuestro `[battle-test]` para abrir el diálogo de *cheats* original in-game), **`F4`** / `Alt+Enter` (pantalla completa nativa sin bloqueo de cambio de resolución), **`F5`** / **`F6`** (guardado y carga rápida), **`F7`** (cambio de estilo/aspecto de pantalla `16:9` / `4:3` / `4:8` protegido en pantalla completa + `window_center` nativo en Win32) y **`F9`** (captura PNG instantánea en `screenshots/`).
     - **Menú Rápido In-Game 100% responsivo (`compute_quick_menu_*`)**: fuente Arimo nítida a escala entera (`1x`/`2x`), diseño compacto apilado en pantallas estrechas/verticales (`4:8`, `< 470px`) o amplio en `16:9`/`4:3` y márgenes dinámicos validados entre `320×240` y `1920×1080`.
---

## Fase 4 (`v1.2.0`) — Lobby LAN Visual, Ping/Jitter y Control Total de Red *(SIGUIENTE — Ideas 14–18)*

14. **Monitor continuo de Ping, Jitter y Pérdida de Paquetes (`online_diag.rs`)**: ráfaga TCP de 10 muestras hacia el Host LAN o Zibelan (`min/avg/max ms`, `jitter`, `% pérdida`).
15. **Lobby LAN en vivo dentro de `Online & LAN` (`lan_server.rs` + `ui.rs`)**: tabla en tiempo real con jugadores conectados, ID, nombre, sala/mapa y botón para expulsar/reiniciar cliente colgado.
16. **Chat directo desde el Launcher hacia el juego (`WSAY`)**: caja rápida en `Online & LAN` para enviar mensajes al mapa sin cambiar de ventana.
17. **Historial de Hosts LAN favoritos (`config.rs`) + Monitor de Duelos/Trades (`WREQ`/`WANS`)**: guardar IPs frecuentes (`"Laptop Sala"`, `"Hotspot"`) y estado vivo de solicitudes.
18. **Visor nativo del manifiesto `/api/pc/latest` (`online_sync.rs`)**: build requerido, notas de versión y jugadores activos en Zibelan sin abrir navegadores.

---

## Fase 5 (`v1.3.0`) — Perfiles Pro, Equipo 6P e Integración Desktop *(Ideas 19–23)*

19. **Perfiles aislados de Entrenador (`Principal`, `Co-op Novia`, `Nuzlocke`) (`saves.rs` + `config.rs`)**: separar `.sav` y backups SHA-256 por perfil para que partidas LAN, Offline y Online Público nunca se pisen entre sí.
20. **Inspector visual de equipo de 6 Pokémon (`.TEAM` y `.sav`) (`reloaded-cleanroom::team`)**: vista detallada en **Partidas** con nombre, ID, 6 Pokémon, movimientos/niveles y validación clean-room antes de duelos.
21. **Restauración instantánea (`Undo`) y backup automático post-cierre (`saves.rs`)**: rollback atómico de un clic al estado previo a la sesión.
22. **Perfiles de Mando y Teclado exportables (`controls.rs`)**: presets (`Teclado Clásico`, `Mando Xbox`, `Mando PS4/PS5`, `Co-op Portátil`) compartibles/exportables sobre `OPENGMK_CONTROLS`.
23. **Discord Rich Presence por IPC nativo (`\\.\pipe\discord-ipc-0`)**: cliente IPC en Rust puro (opcional en **Ajustes**) mostrando modo activo (`En Sala LAN`, `Offline 120 FPS`, `Zibelan Público`).

---

## Fase 6 (`v1.4.0`) — Refactor Arquitectónico, Actualizador Dual & Sincronización OpenGMK *(Ideas 24–28)*

24. **Modularización limpia de `src/ui.rs`**: dividir por pestaña (`ui/play.rs`, `ui/saves.rs`, `ui/online.rs`, `ui/controls.rs`, `ui/importer.rs`, `ui/mods.rs`, `ui/settings.rs`) manteniendo intacto el estado compartido, las pruebas offline y la tasa `0%` CPU en reposo.
25. **Accesos directos Win32 sin PowerShell (`native/win_opt.c`)**: creación nativa de `.lnk` mediante COM (`IShellLinkW` + `IPersistFile`) ejecutada fuera del hilo UI con validación estricta de rutas.
26. **Auto-Actualizador Dual con Verificación Criptográfica (`updater.rs`)**: actualización atómica verificada por SHA-256 tanto de `Reloaded-Launcher.exe` como de `bin/gm8emulator.exe` desde GitHub Releases (`Alexpix0/Reloaded-Launcher-RUST`) con rollback si falla el reemplazo.
27. **Trazabilidad y Parches Limpios del Motor OpenGMK ([docs/ROADMAP-OPENGMK.md](docs/ROADMAP-OPENGMK.md))**: versionado clean-room de los parches aplicados al runner (`F1–F9`, Menú Rápido responsivo, pacing híbrido, DX12/Vulkan/ANGLE) y corrección de timeouts loopback en tests mock de `reloaded-online` bajo Windows paralelo.
28. **Telemetría Offline de Frame Pacing & Modpacks Comunidad (`logger.rs` + `mods_manager.rs`)**: registro opcional de percentiles (`1% low`, `frametime ms`) y validación/activación en 1 clic de paquetes de mods compatibles sin tocar los archivos base del juego.

---

## Backlog Técnico & Reglas de Evolución Futura

| Área | Objetivo Técnico | Restricción / Compuerta |
| :--- | :--- | :--- |
| **Compatibilidad de Config/Saves** | Mantener migración automática desde versiones previas (`launcher_config.json`, `launcher_stats.json`, `launcher_cache.json`, `controls.conf`, `.sav`) | Todo campo nuevo con `#[serde(default)]` + escritura atómica `.tmp` + `.bak` |
| **Clean-Room & Git** | Cero binarios `.exe`, `.sav`, `.zip` o scripts GML privativos en el historial Git | Distribuir ejecutables únicamente vía GitHub Releases |
| **Compuerta de Calidad** | Cero warnings nuevos y cero regresiones antes de cada tag | `cargo check --workspace` + `cargo test --workspace --offline` (`275+` tests) |
