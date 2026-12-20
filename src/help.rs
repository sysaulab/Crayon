pub const HELP_TEXT: &str = r##"
Crayon API reference

DRAWING
  line(x1,y1,x2,y2[,color])    circle(cx,cy,r[,color])    dot(x,y[,color])
  rectangle(x,y,w,h[,color])   fullrectangle(x,y,w,h[,color])
  arc(cx,cy,r,a0,a1[,color])   -- degrees
  ellipse(cx,cy,rx,ry[,color]) fullellipse(cx,cy,rx,ry[,color])
  polygon(x1,y1, x2,y2, x3,y3, ...[,color])   closed outline
  fullpolygon(x1,y1, x2,y2, ...[,color])   filled polygon
  blot(x,y[,color])    one faint stamp (build your own strokes)
  plot(x,y[,color])    alias for dot
  floodfill(x,y[,color])
  drawimage("a.png", x, y[, w[, h]])   local project image (API v2)
  clear([color])

PEN
  pen("red")        set color: any X11 name (red, skyblue,
                    light goldenrod yellow, gray42, ...)
                    or hex: "#f00", "#FF0000"
  pen("red", 8)     set color and width
  thickness(8)      set width 1..24

TEXT  (embedded Noto Sans Mono + SC/JP/KR CJK + Noto Color Emoji)
  drawtext("hello")       terminal print; advances down the page
  drawtext("hi", "bold", "red")
  drawtext("Hi 😀🇨🇦")     color emoji are shaped and use their own palette
  drawtext("你好 こんにちは 안녕하세요")  Han=SC, kana=JP, Hangul=KR
  text.print(str[,opts])  draw at cursor, advance horizontally
  text.println([str])     print then move to the next line
  text.draw(str,x,y[,opts])  draw without moving the cursor
  text.at(x,y)            move cursor and left margin
  text.newline(n?)        move down n lines (default 1)
  text.pos()              -> x, y
  text.attributes(opts)   merge persistent defaults
  text.reset()            restore defaults and cursor
  text.measure(str[,opts]) -> width, height
  opts: {size=18, weight=400, width=100, italic=false,
         underline=false, line_height=1.25, letter_spacing=0,
         color="red"}
  styles: bold italic thin light medium semibold heavy black
          condensed expanded underline
  color defaults to the active pen color and does not tint emoji.

FLIPBOOK  (double buffering)
  flipon()         start double-buffering at the current fps (default 24)
  flipon(60)       ...or override the frame rate for this session
  flip()            present back buffer; new blank back ready; waits
                    until the next frame's deadline to resume
  flipoff()        exit; last presented frame becomes the canvas
  fps(n)            change frame rate at any time (1..240)
  A script is stopped with an error if it runs more than 2 seconds
  without yielding (for example, a loop that never calls flip()).

CANVAS
  canvas.speed(0..10)    default 6; 0 = instant, 10 = very slow
  canvas.reset(w, h)     resize all pages (clears everything)
  canvas.w()  canvas.h()   current size in pixels

MUSIC
  music.load(path)       load a song file
  music.play()           start or resume song
  music.pause()          pause song
  music.stop()           stop song
  music.loop(bool)       repeat song (true/false)
  music.tempo(n)         speed factor (1.0 = normal)
  music.volume(n)        volume (0.0..1.0)
  music.playing()        true while song is playing

SOUND
  sound.load(path)          load a sound or recorder note
  sound.play(snd, opts?)    play once ({ volume, pitch })
  sound.start(snd, opts?)   start a voice ({ volume, pitch, loop }) -> voice
  sound.pitch(voice, p)     adjust pitch ratio of a running voice
  sound.volume(voice, v)    adjust volume of a running voice
  sound.stop(voice?)        stop one voice or all voices

GAMEPAD
  gp(name)            true while held
  gpdown(name)        true on the step pressed
  gpup(name)          true on the step released
  gpaxis(name)        axis value (-1..1)
  gpconnected()       true when a controller is connected
  buttons: a b x y start select mode
           lt lt2 rt rt2 lthumb rthumb
           left right up down
  axes: leftx lefty rightx righty lt rt

