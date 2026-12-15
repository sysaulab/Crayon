-- version 1
-- bomberman.lua — Crayon Blast: a grid-based bomb-'em-up
-- Arrows / WASD move, Space drops a bomb, P pauses, R restarts.
-- Blow up every foe to clear the area. Gamepad: D-pad + A/B.

flipon(60)

-- ─── Tunables ───────────────────────────────────────────────────────────
local COLS, ROWS       = 15, 13
local SPAWN_X, SPAWN_Y = 2, 2

local PLAYER_MOVE_TIME = 0.125  -- seconds to cross one tile
local ENEMY_MOVE_TIME  = 0.24   -- base seconds per enemy tile
local BOMB_FUSE        = 2.1
local FLAME_TIME       = 0.45
local INVULN_TIME      = 2.0

local START_LIVES      = 3
local START_FIRE       = 1
local START_BOMBS      = 1
local MAX_FIRE         = 8
local MAX_BOMBS        = 6

local BRICK_BASE       = 0.52
local BRICK_PER_LEVEL  = 0.04
local BRICK_MAX        = 0.72

math.randomseed(os.time())

-- ─── Layout Metrics ─────────────────────────────────────────────────────
local W, H                 = 0, 0
local TILE, BOARD_W, BOARD_H = 16, 0, 0
local OX, OY, HUD_H, FONT_PX = 0, 0, 40, 2

local function refresh_metrics()
  local nw, nh = canvas.w(), canvas.h()
  if nw == W and nh == H then return false end
  W, H = nw, nh
  HUD_H = math.max(40, math.floor(H * 0.065))
  local margin = math.max(8, math.floor(H * 0.012))
  local avail_w = math.max(1, W - margin * 2)
  local avail_h = math.max(1, H - HUD_H - margin)
  TILE = math.max(10, math.floor(math.min(avail_w / COLS, avail_h / ROWS)))
  BOARD_W = COLS * TILE
  BOARD_H = ROWS * TILE
  OX = math.floor((W - BOARD_W) * 0.5)
  OY = HUD_H + math.floor((H - HUD_H - BOARD_H) * 0.5)
  FONT_PX = math.max(2, math.floor(TILE / 18))
  return true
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
          fullrectangle(x + (col - 1) * px, y + (row - 1) * px, px, px)
        end
      end
    end
    x = x + 6 * px
  end
end

local function text_centered(y, str, px, color)
  text(math.floor(W * 0.5 - text_w(str, px) * 0.5), y, str, px, color)
end

local function text_right(x_right, y, str, px, color)
  text(x_right - text_w(str, px), y, str, px, color)
end

-- ─── Small Helpers ──────────────────────────────────────────────────────
local function clamp(v, lo, hi)
  if v < lo then return lo elseif v > hi then return hi end
  return v
end

local function key_xy(x, y)
  return x .. "," .. y
end

local function in_bounds(x, y)
  return x >= 1 and x <= COLS and y >= 1 and y <= ROWS
end

-- Border plus the classic odd/odd pillars (1-based coordinates).
local function is_wall(x, y)
  if not in_bounds(x, y) then return true end
  if x == 1 or x == COLS or y == 1 or y == ROWS then return true end
  return (x % 2 == 1) and (y % 2 == 1)
end

local function tile_px(x, y)
  return OX + (x - 1) * TILE, OY + (y - 1) * TILE
end

-- Positions are in tile units with integer values at tile centres.
local function center_px(fx, fy)
  return OX + (fx - 0.5) * TILE, OY + (fy - 0.5) * TILE
end

local function ent_tile(e)
  return math.floor(e.fx + 0.5), math.floor(e.fy + 0.5)
end

local function beep(note, dur)
  pcall(playnote, note, dur)
end

local function filled_disc(cx, cy, r, color)
  if r <= 0 then return end
  pen(color, 1)
  local steps = math.max(4, math.floor(r * 1.5))
  local sh = (2 * r) / steps
  for i = 0, steps - 1 do
    local y = cy - r + i * sh
    local dy = y + sh * 0.5 - cy
    local half = math.sqrt(math.max(0, r * r - dy * dy))
    if half > 0.5 then
      fullrectangle(math.floor(cx - half), math.floor(y), math.ceil(half * 2), math.ceil(sh) + 1)
    end
  end
end

