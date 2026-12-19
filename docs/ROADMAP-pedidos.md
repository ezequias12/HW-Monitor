# Pedidos del 19/12/2026 y pack oscuro

Rama `widgets/pedidos`, sale de `widgets/f6-adaptar` para que la app compilada conserve todo lo anterior.

## Pedidos

1. Cerrar una disposición completa.
2. Al cerrar un widget desde Configuración → Widgets, la sección salta hacia arriba.
3. Los widgets de EveryThing UI tienen que abrirse al 75 %: al 100 % son enormes.
4. Gastar lo mínimo mientras no se ve el escritorio, por ejemplo con un programa en pantalla completa.
5. Opciones del widget (colores y demás) desde su clic derecho, sin ir a Configuración.
6. Un pack "dark windows" sobrio que combine con el fondo del usuario (abstracto y negro, en sus dos PC): reloj con fecha, música, sistema básico y quizás algo más. Al terminar, dejar armada la disposición que mejor quede.

## Decisiones y contratos

**1. Cerrar la disposición.** `Settings::close_layout()` guarda los widgets abiertos en la disposición en uso, los cierra todos y deja ninguna en uso; elegirla de nuevo los abre como estaban. Sin disposición en uso, cierra todos. Se llega desde la bandeja ("Cerrar todos" o "Cerrar la disposición"), un botón "Cerrar todos" en **Abiertos** y "Cerrar" al lado de "Eliminar" en **Disposiciones**.

**2. El salto.** En Slint 1.19, cuando un elemento recibe el foco, `publish_focus_item` llama a `try_scroll_into_visible` y el `Flickable` se desplaza hasta él. Después de cerrar, `rest.focus()` le da el foco a un `FocusScope` sin `x` ni `y`, y Slint centra esos elementos: quedaba en la mitad del contenido. Con las 144 skins de la fase I, la mitad cae en medio de la grilla de skins, muy arriba de **Abiertos**, y la vista subía hasta ahí. Arreglo: ese `FocusScope` acompaña a la parte visible (`visible-top` de `ScrollPane`). La prueba `closing_a_widget_keeps_the_view_where_it_was` falla sin el arreglo.

**3. Tamaño por pack.** `[pack] scale = 75` en `pack.toml`: por ciento, de 50 a 300, para los widgets nuevos de ese pack (al abrirlos y al buscarles lugar). Los ya abiertos no cambian, porque su tamaño lo eligió el usuario. EveryThing UI lo pone en 75.

**4. Escritorio tapado.** `stack::cover` dice qué tapa la ventana activa de otro programa: una maximizada (con barra de título) tapa el área de trabajo de su monitor; cualquier otra tiene que cubrir el monitor entero, como en pantalla completa. Detrás de una maximizada quedan ocultos los widgets de las capas "Escritorio" y "Al fondo"; "Normal" y "Siempre encima" siguen a la vista. En pantalla completa se ocultan todos, y los de "Siempre encima" se esconden como antes. Un widget oculto no se calcula ni se pinta; después de 3 s (`REST`, para no arrancar y parar música y sonido al ir y venir entre ventanas) deja de pedir métricas y fuentes. Si además la pantalla completa está en el monitor principal, donde está el área de notificación, y no hay panel, ventanita ni opciones rápidas abiertas, el hilo de sensores se duerme (`Request::Sleep`) y solo queda el chequeo de cada segundo. Al destaparse se calcula y se pinta enseguida (`Event::Covered`) y el hilo mide en el acto. Seguir tapando el mismo monitor (de pantalla completa a maximizada) no reinicia la espera. Sin prueba en vivo: abrir una ventana a pantalla completa le taparía la PC al usuario.

**5. Opciones rápidas.** "Opciones" del clic derecho abre una ventana chica al lado del widget, sin botón en la barra de tareas: tamaño, opacidad, capa, bloqueo y las variables de la skin, con los colores de muestra. "Más opciones" abre Configuración → Widgets. Se cierra con ×, Esc, al perder el foco, al abrir las de otro widget o si el widget se cierra. Reutiliza el bloque de opciones de `OpenWidget` (`ui/widgets.slint`), sacado a un componente propio.

