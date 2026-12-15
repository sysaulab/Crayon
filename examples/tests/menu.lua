-- version 1
-- Native menu demo (the menu API is Lua-only).
-- Run with: cargo run -- examples/menu.lua

canvas.speed(0)
text.attributes{ size = 30, weight = 700 }

local function label(message)
  pen("black")
  thickness(4)
  text.at(80, 90)
  text.println(message)
end

local function show(message)
  clear()
  label(message)
end

local grid = false
local grid_item

local tools = menu.add("Tools", {
  { label = "Red ink", on_click = function() pen("red"); show("Ink: red") end },
  { label = "Blue ink", on_click = function() pen("blue"); show("Ink: blue") end },
})

local ink = menu.submenu(tools, "Line width")
for _, width in ipairs{ 2, 4, 8, 12 } do
  menu.item(ink, width .. " px", {
    on_click = function()
      thickness(width)
      show("Line width: " .. width .. " px")
    end,
  })
end

menu.separator(tools)

grid_item = menu.item(tools, "Show grid", {
  checked = grid,
  accelerator = "CmdOrCtrl+G",
  on_click = function()
    grid = not grid
    menu.set_checked(grid_item, grid)
    if grid then
      clear()
      pen("#dddddd")
      thickness(1)
      local w, h = canvas.w(), canvas.h()
      for x = 0, w, 80 do line(x, 0, x, h) end
      for y = 0, h, 80 do line(0, y, w, y) end
      label("Grid: on")
    else
      show("Grid: off")
    end
  end,
})

menu.separator(tools)
menu.item(tools, "Clear page", {
  accelerator = "CmdOrCtrl+K",
  on_click = function() show("Cleared") end,
})

local help_menu = menu.add("Help")
menu.item(help_menu, "About this demo", {
  on_click = function() show("Crayon menu demo — pick something from Tools") end,
})

show("Use the Tools menu (Cmd/Ctrl+G toggles the grid)")
