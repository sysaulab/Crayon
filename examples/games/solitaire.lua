-- version 1
-- solitaire.lua — Klondike solitaire for Crayon
-- Drag a card (or a valid sequence) onto a destination, or click a card and
-- then click where it should go. Double-click sends a card to the best place.
-- Z undo, R new game, M music, S sound, Q quit.
--
-- The flipbook is our off-screen buffer: each frame is composed into the back
-- buffer and presented with flip(), so a dragged stack can be redrawn every
-- frame above the board without leaving trails.

flipon(60)
math.randomseed(os.time())

-- ─── Constants ──────────────────────────────────────────────────────────
local RANK_LABELS = { "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K" }
local SUIT_COLOR = { "#161616", "#c62828", "#c62828", "#161616" }

local BOARD_BG     = "#145a3a"
local HUD_BG       = "#0b3a26"
local SLOT_FILL    = "#0f472f"
local SLOT_BORDER  = "#3f8f6b"
local SLOT_ICON    = "#2f7d5b"
local CARD_FACE    = "#fdfdf6"
local CARD_BORDER  = "#3a3a3a"
local CARD_SHADOW  = "#092a1a"
local CARD_BACK_A  = "#0d2a4a"
local CARD_BACK_B  = "#2d5f8a"
local CARD_BACK_C  = "#7fb3d5"
local GOLD         = "#e6c15a"
local CREAM        = "#f6e7c1"
local GREEN_HL     = "#8be0a0"
local NIGHT        = "#070b1a"

local FIREWORK_COLORS = {
  "#ffd166", "#ff6b6b", "#4ecdc4", "#a78bfa",
  "#f9f871", "#ffffff", "#ff9f1c", "#5ee7ff",
}

-- ─── Layout ─────────────────────────────────────────────────────────────
local W, H = 0, 0
local MARGIN, GAP, HUD_H, HINT_H = 24, 18, 64, 40
local CARD_W, CARD_H = 150, 210
local TOP_Y, TAB_Y, TAB_AREA, FAN_BASE = 0, 0, 0, 0
local COL_X, FOUND_X = {}, {}
local STOCK_X, WASTE_X = 0, 0
local RANK_PX, FACE_PX, HUD_PX, HINT_PX, WIN_PX = 24, 56, 22, 14, 96
local RANK_METRICS, FACE_METRICS = {}, {}

local function refresh_layout()
  local nw, nh = canvas.w(), canvas.h()
  if nw == W and nh == H then return false end
  W, H = nw, nh

  MARGIN = math.max(12, math.floor(H * 0.02))
  GAP = math.max(8, math.floor(W * 0.011))
  HUD_H = math.max(40, math.floor(H * 0.055))
  HINT_H = math.max(26, math.floor(H * 0.034))

  local max_by_width = math.floor((W - 2 * MARGIN - 6 * GAP) / 7)
  CARD_W = math.max(52, math.min(max_by_width, 160))
  CARD_H = math.floor(CARD_W * 1.42)

  local board_w = 7 * CARD_W + 6 * GAP
  local x0 = math.floor((W - board_w) / 2)
  COL_X = {}
  for i = 1, 7 do
    COL_X[i] = x0 + (i - 1) * (CARD_W + GAP)
  end
  STOCK_X, WASTE_X = COL_X[1], COL_X[2]
  FOUND_X = {}
  for i = 1, 4 do
    FOUND_X[i] = COL_X[i + 3]
  end

  TOP_Y = HUD_H + MARGIN
  TAB_Y = TOP_Y + CARD_H + math.max(10, math.floor(H * 0.018))
  local bottom = H - HINT_H - math.max(8, math.floor(H * 0.012))
  TAB_AREA = math.max(CARD_H, bottom - TAB_Y)
  FAN_BASE = math.max(12, math.floor(CARD_H * 0.22))

  RANK_PX = math.max(14, math.floor(CARD_W * 0.17))
  FACE_PX = math.max(24, math.floor(CARD_W * 0.44))
  HUD_PX = math.max(14, math.floor(HUD_H * 0.42))
  HINT_PX = math.max(10, math.floor(HUD_PX * 0.62))
  WIN_PX = math.max(48, math.floor(W * 0.065))

  RANK_METRICS = {}
  for i = 1, #RANK_LABELS do
    local label = RANK_LABELS[i]
    local w, h = text.measure(label, { size = RANK_PX, weight = 700 })
    RANK_METRICS[label] = { w = w, h = h }
  end
  FACE_METRICS = {}
  for _, label in ipairs({ "J", "Q", "K" }) do
    local w, h = text.measure(label, { size = FACE_PX, weight = 700 })
    FACE_METRICS[label] = { w = w, h = h }
  end
  return true
end

refresh_layout()

-- ─── Helpers ────────────────────────────────────────────────────────────
local function clamp(v, lo, hi)
  if v < lo then return lo elseif v > hi then return hi end
  return v
end

local function is_red(card)
  return card.suit == 2 or card.suit == 3
end

local function point_in(px, py, rx, ry, rw, rh)
  return px >= rx and px <= rx + rw and py >= ry and py <= ry + rh
end

local function format_time(sec)
  local total = math.max(0, math.floor(sec))
  local m = math.floor(total / 60)
  local s = total % 60
  return string.format("%02d:%02d", m, s)
end

local function fan_for(n)
  if n <= 1 then return 0 end
  return math.max(0, math.min(FAN_BASE, (TAB_AREA - CARD_H) / (n - 1)))
end

-- ─── Shapes ─────────────────────────────────────────────────────────────
local function fill_disc(cx, cy, r, color)
  if r <= 0 then return end
  pen(color, 1)
  local steps = math.max(4, math.floor(r * 1.5))
  local sh = (2 * r) / steps
  for i = 0, steps - 1 do
    local y = cy - r + i * sh
    local dy = y + sh * 0.5 - cy
    local half = math.sqrt(math.max(0, r * r - dy * dy))
    if half > 0.5 then
      fullrectangle(
        math.floor(cx - half), math.floor(y),
        math.ceil(half * 2), math.ceil(sh) + 1
      )
    end
  end
end

