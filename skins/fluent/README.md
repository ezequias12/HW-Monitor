# Pack Fluent

Segundo pack oficial de widgets para HW Monitor. Combina la estructura y los materiales translúcidos de **Fluent Design 2 (Windows 11)** con la jerarquía tipográfica limpia, los trazos redondeados y el aire visual de los **widgets de Apple (macOS Sonoma+)**.

## Estilo y principios visuales

- **Material acrílico multicapa:** superficie translúcida (`$surface`), brillo especular diagonal (`$surface_sheen`), borde luminoso de 1 px (`$border`) y sombra ambiental suave (`$shadow` / `$shadow_blur`).
- **Modo claro y modo oscuro nativos:** cada widget incluye la variable `theme` (`auto`, `dark` o `light`). En `auto` sigue automáticamente el tema claro/oscuro de Windows (`AppsUseLightTheme`).
- **Tipografía:** *Segoe UI Variable Display* para cifras protagonistas, *Segoe UI Variable Text* para etiquetas y *Geist Mono* para columnas alineadas.
- **Tokens compartidos:** todos los colores, temas, radios, desenfoques, sombras, trazos y tamaños viven en [`tokens.toml`](tokens.toml). Ningún `skin.toml` del pack tiene valores visuales sueltos.

Ver el resumen completo de investigación en [`docs/fluent-design-principles.md`](../../docs/fluent-design-principles.md).

## Categorías y widgets

| Categoría | Widget | Carpeta | Origen / Adaptación | Licencia |
|---|---|---|---|---|
| **Reloj** | Reloj | `skins/fluent/reloj` | Adaptado de [SysDash](https://github.com/marcopixel/SysDash) (`Clock/clock.ini`) | MIT |
| **Reloj** | Reloj analógico | `skins/fluent/reloj-analogico` | Original (`ezequias12`) | MIT |
| **Sistema** | Sistema | `skins/fluent/sistema` | Adaptado de [SysDash](https://github.com/marcopixel/SysDash) (`CPU/cpu.ini`, `RAM/ram.ini`) | MIT |
| **Sistema** | Anillos | `skins/fluent/anillos` | Original (`ezequias12`) | MIT |
| **Sistema** | Tablero | `skins/fluent/tablero` | Original (`ezequias12`) | MIT |
| **Red** | Red | `skins/fluent/red` | Adaptado de [SysDash](https://github.com/marcopixel/SysDash) (`Network/network graph.ini`) | MIT |
| **Multimedia** | Reproductor | `skins/fluent/reproductor` | Adaptado de [Fluent](https://github.com/HelloWorld017/Fluent) (`MediaCover.ini`) y [SysDash](https://github.com/marcopixel/SysDash) (`Media (small).ini`) | MIT |
| **Multimedia** | Espectro | `skins/fluent/espectro` | Original (`ezequias12`) | MIT |
| **Clima** | Clima | `skins/fluent/clima` | Adaptado de [SysDash](https://github.com/marcopixel/SysDash) (`Weather/weather.ini`) | MIT |
| **Calendario** | Calendario | `skins/fluent/calendario` | Adaptado de [Fluent](https://github.com/HelloWorld017/Fluent) (`Uptime/Uptime.ini`) | MIT |
| **Almacenamiento** | Disco | `skins/fluent/disco` | Adaptado de [SysDash](https://github.com/marcopixel/SysDash) (`Drive/drive.ini`) | MIT |
| **Batería** | Batería | `skins/fluent/bateria` | Original (`ezequias12`) | MIT |

## Créditos y licencias

- **SysDash** — Copyright (c) 2017 Marco Vockner (`marcopixel`), [github.com/marcopixel/SysDash](https://github.com/marcopixel/SysDash) — Licencia **MIT**.
- **Fluent for Rainmeter** — Copyright (c) 2019 Khinenw (`HelloWorld017`), [github.com/HelloWorld017/Fluent](https://github.com/HelloWorld017/Fluent) — Licencia **MIT**.
- **Widgets originales y adaptaciones** — `ezequias12` — Licencia **MIT**.

El detalle técnico de cómo se tradujeron los *Measures* y *Meters* de Rainmeter (`.ini`) a nuestro formato `skin.toml` está documentado en [`docs/adaptar-skins.md`](../../docs/adaptar-skins.md).
