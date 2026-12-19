# Formato de skin

Una skin es una carpeta dentro de `skins/` (o dentro de un pack como `skins/vercel/`, `skins/fluent/` o `skins/cristal/`) con un archivo `skin.toml` y, si hacen falta, imágenes y fuentes. Al guardar el archivo, los widgets abiertos se actualizan solos.

```
skins/fluent/
  pack.toml          # nombre, descripción y categorías del pack (opcional)
  tokens.toml        # design tokens compartidos y temas dark/light (opcional)
  reloj/
    skin.toml
    fonts/MiFuente.ttf
```

### El pack (pack.toml)

```toml
[pack]
name = "Fluent"             # nombre que se muestra para el pack
description = "Vidrio"      # descripción corta del pack
style = "Win11"             # estilo visual de referencia
scale = 75                  # tamaño inicial en porcentaje (50 a 300)

[categories]
reloj = "Reloj"             # categoría por carpeta de skin
```

- `name`: título visible del pack en la bandeja y en la galería.
- `description`: texto breve que describe el pack.
- `style`: referencia del estilo visual del pack.
- `scale`: tamaño en porcentaje (de 50 a 300) con el que se abren los widgets nuevos del pack; los que ya están abiertos conservan el suyo.
- `[categories]`: asigna una categoría a cada subcarpeta de skin cuando la skin no la declara en su propio `skin.toml`.

Para probarla sin abrir la app:

```
hw-monitor.exe --skin-check skins\fluent\reloj
hw-monitor.exe --skin-shot  skins\fluent\reloj salida.png 2 dark
hw-monitor.exe --skin-shot  skins\fluent\reloj salida-claro.png 2 light
```

## Encabezado

```toml
[skin]
format = 1              # obligatorio, siempre 1
name = "CPU"            # obligatorio
size = [260, 120]       # obligatorio, de 8 a 4096
author = "ezequias12"   # opcionales
license = "CC BY 4.0"
description = "Uso y temperatura"
category = "Sistema"    # categoría para agrupar y comparar packs
source = "https://..."  # origen si adapta una skin externa
tokens = true           # carga ../tokens.toml del pack (opcional, false por defecto)
```

### Tokens compartidos y temas (`tokens.toml`)

Cuando una skin declara `tokens = true` en `[skin]`, el motor lee `tokens.toml` en la carpeta del pack padre (`../tokens.toml`). Ese archivo puede tener una tabla `[tokens]` (valores comunes: fuentes, radios, tamaños, sombras, espaciado) y tablas `[themes.dark]` y `[themes.light]` con los colores de cada tema.

Las referencias `$nombre` dentro de `[[meter]]` buscan primero en `[vars]` de la skin y luego en los tokens del pack. Si la skin define la variable `theme` (`auto`, `dark` o `light`), en `auto` sigue el tema claro/oscuro de Windows (`AppsUseLightTheme`). Editar `tokens.toml` recarga solos todos los widgets abiertos que lo usen.

Las medidas son píxeles lógicos: se escalan solas según el monitor. Todo lo que queda fuera de `size` no se ve.

## Variables

```toml
[vars]
accent = "#ff8a3d"
title = { value = "CPU", label = "Título" }
```

`$accent` se reemplaza dentro de cualquier texto de un elemento. `$$` escribe un `$`. El nombre lleva minúsculas, números y `_`, y empieza con una letra. Cada widget abierto puede cambiar sus valores desde la app, que muestra `label` (o el nombre). Si el valor es un color, la app muestra una muestra, colores para elegir y el código.

En una skin con `tokens = true`, el valor de una variable puede nombrar un token del pack: `accent = { value = "$blue", label = "Color" }`. Así el color sigue el tema claro u oscuro hasta que el usuario elige otro, que queda fijo en los dos temas. Una variable puede tomar tokens, pero no otras variables.

## Elementos

Cada `[[meter]]` es un elemento. Se dibujan en el orden del archivo. Hasta 256.

