-- f1.lua — CRAYON GP: a pseudo-3D Formula 1 racer (OutRun style)
-- Arrows / A-D steer, Up / W throttle, Down / S brake, R restarts.
flip_on(60)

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

-- ─── 5×7 Bitmap Font ────────────────────────────────────────────────────
local FONT = {
  [" "]={0,0,0,0,0,0,0},
  ["A"]={0x0E,0x11,0x11,0x1F,0x11,0x11,0x11},
  ["B"]={0x1E,0x11,0x11,0x1E,0x11,0x11,0x1E},
  ["C"]={0x0E,0x11,0x10,0x10,0x10,0x11,0x0E},
  ["D"]={0x1E,0x11,0x11,0x11,0x11,0x11,0x1E},
  ["E"]={0x1F,0x10,0x10,0x1E,0x10,0x10,0x1F},
  ["F"]={0x1F,0x10,0x10,0x1E,0x10,0x10,0x10},
  ["G"]={0x0E,0x11,0x10,0x17,0x11,0x11,0x0E},
  ["H"]={0x11,0x11,0x11,0x1F,0x11,0x11,0x11},
  ["I"]={0x0E,0x04,0x04,0x04,0x04,0x04,0x0E},
  ["J"]={0x07,0x02,0x02,0x02,0x02,0x12,0x0C},
  ["K"]={0x11,0x12,0x14,0x18,0x14,0x12,0x11},
  ["L"]={0x10,0x10,0x10,0x10,0x10,0x10,0x1F},
  ["M"]={0x11,0x1B,0x15,0x15,0x11,0x11,0x11},
  ["N"]={0x11,0x11,0x19,0x15,0x13,0x11,0x11},
  ["O"]={0x0E,0x11,0x11,0x11,0x11,0x11,0x0E},
  ["P"]={0x1E,0x11,0x11,0x1E,0x10,0x10,0x10},
  ["Q"]={0x0E,0x11,0x11,0x11,0x15,0x12,0x0D},
  ["R"]={0x1E,0x11,0x11,0x1E,0x14,0x12,0x11},
  ["S"]={0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E},
  ["T"]={0x1F,0x04,0x04,0x04,0x04,0x04,0x04},
  ["U"]={0x11,0x11,0x11,0x11,0x11,0x11,0x0E},
  ["V"]={0x11,0x11,0x11,0x11,0x11,0x0A,0x04},
  ["W"]={0x11,0x11,0x11,0x15,0x15,0x15,0x0A},
  ["X"]={0x11,0x11,0x0A,0x04,0x0A,0x11,0x11},
  ["Y"]={0x11,0x11,0x0A,0x04,0x04,0x04,0x04},
  ["Z"]={0x1F,0x01,0x02,0x04,0x08,0x10,0x1F},
  ["0"]={0x0E,0x11,0x13,0x15,0x19,0x11,0x0E},
  ["1"]={0x04,0x0C,0x04,0x04,0x04,0x04,0x0E},
  ["2"]={0x0E,0x11,0x01,0x02,0x04,0x08,0x1F},
  ["3"]={0x0E,0x11,0x01,0x06,0x01,0x11,0x0E},
  ["4"]={0x02,0x06,0x0A,0x12,0x1F,0x02,0x02},
  ["5"]={0x1F,0x10,0x1E,0x01,0x01,0x11,0x0E},
  ["6"]={0x06,0x08,0x10,0x1E,0x11,0x11,0x0E},
  ["7"]={0x1F,0x01,0x02,0x04,0x08,0x08,0x08},
  ["8"]={0x0E,0x11,0x11,0x0E,0x11,0x11,0x0E},
  ["9"]={0x0E,0x11,0x11,0x0F,0x01,0x02,0x0C},
  [":"]={0,0x04,0x04,0,0x04,0x04,0},
  ["."]={0,0,0,0,0,0x0C,0x0C},
  ["-"]={0,0,0,0x1F,0,0,0},
  ["!"]={0x04,0x04,0x04,0x04,0x04,0,0x04},
  ["/"]={0x01,0x02,0x02,0x04,0x08,0x08,0x10},
  ["?"]={0x0E,0x11,0x01,0x02,0x04,0,0x04},
}