OUTPUT
  savepng("out.png")

MENU  (Lua only — .crayon has no objects)
  menu.add("Tools")          top-level menu -> handle
  menu.submenu(parent, "Ink")    nested menu -> handle
  menu.item(parent, "Reset", opts?) -> handle
     opts: { on_click = function() ... end, checked = true,
              enabled = true, accelerator = "Ctrl+S" }
  menu.separator(parent)     divider -> handle
  menu.remove(handle)        remove an entry and its children
  menu.clear()               remove all script menus
  menu.set_enabled(handle, true/false)
  menu.set_checked(handle, true/false)   -- checkable items only
  menu.set_label(handle, "New label")

SETTINGS  (persistent, per script)
  setting()             list keys
  setting(key)          get value (nil if missing)
  setting(key, value)   set; nil removes
  language()            UI language code ("en", "fr", ...)  API version 2
  values: true/false, finite numbers, strings, tables
  file: ~/.crayon/settings/HASH.toml

EDITOR  (back of the page; ESC flips between drawing and editor)
  ESC               close Find if open; otherwise flip and run
  Cmd/Ctrl+,        open Settings (macOS)
  Help menu         Crayon Manual (macOS)
  Edit menu         Select All, Find
  Cmd/Ctrl+S        save the current script
  Cmd/Ctrl+Z        undo (Shift adds redo)
  Cmd/Ctrl+C/V/X    copy, paste, cut     Cmd/Ctrl+A select all
  Cmd/Ctrl+F        find; Enter next, Shift+Enter previous, Esc closes
  arrows, Home/End, PageUp/PageDown move; Shift selects
  Tab / Shift+Tab   indent / outdent the line or selection
  typing end/until/else/elseif first on a line outdents it
  mouse             click places the caret; drag selects; wheel scrolls

WINDOW & SCREEN
  mouse()                   cursor in canvas pixels
  mouse.window()            cursor in window pixels
  cursor(name)              pointer style; cursor() resets; none hides
  window.width()/height()   client area, physical pixels
  window.scale()            DPI scale factor
  window.focused()
  screen.width()/height()   primary monitor, logical points
  (canvas.w()/canvas.h() are canvas pixels)

ERRORS
  API mistakes name the function and argument:
    line: argument 3 (x2) must be a number, got string
    pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)

HELP
  help           this list
  help("music")  details on music or sound
"##;

pub fn help_text() -> &'static str {
    HELP_TEXT
}

