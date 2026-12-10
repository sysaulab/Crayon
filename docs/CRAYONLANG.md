# `.crayon` — A Small Language for Kids

`.crayon` files are transpiled to Lua and run in Crayon. The language removes Lua's punctuation so children can write commands on one line.

Run a file with:

```sh
cargo run -- my_drawing.crayon
```

## Basics

- One statement per line.
- Blank lines are kept.
- Comments start with `--`.
- Words are separated by spaces. You usually do **not** need commas or quotes.

```crayon
cx = 400
cy = 300
pen red 6
circle cx cy 100
```

Any bare word that is not a number, variable, or function call becomes a string.
Any word containing a dot that is not a number is always a string:
`.crayon` has no objects and no member access.

```crayon
pen blue
playmusic my\ song.mid   -- backslashes escape spaces in filenames
playsound pop.wav
save_png out.png
```

## Variables And Math

```crayon
x = 10
y = 20
x = x + 5
r = (y - x) * 2
```

Supported operators: `+ - * / % ^ .. == ~= < > <= >=`.

## Control Flow

```crayon
loop
    clear
    dot x y
    if key space
        playsound pop.wav
        continue
    end
    if key q
        break
    end
    flip
end

if score > 5
    pen green
elseif score > 2
    pen yellow
else
    pen red
end
```

- `loop ... end` means “forever.”
- `break` exits the loop.
- `continue` skips to the next loop iteration.
- `if`, `elseif`, `else`, `end` work like Lua.
- Only `loop` is available for repetition; there is no `while` or `for`.

## Calling APIs

Commands are just API names followed by arguments:

```crayon
pen red 6
dot 400 300
blot 420 300
fullcircle 600 300 50 yellow
polygon 100 400 300 400 200 600
fullpolygon 500 400 700 400 600 600 coral
```

Functions that are invoked are left as code, while ordinary words become strings.

`.crayon` has no objects or member access. A dotted word is always a string
(`music.play` is the string `"music.play"`). For table-style APIs such as
`music.play`, `canvas.w`, or `sound.start`, write the script in Lua instead.

`dot x y [color]` draws one solid dot, and `blot x y` makes one faint stamp
(accumulated by `line`, `circle`, and `arc`; call it repeatedly for your own
textures). `plot` is an alias for `dot`. `polygon x1 y1 x2 y2 ...` joins the
points in order and closes the shape; give it at least three points.
`fullpolygon` takes the same points and fills the shape; an optional trailing
word is the fill color (`fullpolygon 100 100 300 100 200 300 coral`).

## Text

`drawtext` prints terminal-style: it draws at a cursor that starts near the
top-left and advances downward after each call. It uses the active `pen`
color by default. Text may be bare (`drawtext Hello`) or quoted
(`drawtext "Score: 100"`).

```crayon
drawtext Hello
drawtext "Score: 100"
drawtext "Game Over" bold red
drawtext "Subtitle" #00ffaa
drawtext "Condensed italic" "condensed italic"
```

The optional attribute keyword and color may be combined:

- Style keywords: `bold`, `italic`, `thin`, `light`, `regular`, `normal`,
  `medium`, `semibold`, `heavy`, `black`, `condensed`, `expanded`,
  `underline`.
- Several style keywords can be combined in one quoted string, e.g.
  `drawtext "Hi" "bold italic" red`.
- Because `black` is a style keyword (weight 900), write `#000000` when you
  mean the color in an otherwise ambiguous two-argument `drawtext`.

The advanced `text.*` namespace (custom positions, `measure`, variable-font
weight/width, etc.) is Lua-only: `.crayon` has no dotted names. `drawtext` is
the flat terminal-style command available in both languages; see `API.md` for
the full text API.

## Colors

Color arguments accept any X11 name or `#RGB` / `#RRGGBB` hex:

```crayon
pen skyblue 4
pen "light goldenrod yellow" 6
pen #f00
dot 400 300 #0f0
```

Multi-word names need quotes (or escaped spaces): `pen "light goldenrod yellow"`.
Unknown names and malformed hex report an error with the file and line.
See `API.md` for the full color table and override options.

## Example

