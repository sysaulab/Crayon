# Crayon API Reference

Lua globals available to scripts run by Crayon. Scripts can be `.lua` files or
`.crayon` files (see `CRAYONLANG.md`). On macOS this reference is also available
under **Help > Lua API Reference**.

## Editor and the page flip

Each document lives in its own window, and each window is one sheet of paper.
The front is the drawing; the back is an editor for that window's script. ESC
flips the page around its vertical centre with a little perspective. Leaving
the editor by pressing ESC runs the buffer on a fresh page, so you see the
result on the front.

- A script passed on the command line runs immediately and starts with the
  drawing side up. The editor holds its source.
- With no script, Crayon starts one window on the editor's back side with a
  small starter program.
- New Crayon, New Lua, Open…, and Finder/`open` documents each open a new
  window; opening a file that is already open focuses its window instead.
- Only the focused window runs Lua, animates, plays audio, and blinks its
  caret. Unfocused windows freeze on their last frame and their audio stops;
  they resume when focused. Script-created menus follow the focused window.
  The Settings option **Keep running when unfocused** instead lets every
  window run while Crayon is the active app (input and menus stay focused).
- **Crayon > Settings…** (Cmd+,) opens a native auto-saving pane: paper
  texture, gamepad, audio output, editor text size, background-window
  behaviour, and master music/sound-effect volumes. Changes apply to all open
  windows immediately and persist in `~/Library/Application Support/Crayon/preferences.toml`. The
  default paper is labelled **Paper** in Settings but is stored as `subtle`;
  `--paper` overrides the saved choice for one launch.
- Each window has its own editor (line numbers, syntax colours, selection,
  undo/redo, caret) and settings. The editor authors one file at a time; there
  are no tabs. **New Crayon** and **New Lua** create a uniquely named file in
  `~/Documents/Crayon` (`untitled.crayon`, `untitled-2.crayon`, …) before the
  editor opens, so a new document already has a path. On launch with no
  document, Crayon shows a resizable welcome window with New/Open/Settings,
  **Open in Finder** (which opens the user scripts folder; labelled **Open
  Folder** on Windows and Linux), and
  two columns: **Your scripts** (`Documents/Crayon`) and **Included** (bundled
  games, the tutorial, and the Lua API Reference). On macOS, writable
  user-script rows also have a share icon that opens the system share sheet.
  Included scripts are
  read-only; editing one copies it and its `<name>.*` assets into
  `Documents/Crayon` before the editor switches to the copy.
- Save/Save As target the focused window. Share… (macOS) opens the system share
  sheet for a writable user script, asking to save first when the buffer is
  modified. Rename… opens a docked prompt with
  the file name selected (Enter renames, Esc cancels); a `.crayon`↔`.lua`
  change switches the editor language. Delete… confirms, removes the script,
  its per-script settings, and its `<script>.*` assets, then closes the window.
  These commands only apply
  to writable scripts in `Documents/Crayon` and are disabled otherwise; Rename
  leaves sibling assets (`<script>.mid`, `<script>.gui.lua`, …) in place. Close
  Window offers to save that
  window's edits, then closes it. On macOS the app remains running with no
  windows (Dock/New/Open reopens one); other platforms quit with the last
  window. Quit prompts for every modified window and aborts on Cancel.
- When a run fails, that window flips back to its editor and the offending
  source line is tinted; the explanation appears in a full-size panel directly
  below that line. Errors without a source line appear in a bottom-docked
  panel. Compile errors keep you on the editor instead of flipping to a blank
  drawing.
- ESC is reserved for the flip and is not delivered to scripts' `key("escape")`.

`print` and valid `help` output are not shown in the windowed editor; they are
printed to the terminal only for command-line launches. Errors with a source
line appear below that line, and all other errors appear in a bottom panel.
`help` writes the flat `.crayon` reference; Lua-only table topics such as
`menu`, `music`, `text.*` and `window` are reported as errors.

