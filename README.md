# HW Monitor

**Tu PC en vivo, directo en el escritorio.** Widgets y un monitor de hardware para Windows 10 y 11, en x64 y ARM64. Gratis, de código abierto y sin cuentas ni publicidad.

![Escritorio con los widgets de reloj, sistema, red, música, tablero, clima y espectro](docs/escritorio.png)

**[⬇ Descargar para Windows](https://github.com/ezequias12/HW-Monitor/releases/latest/download/HW-Monitor-Setup.exe)** · [Compilarlo vos](#compilar) · [Crear tu skin](docs/crear-skin.md) · [Cambios](CHANGELOG.md)

## De qué se trata

HW Monitor muestra qué está haciendo tu computadora sin tener que abrir nada: cuánto trabajan el procesador y la placa de video, a qué temperatura están, cuánta memoria queda y qué programa la está usando. Se puede ver de tres maneras, juntas o por separado:

- **Widgets en el escritorio**, al estilo de Rainmeter: reloj, sistema, red, música, espectro de sonido y clima. Los acomodás con el mouse y cada uno es un archivo de texto que podés cambiar.
- **Un ícono en la bandeja**, que pasa a ámbar o rojo si algo se exige de más y muestra un resumen al acercar el mouse.
- **Un panel completo**, con la curva del último minuto de cada dato.

Nació para ser simple y liviano: está hecho en Rust, sin navegador adentro, y en la bandeja usa cerca de 0,1 % de CPU y 55 MB de RAM (medido en un i3-10100, leyendo cada 1 s). No envía datos a ningún lado. Solo usa internet si [activás el clima](#widgets) o [buscás una versión nueva](#actualizar).

## Qué muestra

- **CPU, GPU NVIDIA, GPU Intel integrada y RAM:** uso, memoria, temperatura y frecuencia.
- **Opcionales:** consumo, ventilador, memoria comprometida, discos, red, tiempo encendida y los 3 programas que más CPU, GPU o RAM usan.
- **Alertas por color:** los valores y el ícono de la bandeja pasan a ámbar o rojo al superar los umbrales que elijas.

![Panel con el CPU en estado crítico](docs/panel.png)

| Popup de la bandeja | Al superar un umbral |
|---|---|
| ![Popup en reposo](docs/popup.png) | ![Popup con el CPU al 100 %](docs/popup-alerta.png) |

## Widgets

![Escritorio con pocos widgets: reloj analógico, anillos, reproductor y red](docs/escritorio-minimo.png)

Vienen tres packs completos:

- **[Pack Vercel](skins/vercel/README.md)** (9 widgets): oscuro, técnico y de bordes rectos con Geist Mono — Reloj, Reloj analógico, Sistema, Red, Anillos, Tablero, Reproductor, Espectro y Clima.
- **[Pack Fluent](skins/fluent/README.md)** (12 widgets): translúcido, minimalista y adaptable a **modo claro y modo oscuro**, combinando Windows 11 Fluent Design 2 y Apple macOS Sonoma — cubre todas las categorías de Vercel y suma **Calendario**, **Disco** y **Batería**, con design tokens compartidos en `skins/fluent/tokens.toml`.
- **[Pack Cristal](skins/cristal/README.md)** (12 widgets): vidrio de verdad al estilo de los conceptos de Windows 12 y de Liquid Glass de Apple. Cada tarjeta deja ver tu fondo de pantalla desenfocado y más saturado, con bordes que brillan, cápsulas y modo claro u oscuro. Mismas categorías que Fluent.
- **[Pack Grafito](skins/grafito/README.md)** (5 widgets): monocromo y sobrio para un escritorio oscuro, pensado para el fondo negro de Windows 11. Láminas casi negras con luz fina en el borde, un reloj y el clima sueltos sobre el fondo, un panel técnico de procesador y placa de video, música y red.

Podés explorar cada pack o abrir la vista **Comparar** lado a lado desde **Configuración → Widgets** (también disponible como catálogo visual en [`docs/catalogo-packs.html`](docs/catalogo-packs.html)). Podés abrir los widgets que quieras, repetirlos y guardar varias disposiciones.

![Galería de widgets en la configuración](docs/configuracion-widgets.png)

Lecturas, reloj, música, sonido y clima directamente sobre el escritorio. Se abren desde **Configuración → Widgets** o desde el ícono de la bandeja. Con un clic derecho en cualquiera se cambia su capa, opacidad y tamaño, se lo bloquea o se lo cierra. Se arrastran con el mouse y se acomodan entre sí; con `Ctrl` apretado, no.

Cada diseño es una *skin*: una carpeta en `skins/<pack>/` (o `skins/local/` para skins propias) con un archivo de texto, `skin.toml`. Los cambios se ven al guardar. Para hacer una: [docs/crear-skin.md](docs/crear-skin.md). La referencia completa: [docs/formato-skin.md](docs/formato-skin.md). Cómo se adaptan skins de Rainmeter: [docs/adaptar-skins.md](docs/adaptar-skins.md).

**Clima:** viene apagado. Al escribir una ciudad y abrir un widget que lo use, la app consulta [open-meteo.com](https://open-meteo.com) cada media hora. Le llegan el nombre de la ciudad, sus coordenadas y, como en cualquier conexión, tu IP. Sin ciudad, o sin un widget de clima abierto, no hay ninguna conexión. Fuera de esto, la app solo usa internet para [buscar versiones nuevas](#actualizar), si se lo pedís.

**Música y sonido:** el título y la tapa vienen de los controles multimedia de Windows. El espectro escucha la salida de sonido, no el micrófono, y no guarda nada. Los dos se detienen al cerrar el widget.

## Usar

Hay tres formas. El instalador y el repositorio dejan **HW Monitor** en el menú Inicio; la portátil no toca nada fuera de su carpeta, salvo que actives "Iniciar con Windows" o instales el lector de temperatura:

| | Instalador | Portátil | Clonar el repositorio |
|---|---|---|---|
| Para quién | Quien solo la quiere usar | Quien no quiere instalar nada | Quien quiere ver o cambiar el código |
| Qué hacer | Abrir [`HW-Monitor-Setup.exe`](https://github.com/ezequias12/HW-Monitor/releases/latest/download/HW-Monitor-Setup.exe) | Descomprimir el `.zip` para [x64](https://github.com/ezequias12/HW-Monitor/releases/latest/download/HW-Monitor-Portable-x64.zip) o [ARM64](https://github.com/ezequias12/HW-Monitor/releases/latest/download/HW-Monitor-Portable-arm64.zip) y abrir `hw-monitor.exe` | `git clone` y ejecutar `instalar.bat`, que compila si hace falta (ver [Compilar](#compilar)) |
| Dónde queda | `%LOCALAPPDATA%\Programs\HW Monitor` | Donde la descomprimas. Tiene que ser una carpeta donde puedas escribir, no Archivos de programa | La carpeta clonada |
| Cómo se quita | Configuración de Windows > Aplicaciones | Desactivar "Iniciar con Windows", salir y borrar la carpeta. Si instalaste el lector de temperatura, ver [Permisos](#permisos) | Ver [Permisos](#permisos) y borrar la carpeta |

El instalador es uno solo: elige la versión x64 o ARM64 según el equipo y no pide administrador. Como no tiene una firma paga, Windows puede avisar que el editor es desconocido: **Más información > Ejecutar de todas formas**. Su SHA-256 está en `SHA256SUMS.txt`, junto a cada versión.

**Temperatura del CPU:** necesita un driver firmado y permiso de administrador una sola vez. Se marca en el instalador o se ejecuta `instalar-sensores.bat`. También habilita la temperatura y frecuencia de la GPU Intel. Sin esto la app funciona igual y muestra `N/D` en esas tres métricas.

**En ARM64**, la temperatura del CPU es la de la zona térmica más caliente que informa Windows, así que es aproximada. En equipos con GPU Qualcomm Adreno se ven su uso y su memoria, pero no su temperatura, su frecuencia ni su consumo. El resto funciona igual.

### Actualizar

- **Con el instalador:** en **Configuración > Acerca de**, "Buscar" consulta github.com y "Actualizar" baja la versión nueva, comprueba su SHA-256 y la instala. Se puede activar un aviso diario, que viene apagado. Tu configuración y las skins que agregaste se conservan; las incluidas se reemplazan, así que para cambiar una conviene copiarla con otro nombre.
- **Con la portátil:** "Buscar" avisa si hay una nueva y "Ver" abre la página de descarga. Salí de la app y descomprimí el `.zip` nuevo encima: `config.json` no viene adentro, así que tu configuración se conserva.
- **Con el repositorio:** `actualizar.bat` baja los cambios, compila y reemplaza la app.

### Ventana y bandeja

Cerrar la ventana la manda a la bandeja. Para terminar: clic derecho en el ícono, **Salir**. Si el ícono quedó oculto, arrastralo desde la flecha `^` hasta la barra.

| Argumento | Efecto |
|---|---|
| (ninguno) | Abre el panel. Si ya está corriendo, lo trae al frente |
| `--tray` | Arranca solo en la bandeja |
| `--quit` | Cierra la que está corriendo |
| `--version` | Imprime la versión |
| `--once` | Imprime todas las métricas y sale. Cerrá antes la app: el lector de sensores atiende a un programa por vez. En PowerShell: `.\hw-monitor.exe --once \| Out-String` |

## Compilar

Requiere Rust (`https://rustup.rs`) con toolchain MSVC, x64 o ARM64, o GNU x64.

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1        # deja los dos .exe en esta carpeta
powershell -ExecutionPolicy Bypass -File build.ps1 -Test  # además corre las pruebas
```

Si la app está abierta, `build.ps1` la cierra y la vuelve a abrir. El instalador se arma y se prueba en GitHub, en máquinas x64 y ARM64, con `.github/workflows/build.yml`.

`cargo run --example icon` regenera `assets/icon.ico` y `assets/icon.svg`.

## Permisos

`hw-monitor.exe` corre siempre **sin** privilegios. La temperatura del CPU está en registros que Windows solo deja leer desde el kernel, por eso hay dos piezas aparte:

- **PawnIO 2.2.0**, driver firmado. El instalador lo baja de su release oficial y comprueba hash SHA-256 y firma antes de ejecutarlo.
- **`hw-sensors.exe`**, copiado a `C:\Program Files\HW Monitor`, donde solo un administrador puede reemplazarlo. Lo inicia la tarea programada `HW Monitor Sensors`, sin horario: el monitor la ejecuta cuando la necesita, sin volver a pedir permiso. Solo lee, publica tres números por un pipe local de solo lectura y se cierra 20 s después de quedarse sin clientes.

"Iniciar con Windows" escribe el valor `HWMonitor` en la clave `Run` del usuario. No requiere administrador.

Para quitar todo:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-sensors.ps1 -Uninstall
powershell -ExecutionPolicy Bypass -File scripts\install.ps1 -Uninstall          # saca el acceso del menú Inicio
```

PawnIO se desinstala desde Configuración > Aplicaciones, porque otros programas pueden usarlo.

## De dónde sale cada dato

| Dato | Fuente |
|---|---|
| CPU: uso, frecuencia, consumo | Contadores de rendimiento de Windows (PDH) |
| CPU: temperatura del paquete | MSR `0x1A2` y `0x1B1`, vía PawnIO |
| NVIDIA: todo | NVML, incluida en el driver |
| Intel: uso | `D3DKMTQueryStatistics`, la misma base que el Administrador de tareas |
| Intel: memoria compartida, consumo | PDH |
| Intel: temperatura y frecuencia | MCHBAR `0x5980` y `0x5948`, vía PawnIO |
| RAM, disco, red, procesos | API de Windows |
| GPU por programa | PDH (`GPU Engine`): el motor más cargado de cada uno, como el Administrador de tareas |

Los registros de Intel se comprobaron en un i3-10100 con UHD 630 y solo se leen en esa familia de CPU (modelo `0xA5`). En otra, esas métricas muestran `N/D`.

## `N/D`

El panel muestra el motivo debajo del valor.

- **Falta ejecutar instalar-sensores.bat**: no está la tarea programada.
- **Lector viejo o CPU sin soporte**: volvé a ejecutar `instalar-sensores.bat` después de actualizar la app. Si sigue igual, el CPU no es compatible.
- **GPU integrada no detectada**: activala en la BIOS (suele llamarse *iGPU Multi-Monitor*).

## Configuración

![Configuración](docs/configuracion.png)

Se edita desde la app y se guarda en `config.json`, junto al ejecutable. Los cambios hechos a mano en el archivo se aplican solos en la siguiente lectura (si está en pausa, al reanudar). `config.example.json` muestra los valores de fábrica. Un campo inválido usa su valor de fábrica, y un archivo que no es JSON válido nunca se sobrescribe. Los umbrales de temperatura están siempre en °C.

Solo se leen los sensores de las métricas activas en el panel o en la bandeja.

## Código

```
src/metrics.rs     catálogo de métricas: agregar una empieza acá
src/sensors/       un archivo por fuente, todos con el mismo trait Provider
src/worker.rs      hilo de muestreo
src/state.rs       últimas lecturas e historial de 60 s
src/view.rs        convierte lecturas en textos, niveles y curvas
src/update.rs      búsqueda e instalación de versiones nuevas
src/desktop.rs     ventanas y acciones; tray.rs y popup.rs, la bandeja
src/widgets/       widgets de escritorio: skins, dibujo con Direct2D y ventanas
src/sources/       música, sonido y clima, solo mientras un widget los usa
skins/             diseños incluidos; los ajenos van en skins/local/, fuera de git
ui/                interfaz Slint
helper/            lector con privilegios y su protocolo
packaging/         instalador
```

## Licencia

[MIT](LICENSE). Los componentes de terceros conservan la suya:

Slint (licencia royalty-free, atribución en Configuración > Acerca de), Geist Mono (`ui/fonts/OFL.txt`), íconos Lucide y Feather (`ui/icons/LICENSE.txt`), módulos de PawnIO (LGPL-2.1, `helper/modules/COPYING`). Datos del clima de [Open-Meteo](https://open-meteo.com) (CC BY 4.0, gratis para uso no comercial).

En las capturas del escritorio, los datos de Anillos y Espectro son de ejemplo. La tapa del disco es de sus autores.
