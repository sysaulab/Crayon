# Referencia de la API de Crayon

Globales de Lua disponibles para los scripts que ejecuta Crayon. Los scripts pueden ser archivos `.lua` o `.crayon` (consulta `CRAYONLANG.md`). En macOS, esta referencia también está disponible en **Ayuda > Referencia de la API Lua**.

## El editor y el giro de la página

Cada documento vive en su propia ventana, y cada ventana es una hoja de papel. El frente es el dibujo; el dorso es un editor para el script de esa ventana. ESC gira la página alrededor de su centro vertical con un poco de perspectiva. Al salir del editor pulsando ESC se ejecuta el búfer en una página nueva, así que ves el resultado en el frente.

- Un script pasado en la línea de comandos se ejecuta de inmediato y empieza con el lado del dibujo hacia arriba. El editor conserva su código fuente.
- Sin script, Crayon abre una ventana en el dorso del editor con un pequeño programa de inicio.
- Nuevo Crayon, Nuevo Lua, Abrir… y los documentos de Finder/`open` abren cada uno una ventana nueva; abrir un archivo que ya está abierto enfoca su ventana.
- Solo la ventana enfocada ejecuta Lua, anima, reproduce audio y hace parpadear el cursor. Las ventanas sin foco se congelan en su último fotograma y su audio se detiene; se reanudan al recibir el foco. Los menús creados por scripts siguen a la ventana enfocada. En su lugar, la opción de Ajustes **Seguir ejecutando sin foco** permite que todas las ventanas se ejecuten mientras Crayon es la aplicación activa (la entrada y los menús siguen enfocados).
- **Crayon > Ajustes…** (Cmd+,) abre un panel nativo que se guarda automáticamente: textura del papel, mando, salida de audio, tamaño del texto del editor, comportamiento de las ventanas en segundo plano y volúmenes generales de música y efectos de sonido. Los cambios se aplican de inmediato a todas las ventanas abiertas y se guardan en `~/Library/Application Support/Crayon/preferences.toml`. El papel predeterminado se llama **Papel** en Ajustes, pero se guarda como `subtle`; `--paper` anula la elección guardada durante un inicio.
- Cada ventana tiene su propio editor (números de línea, colores de sintaxis, selección, deshacer/rehacer, cursor) y sus propios ajustes. El editor trabaja con un archivo a la vez; no hay pestañas.
- Guardar/Guardar como afectan a la ventana enfocada. Cerrar ventana ofrece guardar las ediciones de esa ventana y luego la cierra. En macOS la aplicación sigue en ejecución sin ventanas (Dock/Nuevo/Abrir vuelve a abrir una); otras plataformas se cierran con la última ventana. Salir pregunta por cada ventana modificada y se cancela si eliges Cancelar.
- Cuando una ejecución falla, esa ventana vuelve a su editor, la línea de código culpable se resalta y la explicación aparece en un panel de tamaño completo justo debajo de esa línea. Los errores sin línea de origen aparecen en un panel en la parte inferior. Los errores de compilación te dejan en el editor en vez de girar a un dibujo en blanco.
- ESC está reservado para el giro y no se entrega a `key("escape")` de los scripts.

`print` y la salida válida de `help` no se muestran en el editor de la ventana; solo se imprimen en la terminal en lanzamientos desde la línea de comandos. Los errores con línea de origen aparecen debajo de esa línea y todos los demás en un panel inferior. `help` escribe la referencia plana de `.crayon`; los temas de tabla exclusivos de Lua como `menu`, `music`, `text.*` y `window` se informan como errores.

El menú **Insertar** del editor ofrece un selector de color y una paleta X11 con búsqueda (solo macOS), además de fragmentos de lenguaje y de API de dibujo/texto. Los fragmentos siguen el idioma y la configuración regional del script, sustituyen la selección y se deshacen en un solo paso.

## Manual

En macOS, **Ayuda > Manual de Crayon** abre una guía Markdown desplazable en su propia ventana. Presenta la programación, explica el lenguaje `.crayon` con tablas y ejemplos, y construye una escena animada de una casa y una familia. La ventana del manual se puede cerrar con Cmd+W; las ventanas de documento siguen abiertas.