The editor's **Insert** menu offers a color picker and a searchable X11 color
palette (both macOS-only), plus language constructs and flat API snippets
grouped under **Graphics** (drawing), **Sound** (play commands), **Animation**
(flipbook commands), and **Others** (settings, files, input, and the Lua-only
`text.*`/`canvas.*` helpers). Snippets follow the document's language and
script vocabulary, replace the selection, and undo in one step.

## Manual

On macOS, **Help > Crayon Manual** opens a scrollable Markdown guide in its own
window. It introduces programming, explains the `.crayon` language with tables
and examples, and builds an animated house-and-family scene. The manual window
can be closed with Cmd+W; the document windows stay open.

## API versioning and localization

The API version comes from the `.crapp` manifest's `api_version` (`1` or `2`).
Loose `.crayon` and `.lua` scripts are permanently API version 1 and English-only.

Version 1 uses the current names (`floodfill`, `flipon`, `flipoff`, `savepng`,
`mousedown`, `mouseclick`) and the named gamepad face buttons (`abutton`,
`bbutton`, `xbutton`, `ybutton`, `cbutton`, `zbutton`); the old underscore
spellings and the single-letter button names are not aliases. The documented
`plot`/`rect`/`fullrect` aliases remain part of v1. Version 2 adds the
`language()` and `cursor()` calls, the `ellipse`/`fullellipse` commands (with
English-only `oval`/`fulloval` aliases), the `attack`/`release` envelope
arguments to `playnote`, the image API, `time()`/`wait()`, and the Lua-only
`timers.*` namespace; in version 1 those names are not reserved and can be
used as ordinary identifiers.

A hosted project may declare one vocabulary in
`manifest.toml`'s `[localization.language]` table: canonical word -> localized
word. Those aliases apply to every script in the project, are reserved from
variable names, and replace the English canonical for that concept. The
manifest's `locale` field is metadata only. The built-in locale files are the
app UI's translations and the source the editor uses to suggest vocabulary.
Colors, note names, and cursor names stay canonical English. The flat
`.crayon` help and API errors follow the project vocabulary.

`.lua` scripts in a project use the manifest API version but remain English-only
for code words. They keep the real globals, wrapped in a version-aware proxy
that reports removed API names and withholds version-gated calls (such as
`language()` or `image` before version 2).

Embedded UI locales are `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`,
`sv`, `da`, `fi`, `zh`, `ja`, and `ko`. Localized `.crayon` scripts still emit
canonical Lua, so the API tables and Lua behavior do not change.

`.crayon` variable names may use non-ASCII characters (for example Cyrillic
`счёт`). The transpiler replaces them with stable internal `_cz_…` names and
restores the original spelling in error messages; ASCII names and `.lua`
scripts are unchanged.

The app UI language follows the macOS system language and can be selected in
Settings (**Language**) or overridden for a launch with `--locale fr`. New
projects use the app language to generate a localized starter and matching
manifest aliases. Locale files are embedded and may be extended or overridden in
`~/Library/Application Support/Crayon/locales/*.toml`; see [LOCALIZATION.md](LOCALIZATION.md).

## Errors

