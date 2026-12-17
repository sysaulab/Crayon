local CFG = require("config")
local G = require("state")
local hud = require("hud")
local world = require("world")

-- load persisted preferences
G.best = setting("best")
G.relaxed = setting("relaxed") == true
local saved_vol = setting("volume")
if type(saved_vol) == "number" then
  G.volume = math.max(0, math.min(1, saved_vol))
end
CFG.DIAL_MAX = G.relaxed and 16 or 12

-- screen registry (all real modules, no stubs)
local screens = {
  TITLE     = require("title"),
  MAP       = require("map"),
  MINIGAME  = require("minigame_host"),
  ENDING    = require("ending"),
  SCRAPBOOK = require("scrapbook"),
}

canvas.reset(CFG.W, CFG.H)
flipon(CFG.FPS)

while true do
  G.frame = G.frame + 1
  G.state_frame = G.state_frame + 1

  clear(CFG.PAPER)

  local scr = screens[G.state]
  if scr then
    scr.update()
    scr.draw()
  end

  if G.state == "MAP" then
    local hint
    if G.travel then
      local dest = world.NODES[G.travel.to]
      hint = "Heading to " .. (dest and dest.name or G.travel.to) .. "..."
    else
      hint = "Click a connected node to travel · Hold Shift to run (1 pip, -1 hunger)"
    end
    hud.draw(hint)
  elseif G.state == "MINIGAME" then
    local mg_title = (G.minigame and G.minigame.mod and G.minigame.mod.title) or "Minigame"
    hud.draw("Click Skip to return to the map (time cost already spent)", mg_title)
  end

  hud.draw_toast()
  flip()
end