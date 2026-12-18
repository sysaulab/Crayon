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
  `circle`, `ellipse`, `fullrectangle`, …) plus keyboard, mouse, gamepad, music,
  and sound.
- **`.crayon`** — a punctuation-light language for kids, transpiled to Lua and
  run in a restricted environment (`io`, `os`, `load`, `dofile`, `require`, and
  friends are unavailable); `.lua` scripts keep the full standard library.
- **`.cram` projects** — export a script and its `<stem>.*` assets as one flat
  zip, and import it into `Documents/Crayon`. Imports reject folders, `..`,
  links, and unsafe names, and ask before replacing existing files or keeping
  both under a new name.
- **`.crapp` applications** — a manifest-prelude container and a macOS
  application editor: a project list for files/folders and a structured form
  for identity, entry/icon, tags, authors, and language aliases. Manifest
  bytes are never shown as TOML.
- **Flipbook animation** — double-buffered frames with `flipon(fps)` and
  `flip()`.
- **X11 colors and hex** — every X11 color name plus `#RGB`/`#RRGGBB`, from one
  editable table.
- **Audio** — MIDI playback via a SoundFont, plus sample and note effects.
- **Text & variable-font typography** — an embedded Noto Sans Mono variable
  font rasterized with `swash`: flat `drawtext` for `.crayon` and a full
  `text.*` API with weight/width axes, measurement, alignment, and a terminal
  cursor. Embedded Noto Sans SC/JP/KR fonts provide Chinese, Japanese, and
  Korean fallback (Han uses SC, kana JP, Hangul KR). Color emoji from the
  embedded Noto Color Emoji font are shaped into whole clusters (families,
  flags, keycaps, skin tones) and drawn in their own palette in both the
  drawing and the editor.
- **Native menus** — Lua scripts can build top-level menus, submenus, check
  items, separators, and shortcut hints with `menu.*` (Lua-only; `.crayon`
  deliberately has no object syntax).
- **Insert menu** — the editor's Insert menu offers a color picker and a
  searchable X11 color palette (macOS), plus language constructs and flat
  graphics, sound, animation, and utility API snippets. Snippets follow the
  document language and script locale, replace the selection, and are a single
  undo step.
- **Two-sided page** — the drawing is the front of a sheet of paper; the back
  is a full editor with line numbers, syntax colours, selection, undo/redo,
  clipboard, and mouse editing. The editor fills the window at native
  resolution (the drawing keeps its fixed canvas), with pixel-smooth scrolling,
  momentum, and a draggable scrollbar. ESC flips between them with a 3D page
  turn, and leaving the editor runs the script.