API mistakes are reported with the script line, the function, the argument, and
what was expected:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
game.lua:13: text.attributes: option 'italic' must be a boolean (got number)
```

Options are strict: booleans require `true` or `false`, numbers require a number,
and unknown option names or values are reported rather than silently ignored.

## Drawing

Drawing coordinates and radii must be finite and within ±1e9. Segments and
filled shapes are clipped to the canvas, so very large values cannot block the
app; they simply draw their visible portion.

Whenever `color` is optional it accepts any color name or hex value and defaults
to the active pen color; `clear()` is the exception and clears to white when no
color is given.

- `line(x1, y1, x2, y2[, color])` — straight line with current pen.
- `arc(cx, cy, r, start_deg, end_deg[, color])` — arc. 0° is right, 90° is down.
- `circle(cx, cy, r[, color])` — circle outline.
- `ellipse(cx, cy, rx, ry[, angle][, color])` — ellipse outline, with horizontal radius
  `rx` and vertical radius `ry`. `oval` is an English-only alias (API version 2).
- `rectangle(x, y, w, h[, color])` — rectangle outline.
- `polygon(x1, y1, x2, y2, x3, y3, ...[, color])` — closed polygon outline
  through the points; consecutive points are joined and the last one connects
  back to the first. Requires at least 3 `(x, y)` pairs and an even number of
  arguments.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — filled polygon using
  the even-odd rule. Fills solid spans (like `fullrectangle`) rather than the faint
  crayon brush, so large shapes stay opaque and cheap. Needs at least 3
  `(x, y)` pairs.
- `fullrectangle(x, y, w, h[, color])` — solid rectangle.
- `fullcircle(cx, cy, r[, color])` — filled circle.
- `fullellipse(cx, cy, rx, ry[, angle][, color])` — filled ellipse, with horizontal
  radius `rx` and vertical radius `ry`. `fulloval` is an English-only alias
  (API version 2).
- `fullarc(cx, cy, r, start_deg, end_deg[, color])` — filled sector.
- `dot(x, y, color?)` — one solid dot at standard crayon opacity (85%),
  using the current pen width.
- `plot(x, y, color?)` — alias for `dot` (kept for compatibility).
- `blot(x, y[, color])` — one faint brush stamp with the current pen. Repeat it
  to build your own textured strokes; `line`, `circle`, `arc` and `ellipse` are
  built from sequences of these. (This was `plot`'s old behavior.)
- `floodfill(x, y[, color])` — fill contiguous region.
- `clear([color])` — clear the current page, optionally filling it with a color.

## Images (API version 2, hosted projects only)

Images are local files inside a `.crapp` project. They are composited into the
crayon canvas at the draw call, so they interleave with lines, fills, and text
in source order; the paper texture is then multiplied over the whole page.
Supported formats are PNG, JPEG, GIF (first frame), BMP, and WebP. Paths are
resolved against the entry file's folder, then the project root, and must stay
inside the project's run cache. Missing, corrupt, unsupported, or oversized
images draw an opaque black box with a red X and report one error without
stopping the script. Decoding happens in the background: drawing a not-yet-ready
image is transparent, and the image appears the next time the script draws it.
The default stamp is slightly translucent with a one-pixel alpha bleed, so
underlying crayon work remains faintly visible; `stamp` overrides it.

```lua
local img = image.load("assets/picture.png")
if image.status(img) == "ready" then
  image.draw(img, 40, 40, { w = 320, h = 240, alpha = 1.0 })
end
```

- `drawimage(path, x, y[, w[, h]])` — the flat `.crayon` and Lua global.
  `w` or `h` may be `nil`: one `nil` preserves the aspect ratio, both `nil` use
  the natural size.
- `image.load(path)` — returns an integer handle, deduplicated by resolved path.
  It never blocks; a bad path becomes an `"error"` entry.
- `image.status(id_or_path)` — returns `"loading"`, `"ready"`, or `"error"`.
- `image.size(id)` — natural width and height, or `nil, nil` until ready.
- `image.draw(id, x, y, opts?)` — options: `w`, `h`, `sx`, `sy`, `sw`, `sh`,
  `rotation` (degrees, clockwise), `ox`/`oy` (normalized pivot, default 0.5),
  `flip_x`, `flip_y`, `alpha` (0..1), `tint` (multiplies RGB), and `stamp`
  (0..1).
- `image.draw_rect(id, x, y, w, h)` — explicit destination rectangle.
- `image.draw_part(id, x, y, sx, sy, sw, sh[, dw[, dh]])` — source
  sub-rectangle; the destination defaults to the source size.
- `image.unload(id)` and `image.clear_cache()` — free decoded data. Pixels
  already stamped into the current page stay until the page is cleared or the
  script redraws.
- The image API is unavailable to loose scripts and to API version 1 projects.

## Pen

- `pen(color)` or `pen(color, radius)` — set color (and optional width 1..24).
- `thickness(n)` — set brush radius.
- Colors: wherever a color is accepted — `pen`, all drawing and filled
  commands, `clear`, and `drawtext` — use any X11 color name, e.g. `red`, `skyblue`,
  `light goldenrod yellow`, `gray42`, or hex notation `#f00` / `#FF0000`
  (3 or 6 digits, case-insensitive). Lookup is case-insensitive and ignores
  spaces, hyphens and underscores. The complete table lives in
  `assets/x11-colors.txt` (the single source of truth); set
  `CRAYON_COLORS=/path/to/file` to use an alternate table of the same
  `R G B name` form. In `.crayon` files, quote multi-word names:
  `pen "light goldenrod yellow"`. Unknown names and malformed hex raise a Lua
  error with the script location and a short hint.

