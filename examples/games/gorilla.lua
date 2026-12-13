-- gorilla.lua — QBasic Gorillas, revisited
--
-- This version draws the gorillas with arcs instead of rectangles, uses the
-- variable-font text API for every label, and wires the Game menu to sound,
-- music, pause, and gravity settings.
--
-- Run smoothly with: cargo run --release -- examples/gorilla.lua
-- (The debug build works too, but the arc-heavy drawing is slower.)

flip_on(30)

-- ─── Constants ───────────────────────────────────────────────────────────
local GRAVITY      = 9.8      -- Earth default; change it from the Game menu
local MAX_POINTS   = 3
local DT           = 0.1      -- physics time step (matches QBasic t# += .1)

local REPEAT_DELAY = 10       -- frames before key-hold auto-repeat begins
local REPEAT_RATE  = 2        -- frames between auto-repeat steps

local PLAYER_COLORS = { "firebrick", "royalblue" }
local FIRE_POWER_SPEED = 30

-- ─── Canvas Metrics And Type Styles ──────────────────────────────────────
local W, H, SX, SY, CELL = 0, 0, 1, 1, 2
local GS, UI = 1, 2          -- gorilla scale and UI scale
local STYLE = {}

local function sx(n) return n * SX end
local function sy(n) return n * SY end

local function make_style(size, weight, color)
  return {
    size = math.max(10, math.floor(size * UI + 0.5)),
    weight = weight,
    color = color,
  }
end

local function refresh_styles()
  STYLE.hud      = make_style(10,  700, "black")
  STYLE.small    = make_style(7.5, 600, "black")
  STYLE.title    = make_style(26,  800, "black")
  STYLE.body     = make_style(11,  500, "black")
  STYLE.footer   = make_style(10,  700, "firebrick")
  STYLE.wind     = make_style(8.5, 600, "black")
end

local function refresh_metrics()
  local nw = canvas.w()
  local nh = canvas.h()
  if nw ~= W or nh ~= H then
    W, H = nw, nh
    SX = W / 640
    SY = H / 350
    CELL = math.max(1, math.floor(sx(2) + 0.5))
    GS = math.max(1, SX)
    UI = math.max(1, math.min(SX, SY * 0.95))
    refresh_styles()
    return true
  end
  return false
end

refresh_metrics()

-- ─── Pen And Arc Helpers ─────────────────────────────────────────────────
local function set_pen(color, radius)
  pen(color, math.max(1, math.floor(radius + 0.5)))
end

-- Draw the circular arc that passes through three points. Crayon's `arc`
-- takes a centre, radius, and angles in degrees (0° right, 90° down); this
-- helper solves the circle for us so limbs and brows can be described by a
-- start, a bend, and an end point.
local function arc_through(x0, y0, xm, ym, x1, y1, color, radius)
  color = color or "black"
  local d = 2 * (x0 * (y1 - ym) + xm * (y0 - y1) + x1 * (ym - y0))
  if math.abs(d) < 1e-9 then
    set_pen(color, radius)
    line(x0, y0, x1, y1)
    return
  end

  local s0 = x0 * x0 + y0 * y0
  local sm = xm * xm + ym * ym
  local s1 = x1 * x1 + y1 * y1
  local ux = (s0 * (y1 - ym) + sm * (y0 - y1) + s1 * (ym - y0)) / d
  local uy = (s0 * (xm - x1) + sm * (x1 - x0) + s1 * (x0 - xm)) / d
  local r = math.sqrt((x0 - ux) ^ 2 + (y0 - uy) ^ 2)

  local a0 = math.atan(y0 - uy, x0 - ux)
  local am = math.atan(ym - uy, xm - ux)
  local a1 = math.atan(y1 - uy, x1 - ux)
  local tau = math.pi * 2
  local ccw = (a1 - a0) % tau
  local amid = (am - a0) % tau
  if amid <= ccw then
    a1 = a0 + ccw
  else
    a1 = a0 - (tau - ccw)
  end

  set_pen(color, radius)
  arc(ux, uy, r, math.deg(a0), math.deg(a1))
end

-- ─── Gorilla ─────────────────────────────────────────────────────────────
-- The gorilla is built from overlapping soft circles (mass) and circular
-- arcs (limbs, brow, crest, mouth, chest).  Local coordinates use y = 0 at
-- the feet and negative y upwards; `f` mirrors the whole animal so it faces
-- the other player.
local function draw_gorilla(g, arms)
  local u = GS
  local f = g.facing or 1
  local cx, gy = g.x, g.ground_y

  local function px(dx) return cx + f * dx * u end
  local function py(dy) return gy + dy * u end

  local function fill(x, y, r, color, soft)
    set_pen(color, (soft or 1.0) * u)
    fullcircle(x, y, r, color)
  end

  local function joint(x, y, color, radius)
    set_pen(color, radius)
    blot(x, y)
    blot(x, y)
    blot(x, y)
  end

  -- Back arm, behind the torso.
  if arms == 2 then
    arc_through(px(-8.5), py(-30), px(-16), py(-29), px(-17), py(-37),
                "gray12", 4.2 * u)
    arc_through(px(-17), py(-37), px(-18), py(-42), px(-13), py(-46),
                "gray12", 3.8 * u)
    fill(px(-13), py(-47.5), 4.2 * u, "gray12", 1.1)
    joint(px(-8.5), py(-30), "gray12", 4.2 * u)
    joint(px(-17), py(-37), "gray12", 3.8 * u)
  else
    arc_through(px(-8.5), py(-30), px(-16), py(-28), px(-16), py(-17),
                "gray12", 4.2 * u)
    arc_through(px(-16), py(-17), px(-19), py(-11), px(-16), py(-5),
                "gray12", 3.8 * u)
    fill(px(-16), py(-4), 4.2 * u, "gray12", 1.1)
    joint(px(-8.5), py(-30), "gray12", 4.2 * u)
    joint(px(-16), py(-17), "gray12", 4.2 * u)
  end

  -- Short, powerful legs and broad feet.
  for _, side in ipairs({ -1, 1 }) do
    arc_through(px(side * 6), py(-13), px(side * 9), py(-10), px(side * 8), py(-6),
                "black", 4.5 * u)
    arc_through(px(side * 8), py(-6), px(side * 7), py(-4), px(side * 7), py(-2),
                "black", 4.2 * u)
    joint(px(side * 6), py(-13), "black", 4.5 * u)
    joint(px(side * 8), py(-6), "black", 4.2 * u)
    fill(px(side * 7), py(-1.8), 3.8 * u, "black", 1.1)
    set_pen("gray45", 0.8 * u)
    for toe = -1, 1 do
      local tx = px(side * 7 + f * toe * 1.2)
      line(tx, py(-1.6), tx + f * 1.5 * u, py(-0.1))
    end
  end

  -- Torso: a belly, two shoulders, and a thick neck base.
  fill(px(0), py(-22), 10.4 * u, "black", 1.4)
  fill(px(-6.4), py(-28), 7.4 * u, "black", 1.1)
  fill(px(6.4), py(-28), 7.4 * u, "black", 1.1)
  fill(px(0), py(-31.5), 6.2 * u, "black", 1.1)

  -- A lighter chest, with a few curved fur strokes.
  fill(px(0), py(-24.5), 6.0 * u, "gray20", 1.1)
  for i = 0, 2 do
    local y = -20.5 - i * 3.0
    arc_through(px(-4.2), py(y), px(0), py(y + 1.2), px(4.2), py(y),
                "gray40", 0.8 * u)
  end
  set_pen("gray22", 1.1 * u)
  line(px(-9.5), py(-30), px(-11.5), py(-25))
  line(px(9.5), py(-30), px(11.5), py(-25))
  line(px(-8.5), py(-19), px(-10.0), py(-15))
  line(px(8.5), py(-19), px(10.0), py(-15))

  -- Front arm. `arms == 1` winds the throwing arm up beside the head.
  if arms == 1 then
    arc_through(px(8.5), py(-30), px(15.5), py(-29), px(18), py(-37),
                "black", 4.5 * u)
    arc_through(px(18), py(-37), px(20), py(-41), px(18), py(-46),
                "black", 4.2 * u)
    joint(px(8.5), py(-30), "black", 4.5 * u)
    joint(px(18), py(-37), "black", 4.2 * u)
    fill(px(18), py(-47.5), 4.2 * u, "black", 1.1)
    set_pen("gray45", 0.9 * u)
    for i = -1, 1 do
      line(px(18 + i * 1.4), py(-49.6), px(18 + i * 1.4), py(-51.6))
    end
  else
    arc_through(px(8.5), py(-30), px(14.5), py(-27), px(16), py(-17),
                "black", 4.2 * u)
    arc_through(px(16), py(-17), px(19), py(-11), px(16), py(-5),
                "black", 4.2 * u)
    joint(px(8.5), py(-30), "black", 4.2 * u)
    joint(px(16), py(-17), "black", 4.2 * u)
    fill(px(16), py(-4), 4.0 * u, "black", 1.1)
    set_pen("gray45", 0.9 * u)
    for i = -1, 1 do
      line(px(16 + i * 1.4), py(-6.5), px(16 + i * 1.4), py(-3.0))
    end
  end

  -- Head, sagittal crest, ears, and brow ridge.
  fill(px(0), py(-40), 7.6 * u, "black", 1.1)
  arc_through(px(-4.5), py(-44.5), px(0), py(-48.5), px(4.5), py(-44.5),
              "black", 2.0 * u)
  fill(px(0), py(-46), 2.6 * u, "black", 0.8)

  fill(px(-7.2), py(-40), 2.1 * u, "black", 0.8)
  fill(px(7.2), py(-40), 2.1 * u, "black", 0.8)
  fill(px(-7.2), py(-40), 1.0 * u, "gray45", 0.8)
  fill(px(7.2), py(-40), 1.0 * u, "gray45", 0.8)

  arc_through(px(-4.8), py(-42.4), px(0), py(-44.0), px(4.8), py(-42.4),
              "black", 1.7 * u)

  -- Eyes.
  fill(px(-2.4), py(-41.3), 1.5 * u, "white", 0.55)
  fill(px(2.4), py(-41.3), 1.5 * u, "white", 0.55)
  fill(px(-2.4 + f * 0.4), py(-41.3), 0.8 * u, "black", 0.8)
  fill(px(2.4 + f * 0.4), py(-41.3), 0.8 * u, "black", 0.8)

  -- Muzzle, nostrils, and mouth.
  fill(px(f * 2.2 - 1.6), py(-36.9), 2.6 * u, "gray38", 0.8)
  fill(px(f * 2.2 + 1.6), py(-36.9), 2.6 * u, "gray38", 0.8)
  fill(px(f * 2.2 - 1.0), py(-37.7), 0.7 * u, "black", 0.55)
  fill(px(f * 2.2 + 1.0), py(-37.7), 0.7 * u, "black", 0.55)
  set_pen("black", 1.0 * u)
  arc(px(f * 2.2), py(-36.0), 2.6 * u, 20, 160)

  -- Player-colour headband and knot.
  if g.color then
    arc_through(px(-6.2), py(-44.0), px(0), py(-45.2), px(6.2), py(-44.0),
                g.color, 1.4 * u)
    fill(px(-f * 7.0), py(-44.0), 1.1 * u, g.color, 0.8)
  end

  -- A soft ground shadow under the knuckles.
  set_pen("gray70", 1.0 * u)
  arc_through(px(-11), py(-1.0), px(0), py(-0.2), px(11), py(-1.0),
              "gray70", 0.9 * u)
end

-- ─── State ───────────────────────────────────────────────────────────────
local buildings        = {}
local gorillas         = {}
local banana           = nil
local explosion        = nil
local smoke            = {}
local wind             = 0
local wind_accel       = 0
local current_player   = 1
local scores           = { 0, 0 }
local state            = "intro"  -- intro|aim|fly|explode|dance|gameover
local angle            = 45
local velocity         = FIRE_POWER_SPEED

-- per-player aim memory (persists across rounds, reset on new game)
local angles           = { 45, 45 }
local velocities       = { FIRE_POWER_SPEED, FIRE_POWER_SPEED }

-- key auto-repeat state
local hold_timers      = { up = 0, down = 0, left = 0, right = 0 }

local sun_shock        = false
local exploding_gi     = 0
local dance_timer      = 0
local dance_player     = 0
local game_winner      = 0

local paused           = false
local overlay          = nil

-- Menu handles and audio state.
local sound_item, music_item, pause_item
local gravity_items    = {}
local sound_on         = true
local music_on         = true
local music_ready      = false
local SND              = {}

-- ─── Audio ────────────────────────────────────────────────────────────────
local function try_load_sample(paths)
  for _, path in ipairs(paths) do
    local ok, id = pcall(sound.load, path)
    if ok and id then return id end
  end
  return nil
end

SND.click = try_load_sample({ "click sound.wav", "../click sound.wav", "examples/click sound.wav" })
SND.pop   = try_load_sample({ "pop.wav", "../pop.wav", "examples/pop.wav" })

local function play_effect(name, opts)
  if not sound_on then return end
  local id = SND[name]
  if id then pcall(sound.play, id, opts) end
end

local function play_note(name, duration)
  if sound_on then pcall(playnote, name, duration) end
end

local function play_chord(notes, duration)
  if not sound_on then return end
  for _, name in ipairs(notes) do pcall(playnote, name, duration) end
end

local function ensure_music()
  if music_ready then return true end
  for _, path in ipairs({ "examples/my song.mid", "my song.mid", "../my song.mid" }) do
    if pcall(music.load, path) then
      music_ready = true
      break
    end
  end
  if music_ready then
    pcall(music.loop, true)
    pcall(music.volume, 0.28)
  end
  return music_ready
end

local function set_music(on)
  music_on = on and ensure_music()
  if music_on then
    pcall(music.play)
  else
    pcall(music.pause)
  end
  if music_item then menu.set_checked(music_item, music_on) end
end

-- ─── Building Span Cache ─────────────────────────────────────────────────
local function rebuild_building_cache(b)
  local spans = {}
  local win_w = sx(3)
  local win_h = sy(6)

  for row = 1, b.rows do
    local grid_row = b.grid[row]
    local py = b.gy + (row - 1) * CELL
    local ph = math.min(CELL, b.bottom - py)
    if ph > 0 then
      local col = 1
      while col <= b.cols do
        if grid_row[col] then
          local start = col
          while col <= b.cols and grid_row[col] do
            col = col + 1
          end
          local px = b.gx + (start - 1) * CELL
          local pw = math.min((col - start) * CELL, b.x + b.w - px)
          if pw > 0 then
            spans[#spans + 1] = { px, py, pw, ph }
          end
        else
          col = col + 1
        end
      end
    end
  end

  local active_windows = {}
  for _, w in ipairs(b.windows) do
    local wc = math.floor((w.x - b.gx) / CELL) + 1
    local wr = math.floor((w.y - b.gy) / CELL) + 1
    if wr >= 1 and wr <= b.rows and wc >= 1 and wc <= b.cols and b.grid[wr][wc] then
      active_windows[#active_windows + 1] = {
        w.x, w.y, win_w, win_h, w.lit and "yellow" or "black",
      }
    end
  end

  b.spans = spans
  b.active_windows = active_windows
  b.dirty = false
end

-- ─── Aim Memory / City Generator / Placement ─────────────────────────────
local function save_aim()
  angles[current_player] = angle
  velocities[current_player] = velocity
end

local function load_aim()
  angle = angles[current_player]
  velocity = velocities[current_player]
end

local function switch_player()
  save_aim()
  current_player = 3 - current_player
  load_aim()
end

local function make_city()
  buildings = {}
  local slope   = math.random(6)
  local bottom  = H - sy(15)
  local ht_inc  = sy(10)
  local def_bw  = sx(37)
  local rand_h  = sy(120)

  local new_h
  if slope == 1 then
    new_h = sy(15)
  elseif slope == 2 or slope == 6 then
    new_h = sy(130)
  else
    new_h = sy(15)
  end

  local x = sx(2)
  while x < W - sx(40) do
    if slope == 1 then
      new_h = new_h + ht_inc
    elseif slope == 2 then
      new_h = math.max(sy(10), new_h - ht_inc)
    elseif slope >= 3 and slope <= 5 then
      if x > W / 2 then
        new_h = new_h - 2 * ht_inc
      else
        new_h = new_h + 2 * ht_inc
      end
      new_h = math.max(sy(10), math.min(sy(160), new_h))
    end

    local bw = math.random(math.max(1, math.floor(def_bw))) + def_bw
    if x + bw > W - sx(2) then bw = W - x - sx(2) end
    if bw < sx(15) then break end

    local bh = math.random(math.max(1, math.floor(rand_h))) + new_h
    bh = math.max(sy(30), math.min(H - sy(60), bh))

    local b = {
      x = x, y = bottom - bh, w = bw, h = bh, bottom = bottom,
      windows = {},
      gx = x, gy = bottom - bh,
      cols = math.max(1, math.ceil(bw / CELL)),
      rows = math.max(1, math.ceil(bh / CELL)),
      grid = {},
      spans = {},
      active_windows = {},
      dirty = true,
    }

    for r = 1, b.rows do
      local grid_row = {}
      for c = 1, b.cols do grid_row[c] = true end
      b.grid[r] = grid_row
    end

    local wy = bottom - sy(10)
    while wy > b.y + sy(8) do
      local wx = x + sx(3)
      while wx < x + bw - sx(3) do
        b.windows[#b.windows + 1] = {
          x = wx,
          y = wy - sy(6),
          lit = math.random(3) ~= 1,
        }
        wx = wx + sx(10)
      end
      wy = wy - sy(15)
    end

    rebuild_building_cache(b)
    buildings[#buildings + 1] = b
    x = x + bw + sx(2)
  end

  -- Wind: FnRan(10)-5, occasionally ± FnRan(10)
  wind = math.random(10) - 5
  if math.random(3) == 1 then
    if wind >= 0 then
      wind = wind + math.random(10)
    else
      wind = wind - math.random(10)
    end
  end
  wind_accel = (wind / 5) * SX
end

local function place_gorillas()
  local nb = #buildings
  if nb == 0 then
    gorillas = {
      { x = W * 0.2, ground_y = H - sy(20), facing = 1, color = PLAYER_COLORS[1] },
      { x = W * 0.8, ground_y = H - sy(20), facing = -1, color = PLAYER_COLORS[2] },
    }
    return
  end

  local b1, b2
  if nb >= 4 then
    b1 = math.random(2) + 1
    b2 = nb - (math.random(2) - 1)
  elseif nb == 3 then
    b1, b2 = 1, 3
  elseif nb == 2 then
    b1, b2 = 1, 2
  else
    b1, b2 = 1, 1
  end

  local function mk(idx, facing, offset_x, color)
    local b = buildings[idx]
    return {
      x = b.x + b.w / 2 + (offset_x or 0),
      ground_y = b.y,
      facing = facing,
      color = color,
    }
  end

  if b1 == b2 then
    gorillas = {
      mk(b1, 1, -math.min(sx(8), buildings[b1].w * 0.15), PLAYER_COLORS[1]),
      mk(b2, -1, math.min(sx(8), buildings[b2].w * 0.15), PLAYER_COLORS[2]),
    }
  else
    gorillas = {
      mk(b1, 1, 0, PLAYER_COLORS[1]),
      mk(b2, -1, 0, PLAYER_COLORS[2]),
    }
  end
end

-- ─── Scene Drawing ──────────────────────────────────────────────────────
local function draw_city()
  for _, b in ipairs(buildings) do
    if b.dirty then
      rebuild_building_cache(b)
    end
    pen("purple", 1)
    for _, sp in ipairs(b.spans) do
      fullrectangle(sp[1], sp[2], sp[3], sp[4])
    end
    for _, win in ipairs(b.active_windows) do
      pen(win[5], 1)
      fullrectangle(win[1], win[2], win[3], win[4])
    end
  end
end

local function draw_sun(shock)
  local cx, cy = W / 2, sy(25)
  local r = sx(12)

  set_pen("orange", 2.5 * GS)
  fullcircle(cx, cy, r + sx(1), "orange")
  fullcircle(cx, cy, r, "orange")

  set_pen("orange", 2.5 * GS)
  for i = 0, 11 do
    local a = i * math.pi / 6
    line(cx + math.cos(a) * sx(20), cy + math.sin(a) * sy(20),
         cx + math.cos(a) * sx(40), cy + math.sin(a) * sy(40))
  end

  if shock then
    set_pen("black", 1.6 * GS)
    fullcircle(cx, cy + sy(5), sx(3), "black")
  else
    set_pen("black", 1.6 * GS)
    arc(cx, cy, sx(7), 30, 150)
  end

  set_pen("black", 1.6 * GS)
  fullcircle(cx - sx(3), cy - sy(2), sx(1.6), "black")
  fullcircle(cx + sx(3), cy - sy(2), sx(1.6), "black")
end

local function draw_banana()
  if not banana then return end

  -- Faint crayon trail, sampled from the banana's recent positions.
  if banana.trail and #banana.trail > 1 then
    set_pen("orange", 1.6 * GS)
    for i = 2, #banana.trail do
      local a, b = banana.trail[i - 1], banana.trail[i]
      line(a[1], a[2], b[1], b[2])
    end
  end

  local vx = banana.vx + wind_accel * banana.t
  local vy = -banana.vy_up * SY + GRAVITY * SY * banana.t
  local heading = math.atan(vy, vx) + banana.t * 1.5
  local len = 6.5 * GS
  local bx, by = banana.x, banana.y
  local ex, ey = bx + math.cos(heading) * len, by + math.sin(heading) * len
  local tx, ty = bx - math.cos(heading) * len, by - math.sin(heading) * len
  local ox, oy = -math.sin(heading), math.cos(heading)
  local mx, my = bx + ox * 2.4 * GS, by + oy * 2.4 * GS

  arc_through(tx, ty, mx, my, ex, ey, "gold", 2.0 * GS)
  set_pen("saddlebrown", 0.9 * GS)
  line(ex, ey, ex + math.cos(heading) * 2.2 * GS,
       ey + math.sin(heading) * 2.2 * GS)
  set_pen("lightyellow", 0.6 * GS)
  arc_through(tx + ox * 0.4 * GS, ty + oy * 0.4 * GS,
              mx, my,
              ex + ox * 0.4 * GS, ey + oy * 0.4 * GS,
              "lightyellow", 0.5 * GS)
end

-- Interpolate a fire color: yellow-hot core -> orange -> red rim.
local function fire_color(t)
  local g
  if t < 0.5 then
    g = 255 - 90 * t * 2          -- yellow (255) -> orange (165)
  else
    g = 165 - 165 * (t - 0.5) * 2 -- orange (165) -> red (0)
  end
  g = math.max(0, math.min(255, math.floor(g + 0.5)))
  return string.format("#ff%02x00", g)
end

local function draw_explosion_visual()
  if not explosion then return end
  local r = explosion.r
  if r <= 1 then return end
  -- Concentric solid circles, drawn rim-to-core, blend into a yellow->red
  -- gradient. More circles than the old three hard-edged discs.
  local steps = math.max(8, math.floor(r / (2 * GS)))
  for i = steps, 1, -1 do
    local t = i / steps
    fullcircle(explosion.x, explosion.y, r * t, fire_color(t))
  end
end

-- ─── Smoke ────────────────────────────────────────────────────────────────
local function update_smoke()
  for i = #smoke, 1, -1 do
    local s = smoke[i]
    s.age = s.age + 1
    s.x = s.x + s.vx
    s.y = s.y + s.vy
    s.vy = s.vy * 0.97
    s.size = s.size + 0.15
    if s.age >= s.life then
      table.remove(smoke, i)
    end
  end
end

local function draw_smoke()
  for _, s in ipairs(smoke) do
    local t = s.age / s.life
    local color
    if t < 0.4 then
      color = "darkgray"
    elseif t < 0.75 then
      color = "gray"
    else
      color = "lightgray"
    end
    set_pen(color, math.max(1, s.size))
    blot(s.x, s.y)
    blot(s.x + s.vx * 2, s.y + s.vy * 2)
  end
end

-- ─── Text UI ─────────────────────────────────────────────────────────────
local function draw_panel(x, y, w, h, fill, accent)
  set_pen(fill or "lightyellow", 1.0 * UI)
  fullrectangle(x, y, w, h)
  if accent then
    set_pen(accent, 1.2 * UI)
    fullrectangle(x, y, w, math.max(4, sy(2)))
  end
  set_pen("black", 0.8 * UI)
  rectangle(x, y, w, h)
end

local function draw_modal(title, lines, footer, accent)
  local tw, th = text.measure(title, STYLE.title)
  local maxw, bodyh = 0, 0
  local gap = sy(2)
  for i, line in ipairs(lines) do
    local w, h = text.measure(line, STYLE.body)
    maxw = math.max(maxw, w)
    bodyh = bodyh + h + (i < #lines and gap or 0)
  end
  local fw, fh = 0, 0
  if footer then
    fw, fh = text.measure(footer, STYLE.footer)
  end

  local pad = sx(16)
  local block_gap = sy(6)
  local bw = math.max(tw, maxw, fw) + pad * 2
  local bh = pad * 2 + th + block_gap + bodyh
             + (footer and (block_gap + fh) or 0)
  local bx = (W - bw) / 2
  local by = math.max(sy(16), (H - bh) / 2)

  draw_panel(bx, by, bw, bh, "lightyellow", accent or "orange")
  text.draw(title, bx + (bw - tw) / 2, by + pad, STYLE.title)

  local yy = by + pad + th + block_gap
  for i, line in ipairs(lines) do
    local lw, lh = text.measure(line, STYLE.body)
    text.draw(line, bx + (bw - lw) / 2, yy, STYLE.body)
    yy = yy + lh + (i < #lines and gap or 0)
  end

  if footer then
    text.draw(footer, bx + (bw - fw) / 2, by + bh - pad - fh, STYLE.footer)
  end
end

local function draw_hud()
  -- Scoreboard in the players' colours.
  local p1 = "P1  " .. scores[1]
  local p2 = "P2  " .. scores[2]
  local p2w = text.measure(p2, STYLE.hud)
  text.draw(p1, sx(12), sy(5), {
    size = STYLE.hud.size, weight = 800, color = PLAYER_COLORS[1],
  })
  text.draw(p2, W - sx(12) - p2w, sy(5), {
    size = STYLE.hud.size, weight = 800, color = PLAYER_COLORS[2],
  })
  text.draw("FIRST TO " .. MAX_POINTS, (W - text.measure("FIRST TO " .. MAX_POINTS, STYLE.small)) / 2,
            sy(8), STYLE.small)

  -- Bottom control strip.
  local bar_h = math.max(30, sy(11))
  local bar_y = H - bar_h
  set_pen("lightyellow", 1.0 * UI)
  fullrectangle(0, bar_y, W, bar_h)
  set_pen("black", 0.8 * UI)
  line(0, bar_y, W, bar_y)

  local _, hh = text.measure("x", STYLE.small)
  local ty = bar_y + (bar_h - hh) / 2
  local hint = "UP/DOWN aim   LEFT/RIGHT power   SHIFT x5   SPACE throw   P pause"
  text.draw(hint, sx(12), ty, STYLE.small)

  local wtext = "WIND  0"
  if wind ~= 0 then
    wtext = "WIND  " .. (wind > 0 and "+" or "") .. wind
  end
  local ww = text.measure(wtext, STYLE.wind)
  local wx = W - sx(12) - ww
  text.draw(wtext, wx, ty, STYLE.wind)

  local ax = wx - sx(46)
  local ay = bar_y + bar_h / 2
  if wind ~= 0 then
    set_pen("black", 1.0 * UI)
    if wind > 0 then
      line(ax, ay, ax + sx(18), ay)
      line(ax + sx(18), ay, ax + sx(13), ay - sy(3))
      line(ax + sx(18), ay, ax + sx(13), ay + sy(3))
    else
      line(ax, ay, ax + sx(18), ay)
      line(ax, ay, ax + sx(5), ay - sy(3))
      line(ax, ay, ax + sx(5), ay + sy(3))
    end
  end

  -- The current player's aim readout.
  if state == "aim" then
    local color = PLAYER_COLORS[current_player]
    local lines = {
      { "PLAYER " .. current_player, { size = STYLE.hud.size, weight = 800, color = color } },
      { "ANGLE   " .. angle, STYLE.body },
      { "POWER   " .. velocity, STYLE.body },
    }
    local pad = sx(10)
    local gap = sy(2)
    local maxw, totalh = 0, 0
    for i, entry in ipairs(lines) do
      local w, h = text.measure(entry[1], entry[2])
      maxw = math.max(maxw, w)
      totalh = totalh + h + (i > 1 and gap or 0)
    end
    local bw = maxw + pad * 2
    local bh = totalh + pad * 2
    local bx = current_player == 1 and sx(12) or (W - sx(12) - bw)
    local by = sy(30)
    draw_panel(bx, by, bw, bh, "lightyellow", color)
    local yy = by + pad
    for i, entry in ipairs(lines) do
      text.draw(entry[1], bx + pad, yy, entry[2])
      local _, h = text.measure(entry[1], entry[2])
      yy = yy + h + (i < #lines and gap or 0)
    end
  end
end

local function draw_banner(str, color)
  local style = { size = STYLE.title.size, weight = 800, color = color }
  local w, h = text.measure(str, style)
  local pad = sx(14)
  local x = (W - w) / 2
  local y = sy(34)
  draw_panel(x - pad, y - pad / 2, w + pad * 2, h + pad, "lightyellow", color)
  text.draw(str, x, y, style)
end

local function draw_intro()
  draw_modal("GORILLAS", {
    "Exploding bananas and wind",
    "",
    "UP / DOWN     aim angle",
    "LEFT / RIGHT  power",
    "SHIFT         fine control (x5)",
    "SPACE         throw the banana",
    "P             pause",
    "",
    "The Game menu has sound, music,",
    "gravity, and new games.",
  }, "PRESS SPACE OR CLICK TO START", "orange")
end

local function draw_gameover()
  draw_modal("GAME OVER", {
    "PLAYER " .. game_winner .. " WINS",
    "SCORE   P1 " .. scores[1] .. "   P2 " .. scores[2],
    "",
    "First to " .. MAX_POINTS .. " wins the match.",
  }, "SPACE TO PLAY AGAIN", PLAYER_COLORS[game_winner])
end

local function draw_pause()
  draw_modal("PAUSED", {
    "Take a breath.",
  }, "P or Game menu to resume", "orange")
end

local function draw_overlay()
  if overlay then
    draw_modal(overlay.title, overlay.lines, overlay.footer, "royalblue")
  end
end

-- ─── Input Helpers ───────────────────────────────────────────────────────
local function clear_hold_timers()
  hold_timers.up = 0
  hold_timers.down = 0
  hold_timers.left = 0
  hold_timers.right = 0
end

local function step_axis(slot, is_down, is_pressed)
  if not is_down then
    hold_timers[slot] = 0
    return 0
  end
  if is_pressed then
    hold_timers[slot] = 0
    return 1
  end
  hold_timers[slot] = hold_timers[slot] + 1
  if hold_timers[slot] >= REPEAT_DELAY then
    if (hold_timers[slot] - REPEAT_DELAY) % REPEAT_RATE == 0 then
      return 1
    end
  end
  return 0
end

-- ─── Shot Firing ─────────────────────────────────────────────────────────
local function fire_shot()
  save_aim()
  local s = gorillas[current_player]
  local a_deg = current_player == 2 and (180 - angle) or angle
  local a_rad = math.rad(a_deg)

  local launch_x = s.x + s.facing * sx(20)
  local launch_y = s.ground_y - 44 * GS

  if velocity < 2 then
    exploding_gi = current_player
    state = "explode"
    explosion = {
      x = s.x,
      y = s.ground_y - 15 * GS,
      r = 1,
      max = sy(50),
      phase = "expand",
      gorilla = true,
    }
    sun_shock = false
    play_effect("pop", { volume = 0.9, pitch = 0.7 })
    play_note("C2", 0.4)
    return
  end

  play_effect("click", { volume = 0.55, pitch = 1.6 })
  play_note("G5", 0.05)

  banana = {
    launch_x = launch_x,
    launch_y = launch_y,
    x = launch_x,
    y = launch_y,
    vx = math.cos(a_rad) * velocity * SX,
    vy_up = math.sin(a_rad) * velocity,
    t = 0,
    player = current_player,
    trail = { { launch_x, launch_y } },
  }
  sun_shock = false
  state = "fly"
end

-- ─── Collision Sampling ──────────────────────────────────────────────────
local function check_hit(px, py, x, y)
  local dx, dy = x - px, y - py
  local dist = math.max(math.abs(dx), math.abs(dy))
  local steps = math.max(1, math.ceil(dist / 2))
  for i = 1, steps do
    local tt = i / steps
    local cx = px + dx * tt
    local cy = py + dy * tt

    if cx < -sx(50) or cx > W + sx(50) then
      return "offscreen", cx, cy, 0
    end
    if cy >= H - sy(5) then
      return "ground", cx, H - sy(5), 0
    end
    local ddx, ddy = cx - W / 2, cy - sy(25)
    if ddx * ddx + ddy * ddy < (sx(14)) ^ 2 and cy < sy(45) then
      return "sun", cx, cy, 0
    end
    for gi = 1, 2 do
      local g = gorillas[gi]
      if g and math.abs(cx - g.x) < sx(16)
         and cy > g.ground_y - sy(32) and cy < g.ground_y + sy(2) then
        return "gorilla", cx, cy, gi
      end
    end
    for _, b in ipairs(buildings) do
      if cx >= b.x and cx <= b.x + b.w
         and cy >= b.y and cy <= b.bottom then
        local col = math.floor((cx - b.gx) / CELL) + 1
        local row = math.floor((cy - b.gy) / CELL) + 1
        if row >= 1 and row <= b.rows and col >= 1 and col <= b.cols
           and b.grid[row] and b.grid[row][col] then
          return "building", cx, cy, 0
        end
      end
    end
  end
  return nil
end

local function punch_hole(cx, cy, r)
  local r2 = (r + CELL) * (r + CELL)
  for _, b in ipairs(buildings) do
    if cx + r >= b.x and cx - r <= b.x + b.w
       and cy + r >= b.y and cy - r <= b.bottom then
      local c0 = math.max(1, math.floor((cx - r - b.gx) / CELL) + 1)
      local c1 = math.min(b.cols, math.floor((cx + r - b.gx) / CELL) + 1)
      local r0 = math.max(1, math.floor((cy - r - b.gy) / CELL) + 1)
      local r1 = math.min(b.rows, math.floor((cy + r - b.gy) / CELL) + 1)
      local modified = false
      for row = r0, r1 do
        local gy = b.gy + (row - 0.5) * CELL
        local dyy = gy - cy
        if dyy * dyy <= r2 then
          local grid_row = b.grid[row]
          for col = c0, c1 do
            local gx = b.gx + (col - 0.5) * CELL
            local dxx = gx - cx
            if dxx * dxx + dyy * dyy <= r2 and grid_row[col] then
              grid_row[col] = false
              modified = true
              smoke[#smoke + 1] = {
                x = gx,
                y = gy,
                vx = (math.random() - 0.5) * 1.4,
                vy = -math.random() * 2.2 - 0.4,
                age = 0,
                life = math.random(25, 45),
                size = math.max(1, 0.4 * GS),
              }
            end
          end
        end
      end
      if modified then
        b.dirty = true
      end
    end
  end
end

-- ─── Explosion Lifecycle ──────────────────────────────────────────────────
local function start_explosion(x, y, big)
  explosion = {
    x = x,
    y = y,
    r = 1,
    max = big and sy(30) or sy(20),
    phase = "expand",
    gorilla = big,
  }
  state = "explode"
  play_effect("pop", {
    volume = big and 0.95 or 0.6,
    pitch = big and 0.75 or 1.25,
  })
  play_note(big and "C2" or "G2", big and 0.4 or 0.12)
end

local function update_explosion()
  if not explosion then
    state = "aim"
    return
  end
  if explosion.phase == "expand" then
    explosion.r = explosion.r + 3
    punch_hole(explosion.x, explosion.y, explosion.r)
    if explosion.r >= explosion.max then
      explosion.phase = "contract"
    end
  else
    explosion.r = explosion.r - 5
    if explosion.r <= 0 then
      local was_gorilla = explosion.gorilla
      explosion = nil
      if was_gorilla then
        local scorer = 3 - exploding_gi
        scores[scorer] = scores[scorer] + 1
        paused = false
        if pause_item then menu.set_checked(pause_item, false) end
        if scores[scorer] >= MAX_POINTS then
          game_winner = scorer
          state = "gameover"
          play_chord({ "C5", "E5", "G5" }, 0.4)
        else
          dance_player = scorer
          dance_timer = 60
          state = "dance"
          play_chord({ "C5", "E5", "G5" }, 0.2)
        end
      else
        switch_player()
        clear_hold_timers()
        state = "aim"
      end
    end
  end
end

-- ─── Banana Step ──────────────────────────────────────────────────────────
local function update_banana()
  if not banana then return end
  local ox, oy = banana.x, banana.y
  banana.t = banana.t + DT
  local t = banana.t
  banana.x = banana.launch_x + banana.vx * t + 0.5 * wind_accel * t * t
  banana.y = banana.launch_y - banana.vy_up * SY * t
             + 0.5 * GRAVITY * SY * t * t

  local trail = banana.trail
  trail[#trail + 1] = { banana.x, banana.y }
  if #trail > 40 then
    table.remove(trail, 1)
  end

  local hit, hx, hy, gi = check_hit(ox, oy, banana.x, banana.y)

  if hit == "sun" then
    sun_shock = true
  elseif hit == "gorilla" then
    banana = nil
    exploding_gi = gi
    start_explosion(hx, hy, true)
  elseif hit == "offscreen" then
    banana = nil
    sun_shock = false
    switch_player()
    clear_hold_timers()
    state = "aim"
  elseif hit == "building" or hit == "ground" then
    banana = nil
    sun_shock = false
    start_explosion(hx, hy, false)
  end
end

-- ─── Rounds And Menus ─────────────────────────────────────────────────────
local function new_round()
  make_city()
  place_gorillas()
  banana = nil
  explosion = nil
  smoke = {}
  exploding_gi = 0
  sun_shock = false
  current_player = 1
  load_aim()
  clear_hold_timers()
  paused = false
  if pause_item then menu.set_checked(pause_item, false) end
  state = "aim"
end

local function toggle_pause()
  if state ~= "aim" and state ~= "fly" and state ~= "explode" and state ~= "dance" then
    paused = false
    return
  end
  paused = not paused
  if pause_item then menu.set_checked(pause_item, paused) end
  play_effect("click", { volume = 0.5, pitch = 1.2 })
end

local function start_match()
  overlay = nil
  scores = { 0, 0 }
  game_winner = 0
  angles = { 45, 45 }
  velocities = { FIRE_POWER_SPEED, FIRE_POWER_SPEED }
  paused = false
  if pause_item then menu.set_checked(pause_item, false) end
  new_round()
  play_effect("click", { volume = 0.5, pitch = 1.4 })
end

local function show_controls()
  overlay = {
    title = "CONTROLS",
    lines = {
      "UP / DOWN     aim angle",
      "LEFT / RIGHT  power",
      "SHIFT         fine control (x5)",
      "SPACE         throw the banana",
      "P             pause",
      "",
      "The Game menu also has sound, music,",
      "gravity, and new games.",
    },
    footer = "SPACE / ENTER to close",
  }
  play_effect("click")
end

local function show_about()
  overlay = {
    title = "GORILLAS",
    lines = {
      "A Crayon port of QBasic GORILLA.BAS.",
      "",
      "Drawn with arcs instead of rectangles.",
      "Native menus, variable-font text,",
      "MIDI music, and sound effects.",
      "",
      "Crayon by Sylvain Saucier.",
    },
    footer = "SPACE / ENTER to close",
  }
  play_effect("click")
end

-- ─── Native Menu ──────────────────────────────────────────────────────────
local game_menu = menu.add("Game")

menu.item(game_menu, "New game", {
  accelerator = "CmdOrCtrl+N",
  on_click = function() start_match() end,
})

menu.item(game_menu, "New round", {
  on_click = function()
    overlay = nil
    new_round()
    play_effect("click", { volume = 0.5, pitch = 1.3 })
  end,
})

menu.separator(game_menu)

pause_item = menu.item(game_menu, "Pause", {
  checked = false,
  accelerator = "CmdOrCtrl+P",
  on_click = function()
    toggle_pause()
    menu.set_checked(pause_item, paused)
  end,
})

menu.separator(game_menu)

sound_item = menu.item(game_menu, "Sound effects", {
  checked = sound_on,
  on_click = function()
    sound_on = not sound_on
    menu.set_checked(sound_item, sound_on)
    if sound_on then
      play_effect("click", { volume = 0.6, pitch = 1.2 })
    end
  end,
})

music_item = menu.item(game_menu, "Music", {
  checked = music_on,
  on_click = function()
    set_music(not music_on)
    play_effect("click", { volume = 0.5, pitch = 1.2 })
  end,
})

menu.separator(game_menu)

local gravity_menu = menu.submenu(game_menu, "Gravity")
local GRAVITIES = {
  { name = "Moon   1.6", value = 1.6 },
  { name = "Earth   9.8", value = 9.8 },
  { name = "Jupiter  24.8", value = 24.8 },
}

local function set_gravity(value)
  GRAVITY = value
  for i, entry in ipairs(GRAVITIES) do
    menu.set_checked(gravity_items[i], GRAVITY == entry.value)
  end
  play_effect("click", { volume = 0.5, pitch = 1.1 })
end

for i = 1, #GRAVITIES do
  local entry = GRAVITIES[i]
  local value = entry.value
  gravity_items[i] = menu.item(gravity_menu, entry.name, {
    checked = GRAVITY == value,
    on_click = function() set_gravity(value) end,
  })
end

menu.separator(game_menu)
menu.item(game_menu, "Controls", { on_click = show_controls })

local help_menu = menu.add("Help")
menu.item(help_menu, "Controls", { on_click = show_controls })
menu.item(help_menu, "About", { on_click = show_about })

-- ─── Opening Scene ─────────────────────────────────────────────────────────
make_city()
place_gorillas()
set_music(true)

local function gorilla_pose(i)
  if state == "dance" and dance_player == i then
    return (math.floor((60 - dance_timer) / 15) % 2 == 0) and 1 or 2
  end
  if (state == "aim" or state == "fly" or state == "explode") and i == current_player then
    return 1
  end
  return 3
end

-- ─── Main Loop ───────────────────────────────────────────────────────────
while true do
  local resized = refresh_metrics()
  if resized and state ~= "intro" and state ~= "gameover" then
    new_round()
  end

  -- Input and updates.
  if overlay then
    if keydown("space") or keydown("enter") or keydown("escape") then
      overlay = nil
    end
  else
    if state ~= "intro" and state ~= "gameover" and keydown("p") then
      toggle_pause()
    end

    if not paused then
      if state == "intro" then
        if keydown("space") or keydown("enter") or mouse_click("left") then
          start_match()
        end

      elseif state == "aim" then
        local step = key("shift") and 5 or 1

        local up_hit = step_axis("up", key("up") or key("w"), keydown("up") or keydown("w"))
        local dn_hit = step_axis("down", key("down") or key("s"), keydown("down") or keydown("s"))
        local rt_hit = step_axis("right", key("right") or key("d"), keydown("right") or keydown("d"))
        local lt_hit = step_axis("left", key("left") or key("a"), keydown("left") or keydown("a"))

        if up_hit > 0 then angle = math.min(180, angle + step) end
        if dn_hit > 0 then angle = math.max(0, angle - step) end
        if rt_hit > 0 then velocity = math.min(100, velocity + step) end
        if lt_hit > 0 then velocity = math.max(1, velocity - step) end

        if keydown("space") or keydown("f") or mouse_click("left") then
          clear_hold_timers()
          fire_shot()
        end

      elseif state == "fly" then
        update_banana()

      elseif state == "explode" then
        update_explosion()

      elseif state == "dance" then
        dance_timer = dance_timer - 1
        if dance_timer <= 0 then
          new_round()
        end

      elseif state == "gameover" then
        if keydown("space") or keydown("enter") or mouse_click("left") then
          state = "intro"
          scores = { 0, 0 }
          game_winner = 0
          angles = { 45, 45 }
          velocities = { FIRE_POWER_SPEED, FIRE_POWER_SPEED }
          overlay = nil
          banana = nil
          explosion = nil
          exploding_gi = 0
          sun_shock = false
          make_city()
          place_gorillas()
          play_effect("click", { volume = 0.5, pitch = 1.2 })
        end
      end
    end
  end

  -- Draw one complete frame; clearing keeps the new arc-drawn gorillas crisp
  -- instead of letting their translucent strokes accumulate.
  update_smoke()
  clear()
  draw_sun(sun_shock)
  draw_city()
  draw_smoke()

  if #gorillas >= 2 then
    if exploding_gi ~= 1 then
      draw_gorilla(gorillas[1], gorilla_pose(1))
    end
    if exploding_gi ~= 2 then
      draw_gorilla(gorillas[2], gorilla_pose(2))
    end
  end

  if banana then draw_banana() end
  if explosion then draw_explosion_visual() end

  if state == "dance" then
    draw_banner("PLAYER " .. dance_player .. " SCORES!", PLAYER_COLORS[dance_player])
  end

  if state ~= "intro" and state ~= "gameover" then
    draw_hud()
  end

  if overlay then
    draw_overlay()
  elseif state == "intro" then
    draw_intro()
  elseif state == "gameover" then
    draw_gameover()
  elseif paused then
    draw_pause()
  end

  flip()
end
