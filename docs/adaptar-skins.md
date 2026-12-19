# Adaptar una skin de Rainmeter

Guía y contrato para pasar una skin `.ini` de Rainmeter a `skin.toml`. La usan el orquestador y los modelos a los que se delega. Se corrige después de cada lote con lo que salió mal: ver [el roadmap de adaptación](ROADMAP-adaptacion.md).

El formato de destino está en [formato-skin.md](formato-skin.md). Esta guía no lo repite: solo dice cómo traducir.

## Reglas que no cambian

1. **Se adapta, no se ejecuta.** Lua, plugins `.dll`, PowerShell y `RunCommand` no pasan. Lo que hacían se resuelve con datos y cálculos del motor, o se deja afuera y se anota.
2. **Las skins ajenas quedan en `skins/local/<pack>/<skin>/`**, fuera de git. Cada `skin.toml` lleva `author` (el original, "adaptado por ezequias12"), `license` y `source` del repo original, más un comentario arriba con las mismas tres cosas.
3. **No se copia código de Rainmeter.** Se lee la skin (un dato) y se reescribe. Las imágenes y fuentes de la skin se copian a su carpeta.
4. **La geometría manda.** Las posiciones y tamaños del `.ini` son números exactos: se calculan, no se estiman a ojo. Si una cuenta depende de algo que no se sabe (el ancho de un texto), se anota el supuesto.
5. **Textos de la interfaz en español rioplatense.** Los días y meses salen en español solos (`time.weekday`). Un rótulo fijo en inglés ("BATTERY") se traduce ("BATERÍA") salvo que sea parte del diseño, como una marca.
6. **Una variante clara y una oscura son una sola skin** con `theme` y los colores en `tokens.toml` del pack. Las variantes que solo cambian de resolución se generan desde una base.

## Estructura de un pack local

```
skins/local/<pack>/
  pack.toml       # [pack] name, description, style; [categories]
  tokens.toml     # colores [themes.dark] y [themes.light], fuentes y radios en [tokens]
  <skin>/
    skin.toml
    fonts/        # las .ttf u .otf que use, copiadas de @Resources/Fonts
    images/       # las imágenes que use, copiadas
```

La skin declara `tokens = true` y `theme = { value = "auto", label = "Tema (auto / dark / light)" }` en `[vars]` si el original tenía variante clara. Un color que el usuario quiera cambiar va como variable con label, y puede nombrar un token: `accent = { value = "$accent", label = "Color de acento" }`.

## Encabezado

| Rainmeter | `skin.toml` |
|---|---|
| `[Metadata] Name` | `name`, traducido si es descriptivo ("Battery" → "Batería") |
| `[Metadata] Author` | `author = "<autor> (adaptado por ezequias12)"` |
| `License` del repo | `license` (`MIT`, `GPL-3.0`...) |
| URL del repo | `source` |
| Carpeta del original | `category`: Reloj, Sistema, Red, Multimedia, Clima, Calendario, Almacenamiento, Batería, Fotos, Utilidades |
| Tamaño de la ventana | `size`: el rectángulo que abarca todos los elementos visibles. Con `DynamicWindowSize=1` se calcula de los elementos; si el fondo es una forma de `W×H`, ese es el tamaño |

## Variables, estilos e includes

- `@Include=#@#Variables.inc` y similares: se leen y sus valores se reemplazan en la skin. `#@#` es la carpeta `@Resources` del pack; `#CURRENTPATH#` es la carpeta del `.ini`.
- `#Var#` se reemplaza por su valor. Si es un color o un texto que tiene sentido cambiar, pasa a `[vars]` con `label`. Si es un número de diseño (un ancho, un radio), se resuelve y queda escrito.
- `MeterStyle=StyleA | StyleB`: el elemento hereda las claves del estilo; las suyas mandan. Se expanden.
- Fórmulas entre paréntesis en `X`, `W`, `Shape`, etc.: se calculan con los valores de las variables y se escribe el resultado redondeado a 0,5.

## Colores

| Rainmeter | `skin.toml` |
|---|---|
| `255,255,255` | `#ffffff` |
| `255,255,255,128` | `#ffffff80` (el cuarto número es la opacidad, 0 a 255) |
| `FFFFFF`, `FFFFFF80` | `#ffffff`, `#ffffff80` |
| `Fill LinearGradient` de Shape | `linear <ángulo> <color> <color>`. En Rainmeter el ángulo 0 va hacia la derecha y crece en sentido horario; acá también |

