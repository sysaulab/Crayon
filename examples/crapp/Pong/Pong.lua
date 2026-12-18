-- version 1
-- =========================================================================
-- PREMIUM PONG
-- A single-file, asset-free Pong for the Crayon Lua runtime.
-- Written to be read as a first Lua program.
-- =========================================================================
--
-- RUN: save as pong.lua and open with Crayon, or `crayon pong.lua`.
--      The window starts on the editor side; ESC flips to the game.
--
-- A FEW LUA NOTES, the rest is inline:
--
--   * `local x = 5` makes a name visible only inside the current block.
--     Almost everything here is local. Without `local`, you write to a
--     global, which is how bugs hide.
--
--   * Tables `{ ... }` are Lua's only data structure. They act as arrays
--     (`t[1]` is the first element) and as maps (`t.name` or `t["name"]`).
--
--   * `nil` means "nothing". `a or b` is `a` unless `a` is nil/false.
--     WATCH OUT: `false or 7` is 7. If you need to tell false from nil,
--     check explicitly (`if x == nil then ...`).
--
--   * `==` is equality; `~=` is not-equal. `and`, `or`, `not` are boolean.
--
--   * `for i = 1, 10 do ... end` counts. `for i, v in ipairs(t)` walks an
--     array in order. `for k, v in pairs(t)` walks a map (any order).
--     To remove from an array while iterating, go backwards:
--     `for i = #t, 1, -1 do ... end`.
--
--   * Functions are values. `local function f(x) return x + 1 end` is the
--     same as `local f = function(x) return x + 1 end`.
--
--   * `..` concatenates strings. `#t` is the length of an array or string.
--     `math.floor`, `math.sin`, `math.exp`, `math.random` are standard.
-- =========================================================================


-- =========================================================================
-- CONFIG — the numbers you'd tweak first
-- =========================================================================

local CANVAS_W, CANVAS_H = 1280, 720
local FPS = 60
local DT = 1 / FPS

-- Ball
local BALL_R             = 11
local BALL_START_SPEED   = 420
local BALL_MAX_SPEED     = 1100
local BALL_SPEEDUP       = 1.05          -- multiply speed on each paddle hit
local MAX_BOUNCE_ANGLE   = math.rad(58)  -- steepest deflection off a paddle
local SPIN_GAIN          = 0.0015        -- paddle velocity → ball spin
local SPIN_DECAY         = 1.2           -- exponential spin decay per second
local MAX_SPIN           = 2.5           -- radians / second
local TRAIL_LEN          = 14

-- Paddles
local PADDLE_W, PADDLE_H = 16, 110
local PADDLE_INSET       = 42
local PADDLE_KEY_SPEED   = 720

-- Match
local POINT_OPTIONS      = { 3, 5, 7, 9, 11 }
local COUNTDOWN_TIME     = 2.2
local COUNT_SEG          = COUNTDOWN_TIME / 3

-- CPU difficulty, indexed 1..4. `error` is the wobble in pixels added to
-- the CPU's target so it misses sometimes; `speed` is px/second.
local DIFFICULTIES = {
  { name = "Easy",   speed = 340,  error = 110 },
  { name = "Normal", speed = 520,  error = 60  },
  { name = "Hard",   speed = 760,  error = 28  },
  { name = "Insane", speed = 1200, error = 6   },
}


-- =========================================================================
-- THEMES
-- =========================================================================
-- A theme is just a table of colors. `theme` is a file-level local that we
-- reassign when the player picks a different one from the menu, so every
-- function below sees the new values automatically.

local THEMES = {
  paper = {
    name         = "Paper",
    bg           = "linen",
    line         = "saddle brown",
    text         = "saddle brown",
    ball         = "crimson",
    paddle_left  = "saddle brown",
    paddle_right = "dark olive green",
    accent       = "peru",
    glow         = false,
  },
  dark = {
    name         = "Dark",
    bg           = "#0e0f1a",
    line         = "#2a2c4a",
    text         = "#e6e6ff",
    ball         = "#ffffff",
    paddle_left  = "#68eaff",
    paddle_right = "#ff7ce0",
    accent       = "#68eaff",
    glow         = true,
  },
}


