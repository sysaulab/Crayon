-- trail.gui.lua — immediate-mode UI widgets for Crayon (used by trail.lua)
-- Requires Crayon's drawing/text/input globals.
--
--   local ui = dofile("trail.gui.lua")
--   ui.init()
--   while true do
--     ui.frame()
--     ... draw and call widgets ...
--     ui.end_frame()
--     flip()
--   end

local ui = {}

-- ============================================================================
-- THEME
-- ============================================================================

ui.theme = {
  -- Colors
  bg              = "#1e1e1e",
  panel_bg        = "#2d2d2d",
  panel_border    = "#444444",
  text            = "#e0e0e0",
  text_dim        = "#888888",
  text_disabled   = "#555555",
  accent          = "#4a9eff",
  accent_hover    = "#6ab0ff",
  accent_active   = "#3a8eef",
  button_bg       = "#3d3d3d",
  button_hover    = "#4d4d4d",
  button_active   = "#2d2d2d",
  button_disabled = "#2a2a2a",
  input_bg        = "#1a1a1a",
  input_border    = "#444444",
  input_focus     = "#4a9eff",
  slider_track    = "#1a1a1a",
  slider_fill     = "#4a9eff",
  slider_thumb    = "#e0e0e0",
  checkbox_bg     = "#1a1a1a",
  checkbox_check  = "#4a9eff",
  dropdown_bg     = "#1a1a1a",
  dropdown_hover  = "#3d3d3d",
  separator       = "#444444",
  scrollbar       = "#555555",
  scrollbar_hover = "#666666",

  -- Sizes
  padding         = 8,
  spacing         = 6,
  widget_height   = 28,
  border_width    = 1,
  corner_radius   = 4,
  font_size       = 14,
  thumb_radius    = 7,
  slider_height   = 6,
  checkbox_size   = 16,
  scrollbar_width = 8,
  indent          = 16,

  -- Typography
  font_weight     = 400,
  font_italic     = false,
}

-- ============================================================================
-- STATE
-- ============================================================================

local state = {
  -- Input snapshot
  mx = 0, my = 0,
  mouse_down = false,
  mouse_down_prev = false,
  mouse_pressed = false,
  mouse_released = false,
  mouse_clicked = false,

  -- Frame
  frame = 0,

  -- Interaction
  hot = nil,
  active = nil,
  focused = nil,
  focusables = {},
  focusables_next = {},
  focusables_for_tab = {},

  -- Widget state
  widgets = {},

  -- ID stack
  id_stack = {},
  id_counts = {},

  -- Layout
  layout = {
    x = 0, y = 0, w = 0, h = 0,
    cursor_x = 0, cursor_y = 0,
    line_start_y = 0, line_height = 0,
    max_x = 0, indent = 0,
    same_line = false,
    stack = {},
  },

  -- Clipping
  clip = nil,
  clip_stack = {},

  -- Popups
  popup_rects = {},
  next_popup_rects = {},

  -- Enabled stack
  enabled = true,
  enabled_stack = {},

  -- Overlays (deferred draws)
  overlays = {},
}

-- ============================================================================
-- GEOMETRY HELPERS
-- ============================================================================

local function point_in_rect(px, py, x, y, w, h)
  return px >= x and px < x + w and py >= y and py < y + h
end

-- ============================================================================
-- DRAWING HELPERS (clip-aware)
-- ============================================================================

local function set_clip(x, y, w, h)
  table.insert(state.clip_stack, state.clip)
  local c = state.clip
  if c then
    local x1 = math.max(x, c.x)
    local y1 = math.max(y, c.y)
    local x2 = math.min(x + w, c.x + c.w)
    local y2 = math.min(y + h, c.y + c.h)
    if x2 <= x1 or y2 <= y1 then
      state.clip = { x = 0, y = 0, w = 0, h = 0 }
    else
      state.clip = { x = x1, y = y1, w = x2 - x1, h = y2 - y1 }
    end
  else
    state.clip = { x = x, y = y, w = w, h = h }
  end
end

