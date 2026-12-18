# Manual de Crayon

**Crayon** es un programa de dibujo para quienes quieren hacer imágenes *y* hacer que se muevan. Dibujas escribiendo un **programa**: una lista de instrucciones que Crayon sigue de arriba abajo.

Este manual empieza con lo básico y termina con una pequeña escena animada: una casa, el sol y una familia que te saluda.

Pulsa **ESC** para girar la página y ver tu dibujo. Pulsa **ESC** otra vez para volver al editor.

---

## 1. Un programa es una lista de instrucciones

Un programa es como una receta. Cada línea le dice a Crayon que haga una cosa. El orden importa: si dibujas el sol después del cielo, el sol aparece encima.

Prueba esto en el editor y luego pulsa ESC:

```crayon
-- version 1
-- translate clear limpiar
-- translate fullcircle círculolleno
-- translate pen lápiz

limpiar skyblue
lápiz yellow
círculolleno 800 300 100
```

`limpiar` llena la página. `lápiz` elige un color. `círculolleno` dibuja un círculo relleno.

## 2. Formas

Crayon tiene comandos de dibujo sencillos. Casi todos usan coordenadas en píxeles. El lienzo mide **1600 píxeles de ancho** y **1200 píxeles de alto**. La esquina superior izquierda es `0 0`; la x crece hacia la derecha y la y hacia abajo.

| Comando | Qué dibuja |
|---|---|
| `línea x1 y1 x2 y2` | Una línea recta |
| `círculo cx cy r` | El contorno de un círculo |
| `círculolleno cx cy r` | Un círculo relleno |
| `elipse cx cy rx ry` | El contorno de una elipse (versión 2) |
| `elipsellena cx cy rx ry` | Una elipse rellena (versión 2) |
| `rectángulo x y w h` | El contorno de un rectángulo |
| `rectángulolleno x y w h` | Un rectángulo relleno |
| `polígono x1 y1 x2 y2 ...` | Un contorno cerrado |
| `polígonolleno x1 y1 x2 y2 ...` | Una forma rellena |
| `punto x y` | Un punto sólido |
| `mancha x y` | Un punto tenue |

Aquí tienes una casa sencilla:

```crayon
-- version 1
-- translate fullpolygon polígonolleno
-- translate fullrectangle rectángulolleno
-- translate pen lápiz

lápiz brown
rectángulolleno 550 600 400 300
lápiz red
polígonolleno 520 600 750 420 980 600
lápiz black
rectángulolleno 700 760 100 140
lápiz lightyellow
rectángulolleno 590 670 80 80
rectángulolleno 830 670 80 80
```

## 3. Colores

Usa nombres de colores X11 como `red`, `skyblue`, `lightyellow` o `light goldenrod yellow`. Los nombres de varias palabras necesitan comillas. También puedes usar colores hexadecimales: `#f00` es rojo y `#FF0000` es el mismo rojo.

```crayon
-- version 1
-- translate fullcircle círculolleno
-- translate line línea
-- translate pen lápiz

lápiz "light goldenrod yellow"
línea 100 100 500 500
lápiz #2a9d8f
círculolleno 800 600 120
```

## 4. Variables y matemáticas

Una **variable** guarda un valor para usarlo más tarde. Así las imágenes son más fáciles de cambiar. Los nombres de variables también pueden ser en español, como `centro_x` o `radio`; Crayon los muestra tal cual en los errores.

```crayon
-- version 1
-- translate fullcircle círculolleno
-- translate pen lápiz

centro_x = 800
centro_y = 600
radio = 120
lápiz orange
círculolleno centro_x centro_y radio
```

Puedes hacer cálculos con `+`, `-`, `*` y `/`:

```crayon
-- version 1
-- translate line línea
-- translate pen lápiz

left = 300
right = left + 500
lápiz blue
línea left 900 right 900
```

## 5. Tomar decisiones

`si` ejecuta algunas líneas solo cuando algo es verdadero. `sino` ejecuta otras líneas en caso contrario. `fin` cierra el `si`.

```crayon
-- version 1
-- translate drawtext dibujartexto
-- translate else sino
-- translate end fin
-- translate if si
-- translate pen lápiz
-- translate then entonces

score = 7
si score > 5 entonces
  lápiz green
  dibujartexto "¡Bien hecho!"
sino
  lápiz red
  dibujartexto "Inténtalo otra vez"
fin
```

## 6. Repetir cosas

Un `bucle` repite las líneas de dentro hasta que algo lo detiene. `romper` sale del bucle. `fin` cierra el bucle.

```crayon
-- version 1
-- translate break romper
-- translate end fin
-- translate fullcircle círculolleno
-- translate if si
-- translate loop bucle
-- translate pen lápiz
-- translate then entonces

lápiz blue
x = 100
bucle
  círculolleno x 300 20
  x = x + 60
  si x > 1000 entonces
    romper
  fin
fin
```

## 7. Animación con girar

Crayon puede mostrar fotogramas como un libro animado. `animación` inicia la animación. Cada vez que llamas a `girar`, Crayon muestra el dibujo actual y espera al siguiente fotograma. `pararanimación` la detiene.