local function filled_top_half(cx, cy, r, color)
  if r <= 0 then return end
  pen(color, 1)
  local steps = math.max(4, math.floor(r * 1.5))
  local sh = r / steps
  for i = 0, steps - 1 do
    local y = cy - r + i * sh
    local dy = y + sh * 0.5 - cy
    local half = math.sqrt(math.max(0, r * r - dy * dy))
    if half > 0.5 then
      fullrectangle(math.floor(cx - half), math.floor(y), math.ceil(half * 2), math.ceil(sh) + 1)
    end
  end
end

-- ─── Game State ─────────────────────────────────────────────────────────
local DIRS = {
  { dx = 1, dy = 0 }, { dx = -1, dy = 0 },
  { dx = 0, dy = 1 }, { dx = 0, dy = -1 },
}

local state = "title" -- title | playing | paused | levelclear | gameover
local clock = 0
local score = 0
local level = 1
local lives = START_LIVES
local levelclear_at = 0

local bricks = {}   -- key -> "brick" | "fire" | "bomb" (hidden contents)
local bombs = {}    -- list of {x, y, fuse, range, seed}
local flames = {}   -- list of {x, y, until, seed}
local pickups = {}  -- key -> {x, y, kind, t}
local enemies = {}  -- list of enemy records
local particles = {} -- list of particle records

local player = {
  tx = SPAWN_X, ty = SPAWN_Y,
  fx = SPAWN_X, fy = SPAWN_Y,
  from_x = SPAWN_X, from_y = SPAWN_Y,
  moving = false, move_t = 0,
  face_x = 1, face_y = 0,
  fire = START_FIRE, max_bombs = START_BOMBS,
  invuln = 0,
}

-- ─── Board Queries ──────────────────────────────────────────────────────
local function bomb_at(x, y)
  for _, b in ipairs(bombs) do
    if b.x == x and b.y == y then return b end
  end
  return nil
end

local function can_player_enter(x, y)
  if not in_bounds(x, y) or is_wall(x, y) then return false end
  if bricks[key_xy(x, y)] then return false end
  if bomb_at(x, y) then return false end
  return true
end

local function can_enemy_enter(x, y)
  return can_player_enter(x, y)
end

local function count_bombs()
  return #bombs
end

-- ─── Level Generation ───────────────────────────────────────────────────
local function clear_brick(x, y)
  bricks[key_xy(x, y)] = nil
end