pub fn help_topic_text(topic: &str) -> Option<&'static str> {
    let text = match topic {
        "line" => "line(x1, y1, x2, y2[, color])\n  Draw a straight line with the current pen. Color defaults to the pen.\n  Pacing applies: the crayon crawls along the line.",
        "circle" => "circle(cx, cy, r[, color])\n  Draw a circle outline (not filled). Color defaults to the pen.\n  Use fullcircle or fullellipse for solid areas.",
        "ellipse" | "oval" => "ellipse(cx, cy, rx, ry[, angle][, color])\n  Draw an ellipse outline (not filled). rx is the horizontal radius and\n  ry the vertical radius; angle rotates it in degrees; color defaults to the pen. oval() is an alias.\n  Use fullellipse for solid areas.",
        "arc" => "arc(cx, cy, r, start_deg, end_deg[, color])\n  0° is right, 90° is down. Color defaults to the pen. Example:\n    arc(400, 300, 200, 0, 180)  -- bottom half",
        "rectangle" => "rectangle(x, y, w, h[, color])\n  Rectangle outline. Origin is top-left; color defaults to the pen.",
        "polygon" => "polygon(x1, y1, x2, y2, x3, y3, ...[, color])\n  Closed outline through the points: consecutive points are joined\n  and the last one connects back to the first. Needs at least 3\n  points and an even number of arguments. Color defaults to the pen.\n  Example:\n    polygon(400, 100, 700, 500, 100, 500)",
        "fullpolygon" => "fullpolygon(x1, y1, x2, y2, x3, y3, ...[, color])\n  Filled polygon through the points (even-odd rule). Spans fill solid,\n  like fullrectangle. Needs at least 3 points; color defaults to the active\n  pen color.\n  Example:\n    fullpolygon(400, 100, 700, 500, 100, 500, 'coral')",
        "fullellipse" | "fulloval" => "fullellipse(cx, cy, rx, ry[, angle][, color])\n  Solid ellipse. rx is the horizontal radius and ry the vertical radius;\n  angle rotates it in degrees; color defaults to the pen. fulloval() is an alias.\n  Example:\n    fullellipse(400, 300, 100, 60, 'coral')",
        "fullrectangle" | "fullrect" | "fill_rect" => "fullrectangle(x, y, w, h[, color])\n  Solid rectangle. Rows are filled directly; color defaults to the pen.",
        "floodfill" => "floodfill(x, y[, color])\n  Fill the contiguous area around (x,y) whose color matches\n  the pixel at (x,y). Uses a 40-unit tolerance; color defaults to the pen.",
        "dot" => "dot(x, y[, color])\n  One solid dot at standard opacity (85%), using the current pen width.\n  plot(x, y[, color]) is an alias. For textured strokes, use blot().",
        "plot" => "plot(x, y[, color])\n  Alias for dot().",
        "blot" => "blot(x, y[, color])\n  One faint brush stamp. line(), circle(), arc() and ellipse() are built\n  from sequences of these; call it repeatedly to build your own strokes.",
        "colors" => "Colors\n  Any X11 name (red, skyblue, light goldenrod yellow, gray42, ...)\n  or hex (#f00, #FF0000). The table is assets/x11-colors.txt;\n  set CRAYON_COLORS=/path/to/file to override it.\n  Unknown names and bad hex raise an error.",
        "reset" => "canvas.reset(w, h)\n  Resize all pages to w×h and clear. Each dimension must be\n  1..4096. The canvas is scaled to the window.",
        "drawimage" => "drawimage(path, x, y[, w[, h]])\n  Draw a local image from the .crapp project. Paths are relative to the\n  entry file or the project root. The image is stamped over the paper in\n  source order. Width or height may be nil to preserve the aspect ratio.\n  Requires API version 2 and a hosted project.",
        "image" => "image — local project images (Lua only, API version 2)\n\n  local img = image.load(\"assets/a.png\")\n  image.status(img)      -- loading / ready / error\n  image.size(img)        -- natural width, height\n  image.draw(img, x, y, { w = 320, h = 240 })\n  image.draw_rect(img, x, y, w, h)\n  image.draw_part(img, x, y, sx, sy, sw, sh[, dw[, dh]])\n  image.unload(img)\n  image.clear_cache()\n\n  drawimage is the flat .crayon equivalent. Images decode in the background;\n  a not-ready draw is transparent. Missing or corrupt files draw a black box\n  with a red X. Formats: PNG, JPEG, GIF, BMP, WebP.",
        "savepng" => "savepng(\"out.png\")\n  Save the current page to a PNG. Paper texture is not\n  included — just the crayon layer on white.",
        "cursor" => "cursor(name)\n  Set the mouse pointer style on the drawing side. Names:\n  default, pointer, text, crosshair, move, wait, progress, help,\n  notallowed, grab, grabbing, ewresize, nsresize, neswresize,\n  nwseresize, colresize, rowresize, allresize, none.\n  cursor() restores default; none hides the pointer.\n  Requires API version 2.",
        "flipon" => "flipon([fps])\n  Enable double-buffering. All draw calls target a back buffer\n  that isn't displayed until flip() is called. Pacing is bypassed:\n  the frame is drawn as fast as possible.\n  Default frame rate is 24 fps; pass a number to override:\n    flipon(60)",
        "flip" => "flip()\n  Present the back buffer. A fresh blank back buffer is allocated\n  for the next frame, and the script yields until one interval\n  (1 / fps seconds) has elapsed. A script that runs more than 2 seconds\n  without yielding (for example, a loop that never calls flip()) is\n  stopped with an error. The event loop sleeps via\n  ControlFlow::WaitUntil in the meantime — no spin, no drift.",
        "flipoff" => "flipoff()\n  Exit flipbook mode. The last presented frame becomes the working\n  canvas, and normal single-buffered drawing resumes.",
        "fps" => "fps(n)\n  Set the flipbook frame rate to n (1..240). Affects the current\n  session and any subsequent flipon() that doesn't override it.\n  To set the rate at startup, prefer flipon(n).",
        "flipbook" => "flipbook — double-buffered frame-by-frame drawing\n\n  flipon()       start at the current fps (default 24)\n  flipon(60)     ...or pick a frame rate now\n  flip()          present frame; waits for next deadline to resume\n  flipoff()      exit\n\n  A script is stopped with an error after 2 seconds without a yield,\n  so an animation loop must call flip().\n\n  Example:\n    flipon(30)\n    for i=1,60 do\n      circle(400, 300, i*5)\n      flip()\n    end\n    flipoff()",
        "time" => "time()\n  Seconds of active runtime since this run started. The clock stops while\n  the window is unfocused (unless background windows are enabled) and while\n  the script is paused, so it never jumps after a pause.\n  Requires API version 2.",
        "wait" => "wait(seconds)\n  Pause the running script for that many seconds of active time. The window\n  keeps drawing and the event loop keeps running; the script resumes at a\n  frame boundary. wait(0) yields one loop pass. Only the running script may\n  wait: menu and timer callbacks cannot.\n  Example:\n    circle(400, 300, 50)\n    wait(0.5)\n    circle(400, 300, 80)\n  Requires API version 2.",
        "timers" => "timers — scheduled callbacks (Lua only, API version 2)\n\n  local id = timers.after(2, function() clear() end)\n  local tick = timers.every(0.5, function() ... end, { count = 10 })\n  timers.pause(id) / timers.resume(id)\n  timers.remaining(id)   -- seconds left, or nil\n  timers.cancel(id)\n  timers.clear()\n\n  Every timer callback runs between frames on the main Lua state, like a\n  menu callback: it may draw and change timers, but it cannot wait().\n  Delays count active time, so a paused project does not fire late\n  callbacks in a burst. every() options: immediate (bool), count (integer).",
        "text" => "text — embedded Noto Sans Mono + SC/JP/KR CJK + Color Emoji\n\n  drawtext(str[, attributes[, color]])\n    Terminal-style print: draws at the text cursor and moves to the next\n    line. Defaults to the active pen color.\n  text.print / println / draw / at / newline / pos / attributes\n  text.reset / measure\n  attributes: { size, weight, width, italic, underline, line_height,\n                letter_spacing, color }\n  styles: bold italic thin light medium semibold heavy black\n          condensed expanded underline\n  CJK fallback: Han uses SC, kana uses JP, Hangul uses KR.\n  weight applies to CJK; width does not.\n  Emoji use their own colors; color applies to mono text and underlines.\n  Sequences such as 😀, 👨‍👩‍👧‍👦, 🇨🇦, and 1️⃣ are shaped as one unit.\n  © stays text; add U+FE0F (©️) for color presentation.\n  .crayon scripts use the flat drawtext command; text.* is Lua-only.\n  Note: `black` is a style keyword, so use #000000 for the color when the\n  second drawtext argument is ambiguous.",
        "drawtext" => "drawtext(text[, attributes[, color]])\n  Prints terminal-style at the current text cursor, then advances to the\n  next line. Color defaults to the active pen color; emoji keep their own\n  palette.\n  .crayon examples:\n    drawtext Hello\n    drawtext \"Game Over\" bold red\n    drawtext \"Subtitle\" #00ffaa\n    drawtext \"Bold italic\" \"bold italic\"\n    drawtext \"Hi 😀🇨🇦\"\n    drawtext \"你好 こんにちは 안녕하세요\"\n  In Lua, attributes may also be a table; see help(\"text\").",
        "menu" => "menu — native menu bar (Lua only)\n\n  local tools = menu.add(\"Tools\")\n  menu.item(tools, \"Red ink\", { on_click = function() pen(\"red\") end })\n  menu.separator(tools)\n  local grid = false\n  local grid_item\n  grid_item = menu.item(tools, \"Show grid\", {\n    checked = grid,\n    on_click = function()\n      grid = not grid\n      menu.set_checked(grid_item, grid)\n    end,\n  })\n\n  menu.add(title[, items])          top-level menu -> handle\n  menu.submenu(parent, title[, items])  nested menu -> handle\n  menu.item(parent, label, opts?)   entry -> handle\n  menu.separator(parent)            divider -> handle\n  menu.remove(handle)               remove an entry (and its children)\n  menu.clear()                      remove every script menu\n  menu.set_enabled / set_checked / set_label\n\n  opts: on_click, enabled (default true), checked (makes a check item),\n        accelerator/shortcut (\"Ctrl+S\", \"Shift+Alt+K\", \"CmdOrCtrl+Q\").\n  items: an array of labels, \"-\" separators, and option tables.\n\n  Callbacks run between frames, so they can draw and change menus.\n  canvas.reset() clears script menus. .crayon deliberately has no objects,\n  so the menu API is available only from Lua.",
        "music" => "music — background songs\n\n  music.load(\"song.mid\")\n  music.loop(true)\n  music.play()\n  music.pause() / music.stop()\n  music.tempo(1.0) / music.volume(0.7)\n  music.playing() -> true/false",
        "sound" => "sound — sound effects and recorder notes\n\n  local s = sound.load(\"pop.wav\")\n  sound.play(s, { volume = 1.0, pitch = 1.0 })\n  local v = sound.start(s, { volume = 1.0, pitch = 1.0, loop = false })\n  sound.pitch(v, 1.25)\n  sound.volume(v, 0.5)\n  sound.stop(v)   -- or sound.stop() to stop all voices\n\n  playnote(\"C4\"[, seconds[, volume[, attack, release]]])\n    Play a synthesized note. attack and release are fade-in and fade-out\n    times in seconds; both require API version 2. Without them the note\n    fades linearly over its duration.",
        "setting" => "setting — persistent per-script values\n\n  setting()              sorted list of keys\n  setting(key)           value, or nil when missing\n  setting(key, value)    store a value; nil removes the key\n\n  Values: true/false, finite numbers, strings, and nested tables.\n  Functions, userdata, threads, cycles, and NaN/Inf are rejected.\n\n  Each script has its own file:\n    ~/.crayon/settings/<hash>.toml\n  The hash comes from the normalized script path; the untitled\n  editor script uses the <console> file. Moving or renaming a script starts a new file.\n\n  .crayon examples:\n    setting volume 0.7\n    volume = setting(\"volume\")\n\n  Lua example:\n    setting(\"window\", { width = 800, height = 600, grid = true })\n    local cfg = setting(\"window\")\n    setting(\"window\", nil)   -- remove",
        "editor" | "console" => "Crayon editor (back of the page)\n\n  ESC              close Find if open; otherwise flip the page\n                   (leaving the editor runs the script)\n  File menu        New Crayon, New Lua, Open, Save, Save As, Close Window\n  Edit menu        Select All, Find\n  Insert menu      color picker, color by name, language/API snippets\n  Cmd/Ctrl+,       open Settings (macOS)\n  Cmd/Ctrl+S       save the current script\n  Cmd/Ctrl+Z       undo (add Shift to redo)\n  Cmd/Ctrl+C/V/X   copy, paste, cut\n  Cmd/Ctrl+A       select all\n  Cmd/Ctrl+F       find; Enter next, Shift+Enter previous, Esc closes\n  Arrows/Home/End/PageUp/PageDown move; Shift extends the selection\n  Tab / Shift+Tab  indent / outdent the line or selection\n  Typing end, until, else or elseif first on a line outdents it\n  Mouse            click to place the caret, drag to select, wheel to scroll\n\n  When a run fails the page flips back to the editor, the line is tinted,\n  and the error appears in a panel below that line. Errors without a line\n  appear in a panel at the bottom. Unsaved edits are offered for saving\n  before New, Open, or Close Window.\n\nThe editor authors one script at a time and runs the flat .crayon API.\n  .crayon runs in a restricted environment: io, os, load, loadfile,\n  dofile, require, package, and debug are not available.\n  (Ordinary .lua scripts still have the full Lua standard library.)",
        "gamepad" => "gamepad — controllers\n\n  gp(\"abutton\")        true while a button is held\n  gpdown(\"abutton\")    true on the step pressed\n  gpup(\"abutton\")      true on the step released\n  gpaxis(\"leftx\")      axis value from -1 to 1\n  gpconnected()        true when a controller is connected\n\n  buttons: abutton bbutton xbutton ybutton cbutton zbutton\n           start select mode lt lt2 rt rt2\n           lthumb rthumb left right up down\n  axes: leftx lefty rightx righty lt rt\n\n  Triggers may arrive as buttons (lt/rt) or as axes;\n  checking both is the most portable option.\n\n  Example:\n    if gpconnected() then\n      local mx = gpaxis(\"leftx\")\n      if gpdown(\"abutton\") then fire() end\n    end",
        "window" => "Window and screen\n\n  window.width() / window.height()\n    Client area in physical pixels.\n  window.scale()\n    DPI scale factor (2.0 on a Retina display).\n  window.focused()\n    True while the drawing window has keyboard focus.\n  screen.width() / screen.height()\n    Primary monitor size in logical points.\n  mouse()\n    Cursor position in canvas pixels.\n  mouse.window()\n    Cursor position in window pixels.\n  canvas.w() / canvas.h()\n    Canvas resolution, which can differ from the window size.",
        _ => return None,
    };
    Some(text)
}

