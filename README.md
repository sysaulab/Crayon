# Crayon

Crayon is a desktop drawing app that renders crayon strokes on textured paper.
Drawings are animated with Lua scripts, or with `.crayon`, a small language for
kids that transpiles to Lua. The repository includes several playable examples,
including a pseudo-3D Formula 1 racer and a Wolfenstein-style raycast dungeon.

Created by **Sylvain Saucier**.

## Highlights

- **Crayon rendering** — waxy brushes, paper grain, soft feathering, and
  translucent accumulation on a generated paper texture.
- **Lua 5.4 scripting** — a compact drawing API (`line`, `dot`, `blot`,
  `circle`, `fullrect`, …) plus keyboard, mouse, gamepad, music, and sound.
- **`.crayon`** — a punctuation-light language for kids, transpiled to Lua and
  run in a restricted environment (`io`, `os`, `load`, `dofile`, `require`, and
  friends are unavailable); `.lua` scripts keep the full standard library.
- **Flipbook animation** — double-buffered frames with `flip_on(fps)` and
  `flip()`.
- **X11 colors and hex** — every X11 color name plus `#RGB`/`#RRGGBB`, from one
  editable table.
- **Audio** — MIDI playback via a SoundFont, plus sample and note effects.
- **Text & variable-font typography** — an embedded Noto Sans Mono variable
  font rasterized with `swash`: flat `drawtext` for `.crayon` and a full
  `text.*` API with weight/width axes, measurement, alignment, and a terminal
  cursor.
- **Native menus** — Lua scripts can build top-level menus, submenus, check
  items, separators, and shortcut hints with `menu.*` (Lua-only; `.crayon`
  deliberately has no object syntax).
- **Crayon console window** — a dedicated REPL window with transcript,
  history, scrolling, clipboard editing, and Crayon rendering; the terminal is
  no longer required for interactive commands.
- **Per-script settings** — `setting()` persists values in
  `~/.crayon/settings/<hash>.toml`, keyed by the script path (or `<console>`).
- **wgpu + winit** — native desktop windowing and GPU rendering.
- **One config module** — paper texture, brightness, brush opacity, canvas
  resolution, pacing, and audio defaults are all constants in `src/config.rs`.
  The canvas resolution is in physical pixels (default 1600×1200); the window
  is sized so it maps 1:1 on the current display when it fits, and is clamped
  to a usable minimum or the monitor size otherwise.

## Requirements

- Stable Rust (edition 2021)
- A GPU/driver supported by `wgpu`
- The `assets/` directory: it holds the editable color table (a compiled-in
  copy is used as fallback) and the SoundFont needed for MIDI music

## Build and run

```sh
cargo build
cargo run                      # drawing window + Crayon console
cargo run -- f1.lua            # run a Lua script
cargo run --release -- f1.lua  # smoother frame rate
cargo run -- my_drawing.crayon # run the kid-friendly language
cargo run -- --console examples/gorilla.lua  # show script output/errors in the console
cargo run -- --crayon-to-lua my_drawing.crayon my_drawing.lua  # transpile only
cargo run -- --paper parchment my_drawing.lua  # warm, visibly textured paper
cargo run -- --paper none my_drawing.lua       # plain white, no texture
```

`--crayon-to-lua SOURCE DESTINATION` converts a `.crayon` file to Lua and
exits without opening a window.

`--paper subtle|parchment|none` selects the background. Omit the flag for
`subtle`, a light texture close to white. `parchment` is the richer, warmer
paper; `none` is a plain white field.

`--console` opens the Crayon Console window even when a script is given or
stdin is not a terminal, which is useful for watching script output and errors.

Use `cargo run -- --help` for the full command-line reference.

With no script in a terminal, Crayon opens the drawing window and a separate
**Crayon Console** window. It is a Crayon-only REPL, not a general shell: type
one `.crayon` command per line (`pen red 6`, `dot 400 300`, `clear`, …), or
`help` for the reference. Multi-line `loop` and `if` blocks continue with a
`...>` prompt until their matching `end`; `cancel` discards an unfinished block.
The console keeps command history (Up/Down), supports input and transcript
selection/clipboard (Ctrl/Cmd+C, V, X, A; drag output lines to select them),
clears with Ctrl+L, and scrolls with PageUp/PageDown and the mouse wheel. Script
`print` output and errors appear there too. Click the
drawing window to give a running game keyboard focus; the console keeps its own
history and input.

Piped stdin keeps the old quiet line-oriented behavior. Close either window to
exit (scripts can also call `os.exit()`).

## Sample scripts