## Posiciones

Rainmeter ubica cada elemento por su esquina superior izquierda, igual que `at`, con estas excepciones:

| Rainmeter | Significa | Cómo se calcula `at` |
|---|---|---|
| `X=10` | 10 px desde el borde de la skin | `10` |
| `X=10r` | 10 px desde la `X` del elemento anterior | `x_anterior + 10` |
| `X=10R` | 10 px desde el borde derecho del anterior | `x_anterior + ancho_anterior + 10` |
| `Y=10r`, `Y=10R` | Lo mismo con `Y` y el alto | |
| `X=(#W#/2)` | Fórmula | Se calcula |

"Anterior" es el elemento que está antes en el archivo, aunque esté oculto. El ancho de un texto sin `W` depende de la fuente: se estima como `0,55 × tamaño × caracteres` y se anota como supuesto.

**Textos.** En un `String`, `StringAlign` dice qué punto del texto cae en `X,Y`:

| `StringAlign` | `align` | `at` |
|---|---|---|
| `Left`, `LeftTop` | `left` | `[X, Y]` |
| `Center`, `CenterTop` | `center` | `[X, Y]` |
| `Right`, `RightTop` | `right` | `[X, Y]` |
| `*Center` (`LeftCenter`, `CenterCenter`...) | según la primera palabra, y `valign = "center"` | `[X, Y]` |
| `*Bottom` | según la primera palabra, y `valign = "bottom"` | `[X, Y]` |

`valign` usa el alto real del renglón de esa fuente, igual que Rainmeter: no hay que calcularlo.

## Textos (`Meter=String` → `text`)

| Rainmeter | `text` |
|---|---|
| `FontFace` | `font`. Si la fuente está en `@Resources/Fonts`, se copia a `fonts/` |
| `FontSize` | `font_size = FontSize × 4 / 3`. Rainmeter mide en puntos y acá en píxeles. Redondear a 0,5 |
| `FontColor` | `color` |
| `FontWeight` | `weight`. Si falta y `StringStyle=Bold`, 700 |
| `StringStyle=Italic` | `italic = true` |
| `StringCase=Upper` | formato `upper` en cada dato, o el texto fijo ya en mayúsculas |
| `StringEffect=Shadow` + `FontEffectColor` | `shadow = <color>`, `shadow_blur = 0`, `shadow_at = [1, 1]` |
| `StringEffect=Border` | `outline = <color>` |
| `Text="%1 %"` con `MeasureName=MeasureCPU` | `text = "{cpu.load:value} %"`: `%1` es el primer `MeasureName`, `%2` el segundo |
| Sin `Text` | El valor del primer `MeasureName` |
| `Prefix`, `Postfix` | Van antes y después del valor dentro de `text` |
| `NumOfDecimals=1` | `{= dato :1}` |
| `AutoScale=1` | Bytes con unidad: `{net.down}` ya sale con unidad |
| `ClipString=1` + `W` | `size = [W, alto]`: se corta con puntos suspensivos |
| `ClipString=2` | `size` y `wrap = true` |
| `InlineSetting` (colores o tamaños por partes) | Un `text` por cada parte, uno al lado del otro |
| `Angle` | No hay texto rotado: se deja horizontal y se anota |

## Formas (`Meter=Shape`)

| Rainmeter | `skin.toml` |
|---|---|
| `Rectangle X,Y,W,H,R` | `box` con `at = [mx + X, my + Y]`, `size = [W, H]`, `radius = R` (`mx`, `my` son la `X`, `Y` del elemento) |
| `Fill Color c` o `FillColor c` | `fill` |
| `Stroke Color c` + `StrokeWidth n` | `border` y `border_width`. Con `StrokeWidth 0` no hay borde |
| `Ellipse CX,CY,RX,RY` | Si `RX == RY`: `box` con `at = [CX − R, CY − R]`, `size = [2R, 2R]`, `radius = R`. Si no, `shape` con dos arcos |
| `Line X1,Y1,X2,Y2` | `shape` con `path = "M X1 Y1 L X2 Y2"`, `color` y `width` |
| `Arc`, `Curve`, `Path` | `shape` con el camino SVG equivalente |
| `Combine` (unión, resta) | Sin equivalente: se arma con varias figuras o se simplifica y se anota |
| `Shape2`, `Shape3`... | Un elemento más por cada una, en orden |
| `Rotate`, `Scale` | Se aplican a mano a las coordenadas |