/// The editor's `help`: the flat `.crayon` API only.
///
/// The editor authors only `.crayon`, so table-style Lua APIs (`text.*`,
/// `music.*`, `sound.*`, `menu.*`, `timers.*`, `canvas.*`, `window.*`,
/// `screen.*`, `mouse()`) are omitted rather than advertising commands it
/// cannot run.
pub const CRAYON_HELP_TEXT: &str = r##"
Crayon help — the flat .crayon API

DRAWING
  line(x1,y1,x2,y2[,color])      straight line
  circle(cx,cy,r[,color])        circle outline
  ellipse(cx,cy,rx,ry[,color])   ellipse outline (oval is an alias)
  arc(cx,cy,r,a0,a1[,color])     arc; 0° is right, 90° is down
  rectangle(x,y,w,h[,color])     rectangle outline
  polygon(x1,y1, x2,y2, ...[,color])       closed outline
  dot(x,y[,color])       one solid dot (plot is an alias)
  blot(x,y[,color])      one faint stamp
  fullrectangle(x,y,w,h[,color])  solid rectangle
  fullcircle(cx,cy,r[,color])              solid circle
  fullellipse(cx,cy,rx,ry[,color])         solid ellipse (fulloval alias)
  fullarc(cx,cy,r,a0,a1[,color])           solid pie slice
  fullpolygon(x1,y1, x2,y2, ...[,color])   solid polygon
  floodfill(x,y[,color]) fill matching area (pen color by default)
  drawimage "a.png" x y [w h]   draw a project image; nil keeps aspect
  clear([color])         wipe the page, optionally tinted

