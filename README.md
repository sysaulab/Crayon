# Crayon

Crayon is a desktop drawing app that renders crayon strokes on textured paper.
Drawings are animated with Lua scripts, or with `.crayon`, a small language for
kids that transpiles to Lua. Applications are packaged as `.crapp` projects.
The repository includes playable `.crapp` examples, including a pseudo-3D
Formula 1 racer and a Wolfenstein-style raycast dungeon.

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
- **`.crapp` projects** — the first-class, cross-platform application format:
  a manifest-prelude container with a project tree, a structured Details form,
  and a runnable entry script. The editor shows files/assets on the left and
  the current file (or form) on the right; ESC runs the manifest entry.
  Manifest bytes are never shown as TOML.
- **Project-first workflow** — Crayon opens a kids-friendly List of Projects.
  Bundled examples, tutorials, and the manual are included, and the editor
  works on whole applications rather than loose files. Legacy `.cram` archives
  can be imported and become `.crapp` projects.
- **Flipbook animation** — double-buffered frames with `flipon(fps)` and
  `flip()`.
- **X11 colors and hex** — every X11 color name plus `#RGB`/`#RRGGBB`, from one
  editable table.
- **Audio** — MIDI playback via a SoundFont, plus sample and note effects.
- **Text & variable-font typography** — an embedded Noto Sans Mono variable
  font rasterized with `swash`: flat `drawtext` for `.crayon` and a full
  `text.*` API with weight/width axes, measurement, and a terminal cursor. Embedded Noto Sans SC/JP/KR fonts provide Chinese, Japanese, and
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
  document language and script vocabulary, replace the selection, and are a
  single undo step.
- **Two-sided page** — the drawing is the front of a sheet of paper; the back
  is a full editor with line numbers, syntax colours, selection, undo/redo,
  clipboard, and mouse editing. The editor fills the window at native
  resolution (the drawing keeps its fixed canvas), with pixel-smooth scrolling,
  momentum, and a draggable scrollbar. ESC flips between them with a 3D page
  turn, and leaving the editor runs the project's entry script.
- **Per-project settings** — `setting()` persists values in the platform's
  Crayon data folder (`~/Library/Application Support/Crayon` on macOS,
  `%APPDATA%\Crayon` on Windows, `$XDG_DATA_HOME/crayon` on Linux), keyed by
  the project path (or `<console>` for an untitled buffer).
- **wgpu + winit** — native desktop windowing and GPU rendering.
- **One config module** — paper texture, brightness, brush opacity, canvas
  resolution, pacing, and audio defaults are all constants in `src/config.rs`.
  The canvas resolution is in physical pixels (default 1600×1200); the window
  is sized so it maps 1:1 on the current display when it fits, and is clamped
  to a usable minimum or the monitor size otherwise.

## Requirements

- Stable Rust (edition 2021)
- A GPU/driver supported by `wgpu`
- A desktop session with a windowing system supported by `winit`
- The `assets/` directory is optional at runtime: it can supply an edited
  color table and the resources used when building installers. Fonts, the
  SoundFont, the manual, and the default color table and locales are compiled
  into the binary

## Build and run

```sh
cargo build
cargo run                                  # open the List of Projects
cargo run -- path/to/app.crapp             # open and run a project
cargo run --release -- path/to/app.crapp   # smoother frame rate
cargo run -- path/to/script.crayon         # run a loose script (compatibility path)
cargo run -- path/to/script.lua            # run a loose Lua script
cargo run -- --pack-crapp examples/crapp/hello /tmp/hello.crapp  # build a container
cargo run -- /tmp/hello.crapp              # run the packed project
cargo run -- --crayon-to-lua my_drawing.crayon my_drawing.lua  # transpile only
cargo run -- --paper parchment path/to/app.crapp  # warm, visibly textured paper
cargo run -- --paper none path/to/app.crapp       # plain white, no texture
cargo run -- --locale fr                   # French app UI for this launch
cargo run -- --locale zh                   # Simplified Chinese UI
cargo run -- --locale ja                   # Japanese UI
cargo run -- --locale ko                   # Korean UI
```

