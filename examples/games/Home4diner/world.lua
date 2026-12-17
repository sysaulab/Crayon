local CFG = require("config")
local G = require("state")
local ui = require("ui")

local world = {}

world.NODES = {
  home     = { id = "home",     name = "Home",             x = 130, y = 470 },
  meadow   = { id = "meadow",   name = "Meadow Fork",      x = 300, y = 370 },
  creek    = { id = "creek",    name = "Creek Bend",       x = 490, y = 470 },
  logpass  = { id = "logpass",  name = "Fallen Log Pass",  x = 350, y = 215 },
  pine     = { id = "pine",     name = "Pine Switchback",  x = 610, y = 215 },
  overlook = { id = "overlook", name = "Hilltop Overlook", x = 760, y = 370 },
}

world.BASE = {
  { "home", "meadow" },
  { "meadow", "creek" },
  { "meadow", "logpass" },
  { "creek", "overlook" },
  { "logpass", "pine" },
  { "pine", "overlook" },
}

world.SHORTCUTS = {
  { id = "creek_cross",   a = "creek",    b = "pine",     from_minigame = "stoneskip" },
  { id = "logpass_ridge", a = "logpass",  b = "overlook", from_minigame = "logbalance" },
  { id = "homeward_path", a = "overlook", b = "home",     from_minigame = "scenttrail" },
}

function world.is_shortcut_unlocked(id)
  return G.shortcuts[id] == true
end

function world.unlock_shortcut(id)
  if G.shortcuts[id] then
    return
  end
  for _, sc in ipairs(world.SHORTCUTS) do
    if sc.id == id then
      G.shortcuts[id] = true
      G.toast("Shortcut opened: " .. world.NODES[sc.a].name .. " <-> " .. world.NODES[sc.b].name, 2.5)
      return
    end
  end
end

function world.edge_between(a, b)
  if a == b then
    return nil
  end

  for _, sc in ipairs(world.SHORTCUTS) do
    if world.is_shortcut_unlocked(sc.id) then
      if (sc.a == a and sc.b == b) or (sc.a == b and sc.b == a) then
        return {
          from = a,
          to = b,
          edge_type = "shortcut",
          shortcut_id = sc.id,
          cost_walk = CFG.SHORTCUT_COST,
          cost_run = CFG.SHORTCUT_COST,
          hunger_run = 0,
        }
      end
    end
  end

  for _, pair in ipairs(world.BASE) do
    if (pair[1] == a and pair[2] == b) or (pair[1] == b and pair[2] == a) then
      return {
        from = a,
        to = b,
        edge_type = "base",
        cost_walk = CFG.WALK_COST,
        cost_run = CFG.RUN_COST,
        hunger_run = CFG.RUN_HUNGER,
      }
    end
  end

  return nil
end

function world.neighbors(node_id)
  local list = {}
  local seen = {}

  local function add_edge(other_id, sc_id)
    if seen[other_id] then
      return
    end
    seen[other_id] = true
    if sc_id then
      list[#list + 1] = {
        to = other_id,
        edge_type = "shortcut",
        shortcut_id = sc_id,
        cost_walk = CFG.SHORTCUT_COST,
        cost_run = CFG.SHORTCUT_COST,
        hunger_run = 0,
      }
    else
      list[#list + 1] = {
        to = other_id,
        edge_type = "base",
        cost_walk = CFG.WALK_COST,
        cost_run = CFG.RUN_COST,
        hunger_run = CFG.RUN_HUNGER,
      }
    end
  end

  -- unlocked shortcuts first so connected neighbors use the shortcut when available
  for _, sc in ipairs(world.SHORTCUTS) do
    if world.is_shortcut_unlocked(sc.id) then
      if sc.a == node_id then
        add_edge(sc.b, sc.id)
      elseif sc.b == node_id then
        add_edge(sc.a, sc.id)
      end
    end
  end

  for _, pair in ipairs(world.BASE) do
    if pair[1] == node_id then
      add_edge(pair[2], nil)
    elseif pair[2] == node_id then
      add_edge(pair[1], nil)
    end
  end

  return list
end