## Medidores

| Rainmeter | `skin.toml` |
|---|---|
| `Meter=Image`, `ImageName` | `image` con `file = "images/<nombre>"`. `W`/`H` → `size`. `PreserveAspectRatio=1` → `fit = "contain"`, `=2` → `fit = "cover"`. `ImageAlpha` → `opacity = alpha / 255` |
| `Meter=Bar` | `bar`. `BarColor` → `color`, `SolidColor` → `back`, `BarOrientation=Vertical` → `direction = "up"`, `Flip=1` invierte la dirección |
| `Meter=Roundline` | `ring` (ver abajo) |
| `Meter=Rotator` | `needle` con `file`. `OffsetX/OffsetY` → `pivot`. `StartAngle` y `RotationAngle` como en `Roundline` |
| `Meter=Line` | `line`. `LineColor` → `color`, `LineWidth` → `width` |
| `Meter=Histogram` | `histogram`. `PrimaryColor` → `color` |
| `Meter=Button` | `image` con `click`, si la acción tiene equivalente |
| `Container=Otro` | `clip = [x, y, w, h]` del contenedor y `clip_radius` si era un rectángulo redondeado |

**Anillos.** `Roundline` mide los ángulos en radianes desde las 3 en punto; `ring`, en grados desde las 12, los dos en el sentido del reloj.

| Roundline | `ring` |
|---|---|
| `LineLength` (radio exterior) y `LineStart` (interior) | `size = [2 × LineLength, 2 × LineLength]`, `width = LineLength − LineStart` |
| Centro: la mitad de `W` y `H` del elemento | `at = [X + W/2 − LineLength, Y + H/2 − LineLength]` |
| `StartAngle` (rad) | `start = StartAngle × 180 / π + 90` |
| `RotationAngle` (rad) | `sweep = RotationAngle × 180 / π` |
| `LineColor` | `color` |
| Un segundo Roundline igual con valor fijo 1 de fondo | `back` del mismo anillo |
| `Solid=0` y `LineWidth` | Anillo fino: `width = LineWidth` alrededor de `LineLength` |

Un `Roundline` que dibuja una aguja de reloj (`LineStart=0`, sin `Solid`) es un `needle` con `length = LineLength` y `width = LineWidth`.

## Datos

| Rainmeter | Acá |
|---|---|
| `Measure=CPU` | `cpu.load`. Con `Processor=N` (un núcleo) no hay equivalente: se usa el total y se anota |
| `Measure=PhysicalMemory`, `Memory` | `memory.ram` (porcentaje). `UpdateDivider` no hace falta |
| `Measure=NetIn`, `NetOut` | `net.down`, `net.up` en bytes por segundo |
| `Measure=FreeDiskSpace` | Todavía no hay un dato numérico por unidad (`disk.free` es un texto con todas). Se muestra el texto o se deja afuera y se anota |
| `Measure=Uptime` | `system.uptime` |
| `Measure=Time`, `Format=%H:%M` | `{time.hour}:{time.minute}`. `%I` → `time.hour12:pad`, `%p` → `time.ampm`, `%S` → `time.second`, `%A`/`%a` → `time.weekday`/`_short`, `%B`/`%b` → `time.month`/`_short`, `%d` → `time.day:pad`, `%#d` → `time.day`, `%m` → `time.month_number`, `%Y` → `time.year`. `%u` → `time.weekday_number` (lunes 1), `%j` → `time.yday`; `time.year_days` da 365 o 366. `TimeZone` no tiene equivalente |
| `Plugin=PowerPlugin` | `PowerState=Percent` → `battery.percent`, `ACLine` → `battery.plugged`, `Status` → `battery.status`, `Lifetime` → `battery.remaining` |
| `Plugin=NowPlaying`, `WebNowPlaying`, `MediaPlayer`, `WindowsNowPlaying` | `music.title`, `music.artist`, `music.album`, `music.progress`, `music.position`, `music.length`; la tapa es el elemento `cover` |
| `Plugin=AudioLevel` con bandas (`Type=Band`) | El elemento `spectrum`. Con `Type=RMS` o `Peak` → `audio.level` |
| `Plugin=UsageMonitor` (GPU), `afterburnerdata` | `dgpu.load`, `dgpu.temp`, `dgpu.memory`; la temperatura de la CPU es `cpu.temp` |
| `Plugin=SysInfo` | `cpu.name`, `dgpu.name`. Usuario, equipo e IP no tienen equivalente |
| `Measure=Registry` para el nombre del procesador | `cpu.name` |
| `WebParser` a open-meteo | `weather.*`. Otros sitios: no |
| `Measure=Calc` | Cálculo del motor (abajo) |
| `Measure=String` con `Substitute` | Un `text` por cada valor posible, con `show`, o un dato con formato |
| `Win7AudioPlugin`, `RecycleManager`, `WiFiStatus`, `PingPlugin`, `QuotePlugin`, `FolderInfo` | Sin equivalente todavía: se anota como brecha del motor |