## Versionado de la API y localización


La versión 1 usa los nombres actuales (`floodfill`, `flipon`, `flipoff`, `savepng`, `mousedown`, `mouseclick`) y los botones frontales con nombre del mando (`abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); las antiguas grafías con guion bajo y los nombres de botón de una letra no son alias. Los alias documentados `plot`/`rect`/`fullrect` siguen formando parte de la v1. La versión 2 añade las llamadas `language()` y `cursor()`, los comandos `ellipse`/`fullellipse` (con los alias solo en inglés `oval`/`fulloval`), los argumentos de envolvente `attack`/`release` de `playnote` y la API de imágenes; en la versión 1 esos nombres no están reservados y pueden usarse como identificadores normales.

Un proyecto alojado puede declarar un vocabulario en la tabla `[localization.language]` de `manifest.toml`: palabra canónica -> palabra localizada. Esos alias se aplican a todos los scripts del proyecto, quedan reservados en los nombres de variables y sustituyen el nombre canónico inglés de ese concepto. El campo `locale` del manifiesto es solo metadatos. Los archivos de idioma integrados son las traducciones de la interfaz de la aplicación y la fuente que usa el editor para sugerir vocabulario. Los colores, los nombres de notas y los nombres de cursor siguen en inglés canónico. La ayuda plana de `.crayon` y los errores de la API siguen el vocabulario del proyecto.

Los scripts `.lua` de un proyecto usan la versión de API del manifiesto pero siguen solo en inglés para las palabras de código. Conservan las globales reales, envueltas en un proxy consciente de la versión que informa de los nombres de API eliminados y retiene las llamadas limitadas por versión (como `language()` o `image` antes de la versión 2).

Los idiomas de interfaz integrados son `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja` y `ko`. Los scripts `.crayon` localizados siguen generando Lua canónico, así que las tablas de la API y el comportamiento de Lua no cambian.

Los nombres de variables `.crayon` pueden usar caracteres no ASCII (por ejemplo, cirílico `счёт`). El transpilador los sustituye por nombres internos estables `_cz_…` y restaura la grafía original en los mensajes de error; los nombres ASCII y los scripts `.lua` no cambian.

El idioma de la interfaz de la aplicación sigue el idioma del sistema macOS y se puede seleccionar en Ajustes (**Idioma**) o anular para un inicio con `--locale fr`. Los proyectos nuevos usan el idioma de la aplicación para generar un programa de inicio localizado y los alias de manifiesto correspondientes. Los archivos de idioma están integrados y se pueden ampliar o reemplazar en `~/Library/Application Support/Crayon/locales/*.toml`; consulta [LOCALIZATION.md](LOCALIZATION.md).

## Errores

Los errores de la API se informan con la línea del script, la función, el argumento y lo que se esperaba:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Las opciones son estrictas: los booleanos exigen `true` o `false`, los números exigen un número, y los nombres o valores de opción desconocidos se informan en lugar de ignorarse en silencio.

## Dibujo

Las coordenadas de dibujo y los radios deben ser finitos y estar dentro de ±1e9. Los segmentos y las formas rellenas se recortan al lienzo, así que los valores muy grandes no pueden bloquear la aplicación; simplemente dibujan su parte visible.

- `line(x1, y1, x2, y2[, color])` — línea recta con el lápiz actual.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — arco. 0° está a la derecha, 90° hacia abajo.
- `circle(cx, cy, r[, color])` — contorno de círculo.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — contorno de elipse, con el radio horizontal `rx` y el radio vertical `ry`. `oval` es un alias inglés (API versión 2).
- `rectangle(x, y, w, h[, color])` — contorno de rectángulo.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — contorno de polígono cerrado que pasa por los puntos; los puntos consecutivos se unen y el último conecta de nuevo con el primero. Requiere al menos 3 pares `(x, y)` y un número par de argumentos.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — polígono relleno con la regla par-impar. Rellena tramos sólidos (como `fullrectangle`) en lugar de la tenue brocha de cera, así que las formas grandes quedan opacas y baratas. Necesita al menos 3 pares `(x, y)`. `color` es opcional y acepta cualquier nombre de color o valor hexadecimal; por defecto usa el color del lápiz activo.
- `fullrectangle(x, y, w, h[, color])` — rectángulo sólido.
- `fullcircle(cx, cy, r[, color])` — círculo relleno. `color` es opcional y acepta cualquier nombre de color o valor hexadecimal.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — elipse rellena, con el radio horizontal `rx` y el radio vertical `ry`. `fulloval` es un alias inglés (API versión 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — sector relleno. `color` es opcional y acepta cualquier nombre de color o valor hexadecimal.
- `dot(x, y, color?)` — un punto sólido con la opacidad estándar de Crayon (85 %), usando el ancho del lápiz actual. `color` es opcional.
- `plot(x, y, color?)` — alias de `dot` (se conserva por compatibilidad).
- `blot(x, y[, color])` — una marca tenue de la brocha con el lápiz actual. Repítela para crear tus propios trazos texturizados; `line`, `circle` y `arc` se construyen a partir de secuencias de estas. (Este era el comportamiento antiguo de `plot`.)
- `floodfill(x, y[, color])` — rellena la región contigua.
- `clear([color])` — borra la página actual y, opcionalmente, la rellena con un color.

## Imágenes (API versión 2, solo proyectos alojados)

Las imágenes son archivos locales dentro de un proyecto `.crapp`. Se componen en el lienzo de crayón en el momento de la llamada de dibujo, así que se intercalan con líneas, rellenos y texto en el orden del código; después la textura del papel se multiplica sobre toda la página. Los formatos admitidos son PNG, JPEG, GIF (primer fotograma), BMP y WebP. Las rutas se resuelven respecto a la carpeta del archivo de entrada y luego a la raíz del proyecto, y deben permanecer dentro de la caché de ejecución del proyecto. Una imagen ausente, corrupta, no admitida o demasiado grande dibuja una caja negra opaca con una X roja e informa de un error sin detener el script. La decodificación ocurre en segundo plano: dibujar una imagen aún no lista es transparente, y la imagen aparece la próxima vez que el script la dibuje. El sello predeterminado es ligeramente translúcido, con un sangrado alfa de un píxel, para que el trabajo de crayón subyacente siga siendo apenas visible; `stamp` lo sustituye.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — la global plana de `.crayon` y Lua. `w` o `h` pueden ser `nil`: un `nil` conserva la proporción, ambos `nil` usan el tamaño natural.
- `image.load(path)` — devuelve un identificador entero, deduplicado por ruta resuelta. Nunca bloquea; una ruta incorrecta se convierte en una entrada `"error"`.
- `image.status(id_or_path)` — devuelve `"loading"`, `"ready"` o `"error"`.
- `image.size(id)` — ancho y alto naturales, o `nil, nil` hasta que esté lista.
- `image.draw(id, x, y, opts?)` — opciones: `w`, `h`, `sx`, `sy`, `sw`, `sh`, `rotation` (grados, sentido horario), `ox`/`oy` (pivote normalizado, por defecto 0.5), `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multiplica RGB) y `stamp` (0..1).
- `image.draw_rect(id, x, y, w, h)` — rectángulo de destino explícito.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — subrectángulo de origen; el destino usa por defecto el tamaño del origen.
- `image.unload(id)` y `image.clear_cache()` — liberan los datos decodificados. Los píxeles ya estampados en la página actual permanecen hasta que se borre la página o el script vuelva a dibujar.
- La API de imágenes no está disponible para scripts sueltos ni para proyectos de versión 1 de la API.

## Lápiz

- `pen(color)` o `pen(color, radius)` — fija el color (y el ancho opcional 1..24).
- `thickness(n)` — fija el radio de la brocha.
- Colores: dondequiera que se acepte un color — `pen`, `dot`, `fullcircle`, `fullarc`, `fullpolygon` — usa cualquier nombre de color X11, por ejemplo `red`, `skyblue`, `light goldenrod yellow`, `gray42`, o notación hexadecimal `#f00` / `#FF0000` (3 o 6 dígitos, sin distinguir mayúsculas y minúsculas). La búsqueda no distingue mayúsculas de minúsculas e ignora espacios, guiones y guiones bajos. La tabla completa está en `assets/x11-colors.txt` (la única fuente de verdad); define `CRAYON_COLORS=/path/to/file` para usar una tabla alternativa con el mismo formato `R G B name`. En archivos `.crayon`, escribe entre comillas los nombres de varias palabras: `pen "light goldenrod yellow"`. Los nombres desconocidos y el hexadecimal mal formado lanzan un error de Lua con la ubicación del script y una breve pista.

## Texto

El texto usa la fuente variable integrada **Noto Sans Mono**. Las coordenadas son la esquina superior izquierda de la caja de línea (como `rectangle`), y el cursor de terminal empieza en `(16, 16)`. Una sola llamada de texto acepta como máximo 10 000 caracteres; las cadenas más largas lanzan un error en vez de bloquear el bucle de eventos.

- `drawtext(text, attributes?, color?)` — impresión estilo terminal: dibuja en el cursor y pasa a la línea siguiente (como `println`). Por defecto usa el color del lápiz activo. Con dos argumentos, una tabla o una palabra clave de estilo reconocida se trata como atributos; cualquier otra cosa se trata como un color.
- `text.print(text, opts?)` — dibuja en el cursor y avanza horizontalmente. Los saltos de línea incrustados avanzan a la línea siguiente.
- `text.println(text?, opts?)` — imprime (por defecto `""`) y luego pasa a la línea siguiente en el margen izquierdo actual.
- `text.draw(text, x, y, opts?)` — dibuja en coordenadas explícitas sin mover el cursor. Los saltos de línea avanzan hacia abajo.
- `text.at(x, y)` — mueve el cursor y fija el margen izquierdo para las líneas siguientes.
- `text.newline(n?)` — baja `n` líneas (por defecto `1`) y vuelve al margen.
- `text.pos()` — devuelve `x, y` del cursor.
- `text.attributes(opts)` — combina valores predeterminados persistentes, incluido `color`.
- `text.reset()` — restaura los atributos y el color predeterminados y reinicia el cursor.
- `text.measure(text, opts?)` — devuelve `width, height` en píxeles.

Tabla de opciones:

```lua
{
  size = 18,             -- 6..256 pixels
  weight = 400,          -- variable 'wght' axis, 100..900
  width = 100,           -- variable 'wdth' axis, 62.5..100
  italic = false,        -- synthetic oblique
  underline = false,
  line_height = 1.25,    -- 0.5..4.0
  letter_spacing = 0,    -- -10..50 pixels
  color = "red",         -- optional persistent/explicit override
}
```

Cadenas de palabras clave de estilo: `bold`, `italic`, `thin`, `light`, `regular`/`normal`, `medium`, `semibold`, `heavy`, `black` (peso 900), `condensed`, `expanded`, `underline`. Varias se pueden combinar en una sola cadena, por ejemplo `"bold italic"`. Como `black` es una palabra clave de estilo, escribe `#000000` cuando quieras decir el color en un `drawtext` de dos argumentos que de otro modo sería ambiguo. El alias localizado de ese peso, `negra`, sigue la misma regla.

Prioridad de color: un `color` de la tabla de opciones, luego un color posicional explícito, luego un `text.attributes{ color = ... }` persistente y, por último, el color del lápiz activo.

`clear()` reinicia el cursor al margen pero conserva los atributos de texto; `canvas.reset()` y `text.reset()` restauran los valores predeterminados.

## Páginas (libro animado)

- `flipon(fps)` — activa el modo de libro animado con doble búfer.
- `flip()` — intercambia los búferes y cede hasta el siguiente fotograma.
- `flipoff()` — desactiva el modo de libro animado.

## Tiempo y temporizadores (API versión 2)

- `time()` — segundos de tiempo activo desde el inicio de esta ejecución. El reloj se detiene cuando la ventana está en pausa o sin foco (salvo que las ventanas en segundo plano estén activadas), así que nunca salta tras una pausa.
- `wait(seconds)` — suspende el script en ejecución durante esos segundos de tiempo activo. `wait(0)` reanuda en la siguiente vuelta. Solo el script en ejecución puede esperar; las funciones de menú y de temporizador no.
- `timers.after(delay, fn)` — ejecuta `fn` una vez tras `delay` segundos activos. Devuelve un id de temporizador.
- `timers.every(interval, fn[, options])` — ejecuta `fn` cada `interval` segundos activos. Devuelve un id. `options.immediate` lo dispara de inmediato; `options.count` se detiene tras ese número de ejecuciones.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — controlan un temporizador; cada uno devuelve `true` si el id seguía activo.
- `timers.remaining(id)` — segundos activos hasta el próximo disparo, o `nil`.
- `timers.clear()` — cancela todos los temporizadores.

Las funciones de temporizador se ejecutan entre fotogramas en el estado Lua principal, como las de menú: pueden dibujar y cambiar temporizadores, pero no llamar a `wait()`. Un proyecto en pausa no dispara callbacks atrasados en ráfaga. `timers.*` solo existe en Lua, porque `.crayon` no tiene sintaxis de objetos.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Lienzo

- `canvas.speed(n)` — ritmo 0..10 (0 instantáneo, predeterminado 6).
- `canvas.reset(w, h)` — redimensiona y borra todas las páginas. Cada dimensión debe estar en `1..4096`; los valores mayores lanzan un error en vez de reservar un lienzo sin límite.
- `canvas.w()`, `canvas.h()` — tamaño actual.

## Entrada

- `key(name)` — verdadero mientras está pulsada.
- `keydown(name)` — verdadero en el paso en que se pulsa.
- `keyup(name)` — verdadero en el paso en que se suelta.
- `mouse()` — devuelve `x, y` en coordenadas del lienzo.
- `mouse.window()` — devuelve `x, y` en píxeles de la ventana.
- `mousedown(btn)` — verdadero mientras está pulsado (`left`, `right`, `middle`).
- `mouseclick(btn)` — verdadero en el paso en que se hace clic.
- `cursor(name)` — elige el puntero del ratón (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`, `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()` restaura `default`; `none` lo oculta. **Requiere API version 2.**

Nombres de teclas: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC está reservado para girar la página y no se entrega a los scripts.

## Ventana y pantalla

- `window.width()`, `window.height()` — área cliente en **píxeles físicos**.
- `window.scale()` — factor de escala DPI (por ejemplo `2.0` en una pantalla Retina).
- `window.focused()` — verdadero mientras la ventana de dibujo tiene el foco del teclado.
- `screen.width()`, `screen.height()` — tamaño del monitor principal en **puntos lógicos**.
- `canvas.w()`, `canvas.h()` — resolución del lienzo en píxeles; puede diferir del tamaño de la ventana porque el lienzo se escala para ajustarse.

## Ajustes

Cada script tiene un archivo TOML persistente en `~/Library/Application Support/Crayon/settings/<hash>.toml`, donde el hash se deriva de la ruta normalizada del script. El script sin título/del editor usa el contexto `<console>`. Mover o renombrar un script inicia un archivo de ajustes nuevo.

- `setting()` — devuelve un arreglo ordenado de claves de nivel superior.
- `setting(key)` — devuelve el valor, o `nil` si falta la clave.
- `setting(key, value)` — guarda el valor; pasar `nil` elimina la clave.

Los valores pueden ser booleanos, números finitos, cadenas y tablas anidadas (mapas o arreglos de 1..n). Las funciones, los userdata, los hilos, las tablas cíclicas y NaN/Infinity se rechazan con un error.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` es una función global plana, así que también funciona en `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

El archivo de ajustes es TOML editable por el usuario. Un archivo mal formado se informa al inicio y el script empieza con ajustes vacíos; al escribir un ajuste se reescribe el archivo en forma TOML normalizada (los comentarios no se conservan).

### Preferencias de la aplicación (macOS)

**Crayon > Ajustes…** (Cmd+,) abre un panel nativo que guarda en cada cambio, sin botones Aceptar/Cancelar. Las preferencias son de toda la aplicación (no por script) y viven en `~/Library/Application Support/Crayon/preferences.toml`:

- **Papel** selecciona la textura predeterminada. Internamente y en la línea de comandos, el valor claro predeterminado sigue siendo `subtle`; **Pergamino** es `parchment` y **Blanco liso** es `none`. Un flag `--paper` explícito anula el valor guardado solo para ese inicio.
- **Mando** elige **Cualquier mando** (el primer mando conectado) o un modelo concreto. Si no está disponible, Crayon usa el primer mando conectado.
- **Salida de audio** elige el dispositivo predeterminado del sistema o uno con nombre. Un dispositivo ausente recurre al predeterminado con un mensaje; la música en reproducción se reinicia en el nuevo dispositivo.
- **Tamaño del texto** escala todos los editores (Pequeño, Mediano, Grande).
- **Seguir ejecutando sin foco** mantiene todas las ventanas en ejecución mientras Crayon es la aplicación activa. Desactivada, solo se ejecuta la ventana enfocada y el audio sin foco se detiene.
- **Música** y **Efectos de sonido** son volúmenes generales (0–100 %) multiplicados por los volúmenes `music.volume`/`sound` de cada script.

Los cambios se aplican de inmediato a todas las ventanas abiertas y las ventanas nuevas los heredan.

## Idioma

- `language()` — devuelve el código de idioma de la interfaz (`"en"`, `"fr"`, `"de"`, …) elegido en Ajustes o con `--locale`, no el idioma del sistema operativo ni el vocabulario del manifiesto del proyecto. **Requiere API version 2.**

## Menú (solo Lua)

Los menús del script viven en el lado de **ejecución** de la página: la barra del editor muestra Archivo y Ayuda, y al pasar al dibujo se sustituyen por los menús del script (el menú de la aplicación Crayon sigue disponible). Al volver al editor se restauran Archivo y Ayuda.

`menu` construye menús nativos. Intencionadamente **no** forma parte de `.crayon`: ese lenguaje no tiene objetos ni acceso a miembros. Los menús pertenecen al script en ejecución; en macOS el menú estándar de la aplicación (Acerca de/Ocultar/Salir, incluido Cmd+Q) se mantiene junto a los menús del script. La barra de menús se crea de forma perezosa en el primer `menu.add`, así que los scripts que nunca usan la API conservan el menú predeterminado de la plataforma.

Los constructores devuelven **identificadores** enteros. Pasa esos identificadores de vuelta para cambiar o quitar entradas.

- `menu.add(title)` — añade un menú de nivel superior; devuelve un identificador.
- `menu.add(title, items)` — igual, y luego añade cada entrada del arreglo `items`.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — añade un menú anidado bajo un identificador de menú.
- `menu.item(parent, label, opts?)` — añade un elemento a un identificador de menú.
- `menu.separator(parent)` — añade un separador.
- `menu.remove(handle)` — quita una entrada. Quitar un menú también quita sus descendientes y descarta sus callbacks de Lua.
- `menu.clear()` — quita todos los menús y elementos creados por scripts.
- `menu.set_enabled(handle, enabled)` — habilita o deshabilita un menú o elemento.
- `menu.set_checked(handle, checked)` — fija el estado de un elemento de verificación.
- `menu.set_label(handle, text)` — cambia la etiqueta de un menú o elemento.

La tabla `opts` de `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

Un arreglo `items` puede contener:

- una cadena: una etiqueta de elemento (`"-"` o `"---"` añade un separador),
- una tabla con `label` (o `text`, o `[1]`) más cualquier campo de `opts`,
- una tabla con `separator = true`.

Los elementos de verificación se alternan de forma nativa al hacer clic; el callback puede llamar a `menu.set_checked(handle, value)` para guardar el estado explícitamente:

```lua
local tools = menu.add("Tools")
local grid = false
local grid_item
grid_item = menu.item(tools, "Show grid", {
  checked = grid,
  on_click = function()
    grid = not grid
    menu.set_checked(grid_item, grid)
  end,
})
menu.separator(tools)
menu.item(tools, "Clear", { on_click = function() clear() end })
```

Los aceleradores usan la sintaxis de `muda`: primero los modificadores y luego una tecla, por ejemplo `Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` es Command en macOS y Control en el resto). Una sintaxis inválida lanza un error de Lua. La activación de aceleradores es nativa en macOS; en Windows depende de que el bucle de mensajes de la aplicación traduzca los aceleradores, cosa que winit no hace actualmente, así que trata la cadena allí como una pista de atajo mostrada.

Los callbacks se ejecutan desde el bucle principal, fuera del renderizado y fuera del seguimiento nativo de menús, así que pueden dibujar, cambiar el lienzo o añadir/quitar menús (incluida su propia entrada). `canvas.reset(w, h)` también llama a `menu.clear()`, ya que inicia una escena nueva.

En Linux/BSD, Crayon compila `muda` sin GTK; las llamadas a menús se aceptan pero no tienen efecto visible.

## Rutas de archivos

Cinco llamadas aceptan una ruta de archivo: `savepng(path)`, `music.load(path)`, `sound.load(path)`, `playmusic(path)` y la forma de ruta de `playsound(id or path)`. Una ruta absoluta se usa tal cual. Una ruta relativa se resuelve respecto al directorio del script en ejecución —la carpeta que contiene el archivo del script—, no respecto al directorio de trabajo actual de Crayon. La unión es puramente léxica: Crayon no expande `~`, no normaliza `..`, no comprueba que el archivo exista ni restringe el acceso a una jaula de seguridad.

Existe un directorio de script siempre que el script tenga un archivo: uno pasado en la línea de comandos, abierto desde el Finder o con `open`, o abierto o guardado en el editor. Crayon canonicaliza la ruta del script cuando puede (si no, conserva la ruta tal como se escribió), así que un script con enlace simbólico se resuelve desde la carpeta del archivo real. Un documento sin título y la entrada estándar (stdin) no tienen archivo de script, así que las rutas relativas se quedan como están y el sistema operativo las resuelve respecto al directorio de trabajo del proceso, que depende de cómo se lanzó Crayon (un lanzamiento desde el Finder o el Dock suele usar `/`). Guardar como da una ruta al búfer sin título, así que las ejecuciones posteriores se resuelven junto al archivo guardado. El archivo de ajustes por script en `~/Library/Application Support/Crayon/settings/<hash>.toml` no tiene relación con la resolución de rutas y no cambia.

Los scripts `.crayon` no tienen `io`, `os`, `package`, `load`, `loadfile`, `dofile` ni `require`; `savepng`, `playmusic` y `playsound` son su único acceso al sistema de archivos, y siguen las reglas anteriores. Los scripts `.lua` tienen las variables globales reales. `dofile` y `loadfile` están envueltos para resolver los nombres relativos como las cinco llamadas anteriores. `package.path` lleva como prefijo `<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, así que `require` busca junto al script antes de recurrir a `./?.lua` relativo al directorio actual y a las rutas del sistema; `package.cpath` no se modifica. Las demás funciones básicas — `io.open`, `io.lines`, `os.remove`, `os.rename` y el resto de `io` y `os` — no se ajustan y siguen siendo relativas al directorio de trabajo del proceso.

Por ejemplo, `music.load("sounds/theme.mid")` en `/Users/me/art/game.lua` abre `/Users/me/art/sounds/theme.mid`; la misma llamada desde un búfer sin título o la entrada estándar abre `sounds/theme.mid` respecto al directorio de trabajo del proceso. Usa una ruta absoluta cuando el resultado no deba depender de cómo se lanzó el script.

## Música (MIDI mediante SoundFont)

- `music.load(path)` — carga una canción `.mid`. Las rutas relativas se resuelven junto al script; consulta la sección Rutas de archivos.
- `music.play()` — inicia la reproducción.
- `music.pause()` — pausa la reproducción.
- `music.stop()` — detiene la reproducción.
- `music.loop(enabled)` — activa o desactiva la repetición.
- `music.tempo(n)` — fija el multiplicador de tempo.
- `music.volume(v)` — fija el volumen de `0` a `2` (por defecto `0.7`); los valores fuera de ese rango se limitan. El volumen musical maestro de Ajustes escala el resultado.
- `music.playing()` — verdadero mientras se reproduce.

La música se pausa automáticamente cuando la ventana pierde el foco (con «Seguir ejecutando sin foco» desactivado) o cuando Crayon se desactiva, y se reanuda desde la misma posición al recuperar el foco. Un `music.pause()` explícito sigue en pausa. Con esa preferencia desactivada, al pasar el foco entre dos ventanas de documento se sigue deteniendo el audio de la ventana anterior en lugar de reanudarlo, y los efectos de sonido se detienen siempre que la música se pausa de esta forma. Si no se puede abrir ningún dispositivo de salida de audio, `music.load` y `music.play` siguen teniendo éxito en silencio; `music.playing()` permanece entonces en falso.

## Sonido (muestras y voces)

- `sound.load(path)` — carga un sonido; devuelve un id. Las rutas relativas se resuelven junto al script; consulta la sección Rutas de archivos.
- `sound.play(id, opts?)` — reproduce una vez. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — inicia una voz; devuelve el id de la voz. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — ajusta la relación de tono de una voz en ejecución.
- `sound.volume(voice_id, vol)` — ajusta el volumen de una voz en ejecución.
- `sound.stop(voice_id?)` — detiene una voz, o todas si se omite.

## Comodidades (para niños)

- `playmusic(path)` — carga y reproduce un archivo de música. Las rutas relativas se resuelven junto al script; consulta la sección Rutas de archivos.
- `playsound(id or path)` — reproduce un id de sonido o carga y reproduce un archivo. Cuando se da una ruta, se resuelve junto al script; consulta la sección Rutas de archivos.
- `playnote(note, duration?, volume?, attack?, release?)` — reproduce una nota (número en Hz o nombre como "C4"); duración predeterminada 0,3 s, volumen predeterminado 1,0 (0–1). La API versión 2 añade los tiempos de envolvente opcionales `attack` y `release` en segundos: la nota aparece durante `attack` y se desvanece durante los últimos `release` segundos, manteniendo el volumen completo entre ambos. `attack` vale 0,01 s por defecto y `release` el resto de la nota. Pasar cualquiera de ellos en la versión 1 es un error.

## Mando

- `gp(name)` — verdadero mientras está pulsado. Botones: `abutton`, `bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — verdadero en el paso en que se pulsa.
- `gpup(name)` — verdadero en el paso en que se suelta.
- `gpaxis(name)` — valor del eje en -1..1. Ejes: `leftx`, `lefty`, `rightx`, `righty`, `lt`, `rt`.
- `gpconnected()` — verdadero cuando hay un mando conectado.

Los gatillos pueden llegar como botones (`lt`/`rt`) o como ejes según el control y la plataforma; comprobar ambos es la opción portátil.

## Salida

- `savepng(path)` — guarda la página actual como PNG. Captura el búfer que se está dibujando activamente; llama después de componer una página y antes de `flip()`. Las rutas relativas se resuelven junto al script; consulta la sección Rutas de archivos.
- `fps(n)` — fija la velocidad de fotogramas del libro animado.
- `help(topic)` — muestra la ayuda. Solo imprime temas planos de `.crayon`; los lanzamientos desde la línea de comandos escriben en la terminal, mientras que la ventana no muestra la salida normal. Los temas exclusivos de Lua (`menu`, `music`, `sound`, `window`, `text`, `reset`) se informan como errores.