PEN
  pen(color[, width])    e.g. pen red 6
  thickness(width)       width 1..24
  colors: X11 names (red, skyblue, ...) or #f00 / #FF0000

TEXT
  drawtext("hello"[, style[, color]])
  styles: bold italic thin light medium semibold heavy black
          condensed expanded underline
  color emoji keep their own palette: drawtext "Hi 😀"
  (text.* is Lua-only; drawtext is the whole text API here)

FLIPBOOK
  flipon([fps])   flip()   flipoff()   fps(n)

TIME
  time()            active seconds since this run started
  wait(seconds)     pause the script for active seconds

AUDIO
  playmusic("song.mid")   playsound("pop.wav")
  playnote(C4[, seconds[, volume[, attack, release]]])
                          attack/release are fade times in seconds (API version 2)

INPUT
  key(name)   keydown(name)   keyup(name)
  mousedown(button)   mouseclick(button)
  cursor(name)   pointer: default, pointer, text, crosshair, resize..., none
  gp(name)   gpdown(name)   gpup(name)   gpaxis(name)   gpconnected()

OUTPUT & SETTINGS
  print(value)            write a line to the terminal (not shown in the window)
  savepng("out.png")
  setting()   setting(key)   setting(key, value)
  language()             UI language code ("en", "fr", ...)  API version 2

