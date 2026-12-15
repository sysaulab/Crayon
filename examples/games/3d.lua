-- version 1
-- 3d.lua — a Wolfenstein-style raycast environment for Crayon.
--
-- Run: cargo run --release -- examples/3d.lua
-- Controls: WASD/arrows or left stick move, Q/E or right stick turn,
--           Shift or L-stick click run, Space or A/B/RT fire,
--           left-drag look, M/Select minimap, H/Y help, R/Start restart.
--           Doors open automatically as you approach.
--
-- The map is a small grid. Non-zero cells are walls; the value selects the
-- material (5 is a sliding door). Doors open as you approach. The view uses
-- DDA raycasting, distance shading, textured wall strips, a world-space stone
-- floor, billboard props with wall occlusion, a minimap, and a pistol. Guards
-- chase the player, shoot back, and count toward the kill total. Position and
-- view toggles persist through the per-script settings file.

flipon(30)
pcall(function() math.randomseed(os.time()) end)

local DT = 1.0 / 30.0
local FOV = math.rad(66)
local MOVE_SPEED = 3.2
local RUN_SPEED = 5.4
local ROT_SPEED = 2.7
local MAX_DIST = 24.0
local DOOR_OPEN_DIST = 1.35
local DOOR_CLOSE_DIST = 2.0
local DOOR_SPEED = 2.6
local DOOR_PASSABLE = 0.8
local ENEMY_SPEED = 1.25
local ENEMY_RANGE = 7.5
local ENEMY_STOP_DIST = 2.3
local ENEMY_DAMAGE = 7
local ENEMY_ATTACK_COOLDOWN = 1.15
local GP_DEADZONE = 0.18

-- ─── Map ──────────────────────────────────────────────────────────────────
local MAP = {
  { 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1 },
  { 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1 },
  { 1, 0, 0, 0, 2, 2, 0, 0, 3, 3, 0, 0, 0, 1 },
  { 1, 0, 0, 0, 2, 0, 0, 0, 0, 3, 0, 4, 0, 1 },
  { 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1 },
  { 1, 0, 3, 0, 0, 0, 4, 0, 0, 2, 0, 0, 0, 1 },
  { 1, 3, 3, 5, 2, 2, 4, 5, 2, 2, 3, 3, 3, 1 },
  { 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1 },
  { 1, 0, 0, 2, 2, 0, 0, 3, 0, 0, 4, 0, 0, 1 },
  { 1, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 1 },
  { 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1 },
  { 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1 },
}

local MAP_ROWS = #MAP
local MAP_COLS = #MAP[1]

-- Props are billboard sprites standing on the floor. `radius` is used for
-- movement collision; the drawing size comes from `width`/`height` in cells.
local SPRITES = {
  { x = 8.60, y = 3.55, kind = "barrel", width = 0.68, height = 0.92, radius = 0.30 },
  { x = 12.30, y = 4.25, kind = "barrel", width = 0.68, height = 0.92, radius = 0.30 },
  { x = 4.40, y = 7.60, kind = "crate", width = 0.80, height = 0.78, radius = 0.34 },
}

-- Doors are cells with map value 5. `plane = "y"` means the panel sits at the
-- cell's centre line y = ty - 0.5 and slides along x; the player walks through
-- it north-to-south. Openness runs 0 (closed) to 1 (fully open).
local DOORS = {
  { tx = 4, ty = 7, plane = "y", openness = 0, target = 0 },
  { tx = 8, ty = 7, plane = "y", openness = 0, target = 0 },
}
local DOOR_AT = {}
for _, door in ipairs(DOORS) do
  DOOR_AT[door.ty] = DOOR_AT[door.ty] or {}
  DOOR_AT[door.ty][door.tx] = door
end

-- Guards start in the hall, the two south rooms, and the north-east room.
local ENEMY_SPAWNS = {
  { x = 10.80, y = 4.55 },
  { x = 5.50, y = 7.50 },
  { x = 8.50, y = 8.50 },
  { x = 10.50, y = 2.50 },
}
local ENEMIES = {}
local kills = 0

local function spawn_enemies()
  ENEMIES = {}
  for i = 1, #ENEMY_SPAWNS do
    local spawn = ENEMY_SPAWNS[i]
    ENEMIES[i] = {
      kind = "guard",
      x = spawn.x,
      y = spawn.y,
      home_x = spawn.x,
      home_y = spawn.y,
      width = 0.55,
      height = 0.98,
      radius = 0.28,
      health = 3,
      alive = true,
      corpse = false,
      alerted = false,
      walk_phase = i * 1.3,
      attack_cooldown = 0.6 + i * 0.2,
      flash_timer = 0,
      hit_timer = 0,
    }
  end
end

spawn_enemies()

local WALL = {
  [1] = { base = { 112, 116, 124 }, mortar = { 56, 58, 64 }, cols = 3, rows = 5, edge = 0.07, seed = 3 },
  [2] = { base = { 150, 58, 48 },  mortar = { 82, 30, 26 }, cols = 4, rows = 5, edge = 0.07, seed = 7 },
  [3] = { base = { 40, 104, 118 }, mortar = { 16, 48, 56 }, cols = 3, rows = 4, edge = 0.08, seed = 11 },
  [4] = { base = { 138, 98, 48 },  mortar = { 70, 46, 20 }, cols = 6, rows = 1, edge = 0.05, seed = 17 },
  [5] = { base = { 104, 108, 98 }, mortar = { 42, 46, 44 }, cols = 1, rows = 1, edge = 0.0, seed = 23, door = true },
}

-- ─── Metrics and HUD styles ───────────────────────────────────────────────
local VW, VH = 0, 0
local UI = 1
local NUM_RAYS = 240
local STRIP_W = 1
local HORIZON = 0
local PROJ = 1
local STYLE = {}
-- Per-ray perpendicular wall distance, filled by draw_walls and used to hide
-- sprites behind geometry. Values are in camera-forward units, like sprite
-- depth, so they compare directly.
local ZBUFFER = {}

local function rgb_hex(r, g, b)
  local function channel(v)
    v = math.floor(v + 0.5)
    if v < 0 then v = 0 elseif v > 255 then v = 255 end
    return string.format("%02X", v)
  end
  return "#" .. channel(r) .. channel(g) .. channel(b)
end

local function shade_rgb(r, g, b, shade)
  return rgb_hex(r * shade, g * shade, b * shade)
end

local function normalize_angle(a)
  local tau = math.pi * 2
  a = a % tau
  if a < 0 then a = a + tau end
  return a
end

