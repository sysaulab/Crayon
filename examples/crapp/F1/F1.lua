-- version 1
-- f1.lua — CRAYON GP: a pseudo-3D Formula 1 racer (OutRun style)
-- Arrows / A-D steer, Up / W throttle, Down / S brake, R restarts.
flipon(60)

-- ─── Small helpers ──────────────────────────────────────────────────────
local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

local function sign(v)
  if v < 0 then return -1 elseif v > 0 then return 1 else return 0 end
end

-- ─── Live geometry (follows the canvas size) ────────────────────────────
local W, H = 0, 0
local HORIZON, ROADH, CARU, HUD_PX, TITLE_PX

local function refresh_metrics()
  local nw, nh = canvas.w(), canvas.h()
  if nw ~= W or nh ~= H then
    W, H = nw, nh
    HORIZON = math.floor(H * 0.37)
    ROADH   = W * 0.44          -- half road width at the bottom of the screen
    CARU    = W * 0.0042        -- pixels per car design unit at the camera plane
    HUD_PX  = clamp(math.floor(H / 380), 2, 5)
    TITLE_PX = clamp(math.floor(H / 115), 4, 14)
  end
end

refresh_metrics()

-- ─── Text (embedded Noto Sans Mono) ────────────────────────────────────
local TEXT_SCALE = 10
local TEXT_MAX = 256
local CAP_TOP = 0.352

local function font_size(px)
  return math.min((px or 2) * TEXT_SCALE, TEXT_MAX)
end

local function font_attrs(px, color)
  return {
    size = font_size(px),
    weight = 700,
    color = color or "black",
    line_height = 1,
  }
end

local function text_w(str, px)
  return (text.measure(str, font_attrs(px)))
end

local function draw_text(x, y, str, px, color)
  local attrs = font_attrs(px, color)
  text.draw(str, x, y - attrs.size * CAP_TOP, attrs)
end

local function text_centered(y, str, px, color)
  draw_text(math.floor(W * 0.5 - text_w(str, px) * 0.5), y, str, px, color)
end

local function label(x, y, str, px, fg, bg)
  local w = text_w(str, px)
  pen(bg, 1)
  fullrectangle(x - math.floor(px * 1.5), y - math.floor(px * 1.5), w + px * 3, 7 * px + px * 3)
  draw_text(x, y, str, px, fg)
end

local function banner(y, str, px, fg)
  local w = text_w(str, px)
  pen("black", 1)
  fullrectangle(math.floor(W * 0.5 - w * 0.5 - px * 3), y - px * 3,
           w + px * 6, 7 * px + px * 6)
  text_centered(y, str, px, fg)
end

-- ─── Soundtrack ─────────────────────────────────────────────────────────
local MUSIC_FILE = "f1.mid"
local DEFAULT_MUSIC_VOLUME = 0.7

local function get_setting(key, fallback)
  local ok, v = pcall(setting, key)
  if not ok or v == nil then return fallback end
  return v
end

local function set_setting(key, value)
  pcall(setting, key, value)
end

local audio = {
  available   = false,
  enabled     = get_setting("music_enabled", true) and true or false,
  volume      = clamp(tonumber(get_setting("music_volume", DEFAULT_MUSIC_VOLUME))
                      or DEFAULT_MUSIC_VOLUME, 0, 1),
  toast       = "",
  toast_timer = 0,
}

local function music_toast(str)
  audio.toast = str
  audio.toast_timer = 1.6
end

local function apply_music_volume()
  if audio.available then pcall(music.volume, audio.volume) end
end

local function init_music()
  local ok = pcall(music.load, MUSIC_FILE)
  if not ok then
    print("[music] could not load " .. MUSIC_FILE)
    return
  end
  audio.available = true
  pcall(music.loop, true)
  apply_music_volume()
  if audio.enabled then pcall(music.play) end
end

local function toggle_music()
  if not audio.available then
    music_toast("NO SOUNDTRACK")
    return
  end
  audio.enabled = not audio.enabled
  set_setting("music_enabled", audio.enabled)
  if audio.enabled then pcall(music.play) else pcall(music.pause) end
  music_toast(audio.enabled and "MUSIC ON" or "MUSIC OFF")
end

local function change_music_volume(delta)
  audio.volume = clamp(audio.volume + delta, 0, 1)
  set_setting("music_volume", audio.volume)
  apply_music_volume()
  music_toast(string.format("MUSIC %d%%", math.floor(audio.volume * 100 + 0.5)))
  if audio.volume > 0 and not audio.enabled then
    audio.enabled = true
    set_setting("music_enabled", true)
    if audio.available then pcall(music.play) end
  end
end

local function draw_audio_toast()
  if audio.toast_timer <= 0 or audio.toast == "" then return end
  local px = math.max(3, math.floor(H / 280))
  banner(math.floor(H * 0.80), audio.toast, px,
         audio.enabled and "limegreen" or "lightgray")
end

-- ─── Track shape ────────────────────────────────────────────────────────
local ARCADE_TRACK = {
  name = "ARCADE",
  country = "",
  laps = nil,
  lap_length = 5000,
  curve = function(d)
    return 0.95 * math.sin(d * 0.00108)
         + 0.34 * math.sin(d * 0.00287 + 1.3)
         + 0.12 * math.sin(d * 0.00690 + 0.6)
  end,
}