function world.shortest_path_home(start_node, mode)
  mode = mode or "walk"
  if start_node == "home" then
    return { path = { "home" }, total_cost = 0, total_hunger = 0, edges = 0 }
  end

  local dist = {}
  local prev = {}
  local edge_used = {}
  local visited = {}

  for id in pairs(world.NODES) do
    dist[id] = math.huge
  end
  dist[start_node] = 0

  while true do
    local u = nil
    local best_d = math.huge
    for id, d in pairs(dist) do
      if not visited[id] and d < best_d then
        best_d = d
        u = id
      end
    end
    if not u or u == "home" then
      break
    end
    visited[u] = true

    for _, e in ipairs(world.neighbors(u)) do
      local step_cost = (mode == "run") and e.cost_run or e.cost_walk
      local alt = dist[u] + step_cost
      if alt < dist[e.to] then
        dist[e.to] = alt
        prev[e.to] = u
        edge_used[e.to] = e
      end
    end
  end

  if dist["home"] == math.huge then
    return nil
  end

  local rev_path = {}
  local rev_edges = {}
  local curr = "home"
  while curr do
    rev_path[#rev_path + 1] = curr
    if edge_used[curr] then
      rev_edges[#rev_edges + 1] = edge_used[curr]
    end
    curr = prev[curr]
  end

  local path = {}
  for i = #rev_path, 1, -1 do
    path[#path + 1] = rev_path[i]
  end

  local total_hunger = 0
  local edge_count = 0
  for i = #rev_edges, 1, -1 do
    local e = rev_edges[i]
    edge_count = edge_count + 1
    if mode == "run" and e.edge_type == "base" then
      total_hunger = total_hunger + e.hunger_run
    end
  end

  return {
    path = path,
    total_cost = dist["home"],
    total_hunger = total_hunger,
    edges = edge_count,
  }
end

local function draw_dashed_line(x1, y1, x2, y2, color, thickness, dash_len, gap_len)
  dash_len = dash_len or 10
  gap_len = gap_len or 7
  local dx, dy = x2 - x1, y2 - y1
  local dist = math.sqrt(dx * dx + dy * dy)
  if dist < 1 then
    return
  end
  local ux, uy = dx / dist, dy / dist
  local pos = 0
  pen(color, thickness or 2)
  while pos < dist do
    local seg_end = math.min(dist, pos + dash_len)
    line(x1 + ux * pos, y1 + uy * pos, x1 + ux * seg_end, y1 + uy * seg_end)
    pos = seg_end + gap_len
  end
end

local function draw_player_marker(x, y, scale)
  scale = scale or 1
  -- little kid head/cap marker
  fullcircle(x, y - 16 * scale, 8 * scale, "#f2c9a0")
  fullpolygon(
    x - 9 * scale, y - 20 * scale,
    x + 9 * scale, y - 20 * scale,
    x, y - 29 * scale,
    "#c94a38"
  )
  pen(CFG.INK, 1.5)
  circle(x, y - 16 * scale, 8 * scale)
end

function world.draw_map(opts)
  opts = opts or {}
  local shift_held = opts.shift_held == true
  local hovered_edge = opts.hovered_edge

  -- subtle trail clearing tint
  ui.fill_rect(24, 94, CFG.W - 48, 402, "#f9f5ea")
  pen("#dcd2b8", 1.5)
  rectangle(24, 94, CFG.W - 48, 402)

  -- base edges
  for _, pair in ipairs(world.BASE) do
    local a = world.NODES[pair[1]]
    local b = world.NODES[pair[2]]
    local is_hot = hovered_edge and
      ((hovered_edge.from == pair[1] and hovered_edge.to == pair[2]) or
       (hovered_edge.from == pair[2] and hovered_edge.to == pair[1]))
    pen(is_hot and CFG.UI_BG or CFG.INK, is_hot and 4 or 2.5)
    line(a.x, a.y, b.x, b.y)
  end

  -- unlocked shortcut edges (dashed)
  for _, sc in ipairs(world.SHORTCUTS) do
    if world.is_shortcut_unlocked(sc.id) then
      local a = world.NODES[sc.a]
      local b = world.NODES[sc.b]
      local is_hot = hovered_edge and
        ((hovered_edge.from == sc.a and hovered_edge.to == sc.b) or
         (hovered_edge.from == sc.b and hovered_edge.to == sc.a))
      draw_dashed_line(a.x, a.y, b.x, b.y, is_hot and CFG.DIAL_OK or "#3b7a57", is_hot and 4 or 3, 11, 7)
    end
  end

  -- build neighbor lookup for current node
  local nbr_map = {}
  if not G.travel then
    for _, nbr in ipairs(world.neighbors(G.node)) do
      nbr_map[nbr.to] = nbr
    end
  end

  -- nodes
  for id, n in pairs(world.NODES) do
    local is_current = (id == G.node) and not G.travel
    local nbr = nbr_map[id]
    local is_home = (id == "home")

    if is_current then
      local pulse = 18 + math.sin(G.frame * 0.12) * 3
      pen(CFG.UI_BG, 2)
      circle(n.x, n.y, pulse)
    elseif nbr then
      pen(nbr.edge_type == "shortcut" and CFG.DIAL_OK or CFG.UI_BG_HOVER, 2.5)
      circle(n.x, n.y, 19)
    end

    local fill_col = is_home and "#e8c574" or (G.visited[id] and "#d8e6d0" or CFG.WHITE)
    fullcircle(n.x, n.y, 14, fill_col)
    pen(CFG.INK, 2)
    circle(n.x, n.y, 14)

    -- node name
    ui.text_center(n.name, n.x, n.y + 20, {
      size = 14,
      weight = is_current and 700 or 600,
      color = CFG.INK,
    })

    -- clickable neighbor cost badge
    if nbr then
      local cost_str
      if nbr.edge_type == "shortcut" then
        cost_str = tostring(nbr.cost_walk) .. "*"
      elseif shift_held then
        cost_str = tostring(nbr.cost_run) .. " (run)"
      else
        cost_str = tostring(nbr.cost_walk)
      end
      ui.text_center(cost_str, n.x, n.y + 36, {
        size = 12,
        weight = 700,
        color = nbr.edge_type == "shortcut" and CFG.DIAL_OK or (shift_held and CFG.HUNGER or CFG.INK),
      })
    end
  end

  -- player position (interpolated during travel, or perched above current node)
  if G.travel then
    local a = world.NODES[G.travel.from]
    local b = world.NODES[G.travel.to]
    local u = math.max(0, math.min(1, (G.frame - G.travel.start_frame) / G.travel.dur_frames))
    local px = a.x + (b.x - a.x) * u
    local py = a.y + (b.y - a.y) * u

    if G.travel.mode == "run" then
      pen("#9e947e", 2)
      line(px - 14, py - 8, px - 26, py - 8)
      line(px - 12, py, px - 22, py)
    end

    draw_player_marker(px, py, 0.95)
  else
    local curr = world.NODES[G.node]
    draw_player_marker(curr.x, curr.y - 12, 0.9)
  end
end

return world