local function refresh_metrics()
  local w, h = canvas.w(), canvas.h()
  if w == VW and h == VH then return false end
  VW, VH = w, h
  UI = math.max(1, VH / 600)
  NUM_RAYS = math.max(140, math.min(360, math.floor(VW / 6)))
  STRIP_W = VW / NUM_RAYS
  HORIZON = VH * 0.5
  PROJ = (VW * 0.5) / math.tan(FOV * 0.5)

  STYLE.title = { size = math.max(12, math.floor(16 * UI + 0.5)), weight = 800, color = "#F2F2EA" }
  STYLE.hud = { size = math.max(11, math.floor(12 * UI + 0.5)), weight = 600, color = "#F2F2EA" }
  STYLE.small = { size = math.max(9, math.floor(9 * UI + 0.5)), weight = 500, color = "#D8D8D0" }
  STYLE.dim = { size = math.max(8, math.floor(8 * UI + 0.5)), weight = 500, color = "gray70" }
  STYLE.hud_warn = { size = math.max(11, math.floor(12 * UI + 0.5)), weight = 700, color = "#FF7A66" }
  STYLE.banner = { size = math.max(14, math.floor(20 * UI + 0.5)), weight = 800, color = "#7CFFA8" }
  STYLE.death = { size = math.max(20, math.floor(34 * UI + 0.5)), weight = 900, color = "#FF5A4A" }
  STYLE.subtitle = { size = math.max(12, math.floor(15 * UI + 0.5)), weight = 600, color = "#F2F2EA" }
  STYLE.ok = { size = math.max(9, math.floor(9 * UI + 0.5)), weight = 600, color = "#7CFFA8" }
  return true
end

refresh_metrics()

-- ─── Floor palette ────────────────────────────────────────────────────────
-- Floor colors are precomputed per tile/shade bucket; the casting loop draws
-- horizontal runs, so it never has to build color strings per segment.
local FLOOR_COLORS = {}

local function build_floor_palette()
  FLOOR_COLORS = {}
  for checker = 0, 1 do
    for variant = 0, 1 do
      for grout = 0, 1 do
        for bucket = 0, 7 do
          local r, g, b
          if checker == 0 then
            r, g, b = 72, 66, 56
          else
            r, g, b = 60, 56, 48
          end
          if variant == 1 then
            r, g, b = r + 3, g + 3, b + 2
          end
          if grout == 1 then
            r, g, b = r * 0.80, g * 0.80, b * 0.80
          end
          local shade = 0.34 + 0.66 * (bucket / 7)
          local index = checker * 32 + variant * 16 + grout * 8 + bucket
          FLOOR_COLORS[index] = rgb_hex(r * shade, g * shade, b * shade)
        end
      end
    end
  end
end

build_floor_palette()

-- ─── Player and settings ─────────────────────────────────────────────────
local function setting_number(key, default)
  local value = tonumber(setting(key))
  if value == nil then return default end
  return value
end

local function setting_bool(key, default)
  local value = setting(key)
  if type(value) == "boolean" then return value end
  return default
end

local function stick_value(name)
  local value = gpaxis(name)
  if math.abs(value) < GP_DEADZONE then return 0 end
  return value
end

local function is_open(wx, wy)
  local tx = math.floor(wx) + 1
  local ty = math.floor(wy) + 1
  if tx < 1 or tx > MAP_COLS or ty < 1 or ty > MAP_ROWS then return false end
  local cell = MAP[ty][tx]
  if cell == 0 then return true end
  if cell == 5 then
    local door = DOOR_AT[ty] and DOOR_AT[ty][tx]
    return door ~= nil and door.openness > DOOR_PASSABLE
  end
  return false
end

local function can_occupy(wx, wy)
  local pad = 0.22
  local open = is_open(wx - pad, wy - pad)
           and is_open(wx + pad, wy - pad)
           and is_open(wx - pad, wy + pad)
           and is_open(wx + pad, wy + pad)
  if not open then return false end
  for i = 1, #SPRITES do
    local sprite = SPRITES[i]
    local dx, dy = wx - sprite.x, wy - sprite.y
    local reach = sprite.radius + 0.16
    if dx * dx + dy * dy < reach * reach then return false end
  end
  for i = 1, #ENEMIES do
    local enemy = ENEMIES[i]
    if enemy.alive then
      local dx, dy = wx - enemy.x, wy - enemy.y
      if dx * dx + dy * dy < 0.55 * 0.55 then return false end
    end
  end
  return true
end

local function can_enemy_move(enemy, wx, wy)
  local pad = 0.20
  if not (is_open(wx - pad, wy - pad)
    and is_open(wx + pad, wy - pad)
    and is_open(wx - pad, wy + pad)
    and is_open(wx + pad, wy + pad)) then
    return false
  end
  for i = 1, #SPRITES do
    local prop = SPRITES[i]
    local dx, dy = wx - prop.x, wy - prop.y
    local reach = prop.radius + 0.20
    if dx * dx + dy * dy < reach * reach then return false end
  end
  for i = 1, #ENEMIES do
    local other = ENEMIES[i]
    if other ~= enemy and other.alive then
      local dx, dy = wx - other.x, wy - other.y
      if dx * dx + dy * dy < 0.55 * 0.55 then return false end
    end
  end
  return true
end

local function line_of_sight(x1, y1, x2, y2)
  local dx, dy = x2 - x1, y2 - y1
  local dist = math.sqrt(dx * dx + dy * dy)
  if dist < 0.001 then return true end
  local steps = math.ceil(dist / 0.12)
  for i = 1, steps - 1 do
    local t = i / steps
    local tx = math.floor(x1 + dx * t) + 1
    local ty = math.floor(y1 + dy * t) + 1
    if tx < 1 or tx > MAP_COLS or ty < 1 or ty > MAP_ROWS then return false end
    local cell = MAP[ty][tx]
    if cell ~= 0 then
      if cell == 5 then
        local door = DOOR_AT[ty] and DOOR_AT[ty][tx]
        if not door or door.openness <= DOOR_PASSABLE then return false end
      else
        return false
      end
    end
  end
  return true
end

local START_X, START_Y, START_ANGLE = 2.5, 4.5, 0.0
local start_x = setting_number("3d.x", START_X)
local start_y = setting_number("3d.y", START_Y)
if not can_occupy(start_x, start_y) then
  start_x, start_y = START_X, START_Y
end

local player = {
  x = start_x,
  y = start_y,
  angle = normalize_angle(setting_number("3d.angle", START_ANGLE)),
  walk_phase = 0,
  health = 100,
  dead = false,
  hurt_timer = 0,
}

local show_minimap = setting_bool("3d.minimap", true)
local show_fog = setting_bool("3d.fog", true)
local show_floor = setting_bool("3d.floor", true)
local gp_invert_y = setting_bool("3d.gamepad_invert_y", true)
local show_help = false
local fire_timer = 0
local hit_marker_timer = 0
local gp_prev_trigger = false
local save_timer = 0
local last_mouse_x = nil

