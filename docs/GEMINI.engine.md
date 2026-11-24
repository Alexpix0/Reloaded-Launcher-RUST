# Reglas del Proyecto: Reloaded OpenGMK & Launcher

## 1. Identidad y Stack Exacto
- **Stack:** Motor OpenGMK en Rust (canal `1.99.0`, edición 2021) x86_64/arm64-v8a; frontend Android en Kotlin + Jetpack Compose; transicionando a Launcher nativo Windows 10/11 en Rust.
- **Propósito:** Reimplementación nativa de alto rendimiento del runner de Game Maker 8 para ejecutar Pokémon Reloaded sin emulación, con interpolación de frames (30 a 60/120 FPS), audio moderno y arquitectura cleanroom.

## 2. Mapa de Arquitectura
- `src/OpenGMK/`: Workspace Rust del motor:
  - `gm8emulator/`: Runner core GM8 (`main.rs`, `lib.rs`), renderizado (`render/`), mandos nativos (`gamepad/` vía `gilrs`), compatibilidad (`compat/`).
  - `reloaded-cleanroom/`: Lógica cleanroom de Reloaded (`save.rs` atómico con snapshots, `world.rs` sync, `trade.rs`, `z063_sec.rs`).
  - `online/`: Networking y protocolo multijugador Zibelan (`roz.rs`, `bridge.rs`).
  - `gml-parser/` & `gm8exe/`: Parseo sintáctico de GML y contenedor `.exe` Game Maker 8.
- `android/`: Frontend móvil Kotlin/Compose (launcher, controles táctiles, configuración JNI).
- `vendor/`: Subárboles locales (`vendor/ramen` para ventanas/superficies y `vendor/udon` para audio/wav).
- `patches/`: Parches acumulativos del motor (`opengmk-*.patch`). Tratar como inmutables.
- `tools/`: Tooling de release y verificación offline (`build-067.sh`, `CHECKLIST-0.6.7.md`).
- `docs/`: Especificaciones de protocolos (`zibelan-protocol-re.md`) y merges (`merge-0.6.3.md`).
- `game/extraido/mods/`: Sistema de mods (`mod.ini`), shaders CRT y Game Boy.

## 3. Convenciones del Código Local
- **Clean-room estricto:** Prohibido commitear assets propietarios de F3R (`.zip`, `.gmk`, sprites, audios) o scripts derivados de GML. El repo permanece 100% libre de assets protegidos.
- **Persistencia atómica:** Cualquier lógica de guardado debe usar el patrón de `reloaded-cleanroom::save` (commits atómicos, timestamps, snapshots de respaldo y rollback en fallo de I/O).
- **Librerías autorizadas:** Ventanas: `vendor/ramen`. Audio: `vendor/udon`, `rustysynth`, `rmp3`. Mandos: `gilrs`. Serialización: `serde`, `bincode`. GUI de depuración: `imgui`.
- **Prohibiciones:** Prohibido introducir Electron, runtimes de Node/JS, WebView pesado o wrappers de emulación lenta (Wine/Virtualization).

## 4. Comandos Reales de Validación
- **Chequeo de tipos del motor:** `cd src/OpenGMK && cargo check --workspace`
- **Tests unitarios offline:** `cd src/OpenGMK && cargo test -p reloaded-cleanroom -p reloaded-online`
- **Compilar runner de escritorio Windows:** `cd src/OpenGMK && cargo build --release -p gm8emulator`
- **Diagnóstico de assets externos:** `cargo run -p gm8emulator -- -S <ruta_del_juego>`
- **Build release Android:** `cd android && ./gradlew assembleRelease -PappVersion=0.6.7 -PversionCode=67`

## 5. Zonas Críticas y Restricciones
- **Offline estricto en tests:** Los tests unitarios y de integración de red jamás deben conectarse a servidores reales de Zibelan/Reloaded; usar mocks locales (`127.0.0.1:0`).
- **Inmutabilidad de versiones base:** No alterar manualmente `0.4.1` / `18` en `android/app/build.gradle.kts`; los scripts de release inyectan `-PappVersion` y `-PversionCode`.
- **Target compartido de Cargo:** Usar `target/` compartido solo para chequeos (`cargo check`/`cargo test`); los empaquetados finales usan targets aislados para evitar mezclar binarios.
