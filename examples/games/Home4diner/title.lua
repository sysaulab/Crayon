local CFG = require("config")
local G = require("state")
local ui = require("ui")
local art = require("art")

local title = {
  panel = nil, -- nil | "settings" | "help"
}

local BEST_LABELS = {
  golden = "Golden Hour Hero",
  ontime = "Right on Time",
  trouble = "In Trouble",
}

function title.update()
  -- button clicks are handled in draw() so layout & hitboxes stay unified
end

function title.draw()
  -- winding trail below the house
  pen("#c7b793", 10)
  arc(CFG.W / 2 - 60, 290, 90, 250, 355)
  arc(CFG.W / 2 + 60, 330, 80, 110, 200)

  -- house & Biscuit
  art.house(CFG.W / 2, 130, 1.0)
  art.dog(CFG.W / 2 + 120, 195, 0.85, "happy", G.frame)

  -- title & subtitle
  ui.text_center("Home by Dinner", CFG.W / 2, 265, {
    size = 56, weight = 800, color = CFG.INK,
  })
  ui.text_center("A trail-day adventure with Biscuit", CFG.W / 2, 332, {
    size = 22, weight = 400, color = "#555046",
  })

  if G.best and G.best.kind then
    local label = BEST_LABELS[G.best.kind] or tostring(G.best.kind)
    ui.text_center("Best: " .. label, CFG.W / 2, 372, {
      size = 16, weight = 600, color = CFG.DIAL_OK,
    })
  end

  -- primary Start button
  if ui.button(CFG.W / 2 - 120, 420, 240, 58, "Start", { size = 24 }) then
    title.panel = nil
    G.reset()
    G.set_state("MAP")
  end

  -- secondary buttons
  if ui.button(CFG.W / 2 - 200, 498, 180, 42, "Settings", { size = 16 }) then
    title.panel = (title.panel == "settings") and nil or "settings"
  end
  if ui.button(CFG.W / 2 + 20, 498, 180, 42, "How to play", { size = 16 }) then
    title.panel = (title.panel == "help") and nil or "help"
  end

  -- overlay panels
  if title.panel == "settings" then
    local px, py, pw, ph = CFG.W / 2 - 210, 150, 420, 250
    ui.panel(px, py, pw, ph)
    ui.text_center("Settings", CFG.W / 2, py + 18, { size = 22, weight = 700, color = CFG.INK })

    local relaxed_label = "Relaxed mode: " .. (G.relaxed and "ON (16 pips)" or "OFF (12 pips)")
    if ui.button(px + 40, py + 64, pw - 80, 44, relaxed_label, { size = 16 }) then
      G.relaxed = not G.relaxed
      setting("relaxed", G.relaxed)
    end

    local vol_pct = math.floor(G.volume * 100 + 0.5)
    text.draw("Volume: " .. vol_pct .. "%", px + 40, py + 128, { size = 16, weight = 600, color = CFG.INK })
    if ui.button(px + 200, py + 122, 60, 34, "-", { size = 18 }) then
      G.volume = math.max(0, math.floor((G.volume - 0.1) * 10 + 0.5) / 10)
      setting("volume", G.volume)
    end
    if ui.button(px + 275, py + 122, 60, 34, "+", { size = 18 }) then
      G.volume = math.min(1, math.floor((G.volume + 0.1) * 10 + 0.5) / 10)
      setting("volume", G.volume)
    end

    if ui.button(CFG.W / 2 - 60, py + 188, 120, 40, "Close", { size = 16 }) then
      title.panel = nil
    end
  elseif title.panel == "help" then
    local px, py, pw, ph = CFG.W / 2 - 260, 140, 520, 270
    ui.panel(px, py, pw, ph)
    ui.text_center("How to play", CFG.W / 2, py + 18, { size = 22, weight = 700, color = CFG.INK })

    local lines = {
      "• Click a connected node to walk (2 pips, 0 hunger).",
      "• Hold Shift + click to run (1 pip, -1 hunger).",
      "• Eat candy for a free run (no hunger cost).",
      "• Eat lunch once to refill hunger & +1 Biscuit sniff.",
      "• Get back home before the Dinner Dial hits 0.",
    }
    for i, line_txt in ipairs(lines) do
      text.draw(line_txt, px + 28, py + 62 + (i - 1) * 28, { size = 15, color = CFG.INK })
    end

    if ui.button(CFG.W / 2 - 60, py + 212, 120, 40, "Close", { size = 16 }) then
      title.panel = nil
    end
  end
end

return title