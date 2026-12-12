-- nibbles.lua — Classic Nibbles with walls, levels & per-step turn buffering
-- Built for Crayon

flip_on(60)

-- ─── Tunables ───────────────────────────────────────────────────────────
local STEP_FRAMES_START = 7     -- frames per logical tile at level 1
local STEP_FRAMES_MIN   = 3     -- fastest tick rate
local MAX_QUEUE         = 3     -- buffered turns ahead
local TARGETS_PER_LEVEL = 5     -- digits eaten to clear a level

-- ─── Dynamic Grid Metrics ───────────────────────────────────────────────
local W, H, TILE, COLS, ROWS, TOP_HUD = 0, 0, 16, 40, 20, 32

local function refresh_grid()
  local nw = canvas.w()
  local nh = canvas.h()
  if nw ~= W or nh ~= H then
    W = nw
    H = nh
    TOP_HUD = math.max(28, math.floor(H * 0.08))
    local usable_h = math.max(80, H - TOP_HUD - 12)
    TILE = math.max(8, math.min(math.floor(W / 40), math.floor(usable_h / 20)))
    COLS = math.max(16, math.floor(W / TILE))
    ROWS = math.max(12, math.floor(usable_h / TILE))
    return true
  end
  return false
end

refresh_grid()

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
  ["L"]={0x10,0x10,0x10,0x10,0x10,0x10,0x1F},
  ["M"]={0x11,0x1B,0x15,0x15,0x11,0x11,0x11},
  ["N"]={0x11,0x11,0x19,0x15,0x13,0x11,0x11},
  ["O"]={0x0E,0x11,0x11,0x11,0x11,0x11,0x0E},
  ["P"]={0x1E,0x11,0x11,0x1E,0x10,0x10,0x10},
  ["R"]={0x1E,0x11,0x11,0x1E,0x14,0x12,0x11},
  ["S"]={0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E},
  ["T"]={0x1F,0x04,0x04,0x04,0x04,0x04,0x04},
  ["U"]={0x11,0x11,0x11,0x11,0x11,0x11,0x0E},
  ["V"]={0x11,0x11,0x11,0x11,0x11,0x0A,0x04},
  ["W"]={0x11,0x11,0x11,0x15,0x15,0x15,0x0A},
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
  ["!"]={0x04,0x04,0x04,0x04,0x04,0,0x04},
  ["?"]={0x0E,0x11,0x01,0x02,0x04,0,0x04},
}

local function draw_text(x, y, str, px, color)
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

