# HW Monitor

Monitor de hardware para Windows en Rust + Slint. En curso: **widgets de escritorio** al estilo Rainmeter.

- `docs/ROADMAP-widgets.md`: qué se construye. Arquitectura, formato de skin, criterios de aceptación y riesgos.
- `docs/ROADMAP-cristal.md`: el pack Cristal (vidrio estilo Windows 12 + Liquid Glass) y el elemento `backdrop`.
- `docs/ROADMAP-adaptacion.md`: adaptar cinco repos de skins de Rainmeter, con bitácora y retrospectivas. La guía de traducción es `docs/adaptar-skins.md`.
- Este archivo: quién hace cada cosa, en qué orden y cómo se valida.

## Al iniciar una sesión

1. Comprobar el nivel con `echo $CLAUDE_EFFORT` en Bash. Si no dice `high`, pedirle al usuario que escriba `/effort high` y esperar: `.claude/settings.json` ya lo fija, pero un valor elegido al abrir la sesión lo pisa.
2. Buscar en Engram, proyecto `hw-monitor`: `mem_current_project` tiene que dar `hw-monitor` (si no, parar y avisar; la carpeta se llama `components-usage2`), después `mem_context` y `mem_search` acotado. Leer con `mem_get_observation` toda observación que vayas a usar como verdad: la preview de búsqueda viene truncada y no sirve como identidad.
3. Mirar el [estado](#estado) y tomar la primera tarea sin marcar.
4. Leer en el roadmap la sección 3, la 4 y la de la fase actual. No leer el resto del código "por las dudas".
5. Correr `bash scripts/check.sh`. Si no termina en `CHECK OK`, arreglar eso primero.

**Una fase por sesión.** Al cerrarla, actualizar este archivo y Engram, y proponer seguir en una sesión nueva: un contexto corto gasta menos cuota. El cierre en Engram es con `mem_session_summary` (Goal, Instructions, Discoveries, Accomplished, Next Steps, Relevant Files), no solo con observaciones sueltas. Ver [Engram (obligatorio)](#engram-obligatorio-siempre).

## Proyecto

- `cargo` no está en el PATH. Todo pasa por `bash scripts/check.sh`, que valida completo, o `bash scripts/check.sh cargo <...>`.
- Release local: `powershell -ExecutionPolicy Bypass -File build.ps1`. Si la app está abierta, la cierra con `--quit` y la reabre: avisarle antes al usuario.
- Comentarios y nombres en inglés. Textos de la interfaz en español rioplatense.
- Pruebas en el mismo archivo. Cada `unsafe` con su `// SAFETY:`.
- El procedimiento de ventana de los widgets **solo encola** acciones. Windows lo llama mientras `APP` está prestado y tocarlo ahí provoca un pánico.
- No copiar ni traducir código de Rainmeter (GPL-2.0). Las skins ajenas van en `skins/local/`, fuera de git: el repo es público.
- No mover el mouse del usuario ni usar Win+D sin avisar: está usando la PC.
- La identidad de git de este repo es local (`ezequias12`). No cambiarla.

## Engram (obligatorio, siempre)

Engram es la memoria entre sesiones. Git guarda el código; Engram guarda el porqué, las decisiones y lo pendiente. Si algo no está en Engram, para la próxima sesión no pasó.

### Cuándo guardar (sin esperar al cierre de fase)

Guardar apenas esté verificado, antes de dar la tarea por terminada:

- Decisiones y su porqué, contratos entre módulos, cambios de arquitectura o de formato (`skin.toml`, `config.json`).
- Bugs: causa raíz, arreglo y cómo se verificó.
- Descubrimientos y gotchas (toolchain, Win32, Direct2D, CI, ARM64) que costaría reconstruir.
- Trabajo terminado, con evidencia: tarea F\* cerrada, commit local, merge, push, etiqueta, release, medición (7.1, 7.2, RAM/CPU), resultado de una prueba con el usuario (1.7).
- Fallos de subagente y la regla que queda; el dato de `/usage` al cerrar cada fase.
- Pendientes que necesitan al usuario, hardware real o una decisión: quedan como próximo paso explícito, nunca enterrados en el chat.

### Cómo

1. Proyecto siempre explícito: `hw-monitor` (`.engram/config.json`). Nunca escribir en `components-usage2`, proyecto viejo con 2 observaciones sueltas; si una búsqueda acotada da vacío, repetir con `all_projects` antes de concluir que algo no está.
2. Antes de guardar, buscar el tema acotado (`mem_search`). Mismo tema ⇒ actualizar la observación existente (`mem_update` o `mem_save` con el mismo `topic_key`), preservando lo que sigue válido y dejando lo reemplazado como historial. Tema nuevo ⇒ `topic_key` deliberado y distinto. Temas vivos: `architecture/desktop-widgets` (roadmap y render de widgets), `architecture/widget-packs` (packs, tokens, temas), `config/engram-rules` (esta política).
3. Formato: **What** / **Why** / **Where** / **Learned**, con rutas relativas al repo, hashes de commit y resultados de validación (`CHECK OK`, `cargo audit`) cuando apliquen. Agrupar conclusiones relacionadas en una observación; no spamear evento por evento.
4. Verificar cada guardado: ID devuelto en estado activo y relectura (`mem_get_observation` o búsqueda). Si vuelve `judgment_required`, resolver cada candidato: preguntarle al usuario solo si la confianza es baja o si un `supersedes`/`conflicts_with` toca arquitectura, política o decisión; en el resto, juzgar en silencio. Nunca afirmar "guardado" sin ID.
5. Nunca inventar un `session_id`: usar la atribución que ata el runtime del harness. Si Engram falla o hay ambigüedad de sesión, decirlo en la respuesta, no reintentar a ciegas (duplica) y dejar el pendiente anotado para la próxima sesión.

### Prohibido

- Terminar una tarea, un commit o un merge sin su guardado en Engram.
- Confiar en la captura pasiva: solo cubre salidas de subagentes delegados en algunos harnesses. El orquestador guarda explícitamente, incluido lo que vuelve de un subagente, después de validarlo.
- Guardar secretos, datos personales (la ciudad real del usuario, por ejemplo), rutas absolutas de la máquina, dumps completos de logs o progreso rutinario línea por línea.
- Presentar especulación como hecho, inventar APIs o IDs, o cerrar una sesión sin `mem_session_summary` cuando hay cierre, handoff o fin de fase.

## Versiones

- `main` es lo publicado. Cada cambio va en una rama nueva que sale de `main`.
- SemVer en `Cargo.toml` y `helper/Cargo.toml`, siempre iguales. Romper el formato de skin o `config.json` sube el primer número.
- Anotar cada cambio visible en `CHANGELOG.md`, en "Sin publicar".
- Al publicar, con el visto bueno del usuario: `check.sh`, `cargo audit` (instalado en `target/audit/bin`), commit en `main` y etiqueta `vX.Y.Z`. `.github/workflows/build.yml` compila x64 y ARM64, prueba el instalador en las dos y crea la release con el texto de `CHANGELOG.md`.
- El instalador tiene que llamarse `HW-Monitor-Setup.exe`: la app instalada lo busca con ese nombre para actualizarse (`src/update.rs`). No cambiar el `AppId` de `packaging/installer.iss`.

## Orquestación

En este repositorio se combina el rigor de validación de HW Monitor con la orquestación global de Orca (**sin Codex**, fuera de uso por cuota agotada):

- **En Claude Code:** se puede delegar usando `Agent` con los tres subagentes de `.claude/agents/` (`opus-medium`, `opus-low`, `haiku-xhigh`) o mediante workers de Orca.
- **En otros orquestadores (Antigravity, OpenCode, etc.):** se delega mediante workers supervisados de **Orca** (`claude`, `antigravity`, `opencode`), aplicando para OpenCode el workaround global (`--model "opencode/muse-ember-1.1-free#max"`, sin `--effort`, en worktree existente).
- **Prioridad absoluta al vuelo:** estar siempre atento a si el usuario da una regla, modelo o restricción de orquestación al momento de dar la instrucción. Esa indicación reemplaza de inmediato la decisión original para esa ejecución (sin modificar las reglas permanentes salvo pedido expreso).

### Roles y criterios de referencia

| Rol / Proveedor | Modelo | Razonamiento | AA Index | Referencia / uso |
|---|---|---|---|---|
| **Orquestador** | Según sesión (`Opus 5.5` / `Gemini 4 Hydrogen` / etc.) | High / Medium | — | Coordina, diseña contratos, valida |
| `.claude/agents/opus-medium` · Orca `claude` | Opus 5.5 medium | Medium | 48 | Mayor capacidad para lógica/módulos grandes |
| `.claude/agents/opus-low` / `haiku-xhigh` | Opus 5.5 low / Haiku 5.5 xhigh | Low / xhigh | 35 | Subagentes nativos de Claude Code |
| Orca `antigravity` | Gemini 4 Hydrogen | Medium | 41 | Alternativa de capacidad media vía Orca |
| Orca `opencode` | Muse Ember 1.1 Free (`#max`) | Max | 41 | Opción gratuita preferente cuando alcanza |
| Orca `opencode` | DeepSeek V4.1 Flash 1214 Free (`opencode/deepseek-v4.1-flash-free#max`) | Max | — | Gratuita. En la fase I compite con Muse Ember en lotes iguales |
| Orca `antigravity` | Gemini Helium medium (`--model gemini-helium-medium`) | Medium | — | Respaldo de la fase I si las dos gratuitas se quedan sin cuota |
| Orca `antigravity` | Gemini Helium xhigh (`--model gemini-helium-xhigh`) | XHigh | — | Ayudante de la fase J, por pedido del usuario: mitad del trabajo |

Fuentes: Artificial Analysis Intelligence Index v5.0.2 (`Opus` / `Haiku`, 15/12/2026) y referencia global (12/12/2026). Para Haiku xhigh recordar que, aunque cuesta menos por token que Opus, con >100k tokens de contexto su precio se multiplica por 5 y tarda más; conviene solo con pocas lecturas.

### Reglas fijas

1. **Máximo 1 subagente o worker a la vez en cualquier caso** (de cualquier tipo o proveedor, incluidos Explore y Plan). Nunca trabajar en paralelo; esperar siempre a que termine antes de lanzar otro. En Claude Code está forzado en `.claude/settings.json`; no subirlo.
2. **Decisión en el momento (sin asignación rígida):** no encasillar tareas a un modelo fijo. El orquestador decide siempre en el momento si resuelve directo o delega y qué proveedor/modelo conviene según el contexto real, complejidad, costo y cuota disponible — salvo que el usuario indique otra cosa en la instrucción.
3. **Uso de modelos por entorno:** en `.claude/agents/` usar solo `haiku-xhigh`, `opus-low` y `opus-medium` (nunca `fork` ni pisar `model`/`effort`). En Orca con `opencode`, pasar `--model "opencode/muse-ember-1.1-free#max"` **sin `--effort`** y sobre un worktree existente.
4. **No delegar lo que se hace más rápido que explicarlo**: menos de unas 60 líneas en un archivo que el orquestador ya leyó.
5. Nunca se delega: arquitectura, contratos entre módulos, `unsafe` o Win32 nuevo, depuración sin causa conocida, diseño visual de las skins y la validación.
6. El orquestador escribe primero el contrato (tipos, firmas y casos de prueba) y después delega.

### Cómo se escribe un encargo

El subagente/worker no ve este archivo ni la conversación. Cada encargo lleva:

1. **Objetivo** en una o dos frases.
2. **Archivos** que puede tocar y los que tiene que leer, con rangos de líneas.
3. **Contrato:** firmas exactas y casos de prueba con valores.
4. **Patrón** a imitar, con `archivo:línea`.
5. **Qué queda afuera.**
6. **Terminado cuando** `bash scripts/check.sh` da `CHECK OK` y se cumple lo que se enumere.

### Validación

Antes de delegar, el árbol de git tiene que estar limpio (o con cambios aislados en un worktree aparte). Al volver, el orquestador, sin confiar en el informe:

1. `git status --short`: solo cambiaron los archivos permitidos.
2. Lee el diff completo. Busca pruebas aflojadas, `unwrap` nuevos, APIs inventadas y cosas que nadie pidió.
3. Corre `bash scripts/check.sh` él mismo.
4. Si hay algo visible, lo mira: `--skin-shot` o una captura. La interfaz de Slint se captura sin abrir ventanas con una prueba temporal: `TestingBackendOptions { renderer_name: Some("software".into()), .. }`, `ui.window().take_snapshot()` y `bash scripts/check.sh cargo test --features i-slint-backend-testing/renderer-software <prueba> -- --ignored`. La versión de depuración no se abre: comparte `config.json` con la app del usuario.
5. Recién ahí marca la tarea y hace un commit local en la rama de la fase. Push y merge, solo con el visto bueno del usuario.
6. Guarda el resultado en Engram con el hash del commit y verifica el ID devuelto (ver [Engram (obligatorio)](#engram-obligatorio-siempre)) antes de pedir el push.

### Si lo hace mal

**Cuenta como fallo:** no pasa `check.sh`, rompe el contrato, toca archivos de más, afloja una prueba, inventa una API, informa algo falso o hay que reescribir más de un tercio.

1. **Primer fallo:** una sola corrección al mismo subagente/worker (`SendMessage` o `orca orchestration send`), con el error concreto. Conserva su contexto y sale más barato que empezar de nuevo.
2. **Segundo fallo:** se descarta su parte y no se le insiste. Se reasigna a un modelo/proveedor de mayor capacidad (p. ej. a `opus-medium` / `claude` o lo toma el orquestador).
3. **Se anota en el registro** y ese fallo queda documentado para futuras decisiones.
4. Si el fallo vino de un encargo mal escrito, se anota así y no cuenta contra el modelo.

### Cuota

- El orquestador no ve la cuota. Al cerrar cada fase, pedirle al usuario el dato de `/usage` y anotarlo en el registro.
- Si el usuario avisa que queda poca, o aparece un error de límite: dejar el árbol en un estado que compile, hacer commit local, actualizar el estado y parar (o reasignar a otro proveedor disponible si es un worker de Orca).
- Si un subagente se corta por `maxTurns` o un worker se detiene sin `worker_done`, revisar lo que dejó antes de reanudarlo. Si iba mal, cuenta como fallo.

### Registro de delegación

Solo lo que cambia una decisión futura: fallos, límites encontrados y consumo por fase.

| Fecha | Tarea | Subagente | Resultado | Regla que queda |
|---|---|---|---|---|
| 16/12/2026 | F1 a F5 y 7.3 | Los tres | Sin fallos. Tokens por encargo: haiku 28 a 58 mil, low 28 a 37 mil, medium 49 a 186 mil | Falta el dato de `/usage` |
| 18/12/2026 | G3.1 y G3.2 | OC | Sin fallos del modelo. Error de encargo, mío: seis skins con 4 o 12 px de más bajo la tarjeta, y el imán las separaba desparejo | Escribir en el encargo la fórmula del tamaño (tarjeta + [36, 40]) y comprobarla con un script antes de delegar |
| 18/12/2026 | H3.1 | OC | Se cortó por el límite de uso gratuito de OpenCode, con las cuatro ediciones ya hechas y verificando. Sin fallos del modelo | Si un worker de OC corta por cuota, revisar el árbol antes de reasignar: puede haber terminado. Detenerlo con `worker-stop` |
| 19/12/2026 | L1b y L6 | OC: DeepSeek y Muse Ember | Los dos cortaron por "Free usage limit reached" con un minuto de diferencia: el límite gratuito es de la cuenta de OpenCode, no de cada modelo. L1b ya estaba terminado; L6 no había escrito nada | Dos modelos gratuitos de OpenCode no son dos cuotas. El segundo carril va con otro proveedor (Gemini Helium medium) desde el principio |

### Aprendizaje por tipo de tarea

Cada encargo que vuelve se mide por cuánto hubo que corregir. Esta tabla manda sobre la asignación inicial de cualquier plan.

- **Delegable:** volvió con `CHECK OK`, sin tocar archivos de más y con arreglos menores (menos de un tercio).
- **No delegable a ese modelo:** una tarea de esfuerzo alto que volvió con correcciones grandes (más de un tercio rehecho, o el orquestador terminó reescribiendo la lógica o el diseño). No se le vuelve a dar: la hace el orquestador o un modelo de más capacidad.
- Antes de delegar, buscar el tipo de tarea acá. Cada fila nueva va también a Engram, tema `config/delegation-learning`.

| Fecha | Modelo | Tipo de tarea | Esfuerzo | Corrección | Veredicto |
|---|---|---|---|---|---|
| 17/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Funciones puras con firmas, fórmulas y pruebas ya escritas (G1.2: geometría del fondo y matriz de saturación) | Bajo | Ninguna. Solo reformateó con `rustfmt` pruebas mías de más de 100 columnas. Unos 5 min | Delegable |
| 17/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | HTML y JavaScript de documentación con un encargo detallado punto por punto (G1.7: catálogo para tres packs) | Medio | Ninguna. Verificó con `node --check` y no tocó nada más. Unos 6 min | Delegable |
| 17/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Documentación en español a partir del roadmap y los tokens, con estructura y viñetas pedidas (G4.2: README del pack, principios de diseño y `CHANGELOG.md`) | Medio | Mínima: una frase de más y un radio escrito a mano que pedí yo. Unos 7 min | Delegable |
| 18/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Skins TOML a partir de un diseño ya decidido: coordenadas, datos, tokens y condiciones en tablas, imitando skins guía (G3.1: Calendario, Batería, Disco y Espectro de Cristal) | Medio | Ninguna. Las renderizó, las miró y corrió `check.sh`; tarjeta idéntica a la guía. Unos 5 min | Delegable |
| 18/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Skins TOML con trazados de íconos y marcas de reloj ya calculados, estados con y sin datos y condiciones `show` (G3.2: Red, Anillos, Reloj analógico y Clima de Cristal) | Medio | Ninguna en lo suyo: los 15 trazados y las condiciones salieron exactos. Corregí seis altos que estaban mal en mi encargo, y eso no cuenta contra el modelo. Unos 3 min | Delegable |
| 18/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Cambios mecánicos en 10 skins TOML a partir de una tabla de reemplazos (H2.2: lente, sombra en 117 textos, rótulos y 19 variables de color del vidrio líquido) | Medio | Ninguna. El diff tenía solo líneas permitidas (comprobado con un script), `CHECK OK` y sin tocar el diseño | Delegable |
| 18/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Documentación en español de un cambio de diseño, con valores y secciones pedidas (H3.1: README del pack, principios, catálogo y CHANGELOG) | Medio | Mínima: una frase que le hablaba al lector en vez de contar la decisión | Delegable |
| 19/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Traducir skins `.ini` de Rainmeter a `skin.toml` con guía, ficha por skin y skins guía (L1a: cinco relojes de EveryThing-UI) | Medio | Mínima: un color pasado a variable. Midió el avance real de las fuentes en las capturas y encontró una trampa de nombres de fuente. Unos 3 min | Delegable |
| 19/12/2026 | OpenCode DeepSeek V4.1 Flash 1214 Free `#max` | Lo mismo que L1a, con relojes de dos fuentes superpuestas, uno analógico y una fecha con anillo (L1b) | Medio | Mínima: achicar el mes de la fecha. Las skins, bien; pero al compactar su contexto perdió cómo avisar con `worker_done` y lo buscó en carpetas de configuración. Unos 17 min | Delegable, con el comando de `worker_done` escrito en el encargo |
| 19/12/2026 | OpenCode Muse Ember 1.1 Free `#max` | Lo mismo con espectro, reproductor con botones y clima con íconos por código (L3) | Medio | Ninguna. Dejó dos archivos sueltos en la raíz. Unos 2 min | Delegable |
| 19/12/2026 | Antigravity Gemini Helium medium | Lo mismo con imágenes recortadas, fotos con un PNG transparente de relleno, batería, red y tiempo encendido (L6 y L2) | Medio | Mínima: el ancho de una ventana y dos rótulos. Miró cada captura y armó la lámina. Unos 5 min por lote | Delegable |
| 19/12/2026 | Antigravity Gemini Helium medium | Lo mismo para NotWidgets y EveryThing-UI con temas claro y oscuro, datos nuevos (volumen, papelera) y un reproductor simplificado a su estado en reposo (L4b, L5, N1, N2, C1, N2b) | Medio | Mínima: un autor tomado del `[Metadata]`, dos tamaños de fuente. En N2b avisó solo que un ícono blanco no se veía en el tema claro | Delegable |
| 19/12/2026 | Antigravity Gemini Helium medium | Tarjetas de Slate con gráficos, relojes con la hora de otra ciudad calculada y una tabla de 30 frases con `show` por día (S1, S2a) | Medio | Ninguna propia: corregí un título largo que venía de mi ficha. Midió contra la captura de referencia por su cuenta | Delegable |
| 19/12/2026 | Antigravity Gemini Helium medium | Paneles grandes de hardware con anillos, gráficos y tarjetas, con el bloque FPS reemplazado según la ficha y coordenadas con desplazamiento negativo (H1 a H4b, 21 skins) | Medio | Mínima: el número del disco achicado en 8 skins para que entre "100 %", que el mismo worker había avisado | Delegable |
| 19/12/2026 | Antigravity Gemini Helium xhigh | Función nueva en Rust y Slint con contrato y pruebas escritas (J1: cerrar la disposición y `[pack] scale`) | Medio | Ninguna en el código: solo moví sus viñetas del CHANGELOG. Unos 10 min | Delegable |
| 19/12/2026 | Antigravity Gemini Helium xhigh | Ventana nueva de Slint con Win32 ya resuelto en el repo (J3: opciones rápidas) | Alto | Menor a un tercio, pero no vio un error de altura que solo aparece en la ventana real (las filas creadas después de `show()` no cuentan). Arregló por su cuenta un bug de identidad en `Widgets::sync`. Unos 25 min | Delegable, con una prueba que mida el tamaño de la ventana en el encargo |
| 19/12/2026 | Antigravity Gemini Helium xhigh | Skins TOML a partir de dos guías y una ficha (J5: Clima y Red de Grafito, y el README) | Medio | Mínima: tres ajustes de color y margen, que él mismo había anotado como dudas. Unos 15 min | Delegable |

### Aprendizaje del orquestador

Lo que el orquestador hizo mal o lento, y la regla que queda. Se revisa al empezar cada fase, igual que la tabla de arriba. Cada fila va también a Engram, tema `config/delegation-learning`.

| Fecha | Qué pasó | Regla que queda |
|---|---|---|
| 19/12/2026 | Al escribir `docs/adaptar-skins.md` pisé la guía que ya existía (la del pack Fluent) sin leerla. La recuperé de git y quedó como historial al final | Antes de crear un documento, `git ls-files <ruta>`: si existe, leerlo y editarlo. Nunca `Write` sobre un archivo no leído |
| 19/12/2026 | El encargo de L1a no prohibía usar Engram y el worker de OpenCode guardó su informe con `topic_key` de otro tema: pisó la observación de los packs (#2769). La restauré desde su historial | Todo encargo dice "No uses Engram". Al volver un worker, si menciona un ID de Engram, revisar esa observación con `include_history` |
| 19/12/2026 | El catálogo local de OpenCode decía que `deepseek-v4.1-flash-free` era la versión 1017; el usuario dijo 1214. El catálogo en vivo (models.dev) confirmó 1214 | Para saber qué versión hay detrás de un modelo, mirar el catálogo en vivo, no la copia local, y preguntarle al usuario solo si no coinciden |
| 19/12/2026 | Iba a agregar al motor una grilla del mes para el calendario, que no cumplía la regla de tres diseños. Con `{= ...}` y `show` cada celda calcula su día y alcanzó con un generador de 100 líneas | Antes de pedir un elemento nuevo al motor, probar si cálculos y condiciones alcanzan |
| 19/12/2026 | La regla de fuentes de L0 ("la familia tipográfica no sirve") era una generalización de un solo caso. En S0 "Oxanium SemiBold" no cargaba y era "Oxanium" con `weight = 600` | Ante una fuente que no carga, armar una skin de prueba con todos los nombres candidatos y mirar una sola captura, antes de fijar una regla |
| 19/12/2026 | En la ficha de S1 puse un título en español ("Disco del sistema") que no entraba al lado del valor de la misma fila | Medir en la ficha los textos que comparten fila con el ancho que les deja el original |

## Plan de implementación

El orden es el de la lista. **O** = orquestador, **M** = `opus-medium`, **L** = `opus-low`, **H** = `haiku-xhigh`. Cada fase va en su rama, `widgets/f1` a `widgets/f7`. La asignación es un punto de partida: la corrige el registro.

### Estado

**v1.0.0 (16/12/2026) es la línea base**, en `main`. Incluye F1 a F5 y 7.3, con el visto bueno visual del usuario. F6 espera las skins que elija. **v1.1.0** agregó instalador, ARM64 nativo y actualizaciones, probados en máquinas de GitHub x64 y ARM64; falta verla en una PC ARM real. Queda:

- **Con el usuario:** 1.7 (dio por buenos los widgets en general, sin detallar Explorador ni suspensión), pantalla completa y segundo monitor.
- **7.1:** 400 aperturas y cierres de los 9 widgets y 70 min quietos (16/12/2026): memoria estable en 51 MB, 21 objetos GDI. Falta la de 24 h.
- **7.2:** skins a 125 % y 150 % y panel a 150 % revisados con capturas. Falta en un monitor real con esa escala.
- **G (18/12/2026):** pack Cristal terminado en la rama `widgets/packs-cristal`, sin push ni merge: espera el visto bueno del usuario y la versión 1.2.0. Visto en el escritorio real con el fondo del usuario y medido: en release, un tick de vidrio cuesta lo mismo que en Fluent y arrastrar el Tablero 12 ms por paso. Falta con el usuario: cambiar el fondo con la app abierta, una presentación de diapositivas, la transparencia apagada, dos monitores, arrastrar y opinar sobre el estilo.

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

### G. Pack Cristal (estilo Windows 12 + Liquid Glass)

Rama `widgets/packs-cristal`; roadmap en `docs/ROADMAP-cristal.md`. **OC** = OpenCode, Muse Ember 1.1 Free `#max`, como worker de Orca en `--worktree current`. Por pedido del usuario (17/12/2026), esta fase delega en OC en lugar de los subagentes de `.claude/agents/`. Mientras corre un worker, el orquestador no toca archivos que compilen ni skins: solo documentos o una carpeta aparte.

- [x] G0.1 **O** Investigación, `docs/ROADMAP-cristal.md` y este plan
- [x] G1.1 **O** Contrato de `backdrop`: tipos, firmas y casos de prueba
- [x] G1.2 **OC** `wallpaper.rs` puro: dónde va el fondo según el modo y matriz de saturación, con pruebas
- [x] G1.3 **O** `wallpaper.rs`: leer el fondo de cada monitor con `IDesktopWallpaper`
- [x] G1.4 **O** `skin.rs` y `scene.rs`: elemento `backdrop`
- [x] G1.5 **O** `paint.rs`: componer, desenfocar, saturar y recortar
- [x] G1.6 **O** `mod.rs`, `window.rs` y `shot.rs`: posición, arrastre, cambio de fondo y fondo de muestra
- [x] G1.7 **OC** `docs/catalogo-packs.html` preparado para tres packs
- [x] G2.1 **O** `tokens.toml` y `pack.toml`
- [x] G2.2 **O** Skins guía: Reloj, Sistema y Reproductor
- [x] G3.1 **OC** Calendario, Batería, Disco y Espectro, imitando las skins guía
- [x] G3.2 **OC u O** Red, Anillos, Reloj analógico y Clima, según cómo salga G3.1
- [x] G3.3 **O** Tablero
- [x] G4.1 **O** `backdrop` en `docs/formato-skin.md`
- [x] G4.2 **OC** README del pack, `docs/cristal-design-principles.md` y `CHANGELOG.md`
- [x] G4.3 **O** Capturas en `docs/shots/cristal-dark` y `cristal-light`, y catálogo completo. Lo hizo el orquestador: era un bucle de una línea. Sumó la pestaña Cristal y la tercera columna de Comparar en la app
- [x] G5.1 **O** Validación final, medición, registro de delegación, Engram y commit. `CHECK OK`, `cargo audit` sin vulnerabilidades, Vercel y Fluent sin cambios visibles, 24 capturas revisadas. El fondo pasó a filtro lineal: la mitad del costo sin diferencia visible

### H. Cristal líquido

Rama `widgets/cristal-liquido`, sale de `widgets/packs-cristal`. El usuario vio Cristal (18/12/2026) y pidió la estética translúcida de Apple. De cuatro variantes del Sistema eligió la 4: vidrio claro con refracción del borde, anillos, texto blanco y menos datos. También pidió poder cambiar los colores de cada widget, porque los de fábrica le parecen chillones.

- [x] H1.1 **O** `refract` en `backdrop` (lente con mapa de desplazamiento en píxeles físicos) y variables que toman un token del pack (`$blue`), para que un color editable siga el tema. `f41ad9d`. Arrastrar el Sistema: 4,9 → 7,6 ms por paso a escala 1
- [x] H1.2 **O** `tokens.toml`: vidrio líquido (desenfoque 8, lente 24, velo 25 %) y paleta suave `tone_*`
- [x] H2.1 **O** Sistema y Anillos rediseñados, con colores por variable: guías del resto
- [x] H2.2 **OC** Las otras skins: lente, rótulos blancos y variables de color, según una tabla
- [x] H3.1 **OC** README del pack, principios de diseño y catálogo
- [x] H3.2 **O** Capturas, validación, registro, Engram (#2775) y commit `b639eb3`. Falta el dato de `/usage`

### I. Adaptar cinco repos de Rainmeter

Rama `widgets/f6-adaptar`, sale de `widgets/cristal-liquido` para que la app compilada siga teniendo Cristal. Roadmap en `docs/ROADMAP-adaptacion.md`; el orden y los lotes están ahí, y acá solo el estado. El usuario (19/12/2026) pidió adaptar todas las skins de los cinco repos de Rainmeter más nuevos y virales, aprendiendo en el camino. Delegar en Muse Ember 1.1 Free `max` y DeepSeek V4.1 Flash 1214 Free `max`; si se quedan sin cuota, Gemini Helium medium.

- Las skins adaptadas quedan en `skins/local/<pack>/`, fuera de git del proyecto, con su propio repo local para ver el diff de cada worker. Los originales, en `skins/local/_rainmeter/`.
- En git del proyecto: el roadmap, la guía, `scripts/rainmeter/` y lo que se agregue al motor.
- Mientras corre un worker, el orquestador no toca las skins de ese lote.
- **Excepción de esta fase (pedido del usuario, 19/12/2026):** hasta 2 workers a la vez, uno por modelo gratuito. Cada lote usa una copia numerada del ejecutable (`target/adapt/hw-monitor-N.exe`) para poder recompilar el release sin romper a un worker que lo está usando. La regla general de un worker por vez no cambia.

- [x] I0.1 **O** Inventario (`scripts/rainmeter/inventory.py`), guía de equivalencias, roadmap con revisión crítica y este plan
- [x] I0.2 **O** L0: pack EveryThing-UI y dos skins guía. La regla de `FontSize` × 4/3 queda sin confirmar (una muestra da 10 % más chico)
- [ ] I1 L1a (Muse Ember) y L1b (DeepSeek) hechos; falta la revisión de rumbo R1. Dos carriles que toman lotes de la cola del roadmap; el orquestador adelanta lotes 0 de cada pack y el motor (M2, M3). **Desde las 04:47 del 19/12 los dos carriles van con Gemini Helium medium:** los dos gratuitos de OpenCode se cortaron juntos por cuota
- [x] I2 EveryThing-UI: L2 a L6, con M1. Quedan afuera el espectro radial (espera el motor), los interruptores de modo avión, Bluetooth y Wi-Fi (no hay esos datos) y las skins de configuración y barra de tareas del pack
- [x] I3 NotWidgets: N0 a N3, las 17 skins
- [x] I4 Slate: S0 a S4, 20 skins; AIModels queda afuera porque sus datos vienen de internet. S2b y S4 por el orquestador
- [x] I5 Huffdee: H0 a H4, 22 skins. El bloque FPS pasa a red o disco; las 16 resoluciones de pantallas de gabinete son 4 diseños, en panel y tarjetas
- [x] I6 Motor: M2 y M3 (presentación de fotos, 632aec2), y las skins que esperaban (C1, C2, N3)
- [x] I7 block-hud: descartado por el usuario (19/12/2026). Copia el arte de Minecraft y no le interesa
- [ ] I8 **O** Cierre: revisión final, guía, Engram, `CHANGELOG.md` y compilación

### J. Pedidos del 19/12 y pack oscuro

Rama `widgets/pedidos`, sale de `widgets/f6-adaptar`. Plan, contratos y bitácora en `docs/ROADMAP-pedidos.md`. El usuario pidió (19/12/2026) orquestar con Opus 5.5 xhigh y repartir mitad y mitad con Antigravity Gemini Helium xhigh, un worker a la vez. **HX** = Helium xhigh.

- [x] J0 **O** Plan y contratos
- [x] J1 **HX** Cerrar la disposición completa y tamaño por pack (`[pack] scale`; EveryThing UI al 75 %). `7242e88`
- [x] J2 **O** El salto hacia arriba al cerrar un widget desde Configuración. `730ddee`
- [x] J3 **HX** Ventana de opciones rápidas desde el clic derecho. `4b94ada`, con dos arreglos del orquestador en la altura
- [x] J4 **O** Gastar lo mínimo con el escritorio tapado. `c85702b`; falta probarlo con el usuario en un juego o video a pantalla completa
- [x] J5 **O** y **HX** Pack oscuro **Grafito**: diseño y skins guía del orquestador, Clima, Red y README de Helium. Al ver la maqueta, el usuario sacó Red de la disposición y pidió un Sistema más técnico: lo rehizo el orquestador (CPU y GPU con tabla de datos). `55a6d11`
- [ ] J6 **O** Validación, pack al repo, disposición, documentos, Engram y compilación. Hechos el pack en `skins/grafito`, los documentos y la disposición "Grafito"; falta el visto bueno del usuario en el escritorio real y el dato de `/usage`
