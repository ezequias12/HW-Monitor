# Roadmap: adaptar cinco repos de skins de Rainmeter

Escrito el 19/12/2026. Es la fase F6 del [roadmap de widgets](ROADMAP-widgets.md#f6-adaptar-skins-de-rainmeter) llevada a escala: en vez de una skin por vez, cinco repos enteros. Cómo se traduce cada cosa está en [adaptar-skins.md](adaptar-skins.md); quién hace cada tarea, en `CLAUDE.md` (fase I).

Este documento cambia mientras se trabaja. Cada lote termina con una retrospectiva que corrige el proceso, y cada tanto hay una revisión de rumbo que puede reordenar lo que falta. Las correcciones quedan anotadas abajo, en [Bitácora](#9-bitácora-de-lotes) y [Cambios al plan](#10-cambios-al-plan).

## 1. Qué se adapta

El usuario pidió los cinco repos de skins de Rainmeter más virales o nuevos, y adaptarlos todos. El ranking salió de la búsqueda de GitHub: repos creados desde 2025, ordenados por estrellas, descartando los que no eran skins. Se clonaron en `skins/local/_rainmeter/`, que queda fuera de git.

| Repo | ★ | Licencia | `.ini` | Diseños | Estilo |
|---|---|---|---|---|---|
| [realHfde/Huffdee-RTSS-Overlays-and-Rainmeter-Skins](https://github.com/realHfde/Huffdee-RTSS-Overlays-and-Rainmeter-Skins) | 162 | MIT | 33 | 17 + 16 por resolución | Paneles de hardware para segundo monitor y pantallas de gabinete |
| [d-meloper/dmelopers-block-hud](https://github.com/d-meloper/dmelopers-block-hud) | 109 | MIT | 277 | 19 (8 adaptables) | HUD de juego de bloques, casi todo en Lua |
| [Prince-1652/EveryThing-UI](https://github.com/Prince-1652/EveryThing-UI) | 84 | MIT | 116 | 61 | Nothing OS, claro y oscuro |
| [GXX0T/NotWidgets](https://github.com/GXX0T/NotWidgets) | 31 | GPL-3.0 | 37 | 20 | Nothing OS, claro y oscuro |
| [marcelofrau/slate-rainmeter](https://github.com/marcelofrau/slate-rainmeter) | 16 | GPL-3.0 | 37 | 37 | Tarjetas de vidrio esmerilado |

**Cómo se cuenta.** Un `.ini` no es un diseño:

- Una variante clara y otra oscura son **un** diseño con tema (`theme`), como los packs propios.
- Huffdee repite el mismo panel en 16 resoluciones de pantallas de gabinete. Se adapta la base y las demás se **generan** escalando, con un script.
- Los `.ini` auxiliares de block-hud (drivers, réplicas, puentes) son la lógica de un mismo widget, no widgets.

**Licencias.** Todo queda en `skins/local/`, en la PC del usuario. Las MIT se podrían redistribuir con su autor, pero la regla del repo es que lo ajeno no entra en git. Las GPL-3.0 y las texturas del juego de bloques, además, no podrían ir en un repo MIT. Lo que sí entra en git es el proceso: esta guía, los scripts de `scripts/rainmeter/` y lo que se agregue al motor.

## 2. Qué se puede y qué no

El inventario (`python -I scripts/rainmeter/inventory.py --md <repos>`) clasifica cada skin por lo que usa. Después de leer las dudosas, la decisión por diseño es:

| | Huffdee | block-hud | EveryThing-UI | NotWidgets | Slate | Total |
|---|---|---|---|---|---|---|
| **Adaptar** (sale igual o casi) | 17 | 8 | 39 | 10 | 20 | 94 |
| **Simplificar** (se pierde una parte, anotada) | | | 12 | 9 | 2 | 23 |
| **Necesita un dato nuevo** del motor | | | 6 | | 6 | 12 |
| **No** (motivo anotado) | | 11 | 4 | 1 | 9 | 25 |

Lo que no se adapta, y por qué:

- **Menús de configuración** de la skin (EveryThing-UI `Settings/*`, NotWidgets `menu.ini`): los reemplaza Opciones en la app.
- **Integraciones con cuenta o clave** (Slate `Work/Jira`, `Confluence`, `ClaudeCost`, `CopilotQuota`, `Comms`): un widget no guarda credenciales ni consulta APIs privadas.
- **Lanzadores y botones que ejecutan comandos** (Slate `Launcher`, `Bluetooth`; EveryThing-UI `Airplane`, `Bluetooth`; block-hud `Hotbar`, `Inventory`, `Editor`): una skin no ejecuta programas.
- **Herramientas internas** de block-hud (`Utilities/*`: actualizador, diagnóstico, posición en Z) y widgets que necesitan estado y clics (Slate `Focus`, `Stopwatch`).

Lo que se simplifica, a decidir en cada ficha: las **mascotas animadas** de EveryThing-UI (239 cuadros a 30 por segundo) quedan quietas, porque una animación así contradice el objetivo de gastar poco; las **fotos** muestran una imagen fija que el usuario reemplaza en la carpeta, hasta que haya presentación de fotos; los **feriados** del calendario de Slate y la **batería de auriculares Bluetooth** de NotWidgets se dejan afuera.

## 3. Brechas del motor

**Regla:** un dato o elemento nuevo entra al motor solo si lo usan **tres diseños distintos** o más. Las variantes clara y oscura o de resolución cuentan como uno. Si no llega, el widget se simplifica o queda en "no", y la brecha se anota por si el usuario la quiere igual.

| Brecha | Diseños que la usan | ¿Entra? | Quién |
|---|---|---|---|
| Volumen general y silencio (`audio.volume`, `audio.muted`) | EveryThing-UI Volume (2), Slate Volume y Visualizer | Sí: 4 | O (Win32 nuevo) |
| Uso numérico de cada unidad (`disk.used`, `disk.c.used`...) | Huffdee (varios), NotWidgets Monitor, Slate Disk 1 a 4 | Sí: 5 o más | O |
| Día del año y días del año (`time.yday`, `time.year_days`) | EveryThing-UI Year Progress (2), Countdown (2) | Sí: 4 | Delegable: función pura con pruebas |
| Papelera: cantidad y tamaño (`system.recycle_count`, `_size`) | EveryThing-UI RecycleBin (2), Slate RecycleBin | Sí: 3 | O (Win32 nuevo) |
| Presentación de fotos de una carpeta de la skin | NotWidgets Photos (7), EveryThing-UI Photos (4) | Sí: 11 | O el contrato; el resto según el registro |
| Animación por cuadros | EveryThing-UI Pets (4), block-hud Clock | Por la regla sí, pero cuesta CPU | **Lo decide el usuario** |
| Salida y puesta del sol | Slate SunMoon | No: 1 | |
| Calidad del aire, ping, IP pública, Wi-Fi | Slate AirQuality, Ping, PublicIP; EveryThing-UI WiFi | No: 1 o 2 cada una | |
| Hora de otra zona horaria | Slate WorldClock | No: 1. Se simplifica con una variable de diferencia horaria | |

Los cambios al motor van en la rama de la fase, con pruebas y `CHECK OK`, y se anotan en `CHANGELOG.md`.

## 4. Proceso de un lote

Un **lote** son de 3 a 6 skins del mismo repo y del mismo tipo. Más chico no amortiza el encargo; más grande, el worker pierde precisión y la validación se vuelve lenta.

| Paso | Quién | Qué sale |
|---|---|---|
| 1. Ficha | O | Por skin: qué datos usa y a qué se traducen, qué se simplifica y por qué, tamaño esperado. Lo que en la guía es "a decidir" se decide acá, nunca el worker |
| 2. Encargo | O | Spec con la guía, la ficha, la skin guía a imitar y los comandos de validación |
| 3. Traducción | Worker | `skin.toml`, fuentes e imágenes copiadas, `--skin-check` limpio, capturas y lámina contra el original |
| 4. Validación | O | `git -C skins/local diff`, `--skin-check` de cada skin, medidas contra el `.ini`, lámina mirada. Sin confiar en el informe |
| 5. Corrección | Worker u O | Una corrección por mensaje al mismo worker. Si vuelve a fallar, la toma otro modelo o el orquestador |
| 6. Commit local | O | En el repo de `skins/local` (fuera de git del proyecto) |
| 7. Retrospectiva | O | Fila en la bitácora y, si corresponde, una trampa nueva en la guía o una regla nueva de delegación |

**Primer lote de cada pack (O).** El orquestador arma `pack.toml`, `tokens.toml` con los colores de los dos temas, y adapta una o dos skins guía. Las demás del pack imitan esas.

**Skins locales con historial.** `skins/local/` tiene su propio repo de git, fuera del proyecto, para ver el diff de cada worker y poder volver atrás. `_rainmeter/` (los originales) y las láminas quedan ignorados.

## 5. Aprender en el camino

El proceso tiene que salir mejor en el lote 20 que en el 1. Para eso se mide y se corrige siempre de la misma forma.

**Medición de cada lote**

| Medida | Cómo |
|---|---|
| Minutos del worker | De `worker-start` a `worker_done` |
| Corrección | Líneas que el orquestador cambió sobre las que entregó el worker |
| Fidelidad, de 1 a 5 | Geometría, tipografía, color, datos y estados, comparados con la lámina y el `.ini` |
| Errores por tipo | Posición, fuente, color, dato, recorte, sintaxis, archivos de más |
| Errores del orquestador | Ficha incompleta, dato mal decidido, comando mal escrito. No cuentan contra el modelo |

**Retrospectiva.** Al cerrar cada lote, el orquestador se pregunta tres cosas y deja una respuesta concreta, o "sin cambios" con el motivo:

1. ¿Qué error apareció que la guía o la ficha podrían haber evitado? → trampa nueva en la guía.
2. ¿El modelo rindió como se esperaba para este tipo de tarea? → fila en el aprendizaje de delegación (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md` y Engram).
3. ¿Qué hizo mal o lento el orquestador? → regla nueva en la sección del orquestador de esos mismos archivos.

**Revisiones de rumbo.** Después de L1, L4, NotWidgets, Slate y Huffdee, el orquestador relee esta sección y la siguiente y decide si:

- conviene escribir el **conversor** (abajo);
- el orden sigue teniendo sentido o hay que adelantar una brecha del motor;
- el tamaño de lote está bien, por minutos y por corrección;
- cada modelo sigue recibiendo el tipo de tarea en la que rinde.

**Conversor automático.** El roadmap de widgets lo dejó para "después de 4 o 5 adaptaciones, si queda claro qué parte es mecánica". La hipótesis es que acá conviene: Huffdee tiene 40 a 50 textos y 20 formas por skin, todo con fórmulas. Se decide en la primera revisión de rumbo, con datos, y se escribe si se cumple alguna de estas:

- más de la mitad de las líneas de las skins entregadas son traducciones mecánicas de la guía (posición, color, fuente);
- el mismo error mecánico aparece en dos lotes;
- el worker tarda más de 4 minutos por skin.

Si se escribe, `scripts/rainmeter/convert.py` genera un borrador de `skin.toml` con lo mecánico resuelto y un comentario `# REVISAR:` en cada decisión. Los workers pasan de traducir a completar y corregir borradores.

## 6. Delegación

Lo pidió el usuario: delegar lo que se pueda en **Muse Ember 1.1 Free** y **DeepSeek V4.1 Flash 1214 Free**, las dos en OpenCode con la variante `max`. Si una se corta por la cuota gratis, pasa a **Gemini Helium medium** en Antigravity; si falla también, lo hace el orquestador.

| Modelo | Cómo se lanza |
|---|---|
| Muse Ember 1.1 Free `max` | `--agent opencode --model "opencode/muse-ember-1.1-free#max"` |
| DeepSeek V4.1 Flash 1214 Free `max` | `--agent opencode --model "opencode/deepseek-v4.1-flash-free#max"` |
| Gemini Helium medium | `--agent antigravity --model gemini-helium-medium` |

Siempre con `--environment local --worktree current`. El usuario autorizó para esta fase hasta **dos workers a la vez** (19/12/2026): uno con cada modelo gratuito, en lotes que no comparten carpetas, y cada uno con su copia numerada del ejecutable en `target/adapt/` para que recompilar el release no lo rompa.

**Hipótesis de partida**, que la bitácora confirma o tira:

1. Traducir un `.ini` con ficha y guía es una tarea de esfuerzo medio, delegable a las dos.
2. Las dos rinden parecido. Para saberlo, L1 se parte en dos mitades del mismo tipo: una a cada modelo.
3. La ficha, el diseño del pack, las brechas del motor con Win32 y la validación no se delegan (regla 5 de `CLAUDE.md`).
4. Una función pura del motor con contrato y pruebas escritas se delega, como en G1.2.

Después de L1, cada tipo de tarea va al modelo que mejor rindió en él. Dos fallos de un modelo en el mismo tipo lo sacan de ese tipo.

## 7. Orden de los lotes

Primero lo fácil y que más rinde, para que la guía madure antes de lo difícil. Cada lote deja skins que ya se pueden usar.

**Dos carriles (desde L1b).** Con dos workers a la vez, la tabla de abajo es una cola, no una secuencia:

- **Carril A** (Muse Ember) y **carril B** (DeepSeek). Cuando uno termina, toma el siguiente lote de la cola que ya tenga lo que necesita. Si un modelo se queda sin cuota, su carril pasa a Gemini Helium medium.
- **Dependencias:** cada lote de un pack nuevo espera su lote 0 (N0, S0, H0, B0), que hace el orquestador; C1 espera a M2 y C2 a M3. Dos lotes en marcha nunca comparten carpetas.
- **El orquestador trabaja adelantado.** Mientras corren los dos workers, valida lo que vuelve y prepara lo que sigue: fichas, el lote 0 del próximo pack y el motor. Por eso **M2 y M3 se adelantan**: se hacen apenas el orquestador tenga un hueco, no al final, y los lotes C se suman a la cola cuando estén listos.
- **Ejecutable por lote:** `target/adapt/hw-monitor-N.exe`, una copia nueva cada vez que el motor cambia. Un lote en marcha sigue con la suya.

| Lote | Pack | Skins | Quién |
|---|---|---|---|
| L0 | EveryThing-UI | Pack, tokens y fuentes; `Clock Digital` y `Utilities/CPU` como guías | O |
| L1a | EveryThing-UI | `Clock 1` (Clock y Dualtone), `Clock 2`, `Clock Digital Horizontal`, `Clock Analog Circle` | Muse Ember |
| L1b | EveryThing-UI | `Clock 3` (Clock y v2), `Clock 4`, `Clock Digital Square`, `Clock Analog Square`, `Date` | DeepSeek |
| R1 | | Revisión de rumbo: comparar modelos, decidir el conversor | O |
| L2 | EveryThing-UI | `CPU-Pill`, `Network` y `Network-Pill`, `Battery 1` y `2`, `Uptime` (sin las barras por día). `System Status` pasa a C1: necesita el uso del disco | Según R1 |
| L3 | EveryThing-UI | `Visualizer-Bar` y `-Pill`, `Player` y `Player-Pill`, `Weather`. El espectro radial (`Visualizer`) espera una brecha del motor | Muse Ember (en paralelo con L1b) |
| L4 | EveryThing-UI | `Calendar` y `Calendar-Number`, `Greeting` y `-Square`, `Mantra` | Según R1 |
| M1 | Motor | `time.yday`, `time.year_days` y `time.weekday_number`. **Hecho en L1** por el orquestador: eran 30 líneas en un archivo ya leído | O |
| L5 | EveryThing-UI | `Year Progress` y `-Circle`, `Countdown` y `-Circle` | Según R1 |
| L6 | EveryThing-UI | Mascotas quietas (8) y fotos fijas (4) | Según R1 |
| N0 | NotWidgets | Pack y tokens; `Clock/Digital/2x2` y `Monitor` como guías | O |
| N1 | NotWidgets | Relojes analógicos (2), digitales (2), pantalla de bloqueo (2) | Según el registro |
| N2 | NotWidgets | `Date`, `Battery`, `Music`, `Insights` | Según el registro |
| N3 | NotWidgets | Fotos (7), fijas | Según el registro |
| S0 | Slate | Pack, tokens y vidrio con `backdrop`; `CPU` como guía | O |
| S1 | Slate | `RAM`, `GPU`, `Network`, `System`, `Disk` | Según el registro |
| S2 | Slate | `Clock`, `DesktopClock`, `WorldClock`, `Calendar`, `Countdown` | Según el registro |
| S3 | Slate | `Weather`, `WeatherDetails`, `Forecast`, `Media`, `Visualizer`, `Battery` | Según el registro |
| S4 | Slate | `Notes`, `AIModels` | Según el registro |
| H0 | Huffdee | Pack y tokens; `Desktop Widgets/Vertical` como guía | O |
| H1 | Huffdee | `Horizontal`, `Horizontal 2`, `Sidebar`, `Sidebar 2` | Según el registro |
| H2 | Huffdee | `Second Monitor`: 16x9 y 16x9 Compact, Box y Cards | Según el registro |
| H3 | Huffdee | `Second Monitor`: Portrait y Portrait Compact, Box y Cards | Según el registro |
| H4 | Huffdee | Bases de las pantallas de gabinete (4) y el script que genera las 16 resoluciones | Según el registro |
| M2 | Motor | `disk.used` por unidad; volumen; papelera | O |
| C1 | Varios | Las skins que esperaban M2: Volume, RecycleBin, Disk 2 a 4, discos de Huffdee | Según el registro |
| M3 | Motor | Presentación de fotos | O + delegable |
| C2 | Varios | Fotos de EveryThing-UI y NotWidgets, con presentación | Según el registro |
| B0 | block-hud | Leer la lógica Lua de los indicadores y decidir qué dato muestra cada uno; pack | O |
| B1 | block-hud | Indicadores: corazones, comida, armadura, aire, experiencia | Según el registro |
| B2 | block-hud | Reloj, reloj por cuadros y fondo del inventario | Según el registro |
| F | | Revisión final, capturas, guía cerrada, Engram, `CHANGELOG.md` y compilación | O |

## 8. Riesgos

| Riesgo | Qué pasa | Cómo se maneja |
|---|---|---|
| Sin capturas por skin del original | La comparación visual es aproximada | La geometría se verifica con números del `.ini`; las capturas del README sirven para estilo y color |
| Fuentes con nombre interno distinto al archivo | El texto sale en la fuente de fábrica | La ficha dice el nombre de familia real; `--skin-shot` lo muestra |
| `FontSize` en puntos | Textos un tercio más chicos | Regla × 4/3 en la guía, comprobada en L0 |
| Cuota gratis agotada a mitad de lote | Trabajo a medias | Una skin completa por vez; revisar el árbol antes de reasignar |
| El motor crece por cada skin rara | Otro Rainmeter | Regla de tres diseños |
| Muchas horas de validación del orquestador | Se termina la cuota antes que las skins | Láminas por lote en vez de capturas sueltas; conversor si R1 lo justifica |
| Una noche no alcanza para 150 diseños | Queda a medias | El orden deja valor desde el primer lote; estado siempre al día en `CLAUDE.md` y Engram para seguir en otra sesión |

## 9. Bitácora de lotes

| Lote | Modelo | Skins | Min | Corrección | Fidelidad | Errores | Cambio que deja |
|---|---|---|---|---|---|---|---|
| L0 | Orquestador | 2 | 40 | — | 4 | Fuente con el nombre tipográfico; dos puntos y hora sin cero | `valign`, `pad`, `fontname.py` y tokens para skins sin tarjeta |
| L1a | Muse Ember | 5 | 3 | 2 líneas de unas 200 | 4,5 | Ninguno propio. Escribió en Engram sin que se le pidiera y pisó una observación | Encargo: prohibido usar Engram. Trampa de la fuente "Dot Font Eng" y variable para el tono que se pierde |
| L1b | DeepSeek V4.1 Flash | 6 | 17 | 4 líneas: el mes de `fecha` se salía de la cápsula | 4,5 | Terminó, pero perdió al compactar su contexto cómo avisar con `worker_done` y lo buscó en carpetas de configuración hasta cortarse por cuota | Encargo: el comando exacto de `worker_done`. Los meses en español son más largos: medir con SEPTIEMBRE |
| L3 | Muse Ember | 5 | 2 | Ninguna | 4 | Dejó `out.txt` y `err.txt` en la raíz del repo | Encargo: nada de archivos sueltos. La descripción del clima en español se corta con puntos suspensivos, como el `ClipString` del original |
| L6 | Gemini Helium medium | 12 | 5 | 4 líneas: las mascotas sin fondo miden 204 px (`DynamicWindowSize`) | 4,5 | Ninguno | `DynamicWindowSize=1` agranda la ventana a lo que se dibuja: medir el elemento más ancho, no la tarjeta |
| L2 | Gemini Helium medium | 6 | 6 | 2 líneas: `B:`/`S:` en `red` | 4,5 | Ninguno | Sin las barras por día, `encendida` queda vacía al medio: un dato numérico del tiempo encendido permitiría al menos la barra de hoy (M2) |
| L4a | Orquestador | 2 | 10 | — | 4,5 | Faltó copiar la fuente a `fonts/` | Grilla fija de 37 celdas que calculan su día: un calendario del mes sin motor nuevo. Token `muted` |
| L4b y L5 | Gemini Helium medium | 7 | — | 1 línea: el autor de Mantra | 4,5 | Puso de autor "Antigravity", que dice el `[Metadata]` del `.ini`, en lugar del dueño del repo | El autor sale de la licencia del repo; el `[Metadata]` se anota si difiere. Con `\n` en un texto centrado sin `size`, los renglones no se centran |
| M2 | Orquestador | — | — | — | — | Ninguno | `disk.used`, `audio.volume`, `audio.muted`, `recycle.items` y `recycle.size` (e4139af, 700692a) |
| N0 | Orquestador | 2 | — | — | 4,5 | Ninguno | Pack NotWidgets; las tortas con `ring` dejan un punto en el centro |
| N1 | Gemini Helium medium | 6 | — | Ninguna | 4,5 | Ninguno | Generador de las marcas de segundos (`n1_segundos.py`) |
| N2 | Gemini Helium medium | 4 | — | 3 líneas: dos tamaños de fuente en `fecha` y el token de la fuente en `bateria` | 4,5 | "Ndot 55" no cargaba: el token estaba mal, no el worker | `fontname.py`: un estilo que es un número pasa a peso |
| C1 | Gemini Helium medium | 4 | — | Ninguna | 4,5 | Ninguno | Volumen y papelera de EveryThing-UI con los datos de M2 |
| N2b | Gemini Helium medium | 1 | — | Cambié el logo de Spotify por una nota en colores del tema | 4,5 | Ninguno: avisó que el ícono blanco no se veía en el tema claro | `image` no tiñe: los íconos que dependen de `ImageTint` se dibujan con formas |
| M3 | Orquestador | — | 35 | — | — | Ninguno | Presentación de fotos: `image` con `folder` y `every` (632aec2) |
| N3 y C2 | Orquestador | 11 | 15 | — | 4,5 | Ninguno | Las siete fotos de NotWidgets salen de una fórmula (`n3_fotos.py`); las de EveryThing-UI pasan a carpeta |
| S0 | Orquestador | 1 | 30 | — | 4,5 | "Oxanium SemiBold" no cargaba | La regla de las fuentes era otra: familia tipográfica más `weight` (9985116) |
| S1 | Gemini Helium medium | 5 | — | 6 líneas en `disco`: el título largo pisaba el espacio | 4,5 | Ninguno propio: el título "Disco del sistema" venía de mi ficha | Medir los textos de una fila antes de escribir la ficha |
| S2a | Gemini Helium medium | 3 | — | Ninguna | 4,5 | Ninguno. Midió el espacio de Oxanium a 122 px contra la captura y corrió el texto | Con fuentes grandes, comparar contra la referencia |
| S2b | Orquestador | 2 | 25 | — | 4,5 | Un `show` de más de 1000 caracteres; una barra con cálculo sin `max` | Calendario con los días del mes anterior y el siguiente; cuenta regresiva con fechas AAAAMMDD |
| S3a | Gemini Helium medium | 3 | — | 1 línea: la sensación térmica | 4,5 | Ninguno | — |
| S4 | Orquestador | 1 | 10 | — | 4 | `click` sin `size` | Notas con 12 líneas editables; AIModels queda afuera porque sus datos vienen de internet |
| S3b | Gemini Helium medium | 5 | — | Ninguna | 4 | Ninguno. Avisó solo que `line` no acepta `battery.percent` | La perilla del volumen son 21 círculos con `show`, uno cada 5 % |
| H0 | Orquestador | 1 | 30 | — | 4,5 | Ninguno | Huffdee no tiene cuadros por segundo: el bloque FPS pasa a ser la red, o el disco si la skin ya muestra la red. `Frecuencia` no entra al lado del valor: `Frec.` |
| H1 | Gemini Helium medium | 4 | — | Ninguna | 4,5 | Ninguno. Fijó con alfa el relleno de dos curvas porque una variable no lleva alfa | — |
| H2 | Gemini Helium medium | 4 | — | 8 líneas: el número del disco no dejaba lugar a "100 %" | 4,5 | Ninguno. Avisó solo del 100 % | Un número grande al lado de rótulos se mide con su valor más ancho |
| H4a | Gemini Helium medium | 4 | — | Ninguna | 4,5 | Ninguno. Bajó una fila para que la coma no tocara la flecha y lo anotó | — |
| H3 | Gemini Helium medium | 4 | — | Ninguna (el 100 % se arregló junto con H2) | 4,5 | Ninguno | Copiar bloques de skins hermanas ya adaptadas rinde: cero dudas |
| H4b | Gemini Helium medium | 5 | — | Ninguna | 4,5 | Ninguno | — |

## 10. Cambios al plan

### block-hud descartado (19/12/2026)

- El usuario vio la captura (un HUD con el arte de Minecraft: corazones, comida, Herobrine) y prefirió no traerlo. B0 a B2 quedan fuera del plan; las cuatro skins de mascotas de EveryThing-UI siguen siendo las únicas que piden animación por cuadros.

### Huffdee (19/12/2026)

- **Las pantallas de gabinete no se generan con un script.** El plan suponía una base y 16 resoluciones escaladas. Comparando los `.ini`, son cuatro diseños distintos: barra ancha (960 × 240), barra media (800 × 360), gabinete alto (330 × 1320, con una variante de tarjetas más completa en Corsair) y gabinete medio (360 × 800). Las otras resoluciones repiten uno de esos diseños con otra proporción. Se adaptan los cuatro diseños en Box y Cards (9 skins, lotes H4a y H4b) y el tamaño se ajusta con la escala del widget.
- **Sin cuadros por segundo:** Huffdee lee FPS de MSI Afterburner. Cada bloque FPS pasa a ser la red (bajada grande, subida al lado), o el disco si la skin ya muestra la red.

### Corte de cuota de los dos gratuitos (19/12/2026, 04:47)

- **Muse Ember y DeepSeek se cortaron con un minuto de diferencia** ("Free usage limit reached"), con L6 recién lanzado y L1b terminando. El límite gratuito de OpenCode parece ser de la cuenta, no de cada modelo: dos carriles gratuitos no son dos cuotas, la gastan el doble de rápido.
- **Los dos carriles pasan a Gemini Helium medium**, como había pedido el usuario. Sus dos primeros lotes (L6 y L2) volvieron en unos 5 minutos cada uno con arreglos menores: rinde como Muse Ember en esta tarea.
- **El calendario no necesitaba motor nuevo.** La regla de tres diseños lo dejaba afuera (solo EveryThing-UI y Slate tienen grilla del mes), pero con `{= ...}` y `show` cada celda calcula su día: el orquestador lo generó con `skins/local/_adaptacion/gen/calendario.py`. Antes de pedir un elemento nuevo, probar si cálculos y condiciones alcanzan.

### L0 (19/12/2026)

- **Motor:** `valign` en `text` y formato `pad`. Casi todas las skins de Nothing OS centran el texto en vertical (`StringAlign=CenterCenter`) y usan `%I` con cero adelante. Sin esto, cada worker tenía que adivinar el alto del renglón de cada fuente. Cumple la regla de tres diseños con creces.
- **L1 reordenado:** el primer reparto le daba a DeepSeek los relojes analógicos y la fecha, más difíciles, y a Muse Ember solo relojes de texto. Así la comparación no servía. Ahora cada mitad tiene relojes sin tarjeta, uno digital con tarjeta y uno analógico.
- **`FontSize` × 4/3, sin confirmar:** contra la captura 1:1 del original (tomada a 125 %), los dígitos de Ndot salen un 10 % más chicos y unos 9 px más abajo. Una muestra con una sola fuente no alcanza para cambiar la regla: se vuelve a medir con las fuentes de L1.

### Revisión crítica antes de empezar (v1 → v2)

El primer borrador de este roadmap tenía estos problemas, corregidos antes de arrancar:

1. **Contaba archivos, no diseños.** "Adaptar todas" sobre 300 `.ini` hacía imposible el plan y duplicaba trabajo. Ahora una variante clara u oscura es una skin con tema, y las resoluciones se generan. El usuario igual recibe todas las variantes.
2. **Prometía comparar contra el original renderizado.** No hay capturas por skin y Rainmeter no está instalado (instalarlo sin preguntar no corresponde). Ahora la geometría se comprueba con los números del `.ini` y las capturas del README sirven para el estilo.
3. **Agregaba al motor lo que pidiera cada skin.** Ahora rige la regla de tres diseños, y la animación por cuadros, que cuesta CPU, la decide el usuario.
4. **Le daba todo a un solo modelo.** Ahora L1 compara los dos en lotes iguales y el resto se asigna con datos.
5. **La retrospectiva era libre.** Ahora tiene tres preguntas fijas y cada una termina en un cambio concreto o un "sin cambios" con motivo.
6. **No había forma de ver el diff de un worker**, porque `skins/local/` está fuera de git. Ahora tiene su propio repo local.
7. **El conversor quedaba descartado por la regla vieja.** Ahora se decide en R1 con criterios medibles.