-- ─── Raycasting ───────────────────────────────────────────────────────────
local function cast_ray(ray_angle)
  local ray_dx = math.cos(ray_angle)
  local ray_dy = math.sin(ray_angle)
  if math.abs(ray_dx) < 1e-6 then ray_dx = (ray_dx >= 0) and 1e-6 or -1e-6 end
  if math.abs(ray_dy) < 1e-6 then ray_dy = (ray_dy >= 0) and 1e-6 or -1e-6 end

  local map_x = math.floor(player.x) + 1
  local map_y = math.floor(player.y) + 1
  local delta_x = math.abs(1.0 / ray_dx)
  local delta_y = math.abs(1.0 / ray_dy)

  local step_x, side_dist_x
  if ray_dx < 0 then
    step_x = -1
    side_dist_x = (player.x - (map_x - 1)) * delta_x
  else
    step_x = 1
    side_dist_x = (map_x - player.x) * delta_x
  end

  local step_y, side_dist_y
  if ray_dy < 0 then
    step_y = -1
    side_dist_y = (player.y - (map_y - 1)) * delta_y
  else
    step_y = 1
    side_dist_y = (map_y - player.y) * delta_y
  end

  local side = 0
  local hit = 1
  for _ = 1, 96 do
    if side_dist_x < side_dist_y then
      side_dist_x = side_dist_x + delta_x
      map_x = map_x + step_x
      side = 0
    else
      side_dist_y = side_dist_y + delta_y
      map_y = map_y + step_y
      side = 1
    end

    if map_x < 1 or map_x > MAP_COLS or map_y < 1 or map_y > MAP_ROWS then
      break
    end
    local cell = MAP[map_y][map_x]
    if cell ~= 0 then
      if cell == 5 then
        local door = DOOR_AT[map_y] and DOOR_AT[map_y][map_x]
        if door then
          if door.openness < 1 then
            local x0 = map_x - 1
            local y0 = map_y - 1
            if door.plane == "y" then
              local t = (y0 + 0.5 - player.y) / ray_dy
              if t > 0 then
                local xh = player.x + ray_dx * t
                if xh >= x0 and xh <= x0 + 1 then
                  local u = xh - x0
                  if u >= door.openness then
                    return t, 5, 1, math.max(0, u - door.openness)
                  end
                end
              end
            else
              local t = (x0 + 0.5 - player.x) / ray_dx
              if t > 0 then
                local yh = player.y + ray_dy * t
                if yh >= y0 and yh <= y0 + 1 then
                  local u = yh - y0
                  if u >= door.openness then
                    return t, 5, 0, math.max(0, u - door.openness)
                  end
                end
              end
            end
            -- The ray went through the open part of the doorway; keep going.
          end
        else
          hit = cell
          break
        end
      else
        hit = cell
        break
      end
    end
  end

  local perp_dist
  if side == 0 then
    perp_dist = (map_x - 1 - player.x + (1 - step_x) * 0.5) / ray_dx
  else
    perp_dist = (map_y - 1 - player.y + (1 - step_y) * 0.5) / ray_dy
  end
  if perp_dist < 0.05 then perp_dist = 0.05 end

  local wall_x
  if side == 0 then
    wall_x = player.y + perp_dist * ray_dy
  else
    wall_x = player.x + perp_dist * ray_dx
  end
  wall_x = wall_x - math.floor(wall_x)

  return perp_dist, hit, side, wall_x
end

local function distance_shade(dist)
  if not show_fog then return 1.0 end
  return math.max(0.22, 1.0 - dist / MAX_DIST)
end

local function door_color(wall_x, side, dist)
  local shade = distance_shade(dist) * (side == 1 and 0.72 or 1.0)
  local r, g, b
  if wall_x < 0.07 or wall_x > 0.93 then
    r, g, b = 84, 88, 82
  elseif wall_x < 0.12 or wall_x > 0.88 then
    r, g, b = 62, 66, 62
  elseif wall_x > 0.485 and wall_x < 0.515 then
    r, g, b = 38, 42, 40
  else
    r, g, b = 106, 110, 100
  end
  return rgb_hex(r * shade, g * shade, b * shade)
end

local function wall_color(wall_type, wall_x, side, dist)
  if wall_type == 5 then return door_color(wall_x, side, dist) end
  local style = WALL[wall_type] or WALL[1]
  local column = math.floor(wall_x * style.cols)
  local in_column = wall_x * style.cols - column
  local mortar = in_column < style.edge or in_column > 1 - style.edge
  local r, g, b
  if mortar then
    r, g, b = style.mortar[1], style.mortar[2], style.mortar[3]
  else
    local n = ((column * 37 + style.seed * 13) % 15) - 7
    r = style.base[1] + n
    g = style.base[2] + n
    b = style.base[3] + n
  end
  local shade = distance_shade(dist)
  if side == 1 then shade = shade * 0.72 end
  return rgb_hex(r * shade, g * shade, b * shade)
end

local function mortar_color(wall_type, side, dist)
  local style = WALL[wall_type] or WALL[1]
  local shade = distance_shade(dist) * (side == 1 and 0.72 or 1.0)
  return rgb_hex(style.mortar[1] * shade, style.mortar[2] * shade, style.mortar[3] * shade)
end

local function draw_background()
  clear()

  local fwd_x, fwd_y = math.cos(player.angle), math.sin(player.angle)
  local right_x, right_y = -fwd_y, fwd_x
  local tan_half = math.tan(FOV * 0.5)
  local segments = math.max(16, math.min(64, math.floor(VW / 28)))
  local seg_w = VW / segments

  -- Ceiling: a subtle vertical gradient in bands.
  local bands = 10
  local band_h = HORIZON / bands
  for i = 0, bands - 1 do
    local t = i / bands
    local shade = 0.55 + 0.45 * t
    pen(rgb_hex(24 * shade, 28 * shade, 38 * shade))
    fullrectangle(0, i * band_h, VW, band_h + 1)
  end

  -- Horizon seam.
  pen("#0A0C10")
  fullrectangle(0, HORIZON - 1 * UI, VW, 2 * UI)

  if show_floor then
    -- Floor casting at band resolution. Each screen band samples world
    -- coordinates at several x positions, so the stone tiles scroll with the
    -- player instead of sitting still on screen. Adjacent segments that land
    -- on the same tile are merged into one rectangle.
    local y = HORIZON
    local step = 1.0 * UI
    local i = 0
    while y < VH and i < 120 do
      local h = step
      local center = y + h * 0.5
      local below = math.max(1.0, center - HORIZON)
      local z = math.min(MAX_DIST, (PROJ * 0.5) / below)
      local shade = show_fog and math.max(0.34, 1.0 - z / MAX_DIST) or 1.0
      local bucket = math.floor((shade - 0.34) / 0.66 * 7 + 0.5)
      if bucket < 0 then bucket = 0 elseif bucket > 7 then bucket = 7 end

      local run_start = 0
      local run_color = nil
      for s = 0, segments do
        local color = nil
        if s < segments then
          local cam_x = (2 * ((s + 0.5) / segments) - 1) * tan_half
          local wx = player.x + fwd_x * z + right_x * cam_x * z
          local wy = player.y + fwd_y * z + right_y * cam_x * z
          local tx = math.floor(wx)
          local ty = math.floor(wy)
          local fx = wx - tx
          local fy = wy - ty
          local checker = (tx + ty) % 2
          local variant = (tx * 7 + ty * 13) % 2
          local grout = (fx < 0.05 or fy < 0.05) and 1 or 0
          color = FLOOR_COLORS[checker * 32 + variant * 16 + grout * 8 + bucket]
        end
        if color ~= run_color then
          if run_color then
            pen(run_color)
            fullrectangle(run_start * seg_w, y, (s - run_start) * seg_w + 1, h + 1)
          end
          run_start = s
          run_color = color
        end
      end

      y = y + step
      step = step * 1.10
      i = i + 1
    end
    if y < VH then
      pen("#2E2A24")
      fullrectangle(0, y, VW, VH - y)
    end
  else
    pen("#2E2A24")
    fullrectangle(0, HORIZON, VW, VH - HORIZON)
  end
end