-- =========================================================================
-- STATE — the game's memory
-- =========================================================================
-- One big table holds everything that survives between frames: the score,
-- the phase, timers, and the player's persistent settings.

local state = {
  phase      = "title",  -- title | countdown | playing | paused | gameover
  left_score = 0,
  right_score = 0,
  winner     = nil,      -- "left" or "right" when phase == "gameover"

  time       = 0,        -- seconds since launch (frozen while paused)
  rally_hits = 0,        -- paddle hits this rally, used for rising pitch
  countdown  = 0,
  last_countdown_n = 0,
  serve_dir  = 1,        -- +1 right, -1 left; set on each point
  go_timer   = 0,        -- "GO!" flash after the countdown

  shake      = 0,        -- seconds of screen shake left
  flash      = 0,        -- seconds of "scored" flash
  flash_side = nil,      -- "left" or "right"

  difficulty    = 2,
  points_to_win = 7,
  theme         = "paper",
  sound_on      = true,
}


-- =========================================================================
-- GAME OBJECTS
-- =========================================================================

-- The ball. Position is its center. `trail` is a list of past positions
-- for the comet effect (newest at index 1). `spin` curves the velocity.
local ball = {
  x = CANVAS_W / 2, y = CANVAS_H / 2,
  vx = 0, vy = 0,
  spin = 0,
  trail = {},
}

-- Paddles. cx/cy is the center; vy is the velocity from last frame (used
-- to add spin); squash is a short-lived 0..1 visual squash on impact;
-- seed lets the two CPUs wobble out of phase.
local paddle_left  = { cx = PADDLE_INSET + PADDLE_W / 2, cy = CANVAS_H / 2,
                       vy = 0, squash = 0, seed = 0.7 }
local paddle_right = { cx = CANVAS_W - PADDLE_INSET - PADDLE_W / 2, cy = CANVAS_H / 2,
                       vy = 0, squash = 0, seed = 3.1 }

-- Sparks. Each is { x, y, vx, vy, life, max_life, size }.
local particles = {}

-- File-level shake offset, applied to the moving elements (ball, paddles,
-- trail, sparks) but not the static UI. A little shake on the actors
-- reads as "impact" without making the field feel unstable.
local shake_x, shake_y = 0, 0


-- =========================================================================
-- UTILITIES
-- =========================================================================

local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

-- Fold a y-coordinate into the ball's playable band [r, H-r], reflecting
-- off the walls. The CPU uses this to predict where the ball will arrive.
local function fold_y(y)
  local lo, hi = BALL_R, CANVAS_H - BALL_R
  local span = hi - lo
  local period = 2 * span
  local u = (y - lo) % period
  if u < 0 then u = u + period end
  if u > span then u = period - u end
  return u + lo
end


-- =========================================================================
-- SOUND — all generated live with playnote, no asset files
-- =========================================================================

local function sfx_hit()
  if not state.sound_on then return end
  -- Pitch rises with the rally length, capped so it stays musical.
  local freq = 220 + math.min(state.rally_hits, 24) * 40
  playnote(freq, 0.06)
end

local function sfx_wall()
  if not state.sound_on then return end
  playnote(140, 0.03)
end

local function sfx_score()
  if not state.sound_on then return end
  playnote(90, 0.35)
end

local function sfx_tick()
  if not state.sound_on then return end
  playnote(330, 0.06)
end

local function sfx_go()
  if not state.sound_on then return end
  playnote(660, 0.14)
end

local function sfx_win()
  if not state.sound_on then return end
  playnote(523, 0.09)
  playnote(659, 0.09)
  playnote(784, 0.18)
end


-- =========================================================================
-- PARTICLES — tiny sparks on hits
-- =========================================================================