local function generate_level()
  bricks, bombs, flames, pickups, particles = {}, {}, {}, {}, {}
  enemies = {}

  player.tx, player.ty = SPAWN_X, SPAWN_Y
  player.fx, player.fy = SPAWN_X, SPAWN_Y
  player.from_x, player.from_y = SPAWN_X, SPAWN_Y
  player.moving, player.move_t = false, 0
  player.face_x, player.face_y = 1, 0
  player.invuln = INVULN_TIME

  local density = math.min(BRICK_MAX, BRICK_BASE + (level - 1) * BRICK_PER_LEVEL)

  for y = 2, ROWS - 1 do
    for x = 2, COLS - 1 do
      if not is_wall(x, y) then
        local near_spawn = (x <= SPAWN_X + 2 and y <= SPAWN_Y + 2)
        if not near_spawn and math.random() < density then
          local k = key_xy(x, y)
          local r = math.random()
          if r < 0.10 then
            bricks[k] = "fire"
          elseif r < 0.18 then
            bricks[k] = "bomb"
          else
            bricks[k] = "brick"
          end
        end
      end
    end
  end

  -- Keep the spawn plus open.
  clear_brick(SPAWN_X, SPAWN_Y)
  clear_brick(SPAWN_X + 1, SPAWN_Y)
  clear_brick(SPAWN_X, SPAWN_Y + 1)
  clear_brick(SPAWN_X + 2, SPAWN_Y)
  clear_brick(SPAWN_X, SPAWN_Y + 2)

  -- Candidate enemy tiles: open floor away from the spawn.
  local candidates = {}
  for y = 2, ROWS - 1 do
    for x = 2, COLS - 1 do
      if not is_wall(x, y) then
        local d = math.abs(x - SPAWN_X) + math.abs(y - SPAWN_Y)
        if d >= 7 then
          candidates[#candidates + 1] = { x = x, y = y }
        end
      end
    end
  end
  for i = #candidates, 2, -1 do
    local j = math.random(i)
    candidates[i], candidates[j] = candidates[j], candidates[i]
  end

  local colors = { "crimson", "darkorchid", "chocolate", "seagreen", "mediumvioletred", "royalblue" }
  local n = math.min(2 + level, 6, #candidates)
  for i = 1, n do
    local c = candidates[i]
    clear_brick(c.x, c.y)
    for _, d in ipairs(DIRS) do
      clear_brick(c.x + d.dx, c.y + d.dy)
    end
    enemies[#enemies + 1] = {
      tx = c.x, ty = c.y,
      fx = c.x, fy = c.y,
      from_x = c.x, from_y = c.y,
      moving = false, move_t = 0,
      face_x = 1, face_y = 0,
      alive = true,
      color = colors[(i - 1) % #colors + 1],
      seed = i,
      speed = math.max(0.16, ENEMY_MOVE_TIME - (level - 1) * 0.01),
    }
  end
end

-- ─── Particles ──────────────────────────────────────────────────────────
local function spawn_burst(px, py, n, color, power, gravity)
  for _ = 1, n do
    local a = math.random() * math.pi * 2
    local s = power * (0.35 + math.random() * 0.8)
    local life = 0.35 + math.random() * 0.45
    particles[#particles + 1] = {
      x = px, y = py,
      vx = math.cos(a) * s,
      vy = math.sin(a) * s,
      life = life, max_life = life,
      size = math.max(2, math.floor(TILE * (0.06 + math.random() * 0.08))),
      color = color,
      gravity = gravity or 500,
    }
  end
end

local function update_particles(dt)
  for i = #particles, 1, -1 do
    local p = particles[i]
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(particles, i)
    else
      p.x = p.x + p.vx * dt
      p.y = p.y + p.vy * dt
      p.vy = p.vy + p.gravity * dt
    end
  end
end

-- ─── Bombs & Flames ─────────────────────────────────────────────────────
local function destroy_brick(x, y)
  local k = key_xy(x, y)
  local kind = bricks[k]
  if not kind then return end
  bricks[k] = nil
  if kind == "fire" or kind == "bomb" then
    pickups[k] = { x = x, y = y, kind = kind, t = 0 }
  end
  score = score + 10
  local px, py = center_px(x, y)
  spawn_burst(px, py, 10, "chocolate", 190, 700)
  beep("E3", 0.05)
end

local function hurt_player()
  if state ~= "playing" or player.invuln > 0 then return end
  lives = lives - 1
  local px, py = center_px(player.fx, player.fy)
  spawn_burst(px, py, 22, "white", 220, 600)
  beep("A1", 0.35)
  if lives <= 0 then
    lives = 0
    state = "gameover"
    beep("C2", 0.6)
    return
  end
  player.tx, player.ty = SPAWN_X, SPAWN_Y
  player.fx, player.fy = SPAWN_X, SPAWN_Y
  player.from_x, player.from_y = SPAWN_X, SPAWN_Y
  player.moving, player.move_t = false, 0
  player.face_x, player.face_y = 1, 0
  player.invuln = INVULN_TIME
end

local function kill_enemy(e)
  if not e.alive then return end
  e.alive = false
  score = score + 100
  local px, py = center_px(e.fx, e.fy)
  spawn_burst(px, py, 26, e.color, 240, 700)
  beep("G3", 0.12)
end

local function flame_damage_at(x, y)
  for _, e in ipairs(enemies) do
    if e.alive then
      local ex, ey = ent_tile(e)
      if ex == x and ey == y then kill_enemy(e) end
    end
  end
  local px, py = ent_tile(player)
  if px == x and py == y then hurt_player() end
end

local function explode(b)
  local cells = { { x = b.x, y = b.y } }

  for _, d in ipairs(DIRS) do
    for step = 1, b.range do
      local x = b.x + d.dx * step
      local y = b.y + d.dy * step
      if is_wall(x, y) then break end
      cells[#cells + 1] = { x = x, y = y }
      if bricks[key_xy(x, y)] then
        destroy_brick(x, y)
        break
      end
      local other = bomb_at(x, y)
      if other then other.fuse = 0 end
    end
  end

  for _, c in ipairs(cells) do
    flames[#flames + 1] = {
      x = c.x, y = c.y,
      until_ = clock + FLAME_TIME,
      seed = math.random() * 100,
    }
    local px, py = center_px(c.x, c.y)
    spawn_burst(px, py, 4, "orange", 130, 300)
    flame_damage_at(c.x, c.y)
  end
  beep("C2", 0.28)
end

local function place_bomb()
  if count_bombs() >= player.max_bombs then return end
  local x = math.floor(player.fx + 0.5)
  local y = math.floor(player.fy + 0.5)
  if bomb_at(x, y) then return end
  bombs[#bombs + 1] = {
    x = x, y = y,
    fuse = BOMB_FUSE,
    range = player.fire,
    seed = math.random() * 100,
  }
  beep("A2", 0.07)
end

local function update_bombs(dt)
  local i = 1
  while i <= #bombs do
    local b = bombs[i]
    b.fuse = b.fuse - dt
    if b.fuse <= 0 then
      table.remove(bombs, i)
      explode(b)
    else
      i = i + 1
    end
  end
end

local function update_flames()
  local i = 1
  while i <= #flames do
    local f = flames[i]
    if clock >= f.until_ then
      table.remove(flames, i)
    else
      flame_damage_at(f.x, f.y)
      i = i + 1
    end
  end
end

-- ─── Player & Enemies ───────────────────────────────────────────────────
local function held_dir()
  if key("left") or key("a") or gp("left") then return -1, 0 end
  if key("right") or key("d") or gp("right") then return 1, 0 end
  if key("up") or key("w") or gp("up") then return 0, -1 end
  if key("down") or key("s") or gp("down") then return 0, 1 end
  return nil
end

local function update_player(dt)
  if player.invuln > 0 then
    player.invuln = math.max(0, player.invuln - dt)
  end

  if player.moving then
    player.move_t = player.move_t + dt / PLAYER_MOVE_TIME
    if player.move_t >= 1 then
      player.move_t = 1
      player.moving = false
      player.fx, player.fy = player.tx, player.ty
      player.from_x, player.from_y = player.tx, player.ty
    else
      player.fx = player.from_x + (player.tx - player.from_x) * player.move_t
      player.fy = player.from_y + (player.ty - player.from_y) * player.move_t
    end
  end

  local dx, dy = held_dir()
  if dx then
    player.face_x, player.face_y = dx, dy
  end
  if not player.moving and dx then
    local nx, ny = player.tx + dx, player.ty + dy
    if can_player_enter(nx, ny) then
      player.from_x, player.from_y = player.tx, player.ty
      player.tx, player.ty = nx, ny
      player.move_t = 0
      player.moving = true
    end
  end
end

local function update_enemies(dt)
  for _, e in ipairs(enemies) do
    if e.alive then
      if e.moving then
        e.move_t = e.move_t + dt / e.speed
        if e.move_t >= 1 then
          e.move_t = 1
          e.moving = false
          e.fx, e.fy = e.tx, e.ty
          e.from_x, e.from_y = e.tx, e.ty
        else
          e.fx = e.from_x + (e.tx - e.from_x) * e.move_t
          e.fy = e.from_y + (e.ty - e.from_y) * e.move_t
        end
      end

      if not e.moving then
        local valid = {}
        for _, d in ipairs(DIRS) do
          if can_enemy_enter(e.tx + d.dx, e.ty + d.dy) then
            valid[#valid + 1] = d
          end
        end

        -- Prefer not to double back when another route exists.
        local choices = {}
        for _, d in ipairs(valid) do
          if not (d.dx == -e.face_x and d.dy == -e.face_y) then
            choices[#choices + 1] = d
          end
        end
        if #choices == 0 then choices = valid end

        if #choices > 0 then
          local straight
          for _, d in ipairs(choices) do
            if d.dx == e.face_x and d.dy == e.face_y then straight = d end
          end
          local pick
          if straight and math.random() < 0.65 then
            pick = straight
          else
            pick = choices[math.random(#choices)]
          end
          e.from_x, e.from_y = e.tx, e.ty
          e.tx, e.ty = e.tx + pick.dx, e.ty + pick.dy
          e.face_x, e.face_y = pick.dx, pick.dy
          e.move_t = 0
          e.moving = true
        end
      end

      local dx, dy = e.fx - player.fx, e.fy - player.fy
      if dx * dx + dy * dy < 0.36 then
        hurt_player()
      end
    end
  end
end

local function update_pickups(dt)
  local tx, ty = ent_tile(player)
  for k, p in pairs(pickups) do
    p.t = p.t + dt
    if p.x == tx and p.y == ty then
      if p.kind == "fire" then
        player.fire = math.min(MAX_FIRE, player.fire + 1)
        score = score + 50
        beep("C5", 0.12)
      elseif p.kind == "bomb" then
        player.max_bombs = math.min(MAX_BOMBS, player.max_bombs + 1)
        score = score + 50
        beep("E5", 0.12)
      end
      local px, py = center_px(p.x, p.y)
      spawn_burst(px, py, 16, "gold", 160, 200)
      pickups[k] = nil
    end
  end
end

local function alive_enemies()
  local n = 0
  for _, e in ipairs(enemies) do
    if e.alive then n = n + 1 end
  end
  return n
end

local function check_win()
  if state == "playing" and alive_enemies() == 0 then
    state = "levelclear"
    levelclear_at = clock + 2.4
    score = score + 250
    beep("C5", 0.18)
  end
end

local function update(dt)
  if keydown("p") then
    state = "paused"
    return
  end
  if keydown("r") then
    return "restart"
  end
  if keydown("space") or gpdown("abutton") or gpdown("bbutton") then
    place_bomb()
  end

  update_player(dt)
  update_enemies(dt)
  update_bombs(dt)
  update_flames()
  update_pickups(dt)
  update_particles(dt)
  check_win()
  return nil
end

-- ─── Sprites ────────────────────────────────────────────────────────────
local function draw_bomber(px, py, s, face_x, face_y)
  filled_disc(px, py + s * 0.92, s * 0.82, "gainsboro")

  pen("navy", 1)
  fullrectangle(math.floor(px - s * 0.55), math.floor(py + s * 0.55), math.ceil(s * 0.42), math.ceil(s * 0.32))
  fullrectangle(math.floor(px + s * 0.13), math.floor(py + s * 0.55), math.ceil(s * 0.42), math.ceil(s * 0.32))

  filled_disc(px, py, s * 1.06, "gray35")
  filled_disc(px, py, s * 0.94, "white")

  -- Helmet: top half plus a brim.
  filled_top_half(px, py, s * 0.96, "dodgerblue")
  pen("royalblue", 1)
  fullrectangle(math.floor(px - s * 0.98), math.floor(py - s * 0.06),
           math.ceil(s * 1.96), math.max(1, math.floor(s * 0.16)))
  filled_disc(px - s * 0.34, py - s * 0.48, s * 0.16, "lightskyblue")

  local ex = face_x * s * 0.10
  local ey = face_y * s * 0.06
  filled_disc(px - s * 0.30 + ex, py + s * 0.22 + ey, s * 0.11, "black")
  filled_disc(px + s * 0.30 + ex, py + s * 0.22 + ey, s * 0.11, "black")
  pen("black", 1)
  fullrectangle(math.floor(px - s * 0.16 + ex), math.floor(py + s * 0.52 + ey),
           math.max(2, math.floor(s * 0.32)), math.max(1, math.floor(s * 0.06)))
end

local function draw_foe_sprite(px, py, s, color, seed, look_x, look_y)
  local wob = math.sin(clock * 7 + seed) * s * 0.07
  filled_disc(px, py + s * 0.95, s * 0.8, "gainsboro")

  filled_disc(px, py + wob, s * 1.06, "gray20")
  filled_disc(px, py - s * 0.04 + wob, s * 0.92, color)

  -- Antennae.
  pen("gray20", 1)
  local ah = math.max(2, math.floor(s * 0.45))
  fullrectangle(math.floor(px - s * 0.55), math.floor(py - s * 1.05 + wob), 2, ah)
  fullrectangle(math.floor(px + s * 0.5), math.floor(py - s * 1.05 + wob), 2, ah)
  filled_disc(px - s * 0.52, py - s * 1.08 + wob, s * 0.12, "gold")
  filled_disc(px + s * 0.53, py - s * 1.08 + wob, s * 0.12, "gold")

  -- Eyes look toward the player (or straight ahead on the title screen).
  local lx = clamp(look_x, -1, 1) * s * 0.10
  local ly = clamp(look_y, -1, 1) * s * 0.08
  filled_disc(px - s * 0.28 + lx, py - s * 0.02 + ly + wob, s * 0.20, "white")
  filled_disc(px + s * 0.28 + lx, py - s * 0.02 + ly + wob, s * 0.20, "white")
  filled_disc(px - s * 0.28 + lx * 1.4, py - s * 0.02 + ly * 1.4 + wob, s * 0.10, "black")
  filled_disc(px + s * 0.28 + lx * 1.4, py - s * 0.02 + ly * 1.4 + wob, s * 0.10, "black")
  pen("black", 1)
  fullrectangle(math.floor(px - s * 0.22), math.floor(py + s * 0.45 + wob),
           math.max(2, math.floor(s * 0.44)), math.max(1, math.floor(s * 0.07)))
end

local function draw_foe(e)
  local px, py = center_px(e.fx, e.fy)
  draw_foe_sprite(px, py, TILE * 0.30, e.color, e.seed,
                  player.fx - e.fx, player.fy - e.fy)
end

local function draw_bomb_sprite(px, py, s, pulse, urgent)
  local r = s * (0.94 + 0.06 * math.sin(pulse))
  filled_disc(px, py + s * 0.8, s * 0.75, "gainsboro")
  local body = urgent and (math.floor(clock * 14) % 2 == 0) and "red" or "black"
  filled_disc(px, py, r * 1.04, "gray25")
  filled_disc(px, py, r, body)
  filled_disc(px - r * 0.34, py - r * 0.38, r * 0.18, "gray60")

  pen("gray30", 1)
  local fx = px + r * 0.25
  local fy = py - r * 1.02
  fullrectangle(math.floor(fx), math.floor(fy), math.max(2, math.floor(s * 0.10)), math.max(3, math.floor(s * 0.30)))
  fullrectangle(math.floor(fx + s * 0.08), math.floor(fy - s * 0.16), math.max(2, math.floor(s * 0.22)), math.max(2, math.floor(s * 0.08)))

  local sparkle = 0.10 + 0.04 * math.abs(math.sin(clock * 18 + pulse))
  filled_disc(fx + s * 0.18, fy - s * 0.18, s * sparkle, "orange")
  filled_disc(fx + s * 0.18, fy - s * 0.18, s * sparkle * 0.55, "yellow")
end

local function draw_flame_cell(f)
  local cx, cy = center_px(f.x, f.y)
  -- No tile-sized backing rectangle: the blast is made of glowing discs only,
  -- so it reads as fire rather than a square object behind the flames.
  local flick = 0.54 + 0.04 * math.sin(clock * 22 + f.seed)
  filled_disc(cx, cy, TILE * flick, "orangered")
  filled_disc(cx, cy, TILE * flick * 0.78, "darkorange")
  filled_disc(cx, cy, TILE * flick * 0.55, "orange")
  filled_disc(cx, cy, TILE * flick * 0.34, "gold")
  filled_disc(cx, cy, TILE * flick * 0.16, "lightyellow")
end

local function draw_pickup(p)
  local px, py = center_px(p.x, p.y)
  local s = TILE * (0.26 + 0.02 * math.sin(p.t * 6))
  filled_disc(px, py + s * 0.8, s * 0.65, "gainsboro")
  filled_disc(px, py, s * 1.20, "gray30")
  filled_disc(px, py, s * 1.05, "floralwhite")
  if p.kind == "fire" then
    filled_disc(px, py + s * 0.25, s * 0.62, "orangered")
    filled_disc(px, py + s * 0.18, s * 0.44, "orange")
    filled_disc(px, py + s * 0.10, s * 0.26, "gold")
    filled_disc(px, py - s * 0.02, s * 0.11, "lightyellow")
  else
    filled_disc(px, py, s * 0.68, "black")
    filled_disc(px - s * 0.20, py - s * 0.22, s * 0.15, "gray55")
    pen("white", 1)
    fullrectangle(math.floor(px - s * 0.08), math.floor(py + s * 0.18),
             math.max(2, math.floor(s * 0.16)), math.max(2, math.floor(s * 0.34)))
    fullrectangle(math.floor(px - s * 0.25), math.floor(py + s * 0.30),
             math.max(2, math.floor(s * 0.50)), math.max(2, math.floor(s * 0.10)))
  end
end

-- ─── Board Rendering ────────────────────────────────────────────────────
local function draw_floor(px, py, x, y)
  pen(((x + y) % 2 == 0) and "floralwhite" or "linen", 1)
  fullrectangle(px, py, TILE, TILE)
end

local function draw_wall(px, py)
  pen("darkslateblue", 1)
  fullrectangle(px, py, TILE, TILE)
  pen("slateblue", 1)
  fullrectangle(px + 2, py + 2, TILE - 4, TILE - 4)
  local lip = math.max(2, math.floor(TILE * 0.10))
  pen("mediumslateblue", 1)
  fullrectangle(px + 2, py + 2, TILE - 4, lip)
  fullrectangle(px + 2, py + 2, lip, TILE - 4)
  pen("navy", 1)
  fullrectangle(px + 2, py + TILE - 2 - lip, TILE - 4, lip)
  fullrectangle(px + TILE - 2 - lip, py + 2, lip, TILE - 4)
  filled_disc(px + TILE * 0.5, py + TILE * 0.5, TILE * 0.11, "lightslateblue")
  filled_disc(px + TILE * 0.5, py + TILE * 0.5, TILE * 0.07, "navy")
end

local function draw_brick(px, py)
  pen("saddlebrown", 1)
  fullrectangle(px + 1, py + 1, TILE - 2, TILE - 2)
  pen("chocolate", 1)
  fullrectangle(px + 2, py + 2, TILE - 4, TILE - 4)

  local rows = 3
  local rh = math.max(3, math.floor((TILE - 4) / rows))
  for r = 0, rows - 1 do
    local yy = py + 2 + r * rh
    pen("peru", 1)
    fullrectangle(px + 2, yy, TILE - 4, math.max(1, math.floor(rh * 0.18)))
    pen("saddlebrown", 1)
    fullrectangle(px + 2, yy + rh - 1, TILE - 4, 1)
    local joint = math.floor((TILE - 4) * ((r % 2 == 0) and 0.50 or 0.28))
    fullrectangle(px + 2 + joint, yy, 1, math.max(1, rh - 1))
  end
end

local function draw_board()
  pen("saddlebrown", 1)
  fullrectangle(OX - 5, OY - 5, BOARD_W + 10, BOARD_H + 10)
  pen("black", 1)
  fullrectangle(OX - 2, OY - 2, BOARD_W + 4, BOARD_H + 4)

  for y = 1, ROWS do
    for x = 1, COLS do
      local px, py = tile_px(x, y)
      if is_wall(x, y) then
        draw_wall(px, py)
      else
        draw_floor(px, py, x, y)
        local k = key_xy(x, y)
        if bricks[k] then
          draw_brick(px, py)
        end
      end
    end
  end
end

local function draw_entities()
  for _, p in pairs(pickups) do
    draw_pickup(p)
  end

  for _, b in ipairs(bombs) do
    local px, py = center_px(b.x, b.y)
    draw_bomb_sprite(px, py, TILE * 0.30, b.seed + clock * 8, b.fuse < 0.55)
  end

  for _, e in ipairs(enemies) do
    if e.alive then draw_foe(e) end
  end

  local px, py = center_px(player.fx, player.fy)
  if player.invuln > 0 then
    local halo = TILE * 0.30 * (1.22 + 0.10 * math.sin(clock * 12))
    filled_disc(px, py, halo, "lightskyblue")
  end
  draw_bomber(px, py, TILE * 0.30, player.face_x, player.face_y)

  for _, f in ipairs(flames) do
    draw_flame_cell(f)
  end

  for _, p in ipairs(particles) do
    local a = p.life / p.max_life
    local s = math.max(1, math.floor(p.size * a))
    pen(p.color, 1)
    fullrectangle(math.floor(p.x - s * 0.5), math.floor(p.y - s * 0.5), s, s)
  end
end

-- ─── HUD & Overlays ─────────────────────────────────────────────────────
local function draw_hud()
  pen("floralwhite", 1)
  fullrectangle(0, 0, W, HUD_H)
  pen("tan", 1)
  fullrectangle(0, HUD_H - 3, W, 3)

  local hp = math.max(2, math.floor(HUD_H / 18))
  local row1 = math.floor(HUD_H * 0.10)
  local row2 = row1 + 7 * hp + hp * 2
  local pad = math.max(12, math.floor(W * 0.012))

  text(pad, row1, "LIVES " .. lives, hp, "firebrick")
  text_centered(row1, "AREA " .. level, hp, "darkslateblue")
  text_right(W - pad, row1, "FOES " .. alive_enemies(), hp, "darkgreen")

  local free_bombs = math.max(0, player.max_bombs - count_bombs())
  text(pad, row2, "BOMBS " .. free_bombs, hp, "black")
  text_centered(row2, "FIRE " .. player.fire, hp, "darkorange")
  text_right(W - pad, row2, "SCORE " .. score, hp, "black")
end

local function draw_panel(x, y, w, h)
  pen("gray20", 1)
  fullrectangle(x - 6, y - 6, w + 12, h + 12)
  pen("floralwhite", 1)
  fullrectangle(x, y, w, h)
  pen("orange", 1)
  fullrectangle(x, y, w, 6)
  pen("tan", 1)
  fullrectangle(x, y + h - 6, w, 6)
end

local function draw_overlay(title, subtitle, accent)
  local big_px = math.min(FONT_PX * 2, math.max(3, math.floor((W - 120) / (#title * 6))))
  local small_px = math.max(2, math.floor(FONT_PX * 0.9))
  local pw = math.max(text_w(title, big_px), text_w(subtitle, small_px)) + 90
  local ph = 7 * big_px + 7 * small_px + 74
  local px = math.floor((W - pw) * 0.5)
  local py = math.floor((H - ph) * 0.5)
  draw_panel(px, py, pw, ph)
  text(math.floor(W * 0.5 - text_w(title, big_px) * 0.5), py + 24, title, big_px, accent)
  text_centered(py + 24 + 7 * big_px + 22, subtitle, small_px, "gray25")
end

local function draw_decor_strip()
  local strip_y = math.floor(H * 0.90)
  local n = math.floor(W / TILE) + 1
  for i = 0, n do
    for r = 0, 2 do
      local px = i * TILE
      local py = strip_y + r * TILE
      if py < H then
        pen(((i + r) % 2 == 0) and "floralwhite" or "linen", 1)
        fullrectangle(px, py, TILE, math.min(TILE, H - py))
      end
    end
  end
  -- A few crayon bricks and pillars on the strip.
  for i = 1, 6 do
    local px = math.floor(W * 0.08 + (i - 1) * TILE * 1.35)
    local py = strip_y
    if px + TILE < W and py + TILE < H then
      if i % 3 == 0 then
        draw_wall(px, py)
      else
        draw_brick(px, py)
      end
    end
  end
end

local function draw_title()
  draw_decor_strip()

  local tp = math.max(6, math.floor(TILE / 7))
  local title_y = math.floor(H * 0.09)
  text_centered(title_y + math.floor(tp * 1.2), "BOMBERMAN", tp, "gray25")
  text_centered(title_y, "BOMBERMAN", tp, "orangered")
  text_centered(title_y + 7 * tp + tp * 2, "CRAYON BLAST", math.max(2, math.floor(tp * 0.55)), "saddlebrown")

  local bx, by = math.floor(W * 0.5), math.floor(H * 0.40)
  draw_bomb_sprite(bx, by, TILE * 0.78, clock * 3, false)
  draw_bomber(bx - TILE * 2.8, by + TILE * 0.55, TILE * 0.52, 1, 0)
  draw_foe_sprite(bx + TILE * 2.8, by + TILE * 0.55, TILE * 0.52, "crimson", 1, 0, 0)

  local ip = math.max(2, math.floor(TILE / 16))
  local iy = math.floor(H * 0.57)
  local step = 7 * ip + math.floor(ip * 1.8)
  text_centered(iy, "ARROWS OR WASD TO MOVE", ip, "black")
  text_centered(iy + step, "SPACE DROPS A BOMB", ip, "black")
  text_centered(iy + step * 2, "BLOW UP EVERY FOE", ip, "black")
  text_centered(iy + step * 3, "WATCH THE BLAST - IT HURTS!", ip, "firebrick")

  if math.floor(clock * 2) % 2 == 0 then
    text_centered(math.floor(H * 0.82), "PRESS SPACE TO START", math.max(3, math.floor(ip * 1.25)), "orangered")
  end
  local fp = math.max(1, math.floor(ip * 0.8))
  text_centered(H - 7 * fp - math.floor(H * 0.015), "P PAUSE   R RESTART", fp, "gray35")
end

local function render()
  clear()

  if state == "title" then
    draw_title()
    return
  end

  draw_board()
  draw_entities()
  draw_hud()

  if state == "paused" then
    draw_overlay("PAUSED", "PRESS P TO RESUME", "darkslateblue")
  elseif state == "levelclear" then
    draw_overlay("AREA CLEAR!", "SPACE FOR THE NEXT AREA", "darkgreen")
  elseif state == "gameover" then
    draw_overlay("GAME OVER", "SCORE " .. score .. "   SPACE TO RETRY", "firebrick")
  end
end

-- ─── Game Flow ──────────────────────────────────────────────────────────
local function new_game()
  lives = START_LIVES
  score = 0
  level = 1
  player.fire = START_FIRE
  player.max_bombs = START_BOMBS
  generate_level()
  state = "playing"
end

local function next_level()
  level = level + 1
  generate_level()
  state = "playing"
end

local function start_pressed()
  return keydown("space") or keydown("enter") or gpdown("abutton") or gpdown("start")
end

-- ─── Main Loop ──────────────────────────────────────────────────────────
local dt = 1.0 / 60.0
while true do
  refresh_metrics()
  clock = clock + dt

  if state == "title" then
    if start_pressed() then
      new_game()
    end
  elseif state == "playing" then
    local restart = update(dt)
    if restart == "restart" then
      new_game()
    end
  elseif state == "paused" then
    if keydown("r") then
      new_game()
    elseif keydown("p") or start_pressed() then
      state = "playing"
    end
  elseif state == "levelclear" then
    update_bombs(dt)
    update_flames()
    update_particles(dt)
    if clock >= levelclear_at or start_pressed() then
      next_level()
    end
  elseif state == "gameover" then
    update_bombs(dt)
    update_flames()
    update_particles(dt)
    if start_pressed() or keydown("r") then
      new_game()
    end
  end

  render()
  flip()
end