local function draw_walls()
  local tan_half = math.tan(FOV * 0.5)
  for i = 0, NUM_RAYS - 1 do
    local cam_x = (2 * (i + 0.5) / NUM_RAYS) - 1
    local ray_angle = player.angle + math.atan(cam_x * tan_half)
    local dist, wall_type, side, wall_x = cast_ray(ray_angle)

    -- `dist` is along the ray. Project onto the camera's forward axis to
    -- remove fisheye distortion: perpendicular distance = ray distance × cos.
    local perp = math.max(0.05, dist * math.cos(ray_angle - player.angle))
    ZBUFFER[i] = perp
    local wall_h = math.min(VH * 2.2, PROJ / perp)
    local top = HORIZON - wall_h * 0.5
    local x = i * STRIP_W
    local w = STRIP_W + 1.2
    local style = WALL[wall_type] or WALL[1]

    pen(wall_color(wall_type, wall_x, side, perp))
    fullrectangle(x, top, w, wall_h)

    if wall_type == 5 then
      -- Door frame bands, a lit exit sign, and a brass handle.
      local band = math.max(1, math.min(5 * UI, wall_h * 0.018))
      pen("#222624")
      fullrectangle(x, top + wall_h * 0.12, w, band)
      fullrectangle(x, top + wall_h * 0.85, w, band)
      if wall_x > 0.36 and wall_x < 0.64 and wall_h > 30 * UI then
        pen("#3FD07A")
        fullrectangle(x, top + wall_h * 0.065, w, math.max(1, wall_h * 0.028))
        pen("#1B5A36")
        fullrectangle(x, top + wall_h * 0.093, w, math.max(1, wall_h * 0.006))
      end
      if wall_x > 0.78 and wall_x < 0.84 and wall_h > 18 * UI then
        pen("#D8A83A")
        fullrectangle(x, top + wall_h * 0.46, w, wall_h * 0.05)
      end
    elseif style.rows > 1 and wall_h > 24 * UI then
      -- Horizontal mortar courses. Distant walls get fewer/no extra lines.
      local mh = math.max(1, math.min(6 * UI, wall_h / (style.rows * 40)))
      pen(mortar_color(wall_type, side, perp))
      for row = 1, style.rows - 1 do
        local y = top + wall_h * (row / style.rows)
        fullrectangle(x, y - mh * 0.5, w, mh)
      end
    end

    -- Crown and baseboard trims where the wall meets ceiling and floor.
    if perp < 14 then
      local crown = math.max(1, math.min(3 * UI, wall_h * 0.018))
      local trim = math.max(1, math.min(4 * UI, wall_h * 0.025))
      pen("#1A1D21")
      fullrectangle(x, top, w, crown)
      pen("#15171A")
      fullrectangle(x, top + wall_h - trim, w, trim + 1)
    end
  end
end

-- ─── Props (billboard sprites) ───────────────────────────────────────────
local function wall_ahead(screen_x, depth)
  local index = math.floor((screen_x / VW) * NUM_RAYS)
  if index < 0 then index = 0 elseif index >= NUM_RAYS then index = NUM_RAYS - 1 end
  local wall = ZBUFFER[index]
  return wall ~= nil and wall < depth - 0.05
end

local function draw_barrel(sx, top, w, h, shade)
  local body_w = w * 0.80
  local body = shade_rgb(122, 80, 44, shade)
  local dark = shade_rgb(74, 44, 22, shade)
  local light = shade_rgb(154, 104, 58, shade)
  local bands = math.max(6, math.min(20, math.floor(h / (2.0 * UI))))
  local step = h / bands
  for i = 0, bands - 1 do
    local t = (i + 0.5) / bands
    local bw = body_w * (0.86 + 0.14 * math.sin(math.pi * t))
    local y = top + i * step
    pen(body)
    fullrectangle(sx - bw * 0.5, y, bw, step + 1)
    pen(dark)
    fullrectangle(sx - bw * 0.5, y, bw * 0.20, step + 1)
    pen(light)
    fullrectangle(sx + bw * 0.18, y, bw * 0.09, step + 1)
  end

  pen(dark)
  local hoop = math.max(1, h * 0.045)
  for _, t in ipairs({ 0.17, 0.50, 0.83 }) do
    local bw = body_w * (0.86 + 0.14 * math.sin(math.pi * t))
    fullrectangle(sx - bw * 0.5, top + h * t - hoop * 0.5, bw, hoop)
  end

  local rim_w = body_w * 0.84
  local rim_h = math.max(2, h * 0.06)
  pen(shade_rgb(92, 62, 34, shade))
  fullrectangle(sx - rim_w * 0.5, top, rim_w, rim_h)
  pen(shade_rgb(142, 98, 56, shade))
  fullrectangle(sx - rim_w * 0.5, top + rim_h, rim_w, math.max(1, h * 0.02))
end

local function draw_crate(sx, top, w, h, shade)
  local cw = w * 0.95
  local ch = h * 0.90
  local x0 = sx - cw * 0.5
  local y0 = top + h - ch
  local wood = shade_rgb(124, 90, 52, shade)
  local dark = shade_rgb(68, 46, 24, shade)
  local light = shade_rgb(154, 116, 70, shade)

  pen(wood)
  fullrectangle(x0, y0, cw, ch)

  local border = math.max(1, cw * 0.055)
  pen(dark)
  fullrectangle(x0, y0, cw, border)
  fullrectangle(x0, y0 + ch - border, cw, border)
  fullrectangle(x0, y0, border, ch)
  fullrectangle(x0 + cw - border, y0, border, ch)

  pen(light)
  local plank = math.max(1, ch * 0.03)
  fullrectangle(x0 + border, y0 + ch * 0.34, cw - border * 2, plank)
  fullrectangle(x0 + border, y0 + ch * 0.67, cw - border * 2, plank)
  pen(dark)
  fullrectangle(sx - border * 0.5, y0 + border, border, ch - border * 2)

  local brace = math.max(1, math.min(3, math.floor(cw * 0.05)))
  pen(dark, brace)
  local bx0, by0 = x0 + border, y0 + border
  local bx1, by1 = x0 + cw - border, y0 + ch - border
  line(bx0, by0, bx1, by1)
  line(bx1, by1, bx0, by0)
  line(bx1, by0, bx0, by1)
  line(bx0, by1, bx1, by0)
end

