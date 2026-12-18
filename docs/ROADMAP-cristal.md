# Roadmap: pack Cristal

Tercer pack oficial de widgets. Toma lo que muestran los conceptos de Windows 12 y lo acerca al **Liquid Glass** de Apple: vidrio de verdad, que deja ver el fondo de pantalla desenfocado, con bordes que brillan, formas de cápsula y tipografía grande.

Estado: **en curso.** Escrito el 17/12/2026. El reparto de tareas y el avance están en `CLAUDE.md`, sección "G. Pack Cristal".

## 1. Por qué un pack nuevo

El pack Fluent quedó prolijo pero conservador: se ve como Windows 11. Su "vidrio" es un relleno semitransparente con un brillo pintado encima, y lo que hay detrás se ve nítido, no esmerilado. Eso es lo que más lo aleja del vidrio de Apple o de Windows.

Cristal cambia dos cosas:

1. **El material.** Un elemento nuevo del motor, `backdrop`, dibuja el fondo de pantalla que queda detrás del widget, desenfocado y con más saturación. Es la misma idea que Mica en Windows 11.
2. **El lenguaje.** Radios grandes y concéntricos, cápsulas, cifras grandes, colores vivos de sistema y menos líneas divisorias.

## 2. Referencias (investigadas el 17/12/2026)

