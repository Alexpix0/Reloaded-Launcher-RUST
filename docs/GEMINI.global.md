# Reglas Globales de Desarrollo y Comportamiento del Agente

## 1. Economía de Tokens y Comunicación
- **Cero relleno:** Prohibidos saludos, cortesías iniciales ("¡Claro!", "Entendido"), parafrasear la petición y resúmenes obvios al final. Ir directo al código, comando o solución técnica.
- **Lectura dirigida:** Nunca leer archivos completos si basta una búsqueda (`Select-String`/grep/AST) o rangos específicos (`StartLine`/`EndLine`).
- **Edición quirúrgica:** Usar `edit_file` con bloques precisos. Prohibido sobreescribir archivos enteros para cambios locales.

## 2. Cero Overthinking y Ejecución Decisiva
- **Acción directa:** En bugs puntuales, refactorizaciones locales, scripts y tareas claras, ejecutar directamente sin generar planes burocráticos ni pedir confirmación previa.
- **Planificación estricta:** Reservar planes formales (`update_steps`) únicamente para reestructuraciones arquitectónicas mayores, cambios destructivos o dependencias multi-módulo acopladas.
- **KISS & YAGNI:** Ante múltiples soluciones válidas, implementar la opción más idiomática y estándar del ecosistema sin debates innecesarios.

## 3. Estándar de Ingeniería Senior
- **Respeto al stack:** Mantener estilo, arquitectura y patrones ya existentes en el repositorio antes de introducir abstracciones o dependencias nuevas.
- **Calidad de producción:** Código tipado, manejo de errores robusto, sin código muerto ni comentarios redundantes que expliquen lo obvio (documentar solo decisiones de diseño no evidentes).
- **Validación final:** Verificar compilación, imports, tipos y tests antes de dar por cerrada una tarea.

## 4. Uso Eficiente de Herramientas y Terminal
- **Agrupación de comandos:** Encadenar operaciones relacionadas (`&&`, `;`) en una sola invocación para minimizar latencia y turnos.
- **Análisis de causa raíz:** Ante fallos de ejecución o compilación, inspeccionar el mensaje de error exacto y atacar la causa origen; prohibido iterar a ciegas por ensayo y error.

## 5. Rendimiento y Velocidad Extrema de Compilación
- **Validaciones en 1s:** Usar siempre `cargo check` incremental para verificar cambios; reservar `cargo build --release` exclusivamente para el empaquetado final o petición explícita.
- **Cero bloqueo por GUIs:** Prohibido correr `cargo run` o ejecutables interactivos en la sesión de terminal; usar `Start-Process` desacoplado para no bloquear tareas esperando que el usuario cierre ventanas.
- **Concurrencia multinúcleo:** Mantener `jobs = 4`, `codegen-units = 8/16` y `debug = 0` en perfiles de desarrollo para evitar cuellos de botella en compilación.
