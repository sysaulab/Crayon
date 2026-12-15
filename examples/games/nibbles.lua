-- version 1
-- nibbles.lua — Classic Nibbles with walls, levels, turn buffering, and a
-- smoothly animated snake. All on-screen text now uses the text.* API, and the
-- snake glides between grid squares instead of jumping tile by tile.

flipon(60)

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

-- ─── Text helpers (the modern text.* API) ───────────────────────────────
local function centered_text(y, str, size, color)
  local w = text.measure(str, { size = size })
  text.draw(str, math.floor((W - w) / 2), y, { size = size, color = color })
end

local function hud_text(x, y, str, size)
  text.draw(str, x, y, { size = size, color = "black" })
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
local frame = 0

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

-- Predict where each segment will be after the NEXT logical step, so the snake
-- can be drawn gliding toward it instead of snapping.
local function next_snake_positions()
  local head = snake[1]
  local next = { {x = head.x + dir.dx, y = head.y + dir.dy} }
  local limit = (pending_grow > 0) and #snake or (#snake - 1)
  for i = 1, limit do
    next[#next + 1] = {x = snake[i].x, y = snake[i].y}
  end
  return next
end

-- Convert an interpolated grid cell (may be fractional) to its pixel CENTER.
local function grid_center_px(rx, ry)
  local px, py = grid_to_px(rx, ry)
  return px + TILE / 2, py + TILE / 2
end

-- The interpolated center of every segment (head first) at progress `t`.
local function snake_spine(t)
  local next = next_snake_positions()
  local spine = {}
  for i = 1, #snake do
    local from = snake[i]
    local to = next[i] or from
    local rx = from.x + (to.x - from.x) * t
    local ry = from.y + (to.y - from.y) * t
    local cx, cy = grid_center_px(rx, ry)
    spine[#spine + 1] = {cx, cy}
  end
  return spine
end

-- Two little eyes on the leading edge of the head, looking in `dir`.
local function draw_head_eyes(cx, cy)
  local e = math.max(1, math.floor(TILE * 0.14))
  local off = math.max(2, math.floor(TILE * 0.24))
  local ex1, ey1, ex2, ey2
  if dir.dx ~= 0 then
    local ex = (dir.dx > 0) and (cx + off) or (cx - off)
    ex1, ey1, ex2, ey2 = ex, cy - off, ex, cy + off
  else
    local ey = (dir.dy > 0) and (cy + off) or (cy - off)
    ex1, ey1, ex2, ey2 = cx - off, ey, cx + off, ey
  end
  pen("black", 1)
  fullcircle(ex1, ey1, e)
  fullcircle(ex2, ey2, e)
end

local function draw_snake(t)
  local spine = snake_spine(t)
  local hw = TILE / 2

  -- Continuous body: flat sides between consecutive centers...
  pen("blue", 1)
  for i = 2, #spine do
    local x1, y1 = spine[i - 1][1], spine[i - 1][2]
    local x2, y2 = spine[i][1], spine[i][2]
    local dx, dy = x2 - x1, y2 - y1
    local len = math.sqrt(dx * dx + dy * dy)
    if len > 0.001 then
      local ux, uy = dx / len, dy / len
      local nx, ny = -uy, ux
      fullpolygon(
        x1 + nx * hw, y1 + ny * hw,
        x1 - nx * hw, y1 - ny * hw,
        x2 - nx * hw, y2 - ny * hw,
        x2 + nx * hw, y2 + ny * hw
      )
    end
  end

  -- ...and a rounded joint at every non-head center keeps corners connected.
  for i = 2, #spine do
    fullcircle(spine[i][1], spine[i][2], hw)
  end

  -- Head on top.
  pen("green", 1)
  fullcircle(spine[1][1], spine[1][2], hw + 1)
  draw_head_eyes(spine[1][1], spine[1][2])
end

local function draw_board(t)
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

  -- Numbered Nibbles target (pulses gently)
  if food then
    local fx, fy = grid_to_px(food.x, food.y)
    local inset = math.max(1, math.floor(TILE * 0.14 * (1 + 0.5 * math.sin(frame * 0.2))))
    pen("red", 1)
    fullrectangle(fx + inset, fy + inset, TILE - inset * 2, TILE - inset * 2)
    local label = tostring(food.val)
    local fs = math.max(8, math.floor(TILE * 0.6))
    local fw, fh = text.measure(label, { size = fs })
    text.draw(label, fx + (TILE - fw) / 2, fy + (TILE - fh) / 2, { size = fs, color = "white" })
  end

  draw_snake(t)
end

local function draw_hud()
  hud_text(16, 6, "SCORE " .. score, 22)
  centered_text(6, "LEVEL " .. level .. "  " .. targets_eaten .. "/" .. TARGETS_PER_LEVEL, 22, "black")
  local q_txt = "BUF " .. #turn_queue
  hud_text(W - 16 - text.measure(q_txt, { size = 22 }), 6, q_txt, 22)
end

-- ─── Main Loop ──────────────────────────────────────────────────────────
while true do
  frame = frame + 1

  local resized = refresh_grid()
  if resized and state ~= "title" then
    start_level(level)
  end

  clear()

  if state == "title" then
    centered_text(H * 0.22, "NIBBLES", 76, "black")
    centered_text(H * 0.42, "WASD OR ARROWS TO STEER", 20, "black")
    centered_text(H * 0.48, "FAST DOUBLE TAPS QUEUE PER SQUARE", 20, "black")
    centered_text(H * 0.54, "EAT TARGETS TO CLEAR LEVELS", 20, "black")
    centered_text(H * 0.68, "SPACE OR ENTER TO START", 30, "orange")

    if keydown("space") or keydown("enter") then
      start_new_game()
    end

  elseif state == "playing" then
    poll_direction_inputs()

    -- Advance the logical clock; step the snake when the threshold is reached.
    local frames = current_step_frames()
    step_timer = step_timer + 1
    if step_timer >= frames then
      step_timer = 0
      step_snake()
    end

    -- Progress 0..1 from the current cells toward the next step's cells.
    local t = math.min(1, step_timer / math.max(1, frames - 1))

    draw_board(t)
    draw_hud()

  elseif state == "level_clear" then
    draw_board(0)
    draw_hud()
    centered_text(H * 0.40, "LEVEL " .. level .. " CLEAR!", 44, "green")
    centered_text(H * 0.52, "GET READY...", 22, "black")

    clear_timer = clear_timer - 1
    if clear_timer <= 0 then
      start_level(level + 1)
    end

  elseif state == "gameover" then
    draw_board(1)
    draw_hud()
    centered_text(H * 0.34, "GAME OVER", 60, "red")
    centered_text(H * 0.48, "FINAL SCORE " .. score, 32, "black")
    centered_text(H * 0.62, "SPACE OR ENTER TO RETRY", 24, "orange")

    if keydown("space") or keydown("enter") then
      start_new_game()
    end
  end

  flip()
end
