# Roadmap: widgets de escritorio

Widgets al estilo Rainmeter dentro de HW Monitor, en Rust. Primero con skins propias. Después, adaptando skins de Rainmeter que valga la pena traer.

Estado: **F0 terminada, F1 pendiente.** Escrito el 15/12/2026.

## 1. Alcance

**Sí**
- Widgets sobre el escritorio, con transparencia real, que sobreviven a Win+D.
- Skins como carpetas con un archivo de texto: se editan y se recargan solas, sin recompilar.
- Todas las métricas que la app ya lee, más hora, música, audio y clima.
- Un camino repetible para adaptar una skin de Rainmeter.

**No**
- Compatibilidad automática con cualquier skin `.ini`. Las skins de terceros se adaptan, no se ejecutan.
- Lua, plugins `.dll` ni comandos de sistema dentro de una skin.
- Código portado de Rainmeter. Es GPL-2.0 y una traducción a Rust sería obra derivada. Se toman conceptos y comportamiento, implementados desde la API de Windows.

## 2. F0: lo que ya se comprobó

Prueba descartable hecha en esta PC (Windows 11 build 26300, i3-10100, 1920×1080, escala 100 %): 4 widgets de 300×140 actualizados cada 1 s.

| | Slint, render por software | Direct2D + ventana *layered* |
|---|---|---|
| Transparencia por píxel | Sí | Sí |
| Opacidad general | Sí | Sí |
| Click-through | Sí | Sí |
| Los clics atraviesan las zonas vacías | Sin confirmar | Sí |
| **Rotar y escalar** | **No implementado** (`rotate` y `scale` están vacíos en 1.19.1) | Sí |
| Memoria del proceso de prueba (total / privada) | 26,4 / 4,7 MB | 22,3 / 6,6 MB |
| Dibujar y presentar un widget | No medido | 0,75 ms |

**Decisión: los widgets se dibujan con Direct2D y DirectWrite.** Sin rotación no hay agujas ni buena parte de las skins de Rainmeter, que también usa Direct2D con ventanas layered. El panel, el popup y la configuración siguen en Slint.

**Costo de la decisión:** más código `unsafe` propio y una segunda forma de dibujar en la app. Se limita a dos archivos (`window.rs` y `paint.rs`).

Línea base de la app hoy: 35 MB de RAM y 0,1 % de CPU.

**Falta comprobar:** Win+D, pantalla completa, varios monitores y otras escalas. Se resuelve en F1, antes de construir encima.

## 3. Arquitectura

```
sensors/ ──> worker ──> State ──┐
sources/ (hora, música...) ─────┼──> value ──> scene ──> paint ──> window
skins/<nombre>/skin.toml ──> skin ┘   texto     figuras   Direct2D   Win32
```

| Archivo nuevo | Responsabilidad | Se prueba sin ventana |
|---|---|---|
| `src/widgets/mod.rs` | Abrir, cerrar y actualizar widgets según la configuración | Sí |
| `src/widgets/skin.rs` | Leer y validar `skin.toml` | Sí |
| `src/widgets/value.rs` | Resolver `{cpu.load}`, formatos y colores por nivel | Sí |
| `src/widgets/scene.rs` | Skin + datos = lista de figuras resueltas | Sí |
| `src/widgets/place.rs` | Geometría: anclas, imán a bordes, monitores | Sí |
| `src/widgets/paint.rs` | Figuras a Direct2D | Sí, sobre un bitmap |
| `src/widgets/window.rs` | Ventana layered, arrastre, mouse | No |
| `src/widgets/stack.rs` | Orden de ventanas, Win+D, pantalla completa | No |
| `src/widgets/expr.rs` (F4) | Cálculos | Sí |
| `src/sources/` (F2 y F5) | Un archivo por fuente que no es hardware | Sí, salvo la lectura real |

**Se reutiliza:** `State` e historial de 60 s, `Thresholds::level` para los colores, los formatos y curvas de `view.rs`, `popup::monitor` y la escritura atómica de `settings.rs`.

**Cambios en lo existente**
- `worker.rs`: leer también las métricas que pide un widget abierto, aunque estén apagadas en panel y bandeja.
- `view.rs`: `curve` hoy devuelve un texto para Slint. Se separa el cálculo de puntos para usarlo en los dos lados.
- `settings.rs`: sección `widgets`.
- `tray.rs`: submenú Widgets.