local function triangle_up(cx, top, bottom, half_base, color)
  local h = bottom - top
  if h <= 0 then return end
  pen(color, 1)
  local steps = math.max(4, math.floor(h))
  local sh = h / steps
  for i = 0, steps - 1 do
    local t = (i + 1) / steps
    local half = half_base * t
    fullrectangle(
      math.floor(cx - half), math.floor(top + i * sh),
      math.ceil(half * 2), math.ceil(sh) + 1
    )
  end
end

local function triangle_down(cx, top, bottom, half_base, color)
  local h = bottom - top
  if h <= 0 then return end
  pen(color, 1)
  local steps = math.max(4, math.floor(h))
  local sh = h / steps
  for i = 0, steps - 1 do
    local t = 1 - (i + 1) / steps
    local half = half_base * t
    fullrectangle(
      math.floor(cx - half), math.floor(top + i * sh),
      math.ceil(half * 2), math.ceil(sh) + 1
    )
  end
end

local function fill_diamond(cx, cy, w, h, color)
  pen(color, 1)
  local steps = math.max(4, math.floor(h))
  local sh = h / steps
  for i = 0, steps - 1 do
    local t = 1 - math.abs(((i + 0.5) / steps) * 2 - 1)
    local half = (w * 0.5) * t
    fullrectangle(
      math.floor(cx - half), math.floor(cy - h * 0.5 + i * sh),
      math.ceil(half * 2), math.ceil(sh) + 1
    )
  end
end

local function draw_suit(suit, cx, cy, size, color)
  local r = size * 0.5
  if suit == 1 then -- spade
    triangle_up(cx, cy - r, cy + r * 0.55, r * 0.85, color)
    fill_disc(cx - r * 0.55, cy + r * 0.35, r * 0.55, color)
    fill_disc(cx + r * 0.55, cy + r * 0.35, r * 0.55, color)
    pen(color, 1)
    fullrectangle(
      math.floor(cx - r * 0.16), math.floor(cy + r * 0.35),
      math.ceil(r * 0.32), math.ceil(r * 0.75)
    )
  elseif suit == 2 then -- heart
    fill_disc(cx - r * 0.45, cy - r * 0.25, r * 0.55, color)
    fill_disc(cx + r * 0.45, cy - r * 0.25, r * 0.55, color)
    triangle_down(cx, cy - r * 0.05, cy + r, r * 0.95, color)
  elseif suit == 3 then -- diamond
    fill_diamond(cx, cy, r * 1.55, r * 2.0, color)
  else -- club
    fill_disc(cx, cy - r * 0.45, r * 0.50, color)
    fill_disc(cx - r * 0.55, cy + r * 0.25, r * 0.50, color)
    fill_disc(cx + r * 0.55, cy + r * 0.25, r * 0.50, color)
    pen(color, 1)
    fullrectangle(
      math.floor(cx - r * 0.16), math.floor(cy + r * 0.20),
      math.ceil(r * 0.32), math.ceil(r * 0.9)
    )
  end
end

local function stroke_rect(x, y, w, h, color, t)
  pen(color, 1)
  fullrectangle(x, y, w, t)
  fullrectangle(x, y + h - t, w, t)
  fullrectangle(x, y, t, h)
  fullrectangle(x + w - t, y, t, h)
end

-- ─── State ──────────────────────────────────────────────────────────────
local stock, waste, foundations, tableau = {}, {}, { {}, {}, {}, {} }, {}
local history = {}
local moves, elapsed, timer_started = 0, 0, false
local state = "playing" -- playing | win
local selection = nil
local drag = nil -- active/candidate drag: {cards, source, pile, index, ...}
local message, message_timer = nil, 0
local last_click_x, last_click_y, double_timer = -999, -999, 0
local clock = 0

local fireworks, stars = {}, {}
local win_elapsed, firework_timer, win_note_i = 0, 0, 1
local WIN_NOTES = {
  { 0.00, "C5", 0.18 }, { 0.15, "E5", 0.18 },
  { 0.30, "G5", 0.20 }, { 0.45, "C6", 0.45 },
}

-- ─── Persistent options and audio ───────────────────────────────────────
-- `setting("solitaire")` keeps preferences and best scores between runs.
local options = {}
do
  local ok, saved = pcall(setting, "solitaire")
  if ok and type(saved) == "table" then options = saved end
end

local function option_number(key, default, lo, hi)
  local v = options[key]
  if type(v) == "number" and v == v and v >= lo and v <= hi then
    return v
  end
  return default
end

local sound_enabled = options.sound ~= false
local music_enabled = options.music ~= false
local sound_volume = option_number("sound_volume", 0.75, 0.0, 1.5)
local music_volume = option_number("music_volume", 0.75, 0.0, 1.5)
local draw_count = (options.draw == 3) and 3 or 1

local function save_options()
  options.sound = sound_enabled
  options.music = music_enabled
  options.sound_volume = sound_volume
  options.music_volume = music_volume
  options.draw = draw_count
  pcall(setting, "solitaire", options)
end

-- Best results are tracked separately for draw-one and draw-three games.
local best_moves, best_time
local function load_best()
  local bm = options["best_moves_" .. draw_count]
  local bt = options["best_time_" .. draw_count]
  best_moves = (type(bm) == "number" and bm > 0) and math.floor(bm) or nil
  best_time = (type(bt) == "number" and bt > 0) and bt or nil
end
load_best()

local best_item = nil
local sound_item, music_item, draw1_item, draw3_item = nil, nil, nil, nil
local sound_volume_items, music_volume_items = {}, {}
local VOLUME_PRESETS = { 0.25, 0.5, 0.75, 1.0 }
local refresh_menu_checks = nil

local function best_text()
  if best_moves then
    local t = best_time and format_time(best_time) or "--:--"
    return string.format("Best (%d-card draw): %d moves, %s",
      draw_count, best_moves, t)
  end
  return string.format("Best (%d-card draw): no wins yet", draw_count)
end

local function update_best_item()
  if best_item then pcall(menu.set_label, best_item, best_text()) end
end

local function record_best()
  if not best_moves or moves < best_moves then
    best_moves = moves
    options["best_moves_" .. draw_count] = moves
  end
  if not best_time or elapsed < best_time then
    best_time = elapsed
    options["best_time_" .. draw_count] = elapsed
  end
  save_options()
  update_best_item()
