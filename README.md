# 🚀 Reloaded Launcher (Windows 64-bit) — `v1.1.3`

Un launcher y supervisor nativo desarrollado en **Rust + C (Win32)** para **Windows 10 y 11**, diseñado para llevar la experiencia de **Pokémon Reloaded** al estándar moderno de PC mediante el motor cleanroom **OpenGMK**.

> 🗺️ **Planificación y futuro del proyecto:** consulta el [Roadmap Oficial (`ROAD.md`)](ROAD.md) y la hoja de ruta técnica del motor en [docs/ROADMAP-OPENGMK.md](docs/ROADMAP-OPENGMK.md).

---

## 💡 ¿De dónde nace este proyecto?

Si jugaste el port de Android de Pokémon Reloaded, ya conoces la idea: un launcher moderno donde tú mismo suministras tu copia del juego en `.zip` y el sistema se encarga de ejecutarlo de forma fluida, limpia y sin depender del runner monolítico original de Game Maker 8 (creado en 2008 y limitado a 32-bit).

Este proyecto es una **reinvención y evolución de esa idea adaptada a PC**. En lugar de tener que lidiar con micro-stuttering, límites de 30 FPS rígidos, riesgo de partidas corruptas si el juego se cierra de golpe o incompatibilidades en pantallas de alta tasa de refresco, este launcher actúa como un **supervisor desacoplado** que levanta el juego sobre **OpenGMK** (el motor nativo en Rust), ofreciendo estabilidad, seguridad y mejoras de rendimiento reales.

---

## ✨ Características Principales (`v1.1.3`)

* **⚡ Rendimiento Nativo de 64 bits + Capa C Win32:** Ejecución limpia sobre OpenGMK en Rust, sonda DXGI/RAM/CPU `< 1 ms`, frecuencia real del monitor, perfil Alto Rendimiento temporal sin UAC y preferencia de GPU dedicada en `HKCU`.
* **🎯 Frame Pacing Híbrido (30 / 60 / 120 FPS / VSync / Libre):** Eliminación de tirones sin alterar la velocidad lógica base, buffers OpenGL sin realojamiento e interpolación de cámara.
* **⚡ Menú Rápido In-Game Responsivo & Speedhack (`x0.5`–`x20`):** Overlay OpenGL nítido (`1x`/`2x` con fuente Arimo integrada) adaptable a pantallas `16:9`, `4:3` y `4:8`, tecla libre configurable desde el Launcher (`F11` por defecto / `Select + Start`) y **Turbo Directo** (`F8` por defecto) bloqueado automáticamente a `x1.0` en Zibelan Público.
* **🎮 Fidelidad Completa a *The Last Beta* (`F1–F12`):** Conserva intactos `F1` (ayuda integrada), `F2` (reinicio), `F3` (cheats in-game), `F4` / `Alt+Enter` (pantalla completa nativa), `F5`/`F6` (guardado/carga), `F7` (cambio de aspecto de pantalla) y `F9` (captura PNG).
* **🕹️ Mapeo Visual en Vivo de Mando:** Diagramas interactivos en tiempo real para Xbox Series, PS5 DualSense, PS4 DualShock, Switch Pro y mando genérico (`gilrs` + `controls.conf`).
* **🛡️ Protección Atómica + Ficha Viva 3×2:** Snapshots SHA-256 antes de cada sesión con rollback, caché local de 1025 sprites Pokémon y Ficha de Entrenador por ranura.
* **🌐 Wi-Fi / Hotspot LAN Relay & Sync Online SHA-256:** Servidor Relay LAN integrado 100% compatible con ROZ y descarga verificada de componentes sin depender de stubs GUI externos.
* **📦 Filosofía Clean-Room (Tú pones el juego):** Libre de assets propietarios. Solo seleccionas tu `.zip` / `.7z` de Pokémon Reloaded en el Importador y el launcher lo deja listo.

---

## 🎮 Cómo se usa

