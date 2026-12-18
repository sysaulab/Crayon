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
The header shifts line numbers in the exported file only; scripts run by the app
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

With `-- version 2`, `ellipse cx cy rx ry [color]` draws an ellipse outline
(`rx` horizontal, `ry` vertical) and `fullellipse` fills it; `oval` and
`fulloval` are English-only aliases. Also in version 2, `cursor text` sets the
mouse pointer (`cursor` alone restores the arrow, `cursor none` hides it); the
names are canonical English and listed in the API reference.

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

A `.crayon` file can define its own vocabulary in the leading comment block:

```crayon
-- version 2
-- translate if si
-- translate circle cercle
-- translate pen crayon

crayon #e63946 8
cercle 800 600 220
```

`-- version 2` selects the current API; `-- version 1` keeps the original
surface, and no version means version 1. Version 2 adds the `language()` and
`cursor()` calls and the `ellipse`/`fullellipse` commands (with
`oval`/`fulloval` English aliases); in version 1 those names are not reserved
and can be variables. It also lets `playnote` take optional `attack` and
`release` envelope times in seconds after the volume; version 1 scripts that
pass them get an error.
Unknown versions are errors.
`-- translate <canonical> <word>` gives a keyword, primary
command, or argument-value word a single-token custom spelling. Custom names
are NFC, lowercase, and cannot contain whitespace or punctuation; they are
reserved and cannot be variables. Once a concept is translated, its English
canonical name is rejected with an error that names the custom word;
untranslated concepts stay English. The header may contain other comments and
blank lines and ends at the first code line. `-- locale` has been removed; a
file containing it is a migration error. `.lua` recognizes only `-- version`;
its global API is version-gated by a proxy environment, and
`-- translate`/`-- locale` are ordinary comments.

The French vocabulary below is the built-in UI locale and a convenient source
for `-- translate` lines. The localized tutorials and every new localized
document carry the **complete** vocabulary block; the partial example above is
the minimum a script needs. A canonical value can have several custom spellings
(for example Portuguese `left` → `esquerda` for keys and `esquerdo` for the
mouse); each maps to the same value.

| English | `fr` | English | `fr` |
|---|---|---|---|
| loop | boucle | end | fin |
| if | si | then | alors |
| else | sinon | elseif | sinonsi |
| while | tantque | for | pour |
| in | dans | do | faire |
| repeat | répéter | until | jusquà |
| function | fonction | return | retourner |
| local | local | true | vrai |
| false | faux | nil | nul |
| and | et | or | ou |
| not | non | break | arrêter |
| continue | continuer | | |

| English | `fr` | English | `fr` |
|---|---|---|---|
| pen | crayon | thickness | épaisseur |
| line | ligne | dot | point |
| blot | tache | circle | cercle |
| arc | arc | rectangle | rectangle |
| polygon | polygone | fullrectangle | rectangleplein |
| fullpolygon | polygoneplein | fullcircle | cercleplein |
| fullarc | arcplein | floodfill | remplir |
| flipon | animation | flip | tourner |
| flipoff | arrêtanimation | fps | ips |
| clear | effacer | savepng | enregistrerpng |
| drawtext | dessinertexte | playmusic | jouermusique |
| playsound | jouerson | playnote | jouernote |
| gp | manette | gpdown | boutonmanetteenfoncé |
| gpup | boutonmanettelâché | gpaxis | manetteaxe |
| gpconnected | manetteconnectée | key | touche |
| keydown | toucheenfoncée | keyup | touchelâchée |
| mousedown | sourisboutonenfoncé | mouseclick | sourisclic |
| setting | réglage | help | aide |
| print | afficher | | |
| language | langue | cursor | curseur |
| ellipse | ellipse | fullellipse | ellipsepleine |

`language`, `cursor`, `ellipse`, and `fullellipse` are version-2 words: a
`-- version 1` document cannot translate them, and those names stay usable as
ordinary variables there.

Fixed argument words are accepted in French too: `touche espace`, `touche
gauche`, `manetteaxe gauchex`, and text styles such as `dessinertexte "Bonjour"
gras`. Colors and note names remain canonical English (`red`, `#e63946`,
`C4`); the French starter uses a hex color.

The Russian built-in vocabulary is:

| English | `ru` | English | `ru` |
|---|---|---|---|
| loop | цикл | end | конец |
| if | если | then | тогда |
| else | иначе | elseif | иначеесли |
| while | пока | for | для |
| in | в | do | делать |
| repeat | повторять | until | покане |
| function | функция | return | вернуть |
| local | локальный | true | истина |
| false | ложь | nil | ничто |
| and | и | or | или |
| not | не | break | прервать |
| continue | продолжить | | |

| English | `ru` | English | `ru` |
|---|---|---|---|
| pen | карандаш | thickness | толщина |
| line | линия | dot | точка |
| blot | пятно | circle | круг |
| arc | дуга | rectangle | прямоугольник |
| polygon | многоугольник | fullrectangle | залитьпрямоугольник |
| fullpolygon | залитьмногоугольник | fullcircle | залитькруг |
| ellipse | эллипс | fullellipse | залитьэллипс |
| fullarc | залитьсектор | floodfill | заливка |
| flipon | анимация | flip | перевернуть |
| flipoff | стопанимация | fps | кадры |
| clear | очистить | savepng | сохранитьpng |
| drawtext | написатьтекст | playmusic | игратьмузыку |
| playsound | игратьзвук | playnote | игратьноту |
| gp | геймпад | gpdown | кнопкагеймпаданажата |
| gpup | кнопкагеймпадаотпущена | gpaxis | осьгеймпада |
| gpconnected | геймпадподключён | key | клавиша |
| keydown | клавишанажата | keyup | клавишаотпущена |
| mousedown | кнопкамышинажата | mouseclick | кликмыши |
| setting | настройка | help | помощь |
| print | напечатать | | |
| language | язык | cursor | курсор |

`cursor(name)` sets the mouse pointer on the drawing side. Names are canonical
English (`default`, `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`,
`help`, `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`,
`nwseresize`, `colresize`, `rowresize`, `allresize`, `none`); `cursor()`
restores the arrow and `none` hides the pointer. The editor side always shows
a visible text cursor. This command requires `-- version 2`.

```crayon
-- version 2
-- translate circle круг
-- translate pen карандаш

карандаш #e63946 8
круг 800 600 220
```

Variable names can also be Russian: `счёт = 7` is a normal variable, and an
error mentioning it shows `счёт`, not the internal name.

Spanish (`es`), Italian (`it`), German (`de`), Russian (`ru`), Dutch (`nl`),
Portuguese (`pt`), Norwegian Bokmål (`nb`), Swedish (`sv`), Danish (`da`), and
Finnish (`fi`) are also embedded. The editor generates a translate block and a
localized starter when you create a document; the vocabulary tables below are
the reference. For example, Spanish:

```crayon
-- version 2
-- translate circle círculo
-- translate pen lápiz

lápiz #e63946 8
círculo 800 600 220
```

Each locale's full keyword and command vocabulary is in
`assets/locales/<code>.toml`; the localized `ayuda`/`aiuto`/`hilfe`/`помощь`/
`help`/`ajuda`/`hjelp`/`hjälp`/`hjælp`/`ohje`
command shows it in the app. The app UI language (menus, Settings, dialogs,
editor) is separate. It follows the macOS system language, can be changed in
Settings, or can be overridden with `--locale fr` (or `es`, `it`, `de`, `ru`, `nl`,
`pt`, `nb`, `sv`, `da`, `fi`). See `docs/LOCALIZATION.md` for locale files and user overrides.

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