HELP
  help          this list
  help("line")  details on one command

Only the flat API is available here. Table APIs (text.*, music.*, sound.*,
canvas.*, menu.*, timers.*, window.*, screen.*, mouse()) are Lua-only.
"##;

/// Localized flat `.crayon` reference, falling back to English, with an
/// appendix listing the manifest's custom vocabulary aliases.
pub fn crayon_help_text_for(locale: &crate::i18n::LocaleData) -> String {
    let mut text = locale
        .help_flat
        .clone()
        .unwrap_or_else(|| CRAYON_HELP_TEXT.to_string());
    if locale.is_english() {
        let mut custom: Vec<(&str, &str)> = Vec::new();
        for (canonical, word) in locale.keyword_local.iter().chain(&locale.command_local) {
            if canonical != word {
                custom.push((canonical.as_str(), word.as_str()));
            }
        }
        custom.sort_unstable();
        custom.dedup();
        if !custom.is_empty() {
            text.push_str("\n\nCUSTOM WORDS\n");
            for (canonical, word) in custom {
                text.push_str(&format!("  {canonical} -> {word}\n"));
            }
        }
    }
    text
}

fn lua_only_topics() -> &'static [&'static str] {
    crate::lang_spec::version(crate::i18n::script_version())
        .map(|spec| spec.lua_only_help_topics)
        .unwrap_or(crate::lang_spec::LUA_ONLY_HELP_TOPICS)
}

