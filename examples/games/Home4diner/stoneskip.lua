local CFG = require("config")
local ui = require("ui")

local stoneskip = {
  id = "stoneskip",
  title = "Stone Skip Creek",
  node = "creek",
  physical = true,
  cost = CFG.MINIGAME_COST,
  duration_frames = 25 * CFG.FPS,
  reward = {
    badge = "stoneskip",
    shortcut = "creek_cross",
    treasure = "skipped stone",
  },
}

function stoneskip.init()
  return {
    elapsed = 0,
    throws_used = 0,
    max_throws = 3,
    hits = 0,
    target_hits = 2,
    results = {}, -- "hit" | "miss"
    marker_pos = 0.5, -- 0..1 across bar
    dir = 1,
    speed = 0.016,
    sweet_min = 0.40,
    sweet_max = 0.60,
    flash_timer = 0,
    flash_msg = nil,
  }
end

function stoneskip.update(st)
  st.elapsed = st.elapsed + 1
  if st.flash_timer > 0 then
    st.flash_timer = st.flash_timer - 1
  end

  -- Check end conditions
  if st.hits >= st.target_hits then
    return "success"
  end
  if st.throws_used >= st.max_throws then
    return st.hits >= st.target_hits and "success" or "fail"
  end
  if st.elapsed >= stoneskip.duration_frames then
    return st.hits >= st.target_hits and "success" or "fail"
  end

  -- Speed ramps up slightly on later throws
  local cur_speed = st.speed + st.throws_used * 0.005
  st.marker_pos = st.marker_pos + st.dir * cur_speed
  if st.marker_pos >= 1 then
    st.marker_pos = 1
    st.dir = -1
  elseif st.marker_pos <= 0 then
    st.marker_pos = 0
    st.dir = 1
  end

  if keydown("space") or mouseclick("left") then
    st.throws_used = st.throws_used + 1
    local in_sweet = (st.marker_pos >= st.sweet_min) and (st.marker_pos <= st.sweet_max)
    if in_sweet then
      st.hits = st.hits + 1
      st.results[#st.results + 1] = "hit"
      st.flash_msg = "Skip! Across the creek!"
    else
      st.results[#st.results + 1] = "miss"
      st.flash_msg = "Plop! Missed the sweet spot."
    end
    st.flash_timer = 36

    if st.hits >= st.target_hits then
      return "success"
    elseif st.throws_used >= st.max_throws then
      return "fail"
    end
  end

  return "playing"
end

function stoneskip.draw(st)
  -- Timer bar
  local ratio = math.max(0, 1 - (st.elapsed / stoneskip.duration_frames))
  local bw = 340
  local bx = (CFG.W - bw) / 2
  local by = 102
  ui.fill_rect(bx, by, bw, 15, "#dfd5be")
  ui.fill_rect(bx, by, bw * ratio, 15, ratio > 0.35 and CFG.DIAL_OK or CFG.DIAL_BAD)
  pen(CFG.INK, 2)
  rectangle(bx, by, bw, 15)

  local secs = math.max(0, math.ceil((stoneskip.duration_frames - st.elapsed) / CFG.FPS))
  ui.text_center("Time: " .. secs .. "s  |  Hits: " .. st.hits .. " / " .. st.target_hits .. " (need 2 of 3)", CFG.W / 2, by + 20, {
    size = 14, weight = 600, color = CFG.INK,
  })

  -- Creek scene
  ui.fill_rect(120, 160, CFG.W - 240, 175, "#cfe8f3")
  pen(CFG.INK, 2)
  rectangle(120, 160, CFG.W - 240, 175)

  -- Wavy creek band using arc segments
  pen("#3b82a6", 4)
  for x = 160, CFG.W - 220, 60 do
    arc(x + 30, 248, 30, 0, 180)
    arc(x + 60, 248, 30, 180, 360)
  end

  -- Far bank target bush
  fullcircle(CFG.W - 185, 215, 22, "#4a7c59")
  pen(CFG.INK, 2)
  circle(CFG.W - 185, 215, 22)
  ui.text_center("Far Bank", CFG.W - 185, 242, { size = 12, weight = 600, color = CFG.INK })

  -- Throw pips
  for i = 1, st.max_throws do
    local px = CFG.W / 2 - 44 + (i - 1) * 44
    local py = 365
    local res = st.results[i]
    if res == "hit" then
      fullcircle(px, py, 11, CFG.DIAL_OK)
    elseif res == "miss" then
      fullcircle(px, py, 11, CFG.DIAL_BAD)
    else
      pen(CFG.INK, 2)
      circle(px, py, 11)
    end
  end

  -- Timing bar
  local bar_x = 180
  local bar_y = 405
  local bar_w = CFG.W - 360
  local bar_h = 34
  ui.fill_rect(bar_x, bar_y, bar_w, bar_h, "#e6dec8")

  local sweet_x = bar_x + bar_w * st.sweet_min
  local sweet_w = bar_w * (st.sweet_max - st.sweet_min)
  ui.fill_rect(sweet_x, bar_y, sweet_w, bar_h, "#7ec48e")

  pen(CFG.INK, 2)
  rectangle(bar_x, bar_y, bar_w, bar_h)

  local mx = bar_x + bar_w * st.marker_pos
  fullpolygon(
    mx, bar_y - 8,
    mx - 10, bar_y + bar_h + 8,
    mx + 10, bar_y + bar_h + 8,
    CFG.INK
  )

  if st.flash_timer > 0 and st.flash_msg then
    ui.text_center(st.flash_msg, CFG.W / 2, 456, {
      size = 16, weight = 700, color = CFG.INK,
    })
  else
    ui.text_center("Press SPACE or Click when the marker is in the green zone", CFG.W / 2, 456, {
      size = 15, weight = 600, color = "#4b463d",
    })
  end
end

return stoneskip