local function restore_clip()
  state.clip = table.remove(state.clip_stack)
end

local function clip_rect(x, y, w, h)
  local c = state.clip
  if not c then return x, y, w, h, true end
  local x1 = math.max(x, c.x)
  local y1 = math.max(y, c.y)
  local x2 = math.min(x + w, c.x + c.w)
  local y2 = math.min(y + h, c.y + c.h)
  if x2 <= x1 or y2 <= y1 then
    return 0, 0, 0, 0, false
  end
  return x1, y1, x2 - x1, y2 - y1, true
end

local function fill_rect(x, y, w, h, color)
  local cx, cy, cw, ch, visible = clip_rect(x, y, w, h)
  if not visible then return end
  pen(color)
  fullrectangle(cx, cy, cw, ch)
end

local function stroke_rect(x, y, w, h, color, width)
  width = width or ui.theme.border_width
  local c = state.clip
  if not c then
    pen(color, width)
    rectangle(x, y, w, h)
    return
  end
  -- Clipped stroke: draw each edge if visible
  if y >= c.y and y <= c.y + c.h then
    local x1 = math.max(x, c.x)
    local x2 = math.min(x + w, c.x + c.w)
    if x2 > x1 then pen(color, width); line(x1, y, x2, y) end
  end
  local by = y + h
  if by >= c.y and by <= c.y + c.h then
    local x1 = math.max(x, c.x)
    local x2 = math.min(x + w, c.x + c.w)
    if x2 > x1 then pen(color, width); line(x1, by, x2, by) end
  end
  if x >= c.x and x <= c.x + c.w then
    local y1 = math.max(y, c.y)
    local y2 = math.min(y + h, c.y + c.h)
    if y2 > y1 then pen(color, width); line(x, y1, x, y2) end
  end
  local rx = x + w
  if rx >= c.x and rx <= c.x + c.w then
    local y1 = math.max(y, c.y)
    local y2 = math.min(y + h, c.y + c.h)
    if y2 > y1 then pen(color, width); line(rx, y1, rx, y2) end
  end
end

local function fill_round_rect(x, y, w, h, r, color)
  local T = ui.theme
  if r <= 0 or state.clip then
    fill_rect(x, y, w, h, color)
    return
  end
  r = math.min(r, w / 2, h / 2)
  pen(color)
  fullrectangle(x + r, y, w - 2 * r, h)
  fullrectangle(x, y + r, w, h - 2 * r)
  fullcircle(x + r, y + r, r, color)
  fullcircle(x + w - r, y + r, r, color)
  fullcircle(x + r, y + h - r, r, color)
  fullcircle(x + w - r, y + h - r, r, color)
end

local function stroke_round_rect(x, y, w, h, r, color, width)
  local T = ui.theme
  width = width or T.border_width
  if r <= 0 or state.clip then
    stroke_rect(x, y, w, h, color, width)
    return
  end
  r = math.min(r, w / 2, h / 2)
  pen(color, width)
  line(x + r, y, x + w - r, y)
  line(x + w, y + r, x + w, y + h - r)
  line(x + r, y + h, x + w - r, y + h)
  line(x, y + r, x, y + h - r)
  arc(x + r, y + r, r, 180, 270)
  arc(x + w - r, y + r, r, 270, 360)
  arc(x + w - r, y + h - r, r, 0, 90)
  arc(x + r, y + h - r, r, 90, 180)
end

