-- Kid-Friendly LogoWriter Interpreter for Crayon (.lua)
-- Type commands in the bottom bar and press Enter.
-- Pen starts at the center of the drawing area, pen-down, facing up (0 deg).
-- Drag the console divider (or use Ctrl+Up / Ctrl+Down) to resize the console.
-- The divider shows a resize pointer; the console shows a text pointer.
-- Press Ctrl+Z to undo steps.

flipon(60)

local W, H = canvas.w(), canvas.h()
local MIN_CONSOLE_H = 78
local MAX_CONSOLE_H = math.floor(H * 0.65)
local console_h = 112
local draw_h = H - console_h
local center_x = W * 0.5
local center_y = draw_h * 0.5

local turtle = {
  x = center_x,
  y = center_y,
  heading = 0,       -- 0 = straight up (-Y), +90 = right (+X)
  pen_down = true,
  visible = true,
  color = "black",
  size = 2.5,
}

local strokes = {}     -- list of { x1, y1, x2, y2, color, size }
local input_text = ""
local status_msg = 'Try: loop 36 / move 10 / turn 10 / end (drag divider to resize)'
local history = {}
local hist_idx = 0
local undo_stack = {}
local transcript = {}  -- list of { text = "...", weight = 400 or 700, logged = bool }

local block_lines = nil
local dragging_divider = false
local pulse_time = 0

local letter_keys = {
  "a","b","c","d","e","f","g","h","i","j","k","l","m",
  "n","o","p","q","r","s","t","u","v","w","x","y","z",
  "0","1","2","3","4","5","6","7","8","9"
}

local key_repeat_timer = {}
local function key_pressed_or_held(k, dt)
  if keydown(k) then
    key_repeat_timer[k] = 0.35
    return true
  end
  if key(k) then
    local t = (key_repeat_timer[k] or 0.35) - dt
    if t <= 0 then
      key_repeat_timer[k] = 0.06
      return true
    end
    key_repeat_timer[k] = t
  else
    key_repeat_timer[k] = nil
  end
  return false
end

local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

local function update_console_geometry()
  console_h = clamp(console_h, MIN_CONSOLE_H, MAX_CONSOLE_H)
  draw_h = H - console_h
  center_x = W * 0.5
  center_y = draw_h * 0.5
end

local function log_line(txt, weight, is_cmd_log)
  table.insert(transcript, {
    text = txt,
    weight = weight or 400,
    logged = is_cmd_log and true or false,
  })
  if #transcript > 200 then
    table.remove(transcript, 1)
  end
end

local function trim_logged_entries(count)
  local removed = 0
  for i = #transcript, 1, -1 do
    if transcript[i].logged then
      table.remove(transcript, i)
      removed = removed + 1
      if removed >= count then
        break
      end
    end
  end
end

local function clone_turtle()
  return {
    x = turtle.x,
    y = turtle.y,
    heading = turtle.heading,
    pen_down = turtle.pen_down,
    visible = turtle.visible,
    color = turtle.color,
    size = turtle.size,
  }
end

local function clone_strokes()
  local copy = {}
  for i, s in ipairs(strokes) do
    copy[i] = {
      x1 = s.x1,
      y1 = s.y1,
      x2 = s.x2,
      y2 = s.y2,
      color = s.color,
      size = s.size,
    }
  end
  return copy
end

local function push_undo(log_count)
  table.insert(undo_stack, {
    turtle = clone_turtle(),
    strokes = clone_strokes(),
    status_msg = status_msg,
    log_count = log_count or 0,
  })
  if #undo_stack > 100 then
    table.remove(undo_stack, 1)
  end
end

local function undo_last()
  if block_lines then
    if #block_lines > 0 then
      table.remove(block_lines)
      trim_logged_entries(1)
      status_msg = "Removed last line inside loop (" .. #block_lines .. " left)."
    else
      block_lines = nil
      trim_logged_entries(1)
      status_msg = "Cancelled loop block."
    end
    return
  end

  local snap = table.remove(undo_stack)
  if not snap then
    status_msg = "Nothing left to undo."
    return
  end
  turtle = snap.turtle
  strokes = snap.strokes
  if snap.log_count and snap.log_count > 0 then
    trim_logged_entries(snap.log_count)
  end
  status_msg = "Undid last step (" .. snap.status_msg .. ")"
