# Roadmap Técnico del Motor OpenGMK (`gm8emulator`)

Hoja de ruta clean-room para el runtime nativo **OpenGMK** en Rust (`C:\reloaded-core\src\OpenGMK`) emparejado con **Reloaded Launcher** (`bin/gm8emulator.exe`).

> **Regla Clean-Room:** este documento registra únicamente comportamientos del motor GM8, APIs Win32/OpenGL, protocolos de red cleanroom (`reloaded-cleanroom` / `reloaded-online`) y mejoras de UX del runner. No contiene assets, sprites ni scripts GML propietarios.

---

## 1. Hitos ya integrados hasta `v1.1.3`

- **Frame Pacing Híbrido & Anti-Stutter (`game.rs`, `render/opengl.rs`):**
  - `hybrid_sleep_until` para `30 / 60 / 120 / Sin Límite`, eliminado jitter de `std::thread::sleep`.
  - Buffers OpenGL `gl::DYNAMIC_DRAW` + `gl::BufferSubData` y *buffer orphaning* en `commands_vbo`.
  - Integración con `OPENGMK_RENDER_HZ`, `WinTimerGuard` (`timeBeginPeriod`), prioridad elevada y anti-EcoQoS Windows 11.
  - Presupuesto de lote por frame (`11 ms`) + caché `last_window_title` + pausa de exportación de tarjeta durante speedhack `> 1.25x` (evita tirones tras varios segundos).
- **Fidelidad de Atajos Originales GM8 / *The Last Beta* (`game.rs`, `gml/kernel.rs`):**
  - **`F1`**: apertura del `help_dialog.info` integrado cuando `f1_help_menu` está activo.
  - **`F2` / `F5` / `F6` / `F10` / `F12`**: entrega íntegra al flujo original del juego.
  - **`F3`**: eliminado el secuestro `[battle-test]` (movido bajo `OPENGMK_BATTLE_TEST`), restaurando el diálogo in-game de *cheats*.
  - **`F4` / `Alt+Enter`**: pantalla completa nativa preservando geometría previa y estado maximizado (`toggle_fullscreen`, `window_set_fullscreen`, `action_fullscreen`).
  - **`F7`**: cambio de relación de aspecto (`16:9` / `4:3` / `4:8`) protegido contra mutación de tamaño en pantalla completa + `window_center` nativo Win32 (`MonitorFromWindow` / `GetMonitorInfoW` / `SetWindowPos`).
  - **`F9`**: captura PNG instantánea en `screenshots/` cuando `f9_screenshot` está activo (sin `OPENGMK_SAVESTATE_HOTKEYS`).
- **Menú Rápido In-Game Responsivo (`game.rs`, `game/draw.rs`):**
  - Fuente Arimo integrada (`draw_font_id = -1`) a escala entera (`1x`/`2x`) y paleta BGR real (`0xBBGGRR`).
  - Geometría adaptativa (`compute_quick_menu_panel`, `compute_quick_menu_row_rect`, `compute_quick_menu_chip_rects`): modo `compact` apilado en `< 470*s` (`4:8` / ventanas estrechas) y `wide` en `16:9` / `4:3`, validado por `quick_menu_responsive_layout_fits_all_aspect_ratios` entre `320×240` y `1920×1080`.
  - Speedhack `x0.5` hasta `x20` (bloqueado a `x1.0` en Zibelan público), teclas configurables vía `OPENGMK_QUICKMENU_KEY` / `OPENGMK_SPEED_KEY` / `OPENGMK_TURBO_MULT` y soporte de mando (`Select + Start`).

---

## 2. Próximos Objetivos del Motor (`v1.2.0` → `v1.4.0`)

### A. Red & Tests Offline (`v1.2.0`)
1. **Estabilizar `reloaded-online::roz::tests::refused_connect_reports_a_spanish_message` en Windows:** evitar falsos timeouts (`>2s`) en suites paralelas comprobando loopback/socket non-blocking explícito en el test sin relajar el timeout real de producción.
2. **Telemetría de Red para Lobby LAN (`WSYNC` / `WLIST` / `WPOS`):** exponer métricas ligeras hacia el Launcher (RTT, paquetes/s y peers activos) para el monitor de `v1.2.0`.
3. **Soporte completo de envío de avisos `WSAY` desde el Launcher** hacia sesiones LAN activas.

### B. Renderizado, Ventana & Compatibilidad (`v1.3.0`)
4. **Refinamiento de cambio `16:9` / `4:3` / `4:8` + Modo Sin Bordes (*Borderless Fullscreen*):** permitir conmutar entre fullscreen exclusivo y ventana sin bordes manteniendo nítido el escalado pixel-perfect (`OPENGMK_SCALING`).
5. **Backends ANGLE D3D11 / DX12 WGPU / Vulkan WGPU:** perfilado automático por GPU detectada (Intel UHD, AMD Radeon, NVIDIA) e informe de fallback limpio hacia `logs/`.
6. **Compatibilidad avanzada de Mandos (`gamepad.rs` + `gilrs`):** perfiles hot-plug en tiempo real, mapeo de triggers analógicos unificados y vibración opcional donde el hardware la soporte.

### C. Empaquetado & Mantenimiento Clean-Room (`v1.4.0`)
7. **Suite de pruebas automatizadas de regresiones visuales/layout:** ampliar tests unitarios de `draw_quick_menu` y resoluciones no estándar (`1366×768`, `1280×720`, `2560×1440`, `4:8`).
8. **Exportación reproducible de parches (`patches/`):** generar parches incrementales verificables contra el árbol upstream de OpenGMK para mantener auditabilidad completa en cada release.