- **Per-script settings** — `setting()` persists values in
  `~/Library/Application Support/Crayon/settings/<hash>.toml`, keyed by the script path (or `<console>`
  for the untitled editor script).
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
cargo run                      # open the editor on the back of the page
cargo run -- f1.lua            # run a Lua script
cargo run --release -- f1.lua  # smoother frame rate
cargo run -- my_drawing.crayon # run the kid-friendly language
cargo run -- my_project.cram   # import a Cram project, then run its script
cargo run -- my_app.crapp      # open the .crapp application editor (macOS)
cargo run -- --crayon-to-lua my_drawing.crayon my_drawing.lua  # transpile only
cargo run -- --paper parchment my_drawing.lua  # warm, visibly textured paper
cargo run -- --paper none my_drawing.lua       # plain white, no texture
cargo run -- --locale fr                    # French app UI for this launch
cargo run -- --locale es                       # Spanish app UI
cargo run -- --locale ru                       # Russian app UI
cargo run -- --locale nl                       # Dutch app UI
cargo run -- --locale pt                       # Portuguese app UI
```

`--crayon-to-lua SOURCE DESTINATION` converts a `.crayon` file to Lua and
exits without opening a window.

For a script with non-ASCII variables, the exported Lua starts with a comment
map from each original name to its `_cz_…` name, so you can search and replace
the generated identifiers with readable ASCII names. The header is export-only;
app runs keep source-aligned error lines.

To build the app bundle and install it:

```sh
./install-macos-app.sh                    # builds Crayon.app and copies it to /Applications
./install-macos-app.sh --prefix ~/Applications  # install somewhere else
```

The script installs the Xcode Command Line Tools (for `cc`) and Rust (via
rustup) first if they are missing, runs `cargo build --release`, assembles
`Crayon.app` with `apple_app.sh`, and copies it to the chosen directory. If
`/Applications` cannot be written, it installs into `~/Applications` instead.
The bundle declares `.crayon`, `.cram`, and `.crapp` documents and gives all
three the Crayon app icon in Finder.

On Windows, `./package_windows.sh` builds `dist/Crayon-<version>.msi`; the
installer registers `.crayon` and `.cram` with Crayon, installs `crayon.ico`,
and uses it for both file types. On Linux, `./build_linux.sh` stages
`dist/linux-<arch>/` (binary, examples, `.desktop`, shared-mime-info XML, and
the app icon) plus a `.tar.gz`; copy that tree into a prefix and refresh
`update-mime-database`, `update-desktop-database`, and
`gtk-update-icon-cache` to get file-manager associations and icons.

### App Store / sandbox build

`apple_app.sh` signs `Crayon.app` with `assets/Crayon.entitlements`, which
enables the App Sandbox and user-selected read/write file access. The bundle
ID in `assets/Info.plist` is the placeholder `com.example.crayon`; set
`BUNDLE_ID` when assembling a real App Store build. For TestFlight/App Store
signing, set `CODESIGN_IDENTITY` to an Apple Distribution identity and
`PROVISIONING_PROFILE` to the downloaded provisioning profile:

```sh
BUNDLE_ID=com.yourcompany.crayon \
CODESIGN_IDENTITY="Apple Distribution: Your Name (TEAMID)" \
PROVISIONING_PROFILE=/path/to/Crayon.provisionprofile \
./apple_app.sh
```

Without `CODESIGN_IDENTITY`, the script uses an ad-hoc signature so the app
still runs locally with the sandbox enabled.

The sandbox grants access to a file the user selects, not to the folder around
it. A script opened from Finder can therefore read itself but not a module or
asset beside it. The first time Crayon runs such a script it asks for access to
the script's folder and remembers the choice as a security-scoped bookmark, so
`require`, `dofile`, and relative asset paths work on later launches. Scripts
in `Documents/Crayon`, bundled examples, and unsandboxed Windows/Linux/Homebrew
builds need no such grant.

`--paper subtle|parchment|none` selects the background for that launch. Omit
the flag to use the paper chosen in Crayon's Settings (initially `subtle`, a
light texture close to white). `parchment` is the richer, warmer paper; `none`
is a plain white field. An explicit flag overrides the saved choice without
changing it.

Use `cargo run -- --help` for the full command-line reference.

Each document lives in its own window, and each window is one sheet of paper:
the front is the drawing, the back is an editor for that window's script. ESC
flips the page around its vertical centre with a 3D turn. Leaving the editor
runs the buffer on a fresh page, so the drawing appears on the front.

- With no script, Crayon opens a resizable welcome window with New Crayon,
  New Lua, Open…, Settings, and **Open in Finder** (Open Folder on Windows and
  Linux), which shows the user scripts folder, plus two columns: **Your
  scripts** from `Documents/Crayon` and **Included** (bundled games, the
  tutorial, and the Lua API Reference). On macOS, writable user-script rows
  have a share icon that opens the system share sheet with a `.cram` archive of
  the project. Included scripts run
  read-only; editing one copies it and its `<name>.*` assets into
  `Documents/Crayon` before the editor switches to the copy.
- **New Crayon** and **New Lua** create a unique file in the app's
  `Documents/Crayon` folder (`~/Documents/Crayon`; the container's Documents
  folder in the App Sandbox) and open it in the editor, so the document already
  has a path before you save. Crayon's own data lives in
  `~/Library/Application Support/Crayon`.
- A script passed on the command line runs immediately in its window and starts
  on the drawing front; ESC edits that script.
- **New Crayon** (Cmd/Ctrl+N), **New Lua** (Shift+Cmd/Ctrl+N), **Open…**
  (Cmd/Ctrl+O), and double-clicked documents each open a new window. Opening a
  file that is already open focuses that window instead.
- Only the focused window runs. Unfocused windows freeze on their last frame
  and their audio stops until you return. Script-created menus follow the
  focused window. Settings can keep every window running while Crayon is the
  active app.
- **Editor and runner menus differ.** On the editor side the menu bar shows
  File, Insert, and Help. While the drawing is running those are hidden so the
  script's own menus have the space; pressing ESC returns them.
- **Help > Crayon Manual** opens a scrollable guide that introduces programming,
  explains the language with tables and examples, and walks through an animated
  house-and-family scene. **Help > Lua API Reference** opens the complete Lua
  API reference. Both are written in Markdown, rendered in their own windows,
  and localized with the app language (English fallback).
- **Settings…** (Cmd+,) opens the native macOS Settings window. Every change
  applies to all open windows immediately and saves automatically; there are
  no OK or Cancel buttons. Choose the paper texture, gamepad, audio output,
  editor text size, whether unfocused windows keep running, and master music
  and sound-effect volumes.
- Each window has its own editor (line numbers, syntax colours, selection,
  undo/redo, clipboard) and settings. Cmd/Ctrl+S saves that
  window's file, Cmd/Ctrl+Z undoes (Shift adds redo), Cmd/Ctrl+C/V/X/A
  handle the clipboard and select all, and Cmd/Ctrl+F opens the Find bar
  (Enter next, Shift+Enter previous, Esc closes). Cmd/Ctrl+Alt+F opens the
  two-row Search & Replace bar; Tab switches fields, Enter replaces in the
  replacement field, and the right-hand **Replace** and **Replace All** buttons
  edit the buffer (Replace All is one undo step). Tab and Shift+Tab indent and
  outdent the caret line or the selected lines as one undo step; typing a block
  closer (`end`, `until`, `else`, `elseif`) first on an indented line aligns it
  with its opener. The mouse can place the caret, drag a selection, and scroll.
- **Insert** on the editor side provides:
  - **Color Picker…** (macOS) — choose a color and insert its `#RRGGBB`.
  - **Color by Name…** (macOS) — a searchable palette of the X11 colors, one
    entry per unique color with a hex label; selecting inserts the color name.
  - **Language** — runnable control-flow templates for the current file.
  - **Graphics** — flat geometric drawing calls (`pen`, `line`, `circle`,
    `floodfill`, `drawtext`, …).
  - **Sound** — flat play calls (`playmusic`, `playsound`, `playnote`).
  - **Animation** — flat flipbook calls (`flipon`, `flip`, `flipoff`, `fps`).
  - **Others** — settings, PNG export, keyboard/mouse/gamepad input, and the
    Lua-only `text.*`/`canvas.*` helpers.
  `.crayon` snippets use the script's custom keywords and commands; `.lua`
  snippets are canonical. Block templates place the caret inside.
  Insertions replace any selection and undo in one step.