end

local function is_valid_color(col)
  if type(col) ~= "string" or col == "" then
    return false
  end
  local ok = pcall(function()
    pen(col, 1)
    line(-100, -100, -100, -100)
  end)
  return ok
end

local function move_forward(dist)
  local rad = math.rad(turtle.heading)
  local nx = turtle.x + math.sin(rad) * dist
  local ny = turtle.y - math.cos(rad) * dist
  if turtle.pen_down then
    table.insert(strokes, {
      x1 = turtle.x,
      y1 = turtle.y,
      x2 = nx,
      y2 = ny,
      color = turtle.color,
      size = turtle.size,
    })
  end
  turtle.x = nx
  turtle.y = ny
end

local function turn_deg(deg)
  turtle.heading = (turtle.heading + deg) % 360
end

local function reset_all()
  strokes = {}
  turtle.x = center_x
  turtle.y = center_y
  turtle.heading = 0
  turtle.pen_down = true
  turtle.visible = true
  turtle.color = "black"
  turtle.size = 2.5
  status_msg = "Fresh page! Pen down in the middle."
end

local function exec_single_line(raw)
  local line_str = raw:match("^%s*(.-)%s*$")
  if not line_str or line_str == "" then
    return true, nil
  end

  local low = line_str:lower()

  if low == "raise pen" or low == "pen up" or low == "penup" or low == "pu" or low == "up" then
    turtle.pen_down = false
    return true, "Pen raised (moving without drawing)."
  end

  if low == "lower pen" or low == "pen down" or low == "pendown" or low == "pd" or low == "down" then
    turtle.pen_down = true
    return true, "Pen lowered (ready to draw)."
  end

  if low == "showpen" or low == "show pen" or low == "show" or low == "sp" then
    turtle.visible = true
    return true, "Pen pointer shown."
  end

  if low == "hidepen" or low == "hide pen" or low == "hide" or low == "hp" then
    turtle.visible = false
    return true, "Pen pointer hidden."
  end

  if low == "home" then
    turtle.x = center_x
    turtle.y = center_y
    turtle.heading = 0
    return true, "Back in the middle facing up."
  end

  if low == "reset" or low == "clear" or low == "wipe" then
    reset_all()
    return true, "Fresh page! Pen down in the middle."
  end

  local quoted_col = line_str:match('^[Pp][Ee][Nn][Cc][Oo][Ll][Oo][Rr]%s+"(.-)"%s*$')
    or line_str:match("^[Pp][Ee][Nn][Cc][Oo][Ll][Oo][Rr]%s+'(.-)'%s*$")
  local raw_col = quoted_col or line_str:match("^[Pp][Ee][Nn][Cc][Oo][Ll][Oo][Rr]%s+(.+)$")
  if raw_col then
    raw_col = raw_col:match("^%s*(.-)%s*$")
    if is_valid_color(raw_col) then
      turtle.color = raw_col
      return true, string.format('Pen color set to "%s".', raw_col)
    else
      return false, string.format('Unknown color "%s". Try pencolor "red".', raw_col)
    end
  end

  local size_arg = low:match("^pensize%s+([+]?%d+%.?%d*)$")
  if size_arg then
    local sz = tonumber(size_arg)
    if sz and sz >= 0.5 and sz <= 48 then
      turtle.size = sz
      return true, string.format("Pen size set to %g.", sz)
    else
      return false, "Pen size should be 0.5 to 48 (example: pensize 6)."
    end
  end

  local verb, arg = low:match("^(%a+)%s+([+-]?%d+%.?%d*)$")
  local num = tonumber(arg)

  if verb and num then
    if verb == "advance" or verb == "fd" or verb == "forward" or verb == "move" or verb == "go" then
      move_forward(num)
      return true, string.format("Advanced %g.", num)
    elseif verb == "turn" or verb == "rt" or verb == "right" then
      turn_deg(num)
      return true, string.format("Turned %g deg.", num)
    elseif verb == "lt" or verb == "left" then
      turn_deg(-num)
      return true, string.format("Turned %g deg left.", num)
    end
  end

  return false, 'Unknown command "' .. line_str .. '".'
end

