local CFG = require("config")
local ui = require("ui")

local art = {}

function art.house(cx, y, scale)
  scale = scale or 1
  local w, h = 140 * scale, 90 * scale
  local x = cx - w / 2

  -- walls
  ui.fill_rect(x, y, w, h, "#e8d5b5")
  pen(CFG.INK, 2)
  rectangle(x, y, w, h)

  -- roof
  fullpolygon(
    x - 16 * scale, y,
    cx, y - 55 * scale,
    x + w + 16 * scale, y,
    "#8f3b2e"
  )
  pen(CFG.INK, 2)
  polygon(
    x - 16 * scale, y,
    cx, y - 55 * scale,
    x + w + 16 * scale, y
  )

  -- door
  local dw, dh = 28 * scale, 48 * scale
  ui.fill_rect(cx - dw / 2, y + h - dh, dw, dh, "#6b4423")
  pen(CFG.INK, 2)
  rectangle(cx - dw / 2, y + h - dh, dw, dh)

  -- lit windows
  local ww, wh = 26 * scale, 26 * scale
  local wy = y + 24 * scale
  ui.fill_rect(x + 18 * scale, wy, ww, wh, "#f6d365")
  ui.fill_rect(x + w - 18 * scale - ww, wy, ww, wh, "#f6d365")
  pen(CFG.INK, 2)
  rectangle(x + 18 * scale, wy, ww, wh)
  rectangle(x + w - 18 * scale - ww, wy, ww, wh)
end

function art.dog(x, y, scale, mood, frame)
  scale = scale or 1
  frame = frame or 0
  fullcircle(x, y, 18 * scale, CFG.DOG)
  fullcircle(x + 22 * scale, y - 10 * scale, 12 * scale, CFG.DOG)
  fullpolygon(
    x + 20 * scale, y - 18 * scale,
    x + 28 * scale, y - 18 * scale,
    x + 24 * scale, y - 28 * scale,
    "#5e3a17"
  )
  dot(x + 26 * scale, y - 12 * scale, CFG.INK)

  local wag = (mood == "happy") and (math.sin(frame / 6) * 8 * scale) or (4 * scale)
  pen(CFG.INK, 2)
  line(x - 18 * scale, y, x - 28 * scale, y - 14 * scale + wag)
  line(x - 8 * scale, y + 16 * scale, x - 8 * scale, y + 30 * scale)
  line(x + 8 * scale, y + 16 * scale, x + 8 * scale, y + 30 * scale)
end

return art