-- Draw text with horizontal clipping (truncates to fit clip rect)
local function draw_text_clipped(str, x, y, opts)
  local c = state.clip
  if not c then
    text.draw(str, x, y, opts)
    return
  end

  local tw, th = text.measure(str, opts)

  -- Fully outside?
  if x + tw <= c.x or x >= c.x + c.w or y + th <= c.y or y >= c.y + c.h then
    return
  end

  -- Fully inside?
  if x >= c.x and x + tw <= c.x + c.w and y >= c.y and y + th <= c.y + c.h then
    text.draw(str, x, y, opts)
    return
  end

  -- Partially clipped: truncate horizontally
  local count = utf8.len(str) or #str
  if x < c.x then
    -- Text starts before clip; find start index
    local avail = (x + tw) - c.x
    if avail <= 0 then return end
    local lo, hi = 1, count
    while lo < hi do
      local mid = math.floor((lo + hi + 1) / 2)
      local byte = utf8.offset(str, mid)
      local w = byte and text.measure(str:sub(byte), opts) or 0
      if w <= avail then lo = mid else hi = mid - 1 end
    end
    local byte = utf8.offset(str, lo)
    if byte then text.draw(str:sub(byte), c.x, y, opts) end
  else
    -- Text starts inside clip; truncate right
    local avail = (c.x + c.w) - x
    if avail <= 0 then return end
    local lo, hi = 0, count
    while lo < hi do
      local mid = math.floor((lo + hi + 1) / 2)
      local stop = utf8.offset(str, mid + 1)
      local candidate = stop and str:sub(1, stop - 1) or str
      if text.measure(candidate, opts) <= avail then
        lo = mid
      else
        hi = mid - 1
      end
    end
    if lo > 0 then
      local stop = utf8.offset(str, lo + 1)
      local candidate = stop and str:sub(1, stop - 1) or str
      text.draw(candidate, x, y, opts)
    end
  end
end

-- ============================================================================
-- ID MANAGEMENT
-- ============================================================================

function ui.push_id(id)
  table.insert(state.id_stack, id)
end

function ui.pop_id()
  table.remove(state.id_stack)
end

-- Build a widget id from the id stack plus the seed (usually the label).
-- The same seed used twice in one frame gets a stable ordinal suffix, so
-- two widgets with the same label do not share hover/active/focus state.
local function get_id(seed)
  local parts = {}
  for _, v in ipairs(state.id_stack) do
    table.insert(parts, tostring(v))
  end
  if seed ~= nil then
    local key = table.concat(parts, "/") .. "#" .. tostring(seed)
    local n = (state.id_counts[key] or 0) + 1
    state.id_counts[key] = n
    table.insert(parts, tostring(seed) .. "#" .. n)
  end
  return table.concat(parts, "/")
end

local function get_widget_state(id)
  local ws = state.widgets[id]
  if not ws then
    ws = { last_frame = state.frame }
    state.widgets[id] = ws
  end
  ws.last_frame = state.frame
  return ws
end

-- ============================================================================
-- INPUT
-- ============================================================================

local function update_input()
  local mx, my = mouse()
  state.mx, state.my = mx, my

  local down = mousedown("left")
  local clicked = mouseclick("left")
  -- A click shorter than one frame shows up only in mouseclick(), so treat
  -- that edge as a press too.
  state.mouse_pressed = clicked or (down and not state.mouse_down_prev)
  state.mouse_released = not down and state.mouse_down_prev
  state.mouse_down = down
  state.mouse_down_prev = down
  state.mouse_clicked = clicked
end

local function is_mouse_blocked()
  local mx, my = state.mx, state.my
  for _, r in ipairs(state.popup_rects) do
    if point_in_rect(mx, my, r.x, r.y, r.w, r.h) then
      return true
    end
  end
  return false
end

-- ============================================================================
-- FOCUS
-- ============================================================================

local function cycle_focus(backwards)
  local list = state.focusables_for_tab
  if #list == 0 then
    state.focused = nil
    return
  end
  local idx = 0
  for i, id in ipairs(list) do
    if id == state.focused then idx = i; break end
  end
  if backwards then
    idx = idx - 1
    if idx < 1 then idx = #list end
  else
    idx = idx + 1
    if idx > #list then idx = 1 end
  end
  state.focused = list[idx]
end

local function register_focusable(id)
  table.insert(state.focusables_next, id)
end

-- ============================================================================
-- LAYOUT
-- ============================================================================

local function content_left()
  local L = state.layout
  return L.x + ui.theme.padding + L.indent
end

