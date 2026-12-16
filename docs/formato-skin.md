# Formato de skin

Una skin es una carpeta dentro de `skins/` con un archivo `skin.toml` y, si hacen falta, imágenes y fuentes. Al guardar el archivo, los widgets abiertos se actualizan solos.

```
skins/cpu/
  skin.toml
  fondo.png
  fonts/MiFuente.ttf
```

Para probarla sin abrir la app:

```
hw-monitor.exe --skin-check skins\cpu
hw-monitor.exe --skin-shot  skins\cpu salida.png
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
```

Las medidas son píxeles lógicos: se escalan solas según el monitor. Todo lo que queda fuera de `size` no se ve.

## Variables

```toml
[vars]
accent = "#ff8a3d"
title = { value = "CPU", label = "Título" }
```

`$accent` se reemplaza dentro de cualquier texto de un elemento. `$$` escribe un `$`. El nombre lleva minúsculas, números y `_`, y empieza con una letra. Cada widget abierto puede cambiar sus valores desde la app, que muestra `label` (o el nombre).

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
| `wrap` | `true`: sigue en el renglón siguiente en vez de cortarse. Necesita `size` | `false` |

Sin `size`, `at` marca el comienzo, el centro o el final del texto según `align`. Con `size`, el texto se alinea dentro del ancho y se corta con puntos suspensivos.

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
| `cpu.name`, `dgpu.name`, `igpu.name` | `Intel Core i3-10100` |
| `time.hour`, `time.hour12`, `time.minute`, `time.second`, `time.ampm` | `09`, `9`, `05`, `30`, `AM` |
| `time.weekday`, `time.weekday_short` | `martes`, `mar` |
| `time.day`, `time.month`, `time.month_short`, `time.month_number`, `time.year` | `5`, `diciembre`, `dic`, `12`, `2026` |

| Formato | Resultado |
|---|---|
| (ninguno) | Valor y unidad |
| `value` | Solo el valor: `12`, `8,0` |
| `unit` | Solo la unidad: `%`, `/ 16,0 GB` |
| `detail` | Aclaración: en memoria, el porcentaje |
| `upper`, `title` | En mayúsculas, o con la primera letra en mayúscula |
| `left1`, `right1`... `left9`, `right9` | Una celda de un dato con varias líneas, como `system.top_cpu` |

Escala natural de `source`: 0 a 100 en porcentajes, memoria y temperaturas; 0 a 60 en `time.second` y `time.minute`; 0 a 24 en `time.hour` y 0 a 12 en `time.hour12`. Los demás datos necesitan `max` en una barra.

## Cálculos

| Dónde | Ejemplo |
|---|---|
| En un texto: `{= cálculo }` o `{= cálculo :decimales}`, de 0 a 6 (0 si faltan) | `text = "{= (net.down + net.up) / 1048576 :1} MB/s"` |
| En `source` de una barra, después de `=` | `source = "= net.down + net.up"` |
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

Si falta un dato o se divide por 0 no hay resultado: el texto muestra `N/D`, la barra queda vacía y el elemento con `show` no se ve. `if`, `&&` y `||` solo miran lo que necesitan: `if(0, cpu.temp, 5)` es 5 aunque falte la temperatura.

Las variables también sirven: `show = "cpu.temp > $limit"`. Un cálculo admite hasta 1000 caracteres, 32 niveles de paréntesis y 256 valores y operaciones.

## Seguridad

Una skin no ejecuta nada y solo lee archivos de su carpeta: no se admiten rutas absolutas, de red ni con `..`. `skin.toml` puede pesar hasta 256 KB.