## Text

Text uses the embedded **Noto Sans Mono** variable font for Latin, Greek, and
Cyrillic; the embedded **Noto Sans SC/JP/KR** fonts as CJK fallback; and the
embedded **Noto Color Emoji** font for emoji. Coordinates are the top-left of
the line box (like `rectangle`), and the terminal cursor starts at `(16, 16)`.
A single text call accepts at most 10,000 characters; longer strings raise an
error rather than blocking the event loop.

Chinese, Japanese, and Korean text is selected per character: Han ideographs
use Noto Sans SC (Traditional Chinese codepoints also render with SC-style
glyphs), kana uses Noto Sans JP, and Hangul uses Noto Sans KR. If SC lacks a
Han glyph, JP and then KR are tried. `weight` applies to CJK through the
variable `wght` axis; `width` has no effect on CJK because those fonts have no
width axis. CJK advances are full-width (Hangul is slightly narrower), and
`text.measure` reports the real shaped width. Default-ignorable code points
(variation selectors, ZWJ, IVS U+E0100–E01EF, zero-width joiners/spaces, tags)
draw nothing and take no space unless they are part of a color-emoji sequence.
The editor and the UI windows use the same fallback. Line height still comes
from Noto Sans Mono, so mixed lines keep the editor’s uniform row grid.

Emoji are drawn in their own palette, so `color` applies only to monochrome
glyphs and underlines. `size` applies to emoji; `weight` and `width` do not
(the emoji font is static), and `italic` adds the same synthetic slant as
monochrome text. Emoji sequences are shaped as one unit: ZWJ families, flags,
keycaps (`1️⃣`), and skin tones keep a single advance, and `text.measure`
reports that shaped width. A character that has a text form stays monochrome
unless it requests color presentation, so `©` is text and `©️` (with U+FE0F)
is color. The editor back also renders color emoji; its caret, selection,
Find highlights, and mouse positions follow the shaped cluster width.

- `drawtext(text, attributes?, color?)` — terminal-style print: draws at the
  cursor and moves to the next line (like `println`). Defaults to the active
  pen color. With two arguments, a table or recognized style keyword is
  treated as attributes; anything else is treated as a color.
- `text.print(text, opts?)` — draw at the cursor and advance horizontally.
  Embedded newlines advance to the next line.
- `text.println(text?, opts?)` — print (default `""`), then move to the next
  line at the current left margin.
- `text.draw(text, x, y, opts?)` — draw at explicit coordinates without
  moving the cursor. Newlines advance downward.
- `text.at(x, y)` — move the cursor and set the left margin for following
  lines.
- `text.newline(n?)` — move down `n` lines (default `1`) and back to the
  margin.
- `text.pos()` — returns the cursor `x, y`.
- `text.attributes(opts)` — merge persistent defaults, including `color`.
- `text.reset()` — restore default attributes/color and reset the cursor.
- `text.measure(text, opts?)` — returns `width, height` in pixels.

Options table:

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

Style keyword strings: `bold`, `italic`, `thin`, `light`, `regular`/`normal`,
`medium`, `semibold`, `heavy`, `black` (weight 900), `condensed`, `expanded`,
`underline`. Several may be combined in one string, e.g. `"bold italic"`.
Because `black` is a style keyword, write `#000000` when you mean the color in
an otherwise ambiguous two-argument `drawtext`. The localized aliases for the
black weight (French `noir`, Spanish `negra`, Italian `nerissimo`, German
`schwarz`, Russian `чёрный`, Dutch `zwart`, Portuguese `preto`, Norwegian and
Swedish `svart`, Danish `sort`, Finnish `musta`) follow the same rule.

