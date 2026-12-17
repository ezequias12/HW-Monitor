# Adaptar skins de Rainmeter a HW Monitor

Esta guía documenta cómo se tradujeron skins reales de Rainmeter (`.ini`) al formato declarativo `skin.toml` + `tokens.toml` de HW Monitor durante la creación del pack **Fluent**, qué equivalencias funcionan directo y qué elementos de Rainmeter no tienen conversión directa.

## 1. Skins de referencia auditadas y adaptadas

Antes de adaptar cualquier skin se verifica la licencia tanto en el repositorio como dentro de `[Metadata]` de cada `.ini`:

| Repositorio | Autor | Licencia verificada | Estado |
|---|---|---|---|
| [marcopixel/SysDash](https://github.com/marcopixel/SysDash) | Marco Vockner (`marcopixel`) | **MIT** (en `LICENSE` y en `[Metadata]`) | Adaptadas: `Clock`, `CPU`, `RAM`, `Network`, `Drive`, `Media`, `Weather` |
| [HelloWorld017/Fluent](https://github.com/HelloWorld017/Fluent) | Khinenw (`HelloWorld017`) | **MIT** (en `LICENSE` y en `[Metadata]`) | Adaptadas: `MediaCover`, `Uptime` y arquitectura de temas claro/oscuro |
| `maze404/FluentDash` | `maze404` | Conflicto: `LICENSE` dice MIT pero `[Metadata]` dice `CC BY-NC-SA 3.0` | **Descartada** para redistribución por restricción no comercial (`NC`) |

## 2. Tabla de traducción: Rainmeter `.ini` → HW Monitor `skin.toml`

### Estructura y variables

| Rainmeter (`.ini` / `.inc`) | HW Monitor (`skin.toml` / `tokens.toml`) | Notas |
|---|---|---|
| `[Metadata]` (`Name`, `Author`, `License`, `Information`) | `[skin]` (`name`, `author`, `license`, `description`, `source`, `category`) | `source` guarda la URL de origen |
| `@Include=#@#variables.inc` + `@IncludeTheme=DarkAcrylic.inc` | `tokens = true` en `[skin]` + `../tokens.toml` (`[tokens]`, `[themes.dark]`, `[themes.light]`) | Se eliminan las inclusiones dinámicas por archivo; el cambio claro/oscuro se resuelve con `theme = "auto" \| "dark" \| "light"` |
| `#Variable#` y fórmulas `(#Width# * #Scale#)` | `$token` / `$var` + escalado DPI automático del motor | El motor escala píxeles lógicos solo; no hace falta multiplicar por `#Scale#` |

### Measures → Datos y cálculos

| Measure de Rainmeter | Equivalente en HW Monitor | Ejemplo adaptado |
|---|---|---|
| `Measure=Time` (`%H:%M`, `%A, %#d %B %Y`) | `{time.hour}:{time.minute}`, `{time.weekday:title}, {time.day} de {time.month}` | `skins/fluent/reloj` |
| `Measure=CPU` | `cpu.load`, `cpu.temp`, `cpu.clock`, `cpu.power` | `skins/fluent/sistema` |
| `Measure=PhysicalMemory` / `SwapMemory` | `memory.ram`, `memory.commit` | `skins/fluent/sistema` |
| `Measure=NetIn` / `NetOut` | `net.down`, `net.up` | `skins/fluent/red` |
| `Measure=FreeDiskSpace` / `Plugin=UsageMonitor` | `disk.free` (`:left1`, `:right1`…), `disk.read`, `disk.write` | `skins/fluent/disco` |
| `Measure=Uptime` | `system.uptime` | `skins/fluent/calendario` |
| `Plugin=NowPlaying` / `WebNowPlaying` / `Spotify` | `music.title`, `music.artist`, `music.progress`, `music.position`, `music.length`, `music.playing`, `music.active` | `skins/fluent/reproductor` (vía Windows SMTC nativo, sin configurar reproductor) |
| `Plugin=WebParser` (OpenWeatherMap XML + RegExp + API Key) | `weather.city`, `weather.temp`, `weather.feels`, `weather.humidity`, `weather.wind`, `weather.code`, `weather.day1_*`..`day3_*` | `skins/fluent/clima` (Open-Meteo integrado, sin API key) |
| `Measure=Calc` (`Formula=...`) | `{= expresión :decimales}` y `source = "= ..."` | Progreso del día en `skins/fluent/calendario` |
| `IfCondition` / `IfMatch` + `Hidden=1` | `show = "expresión"` en `[[meter]]` | Estado sin música / sin clima / batería vs escritorio AC |

### Meters → Elementos `[[meter]]`

| Meter de Rainmeter | Elemento en HW Monitor | Notas de adaptación |
|---|---|---|
| `Meter=Shape` (`Shape=Rectangle ..., radius`) | `type = "box"` con `radius`, `fill`, `border`, `shadow` | Las capas acrílicas se componen con 3 `box`: fondo + sombra, brillo diagonal (`linear`) y borde de 1 px |
| `Meter=String` + `InlineSetting` | `type = "text"` (`font`, `font_size`, `weight`, `color`, `align`, `wrap`) | `StringCase=Upper` pasa a `{dato:upper}` |
| `Meter=Bar` | `type = "bar"` con `radius = "$radius_pill"` | Admite degradados y `smooth = true` |
| `Meter=Roundline` | `type = "ring"` con `start`, `sweep`, `round = true` | Usado en `anillos`, `tablero` y `bateria` |
| `Meter=Image` + `Container=MeterLabelClip` | `type = "cover"` con `clip` y `clip_radius` | Reemplaza el contenedor `Combine Union` de `HelloWorld017/Fluent` `MediaCover.ini` en dos líneas |
| `Meter=Image` + `LeftMouseUpAction=[!CommandMeasure ... "PlayPause"]` | `type = "box"` + `click = "play" \| "next" \| "previous"` + `type = "shape"` (icono SVG) | Iconos vectoriales nítidos a cualquier escala DPI, sin PNGs externos |
| `ScriptFile=GraphShape.lua` + `Meter=Shape` (`Path Graph1`) | `type = "line"` con `color` y `fill = "$accent_area"` | En `SysDash`, el gráfico de CPU/Red requería un script Lua para generar paths SVG; acá el motor dibuja la curva nativa con su historial de 60 s |

## 3. Qué NO se pudo convertir directamente (y cómo se resolvió)

1. **`Plugin=FrostedGlass` (blur real de escritorio detrás de la ventana):**
   HW Monitor usa ventanas *layered* (`WS_EX_LAYERED` + `UpdateLayeredWindowIndirect`) para lograr transparencia por píxel, sombras suaves y recorte exacto sin artefactos de DWM. Esa API no combina con `DwmSetWindowAttribute` / `SetWindowCompositionAttribute` para desenfocar el fondo de escritorio en tiempo real. **Resolución:** material acrílico simulado de alta fidelidad con superficie semitransparente calibrada, brillo especular diagonal (`linear 145`), borde luminoso de 1 px y sombra ambiental Direct2D.
2. **Scripts Lua (`GraphShape.lua`, `Refresher.lua`) y bangs dinámicos (`!WriteKeyValue`, `!SetOption`, `!ActivateConfig`):**
   Por seguridad, una skin en HW Monitor es siempre **datos, nunca código**. **Resolución:** `GraphShape.lua` se reemplazó por el meter nativo `line`; `Refresher.lua` y los bangs de cambio de reproductor/unidad desaparecen porque el motor gestiona SMTC y unidades automáticamente; las pantallas de configuración propias de Rainmeter (`Settings/*.ini`) se reemplazan por **Configuración → Widgets** de la app.
3. **Plugins de red y sistema sin fuente en el motor (`SysInfo` DNS/IP local/IP externa, `Ping`, `RecycleManager`, `%NUMBER_OF_PROCESSORS%`):**
   No existen todavía como métricas en `src/metrics.rs`. **Resolución:** en `fluent/red` se conservaron las curvas y velocidades en vivo de bajada/subida; en `fluent/sistema` se muestra el porcentaje y temperatura de CPU/GPU + RAM; en `fluent/disco` se usan `disk.free`, `disk.read` y `disk.write`.
4. **Acciones de shell arbitrarias (`LeftMouseUpAction=[::{CLSID}]` para abrir paneles de Windows o ejecutar programas):**
   Bloqueadas a propósito por el modelo de seguridad (solo se permite la lista cerrada `panel`, `play`, `next`, `previous` y enlaces `https://`).
5. **`InlinePattern` dentro de una misma cadena (`Size | 42` solo para `AM|PM` en `SysDash/Clock`):**
   `text` aplica un único tamaño/peso por elemento. **Resolución:** separar los segundos o sufijos en su propio `[[meter]]` (por ejemplo, la píldora de segundos en `skins/fluent/reloj`).
