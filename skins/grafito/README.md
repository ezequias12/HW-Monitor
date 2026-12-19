# Pack Grafito

Pack de widgets monocromos para HW Monitor pensado para un escritorio oscuro, en especial sobre el fondo negro de Windows 11 (*Bloom* oscuro). Repite la misma lógica visual del fondo: superficies casi negras, luz fina en los bordes y curvas suaves como cintas.

## Estilo y principios visuales

- **Monocromo:** una escala corta de grises (`$ink`, `$ash`, `$smoke` y `$silver`), sin acentos de color en la interfaz ni en los datos.
- **La luz solo en el borde:** las tarjetas no llevan sombras amplias ni rellenos luminosos; el borde `$rim` es más marcado arriba y se atenúa hacia abajo.
- **Dos tipos de widget:**
  - **Sueltos** (*Reloj*, *Clima*): texto directo sobre el fondo de pantalla, con sombra suave (`$glow`, `$glow_blur`) para sostener la lectura sobre zonas grises y una caja invisible (`$grip`) detrás para poder arrastrarlos desde toda su área.
  - **Láminas** (*Sistema*, *Red*, *Música*): dos cajas superpuestas del tamaño exacto de la skin con radio `$radius` (12 px); la de abajo rellena con `$sheet` y la de arriba con el borde `$rim`.
- **Datos técnicos en tabla:** *Sistema* muestra el procesador y la placa de video con su nombre, el uso grande, la curva del último minuto sobre una grilla tenue y una tabla de rótulos sobre valores (temperatura, frecuencia, proceso, consumo, VRAM, ventilador y frecuencia de memoria).
- **Curvas como cintas:** en *Sistema* y *Red*, el historial del último minuto usa trazos finos con un degradado vertical discreto (`$curve_fill`). En *Red*, la subida queda atrás en trazo fino y la bajada encima con relleno suave.
- **El color solo en las alertas:** las temperaturas y la barra de memoria usan `level:` y solo muestran ámbar o rojo al superar los umbrales de la app.
- **Tipografía:** cifras protagonistas finas en *Segoe UI Variable Display* (pesos 200 y 300); rótulos y valores secundarios en *Segoe UI Variable Text*.
- **Tokens compartidos:** todos los colores, fuentes, radios y sombras están definidos en `tokens.toml`.
- **Colores editables:** las variables de cada widget se cambian desde **Configuración → Widgets** o desde **Opciones** en el menú del clic derecho del widget.

## Colores de cada widget

Los valores de fábrica referencian tokens de `tokens.toml`. Al elegir otro color desde **Configuración → Widgets** o **Opciones**, ese valor reemplaza al del token en ese widget.

| Widget | Variables |
|---|---|
| Reloj | `hour` (Hora), `date` (Fecha), `seconds` (Segundos) |
| Sistema | `values` (Valores), `labels` (Rótulos), `accent` (Barras y curvas) |
| Red | `values` (Valores), `labels` (Rótulos), `down` (Bajada), `up` (Subida) |
| Música | `values` (Título y botones), `labels` (Artista), `accent` (Avance) |
| Clima | `temp` (Temperatura), `labels` (Estado), `icon` (Ícono) |

## Categorías y widgets

| Categoría | Widget | Carpeta | Tipo | Tamaño |
|---|---|---|---|---|
| **Reloj** | Reloj | `skins/grafito/reloj` | Suelto | 300 × 170 |
| **Sistema** | Sistema | `skins/grafito/sistema` | Lámina | 320 × 384 |
| **Red** | Red | `skins/grafito/red` | Lámina | 320 × 112 |
| **Multimedia** | Música | `skins/grafito/musica` | Lámina | 320 × 100 |
| **Clima** | Clima | `skins/grafito/clima` | Suelto | 260 × 124 |

## Créditos y licencias

- Todos los widgets de este pack son trabajo original de `ezequias12`, bajo la **licencia MIT**.
- No se incluye código ni imágenes de Microsoft ni de Rainmeter; Windows se menciona solo como referencia visual.