Color priority: an options-table `color`, then an explicit positional color,
then a persistent `text.attributes{ color = ... }`, then the active pen color.

`clear()` resets the cursor to the margin but preserves text attributes;
`canvas.reset()` and `text.reset()` restore the defaults.

## Pages (flipbook)

- `flipon(fps)` — enable double-buffered flipbook mode.
- `flip()` — swap buffers and yield until next frame.
- `flipoff()` — disable flipbook mode.

One entry into Lua (one frame, or one menu callback) may run for at most
2 seconds. A script that runs longer without yielding — for example a loop
that never calls `flip()` — is stopped with an error at the line where it was
stuck. Animated scripts are unaffected because `flip()` ends the entry and
the next frame gets a fresh budget.

## Time and timers (API version 2)

- `time()` — seconds of active runtime since this run started. The clock stops
  while the window is paused or unfocused (unless background windows are
  enabled), so it never jumps after a pause.
- `wait(seconds)` — suspend the running script for that many seconds of active
  time. `wait(0)` resumes on the next loop pass. Only the running script may
  wait; menu and timer callbacks cannot.
- `timers.after(delay, fn)` — run `fn` once after `delay` active seconds.
  Returns a timer id.
- `timers.every(interval, fn[, options])` — run `fn` every `interval` active
  seconds. Returns a timer id. `options.immediate` fires at once;
  `options.count` stops after that many fires.
- `timers.pause(id)`, `timers.resume(id)`, `timers.cancel(id)` — control a
  timer; each returns `true` when the id was live.
- `timers.remaining(id)` — active seconds until the next fire, or `nil`.
- `timers.clear()` — cancel every timer.

Timer callbacks run between frames on the main Lua state, like menu callbacks:
they can draw and change timers but cannot call `wait()`. A paused project does
not fire late callbacks in a burst. `timers.*` is Lua-only, because `.crayon`
has no object syntax.

```lua
local id = timers.every(0.5, function()
  circle(400, 300, math.random(20, 80), "red")
end, { count = 10 })
timers.cancel(id)
```

## Canvas

- `canvas.speed(n)` — pacing 0..10 (0 instant, default 6).
- `canvas.reset(w, h)` — resize/clear all pages. Each dimension must be
  `1..4096`; larger values raise an error instead of allocating an unbounded
  canvas.
- `canvas.w()`, `canvas.h()` — current size.

## Input

- `key(name)` — true while held.
- `keydown(name)` — true on the step pressed.
- `keyup(name)` — true on the step released.
- `mouse()` — returns `x, y` in canvas coordinates.
- `mouse.window()` — returns `x, y` in window pixels.
- `mousedown(btn)` — true while held (`left`, `right`, `middle`).
- `mouseclick(btn)` — true on the step clicked.
- `cursor(name)` — set the mouse pointer on the drawing side (`default`,
  `pointer`, `text`, `crosshair`, `move`, `wait`, `progress`, `help`,
  `notallowed`, `grab`, `grabbing`, `ewresize`, `nsresize`, `neswresize`,
  `nwseresize`, `colresize`, `rowresize`, `allresize`, `none`). `cursor()`
  restores `default`; `none` hides the pointer. **Requires API version 2.**
  The editor side always shows a visible text cursor.

Key names: `a`..`z`, `0`..`9`, `left`, `right`, `up`, `down`, `space`, `enter`, `tab`, `shift`, `ctrl`, `alt`, `backspace`. ESC is reserved for flipping the page and is not delivered to scripts.

## Window and screen

- `window.width()`, `window.height()` — client area in **physical pixels**.
- `window.scale()` — DPI scale factor (for example `2.0` on a Retina display).
- `window.focused()` — true while the drawing window has keyboard focus.
- `screen.width()`, `screen.height()` — primary monitor size in **logical
  points**.
- `canvas.w()`, `canvas.h()` — canvas resolution in pixels; this can differ from
  the window size because the canvas is scaled to fit.

