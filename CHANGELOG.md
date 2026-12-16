# Cambios

Formato de [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/). Las versiones siguen [SemVer](https://semver.org/lang/es/).

## Sin publicar

- Licencia MIT.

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

[1.0.0]: https://github.com/ezequias12/HW-Monitor/releases/tag/v1.0.0
