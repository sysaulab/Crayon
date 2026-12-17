local CFG = require("config")
local ui = require("ui")

local logbalance = {
  id = "logbalance",
  title = "Log Balance",
  node = "logpass",
  physical = true,
  cost = CFG.MINIGAME_COST,
  duration_frames = 30 * CFG.FPS,
  reward = {
    badge = "logbalance",
    shortcut = "logpass_ridge",
    treasure = "pinecone",
  },
}

function logbalance.init()
  return {
    elapsed = 0,
    balance = 0, -- -1.0 (left edge) to +1.0 (right edge); safe zone is roughly -0.65..0.65
    drift = 0.004,
    noise_seed = math.random() * 100,
  }
end

function logbalance.update(st)
  st.elapsed = st.elapsed + 1
  if st.elapsed >= logbalance.duration_frames then
    return "success"
  end

  -- Organic drift + gentle sinusoidal sway
  local sway = math.sin(st.elapsed * 0.07 + st.noise_seed) * 0.007
  st.drift = st.drift + math.cos(st.elapsed * 0.03 + st.noise_seed) * 0.0006
  st.drift = math.max(-0.015, math.min(0.015, st.drift))

  local push = 0
  if key("left") or key("a") then
    push = push - 0.022
  end
  if key("right") or key("d") then
    push = push + 0.022
  end

  st.balance = st.balance + st.drift + sway + push

  if st.balance <= -1.0 or st.balance >= 1.0 then
    return "fail"
  end

  return "playing"
end

function logbalance.draw(st)
  -- Progress / timer bar
  local prog = math.min(1, st.elapsed / logbalance.duration_frames)
  local bw = 340
  local bx = (CFG.W - bw) / 2
  local by = 104
  ui.fill_rect(bx, by, bw, 15, "#dfd5be")
  ui.fill_rect(bx, by, bw * prog, 15, CFG.DIAL_OK)
  pen(CFG.INK, 2)
  rectangle(bx, by, bw, 15)

  local secs_left = math.max(0, math.ceil((logbalance.duration_frames - st.elapsed) / CFG.FPS))
  ui.text_center("Across the log in: " .. secs_left .. "s", CFG.W / 2, by + 20, {
    size = 14, weight = 600, color = CFG.INK,
  })

  -- Horizontal log across screen
  local log_x = 120
  local log_y = 245
  local log_w = CFG.W - 240
  local log_h = 34
  ui.fill_rect(log_x, log_y, log_w, log_h, "#7a4e2d")
  pen(CFG.INK, 2)
  rectangle(log_x, log_y, log_w, log_h)

  -- Bark ticks along the log
  pen("#4d2f18", 2)
  for tx = log_x + 36, log_x + log_w - 24, 52 do
    line(tx, log_y + 4, tx + 10, log_y + log_h - 4)
  end

  -- Kid standing on log, leaning with balance
  local kid_x = CFG.W / 2 + st.balance * 180
  local lean_x = kid_x + st.balance * 14
  fullcircle(lean_x, log_y - 34, 10, "#f2c9a0")
  fullpolygon(
    kid_x - 9, log_y - 22,
    kid_x + 9, log_y - 22,
    lean_x + 11, log_y - 2,
    lean_x - 11, log_y - 2,
    "#d9822b"
  )
  pen(CFG.INK, 2)
  circle(lean_x, log_y - 34, 10)
  line(kid_x - 5, log_y - 2, kid_x - 5, log_y + 4)
  line(kid_x + 5, log_y - 2, kid_x + 5, log_y + 4)

  -- Wobble meter below log
  local mw = 460
  local mx = (CFG.W - mw) / 2
  local my = 355
  local mh = 28

  -- Danger edges
  ui.fill_rect(mx, my, mw * 0.2, mh, "#e89b9b")
  ui.fill_rect(mx + mw * 0.8, my, mw * 0.2, mh, "#e89b9b")
  -- Safe center band
  ui.fill_rect(mx + mw * 0.2, my, mw * 0.6, mh, "#d6ebd9")
  pen(CFG.INK, 2)
  rectangle(mx, my, mw, mh)

  -- Center tick
  line(mx + mw / 2, my - 6, mx + mw / 2, my + mh + 6)

  -- Balance marker (-1..1 mapped onto 0..mw)
  local norm = (st.balance + 1) * 0.5
  local marker_x = mx + math.max(0, math.min(1, norm)) * mw
  fullpolygon(
    marker_x, my - 6,
    marker_x - 9, my + mh + 6,
    marker_x + 9, my + mh + 6,
    CFG.INK
  )

  ui.text_center("Hold LEFT/RIGHT or A/D to keep balanced until the timer finishes!", CFG.W / 2, 405, {
    size = 15, weight = 600, color = "#4b463d",
  })
end

return logbalance