end

local function load_first_sound(paths)
  for _, path in ipairs(paths) do
    local ok, id = pcall(sound.load, path)
    if ok and id then return id end
  end
  return nil
end

local click_sound = load_first_sound({ "solitaire.click.wav" })
local pop_sound = load_first_sound({ "solitaire.pop.wav" })

local function play_effect(id, pitch, volume)
  if not sound_enabled or not id then return end
  pcall(sound.play, id, {
    volume = clamp(volume or sound_volume, 0.0, 2.0),
    pitch = pitch or 1.0,
  })
end

local function play_click()
  play_effect(click_sound, 1.0, sound_volume * 0.7)
end

local function play_place()
  play_effect(pop_sound, 1.0, sound_volume * 0.8)
end

local function play_pick()
  play_effect(click_sound, 1.2, sound_volume * 0.5)
end

local function play_invalid()
  play_effect(click_sound, 0.62, sound_volume * 0.8)
end

local MUSIC_PATHS = { "solitaire.mid" }
local music_loaded = false

local function ensure_music()
  if music_loaded then return true end
  for _, path in ipairs(MUSIC_PATHS) do
    local ok = pcall(music.load, path)
    if ok then
      music_loaded = true
      pcall(music.loop, true)
      return true
    end
  end
  return false
end

local function apply_music_volume()
  pcall(music.volume, math.min(music_volume, 2.0))
end

local function apply_music()
  apply_music_volume()
  if music_enabled then
    if ensure_music() then pcall(music.play) end
  else
    pcall(music.pause)
  end
end

local function set_sound(enabled)
  sound_enabled = enabled
  save_options()
  if refresh_menu_checks then refresh_menu_checks() end
  if enabled then play_click() end
end

local function set_music(enabled)
  music_enabled = enabled
  if enabled and not ensure_music() then
    music_enabled = false
    message = "Music file not found"
    message_timer = 1.6
  end
  save_options()
  if refresh_menu_checks then refresh_menu_checks() end
  if music_enabled then
    pcall(music.play)
    play_click()
  else
    pcall(music.pause)
  end
end

local function set_sound_volume(value)
  sound_volume = value
  save_options()
  if refresh_menu_checks then refresh_menu_checks() end
  play_click()
end

local function set_music_volume(value)
  music_volume = value
  save_options()
  apply_music_volume()
  if refresh_menu_checks then refresh_menu_checks() end
  play_click()
end

refresh_menu_checks = function()
  if sound_item then pcall(menu.set_checked, sound_item, sound_enabled) end
  if music_item then pcall(menu.set_checked, music_item, music_enabled) end
  if draw1_item then pcall(menu.set_checked, draw1_item, draw_count == 1) end
  if draw3_item then pcall(menu.set_checked, draw3_item, draw_count == 3) end
  for i, item in ipairs(sound_volume_items) do
    pcall(menu.set_checked, item, math.abs(sound_volume - VOLUME_PRESETS[i]) < 0.01)
  end
  for i, item in ipairs(music_volume_items) do
    pcall(menu.set_checked, item, math.abs(music_volume - VOLUME_PRESETS[i]) < 0.01)
  end
  update_best_item()
end

-- ─── Card drawing ───────────────────────────────────────────────────────
local function draw_card_face(card, x, y)
  local color = SUIT_COLOR[card.suit]
  pen(CARD_SHADOW, 1)
  fullrectangle(x + 3, y + 3, CARD_W, CARD_H)
  pen(CARD_FACE, 1)
  fullrectangle(x, y, CARD_W, CARD_H)
  stroke_rect(x, y, CARD_W, CARD_H, CARD_BORDER, 2)

  local label = RANK_LABELS[card.rank]
  local m = RANK_METRICS[label]
  text.draw(label, x + 6, y + 4, { size = RANK_PX, weight = 700, color = color })
  local rank_w = m and m.w or RANK_PX * 0.6
  draw_suit(
    card.suit,
    x + 6 + rank_w + RANK_PX * 0.45,
    y + 4 + RANK_PX * 0.55,
    RANK_PX * 0.8,
    color
  )

  local cx, cy = x + CARD_W * 0.5, y + CARD_H * 0.5
  if card.rank >= 11 then
    local fm = FACE_METRICS[label]
    local fw = fm and fm.w or FACE_PX * 0.6
    text.draw(
      label, cx - fw * 0.5, cy - FACE_PX * 0.62,
      { size = FACE_PX, weight = 700, color = color }
    )
    draw_suit(card.suit, cx, cy + CARD_H * 0.18, CARD_W * 0.24, color)
  else
    draw_suit(card.suit, cx, cy, CARD_W * 0.42, color)
  end
end

local function draw_card_back(x, y)
  pen(CARD_SHADOW, 1)
  fullrectangle(x + 3, y + 3, CARD_W, CARD_H)
  pen(CARD_BACK_A, 1)
  fullrectangle(x, y, CARD_W, CARD_H)
  pen(CARD_BACK_B, 1)
  fullrectangle(x + 4, y + 4, CARD_W - 8, CARD_H - 8)
  stroke_rect(x + 6, y + 6, CARD_W - 12, CARD_H - 12, GOLD, 1)
  fill_diamond(x + CARD_W * 0.5, y + CARD_H * 0.5, CARD_W * 0.48, CARD_H * 0.44, CARD_BACK_C)
  fill_diamond(x + CARD_W * 0.5, y + CARD_H * 0.5, CARD_W * 0.28, CARD_H * 0.26, CARD_BACK_A)
end

local function draw_slot(x, y, kind, suit)
  pen(SLOT_FILL, 1)
  fullrectangle(x, y, CARD_W, CARD_H)
  stroke_rect(x, y, CARD_W, CARD_H, SLOT_BORDER, 2)

  local cx, cy = x + CARD_W * 0.5, y + CARD_H * 0.5
  if kind == "foundation" then
    draw_suit(suit, cx, cy - CARD_H * 0.03, CARD_W * 0.34, SLOT_ICON)
    text.draw("A", x + 7, y + 5, { size = RANK_PX, weight = 700, color = SLOT_ICON })
  elseif kind == "stock" then
    local label = "STOCK"
    local w = text.measure(label, { size = HINT_PX, weight = 700 })
    text.draw(label, cx - w * 0.5, cy - HINT_PX * 0.5,
      { size = HINT_PX, weight = 700, color = SLOT_ICON })
  elseif kind == "waste" then
    local label = "WASTE"
    local w = text.measure(label, { size = HINT_PX, weight = 700 })
    text.draw(label, cx - w * 0.5, cy - HINT_PX * 0.5,
      { size = HINT_PX, weight = 700, color = SLOT_ICON })
  end