/// Topic lookup for the editor. Topics that only document Lua's table-style
/// APIs are hidden because `.crayon` cannot call those tables.
pub fn crayon_help_topic_text(topic: &str) -> Option<&'static str> {
    if lua_only_topics().contains(&topic) {
        return None;
    }
    help_topic_text(topic)
}

/// Localized topic lookup for `.crayon`. Accepts localized names/aliases and
/// canonical topic names.
pub fn crayon_help_topic_text_for(locale: &crate::i18n::LocaleData, topic: &str) -> Option<String> {
    let canonical = locale.canonical_topic(topic).unwrap_or(topic);
    if lua_only_topics().contains(&canonical) {
        return None;
    }
    if let Some(topic) = locale.help_topics.get(canonical) {
        return Some(topic.text.clone());
    }
    crayon_help_topic_text(canonical).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_words_appear_in_flat_help() {
        let locales = crate::i18n::LocaleRegistry::embedded();
        let mut locale = (*locales.english()).clone();
        locale
            .command_local
            .insert("circle".to_string(), "cercle".to_string());
        let help = crayon_help_text_for(&locale);
        assert!(help.contains("CUSTOM WORDS"), "{help}");
        assert!(help.contains("circle -> cercle"), "{help}");
    }

    #[test]
    fn editor_help_is_flat_api_only() {
        assert!(
            crayon_help_text_for(&crate::i18n::LocaleData::english()).contains("flat .crayon API")
        );
        for lua_topic in [
            "menu", "music", "sound", "window", "reset", "text", "timers",
        ] {
            assert!(
                crayon_help_topic_text(lua_topic).is_none(),
                "{lua_topic} should be hidden from editor help"
            );
            assert!(
                help_topic_text(lua_topic).is_some(),
                "{lua_topic} should stay in the full reference"
            );
        }
        for flat_topic in [
            "line",
            "ellipse",
            "fullellipse",
            "polygon",
            "fullpolygon",
            "drawtext",
            "drawimage",
            "setting",
            "cursor",
            "time",
            "wait",
        ] {
            assert!(
                crayon_help_topic_text(flat_topic).is_some(),
                "{flat_topic} should be available in editor help"
            );
        }
    }

    #[test]
    fn renamed_command_topics_resolve() {
        for topic in ["floodfill", "flipon", "flipoff", "savepng"] {
            assert!(help_topic_text(topic).is_some(), "{topic}");
            assert!(crayon_help_topic_text(topic).is_some(), "{topic}");
        }
        for old in ["flood_fill", "flip_on", "flip_off", "save_png"] {
            assert!(help_topic_text(old).is_none(), "{old}");
        }
    }
}