local function alloc(w, h)
  local L = state.layout
  local T = ui.theme
  local left = content_left()

  if not L.same_line then
    if L.line_height > 0 then
      L.cursor_x = left
      L.cursor_y = L.line_start_y + L.line_height + T.spacing
      L.line_height = 0
    end
  end
  L.same_line = false

  if L.cursor_x + w > L.max_x and L.cursor_x > left then
    L.cursor_x = left
    L.cursor_y = L.line_start_y + L.line_height + T.spacing
    L.line_height = 0
  end

  if L.line_height == 0 then
    L.line_start_y = L.cursor_y
  end

  local x, y = L.cursor_x, L.cursor_y
  L.cursor_x = x + w + T.spacing
  L.line_height = math.max(L.line_height, h)
  return x, y, w, h
end

function ui.same_line()
  state.layout.same_line = true
end

function ui.spacing(px)
  local L = state.layout
  -- Finish the current line first: alloc() leaves cursor_y at the line's
  -- top and reports its height in line_height.
  L.cursor_y = L.cursor_y + L.line_height + (px or ui.theme.spacing)
  L.line_height = 0
  L.line_start_y = L.cursor_y
  L.cursor_x = content_left()
end

function ui.indent(px)
  local L = state.layout
  L.indent = L.indent + (px or ui.theme.indent)
  L.cursor_x = content_left()
end

function ui.unindent(px)
  local L = state.layout
  L.indent = math.max(0, L.indent - (px or ui.theme.indent))
  L.cursor_x = content_left()
end

function ui.at(x, y)
  local L = state.layout
  L.cursor_x = x
  L.cursor_y = y
  L.line_start_y = y
  L.line_height = 0
  L.same_line = false
end

-- ============================================================================
-- FRAME LIFECYCLE
-- ============================================================================

-- Reset all transient state. Call once before the first frame; the theme is
-- left alone. Safe to call again to start over (for example on "Play Again").
function ui.init()
  state.frame = 0

  state.mx, state.my = 0, 0
  state.mouse_down = false
  state.mouse_down_prev = false
  state.mouse_pressed = false
  state.mouse_released = false
  state.mouse_clicked = false

  state.hot = nil
  state.active = nil
  state.focused = nil
  state.focusables = {}
  state.focusables_next = {}
  state.focusables_for_tab = {}
  state.widgets = {}

  state.id_stack = {}
  state.id_counts = {}

  state.clip = nil
  state.clip_stack = {}

  state.popup_rects = {}
  state.next_popup_rects = {}

  state.enabled = true
  state.enabled_stack = {}
  state.overlays = {}

  local L = state.layout
  L.x, L.y, L.w, L.h = 0, 0, 0, 0
  L.cursor_x, L.cursor_y = 0, 0
  L.line_start_y, L.line_height = 0, 0
  L.max_x, L.indent = 0, 0
  L.same_line = false
  L.stack = {}
end

