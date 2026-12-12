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
  windows immediately and persist in `~/.crayon/preferences.toml`. The
  default paper is labelled **Paper** in Settings but is stored as `subtle`;
  `--paper` overrides the saved choice for one launch.
- Each window has its own editor (line numbers, syntax colours, selection,
  undo/redo, caret) and settings. The editor authors one file at a time; there
  are no tabs.
- Save/Save As target the focused window. Close Window offers to save that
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
palette (both macOS-only), plus language constructs and drawing/text API
snippets. Snippets follow the document's language and script locale, replace the
selection, and undo in one step.

## Manual

On macOS, **Help > Crayon Manual** opens a scrollable Markdown guide in its own
window. It introduces programming, explains the `.crayon` language with tables
and examples, and builds an animated house-and-family scene. The manual window
can be closed with Cmd+W; the document windows stay open.

## Localization

`.crayon` scripts choose a language with a header comment on the first
non-empty line:

```crayon
-- locale fr
```

The selected locale is strict: only that language's keywords and flat command
names are accepted. English canonical names (`pen`, `line`, `if`, `end`, ...)
produce a compile error naming the localized word. Files without a directive
behave exactly as before (English). `.lua` scripts remain English-only: there
are no localized Lua globals, and Lua help and errors stay English.

Embedded locales are `en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`,
`sv`, `da`, and `fi`. Localized
scripts still emit canonical Lua, so the API tables and Lua behavior do not
change. Key names, gamepad buttons/axes, mouse buttons, and text styles are
accepted in the script language (`touche espace`, `dessiner_texte "..." gras`);
colors and note names stay canonical English. The flat `.crayon` help and API
errors follow the document's locale.

`.crayon` variable names may use non-ASCII characters (for example Cyrillic
`счёт`). The transpiler replaces them with stable internal `_cz_…` names and
restores the original spelling in error messages; ASCII names and `.lua`
scripts are unchanged.

The app UI language follows the macOS system language and can be selected in
Settings (**Language**) or overridden for a launch with `--locale fr`. New
Crayon documents use the app language for their directive and starter. Locale
files are embedded and may be extended or overridden in
`~/.crayon/locales/*.toml`; see [LOCALIZATION.md](LOCALIZATION.md).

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

- `line(x1, y1, x2, y2)` — straight line with current pen.
- `arc(cx, cy, r, start_deg, end_deg)` — arc. 0° is right, 90° is down.
- `circle(cx, cy, r)` — circle outline.
- `rectangle(x, y, w, h)` — rectangle outline.
- `polygon(x1, y1, x2, y2, x3, y3, ...)` — closed polygon outline through the
  points; consecutive points are joined and the last one connects back to the
  first. Requires at least 3 `(x, y)` pairs and an even number of arguments.
- `fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])` — filled polygon using
  the even-odd rule. Fills solid spans (like `fullrectangle`) rather than the faint
  crayon brush, so large shapes stay opaque and cheap. Needs at least 3
  `(x, y)` pairs. `color` is optional and accepts any color name or hex value;
  it defaults to the active pen color.
- `fullrectangle(x, y, w, h)` — solid rectangle.
- `fullcircle(cx, cy, r, color?)` — filled circle. `color` is optional and
  accepts any color name or hex value.
- `fullarc(cx, cy, r, start_deg, end_deg, color?)` — filled sector. `color` is
  optional and accepts any color name or hex value.
- `dot(x, y, color?)` — one solid dot at standard crayon opacity (85%),
  using the current pen width. `color` is optional.
