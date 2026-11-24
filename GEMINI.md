# Reglas del Proyecto: Reloaded-Launcher-RUST

## 1. Identidad y Stack Exacto
- **Stack:** Rust 2021 (x86_64-pc-windows-msvc) nativo para Windows 10 y 11 (64 bits).
- **Propósito:** Lanzador, gestor de partidas (saves), configuración de rendimiento e importador de Pokémon Reloaded sobre el motor OpenGMK.

## 2. Mapa de Arquitectura
- `src/`:
  - `main.rs`: Entry point del launcher en Windows (`#![windows_subsystem = "windows"]` en release).
  - `ui/`: Interfaz gráfica (componentes de importación, selector de FPS, visor de saves).
  - `engine/`: Orquestación y llamada al runner OpenGMK (`gm8emulator.exe` o enlace dinámico).
  - `saves/`: Integración con la lógica atómica de guardado y backups automáticos.
  - `importer/`: Extracción y validación de archivos `.zip` o carpetas del juego.

## 3. Convenciones Locales
- **Cero dependencias pesadas:** Prohibido Electron, WebView2 o runtimes web. Mantener binario único nativo y ligero (< 25 MB RAM).
- **Integridad de saves:** Antes de lanzar el juego, generar un backup con snapshot y timestamp en el directorio de partidas.
- **Rutas seguras:** Manejar rutas de Windows con `PathBuf` canónico, evitando fallos por espacios o caracteres especiales.

## 4. Comandos de Validación
- `cargo check`: Chequeo rápido de tipos en 1 segundo.
- `cargo clippy -- -D warnings`: Linter de calidad de código Rust.
- `cargo build --release`: Generación del ejecutable `.exe` optimizado para Windows 64-bit.
- `cargo test`: Pruebas de importación, validación de assets y gestión de saves.

## 5. Rendimiento y Velocidad de Desarrollo
- **Validación instantánea:** Usar exclusivamente `cargo check` incremental durante el desarrollo; reservar `cargo build --release` para empaquetados finales.
- **Procesos desacoplados:** Jamás dejar procesos GUI interactivos bloqueando la terminal del agente. Usar `Start-Process` independiente.
