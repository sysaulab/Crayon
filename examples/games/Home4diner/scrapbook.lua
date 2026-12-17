local CFG = require("config")
local G = require("state")
local ui = require("ui")

local scrapbook = {}

local ALL_BADGES = {
  { id = "berries",    label = "Berry Sort",   color = "#c93838" },
  { id = "stoneskip",  label = "Stone Skip",   color = "#3b82a6" },
  { id = "fetch",      label = "Fetch & Find", color = "#e05a8a" },
  { id = "logbalance", label = "Log Balance",  color = "#7a4e2d" },
  { id = "scenttrail", label = "Scent Trail",  color = "#4a7c59" },
}

local ALL_TREASURES = {
  "berry basket",
  "skipped stone",
  "old tennis ball",
  "pinecone",
  "trail map piece",
}

local TITLES = {
  golden = "Golden Hour Hero",
  ontime = "Right on Time",
  trouble = "In Trouble",
}

local function has_treasure(id)
  for _, t in ipairs(G.treasures) do
    if t.id == id then
      return true
    end
  end
  return false
end

local function draw_dashed_circle(cx, cy, r, color)
  pen(color or "#9e947e", 2)
  for deg = 0, 330, 36 do
    arc(cx, cy, r, deg, deg + 18)
  end
end

function scrapbook.update()
end

function scrapbook.draw()
  local kind = (G.ending and G.ending.kind) or "ontime"
  local end_title = TITLES[kind] or "Home by Dinner"

  ui.text_center("Scrapbook — " .. end_title, CFG.W / 2, 30, {
    size = 34, weight = 700, color = CFG.INK,
  })
  ui.text_center("Home by Dinner", CFG.W / 2, 74, {
    size = 16, weight = 500, color = "#6b6457",
  })

  -- Badges section
  ui.panel(60, 118, CFG.W - 120, 195)
  ui.text_center("Trail Badges", CFG.W / 2, 134, {
    size = 20, weight = 700, color = CFG.INK,
  })

  local spacing = 152
  local start_x = CFG.W / 2 - (spacing * 2)
  for i, b in ipairs(ALL_BADGES) do
    local cx = start_x + (i - 1) * spacing
    local cy = 222
    if G.badges[b.id] then
      fullcircle(cx, cy, 34, b.color)
      pen(CFG.INK, 2.5)
      circle(cx, cy, 34)
      circle(cx, cy, 26)
      ui.text_center("★", cx, cy - 14, { size = 22, weight = 700, color = CFG.WHITE })
      ui.text_center(b.label, cx, cy + 44, { size = 14, weight = 700, color = CFG.INK })
    else
      draw_dashed_circle(cx, cy, 34, "#a69c86")
      ui.text_center("?", cx, cy - 13, { size = 22, weight = 600, color = "#a69c86" })
      ui.text_center(b.label, cx, cy + 44, { size = 14, weight = 500, color = "#8b8374" })
    end
  end

  -- Treasures section
  ui.panel(60, 336, CFG.W - 120, 185)
  ui.text_center("Found Treasures", CFG.W / 2, 352, {
    size = 20, weight = 700, color = CFG.INK,
  })

  for i, tid in ipairs(ALL_TREASURES) do
    local cx = start_x + (i - 1) * spacing
    local cy = 432
    if has_treasure(tid) then
      fullcircle(cx, cy, 24, "#f6d365")
      pen(CFG.INK, 2)
      circle(cx, cy, 24)
      ui.text_center(tid, cx, cy + 34, { size = 13, weight = 700, color = CFG.INK })
    else
      draw_dashed_circle(cx, cy, 24, "#a69c86")
      ui.text_center("unfound", cx, cy + 34, { size = 13, weight = 500, color = "#8b8374" })
    end
  end

  if ui.button(CFG.W / 2 - 120, 554, 240, 48, "Back to title", { size = 18 }) then
    G.set_state("TITLE")
  end
end

return scrapbook