local function parse_loop_body(lines, start_idx)
  local body = {}
  local i = start_idx
  while i <= #lines do
    local trimmed = lines[i]:match("^%s*(.-)%s*$"):lower()
    if trimmed == "end" then
      return body, i
    end
    local nested_cnt = trimmed:match("^loop%s+(%d+)$") or trimmed:match("^repeat%s+(%d+)$")
    if nested_cnt then
      local n = tonumber(nested_cnt)
      if not n or n < 0 or n > 10000 then
        return nil, "Loop count must be a whole number from 0 to 10000."
      end
      local sub_body, next_i = parse_loop_body(lines, i + 1)
      if not sub_body then
        return nil, next_i
      end
      table.insert(body, { kind = "loop", count = math.floor(n), body = sub_body })
      i = next_i + 1
    else
      table.insert(body, { kind = "cmd", raw = lines[i] })
      i = i + 1
    end
  end
  return nil, "Missing 'end' to close loop."
end

local function compile_program(lines)
  local program = {}
  local i = 1
  while i <= #lines do
    local trimmed = lines[i]:match("^%s*(.-)%s*$"):lower()
    if trimmed == "end" then
      return nil, "Unexpected 'end' with no matching 'loop'."
    end
    local cnt_str = trimmed:match("^loop%s+(%d+)$") or trimmed:match("^repeat%s+(%d+)$")
    if cnt_str then
      local n = tonumber(cnt_str)
      if not n or n < 0 or n > 10000 then
        return nil, "Loop count must be a whole number from 0 to 10000."
      end
      local body, next_i = parse_loop_body(lines, i + 1)
      if not body then
        return nil, next_i
      end
      table.insert(program, { kind = "loop", count = math.floor(n), body = body })
      i = next_i + 1
    else
      table.insert(program, { kind = "cmd", raw = lines[i] })
      i = i + 1
    end
  end
  return program, nil
end

local function run_nodes(nodes, step_budget)
  for _, node in ipairs(nodes) do
    if node.kind == "cmd" then
      step_budget.used = step_budget.used + 1
      if step_budget.used > 50000 then
        return false, "Loop hit the 50,000-step safety limit."
      end
      local ok, msg = exec_single_line(node.raw)
      if not ok then
        return false, msg
      end
    elseif node.kind == "loop" then
      for _ = 1, node.count do
        local ok, msg = run_nodes(node.body, step_budget)
        if not ok then
          return false, msg
        end
      end
    end
  end
  return true, nil
end