local function spawn_sparks(x, y, n, base_vx)
  for _ = 1, n do
    local angle = math.random() * math.pi * 2
    local speed = 120 + math.random() * 200
    table.insert(particles, {
      x = x, y = y,
      vx = math.cos(angle) * speed + (base_vx or 0),
      vy = math.sin(angle) * speed,
      life = 0.24 + math.random() * 0.16,
      max_life = 0.4,
      size = 2 + math.random() * 2,
    })
  end
end

local function update_particles(dt)
  -- Iterate backwards so removing while walking is safe.
  for i = #particles, 1, -1 do
    local p = particles[i]
    p.x = p.x + p.vx * dt
    p.y = p.y + p.vy * dt
    p.vx = p.vx * (1 - 3 * dt)
    p.vy = p.vy * (1 - 3 * dt)
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(particles, i)
    end
  end
end


-- =========================================================================
-- BALL PLACEMENT / SERVING / SCORING
-- =========================================================================

local function place_ball_center()
  ball.x = CANVAS_W / 2
  ball.y = CANVAS_H / 2
  ball.vx = 0
  ball.vy = 0
  ball.spin = 0
  ball.trail = {}
end

-- dir: +1 serves to the right, -1 to the left. A small random angle keeps
-- the first rally from being identical every time.
local function serve_ball(dir)
  ball.x = CANVAS_W / 2
  ball.y = CANVAS_H / 2
  ball.spin = 0
  ball.trail = {}
  local angle = (math.random() - 0.5) * math.rad(30)
  ball.vx = dir * math.cos(angle) * BALL_START_SPEED
  ball.vy = math.sin(angle) * BALL_START_SPEED
end

local function score_point(side)
  if side == "left" then
    state.left_score = state.left_score + 1
  else
    state.right_score = state.right_score + 1
  end
  state.rally_hits = 0
  state.flash = 0.5
  state.flash_side = side
  state.shake = 0.3
  state.go_timer = 0
  sfx_score()

  local won = (state.left_score >= state.points_to_win)
           or (state.right_score >= state.points_to_win)
  if won then
    state.winner = (state.left_score >= state.points_to_win) and "left" or "right"
    state.phase = "gameover"
    sfx_win()
    return
  end

  -- Serve toward the player who just lost the point.
  state.serve_dir = (side == "left") and 1 or -1
  place_ball_center()
  state.phase = "countdown"
  state.countdown = COUNTDOWN_TIME
  state.last_countdown_n = math.ceil(state.countdown / COUNT_SEG)
end


-- =========================================================================
-- PHYSICS
-- =========================================================================

-- Reflect the ball off a paddle. `pad` is the paddle it hit, `dir` is +1
-- for the left paddle (ball exits right) and -1 for the right paddle.
local function bounce_off_paddle(pad, dir)
  local offset = clamp((ball.y - pad.cy) / (PADDLE_H / 2), -1, 1)
  local angle = offset * MAX_BOUNCE_ANGLE
  local speed = math.sqrt(ball.vx^2 + ball.vy^2) * BALL_SPEEDUP
  speed = math.min(speed, BALL_MAX_SPEED)
  ball.vx = dir * math.cos(angle) * speed
  ball.vy = math.sin(angle) * speed

  -- Paddle motion adds spin, which curves the ball afterward.
  ball.spin = clamp(ball.spin + pad.vy * SPIN_GAIN, -MAX_SPIN, MAX_SPIN)

  state.rally_hits = state.rally_hits + 1
  pad.squash = 1
  spawn_sparks(ball.x, ball.y, 6, dir * 180)
  sfx_hit()
end