With no argument, the welcome screen lists **My projects**
(`Documents/Crayon/*.crapp`), **Included projects** from
`examples/crapp/<stem>/`, and **Learn** (the localized tutorial and the
manual). **Play** runs a bundled project read-only; **Edit** copies it into
`Documents/Crayon` and opens the copy. A `.cram` passed on the command line is
still accepted and converted to a `.crapp`.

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
The bundle declares `.crapp` applications, `.crayon` scripts, and legacy
`.cram` archives, and gives all three the Crayon app icon in Finder.

On Windows, `./package_windows.sh` builds `dist/Crayon-<version>.msi`; the
installer registers `.crapp`, `.crayon`, and legacy `.cram` with Crayon,
installs `crayon.ico`, and uses it for all three types. On Linux,
`./build_linux.sh` stages `dist/linux-<arch>/` (binary, examples, `.desktop`,
shared-mime-info XML, and the app icon) plus a `.tar.gz`; copy that tree into a
prefix and refresh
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
in `Documents/Crayon`, bundled examples, and unsandboxed Windows/Linux builds
need no such grant.

`--paper subtle|parchment|none` selects the background for that launch. Omit
the flag to use the paper chosen in Crayon's Settings (initially `subtle`, a
light texture close to white). `parchment` is the richer, warmer paper; `none`
is a plain white field. An explicit flag overrides the saved choice without
changing it.

Use `cargo run -- --help` for the full command-line reference.

Each document lives in its own window, and each window is one sheet of paper:
the front is the running project, and the back is the project editor (file tree
on the left, the current file or Details on the right). ESC flips the page
around its vertical centre with a 3D turn. Leaving the editor runs the
project's entry on a fresh page, so the drawing appears on the front.

- With no argument, Crayon opens a kids-friendly **List of Projects** drawn on
  the paper background: **New Project**, **Open**, **Settings**, and **Open in
  Finder** (**Open Folder** on Windows/Linux), followed by **My projects**
  (`Documents/Crayon/*.crapp`),
  **Included projects** (read-only sources under `examples/crapp/<stem>/`), and
  **Learn** (Tutorial and Manual). Selecting a project shows its details and
  Play / Edit / Share / Delete actions. Play runs a bundled project read-only;
  Edit copies it into `Documents/Crayon` and opens the copy.
- **New Project** creates a unique `untitled*.crapp` in the app's
  `Documents/Crayon` folder (`~/Documents/Crayon`; the container's Documents
  folder in the App Sandbox) and opens its project editor. Crayon's own data
  lives in the platform app-data folder (`~/Library/Application Support/Crayon`
  on macOS, `%APPDATA%\Crayon` on Windows, `$XDG_DATA_HOME/crayon` on Linux).
- A `.crapp` passed on the command line or opened from Finder/Explorer runs its
  manifest entry immediately in its window; ESC opens that project's editor.
  Loose `.crayon` and `.lua` files remain runnable from the command line, a
  pipe, or Finder as a compatibility path, but the welcome screen and Open
  dialog list projects.
- **Open…** (Cmd/Ctrl+O), **Import Cram…** (Cmd/Ctrl+Shift+O), **Tutorial**,
  and double-clicked `.crapp` documents each open a new window. Opening a
  project that is already open focuses that window instead.
- Only the focused window runs. Unfocused windows freeze on their last frame
  and their audio stops until you return. Script-created menus follow the
  focused window. Settings can keep every window running while Crayon is the
  active app.
- **Editor and runner menus differ.** On the editor side the menu bar shows
  File, Edit, Insert, and Help. While the drawing is running those are hidden
  so the project's own menus have the space; pressing ESC returns them. The bar
  follows the focused window.
- **Help > Crayon Manual** opens a scrollable guide that introduces programming,
  explains the language with tables and examples, and walks through an animated
  house-and-family scene. **Help > Lua API Reference** opens the complete Lua
  API reference. Both are written in Markdown, rendered in their own windows,
  and localized with the app language (English fallback).
