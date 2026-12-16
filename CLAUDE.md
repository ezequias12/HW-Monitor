# HW Monitor

Monitor de hardware para Windows en Rust + Slint. En curso: **widgets de escritorio** al estilo Rainmeter.

- `docs/ROADMAP-widgets.md`: qué se construye. Arquitectura, formato de skin, criterios de aceptación y riesgos.
- Este archivo: quién hace cada cosa, en qué orden y cómo se valida.

## Al iniciar una sesión

1. Comprobar el nivel con `echo $CLAUDE_EFFORT` en Bash. Si no dice `high`, pedirle al usuario que escriba `/effort high` y esperar: `.claude/settings.json` ya lo fija, pero un valor elegido al abrir la sesión lo pisa.
2. Buscar en Engram, proyecto `hw-monitor`.
3. Mirar el [estado](#estado) y tomar la primera tarea sin marcar.
4. Leer en el roadmap la sección 3, la 4 y la de la fase actual. No leer el resto del código "por las dudas".
5. Correr `bash scripts/check.sh`. Si no termina en `CHECK OK`, arreglar eso primero.

**Una fase por sesión.** Al cerrarla, actualizar este archivo y Engram, y proponer seguir en una sesión nueva: un contexto corto gasta menos cuota.

## Proyecto

- `cargo` no está en el PATH. Todo pasa por `bash scripts/check.sh`, que valida completo, o `bash scripts/check.sh cargo <...>`.
- Release local: `powershell -ExecutionPolicy Bypass -File build.ps1`. Si la app está abierta, la cierra con `--quit` y la reabre: avisarle antes al usuario.
- Comentarios y nombres en inglés. Textos de la interfaz en español rioplatense.
- Pruebas en el mismo archivo. Cada `unsafe` con su `// SAFETY:`.
- El procedimiento de ventana de los widgets **solo encola** acciones. Windows lo llama mientras `APP` está prestado y tocarlo ahí provoca un pánico.
- No copiar ni traducir código de Rainmeter (GPL-2.0). Las skins ajenas van en `skins/local/`, fuera de git: el repo es público.
- No mover el mouse del usuario ni usar Win+D sin avisar: está usando la PC.
- La identidad de git de este repo es local (`ezequias12`). No cambiarla.

## Versiones

- `main` es lo publicado. Cada cambio va en una rama nueva que sale de `main`.
- SemVer en `Cargo.toml` y `helper/Cargo.toml`, siempre iguales. Romper el formato de skin o `config.json` sube el primer número.
- Anotar cada cambio visible en `CHANGELOG.md`, en "Sin publicar".
- Al publicar, con el visto bueno del usuario: `check.sh`, `cargo audit` (instalado en `target/audit/bin`), commit en `main` y etiqueta `vX.Y.Z`. `.github/workflows/build.yml` compila x64 y ARM64, prueba el instalador en las dos y crea la release con el texto de `CHANGELOG.md`.
- El instalador tiene que llamarse `HW-Monitor-Setup.exe`: la app instalada lo busca con ese nombre para actualizarse (`src/update.rs`). No cambiar el `AppId` de `packaging/installer.iss`.

## Orquestación

Por pedido del usuario (15/12/2026), en este repositorio estas reglas **reemplazan** a la orquestación con Orca del `CLAUDE.md` global. No se usan Codex, Antigravity, OpenCode ni workers de Orca.

El usuario **pide expresamente** delegar con la herramienta Agent y los tres subagentes de `.claude/agents/`, según las tablas de abajo. No hace falta volver a preguntarle.

### Roles

| Rol | Modelo | Índice AA | Tokens de salida por tarea | Minutos por tarea |
|---|---|---|---|---|
| **Orquestador** | Opus 5.5 high | 52 | 60 mil | 8,9 |
| `opus-medium` | Opus 5.5 medium | 48 | 44 mil | 6,8 |
| `opus-low` | Opus 5.5 low | 35 | 19 mil | 2,9 |
| `haiku-xhigh` | Haiku 5.5 xhigh | 35 | 136 mil | 9,4 |

Fuente: Artificial Analysis Intelligence Index v5.0.2, consultado el 15/12/2026 ([Opus](https://artificialanalysis.ai/models/releases/claude-opus-5-5), [Haiku](https://artificialanalysis.ai/models/releases/claude-haiku-5-5)). Mide tareas generales, no este repo. Los valores del `CLAUDE.md` global para estos modelos pueden diferir: acá valen estos.

Qué significa para delegar:

- **Haiku xhigh y Opus low empatan en inteligencia.** Haiku no es un paso más arriba ni más abajo: es otra forma de pagar lo mismo.
- **Haiku cuesta 40 veces menos por token** (USD 0,10 / 0,50 contra 4 / 20 por millón), pero escribe 7 veces más y tarda el triple. Además, **con más de 100 mil tokens de contexto su precio se multiplica por 5** y la ventaja casi desaparece. Conviene solo con encargos de pocas lecturas.
- **Opus medium ahorra poco frente a hacerlo directo:** 27 % menos salida que high, y arranca sin contexto. Conviene para módulos grandes y separables, sobre todo porque mantiene corto el contexto del orquestador.
- **Entre Opus low y medium hay un salto real** (35 a 48). Ante la duda entre los dos, medium: rehacer cuesta más.
- No hay datos publicados de cuánto descuenta cada modelo de la ventana de 5 horas. El precio de API es solo una aproximación.

### Reglas fijas

1. **Máximo 1 subagente a la vez**, de cualquier tipo, incluidos Explore y Plan. Está forzado en `.claude/settings.json`; no subirlo.
2. Lanzarlo con `run_in_background: false` y esperar. No trabajar en paralelo.
3. Usar solo `haiku-xhigh`, `opus-low` y `opus-medium`. Nunca `fork`, que corre en high, ni cambiar `model` o `effort` al invocarlos.
4. **No delegar lo que se hace más rápido que explicarlo**: menos de unas 60 líneas en un archivo que el orquestador ya leyó.
5. Nunca se delega: arquitectura, contratos entre módulos, `unsafe` o Win32 nuevo, depuración sin causa conocida, diseño visual de las skins y la validación.
6. El orquestador escribe primero el contrato (tipos, firmas y casos de prueba) y después delega.

### A quién

| Encargo | Quién |
|---|---|
| Función pura con firma y casos dados; repetir un patrón; documentación | `haiku-xhigh` |
| Cambio chico en código existente, con un patrón cercano para copiar | `opus-low` |
| Módulo completo con contrato: parser, evaluador, pantalla, dibujo sobre base existente | `opus-medium` |
| Todo lo de la regla 5, y lo que no entre claro en otra fila | Orquestador |

### Cómo se escribe un encargo

El subagente no ve este archivo ni la conversación. Cada encargo lleva:

1. **Objetivo** en una o dos frases.
2. **Archivos** que puede tocar y los que tiene que leer, con rangos de líneas.
3. **Contrato:** firmas exactas y casos de prueba con valores.
4. **Patrón** a imitar, con `archivo:línea`.
5. **Qué queda afuera.**
6. **Terminado cuando** `bash scripts/check.sh` da `CHECK OK` y se cumple lo que se enumere.

### Validación

Antes de delegar, el árbol de git tiene que estar limpio. Al volver, el orquestador, sin confiar en el informe:

1. `git status --short`: solo cambiaron los archivos permitidos.
2. Lee el diff completo. Busca pruebas aflojadas, `unwrap` nuevos, APIs inventadas y cosas que nadie pidió.
3. Corre `bash scripts/check.sh` él mismo.
4. Si hay algo visible, lo mira: `--skin-shot` o una captura.
5. Recién ahí marca la tarea y hace un commit local en la rama de la fase. Push y merge, solo con el visto bueno del usuario.

### Si lo hace mal

**Cuenta como fallo:** no pasa `check.sh`, rompe el contrato, toca archivos de más, afloja una prueba, inventa una API, informa algo falso o hay que reescribir más de un tercio.

1. **Primer fallo:** una sola corrección al mismo subagente con SendMessage, con el error concreto. Conserva su contexto y sale más barato que empezar de nuevo.
2. **Segundo fallo:** se descarta su parte y no se le insiste. De `haiku-xhigh` u `opus-low` pasa a `opus-medium`, nunca de uno al otro porque tienen el mismo nivel. De `opus-medium` pasa al orquestador.
3. **Se anota en el registro** y ese tipo de encargo **no se vuelve a delegar a ese modelo**. El registro manda sobre la tabla "A quién" y sobre el plan de fases.
4. Si el fallo vino de un encargo mal escrito, se anota así y no cuenta contra el modelo.

### Cuota

- El orquestador no ve la cuota. Al cerrar cada fase, pedirle al usuario el dato de `/usage` y anotarlo en el registro.
- Si el usuario avisa que queda poca, o aparece un error de límite: dejar el árbol en un estado que compile, hacer commit local, actualizar el estado y parar.
- Si un subagente se corta por `maxTurns`, revisar lo que dejó antes de reanudarlo. Si iba mal, cuenta como fallo.

### Registro de delegación

Solo lo que cambia una decisión futura: fallos, límites encontrados y consumo por fase.

| Fecha | Tarea | Subagente | Resultado | Regla que queda |
|---|---|---|---|---|
| 16/12/2026 | F1 a F5 y 7.3 | Los tres | Sin fallos. Tokens por encargo: haiku 28 a 58 mil, low 28 a 37 mil, medium 49 a 186 mil | Falta el dato de `/usage` |

## Plan de implementación

El orden es el de la lista. **O** = orquestador, **M** = `opus-medium`, **L** = `opus-low`, **H** = `haiku-xhigh`. Cada fase va en su rama, `widgets/f1` a `widgets/f7`. La asignación es un punto de partida: la corrige el registro.

### Estado

**v1.0.0 (16/12/2026) es la línea base**, en `main`. Incluye F1 a F5 y 7.3, con el visto bueno visual del usuario. F6 espera las skins que elija. **v1.1.0** agregó instalador, ARM64 nativo y actualizaciones, probados en máquinas de GitHub x64 y ARM64; falta verla en una PC ARM real. Queda:

- **Con el usuario:** 1.7 (dio por buenos los widgets en general, sin detallar Explorador ni suspensión), pantalla completa y segundo monitor.
- **7.1:** 400 aperturas y cierres de los 9 widgets y 70 min quietos (16/12/2026): memoria estable en 51 MB, 21 objetos GDI. Falta la de 24 h.
- **7.2:** skins a 125 % y 150 % y panel a 150 % revisados con capturas. Falta en un monitor real con esa escala.

### F1. Ventana de escritorio

- [x] 1.1 **O** `widgets/window.rs`: ventana layered sin foco y cola de acciones
- [x] 1.2 **O** `widgets/paint.rs`: base de Direct2D y DirectWrite, con escala
- [x] 1.3 **H** `widgets/place.rs`: anclas, imán y límites de monitor. Geometría pura
- [x] 1.4 **O** Arrastre propio conectado a `place.rs`
- [x] 1.5 **O** `widgets/stack.rs`: capas, Win+D, Explorador, pantalla completa
- [x] 1.6 **L** `settings.rs`: sección `widgets`, imitando la carga y guardado actuales
- [ ] 1.7 **O** Prueba con el usuario: Win+D, reinicio del Explorador, suspensión

Win+D es el mayor riesgo. Si no se resuelve, parar y decidir con el usuario antes de F2.

### F2. Motor de skins

- [x] 2.1 **O** Cerrar el formato y los tipos de `skin.rs` y `scene.rs`
- [x] 2.2 **M** `skin.rs`: lectura y validación de TOML, errores con línea
- [x] 2.3 **H** `view.rs`: separar los puntos de `curve` sin cambiar su resultado
- [x] 2.4 **L** `value.rs`: datos, formatos, hora y fecha en español
- [x] 2.5 **O** `worker.rs`: métricas pedidas por widgets abiertos
- [x] 2.6 **M** `scene.rs`: resolver figuras y detectar cambios
- [x] 2.7 **M** `paint.rs`: `text`, `box`, `bar`, `line`, `image` y fuentes de la skin
- [x] 2.8 **L** Recarga al guardar, como `App::reload`
- [x] 2.9 **L** `--skin-check` y `--skin-shot`
- [x] 2.10 **H** `tray.rs`: submenú Widgets
- [x] 2.11 **O** Skins Reloj, Sistema y Red
- [x] 2.12 **O** Medir RAM y CPU contra los límites del roadmap

### F3. Manejo desde la app

- [x] 3.1 **O** Contrato entre Slint y Rust para la sección Widgets
- [x] 3.2 **M** Pantalla: lista con vista previa, opciones y editor de `vars`
- [x] 3.3 **L** Conectar las opciones con `config.json`
- [x] 3.4 **L** Menú con clic derecho
- [x] 3.5 **M** Modo "Editar disposición"
- [x] 3.6 **L** Perfiles
- [x] 3.7 **O** Acciones al hacer clic, de una lista cerrada

### F4. Elementos avanzados

- [x] 4.1 **O** Comprobar sombra y desenfoque, y decidir
- [x] 4.2 **M** `expr.rs`: evaluador de cálculos
- [x] 4.3 **L** `ring` e `histogram`
- [x] 4.4 **M** `needle` y `shape`
- [x] 4.5 **M** Degradados, contornos y recorte
- [x] 4.6 **H** `show`, usando `expr.rs`
- [x] 4.7 **M** Suavizado entre lecturas
- [x] 4.8 **O** Skins Reloj analógico, Anillos y Tablero

### F5. Fuentes nuevas

- [x] 5.1 **O** Contrato de `sources/`: arranque, parada y errores
- [x] 5.2 **M** Música
- [x] 5.3 **O** Captura de audio
- [x] 5.4 **L** Espectro por bandas. Cálculo puro
- [x] 5.5 **M** Clima: pedido por internet, apagado de fábrica
- [x] 5.6 **H** Clima: interpretar la respuesta y guardar el último dato
- [x] 5.7 **O** Skins Reproductor, Espectro y Clima

### F6. Adaptar skins de Rainmeter

Se repite por cada skin que pase el usuario.

- [ ] 6.1 **O** Licencia, inventario y qué se puede traer
- [ ] 6.2 **H** Borrador de `skin.toml` con la tabla de equivalencias
- [ ] 6.3 **O** Comparar con el original y ajustar
- [ ] 6.4 **H** Guía `docs/adaptar-skins.md`, después de la segunda skin

### F7. Publicación

- [ ] 7.1 **L** Medición de 24 h: memoria y recursos gráficos
- [ ] 7.2 **O** Escalas de 125 % y 150 %, dos monitores
- [x] 7.3 **H** README y guía de skins
- [x] 7.4 **O** Licencia MIT y versión publicada. v1.1.0 agregó instalador, ARM64 y actualizaciones