-- Championship circuits, raced in this order.
local CIRCUITS = {
  {
    name = "MONZA", country = "ITALY", laps = 5, lap_length = 5000,
    curve = function(d)
      return 0.90 * math.sin(d * 0.0007)
           + 0.45 * math.sin(d * 0.0019 + 0.5)
           + 0.12 * math.sin(d * 0.0052 + 1.2)
    end,
  },
  {
    name = "MONACO", country = "MONACO", laps = 5, lap_length = 4000,
    curve = function(d)
      return 0.60 * math.sin(d * 0.0028)
           + 0.28 * math.sin(d * 0.0060 + 1.2)
           + 0.10 * math.sin(d * 0.0120 + 2.1)
    end,
  },
  {
    name = "SILVERSTONE", country = "UK", laps = 5, lap_length = 6000,
    curve = function(d)
      return 0.85 * math.sin(d * 0.0012 + 0.3)
           + 0.45 * math.sin(d * 0.0028 + 1.4)
           + 0.18 * math.sin(d * 0.0065 + 0.8)
    end,
  },
  {
    name = "SUZUKA", country = "JAPAN", laps = 5, lap_length = 6500,
    curve = function(d)
      return 0.80 * math.sin(d * 0.0015 + 0.7)
           + 0.50 * math.sin(d * 0.0035 + 2.0)
           + 0.25 * math.sin(d * 0.0075 + 0.4)
    end,
  },
  {
    name = "SPA", country = "BELGIUM", laps = 5, lap_length = 7000,
    curve = function(d)
      return 0.95 * math.sin(d * 0.0010 + 0.2)
           + 0.50 * math.sin(d * 0.0024 + 1.8)
           + 0.20 * math.sin(d * 0.0056 + 0.9)
    end,
  },
}

local current_track = ARCADE_TRACK

local function track_curve(d)
  return current_track.curve(d)
end

local function track_bend(d)
  return (track_curve(d + 8.0) - track_curve(d - 8.0)) * 0.0625
end

-- ─── Game state ─────────────────────────────────────────────────────────
local Z_NEAR    = 46.0
local MAX_SPEED = 440.0
local MAX_HEALTH = 10
local LANES = { -0.62, 0.0, 0.62 }

-- Championship points for 9 cars.
local POINTS = { 10, 8, 6, 5, 4, 3, 2, 1, 0 }

local state = "welcome"     -- welcome | countdown | race | finished
local mode = "arcade"       -- arcade | competition
local menu_index = 1
local championship_round = 1

local pos, px, speed, steer = 0.0, 0.0, 0.0, 0.0
local lap, raceTime, passed = 1, 0.0, 0
local countdown = 0.0
local crashFlash, lapFlash = 0, 0
local shakeX = 0.0
local time = 0.0
local frame = 0

local health = MAX_HEALTH
local race_position = 1
local finished_position = 1
local finished_time = 0.0
local race_outcome = nil          -- "finished" | "retired"
local last_round_points = 0

local particles = {}

-- Liveries: { body, darker body, accent }
local CAR_PAINT = {
  { "red",    "darkred",   "white"  },
  { "mediumblue", "darkblue", "silver" },
  { "yellow", "orange",    "black"  },
  { "limegreen", "darkgreen", "white"  },
  { "orange", "sienna",    "darkblue" },
  { "darkorchid", "darkblue",  "yellow" },
  { "white",  "lightgray", "red"    },
  { "hotpink", "purple",    "white"  },
  { "darkturquoise", "blue",  "white"  },
}
local PLAYER_PAINT = { "red", "darkred", "white" }

-- Championship drivers. Driver 1 is the player.
local DRIVERS = {}
local function build_drivers()
  DRIVERS = {}
  DRIVERS[1] = { name = "YOU", paint = PLAYER_PAINT, points = 0, number = 1 }
  local names = { "VEGA", "KOVAC", "TANAKA", "MORENO",
                  "BLANC", "LINDQVIST", "OKORO", "SANTOS" }
  for i = 1, 8 do
    DRIVERS[i + 1] = {
      name = names[i],
      paint = CAR_PAINT[i + 1],
      points = 0,
      number = i + 1,
    }
  end
end
build_drivers()

local opps = {}

