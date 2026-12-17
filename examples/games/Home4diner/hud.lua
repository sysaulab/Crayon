local CFG = require("config")
local G = require("state")
local ui = require("ui")

local hud = {}

local NODE_NAMES = {
  home = "Home",
  meadow = "Meadow Fork",
  creek = "Creek Bend",
  logpass = "Fallen Log Pass",
  pine = "Pine Switchback",
  overlook = "Hilltop Overlook",
}

function hud.dial_color(dial)
  if dial > 6 then
    return CFG.DIAL_OK
  elseif dial > 3 then
    return CFG.DIAL_WARN
  else
    return CFG.DIAL_BAD
  end
end

local function draw_candy_icon(cx, cy, sugar_rush)
  -- wrapper tails (3-point triangles so fullpolygon always has >= 6 coords)
  fullpolygon(cx - 10, cy - 6, cx - 10, cy + 6, cx - 4, cy, CFG.CANDY)
  fullpolygon(cx + 10, cy - 6, cx + 10, cy + 6, cx + 4, cy, CFG.CANDY)
  fullcircle(cx, cy, 6, CFG.CANDY)
  pen(CFG.INK, 1.5)
  circle(cx, cy, 6)

  if sugar_rush then
    pen(CFG.DIAL_WARN, 2)
    circle(cx, cy, 11)
  end
end

local function draw_lunch_icon(x, y, available)
  local body_color = available and "#c87d4b" or "#b8b3a8"
  local handle_color = available and CFG.INK or "#8c8880"
  local label_color = available and CFG.INK or "#8c8880"

  -- handle
  pen(handle_color, 2)
  arc(x + 12, y + 4, 6, 180, 360)

  -- lunchbox body
  ui.fill_rect(x, y + 4, 24, 16, body_color)
  pen(handle_color, 2)
  rectangle(x, y + 4, 24, 16)

  text.draw(available and "yes" or "used", x + 29, y + 5, {
    size = 13,
    weight = 600,
    color = label_color,
  })
end

function hud.draw(hint_text, location_label)
  -- subtle HUD backdrop strip
  ui.fill_rect(0, 0, CFG.W, 86, "#ede4ce")
  pen("#cfc3a7", 2)
  line(0, 86, CFG.W, 86)

  -- Top-left: Dinner Dial
  local dcol = hud.dial_color(G.dial)
  ui.pips(22, 24, G.dial, CFG.DIAL_MAX, dcol, 7, 19)
  text.draw("Dinner in " .. G.dial, 14, 42, {
    size = 16,
    weight = 700,
    color = dcol,
  })

  -- Top-center: Current node or active context label
  local center_title = location_label or NODE_NAMES[G.node] or tostring(G.node)
  ui.text_center(center_title, CFG.W / 2, 16, {
    size = 26,
    weight = 700,
    color = CFG.INK,
  })
  if G.relaxed then
    ui.text_center("Relaxed Day", CFG.W / 2, 48, {
      size = 12,
      weight = 600,
      color = "#6b6457",
    })
  end

  -- Top-right: Hunger, Candy, Lunch, Biscuit
  local right_x = CFG.W - 310
  text.draw("Hunger", right_x, 12, { size = 13, weight = 600, color = CFG.INK })
  ui.pips(right_x + 8, 36, G.hunger, CFG.HUNGER_MAX, CFG.HUNGER, 6, 16)

  local candy_x = right_x + 82
  draw_candy_icon(candy_x + 12, 24, G.sugar_rush)
  text.draw("x" .. G.candies, candy_x + 26, 15, {
    size = 14,
    weight = 700,
    color = CFG.INK,
  })
  if G.sugar_rush then
    text.draw("RUSH", candy_x + 2, 36, {
      size = 11,
      weight = 700,
      color = CFG.DIAL_WARN,
    })
  end

  draw_lunch_icon(candy_x + 62, 16, G.lunch_available)

  local dog_x = right_x + 235
  text.draw("Biscuit", dog_x, 12, { size = 13, weight = 600, color = CFG.INK })
  ui.pips(dog_x + 7, 36, G.sniff, CFG.SNIFF_MAX, CFG.DOG, 6, 16)

  -- Bottom hint bar
  local active_hint = hint_text or "Click a connected node to travel · Hold Shift to run"
  ui.fill_rect(0, CFG.H - 28, CFG.W, 28, "#ede4ce")
  pen("#cfc3a7", 2)
  line(0, CFG.H - 28, CFG.W, CFG.H - 28)
  text.draw(active_hint, 14, CFG.H - 22, {
    size = 13,
    weight = 500,
    color = "#4b463d",
  })
end

function hud.draw_toast()
  ui.draw_toast()
end

return hud