| Fuente | Qué aporta |
|---|---|
| [Microsoft Learn, feb. 2026](https://learn.microsoft.com/en-us/answers/a/12736130) | Windows 12 **no está anunciado**. Todo lo que circula son conceptos y rumores |
| [PCWorld](https://www.pcworld.com/article/3068331/windows-12-rumors-features-pricing-everything-we-understand-so-far.html), [PC Gamer](https://www.pcgamer.com/software/operating-systems/microsoft-rumoured-to-be-planning-launch-of-new-modular-windows-12-operating-system-with-a-floating-taskbar-later-this-year) | Rumores: barra de tareas flotante con esquinas redondeadas, elementos de vidrio transparente, reloj e indicadores arriba a la derecha |
| [Windows Central: concepto "Windows 26" de AR 4789](https://www.windowscentral.com/microsoft/windows/forget-microsofts-unpopular-agentic-ai-os-plans-windows-aero-makes-a-comeback-in-new-windows-26-concept-but-with-a-futuristic-twist-and-a-consistent-dark-theme) | Vuelve la translucidez de Aero, con un tema oscuro coherente y detalles futuristas |
| [Apple, presentación de Liquid Glass (junio 2025)](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/) | Material translúcido que refleja y refracta lo de atrás; su color sale del entorno y se adapta a claro u oscuro; los widgets se arman con varias capas de vidrio; brillos especulares; esquinas concéntricas con las de la ventana o el equipo |
| [Microsoft, material Mica](https://learn.microsoft.com/windows/apps/design/style/mica) | Pinta el fondo con el fondo de pantalla, leído una sola vez para no gastar. Si el usuario apaga la transparencia, pasa a un color sólido |

Reglas que se repiten en las fuentes de Apple: no apilar vidrio sobre vidrio, teñir poco y solo para destacar, y que el vidrio sea una capa por encima del contenido, no un fondo cualquiera.

## 3. Lenguaje visual

### Material: la receta de una tarjeta

De abajo hacia arriba, cada una es un `[[meter]]`:

| Capa | Elemento | Para qué |
|---|---|---|
| 1 | `box` con sombra amplia y suave | Despega la tarjeta del escritorio |
| 2 | `backdrop` | El fondo de pantalla de atrás, desenfocado (`frost`) y más saturado (`saturation`) |
| 3 | `box` con `$glass_tint` | Tiñe hacia oscuro o claro para que se lea el texto |
| 4 | `box` con `$glass_sheen` | Brillo suave arriba, como la luz que entra por el canto |
| 5 | `box` con borde `$glass_rim` | Canto especular: fuerte arriba a la izquierda, débil a los lados, otra vez visible abajo a la derecha |
| 6 | `box` con borde `$glass_edge`, 1 px adentro | Le da espesor al canto |

Sin fondo de pantalla disponible, el `backdrop` pinta el color de fondo de Windows y la tarjeta sigue legible gracias al tinte.

### Forma

- Tarjeta con radio 26 a 30. Lo de adentro usa **radio concéntrico**: radio exterior menos el margen (26 − 14 = 12).
- Etiquetas, barras y botones en **cápsula**.
- Anillos con puntas redondeadas, como Actividad en Apple.
- Sin divisorias: los grupos se separan con aire o con una placa interior apenas marcada (`$plate`), nunca con otra capa de vidrio.

### Tipografía

- *Segoe UI Variable Display* para las cifras protagonistas, en semibold (600). Es la más cercana a SF Pro que trae Windows.
- *Segoe UI Variable Text* para etiquetas, en 500 o 600, con el color secundario.
- Escala tipo Apple: 11, 12, 13, 15, 17, 20, 28, 34, 48 y 64 o más para la hora.

### Color

- Colores de sistema de Apple, con su versión para oscuro y para claro: azul, verde, naranja, rojo, rosa, violeta, celeste, índigo, amarillo y menta.
- Un acento por módulo. Degradados de un tono al vecino (celeste a azul, violeta a rosa) en anillos y barras: es el toque "Windows 12".
- Texto principal casi blanco o casi negro; secundario y terciario translúcidos, para que tomen algo del color de atrás.

### Claro y oscuro

Cada skin trae la variable `theme` (`auto`, `dark`, `light`). En `auto` sigue el tema de Windows.

## 4. Motor: elemento `backdrop`

```toml
[[meter]]
type = "backdrop"
at = [12, 10]
size = [296, 136]   # obligatorio
radius = 28         # 0 si falta
frost = 30          # desenfoque, de 0 a 100. 24 si falta
saturation = 1.8    # de 0 a 3. 1 deja el color como está
```

**Cómo funciona**

```
IDesktopWallpaper ──> wallpaper.rs ──> Wall (uno por monitor) ──┐
posición del widget (mod.rs) ───────────────────────────────────┼──> scene: Figure::Backdrop ──> paint
                                                                 │      (recorte del fondo)      (Direct2D: desenfoque,
--skin-shot y galería: fondo de muestra dibujado en código ──────┘                                saturación y esquinas)
```

1. `wallpaper.rs` lee, por monitor, la imagen, cómo se ubica (centrar, mosaico, expandir, ajustar, rellenar o extender) y el color de fondo, con `IDesktopWallpaper`. Si la transparencia de Windows está apagada, solo el color.
2. `paint.rs` compone el fondo de cada monitor una vez, achicado (lado mayor de 768 px como mucho), y lo guarda.
3. Cada `backdrop` recorta la parte que cae detrás del widget, la desenfoca y satura con efectos de Direct2D y la dibuja con las esquinas redondeadas y suavizadas.
4. Se redibuja al mover el widget, al cambiar el fondo de pantalla (`WM_SETTINGCHANGE`) y, por las dudas, cuando una revisión cada minuto encuentra otro archivo o la misma imagen modificada (presentación de diapositivas).
5. `--skin-shot` y la galería usan un fondo de muestra dibujado en código: manchas de color sobre azul noche (oscuro) o sobre blanco lavanda (claro). No hay imágenes nuevas en el repositorio.

**Límites conocidos**

- Como Mica, muestra el fondo de pantalla, no los íconos del escritorio ni las ventanas. Un widget en la capa de arriba de todo sigue mostrando el fondo de pantalla.
- Windows Spotlight y otros fondos sin archivo legible caen al color de fondo.

**Costo esperado:** hasta 1,3 MB por monitor y menos de 1 ms por dibujo de un widget mediano. Se mide en G5.

**Formato:** agregar un elemento no rompe ninguna skin. Sube la versión menor (1.2.0).

## 5. Skins

Los 12 widgets de Fluent, rediseñados, para poder compararlos uno a uno:

| Categoría | Skin | Idea |
|---|---|---|
| Reloj | Reloj | Fecha arriba y hora enorme, como la pantalla bloqueada de Apple |
| Reloj | Reloj analógico | Esfera de vidrio redonda, segundero naranja |
| Sistema | Sistema | CPU, GPU y RAM en filas con cifra grande y curva suave, sin divisorias |
| Sistema | Anillos | Tres anillos concéntricos estilo Actividad |
| Sistema | Tablero | Todo junto: hora, CPU y GPU con medidores, memoria, red, disco y procesos |
| Red | Red | Bajada y subida con columnas en degradado |
| Multimedia | Reproductor | Tapa grande con esquinas concéntricas y controles en cápsulas |
| Multimedia | Espectro | Cápsula de vidrio con barras en degradado |
| Clima | Clima | Temperatura grande, ícono, máxima y mínima, y tres días |
| Calendario | Calendario | Día de la semana en color, número enorme y mes |
| Almacenamiento | Disco | Unidades con barras cápsula |
| Batería | Batería | Anillo con el porcentaje y el estado |

## 6. Fases

| Fase | Resultado |
|---|---|
| G0 | Investigación, este roadmap y el plan en `CLAUDE.md` |
| G1 | Elemento `backdrop` funcionando en el escritorio, en `--skin-shot` y en la galería |
| G2 | `tokens.toml`, `pack.toml` y tres skins guía hechas por el orquestador |
| G3 | Las otras nueve skins, parte delegadas y parte del orquestador según cómo salgan las primeras |
| G4 | Documentación: formato, README del pack, principios de diseño, catálogo, `CHANGELOG.md` |
| G5 | Validación: `check.sh`, capturas claro y oscuro de las 12, medición de costo, registro de delegación y Engram |

## 7. Se acepta si

- `bash scripts/check.sh` da `CHECK OK` y la prueba de skins incluidas cubre Cristal en claro y en oscuro.
- Las 12 skins tienen captura clara y oscura revisada, y en el escritorio real se ve el fondo esmerilado detrás.
- Mover un widget de vidrio sigue siendo fluido y el fondo acompaña.
- Vercel y Fluent no cambian (sus capturas son iguales a las de antes).
- Ninguna skin de Cristal tiene valores visuales sueltos: todo sale de `tokens.toml`.

## 8. Riesgos

| Riesgo | Qué pasa | Cómo se maneja |
|---|---|---|
| `IDesktopWallpaper` falla o no hay archivo | Tarjeta sin fondo | Cae al color de fondo; el tinte mantiene la lectura |
| Costo al arrastrar | Tirones | El fondo achicado ya está compuesto: mover solo cambia el recorte |
| Fondo en mosaico, extendido o varios monitores | Recorte corrido | Geometría pura en `wallpaper.rs`, con pruebas por modo |
| El modelo delegado rinde menos de lo esperado | Más correcciones | Registro de aprendizaje: lo que salió mal no se vuelve a delegar |
| El estilo es subjetivo | No le gusta al usuario | Capturas claro y oscuro de todo para que decida a la mañana |

## 9. Delegación y aprendizaje

En esta ejecución se delega en **OpenCode, Muse Ember 1.1 Free con razonamiento máximo**, mediante workers de Orca. El orquestador hace el diseño, el Win32 y Direct2D, los tokens, las skins guía y toda la validación.

Después de cada encargo se anota cuánto hubo que corregir. Si una tarea de esfuerzo alto vuelve con correcciones grandes, ese tipo de tarea queda marcado como **no delegable** a ese modelo en `CLAUDE.md`, `AGENTS.md` y `GEMINI.md` (sección "Aprendizaje por tipo de tarea") y en Engram (`config/delegation-learning`).