## Cálculos

| Rainmeter | Acá |
|---|---|
| `a ? b : c` | `if(a, b, c)` |
| `x ^ 2` | `x * x` |
| `Round(x)`, `Floor`, `Ceil`, `Abs`, `Min`, `Max`, `Clamp` | Iguales en minúscula |
| `Trunc(x)` | `floor(x)` si es positivo |
| `Sin`, `Cos`, `Sqrt`, `Log` | No hay: se calcula de antemano si el valor es fijo |
| `[MeasureX]` dentro de una fórmula | El dato equivalente |
| `IfCondition=MeasureCPU > 80` + `IfTrueAction=[!SetOption Meter FontColor ...]` | Un color `level:cpu.load` si es una alerta de uso, o dos elementos con `show` opuestos |

## Acciones

| Rainmeter | Acá |
|---|---|
| `LeftMouseUpAction=["https://..."]` | `click = "https://..."` (necesita `size`) |
| `[!CommandMeasure MeasurePlayer "PlayPause"]`, `"Next"`, `"Previous"` | `click = "play"`, `"next"`, `"previous"` |
| Abrir un programa, una carpeta, `!ActivateConfig`, `!WriteKeyValue` | No hay: se deja afuera y se anota |
| `MouseOverAction`, `MouseLeaveAction` | No hay hover: se usa el estado normal |

## Lo que se deja afuera

Se anota en la ficha del lote, nunca en silencio:

- Animaciones (`ActionTimer`, `Update` menor a 1000 con contadores): queda el estado quieto o el primer cuadro.
- Menús de configuración propios de la skin (`Settings`, `menu.ini`): los reemplaza Opciones en la app.
- Integraciones que piden cuentas o claves (Jira, Confluence, cuotas de IA): no se adaptan.
- Un dato que el motor no tiene: se deja el lugar con el texto `N/D` solo si el diseño queda raro sin él; si no, se saca.

## Cómo se valida una skin adaptada

1. `target/release/hw-monitor.exe --skin-check skins/local/<pack>/<skin>`: sin errores.
2. `--skin-shot <carpeta> <salida.png> 2 dark` (y `light` si tiene tema).
3. `python -I scripts/rainmeter/board.py <salida> --ref <captura original> <shots...>`: una lámina con la captura del original y las nuestras, para mirar las dos juntas.
4. Medidas: el `size` de la skin y de la tarjeta coinciden con el original (al píxel, salvo supuestos anotados).

## Trampas conocidas

Se agregan después de cada lote. Cada una dice qué pasó y cómo evitarlo.

