
# 🎨 Welcome to Crayon!
### Your Magical Art & Game Studio

Welcome to **Crayon**! With Crayon, you type simple words to paint pictures, write giant glowing posters, make sound effects, and build your own games.

You don't need any coding experience to start. Write your program on the back of the page, then press **ESC** to flip over and watch it happen!

---

## 1. Your First Picture in 30 Seconds

Open Crayon without a script and you'll see the editor on the back of the page. Type these three lines, then press **ESC** to flip to the drawing:

```crayon
clear "midnight blue"
pen "gold"
fullcircle 400 300 120

```

Boom! You just painted a golden moon in a midnight sky.

### How Coordinates Work (`x` and `y`)

Your canvas is like a piece of graph paper:

* **`x`** goes **across** from left (`0`) to right.
* **`y`** goes **down** from top (`0`) to bottom.
* A **radius** or **size** tells Crayon how big to make the shape.

---

## 2. Painting with Colors & Shapes

Before you draw, pick up a crayon color with `pen`. You can use simple names like `"red"`, `"lime"`, `"orange"`, `"hot pink"`, or `"deep sky blue"`—just remember to put **quotes** around color names!

### Pick Your Color & Screen

```crayon
clear "black"              -- Wipe the whole screen clean
pen "coral"                -- Pick your drawing color

```

### Draw Outlines vs. Filled Shapes

* **Outlines:** `circle`, `rectangle`, `line`, `arc`, `polygon`
* **Filled-in Shapes:** `fullcircle`, `fullrectangle`, `fullarc`, `fullpolygon`, `blot`

```crayon
-- Draw a smiling robot face!
clear "alice blue"

pen "slate gray"
fullrectangle 250 150 300 300   -- Head (x, y, width, height)

pen "gold"
fullcircle 330 240 25      -- Left eye (x, y, radius)
fullcircle 470 240 25      -- Right eye

pen "tomato"
line 330 350 470 350       -- Mouth (x1, y1, x2, y2)

```

> **Tip:** Anything after `--` is a note just for humans. Crayon ignores it!

---

## 3. Writing Giant Text & Posters

Want to add a title, score, or secret message? Use `drawtext`!

```crayon
clear "indigo"
pen "white"
drawtext "HELLO WORLD!" 180 250 48

```

The numbers at the end are `x`, `y`, and **font size** (`48` is big and bold!).

### Mini-Project: Birthday or Gamer Sign

```crayon
clear "dark violet"

pen "cyan"
drawtext "LEVEL UP!" 220 180 64

pen "yellow"
drawtext "Press SPACE to play" 230 280 28

```

---

## 4. Making Noise: Sound Effects & Music

Games are way better with sound! You can play quick sound effects with `sound` or background tunes with `music`.

```crayon
-- Load and play a sound effect
sound.load "zap" "laser.wav"
sound.play "zap"

-- Play background music on loop
music.load "theme.mid"
music.loop true
music.play

```

Want a higher or faster sound? Change the pitch or tempo:

```crayon
sound.pitch "zap" 1.5
music.tempo 140

```

---

## 5. Moving Things with Keyboard & Mouse

You can check if someone is pressing a key or clicking the mouse to control characters and paint brushes!

### Keyboard Keys

* Arrow keys: `"up"`, `"down"`, `"left"`, `"right"`
* Letters & numbers: `"a"` to `"z"`, `"0"` to `"9"`
* Action keys: `"space"`, `"enter"` (ESC flips the page over to the editor)

### Mouse Controls

* `mousedown("left")` is `true` while you hold the left mouse button.
* `mouseclick("left")` is `true` on the step you click.
* `mouse()` returns the pointer's `x, y` in canvas pixels (handy in `.lua`
  scripts).

### Mini-Project: Magic Button

Hold the left mouse button to draw glowing rings.

```crayon
clear "black"
pen "spring green"
flipon 30

loop
  if mousedown "left" then
    fullcircle 800 600 18
  end
  flip
end
```

---

## 6. Saving High Scores with `setting`

Normally, when you close Crayon, your variables reset. Use `setting` to save things—like your **high score**, **favorite color**, or **player name**—so Crayon remembers them next time!

### Save a Setting

```crayon
setting "player" "Alex"
setting "highscore" 9500

```

### Read a Setting Back

```crayon
name = setting "player"
best = setting "highscore"

pen "gold"
drawtext name 100 100 32
drawtext best 100 150 32

```

### See Everything You Saved

Type `setting` all by itself to get a list of every key saved for your script:

```crayon
keys = setting

```

---

## 7. Quick Cheat Sheet

| What You Want to Do | Command Example |
| --- | --- |
| Wipe the screen | `clear "navy"` |
| Change crayon color | `pen "hot pink"` |
| Draw a filled circle | `fullcircle 400 300 50` |
| Draw a filled box | `fullrectangle 100 100 200 150` |
| Draw a straight line | `line 50 50 300 300` |
| Write text on screen | `drawtext "Hi!" 200 200 40` |
| Save a score or name | `setting "highscore" 500` |
| Load a saved value | `score = setting "highscore"` |
| Save a picture file | `savepng "my_art.png"` |

---

## 8. Oops! Fixing Common Mistakes

Don't worry if you see an error message—every coder gets them! Here is what to check:

1. **Forgot quotes around words?**
* ❌ `pen sky blue`
* ✅ `pen "sky blue"`