## Settings

Each script gets a persistent TOML file at
`~/Library/Application Support/Crayon/settings/<hash>.toml`, where the hash is derived from the normalized
script path. The untitled/editor script uses the `<console>` context. Moving or
renaming a script starts a new settings file.

- `setting()` — returns a sorted array of top-level keys.
- `setting(key)` — returns the value, or `nil` when the key is missing.
- `setting(key, value)` — stores the value; passing `nil` removes the key.

Values may be booleans, finite numbers, strings, and nested tables (maps or
1..n arrays). Functions, userdata, threads, cyclic tables, and NaN/Infinity are
rejected with an error.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
setting("window", { width = 800, height = 600, grid = true })
local cfg = setting("window")
setting("volume", nil) -- remove
```

`setting` is a flat global function, so it also works in `.crayon`:

```crayon
setting volume 0.7
volume = setting("volume")
```

The settings file is user-editable TOML. A malformed file is reported at
startup and the script begins with empty settings; writing a setting then
rewrites the file in normalized TOML form (comments are not preserved).

### App preferences (macOS)

**Crayon > Settings…** (Cmd+,) opens one native pane that saves on every
change, with no OK/Cancel buttons. Preferences are app-wide (not per script)
and live in `~/Library/Application Support/Crayon/preferences.toml`:

- **Paper** selects the default texture. Internally and on the command line
  the light default remains `subtle`; **Parchment** is `parchment` and
  **Plain white** is `none`. An explicit `--paper` flag overrides the saved
  value for that launch only.
- **Gamepad** picks **Any Gamepad** (the first connected pad) or a specific
  model. If it is unavailable, Crayon uses the first connected pad.
- **Audio Output** picks the system default or a named device. A missing
  device falls back to the default with a message; playing music restarts on
  the new device.
- **Editor Text Size** scales every editor (Small, Medium, Large).
- **Keep running when unfocused** keeps all windows running while Crayon is
  the active app. With it off, only the focused window runs and unfocused
  audio stops.
- **Music** and **Sound Effects** are master volumes (0–100%) multiplied by
  each script's own `music.volume`/`sound` volumes.

Changes apply immediately to every open window, and new windows inherit them.

## Language

- `language()` — returns the active UI locale code as a lowercase string (`"en"`, `"fr"`, `"de"`, …).
  It follows the language chosen in Settings or with `--locale`, not the OS locale or the
  project's manifest vocabulary; in a `.crayon` script the command uses that script's
  localized name. **Requires API version 2.** In version 1
  `language` is not exposed and remains an ordinary identifier.

## Menu (Lua only)

`menu` builds native menus. Script menus live on the **runner** side of the
page: the editor menu bar shows File and Help, and flipping to the drawing
replaces them with the script's menus (the Crayon application menu stays
available). Flipping back to the editor restores File and Help.

It is intentionally **not** part of `.crayon`:
that language has no objects or member access. Menus belong to the running
script; on macOS the standard application menu (About/Hide/Quit, including
Cmd+Q) is kept alongside script menus. The menu bar is created lazily on the
first `menu.add`, so scripts that never use the API keep the platform default.

Constructors return integer **handles**. Pass those handles back to change or
remove entries.

- `menu.add(title)` — append a top-level menu; returns a handle.
- `menu.add(title, items)` — same, then append each entry in the `items` array.
- `menu.submenu(parent, title)` / `menu.submenu(parent, title, items)` — append
  a nested menu under a menu handle.
- `menu.item(parent, label, opts?)` — append an item to a menu handle.
- `menu.separator(parent)` — append a divider.
- `menu.remove(handle)` — remove one entry. Removing a menu also removes its
  descendants and drops their Lua callbacks.
- `menu.clear()` — remove every script-created menu and item.
- `menu.set_enabled(handle, enabled)` — enable or disable a menu/item.
- `menu.set_checked(handle, checked)` — set a check item's state.
- `menu.set_label(handle, text)` — change a menu or item label.

The `opts` table for `menu.item`:

```lua
{
  on_click = function() ... end, -- called between frames
  enabled = true,                -- default true
  checked = false,               -- presence makes a check item
  accelerator = "Ctrl+S",        -- or shortcut = "..."
}
```

An `items` array may contain:

- a string: an item label (`"-"` or `"---"` adds a separator),
- a table with `label` (or `text`, or `[1]`) plus any `opts` fields,
- a table with `separator = true`.

Check items toggle natively when clicked; the callback can call
`menu.set_checked(handle, value)` to store the state explicitly:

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

Accelerators use `muda`'s syntax: modifiers first, then one key, for example
`Ctrl+S`, `Shift+Alt+K`, `CmdOrCtrl+Q` (`CmdOrCtrl` is Command on macOS and
Control elsewhere). Invalid syntax raises a Lua error. Accelerator activation
is native on macOS; on Windows it depends on the application message loop
translating accelerators, which winit does not currently do, so treat the
string there as a displayed shortcut hint.

Callbacks run from the main loop, outside rendering and outside native menu
tracking, so they may draw, change the canvas, or add/remove menus (including
their own entry). `canvas.reset(w, h)` also calls `menu.clear()`, since it
starts a fresh scene.

On Linux/BSD, Crayon builds `muda` without GTK; menu calls are accepted but
have no visible effect.

## File paths

Five audio/output calls take a file path: `savepng(path)`, `music.load(path)`,
`sound.load(path)`, `playmusic(path)`, and the path form of
`playsound(id or path)`. Absolute paths are used exactly as written. Relative
paths resolve against the running script's directory — the folder containing
the script file — not against Crayon's current working directory. The join is
lexical: Crayon does not expand `~`, normalize `..`, check that the file
exists, or confine access to a sandbox.

Image calls are stricter because they are project-local. `drawimage` and
`image.load` resolve a relative path against the entry file's folder first,
then the project root, and require the result to stay inside the materialized
`.crapp` run cache. Absolute paths are accepted only when they resolve inside
that cache. URLs are rejected. Images are read-only assets; they are not a
general filesystem escape.

A script directory exists whenever the script has a file: one passed on the
command line, opened from Finder or `open`, or opened or saved in the editor.
Crayon canonicalizes the script path when it can (falling back to the path as
written), so a symlinked script resolves from the real file's folder. A new
document already has a path in `~/Documents/Crayon`. An untitled document
(only when file creation fails) and piped stdin have no script file, so
relative paths stay as written and the operating system resolves them against
the process working directory, which depends on how Crayon was launched (a
Finder or Dock launch typically uses `/`). Save As gives an untitled buffer a
path, so later runs resolve beside the saved file. The per-script settings file
at `~/Library/Application Support/Crayon/settings/<hash>.toml` is unrelated to
path resolution and is unchanged. The App Store build runs in the macOS App
Sandbox. New scripts and their sibling assets live in the app's
`Documents/Crayon` folder (`~/Documents/Crayon`, or the container's Documents
folder in the App Sandbox); Crayon's own data lives in `~/Library/Application Support/Crayon`. Open and
Save use the system file panels, which grant access to the file you pick
through the user-selected read/write entitlement. A script opened from outside
the container can read that file but not the modules or assets beside it,
because selecting a file grants only the file. The first time Crayon runs such
a script it asks for access to the script's folder and remembers that choice as
a security-scoped bookmark, so `require`, `dofile`, and relative asset paths
work on later launches; canceling the request leaves those files unreadable for
that launch. Bundled games and the tutorial live in the app bundle and have all
their assets available. On
Windows the app data folder is `%APPDATA%\Crayon`; on Linux it is
`$XDG_DATA_HOME/crayon` (or `~/.local/share/crayon`).

`.crayon` scripts have no `io`, `os`, `package`, `load`, `loadfile`, `dofile`,
or `require`; `savepng`, `playmusic`, `playsound`, `drawimage`, and the `image`
API are their only filesystem access, and they follow the rules above. `.lua` scripts get the real
globals. `dofile` and `loadfile` are wrapped to resolve relative names like the
five calls above. `package.path` is prefixed with
`<scriptdir>/?.lua;<scriptdir>/?/init.lua;`, so `require` looks beside the
script before falling back to the CWD-relative `./?.lua` and the system paths;
`package.cpath` is untouched. The other core functions — `io.open`,
`io.lines`, `os.remove`, `os.rename`, and the rest of `io` and `os` — are not
adjusted and remain relative to the process working directory.

For example, `music.load("sounds/theme.mid")` in `/Users/me/art/game.lua`
opens `/Users/me/art/sounds/theme.mid`; the same call from an untitled buffer
or piped stdin opens `sounds/theme.mid` relative to the process working
directory. Use an absolute path when the result must not depend on how the
script was launched.

## Music (MIDI via SoundFont)

- `music.load(path)` — load a `.mid` song. Relative paths resolve next to the
  script; see the File paths section.
- `music.play()` — start playback.
- `music.pause()` — pause playback.
- `music.stop()` — stop playback.
- `music.loop(enabled)` — toggle looping.
- `music.tempo(n)` — set tempo multiplier.
- `music.volume(v)` — set volume from `0` to `2` (default `0.7`); values
  outside that range are clamped. The Settings master music volume scales the
  result.
- `music.playing()` — true while playing.

Music pauses automatically when the window loses focus (with "Keep running
when unfocused" off) or when Crayon is deactivated, and resumes from the same
position when focus returns. An explicit `music.pause()` stays paused. With
that preference off, moving focus between two document windows still stops the
previous window's audio rather than resuming it, and sound effects stop
whenever music is paused this way. If no audio output device can be opened,
`music.load` and `music.play` still succeed silently; `music.playing()` then
stays false.

## Sound (samples and voices)

- `sound.load(path)` — load a sound; returns an id. Relative paths resolve next
  to the script; see the File paths section.
- `sound.play(id, opts?)` — play once. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — start a voice; returns voice id. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — adjust pitch ratio of a running voice.
- `sound.volume(voice_id, vol)` — adjust volume of a running voice.
- `sound.stop(voice_id?)` — stop one voice, or all voices if omitted.

## Convenience (kid-friendly)

- `playmusic(path)` — load and play a music file. Relative paths resolve next
  to the script; see the File paths section.
- `playsound(id or path)` — play a sound id or load+play a file. When given a
  path, relative paths resolve next to the script; see the File paths section.
- `playnote(note, duration?, volume?, attack?, release?)` — play a note (number
  Hz or name like "C4"); duration defaults to 0.3s, volume is `0` to `1` and
  defaults to `1.0`. API version 2 adds the optional `attack` and `release`
  envelope times in seconds: the note fades in over `attack` and out over the
  last `release` seconds, holding full volume in between. `attack` defaults to
  0.01s and `release` to the rest of the note. Passing either one in version 1
  is an error.

## Gamepad

- `gp(name)` — true while held. Buttons: `abutton`, `bbutton`, `xbutton`,
  `ybutton`, `cbutton`, `zbutton`, `start`, `select`, `mode`, `lt`, `lt2`,
  `rt`, `rt2`, `lthumb`, `rthumb`, `up`, `down`, `left`, `right`.
- `gpdown(name)` — true on the step pressed.
- `gpup(name)` — true on the step released.
- `gpaxis(name)` — axis value in -1..1. Axes: `leftx`, `lefty`, `rightx`,
  `righty`, `lt`, `rt`.
- `gpconnected()` — true when a gamepad is connected.

Triggers may arrive as buttons (`lt`/`rt`) or as axes depending on the
controller and platform; checking both is the portable option.

## Output

- `savepng(path)` — save current page as PNG. Captures the buffer being actively
  drawn to; call after composing a page and before `flip()`. Relative paths
  resolve next to the script; see the File paths section.
- `fps(n)` — set flipbook frame rate.
- `help(topic)` — show help. Prints only flat `.crayon` topics; command-line
  launches print to the terminal, while the window does not display normal
  output. Lua-only topics (`menu`, `music`, `sound`, `window`, `text`, `reset`)
  are reported as errors.