-- `attract` is true on the title screen: the ball bounces but never scores.
local function update_ball(dt, attract)
  -- Save the position for the trail before moving.
  table.insert(ball.trail, 1, { x = ball.x, y = ball.y })
  if #ball.trail > TRAIL_LEN then table.remove(ball.trail) end

  -- Move.
  ball.x = ball.x + ball.vx * dt
  ball.y = ball.y + ball.vy * dt

  -- Spin curves the velocity. Rotation preserves speed, so the ball can
  -- only speed up at a paddle, never in flight.
  if ball.spin ~= 0 then
    local a = ball.spin * dt
    local c, s = math.cos(a), math.sin(a)
    local nvx = ball.vx * c - ball.vy * s
    local nvy = ball.vx * s + ball.vy * c
    ball.vx, ball.vy = nvx, nvy
    ball.spin = ball.spin * math.exp(-SPIN_DECAY * dt)
  end

  -- Walls.
  if ball.y - BALL_R < 0 then
    ball.y = BALL_R
    ball.vy = -ball.vy
    spawn_sparks(ball.x, 0, 3, 0)
    sfx_wall()
  elseif ball.y + BALL_R > CANVAS_H then
    ball.y = CANVAS_H - BALL_R
    ball.vy = -ball.vy
    spawn_sparks(ball.x, CANVAS_H, 3, 0)
    sfx_wall()
  end

  -- Left paddle.
  local lp_right = paddle_left.cx + PADDLE_W / 2
  if ball.vx < 0
     and ball.x - BALL_R < lp_right
     and ball.x + BALL_R > paddle_left.cx - PADDLE_W / 2
     and ball.y > paddle_left.cy - PADDLE_H / 2 - BALL_R
     and ball.y < paddle_left.cy + PADDLE_H / 2 + BALL_R then
    ball.x = lp_right + BALL_R
    bounce_off_paddle(paddle_left, 1)
  end

  -- Right paddle.
  local rp_left = paddle_right.cx - PADDLE_W / 2
  if ball.vx > 0
     and ball.x + BALL_R > rp_left
     and ball.x - BALL_R < paddle_right.cx + PADDLE_W / 2
     and ball.y > paddle_right.cy - PADDLE_H / 2 - BALL_R
     and ball.y < paddle_right.cy + PADDLE_H / 2 + BALL_R then
    ball.x = rp_left - BALL_R
    bounce_off_paddle(paddle_right, -1)
  end

  -- Scoring. In attract mode we just re-serve.
  if ball.x < -BALL_R then
    if attract then serve_ball(1) else score_point("right") end
  elseif ball.x > CANVAS_W + BALL_R then
    if attract then serve_ball(-1) else score_point("left") end
  end
end


-- =========================================================================
-- PADDLE CONTROL
-- =========================================================================

local function update_paddle_player(pad, dt)
  local up = key("up") or key("w")
  local down = key("down") or key("s")
  local vy = 0
  if up then vy = vy - PADDLE_KEY_SPEED end
  if down then vy = vy + PADDLE_KEY_SPEED end

  local old_cy = pad.cy
  pad.cy = clamp(pad.cy + vy * dt, PADDLE_H / 2, CANVAS_H - PADDLE_H / 2)
  pad.vy = (pad.cy - old_cy) / dt
end

local function update_paddle_ai(pad, dt, di)
  local d = DIFFICULTIES[di or state.difficulty]
  local is_left = pad.cx < CANVAS_W / 2
  local incoming = (is_left and ball.vx < 0) or ((not is_left) and ball.vx > 0)

  local target_y
  if incoming and ball.vx ~= 0 then
    local t = (pad.cx - ball.x) / ball.vx
    if t > 0 then
      target_y = fold_y(ball.y + ball.vy * t)
    else
      target_y = ball.y
    end
    -- A slow sine wobble gives the CPU its characteristic miss.
    target_y = target_y + math.sin(state.time * 1.7 + pad.seed) * d.error
  else
    target_y = CANVAS_H / 2 + math.sin(state.time * 0.6 + pad.seed) * d.error * 0.4
  end
  target_y = clamp(target_y, PADDLE_H / 2, CANVAS_H - PADDLE_H / 2)

  local diff = target_y - pad.cy
  local max_step = d.speed * dt
  local step = clamp(diff, -max_step, max_step)
  pad.cy = pad.cy + step
  pad.vy = step / dt
end


-- =========================================================================
-- GAME FLOW
-- =========================================================================