1. Descarga el paquete desde las **[Releases](https://github.com/Alexpix0/Reloaded-Launcher-RUST/releases)** y descomprímelo donde prefieras.
2. Abre `Reloaded-Launcher.exe`.
3. En la pestaña **Importador y Caché**:
   * Haz clic en **Seleccionar Archivo .ZIP** y elige tu archivo de Pokémon Reloaded (o si ya tienes el juego descomprimido, puedes colocarlo en la carpeta `game/`).
4. En la pestaña **Ajustes**:
   * Elige tu modo de render preferido (30 FPS nativo, 60 FPS, 120 FPS o VSync).
   * Opcionalmente, activa el contador de FPS.
5. Ve a **Jugar** y pulsa **▶ INICIAR POKÉMON RELOADED**. ¡A disfrutar!

---

## 🛠️ Estructura del Repositorio

```text
Reloaded-Launcher-RUST/
├── assets/controllers/        # Diagramas de mandos embebidos en el binario
├── crates/
│   └── reloaded-cleanroom/    # Lógica cleanroom de guardado, ROZ y utilidades SHA-256
├── docs/                      # Reglas y roadmaps técnicos del motor (ROADMAP-OPENGMK.md)
├── native/
│   └── win_opt.c              # Micro-módulo C/Win32 (DXGI, WinHTTP streaming, energía/Hz)
├── src/
│   ├── config.rs              # Configuración persistente atómica (launcher_config.json)
│   ├── controls.rs            # Mapeo de teclado/mando (controls.conf + gatillos)
│   ├── gamepad_visual.rs      # Renderizado interactivo en vivo de mandos
│   ├── importer.rs / cache.rs # Extracción segura ZIP/7z y caché CRC32
│   ├── lan_server.rs          # Relay LAN TCP/UDP compatible ROZ + sync co-op
│   ├── logger.rs / paths.rs   # Logging rotativo y rutas portables/AppData
│   ├── online_sync.rs / online_diag.rs # Sync SHA-256 y diagnóstico offline
│   ├── pkmn_sprites.rs / trainer_card.rs # Caché de sprites y Ficha Viva 3×2
│   ├── runner.rs              # Supervisor de gm8emulator.exe y variables OpenGMK
│   ├── saves.rs / stats.rs    # Escaneo, snapshots SHA-256, retención y auditoría
│   ├── updater.rs             # Actualizador vía GitHub Releases
│   ├── win_opt.rs / win_tray.rs / win_icon.rs # Bridges Win32 / Bandeja / Icono
│   └── ui.rs / ui_widgets.rs / main.rs # Interfaz egui/eframe + temas
├── Cargo.toml
├── ROAD.md                    # Roadmap oficial (v0.9.1 → v1.4.0+)
└── .gitignore                 # Estricto cleanroom (ignora game/, bins, logs y .exe)
```

---

## 👥 Créditos y Agradecimientos

Este proyecto existe gracias al trabajo apasionado de la comunidad:

* **F3R (Fernando):** Por dedicar años de su vida a crear **Pokémon Reloaded**, una auténtica joya de los fan-games que ha marcado a toda una generación de jugadores.
* **Equipo y Desarrolladores del Port de Android & OpenGMK:** Por la titánica labor de ingeniería inversa cleanroom que permitió reimplementar el runner de Game Maker 8 en Rust, haciendo posible que este juego viva en plataformas modernas sin emulación lenta.
* **Comunidad de Rust & Ecosistema Open-Source:**
  * [egui / eframe](https://github.com/emilk/egui) por la interfaz gráfica ligera e inmediata.
  * [gilrs](https://gitlab.com/gilrs-project/gilrs) por la compatibilidad con mandos modernos.
  * [rfd](https://github.com/PolyMeilex/rfd) por los selectores nativos de archivos.
  * [zip-rs](https://github.com/zip-rs/zip2) por la descompresión rápida y segura.

---

## ⚖️ Descargo de Responsabilidad (Disclaimer)

* Este proyecto es una **herramienta fanmade independiente y sin fines de lucro**.
* **Clean-Room Compliance:** Este repositorio y sus releases **NO contienen ni distribuyen** ningún asset protegido, sprite, música, script privativo de F3R ni archivos del juego original. El usuario debe poseer y suministrar legítimamente su propia copia de Pokémon Reloaded.
* Pokémon y todos los nombres relacionados son marcas registradas de **Nintendo**, **Creatures Inc.** y **Game Freak Inc.**
