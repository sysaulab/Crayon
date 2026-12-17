local CFG = require("config")
local G = require("state")
local ui = require("ui")
local world = require("world")

local map = {}

local NODE_MINIGAMES = {
  meadow = { id = "berries", label = "Berry Sort", physical = false },
  creek = { id = "stoneskip", label = "Stone Skip", physical = true },
  logpass = { id = "logbalance", label = "Log Balance", physical = true },
  pine = { id = "scenttrail", label = "Scent Trail", physical = false },
}

local function trigger_ending(kind)
  G.ending = { kind = kind }
  G.set_state("ENDING")
end

local function on_travel_complete()
  local tr = G.travel
  G.travel = nil
  if not tr then
    return
  end

  G.node = tr.to
  G.visited[G.node] = true

  if G.node == "home" and G.has_left_home then
    if tr.force_ontime then
      trigger_ending("ontime")
    elseif G.dial >= CFG.EARLY_THRESHOLD then
      trigger_ending("golden")
    else
      trigger_ending("ontime")
    end
    return
  end

  if G.node ~= "home" then
    G.has_left_home = true
    if G.dial == 0 then
      trigger_ending("trouble")
      return
    end
  end
end

local function start_edge_travel(nbr, shift_held)
  if G.travel then
    return
  end

  local mode = "walk"
  local cost = nbr.cost_walk
  local hunger_cost = 0

  if nbr.edge_type == "shortcut" then
    mode = "shortcut"
    cost = nbr.cost_walk
    hunger_cost = 0
  elseif shift_held then
    if not G.can_run() then
      G.toast("Too hungry to run!", 2)
      return
    end
    mode = "run"
    cost = nbr.cost_run
    if G.sugar_rush then
      hunger_cost = 0
      G.sugar_rush = false
    else
      hunger_cost = nbr.hunger_run
    end
  end

  G.dial = math.max(0, G.dial - cost)
  G.hunger = math.max(0, G.hunger - hunger_cost)

  if mode == "run" then
    G.stats.runs = G.stats.runs + 1
  else
    G.stats.walks = G.stats.walks + 1
  end

  G.travel = {
    from = G.node,
    to = nbr.to,
    mode = mode,
    start_frame = G.frame,
    dur_frames = 24,
  }
end

local function eat_lunch()
  if not G.lunch_available or G.dial < CFG.LUNCH_COST or G.travel then
    return
  end
  G.dial = math.max(0, G.dial - CFG.LUNCH_COST)
  G.lunch_available = false
  G.hunger = CFG.HUNGER_MAX
  G.sniff = math.min(CFG.SNIFF_MAX, G.sniff + 1)
  G.toast("Lunch time! Hunger full, Biscuit rested.", 2.2)
  if G.dial == 0 and G.node ~= "home" then
    trigger_ending("trouble")
  end
end

local function eat_candy()
  if G.candies <= 0 or G.sugar_rush or G.travel then
    return
  end
  G.candies = G.candies - 1
  G.sugar_rush = true
  G.stats.candies_used = G.stats.candies_used + 1
  G.toast("Sugar rush! Next run is free.", 2)
end

local function biscuit_leads_home()
  if G.travel or G.node == "home" then
    return
  end
  if G.dial > CFG.DOG_LEAD_DIAL_MAX or G.sniff <= 0 or G.dial < CFG.DOG_LEAD_COST then
    return
  end

  G.dial = math.max(0, G.dial - CFG.DOG_LEAD_COST)
  G.sniff = math.max(0, G.sniff - 1)
  G.stats.walks = G.stats.walks + 1
  G.travel = {
    from = G.node,
    to = "home",
    mode = "shortcut",
    start_frame = G.frame,
    dur_frames = 24,
  }
  G.toast("Biscuit picks up the scent toward home!", 2)
end