```crayon
-- draw a small flower
flip_on 30
cx = 400
cy = 300
loop
    clear
    pen yellow
    fullcircle cx cy 40
    pen red
    fullcircle (cx+60) cy 15
    fullcircle (cx-60) cy 15
    fullcircle cx (cy+60) 15
    fullcircle cx (cy-60) 15
    flip
end
```

## Localization

A `.crayon` file can choose a language on its first non-empty line:

```crayon
-- locale fr_CA
pen #e63946 8
```

With `fr_CA`, use the French vocabulary below. The language is strict: English
keywords and command names are rejected with an error that names the French
word. Files without a directive use English. Localized words are reserved and
cannot be variables.

| English | `fr_CA` | English | `fr_CA` |
|---|---|---|---|
| loop | boucle | end | fin |
| if | si | then | alors |
| else | sinon | elseif | sinonsi |
| while | tantque | for | pour |
| in | dans | do | faire |
| repeat | repeter | until | jusqua |
| function | fonction | return | retourner |
| local | local | true | vrai |
| false | faux | nil | nul |
| and | et | or | ou |
| not | non | break | arreter |
| continue | continuer | | |

| English | `fr_CA` | English | `fr_CA` |
|---|---|---|---|
| pen | crayon | thickness | epaisseur |
| line | ligne | dot | point |
| blot | tache | circle | cercle |
| arc | arc | rect | rectangle |
| polygon | polygone | fullrect | rectangleplein |
| fullpolygon | polygoneplein | fullcircle | cercleplein |
| fullarc | arcplein | flood_fill | remplir |
| flip_on | animation | flip | tourner |
| flip_off | arretanimation | fps | ips |
| clear | effacer | save_png | sauverpng |
| drawtext | dessinertexte | playmusic | jouermusique |
| playsound | jouerson | playnote | jouernote |
| gp | manette | gpdown | manetteenfonce |
| gpup | manettelache | gpaxis | manetteaxe |
| gpconnected | manetteconnectee | key | touche |
| keydown | toucheenfoncee | keyup | touchelachee |
| mouse_down | sourisbouton | mouse_click | sourisclic |
| setting | reglage | help | aide |
| print | afficher | | |

Fixed argument words are accepted in French too: `touche espace`, `touche
gauche`, `manetteaxe gauchex`, and text styles such as `dessinertexte "Bonjour"
gras`. Colors and note names remain canonical English (`red`, `#e63946`,
`C4`); the French starter uses a hex color.

Spanish (`es`), Italian (`it`), and German (`de`) are also embedded. Use the
matching directive, for example:

```crayon
-- locale es
lapiz #e63946 8
circulo 800 600 220

-- locale it
penna #e63946 8
cerchio 800 600 220

-- locale de
stift #e63946 8
kreis 800 600 220
```

Each locale's full keyword and command vocabulary is in
`assets/locales/<code>.toml`; the localized `ayuda`/`aiuto`/`hilfe` command
shows it in the app. The app UI language (menus, Settings, dialogs, editor) is
separate. It follows the macOS system language, can be changed in Settings, or
can be overridden with `--locale fr_CA` (or `es`, `it`, `de`). See
`docs/LOCALIZATION.md` for locale files and user overrides.

## Notes

- `.crayon` files are converted to Lua before running.
- `.crayon` runs in a restricted environment: `io`, `os`, `package`, `debug`,
  `load`, `loadfile`, `dofile`, and `require` are not available. The drawing,
  audio, input and settings APIs are exposed, along with safe pure libraries
  (`math`, `string`, `table`, `utf8`) and common base functions (`tostring`,
  `tonumber`, `type`, `pairs`, `ipairs`, `pcall`, `error`, `assert`, ...).
  Ordinary `.lua` scripts keep the full Lua standard library, so only run
  `.lua` files you trust.
- All function-call Lua APIs from `API.md` are available. Object-style APIs
  (`music.*`, `sound.*`, `canvas.*`, `text.*`, `menu.*`, `window.*`, `screen.*`,
  and `mouse.window()`) require Lua, because `.crayon` has no objects.
- Parentheses and commas are optional but allowed.
- `setting` is a flat API and works here: `setting volume 0.7` stores a value,
  and `volume = setting("volume")` reads it. Table values are Lua-only.
- Errors report the original `.crayon` filename and line number (or `stdin` /
  `console` for the untitled editor script), with a short message explaining what was
  expected.