local function draw_guard(enemy, sx, top, w, h, shade)
  local hit = enemy.hit_timer > 0
  local uniform = hit and shade_rgb(232, 232, 232, shade) or shade_rgb(68, 82, 114, shade)
  local uniform_dark = hit and shade_rgb(188, 188, 188, shade) or shade_rgb(34, 44, 64, shade)
  local skin = hit and shade_rgb(255, 244, 224, shade) or shade_rgb(204, 158, 116, shade)
  local helmet = hit and shade_rgb(224, 224, 224, shade) or shade_rgb(46, 52, 66, shade)
  local boot = shade_rgb(24, 26, 32, shade)
  local gun = shade_rgb(28, 30, 34, shade)
  local stride = math.sin(enemy.walk_phase) * w * 0.06

  -- Legs and boots.
  pen(uniform_dark)
  fullrectangle(sx - w * 0.20 + stride, top + h * 0.58, w * 0.16, h * 0.34)
  fullrectangle(sx + w * 0.04 - stride, top + h * 0.58, w * 0.16, h * 0.34)
  pen(boot)
  fullrectangle(sx - w * 0.22 + stride, top + h * 0.91, w * 0.18, h * 0.07)
  fullrectangle(sx + w * 0.04 - stride, top + h * 0.91, w * 0.18, h * 0.07)

  -- Torso, belt, arms, hands.
  pen(uniform)
  fullrectangle(sx - w * 0.24, top + h * 0.24, w * 0.48, h * 0.36)
  pen(boot)
  fullrectangle(sx - w * 0.24, top + h * 0.55, w * 0.48, h * 0.05)
  pen(uniform_dark)
  fullrectangle(sx - w * 0.31, top + h * 0.26, w * 0.09, h * 0.29)
  fullrectangle(sx + w * 0.22, top + h * 0.26, w * 0.09, h * 0.29)
  pen(skin)
  fullcircle(sx - w * 0.26, top + h * 0.56, math.max(1, w * 0.055))
  fullcircle(sx + w * 0.26, top + h * 0.56, math.max(1, w * 0.055))

  -- Head and helmet.
  pen(skin)
  fullcircle(sx, top + h * 0.17, math.max(1, w * 0.13))
  pen(helmet)
  fullrectangle(sx - w * 0.15, top + h * 0.075, w * 0.30, h * 0.055)
  fullrectangle(sx - w * 0.17, top + h * 0.115, w * 0.34, h * 0.025)
  pen(boot)
  fullrectangle(sx - w * 0.07, top + h * 0.178, w * 0.04, h * 0.018)
  fullrectangle(sx + w * 0.03, top + h * 0.178, w * 0.04, h * 0.018)

  -- Rifle held across the chest.
  pen(gun)
  fullrectangle(sx - w * 0.12, top + h * 0.40, w * 0.46, h * 0.05)
  fullrectangle(sx + w * 0.30, top + h * 0.385, w * 0.10, h * 0.035)
  fullrectangle(sx - w * 0.10, top + h * 0.46, w * 0.05, h * 0.10)

  if enemy.flash_timer > 0 then
    local mx, my = sx + w * 0.43, top + h * 0.405
    pen("orange", math.max(1, math.floor(w * 0.03)))
    fullcircle(mx, my, math.max(2, w * 0.10), "orange")
    pen("yellow", math.max(1, math.floor(w * 0.02)))
    fullcircle(mx, my, math.max(1, w * 0.05), "yellow")
  end
end

local function draw_corpse(sx, top, w, h, shade)
  local uniform = shade_rgb(44, 54, 78, shade)
  local dark = shade_rgb(24, 28, 38, shade)
  local skin = shade_rgb(176, 134, 98, shade)
  local blood = shade_rgb(92, 24, 20, shade)

  pen(blood)
  fullrectangle(sx - w * 0.45, top + h * 0.58, w * 0.90, h * 0.42)
  pen(uniform)
  fullrectangle(sx - w * 0.40, top + h * 0.34, w * 0.76, h * 0.46)
  fullcircle(sx - w * 0.38, top + h * 0.52, math.max(1, h * 0.34), uniform)
  pen(skin)
  fullcircle(sx + w * 0.36, top + h * 0.46, math.max(1, h * 0.22), skin)
  pen(dark)
  fullrectangle(sx - w * 0.42, top + h * 0.72, w * 0.84, h * 0.12)
end

local function draw_sprite(sprite, depth, lateral)
  local sx = VW * 0.5 + (lateral / depth) * PROJ
  local h = PROJ * sprite.height / depth
  local w = PROJ * sprite.width / depth
  if sx + w < 0 or sx - w > VW then return end
  if wall_ahead(sx - w * 0.35, depth)
    or wall_ahead(sx, depth)
    or wall_ahead(sx + w * 0.35, depth) then
    return
  end

  local bottom = HORIZON + (PROJ * 0.5) / depth
  local top = bottom - h
  local shade = distance_shade(depth)
  if sprite.kind == "barrel" then
    draw_barrel(sx, top, w, h, shade)
  elseif sprite.kind == "crate" then
    draw_crate(sx, top, w, h, shade)
  elseif sprite.kind == "guard" then
    if sprite.alive then
      draw_guard(sprite, sx, top, w, h, shade)
    elseif sprite.corpse then
      draw_corpse(sx, top, w, h, shade)
    end
  end
end

local function draw_sprites()
  local fx, fy = math.cos(player.angle), math.sin(player.angle)
  local rx, ry = -fy, fx
  local visible = {}

  local function add_sprite(sprite)
    local dx, dy = sprite.x - player.x, sprite.y - player.y
    local depth = dx * fx + dy * fy
    if depth > 0.25 then
      visible[#visible + 1] = {
        sprite = sprite,
        depth = depth,
        lateral = dx * rx + dy * ry,
      }
    end
  end

  for i = 1, #SPRITES do add_sprite(SPRITES[i]) end
  for i = 1, #ENEMIES do
    local enemy = ENEMIES[i]
    if enemy.alive or enemy.corpse then add_sprite(enemy) end
  end

  table.sort(visible, function(a, b) return a.depth > b.depth end)
  for i = 1, #visible do
    draw_sprite(visible[i].sprite, visible[i].depth, visible[i].lateral)
  end
end

-- ─── HUD, minimap, gun, help ─────────────────────────────────────────────
local function wall_minimap_color(cell)
  if cell == 2 then return "#B04038" end
  if cell == 3 then return "#287A8C" end
  if cell == 4 then return "#A07830" end
  if cell == 5 then return "#C8B060" end
  return "#8C9098"
end

local function draw_minimap()
  if not show_minimap then return end
  local cell = math.max(4, math.floor(7 * UI))
  local w = MAP_COLS * cell
  local h = MAP_ROWS * cell
  local ox = VW - w - 16 * UI
  local oy = 16 * UI

  pen("#080A0E")
  fullrectangle(ox - 4 * UI, oy - 4 * UI, w + 8 * UI, h + 8 * UI)
  for r = 1, MAP_ROWS do
    for c = 1, MAP_COLS do
      local value = MAP[r][c]
      if value ~= 0 then
        local draw_cell = true
        if value == 5 then
          local door = DOOR_AT[r] and DOOR_AT[r][c]
          draw_cell = not door or door.openness <= DOOR_PASSABLE
        end
        if draw_cell then
          pen(wall_minimap_color(value))
          fullrectangle(ox + (c - 1) * cell, oy + (r - 1) * cell, cell - 1, cell - 1)
        end
      end
    end
  end

  pen("#D0A050")
  for i = 1, #SPRITES do
    local sprite = SPRITES[i]
    fullcircle(ox + sprite.x * cell, oy + sprite.y * cell, math.max(1, 1.4 * UI))
  end

  pen("#E05040")
  for i = 1, #ENEMIES do
    local enemy = ENEMIES[i]
    if enemy.alive then
      fullcircle(ox + enemy.x * cell, oy + enemy.y * cell, math.max(1, 1.3 * UI))
    end
  end

  local px = ox + player.x * cell
  local py = oy + player.y * cell

  -- View cone.
  local reach = 3.0 * cell
  pen("#3A3E48", math.max(1, math.floor(1.0 * UI)))
  local half = FOV * 0.5
  line(px, py, px + math.cos(player.angle - half) * reach, py + math.sin(player.angle - half) * reach)
  line(px, py, px + math.cos(player.angle + half) * reach, py + math.sin(player.angle + half) * reach)

  pen("lime", math.max(1, math.floor(0.8 * UI)))
  fullcircle(px, py, 2.6 * UI)
  pen("yellow", math.max(1, math.floor(0.8 * UI)))
  line(px, py, px + math.cos(player.angle) * 9 * UI, py + math.sin(player.angle) * 9 * UI)