- `plot(x, y, color?)` — alias for `dot` (kept for compatibility).
- `blot(x, y)` — one faint brush stamp with the current pen. Repeat it to
  build your own textured strokes; `line`, `circle` and `arc` are built from
  sequences of these. (This was `plot`'s old behavior.)
- `flood_fill(x, y)` — fill contiguous region.
- `clear([color])` — clear the current page, optionally filling it with a color.

## Pen

- `pen(color)` or `pen(color, radius)` — set color (and optional width 1..24).
- `thickness(n)` — set brush radius.
- Colors: wherever a color is accepted — `pen`, `dot`, `fullcircle`,
  `fullarc`, `fullpolygon` — use any X11 color name, e.g. `red`, `skyblue`,
  `light goldenrod yellow`, `gray42`, or hex notation `#f00` / `#FF0000`
  (3 or 6 digits, case-insensitive). Lookup is case-insensitive and ignores
  spaces, hyphens and underscores. The complete table lives in
  `assets/x11-colors.txt` (the single source of truth); set
  `CRAYON_COLORS=/path/to/file` to use an alternate table of the same
  `R G B name` form. In `.crayon` files, quote multi-word names:
  `pen "light goldenrod yellow"`. Unknown names and malformed hex raise a Lua
  error with the script location and a short hint.

## Text

Text uses the embedded **Noto Sans Mono** variable font. Coordinates are the
top-left of the line box (like `rectangle`), and the terminal cursor starts at
`(16, 16)`. A single text call accepts at most 10,000 characters; longer
strings raise an error rather than blocking the event loop.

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

- `flip_on(fps)` — enable double-buffered flipbook mode.
- `flip()` — swap buffers and yield until next frame.
- `flip_off()` — disable flipbook mode.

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
- `mouse_down(btn)` — true while held (`left`, `right`, `middle`).
- `mouse_click(btn)` — true on the step clicked.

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
`~/.crayon/settings/<hash>.toml`, where the hash is derived from the normalized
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
and live in `~/.crayon/preferences.toml`:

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

## Music (MIDI via SoundFont)

- `music.load(path)` — load a `.mid` song.
- `music.play()` — start playback.
- `music.pause()` — pause playback.
- `music.stop()` — stop playback.
- `music.loop(enabled)` — toggle looping.
- `music.tempo(n)` — set tempo multiplier.
- `music.volume(v)` — set volume.
- `music.playing()` — true while playing.

## Sound (samples and voices)

- `sound.load(path)` — load a sound; returns an id.
- `sound.play(id, opts?)` — play once. `opts`: `{ volume, pitch }`.
- `sound.start(id, opts?)` — start a voice; returns voice id. `opts`: `{ volume, pitch, loop }`.
- `sound.pitch(voice_id, pitch)` — adjust pitch ratio of a running voice.
- `sound.volume(voice_id, vol)` — adjust volume of a running voice.
- `sound.stop(voice_id?)` — stop one voice, or all voices if omitted.

## Convenience (kid-friendly)

- `playmusic(path)` — load and play a music file.
- `playsound(id or path)` — play a sound id or load+play a file.
- `playnote(note, duration?)` — play a note (number Hz or name like "C4"); default duration 0.3s.

## Gamepad

- `gp(name)` — true while held. Buttons: `a`, `b`, `x`, `y`, `start`,
  `select`, `mode`, `lt`, `lt2`, `rt`, `rt2`, `lthumb`, `rthumb`, `up`,
  `down`, `left`, `right`.
- `gpdown(name)` — true on the step pressed.
- `gpup(name)` — true on the step released.
- `gpaxis(name)` — axis value in -1..1. Axes: `leftx`, `lefty`, `rightx`,
  `righty`, `lt`, `rt`.
- `gpconnected()` — true when a gamepad is connected.

Triggers may arrive as buttons (`lt`/`rt`) or as axes depending on the
controller and platform; checking both is the portable option.

## Output

- `save_png(path)` — save current page as PNG. Captures the buffer being actively drawn to; call after composing a page and before `flip()`.
- `fps(n)` — set flipbook frame rate.
- `help(topic)` — show help. Prints only flat `.crayon` topics; command-line
  launches print to the terminal, while the window does not display normal
  output. Lua-only topics (`menu`, `music`, `sound`, `window`, `text`, `reset`)
  are reported as errors.