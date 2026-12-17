local CFG = require("config")
local ui = require("ui")

local fetch = {
  id = "fetch",
  title = "Fetch & Find",
  node = "meadow",
  physical = true,
  cost = CFG.MINIGAME_COST,
  duration_frames = 30 * CFG.FPS,
  reward = {
    badge = "fetch",
    candy = 1,
    treasure = "old tennis ball",
  },
}

local FIELD = {
  x = 80,
  y = 148,
  w = CFG.W - 160,
  h = 335,
}

local function pick_target()
  return {
    x = FIELD.x + 140 + math.random(FIELD.w - 240),
    y = FIELD.y + 60 + math.random(FIELD.h - 140),
    r = 34,
  }
end

function fetch.init()
  return {
    elapsed = 0,
    retrieves = 0,
    target_retrieves = 2,
    attempts_this_round = 0,
    max_attempts = 3,
    target = pick_target(),
    anim = nil, -- { mode = "fetch" | "confused", start_f, dur_f, land_x, land_y }
  }
end

function fetch.update(st)
  st.elapsed = st.elapsed + 1

  if st.retrieves >= st.target_retrieves then
    return "success"
  end
  if st.elapsed >= fetch.duration_frames and not st.anim then
    return "fail"
  end

  if st.anim then
    local u = (st.elapsed - st.anim.start_f) / st.anim.dur_f
    if u >= 1 then
      local was_fetch = (st.anim.mode == "fetch")
      st.anim = nil
      if was_fetch then
        st.retrieves = st.retrieves + 1
        if st.retrieves >= st.target_retrieves then
          return "success"
        end
        st.attempts_this_round = 0
        st.target = pick_target()
      elseif st.attempts_this_round >= st.max_attempts then
        return "fail"
      end
    end
    return "playing"
  end

  if mouseclick("left") then
    local mx, my = mouse()
    if mx >= FIELD.x and mx <= FIELD.x + FIELD.w and my >= FIELD.y and my <= FIELD.y + FIELD.h then
      st.attempts_this_round = st.attempts_this_round + 1
      local dx = mx - st.target.x
      local dy = my - st.target.y
      local hit = (dx * dx + dy * dy) <= (st.target.r * st.target.r)
      if hit then
        st.anim = {
          mode = "fetch",
          start_f = st.elapsed,
          dur_f = math.floor(1.5 * CFG.FPS),
          land_x = st.target.x,
          land_y = st.target.y,
        }
      else
        st.anim = {
          mode = "confused",
          start_f = st.elapsed,
          dur_f = 36,
          land_x = mx,
          land_y = my,
        }
      end
    end
  end

  return "playing"
end

function fetch.draw(st)
  -- Timer bar
  local ratio = math.max(0, 1 - (st.elapsed / fetch.duration_frames))
  local bw = 340
  local bx = (CFG.W - bw) / 2
  local by = 100
  ui.fill_rect(bx, by, bw, 14, "#dfd5be")
  ui.fill_rect(bx, by, bw * ratio, 14, ratio > 0.35 and CFG.DIAL_OK or CFG.DIAL_BAD)
  pen(CFG.INK, 2)
  rectangle(bx, by, bw, 14)

  local secs = math.max(0, math.ceil((fetch.duration_frames - st.elapsed) / CFG.FPS))
  local tries_left = math.max(0, st.max_attempts - st.attempts_this_round)
  ui.text_center(
    "Time: " .. secs .. "s  |  Retrieves: " .. st.retrieves .. "/" .. st.target_retrieves .. "  |  Tries left: " .. tries_left,
    CFG.W / 2, by + 18,
    { size = 14, weight = 600, color = CFG.INK }
  )

  -- Meadow field
  ui.fill_rect(FIELD.x, FIELD.y, FIELD.w, FIELD.h, "#e6f0d8")
  pen(CFG.INK, 2)
  rectangle(FIELD.x, FIELD.y, FIELD.w, FIELD.h)

  -- Pulsing target circle
  local pulse = st.target.r + math.sin(st.elapsed * 0.14) * 4
  fullcircle(st.target.x, st.target.y, pulse, "#f6d365")
  pen(CFG.INK, 2)
  circle(st.target.x, st.target.y, pulse)
  ui.text_center("TARGET", st.target.x, st.target.y - 8, {
    size = 12, weight = 700, color = CFG.INK,
  })

  -- Kid (bottom-left) and Biscuit (bottom-right)
  local kid_x, kid_y = FIELD.x + 56, FIELD.y + FIELD.h - 48
  local dog_x, dog_y = FIELD.x + FIELD.w - 64, FIELD.y + FIELD.h - 44

  -- Dotted aim line when aiming
  if not st.anim then
    local mx, my = mouse()
    if mx >= FIELD.x and mx <= FIELD.x + FIELD.w and my >= FIELD.y and my <= FIELD.y + FIELD.h then
      local steps = 14
      for i = 1, steps do
        local t = i / steps
        local lx = kid_x + (mx - kid_x) * t
        local ly = (kid_y - 16) + (my - (kid_y - 16)) * t
        dot(lx, ly, CFG.INK)
      end
    end
  end

  -- Kid marker
  fullcircle(kid_x, kid_y - 16, 10, "#f2c9a0")
  fullpolygon(kid_x - 10, kid_y - 6, kid_x + 10, kid_y - 6, kid_x + 12, kid_y + 14, kid_x - 12, kid_y + 14, "#4a7c59")
  pen(CFG.INK, 1.5)
  circle(kid_x, kid_y - 16, 10)

  -- Biscuit marker (runs out & back on successful fetch)
  local bx_pos, by_pos = dog_x, dog_y
  if st.anim and st.anim.mode == "fetch" then
    local u = math.max(0, math.min(1, (st.elapsed - st.anim.start_f) / st.anim.dur_f))
    local ping = (u < 0.5) and (u * 2) or ((1 - u) * 2)
    bx_pos = dog_x + (st.anim.land_x - dog_x) * ping
    by_pos = dog_y + (st.anim.land_y - dog_y) * ping
    -- ball while returning
    if u >= 0.5 then
      fullcircle(bx_pos + 12, by_pos - 6, 5, "#e05a8a")
    end
  end

  fullcircle(bx_pos, by_pos, 14, CFG.DOG)
  fullcircle(bx_pos + 16, by_pos - 8, 9, CFG.DOG)
  dot(bx_pos + 19, by_pos - 10, CFG.INK)

  if st.anim and st.anim.mode == "confused" then
    ui.text_center("?", bx_pos + 16, by_pos - 28, {
      size = 18, weight = 800, color = CFG.DIAL_BAD,
    })
  end
end

return fetch