- **Save** and **Save As…** target the focused window. **Export Cram…**
  writes the script and its `<script>.*` assets into one `.cram` archive.
  **Import Cram…** unpacks a `.cram` into `Documents/Crayon` and opens its
  script; if a file name already exists, the dialog offers Replace, Keep Both
  (the imported project is renamed and references can be rewritten), or
  Cancel. Both commands are available from the File menu and the tray, and
  `.cram` files open through the same path. **Share…** (macOS)
  opens the system share sheet for a writable user script, sending a `.cram`
  archive of the script and its `<script>.*` assets; if the buffer has unsaved
  edits it asks to save first. **Rename…** opens a
  docked prompt with the current file name selected (Enter renames, Esc
  cancels); changing `.crayon`/`.lua` switches the editor language. **Delete…**
  confirms, removes the script and its `<script>.*` assets, and closes the
  window. These commands only apply to writable scripts in `Documents/Crayon`
  and are disabled otherwise; Rename leaves asset files in place, and Delete
  keeps exported `.cram` archives. **Close Window**
  (Cmd/Ctrl+W) offers to save that window if it has unsaved edits, then closes
  it. On macOS the app stays running with no windows (the Dock icon, New, or
  Open reopens one); on other platforms closing the last window quits.
  **Quit** (Cmd+Q) asks about every modified window in turn and aborts on
  Cancel.
- If a run fails, that window flips back to its editor, the offending line is
  tinted red, and the explanation appears in a full-size panel below that line.
  Errors without a source line appear in a bottom panel.
- ESC is reserved for the flip and is not delivered to scripts.

## Sharing a project (`.cram`)

A `.cram` (CRayon ProgrAM) is a flat zip holding one script and the files whose
names start with `<script_stem>.` (`trail.lua`, `trail.mid`, `trail.gui.lua`).
Export from **File > Export Cram…**; import with **File > Import Cram…**,
**File > Open…**, or by opening the `.cram` from Finder, Explorer, or a file
manager. The archive comment holds a NUL-terminated description (the script
name) so a renamed archive can still be understood.

