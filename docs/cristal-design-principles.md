# Principios visuales del pack Cristal (Windows 12 + Liquid Glass)

Resumen de la investigación previa al diseño del pack **Cristal** ([`skins/cristal/`](../skins/cristal/README.md)): vidrio que deja ver el fondo de pantalla desenfocado detrás de cada widget, en la línea de los conceptos de Windows 12 y del Liquid Glass de Apple.

## 1. Qué se investigó

- [Microsoft Learn, feb. 2026](https://learn.microsoft.com/en-us/answers/a/12736130): Windows 12 **no está anunciado**. Todo lo que circula son conceptos y rumores, así que no hay una guía oficial de la que copiar.
- [PCWorld](https://www.pcworld.com/article/3068331/windows-12-rumors-features-pricing-everything-we-understand-so-far.html) y [PC Gamer](https://www.pcgamer.com/software/operating-systems/microsoft-rumoured-to-be-planning-launch-of-new-modular-windows-12-operating-system-with-a-floating-taskbar-later-this-year): los rumores coinciden en barra de tareas flotante con esquinas redondeadas, elementos de vidrio transparente y reloj e indicadores arriba a la derecha.
- [Windows Central: concepto «Windows 26» de AR 4789](https://www.windowscentral.com/microsoft/windows/forget-microsofts-unpopular-agentic-ai-os-plans-windows-aero-makes-a-comeback-in-new-windows-26-concept-but-with-a-futuristic-twist-and-a-consistent-dark-theme): vuelve la translucidez de Aero, con tema oscuro coherente y detalles futuristas.
- [Apple, presentación de Liquid Glass (junio 2025)](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/): material translúcido que refleja y refracta lo que hay atrás; su color sale del entorno y se adapta a claro u oscuro; los widgets se arman con varias capas de vidrio, con brillos especulares y esquinas concéntricas con las de la ventana o el equipo.
- [Microsoft, material Mica](https://learn.microsoft.com/windows/apps/design/style/mica): pinta el fondo con el fondo de pantalla, leído una sola vez para no gastar. Si apagás la transparencia, pasa a un color sólido.

Las reglas que se repiten en las fuentes de Apple: no apilar vidrio sobre vidrio, teñir poco y solo para destacar, y que el vidrio sea una capa por encima del contenido, no un fondo cualquiera.

## 2. Principios aplicados

### Material real: el fondo detrás del widget

El pack Fluent usaba un relleno semitranslúcido con un brillo pintado encima, y lo que había detrás se veía nítido. Cristal cambia eso con el elemento nuevo `backdrop`, que dibuja el fondo de pantalla que queda detrás del widget, desenfocado y con más saturación. Es la misma idea que Mica: se lee el fondo de cada monitor una sola vez, se achica y se guarda, y cada tarjeta recorta la parte que le toca. Como en Mica, muestra el fondo de pantalla, no los íconos ni las ventanas; sin fondo legible —o con la transparencia de Windows apagada— pinta el color de fondo de Windows y el tinte mantiene la lectura.

### La tarjeta de vidrio en seis capas

De abajo hacia arriba, cada tarjeta es una pila de `[[meter]]` con el mismo `at`, `size` y `radius`:

1. Caja base con sombra amplia y suave: despega la tarjeta del escritorio. Queda tapada por el `backdrop` y solo se ve si no hay fondo de pantalla.
2. `backdrop`: el fondo de atrás, desenfocado (`frost`) y más saturado (`saturation`).
3. Caja de tinte: tiñe hacia oscuro o claro para que el texto se lea sobre cualquier fondo. Va del 55 % (oscuro) al 60 % (claro): con menos, un fondo muy claro deja el texto blanco con poco contraste.
4. Caja de brillo: una luz suave que entra por el canto superior.
5. Caja con borde interior (`$edge_width`): le da espesor al canto.
6. Caja con borde especular (`$rim_width`), encima de la anterior: el canto que brilla. Del borde interior queda a la vista solo el píxel de adentro.

### El canto especular

El borde no es parejo: es fuerte arriba a la izquierda, se debilita en los lados y vuelve a aparecer abajo a la derecha, como la luz que rebota en el canto de un vidrio real. En los tokens es un degradado (`$glass_rim`), no un color plano.

### Formas concéntricas y cápsulas

La tarjeta tiene radio grande (26 a 30 px) y todo lo que va adentro sigue la misma curva: el radio interior es el exterior menos el margen (28 − 14 = 14 en los tokens). Etiquetas, barras y botones van en cápsula, y los anillos llevan las puntas redondeadas, como los de Actividad en Apple. No hay divisorias: los grupos se separan con aire o con una placa interior apenas marcada.

### Tipografía

*Segoe UI Variable Display* para las cifras protagonistas, en semibold (es lo más cercano a SF Pro que trae Windows) y *Segoe UI Variable Text* para las etiquetas, en 500 o 600 con el color secundario. La escala de tamaños de los tokens es: 11, 12, 13, 14, 15, 17, 20, 24, 30, 36, 48, 64 y 78 px; la hora usa los más grandes.

### Color

Un acento por módulo, con los colores de sistema de Apple en su versión oscura y clara —los mismos valores que viven en `skins/cristal/tokens.toml`—:

| Color | Oscuro | Claro |
|---|---|---|
| Azul | `#0a84ff` | `#007aff` |
| Celeste | `#64d2ff` | `#32ade6` |
| Verde | `#30d158` | `#34c759` |
| Menta | `#63e6e2` | `#00c7be` |
| Naranja | `#ff9f0a` | `#ff9500` |
| Amarillo | `#ffd60a` | `#ffcc00` |
| Rojo | `#ff453a` | `#ff3b30` |
| Rosa | `#ff375f` | `#ff2d55` |
| Violeta | `#bf5af2` | `#af52de` |
| Índigo | `#5e5ce6` | `#5856d6` |

En anillos y barras, el degradado va de un tono al vecino (celeste a azul, violeta a rosa): es el toque que se ve en los conceptos de Windows 12. El texto principal es casi blanco o casi negro; el secundario y el terciario son translúcidos, para que tomen algo del color de atrás.

### Nada de vidrio sobre vidrio

Una sola tarjeta de vidrio por widget. Adentro, los grupos no llevan otra capa de vidrio: van sobre placas apenas marcadas (`$plate`, `$plate_strong` en los tokens) o separados solo con aire.

### Claro, oscuro y automático

Cada skin trae la variable `theme` (`auto`, `dark`, `light`). En `auto` sigue el tema de Windows, y los tokens definen los dos temas completos: vidrio, textos, acentos y placas cambian juntos.

## 3. Cómo armar una tarjeta

Ejemplo de una tarjeta de 300 × 140 en `[16, 12]`, con los tokens del pack. `size` es obligatorio en el `backdrop`:

```toml
# 1. Base con sombra
[[meter]]
type = "box"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
fill = "$glass_base"
shadow = "$shadow"
shadow_blur = "$shadow_blur"
shadow_at = ["$shadow_x", "$shadow_y"]

# 2. Fondo de pantalla desenfocado y saturado
[[meter]]
type = "backdrop"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
frost = "$glass_frost"
saturation = "$glass_saturation"

# 3. Tinte para que se lea el texto
[[meter]]
type = "box"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
fill = "$glass_tint"

# 4. Brillo suave desde arriba
[[meter]]
type = "box"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
fill = "$glass_sheen"

# 5. Espesor del canto
[[meter]]
type = "box"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
border = "$glass_edge"
border_width = "$edge_width"

# 6. Canto especular, encima
[[meter]]
type = "box"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
border = "$glass_rim"
border_width = "$rim_width"
```

La caja de la sombra deja aire alrededor: con los tokens del pack, unos 18 px a los lados y 28 abajo dentro de `size` de la skin, o la sombra se corta en el borde de la ventana.

Las claves del elemento `backdrop` son `type = "backdrop"`, `at`, `size` (obligatorio), `radius`, `frost` (desenfoque, de 0 a 100) y `saturation` (de 0 a 3; 1 deja el color como está).

Todo lo demás visual —colores, radios, tipografías, espesores— sale de `skins/cristal/tokens.toml`: ningún `skin.toml` del pack lleva valores sueltos.