local function text_width(str, px)
  px = px or 2
  return math.max(0, #str * 6 * px - px)
end

local function draw_centered(y, str, px, color)
  draw_text(W / 2 - text_width(str, px) / 2, y, str, px, color)
end

-- ─── Direction & Per-Step Turn Buffer ───────────────────────────────────
local DIRS = {
  up    = {dx =  0, dy = -1},
  down  = {dx =  0, dy =  1},
  left  = {dx = -1, dy =  0},
  right = {dx =  1, dy =  0},
}

local function is_opposite(a, b)
  return a.dx + b.dx == 0 and a.dy + b.dy == 0
end

local function is_same(a, b)
  return a.dx == b.dx and a.dy == b.dy
end

-- ─── Game State ─────────────────────────────────────────────────────────
local state = "title" -- title | playing | level_clear | gameover
local level = 1
local score = 0
local targets_eaten = 0
local step_timer = 0
local clear_timer = 0

local dir = {dx = 1, dy = 0}
local turn_queue = {} -- FIFO of planned direction deltas per logical step
local snake = {}      -- array of {x=, y=}, index 1 is head
local pending_grow = 0

local walls = {}      -- set keyed by "x,y" => true
local wall_list = {}  -- list of {x=, y=} for fast rendering
local food = nil      -- {x=, y=, val=}

local function key_xy(x, y)
  return x .. "," .. y
end

local function add_wall_tile(x, y)
  if x < 1 or x > COLS or y < 1 or y > ROWS then return end
  local k = key_xy(x, y)
  if not walls[k] then
    walls[k] = true
    wall_list[#wall_list + 1] = {x = x, y = y}
  end
end

local function add_h_wall(x0, x1, y)
  for x = x0, x1 do add_wall_tile(x, y) end
end

local function add_v_wall(x, y0, y1)
  for y = y0, y1 do add_wall_tile(x, y) end
end

-- ─── Level Layouts ──────────────────────────────────────────────────────
local function build_level_walls(lvl)
  walls = {}
  wall_list = {}

  -- Perimeter boundary walls
  add_h_wall(1, COLS, 1)
  add_h_wall(1, COLS, ROWS)
  add_v_wall(1, 1, ROWS)
  add_v_wall(COLS, 1, ROWS)

  local mid_x = math.floor(COLS / 2)
  local mid_y = math.floor(ROWS / 2)
  local q1_x  = math.max(4, math.floor(COLS / 4))
  local q3_x  = math.min(COLS - 3, math.floor(3 * COLS / 4))
  local q1_y  = math.max(3, math.floor(ROWS / 4))
  local q3_y  = math.min(ROWS - 2, math.floor(3 * ROWS / 4))

  local pattern = ((lvl - 1) % 4) + 1
  if pattern == 1 then
    -- Level 1: clean outer arena (spacious for testing fast turns)
  elseif pattern == 2 then
    -- Level 2: twin horizontal bars with center & side gaps
    add_h_wall(q1_x, mid_x - 3, q1_y)
    add_h_wall(mid_x + 3, q3_x, q1_y)
    add_h_wall(q1_x, mid_x - 3, q3_y)
    add_h_wall(mid_x + 3, q3_x, q3_y)
  elseif pattern == 3 then
    -- Level 3: cross / four-quadrant pillars
    add_v_wall(mid_x, 3, q1_y - 1)
    add_v_wall(mid_x, q3_y + 1, ROWS - 2)
    add_h_wall(3, q1_x - 1, mid_y)
    add_h_wall(q3_x + 1, COLS - 2, mid_y)
  else
    -- Level 4+: alternating vertical baffles
    add_v_wall(q1_x, 2, q3_y)
    add_v_wall(mid_x, q1_y, ROWS - 1)
    add_v_wall(q3_x, 2, q3_y)
  end
end

local function is_occupied(x, y)
  if walls[key_xy(x, y)] then return true end
  for _, seg in ipairs(snake) do
    if seg.x == x and seg.y == y then return true end
  end
  return false
end

local function spawn_food()
  local free = {}
  for y = 2, ROWS - 1 do
    for x = 2, COLS - 1 do
      if not is_occupied(x, y) then
        free[#free + 1] = {x = x, y = y}
      end
    end
  end
  if #free == 0 then
    food = nil
    return
  end
  local pick = free[math.random(#free)]
  local digit = ((targets_eaten) % 9) + 1
  food = {x = pick.x, y = pick.y, val = digit}
end

local function init_snake_for_level()
  dir = {dx = 1, dy = 0}
  turn_queue = {}
  pending_grow = 0

  local start_x = math.max(5, math.floor(COLS * 0.25))
  local start_y = math.floor(ROWS * 0.5)
  -- Pick a safe horizontal lane if center is blocked
  for offset = 0, 4 do
    local cy = start_y + offset
    if cy >= 2 and cy <= ROWS - 1
       and not walls[key_xy(start_x, cy)]
       and not walls[key_xy(start_x - 1, cy)]
       and not walls[key_xy(start_x - 2, cy)] then
      start_y = cy
      break
    end
  end

  snake = {
    {x = start_x,     y = start_y},
    {x = start_x - 1, y = start_y},
    {x = start_x - 2, y = start_y},
  }
end

local function start_level(lvl)
  level = lvl
  targets_eaten = 0
  step_timer = 0
  build_level_walls(level)
  init_snake_for_level()
  spawn_food()
  state = "playing"
end

local function start_new_game()
  score = 0
  start_level(1)
end

-- ─── Per-Square Input Buffering ─────────────────────────────────────────
local function enqueue_dir(candidate)
  if #turn_queue >= MAX_QUEUE then return end
  -- Validate against the last queued direction (or current heading if queue is empty)
  local reference_dir = (#turn_queue > 0) and turn_queue[#turn_queue] or dir
  if is_same(candidate, reference_dir) or is_opposite(candidate, reference_dir) then
    return
  end
  turn_queue[#turn_queue + 1] = {dx = candidate.dx, dy = candidate.dy}
end

local function poll_direction_inputs()
  if keydown("up")    or keydown("w") then enqueue_dir(DIRS.up)    end
  if keydown("down")  or keydown("s") then enqueue_dir(DIRS.down)  end
  if keydown("left")  or keydown("a") then enqueue_dir(DIRS.left)  end
  if keydown("right") or keydown("d") then enqueue_dir(DIRS.right) end
end

-- ─── Logical Grid Step ──────────────────────────────────────────────────
local function current_step_frames()
  return math.max(STEP_FRAMES_MIN, STEP_FRAMES_START - math.floor((level - 1) / 2))
end

local function step_snake()
  -- Consume at most ONE buffered turn per logical square moved
  if #turn_queue > 0 then
    local next_d = table.remove(turn_queue, 1)
    if not is_opposite(next_d, dir) then
      dir = next_d
    end
  end

  local head = snake[1]
  local nx = head.x + dir.dx
  local ny = head.y + dir.dy

  -- Wall collision
  if nx < 1 or nx > COLS or ny < 1 or ny > ROWS or walls[key_xy(nx, ny)] then
    state = "gameover"
    return
  end

  local ate_food = (food ~= nil and nx == food.x and ny == food.y)
  local will_grow = pending_grow > 0 or ate_food

  -- Self collision (ignore tail tip if it vacates this step)
  local check_limit = will_grow and #snake or (#snake - 1)
  for i = 1, check_limit do
    if snake[i].x == nx and snake[i].y == ny then
      state = "gameover"
      return
    end
  end

  -- Advance segments
  table.insert(snake, 1, {x = nx, y = ny})
  if pending_grow > 0 then
    pending_grow = pending_grow - 1
  elseif not ate_food then
    table.remove(snake)
  end

  if ate_food then
    local pts = food.val * level * 10
    score = score + pts
    pending_grow = pending_grow + food.val
    targets_eaten = targets_eaten + 1

    if targets_eaten >= TARGETS_PER_LEVEL then
      score = score + level * 100
      clear_timer = 55
      state = "level_clear"
    else
      spawn_food()
    end
  end
end

-- ─── Rendering ──────────────────────────────────────────────────────────
local function grid_to_px(gx, gy)
  local board_w = COLS * TILE
  local ox = math.floor((W - board_w) * 0.5)
  local oy = TOP_HUD + 4
  return ox + (gx - 1) * TILE, oy + (gy - 1) * TILE
end

local function draw_board()
  -- Subtle playfield backing
  local x0, y0 = grid_to_px(1, 1)
  pen("white", 1)
  fullrectangle(x0, y0, COLS * TILE, ROWS * TILE)

  -- Walls
  pen("purple", 1)
  for _, w in ipairs(wall_list) do
    local px, py = grid_to_px(w.x, w.y)
    fullrectangle(px, py, TILE, TILE)
  end

  -- Numbered Nibbles target
  if food then
    local fx, fy = grid_to_px(food.x, food.y)
    fullrectangle(fx + 1, fy + 1, TILE - 2, TILE - 2)
    local label = tostring(food.val)
    local fpx = math.max(1, math.floor((TILE - 2) / 7))
    local tw = text_width(label, fpx)
    local th = 7 * fpx
    draw_text(
      fx + math.floor((TILE - tw) * 0.5),
      fy + math.floor((TILE - th) * 0.5),
      label,
      fpx,
      "yellow"
    )
  end

  -- Snake body & head
  for i = #snake, 1, -1 do
    local seg = snake[i]
    local sx_px, sy_px = grid_to_px(seg.x, seg.y)
    local pad = (i == 1) and 1 or 2
    local col = (i == 1) and "green" or "blue"
    pen(col, 1)
    fullrectangle(sx_px + pad, sy_px + pad, TILE - pad * 2, TILE - pad * 2)
  end
end

local function draw_hud()
  draw_text(16, 8, "SCORE " .. score, 2, "black")
  draw_centered(8, "LEVEL " .. level .. "  " .. targets_eaten .. "/" .. TARGETS_PER_LEVEL, 2, "black")
  local q_txt = "BUF " .. #turn_queue
  draw_text(W - 16 - text_width(q_txt, 2), 8, q_txt, 2, "black")
end

-- ─── Main Loop ──────────────────────────────────────────────────────────
while true do
  local resized = refresh_grid()
  if resized and state ~= "title" then
    start_level(level)
  end

  clear()

  if state == "title" then
    draw_centered(H * 0.24, "NIBBLES", 4, "black")
    draw_centered(H * 0.40, "WASD OR ARROWS TO STEER", 2, "black")
    draw_centered(H * 0.48, "FAST DOUBLE TAPS QUEUE PER SQUARE", 2, "black")
    draw_centered(H * 0.56, "EAT TARGETS TO CLEAR LEVELS", 2, "black")
    draw_centered(H * 0.70, "SPACE OR ENTER TO START", 3, "orange")

    if keydown("space") or keydown("enter") then
      start_new_game()
    end

  elseif state == "playing" then
    poll_direction_inputs()

    step_timer = step_timer + 1
    if step_timer >= current_step_frames() then
      step_timer = 0
      step_snake()
    end

    draw_board()
    draw_hud()

  elseif state == "level_clear" then
    draw_board()
    draw_hud()
    draw_centered(H * 0.42, "LEVEL " .. level .. " CLEAR!", 3, "green")
    draw_centered(H * 0.52, "GET READY...", 2, "black")

    clear_timer = clear_timer - 1
    if clear_timer <= 0 then
      start_level(level + 1)
    end

  elseif state == "gameover" then
    draw_board()
    draw_hud()
    draw_centered(H * 0.36, "GAME OVER", 4, "red")
    draw_centered(H * 0.50, "FINAL SCORE " .. score, 3, "black")
    draw_centered(H * 0.64, "SPACE OR ENTER TO RETRY", 2, "orange")

    if keydown("space") or keydown("enter") then
      start_new_game()
    end
  end

  flip()
end