end

-- ─── History ────────────────────────────────────────────────────────────
local function copy_card(card)
  return { rank = card.rank, suit = card.suit, face = card.face }
end

local function copy_pile(pile)
  local out = {}
  for i = 1, #pile do out[i] = copy_card(pile[i]) end
  return out
end

local function snapshot()
  return {
    stock = copy_pile(stock),
    waste = copy_pile(waste),
    foundations = {
      copy_pile(foundations[1]), copy_pile(foundations[2]),
      copy_pile(foundations[3]), copy_pile(foundations[4]),
    },
    tableau = {
      copy_pile(tableau[1]), copy_pile(tableau[2]), copy_pile(tableau[3]),
      copy_pile(tableau[4]), copy_pile(tableau[5]), copy_pile(tableau[6]),
      copy_pile(tableau[7]),
    },
    moves = moves,
  }
end

local function push_history()
  history[#history + 1] = snapshot()
  if #history > 400 then table.remove(history, 1) end
end

-- ─── Rules ──────────────────────────────────────────────────────────────
local function can_place_foundation(card)
  return #foundations[card.suit] == card.rank - 1
end

local function can_place_tableau(card, pile)
  if #pile == 0 then return card.rank == 13 end
  local top = pile[#pile]
  return top.face
    and top.rank == card.rank + 1
    and is_red(top) ~= is_red(card)
end

local function valid_sequence(pile, index)
  if index < 1 or index > #pile then return false end
  if not pile[index].face then return false end
  for i = index, #pile - 1 do
    local a, b = pile[i], pile[i + 1]
    if not b.face or a.rank ~= b.rank + 1 or is_red(a) == is_red(b) then
      return false
    end
  end
  return true
end

local function reveal_top(pile)
  if #pile > 0 then pile[#pile].face = true end
end

local function all_won()
  for i = 1, 4 do
    if #foundations[i] ~= 13 then return false end
  end
  return true
end

-- ─── Win / fireworks state (init_win is used by check_win) ──────────────
local function init_stars()
  stars = {}
  for i = 1, 140 do
    stars[i] = {
      x = math.random() * W,
      y = math.random() * H,
      phase = math.random() * math.pi * 2,
      size = math.random() < 0.22 and 2 or 1,
    }
  end
end

local function init_win()
  state = "win"
  selection = nil
  drag = nil
  win_elapsed = 0
  firework_timer = 0
  win_note_i = 1
  fireworks = {}
  init_stars()
  record_best()
end

local function check_win()
  if state == "playing" and all_won() then
    init_win()
  end
end

local function commit_move(quiet)
  if not quiet then play_place() end
  moves = moves + 1
  timer_started = true
  selection = nil
  drag = nil
  message = nil
  check_win()
end

local function table_destination(card, exclude)
  local empty = nil
  for p = 1, 7 do
    if p ~= exclude then
      local pile = tableau[p]
      if #pile > 0 then
        if can_place_tableau(card, pile) then return p end
      elseif card.rank == 13 and not empty then
        empty = p
      end
    end
  end
  return empty
end

local function move_waste_to_foundation()
  local card = waste[#waste]
  if not card or not can_place_foundation(card) then return false end
  push_history()
  table.remove(waste)
  local f = foundations[card.suit]
  f[#f + 1] = card
  commit_move()
  return true
end

local function move_tableau_to_foundation(p, index)
  local pile = tableau[p]
  if index ~= #pile then return false end
  local card = pile[index]
  if not card or not can_place_foundation(card) then return false end
  push_history()
  table.remove(pile)
  reveal_top(pile)
  local f = foundations[card.suit]
  f[#f + 1] = card
  commit_move()
  return true
end

local function move_waste_to_tableau(dst)
  local card = waste[#waste]
  if not card or not can_place_tableau(card, tableau[dst]) then return false end
  push_history()
  table.remove(waste)
  local pile = tableau[dst]
  pile[#pile + 1] = card
  commit_move()
  return true
end

local function move_tableau_to_tableau(src, index, dst)
  local pile = tableau[src]
  if src == dst or not valid_sequence(pile, index) then return false end
  if not can_place_tableau(pile[index], tableau[dst]) then return false end
  push_history()
  local moving = {}
  for i = index, #pile do moving[#moving + 1] = pile[i] end
  for i = #pile, index, -1 do table.remove(pile) end
  local target = tableau[dst]
  for i = 1, #moving do target[#target + 1] = moving[i] end
  reveal_top(pile)
  commit_move()
  return true
end

local function draw_stock()
  if #stock > 0 then
    push_history()
    for _ = 1, draw_count do
      if #stock == 0 then break end
      local card = table.remove(stock)
      card.face = true
      waste[#waste + 1] = card
    end
    play_click()
    commit_move(true)
  elseif #waste > 0 then
    push_history()
    while #waste > 0 do
      local card = table.remove(waste)
      card.face = false
      stock[#stock + 1] = card
    end
    play_click()
    commit_move(true)
  else
    message = "Stock and waste are empty"
    message_timer = 1.2
    play_invalid()
  end
end

local function undo()
  if #history == 0 then
    message = "Nothing to undo"
    message_timer = 1.2
    play_invalid()
    return
  end
  local snap = table.remove(history)
  stock, waste = snap.stock, snap.waste
  foundations, tableau = snap.foundations, snap.tableau
  moves = snap.moves
  selection = nil
  drag = nil
  play_click()
  message = "Move undone"
  message_timer = 1.0
  if state == "win" then
    state = "playing"
    fireworks = {}
  end
end

-- ─── Dealing ────────────────────────────────────────────────────────────
local function new_game()
  local deck = {}
  for suit = 1, 4 do
    for rank = 1, 13 do
      deck[#deck + 1] = { rank = rank, suit = suit, face = false }
    end
  end
  for i = #deck, 2, -1 do
    local j = math.random(i)
    deck[i], deck[j] = deck[j], deck[i]
  end

  tableau = {}
  for i = 1, 7 do tableau[i] = {} end
  for i = 1, 7 do
    for j = 1, i do
      local card = table.remove(deck)
      card.face = (j == i)
      tableau[i][j] = card
    end
  end
  stock = deck
  waste = {}
  foundations = { {}, {}, {}, {} }

  history = {}
  moves = 0
  elapsed = 0
  timer_started = false
  state = "playing"
  selection = nil
  drag = nil
  message = nil
  message_timer = 0
  double_timer = 0
  fireworks = {}
  win_elapsed = 0
  play_effect(pop_sound, 0.85, sound_volume * 0.6)
end

-- ─── Hit testing & selection ────────────────────────────────────────────
local function hit_test(mx, my)
  if point_in(mx, my, STOCK_X, TOP_Y, CARD_W, CARD_H) then
    return { kind = "stock" }
  end
  if point_in(mx, my, WASTE_X, TOP_Y, CARD_W, CARD_H) then
    return { kind = "waste" }
  end
  for i = 1, 4 do
    if point_in(mx, my, FOUND_X[i], TOP_Y, CARD_W, CARD_H) then
      return { kind = "foundation", index = i }
    end
  end
  for p = 1, 7 do
    local x = COL_X[p]
    if mx >= x and mx <= x + CARD_W then
      local pile = tableau[p]
      if #pile == 0 then
        if my >= TAB_Y and my <= TAB_Y + CARD_H then
          return { kind = "tableau", pile = p, card = nil }
        end
      else
        local fan = fan_for(#pile)
        for i = #pile, 1, -1 do
          local y = TAB_Y + (i - 1) * fan
          local bottom = (i == #pile) and (y + CARD_H) or (TAB_Y + i * fan)
          if my >= y and my < bottom then
            return { kind = "tableau", pile = p, card = i }
          end
        end
      end
    end
  end
  return nil
end

local function selection_cards()
  if not selection then return nil end
  if selection.source == "waste" then
    local card = waste[#waste]
    if card then return { card }, 0 end
    return nil
  end
  local pile = tableau[selection.pile]
  if not pile then return nil end
  local cards = {}
  for i = selection.index, #pile do cards[#cards + 1] = pile[i] end
  if #cards == 0 then return nil end
  return cards, selection.pile
end

local function auto_move(hit)
  if not hit then return false end
  if hit.kind == "waste" then
    local card = waste[#waste]
    if not card then return false end
    if move_waste_to_foundation() then return true end
    local dst = table_destination(card, nil)
    if dst then return move_waste_to_tableau(dst) end
    return false
  elseif hit.kind == "tableau" then
    local p, index = hit.pile, hit.card
    local pile = tableau[p]
    if not index or not pile[index] or not valid_sequence(pile, index) then
      return false
    end
    local card = pile[index]
    if index == #pile and move_tableau_to_foundation(p, index) then
      return true
    end
    local dst = table_destination(card, p)
    if dst then return move_tableau_to_tableau(p, index, dst) end
    return false
  end
  return false
end

local function move_selection_to_tableau(dst)
  if not selection then return false end
  if selection.source == "waste" then
    return move_waste_to_tableau(dst)
  end
  return move_tableau_to_tableau(selection.pile, selection.index, dst)
end

local function move_selection_to_foundation(foundation_index)
  if not selection then return false end
  if selection.source == "waste" then
    local card = waste[#waste]
    if not card or card.suit ~= foundation_index then return false end
    return move_waste_to_foundation()
  end
  local pile = tableau[selection.pile]
  if selection.index ~= #pile then return false end
  local card = pile[selection.index]
  if not card or card.suit ~= foundation_index then return false end
  return move_tableau_to_foundation(selection.pile, selection.index)
end

local function single_click(mx, my)
  local hit = hit_test(mx, my)
  if not hit then
    selection = nil
    return
  end

  if hit.kind == "stock" then
    selection = nil
    draw_stock()
    return
  end

  if hit.kind == "waste" then
    if selection and selection.source == "waste" then
      selection = nil
    elseif #waste > 0 then
      selection = { source = "waste" }
      play_pick()
    else
      selection = nil
    end
    return
  end

  if hit.kind == "foundation" then
    if selection and move_selection_to_foundation(hit.index) then
      return
    end
    selection = nil
    return
  end

  if hit.kind == "tableau" then
    local p = hit.pile
    if selection then
      if selection.source == "tableau" and selection.pile == p
        and hit.card and hit.card >= selection.index then
        selection = nil
        return
      end
      if move_selection_to_tableau(p) then return end
    end

    local pile = tableau[p]
    if hit.card then
      local card = pile[hit.card]
      if card and card.face and valid_sequence(pile, hit.card) then
        selection = { source = "tableau", pile = p, index = hit.card }
        play_pick()
      else
        selection = nil
      end
    else
      selection = nil
    end
  end
end

-- ─── Drag and drop ──────────────────────────────────────────────────────
local function column_at(mx, my)
  if my < TAB_Y or my > H - HINT_H then return nil end
  for p = 1, 7 do
    if mx >= COL_X[p] and mx <= COL_X[p] + CARD_W then return p end
  end
  return nil
end

local function selection_card_pos()
  if not selection then return nil end
  if selection.source == "waste" then return WASTE_X, TOP_Y end
  local pile = tableau[selection.pile]
  if not pile or #pile == 0 then return nil end
  return COL_X[selection.pile], TAB_Y + (selection.index - 1) * fan_for(#pile)
end

local function begin_drag_candidate()
  local cards = selection_cards()
  local x, y = selection_card_pos()
  if not cards or not x then
    drag = nil
    return
  end
  local mx, my = mouse()
  drag = {
    source = selection.source,
    pile = selection.pile,
    index = selection.index,
    cards = cards,
    grab_x = mx - x,
    grab_y = my - y,
    press_x = mx,
    press_y = my,
    x = x,
    y = y,
    active = false,
  }
end

local function finish_drag(mx, my)
  if not drag or not drag.cards or #drag.cards == 0 then return end

  local hit = hit_test(mx, my)
  local target_pile = (hit and hit.kind == "tableau") and hit.pile or column_at(mx, my)

  -- The move helpers read `selection`; point it at the dragged group.
  selection = { source = drag.source, pile = drag.pile, index = drag.index }

  local moved, attempted = false, false
  if hit and hit.kind == "foundation" then
    attempted = true
    if #drag.cards == 1 then
      moved = move_selection_to_foundation(hit.index)
    end
  elseif target_pile and not (drag.source == "tableau" and drag.pile == target_pile) then
    attempted = true
    moved = move_selection_to_tableau(target_pile)
  end

  if not moved and attempted then
    play_invalid()
    message = "That card cannot go there"
    message_timer = 0.9
  end
  drag = nil
end

local function update_drag()
  if not drag then return end
  if not window.focused() then
    drag = nil
    return
  end

  local down = mousedown("left")
  local mx, my = mouse()
  if down then
    if not drag.active then
      local dx, dy = mx - drag.press_x, my - drag.press_y
      if dx * dx + dy * dy >= 49 then
        drag.active = true
      end
    end
    if drag.active then
      drag.x = clamp(mx - drag.grab_x, -CARD_W * 0.4, W - CARD_W * 0.6)
      drag.y = clamp(my - drag.grab_y, -CARD_H * 0.4, H - CARD_H * 0.6)
    end
  else
    if drag.active then finish_drag(mx, my) end
    drag = nil
  end
end

local function handle_click()
  drag = nil
  local mx, my = mouse()
  local dbl = double_timer > 0
    and math.abs(mx - last_click_x) <= 16
    and math.abs(my - last_click_y) <= 16

  if dbl then
    local hit = hit_test(mx, my)
    if hit and (hit.kind == "waste" or hit.kind == "tableau") then
      if not auto_move(hit) then
        message = "No automatic move for that card"
        message_timer = 1.0
        play_invalid()
      end
      double_timer = 0
      last_click_x, last_click_y = mx, my
      return
    elseif hit and hit.kind == "stock" then
      -- The first click already drew; don't draw twice.
      double_timer = 0
      last_click_x, last_click_y = mx, my
      return
    end
  end

  local before_moves = moves
  single_click(mx, my)
  last_click_x, last_click_y = mx, my
  double_timer = 0.34

  -- Clicking an already-selected card deselects it. Restore that selection so
  -- the same press-and-hold gesture can still drag the card.
  if moves == before_moves and not selection then
    local hit = hit_test(mx, my)
    if hit and hit.kind == "waste" and #waste > 0 then
      selection = { source = "waste" }
    elseif hit and hit.kind == "tableau" and hit.card then
      local pile = tableau[hit.pile]
      local card = pile[hit.card]
      if card and card.face and valid_sequence(pile, hit.card) then
        selection = { source = "tableau", pile = hit.pile, index = hit.card }
      end
    end
  end

  begin_drag_candidate()
end

-- ─── Rendering: board ───────────────────────────────────────────────────
local function draw_stock_pile()
  if #stock == 0 then
    draw_slot(STOCK_X, TOP_Y, "stock")
    return
  end
  local layers = math.min(3, #stock)
  for i = layers, 1, -1 do
    local off = (i - 1) * 4
    draw_card_back(STOCK_X - off, TOP_Y - off)
  end
end

local function draw_waste_pile()
  local top_hidden = drag and drag.active and drag.source == "waste"
  local last = #waste - (top_hidden and 1 or 0)
  if last <= 0 then
    draw_slot(WASTE_X, TOP_Y, "waste")
    return
  end
  local start = math.max(1, last - 2)
  for i = start, last do
    local off = (last - i) * 5
    draw_card_face(waste[i], WASTE_X - off, TOP_Y)
  end
end

local function draw_foundations()
  for i = 1, 4 do
    local pile = foundations[i]
    if #pile == 0 then
      draw_slot(FOUND_X[i], TOP_Y, "foundation", i)
    else
      draw_card_face(pile[#pile], FOUND_X[i], TOP_Y)
    end
  end
end

local function draw_tableau()
  for p = 1, 7 do
    local pile = tableau[p]
    local x = COL_X[p]
    local visible = #pile
    if drag and drag.active and drag.source == "tableau" and drag.pile == p then
      visible = drag.index - 1
    end
    if visible <= 0 then
      draw_slot(x, TAB_Y, "tableau")
    else
      local fan = fan_for(#pile)
      for i = 1, visible do
        local y = TAB_Y + (i - 1) * fan
        if pile[i].face then
          draw_card_face(pile[i], x, y)
        else
          draw_card_back(x, y)
        end
      end
    end
  end
end

local function selection_bounds()
  if not selection then return nil end
  if selection.source == "waste" then
    return WASTE_X, TOP_Y, CARD_W, CARD_H
  end
  local pile = tableau[selection.pile]
  if not pile or #pile == 0 then return nil end
  local fan = fan_for(#pile)
  local x = COL_X[selection.pile]
  local y = TAB_Y + (selection.index - 1) * fan
  local h = (#pile - selection.index) * fan + CARD_H
  return x, y, CARD_W, h
end

local function draw_selection()
  if drag and drag.active then return end
  local x, y, w, h = selection_bounds()
  if not x then return end
  stroke_rect(x - 3, y - 3, w + 6, h + 6, GOLD, 3)
end

local function draw_destination_hints()
  local cards = selection_cards()
  if not cards or #cards == 0 then return end
  local card = cards[1]
  if #cards == 1 and can_place_foundation(card) then
    stroke_rect(FOUND_X[card.suit] - 3, TOP_Y - 3, CARD_W + 6, CARD_H + 6, GREEN_HL, 3)
  end
  for p = 1, 7 do
    if not (selection.source == "tableau" and selection.pile == p) then
      if can_place_tableau(card, tableau[p]) then
        local fan = fan_for(#tableau[p])
        local y = (#tableau[p] == 0) and TAB_Y
          or (TAB_Y + (#tableau[p] - 1) * fan)
        stroke_rect(COL_X[p] - 3, y - 3, CARD_W + 6, CARD_H + 6, GREEN_HL, 3)
      end
    end
  end
end

local function draw_hud()
  pen(HUD_BG, 1)
  fullrectangle(0, 0, W, HUD_H)
  pen(GOLD, 1)
  fullrectangle(0, HUD_H - 2, W, 2)

  local ty = math.floor((HUD_H - HUD_PX * 1.25) * 0.5)
  text.draw("SOLITAIRE", MARGIN, ty,
    { size = HUD_PX, weight = 800, color = GOLD })
  draw_suit(2, MARGIN + HUD_PX * 6.2, ty + HUD_PX * 0.75, HUD_PX * 0.9, "#d64a4a")

  local time_str = "TIME " .. format_time(elapsed)
  local moves_str = "MOVES " .. moves
  local time_w = text.measure(time_str, { size = HUD_PX, weight = 700 })
  local moves_w = text.measure(moves_str, { size = HUD_PX, weight = 700 })
  local right = W - MARGIN
  text.draw(time_str, right - time_w, ty,
    { size = HUD_PX, weight = 700, color = CREAM })
  text.draw(moves_str, right - time_w - 30 - moves_w, ty,
    { size = HUD_PX, weight = 700, color = CREAM })

  pen(HUD_BG, 1)
  fullrectangle(0, H - HINT_H, W, HINT_H)
  pen(GOLD, 1)
  fullrectangle(0, H - HINT_H, W, 2)
  local hint = "CLICK STOCK TO DRAW    DRAG OR CLICK A CARD    Z UNDO    R NEW GAME    M MUSIC    S SOUND    Q QUIT"
  local hint_w = text.measure(hint, { size = HINT_PX, weight = 700 })
  text.draw(hint, (W - hint_w) * 0.5, H - HINT_H + (HINT_H - HINT_PX * 1.25) * 0.5,
    { size = HINT_PX, weight = 700, color = CREAM })
end

local function draw_toast()
  if not message or message_timer <= 0 then return end
  local size = math.floor(HUD_PX * 0.8)
  local mw = text.measure(message, { size = size, weight = 700 })
  local x = (W - mw) * 0.5
  local y = H - HINT_H - size * 2.2
  pen("#08251a", 1)
  fullrectangle(x - 14, y - 8, mw + 28, size * 1.6 + 16)
  text.draw(message, x, y, { size = size, weight = 700, color = GOLD })
end

local function drag_fan()
  if not drag or not drag.cards or #drag.cards <= 1 then return 0 end
  return math.min(FAN_BASE, math.max(10, math.floor(CARD_H * 0.28)))
end

local function draw_dragged()
  if not (drag and drag.active and drag.cards) then return end
  local fan = drag_fan()
  local x, y = drag.x, drag.y
  for i = 1, #drag.cards do
    draw_card_face(drag.cards[i], x, y + (i - 1) * fan)
  end
  local h = (#drag.cards - 1) * fan + CARD_H
  stroke_rect(x - 3, y - 3, CARD_W + 6, h + 6, GOLD, 3)
end

local function render_playing()
  clear()
  pen(BOARD_BG, 1)
  fullrectangle(0, 0, W, H)

  local draw_label = "DRAW " .. draw_count
  local draw_w = text.measure(draw_label, { size = HINT_PX, weight = 700 })
  text.draw(
    draw_label,
    COL_X[3] + CARD_W * 0.5 - draw_w * 0.5,
    TOP_Y + CARD_H * 0.5 - HINT_PX * 0.5,
    { size = HINT_PX, weight = 700, color = SLOT_ICON }
  )

  draw_stock_pile()
  draw_waste_pile()
  draw_foundations()
  draw_tableau()
  draw_selection()
  draw_destination_hints()
  draw_hud()
  draw_toast()
  draw_dragged()
end

-- ─── Fireworks ──────────────────────────────────────────────────────────
local function spawn_burst(x, y)
  local base = FIREWORK_COLORS[math.random(#FIREWORK_COLORS)]
  local count = 72 + math.floor(math.random() * 36)
  for i = 1, count do
    local angle = math.random() * math.pi * 2
    local speed = 150 + math.random() * 390
    local life = 0.8 + math.random() * 1.0
    fireworks[#fireworks + 1] = {
      x = x, y = y,
      vx = math.cos(angle) * speed,
      vy = math.sin(angle) * speed,
      life = life, max_life = life,
      size = 2.5 + math.random() * 3.0,
      color = base,
      gravity = 60 + math.random() * 70,
    }
  end
  for i = 1, 14 do
    local angle = math.random() * math.pi * 2
    local speed = 110 + math.random() * 250
    local life = 0.5 + math.random() * 0.6
    fireworks[#fireworks + 1] = {
      x = x, y = y,
      vx = math.cos(angle) * speed,
      vy = math.sin(angle) * speed,
      life = life, max_life = life,
      size = 2 + math.random() * 3,
      color = (i % 2 == 0) and "#ffffff" or "#ffd166",
      gravity = 70,
    }
  end
  -- short, bright flash at the burst centre
  for i = 1, 6 do
    fireworks[#fireworks + 1] = {
      x = x, y = y,
      vx = (math.random() - 0.5) * 60,
      vy = (math.random() - 0.5) * 60,
      life = 0.10 + math.random() * 0.08,
      max_life = 0.18,
      size = 7 + math.random() * 5,
      color = "#fff3c4",
      gravity = 0,
    }
  end
end

local function update_fireworks(dt)
  win_elapsed = win_elapsed + dt

  -- Opening volley: fill the whole sky as soon as the win appears.
  if win_elapsed <= dt + 0.001 then
    for i = 1, 5 do
      spawn_burst(
        W * (0.12 + 0.18 * (i - 1)),
        H * (0.18 + 0.10 * (i % 3))
      )
    end
  end

  while win_note_i <= #WIN_NOTES and win_elapsed >= WIN_NOTES[win_note_i][1] do
    local note = WIN_NOTES[win_note_i]
    if sound_enabled then pcall(playnote, note[2], note[3]) end
    win_note_i = win_note_i + 1
  end

  firework_timer = firework_timer - dt
  if firework_timer <= 0 then
    local bursts = 2
    if math.random() < 0.20 then bursts = 3 end
    for _ = 1, bursts do
      spawn_burst(
        W * 0.05 + math.random() * W * 0.90,
        H * 0.07 + math.random() * H * 0.62
      )
    end
    firework_timer = 0.10 + math.random() * 0.20
  end

  if #fireworks > 2400 then
    local excess = #fireworks - 2400
    for _ = 1, excess do table.remove(fireworks, 1) end
  end

  for i = #fireworks, 1, -1 do
    local p = fireworks[i]
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(fireworks, i)
    else
      p.vx = p.vx * 0.985
      p.vy = p.vy * 0.985 + p.gravity * dt
      p.x = p.x + p.vx * dt
      p.y = p.y + p.vy * dt
    end
  end
end

local function draw_centered(y, str, size, color)
  local w = text.measure(str, { size = size, weight = 800 })
  local x = (W - w) * 0.5
  text.draw(str, x + 4, y + 4, { size = size, weight = 800, color = "#000000" })
  text.draw(str, x, y, { size = size, weight = 800, color = color })
end

local function render_win()
  clear()
  pen(NIGHT, 1)
  fullrectangle(0, 0, W, H)

  for i = 1, #stars do
    local s = stars[i]
    local twinkle = math.sin(clock * 2.0 + s.phase)
    local size = s.size + (twinkle > 0.65 and 1 or 0)
    pen(twinkle > 0.2 and "#c7d4f0" or "#8fa8d8", 1)
    fullrectangle(math.floor(s.x), math.floor(s.y), size, size)
  end

  for _, p in ipairs(fireworks) do
    local a = clamp(p.life / p.max_life, 0, 1)
    local size = math.max(1, math.floor(p.size * (0.35 + 0.65 * a)))
    pen(p.color, 1)
    fullrectangle(math.floor(p.x), math.floor(p.y), size, size)
    fullrectangle(
      math.floor(p.x - p.vx * 0.030),
      math.floor(p.y - p.vy * 0.030),
      math.max(1, size - 1),
      math.max(1, size - 1)
    )
  end

  draw_centered(H * 0.14, "YOU WIN!", WIN_PX, GOLD)
  draw_centered(
    H * 0.26,
    "MOVES " .. moves .. "    TIME " .. format_time(elapsed),
    math.max(18, math.floor(WIN_PX * 0.30)),
    CREAM
  )
  if best_moves and best_time then
    draw_centered(
      H * 0.34,
      "BEST " .. best_moves .. " MOVES    " .. format_time(best_time),
      math.max(14, math.floor(WIN_PX * 0.20)),
      CREAM
    )
  end
  draw_centered(
    H * 0.78,
    "R NEW GAME    Z UNDO    M MUSIC    S SOUND    Q QUIT",
    math.max(14, math.floor(WIN_PX * 0.19)),
    CREAM
  )
end

-- ─── Menus ──────────────────────────────────────────────────────────────
local function set_draw(n)
  if draw_count == n then return end
  draw_count = n
  options.draw = n
  save_options()
  load_best()
  new_game()
  message = "Draw " .. n .. " enabled"
  message_timer = 1.4
  if refresh_menu_checks then refresh_menu_checks() end
end

local function create_menus()
  local game = menu.add("Game")
  menu.item(game, "New game", {
    accelerator = "CmdOrCtrl+N",
    on_click = function() new_game() end,
  })
  menu.item(game, "Undo", {
    accelerator = "CmdOrCtrl+Z",
    on_click = function() undo() end,
  })
  menu.separator(game)
  draw1_item = menu.item(game, "Draw 1", {
    checked = draw_count == 1,
    on_click = function() set_draw(1) end,
  })
  draw3_item = menu.item(game, "Draw 3", {
    checked = draw_count == 3,
    on_click = function() set_draw(3) end,
  })
  menu.separator(game)
  best_item = menu.item(game, best_text(), { enabled = false })

  local audio = menu.add("Audio")
  sound_item = menu.item(audio, "Sound effects", {
    checked = sound_enabled,
    on_click = function() set_sound(not sound_enabled) end,
  })
  music_item = menu.item(audio, "Music", {
    checked = music_enabled,
    on_click = function() set_music(not music_enabled) end,
  })
  local sound_volume_menu = menu.submenu(audio, "Sound volume")
  local music_volume_menu = menu.submenu(audio, "Music volume")
  sound_volume_items, music_volume_items = {}, {}
  for i = 1, #VOLUME_PRESETS do
    local preset = VOLUME_PRESETS[i]
    local label = string.format("%d%%", math.floor(preset * 100 + 0.5))
    sound_volume_items[i] = menu.item(sound_volume_menu, label, {
      checked = math.abs(sound_volume - preset) < 0.01,
      on_click = function() set_sound_volume(preset) end,
    })
    music_volume_items[i] = menu.item(music_volume_menu, label, {
      checked = math.abs(music_volume - preset) < 0.01,
      on_click = function() set_music_volume(preset) end,
    })
  end
  refresh_menu_checks()
end

-- ─── Main loop ──────────────────────────────────────────────────────────
pcall(create_menus)
new_game()
apply_music()
message = "Drag cards to move them, or click a card then a destination"
message_timer = 3.5

local dt = 1.0 / 60.0

while true do
  clock = clock + dt
  refresh_layout()

  if keydown("q") then
    os.exit(0)
  end
  if keydown("m") then set_music(not music_enabled) end
  if keydown("s") then set_sound(not sound_enabled) end

  if state == "playing" then
    if keydown("z") then undo() end
    if keydown("r") then new_game() end
    if keydown("space") and not (drag and drag.active) then draw_stock() end

    if mouseclick("left") then
      handle_click()
    end
    update_drag()
  else
    if keydown("r") then
      new_game()
    elseif keydown("z") then
      undo()
    end
  end

  if state == "playing" then
    if timer_started then elapsed = elapsed + dt end
    if message_timer > 0 then message_timer = math.max(0, message_timer - dt) end
    if double_timer > 0 then double_timer = math.max(0, double_timer - dt) end

    render_playing()
  else
    update_fireworks(dt)
    render_win()
  end

  flip()
end
