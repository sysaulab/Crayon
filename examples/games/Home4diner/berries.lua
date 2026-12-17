local CFG = require("config")
local G = require("state")
local ui = require("ui")

local berries = {
  id = "berries",
  title = "Berry Sort",
  node = "meadow",
  physical = false,
  cost = CFG.MINIGAME_COST,
  duration_frames = 30 * CFG.FPS,
  reward = {
    badge = "berries",
    hunger = 1,
    treasure = "berry basket",
  },
}

function berries.init()
  -- 4x3 grid = 12 slots: 8 ripe (red), 4 unripe (green)
  local kinds = {
    "ripe", "ripe", "ripe", "ripe",
    "ripe", "ripe", "ripe", "ripe",
    "unripe", "unripe", "unripe", "unripe",
  }

  -- Fisher-Yates shuffle
  for i = #kinds, 2, -1 do
    local j = math.random(i)
    kinds[i], kinds[j] = kinds[j], kinds[i]
  end

  local cells = {}
  local cols = 4
  local cell_w, cell_h = 130, 95
  local grid_w = cols * cell_w
  local start_x = (CFG.W - grid_w) / 2
  local start_y = 165

  for idx, kind in ipairs(kinds) do
    local c = (idx - 1) % cols
    local r = math.floor((idx - 1) / cols)
    cells[idx] = {
      id = idx,
      kind = kind,
      x = start_x + c * cell_w + cell_w / 2,
      y = start_y + r * cell_h + cell_h / 2,
      r = 26,
      picked = false,
      shake_until = 0,
    }
  end

  return {
    elapsed = 0,
    basket = 0,
    target = 8,
    cells = cells,
  }
end

function berries.update(st)
  st.elapsed = st.elapsed + 1
  if st.basket >= st.target then
    return "success"
  end
  if st.elapsed >= berries.duration_frames then
    return "fail"
  end

  if mouseclick("left") then
    local mx, my = mouse()
    for _, cell in ipairs(st.cells) do
      if not cell.picked then
        local dx = mx - cell.x
        local dy = my - cell.y
        if (dx * dx + dy * dy) <= ((cell.r + 10) * (cell.r + 10)) then
          if cell.kind == "ripe" then
            cell.picked = true
            st.basket = st.basket + 1
            G.toast("Ripe berry! Basket: " .. st.basket .. "/" .. st.target, 1.0)
            if st.basket >= st.target then
              return "success"
            end
          else
            cell.shake_until = G.frame + 18
            st.basket = math.max(0, st.basket - 1)
            G.toast("Unripe green berry! -1 in basket", 1.2)
          end
          break
        end
      end
    end
  end

  return "playing"
end

function berries.draw(st)
  -- Timer bar (top-center below HUD)
  local ratio = math.max(0, 1 - (st.elapsed / berries.duration_frames))
  local bar_w = 340
  local bar_x = (CFG.W - bar_w) / 2
  local bar_y = 104
  ui.fill_rect(bar_x, bar_y, bar_w, 16, "#dfd5be")
  local fill_col = ratio > 0.35 and CFG.DIAL_OK or CFG.DIAL_BAD
  ui.fill_rect(bar_x, bar_y, bar_w * ratio, 16, fill_col)
  pen(CFG.INK, 2)
  rectangle(bar_x, bar_y, bar_w, 16)

  local secs_left = math.max(0, math.ceil((berries.duration_frames - st.elapsed) / CFG.FPS))
  ui.text_center("Time: " .. secs_left .. "s", CFG.W / 2, bar_y + 22, {
    size = 14, weight = 600, color = CFG.INK,
  })

  -- Basket counter (top-right of playfield)
  ui.panel(CFG.W - 210, 98, 186, 44)
  ui.text_center("Basket: " .. st.basket .. " / " .. st.target, CFG.W - 117, 110, {
    size = 18, weight = 700, color = CFG.DIAL_OK,
  })

  -- 4x3 Berry grid
  for _, cell in ipairs(st.cells) do
    local ox = 0
    if G.frame < cell.shake_until then
      ox = math.sin(G.frame * 1.4) * 7
    end
    local cx = cell.x + ox
    local cy = cell.y

    -- subtle tile backing
    ui.fill_rect(cx - 48, cy - 36, 96, 72, cell.picked and "#e8e0cc" or "#fbf8f0")
    pen("#cfc4aa", 1.5)
    rectangle(cx - 48, cy - 36, 96, 72)

    if cell.picked then
      ui.text_center("picked", cx, cy - 8, {
        size = 13, weight = 600, color = "#8b8374",
      })
    else
      local berry_col = (cell.kind == "ripe") and "#c93838" or "#5c9446"
      fullcircle(cx, cy + 4, cell.r, berry_col)
      pen(CFG.INK, 2)
      circle(cx, cy + 4, cell.r)

      -- highlight dot
      fullcircle(cx - 8, cy - 4, 5, "#ffffff")

      -- leaf above berry (3-point triangle)
      fullpolygon(
        cx, cy - cell.r + 2,
        cx + 16, cy - cell.r - 10,
        cx + 8, cy - cell.r + 6,
        "#3f7d36"
      )
      pen(CFG.INK, 1.5)
      polygon(
        cx, cy - cell.r + 2,
        cx + 16, cy - cell.r - 10,
        cx + 8, cy - cell.r + 6
      )
    end
  end
end

return berries