end

local function draw_gun()
  local u = UI * 2.0
  local moving = key("w") or key("s") or key("a") or key("d")
    or key("up") or key("down")
  local bob = math.sin(player.walk_phase) * (moving and 4.0 or 0.8) * u
  local sway = math.cos(player.walk_phase * 0.5) * (moving and 2.2 or 0.4) * u
  local gx = VW * 0.5 + sway
  local gy = VH - 76 * u + bob

  -- Grip.
  pen("#3A2819")
  fullrectangle(gx - 15 * u, gy + 2 * u, 30 * u, 64 * u)
  pen("#241A12")
  fullrectangle(gx - 15 * u, gy + 52 * u, 30 * u, 14 * u)
  pen("#523B24")
  fullrectangle(gx - 11 * u, gy + 6 * u, 4 * u, 50 * u)

  -- Hands wrapped around the grip: fingers curl over the front, with the
  -- supporting hand slightly lower on the left.
  pen("#B57E4E")
  fullrectangle(gx - 16 * u, gy + 22 * u, 32 * u, 14 * u)
  fullrectangle(gx - 27 * u, gy + 32 * u, 27 * u, 30 * u)
  fullrectangle(gx, gy + 38 * u, 27 * u, 26 * u)
  pen("#C08A5A", math.max(1, math.floor(1.0 * u)))
  fullcircle(gx - 14 * u, gy + 34 * u, 10 * u, "#C08A5A")
  fullcircle(gx + 13 * u, gy + 40 * u, 10 * u, "#C08A5A")
  pen("#7A4A28", math.max(1, math.floor(0.5 * u)))
  fullrectangle(gx - 6 * u, gy + 22 * u, 1.5 * u, 14 * u)
  fullrectangle(gx + 4 * u, gy + 22 * u, 1.5 * u, 14 * u)
  for i = 0, 1 do
    line(gx - 26 * u, gy + (38 + i * 6) * u, gx - 2 * u, gy + (40 + i * 6) * u)
    line(gx + 1 * u, gy + (44 + i * 6) * u, gx + 25 * u, gy + (46 + i * 6) * u)
  end

  -- Slide and barrel.
  pen("#23262C")
  fullrectangle(gx - 25 * u, gy - 20 * u, 50 * u, 26 * u)
  pen("#3C4048")
  fullrectangle(gx - 21 * u, gy - 17 * u, 42 * u, 3 * u)
  pen("#121418")
  for i = -1, 1 do
    fullrectangle(gx + i * 9 * u - 1 * u, gy - 14 * u, 2 * u, 15 * u)
  end
  fullrectangle(gx - 7 * u, gy - 42 * u, 14 * u, 24 * u)
  pen("#2A2E34")
  fullrectangle(gx - 5 * u, gy - 39 * u, 3 * u, 20 * u)
  fullrectangle(gx - 8 * u, gy - 45 * u, 16 * u, 3 * u)
  pen("#0A0C10")
  fullrectangle(gx - 9 * u, gy + 6 * u, 18 * u, 4 * u)
  fullrectangle(gx - 2 * u, gy - 48 * u, 4 * u, 6 * u)
  pen("#0A0C10", math.max(1, math.floor(0.6 * u)))
  rectangle(gx - 12 * u, gy + 8 * u, 24 * u, 14 * u)

  if fire_timer > 0 then
    local f = fire_timer / 6.0
    local mx, my = gx, gy - 51 * u
    pen("orange", math.max(1, math.floor(2 * u)))
    fullcircle(mx, my, (6 + 10 * f) * u, "orange")
    pen("yellow", math.max(1, math.floor(1.5 * u)))
    fullcircle(mx, my, (3 + 6 * f) * u, "yellow")
    pen("gold", math.max(1, math.floor(1.0 * u)))
    for i = 0, 5 do
      local a = i * math.pi / 3 + f
      line(mx, my, mx + math.cos(a) * 18 * u * f, my + math.sin(a) * 18 * u * f)
    end
  end
end