**Reglas de diseño**
1. La skin describe y la app ejecuta. Una skin es un dato, nunca código.
2. Se redibuja solo si la lista de figuras cambió respecto de la anterior.
3. El procedimiento de ventana **solo encola** acciones. Windows lo llama de forma síncrona mientras `APP` está prestado, y tocarlo ahí provocaría un pánico.
4. Una skin rota muestra su error y no afecta a los demás widgets ni a la app.

## 4. Formato de skin

Una carpeta por skin, con `skin.toml` y sus imágenes o fuentes. TOML porque admite comentarios y se edita cómodo a mano. Ejemplo orientativo, se cierra en F2:

```toml
[skin]
format = 1
name = "CPU"
author = "ezequias12"
size = [260, 120]

[vars]
accent = "#ff8a3d"
soft = "#ffffff99"

[[meter]]
type = "box"
at = [0, 0]
size = [260, 120]
radius = 14
fill = "#0b0b0bcc"

[[meter]]
type = "text"
at = [16, 12]
text = "{cpu.load}"
font = "Geist Mono"
font_size = 34
color = "level:cpu.load"      # normal, ámbar o rojo según los umbrales de la app

[[meter]]
type = "text"
at = [16, 60]
text = "{cpu.temp} · {cpu.clock}"
color = "$soft"

[[meter]]
type = "line"
at = [16, 84]
size = [228, 24]
source = "cpu.load"
color = "$accent"
```

- **Datos:** las claves que ya existen (`cpu.load`, `dgpu.temp`, `net.down`...) más `time.*`, `media.*`, `audio.*` y `weather.*`.
- **Sin dato:** muestra `N/D`, igual que el panel.
- **Unidades:** píxeles lógicos, escalados según el monitor.
- **Orden:** los elementos se dibujan en el orden del archivo.

La configuración de cada widget abierto va en `config.json`, separada de la skin:

```json
"widgets": [
  { "skin": "cpu", "monitor": "\\\\.\\DISPLAY5", "anchor": "top-right", "offset": [24, 24],
    "layer": "desktop", "opacity": 100, "scale": 100, "locked": false, "click_through": false,
    "vars": { "accent": "#5ad1ff" } }
]
```

`vars` permite recolorear un widget sin tocar la skin, y tener dos copias distintas de la misma.

## 5. Fases

Los tiempos son estimados: incluyen a los subagentes, que trabajan de a uno, y la validación. No cuentan tus pruebas ni tus decisiones. Cada fase deja la app usable.

El reparto de tareas y el avance están en `CLAUDE.md`.

| Fase | Resultado | Depende de | Estimado |
|---|---|---|---|
| F1 | Un widget fijo en el escritorio que se comporta bien | F0 | 40 min |
| F2 | Skins por archivo y 3 skins propias | F1 | 75 min |
| F3 | Manejo completo desde la app | F2 | 40 min |
| F4 | Anillos, agujas, degradados y cálculos | F2 | 60 min |
| F5 | Música, audio y clima | F2 | 55 min |
| F6 | Primeras skins de Rainmeter adaptadas | F4 | 25 min por skin |
| F7 | Pulido y publicación | F3 a F6 | 30 min, más la prueba de 24 h |

### F1. Ventana de escritorio

Es la fase con más riesgo técnico, por eso va primera y con un solo widget escrito a mano en el código.

- [x] Ventana layered sin foco, fuera de la barra de tareas y de Alt+Tab.
- [x] Dibujo con Direct2D por software, con la escala del monitor.
- [x] Arrastre propio, sin el bucle modal de Windows, para que los demás widgets no se congelen.
- [x] Imán a los bordes del área de trabajo y a otros widgets. Ctrl lo desactiva.
- [x] Guardado de posición por ancla y monitor, para que sobreviva a un cambio de resolución.
- [x] Cuatro capas: escritorio, detrás de todo, normal y siempre encima.
- [ ] Win+D: la capa escritorio sigue visible. Desde 24H2 los íconos cuelgan de `Progman` y no de `WorkerW`. En esta PC ya se comprobó que es así.
- [ ] Reinicio del Explorador, suspensión, conexión y desconexión de monitores.
- [ ] Con un juego o video a pantalla completa, los widgets "siempre encima" se ocultan y dejan de dibujar.

**Se acepta si:** el widget sigue en su lugar después de Win+D dos veces, de reiniciar el Explorador, de suspender y de reiniciar la app, y nunca roba el foco.