Imports are deliberately strict: folders, nested paths, `..`, links, duplicate
names, encrypted entries, and names that are unsafe on any supported platform
are rejected before anything is written. All files are staged inside
`Documents/Crayon` and committed together, with rollback on failure. On a name
collision the app asks: **Replace** (existing files are backed up during the
commit), **Keep Both** (the imported project becomes `<stem>-2`, and its scripts
can have references rewritten to the new names), or **Cancel**. A file open in
another window is never replaced.

The format is documented in [docs/CRAM.md](docs/CRAM.md).

Piped stdin still runs commands quietly without opening an editor. On macOS,
closing the last window leaves the app running (Cmd+Q quits). Scripts can also
call `os.exit()`.

## Sample scripts

| File | What it is | Controls |
|---|---|---|
| `f1.lua` | CRAYON GP, a pseudo-3D F1 racer | Space starts; arrows or A–D steer; Up/W throttle; Down/S brake; R restarts |
| `3d.lua` | Wolfenstein-style raycast dungeon with sliding doors, guards, textured walls, props, a minimap, and a pistol | WASD/arrows or left stick move; Q/E or right stick turn; Shift or L-stick click run; Space or A/B/RT fire; Start/R restart; Select map; Y help |
| `nibbles.lua` | Nibbles / Snake | Space or Enter starts; arrows or WASD steer |
| `bomberman.lua` | Grid bomb-'em-up with power-ups | Arrows or WASD move; Space drops a bomb; P pauses; R restarts; gamepad D-pad + A/B |
| `solitaire.lua` | Klondike solitaire with drag-and-drop, persistent options/best scores, native menus, music, sound, and a full-screen fireworks win | Drag a card/sequence or click to select then click a destination; double-click to auto-move; Z undo; R new game; M music; S sound; Q quit |
| `gorilla.lua` | QBasic Gorillas port with arc-drawn gorillas, native menu, text, music, and sound | Space starts/fires; Up/Down aim; Left/Right power; Shift ×5; P pause; Game menu for sound, music, gravity, and new games |
| `paint.lua` | Interactive paint program | Mouse draws; click the palette and width bar |
| `text.crayon` | Flat `drawtext` terminal demo | None; draws once |
| `train.crayon` | Tiny animated steam train, meant as a first `.crayon` read-along | Space toots the whistle |
| `locomotive.crayon` | Static locomotive scene that uses every drawing primitive at least once | None; draws once |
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
flipon(60)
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

- [API.md](docs/API.md) — the complete Lua API (drawing, colors, pages, input,
  audio, gamepad)
- [CRAYONLANG.md](docs/CRAYONLANG.md) — the `.crayon` language
- [CRAM.md](docs/CRAM.md) — the `.cram` project interchange format
- [LOCALIZATION.md](docs/LOCALIZATION.md) — app and `.crayon` locales
- `help()` or `help("dot")` from a running script

### Settings

`setting()` stores persistent per-script values in
`~/Library/Application Support/Crayon/settings/<hash>.toml`; the untitled editor script uses the
`<console>` file. `setting()` lists keys, `setting(key)` reads one (or `nil`), and
`setting(key, value)` writes one; `nil` removes it. Values can be booleans,
finite numbers, strings, and nested tables.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
```

`setting` is a flat function, so `.crayon` can use it too: `setting volume 0.7`.

### App preferences

On macOS, **Crayon > Settings…** (Cmd+,) opens a single auto-saving pane.
Choices apply to every open window at once and are stored in
`~/Library/Application Support/Crayon/preferences.toml`; new windows inherit them. The pane controls:

- **Paper** — the default texture. It is the light `subtle` paper internally
  and on the command line; the other choices are **Parchment** and
  **Plain white**.
- **Gamepad** — **Any Gamepad** (the first connected controller) or a specific
  controller. Selection falls back to the first connected pad if the saved one
  is not available.
- **Audio Output** — **System Default** or a named output device. Missing
  devices fall back to the default and are reported; music restarts on the new
  device when it was playing.
- **Editor Text Size** — Small, Medium, or Large for every editor.
- **Keep running when unfocused** — when on, all windows keep running while
  Crayon is the active app (input and menus still follow the focused window);
  when off, only the focused window runs and unfocused audio stops.
- **Music** and **Sound Effects** — master volumes that multiply each script's
  own volumes.

### Localization

A `.crayon` script can define its own vocabulary in a leading comment block:

```crayon
-- version 2
-- translate circle cercle
-- translate pen crayon

crayon #e63946 8
cercle 800 600 220
```

```crayon
-- version 2
-- translate circle круг
-- translate pen карандаш

