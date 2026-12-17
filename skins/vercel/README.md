# Pack Vercel

Pack original de HW Monitor con estética inspirada en Vercel: oscuro, técnico, de alto contraste, bordes rectos de 1 px y tipografía monoespaciada **Geist Mono**.

## Estilo

- **Superficies:** negro profundo translúcido (`#0a0a0ae6`) y cabecera elevada (`#141414e6`) con borde fino `#2a2a2a`.
- **Tipografía:** `Geist Mono` en todas las etiquetas, valores y encabezados.
- **Color de acento:** verde esmeralda (`#3ecf8e`) y celeste (`#52a8ff`), con alertas dinámicas en ámbar y rojo según los umbrales de la app.
- **Geometría:** esquinas rectas (`0 px`) salvo en la esfera del reloj analógico.

## Categorías y widgets

| Categoría | Widget | Carpeta | Descripción |
|---|---|---|---|
| **Reloj** | Reloj | `skins/vercel/reloj` | Hora digital, segundos, barra de avance y fecha en español |
| **Reloj** | Reloj analógico | `skins/vercel/reloj-analogico` | Esfera circular con marcas de hora/minuto, agujas y fecha |
| **Sistema** | Sistema | `skins/vercel/sistema` | Tarjetas de CPU, GPU y RAM con uso, temperatura y barras |
| **Sistema** | Anillos | `skins/vercel/anillos` | Tres anillos de 270° para CPU, GPU y RAM con temperatura |
| **Sistema** | Tablero | `skins/vercel/tablero` | Vista completa: reloj, CPU, GPU, RAM/VRAM, red, disco y procesos |
| **Red** | Red | `skins/vercel/red` | Velocidad de bajada y subida con curvas del último minuto |
| **Multimedia** | Reproductor | `skins/vercel/reproductor` | Tapa del álbum, título, artista, avance y botones multimedia |
| **Multimedia** | Espectro | `skins/vercel/espectro` | Ecualizador de 42 barras en tiempo real con degradado |
| **Clima** | Clima | `skins/vercel/clima` | Clima actual, detalles y pronóstico de 3 días vía Open-Meteo |

## Personalización y compatibilidad

Cada widget expone sus colores en `[vars]` desde **Configuración → Widgets → Abiertos → Opciones**. Las configuraciones previas de `config.json` que referenciaban nombres cortos (`"reloj"`, `"sistema"`, etc.) se resuelven automáticamente a `vercel/<nombre>`.

## Créditos y licencia

- **Autor:** `ezequias12`
- **Licencia:** MIT (parte de HW Monitor)
- **Tipografía:** Geist Mono (SIL Open Font License 1.1, `ui/fonts/OFL.txt`)
