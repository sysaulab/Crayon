local CFG = require("config")
local ui = require("ui")

local scenttrail = {
  id = "scenttrail",
  title = "Scent Trail",
  node = "pine",
  physical = false,
  cost = CFG.MINIGAME_COST,
  duration_frames = 35 * CFG.FPS,
  reward = {
    badge = "scenttrail",
    shortcut = "homeward_path",
    treasure = "trail map piece",
  },
}

local SIGNS = {
  { key = "A", label = "Trail A", x = 210, y = 235 },
  { key = "B", label = "Trail B", x = 480, y = 185 },
  { key = "C", label = "Trail C", x = 750, y = 235 },
}

function scenttrail.init()
  return {
    elapsed = 0,
    round = 1,
    max_rounds = 3,
    correct = 0,
    target_rounds = 2,
    answer_idx = math.random(1, 3),
    feedback_timer = 0,
    feedback_text = nil,
  }
end

function scenttrail.update(st)
  st.elapsed = st.elapsed + 1
  if st.elapsed >= scenttrail.duration_frames then
    return st.correct >= st.target_rounds and "success" or "fail"
  end

  if st.feedback_timer > 0 then
    st.feedback_timer = st.feedback_timer - 1
    if st.feedback_timer == 0 then
      if st.round >= st.max_rounds then
        return st.correct >= st.target_rounds and "success" or "fail"
      end
      st.round = st.round + 1
      st.answer_idx = math.random(1, 3)
      st.feedback_text = nil
    end
    return "playing"
  end

  if mouseclick("left") then
    local mx, my = mouse()
    for i, s in ipairs(SIGNS) do
      if mx >= s.x - 55 and mx <= s.x + 55 and my >= s.y - 35 and my <= s.y + 75 then
        if i == st.answer_idx then
          st.correct = st.correct + 1
          st.feedback_text = "Biscuit barks happily! (" .. st.label .. " is right)"
        else
          st.correct = math.max(0, st.correct - 1)
          st.feedback_text = "Wrong scent! (" .. SIGNS[st.answer_idx].label .. " had the trail)"
        end
        st.feedback_timer = 36
        break
      end
    end
  end

  return "playing"
end

function scenttrail.draw(st)
  -- Timer bar
  local ratio = math.max(0, 1 - (st.elapsed / scenttrail.duration_frames))
  local bw = 340
  local bx = (CFG.W - bw) / 2
  local by = 102
  ui.fill_rect(bx, by, bw, 15, "#dfd5be")
  ui.fill_rect(bx, by, bw * ratio, 15, ratio > 0.35 and CFG.DIAL_OK or CFG.DIAL_BAD)
  pen(CFG.INK, 2)
  rectangle(bx, by, bw, 15)

  local secs = math.max(0, math.ceil((scenttrail.duration_frames - st.elapsed) / CFG.FPS))
  ui.text_center(
    "Time: " .. secs .. "s  |  Round: " .. st.round .. "/" .. st.max_rounds .. "  |  Score: " .. st.correct .. " (need 2)",
    CFG.W / 2, by + 20,
    { size = 14, weight = 600, color = CFG.INK }
  )

  -- Scent wisps leading from Biscuit toward the right sign
  local dog_x, dog_y = CFG.W / 2, 415
  local target_sign = SIGNS[st.answer_idx]
  for w = 1, 7 do
    local t = (w / 8) + ((st.elapsed * 0.02) % 0.12)
    if t > 1 then t = t - 1 end
    local wx = dog_x + (target_sign.x - dog_x) * t + math.sin(st.elapsed * 0.15 + w) * 8
    local wy = (dog_y - 16) + ((target_sign.y + 30) - (dog_y - 16)) * t
    dot(wx, wy, CFG.DOG)
  end

  -- Three trail-marker signs
  for i, s in ipairs(SIGNS) do
    -- post
    ui.fill_rect(s.x - 5, s.y + 16, 10, 56, "#6b4423")
    pen(CFG.INK, 2)
    rectangle(s.x - 5, s.y + 16, 10, 56)

    -- board + pointer triangle
    local board_col = (i == st.answer_idx) and "#efe6cf" or "#e5dcc5"
    ui.fill_rect(s.x - 46, s.y - 18, 92, 34, board_col)
    pen(CFG.INK, 2)
    rectangle(s.x - 46, s.y - 18, 92, 34)

    ui.text_center(s.label, s.x, s.y - 10, {
      size = 15, weight = 700, color = CFG.INK,
    })
  end

  -- Biscuit at bottom center pointing toward answer sign
  local aim_dx = target_sign.x - dog_x
  local nose_x = dog_x + ((aim_dx >= 0) and 18 or -18)
  local wag = math.sin(st.elapsed * 0.35) * 9

  fullcircle(dog_x, dog_y, 16, CFG.DOG)
  fullcircle(nose_x, dog_y - 8, 10, CFG.DOG)
  dot(nose_x + ((aim_dx >= 0) and 4 or -4), dog_y - 10, CFG.INK)

  pen(CFG.INK, 2)
  line(dog_x - ((aim_dx >= 0) and 16 or -16), dog_y, dog_x - ((aim_dx >= 0) and 28 or -28), dog_y - 12 + wag)

  if st.feedback_text then
    ui.text_center(st.feedback_text, CFG.W / 2, 456, {
      size = 16, weight = 700, color = CFG.INK,
    })
  else
    ui.text_center("Watch Biscuit's scent trail and click the right signpost!", CFG.W / 2, 456, {
      size = 15, weight = 600, color = "#4b463d",
    })
  end
end

return scenttrail