| Lote | Trampa | Cómo evitarla |
|---|---|---|
| L0 | El nombre de familia "tipográfico" de una fuente (`Ndot`) no la encuentra: sale la fuente de Windows | `python -I scripts/rainmeter/fontname.py <fuente>` da el nombre que funciona (`Ndot 57 Aligned`). Mirar la captura: si las letras no tienen la forma esperada, la fuente no cargó. **Corregido en S0:** la regla real está en la fila de S0 |
| L0 | `%I` y `%d` llevan cero adelante y `time.hour12`, `time.day` no | Formato `pad`: `{time.hour12:pad}` |
| L0 | `StringAlign=CenterCenter` obligaba a adivinar el alto del renglón | `valign = "center"` en `text`, agregado al motor en L0 |
| L1a | Una fuente con estilo raro ("Dot Font", estilo "Eng") solo carga con el estilo en el nombre: "Dot Font Eng" | `fontname.py` ya lo resuelve. Lo encontró el worker |
| L1a | En una skin sin tarjeta de dos tonos, el tono oscuro desaparece sobre un fondo oscuro, igual que en el original | El color que puede perderse va como variable con `label`, para que el usuario lo cambie |
| L1a | Las skins sin tarjeta tienen una franja vacía arriba (Rainmeter mide la ventana desde 0) | Se puede correr todo hacia arriba para dejar 8 px de margen, anotándolo como supuesto |
| L1b | Los meses y días en español son más largos que en inglés: "DICIEMBRE" se salía de una cápsula de 190 px | Medir con el más largo (SEPTIEMBRE, MIÉRCOLES). Si no entra, achicar los dos renglones en la misma proporción |
| L6 | `DynamicWindowSize=1` agranda la ventana hasta lo que se dibuja, aunque la tarjeta sea más chica | El `size` de la skin es el del elemento más ancho y más alto, no el de la tarjeta |
| L4a | Una fuente que no está en `fonts/` de la skin sale en Segoe sin aviso | Cada carpeta lleva su copia de la fuente. Mirar la captura antes de dar la skin por buena |
| L4a | El calendario del original mueve 31 elementos con Lua según el día de la semana del 1 | Grilla fija: la celda `c` muestra el día `c + 1 - ((time.weekday_number - time.day + 35) % 7)` y se oculta fuera del mes. Generador en `skins/local/_adaptacion/gen/calendario.py` |
| L4 | Con `\n` en un texto centrado sin `size`, los renglones quedan alineados a la izquierda | Un texto por renglón, o `size` con el ancho para que `align` centre cada uno |
| N0 | Una torta hecha con `ring` de `width` igual al radio deja un punto de 1 px sin pintar en el centro | Se acepta. Queda anotado por si el motor lo corrige |
| N2 | `{memory.ram:value}` da los GB usados, no el porcentaje | El porcentaje es `{= memory.ram :0}`; `{memory.ram}` da `9,3 / 15,9 GB` |
| N2b | `image` no tiñe: un ícono blanco pensado para `ImageTint` desaparece en el tema claro | Dibujarlo con `box` y `shape` en colores del tema, o elegir uno que se vea en los dos |
| S0 | DirectWrite no encuentra "Oxanium SemiBold" ni "Geist Mono Medium" | Sin `nameID 21`, la familia es la tipográfica (16) y las palabras del estilo que son peso pasan a `weight`: `font = "Oxanium"`, `weight = 600`. Así también "Ndot 55" es "Ndot", y "Ndot 57 Aligned" sigue igual porque "Aligned" no es un peso. `fontname.py` ya da `font` y `weight` |
| S1 | Un título en español más largo que el original ("Disco del sistema" en lugar de "Disk C:") pisó el valor de la misma fila | Medir los dos textos de la fila contra el ancho que les deja el original antes de escribir la ficha. Error de encargo, no del worker |
| S2a | Oxanium a 122 px deja unos 43 px vacíos arriba del dígito | Con fuentes grandes, comparar la captura con la referencia y correr el texto hacia arriba (`at` negativo vale), anotado como supuesto |
| S2b | Un cálculo no puede pasar de 1000 caracteres: tres conteos de días en un solo `show` no entran | Que cada condición use un solo conteo, y simplificar el resto (el aviso "sin fechas" solo mira si las fechas son 0) |
| M3 | Las fotos fijas de EveryThing-UI y NotWidgets pedían reemplazar un PNG a mano | `image` con `folder` y `every`: presentación de las fotos de una carpeta de la skin, con un `LEEME.txt` adentro y un texto o imagen detrás para cuando está vacía |

## Antecedente: el pack Fluent (17/12/2026)

Lo que sigue es la guía anterior, de cuando se adaptaron SysDash y Fluent para el pack Fluent. Se conserva como historial: lo que dice de `FrostedGlass` quedó superado por el elemento `backdrop`, que sí muestra el fondo de pantalla desenfocado.

