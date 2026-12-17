local CFG = require("config")

local G = {
  state = "TITLE",        -- TITLE | MAP | MINIGAME | ENDING | SCRAPBOOK
  frame = 0,              -- global frame counter (clock)
  state_frame = 0,        -- frames in current state

  -- persistent preferences (loaded in main.lua)
  relaxed = false,
  volume = 0.6,
  best = nil,

  -- resources
  dial = CFG.DIAL_MAX,
  hunger = CFG.HUNGER_MAX,
  candies = CFG.CANDY_START,
  sugar_rush = false,
  lunch_available = true,
  sniff = CFG.SNIFF_MAX,

  -- world
  node = "home",
  has_left_home = false,
  visited = {},
  badges = {},
  treasures = {},
  shortcuts = {},

  -- flow
  travel = nil,
  pending = nil,
  minigame = nil,
  ending = nil,
  message = nil,
  message_until = 0,

  -- stats for scrapbook
  stats = { runs = 0, walks = 0, mg_played = 0, mg_skipped = 0, candies_used = 0 },
}

function G.reset()
  CFG.DIAL_MAX = G.relaxed and 16 or 12
  G.dial = CFG.DIAL_MAX
  G.hunger = CFG.HUNGER_MAX
  G.candies = CFG.CANDY_START
  G.sugar_rush = false
  G.lunch_available = true
  G.sniff = CFG.SNIFF_MAX

  G.node = "home"
  G.has_left_home = false
  G.visited = { home = true }
  G.badges = {}
  G.treasures = {}
  G.shortcuts = {}

  G.travel = nil
  G.pending = nil
  G.minigame = nil
  G.ending = nil
  G.message = nil
  G.message_until = 0

  G.stats = { runs = 0, walks = 0, mg_played = 0, mg_skipped = 0, candies_used = 0 }
end

function G.set_state(s)
  G.state = s
  G.state_frame = 0
end

function G.toast(text, secs)
  G.message = text
  G.message_until = G.frame + (secs or 2) * CFG.FPS
end

function G.can_run()
  return G.hunger > 0 or G.sugar_rush
end

function G.can_physical_minigame()
  return G.hunger > 0
end

function G.dial_after(cost)
  return math.max(0, G.dial - cost)
end

function G.would_be_late(cost, dest)
  return dest ~= "home" and cost >= G.dial
end

return G