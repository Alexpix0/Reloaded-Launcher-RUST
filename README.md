# 🚀 Reloaded Launcher (Windows 64-bit)

Un launcher y supervisor nativo desarrollado en **Rust** para **Windows 10 y 11**, diseñado para llevar la experiencia de **Pokémon Reloaded** al estándar moderno de PC mediante el motor cleanroom **OpenGMK**.

---

## 💡 ¿De dónde nace este proyecto?

Si jugaste el port de Android de Pokémon Reloaded, ya conoces la idea: un launcher moderno donde tú mismo suministras tu copia del juego en `.zip` y el sistema se encarga de ejecutarlo de forma fluida, limpia y sin depender del runner monolítico original de Game Maker 8 (creado en 2008 y limitado a 32-bit).

Este proyecto es una **reinvención y evolución de esa idea adaptada a PC**. En lugar de tener que lidiar con micro-stuttering, límites de 30 FPS rígidos, riesgo de partidas corruptas si el juego se cierra de golpe o incompatibilidades en pantallas de alta tasa de refresco, este launcher actúa como un **supervisor desacoplado** que levanta el juego sobre **OpenGMK** (el motor nativo en Rust), ofreciendo estabilidad, seguridad y mejoras de rendimiento reales.

---

## ✨ Características Principales

* **⚡ Rendimiento Nativo de 64 bits:** Ejecución limpia sobre el motor OpenGMK en Rust, optimizado para procesadores x86_64 multinúcleo modernos.
* **🎯 Interpolación de Frames (60 y 120 FPS):** Soporte para tasas de refresco fluidas de 60 FPS, 120 FPS o VSync automático, eliminando los tirones del motor clásico sin romper la sincronización interna del juego.
* **🛡️ Protección Atómica de Partidas:** Cada vez que pulsas *Iniciar*, el launcher genera un snapshot de respaldo con marca de tiempo y verificación criptográfica (SHA-256). Si hay un corte de luz o fallo del sistema, tu partida original está 100% a salvo.
* **📦 Filosofía Clean-Room (Tú pones el juego):** El launcher es 100% libre de assets propietarios. Solo descargas el ejecutable, seleccionas tu `.zip` de Pokémon Reloaded (o tu carpeta existente) en la pestaña de importación y el launcher lo deja todo listo.
* **⚡ Caché Rápida CRC32:** Guarda los hashes de los archivos ya verificados para saltarse escaneos pesados de assets, iniciando en décimas de segundo.
* **🩺 Supervisor de Procesos:** Si el juego llega a cerrarse o dar error, el launcher no desaparece: detecta el código de salida, captura el registro y te muestra el diagnóstico exacto.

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
├── crates/
│   └── reloaded-cleanroom/     # Lógica cleanroom de guardado y utilidades seguras
├── src/
│   ├── config.rs              # Configuración persistente (launcher_config.json)
│   ├── cache.rs               # Caché CRC32 para validación ultrarrápida
│   ├── saves.rs               # Escaneo y backups atómicos con timestamp
│   ├── importer.rs            # Extracción segura de ZIPs y detección de payloads
│   ├── runner.rs              # Supervisor en hilo secundario para gm8emulator
│   ├── ui.rs                  # Interfaz gráfica en egui/eframe con tema oscuro
│   └── main.rs                # Punto de entrada de la aplicación
├── Cargo.toml
└── .gitignore                 # Estricto cleanroom (ignora game/, bins y zips)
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