local function draw_hud()
  local bar_h = 44 * UI
  local y = VH - bar_h
  pen("#0A0C10")
  fullrectangle(0, y, VW, bar_h)
  pen("#3A3E46")
  fullrectangle(0, y, VW, 2 * UI)

  text.draw("CRAYON 3D", 16 * UI, y + 7 * UI, STYLE.title)
  if gpconnected() then
    local title_w = text.measure("CRAYON 3D", STYLE.title)
    text.draw("GAMEPAD", 16 * UI + title_w + 12 * UI, y + 9 * UI, STYLE.ok)
  end
  text.draw(
    "WASD move   Q/E turn   Shift run   Space fire   drag look   M map   H help   R restart",
    16 * UI,
    y + 28 * UI,
    STYLE.small
  )

  local status = string.format("HEALTH %d   KILLS %d/%d", player.health, kills, #ENEMIES)
  local status_style = (player.health <= 30) and STYLE.hud_warn or STYLE.hud
  local status_w = text.measure(status, status_style)
  text.draw(status, VW - 16 * UI - status_w, y + 7 * UI, status_style)

  local degrees = math.floor(math.deg(player.angle) + 0.5) % 360
  local info = string.format("X %.1f   Y %.1f   ANGLE %d", player.x, player.y, degrees)
  local info_w = text.measure(info, STYLE.dim)
  text.draw(info, VW - 16 * UI - info_w, y + 28 * UI, STYLE.dim)

  -- Crosshair, with a red hit marker after a successful shot.
  local cx, cy = VW * 0.5, HORIZON
  pen("#101216")
  fullrectangle(cx - 9 * UI, cy - 1 * UI, 6 * UI, 2 * UI)
  fullrectangle(cx + 3 * UI, cy - 1 * UI, 6 * UI, 2 * UI)
  fullrectangle(cx - 1 * UI, cy - 9 * UI, 2 * UI, 6 * UI)
  fullrectangle(cx - 1 * UI, cy + 3 * UI, 2 * UI, 6 * UI)
  pen("#F0F0E0")
  fullrectangle(cx - 8 * UI, cy - 0.5 * UI, 5 * UI, 1 * UI)
  fullrectangle(cx + 3 * UI, cy - 0.5 * UI, 5 * UI, 1 * UI)
  fullrectangle(cx - 0.5 * UI, cy - 8 * UI, 1 * UI, 5 * UI)
  fullrectangle(cx - 0.5 * UI, cy + 3 * UI, 1 * UI, 5 * UI)

  if hit_marker_timer > 0 then
    pen("#FF4A3A", math.max(1, math.floor(1.0 * UI)))
    local inner = 2 * UI
    local outer = 7 * UI
    line(cx - outer, cy - outer, cx - inner, cy - inner)
    line(cx + inner, cy - inner, cx + outer, cy - outer)
    line(cx - outer, cy + outer, cx - inner, cy + inner)
    line(cx + inner, cy + inner, cx + outer, cy + outer)
  end
end

local function draw_damage()
  if player.hurt_timer > 0 and not player.dead then
    local f = player.hurt_timer / 0.30
    local edge = (8 + 26 * f) * UI
    pen("#7A1E18")
    fullrectangle(0, 0, VW, edge)
    fullrectangle(0, VH - edge, VW, edge)
    fullrectangle(0, 0, edge, VH)
    fullrectangle(VW - edge, 0, edge, VH)
  end
end

local function draw_feedback()
  if kills >= #ENEMIES and not player.dead then
    local label = "AREA CLEAR"
    local tw, th = text.measure(label, STYLE.banner)
    local bx = (VW - tw) * 0.5
    local by = 22 * UI
    pen("#08140C")
    fullrectangle(bx - 18 * UI, by - 8 * UI, tw + 36 * UI, th + 16 * UI)
    pen("#3FD07A", math.max(1, math.floor(0.8 * UI)))
    rectangle(bx - 18 * UI, by - 8 * UI, tw + 36 * UI, th + 16 * UI)
    text.draw(label, bx, by, STYLE.banner)
  end
end

local function draw_death()
  if not player.dead then return end
  local title = "YOU DIED"
  local sub = "Press R to restart"
  local score = string.format("%d / %d guards down", kills, #ENEMIES)
  local tw, th = text.measure(title, STYLE.death)
  local sw, sh = text.measure(sub, STYLE.subtitle)
  local kw, kh = text.measure(score, STYLE.small)
  local pad = 28 * UI
  local box_w = math.max(tw, sw, kw) + pad * 2
  local box_h = th + sh + kh + pad * 2 + 20 * UI
  local x = (VW - box_w) * 0.5
  local y = (VH - box_h) * 0.5

  pen("#0A0808")
  fullrectangle(x, y, box_w, box_h)
  pen("#B03028", math.max(1, math.floor(1.2 * UI)))
  rectangle(x, y, box_w, box_h)
  text.draw(title, x + (box_w - tw) * 0.5, y + pad, STYLE.death)
  local yy = y + pad + th + 10 * UI
  text.draw(sub, x + (box_w - sw) * 0.5, yy, STYLE.subtitle)
  yy = yy + sh + 8 * UI
  text.draw(score, x + (box_w - kw) * 0.5, yy, STYLE.small)
end

local function draw_help()
  if not show_help then return end
  local title = "CRAYON 3D — CONTROLS"
  local lines = {
    "WASD / arrows       move",
    "Q / E or Left/Right turn",
    "Shift               run",
    "Space               fire",
    "Drag left mouse     look",
    "M                   minimap",
    "R                   restart level",
    "H / Escape          close help",
    "Doors               open as you approach",
    "Objective           clear all guards",
    "Gamepad             L-stick move, R-stick turn",
    "A / B / RT          fire",
    "Start / Select      restart / minimap",
    "Y / L-stick click   help / run",
  }
  local pad = 20 * UI
  local line_gap = 4 * UI
  local title_w, title_h = text.measure(title, STYLE.title)
  local body_w, body_h = 0, 0
  for _, line in ipairs(lines) do
    local w, h = text.measure(line, STYLE.hud)
    body_w = math.max(body_w, w)
    body_h = body_h + h + line_gap
  end
  local box_w = math.max(title_w, body_w) + pad * 2
  local box_h = title_h + body_h + pad * 2 + 10 * UI
  local x = (VW - box_w) * 0.5
  local y = (VH - box_h) * 0.5

  pen("#080A0E")
  fullrectangle(x, y, box_w, box_h)
  pen("#5A6068", math.max(1, math.floor(0.8 * UI)))
  rectangle(x, y, box_w, box_h)
  text.draw(title, x + (box_w - title_w) * 0.5, y + pad, STYLE.title)
  local yy = y + pad + title_h + 10 * UI
  for _, line in ipairs(lines) do
    text.draw(line, x + pad, yy, STYLE.hud)
    local _, h = text.measure(line, STYLE.hud)
    yy = yy + h + line_gap
  end
end

-- ─── Input and update ─────────────────────────────────────────────────────
local minimap_item, fog_item, floor_item, gp_invert_item

local function save_position()
  setting("3d.x", player.x)
  setting("3d.y", player.y)
  setting("3d.angle", player.angle)
end

local function restart_level()
  player.x, player.y = START_X, START_Y
  player.angle = START_ANGLE
  player.walk_phase = 0
  player.health = 100
  player.dead = false
  player.hurt_timer = 0
  fire_timer = 0
  hit_marker_timer = 0
  gp_prev_trigger = false
  kills = 0
  spawn_enemies()
  for i = 1, #DOORS do
    local door = DOORS[i]
    door.openness = 0
    door.target = 0
  end
  show_help = false
  save_position()
end

local function toggle_minimap()
  show_minimap = not show_minimap
  setting("3d.minimap", show_minimap)
  if minimap_item then menu.set_checked(minimap_item, show_minimap) end
end

local function toggle_fog()
  show_fog = not show_fog
  setting("3d.fog", show_fog)
  if fog_item then menu.set_checked(fog_item, show_fog) end
end

local function toggle_floor()
  show_floor = not show_floor
  setting("3d.floor", show_floor)
  if floor_item then menu.set_checked(floor_item, show_floor) end
end

local function handle_global_keys()
  if keydown("m") or gpdown("select") then toggle_minimap() end
  if keydown("h") or gpdown("ybutton") then show_help = not show_help end
  if keydown("r") or gpdown("start") then restart_level() end
end

local function update_doors(dt)
  for i = 1, #DOORS do
    local door = DOORS[i]
    local cx, cy = door.tx - 0.5, door.ty - 0.5
    local dx, dy = cx - player.x, cy - player.y
    local dist = math.sqrt(dx * dx + dy * dy)
    local want = door.target
    if dist < DOOR_OPEN_DIST then
      want = 1
    elseif dist > DOOR_CLOSE_DIST then
      want = 0
    end
    if want == 0 then
      -- Keep a door from closing on an enemy standing in the doorway.
      for j = 1, #ENEMIES do
        local enemy = ENEMIES[j]
        if enemy.alive
          and math.abs(enemy.x - cx) < 0.65
          and math.abs(enemy.y - cy) < 0.65 then
          want = 1
          break
        end
      end
    end
    if want == 1 and door.target == 0 and door.openness == 0 then
      pcall(playnote, "A1", 0.07)
    end
    door.target = want
    if door.openness < want then
      door.openness = math.min(want, door.openness + DOOR_SPEED * dt)
    elseif door.openness > want then
      door.openness = math.max(want, door.openness - DOOR_SPEED * dt)
    end
  end
end

local function damage_player(amount)
  if player.dead then return end
  player.health = math.max(0, player.health - amount)
  player.hurt_timer = 0.30
  pcall(playnote, "G1", 0.06)
  if player.health == 0 then
    player.dead = true
    show_help = false
    pcall(playnote, "C1", 0.4)
  end
end

local function player_shoot()
  if player.dead then return end
  fire_timer = 6
  pcall(playnote, "C2", 0.05)

  local wall_dist = cast_ray(player.angle)
  local fx, fy = math.cos(player.angle), math.sin(player.angle)
  local rx, ry = -fy, fx
  local target, target_depth = nil, math.huge

  for i = 1, #ENEMIES do
    local enemy = ENEMIES[i]
    if enemy.alive then
      local dx, dy = enemy.x - player.x, enemy.y - player.y
      local depth = dx * fx + dy * fy
      if depth > 0.35 and depth < wall_dist + 0.25 and depth < target_depth then
        local lateral = dx * rx + dy * ry
        if math.abs(lateral) <= enemy.width * 0.5 then
          target = enemy
          target_depth = depth
        end
      end
    end
  end

  if target then
    target.health = target.health - 1
    target.hit_timer = 0.18
    hit_marker_timer = 0.14
    if target.health <= 0 then
      target.alive = false
      target.corpse = true
      target.width = 0.85
      target.height = 0.30
      kills = kills + 1
      pcall(playnote, "E2", 0.12)
    end
  end
end

local function update_enemies(dt)
  for i = 1, #ENEMIES do
    local enemy = ENEMIES[i]
    if enemy.alive then
      if enemy.flash_timer > 0 then
        enemy.flash_timer = math.max(0, enemy.flash_timer - dt)
      end
      if enemy.hit_timer > 0 then
        enemy.hit_timer = math.max(0, enemy.hit_timer - dt)
      end
      enemy.attack_cooldown = math.max(0, enemy.attack_cooldown - dt)

      local dx, dy = player.x - enemy.x, player.y - enemy.y
      local dist = math.sqrt(dx * dx + dy * dy)
      local los = line_of_sight(enemy.x, enemy.y, player.x, player.y)
      if los then enemy.alerted = true end

      if enemy.alerted and los and dist > ENEMY_STOP_DIST then
        local step = ENEMY_SPEED * dt
        local nx = enemy.x + dx / dist * step
        local ny = enemy.y + dy / dist * step
        if can_enemy_move(enemy, nx, enemy.y) then enemy.x = nx end
        if can_enemy_move(enemy, enemy.x, ny) then enemy.y = ny end
        enemy.walk_phase = enemy.walk_phase + dt * 9.0
      end

      if los and dist < ENEMY_RANGE and enemy.attack_cooldown <= 0 then
        enemy.attack_cooldown = ENEMY_ATTACK_COOLDOWN
        enemy.flash_timer = 0.13
        local chance = math.max(0.35, 1.0 - dist / 10.0)
        if math.random() < chance then
          damage_player(ENEMY_DAMAGE)
        end
      end
    end
  end
end

local function update(dt)
  if player.dead then return end

  fire_timer = math.max(0, fire_timer - 1)
  hit_marker_timer = math.max(0, hit_marker_timer - dt)
  player.hurt_timer = math.max(0, player.hurt_timer - dt)

  local trigger = math.max(gpaxis("rt"), gpaxis("lt")) > 0.5
  if keydown("space")
    or gpdown("abutton") or gpdown("bbutton")
    or gpdown("lt") or gpdown("lt2") or gpdown("rt") or gpdown("rt2")
    or (trigger and not gp_prev_trigger) then
    player_shoot()
  end
  gp_prev_trigger = trigger

  local run = key("shift") or gp("lthumb")
  local speed = run and RUN_SPEED or MOVE_SPEED

  local turn = 0
  if key("left") or key("q") or gp("left") then turn = turn - ROT_SPEED * dt end
  if key("right") or key("e") or gp("right") then turn = turn + ROT_SPEED * dt end
  if gpconnected() then
    local stick_turn = stick_value("rightx")
    if stick_turn ~= 0 then turn = turn + stick_turn * ROT_SPEED * dt end
  end
  player.angle = normalize_angle(player.angle + turn)

  local fx, fy = math.cos(player.angle), math.sin(player.angle)
  local rx, ry = -fy, fx
  local forward = 0
  local strafe = 0
  if key("up") or key("w") or gp("up") then forward = forward + 1 end
  if key("down") or key("s") or gp("down") then forward = forward - 1 end
  if key("a") then strafe = strafe - 1 end
  if key("d") then strafe = strafe + 1 end

  if gpconnected() then
    local stick_x = stick_value("leftx")
    local stick_y = stick_value("lefty")
    strafe = strafe + stick_x
    if stick_y ~= 0 then
      forward = forward + (gp_invert_y and -stick_y or stick_y)
    end
  end
  if forward > 1 then forward = 1 elseif forward < -1 then forward = -1 end
  if strafe > 1 then strafe = 1 elseif strafe < -1 then strafe = -1 end

  local mx = fx * forward + rx * strafe
  local my = fy * forward + ry * strafe
  local length = math.sqrt(mx * mx + my * my)
  if length > 1 then
    mx = mx / length
    my = my / length
    length = 1
  end
  if length > 0 then
    mx = mx * speed * dt
    my = my * speed * dt
    if can_occupy(player.x + mx, player.y) then player.x = player.x + mx end
    if can_occupy(player.x, player.y + my) then player.y = player.y + my end
    player.walk_phase = player.walk_phase + dt * (run and 14 or 10)
  else
    player.walk_phase = player.walk_phase + dt * 1.5
  end

  -- Left-drag mouse look. Crayon has no pointer lock, so this only turns while
  -- the button is held and the cursor is still inside the window.
  local mouse_x = mouse()
  if last_mouse_x ~= nil and mousedown("left") then
    local dx = mouse_x - last_mouse_x
    if math.abs(dx) < 220 then
      player.angle = normalize_angle(player.angle + dx * 0.003)
    end
  end
  last_mouse_x = mouse_x

  update_doors(dt)
  update_enemies(dt)

  save_timer = save_timer + dt
  if save_timer >= 2.0 then
    save_timer = 0
    save_position()
  end
end

-- ─── Native menu ──────────────────────────────────────────────────────────
local view_menu = menu.add("View")
minimap_item = menu.item(view_menu, "Minimap (M)", {
  checked = show_minimap,
  on_click = function() toggle_minimap() end,
})
fog_item = menu.item(view_menu, "Distance fog", {
  checked = show_fog,
  on_click = function() toggle_fog() end,
})
floor_item = menu.item(view_menu, "Floor texture", {
  checked = show_floor,
  on_click = function() toggle_floor() end,
})
gp_invert_item = menu.item(view_menu, "Invert gamepad Y", {
  checked = gp_invert_y,
  on_click = function()
    gp_invert_y = not gp_invert_y
    setting("3d.gamepad_invert_y", gp_invert_y)
    if gp_invert_item then menu.set_checked(gp_invert_item, gp_invert_y) end
  end,
})
menu.separator(view_menu)
menu.item(view_menu, "Restart level (R)", {
  on_click = function() restart_level() end,
})

local help_menu = menu.add("Help")
menu.item(help_menu, "Controls (H)", {
  on_click = function() show_help = not show_help end,
})

-- ─── Main loop ────────────────────────────────────────────────────────────
while true do
  refresh_metrics()
  handle_global_keys()

  if not show_help then
    update(DT)
  end

  draw_background()
  draw_walls()
  draw_sprites()
  draw_damage()
  draw_minimap()
  if not player.dead then draw_gun() end
  draw_hud()
  draw_feedback()
  draw_help()
  draw_death()

  flip()
end