- **Settings…** opens the native auto-saving Settings window: **Crayon >
  Settings…** (Cmd+,) on macOS, or the tray's **Settings** on Windows and
  Linux. Every change applies to all open windows immediately; there are no OK
  or Cancel buttons. Choose the paper texture, gamepad, audio output,
  editor text size, whether unfocused windows keep running, and master music
  and sound-effect volumes.
- Each window has its own editor (line numbers, syntax colours, selection,
  undo/redo, clipboard) and project settings. Cmd/Ctrl+S saves that window's
  whole project, Cmd/Ctrl+Z undoes (Shift adds redo), Cmd/Ctrl+C/V/X/A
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
- **Save** and **Save As…** write the whole `.crapp` container (every open
  file buffer). **Import Cram…** converts a legacy `.cram` archive into a
  `.crapp` in `Documents/Crayon` and opens it; on a name collision the dialog
  offers Replace, Keep Both (`<stem>-2.crapp`), or Cancel. Modern saving,
  sharing, and renaming all use `.crapp`. **Share…** (macOS) opens the system
  share sheet for a writable user project; if it has unsaved edits it asks to
  save first. **Rename…** and **Delete…** apply to the project file
  in `Documents/Crayon` and are disabled for bundled projects. **Close Window**
  (Cmd/Ctrl+W) offers to save that window if it has unsaved edits, then closes
  it. On macOS the app stays running with no windows (the Dock icon, New, or
  Open reopens one); on other platforms closing the last window quits.
  **Quit** (Cmd+Q) asks about every modified window in turn and aborts on
  Cancel.
- If a run fails, that window flips back to its editor, the offending entry
  file is opened, the line is tinted red, and the explanation appears in a
  full-size panel below it. Errors without a source line appear in a bottom
  panel.
- ESC is reserved for the flip and is not delivered to scripts.

## Projects (`.crapp`)

A `.crapp` is a self-contained application: a TOML manifest prelude, a
terminator byte, and a ZIP of the project's files. The manifest holds the app
id, name, version, description, `api_version`, entry file, optional icon, and
optional locale vocabulary. The project editor shows the file tree on the left
and the current file (or **Details** form) on the right. The manifest `entry`
runs on the drawing front; assets, `dofile`, and `require` resolve from a
private extracted run cache.

Bundled projects are read-only source directories under
`examples/crapp/<stem>/`: `manifest.toml` is the manifest and every other file
becomes an archive entry. **Play** runs one directly; **Edit** copies it into
`Documents/Crayon` as a real `.crapp`. Build a container with:

```sh
cargo run -- --pack-crapp examples/crapp/hello hello.crapp
```

Legacy `.cram` archives are import-only: **File > Import Cram…**, opening one
from Finder/Explorer, or passing it on the command line validates it, converts
it to a `.crapp` in `Documents/Crayon`, and opens it. Export and sharing use
`.crapp`. The container and source-directory format is documented in
[docs/CRAPP.md](docs/CRAPP.md); the import format in
[docs/CRAM.md](docs/CRAM.md).

Piped stdin still runs commands quietly without opening an editor. On macOS,
closing the last window leaves the app running (Cmd+Q quits). Lua scripts can
also call `os.exit()`; `.crayon` scripts cannot.

## Bundled projects

Every project below lives under `examples/crapp/<stem>/`. Games and demos
appear in the welcome screen's **Included projects**; the tutorials appear
under **Learn**.

