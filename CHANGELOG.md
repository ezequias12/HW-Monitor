# Cambios

Formato de [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/). Las versiones siguen [SemVer](https://semver.org/lang/es/).

## [Sin publicar]

## [1.4.0] - 2026-12-21

- Versión portátil: un `.zip` para x64 y otro para ARM64, junto al instalador en cada release. Se descomprime y se abre `hw-monitor.exe`, sin instalar nada.

## [1.3.0] - 2026-12-21

- Soporte para GPU integrada Qualcomm Adreno (uso y memoria compartida vía Windows/D3DKMT y PDH, sin consultar RAPL). En ARM64, el mensaje de GPU integrada ausente ya no menciona la BIOS.
- Fallback de temperatura de CPU en ARM64 usando el máximo de las zonas térmicas ACPI activas (`\Thermal Zone Information(*)\High Precision Temperature`), sin privilegios de administrador.
- La sección **GPU dedicada** se oculta automáticamente en el panel y en el popup cuando no se detecta una GPU NVIDIA ni su driver.

## [1.2.0] - 2026-12-19

- Reorganizada la librería de widgets en packs: los nueve widgets originales pasan a `skins/vercel/` sin cambios visuales y con compatibilidad automática para configuraciones previas.
- Nuevo pack **Fluent** (`skins/fluent/`, 12 widgets en 8 categorías) inspirado en Windows 11 Fluent Design 2 y Apple macOS Sonoma, con design tokens compartidos (`tokens.toml`), modo claro/oscuro/automático (`theme`) y nuevas categorías **Calendario**, **Almacenamiento (Disco)** y **Batería**.
- Adaptaciones de skins MIT de Rainmeter (`marcopixel/SysDash` y `HelloWorld017/Fluent`) con atribución explícita y guía de traducción en `docs/adaptar-skins.md`.
- Nueva vista **Comparar** y filtros por pack + selector de vista previa claro/oscuro en **Configuración → Widgets**, submenús por pack en la bandeja y catálogo visual comparativo en `docs/catalogo-packs.html`.
- Datos `battery.*` (porcentaje, estado, autonomía) disponibles para skins.
- Nuevo pack **Cristal** (`skins/cristal/`, 12 widgets en 8 categorías): vidrio al estilo de los conceptos de Windows 12 y de Liquid Glass de Apple, con el fondo de pantalla desenfocado detrás de cada widget, cápsulas, radios concéntricos, colores de sistema de Apple y modo claro, oscuro o automático.
- Cristal pasa a vidrio líquido: más transparente, con el borde que curva el fondo (`refract`), tonos suaves, rótulos blancos, Sistema y Anillos rediseñados con anillos, y colores que se cambian por widget desde Configuración → Widgets.
- Elemento nuevo `backdrop` para skins: dibuja el fondo de pantalla que queda detrás del widget, desenfocado (`frost`) y más saturado (`saturation`), como Mica. Respeta cómo está ubicado el fondo en cada monitor (centrar, mosaico, expandir, ajustar, rellenar o extender) y se actualiza al cambiarlo. Con la transparencia de Windows apagada usa el color de fondo.
- `backdrop` suma `refract`: el borde del vidrio curva el fondo como una lente, como el vidrio líquido de Apple.
- El valor de una variable puede nombrar un token del pack (`$blue`): el color sigue el tema claro u oscuro hasta que lo cambiás desde la app.
- El catálogo visual `docs/catalogo-packs.html` y la vista **Comparar** de **Configuración → Widgets** muestran los tres packs lado a lado. La pantalla suma la pestaña **Cristal**, y Cristal aparece detrás de Fluent en la lista y en la bandeja.
- `text` suma `valign` (`top`, `center`, `bottom`): el texto puede centrarse o apoyarse en su posición vertical, como el `StringAlign=CenterCenter` de Rainmeter.
- Formato de dato `pad`: un número de una cifra lleva un cero adelante (`{time.hour12:pad}` da `09`).
- Datos `time.weekday_number` (lunes es 1), `time.yday` (día del año) y `time.year_days`, para barras de progreso del año y calendarios.
- Métrica `disk.used`: espacio usado del disco donde está Windows. En skins vale el porcentaje, y también se puede mostrar en el panel y la bandeja.
- Datos `audio.volume` y `audio.muted` (volumen general y silencio) y `recycle.items` y `recycle.size` (lo que hay en la papelera) para skins.
- `image` suma `folder` y `every`: una presentación con las fotos de una carpeta de la skin, que cambia cada tantos segundos.
- **Configuración → Widgets** suma una fila de pestañas con los demás packs (las skins personalizadas y cada pack de `skins/local/`), y en **Todos** cada uno de esos packs aparece junto.
- Cerrar todos los widgets a la vez desde la bandeja, desde **Abiertos** y desde **Disposiciones**, conservando la disposición en uso para volver a abrirla igual.
- `scale` en `pack.toml` para indicar el tamaño en porcentaje (50 a 300) con el que se abren los widgets nuevos de un pack; los que ya están abiertos conservan el suyo.
- Nuevo pack **Grafito** (`skins/grafito/`, 5 widgets): monocromo y sobrio para un escritorio oscuro. Reloj y clima sueltos sobre el fondo; Sistema con procesador y placa de video en detalle (uso, curva, temperatura, frecuencia, consumo, VRAM, ventilador y el proceso que más usa); Música y Red. El color aparece solo en las alertas.
- "Opciones" en el menú contextual de un widget abre sus opciones en una ventana chica al lado: colores, tamaño, opacidad, capa y el resto, sin ir a Configuración.
- Corregido: con muchas skins, entrar a **Configuración → Widgets** trababa la app más de un segundo. Las vistas previas se dibujan aparte y van apareciendo.
- Corregido: al cerrar un widget desde **Configuración → Widgets**, la sección saltaba hacia arriba.
- Con un programa maximizado o en pantalla completa, los widgets que quedan tapados no se dibujan y, a los pocos segundos, dejan de pedir datos. Si la pantalla completa ocupa el monitor principal, la medición se detiene hasta que vuelve a verse el escritorio.

## [1.1.0] - 2026-12-16

- Instalador para x64 y ARM64, sin permiso de administrador y con desinstalador.
- Versión nativa para Windows en ARM64. Ahí no hay temperatura del CPU ni datos de la GPU integrada.
- Actualización desde Configuración > Acerca de, con un aviso diario opcional.
- `actualizar.bat` para quien usa el repositorio, y `build.ps1` cierra y reabre la app.
- Argumentos `--quit` y `--version`.
- Licencia MIT.
- Corregido: "Iniciar con Windows" fallaba si el usuario nunca había tenido programas de inicio.

## [1.0.0] - 2026-12-16

Primera versión publicada, línea base del proyecto.

### Monitor

- CPU, GPU, RAM, disco y red en tiempo real, con historial y alertas por umbral.
- Ícono en la bandeja con el valor en vivo y ventana emergente.
- Temperatura del CPU con un lector aparte. La app corre sin privilegios.

### Widgets de escritorio

- Nueve skins: Reloj, Reloj analógico, Sistema, Red, Anillos, Tablero, Reproductor, Espectro y Clima.
- Arrastre con imán, capas, opacidad, tamaño, bloqueo y disposiciones guardadas.
- Skins propias en un archivo de texto, que se recargan al guardar. Ver [`docs/crear-skin.md`](docs/crear-skin.md).
- `--skin-check` y `--skin-shot` para revisar una skin sin abrir la app.
- Clima de open-meteo.com, apagado hasta que se elige una ciudad. Es lo único que usa internet.

### Instalación

- `instalar.bat` agrega HW Monitor al menú Inicio.

[1.4.0]: https://github.com/ezequias12/HW-Monitor/releases/tag/v1.4.0
[1.3.0]: https://github.com/ezequias12/HW-Monitor/releases/tag/v1.3.0
[1.2.0]: https://github.com/ezequias12/HW-Monitor/releases/tag/v1.2.0
[1.1.0]: https://github.com/ezequias12/HW-Monitor/releases/tag/v1.1.0
[1.0.0]: https://github.com/ezequias12/HW-Monitor/releases/tag/v1.0.0