**6. Pack.** Diseño del orquestador (las skins nunca se delegan en el diseño): investigación, `tokens.toml`, `pack.toml` y dos skins guía. El resto sale de las guías con una ficha por skin.

## Orquestación

Pedido del usuario (19/12/2026): orquesta Opus 5.5 xhigh y ayuda Antigravity Gemini Helium xhigh (`--agent antigravity --model gemini-helium-xhigh`), con el trabajo repartido mitad y mitad y el orquestador validando todo. Un solo worker a la vez, en el árbol actual.

| Lote | Quién | Qué | Mientras tanto |
|---|---|---|---|
| J0 | O | Este plan y los contratos | — |
| J1 | Helium | Cerrar la disposición y tamaño por pack | O investiga y diseña el pack en una carpeta aparte |
| J2 | O | Salto del scroll | Antes de lanzar J3 |
| J3 | Helium | Ventana de opciones rápidas | O hace las skins guía del pack |
| J4 | O | Ahorro con el escritorio tapado | Helium hace J5 |
| J5 | Helium | Resto de skins del pack, desde las guías | — |
| J6 | O | Validación, pack al repo, disposición, documentos y compilación | — |

Mientras Helium compila (J1 y J3), el orquestador no toca archivos que compilan: diseña en `skins/local/` (fuera de git y fuera de la prueba de skins del repo) y renderiza con una copia del ejecutable. En J5 el worker no usa cargo, solo `--skin-check` y `--skin-shot` con su propia copia, así el orquestador puede compilar J4 al mismo tiempo. El pack se mueve a `skins/` en J6.

## Bitácora

| Lote | Resultado |
|---|---|
| J0 | Plan y contratos |
| J1 | Helium xhigh, unos 10 min: `CHECK OK` (225 pruebas), diff limpio y dentro del contrato. Solo moví sus viñetas del CHANGELOG a la lista existente. `7242e88` |
| J2 | Orquestador. La primera teoría (el `FocusScope` en y = 0) era incompleta: la prueba no fallaba. Estaba centrado en el contenido; con 40 skins de más la prueba falla sin el arreglo y pasa con él. `730ddee` |
| J3 | Helium xhigh, unos 25 min: `CHECK OK` y contrato cumplido. Por su cuenta arregló `Widgets::sync`, que al cerrar el widget de arriba de la misma skin destruía la ventana del de abajo y le cambiaba la identidad. Corregí yo dos cosas que no vio: la altura se medía antes de crear las filas de las variables (275 px en vez de 537) y la fila "Restablecer", al aparecer, no agrandaba la ventana. La prueba ahora mide la altura y falla con el orden viejo | `4b94ada` |
| J5 | Helium xhigh, unos 15 min: Clima, Red y el README, a partir de las guías. Sin cargo, solo `--skin-check` y `--skin-shot`. Correctas a la primera; anotó solo cinco detalles visuales para revisar. De esos ajusté tres: el gris `smoke` (más claro, para que los tiempos de Música se lean), la caja para arrastrar (era apenas visible sobre gris) y el margen izquierdo del reloj. Pack en `skins/local` (`dccb054`) |
| J4 | Orquestador, Win32 nuevo. Pruebas puras de `classify` y `under`, y una de `Widgets` que recorre maximizada, pantalla completa, edición, otro monitor y el área de notificación |
| J5b | El usuario vio la maqueta: Red no le hace falta en la disposición y quiere Sistema "con más detalle, más técnico". Lo rehizo el orquestador: dos bloques (CPU y GPU) con el nombre del dispositivo, el uso grande, la curva sobre una grilla tenue y una tabla de rótulos sobre valores; RAM al pie. Sin consumo de CPU: en la PC del usuario Windows no expone el contador `Energy Meter` |
| J6 | Grafito pasa a `skins/grafito` (lo valida `bundled_skins_are_valid` y tiene pestaña propia por `more_packs`). La disposición "Grafito": Reloj y Clima arriba a la izquierda, Sistema y Música arriba a la derecha. El usuario había borrado las disposiciones Vercel y EveryThing UI: no se recrean. `55a6d11` |