local function compute_home_plan(shift_held)
  if G.node == "home" then
    return nil
  end
  local plan = world.shortest_path_home(G.node, shift_held and "run" or "walk")
  if not plan then
    return nil
  end

  if not shift_held then
    return {
      mode = "walk",
      cost = plan.total_cost,
      hunger_cost = 0,
      fell_back = false,
    }
  end

  -- Run home: compute run cost & hunger cost; if unable to cover all edges, fall back to walk on remaining edges
  local run_cost = 0
  local hunger_cost = 0
  local temp_hunger = G.hunger
  local temp_rush = G.sugar_rush
  local fell_back = false

  for i = 1, #plan.path - 1 do
    local e = world.edge_between(plan.path[i], plan.path[i + 1])
    if e and e.edge_type == "shortcut" then
      run_cost = run_cost + e.cost_run
    else
      local can_step_run = (temp_hunger > 0) or temp_rush
      if can_step_run then
        run_cost = run_cost + CFG.RUN_COST
        if temp_rush then
          temp_rush = false
        else
          temp_hunger = math.max(0, temp_hunger - CFG.RUN_HUNGER)
          hunger_cost = hunger_cost + CFG.RUN_HUNGER
        end
      else
        fell_back = true
        run_cost = run_cost + CFG.WALK_COST
      end
    end
  end

  return {
    mode = "run",
    cost = run_cost,
    hunger_cost = hunger_cost,
    fell_back = fell_back,
  }
end

local function start_head_home(shift_held)
  if G.travel or G.node == "home" then
    return
  end
  local hp = compute_home_plan(shift_held)
  if not hp then
    return
  end

  local force_ontime = false
  if hp.cost >= G.dial then
    G.dial = 0
    force_ontime = true
  else
    G.dial = math.max(0, G.dial - hp.cost)
  end

  G.hunger = math.max(0, G.hunger - hp.hunger_cost)
  if hp.mode == "run" then
    G.stats.runs = G.stats.runs + 1
  else
    G.stats.walks = G.stats.walks + 1
  end

  if hp.fell_back then
    G.toast("Biscuit looks worried — walking the rest", 2.2)
  end

  G.travel = {
    from = G.node,
    to = "home",
    mode = hp.mode,
    start_frame = G.frame,
    dur_frames = 24,
    force_ontime = force_ontime,
  }
end

local function available_minigame()
  local mg = NODE_MINIGAMES[G.node]
  if not mg then
    return nil
  end
  if G.badges[mg.id] then
    return nil
  end
  return mg
end

local function start_minigame(mg)
  if G.travel or not mg then
    return
  end
  G.dial = math.max(0, G.dial - CFG.MINIGAME_COST)
  G.stats.mg_played = G.stats.mg_played + 1
  G.pending = { minigame_id = mg.id, label = mg.label }
  G.set_state("MINIGAME")
end

local function hit_neighbor(mx, my)
  if G.travel then
    return nil
  end
  for _, nbr in ipairs(world.neighbors(G.node)) do
    local n = world.NODES[nbr.to]
    local dx = mx - n.x
    local dy = my - n.y
    if (dx * dx + dy * dy) <= (24 * 24) then
      return nbr
    end
  end
  return nil
end

function map.update()
  if G.travel then
    local u = (G.frame - G.travel.start_frame) / G.travel.dur_frames
    if u >= 1 then
      on_travel_complete()
    end
    return
  end

  local shift_held = key("shift")
  if mouseclick("left") then
    local mx, my = mouse()
    local nbr = hit_neighbor(mx, my)
    if nbr then
      start_edge_travel(nbr, shift_held)
    end
  end
end