2. **Spelled a color name wrong?**
* Try simple colors like `"red"`, `"blue"`, `"green"`, `"yellow"`, `"purple"`, `"white"`, or `"black"`.


3. **Shape didn't show up on screen?**
* Check your `x` and `y` numbers! If `x` is `5000`, your shape is way off the right edge of the window. Try numbers between `50` and `600`.


4. **Forgot `end` after `if` or `loop`?**
* Every `if ... then` needs a matching `end` underneath it.



---

## 9. 🚀 Ready for the Big-Kid Club? (Level Up to Lua!)

Once you've mastered `.crayon` scripts, you're ready to graduate to **`.lua` scripts**!

In `.lua` mode, you get all the same drawing, sound, and `setting()` commands—plus superpowers like:

* **Custom Menus (`menu.*`):** Build your own top-bar menus and clickable buttons!
* **Tables & Lists:** Keep track of hundreds of stars, enemies, or raindrops at once.
* **Custom Functions:** Invent your own new drawing commands.

Have fun creating, experimenting, and breaking things on purpose to see what happens!


Adding a full X11 color name cheat sheet to `KIDS_GUIDE.md` is a fantastic upgrade—kids love browsing quirky color names like `"papaya whip"`, `"chartreuse"`, `"lemon chiffon"`, and `"dodger blue"` instead of just guessing `"red"` and `"blue"`.

Grouping the standard 140+ X11 / CSS named colors by color family (with lowercase space-separated names matching how kids naturally write `pen "deep sky blue"`, plus a note that Crayon accepts them case-insensitively with or without spaces) keeps it super easy to scan.

Here is the drop-in section ready to append to `KIDS_GUIDE.md`:


---

## 10. 🎨 Appendix: The Complete X11 Crayon Box (All 140+ Color Names!)

Crayon knows **every standard X11 color name**! Put quotes around any name below when using `pen "..."` or `clear "..."` (for example: `pen "medium spring green"`).

> **Tip:** Crayon ignores uppercase/lowercase and extra spaces, so `"Deep Sky Blue"`, `"deep sky blue"`, and `"deepskyblue"` all work! Also, `"gray"` and `"grey"` both work anywhere you see gray/grey below.

### ❤️ Reds & Pinks
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `indian red` | `light coral` | `salmon` | `dark salmon` |
| `light salmon` | `crimson` | `red` | `fire brick` |
| `dark red` | `pink` | `light pink` | `hot pink` |
| `deep pink` | `medium violet red` | `pale violet red` | |

### 🧡 Oranges & Yellows
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `coral` | `tomato` | `orange red` | `dark orange` |
| `orange` | `gold` | `yellow` | `light yellow` |
| `lemon chiffon` | `light goldenrod yellow` | `papaya whip` | `moccasin` |
| `peach puff` | `pale goldenrod` | `khaki` | `dark khaki` |

### 💜 Purples & Violets
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `lavender` | `thistle` | `plum` | `violet` |
| `orchid` | `fuchsia` | `magenta` | `medium orchid` |
| `medium purple` | `rebecca purple` | `blue violet` | `dark violet` |
| `dark orchid` | `dark magenta` | `purple` | `indigo` |
| `slate blue` | `dark slate blue` | `medium slate blue` | |

### 💚 Greens
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `green yellow` | `chartreuse` | `lawn green` | `lime` |
| `lime green` | `pale green` | `light green` | `medium spring green` |
| `spring green` | `medium sea green` | `sea green` | `forest green` |
| `green` | `dark green` | `yellow green` | `olive drab` |
| `olive` | `dark olive green` | `medium aquamarine` | `dark sea green` |
| `light sea green` | `dark cyan` | `teal` | |

### 💙 Blues & Cyans
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `aqua` | `cyan` | `light cyan` | `pale turquoise` |
| `aquamarine` | `turquoise` | `medium turquoise` | `dark turquoise` |
| `cadet blue` | `steel blue` | `light steel blue` | `powder blue` |
| `light blue` | `sky blue` | `light sky blue` | `deep sky blue` |
| `dodger blue` | `cornflower blue` | `royal blue` | `blue` |
| `medium blue` | `dark blue` | `navy` | `midnight blue` |

### 🤎 Browns & Tans
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `cornsilk` | `blanched almond` | `bisque` | `navajo white` |
| `wheat` | `burly wood` | `tan` | `rosy brown` |
| `sandy brown` | `goldenrod` | `dark goldenrod` | `peru` |
| `chocolate` | `saddle brown` | `sienna` | `brown` |
| `maroon` | | | |

### 🤍 Whites, Grays & Blacks
| Color Name | Color Name | Color Name | Color Name |
| :--- | :--- | :--- | :--- |
| `white` | `snow` | `honeydew` | `mint cream` |
| `azure` | `alice blue` | `ghost white` | `white smoke` |
| `seashell` | `beige` | `old lace` | `floral white` |
| `ivory` | `antique white` | `linen` | `lavender blush` |
| `misty rose` | `gainsboro` | `light gray` | `silver` |
| `dark gray` | `gray` | `dim gray` | `light slate gray` |
| `slate gray` | `dark slate gray` | `black` | |

> **Secret Hacker Trick:** Want to invent your own custom color? You can also use a **Hex Code** like `pen "#ff55aa"` or RGB numbers if you want to mix your own shade!