local function text_w(str, px)
  return math.max(0, #str * 6 * px - px)
end

local function text(x, y, str, px, color)
  pen(color or "black", 1)
  px = px or 2
  for i = 1, #str do
    local ch = str:sub(i, i):upper()
    local glyph = FONT[ch] or FONT["?"]
    for row = 1, 7 do
      local bits = glyph[row]
      for col = 1, 5 do
        if bits & (1 << (5 - col)) ~= 0 then
          fullrect(x + (col - 1) * px, y + (row - 1) * px, px, px)
        end
      end
    end
    x = x + 6 * px
  end
end

local function text_centered(y, str, px, color)
  text(math.floor(W * 0.5 - text_w(str, px) * 0.5), y, str, px, color)
end

local function label(x, y, str, px, fg, bg)
  local w = text_w(str, px)
  pen(bg, 1)
  fullrect(x - math.floor(px * 1.5), y - math.floor(px * 1.5), w + px * 3, 7 * px + px * 3)
  text(x, y, str, px, fg)
end

-- ─── Track shape ────────────────────────────────────────────────────────
-- Lateral offset of the road centre, in road-half-widths, at distance d.
local function track_curve(d)
  return 0.95 * math.sin(d * 0.00108)
       + 0.34 * math.sin(d * 0.00287 + 1.3)
       + 0.12 * math.sin(d * 0.00690 + 0.6)
end

-- Local slope of the curve (how fast the road centre is sliding sideways).
local function track_bend(d)
  return (track_curve(d + 8.0) - track_curve(d - 8.0)) * 0.0625
end

-- ─── Game state ─────────────────────────────────────────────────────────
local Z_NEAR   = 46.0       -- distance represented by the bottom scanline
local MAX_SPEED = 440.0
local LAP_DIST  = 5000.0
local LANES = { -0.62, 0.0, 0.62 }

local state = "title"       -- title | countdown | race
local pos, px, speed, steer = 0.0, 0.0, 0.0, 0.0
local lap, raceTime, passed = 1, 0.0, 0
local countdown = 0.0
local crashFlash, lapFlash = 0, 0
local shakeX = 0.0
local time = 0.0
local frame = 0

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

local function start_race()
  pos, px, speed, steer = 0.0, 0.0, 0.0, 0.0
  lap, raceTime, passed = 1, 0.0, 0
  crashFlash, lapFlash = 0, 0
  particles = {}
  spawn_opponents(pos)
  state = "countdown"
  countdown = 3.0
end

spawn_opponents(0)

local function add_particle(x, y, vx, vy, life, size, color)
  if #particles >= 70 then table.remove(particles, 1) end
  particles[#particles + 1] = {
    x = x, y = y, vx = vx, vy = vy,
    life = life, max = life, size = size, color = color,
  }
end

-- Opaque helpers (fullcircle/fullarc use the translucent crayon brush, which
-- washes out tyres and helmets). These fill with solid scanline rectangles.
local function solid_disc(cx, cy, r, color, step)
  if r < 1 then return end
  pen(color, 1)
  step = math.max(1, step or 1)
  local yy = -r
  while yy < r do
    local hw = math.sqrt(math.max(0, r * r - yy * yy))
    if hw > 0.5 then fullrect(cx - hw, cy + yy, hw * 2, step) end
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
    if hw > 0.5 then fullrect(cx - hw, y, hw * 2, step) end
    y = y + step
  end
end

-- ─── Car painting ───────────────────────────────────────────────────────
-- Draws an F1 car from behind. `s` is pixels per design unit.
-- Design units: car is 60 wide, ~50 tall, origin at ground under the centre.
local function paint_car(cx, base, s, paint, detail, lean, flame)
  lean = lean or 0
  local body, dark, accent = paint[1], paint[2], paint[3]

  local function X(x, y) return cx + (x + lean * (y / 48.0)) * s end
  local function Y(y) return base - y * s end

  local function box(x, y, w, h, color)
    pen(color, 1)
    fullrect(X(x, y + h * 0.5) - w * s * 0.5, Y(y + h), w * s + 1, h * s + 1)
  end
  local function disc(x, y, r, color)
    pen(color, 1)
    fullcircle(X(x, y), Y(y), r * s, color)
  end
  local function seg(x1, y1, x2, y2, color, th)
    pen(color, math.max(1, math.floor((th or 1) * s * 0.55)))
    line(X(x1, y1), Y(y1), X(x2, y2), Y(y2))
  end

  -- Ground shadow
  box(0, 0, 54, 2.0, "gray23")

  -- Rear wing: endplates, supports, planes
  box(-24, 38, 4, 12, body)
  box( 24, 38, 4, 12, body)
  box(-7, 36, 3, 8, "gray23")
  box( 7, 36, 3, 8, "gray23")
  box(0, 37.6, 46, 1.6, dark)         -- beam wing
  box(0, 43, 52, 3, "black")          -- main plane
  box(0, 46, 48, 2.5, dark)           -- upper flap
  if detail >= 1 then
    box(0, 44.2, 52, 1.0, accent)
  end

  -- Sidepods
  box(-15, 6, 11, 11, dark)
  box( 15, 6, 11, 11, dark)
  if detail >= 1 then
    box(-15, 16.3, 11, 1.4, accent)
    box( 15, 16.3, 11, 1.4, accent)
    box(-15, 10.5, 6, 3, "black")     -- sidepod intakes
    box( 15, 10.5, 6, 3, "black")
  end

  -- Engine cover / monocoque: smooth stepped taper
  local steps
  if detail >= 2 then steps = 14
  elseif detail >= 1 then steps = 9
  else steps = 4 end
  for i = 0, steps - 1 do
    local y0 = 4 + (34 / steps) * i
    local w = 25 - (17 / (steps - 1)) * i
    box(0, y0, w, 34 / steps + 0.8, body)
  end
  box(0, 38, 6, 5, dark)              -- roll hoop / airbox
  if detail >= 1 then
    box(0, 9, 2.2, 28, accent)        -- racing stripe
  end

  -- Suspension wishbones
  if detail >= 1 then
    seg(-9, 13, -21, 13, "gray23", 0.7)
    seg( 9, 13,  21, 13, "gray23", 0.7)
    seg(-9, 17, -20, 16, "gray23", 0.7)
    seg( 9, 17,  20, 16, "gray23", 0.7)
  end

  -- Rear tyres (wide, rounded) + a hint of wheel
  local tstep = math.max(2, math.floor(s * 0.7))
  for _, sd in ipairs({ -1, 1 }) do
    local x = X(21.5 * sd, 0)
    solid_capsule(x, Y(30), 28 * s, 7 * s, "black", tstep)
    if detail >= 2 then
      solid_disc(x, Y(15), 2.4 * s, "gray23", math.max(1, math.floor(s * 0.5)))
      solid_disc(x, Y(15), 1.1 * s, "silver", 1)
    end
  end

  -- Diffuser + rain light
  box(0, 1, 30, 5, "gray23")
  if detail >= 2 then
    for i = -2, 2 do seg(i * 6, 1, i * 6, 6, "black", 0.45) end
  end
  box(0, 6.4, 7, 4.6, "black")
  box(0, 7.4, 4, 2.6, "red")

  -- Helmet + halo
  local hstep = math.max(1, math.floor(s * 0.45))
  solid_disc(X(0, 35), Y(35), 6.1 * s, "black", hstep)
  solid_disc(X(0, 35), Y(35), 5.3 * s, accent, hstep)
  if detail >= 2 then
    box(0, 33.4, 2.2, 5, dark)
    pen("black", math.max(1, math.floor(s * 0.5)))
    arc(X(0, 35), Y(35), 8 * s, 190, 350)
  end

  -- T-cam and exhaust
  if detail >= 2 then
    box(0, 43.2, 4, 1.5, "silver")
  end
  if detail >= 1 then
    disc(0, 21, 1.2, "gray23")
  end

  -- Exhaust flame
  if flame then
    disc(0, 21, 2.6, "orange")
    disc(0, 21, 1.4, "yellow")
  end
end

-- ─── Simulation ─────────────────────────────────────────────────────────
local function update(dt)
  time = time + dt
  frame = frame + 1

  crashFlash = math.max(0, crashFlash - dt * 60)
  lapFlash   = math.max(0, lapFlash - dt * 60)

  -- steering input (keys + gamepad)
  local steerInput = 0
  if key("left") or key("a") then steerInput = steerInput - 1 end
  if key("right") or key("d") then steerInput = steerInput + 1 end
  if gpconnected() then steerInput = steerInput + gpaxis("leftx") end
  steerInput = clamp(steerInput, -1, 1)

  local throttle = key("up") or key("w")
  local brake    = key("down") or key("s")

  if state == "title" then
    if keydown("space") or keydown("enter") then
      start_race()
      return
    end
    steer = steer + (0 - steer) * math.min(1, dt * 8)
    pos = pos + 85 * dt
    for _, o in ipairs(opps) do
      o.dist = o.dist + o.speed * dt
      o.lane = clamp(o.lane + math.sin(time * 0.8 + o.seed) * 0.10 * dt, -0.74, 0.74)
      if o.dist - pos < -140 then
        o.dist = pos + 800 + math.random() * 1800
        o.lane = LANES[math.random(3)] + (math.random() - 0.5) * 0.12
        o.speed = 205 + math.random() * 125
      end
    end
    shakeX = 0
    return
  end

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

  -- ── racing ──
  if keydown("r") then start_race() return end
  raceTime = raceTime + dt

  -- throttle / brake
  if throttle then
    speed = speed + 175 * dt
  else
    speed = speed + (300 - speed) * 0.55 * dt
  end
  if brake then speed = speed - 420 * dt end
  speed = clamp(speed, 0, MAX_SPEED)

  -- steering with a little smoothing for the car's body roll
  steer = steer + (steerInput - steer) * math.min(1, dt * 9)
  px = px + steer * (1.55 + (speed / MAX_SPEED) * 0.85) * dt

  -- centrifugal drift: a bend pushes you toward the outside
  px = px - track_bend(pos) * speed * 0.95 * dt

  -- off-road drag (proportional to speed so you can recover)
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

  -- shake: rumble on the grass, jolt on contact
  shakeX = (math.random() - 0.5) * (offroad * 7 + crashFlash * 0.5)

  -- advance along the track
  pos = pos + speed * dt
  if pos > lap * LAP_DIST then
    lap = lap + 1
    lapFlash = 70
  end

  -- opponents
  local camCurve = track_curve(pos)
  for _, o in ipairs(opps) do
    o.hit = math.max(0, o.hit - dt)
    local before = o.dist - pos
    o.dist = o.dist + o.speed * dt
    local rel = o.dist - pos
    o.lane = clamp(o.lane + math.sin(time * 0.9 + o.seed) * 0.12 * dt, -0.74, 0.74)

    if before > 0 and rel <= 0 then
      passed = passed + 1
    end

    -- bump into a car just ahead
    if rel > 0 and rel < 72 and o.hit <= 0 then
      local lateral = (track_curve(pos + rel) + o.lane) - (camCurve + px)
      if math.abs(lateral) < 0.48 then
        speed = speed * 0.42
        px = px - sign(lateral or 1) * 0.17
        o.hit = 0.9
        crashFlash = 18
        for k = 1, 8 do
          add_particle(W * 0.5 + (math.random() - 0.5) * 80,
            H * 0.86 + (math.random() - 0.5) * 60,
            (math.random() - 0.5) * 240, -80 - math.random() * 180,
            0.3 + math.random() * 0.3, 2 + math.random() * 3,
            math.random() < 0.5 and "orange" or "yellow")
        end
      end
    end

    -- recycle cars that fell behind
    if rel < -140 then
      o.dist = pos + 750 + math.random() * 1700
      o.lane = LANES[math.random(3)] + (math.random() - 0.5) * 0.12
      o.speed = 205 + math.random() * 130 + lap * 6
      o.hit = 0
    end
  end

  -- exhaust flicker while on the throttle
  if throttle and speed > 100 and math.random() < 0.55 then
    local s = CARU * 1.08
    add_particle(W * 0.5 + (math.random() - 0.5) * 10,
      H - H * 0.02 - 21 * s,
      (math.random() - 0.5) * 30, -30 - math.random() * 40,
      0.12 + math.random() * 0.12, 1.8 + math.random() * 2,
      math.random() < 0.6 and "orange" or "yellow")
  end

  -- particles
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
  fullrect(0, 0, W, math.floor(b * 0.56))
  pen("lightblue", 1)
  fullrect(0, math.floor(b * 0.56), W, math.floor(b * 0.30))
  pen("white", 1)
  fullrect(0, math.floor(b * 0.86), W, b - math.floor(b * 0.86) + 2)

  -- sun
  local sx, sy, sr = W * 0.76, b * 0.44, H * 0.052
  pen("yellow", 1)
  fullcircle(sx, sy, sr)
  pen("orange", math.max(1, math.floor(H / 400)))
  circle(sx, sy, sr)

  -- clouds drift slowly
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

local function peak(cx, base_y, half_w, height, color, step)
  pen(color, 1)
  local n = math.max(1, math.floor(height / step))
  for i = 0, n - 1 do
    local w = half_w * (1 - i / n)
    if w >= 1 then
      fullrect(cx - w, base_y - (i + 1) * step, w * 2, step)
    end
  end
end

local function mountains()
  local parallax = -px * W * 0.012 - track_curve(pos) * W * 0.004
  local base_y = HORIZON + 3
  local step = math.max(2, math.floor(H / 260))

  -- far ridge
  peak(W * 0.14 + parallax, base_y, W * 0.24, H * 0.13, "midnightblue", step)
  peak(W * 0.48 + parallax, base_y, W * 0.30, H * 0.16, "midnightblue", step)
  peak(W * 0.84 + parallax, base_y, W * 0.22, H * 0.12, "midnightblue", step)
  -- snow caps
  peak(W * 0.48 + parallax, base_y - H * 0.095, W * 0.085, H * 0.065, "silver", step)
  peak(W * 0.14 + parallax, base_y - H * 0.075, W * 0.065, H * 0.055, "silver", step)

  -- near ridge
  peak(W * 0.04 + parallax, base_y, W * 0.20, H * 0.075, "darkgreen", step)
  peak(W * 0.31 + parallax, base_y, W * 0.17, H * 0.095, "darkgreen", step)
  peak(W * 0.66 + parallax, base_y, W * 0.22, H * 0.085, "darkgreen", step)
  peak(W * 0.95 + parallax, base_y, W * 0.16, H * 0.065, "darkgreen", step)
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

    -- mown grass stripes
    local grass = (math.floor(world / 38) % 2 == 0) and "limegreen" or "forestgreen"
    pen(grass, 1)
    fullrect(0, y, W, row)

    -- asphalt, with distance haze toward the horizon
    local asphalt
    if t < 0.055 then asphalt = "lightgray"
    elseif t < 0.09 then asphalt = "silver"
    else asphalt = "dimgray" end
    pen(asphalt, 1)
    fullrect(left, y, right - left, row)

    -- solid white track edges
    local ew = math.max(1, 5 * t)
    pen("white", 1)
    fullrect(left, y, ew, row)
    fullrect(right - ew, y, ew, row)

    -- dashed lane divisions (3 lanes)
    if t > 0.075 and (math.floor(world / 20) % 2 == 0) then
      local lw = math.max(1, 6 * t)
      fullrect(cx - half / 3 - lw * 0.5, y, lw, row)
      fullrect(cx + half / 3 - lw * 0.5, y, lw, row)
    end

    -- red/white kerbs
    local cw = math.max(1, 12 * t)
    local curb = (math.floor(world / 12) % 2 == 0) and "red" or "white"
    pen(curb, 1)
    fullrect(left - cw, y, cw, row)
    fullrect(right, y, cw, row)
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

        -- marker posts
        local ph = 46 * s
        for _, sd in ipairs({ -1, 1 }) do
          local x = cx + sd * (half + 20 * s)
          pen("gray23", 1)
          fullrect(x - 2.6 * s, y - ph, 5.2 * s, ph)
          pen(warm and "red" or "white", 1)
          fullrect(x - 3.8 * s, y - ph - 6 * s, 7.6 * s, 6 * s)
          pen("white", 1)
          fullrect(x - 3.8 * s, y - ph * 0.62, 7.6 * s, 3 * s)
        end

        -- billboards every so often
        if n % 7 == 0 then
          local side = (n % 14 == 0) and 1 or -1
          local bx = cx + side * 2.15 * half
          local bw, bh = 96 * s, 58 * s
          pen("gray23", 1)
          fullrect(bx - 3 * s, y - bh * 0.55, 6 * s, bh * 0.55)
          pen(adColors[(math.floor(n / 7)) % 3 + 1], 1)
          fullrect(bx - bw * 0.5, y - bh, bw, bh * 0.52)
          pen("white", 1)
          fullrect(bx - bw * 0.5, y - bh * 0.82, bw, bh * 0.08)
          pen("black", 1)
          fullrect(bx - bw * 0.3, y - bh * 0.66, bw * 0.6, bh * 0.07)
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
        fullrect(x - 2.4 * t, y - hgt * 0.32, 4.8 * t, hgt * 0.32)
        pen("darkgreen", 1)
        fullrect(x - wid * 0.50, y - hgt * 0.52, wid, hgt * 0.26)
        fullrect(x - wid * 0.39, y - hgt * 0.72, wid * 0.78, hgt * 0.24)
        fullrect(x - wid * 0.27, y - hgt * 0.89, wid * 0.54, hgt * 0.21)
        fullrect(x - wid * 0.14, y - hgt * 1.00, wid * 0.28, hgt * 0.14)
      end
    end
  end
end

local function opponents()
  local camCurve = track_curve(pos)

  -- painter's order: far cars first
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
local function hud()
  local p = HUD_PX
  local x = math.floor(H * 0.022)
  local y = math.floor(H * 0.020)
  local gap = 7 * p + math.floor(p * 4)

  local tsec = math.floor(raceTime)
  local tstr = string.format("%d:%02d", math.floor(tsec / 60), tsec % 60)

  label(x, y, "LAP " .. lap, p, "white", "black")
  label(x, y + gap, "TIME " .. tstr, p, "white", "black")
  label(x, y + gap * 2, "PASSED " .. passed, p, "yellow", "black")

  -- race banner, top right
  local titleStr = "CRAYON GP"
  local tw = text_w(titleStr, p)
  label(W - x - tw, y, titleStr, p, "yellow", "black")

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
    fullrect(0, 0, W, bar)
    fullrect(0, H - bar, W, bar)
  end

  if lapFlash > 0 and state == "race" then
    local p = TITLE_PX * 0.6
    local str = "LAP " .. lap
    local px = math.max(3, math.floor(p))
    local y = math.floor(H * 0.26)
    local w = text_w(str, px)
    pen("black", 1)
    fullrect(W * 0.5 - w * 0.5 - px * 3, y - px * 3, w + px * 6, 7 * px + px * 6)
    text_centered(y, str, px, "yellow")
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
    local w = text_w(str, px)
    local y = math.floor(H * 0.30)
    pen("black", 1)
    fullrect(W * 0.5 - w * 0.5 - px * 3, y - px * 3, w + px * 6, 7 * px + px * 6)
    text_centered(y, str, px, countdown > 0 and "white" or "green")
  end
end

local function title_screen()
  local bx = math.floor(W * 0.11)
  local by = math.floor(H * 0.10)
  local bw = math.floor(W * 0.78)
  local bh = math.floor(H * 0.40)

  pen("black", 1)
  fullrect(bx, by, bw, bh)
  pen("yellow", math.max(2, math.floor(H / 300)))
  rect(bx + 8, by + 8, bw - 16, bh - 16)
  pen("red", math.max(1, math.floor(H / 600)))
  rect(bx + 18, by + 18, bw - 36, bh - 36)

  local tx = math.floor(TITLE_PX * 1.5)
  text_centered(by + math.floor(bh * 0.10), "CRAYON GP", tx, "yellow")

  local sx = math.max(2, math.floor(TITLE_PX * 0.42))
  text_centered(by + math.floor(bh * 0.10) + 7 * tx + sx * 4,
    "FORMULA ONE  -  CRAYON STYLE", sx, "white")

  local ip = math.max(2, math.floor(TITLE_PX * 0.34))
  local iy = by + math.floor(bh * 0.58)
  text_centered(iy, "ARROWS OR A-D  STEER", ip, "lightgray")
  text_centered(iy + 7 * ip + ip * 3, "UP THROTTLE   DOWN BRAKE", ip, "lightgray")
  text_centered(iy + (7 * ip + ip * 3) * 2, "R RESTARTS THE RACE", ip, "lightgray")

  if math.floor(frame / 30) % 2 == 0 then
    local pp = math.max(3, math.floor(TITLE_PX * 0.55))
    text_centered(by + math.floor(bh * 0.82), "PRESS SPACE TO RACE", pp, "orange")
  end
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
  elseif state == "title" then
    title_screen()
  end
end

-- ─── Main loop ──────────────────────────────────────────────────────────
local dt = 1.0 / 60.0
while true do
  refresh_metrics()
  update(dt)
  render()
  flip()
end