| File | What it is | Controls |
|---|---|---|
| `f1.lua` | CRAYON GP, a pseudo-3D F1 racer | Space starts; arrows or A–D steer; Up/W throttle; Down/S brake; R restarts |
| `3d.lua` | Wolfenstein-style raycast dungeon with sliding doors, guards, textured walls, props, a minimap, and a pistol | WASD/arrows or left stick move; Q/E or right stick turn; Shift or L-stick click run; Space or A/B/RT fire; Start/R restart; Select map; Y help |
| `nibbles.lua` | Nibbles / Snake | Space or Enter starts; arrows or WASD steer |
| `bomberman.lua` | Grid bomb-'em-up with power-ups | Arrows or WASD move; Space drops a bomb; P pauses; R restarts; gamepad D-pad + A/B |
| `solitaire.lua` | Klondike solitaire with drag-and-drop, persistent options/best scores, native menus, music, sound, and a full-screen fireworks win | Drag a card/sequence or click to select then click a destination; double-click to auto-move; Z undo; R new game; M music; S sound; Esc quit |
| `gorilla.lua` | QBasic Gorillas port with arc-drawn gorillas, native menu, text, music, and sound | Space starts/fires; Up/Down aim; Left/Right power; Shift ×5; P pause; Game menu for sound, music, gravity, and new games |
| `paint.lua` | Interactive paint program | Mouse draws; click the palette and width bar |
| `text.crayon` | Flat `drawtext` terminal demo | None; draws once |
| `menu.lua` | Native menu-bar demo (Lua-only `menu.*`) | Use the menu bar; Cmd/Ctrl+G toggles a grid |
| `text.lua` | Advanced `text.*` / variable-font demo | None; draws once |
| `audio_test.lua` | Audio API self-test (synthetic WAV/MIDI) | None; prints a pass/fail result |

The heavier examples are smoothest with an optimized build, e.g.
`cargo run --release -- examples/3d.lua` or
`cargo run --release -- examples/gorilla.lua`; the debug build is several
times slower (the 3D raycaster fills most of the canvas twice per frame).

## Scripting

A script is ordinary Lua with Crayon's globals:

```lua
flip_on(60)
pen("skyblue", 4)

while true do
  clear()
  pen("black", 3)
  circle(400, 300, 90)
  dot(400, 300, "#f00")
  blot(420, 320)
  flip()
end
```

- [API.md](API.md) — the complete Lua API (drawing, colors, pages, input,
  audio, gamepad)
- [CRAYONLANG.md](CRAYONLANG.md) — the `.crayon` language
- `help()` or `help("dot")` from a running script

### Settings

`setting()` stores persistent per-script values in
`~/.crayon/settings/<hash>.toml`; interactive commands use the `<console>`
file. `setting()` lists keys, `setting(key)` reads one (or `nil`), and
`setting(key, value)` writes one; `nil` removes it. Values can be booleans,
finite numbers, strings, and nested tables.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
```

`setting` is a flat function, so `.crayon` can use it too: `setting volume 0.7`.

Colors are any X11 name (`skyblue`, `light goldenrod yellow`, `gray42`) or hex
(`#f00`, `#FF0000`). The table is
[`assets/x11-colors.txt`](assets/x11-colors.txt); set
`CRAYON_COLORS=/path/to/file` to override it.

## Errors

Errors are printed as one location line and one plain-language message. API
mistakes name the function, the argument, and what was expected:

```text
game.lua:7: line: argument 3 (x2) must be a number, got string
game.lua:9: pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)
game.lua:11: menu.item: unknown menu handle 4
```

Ordinary Lua errors keep their script location:

```text
f1.lua:42: attempt to index a nil value (global 'car')
```

Syntax errors are reported as `Syntax error: ...`. `.crayon` line numbers refer
to the original `.crayon` file; commands typed on stdin are reported as
`stdin`, and console commands as `console`.

## Assets

- `assets/x11-colors.txt` — named-color table (from the X.org X11 `rgb.txt`).
- `assets/SC-55 SoundFont v1.2b.sf2` — SoundFont used for MIDI music.
- `br.mid` — example MIDI file.

Third-party assets retain their original terms; see
[assets/README.md](assets/README.md).

## Project layout

- `src/` — Rust engine: rendering, canvas, brush, paper, Lua API, audio, input
- `assets/` — color table and SoundFont
- `*.lua` — sample scripts
- `API.md`, `CRAYONLANG.md`, `CLAUDE.md` — documentation

## Testing

```sh
cargo test
```

## License

MIT © 2026 Sylvain Saucier. See [LICENSE](LICENSE).

The MIT license covers the source code. Third-party assets in `assets/` retain
their own terms.