**Si Win+D no se puede resolver bien:** queda la capa "detrás de todo", que se oculta con Win+D, y se decide si alcanza.

### F2. Motor de skins y primeras skins propias

- [x] Lectura de `skin.toml` con errores claros: archivo, línea y motivo.
- [x] Elementos: `text`, `box`, `bar`, `line` e `image`.
- [x] Datos de las métricas actuales, hora y fecha en español.
- [x] Colores por nivel, con los umbrales ya configurados.
- [x] Fuentes del sistema y fuentes dentro de la carpeta de la skin.
- [x] Recarga al guardar. Si el archivo quedó roto, sigue la última versión válida con un aviso.
- [x] `--skin-check <carpeta>`: valida sin abrir la app.
- [x] `--skin-shot <carpeta> <salida.png>`: dibuja la skin con datos de ejemplo. Me permite diseñar y corregir viendo el resultado.
- [x] Submenú Widgets en la bandeja: abrir y cerrar cada skin.
- [x] Tres skins: **Reloj** (hora y fecha), **Sistema** (CPU, GPU y RAM en recuadros de valores grandes, como el popup) y **Red** (bajada y subida con curva).

**Se acepta si:** editar un color y guardar se ve en menos de 2 s, una skin rota no afecta a las otras, y con 4 widgets la app suma como máximo 20 MB de RAM y 0,1 % de CPU.

**Al terminar F2 ya tenés widgets para usar todos los días.**

### F3. Manejo desde la app

- [x] Sección Widgets en Configuración: lista de skins con vista previa, abrir, cerrar y duplicar.
- [x] Por widget: capa, opacidad, escala, bloqueo y click-through.
- [x] Editor de `vars`: colores y textos que la skin expone.
- [x] Menú con clic derecho sobre el widget: capa, opacidad, bloquear, recargar, abrir carpeta y cerrar.
- [x] "Editar disposición" en la bandeja: desbloquea todo a la vez y muestra los bordes. Es también la salida para un widget con click-through, que no recibe clics.
- [x] Perfiles de disposición, por ejemplo Trabajo y Juego.
- [x] Acciones al hacer clic, de una lista cerrada: abrir el panel, abrir una dirección `https`, control de música.

**Se acepta si:** todo lo que guarda `config.json` sobre widgets se puede cambiar sin abrir el archivo.

### F4. Elementos avanzados y cálculos

- [x] `ring` (anillo o arco), `needle` (aguja o imagen que rota), `histogram` y `shape` (trazo libre).
- [x] Degradados, contornos y recorte con forma.
- [x] Sombra y desenfoque. A comprobar primero: el destino de dibujo elegido puede no admitir efectos de Direct2D. Alternativa: sombra precalculada.
- [x] Cálculos: `{= (net.down + net.up) / 1048576 :1}`, con aritmética, comparación, mínimo, máximo y redondeo.
- [x] Condiciones: `show = "cpu.temp > 80"`.
- [x] Suavizado opcional de barras y agujas entre lecturas, apagado de fábrica porque consume más.
- [x] Tres skins: **Reloj analógico**, **Anillos** y **Tablero** completo.

**Se acepta si:** los dibujos de referencia pasan las pruebas y ningún cálculo mal escrito puede cerrar la app.

### F5. Fuentes nuevas

Cada una es independiente y solo funciona si un widget abierto la usa.

| Fuente | Cómo | Cuidado |
|---|---|---|
| Música | Controles multimedia de Windows: título, artista, tapa, avance | No todos los reproductores informan todo |
| Audio | Captura de la salida de sonido y espectro por bandas | Pide unos 30 cuadros por segundo. A 0,75 ms cada uno son cerca de 2 % de un núcleo, más el análisis. Se detiene en silencio |
| Clima | Servicio público por internet | **Rompe la promesa actual de "no envía datos a ningún lado".** Apagado de fábrica, con ciudad escrita a mano y aviso en README |
| Extras | Batería, Wi-Fi, ping, papelera, notas | Solo si una skin concreta los pide |

- [x] Skins: **Reproductor**, **Espectro** y **Clima**.

**Se acepta si:** cerrar el widget detiene su fuente por completo, y sin internet el clima muestra el último dato con su hora.

### F6. Adaptar skins de Rainmeter

El flujo cuando veas una que te guste:

