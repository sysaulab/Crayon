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
savepng out.png
```

## Variables And Math

```crayon
x = 10
y = 20
x = x + 5
r = (y - x) * 2
```

Supported operators: `+ - * / % ^ .. == ~= < > <= >=`.

Variable names may use Unicode (for example Cyrillic `счёт` or `центр_x`).
ASCII names are left exactly as written; non-ASCII names are replaced by stable
internal `_cz_…` names when the script is converted to Lua, and Crayon restores
the original spelling in error messages. See
[LOCALIZATION.md](LOCALIZATION.md#native-identifiers). `--crayon-to-lua` output
contains the internal names because it is the Lua that actually runs; the
exported file starts with a `-- original -> _cz_…` comment map so you can
search for a generated name and replace it with a readable ASCII identifier.
The comment map shifts line numbers in the exported file only; scripts run by the app
compile the bare Lua, so their error lines still match the `.crayon` source.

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

`dot x y [color]` draws one solid dot, and `blot x y [color]` makes one faint
stamp (accumulated by `line`, `circle`, `arc`, and `ellipse`; call it repeatedly
for your own textures). `plot` is an alias for `dot`. Every drawing command
accepts an optional trailing color and otherwise uses the active pen color, so
`line 100 100 300 300 red`, `rectangle 100 100 300 200 blue`, and
`fullrectangle 100 100 300 200 coral` need no `pen` change. `polygon x1 y1 x2 y2
...` joins the points in order and closes the shape; give it at least three
points. `fullpolygon` takes the same points and fills the shape; an optional
trailing word is the fill color (`fullpolygon 100 100 300 100 200 300 coral`).
`drawimage "assets/picture.png" x y [w h]` stamps a project image; `w` or `h`
may be `nil` to preserve the aspect ratio (API version 2, hosted projects only).
Quote paths that contain `/`.

With API version 2, `ellipse cx cy rx ry [color]` draws an ellipse outline
(`rx` horizontal, `ry` vertical) and `fullellipse` fills it; `oval` and
`fulloval` are English-only aliases. Also in version 2, `cursor text` sets the
mouse pointer (`cursor` alone restores the arrow, `cursor none` hides it); the
names are canonical English and listed in the API reference. `time` reports
active seconds since the run started, and `wait seconds` pauses the script for
that much active time; the `timers.*` namespace is Lua-only because `.crayon`
has no object syntax.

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

Emoji are drawn in their own colors and keep their shaped width; families,
flags, keycaps and skin tones are treated as one glyph:

```crayon
drawtext "Hi 😀🇨🇦1️⃣"
```

Chinese, Japanese, and Korean text is supported too; Han uses the SC font,
kana uses JP, and Hangul uses KR:

```crayon
drawtext "你好 こんにちは 안녕하세요"
```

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
flipon 30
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

Script vocabulary comes from the project manifest, not from the script. A
`.crapp` manifest can declare aliases once:

```toml
api_version = 2

[localization]
locale = "fr"

[localization.language]
if = "si"
circle = "cercle"
pen = "crayon"
```

```crayon
crayon #e63946 8
cercle 800 600 220
```

The aliases apply to every script in the project and are reserved from
variable names. Once a concept is translated, its English canonical name is
rejected with an error that names the alias; untranslated concepts stay
English. Values can also be aliased (for example `left = "gauche"`). A
manifest's `locale` field is metadata; aliases may use any language.

Loose `.crayon` and `.lua` scripts are permanently API version 1 and
English-only.

Version 2 adds the `language()` and `cursor()` calls, the
`ellipse`/`fullellipse` commands (with `oval`/`fulloval` English aliases), the
`attack`/`release` envelope times for `playnote`, the image API, `time()` and
`wait()`, and the Lua-only `timers.*` namespace. In version 1 those names are
not reserved and can be variables.

The localized tutorials and every new localized project carry the complete
vocabulary table in their manifest. The built-in locale files are the app UI's
translations and the source the editor uses to suggest aliases. Spanish
example:

```toml
[localization.language]
circle = "círculo"
pen = "lápiz"
```

```crayon
lápiz #e63946 8
círculo 800 600 220
```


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