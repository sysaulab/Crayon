local CFG = require("config")
local G = require("state")

local ui = {}

function ui.pips(x, y, count, max, color, r, spacing)
  r = r or 8
  spacing = spacing or 22
  for i = 1, max do
    local px = x + (i - 1) * spacing
    if i <= count then
      fullcircle(px, y, r, color)
    else
      pen(CFG.INK, 2)
      circle(px, y, r)
    end
  end
end

function ui.fill_rect(x, y, w, h, color)
  fullpolygon(x, y, x + w, y, x + w, y + h, x, y + h, color)
end

function ui.text_center(str, cx, y, opts)
  opts = opts or {}
  local w = text.measure(str, opts)
  text.draw(str, cx - w / 2, y, opts)
end

function ui.panel(x, y, w, h, bg)
  ui.fill_rect(x, y, w, h, bg or CFG.PANEL_BG)
  pen(CFG.INK, 2)
  rectangle(x, y, w, h)
end

function ui.button(x, y, w, h, label, opts)
  opts = opts or {}
  local mx, my = mouse()
  local hover = not opts.disabled and mx >= x and mx <= x + w and my >= y and my <= y + h
  local bg = opts.disabled and CFG.UI_DISABLED or (hover and CFG.UI_BG_HOVER or CFG.UI_BG)

  ui.fill_rect(x, y, w, h, bg)
  pen(CFG.INK, 2)
  rectangle(x, y, w, h)

  local label_opts = {
    size = opts.size or 18,
    weight = 600,
    color = opts.disabled and "#cccccc" or CFG.WHITE,
  }
  local _, th = text.measure(label, label_opts)
  local ty = opts.sub and (y + h / 2 - th + 2) or (y + (h - th) / 2)
  ui.text_center(label, x + w / 2, ty, label_opts)

  if opts.sub then
    ui.text_center(opts.sub, x + w / 2, y + h - 20, { size = 12, color = "#dddddd" })
  end

  return hover and mouseclick("left")
end

function ui.draw_toast()
  if not G.message or G.frame >= G.message_until then
    return
  end
  local opts = { size = 18, weight = 600, color = CFG.WHITE }
  local tw, th = text.measure(G.message, opts)
  local pw, ph = tw + 32, th + 16
  local px, py = (CFG.W - pw) / 2, CFG.H - 120
  ui.fill_rect(px, py, pw, ph, CFG.INK)
  text.draw(G.message, px + 16, py + 8, opts)
end

return ui