1. Me pasás el `.rmskin`, la carpeta o el enlace.
2. Reviso la **licencia** y qué usa: elementos, datos, plugins y Lua.
3. Te digo qué sale igual, qué cambia y qué no se puede, antes de empezar.
4. La reescribo como `skin.toml` y comparo `--skin-shot` contra la captura original.
5. Si falta un elemento o dato que sirva para más skins, se agrega al motor. Si es exclusivo de esa, se simplifica.

- [ ] Guía `docs/adaptar-skins.md` con la tabla de equivalencias.
- [ ] Dos adaptaciones de prueba: una simple y una compleja, elegidas por vos.
- [ ] Carpeta `skins/local/` fuera de git.

**Licencias:** este repositorio es público. Una skin ajena se queda en `skins/local/`, en tu PC, salvo que su licencia permita redistribuirla, y siempre con su autor.

**Importador automático: no por ahora.** Se evalúa después de 4 o 5 adaptaciones, si queda claro qué parte es mecánica.

### F7. Pulido y publicación

- [ ] Prueba de 24 h: memoria estable y sin recursos gráficos perdidos.
- [ ] Pruebas con escalas de 125 % y 150 %, y con dos monitores si hay uno disponible.
- [x] README, capturas y guía para crear una skin.
- [ ] Elegir licencia para el repositorio. Hoy no tiene.
- [ ] Publicar una versión con los ejecutables y las skins.

## 6. Equivalencias con Rainmeter

| Elemento | Acá | Fase |
|---|---|---|
| String | `text` | F2 |
| Image | `image` | F2 |
| Bar | `bar` | F2 |
| Line | `line` | F2 |
| Roundline | `ring` | F4 |
| Rotator | `needle` | F4 |
| Histogram | `histogram` | F4 |
| Shape | `box`, `shape` | F2, F4 |
| Button | `image` con acción | F3 |
| Bitmap | Se convierte a `text` o `image` al adaptar | F6 |
| SVG | Se convierte a `shape` o PNG al adaptar | F6 |
| TextEdit, InputText | No | |

| Dato | Acá | Fase |
|---|---|---|
| CPU, memoria, disco, red, procesos, uptime | Métricas actuales | F2 |
| CoreTemp, SpeedFan, UsageMonitor | Métricas actuales, incluida la GPU | F2 |
| Time | `time.*` | F2 |
| Calc, String | Cálculos | F4 |
| NowPlaying, MediaKey | `music.*` | F5 |
| AudioLevel | `audio.*` | F5 |
| WebParser | Solo clima. Otros casos, uno por uno | F5 |
| Power, WifiStatus, Ping, RecycleManager, SysInfo | A pedido | F5 |
| Registry, FolderInfo, FileView, Quote | A pedido | F6 |
| Script (Lua), Plugin, RunCommand | No. La lógica útil se reescribe en el motor | |

## 7. Seguridad

- Una skin no ejecuta programas ni comandos.
- Solo lee archivos de su propia carpeta: se rechazan rutas absolutas, de red y con `..`.
- Límites de tamaño para archivos, imágenes y cantidad de elementos.
- Los `.rmskin` se abren como datos en una carpeta aparte. Nunca se ejecuta lo que traigan.
- Los widgets corren sin privilegios, igual que el resto de la app.

## 8. Riesgos

| Riesgo | Qué pasa | Cómo se maneja |
|---|---|---|
| Win+D cambia entre versiones de Windows | Widgets que desaparecen | Primera tarea de F1, aislada en `stack.rs` |
| Llamadas reentrantes de Windows | Cierre inesperado | Regla 3 de diseño, con prueba |
| Consumo que crece con cada widget | Se pierde lo liviano | Límites en F2, redibujo solo si hay cambios |
| El formato de skin cambia | Skins viejas rotas | Campo `format` desde el primer día |
| El motor crece hasta ser otro Rainmeter | Nunca se termina | Nada entra sin una skin concreta que lo use |

## 9. Forma de trabajo

- Una rama por fase, con `scripts/check.sh` en verde antes de integrarla.
- Cada fase cierra con capturas y tu visto bueno sobre el aspecto.
- Un orquestador y un subagente a la vez como máximo. Las reglas para delegar y validar están en `CLAUDE.md`.

## 10. Decisiones pendientes

| Decisión | Cuándo | Propuesta |
|---|---|---|
| Estilo visual de las skins propias | Antes de F2 | El del popup: recuadros oscuros, Geist Mono, valores grandes |
| Incluir clima, que usa internet | Antes de F5 | Sí, apagado de fábrica |
| Licencia del repositorio | Antes de F7 | Por definir |
