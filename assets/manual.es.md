# Manual de Crayon

**Crayon** es un programa de dibujo para quienes quieren hacer imágenes *y* hacer que se muevan. Dibujas escribiendo un **programa**: una lista de instrucciones que Crayon sigue de arriba abajo.

Este manual empieza con lo básico y termina con una pequeña escena animada: una casa, el sol y una familia que te saluda.

Pulsa **ESC** para girar la página y ver tu dibujo. Pulsa **ESC** otra vez para volver al editor.

---

## 1. Un programa es una lista de instrucciones

Un programa es como una receta. Cada línea le dice a Crayon que haga una cosa. El orden importa: si dibujas el sol después del cielo, el sol aparece encima.

Prueba esto en el editor y luego pulsa ESC:

```crayon

clear skyblue
pen yellow
fullcircle 800 300 100
```

`limpiar` llena la página. `lápiz` elige un color. `círculolleno` dibuja un círculo relleno.

## 2. Formas

Crayon tiene comandos de dibujo sencillos. Casi todos usan coordenadas en píxeles. El lienzo mide **1600 píxeles de ancho** y **1200 píxeles de alto**. La esquina superior izquierda es `0 0`; la x crece hacia la derecha y la y hacia abajo.

| Comando | Qué dibuja |
|---|---|
| `línea x1 y1 x2 y2` | Una línea recta |
| `círculo cx cy r` | El contorno de un círculo |
| `círculolleno cx cy r` | Un círculo relleno |
| `elipse cx cy rx ry` | El contorno de una elipse (requiere un proyecto con la versión 2 de la API) |
| `elipsellena cx cy rx ry` | Una elipse rellena (requiere un proyecto con la versión 2 de la API) |
| `rectángulo x y w h` | El contorno de un rectángulo |
| `rectángulolleno x y w h` | Un rectángulo relleno |
| `polígono x1 y1 x2 y2 ...` | Un contorno cerrado |
| `polígonolleno x1 y1 x2 y2 ...` | Una forma rellena |
| `punto x y` | Un punto sólido |
| `mancha x y` | Un punto tenue |

Aquí tienes una casa sencilla:

```crayon

pen brown
fullrectangle 550 600 400 300
pen red
fullpolygon 520 600 750 420 980 600
pen black
fullrectangle 700 760 100 140
pen lightyellow
fullrectangle 590 670 80 80
fullrectangle 830 670 80 80
```

## 3. Colores

Usa nombres de colores X11 como `red`, `skyblue`, `lightyellow` o `light goldenrod yellow`. Los nombres de varias palabras necesitan comillas. También puedes usar colores hexadecimales: `#f00` es rojo y `#FF0000` es el mismo rojo.

```crayon

pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variables y matemáticas

Una **variable** guarda un valor para usarlo más tarde. Así las imágenes son más fáciles de cambiar. Los nombres de variables también pueden ser en español, como `centro_x` o `radio`; Crayon los muestra tal cual en los errores.

```crayon

centro_x = 800
centro_y = 600
radio = 120
pen orange
fullcircle centro_x centro_y radio
```

Puedes hacer cálculos con `+`, `-`, `*` y `/`:

```crayon

left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Tomar decisiones

`si` ejecuta algunas líneas solo cuando algo es verdadero. `sino` ejecuta otras líneas en caso contrario. `fin` cierra el `si`.

```crayon

score = 7
if score > 5 then
  pen green
  drawtext "¡Bien hecho!"
else
  pen red
  drawtext "Inténtalo otra vez"
end
```

## 6. Repetir cosas

Un `bucle` repite las líneas de dentro hasta que algo lo detiene. `romper` sale del bucle. `fin` cierra el bucle.

```crayon

pen blue
x = 100
loop
  fullcircle x 300 20
  x = x + 60
  if x > 1000 then
    break
  end
end
```

## 7. Animación con girar

Crayon puede mostrar fotogramas como un libro animado. `animación` inicia la animación. Cada vez que llamas a `girar`, Crayon muestra el dibujo actual y espera al siguiente fotograma. `pararanimación` la detiene.