function map.draw()
  local shift_held = key("shift")
  local mx, my = mouse()
  local hovered = hit_neighbor(mx, my)

  world.draw_map({
    shift_held = shift_held,
    hovered_edge = hovered,
  })

  -- Hover tooltip for connected nodes
  if hovered and not G.travel then
    local dest = world.NODES[hovered.to]
    local tip
    if hovered.edge_type == "shortcut" then
      tip = dest.name .. " — Shortcut (" .. hovered.cost_walk .. " pip, 0 hunger)"
    elseif shift_held then
      tip = dest.name .. " — Run (" .. hovered.cost_run .. " pip, -" .. (G.sugar_rush and 0 or hovered.hunger_run) .. " hunger)"
    else
      tip = dest.name .. " — Walk (" .. hovered.cost_walk .. " pips, 0 hunger) · Hold Shift to run"
    end

    local opts = { size = 14, weight = 600, color = CFG.WHITE }
    local tw = text.measure(tip, opts)
    local pw = math.min(CFG.W - 80, tw + 24)
    local px = math.max(32, math.min(CFG.W - pw - 32, dest.x - pw / 2))
    local py = math.max(102, dest.y - 68)
    ui.fill_rect(px, py, pw, 28, CFG.INK)
    text.draw(tip, px + 12, py + 6, opts)
  end

  -- Bottom action bar
  ui.fill_rect(0, 500, CFG.W, 112, "#ede4ce")
  pen("#cfc3a7", 2)
  line(0, 500, CFG.W, 500)

  local by = 514
  local bh = 62
  local gap = 12
  local mg = available_minigame()
  local btn_count = mg and 5 or 4
  local total_w = CFG.W - 36 - gap * (btn_count - 1)
  local bw = math.floor(total_w / btn_count)
  local bx = 18

  -- 1. Eat lunch
  local can_lunch = (not G.travel) and G.lunch_available and (G.dial >= CFG.LUNCH_COST)
  if ui.button(bx, by, bw, bh, "Eat lunch", {
    size = 16,
    sub = "(" .. CFG.LUNCH_COST .. " pip · full hunger)",
    disabled = not can_lunch,
  }) then
    eat_lunch()
  end
  bx = bx + bw + gap

  -- 2. Eat candy
  local can_candy = (not G.travel) and (G.candies > 0) and (not G.sugar_rush)
  if ui.button(bx, by, bw, bh, "Eat candy", {
    size = 16,
    sub = G.sugar_rush and "(rush active)" or "(free · next run 0h)",
    disabled = not can_candy,
  }) then
    eat_candy()
  end
  bx = bx + bw + gap

  -- 3. Biscuit leads home
  local can_dog = (not G.travel) and (G.node ~= "home") and
    (G.dial <= CFG.DOG_LEAD_DIAL_MAX) and (G.sniff > 0) and (G.dial >= CFG.DOG_LEAD_COST)
  if ui.button(bx, by, bw, bh, "Biscuit leads", {
    size = 16,
    sub = "(" .. CFG.DOG_LEAD_COST .. " pip + 1 sniff)",
    disabled = not can_dog,
  }) then
    biscuit_leads_home()
  end
  bx = bx + bw + gap

  -- 4. Head home (or Run home with Shift)
  local hp = compute_home_plan(shift_held)
  local can_home = (not G.travel) and (G.node ~= "home") and (hp ~= nil)
  local home_title = shift_held and "Run home" or "Head home"
  local home_sub = "at home"
  if hp then
    home_sub = "(" .. hp.cost .. " pips" .. (hp.hunger_cost > 0 and (", -" .. hp.hunger_cost .. "h") or "") .. ")"
    if hp.cost >= G.dial then
      home_sub = home_sub .. " · will be late!"
    end
  end
  if ui.button(bx, by, bw, bh, home_title, {
    size = 16,
    sub = home_sub,
    disabled = not can_home,
  }) then
    start_head_home(shift_held)
  end
  bx = bx + bw + gap

  -- 5. Play minigame (when available at current node)
  if mg then
    local late_warn = (G.dial <= CFG.MINIGAME_COST) and " · will be late!" or ""
    if ui.button(bx, by, bw, bh, mg.label, {
      size = 16,
      sub = "(" .. CFG.MINIGAME_COST .. " pips)" .. late_warn,
      disabled = G.travel ~= nil,
    }) then
      start_minigame(mg)
    end
  end
end

return map