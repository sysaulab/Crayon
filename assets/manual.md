# The Crayon Manual

**Crayon** is a drawing program for people who want to make pictures *and* make them move. You draw by writing a **program**: a list of instructions that Crayon follows from top to bottom.

This manual starts with the basics and ends with a small animated scene: a house, the sun, and a family waving at you.

Press **ESC** to flip the page and see your drawing. Press **ESC** again to go back to the editor.

---

## 1. A program is a list of instructions

A program is like a recipe. Each line tells Crayon to do one thing. Order matters: if you draw the sun after the sky, the sun appears on top.

Try this in the editor, then press ESC:

```crayon
clear skyblue
pen yellow
fullcircle 800 300 100
```

`clear` fills the page. `pen` chooses a color. `fullcircle` draws a filled circle.

## 2. Shapes

Crayon has simple drawing commands. Most take coordinates in pixels. The canvas is **1600 pixels wide** and **1200 pixels tall**. The top-left corner is `0 0`; x grows to the right, y grows downward.

| Command | What it draws |
|---|---|
| `line x1 y1 x2 y2` | A straight line |
| `circle cx cy r` | A circle outline |
| `fullcircle cx cy r` | A filled circle |
| `ellipse cx cy rx ry` | An ellipse outline (needs a project with API version 2) |
| `fullellipse cx cy rx ry` | A filled ellipse (needs a project with API version 2) |
| `rectangle x y w h` | A rectangle outline |
| `fullrectangle x y w h` | A filled rectangle |
| `polygon x1 y1 x2 y2 ...` | A closed outline |
| `fullpolygon x1 y1 x2 y2 ...` | A filled shape |
| `dot x y` | One solid dot |
| `blot x y` | One faint dot |

Every drawing command also takes an optional trailing color, for example
`circle 400 300 100 red` or `fullrectangle 100 100 300 200 coral`. Without one
it uses the current pen color.

Here is a simple house:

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

## 3. Colors

Use X11 color names such as `red`, `skyblue`, `lightyellow`, or `light goldenrod yellow`. Multi-word names need quotes. You can also use hex colors: `#f00` is red and `#FF0000` is the same red.

```crayon
pen "light goldenrod yellow"
line 100 100 500 500
pen #2a9d8f
fullcircle 800 600 120
```

## 4. Variables and math

A **variable** stores a value so you can use it later. This makes pictures easier to change.

```crayon
cx = 800
cy = 600
r = 120
pen orange
fullcircle cx cy r
```

You can do math with `+`, `-`, `*` and `/`:

```crayon
left = 300
right = left + 500
pen blue
line left 900 right 900
```

## 5. Making decisions

`if` runs some lines only when something is true. `else` runs different lines otherwise. `end` closes the `if`.

```crayon
score = 7
if score > 5 then
  pen green
  drawtext "Great job!"
else
  pen red
  drawtext "Try again"
end
```

## 6. Repeating things

A `loop` repeats the lines inside it until something stops it. `break` leaves the loop. `end` closes the loop.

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

## 7. Animation with flip

Crayon can show frames like a flipbook. `flipon` starts the flipbook. Each time you call `flip`, Crayon shows the current drawing and waits for the next frame. `flipoff` stops.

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

The number after `flipon` is the frame rate: 30 frames per second.

If a `loop` runs for more than 2 seconds without `flip`, Crayon stops it and shows an error. Add `flip` inside animation loops, or make the loop finish sooner.

## 8. A whole scene: house, sun, and family

Now let us put everything together. This program draws a house, a sun, and three people. The sun moves across the sky and the people wave.

```crayon
flipon 30
frame = 0
sunx = 250

loop
  clear skyblue

  -- sun and rays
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

  -- ground
  pen green
  fullrectangle 0 900 1600 300

  -- house
  pen brown
  fullrectangle 550 600 400 300
  pen red
  fullpolygon 520 600 750 420 980 600
  pen black
  fullrectangle 700 760 100 140
  pen lightyellow
  fullrectangle 590 670 80 80
  fullrectangle 830 670 80 80

  -- people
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

  -- waving arms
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

The sun moves because `sunx` changes each frame. The arms change because `wave` alternates between two poses. The `loop` keeps drawing new frames, and `flip` shows them.

## 9. Text

`drawtext` writes text at the cursor and moves to the next line:

```crayon
pen black
drawtext "Hello!"
drawtext "Crayon can write too."
```

Text styles are words such as `bold`, `italic`, `underline`, `thin`, `heavy`, `condensed` and `expanded`.

```crayon
drawtext "Big news" bold
drawtext "A quiet note" italic
```

Color emoji work too, and keep their own colors: `drawtext "Hi 😀🇨🇦1️⃣"`. Emoji families, flags, keycaps and skin tones are drawn as one shape.

Chinese, Japanese and Korean work as well: `drawtext "你好 こんにちは 안녕하세요"`. Han characters use the Chinese font, kana uses Japanese, and Hangul uses Korean.

Projects can also show pictures. `drawimage "assets/picture.png" 100 100 320 240` stamps a local image into the drawing, in order with the crayon strokes. The image sits on the paper like the drawing, and a missing or broken file shows a black box with a red X instead of stopping the program. Pictures work in projects with API version 2; loose scripts stay on version 1.

## 10. When something goes wrong

Crayon tells you the file and line when a program has a mistake, and flips back to the editor with the line highlighted.

Common mistakes:

| Mistake | What to do |
|---|---|
| `pen blurple` | Use a real X11 color name or a hex color |
| `line 10 20` | `line` needs four numbers |
| `circle` | `circle` needs three numbers |
| A missing `end` | Close every `loop` and `if` |
| A loop never stops | Add `break` to leave it, or add `flip` inside an animation loop |

The `help` command shows the command list. Inside the editor, `help("circle")` shows details for one command.

## 11. Where to go next

Try changing the colors, the house size, or the speed of the sun. Add more people, stars, or clouds. When you are comfortable, you can also write `.lua` scripts, which have the full Lua language available.

Most scripts are **loose scripts**: one `.crayon` or `.lua` file that runs by itself. Loose scripts always use API version 1 and English command and keyword names. A **project** is a `.crapp` file that bundles scripts, pictures, and a manifest. The manifest's `api_version` field chooses the project's API version, 1 or 2, and can give commands and keywords translated names through `[localization.language]`. The editor's **Details** tab shows the API version and locale; new projects created while the app is in another language include the matching translated vocabulary.


**Have fun drawing!**