карандаш #e63946 8
круг 800 600 220
```

`-- version <n>` freezes the API surface: versions 1 and 2 are supported, no
version means version 1, and unknown versions are errors. Version 2 adds the
`language()` call and the `ellipse`/`fullellipse` commands (with `oval`/`fulloval`
English aliases); in version 1 those names are not reserved and can be
variables. `-- translate <canonical> <word>` gives a keyword,
primary command, or argument-value word a single-token custom spelling. Custom
words are reserved and cannot be variables; a translated concept's English name
is rejected with a suggestion, while untranslated concepts stay English.
`-- locale` has been removed and is a migration error.

`fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, and `fi` are
embedded as app UI translations and as the source the editor uses to generate
translate blocks.

- New Crayon documents and the localized tutorials get `-- version 2` and the
  complete vocabulary block for the app language.
- Lua (`.lua`) recognizes only `-- version`; `-- translate`/`-- locale` are
  ordinary comments. `.lua` stays English-only for code words.
- Key names, gamepad buttons/axes, mouse buttons, and text styles can be
  customized with `-- translate` (`touche espace`, `dessinertexte "..." gras`);
  colors and note names stay canonical English.
- Variable names may use Unicode. Cyrillic `счёт`, `центр_x`, and similar names
  are converted to stable internal names and shown back in errors; ASCII names
  and `.lua` scripts are unchanged.
- The app UI language follows the macOS system language and can be changed in
  Settings (**Language**) or with `--locale fr` (or `es`, `it`, `de`, `ru`,
  `nl`, `pt`, `nb`, `sv`, `da`, `fi`). It is independent of a script's directive.
- Additional languages and wording overrides can be placed in
  `~/Library/Application Support/Crayon/locales/*.toml`. They are read at startup; see
  [docs/LOCALIZATION.md](docs/LOCALIZATION.md).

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

In the windowed editor, an error with a source line appears in a full-size
panel directly below that line. The message wraps to the code width and the
following lines shift down. Errors without a source line, and other errors such
as save failures or warnings, appear in a bottom-docked panel styled the same
way; the newest one is shown. That panel never takes more than half the editor
height, and longer messages scroll inside it with the wheel, trackpad, or its
own scrollbar. Errors already shown inline are not repeated below, and normal
`print`/`help` output is not displayed in the window (it is printed to the
terminal for command-line launches). Clicking the inline panel copies the whole
error message to the clipboard and briefly tints the panel to confirm; the
bottom-docked panel is not clickable.

Ordinary Lua errors keep their script location:

```text
f1.lua:42: attempt to index a nil value (global 'car')
```

Syntax errors are reported as `Syntax error: ...`. `.crayon` line numbers refer
to the original `.crayon` file; commands typed on stdin are reported as
`stdin`, and the untitled editor script as `console`.

## Assets

- `assets/x11-colors.txt` — named-color table (from the X.org X11 `rgb.txt`).
- `assets/SC-55 SoundFont v1.2b.sf2` — SoundFont used for MIDI music.
- `assets/NotoSans*.ttf` — embedded text fonts: Mono, SC/JP/KR CJK fallback,
  and Color Emoji.
- `br.mid` — example MIDI file.

Third-party assets retain their original terms; see
[assets/README.md](assets/README.md).

## Project layout

- `src/` — Rust engine: rendering, canvas, brush, paper, Lua API, audio, input
- `assets/` — color table and SoundFont
- `*.lua` — sample scripts
- `docs/API.md`, `docs/CRAYONLANG.md`, `docs/LOCALIZATION.md`, `CLAUDE.md` — documentation

## Homebrew packaging

`package_brew.sh` packages the complete source tree (including assets, docs,
examples, and translations) and generates a Homebrew formula:

```sh
./package_brew.sh                    # writes dist/crayon-<version>.tar.gz + dist/crayon.rb
./package_brew.sh --tap local/crayon # also copy the formula into a local tap
brew install --build-from-source local/crayon/crayon
```

The default formula uses a `file://` URL for local installation. To publish it,
upload the generated tarball and regenerate the formula with
`--url https://…/crayon-<version>.tar.gz`; the script recomputes the SHA-256.
The first Homebrew build installs Homebrew's Rust toolchain if needed.

## Testing

```sh
cargo test
```

## License

MIT © 2026 Sylvain Saucier. See [LICENSE](LICENSE).

The MIT license covers the source code. Third-party assets in `assets/` retain
their own terms.
