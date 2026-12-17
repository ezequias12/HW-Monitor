# Principios visuales del pack Fluent (Windows 11 + Apple)

Resumen de investigación previo al diseño del pack **Fluent**, combinando las guías de **Fluent Design 2 (Windows 11 / WinUI 3)** y las **Human Interface Guidelines de Apple (macOS Sonoma+ / iOS)**, junto con referencias de la comunidad de Rainmeter.

## 1. Síntesis de referencias

### Windows 11 — Fluent Design 2
- **Materiales translúcidos (Mica / Acrylic):** superficies con transparencia real, brillo especular sutil en el borde superior-izquierdo y elevación por sombra ambiental suave en lugar de cajas opacas planas.
- **Geometría suave:** esquinas redondeadas coherentes en escala (`4 px` controles pequeños, `8–12 px` bloques internos, `18 px` tarjetas de widget, `999 px` píldoras y barras).
- **Tipografía:** *Segoe UI Variable* (`Segoe UI Variable Display` para cifras y titulares grandes con ajuste óptico fino; `Segoe UI Variable Text` para etiquetas y cuerpo), con jerarquía por peso (`300` / `400` / `600`).
- **Estados y acento:** color de acento adaptable entre modo claro (`#0067C0`) y modo oscuro (`#60CDFF`), bordes de 1 px de muy bajo contraste y divisores sutiles.

### Apple — macOS Sonoma / iOS Widgets
- **Aire y espaciado:** márgenes internos generosos (`16–20 px`), separación limpia entre bloques y nunca contenido pegado al borde.
- **Jerarquía tipográfica y legibilidad rápida (*glanceability*):** un dato protagonista grande (hora, temperatura, porcentaje) acompañado de metadatos secundarios sobrios, sin ruido visual.
- **Anillos y métricas:** trazos circulares con extremos redondeados (`round = true`), barras tipo píldora y mini-curvas suaves.
- **Modo claro y oscuro semántico:** evitar negro puro `#000000` o blanco puro `#ffffff` en fondos; usar tonos con tinte neutro frío y contraste calibrado en ambos modos.

### Referencias de Rainmeter (licencia MIT verificada)
- **[SysDash](https://github.com/marcopixel/SysDash)** (Marco Vockner / `marcopixel`, MIT): estructura modular limpia para reloj, CPU/RAM con curva, red, discos, reproductor y clima.
- **[Fluent for Rainmeter](https://github.com/HelloWorld017/Fluent)** (Khinenw / `HelloWorld017`, MIT): estética acrílica Windows 10/11 con soporte de temas claro/oscuro, reproductor con tapa recortada y tarjeta de tiempo encendida (*uptime*).

## 2. Principios aplicados al pack Fluent

1. **Superficie acrílica multicapa:** cada tarjeta combina sombra ambiental suave + fondo translúcido (`$surface`) + brillo especular diagonal (`$surface_sheen`) + borde luminoso de 1 px (`$border`), todo definido mediante tokens compartidos.
2. **Doble tema nativo (Claro / Oscuro / Automático):** cada widget expone la variable `theme` (`auto`, `dark` o `light`). En `auto` sigue el tema de Windows (`AppsUseLightTheme`).
3. **Cero valores sueltos:** todos los colores, radios, desenfoques, sombras, tipografías, tamaños de texto, espesores y espaciados viven en `skins/fluent/tokens.toml`.
4. **Coherencia con HW Monitor:** alertas por nivel (`level:<métrica> $accent`), datos en español rioplatense y recarga en vivo al editar cualquier token o skin.