| Clave | Para todos |
|---|---|
| `type` | Obligatorio |
| `at` | `[x, y]` de la esquina superior izquierda. `[0, 0]` si falta |
| `size` | `[ancho, alto]` |
| `click` | Qué hace un clic. Necesita `size` |
| `show` | Condición para que se vea: `"cpu.temp > 80"`. Ver [Cálculos](#cálculos) |

`click` admite `panel` (abre la app), `play`, `next` y `previous` (teclas multimedia) o una dirección que empiece con `https://`. Si dos elementos se superponen, gana el último. Windows no manda los clics que caen en puntos totalmente transparentes: para una zona cómoda, poné detrás un `box` con `fill = "#ffffff02"`.

Además, cualquier elemento admite:

| Clave | Valor | Si falta |
|---|---|---|
| `shadow` | Color de la sombra | Sin sombra |
| `shadow_blur`, `shadow_at` | Desenfoque (0 a 60) y desplazamiento `[x, y]` | 4 y `[0, 1]` |
| `outline`, `outline_width` | Color y ancho (1 a 8) de un contorno alrededor de lo dibujado, como las letras | Sin contorno, 1 |
| `blur` | Desenfoque del elemento, de 0 a 60 | 0 |
| `clip`, `clip_radius` | `[x, y, ancho, alto]`: solo se ve lo que cae adentro. El radio redondea las esquinas | Sin recorte, 0 |

La sombra, el contorno y el desenfoque se guardan ya dibujados y solo se rehacen cuando el elemento cambia. En uno que cambia cada segundo gastan bastante más que el resto: conviene usarlos en fondos y títulos.

Un número también se puede escribir como texto, por ejemplo `radius = "$radius"`. Una clave desconocida es un error, para detectar errores de tipeo.

### `text`

| Clave | Valor | Si falta |
|---|---|---|
| `text` | Texto con datos: `"{cpu.load} a {cpu.temp}"` | Obligatorio |
| `font` | Nombre de la fuente: de la carpeta `fonts`, de la app o de Windows | `Geist Mono` |
| `font_size` | 4 a 500 | 13 |
| `weight` | 100 a 900 | 400 |
| `italic` | `true` o `false` | `false` |
| `color` | Color | `#ffffff` |
| `align` | `left`, `center`, `right` | `left` |
| `valign` | `top`, `center`, `bottom`: qué parte del renglón cae en la `y` de `at`. Con `size`, dónde va dentro del alto | `top` |
| `wrap` | `true`: sigue en el renglón siguiente en vez de cortarse. Necesita `size` | `false` |

Sin `size`, `at` marca el comienzo, el centro o el final del texto según `align`, y su borde de arriba, su medio o su base según `valign`. Con `size`, el texto se alinea dentro del ancho y se corta con puntos suspensivos.

### `box`

`size` obligatorio. `fill` (color), `radius` (0), `border` (color) y `border_width` (1). Hace falta `fill` o `border`.

### `bar`

| Clave | Valor | Si falta |
|---|---|---|
| `size`, `source` | Medida y dato numérico, o un [cálculo](#cálculos) que empiece con `=` | Obligatorios |
| `min`, `max` | Valores de los extremos | La escala natural del dato. Con un cálculo, `min` es 0 y `max` es obligatorio |
| `color` | Color de la parte llena | `#ffffff` |
| `back` | Color del fondo | Sin fondo |
| `radius` | Redondeo | 0 |
| `direction` | `right`, `left`, `up`, `down` | `right` |

### `line`

Curva del último minuto. `size` y `source` obligatorios; `source` tiene que ser una métrica numérica, no un cálculo. `color` (`#ffffff`), `width` (1.5) y `fill`, un color para el área de abajo.

### `image`

`file` obligatorio: PNG o JPG dentro de la carpeta de la skin, de hasta 8 MB y 4096 × 4096. `size` (si falta, el tamaño del archivo), `opacity` (0 a 1) y `fit`: `contain` (entera, es el valor de fábrica), `cover` (llena y recorta) o `fill` (deforma).

**Presentación de fotos:** `folder` en lugar de `file` muestra las fotos de esa carpeta de la skin, una por vez y por orden de nombre. `every` es cuántos segundos queda cada una (30, de 1 a 86400). Se saltean otros archivos y las fotos de más de 8 MB; pueden medir hasta 8192 × 8192 y se achican a 1280 de lado. Con la carpeta vacía no se dibuja nada, así que un texto detrás puede decir dónde poner las fotos. Al agregar o borrar fotos la skin se recarga sola. La foto depende de la hora, así que dos widgets con la misma carpeta y el mismo `every` muestran la misma.

```toml
[[meter]]
type = "image"
folder = "fotos"
every = 60
size = [200, 200]
fit = "cover"
```

### `cover`

La tapa de la música que suena. `size` obligatorio, `opacity` (1) y `fit`, que acá vale `cover` si falta. Sin tapa no se ve nada: poné un `box` detrás para que no quede un hueco.

### `spectrum`

El sonido de la PC en barras, de graves a agudos, unas 30 veces por segundo. `size` obligatorio, `bars` (32, de 2 a 64), `gap` entre barras (1), `color` (`#ffffff`) y `radius` (0). Un degradado abarca el elemento entero.

### `ring`

Anillo, o parte de uno, en el círculo más grande que entra en `size`. Los ángulos van en grados: 0 es arriba y crecen en el sentido del reloj.

| Clave | Valor | Si falta |
|---|---|---|
| `size`, `source`, `min`, `max` | Como en `bar` | |
| `width` | Ancho del trazo, que queda dentro de `size` | 8 |
| `color` | Color de la parte llena | `#ffffff` |
| `back` | Color del recorrido entero | Sin fondo |
| `start` | Ángulo donde empieza, de -360 a 360 | 0 |
| `sweep` | Cuánto gira, de -360 a 360. Negativo va al revés del reloj | 360 |
| `round` | `true`: puntas redondeadas | `false` |

Un medidor de tres cuartos de vuelta: `start = -135` y `sweep = 270`.

### `histogram`

El último minuto en columnas, cada una con el valor más alto de su intervalo. `size` y `source` obligatorios; `source` es una métrica numérica y usa la misma escala que en `line`. `bars` (30, de 2 a 120), `gap` entre columnas (1), `color` (`#ffffff`) y `radius` (0). Un degradado abarca el elemento entero. Un 0 se ve como una línea de 1 píxel y un intervalo sin datos queda vacío: con más columnas que lecturas por minuto hay huecos.

### `needle`

Aguja que gira alrededor del centro de `size`. Sin dato no se dibuja.

| Clave | Valor | Si falta |
|---|---|---|
| `size`, `source`, `min`, `max` | Como en `bar` | |
| `start`, `sweep` | Como en `ring` | 0 y 360 |
| `length` | Largo desde el centro | La mitad del lado menor |
| `tail` | Cuánto sigue hacia el otro lado del centro | 0 |
| `width`, `color` | Ancho y color | 2 y `#ffffff` |
| `round` | `true`: puntas redondeadas | `false` |

También puede ser una imagen que apunte hacia arriba: `file` (como en `image`) en lugar de `length`, `tail`, `width`, `color` y `round`. `pivot` es el punto `[x, y]` de la imagen, en sus píxeles, que va en el centro (si falta, el medio) y `zoom` la agranda o achica (1, de 0.01 a 20).

### `shape`

```toml
[[meter]]
type = "shape"
at = [20, 20]
path = "M0 10 L10 0 L20 10 Z"
fill = "#ff8a3d"
```

`path` obligatorio: un camino SVG (el atributo `d`), ubicado desde `at`, de hasta 20 000 caracteres, 5000 tramos y coordenadas de -100000 a 100000. `fill`, `color` (el trazo) y `width` (1). Hace falta `fill` o `color`. `size` es opcional y no cambia el tamaño del dibujo: es lo que abarca un degradado y lo que recibe los clics. Si falta, el degradado abarca el camino.

### `backdrop`

El fondo de pantalla que queda detrás del widget, desenfocado y con más saturación: un vidrio, como Mica en Windows 11. `size` obligatorio.

| Clave | Valor | Si falta |
|---|---|---|
| `radius` | Redondeo de las esquinas | 0 |
| `frost` | Cuánto se desenfoca, de 0 a 100, en la misma medida que `blur` | 24 |
| `saturation` | Multiplica la saturación, de 0 a 3: 1 deja el color como está y 0 lo pasa a gris | 1 |
| `refract` | Ancho del borde que curva el fondo como una lente, de 0 a 60. Las formas de atrás se doblan al llegar al borde, como en el vidrio líquido de Apple. Se nota con poco desenfoque | 0 |

```toml
[[meter]]
type = "backdrop"
at = [18, 12]
size = [284, 136]
radius = 28
frost = 34
saturation = 1.8
```

Muestra el fondo de pantalla, no los íconos ni las ventanas que queden detrás. Respeta cómo está ubicado en cada monitor (centrar, mosaico, expandir, ajustar, rellenar o extender) y se actualiza solo cuando lo cambiás; para las presentaciones, una vez por minuto. Con la transparencia de Windows apagada, un fondo de color sólido o una imagen que no se puede leer, muestra el color de fondo de Windows. `--skin-shot` y la vista previa de la app usan un fondo de muestra con manchas de color, claro u oscuro según el tema de la skin.

El fondo se desenfoca una sola vez por monitor y cada widget recorta su parte: moverlo o tener varios abiertos cuesta poco. `refract` se calcula de nuevo en cada paso de un arrastre: en un widget mediano suma unos 3 ms por paso, y nada mientras está quieto. Para que el texto se lea sobre cualquier fondo, poné encima un `box` con un relleno translúcido, y la sombra en un `box` opaco debajo: en el `backdrop` se volvería a calcular cada vez que el widget se mueve. La receta completa de una tarjeta está en [los principios del pack Cristal](cristal-design-principles.md#3-cómo-armar-una-tarjeta).

## Colores

- `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa` o `transparent`.
- `linear 90 #ff8a3d #ff3d8a`: degradado con su ángulo: 0 va hacia la derecha y 90 hacia abajo. Lleva de 2 a 6 colores, y cada uno puede decir su posición: `linear 0 #3ecf8e #f5a524 70% #ff6369`.
- `radial #ffffff #ffffff00`: degradado del centro a los bordes.
- `level:cpu.load`: blanco, ámbar o rojo según los umbrales de la app. `level:cpu.load #8fd3ff` cambia el color normal, y su transparencia vale para los tres. Con `level:cpu.load transparent` solo se ve la alerta.

## Datos

Entre llaves, dentro de `text`: `{dato}` o `{dato:formato}`. `{{` y `}}` escriben llaves. Sin dato se muestra `N/D`.

| Dato | Ejemplo |
|---|---|
| Métricas: `cpu.load`, `dgpu.temp`, `memory.ram`, `net.down`... Son las claves de `config.example.json` | `12 %`, `8,0 / 16,0 GB` |
| `disk.used`: el disco donde está Windows. En un cálculo o en `ring` vale el porcentaje usado, como `memory.ram` | `356,0 / 476,0 GB` |
| `cpu.name`, `dgpu.name`, `igpu.name` | `Intel Core i3-10100` |
| `time.hour`, `time.hour12`, `time.minute`, `time.second`, `time.ampm` | `09`, `9`, `05`, `30`, `AM` |
| `time.weekday`, `time.weekday_short` | `martes`, `mar` |
| `time.day`, `time.month`, `time.month_short`, `time.month_number`, `time.year` | `5`, `diciembre`, `dic`, `12`, `2026` |
| `time.weekday_number`, `time.yday`, `time.year_days` | `2` (lunes es 1 y domingo 7), `349` (día del año), `365` |
| `battery.percent`, `battery.status`, `battery.remaining` | `82 %`, `En batería`, `4 h 15 min` (`Corriente alterna` en PC de escritorio) |
| `battery.present`, `battery.charging`, `battery.plugged` | `1` o `0`: si hay batería instalada, cargando o enchufada |

Música, sonido, clima y papelera. Cada fuente funciona solo mientras hay un widget abierto que la usa.

| Dato | Ejemplo |
|---|---|
| `music.title`, `music.artist`, `music.album` | Vacíos si no hay nada |
| `music.position`, `music.length`, `music.progress` | `1:23`, `3:47`, `37 %`. Faltan si el reproductor no los informa |
| `music.active`, `music.playing` | 1 o 0: hay algo para mostrar, y además está sonando |
| `audio.level` | `62 %`, el volumen de lo que suena |
| `audio.volume`, `audio.muted` | `28 %`, el volumen general de Windows, y 1 o 0 si está silenciado. Se conocen aunque no suene nada |
| `recycle.items`, `recycle.size` | `35` y `467,9 MB`: lo que hay en la papelera de todas las unidades. En un cálculo, el tamaño va en bytes |
| `weather.city`, `weather.time` | `Córdoba`, y la hora del dato: `14:30` |
| `weather.temp`, `weather.feels`, `weather.humidity`, `weather.wind` | `24 °C`, `25 °C`, `58 %`, `14 km/h` |
| `weather.text`, `weather.code`, `weather.day` | `algo nublado`, su [código WMO](https://open-meteo.com/en/docs) y 1 de día o 0 de noche |
| `weather.max`, `weather.min`, `weather.rain` | Máxima, mínima y probabilidad de lluvia de hoy |
| `weather.day1_max`, `_min`, `_rain`, `_text`, `_code`, `_name` | Lo mismo para mañana, y el nombre del día. Hasta `day3` |
| `weather.known` | 1 o 0: hay datos, aunque sean viejos. Sirve en `show` para elegir entre el clima y el aviso |
| `weather.problem` | Por qué no hay datos nuevos, o vacío |

El clima se consulta en open-meteo.com y solo si el usuario escribió una ciudad en Configuración → Widgets.

| Formato | Resultado |
|---|---|
| (ninguno) | Valor y unidad |
| `value` | Solo el valor: `12`, `8,0` |
| `unit` | Solo la unidad: `%`, `/ 16,0 GB` |
| `detail` | Aclaración: en memoria, el porcentaje |
| `upper`, `title` | En mayúsculas, o con la primera letra en mayúscula |
| `pad` | Solo el valor, con un cero adelante si es una cifra: `{time.hour12:pad}` da `09` y `{time.day:pad}`, `05` |
| `left1`, `right1`... `left9`, `right9` | Una celda de un dato con varias líneas, como `system.top_cpu` |

Escala natural de `source`: 0 a 100 en porcentajes, memoria, temperaturas y `battery.percent`; 0 a 60 en `time.second` y `time.minute`; 0 a 24 en `time.hour`, 0 a 12 en `time.hour12` y 0 a 100 en `music.progress`, `audio.level`, `weather.humidity` y `weather.rain`. Los demás datos necesitan `max` en `bar`, `ring` y `needle`.

## Movimiento

`smooth = true` en `bar`, `ring` o `needle` lleva el dibujo de un valor al siguiente en 0,4 segundos, en vez de saltar. Viene apagado porque gasta más: cada cambio se dibuja unas 12 veces. Un segundero suave, que se mueve siempre, gasta unas cinco veces más que uno que salta. En una aguja que da la vuelta completa, el paso de 59 a 0 sigue hacia adelante.

## Cálculos

| Dónde | Ejemplo |
|---|---|
| En un texto: `{= cálculo }` o `{= cálculo :decimales}`, de 0 a 6 (0 si faltan) | `text = "{= (net.down + net.up) / 1048576 :1} MB/s"` |
| En `source` de `bar`, `ring` o `needle`, después de `=` | `source = "= net.down + net.up"` |
| En `show`, sin `=`: el elemento se ve si el resultado no es 0 | `show = "cpu.temp > 80"` |

Llevan números (`12`, `0.5`, con punto), datos numéricos, paréntesis y estos operadores, del que se aplica primero al último:

| Operadores | Resultado |
|---|---|
| `-x`, `!x` | Cambio de signo y negación |
| `*`, `/`, `%` | Producto, división y resto |
| `+`, `-` | Suma y resta |
| `<`, `<=`, `>`, `>=` | 1 si se cumple, 0 si no |
| `==`, `!=` | Igual y distinto: 1 o 0 |
| `&&` | Y: 1 o 0 |
| `\|\|` | O: 1 o 0 |

Todo lo que no es 0 vale como verdadero.

| Función | Resultado |
|---|---|
| `min(a, b, ...)`, `max(a, b, ...)` | El menor y el mayor |
| `round(x)`, `floor(x)`, `ceil(x)` | Redondeo al más cercano, hacia abajo y hacia arriba |
| `abs(x)` | Sin signo |
| `clamp(x, mínimo, máximo)` | `x` dentro de esos límites |
| `if(condición, sí, no)` | Uno de los dos valores |

Los datos entran sin la unidad del texto: la red y el disco en bytes por segundo, la memoria en porcentaje y las temperaturas siempre en °C. `time.hour`, `time.hour12` y `time.minute` traen su fracción (a las 14:30, `time.hour` es 14.5): para la hora entera, `floor(time.hour)`. A las 12, `time.hour12` vale 0.

Si falta un dato o se divide por 0 no hay resultado: el texto muestra `N/D`, la barra y el anillo quedan vacíos, y la aguja y el elemento con `show` no se ven. `if`, `&&` y `||` solo miran lo que necesitan: `if(0, cpu.temp, 5)` es 5 aunque falte la temperatura.

Las variables también sirven: `show = "cpu.temp > $limit"`. Un cálculo admite hasta 1000 caracteres, 32 niveles de paréntesis y 256 valores y operaciones.

## Seguridad

Una skin no ejecuta nada y solo lee archivos de su carpeta: no se admiten rutas absolutas, de red ni con `..`. `skin.toml` puede pesar hasta 256 KB.