local function spawn_opponents(base)
  opps = {}
  for i = 1, 8 do
    local paint = CAR_PAINT[((i - 1) % #CAR_PAINT) + 1]
    local lane = LANES[((i - 1) % 3) + 1]
    opps[i] = {
      dist  = base + 420 + i * 330 + math.random() * 180,
      lane  = lane + (math.random() - 0.5) * 0.16,
      speed = 205 + math.random() * 125,
      paint = paint,
      hit   = 0,
      seed  = math.random() * 10,
    }
  end
end

-- Championship grid: 8 rivals staggered ahead of the player.
local function spawn_competition_grid()
  opps = {}
  for i = 1, 8 do
    local d = DRIVERS[i + 1]
    local lane = LANES[((i - 1) % 3) + 1]
    opps[i] = {
      driver = i + 1,
      dist   = 55 + (i - 1) * 45 + math.random() * 15,
      lane   = lane + (math.random() - 0.5) * 0.10,
      speed  = 330 + (i - 1) * 10 + math.random() * 15,
      paint  = d.paint,
      hit    = 0,
      seed   = math.random() * 10,
    }
  end
end

local function compute_position()
  local p = 1
  for _, o in ipairs(opps) do
    if o.dist > pos then p = p + 1 end
  end
  return p
end

local function start_race()
  pos, px, speed, steer = 0.0, 0.0, 0.0, 0.0
  lap, raceTime, passed = 1, 0.0, 0
  crashFlash, lapFlash = 0, 0
  health = MAX_HEALTH
  race_position = 1
  race_outcome = nil
  last_round_points = 0
  particles = {}
  if mode == "competition" then
    current_track = CIRCUITS[championship_round]
    spawn_competition_grid()
  else
    current_track = ARCADE_TRACK
    spawn_opponents(0)
  end
  state = "countdown"
  countdown = 3.0
end

local function start_championship()
  mode = "competition"
  championship_round = 1
  for i = 1, #DRIVERS do DRIVERS[i].points = 0 end
  start_race()
end

-- Award points and hand control to the results screen.
local function finish_race(retired)
  race_outcome = retired and "retired" or "finished"
  if mode == "competition" then
    local entries = {}
    if not retired then
      entries[#entries + 1] = { driver = 1, dist = pos }
    end
    for _, o in ipairs(opps) do
      entries[#entries + 1] = { driver = o.driver, dist = o.dist }
    end
    table.sort(entries, function(a, b) return a.dist > b.dist end)
    if retired then
      entries[#entries + 1] = { driver = 1, dist = -1e18 }
    end
    local prank = 9
    for rank, e in ipairs(entries) do
      local pts = POINTS[rank] or 0
      DRIVERS[e.driver].points = DRIVERS[e.driver].points + pts
      if e.driver == 1 then prank = rank end
    end
    finished_position = prank
    last_round_points = POINTS[prank] or 0
  else
    finished_position = race_position
    last_round_points = 0
  end
  finished_time = raceTime
  state = "finished"
end

local function sorted_standings()
  local list = {}
  for i = 1, #DRIVERS do
    list[#list + 1] = { driver = i, points = DRIVERS[i].points, name = DRIVERS[i].name }
  end
  table.sort(list, function(a, b)
    if a.points ~= b.points then return a.points > b.points end
    return a.driver < b.driver
  end)
  return list
end

spawn_opponents(0)

local function add_particle(x, y, vx, vy, life, size, color)
  if #particles >= 70 then table.remove(particles, 1) end
  particles[#particles + 1] = {
    x = x, y = y, vx = vx, vy = vy,
    life = life, max = life, size = size, color = color,
  }
end

local function solid_disc(cx, cy, r, color, step)
  if r < 1 then return end
  pen(color, 1)
  step = math.max(1, step or 1)
  local yy = -r
  while yy < r do
    local hw = math.sqrt(math.max(0, r * r - yy * yy))
    if hw > 0.5 then fullrectangle(cx - hw, cy + yy, hw * 2, step) end
    yy = yy + step
  end
end

local function solid_capsule(cx, top, h, r, color, step)
  if r < 1 then return end
  pen(color, 1)
  step = math.max(1, step or 1)
  local cy0 = top + r
  local cy1 = top + h - r
  local y = top
  while y < top + h do
    local d
    if y < cy0 then d = cy0 - y
    elseif y > cy1 then d = y - cy1
    else d = 0 end
    local hw = math.sqrt(math.max(0, r * r - d * d))
    if hw > 0.5 then fullrectangle(cx - hw, y, hw * 2, step) end
    y = y + step
  end
end

-- ─── Car painting ───────────────────────────────────────────────────────
local function paint_car(cx, base, s, paint, detail, lean, flame)
  lean = lean or 0
  local body, dark, accent = paint[1], paint[2], paint[3]

  local function X(x, y) return cx + (x + lean * (y / 48.0)) * s end
  local function Y(y) return base - y * s end

  local function box(x, y, w, h, color)
    pen(color, 1)
    fullrectangle(X(x, y + h * 0.5) - w * s * 0.5, Y(y + h), w * s + 1, h * s + 1)
  end
  local function disc(x, y, r, color)
    pen(color, 1)
    fullcircle(X(x, y), Y(y), r * s, color)
  end
  local function seg(x1, y1, x2, y2, color, th)
    pen(color, math.max(1, math.floor((th or 1) * s * 0.55)))
    line(X(x1, y1), Y(y1), X(x2, y2), Y(y2))
  end

  box(0, 0, 54, 2.0, "gray23")

  box(-24, 38, 4, 12, body)
  box( 24, 38, 4, 12, body)
  box(-7, 36, 3, 8, "gray23")
  box( 7, 36, 3, 8, "gray23")
  box(0, 37.6, 46, 1.6, dark)
  box(0, 43, 52, 3, "black")
  box(0, 46, 48, 2.5, dark)
  if detail >= 1 then
    box(0, 44.2, 52, 1.0, accent)
  end

  box(-15, 6, 11, 11, dark)
  box( 15, 6, 11, 11, dark)
  if detail >= 1 then
    box(-15, 16.3, 11, 1.4, accent)
    box( 15, 16.3, 11, 1.4, accent)
    box(-15, 10.5, 6, 3, "black")
    box( 15, 10.5, 6, 3, "black")
  end

  pen(body, 1)
  fullpolygon(
    X(-12.5, 4), Y(4), X(12.5, 4), Y(4),
    X(4, 38), Y(38), X(-4, 38), Y(38),
    body)
  box(0, 38, 6, 5, dark)
  if detail >= 1 then
    box(0, 9, 2.2, 28, accent)
  end

  if detail >= 1 then
    seg(-9, 13, -21, 13, "gray23", 0.7)
    seg( 9, 13,  21, 13, "gray23", 0.7)
    seg(-9, 17, -20, 16, "gray23", 0.7)
    seg( 9, 17,  20, 16, "gray23", 0.7)
  end

  local tstep = math.max(2, math.floor(s * 0.7))
  for _, sd in ipairs({ -1, 1 }) do
    local x = X(21.5 * sd, 0)
    solid_capsule(x, Y(30), 28 * s, 7 * s, "black", tstep)
    if detail >= 2 then
      solid_disc(x, Y(15), 2.4 * s, "gray23", math.max(1, math.floor(s * 0.5)))
      solid_disc(x, Y(15), 1.1 * s, "silver", 1)
    end
  end

  box(0, 1, 30, 5, "gray23")
  if detail >= 2 then
    for i = -2, 2 do seg(i * 6, 1, i * 6, 6, "black", 0.45) end
  end
  box(0, 6.4, 7, 4.6, "black")
  box(0, 7.4, 4, 2.6, "red")

  local hstep = math.max(1, math.floor(s * 0.45))
  solid_disc(X(0, 35), Y(35), 6.1 * s, "black", hstep)
  solid_disc(X(0, 35), Y(35), 5.3 * s, accent, hstep)
  if detail >= 2 then
    box(0, 33.4, 2.2, 5, dark)
    pen("black", math.max(1, math.floor(s * 0.5)))
    arc(X(0, 35), Y(35), 8 * s, 190, 350)
  end

  if detail >= 2 then
    box(0, 43.2, 4, 1.5, "silver")
  end
  if detail >= 1 then
    disc(0, 21, 1.2, "gray23")
  end

  if flame then
    disc(0, 21, 2.6, "orange")
    disc(0, 21, 1.4, "yellow")
  end
end

-- ─── Simulation ─────────────────────────────────────────────────────────
local function update(dt)
  time = time + dt
  frame = frame + 1

  if keydown("m") then toggle_music() end
  if keydown("[") then change_music_volume(-0.1) end
  if keydown("]") then change_music_volume(0.1) end
  if audio.toast_timer > 0 then
    audio.toast_timer = math.max(0, audio.toast_timer - dt)
  end

  crashFlash = math.max(0, crashFlash - dt * 60)
  lapFlash   = math.max(0, lapFlash - dt * 60)

  local steerInput = 0
  if key("left") or key("a") then steerInput = steerInput - 1 end
  if key("right") or key("d") then steerInput = steerInput + 1 end
  if gpconnected() then steerInput = steerInput + gpaxis("leftx") end
  steerInput = clamp(steerInput, -1, 1)

  local throttle = key("up") or key("w")
  local brake    = key("down") or key("s")

  -- ── welcome / main menu ──
  if state == "welcome" then
    if keydown("up") or keydown("w") then
      menu_index = math.max(1, menu_index - 1)
    end
    if keydown("down") or keydown("s") then
      menu_index = math.min(2, menu_index + 1)
    end
    if keydown("space") or keydown("enter") then
      if menu_index == 1 then
        mode = "arcade"
        start_race()
      else
        start_championship()
      end
      return
    end
    current_track = ARCADE_TRACK
    pos = pos + 85 * dt
    for _, o in ipairs(opps) do
      o.dist = o.dist + o.speed * dt
      if o.dist - pos < -140 then
        o.dist = pos + 800 + math.random() * 1800
        o.lane = LANES[math.random(3)]
        o.speed = 205 + math.random() * 125
      end
    end
    shakeX = 0
    return
  end

  -- ── countdown ──
  if state == "countdown" then
    if keydown("r") then start_race() return end
    countdown = countdown - dt
    steer = steer + (0 - steer) * math.min(1, dt * 8)
    speed = math.max(0, speed - 200 * dt)
    if countdown <= -0.8 then
      state = "race"
      speed = 40
    end
    shakeX = 0
    return
  end

  -- ── finished ──
  if state == "finished" then
    if keydown("space") or keydown("enter") then
      if mode == "competition" and championship_round < #CIRCUITS then
        championship_round = championship_round + 1
        start_race()
      else
        state = "welcome"
        menu_index = 1
        mode = "arcade"
        current_track = ARCADE_TRACK
      end
      return
    end
    shakeX = 0
    return
  end

  -- ── racing ──
  if keydown("r") then start_race() return end
  raceTime = raceTime + dt

  if throttle then
    speed = speed + 175 * dt
  else
    speed = speed + (300 - speed) * 0.55 * dt
  end
  if brake then speed = speed - 420 * dt end
  speed = clamp(speed, 0, MAX_SPEED)

  steer = steer + (steerInput - steer) * math.min(1, dt * 9)
  px = px + steer * (1.55 + (speed / MAX_SPEED) * 0.85) * dt

  px = px - track_bend(pos) * speed * 0.95 * dt

  local offroad = clamp((math.abs(px) - 1.0) / 0.6, 0, 1)
  if offroad > 0 then
    speed = math.max(0, speed - speed * 1.15 * offroad * dt)
    if speed > 120 and math.random() < 0.55 then
      local s = CARU * 1.08
      local wob = math.sin(time * 40) * s * 0.6
      local bx = W * 0.5 + wob
      local by = H - H * 0.02
      for _, sd in ipairs({ -1, 1 }) do
        add_particle(bx + sd * 22 * s, by - 4 * s,
          sd * (40 + math.random() * 80), -30 - math.random() * 50,
          0.45 + math.random() * 0.35, 2.5 + math.random() * 3,
          math.random() < 0.5 and "burlywood" or "lightgray")
      end
    end
  end

  px = clamp(px, -1.85, 1.85)

  shakeX = (math.random() - 0.5) * (offroad * 7 + crashFlash * 0.5)

  local prevPos = pos
  pos = pos + speed * dt

  local lap_length = current_track.lap_length

  if mode == "arcade" then
    if pos > lap * lap_length then
      lap = lap + 1
      lapFlash = 70
    end
  end

  local camCurve = track_curve(pos)
  local damage_out = false

  for _, o in ipairs(opps) do
    o.hit = math.max(0, o.hit - dt)
    local before = o.dist - prevPos
    o.dist = o.dist + o.speed * dt
    local rel = o.dist - pos
    o.lane = clamp(o.lane + math.sin(time * 0.9 + o.seed) * 0.12 * dt, -0.74, 0.74)

    if before > 0 and rel <= 0 then
      passed = passed + 1
    end

    if rel > 0 and rel < 72 and o.hit <= 0 then
      local lateral = (track_curve(pos + rel) + o.lane) - (camCurve + px)
      if math.abs(lateral) < 0.48 then
        speed = speed * 0.42
        px = px - sign(lateral or 1) * 0.17
        o.hit = 0.9
        crashFlash = 18
        health = health - 1
        if health <= 0 then damage_out = true end
        for k = 1, 8 do
          add_particle(W * 0.5 + (math.random() - 0.5) * 80,
            H * 0.86 + (math.random() - 0.5) * 60,
            (math.random() - 0.5) * 240, -80 - math.random() * 180,
            0.3 + math.random() * 0.3, 2 + math.random() * 3,
            math.random() < 0.5 and "orange" or "yellow")
        end
      end
    end

    if mode == "arcade" and rel < -140 then
      o.dist = pos + 750 + math.random() * 1700
      o.lane = LANES[math.random(3)] + (math.random() - 0.5) * 0.12
      o.speed = 205 + math.random() * 130 + lap * 6
      o.hit = 0
    end
  end

  if damage_out then
    finish_race(true)
    return
  end

  if mode == "competition" then
    race_position = compute_position()
    local total = current_track.laps * lap_length
    if pos >= total then
      finish_race(false)
      return
    end
    local cur_lap = math.floor(pos / lap_length) + 1
    if cur_lap > lap then
      lap = cur_lap
      lapFlash = 70
    end
  end

  if throttle and speed > 100 and math.random() < 0.55 then
    local s = CARU * 1.08
    add_particle(W * 0.5 + (math.random() - 0.5) * 10,
      H - H * 0.02 - 21 * s,
      (math.random() - 0.5) * 30, -30 - math.random() * 40,
      0.12 + math.random() * 0.12, 1.8 + math.random() * 2,
      math.random() < 0.6 and "orange" or "yellow")
  end

  for i = #particles, 1, -1 do
    local p = particles[i]
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(particles, i)
    else
      p.x = p.x + p.vx * dt
      p.y = p.y + p.vy * dt
      p.vy = p.vy + 140 * dt
      p.vx = p.vx * (1 - 1.8 * dt)
    end
  end
end

-- ─── Scenery ────────────────────────────────────────────────────────────
local function sky()
  local b = HORIZON
  pen("skyblue", 1)
  fullrectangle(0, 0, W, math.floor(b * 0.56))
  pen("lightblue", 1)
  fullrectangle(0, math.floor(b * 0.56), W, math.floor(b * 0.30))
  pen("white", 1)
  fullrectangle(0, math.floor(b * 0.86), W, b - math.floor(b * 0.86) + 2)

  local sx, sy, sr = W * 0.76, b * 0.44, H * 0.052
  pen("yellow", 1)
  fullcircle(sx, sy, sr)
  pen("orange", math.max(1, math.floor(H / 400)))
  circle(sx, sy, sr)

  local drift = (time * 9) % (W + 600)
  local function cloud(cx, cy, cs)
    pen("white", 1)
    fullcircle(cx, cy, 24 * cs)
    fullcircle(cx - 30 * cs, cy + 7 * cs, 18 * cs)
    fullcircle(cx + 30 * cs, cy + 8 * cs, 20 * cs)
    fullcircle(cx + 8 * cs, cy - 13 * cs, 16 * cs)
  end
  local cs = clamp(H / 1200, 0.5, 2)
  cloud(((drift + W * 0.18) % (W + 600)) - 300, b * 0.22, cs)
  cloud(((drift * 0.7 + W * 0.72) % (W + 600)) - 300 + W * 0.4, b * 0.33, cs * 0.8)
end

local function peak(cx, base_y, half_w, height, color)
  pen(color, 1)
  fullpolygon(cx - half_w, base_y, cx + half_w, base_y,
              cx, base_y - height, color)
end

local function mountains()
  local parallax = -px * W * 0.012 - track_curve(pos) * W * 0.004
  local base_y = HORIZON + 3

  peak(W * 0.14 + parallax, base_y, W * 0.24, H * 0.13, "midnightblue")
  peak(W * 0.48 + parallax, base_y, W * 0.30, H * 0.16, "midnightblue")
  peak(W * 0.84 + parallax, base_y, W * 0.22, H * 0.12, "midnightblue")
  peak(W * 0.48 + parallax, base_y - H * 0.095, W * 0.085, H * 0.065, "silver")
  peak(W * 0.14 + parallax, base_y - H * 0.075, W * 0.065, H * 0.055, "silver")

  peak(W * 0.04 + parallax, base_y, W * 0.20, H * 0.075, "darkgreen")
  peak(W * 0.31 + parallax, base_y, W * 0.17, H * 0.095, "darkgreen")
  peak(W * 0.66 + parallax, base_y, W * 0.22, H * 0.085, "darkgreen")
  peak(W * 0.95 + parallax, base_y, W * 0.16, H * 0.065, "darkgreen")
end

local function road()
  local row = (H >= 900) and 2 or 1
  local span = H - HORIZON
  local camCurve = track_curve(pos)
  local cxb = W * 0.5

  for y = HORIZON + 1, H - 1, row do
    local t = (y - HORIZON) / span
    local half = ROADH * t
    local z = Z_NEAR / t
    local world = pos + z
    local cx = cxb + (track_curve(world) - camCurve - px) * half + shakeX
    local left = cx - half
    local right = cx + half

    local grass = (math.floor(world / 38) % 2 == 0) and "limegreen" or "forestgreen"
    pen(grass, 1)
    fullrectangle(0, y, W, row)

    local asphalt
    if t < 0.055 then asphalt = "lightgray"
    elseif t < 0.09 then asphalt = "silver"
    else asphalt = "dimgray" end
    pen(asphalt, 1)
    fullrectangle(left, y, right - left, row)

    local ew = math.max(1, 5 * t)
    pen("white", 1)
    fullrectangle(left, y, ew, row)
    fullrectangle(right - ew, y, ew, row)

    if t > 0.075 and (math.floor(world / 20) % 2 == 0) then
      local lw = math.max(1, 6 * t)
      fullrectangle(cx - half / 3 - lw * 0.5, y, lw, row)
      fullrectangle(cx + half / 3 - lw * 0.5, y, lw, row)
    end

    local cw = math.max(1, 12 * t)
    local curb = (math.floor(world / 12) % 2 == 0) and "red" or "white"
    pen(curb, 1)
    fullrectangle(left - cw, y, cw, row)
    fullrectangle(right, y, cw, row)
  end
end

local function trackside()
  local camCurve = track_curve(pos)
  local spacing = 120
  local first = math.floor(pos / spacing) + 1
  local adColors = { "yellow", "blue", "red" }
  for n = first, first + 34 do
    local zw = n * spacing
    local rel = zw - pos
    if rel > Z_NEAR then
      local t = Z_NEAR / rel
      if t > 0.045 and t < 0.98 then
        local y = HORIZON + (H - HORIZON) * t
        local half = ROADH * t
        local cx = W * 0.5 + (track_curve(zw) - camCurve - px) * half + shakeX
        local s = t
        local warm = (n % 2 == 0)

        local ph = 46 * s
        for _, sd in ipairs({ -1, 1 }) do
          local x = cx + sd * (half + 20 * s)
          pen("gray23", 1)
          fullrectangle(x - 2.6 * s, y - ph, 5.2 * s, ph)
          pen(warm and "red" or "white", 1)
          fullrectangle(x - 3.8 * s, y - ph - 6 * s, 7.6 * s, 6 * s)
          pen("white", 1)
          fullrectangle(x - 3.8 * s, y - ph * 0.62, 7.6 * s, 3 * s)
        end

        if n % 7 == 0 then
          local side = (n % 14 == 0) and 1 or -1
          local bx = cx + side * 2.15 * half
          local bw, bh = 96 * s, 58 * s
          pen("gray23", 1)
          fullrectangle(bx - 3 * s, y - bh * 0.55, 6 * s, bh * 0.55)
          pen(adColors[(math.floor(n / 7)) % 3 + 1], 1)
          fullrectangle(bx - bw * 0.5, y - bh, bw, bh * 0.52)
          pen("white", 1)
          fullrectangle(bx - bw * 0.5, y - bh * 0.82, bw, bh * 0.08)
          pen("black", 1)
          fullrectangle(bx - bw * 0.3, y - bh * 0.66, bw * 0.6, bh * 0.07)
        end
      end
    end
  end
end

local function trees()
  local camCurve = track_curve(pos)
  local spacing = 90
  local first = math.floor(pos / spacing) + 1
  for n = first, first + 22 do
    local zw = n * spacing
    local rel = zw - pos
    if rel > Z_NEAR then
      local t = Z_NEAR / rel
      if t > 0.035 and t < 0.9 then
        local y = HORIZON + (H - HORIZON) * t
        local half = ROADH * t
        local cx = W * 0.5 + (track_curve(zw) - camCurve - px) * half + shakeX
        local side = (n % 2 == 0) and 1 or -1
        local jitter = (n * 0.37) % 1.0
        local x = cx + side * (1.55 + jitter * 0.9) * half
        local hgt = 130 * t
        local wid = 60 * t

        pen("saddlebrown", 1)
        fullrectangle(x - 2.4 * t, y - hgt * 0.32, 4.8 * t, hgt * 0.32)
        pen("darkgreen", 1)
        fullpolygon(x, y - hgt,
                    x - wid * 0.50, y - hgt * 0.30,
                    x + wid * 0.50, y - hgt * 0.30,
                    "darkgreen")
      end
    end
  end
end

local function opponents()
  local camCurve = track_curve(pos)

  local list = {}
  for i = 1, #opps do
    local o = opps[i]
    local rel = o.dist - pos
    if rel > Z_NEAR then
      list[#list + 1] = { o = o, rel = rel }
    end
  end
  table.sort(list, function(a, b) return a.rel > b.rel end)

  for i = 1, #list do
    local e = list[i]
    local t = Z_NEAR / e.rel
    if t < 0.97 then
      local y = HORIZON + (H - HORIZON) * t
      local half = ROADH * t
      local cx = W * 0.5 + (track_curve(pos + e.rel) - camCurve + e.o.lane - px) * half + shakeX
      local s = CARU * t
      if cx > -60 * s and cx < W + 60 * s then
        local detail = 0
        if s > 1.15 then detail = 2
        elseif s > 0.5 then detail = 1 end
        local lean = math.sin(time * 0.7 + e.o.seed) * 0.4
        paint_car(cx, y, s, e.o.paint, detail, lean, false)
      end
    end
  end
end

local function player_car()
  local s = CARU * 1.08
  local bob = math.sin(time * 24) * 1.4 * (speed / MAX_SPEED) + (H / 600) * 0.6
  local rumble = math.sin(time * 55) * 1.6 * clamp((math.abs(px) - 1.02) / 0.55, 0, 1)
  local base = H - H * 0.018 + bob + rumble
  local flame = (key("up") or key("w")) and speed > 80 and (math.random() < 0.6)
  paint_car(W * 0.5 + shakeX, base, s, PLAYER_PAINT, 2, -steer * 1.8, flame)
end

local function draw_particles()
  for i = 1, #particles do
    local p = particles[i]
    local grow = 1 + 1.6 * (1 - p.life / p.max)
    pen(p.color, 1)
    fullcircle(p.x, p.y, p.size * grow, p.color)
  end
end

-- ─── HUD ────────────────────────────────────────────────────────────────
local function health_color()
  if health > 6 then return "limegreen"
  elseif health > 3 then return "yellow"
  else return "red" end
end

local function hud()
  local p = HUD_PX
  local x = math.floor(H * 0.022)
  local y = math.floor(H * 0.020)
  local gap = 7 * p + math.floor(p * 4)

  local tsec = math.floor(raceTime)
  local tstr = string.format("%d:%02d", math.floor(tsec / 60), tsec % 60)

  local row = 0
  if mode == "competition" then
    label(x, y + gap * row, "POS " .. race_position .. "/9", p, "white", "black"); row = row + 1
    label(x, y + gap * row, "LAP " .. lap .. "/" .. current_track.laps, p, "white", "black"); row = row + 1
    label(x, y + gap * row, "TIME " .. tstr, p, "white", "black"); row = row + 1
  else
    label(x, y + gap * row, "LAP " .. lap, p, "white", "black"); row = row + 1
    label(x, y + gap * row, "TIME " .. tstr, p, "white", "black"); row = row + 1
    label(x, y + gap * row, "PASSED " .. passed, p, "yellow", "black"); row = row + 1
  end

  label(x, y + gap * row, "HP " .. health .. "/" .. MAX_HEALTH, p, health_color(), "black"); row = row + 1

  local music_str
  if not audio.available then
    music_str = "NO MUSIC"
  elseif audio.enabled then
    music_str = "MUSIC ON"
  else
    music_str = "MUSIC OFF"
  end
  label(x, y + gap * row, music_str, p,
        audio.available and audio.enabled and "limegreen" or "lightgray", "black")

  local titleStr = (mode == "competition") and current_track.name or "CRAYON GP"
  local tw = text_w(titleStr, p)
  label(W - x - tw, y, titleStr, p, "yellow", "black")

  -- health bar, bottom left
  local barw = math.floor(W * 0.14)
  local barh = math.max(6, math.floor(H * 0.02))
  local bx = x
  local by = H - math.floor(H * 0.04) - barh
  pen("black", 1)
  fullrectangle(bx - 3, by - 3, barw + 6, barh + 6)
  pen("gray30", 1)
  fullrectangle(bx, by, barw, barh)
  if health > 0 then
    pen(health_color(), 1)
    fullrectangle(bx, by, barw * (health / MAX_HEALTH), barh)
  end

  -- speedometer, bottom right
  local gr = H * 0.088
  local gx = W - H * 0.155
  local gy = H * 0.885
  pen("black", math.max(2, math.floor(H / 380)))
  arc(gx, gy, gr, 150, 390)

  for k = 0, 10 do
    local a = math.rad(150 + 240 * k / 10)
    local r0 = gr * (k % 5 == 0 and 0.80 or 0.88)
    pen(k >= 8 and "red" or "black", math.max(1, math.floor(H / 700)))
    line(gx + math.cos(a) * r0, gy + math.sin(a) * r0,
         gx + math.cos(a) * gr, gy + math.sin(a) * gr)
  end

  local a = math.rad(150 + 240 * clamp(speed / MAX_SPEED, 0, 1))
  pen("red", math.max(2, math.floor(H / 380)))
  line(gx, gy, gx + math.cos(a) * gr * 0.84, gy + math.sin(a) * gr * 0.84)
  pen("black", 1)
  fullcircle(gx, gy, gr * 0.075, "black")
  fullcircle(gx, gy, gr * 0.075, "black")

  local kmh = tostring(math.floor(speed * 0.8 + 0.5))
  local spx = p + 1
  label(math.floor(gx - text_w(kmh, spx) * 0.5), math.floor(gy + gr * 0.24),
        kmh, spx, "white", "black")
  local u = "KM/H"
  label(math.floor(gx - text_w(u, p) * 0.5),
        math.floor(gy + gr * 0.24 + 7 * spx + p * 3), u, p, "lightgray", "black")
end

local function overlays()
  if crashFlash > 0 then
    local a = clamp(crashFlash / 18, 0, 1)
    pen("red", 1)
    local bar = math.floor(H * 0.012 * a + 1)
    fullrectangle(0, 0, W, bar)
    fullrectangle(0, H - bar, W, bar)
  end

  if lapFlash > 0 and state == "race" then
    local p = TITLE_PX * 0.6
    local str
    if mode == "competition" then
      str = "LAP " .. lap .. " / " .. current_track.laps
    else
      str = "LAP " .. lap
    end
    local px = math.max(3, math.floor(p))
    local y = math.floor(H * 0.26)
    banner(y, str, px, "yellow")
  end

  if state == "countdown" then
    local n = math.max(1, math.ceil(countdown))
    local str
    if countdown > 0 then
      str = tostring(n)
    else
      str = "GO!"
    end
    local px = math.max(4, math.floor(TITLE_PX * 2.4))
    local y = math.floor(H * 0.30)
    banner(y, str, px, countdown > 0 and "white" or "green")
  end
end

-- ─── Menus ──────────────────────────────────────────────────────────────
local function menu_panel(bx, by, bw, bh)
  pen("black", 1)
  fullrectangle(bx, by, bw, bh)
  pen("yellow", math.max(2, math.floor(H / 300)))
  rectangle(bx + 8, by + 8, bw - 16, bh - 16)
  pen("red", math.max(1, math.floor(H / 600)))
  rectangle(bx + 18, by + 18, bw - 36, bh - 36)
end

local function welcome_screen()
  local bx = math.floor(W * 0.14)
  local by = math.floor(H * 0.12)
  local bw = math.floor(W * 0.72)
  local bh = math.floor(H * 0.52)
  menu_panel(bx, by, bw, bh)

  local tx = math.floor(TITLE_PX * 1.5)
  text_centered(by + math.floor(bh * 0.09), "CRAYON GP", tx, "yellow")

  local sx = math.max(2, math.floor(TITLE_PX * 0.40))
  text_centered(by + math.floor(bh * 0.09) + 7 * tx + sx * 4,
    "FORMULA ONE  -  CRAYON STYLE", sx, "white")

  local mp = math.max(3, math.floor(TITLE_PX * 0.58))
  local my = by + math.floor(bh * 0.42)
  local mstep = math.floor(7 * mp * 1.8)
  local modes = { "ARCADE MODE", "CHAMPIONSHIP" }
  for i, m in ipairs(modes) do
    local prefix = (i == menu_index) and "> " or "  "
    local color = (i == menu_index) and "orange" or "lightgray"
    text_centered(my + (i - 1) * mstep, prefix .. m, mp, color)
  end

  local hp = math.max(2, math.floor(TITLE_PX * 0.30))
  local hy = by + math.floor(bh * 0.74)
  local hstep = math.floor(7 * hp * 1.7)
  text_centered(hy, "ARROWS / A-D  STEER", hp, "lightgray")
  text_centered(hy + hstep, "UP THROTTLE   DOWN BRAKE", hp, "lightgray")
  text_centered(hy + hstep * 2, "M MUSIC   [ ] VOLUME", hp, "lightgray")

  text_centered(by + math.floor(bh * 0.92), "UP/DOWN SELECT   SPACE CONFIRM", hp, "white")
end

local function finished_screen()
  local bx = math.floor(W * 0.16)
  local by = math.floor(H * 0.10)
  local bw = math.floor(W * 0.68)
  local bh = math.floor(H * 0.70)
  menu_panel(bx, by, bw, bh)

  local is_champ = (mode == "competition")
  local final_round = is_champ and championship_round >= #CIRCUITS

  local title
  if not is_champ then
    title = (race_outcome == "retired") and "RETIRED" or "RACE OVER"
  elseif race_outcome == "retired" then
    title = "RETIRED  -  ROUND " .. championship_round
  elseif final_round then
    title = "CHAMPIONSHIP FINAL"
  else
    title = "ROUND " .. championship_round .. " COMPLETE"
  end

  local tx = math.floor(TITLE_PX * 0.9)
  text_centered(by + math.floor(bh * 0.07), title, tx, "yellow")

  local sp = math.max(2, math.floor(TITLE_PX * 0.38))
  local sub
  if not is_champ then
    sub = string.format("LAPS %d   PASSED %d   TIME %d:%02d", lap, passed,
      math.floor(raceTime / 60), math.floor(raceTime % 60))
  else
    local outcome = (race_outcome == "retired") and "DNF" or ("POS " .. finished_position)
    sub = string.format("%s  -  %s  -  +%d PTS", current_track.name,
      outcome, last_round_points)
  end
  text_centered(by + math.floor(bh * 0.07) + 7 * tx + sp * 3, sub, sp, "lightgray")

  if is_champ then
    local list = sorted_standings()
    local lp = math.max(2, math.floor(TITLE_PX * 0.42))
    local ly = by + math.floor(bh * 0.30)
    local lstep = math.floor(7 * lp * 1.7)
    for i, e in ipairs(list) do
      local color
      if e.driver == 1 then
        color = "orange"
      elseif final_round and i == 1 then
        color = "gold"
      else
        color = "lightgray"
      end
      local line = string.format("%d  %-10s %3d", i, e.name, e.points)
      draw_text(math.floor(bx + bw * 0.16), ly + (i - 1) * lstep, line, lp, color)
    end
  end

  local hp = math.max(2, math.floor(TITLE_PX * 0.36))
  local hy = by + math.floor(bh * 0.90)
  local prompt
  if is_champ and not final_round then
    prompt = "SPACE  NEXT ROUND"
  else
    prompt = "SPACE  BACK TO MENU"
  end
  text_centered(hy, prompt, hp, "white")
end

-- ─── Frame ──────────────────────────────────────────────────────────────
local function render()
  refresh_metrics()
  sky()
  mountains()
  road()
  trackside()
  trees()
  opponents()
  draw_particles()
  player_car()
  if state == "race" or state == "countdown" then
    hud()
    overlays()
  elseif state == "welcome" then
    welcome_screen()
  elseif state == "finished" then
    finished_screen()
  end
  draw_audio_toast()
end

-- ─── Main loop ──────────────────────────────────────────────────────────
init_music()
local dt = 1.0 / 60.0
while true do
  refresh_metrics()
  update(dt)
  render()
  flip()
end