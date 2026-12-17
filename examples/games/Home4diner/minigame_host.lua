local CFG = require("config")
local G = require("state")
local ui = require("ui")
local world = require("world")

local MINIGAMES = {
  berries = require("berries"),
  stoneskip = require("stoneskip"),
  fetch = require("fetch"),
  logbalance = require("logbalance"),
  scenttrail = require("scenttrail"),
}

local INSTRUCTIONS = {
  berries = "Click ripe red berries to fill your basket to 8. Avoid green unripe berries!",
  stoneskip = "Press SPACE or click inside the green sweet spot for at least 2 of 3 throws.",
  fetch = "Aim with the mouse and click inside the pulsing target to complete 2 retrieves.",
  logbalance = "Hold LEFT/RIGHT or A/D to stay balanced on the log until time runs out.",
  scenttrail = "Follow Biscuit's scent trail and click the right signpost in at least 2 of 3 rounds.",
}

local host = {}

local function apply_rewards(mod)
  local rew = mod.reward
  if not rew then
    return
  end

  if rew.badge then
    G.badges[rew.badge] = true
  end
  if rew.hunger and rew.hunger > 0 then
    G.hunger = math.min(CFG.HUNGER_MAX, G.hunger + rew.hunger)
  end
  if rew.candy and rew.candy > 0 then
    G.candies = G.candies + rew.candy
  end
  if rew.shortcut then
    world.unlock_shortcut(rew.shortcut)
  end
  if rew.treasure then
    local already = false
    for _, t in ipairs(G.treasures) do
      if t.id == rew.treasure then
        already = true
        break
      end
    end
    if not already then
      G.treasures[#G.treasures + 1] = {
        id = rew.treasure,
        name = rew.treasure,
      }
    end
  end
end

local function ensure_session()
  if G.minigame then
    return G.minigame
  end
  local id = (G.pending and G.pending.minigame_id) or "berries"
  local mod = MINIGAMES[id] or MINIGAMES.berries
  G.minigame = {
    mod = mod,
    st = nil,
    t0 = G.frame,
    phase = "intro",
    result = nil,
  }
  return G.minigame
end

function host.update()
  local mg = ensure_session()

  if mg.phase == "intro" then
    if not mg.st and mg.mod.init then
      mg.st = mg.mod.init()
    end
    if (G.frame - mg.t0) >= 30 then
      mg.phase = "playing"
    end
  elseif mg.phase == "playing" then
    local r = mg.mod.update(mg.st)
    if r == "abort" then
      G.stats.mg_skipped = G.stats.mg_skipped + 1
      G.minigame = nil
      G.pending = nil
      G.set_state("MAP")
    elseif r == "success" or r == "fail" then
      mg.result = r
      mg.phase = "result"
      if r == "success" then
        apply_rewards(mg.mod)
      end
    end
  end
end

function host.draw()
  local mg = ensure_session()
  local mod = mg.mod

  if mg.phase == "intro" then
    ui.panel(150, 150, CFG.W - 300, 290)
    ui.text_center(mod.title, CFG.W / 2, 185, {
      size = 34, weight = 700, color = CFG.INK,
    })
    local hint = INSTRUCTIONS[mod.id] or "Complete the challenge before time runs out."
    ui.text_center(hint, CFG.W / 2, 245, {
      size = 17, weight = 500, color = "#454037",
    })
    ui.text_center("Starting...", CFG.W / 2, 295, {
      size = 15, weight = 600, color = CFG.DIAL_OK,
    })
    if ui.button(CFG.W / 2 - 110, 355, 220, 44, "Play Now", { size = 17 }) then
      mg.phase = "playing"
    end
  elseif mg.phase == "playing" then
    if mod.draw and mg.st then
      mod.draw(mg.st)
    end
    if ui.button(CFG.W - 148, CFG.H - 72, 124, 36, "Skip", { size = 14 }) then
      G.stats.mg_skipped = G.stats.mg_skipped + 1
      G.minigame = nil
      G.pending = nil
      G.set_state("MAP")
    end
  elseif mg.phase == "result" then
    ui.panel(160, 145, CFG.W - 320, 310)
    if mg.result == "success" then
      ui.text_center("Badge earned: " .. mod.title .. "!", CFG.W / 2, 180, {
        size = 30, weight = 700, color = CFG.DIAL_OK,
      })
      local y_line = 232
      if mod.reward and mod.reward.hunger then
        ui.text_center("+" .. mod.reward.hunger .. " Hunger", CFG.W / 2, y_line, {
          size = 19, weight = 600, color = CFG.HUNGER,
        })
        y_line = y_line + 30
      end
      if mod.reward and mod.reward.treasure then
        ui.text_center("Found treasure: " .. mod.reward.treasure, CFG.W / 2, y_line, {
          size = 18, weight = 600, color = CFG.INK,
        })
        y_line = y_line + 30
      end
      if mod.reward and mod.reward.shortcut then
        ui.text_center("New shortcut unlocked on the map!", CFG.W / 2, y_line, {
          size = 18, weight = 600, color = CFG.DIAL_OK,
        })
      end
    else
      ui.text_center("Not this time — no badge.", CFG.W / 2, 190, {
        size = 30, weight = 700, color = CFG.DIAL_BAD,
      })
      ui.text_center("The time spent on the trail still counts.", CFG.W / 2, 245, {
        size = 17, weight = 500, color = "#454037",
      })
    end

    if ui.button(CFG.W / 2 - 110, 380, 220, 48, "Continue", { size = 18 }) then
      G.minigame = nil
      G.pending = nil
      G.set_state("MAP")
    end
  end
end

return host