| Project | Entry | What it is | Controls |
|---|---|---|---|
| `F1` | `F1.lua` | Pseudo-3D OutRun-style Formula 1 racer | Space starts; arrows or A–D steer; Up/W throttle; Down/S brake; R restarts |
| `Wolf` | `Wolf.lua` | Wolfenstein-style raycasting dungeon | WASD/arrows or left stick move; Q/E or right stick turn; Shift or L-stick click run; Space or A/B/RT fire; M/Select map; H/Y help; R/Start restart |
| `Bomberman` | `Bomberman.lua` | Grid bomb-'em-up | Arrows/WASD move; Space drops a bomb; P pauses; R restarts; gamepad D-pad + A/B |
| `Nibbles` | `Nibbles.lua` | Snake through a maze | Space/Enter starts; arrows/WASD steer |
| `Solitaire` | `Solitaire.lua` | Klondike with drag-and-drop and undo | Drag or click to move; double-click auto-moves; Z undo; R new game; M music; S sound; Q quit |
| `Gorilla` | `Gorilla.lua` | QBasic Gorillas artillery duel | Space starts/fires; Up/Down aim; Left/Right power; Shift ×5; P pause; Game menu for sound, music, gravity, and new games |
| `Pong` | `Pong.lua` | Classic paddle duel, written as a first Lua program | Up/Down or W/S; Space/Enter starts; P pauses; R restarts; T returns to the title |
| `Galaga` | `Galaga.lua` | Procedural arcade space shooter | Left/Right or A/D move; Space fires; P/Start pauses; Game menu for new game, pause, and high score reset |
| `Lander` | `Lander.lua` | Lunar-module touchdown game | W/Up or gamepad A/LT/RT thrusts; A/D or Left/Right rotates; R or Space restarts or moves to the next terrain |
| `Trail` | `Trail.lua` | Small Oregon-Trail-style journey | Mouse or Left/Right chooses a side; Space/Enter/click advances |
| `Paint` | `Paint.lua` | Paint program with palette and brush sizes | Mouse draws; click the palette and width bar |
| `Demo` | `Demo.lua` | CRAYON-90 wax-crayon demoscene with 3D shapes and chiptune | Arrows rotate; Space toggles wireframe; M toggles audio; P saves a PNG; Q quits |
| `Emoji` | `Emoji.lua` | Clickable color-emoji showcase | Click/Space releases an emoji; Left/Right or 1–6 switch themes; R resets; Q quits |
| `Logo` | `Logo.lua` | Kid-friendly Logo turtle driven by typed commands | Type commands in the bottom bar; Enter runs; Ctrl+Z undoes |
| `Music` | `Music.lua` | MIDI player for the files beside the project | Up/Down select; Enter/Space plays or stops; S stops |
| `hello` | `main.crayon` | Smallest project: draws a sun and a house | None; draws once |
| `tutorial-<code>` | `tutorial.<code>.crayon` | Guided first `.crayon` project in each bundled UI language | None; animated read-along |

The heavier games are smoothest with an optimized build, e.g.
`cargo run --release -- path/to/app.crapp`; the debug build is several times
slower (the 3D raycaster fills most of the canvas twice per frame).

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
- [CRAPP.md](docs/CRAPP.md) — the `.crapp` container and project directory
- [CRAM.md](docs/CRAM.md) — legacy `.cram` import (converted to `.crapp`)
- [LOCALIZATION.md](docs/LOCALIZATION.md) — app and `.crayon` locales
- `help()` or `help("dot")` from a running script

### Settings

`setting()` stores persistent per-project values in
`<app data>/settings/<hash>.toml`; an untitled buffer uses the `<console>`
file. `setting()` lists keys, `setting(key)` reads one (or `nil`), and
`setting(key, value)` writes one; `nil` removes it. Values can be booleans,
finite numbers, strings, and nested tables.

```lua
setting("volume", 0.7)
local volume = setting("volume") or 0.7
```

`setting` is a flat function, so `.crayon` can use it too: `setting volume 0.7`.

### App preferences

**Crayon > Settings…** (Cmd+, on macOS; the tray's **Settings** on Windows and
Linux) opens a single auto-saving pane. Choices apply to every open window at
once and are stored in the app data folder's `preferences.toml`; new windows
inherit them. The pane controls:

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
- **Music** and **Sound Effects** — master volumes that multiply each
  project's own volumes.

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

For a `.crapp` project, the manifest's `api_version` (`1` or `2`) selects the
API surface for every script in the project; the `-- version` directive in
project scripts is deprecated and ignored. A project can also declare its
vocabulary once in `[localization.language]`; those aliases are applied to
every script when the project runs. Loose scripts use `-- version <n>` and
`-- translate` blocks: versions 1 and 2 are supported, no version means
version 1, and unknown versions are errors. Version 2 adds the
`language()` call and the `ellipse`/`fullellipse` commands (with `oval`/`fulloval`
English aliases); in version 1 those names are not reserved and can be
variables. `-- translate <canonical> <word>` gives a keyword,
primary command, or argument-value word a single-token custom spelling. Custom
words are reserved and cannot be variables; a translated concept's English name
is rejected with a suggestion, while untranslated concepts stay English.
`-- locale` has been removed and is a migration error.