local function reset_positions()
  paddle_left.cy  = CANVAS_H / 2
  paddle_left.vy  = 0
  paddle_left.squash = 0
  paddle_right.cy = CANVAS_H / 2
  paddle_right.vy = 0
  paddle_right.squash = 0
  particles = {}
  shake_x, shake_y = 0, 0
end

local function new_game(start)
  state.left_score = 0
  state.right_score = 0
  state.winner = nil
  state.rally_hits = 0
  state.flash = 0
  state.flash_side = nil
  state.shake = 0
  state.go_timer = 0
  reset_positions()
  place_ball_center()

  if start then
    state.serve_dir = (math.random() < 0.5) and -1 or 1
    state.phase = "countdown"
    state.countdown = COUNTDOWN_TIME
    state.last_countdown_n = math.ceil(state.countdown / COUNT_SEG)
  end
end

local function go_to_title()
  state.left_score = 0
  state.right_score = 0
  state.winner = nil
  state.flash = 0
  state.flash_side = nil
  state.shake = 0
  state.go_timer = 0
  reset_positions()
  serve_ball(1)
  state.phase = "title"
end


-- =========================================================================
-- SETTINGS
-- =========================================================================

local function load_settings()
  state.difficulty    = setting("difficulty")    or 2
  state.points_to_win = setting("points_to_win") or 7
  state.theme         = setting("theme")         or "paper"

  -- `setting()` returns nil when absent; if we wrote `false` explicitly,
  -- `false or true` would incorrectly become true. So check for nil.
  local snd = setting("sound")
  if snd == nil then snd = true end
  state.sound_on = snd

  -- Validate, because the TOML file is user-editable.
  if type(state.difficulty) ~= "number"
     or state.difficulty < 1 or state.difficulty > #DIFFICULTIES then
    state.difficulty = 2
  end
  if type(state.points_to_win) ~= "number" then state.points_to_win = 7 end
  if not THEMES[state.theme] then state.theme = "paper" end
  if type(state.sound_on) ~= "boolean" then state.sound_on = true end
end

local function save_difficulty()   setting("difficulty",    state.difficulty)    end
local function save_points()       setting("points_to_win", state.points_to_win) end
local function save_theme()        setting("theme",         state.theme)         end
local function save_sound()        setting("sound",         state.sound_on)      end


-- =========================================================================
-- MENU
-- =========================================================================

local theme = THEMES[state.theme]
local menu_refs = {
  difficulty = {},   -- index 1..4 → handle
  points     = {},   -- points value  → handle
  theme      = {},   -- theme name    → handle
  sound      = nil,
}

local function refresh_radio_checks()
  for i, h in ipairs(menu_refs.difficulty) do
    menu.set_checked(h, i == state.difficulty)
  end
  for pts, h in pairs(menu_refs.points) do
    menu.set_checked(h, pts == state.points_to_win)
  end
  for name, h in pairs(menu_refs.theme) do
    menu.set_checked(h, name == state.theme)
  end
  if menu_refs.sound then
    menu.set_checked(menu_refs.sound, state.sound_on)
  end
end