```crayon

flipon 30
frame = 0
loop
  clear skyblue
  pen yellow
  fullcircle 200 + frame * 8 300 80
  frame = frame + 1
  if frame > 100 then
    break
  end
  flip
end
flipoff
```

El número que sigue a `animación` es la velocidad: 30 fotogramas por segundo.

## 8. Una escena completa: casa, sol y familia

Ahora vamos a juntarlo todo. Este programa dibuja una casa, un sol y tres personas. El sol se mueve por el cielo y las personas saludan.

```crayon

flipon 30
frame = 0
sunx = 250

loop
  clear skyblue

  -- sol y rayos
  pen yellow
  fullcircle sunx 240 90
  line sunx - 140 240 sunx - 100 240
  line sunx + 100 240 sunx + 140 240
  line sunx 100 sunx 140
  line sunx 340 sunx 380
  line sunx - 100 140 sunx - 70 170
  line sunx + 100 140 sunx + 70 170
  line sunx - 100 340 sunx - 70 310
  line sunx + 100 340 sunx + 70 310

  -- suelo
  pen green
  fullrectangle 0 900 1600 300

  -- casa
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- personas
  wave = frame % 20

  pen black
  fullcircle 1120 760 35
  line 1120 795 1120 910
  line 1120 910 1090 990
  line 1120 910 1150 990

  fullcircle 1320 740 35
  line 1320 775 1320 900
  line 1320 900 1290 980
  line 1320 900 1350 980

  fullcircle 1220 850 25
  line 1220 875 1220 960
  line 1220 960 1200 1010
  line 1220 960 1240 1010

  -- brazos saludando
  if wave < 10 then
    line 1120 830 1070 780
    line 1120 830 1170 830
    line 1320 810 1270 760
    line 1320 810 1370 810
    line 1220 900 1190 860
    line 1220 900 1250 870
  else
    line 1120 830 1070 830
    line 1120 830 1170 780
    line 1320 810 1270 810
    line 1320 810 1370 760
    line 1220 900 1190 870
    line 1220 900 1250 860
  end

  frame = frame + 1
  sunx = 250 + (frame * 6) % 1100
  flip
end
```

El sol se mueve porque `sunx` cambia en cada fotograma. Los brazos cambian porque `wave` alterna entre dos poses. El `bucle` sigue dibujando fotogramas nuevos y `girar` los muestra.

## 9. Texto

`dibujartexto` escribe texto en el cursor y pasa a la línea siguiente:

```crayon

pen black
drawtext "¡Hola!"
drawtext "Crayon también sabe escribir."
```

Los estilos de texto son palabras como `negrita`, `itálica`, `subrayado`, `fina`, `regular`, `seminegrita`, `extranegrita`, `negra`, `condensada` y `expandida`.

```crayon

drawtext "Una gran noticia" bold
drawtext "Una nota tranquila" italic
```

Los proyectos también pueden mostrar imágenes. `drawimage "assets/picture.png" 100 100 320 240` estampa una imagen local en el dibujo, en orden con los trazos de crayón. La imagen queda sobre el papel como el dibujo, y un archivo ausente o dañado muestra un cuadro negro con una X roja en lugar de detener el programa. Las imágenes funcionan en proyectos con la versión 2 de la API; los scripts sueltos siguen en la versión 1.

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

La mayoría de los scripts son **scripts sueltos**: un único archivo `.crayon` o `.lua` que se ejecuta por sí solo. Los scripts sueltos siempre usan la versión 1 de la API y nombres de comandos y palabras clave en inglés. Un **proyecto** es un archivo `.crapp` que reúne scripts, imágenes y un manifiesto. El campo `api_version` del manifiesto elige la versión de la API del proyecto, 1 o 2, y puede dar nombres traducidos a comandos y palabras clave mediante `[localization.language]`. La pestaña **Detalles** muestra la versión de la API y el idioma; los proyectos nuevos creados mientras la aplicación está en otro idioma incluyen el vocabulario traducido correspondiente.


**¡Que te diviertas dibujando!**
