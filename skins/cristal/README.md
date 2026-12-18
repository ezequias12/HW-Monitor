# Pack Cristal

Tercer pack oficial de widgets para HW Monitor. Los widgets son de vidrio líquido: un vidrio claro que deja ver el fondo de pantalla apenas desenfocado detrás de cada tarjeta, con el borde que curva el fondo como una lente, brillos en el canto, formas de cápsula y radios grandes y concéntricos. La inspiración es el lenguaje que muestran los conceptos de Windows 12 y el **Liquid Glass** de Apple, llevados a un fondo de escritorio de Windows.

## Estilo y principios visuales

- **Tarjeta de vidrio en seis capas, de atrás hacia adelante:** 1) caja base con sombra amplia y suave, que despega la tarjeta del escritorio; 2) elemento `backdrop`, que dibuja el fondo de pantalla de atrás apenas desenfocado, más saturado y curvado en el borde (`refract`), como una lente; 3) caja de tinte (`$glass_tint`), que tiñe hacia oscuro o claro para que se lea el texto sobre cualquier fondo; 4) caja de brillo (`$glass_sheen`), una luz suave que entra por el borde superior; 5) caja con borde interior (`$glass_edge`), que le da espesor al canto; 6) encima, caja con el canto especular (`$glass_rim`): fuerte arriba a la izquierda, débil a los lados y otra vez visible abajo a la derecha.
- **Formas concéntricas:** la tarjeta tiene un radio de 32 px (`$radius_card`) y lo que va adentro usa el radio exterior menos el margen, para que las esquinas sigan la misma curvatura. Etiquetas, barras y botones van en cápsula.
- **Tipografía:** *Segoe UI Variable Display* en semibold para las cifras protagonistas y *Segoe UI Variable Text* para las etiquetas, en blanco o gris con una sombra suave (`$text_shade`) para que se lean sobre el vidrio claro.
- **Color:** tonos suaves (`$tone_*` en los tokens), con su versión para oscuro y para claro. El color va solo en las marcas de datos —anillos, barras, curvas e íconos—, nunca en los rótulos. Las alertas se mantienen: ámbar y rojo por umbral, y la barra roja de la batería baja. Un acento por módulo.
- **Colores a elección:** cada widget trae variables de color para sus marcas. Las cambiás desde **Configuración → Widgets → Opciones** (muestra, colores predefinidos y código hexadecimal). Como el valor de fábrica nombra un token del pack (`$tone_blue`, por ejemplo), el color sigue el tema claro u oscuro hasta que elegís otro, que queda fijo en los dos temas.
- **Claro, oscuro o automático:** cada skin trae la variable `theme` (`auto`, `dark`, `light`). En `auto` sigue el tema de Windows.
- **Tokens compartidos:** todos los valores visuales —colores, radios, desenfoque, saturación, sombras, trazos y tamaños de texto— viven en `skins/cristal/tokens.toml`. Ningún `skin.toml` del pack tiene valores visuales sueltos.

Ver el detalle completo en [`docs/cristal-design-principles.md`](../../docs/cristal-design-principles.md) y el elemento `backdrop` en [`docs/formato-skin.md`](../../docs/formato-skin.md).

## Colores de cada widget

Cada variable de color vale un token del pack de fábrica (en casi todos, un `tone_*`), así sigue el tema claro u oscuro hasta que la cambiás desde **Configuración → Widgets → Opciones**; el color que elegís queda fijo en los dos temas.

| Widget | Variables |
|---|---|
| Reloj | `color_day` (Color del avance del día) |
| Reloj analógico | `color_second` (Color del segundero) |
| Sistema | `color_cpu` (Color del procesador), `color_gpu` (Color de la gráfica), `color_ram` (Color de la memoria) |
| Anillos | `color_cpu` (Color del procesador), `color_gpu` (Color de la gráfica), `color_ram` (Color de la memoria) |
| Tablero | `color_cpu` (Color del procesador), `color_gpu` (Color de la gráfica), `color_ram` (Color de la memoria), `color_down` (Color de la bajada), `color_up` (Color de la subida), `color_read` (Color de la lectura), `color_write` (Color de la escritura) |
| Red | `color_down` (Color de la bajada), `color_up` (Color de la subida) |
| Reproductor | `color_progress` (Color de la barra) |
| Espectro | `color_low` (Color de los graves), `color_high` (Color de los agudos) |
| Clima | `color_sun` (Color del sol), `color_rain` (Color de la lluvia) |
| Calendario | `color_weekday` (Color del día de la semana), `color_day` (Color del avance del día) |
| Disco | `color_read` (Color de la lectura), `color_write` (Color de la escritura) |
| Batería | `color_level` (Color de la carga) |

## Categorías y widgets

| Categoría | Widget | Carpeta | Origen | Licencia |
|---|---|---|---|---|
| **Reloj** | Reloj | `skins/cristal/reloj` | Original (`ezequias12`) | MIT |
| **Reloj** | Reloj analógico | `skins/cristal/reloj-analogico` | Original (`ezequias12`) | MIT |
| **Sistema** | Sistema | `skins/cristal/sistema` | Original (`ezequias12`) | MIT |
| **Sistema** | Anillos | `skins/cristal/anillos` | Original (`ezequias12`) | MIT |
| **Sistema** | Tablero | `skins/cristal/tablero` | Original (`ezequias12`) | MIT |
| **Red** | Red | `skins/cristal/red` | Original (`ezequias12`) | MIT |
| **Multimedia** | Reproductor | `skins/cristal/reproductor` | Original (`ezequias12`) | MIT |
| **Multimedia** | Espectro | `skins/cristal/espectro` | Original (`ezequias12`) | MIT |
| **Clima** | Clima | `skins/cristal/clima` | Original (`ezequias12`) | MIT |
| **Calendario** | Calendario | `skins/cristal/calendario` | Original (`ezequias12`) | MIT |
| **Almacenamiento** | Disco | `skins/cristal/disco` | Original (`ezequias12`) | MIT |
| **Batería** | Batería | `skins/cristal/bateria` | Original (`ezequias12`) | MIT |

## Requisitos y límites

- Requiere **HW Monitor 1.2.0 o posterior**, la versión que agrega el elemento `backdrop`.
- Como Mica, el vidrio muestra el **fondo de pantalla**, no los íconos del escritorio ni las ventanas que queden detrás del widget.
- Si tenés la transparencia de Windows apagada, un fondo de color sólido o una imagen que no se puede leer, el vidrio muestra el **color de fondo de Windows** en su lugar. El tinte de la tarjeta mantiene la lectura del texto en ese caso.
- El fondo se vuelve a leer al cambiarlo desde Configuración y, para las presentaciones, una vez por minuto.

## Créditos y licencias

- Todos los widgets de este pack son trabajo original de `ezequias12`, bajo la **licencia MIT**.
- No se incluye código ni imágenes de Apple, de Microsoft ni de Rainmeter.
- «Liquid Glass», «Windows» y «Fluent» se mencionan solo como referencias visuales y pertenecen a sus respectivos dueños.