local function build_menu()
  menu.clear()

  -- Game ---------------------------------------------------------------
  local m_game = menu.add("Game")
  menu.item(m_game, "New Game", {
    accelerator = "CmdOrCtrl+N",
    on_click = function() new_game(true) end,
  })
  menu.item(m_game, "Pause / Resume", {
    accelerator = "CmdOrCtrl+P",
    on_click = function()
      if state.phase == "playing" then
        state.phase = "paused"
      elseif state.phase == "paused" then
        state.phase = "playing"
      end
    end,
  })
  menu.item(m_game, "Back to Title", {
    on_click = function() go_to_title() end,
  })
  menu.separator(m_game)
  menu_refs.sound = menu.item(m_game, "Sound", {
    checked = state.sound_on,
    on_click = function()
      state.sound_on = not state.sound_on
      save_sound()
      menu.set_checked(menu_refs.sound, state.sound_on)
    end,
  })

  -- Difficulty (radio) -------------------------------------------------
  local m_diff = menu.add("Difficulty")
  for i, d in ipairs(DIFFICULTIES) do
    menu_refs.difficulty[i] = menu.item(m_diff, d.name, {
      checked = (i == state.difficulty),
      on_click = function()
        state.difficulty = i
        save_difficulty()
        refresh_radio_checks()
      end,
    })
  end

  -- Points to Win (radio) ----------------------------------------------
  local m_pts = menu.add("Points to Win")
  for _, pts in ipairs(POINT_OPTIONS) do
    menu_refs.points[pts] = menu.item(m_pts, tostring(pts), {
      checked = (pts == state.points_to_win),
      on_click = function()
        state.points_to_win = pts
        save_points()
        refresh_radio_checks()
      end,
    })
  end

  -- Theme (radio) ------------------------------------------------------
  local m_theme = menu.add("Theme")
  for name, t in pairs(THEMES) do
    menu_refs.theme[name] = menu.item(m_theme, t.name, {
      checked = (name == state.theme),
      on_click = function()
        state.theme = name
        save_theme()
        theme = THEMES[name]
        refresh_radio_checks()
      end,
    })
  end

  refresh_radio_checks()
end


-- =========================================================================
-- INPUT
-- =========================================================================

local function handle_input()
  -- Global: P toggles pause from play or unpauses.
  if keydown("p") then
    if state.phase == "playing" then
      state.phase = "paused"
    elseif state.phase == "paused" then
      state.phase = "playing"
    end
  end

  if state.phase == "title" then
    if keydown("space") or keydown("enter") then
      new_game(true)
    end
  elseif state.phase == "gameover" then
    if keydown("r") or keydown("space") or keydown("enter") then
      new_game(true)
    elseif keydown("t") then
      go_to_title()
    end
  end
end


-- =========================================================================
-- UPDATE TIMERS
-- =========================================================================

local function update_shake(dt)
  if state.shake > 0 then
    state.shake = math.max(0, state.shake - dt)
    local mag = state.shake * 30
    shake_x = (math.random() * 2 - 1) * mag
    shake_y = (math.random() * 2 - 1) * mag
  else
    shake_x, shake_y = 0, 0
  end
end

local function update_flash(dt)
  if state.flash > 0 then
    state.flash = math.max(0, state.flash - dt)
    if state.flash == 0 then state.flash_side = nil end
  end
end


-- =========================================================================
-- RENDER — text helpers
-- =========================================================================

local function draw_text_centered(s, cx, y, size, color, weight)
  local opts = { size = size, color = color or theme.text }
  if weight then opts.weight = weight end
  local w = text.measure(s, opts)
  text.draw(s, cx - w / 2, y, opts)
end

-- Vertically and horizontally centered.
local function draw_text_cxy(s, cx, cy, size, color, weight)
  local opts = { size = size, color = color or theme.text }
  if weight then opts.weight = weight end
  local w, h = text.measure(s, opts)
  text.draw(s, cx - w / 2, cy - h / 2, opts)
end


-- =========================================================================
-- RENDER — pieces
-- =========================================================================

local function draw_center_line()
  pen(theme.line, 3)
  local dashes = 14
  local seg = CANVAS_H / (dashes * 2)
  for i = 0, dashes - 1 do
    local y1 = i * seg * 2 + seg * 0.5
    line(CANVAS_W / 2, y1, CANVAS_W / 2, y1 + seg)
  end
end

local function draw_paddle(pad, color)
  local w = PADDLE_W
  local h = PADDLE_H
  if pad.squash > 0 then
    local s = pad.squash * 0.35
    w = w * (1 + s)
    h = h * (1 - s * 0.4)
  end
  if h < w then h = w end

  local cx = pad.cx + shake_x
  local cy = pad.cy + shake_y
  local r  = w / 2
  local y1 = cy - h / 2 + r
  local y2 = cy + h / 2 - r

  -- Rounded-rectangle fill: two end caps + one rectangle.
  pen(color, 1)
  fullcircle(cx, y1, r, color)
  fullcircle(cx, y2, r, color)
  fullrectangle(cx - w / 2, y1, w, y2 - y1)