```crayon
-- version 1
-- translate break romper
-- translate clear limpiar
-- translate end fin
-- translate flip girar
-- translate flipoff pararanimación
-- translate flipon animación
-- translate fullcircle círculolleno
-- translate if si
-- translate loop bucle
-- translate pen lápiz
-- translate then entonces

animación 30
frame = 0
bucle
  limpiar skyblue
  lápiz yellow
  círculolleno 200 + frame * 8 300 80
  frame = frame + 1
  si frame > 100 entonces
    romper
  fin
  girar
fin
pararanimación
```

El número que sigue a `animación` es la velocidad: 30 fotogramas por segundo.

## 8. Una escena completa: casa, sol y familia

Ahora vamos a juntarlo todo. Este programa dibuja una casa, un sol y tres personas. El sol se mueve por el cielo y las personas saludan.

```crayon
-- version 1
-- translate clear limpiar
-- translate else sino
-- translate end fin
-- translate flip girar
-- translate flipon animación
-- translate fullcircle círculolleno
-- translate fullpolygon polígonolleno
-- translate fullrectangle rectángulolleno
-- translate if si
-- translate line línea
-- translate loop bucle
-- translate pen lápiz
-- translate then entonces

animación 30
frame = 0
sunx = 250

bucle
  limpiar skyblue

  -- sol y rayos
  lápiz yellow
  círculolleno sunx 240 90
  línea sunx - 140 240 sunx - 100 240
  línea sunx + 100 240 sunx + 140 240
  línea sunx 100 sunx 140
  línea sunx 340 sunx 380
  línea sunx - 100 140 sunx - 70 170
  línea sunx + 100 140 sunx + 70 170
  línea sunx - 100 340 sunx - 70 310
  línea sunx + 100 340 sunx + 70 310

  -- suelo
  lápiz green
  rectángulolleno 0 900 1600 300

  -- casa
  lápiz brown
  rectángulolleno 550 600 400 300
  lápiz red
  polígonolleno 520 600 750 420 980 600
  lápiz black
  rectángulolleno 700 760 100 140
  lápiz lightyellow
  rectángulolleno 590 670 80 80
  rectángulolleno 830 670 80 80

  -- personas
  wave = frame % 20

  lápiz black
  círculolleno 1120 760 35
  línea 1120 795 1120 910
  línea 1120 910 1090 990
  línea 1120 910 1150 990

  círculolleno 1320 740 35
  línea 1320 775 1320 900
  línea 1320 900 1290 980
  línea 1320 900 1350 980

  círculolleno 1220 850 25
  línea 1220 875 1220 960
  línea 1220 960 1200 1010
  línea 1220 960 1240 1010

  -- brazos saludando
  si wave < 10 entonces
    línea 1120 830 1070 780
    línea 1120 830 1170 830
    línea 1320 810 1270 760
    línea 1320 810 1370 810
    línea 1220 900 1190 860
    línea 1220 900 1250 870
  sino
    línea 1120 830 1070 830
    línea 1120 830 1170 780
    línea 1320 810 1270 810
    línea 1320 810 1370 760
    línea 1220 900 1190 870
    línea 1220 900 1250 860
  fin

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  girar
fin
```

El sol se mueve porque `sunx` cambia en cada fotograma. Los brazos cambian porque `wave` alterna entre dos poses. El `bucle` sigue dibujando fotogramas nuevos y `girar` los muestra.

## 9. Texto

`dibujartexto` escribe texto en el cursor y pasa a la línea siguiente:

```crayon
-- version 1
-- translate drawtext dibujartexto
-- translate pen lápiz

lápiz black
dibujartexto "¡Hola!"
dibujartexto "Crayon también sabe escribir."
```

Los estilos de texto son palabras como `negrita`, `itálica`, `subrayado`, `fina`, `regular`, `seminegrita`, `extranegrita`, `negra`, `condensada` y `expandida`.

```crayon
-- version 1
-- translate bold negrita
-- translate drawtext dibujartexto
-- translate italic itálica

dibujartexto "Una gran noticia" negrita
dibujartexto "Una nota tranquila" itálica
```

## 10. Cuando algo sale mal

Crayon te indica el archivo y la línea cuando un programa tiene un error, y vuelve al editor con esa línea resaltada.

Errores comunes:

| Error | Qué hacer |
|---|---|
| `lápiz blurple` | Usa un nombre de color X11 real o un color hexadecimal |
| `línea 10 20` | `línea` necesita cuatro números |
| `círculo` | `círculo` necesita tres números |
| Falta un `fin` | Cierra cada `bucle` y cada `si` |

El comando `ayuda` muestra la lista de comandos. Dentro del editor, `ayuda("círculo")` muestra los detalles de un comando.

## 11. Adónde ir después

Prueba a cambiar los colores, el tamaño de la casa o la velocidad del sol. Añade más personas, estrellas o nubes. Cuando te sientas cómodo, también puedes escribir scripts `.lua`, que tienen disponible todo el lenguaje Lua.

**¡Que te diviertas dibujando!**
