-- Lunar Lander (Paper & Ink + Yellow-to-Red Plume) for Crayon (.lua)
-- Controls:
--   Thrust: W, Up Arrow, or Gamepad A / LT / RT
--   Rotate: A/D or Left/Right Arrow or Gamepad Left/Right / Left Stick X
--   Restart / Next Terrain: R or Space (after landing/crash)

flipon(60)

local W, H = canvas.w(), canvas.h()

-- Scale & physics tuning
local SCALE = 2.5             -- ~2.5x lander size
local FOOT_OFFSET = 13 * SCALE
local GRAVITY = 26.0          -- px/s^2
local THRUST_ACCEL = 135.0    -- px/s^2 (stronger burn to climb & brake cleanly)
local ROT_SPEED = 2.7         -- rad/s
local FUEL_BURN_RATE = 18.0   -- fuel units/sec while thrusting
local MAX_SAFE_VY = 38.0      -- max vertical speed (px/s) for safe touchdown
local MAX_SAFE_VX = 24.0      -- max horizontal speed (px/s)
local MAX_SAFE_ANGLE = 0.28   -- radians (~16 deg) from upright (0 = straight up)

local state = {
  seed = 101,
  terrain = {},       -- array of { x = ..., y = ... }
  pads = {},          -- array of { x1 = ..., x2 = ..., y = ..., mult = ... }
  lander = nil,
  particles = {},
  mode = "playing",   -- "playing", "landed", "crashed"
  status_msg = "",
  score = 0,
  best = setting("lander_best") or 0,
}

local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

local function normalize_angle(a)
  while a > math.pi do a = a - math.pi * 2 end
  while a < -math.pi do a = a + math.pi * 2 end
  return a
end

-- Procedural terrain with flat landing pads
local function generate_terrain(seed)
  state.seed = seed
  math.randomseed(seed)

  local pts = {}
  local pads = {}
  local step = 28
  local num_cols = math.floor(W / step)

  local pad_count = 3
  local chosen_starts = {}
  local attempts = 0
  while #chosen_starts < pad_count and attempts < 200 do
    attempts = attempts + 1
    local c = math.random(3, num_cols - 6)
    local ok = true
    for _, prev in ipairs(chosen_starts) do
      if math.abs(c - prev) < 6 then
        ok = false
        break
      end
    end
    if ok then
      table.insert(chosen_starts, c)
    end
  end
  table.sort(chosen_starts)

  local pad_map = {}
  for idx, start_c in ipairs(chosen_starts) do
    local width_cols = (idx == 1) and 3 or 2
    local mult = (width_cols == 2) and 2 or 1
    local pad_y = math.random(math.floor(H * 0.56), math.floor(H * 0.84))
    for k = 0, width_cols - 1 do
      pad_map[start_c + k] = { y = pad_y, is_start = (k == 0), width_cols = width_cols, mult = mult }
    end
  end

  local cur_y = math.random(math.floor(H * 0.52), math.floor(H * 0.78))
  for i = 0, num_cols do
    local x = (i == num_cols) and W or (i * step)
    local pinfo = pad_map[i]
    if pinfo then
      cur_y = pinfo.y
      if pinfo.is_start then
        local x1 = x
        local x2 = math.min(W, x + pinfo.width_cols * step)
        table.insert(pads, {
          x1 = x1,
          x2 = x2,
          y = cur_y,
          mult = pinfo.mult,
        })
      end
    else
      local delta = math.random(-26, 26)
      cur_y = clamp(cur_y + delta, math.floor(H * 0.44), math.floor(H * 0.88))
    end
    table.insert(pts, { x = x, y = cur_y })
  end

  state.terrain = pts
  state.pads = pads
end

local function reset_lander(new_seed)
  if new_seed then
    generate_terrain(new_seed)
  elseif #state.terrain == 0 then
    generate_terrain(state.seed)
  end

  state.lander = {
    x = W * 0.5,
    y = 95,
    vx = math.random(-14, 14),
    vy = 4,
    angle = 0,
    fuel = 100,
    alive = true,
  }
  state.particles = {}
  state.mode = "playing"
  state.status_msg = ""