`en`, `fr`, `es`, `it`, `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`,
`ja`, and `ko` are embedded as app UI translations and as the source the editor
uses to generate translate blocks.

- New projects use manifest `api_version = 2` (and no `-- version` directive);
  localized starters still carry the complete vocabulary block.
- A loose Lua (`.lua`) file recognizes only `-- version`; `-- translate` and
  `-- locale` are ordinary comments. Inside a project, the manifest supplies
  the API version and vocabulary. `.lua` code words stay English-only.
- Key names, gamepad buttons/axes, mouse buttons, and text styles can be
  customized with `-- translate` (`touche espace`, `dessinertexte "..." gras`);
  colors and note names stay canonical English.
- Variable names may use Unicode. Cyrillic `счёт`, `центр_x`, and similar names
  are converted to stable internal names and shown back in errors; ASCII names
  and `.lua` scripts are unchanged.
- The app UI language follows the system language (macOS preferred languages,
  the Windows UI language, or `LC_ALL`/`LC_MESSAGES`/`LANG` on Linux) and can
  be changed in Settings (**Language**) or with `--locale fr` (or `es`, `it`,
  `de`, `ru`, `nl`, `pt`, `nb`, `sv`, `da`, `fi`, `zh`, `ja`, `ko`). It is
  independent of a script's vocabulary.
- Additional languages and wording overrides can be placed in the app data
  folder's `locales/*.toml`. They are read at startup; see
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
F1.lua:42: attempt to index a nil value (global 'car')
```

Syntax errors are reported as `Syntax error: ...`. `.crayon` line numbers refer
to the original `.crayon` file; commands typed on stdin are reported as
`stdin`, and an untitled buffer as `console`.

## Assets

- `assets/x11-colors.txt` — named-color table (from the X.org X11 `rgb.txt`).
- `assets/SC-55 SoundFont v1.2b.sf2` — SoundFont used for MIDI music.
- `assets/NotoSans*.ttf` and `assets/NotoColorEmoji-Regular.ttf` — embedded text
  fonts: Mono, SC/JP/KR CJK fallback, and Color Emoji.
- `assets/locales/*.toml` — embedded app and script-vocabulary translations.
- `assets/manual*.md` — localized Crayon manuals.
- `assets/my song.mid` and `assets/pop.wav` — tiny audio assets used by tests,
  documentation, and starters.
- `examples/crapp/Music/*.mid` — sample songs for the bundled Music project.

Third-party assets retain their original terms; see
[assets/README.md](assets/README.md).

## Project layout

- `src/` — Rust engine: rendering, canvas, brush, paper, Lua API, project
  container, editor, audio, input, localization
- `assets/` — color table, fonts, SoundFont, locales, manuals, app metadata
- `examples/crapp/` — bundled project sources (`manifest.toml` plus files)
- `docs/` — API, `.crayon`, `.crapp`, legacy `.cram`, and localization docs
- `packaging/`, `apple_app.sh`, `install-macos-app.sh`, `package_windows.sh`,
  `build_linux.sh`, `build_universal.sh` — platform packaging
- `CLAUDE.md` — architecture notes for contributors

## Packaging

- `./install-macos-app.sh` — build and install `Crayon.app` locally.
- `./build_universal.sh` — build a universal (x86_64 + arm64) macOS app bundle.
- `./package_windows.sh` — build the Windows `.msi` installer.
- `./build_linux.sh [check|build]` — build Linux binaries inside Docker and
  stage the distributable tree.

## Testing

```sh
cargo fmt --check
cargo clippy
cargo test
```

## License

MIT © 2026 Sylvain Saucier. See [LICENSE](LICENSE).

The MIT license covers the source code. Third-party assets in `assets/` retain
their own terms.