end

local function draw_ball()
  -- Trail, oldest first so the newest point sits on top.
  for i = #ball.trail, 1, -1 do
    local t = ball.trail[i]
    local a = 1 - (i - 1) / math.max(1, #ball.trail)
    pen(theme.ball, math.max(1, math.floor(BALL_R * a * 0.8)))
    blot(t.x + shake_x, t.y + shake_y)
  end

  local bx = ball.x + shake_x
  local by = ball.y + shake_y
  if theme.glow then
    -- Cheap halo: an extra ring drawn in the accent color.
    pen(theme.accent, 2)
    circle(bx, by, BALL_R + 6)
  end
  pen(theme.ball, 2)
  fullcircle(bx, by, BALL_R, theme.ball)
end

local function draw_particles()
  for _, p in ipairs(particles) do
    local a = p.life / p.max_life
    fullcircle(p.x + shake_x, p.y + shake_y,
               math.max(1, p.size * a), theme.accent)
  end
end

local function draw_scores()
  local base = 84
  local lsize, rsize = base, base
  local lcolor, rcolor = theme.paddle_left, theme.paddle_right

  if state.flash > 0 then
    local b = state.flash / 0.5
    if state.flash_side == "left" then
      lsize = base + b * 40
      lcolor = theme.accent
    else
      rsize = base + b * 40
      rcolor = theme.accent
    end
  end

  draw_text_centered(tostring(state.left_score),
                     CANVAS_W / 4, 40, lsize, lcolor, 700)
  draw_text_centered(tostring(state.right_score),
                     CANVAS_W * 3 / 4, 40, rsize, rcolor, 700)
end


-- =========================================================================
-- RENDER — overlays
-- =========================================================================

local function draw_title()
  -- A solid card in the middle so the text is readable over the demo game.
  local cw, ch = 620, 330
  local cx, cy = CANVAS_W / 2, CANVAS_H / 2

  pen(theme.bg, 1)
  fullrectangle(cx - cw / 2, cy - ch / 2, cw, ch)
  pen(theme.line, 3)
  rectangle(cx - cw / 2, cy - ch / 2, cw, ch)

  draw_text_cxy("PONG", cx, cy - 95, 96, theme.text, 700)
  draw_text_cxy("a premium edition", cx, cy - 20, 18, theme.accent)

  draw_text_cxy("press SPACE to play", cx, cy + 55, 24, theme.text)

  local dname = DIFFICULTIES[state.difficulty].name
  draw_text_cxy("Difficulty: " .. dname ..
                "   First to " .. state.points_to_win,
                cx, cy + 105, 16, theme.text)

  draw_text_cxy("P pause   ESC flips to the editor",
                cx, cy + 140, 14, theme.text)
end

local function draw_countdown()
  local n = math.max(1, math.ceil(state.countdown / COUNT_SEG))
  draw_text_cxy(tostring(n), CANVAS_W / 2, CANVAS_H / 2, 128, theme.accent, 700)
end

local function draw_paused()
  pen(theme.bg, 1)
  fullrectangle(0, 0, CANVAS_W, CANVAS_H)
  draw_text_cxy("PAUSED", CANVAS_W / 2, CANVAS_H / 2 - 40, 72, theme.text, 700)
  draw_text_cxy("press P to resume", CANVAS_W / 2, CANVAS_H / 2 + 55, 24, theme.text)
end

local function draw_gameover()
  pen(theme.bg, 1)
  fullrectangle(0, 0, CANVAS_W, CANVAS_H)

  local msg = (state.winner == "left") and "YOU WIN" or "CPU WINS"
  local color = (state.winner == "left") and theme.paddle_left or theme.paddle_right

  -- Pulsing border in the winner's color.
  local thick = 5 + 4 * (0.5 + 0.5 * math.sin(state.time * 5))
  pen(color, thick)
  rectangle(thick / 2, thick / 2, CANVAS_W - thick, CANVAS_H - thick)

  draw_text_cxy(msg, CANVAS_W / 2, CANVAS_H / 2 - 50, 96, color, 700)
  draw_text_cxy(tostring(state.left_score) .. " - " .. tostring(state.right_score),
                CANVAS_W / 2, CANVAS_H / 2 + 40, 48, theme.text)
  draw_text_cxy("R play again   T title", CANVAS_W / 2, CANVAS_H / 2 + 110, 20, theme.text)
end


-- =========================================================================
-- RENDER
-- =========================================================================

local function render()
  clear(theme.bg)
  draw_center_line()
  draw_paddle(paddle_left, theme.paddle_left)
  draw_paddle(paddle_right, theme.paddle_right)
  draw_ball()
  draw_particles()

  if state.phase ~= "title" then
    draw_scores()
  end

  if state.phase == "title" then
    draw_title()
  elseif state.phase == "countdown" then
    draw_countdown()
  elseif state.phase == "playing" and state.go_timer > 0 then
    draw_text_cxy("GO!", CANVAS_W / 2, CANVAS_H / 2, 128, theme.accent, 700)
  elseif state.phase == "paused" then
    draw_paused()
  elseif state.phase == "gameover" then
    draw_gameover()
  end
end


-- =========================================================================
-- MAIN LOOP
-- =========================================================================
-- The pattern is always: handle input, update, render, flip. `flip()` yields
-- until the next frame, so we don't need to sleep ourselves.

local function update(dt)
  if state.phase == "title" then
    -- Both paddles are AI in attract mode, at Normal difficulty.
    update_paddle_ai(paddle_left,  dt, 2)
    update_paddle_ai(paddle_right, dt, 2)
    update_ball(dt, true)
    update_particles(dt)
    update_shake(dt)

  elseif state.phase == "countdown" then
    update_paddle_player(paddle_left, dt)
    update_paddle_ai(paddle_right, dt, state.difficulty)
    update_particles(dt)
    update_shake(dt)

    state.countdown = state.countdown - dt
    local n = math.max(0, math.ceil(state.countdown / COUNT_SEG))
    if n < state.last_countdown_n then
      if n > 0 then sfx_tick() end
      state.last_countdown_n = n
    end
    if state.countdown <= 0 then
      sfx_go()
      serve_ball(state.serve_dir)
      state.go_timer = 0.45
      state.phase = "playing"
    end

  elseif state.phase == "playing" then
    update_paddle_player(paddle_left, dt)
    update_paddle_ai(paddle_right, dt, state.difficulty)
    update_ball(dt, false)
    update_particles(dt)
    update_shake(dt)
    update_flash(dt)
    if state.go_timer > 0 then
      state.go_timer = math.max(0, state.go_timer - dt)
    end

  elseif state.phase == "paused" then
    -- Nothing updates. The frame is redrawn each tick so menus stay live.

  elseif state.phase == "gameover" then
    update_particles(dt)
    update_shake(dt)
    update_flash(dt)
  end

  -- Visual squash always decays, in every phase.
  paddle_left.squash  = math.max(0, paddle_left.squash  - dt * 6)
  paddle_right.squash = math.max(0, paddle_right.squash - dt * 6)
end

local function main()
  math.randomseed(os.time and os.time() or 0)

  load_settings()
  theme = THEMES[state.theme]

  canvas.reset(CANVAS_W, CANVAS_H)
  canvas.speed(0)                -- draw instantly; no crayon reveal
  build_menu()                   -- AFTER canvas.reset, which clears menus

  serve_ball(1)                  -- seed the attract-mode rally
  state.phase = "title"

  flipon(FPS)

  while true do
    -- Freeze the clock while paused so wobbles and dashes hold still.
    if state.phase ~= "paused" then
      state.time = state.time + DT
    end

    handle_input()
    update(DT)
    render()
    flip()
  end
end

main()