end

local function terrain_y_at(x)
  local pts = state.terrain
  if #pts == 0 then return H - 40 end
  if x <= pts[1].x then return pts[1].y end
  for i = 1, #pts - 1 do
    local a, b = pts[i], pts[i + 1]
    if x >= a.x and x <= b.x then
      local span = b.x - a.x
      local t = (span > 0) and ((x - a.x) / span) or 0
      return a.y + (b.y - a.y) * t
    end
  end
  return pts[#pts].y
end

local function find_pad_at(x, margin)
  margin = margin or 4
  for _, pad in ipairs(state.pads) do
    if x >= (pad.x1 - margin) and x <= (pad.x2 + margin) then
      return pad
    end
  end
  return nil
end

-- Binary input helpers (keyboard + gamepad)
local function wants_thrust()
  if key("w") or key("up") then return true end
  if gpconnected() then
    if gp("abutton") or gp("lt") or gp("rt") then return true end
    if gpaxis("lt") > 0.35 or gpaxis("rt") > 0.35 then return true end
  end
  return false
end

local function rotate_dir()
  local dir = 0
  if key("a") or key("left") then dir = dir - 1 end
  if key("d") or key("right") then dir = dir + 1 end
  if gpconnected() then
    if gp("left") then dir = dir - 1 end
    if gp("right") then dir = dir + 1 end
    local lx = gpaxis("leftx")
    if lx < -0.35 then dir = dir - 1 end
    if lx > 0.35 then dir = dir + 1 end
  end
  return clamp(dir, -1, 1)
end

local function restart_pressed()
  return keydown("r") or keydown("space") or (gpconnected() and gpdown("start"))
end

-- Transform scaled local lander coordinates (x_local, y_local) to world space
local function to_world(l, lx, ly)
  local sx = lx * SCALE
  local sy = ly * SCALE
  local c = math.cos(l.angle)
  local s = math.sin(l.angle)
  return l.x + sx * c - sy * s, l.y + sx * s + sy * c
end

local function spawn_exhaust(l)
  local back_x, back_y = to_world(l, 0, 7)
  for _ = 1, 4 do
    local spread = (math.random() - 0.5) * 0.65
    local spd = math.random(75, 165)
    local dir_angle = l.angle + math.pi + spread
    local roll = math.random()
    local pcolor = (roll < 0.45) and "#FFD400" or ((roll < 0.8) and "#FF6A00" or "#E01E1E")
    table.insert(state.particles, {
      x = back_x,
      y = back_y,
      vx = l.vx * 0.2 + math.sin(dir_angle) * spd,
      vy = l.vy * 0.2 - math.cos(dir_angle) * spd,
      life = math.random() * 0.24 + 0.10,
      color = pcolor,
    })
  end
end

local function spawn_explosion(x, y)
  for _ = 1, 34 do
    local ang = math.random() * math.pi * 2
    local spd = math.random(35, 160)
    local roll = math.random()
    local pcolor = (roll < 0.35) and "black" or ((roll < 0.7) and "#FF6A00" or "#D91E18")
    table.insert(state.particles, {
      x = x,
      y = y,
      vx = math.cos(ang) * spd,
      vy = math.sin(ang) * spd - 25,
      life = math.random() * 0.55 + 0.25,
      color = pcolor,
    })
  end
end

local function update(dt)
  dt = math.min(dt, 0.05)

  for i = #state.particles, 1, -1 do
    local p = state.particles[i]
    p.x = p.x + p.vx * dt
    p.y = p.y + p.vy * dt
    p.vy = p.vy + GRAVITY * 0.5 * dt
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(state.particles, i)
    end
  end

  if state.mode ~= "playing" then
    if restart_pressed() then
      local next_seed = (state.mode == "landed") and (state.seed + 1) or state.seed
      reset_lander(next_seed)
    end
    return
  end

  local l = state.lander
  if not l then return end

  local dir = rotate_dir()
  l.angle = normalize_angle(l.angle + dir * ROT_SPEED * dt)

  local thrusting = wants_thrust() and (l.fuel > 0)
  if thrusting then
    local ax = math.sin(l.angle) * THRUST_ACCEL
    local ay = -math.cos(l.angle) * THRUST_ACCEL
    l.vx = l.vx + ax * dt
    l.vy = l.vy + ay * dt
    l.fuel = math.max(0, l.fuel - FUEL_BURN_RATE * dt)
    spawn_exhaust(l)
    if math.random() < 0.35 then
      playnote("C2", 0.04, 0.16)
    end
  end

  l.vy = l.vy + GRAVITY * dt
  l.x = l.x + l.vx * dt
  l.y = l.y + l.vy * dt

  local margin_x = 16 * SCALE
  if l.x < margin_x then
    l.x = margin_x
    if l.vx < 0 then l.vx = 0 end
  elseif l.x > W - margin_x then
    l.x = W - margin_x
    if l.vx > 0 then l.vx = 0 end
  end

  if l.y < FOOT_OFFSET + 6 then
    l.y = FOOT_OFFSET + 6
    if l.vy < 0 then l.vy = 0 end
  end

  local foot_y = l.y + FOOT_OFFSET
  local ground_y = terrain_y_at(l.x)
  if foot_y >= ground_y then
    l.y = ground_y - FOOT_OFFSET
    local pad = find_pad_at(l.x, 3)
    local speed_ok = (math.abs(l.vy) <= MAX_SAFE_VY) and (math.abs(l.vx) <= MAX_SAFE_VX)
    local angle_ok = math.abs(l.angle) <= MAX_SAFE_ANGLE

    if pad and speed_ok and angle_ok then
      state.mode = "landed"
      l.vx = 0
      l.vy = 0
      l.angle = 0
      local gained = math.floor((50 + l.fuel * 1.5) * pad.mult)
      state.score = state.score + gained
      if state.score > state.best then
        state.best = state.score
        setting("lander_best", state.best)
      end
      state.status_msg = string.format("TOUCHDOWN! +%d PTS  |  R / SPACE FOR NEXT TERRAIN", gained)
      playnote("G4", 0.12, 0.35)
      playnote("C5", 0.22, 0.40)
    else
      state.mode = "crashed"
      l.alive = false
      if not pad then
        state.status_msg = "CRASHED ON ROUGH GROUND  |  R / SPACE TO RETRY"
      elseif not angle_ok then
        state.status_msg = "CRASHED: POOR ATTITUDE  |  R / SPACE TO RETRY"
      else
        state.status_msg = "CRASHED: TOO FAST  |  R / SPACE TO RETRY"
      end
      spawn_explosion(l.x, ground_y - 4)
      playnote("A1", 0.28, 0.45)
    end
  end
end

local function draw_flame(l)
  local flicker = math.random(12, 22)

  -- Outer red flame cone
  local r1x, r1y = to_world(l, -4.5, 5.5)
  local r2x, r2y = to_world(l, 4.5, 5.5)
  local r3x, r3y = to_world(l, 0, 5.5 + flicker)
  fullpolygon(r1x, r1y, r2x, r2y, r3x, r3y, "#E01E1E")

  -- Mid orange-red core
  local o1x, o1y = to_world(l, -3.2, 5.5)
  local o2x, o2y = to_world(l, 3.2, 5.5)
  local o3x, o3y = to_world(l, 0, 5.5 + flicker * 0.72)
  fullpolygon(o1x, o1y, o2x, o2y, o3x, o3y, "#FF6A00")

  -- Hot yellow inner core
  local y1x, y1y = to_world(l, -1.8, 5.5)
  local y2x, y2y = to_world(l, 1.8, 5.5)
  local y3x, y3y = to_world(l, 0, 5.5 + flicker * 0.45)
  fullpolygon(y1x, y1y, y2x, y2y, y3x, y3y, "#FFE600")
end

local function draw_lander()
  local l = state.lander
  if not l or not l.alive then return end

  -- Draw flame first so it sits cleanly beneath the nozzle
  if wants_thrust() and l.fuel > 0 and state.mode == "playing" then
    draw_flame(l)
  end

  pen("black", 2.5)

  -- Capsule body
  local n_x, n_y = to_world(l, 0, -11)
  local r_x, r_y = to_world(l, 8, 2)
  local b_x, b_y = to_world(l, 0, 5)
  local l_x, l_y = to_world(l, -8, 2)
  polygon(n_x, n_y, r_x, r_y, b_x, b_y, l_x, l_y)

  -- Nozzle bell
  local nz1x, nz1y = to_world(l, -3, 5)
  local nz2x, nz2y = to_world(l, 3, 5)
  local nz3x, nz3y = to_world(l, 4.5, 7.5)
  local nz4x, nz4y = to_world(l, -4.5, 7.5)
  polygon(nz1x, nz1y, nz2x, nz2y, nz3x, nz3y, nz4x, nz4y)

  -- Landing gear struts & pads
  pen("black", 2)
  local fl1x, fl1y = to_world(l, -6, 4)
  local fl2x, fl2y = to_world(l, -11, 13)
  local fl_foot_l, fl_foot_r = to_world(l, -14, 13)
  line(fl1x, fl1y, fl2x, fl2y)
  line(fl_foot_l, fl_foot_r, fl2x + 3 * SCALE, fl2y)

  local fr1x, fr1y = to_world(l, 6, 4)
  local fr2x, fr2y = to_world(l, 11, 13)
  local fr_foot_l, fr_foot_r = to_world(l, 8, 13)
  line(fr1x, fr1y, fr2x, fr2y)
  line(fr_foot_l, fr_foot_r, fr2x + 3 * SCALE, fr2y)
end

local function draw_terrain()
  local pts = state.terrain
  if #pts < 2 then return end

  pen("black", 2)
  for i = 1, #pts - 1 do
    line(pts[i].x, pts[i].y, pts[i + 1].x, pts[i + 1].y)
  end

  pen("black", 3)
  for _, pad in ipairs(state.pads) do
    line(pad.x1, pad.y, pad.x2, pad.y)
    line(pad.x1, pad.y, pad.x1, pad.y + 4)
    line(pad.x2, pad.y, pad.x2, pad.y + 4)
    text.draw(pad.mult .. "X", pad.x1 + 2, pad.y + 6, { size = 11, color = "black" })
  end
end

local function draw_particles()
  pen("black", 2)
  for _, p in ipairs(state.particles) do
    dot(p.x, p.y, p.color or "black")
  end
end

local function draw_hud()
  local l = state.lander
  if not l then
    text.draw(string.format("SCORE: %d   BEST: %d", state.score, state.best),
      W - 195, 12, { size = 14, color = "black" })
    if state.mode ~= "playing" and state.status_msg ~= "" then
      text.draw(state.status_msg, 14, 36, { size = 16, weight = 700, color = "black" })
    end
    return
  end

  local alt = math.max(0, math.floor(terrain_y_at(l.x) - (l.y + FOOT_OFFSET)))
  local fuel_pct = math.floor(l.fuel + 0.5)
  local deg = math.floor(math.deg(l.angle) + 0.5)

  text.draw(string.format("FUEL: %3d%%   ALT: %3d   VX: %+4.1f   VY: %+4.1f   ANG: %+3d°",
    fuel_pct, alt, l.vx, l.vy, deg), 14, 12, { size = 14, color = "black" })

  text.draw(string.format("SCORE: %d   BEST: %d", state.score, state.best),
    W - 195, 12, { size = 14, color = "black" })

  if state.mode ~= "playing" then
    text.draw(state.status_msg, 14, 36, { size = 16, weight = 700, color = "black" })
  end
end

reset_lander(state.seed)

local last_t = nil

while true do
  local now = os.clock()
  local dt = last_t and (now - last_t) or (1 / 60)
  last_t = now

  update(dt)

  clear()
  draw_terrain()
  draw_particles()
  draw_lander()
  draw_hud()

  flip()
end