function ui.frame()
  update_input()

  state.frame = state.frame + 1

  -- Popup blocking (from last frame's popups)
  state.popup_rects = state.next_popup_rects
  state.next_popup_rects = {}

  -- Focusables: use last frame's for Tab, build new list
  state.focusables_for_tab = state.focusables
  state.focusables_next = {}
  state.id_counts = {}

  if keydown("tab") then
    cycle_focus(key("shift"))
  end

  state.hot = nil

  -- Reset layout to full canvas
  local L = state.layout
  L.x = 0; L.y = 0
  L.w = canvas.w(); L.h = canvas.h()
  L.cursor_x = ui.theme.padding
  L.cursor_y = ui.theme.padding
  L.line_start_y = L.cursor_y
  L.line_height = 0
  L.max_x = L.w - ui.theme.padding
  L.indent = 0
  L.same_line = false
  L.stack = {}

  -- Reset clip and overlays
  state.clip = nil
  state.clip_stack = {}
  state.overlays = {}

  -- Clean up stale widget states (older than 60 frames, not focused/active/hot)
  for id, ws in pairs(state.widgets) do
    if ws.last_frame and ws.last_frame < state.frame - 60 then
      if id ~= state.focused and id ~= state.active and id ~= state.hot then
        state.widgets[id] = nil
      end
    end
  end
end

function ui.end_frame()
  -- Execute deferred overlays (popups, tooltips)
  for _, fn in ipairs(state.overlays) do
    fn()
  end
  state.overlays = {}

  -- Save focusables for next frame
  state.focusables = state.focusables_next

  -- Drop a held widget whose release never reached it (for example a button
  -- that disappeared when the view changed).
  if not state.mouse_down then
    state.active = nil
  end
end

local function defer_overlay(fn)
  table.insert(state.overlays, fn)
end

-- Queue a draw callback that runs after this frame's widgets, so tooltips and
-- popups draw on top of everything.
function ui.overlay(fn)
  defer_overlay(fn)
end

-- Reserve a rectangle for a popup drawn outside the normal layout. Widgets
-- under it ignore the mouse starting next frame.
function ui.block_rect(x, y, w, h)
  table.insert(state.next_popup_rects, { x = x, y = y, w = w, h = h })
end

-- ============================================================================
-- PANELS
-- ============================================================================

function ui.begin_panel(x, y, w, h)
  local T = ui.theme
  if h == nil then h = canvas.h() - y end

  table.insert(state.layout.stack, {
    x = state.layout.x, y = state.layout.y,
    w = state.layout.w, h = state.layout.h,
    cursor_x = state.layout.cursor_x, cursor_y = state.layout.cursor_y,
    line_start_y = state.layout.line_start_y, line_height = state.layout.line_height,
    max_x = state.layout.max_x, indent = state.layout.indent,
    same_line = state.layout.same_line,
  })

  if w > 0 and h > 0 then
    fill_round_rect(x, y, w, h, T.corner_radius, T.panel_bg)
    stroke_round_rect(x, y, w, h, T.corner_radius, T.panel_border)
  end

  local L = state.layout
  L.x = x; L.y = y; L.w = w; L.h = h
  L.cursor_x = x + T.padding
  L.cursor_y = y + T.padding
  L.line_start_y = L.cursor_y
  L.line_height = 0
  L.max_x = x + w - T.padding
  L.indent = 0
  L.same_line = false

  set_clip(x, y, w, h)
end

function ui.end_panel()
  restore_clip()
  local prev = table.remove(state.layout.stack)
  if prev then
    local L = state.layout
    L.x = prev.x; L.y = prev.y; L.w = prev.w; L.h = prev.h
    L.cursor_x = prev.cursor_x; L.cursor_y = prev.cursor_y
    L.line_start_y = prev.line_start_y; L.line_height = prev.line_height
    L.max_x = prev.max_x; L.indent = prev.indent
    L.same_line = prev.same_line
  end
end

function ui.begin_disabled()
  table.insert(state.enabled_stack, state.enabled)
  state.enabled = false
end

function ui.end_disabled()
  state.enabled = table.remove(state.enabled_stack)
end

-- ============================================================================
-- WIDGETS
-- ============================================================================

-- ── Label ────────────────────────────────────────────────────────────────────

-- Split text into lines that fit max_width, honoring explicit newlines.
-- Returns the lines, the widest line width, and the per-line step.
local function wrap_text(str, opts, max_width)
  local lines = {}
  local widest = 0
  local step = select(2, text.measure("Ag", opts))
  local function add(line)
    lines[#lines + 1] = line
    local w = text.measure(line, opts)
    if w > widest then widest = w end
  end
  for paragraph in (str .. "\n"):gmatch("(.-)\n") do
    if paragraph == "" then
      add("")
    else
      local current = ""
      for word in paragraph:gmatch("%S+") do
        local candidate = current == "" and word or (current .. " " .. word)
        if current ~= "" and text.measure(candidate, opts) > max_width then
          add(current)
          current = word
        else
          current = candidate
        end
      end
      if current ~= "" then add(current) end
    end
  end
  return lines, widest, step
end

function ui.colored_label(str, color, opts)
  opts = opts or {}
  local T = ui.theme
  local size = opts.size or T.font_size
  local weight = opts.weight or T.font_weight
  local measure_opts = { size = size, weight = weight }

  -- Labels wrap to the available layout width instead of being truncated.
  local max_width = opts.wrap_width or (state.layout.max_x - content_left())
  if max_width < 1 then max_width = 1 end
  local lines, widest, step = wrap_text(tostring(str), measure_opts, max_width)

  local x, y = alloc(math.min(widest, max_width), #lines * step)
  for i, line in ipairs(lines) do
    draw_text_clipped(line, x, y + (i - 1) * step,
      { size = size, weight = weight, color = color })
  end
end

function ui.label(str, opts)
  local T = ui.theme
  local color = (opts and opts.color) or (state.enabled and T.text or T.text_disabled)
  ui.colored_label(str, color, opts)
end

-- ── Separator ────────────────────────────────────────────────────────────────

function ui.separator()
  local L = state.layout
  local T = ui.theme
  local left = L.x + T.padding + L.indent
  local w = L.w - T.padding * 2 - L.indent
  local y = L.cursor_y + L.line_height + T.spacing / 2
  fill_rect(left, y, w, 1, T.separator)
  L.cursor_y = y + T.spacing
  L.line_height = 0
  L.line_start_y = L.cursor_y
  L.cursor_x = left
  L.same_line = false
end

-- ── Button ───────────────────────────────────────────────────────────────────

function ui.button(label, opts)
  opts = opts or {}
  local T = ui.theme
  local enabled = state.enabled and (opts.enabled ~= false)
  local size = opts.size or T.font_size
  local weight = opts.weight or T.font_weight

  local mw, mh = text.measure(label, { size = size, weight = weight })
  local w = opts.width or (mw + T.padding * 2)
  local h = opts.height or T.widget_height

  local x, y = alloc(w, h)
  local id = get_id(opts.id or label)
  local ws = get_widget_state(id)

  local hovered = enabled and not is_mouse_blocked()
    and point_in_rect(state.mx, state.my, x, y, w, h)
  local clicked = false

  if enabled then
    register_focusable(id)

    if hovered then state.hot = id end

    if hovered and state.mouse_pressed then
      state.active = id
      state.focused = id
    end

    if state.active == id then
      if not state.mouse_down then
        if hovered then clicked = true end
        state.active = nil
      end
    end

    if state.focused == id then
      if keydown("enter") or keydown("space") then
        clicked = true
      end
    end
  end

  -- Draw
  local bg_color
  if not enabled then
    bg_color = T.button_disabled
  elseif state.active == id and hovered then
    bg_color = T.button_active
  elseif hovered then
    bg_color = T.button_hover
  else
    bg_color = T.button_bg
  end

  fill_round_rect(x, y, w, h, T.corner_radius, bg_color)
  if state.focused == id and enabled then
    stroke_round_rect(x, y, w, h, T.corner_radius, T.accent, 2)
  elseif enabled then
    stroke_round_rect(x, y, w, h, T.corner_radius, T.panel_border)
  end

  local text_color = enabled and T.text or T.text_disabled
  local tw, th = text.measure(label, { size = size, weight = weight })
  draw_text_clipped(label, x + (w - tw) / 2, y + (h - th) / 2,
    { size = size, weight = weight, color = text_color })

  return clicked
end

-- ── Checkbox ─────────────────────────────────────────────────────────────────

function ui.checkbox(label, value, opts)
  opts = opts or {}
  local T = ui.theme
  local enabled = state.enabled and (opts.enabled ~= false)
  local box_size = T.checkbox_size
  local size = opts.size or T.font_size
  local weight = opts.weight or T.font_weight

  local lw, lh = text.measure(label, { size = size, weight = weight })
  local w = box_size + T.spacing + lw
  local h = math.max(box_size, lh)

  local x, y = alloc(w, h)
  local id = get_id(opts.id or label)
  local ws = get_widget_state(id)

  local hovered = enabled and not is_mouse_blocked()
    and point_in_rect(state.mx, state.my, x, y, w, h)
  local new_value = value

  if enabled then
    register_focusable(id)
    if hovered then state.hot = id end

    if hovered and state.mouse_pressed then
      state.focused = id
      new_value = not value
    end

    if state.focused == id then
      if keydown("space") then
        new_value = not value
      end
    end
  end

  -- Draw checkbox box
  local bx = x
  local by = y + (h - box_size) / 2
  fill_round_rect(bx, by, box_size, box_size, T.corner_radius,
    enabled and T.checkbox_bg or T.button_disabled)
  stroke_round_rect(bx, by, box_size, box_size, T.corner_radius,
    (state.focused == id and enabled) and T.accent or T.input_border,
    (state.focused == id and enabled) and 2 or nil)

  -- Draw checkmark
  if value then
    local cx, cy = bx + box_size / 2, by + box_size / 2
    pen(enabled and T.checkbox_check or T.text_disabled, 2)
    line(cx - box_size * 0.25, cy, cx - box_size * 0.05, cy + box_size * 0.2)
    line(cx - box_size * 0.05, cy + box_size * 0.2, cx + box_size * 0.3, cy - box_size * 0.2)
  end

  -- Draw label
  local text_color = enabled and T.text or T.text_disabled
  draw_text_clipped(label, x + box_size + T.spacing, y + (h - lh) / 2,
    { size = size, weight = weight, color = text_color })

  if new_value ~= value and opts.on_change then
    opts.on_change(new_value)
  end
  return new_value
end

-- ── Slider ───────────────────────────────────────────────────────────────────

function ui.slider(label, value, min, max, opts)
  opts = opts or {}
  local T = ui.theme
  local enabled = state.enabled and (opts.enabled ~= false)
  local size = opts.size or T.font_size
  local weight = opts.weight or T.font_weight
  local span = max - min
  local step = opts.step or (span / 100)
  if step <= 0 then step = 0 end

  local label_str = label
  local val_str = opts.format and opts.format(value) or string.format("%.2f", value)
  local full_label = label_str .. ": " .. val_str

  local mw, mh = text.measure(full_label, { size = size, weight = weight })
  local w = opts.width or math.max(mw, 160)
  local track_h = T.slider_height
  local h = mh + T.spacing + track_h + T.thumb_radius * 2

  local x, y = alloc(w, h)
  local id = get_id(opts.id or label)
  local ws = get_widget_state(id)

  -- Track area
  local track_y = y + mh + T.spacing + T.thumb_radius
  local track_x = x + T.thumb_radius
  local track_w = w - 2 * T.thumb_radius

  local hovered = enabled and not is_mouse_blocked()
    and point_in_rect(state.mx, state.my, x, y, w, h)
  local new_value = value

  if enabled then
    register_focusable(id)
    if hovered then state.hot = id end

    if hovered and state.mouse_pressed then
      state.active = id
      state.focused = id
    end

    if state.active == id then
      local t = track_w > 0 and ((state.mx - track_x) / track_w) or 0
      t = math.max(0, math.min(1, t))
      new_value = min + t * span
      if step > 0 then
        new_value = math.floor((new_value - min) / step + 0.5) * step + min
      end
      new_value = math.max(min, math.min(max, new_value))

      if not state.mouse_down then
        state.active = nil
      end
    end

    if state.focused == id then
      if keydown("left") then
        new_value = math.max(min, value - step)
      elseif keydown("right") then
        new_value = math.min(max, value + step)
      end
    end
  end

  -- Draw label
  draw_text_clipped(full_label, x, y,
    { size = size, weight = weight, color = enabled and T.text or T.text_disabled })

  -- Draw track background
  local tval = span > 0 and ((value - min) / span) or 0
  tval = math.max(0, math.min(1, tval))

  fill_rect(track_x, track_y - track_h / 2, track_w, track_h,
    enabled and T.slider_track or T.button_disabled)

  -- Draw filled portion
  local fill_w = track_w * tval
  if fill_w > 0 then
    fill_rect(track_x, track_y - track_h / 2, fill_w, track_h,
      enabled and T.slider_fill or T.text_disabled)
  end

  -- Draw thumb
  local thumb_x = track_x + track_w * tval
  local thumb_color = enabled and T.slider_thumb or T.text_disabled
  if state.focused == id and enabled then
    thumb_color = T.accent_hover
  end
  fullcircle(thumb_x, track_y, T.thumb_radius, thumb_color)
  if state.focused == id and enabled then
    pen(T.accent, 2)
    circle(thumb_x, track_y, T.thumb_radius)
  end

  if new_value ~= value and opts.on_change then
    opts.on_change(new_value)
  end
  return new_value
end

-- ── Text Input ───────────────────────────────────────────────────────────────

local KEY_CHARS = {}
for c = string.byte("a"), string.byte("z") do
  KEY_CHARS[#KEY_CHARS + 1] = string.char(c)
end
for c = string.byte("0"), string.byte("9") do
  KEY_CHARS[#KEY_CHARS + 1] = string.char(c)
end

function ui.text_input(label, value, opts)
  opts = opts or {}
  local T = ui.theme
  local enabled = state.enabled and (opts.enabled ~= false)
  local size = opts.size or T.font_size
  local weight = opts.weight or T.font_weight
  local placeholder = opts.placeholder or ""
  local max_len = opts.max_len
  local mopts = { size = size, weight = weight }

  value = tostring(value or "")
  local w = opts.width or 200
  local h = T.widget_height

  -- Optional label above the field; the widget allocates both at once.
  local has_label = label ~= nil and label ~= ""
  local label_h = 0
  if has_label then
    label_h = select(2, text.measure(label, mopts))
  end
  local gap = has_label and T.spacing or 0

  local x, y = alloc(w, label_h + gap + h)
  local input_y = y + label_h + gap
  local id = get_id(opts.id or label)
  local ws = get_widget_state(id)

  local hovered = enabled and not is_mouse_blocked()
    and point_in_rect(state.mx, state.my, x, input_y, w, h)
  local new_value = value

  if enabled then
    register_focusable(id)
    if hovered then state.hot = id end
    if hovered and state.mouse_pressed then
      state.focused = id
    end
  end

  local focused = enabled and state.focused == id
  if focused then
    if keydown("backspace") then
      new_value = new_value:sub(1, -2)
    end
    if not max_len or #new_value < max_len then
      for _, ch in ipairs(KEY_CHARS) do
        if keydown(ch) then
          if key("shift") then ch = ch:upper() end
          if not max_len or #new_value < max_len then
            new_value = new_value .. ch
          end
        end
      end
      if keydown("space") and (not max_len or #new_value < max_len) then
        new_value = new_value .. " "
      end
    end
  end

  -- Label
  if has_label then
    draw_text_clipped(label, x, y, {
      size = size,
      weight = weight,
      color = enabled and T.text or T.text_disabled,
    })
  end

  -- Field
  fill_round_rect(x, input_y, w, h, T.corner_radius,
    enabled and T.input_bg or T.button_disabled)
  stroke_round_rect(x, input_y, w, h, T.corner_radius,
    focused and T.input_focus or T.input_border,
    focused and 2 or nil)

  -- Value or placeholder, vertically centred
  local pad = T.padding
  local shown, shown_color = new_value, enabled and T.text or T.text_disabled
  if shown == "" and not focused then
    shown, shown_color = placeholder, T.text_disabled
  end
  local line_h = select(2, text.measure("Ag", mopts))
  draw_text_clipped(shown, x + pad, input_y + (h - line_h) / 2,
    { size = size, weight = weight, color = shown_color })

  -- Caret at the end of the value
  if focused and math.floor(state.frame / 30) % 2 == 0 then
    local tw = text.measure(new_value, mopts)
    local cx = x + pad + math.min(tw, w - pad * 2)
    pen(T.accent, 2)
    line(cx, input_y + 5, cx, input_y + h - 5)
  end

  if new_value ~= value and opts.on_change then
    opts.on_change(new_value)
  end
  return new_value
end

return ui