Esta guía documenta cómo se tradujeron skins reales de Rainmeter (`.ini`) al formato declarativo `skin.toml` + `tokens.toml` de HW Monitor durante la creación del pack **Fluent**, qué equivalencias funcionan directo y qué elementos de Rainmeter no tienen conversión directa.

### 1. Skins de referencia auditadas y adaptadas

Antes de adaptar cualquier skin se verifica la licencia tanto en el repositorio como dentro de `[Metadata]` de cada `.ini`:

| Repositorio | Autor | Licencia verificada | Estado |
|---|---|---|---|
| [marcopixel/SysDash](https://github.com/marcopixel/SysDash) | Marco Vockner (`marcopixel`) | **MIT** (en `LICENSE` y en `[Metadata]`) | Adaptadas: `Clock`, `CPU`, `RAM`, `Network`, `Drive`, `Media`, `Weather` |
| [HelloWorld017/Fluent](https://github.com/HelloWorld017/Fluent) | Khinenw (`HelloWorld017`) | **MIT** (en `LICENSE` y en `[Metadata]`) | Adaptadas: `MediaCover`, `Uptime` y arquitectura de temas claro/oscuro |
| `maze404/FluentDash` | `maze404` | Conflicto: `LICENSE` dice MIT pero `[Metadata]` dice `CC BY-NC-SA 3.0` | **Descartada** para redistribución por restricción no comercial (`NC`) |

### 2. Tabla de traducción: Rainmeter `.ini` → HW Monitor `skin.toml`

#### Estructura y variables

| Rainmeter (`.ini` / `.inc`) | HW Monitor (`skin.toml` / `tokens.toml`) | Notas |
|---|---|---|
| `[Metadata]` (`Name`, `Author`, `License`, `Information`) | `[skin]` (`name`, `author`, `license`, `description`, `source`, `category`) | `source` guarda la URL de origen |
| `@Include=#@#variables.inc` + `@IncludeTheme=DarkAcrylic.inc` | `tokens = true` en `[skin]` + `../tokens.toml` (`[tokens]`, `[themes.dark]`, `[themes.light]`) | Se eliminan las inclusiones dinámicas por archivo; el cambio claro/oscuro se resuelve con `theme = "auto" \| "dark" \| "light"` |
| `#Variable#` y fórmulas `(#Width# * #Scale#)` | `$token` / `$var` + escalado DPI automático del motor | El motor escala píxeles lógicos solo; no hace falta multiplicar por `#Scale#` |

#### Measures → Datos y cálculos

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

#### Meters → Elementos `[[meter]]`

| Meter de Rainmeter | Elemento en HW Monitor | Notas de adaptación |
|---|---|---|
| `Meter=Shape` (`Shape=Rectangle ..., radius`) | `type = "box"` con `radius`, `fill`, `border`, `shadow` | Las capas acrílicas se componen con 3 `box`: fondo + sombra, brillo diagonal (`linear`) y borde de 1 px |
| `Meter=String` + `InlineSetting` | `type = "text"` (`font`, `font_size`, `weight`, `color`, `align`, `wrap`) | `StringCase=Upper` pasa a `{dato:upper}` |
| `Meter=Bar` | `type = "bar"` con `radius = "$radius_pill"` | Admite degradados y `smooth = true` |
| `Meter=Roundline` | `type = "ring"` con `start`, `sweep`, `round = true` | Usado en `anillos`, `tablero` y `bateria` |
| `Meter=Image` + `Container=MeterLabelClip` | `type = "cover"` con `clip` y `clip_radius` | Reemplaza el contenedor `Combine Union` de `HelloWorld017/Fluent` `MediaCover.ini` en dos líneas |
| `Meter=Image` + `LeftMouseUpAction=[!CommandMeasure ... "PlayPause"]` | `type = "box"` + `click = "play" \| "next" \| "previous"` + `type = "shape"` (icono SVG) | Iconos vectoriales nítidos a cualquier escala DPI, sin PNGs externos |
| `ScriptFile=GraphShape.lua` + `Meter=Shape` (`Path Graph1`) | `type = "line"` con `color` y `fill = "$accent_area"` | En `SysDash`, el gráfico de CPU/Red requería un script Lua para generar paths SVG; acá el motor dibuja la curva nativa con su historial de 60 s |

### 3. Qué NO se pudo convertir directamente (y cómo se resolvió)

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
