# Principios visuales del pack Cristal (Windows 12 + Liquid Glass)

Resumen de la investigación previa al diseño del pack **Cristal** ([`skins/cristal/`](../skins/cristal/README.md)): vidrio que deja ver el fondo de pantalla desenfocado detrás de cada widget, en la línea de los conceptos de Windows 12 y del Liquid Glass de Apple.

## 1. Qué se investigó

- [Microsoft Learn, feb. 2026](https://learn.microsoft.com/en-us/answers/a/12736130): Windows 12 **no está anunciado**. Todo lo que circula son conceptos y rumores, así que no hay una guía oficial de la que copiar.
- [PCWorld](https://www.pcworld.com/article/3068331/windows-12-rumors-features-pricing-everything-we-understand-so-far.html) y [PC Gamer](https://www.pcgamer.com/software/operating-systems/microsoft-rumoured-to-be-planning-launch-of-new-modular-windows-12-operating-system-with-a-floating-taskbar-later-this-year): los rumores coinciden en barra de tareas flotante con esquinas redondeadas, elementos de vidrio transparente y reloj e indicadores arriba a la derecha.
- [Windows Central: concepto «Windows 26» de AR 4789](https://www.windowscentral.com/microsoft/windows/forget-microsofts-unpopular-agentic-ai-os-plans-windows-aero-makes-a-comeback-in-new-windows-26-concept-but-with-a-futuristic-twist-and-a-consistent-dark-theme): vuelve la translucidez de Aero, con tema oscuro coherente y detalles futuristas.
- [Apple, presentación de Liquid Glass (junio 2025)](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/): material translúcido que refleja y refracta lo que hay atrás; su color sale del entorno y se adapta a claro u oscuro; los widgets se arman con varias capas de vidrio, con brillos especulares y esquinas concéntricas con las de la ventana o el equipo.
- [Microsoft, material Mica](https://learn.microsoft.com/windows/apps/design/style/mica): pinta el fondo con el fondo de pantalla, leído una sola vez para no gastar. Si apagás la transparencia, pasa a un color sólido.
- El 18/12/2026 se compararon cuatro variantes del widget **Sistema** y se eligió la cuarta: vidrio líquido con anillos. La primera versión se parecía demasiado a Mica: mucho desenfoque y tinte grueso, sin lente en el borde y con colores de sistema brillantes en todas partes.

Las reglas que se repiten en las fuentes de Apple: no apilar vidrio sobre vidrio, teñir poco y solo para destacar, y que el vidrio sea una capa por encima del contenido, no un fondo cualquiera.

## 2. Principios aplicados

### Material real: el fondo detrás del widget

El pack Fluent usaba un relleno semitranslúcido con un brillo pintado encima, y lo que había detrás se veía nítido. Cristal cambia eso con el elemento nuevo `backdrop`, que dibuja el fondo de pantalla que queda detrás del widget, desenfocado y con más saturación. Es la misma idea que Mica: se lee el fondo de cada monitor una sola vez, se achica y se guarda, y cada tarjeta recorta la parte que le toca. Como en Mica, muestra el fondo de pantalla, no los íconos ni las ventanas; sin fondo legible —o con la transparencia de Windows apagada— pinta el color de fondo de Windows y el tinte mantiene la lectura.

### Vidrio líquido: poco desenfoque y una lente en el borde

El vidrio del pack es claro: el fondo de pantalla queda apenas desenfocado (`$glass_frost` 8, contra los 34 de la primera versión), más saturado, con un tinte fino de alrededor del 25 % (`$glass_tint`: `#10121a3d` en oscuro y `#ffffff47` en claro) y un borde que lo curva como una lente (`refract`, con `$glass_refract` en 24 px: las formas de atrás se doblan al llegar al canto, como en el vidrio líquido de Apple). La lente necesita poco desenfoque: con mucho, el fondo se borra y la curva no se nota; con poco, las formas conservan definición y se ve cómo se torcen en el borde. La lente se calcula de nuevo en cada paso de un arrastre, así que mientras arrastrás un widget mediano suma unos 3 ms por paso; quieto, no cuesta nada.

### La tarjeta de vidrio en seis capas

De abajo hacia arriba, cada tarjeta es una pila de `[[meter]]` con el mismo `at`, `size` y `radius`:

1. Caja base con sombra amplia y suave: despega la tarjeta del escritorio. Queda tapada por el `backdrop` y solo se ve si no hay fondo de pantalla.
2. `backdrop`: el fondo de atrás, apenas desenfocado (`frost`), más saturado (`saturation`) y curvado en el borde (`refract`), como una lente.
3. Caja de tinte: tiñe apenas hacia oscuro o claro, alrededor del 25 %. La lectura sobre el vidrio claro la sostienen los rótulos blancos o grises con sombra suave (`$text_shade`).
4. Caja de brillo: una luz suave que entra por el canto superior.
5. Caja con borde interior (`$edge_width`): le da espesor al canto.
6. Caja con borde especular (`$rim_width`), encima de la anterior: el canto que brilla. Del borde interior queda a la vista solo el píxel de adentro.

### El canto especular

El borde no es parejo: es fuerte arriba a la izquierda, se debilita en los lados y vuelve a aparecer abajo a la derecha, como la luz que rebota en el canto de un vidrio real. En los tokens es un degradado (`$glass_rim`), no un color plano.

### Formas concéntricas y cápsulas

La tarjeta tiene radio 32 px (`$radius_card`) y todo lo que va adentro sigue la misma curva: el radio interior es el exterior menos el margen (32 − 14 = 18, `$radius_inner`) y, con 18 px de margen, 14 (`$radius_small`). Etiquetas, barras y botones van en cápsula, y los anillos llevan las puntas redondeadas, como los de Actividad en Apple. No hay divisorias: los grupos se separan con aire o con una placa interior apenas marcada.

### Tipografía

*Segoe UI Variable Display* para las cifras protagonistas, en semibold (es lo más cercano a SF Pro que trae Windows) y *Segoe UI Variable Text* para las etiquetas, en 500 o 600, en blanco o gris (`$text` y sus variantes secundarias y terciarias) con una sombra suave debajo (`$text_shade`, con desenfoque `$text_shade_blur` de 6 px) para que se lean sobre el vidrio claro. La escala de tamaños de los tokens es: 11, 12, 13, 14, 15, 17, 20, 24, 30, 36, 48, 64 y 78 px; la hora usa los más grandes.

### Color

Un acento por módulo, con tonos suaves en su versión oscura y clara —los mismos valores que viven en `skins/cristal/tokens.toml`—:

| Tono | Oscuro | Claro |
|---|---|---|
| Azul (`tone_blue`) | `#6fb6ff` | `#2f8ef0` |
| Violeta (`tone_purple`) | `#a99cff` | `#7b6cf0` |
| Verde (`tone_green`) | `#5fd3a6` | `#1fae7e` |
| Naranja (`tone_orange`) | `#ffb27a` | `#f08a3e` |
| Rosa (`tone_pink`) | `#ff8ca8` | `#e9577d` |
| Amarillo (`tone_yellow`) | `#f7d070` | `#d9a514` |
| Celeste (`tone_cyan`) | `#6fd6e8` | `#1aa8c4` |

El color va solo en las marcas de datos: anillos, barras, curvas e íconos. Los rótulos nunca llevan color: quedan en blanco o gris, con la sombra suave de la sección de tipografía. Las alertas mantienen el ámbar y el rojo de los umbrales de la app —y el rojo de la barra de batería baja—, y los colores de sistema de Apple siguen en los tokens para las alertas y algunos íconos, no como acentos de los datos. En Espectro, las barras degradan de `$color_low` a `$color_high`; en el resto de los widgets no hay degradados entre tonos vecinos. El texto principal es blanco o casi negro según el tema; el secundario y el terciario son translúcidos, para que tomen algo del color de atrás.

Cada marca toma su color de una variable que podés cambiar desde **Configuración → Widgets → Opciones**. El valor de fábrica nombra un token del pack, así el color sigue el tema claro u oscuro hasta que elegís otro, que queda fijo en los dos temas:

```toml
# En [vars]
color_cpu = { value = "$tone_blue", label = "Color del procesador" }

# En el anillo
color = "level:cpu.load $color_cpu"
```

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

# 2. Fondo de pantalla apenas desenfocado, saturado y curvado en el borde
[[meter]]
type = "backdrop"
at = [16, 12]
size = [300, 140]
radius = "$radius_card"
frost = "$glass_frost"
saturation = "$glass_saturation"
refract = "$glass_refract"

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

Las claves del elemento `backdrop` son `type = "backdrop"`, `at`, `size` (obligatorio), `radius`, `frost` (desenfoque, de 0 a 100), `saturation` (de 0 a 3; 1 deja el color como está) y `refract` (ancho del borde que curva el fondo como una lente, de 0 a 60; se nota con poco desenfoque).

Todo lo demás visual —colores, radios, tipografías, espesores— sale de `skins/cristal/tokens.toml`: ningún `skin.toml` del pack lleva valores sueltos.
