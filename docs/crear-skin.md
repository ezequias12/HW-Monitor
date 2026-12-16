# Crear una skin

## 1. Qué vas a armar

Una skin es una carpeta con un `skin.toml` que dibuja un widget. Acá armás uno de 220 × 90 con fondo, la palabra CPU, el uso en grande y una barra. El color se cambia desde la app y la barra avisa si la CPU sube.

## 2. Armar la skin paso a paso

Creá la carpeta `skins/mi-cpu/` al lado de `hw-monitor.exe` y, dentro, un `skin.toml`. Son cuatro pasos. Cada `[[meter]]` es un elemento y se dibuja en el orden del archivo. La referencia de cada clave está en [formato-skin.md](formato-skin.md).

Si preferís partir de una incluida, copiá su carpeta con otro nombre: al actualizar la app, las incluidas se reemplazan.

### Paso 1: el fondo

```toml
[skin]
format = 1
name = "Mi CPU"
size = [220, 90]

[[meter]]
type = "box"
size = [220, 90]
fill = "#16181d"
radius = 12
```

### Paso 2: el texto y el dato

Agregá al final estos dos textos. `at` es la esquina superior izquierda, y `{cpu.load}` se reemplaza por el uso actual, como `42 %`.

```toml
[[meter]]
type = "text"
at = [16, 10]
text = "CPU"
color = "#9aa0aa"

[[meter]]
type = "text"
at = [16, 26]
text = "{cpu.load}"
font_size = 36
color = "#ffffff"
```

### Paso 3: la barra

Agregá al final la barra. `cpu.load` va de 0 a 100, así que no hacen falta `min` ni `max`.

```toml
[[meter]]
type = "bar"
at = [16, 74]
size = [188, 6]
source = "cpu.load"
color = "#8fd3ff"
back = "#2a2d35"
```

### Paso 4: color editable y alerta

Agregá después de `[skin]` la sección `[vars]`. La app muestra `label` como "Color" y ahí se cambia el valor.

```toml
[vars]
accent = { value = "#8fd3ff", label = "Color" }
```

En el número y en la barra, poné `color = "level:cpu.load $accent"` en lugar del anterior. `$accent` toma el valor de esa variable, y `level:cpu.load` pone ámbar o rojo según los umbrales de la app.

## 3. Verla

Abrí el widget desde Configuración → Widgets. Al guardar `skin.toml`, se actualiza solo en un segundo. Si hay un error, el widget muestra el número de línea donde está.

## 4. Comprobarla sin abrir la app

```
hw-monitor.exe --skin-check skins\mi-cpu
hw-monitor.exe --skin-shot skins\mi-cpu mi-cpu.png 2
```

Desde la carpeta de `hw-monitor.exe`, el primero responde `Mi CPU: correcta, 4 elementos, 220 × 90`. El segundo crea `mi-cpu.png`: abrilo y fijate que nada quede cortado ni superpuesto. En PowerShell, para ver el mensaje, agregá `| Out-String`: `.\hw-monitor.exe --skin-check skins\mi-cpu | Out-String`.

## 5. El archivo completo

```toml
[skin]
format = 1
name = "Mi CPU"
size = [220, 90]

[vars]
accent = { value = "#8fd3ff", label = "Color" }

[[meter]]
type = "box"
size = [220, 90]
fill = "#16181d"
radius = 12

[[meter]]
type = "text"
at = [16, 10]
text = "CPU"
color = "#9aa0aa"

[[meter]]
type = "text"
at = [16, 26]
text = "{cpu.load}"
font_size = 36
color = "level:cpu.load $accent"

[[meter]]
type = "bar"
at = [16, 74]
size = [188, 6]
source = "cpu.load"
color = "level:cpu.load $accent"
back = "#2a2d35"
```

## Para seguir

- [`ring`](formato-skin.md#ring): anillo, un medidor redondo.
- [`line`](formato-skin.md#line): curva del último minuto.
- [`show`](formato-skin.md#cálculos): mostrar algo solo si se cumple una condición.
- [`click`](formato-skin.md#elementos): abrir la app o una web con un clic.
- [`music.*`, `audio.level` y `weather.*`](formato-skin.md#datos): música, sonido y clima.

**Skins ajenas.** Las de otros van en `skins/local/`, que git ignora. Solo se comparten si su licencia lo permite.
