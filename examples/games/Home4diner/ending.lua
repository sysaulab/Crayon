local CFG = require("config")
local G = require("state")
local ui = require("ui")
local art = require("art")

local ending = {}

local CONTENT = {
  golden = {
    title = "Golden Hour Hero",
    color = CFG.DIAL_OK,
    lines = {
      "Home with time to spare.",
      "You set the table together.",
      "Biscuit got the first scrap.",
    },
  },
  ontime = {
    title = "Right on Time",
    color = CFG.DIAL_WARN,
    lines = {
      "The dinner bell rang as you stepped onto the porch.",
      "Dinner is warm.",
      "Everyone made it.",
    },
  },
  trouble = {
    title = "In Trouble",
    color = CFG.DIAL_BAD,
    lines = {
      "The dinner bell rang while you were still on the trail.",
      "Dinner is cold.",
      "You are grounded from the trail next weekend.",
      "Biscuit has to take a bath.",
    },
  },
}

local RANK = { trouble = 1, ontime = 2, golden = 3 }

local function count_keys(tbl)
  local n = 0
  for _, v in pairs(tbl) do
    if v then n = n + 1 end
  end
  return n
end

local function save_best_if_better(kind, badges_count)
  local cur_rank = RANK[kind] or 1
  local prev = G.best
  local better = false
  if not prev or not prev.kind then
    better = true
  else
    local prev_rank = RANK[prev.kind] or 0
    if cur_rank > prev_rank then
      better = true
    elseif cur_rank == prev_rank and G.dial > (prev.dial or -1) then
      better = true
    elseif cur_rank == prev_rank and G.dial == (prev.dial or -1) and badges_count > (prev.badges or -1) then
      better = true
    end
  end

  if better then
    G.best = {
      kind = kind,
      dial = G.dial,
      badges = badges_count,
    }
    setting("best", G.best)
  end
end

function ending.update()
  if not G.ending then
    G.ending = { kind = "ontime" }
  end
  if not G.ending.saved then
    local bc = count_keys(G.badges)
    save_best_if_better(G.ending.kind, bc)
    G.ending.saved = true
  end
end

function ending.draw()
  local kind = (G.ending and G.ending.kind) or "ontime"
  local info = CONTENT[kind] or CONTENT.ontime
  local badges_count = count_keys(G.badges)

  -- Title
  ui.text_center(info.title, CFG.W / 2, 36, {
    size = 48, weight = 700, color = info.color,
  })

  -- Cozy house + table silhouette + three figures + Biscuit
  art.house(CFG.W / 2 - 190, 145, 0.9)

  -- Simple dinner table & three silhouettes on the right
  local tx, ty = CFG.W / 2 + 120, 215
  ui.fill_rect(tx - 80, ty, 160, 16, "#7a4e2d")
  ui.fill_rect(tx - 65, ty + 16, 12, 34, "#5e3a17")
  ui.fill_rect(tx + 53, ty + 16, 12, 34, "#5e3a17")
  pen(CFG.INK, 2)
  rectangle(tx - 80, ty, 160, 16)

  -- Three family figures behind the table
  local shirts = { "#4a7c59", "#d9822b", "#6b5b95" }
  for i = 1, 3 do
    local fx = tx - 48 + (i - 1) * 48
    fullcircle(fx, ty - 28, 10, "#f2c9a0")
    fullpolygon(fx - 10, ty - 16, fx + 10, ty - 16, fx + 11, ty, fx - 11, ty, shirts[i])
    pen(CFG.INK, 1.5)
    circle(fx, ty - 28, 10)
  end
  art.dog(tx + 110, ty + 20, 0.65, kind == "trouble" and "sad" or "happy", G.frame)

  -- Ending story lines
  local ly = 290
  for _, line_txt in ipairs(info.lines) do
    ui.text_center(line_txt, CFG.W / 2, ly, {
      size = 19, weight = 500, color = CFG.INK,
    })
    ly = ly + 28
  end

  -- Stat block
  ui.panel(CFG.W / 2 - 170, 412, 340, 134)
  local rows = {
    { "Time home:",     G.dial .. " pips left" },
    { "Badges:",        badges_count .. " / 5" },
    { "Treasures:",     tostring(#G.treasures) },
    { "Candies saved:", tostring(G.candies) },
    { "Hunger left:",   G.hunger .. " / " .. CFG.HUNGER_MAX },
  }
  for i, r in ipairs(rows) do
    local ry = 424 + (i - 1) * 23
    text.draw(r[1], CFG.W / 2 - 142, ry, { size = 15, weight = 600, color = CFG.INK })
    text.draw(r[2], CFG.W / 2 + 24,  ry, { size = 15, weight = 700, color = info.color })
  end

  if ui.button(CFG.W / 2 - 120, 566, 240, 48, "See scrapbook", { size = 18 }) then
    G.set_state("SCRAPBOOK")
  end
end

return ending