local function submit_line(raw)
  local line_str = raw:match("^%s*(.-)%s*$")
  if not line_str or line_str == "" then
    return
  end

  table.insert(history, line_str)
  hist_idx = #history + 1

  local low = line_str:lower()

  if block_lines ~= nil then
    local block_count_before = #block_lines
    table.insert(block_lines, line_str)
    log_line("  .. " .. line_str, 700, true)

    local depth = 0
    for _, l in ipairs(block_lines) do
      local t = l:match("^%s*(.-)%s*$"):lower()
      if t:match("^loop%s+") or t:match("^repeat%s+") then
        depth = depth + 1
      elseif t == "end" then
        depth = depth - 1
      end
    end

    if depth > 0 then
      status_msg = string.format("Looping... (%d line%s inside, type 'end' to run)",
        #block_lines, #block_lines == 1 and "" or "s")
      return
    end

    local collected = block_lines
    block_lines = nil

    local program, err = compile_program(collected)
    if not program then
      trim_logged_entries(#collected - block_count_before)
      status_msg = err
      return
    end

    push_undo(#collected)
    local ok, run_err = run_nodes(program, { used = 0 })
    if not ok then
      undo_last()
      status_msg = run_err
    else
      status_msg = "Loop finished!"
      log_line("  " .. status_msg, 400, true)
      undo_stack[#undo_stack].log_count = #collected + 1
    end
    return
  end

  if low:match("^loop%s+") or low:match("^repeat%s+") then
    block_lines = { line_str }
    log_line("> " .. line_str, 700, true)
    status_msg = "Inside loop: type commands (like move 10, turn 10), then type 'end'."
    return
  end

  log_line("> " .. line_str, 700, true)
  push_undo(1)
  local ok, msg = exec_single_line(line_str)
  if not ok then
    trim_logged_entries(1)
    table.remove(undo_stack)
    status_msg = msg
  elseif msg then
    status_msg = msg
    log_line("  " .. msg, 400, true)
    undo_stack[#undo_stack].log_count = 2
  end
end

local function is_over_divider(mx, my)
  return math.abs(my - draw_h) <= 7 and mx >= 0 and mx <= W
end

-- The divider is a vertical drag target; the console below it is the text area.
local function update_cursor(mx, my)
  -- Loose scripts are API version 1 and have no cursor().
  if not cursor then return end
  if mx < 0 or mx > W or my < 0 or my > H then
    cursor("default")
  elseif dragging_divider or is_over_divider(mx, my) then
    cursor("nsresize")
  elseif my > draw_h then
    cursor("text")
  else
    cursor("default")
  end
end

local function update_console_resize(dt)
  local mx, my = mouse()

  if mouseclick("left") and is_over_divider(mx, my) then
    dragging_divider = true
  elseif not mousedown("left") then
    dragging_divider = false
  end

  if dragging_divider then
    console_h = H - my
    update_console_geometry()
  end

  if key("ctrl") then
    if keydown("up") then
      console_h = console_h + 24
      update_console_geometry()
    elseif keydown("down") then
      console_h = console_h - 24
      update_console_geometry()
    end
  end
end

local function update_console_input(dt)
  local shifted = key("shift")
  local ctrl_held = key("ctrl")

  if ctrl_held and keydown("z") then
    undo_last()
    return
  end

  if not ctrl_held then
    for _, k in ipairs(letter_keys) do
      if key_pressed_or_held(k, dt) then
        local ch = shifted and k:upper() or k
        input_text = input_text .. ch
      end
    end
  end

  if key_pressed_or_held("space", dt) then
    input_text = input_text .. " "
  end

  if shifted and keydown("'") then
    input_text = input_text .. '"'
  elseif keydown("'") then
    input_text = input_text .. "'"
  end

  if shifted and keydown("3") then
    input_text = input_text .. "#"
  end

  if keydown(".") then
    input_text = input_text .. "."
  end

  if keydown("-") or (key("shift") and keydown("=")) then
    input_text = input_text .. (key("shift") and "+" or "-")
  end

  if key_pressed_or_held("backspace", dt) then
    if #input_text > 0 then
      input_text = input_text:sub(1, #input_text - 1)
    end
  end

  if not ctrl_held then
    if keydown("up") and #history > 0 then
      hist_idx = math.max(1, hist_idx - 1)
      input_text = history[hist_idx] or input_text
    elseif keydown("down") and #history > 0 then
      hist_idx = math.min(#history + 1, hist_idx + 1)
      input_text = history[hist_idx] or ""
    end
  end

  if keydown("enter") then
    local cmd = input_text
    input_text = ""
    submit_line(cmd)
  end
end

local function draw_turtle()
  if not turtle.visible then return end

  local rad = math.rad(turtle.heading)
  local c = math.cos(rad)
  local s = math.sin(rad)

  local function rot(lx, ly)
    return turtle.x + lx * c - ly * s, turtle.y + lx * s + ly * c
  end

  local tip_x, tip_y = rot(0, -12)
  local left_x, left_y = rot(-8, 9)
  local right_x, right_y = rot(8, 9)

  pen("black", 2)
  if turtle.pen_down then
    fullpolygon(tip_x, tip_y, left_x, left_y, right_x, right_y, turtle.color)
    polygon(tip_x, tip_y, left_x, left_y, right_x, right_y)
  else
    polygon(tip_x, tip_y, left_x, left_y, right_x, right_y)
  end
end

local function wrap_text(str, max_chars)
  if str == "" then return { "" } end
  local out = {}
  local pos = 1
  local len = #str
  while pos <= len do
    local chunk = str:sub(pos, pos + max_chars - 1)
    if pos + max_chars - 1 < len then
      local space_idx = chunk:match("^.*()%s+")
      if space_idx and space_idx > 1 then
        chunk = chunk:sub(1, space_idx - 1)
        pos = pos + #chunk
        while pos <= len and str:sub(pos, pos) == " " do
          pos = pos + 1
        end
      else
        pos = pos + #chunk
      end
    else
      pos = len + 1
    end
    table.insert(out, chunk)
  end
  return out
end

local function draw_console(blink)
  local top_y = draw_h
  local line_h = 20
  local prompt_size = 20
  local prompt_step = 24
  local hint_h = 20
  local pad_x = 16

  local approx_char_w = 11
  local max_chars = math.max(16, math.floor((W - pad_x * 2 - 28) / approx_char_w))

  local prefix = (block_lines ~= nil) and ".. " or "> "
  local cursor = blink and "_" or " "
  local active_line = prefix .. input_text .. cursor
  local wrapped_prompt = wrap_text(active_line, max_chars)

  local show_hint = (console_h >= 120)
  local prompt_block_h = (#wrapped_prompt * prompt_step) + (show_hint and hint_h or 0) + 10
  local prompt_y = math.max(top_y + 26, H - prompt_block_h)

  -- Top divider line
  pen("black", 2)
  line(0, top_y, W, top_y)

  -- Little centered grip with a pulsing line thickness
  local grip_w = 44
  local gx1 = W * 0.5 - grip_w * 0.5
  local gx2 = W * 0.5 + grip_w * 0.5
  local wave = 0.5 + 0.5 * math.sin(pulse_time * 7.5)
  local grip_thickness = (dragging_divider or is_over_divider(mouse())) and (2.5 + wave * 4.5) or (1.5 + wave * 1.4)

  pen("black", grip_thickness)
  line(gx1, top_y, gx2, top_y)
  pen("black", math.max(1.5, grip_thickness * 0.65))
  line(gx1, top_y - 4, gx1, top_y + 4)
  line(gx2, top_y - 4, gx2, top_y + 4)

  -- Divider above prompt zone
  pen("black", 2)
  line(0, prompt_y, W, prompt_y)

  -- Pen badge on top-right
  local pen_state = turtle.pen_down and "DOWN" or "UP"
  local pen_badge = string.format("[PEN %s | %s | %gpx]", pen_state, turtle.color, turtle.size)
  text.draw(pen_badge, W - 275, top_y + 8, { size = 14, weight = 700, color = "black" })

  -- Upper zone: show as many prior transcript lines as vertical space allows
  local avail_h = (prompt_y - 8) - (top_y + 8)
  local max_rows = math.max(1, math.floor(avail_h / line_h))

  local display_rows = {}
  for i = #transcript, 1, -1 do
    local entry = transcript[i]
    local pieces = wrap_text(entry.text, max_chars + 10)
    for p = #pieces, 1, -1 do
      table.insert(display_rows, 1, { text = pieces[p], weight = entry.weight })
      if #display_rows >= max_rows then
        break
      end
    end
    if #display_rows >= max_rows then
      break
    end
  end

  if #display_rows == 0 then
    table.insert(display_rows, { text = status_msg, weight = 600 })
  elseif max_rows >= 2 then
    display_rows[#display_rows] = { text = status_msg, weight = 600 }
  end

  for idx, row in ipairs(display_rows) do
    local ry = top_y + 8 + (idx - 1) * line_h
    text.draw(row.text, pad_x, ry, { size = 15, weight = row.weight, color = "black" })
  end

  -- Prompt zone: wrapped input + optional command hint
  for idx, ptext in ipairs(wrapped_prompt) do
    local py = prompt_y + 8 + (idx - 1) * prompt_step
    if py + 18 <= H then
      text.draw(ptext, pad_x, py, { size = prompt_size, weight = 700, color = "black" })
    end
  end

  if show_hint then
    local hint_y = prompt_y + 8 + (#wrapped_prompt * prompt_step) + 2
    if hint_y + 14 <= H then
      text.draw('loop <n> ... end | move <n> | turn <deg> | pencolor "color" | pensize <n> | Ctrl+Z',
        pad_x, hint_y, { size = 13, color = "black" })
    end
  end
end

local last_t = nil
local blink_acc = 0
local blink_on = true

while true do
  local now = os.clock()
  local dt = last_t and (now - last_t) or (1 / 60)
  last_t = now
  dt = math.min(dt, 0.05)

  pulse_time = pulse_time + dt

  blink_acc = blink_acc + dt
  if blink_acc >= 0.5 then
    blink_acc = 0
    blink_on = not blink_on
  end

  update_console_resize(dt)
  local mx, my = mouse()
  update_cursor(mx, my)
  update_console_input(dt)

  clear()

  for _, st in ipairs(strokes) do
    pen(st.color or "black", st.size or 2.5)
    line(st.x1, st.y1, st.x2, st.y2)
  end

  draw_turtle()
  draw_console(blink_on)

  flip()
end
