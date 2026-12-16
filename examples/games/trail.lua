-- version 1
-- trail.lua
-- TRAIL — To the Old Oak Tree
-- A small Oregon-Trail-like game about kids walking to the oak tree and back.

local ui = dofile("trail.gui.lua")

-- ============================================================================
-- SETTINGS BACKEND (persistent via Crayon's setting())
-- ============================================================================

local DEFAULT_SETTINGS = {
  difficulty    = "normal",
  music_enabled = true,
  music_volume  = 0.75,
  sound_enabled = true,
}

local function get_setting(key)
  local ok, v = pcall(setting, key)
  if not ok or v == nil then return DEFAULT_SETTINGS[key] end
  return v
end

local function set_setting(key, value)
  pcall(setting, key, value)
end

local cached_best = nil

local function load_best()
  local ok, b = pcall(setting, "best")
  if not ok or type(b) ~= "table" then
    return { win_time = nil, streak = 0 }
  end
  return { win_time = b.win_time, streak = b.streak or 0 }
end

local function get_best()
  if not cached_best then cached_best = load_best() end
  return cached_best
end

local function write_best(b)
  local clean = { streak = b.streak or 0 }
  if b.win_time then clean.win_time = b.win_time end
  pcall(setting, "best", clean)
  cached_best = { win_time = b.win_time, streak = b.streak or 0 }
end

-- ============================================================================
-- THEME (warm woodland)
-- ============================================================================

ui.theme.panel_bg        = "#f8ecc8"
ui.theme.panel_border    = "#b89868"
ui.theme.text            = "#3d2a15"
ui.theme.text_dim        = "#7a5a3a"
ui.theme.text_disabled   = "#a89068"
ui.theme.accent          = "#d9722a"
ui.theme.accent_hover    = "#eb8a3f"
ui.theme.accent_active   = "#c55e1f"
ui.theme.button_bg       = "#e6cfa3"
ui.theme.button_hover    = "#f2ddb6"
ui.theme.button_active   = "#c9ad7a"
ui.theme.button_disabled = "#d0c4a8"
ui.theme.separator       = "#c9ad7a"
ui.theme.corner_radius   = 8
ui.theme.border_width    = 2
ui.theme.widget_height   = 32

-- ============================================================================
-- LAYOUT
-- ============================================================================

local CANVAS_W, CANVAS_H = 900, 650
local HEADER_H    = 46
local WORLD_Y     = 46
local WORLD_B     = 346
local TABLE_Y     = 346
local GROUND_Y    = 305
local TRAIL_Y     = 318
local TRAIL_H     = 20
local FOOT_Y      = 338
local TRAIL_LEFT  = 75
local TRAIL_RIGHT = 825
local TRAIL_MID   = 450
local HUD_Y       = 360
local HUD_H       = 140
local ACTIONS_Y   = 515
local SCENE_W, SCENE_H = 560, 380

-- ============================================================================
-- GAME CONSTANTS
-- ============================================================================

local START_TIME = 12 * 60
local GOAL_MILES = 12
local OAK_MILE   = 6

local DIFFICULTIES = {
  easy   = { label = "Easy",   dinner = 18 * 60,      hunger_max = 6, climb_rate = 1.1 },
  normal = { label = "Normal", dinner = 17 * 60 + 30, hunger_max = 5, climb_rate = 1.8 },
  hard   = { label = "Hard",   dinner = 17 * 60,      hunger_max = 4, climb_rate = 2.4 },
}
local DIFFICULTY_ORDER = { "easy", "normal", "hard" }

-- Travel and events consume most of the afternoon; the climb has to fit before
-- dinner. Running buys distance back but burns a candy and a lot of hunger.
local ACTION_TIME = { walk = 18, run = 26, rest = 14, forage = 16 }
local EVENT_DELAY = { min = 2, max = 5 }

-- The oak-climb minigame. Numbers live here so the whole feel can be retuned
-- without touching the logic or the drawing code.
local CLIMB = {
  BRANCHES = 80,          -- 40 = short climb, 80 = long climb
  BRANCH_DY = 38,         -- world pixels between branches
  ANCHOR_Y = 505,         -- the climber's screen y once the camera settles
  TRUNK_X = 450,
  TRUNK_W = 44,
  REACH_MIN = 100,
  REACH_MAX = 185,
  PAD_R = 12,
  CLICK_RADIUS = 34,

  GLOW_PERIOD = 1.05,     -- seconds per branch pulse
  GLOW_WINDOW = 0.18,     -- perfect window (scaled per difficulty)
  HOP_TIME = 0.30,
  HOP_PERFECT = 0.20,
  SLIP_STUN = 0.55,
  SLIP_MIN = 12,          -- game minutes lost on a wrong-side slip

  COMBO_BONUS_EVERY = 5,
  GOLDEN_ACORNS = 2,
  ACORNS_PER_SNACK = 3,
  MAX_SNACKS_FROM_ACORNS = 4,
  SUMMIT_IDLE_RATE = 0.5, -- clock still creeps while you decide at the top

  CINE = { arrive = 1.3, summit = 1.5, leave = 1.3, late = 2.0, skip_grace = 0.25 },
  WARNINGS = { 60, 30, 10 },
  -- Six walks home with the average random action time and a few event stops.
  EST_RETURN_MIN = 6 * (ACTION_TIME.walk + 2) + 12,

  PLAYS = {
    { id = "view",   label = "Look at the view",   mins = 20, acorns = 1 },
    { id = "swing",  label = "Swing on a branch",  mins = 35, acorns = 2 },
    { id = "leaves", label = "Throw some leaves", mins = 50, acorns = 3 },
  },
}

-- All climb functions hang off this table: the main chunk is already close to
-- Lua's 200-local ceiling, so new top-level `local function`s are costly.
local climb = {}

-- ============================================================================
-- COLOR UTILITIES
-- ============================================================================

local function hex_to_rgb(hex)
  hex = hex:gsub("#", "")
  return tonumber(hex:sub(1, 2), 16),
         tonumber(hex:sub(3, 4), 16),
         tonumber(hex:sub(5, 6), 16)
end

local function rgb_to_hex(r, g, b)
  return string.format("#%02x%02x%02x",
    math.floor(math.max(0, math.min(255, r + 0.5))),
    math.floor(math.max(0, math.min(255, g + 0.5))),
    math.floor(math.max(0, math.min(255, b + 0.5))))
end

local function lerp_color(a, b, t)
  if t <= 0 then return a end
  if t >= 1 then return b end
  local ar, ag, ab = hex_to_rgb(a)
  local br, bg, bb = hex_to_rgb(b)
  return rgb_to_hex(ar + (br - ar) * t,
                    ag + (bg - ag) * t,
                    ab + (bb - ab) * t)
end

local function color_stops(stops, t)
  if t <= stops[1][1] then return stops[1][2] end
  for i = 1, #stops - 1 do
    local a, b = stops[i], stops[i + 1]
    if t <= b[1] then
      local lt = (t - a[1]) / (b[1] - a[1])
      return lerp_color(a[2], b[2], lt)
    end
  end
  return stops[#stops][2]
end

local SKY_TOP = {
  {0.00, "#4fa0dc"}, {0.55, "#6eb4e0"},
  {0.85, "#e8705a"}, {1.00, "#a83a5a"},
}
local SKY_BOT = {
  {0.00, "#bfe0f4"}, {0.55, "#e8e0d0"},
  {0.85, "#ffb080"}, {1.00, "#e86a5a"},
}
local SUN_CORE = {
  {0.00, "#fff9b0"}, {0.70, "#ffe97a"},
  {0.90, "#ff9933"}, {1.00, "#ff5533"},
}
local SUN_GLOW = {
  {0.00, "#fff0c0"}, {0.70, "#ffe0a0"},
  {0.90, "#ffaa66"}, {1.00, "#ff7744"},
}
local HILL_BACK = {
  {0.00, "#6a9a5a"}, {0.70, "#8a8a5a"},
  {0.90, "#a56a5a"}, {1.00, "#6a4a5a"},
}
local HILL_FRONT = {
  {0.00, "#5a8a4a"}, {0.70, "#7a7a4a"},
  {0.90, "#8a5a4a"}, {1.00, "#4a3a4a"},
}
local GRASS = {
  {0.00, "#5a9a3a"}, {0.70, "#7a8a3a"},
  {0.90, "#8a6a2a"}, {1.00, "#5a3a2a"},
}
local TRAIL = {
  {0.00, "#c9a76a"}, {0.70, "#c0a06a"},
  {0.90, "#b0806a"}, {1.00, "#8a5a5a"},
}

-- ============================================================================
-- DATA
-- ============================================================================

local KID_DEFS = {
  { name = "Maya",    color = "#e91e63", quirk = "finds" },
  { name = "Leo",     color = "#2196f3", quirk = "lucky" },
  { name = "Waffles", color = "#6b4226", is_dog = true, quirk = "loyal" },
}

local QUIRK_LABELS = {
  finds = "Finds Things",
  lucky = "Lucky",
  loyal = "Loyal",
}

local HIKER_NAMES = {
  "Sam", "Juniper", "Ollie", "Pippa", "Theo",
  "Birdie", "Finn", "Wren", "Milo", "Hazel",
}

local FLAVOR_LINES = {
  "A butterfly lands on Leo's nose.",
  "Waffles chases a squirrel. The squirrel wins.",
  "Maya finds a really cool stick.",
  "A breeze rustles the leaves. It smells like summer.",
  "A frog hops across the path. Ribbit!",
  "The sun peeks through the trees. Nice.",
  "Leo counts birds. He gets to seven.",
  "A ladybug crawls onto Maya's hand.",
  "Waffles rolls in something smelly. He is very proud.",
  "You hear a woodpecker somewhere up high.",
}

local TRADE_OFFERS = {
  { give = { candies = 2 }, get = { band_aids = 1 },
    quote = "I'll trade you a band-aid for two candies!" },
  { give = { candies = 3 }, get = { band_aids = 1 },
    quote = "Three candies for a band-aid!" },
  { give = { candies = 2 }, get = { snacks = 2 },
    quote = "Two snacks for two candies!" },
  { give = { candies = 3 }, get = { snacks = 2 },
    quote = "Three candies for two snacks!" },
  { give = { snacks = 1 }, get = { candies = 1 },
    quote = "A candy for a snack?" },
  { give = { snacks = 1 }, get = { candies = 2 },
    quote = "Two candies for a snack!" },
  { give = { candies = 5 }, get = { band_aids = 2 },
    quote = "A whole roll of band-aids for five candies!" },
  { give = { band_aids = 1 }, get = { candies = 1 },
    quote = "A candy for a band-aid? Deal?" },
}

local CLOUDS = {
  { x = 150, y = 110, w = 70, speed = 1.2 },
  { x = 450, y = 88,  w = 92, speed = 0.8 },
  { x = 720, y = 128, w = 62, speed = 1.5 },
  { x = 320, y = 152, w = 52, speed = 1.0 },
  { x = 600, y = 70,  w = 80, speed = 0.6 },
}

local CONFETTI_COLORS = {
  "#e91e63", "#2196f3", "#ff9800", "#4caf50", "#ffeb3b",
}

-- ============================================================================
-- MUSIC STATE & CONTROLS
-- ============================================================================

local music_state = {
  available = false,
  enabled   = true,
  volume    = 0.75,
}

local MUSIC_FILE = "trail.mid"

local function init_music()
  local ok = pcall(music.load, MUSIC_FILE)
  if not ok then
    print("[music] could not load " .. MUSIC_FILE)
    music_state.available = false
    return
  end
  music_state.available = true
  pcall(music.loop, true)
  pcall(music.volume, music_state.volume)
  if music_state.enabled then
    pcall(music.play)
  end
end

local function set_music_enabled(enabled)
  music_state.enabled = enabled
  set_setting("music_enabled", enabled)
  if not music_state.available then return end
  pcall(function()
    if enabled then music.play() else music.pause() end
  end)
end

local function set_music_volume(v)
  v = math.max(0, math.min(1, v))
  music_state.volume = v
  set_setting("music_volume", v)
  if not music_state.available then return end
  pcall(function() music.volume(v) end)
end

-- ============================================================================
-- SOUND EFFECTS (synthesized notes, no sample files)
-- ============================================================================

local sound_state = {
  enabled   = true,
  available = false,
}

-- The MIDI track plays at full level, so keep the synthesized effects at half
-- volume instead of letting them bury the music.
local SFX_VOLUME = 0.5

local function init_sound()
  sound_state.enabled = get_setting("sound_enabled") and true or false
  sound_state.available = type(playnote) == "function"
end

local function sfx_note(name, duration)
  if not (sound_state.enabled and sound_state.available) then return end
  pcall(playnote, name, duration, SFX_VOLUME)
end

local function sfx_notes(names, duration)
  if not (sound_state.enabled and sound_state.available) then return end
  for _, name in ipairs(names) do
    pcall(playnote, name, duration, SFX_VOLUME)
  end
end

local SFX = {
  click    = function() sfx_note("E6", 0.05) end,
  walk     = function() sfx_note("G4", 0.06) end,
  run      = function() sfx_note("B4", 0.07) end,
  rest     = function() sfx_note("C5", 0.16) end,
  forage   = function() sfx_note("A4", 0.08) end,
  turn     = function() sfx_note("D5", 0.07) end,
  hurt     = function() sfx_note("A2", 0.15) end,
  heal     = function() sfx_note("E5", 0.14) end,
  find     = function() sfx_notes({ "C6", "E6" }, 0.08) end,
  snack    = function() sfx_note("C5", 0.07) end,
  hungry   = function() sfx_note("F2", 0.14) end,
  good     = function() sfx_notes({ "C5", "E5", "G5" }, 0.11) end,
  oak      = function() sfx_notes({ "G4", "B4", "D5", "G5" }, 0.15) end,
  slip     = function() sfx_notes({ "G3", "D3" }, 0.10) end,
  acorn    = function() sfx_note("C6", 0.06) end,
  summit   = function() sfx_notes({ "C5", "E5", "G5", "C6", "E6" }, 0.16) end,
  warn     = function() sfx_note("A5", 0.12) end,
  win      = function() sfx_notes({ "C5", "E5", "G5", "C6" }, 0.20) end,
  lose     = function() sfx_notes({ "G3", "E3", "C3" }, 0.28) end,
  new_best = function() sfx_notes({ "E6", "G6", "C7" }, 0.12) end,
}

local function sfx(name)
  local fn = SFX[name]
  if fn then fn() end
end

local function set_sound_enabled(enabled)
  sound_state.enabled = enabled
  set_setting("sound_enabled", enabled)
  if enabled then sfx("click") end
end

-- ============================================================================
-- GAME STATE
-- ============================================================================

local game = {}

local function new_game(difficulty_id)
  difficulty_id = difficulty_id or get_setting("difficulty") or "normal"
  local d = DIFFICULTIES[difficulty_id] or DIFFICULTIES.normal
  local kids = {}
  for _, def in ipairs(KID_DEFS) do
    table.insert(kids, {
      name = def.name,
      color = def.color,
      is_dog = def.is_dog,
      quirk = def.quirk,
      hearts = 3,
      max_hearts = 3,
    })
  end
  return {
    state = "title",
    difficulty = difficulty_id,
    dinner_time = d.dinner,
    hunger_max = d.hunger_max,
    time = START_TIME,
    miles = 0,
    turns = 0,
    candies = 5,
    snacks = 5,
    band_aids = 3,
    hunger = d.hunger_max,
    kids = kids,
    scene = nil,
    at_oak = false,
    climb = nil,
    climb_result = nil,
    lose_reason = nil,
    recorded = false,
    is_new_best = false,
    help_return = nil,
    pending_animation = nil,
    anim = {
      t = 0,
      display_miles = 0,
      display_time = START_TIME,
      scene_t = 0,
      scene_result_t = 0,
      pulse = { 0, 0, 0 },
      popups = {},
      flash = 0,
      moving = false,
      move_from = 0,
      move_to = 0,
      move_elapsed = 0,
      move_duration = 0,
      pending = {},
    },
  }
end

-- ============================================================================
-- ANIMATION
-- ============================================================================

local function approach(cur, target, rate, dt)
  return cur + (target - cur) * (1 - math.exp(-rate * dt))
end

local function add_popup(text, x, y, color)
  table.insert(game.anim.popups, {
    text = text, x = x, y = y, color = color or "#ffffff",
    t = 0, life = 0.9,
  })
end

-- Bounce mapping: 0 at home, 1 at oak (mile 6), back to 0 at home (mile 12).
local function route_position(miles)
  miles = miles or game.anim.display_miles
  if miles <= OAK_MILE then
    return miles / OAK_MILE
  else
    return 1 - (miles - OAK_MILE) / OAK_MILE
  end
end

local function trail_progress()
  return math.max(0, math.min(1, route_position()))
end

local function trail_x()
  return TRAIL_LEFT + trail_progress() * (TRAIL_RIGHT - TRAIL_LEFT)
end

local function update_anim(dt)
  local a = game.anim
  a.t = a.t + dt
  a.display_time = approach(a.display_time, game.time, 8, dt)

  if a.moving then
    a.move_elapsed = a.move_elapsed + dt
    local t = math.min(1, a.move_elapsed / a.move_duration)
    local eased
    if t < 0.5 then
      eased = 2 * t * t
    else
      eased = 1 - 2 * (1 - t) * (1 - t)
    end
    a.display_miles = a.move_from + (a.move_to - a.move_from) * eased

    if t >= 1 then
      a.display_miles = a.move_to
      a.moving = false
      local pending = a.pending
      a.pending = {}
      for _, fn in ipairs(pending) do fn() end
    end
  elseif game.state == "playing" then
    -- Safety net: non-animated miles changes snap quickly.
    a.display_miles = approach(a.display_miles, game.miles, 8, dt)
  end

  if game.state == "scene" then a.scene_t = a.scene_t + dt end
  if game.scene and game.scene.phase == "result" then
    a.scene_result_t = a.scene_result_t + dt
  end

  for i = 1, #a.pulse do
    a.pulse[i] = math.max(0, a.pulse[i] - dt)
  end
  a.flash = math.max(0, a.flash - dt * 2.5)

  for i = #a.popups, 1, -1 do
    local p = a.popups[i]
    p.t = p.t + dt
    if p.t >= p.life then table.remove(a.popups, i) end
  end
end

-- ============================================================================
-- HELPERS
-- ============================================================================

local function format_time(minutes)
  local h = math.floor(minutes / 60)
  local m = minutes % 60
  local ampm = h >= 12 and "PM" or "AM"
  if h > 12 then h = h - 12 end
  if h == 0 then h = 12 end
  return string.format("%d:%02d %s", h, m, ampm)
end

local function kid_index(kid)
  for i, k in ipairs(game.kids) do
    if k == kid then return i end
  end
  return nil
end

local function has_quirk(quirk_id)
  for _, kid in ipairs(game.kids) do
    if kid.quirk == quirk_id and kid.hearts > 0 then return true end
  end
  return false
end

local function any_hurt()
  for _, kid in ipairs(game.kids) do
    if kid.hearts < kid.max_hearts then return true end
  end
  return false
end

local function any_alive()
  for _, kid in ipairs(game.kids) do
    if kid.hearts > 0 then return true end
  end
  return false
end

local function pick_kid_alive()
  local c = {}
  for _, kid in ipairs(game.kids) do
    if kid.hearts > 0 then table.insert(c, kid) end
  end
  if #c == 0 then return nil end
  return c[math.random(#c)]
end

local function pick_kid_hurt()
  local c = {}
  for _, kid in ipairs(game.kids) do
    if kid.hearts > 0 and kid.hearts < kid.max_hearts then
      table.insert(c, kid)
    end
  end
  if #c == 0 then return nil end
  return c[math.random(#c)]
end

local function pick_kid_healthy()
  local c = {}
  for _, kid in ipairs(game.kids) do
    if kid.hearts == kid.max_hearts then table.insert(c, kid) end
  end
  if #c == 0 then return nil end
  return c[math.random(#c)]
end

local function can_afford(cost)
  for k, v in pairs(cost) do
    if (game[k] or 0) < v then return false end
  end
  return true
end

local function apply_trade(give, get)
  for k, v in pairs(give) do game[k] = game[k] - v end
  for k, v in pairs(get) do game[k] = game[k] + v end
end

-- A leg ends at its landmark: walking or running past the oak (or past home)
-- clips the extra distance, and the time the action cost is still spent. So
-- the last step needs planning — a +2 run from one mile out wastes a mile,
-- while a walk lands exactly on the oak. Returns the distance actually gained.
local function change_miles(delta)
  local before = game.miles
  local next_miles = before + delta
  if game.at_oak then
    -- The return leg spans home..oak; a wrong turn can't undo the tree visit.
    next_miles = math.max(OAK_MILE, math.min(GOAL_MILES, next_miles))
  else
    next_miles = math.max(0, math.min(OAK_MILE, next_miles))
  end
  game.miles = next_miles
  return next_miles - before
end

local function damage_kid(kid, amount, label)
  if not kid then return end
  amount = amount or 1
  local idx = kid_index(kid)
  kid.hearts = math.max(0, kid.hearts - amount)
  if idx then
    game.anim.pulse[idx] = 0.6
    add_popup(label or ("-" .. amount .. " ♥"),
      350, 386 + (idx - 1) * 30, "#ff5252")
  end
  game.anim.flash = math.max(game.anim.flash, 0.35)
  sfx("hurt")
end

local function heal_kid(kid, amount)
  if not kid then return end
  amount = amount or 1
  local idx = kid_index(kid)
  kid.hearts = math.min(kid.max_hearts, kid.hearts + amount)
  if idx then
    add_popup("+1 ♥", 350, 386 + (idx - 1) * 30, "#8bc34a")
  end
  sfx("heal")
end

local function trail_popup(text, color)
  add_popup(text, trail_x(), 285, color)
end

-- Start a visible walk animation from the current display position to
-- game.miles. The "+X mi" trail popup (and any deferred scene open) fires
-- when the kids actually arrive. `wasted` is distance clipped by a landmark.
local function start_animation(delta, speed, wasted)
  if delta == 0 then return end
  local a = game.anim
  if a.moving then
    -- Finish any in-flight animation first.
    a.display_miles = a.move_to
    local pending = a.pending
    a.pending = {}
    for _, fn in ipairs(pending) do fn() end
    a.moving = false
  end

  a.moving = true
  a.move_from = a.display_miles
  a.move_to = game.miles
  a.move_elapsed = 0
  a.move_duration = math.max(0.5, math.abs(delta) * (speed or 2))
  a.pending = {}

  local txt = (delta > 0 and "+" or "") .. delta .. " mi"
  local color = delta > 0 and "#8bc34a" or "#ff5252"
  if wasted and wasted > 0 then
    txt = (delta > 0 and "+" or "") .. delta .. " mi  ·  " .. wasted .. " mi lost!"
    color = "#ffb74d"
  end
  table.insert(a.pending, function() trail_popup(txt, color) end)
end

-- Open a scene now, or defer until the current walk animation finishes so the
-- player sees the kids arrive before the modal covers them.
local function open_scene(scene)
  local function do_open()
    scene.phase = "choices"
    game.scene = scene
    game.state = "scene"
    game.anim.scene_t = 0
    game.anim.scene_result_t = 0
    sfx("turn")
  end

  if game.anim.moving then
    table.insert(game.anim.pending, do_open)
  else
    do_open()
  end
end

local function roll_action_time(action)
  local base = ACTION_TIME[action] or 10
  return base + math.random(0, 2)
end

-- ============================================================================
-- OAK CLIMB: ENTRY
-- ============================================================================

function climb.pick_climber()
  for _, kid in ipairs(game.kids) do
    if not kid.is_dog and kid.hearts > 0 then return kid end
  end
  return game.kids[1]
end

function climb.new()
  local branches = {}
  for i = 1, CLIMB.BRANCHES do
    local side
    if i <= 4 then
      side = (i % 2 == 1) and -1 or 1
    else
      local prev = branches[i - 1].side
      local prev2 = branches[i - 2].side
      -- Mostly alternate, but never three of the same side in a row.
      if prev == prev2 then
        side = -prev
      else
        side = (math.random() < 0.55) and -prev or prev
      end
    end
    branches[i] = {
      side = side,
      reach = CLIMB.REACH_MIN + math.random() * (CLIMB.REACH_MAX - CLIMB.REACH_MIN),
      glow_delay = math.random() * 0.45,
      has_acorn = (i % 3 == 0) or (math.random() < 0.30),
      taken = false,
    }
  end

  return {
    phase = "arrive",
    cine_t = 0,
    t = 0,
    time_acc = 0,
    branch = 0,
    cam_h = 0,
    hop = nil,
    stun = 0,
    glow_t = -branches[1].glow_delay,
    combo = 0,
    best_combo = 0,
    acorns = 0,
    played = {},
    fun = 0,
    warned = {},
    banner = nil,
    banner_t = 0,
    msg = nil,
    msg_t = 0,
    particles = {},
    run_seconds = 0,
    climb_seconds = nil,
    second_wind = nil,
    converted = false,
    converted_snacks = 0,
    late_from = nil,
    new_best_time = false,
    climber = climb.pick_climber(),
    branches = branches,
  }
end

function climb.begin()
  if game.state == "climb" then return end
  game.state = "climb"
  game.scene = nil
  game.climb = climb.new()
  sfx("oak")
end

-- Mirror open_scene: let the walk animation finish so the kids visibly arrive
-- before the camera cuts to the trunk. start_animation() resets the pending
-- callbacks, so callers must invoke this AFTER start_animation.
function climb.open()
  game.at_oak = true
  if game.anim.moving then
    table.insert(game.anim.pending, climb.begin)
  else
    climb.begin()
  end
end

-- ============================================================================
-- END CONDITIONS & RESULT RECORDING
-- ============================================================================

local function check_end()
  if game.miles >= GOAL_MILES then
    if game.state ~= "win" then
      game.state = "win"; game.recorded = false
      sfx("win")
    end
    return true
  end
  if game.time >= game.dinner_time then
    if game.state ~= "lose" then
      game.state = "lose"; game.lose_reason = "dinner"; game.recorded = false
      sfx("lose")
    end
    return true
  end
  if not any_alive() then
    if game.state ~= "lose" then
      game.state = "lose"; game.lose_reason = "exhausted"; game.recorded = false
      sfx("lose")
    end
    return true
  end
  return false
end

local function record_result()
  if game.recorded then return end
  game.recorded = true

  local best = get_best()
  local new_best = false

  if game.state == "win" then
    if not best.win_time or game.time < best.win_time then
      best.win_time = game.time
      new_best = true
    end
    best.streak = (best.streak or 0) + 1
  else
    best.streak = 0
  end

  write_best(best)
  game.is_new_best = new_best
  if new_best then sfx("new_best") end
end

-- ============================================================================
-- CLIMB LOGIC
-- ============================================================================

local CLIMB_BEST_KEY = "climb_best"
local cached_climb_best = nil

function climb.get_best()
  if not cached_climb_best then
    local ok, v = pcall(setting, CLIMB_BEST_KEY)
    if ok and type(v) == "table" then
      cached_climb_best = { time = tonumber(v.time), acorns = tonumber(v.acorns) }
    else
      cached_climb_best = {}
    end
  end
  return cached_climb_best
end

function climb.store_best()
  local b = climb.get_best()
  local clean = {}
  if b.time then clean.time = b.time end
  if b.acorns then clean.acorns = b.acorns end
  pcall(setting, CLIMB_BEST_KEY, clean)
end

function climb.record_time(c)
  if not c.climb_seconds then return end
  local b = climb.get_best()
  if not b.time or c.climb_seconds < b.time then
    b.time = c.climb_seconds
    climb.store_best()
    c.new_best_time = true
  end
end

function climb.record_acorns(c)
  local b = climb.get_best()
  if not b.acorns or c.acorns > b.acorns then
    b.acorns = c.acorns
    climb.store_best()
  end
end

function climb.rate()
  local d = DIFFICULTIES[game.difficulty] or DIFFICULTIES.normal
  return d.climb_rate or 1.8
end

function climb.glow_window()
  if game.difficulty == "easy" then return 0.24 end
  if game.difficulty == "hard" then return 0.13 end
  return CLIMB.GLOW_WINDOW
end

function climb.pad_pos(c, index)
  if index <= 0 then
    return CLIMB.TRUNK_X, CLIMB.ANCHOR_Y + c.cam_h * CLIMB.BRANCH_DY
  end
  local b = c.branches[index]
  if not b then return nil end
  local sway = math.sin(c.t * 1.6 + index * 0.7) * 3
  if index >= CLIMB.BRANCHES then
    -- The summit is a wide platform centered on the trunk, clear of the panel.
    return CLIMB.TRUNK_X + sway,
      CLIMB.ANCHOR_Y - (index - c.cam_h) * CLIMB.BRANCH_DY
  end
  return CLIMB.TRUNK_X + b.side * b.reach + sway,
    CLIMB.ANCHOR_Y - (index - c.cam_h) * CLIMB.BRANCH_DY
end

function climb.spawn(c, kind, x, y, color)
  if #c.particles >= 120 then return end
  local a = math.random() * math.pi * 2
  local sp = 20 + math.random() * 70
  table.insert(c.particles, {
    kind = kind, x = x, y = y,
    vx = math.cos(a) * sp,
    vy = math.sin(a) * sp - 20,
    life = 0.5 + math.random() * 0.8,
    t = 0,
    color = color or "#4a9a4a",
    size = 2.5 + math.random() * 3,
  })
end

function climb.update_particles(c, dt)
  for i = #c.particles, 1, -1 do
    local p = c.particles[i]
    p.t = p.t + dt
    p.x = p.x + p.vx * dt
    p.y = p.y + p.vy * dt
    p.vy = p.vy + (p.kind == "dust" and 30 or 90) * dt
    p.vx = p.vx * (1 - dt * 0.8)
    if p.t >= p.life then table.remove(c.particles, i) end
  end
end

function climb.set_banner(c, text, seconds)
  c.banner = text
  c.banner_t = seconds or 2.2
end

function climb.set_msg(c, text, seconds)
  c.msg = text
  c.msg_t = seconds or 1.2
end

function climb.skip_pressed(c)
  if c.cine_t < CLIMB.CINE.skip_grace then return false end
  return mouseclick("left") or keydown("space") or keydown("enter")
    or gpdown("abutton")
end

function climb.check_warnings(c)
  local remaining = game.dinner_time - game.time
  if remaining <= 0 then return end
  local hit = nil
  for _, threshold in ipairs(CLIMB.WARNINGS) do
    if remaining <= threshold and not c.warned[threshold] then
      c.warned[threshold] = true
      hit = threshold
    end
  end
  if hit then
    local text
    if c.phase == "summit" then
      text = "Dinner in " .. remaining .. " min — head home!"
    else
      text = "Dinner in " .. remaining .. " min — climb faster!"
    end
    climb.set_banner(c, text, 2.2)
    sfx("warn")
  end
end

function climb.convert_acorns(c)
  if c.converted then return end
  c.converted = true
  local snacks = math.min(CLIMB.MAX_SNACKS_FROM_ACORNS,
    math.floor(c.acorns / CLIMB.ACORNS_PER_SNACK))
  c.converted_snacks = snacks
  game.snacks = game.snacks + snacks
end

function climb.advance_time(c, minutes)
  if minutes <= 0 then return false end
  game.time = game.time + minutes
  if game.time >= game.dinner_time then
    game.time = game.dinner_time
    climb.enter_late(c, c.phase)
    return true
  end
  climb.check_warnings(c)
  return false
end

function climb.enter_late(c, origin)
  if c.phase == "late" then return end
  c.late_from = origin or c.phase
  c.phase = "late"
  c.cine_t = 0
  game.time = math.min(game.time, game.dinner_time)
  game.anim.display_time = game.time
  climb.convert_acorns(c)
  climb.record_acorns(c)
  game.climb_result = {
    height = c.branch,
    acorns = c.acorns,
    combo = c.best_combo,
    seconds = c.climb_seconds or c.run_seconds,
    snacks = c.converted_snacks,
    late = true,
  }
  game.anim.flash = 1
  sfx("lose")
end

function climb.finish_late()
  if game.state ~= "climb" then return end
  game.state = "lose"
  game.lose_reason = "late_tree"
  game.recorded = false
end

function climb.apply_second_wind()
  local healed = {}
  for i, kid in ipairs(game.kids) do
    if kid.hearts < kid.max_hearts then
      kid.hearts = math.min(kid.max_hearts, kid.hearts + 1)
      table.insert(healed, kid.name)
      game.anim.pulse[i] = 0.6
    end
  end
  if #healed > 0 then
    sfx("heal")
    return table.concat(healed, ", ")
  end
  return nil
end

function climb.enter_summit(c)
  if c.phase == "summit_cine" or c.phase == "summit" then return end
  if game.time >= game.dinner_time then
    climb.enter_late(c, "climb")
    return
  end
  c.phase = "summit_cine"
  c.cine_t = 0
  c.branch = CLIMB.BRANCHES
  c.climb_seconds = c.run_seconds
  climb.record_time(c)
  climb.record_acorns(c)
  c.second_wind = climb.apply_second_wind()
  sfx("summit")
  for _ = 1, 36 do
    climb.spawn(c, "gold",
      CLIMB.TRUNK_X + ( math.random() - 0.5) * 280,
      CLIMB.ANCHOR_Y - 130 + (math.random() - 0.5) * 180,
      "#ffe066")
  end
end

function climb.summit_play(c, play)
  if c.phase ~= "summit" or c.played[play.id] then return end
  c.played[play.id] = true
  c.fun = c.fun + 1
  c.acorns = c.acorns + play.acorns
  climb.set_msg(c, play.label .. ": +" .. play.acorns .. " acorns", 1.6)
  sfx("acorn")
  local kind = (play.id == "leaves") and "leaf" or "gold"
  local color = (play.id == "leaves") and "#3a7a3a" or "#ffe066"
  for _ = 1, 10 do
    climb.spawn(c, kind,
      CLIMB.TRUNK_X + (math.random() - 0.5) * 220,
      CLIMB.ANCHOR_Y - 110 + (math.random() - 0.5) * 150,
      color)
  end
  if climb.advance_time(c, play.mins) then return end
  climb.record_acorns(c)
end

function climb.start_leave(c)
  if c.phase ~= "summit" then return end
  c.phase = "leave"
  c.cine_t = 0
  climb.convert_acorns(c)
  climb.record_acorns(c)
  sfx("turn")
end

function climb.finish_leave(c)
  if game.state ~= "climb" then return end
  game.state = "playing"
  game.climb_result = {
    height = CLIMB.BRANCHES,
    acorns = c.acorns,
    combo = c.best_combo,
    seconds = c.climb_seconds or c.run_seconds,
    snacks = c.converted_snacks,
    late = false,
  }
  if c.converted_snacks > 0 then
    add_popup("+" .. c.converted_snacks .. " snacks from acorns",
      trail_x(), 285, "#8bc34a")
    sfx("find")
  end
  check_end()
end

function climb.hop_sound(c, perfect)
  if not (sound_state.enabled and sound_state.available) then return end
  local notes = { "C5", "D5", "E5", "G5", "A5", "C6", "D6", "E6" }
  local n = notes[(c.branch % #notes) + 1]
  pcall(playnote, n, perfect and 0.07 or 0.05, SFX_VOLUME)
  if perfect then
    pcall(playnote, "C6", 0.05, SFX_VOLUME * 0.7)
  end
end

function climb.input_side(c)
  local b = c.branches[c.branch + 1]
  if not b then return nil end

  local left = keydown("left") or keydown("a") or gpdown("left")
  local right = keydown("right") or keydown("d") or gpdown("right")
  if left and right then return b.side end
  if left then return -1 end
  if right then return 1 end

  if mouseclick("left") then
    local mx, my = mouse()
    if my < HEADER_H then return nil end
    local px, py = climb.pad_pos(c, c.branch + 1)
    if px and (mx - px) ^ 2 + (my - py) ^ 2 <= CLIMB.CLICK_RADIUS ^ 2 then
      return b.side
    end
    return mx < CANVAS_W / 2 and -1 or 1
  end
  return nil
end

function climb.press(c, side)
  if c.phase ~= "climb" or c.hop or c.stun > 0 then return end
  local next_i = c.branch + 1
  local b = c.branches[next_i]
  if not b then return end

  if side ~= b.side then
    c.combo = 0
    c.stun = CLIMB.SLIP_STUN
    c.glow_t = -b.glow_delay
    game.anim.flash = math.max(game.anim.flash, 0.35)
    climb.set_msg(c, "Wrong branch! You slip. +" .. CLIMB.SLIP_MIN .. " min.", 1.8)
    sfx("slip")
    local x, y = climb.pad_pos(c, c.branch)
    climb.spawn(c, "dust", x or CLIMB.TRUNK_X, y or CLIMB.ANCHOR_Y, "#c9a76a")
    climb.advance_time(c, CLIMB.SLIP_MIN)
    return
  end

  local perfect = c.glow_t >= 0
    and (c.glow_t % CLIMB.GLOW_PERIOD) < climb.glow_window()
  c.hop = {
    from = c.branch,
    to = next_i,
    t = 0,
    dur = perfect and CLIMB.HOP_PERFECT or CLIMB.HOP_TIME,
    perfect = perfect,
  }
  climb.hop_sound(c, perfect)
end

function climb.land(c)
  local h = c.hop
  c.hop = nil
  if not h then return end

  c.branch = h.to
  local b = c.branches[h.to]
  c.glow_t = -c.branches[math.min(h.to + 1, CLIMB.BRANCHES)].glow_delay
  local ax, ay = climb.pad_pos(c, h.to)
  if not ax then ax, ay = CLIMB.TRUNK_X, CLIMB.ANCHOR_Y end

  if h.perfect then
    c.combo = c.combo + 1
    c.best_combo = math.max(c.best_combo, c.combo)
    if b.has_acorn and not b.taken then
      b.taken = true
      c.acorns = c.acorns + 1
      climb.set_msg(c, "+1 acorn", 0.9)
      sfx("acorn")
      climb.spawn(c, "acorn", ax, ay, "#b07a3a")
    end
    if c.combo % CLIMB.COMBO_BONUS_EVERY == 0 then
      c.acorns = c.acorns + CLIMB.GOLDEN_ACORNS
      climb.set_msg(c, "Golden acorn! +" .. CLIMB.GOLDEN_ACORNS, 1.4)
      sfx("find")
      for _ = 1, 8 do
        climb.spawn(c, "gold",
          CLIMB.TRUNK_X + (math.random() - 0.5) * 160,
          CLIMB.ANCHOR_Y - 80 + (math.random() - 0.5) * 120,
          "#ffe066")
      end
    end
  else
    c.combo = 0
  end

  for _ = 1, 3 do
    climb.spawn(c, "leaf",
      ax + (math.random() - 0.5) * 44,
      ay + (math.random() - 0.5) * 24,
      "#3a7a3a")
  end

  if c.branch >= CLIMB.BRANCHES then
    climb.enter_summit(c)
  end
end

function climb.update(dt)
  local c = game.climb
  if not c then return end

  c.t = c.t + dt
  if c.banner_t > 0 then c.banner_t = math.max(0, c.banner_t - dt) end
  if c.msg_t > 0 then c.msg_t = math.max(0, c.msg_t - dt) end
  climb.update_particles(c, dt)

  if c.phase == "arrive" then
    c.cine_t = c.cine_t + dt
    if c.cine_t >= CLIMB.CINE.arrive or climb.skip_pressed(c) then
      c.phase = "climb"
      c.cine_t = 0
      c.run_seconds = 0
      c.glow_t = -c.branches[1].glow_delay
      climb.set_msg(c, "Tap the side of the glowing branch!", 2.6)
    end
    return
  end

  if c.phase == "climb" then
    c.run_seconds = c.run_seconds + dt

    c.time_acc = c.time_acc + dt * climb.rate()
    local whole = math.floor(c.time_acc)
    if whole > 0 then
      c.time_acc = c.time_acc - whole
      if climb.advance_time(c, whole) then return end
    end
    if game.time >= game.dinner_time then
      climb.enter_late(c, "climb")
      return
    end
    climb.check_warnings(c)

    if c.stun > 0 then c.stun = math.max(0, c.stun - dt) end

    if c.hop then
      c.hop.t = c.hop.t + dt
      if c.hop.t >= c.hop.dur then climb.land(c) end
    else
      c.glow_t = c.glow_t + dt
      if c.stun <= 0 then
        local side = climb.input_side(c)
        if side then climb.press(c, side) end
      end
    end

    local target = c.hop and c.hop.to or c.branch
    c.cam_h = approach(c.cam_h, target, 7, dt)
    return
  end

  if c.phase == "summit_cine" then
    c.cine_t = c.cine_t + dt
    c.cam_h = approach(c.cam_h, CLIMB.BRANCHES, 7, dt)
    if c.cine_t >= CLIMB.CINE.summit or climb.skip_pressed(c) then
      c.phase = "summit"
      c.cine_t = 0
    end
    return
  end

  if c.phase == "summit" then
    c.time_acc = c.time_acc + dt * climb.rate() * CLIMB.SUMMIT_IDLE_RATE
    local whole = math.floor(c.time_acc)
    if whole > 0 then
      c.time_acc = c.time_acc - whole
      if climb.advance_time(c, whole) then return end
    end
    if game.time >= game.dinner_time then
      climb.enter_late(c, "summit")
      return
    end
    climb.check_warnings(c)
    c.cam_h = approach(c.cam_h, CLIMB.BRANCHES, 7, dt)
    return
  end

  if c.phase == "leave" then
    c.cine_t = c.cine_t + dt
    if c.cine_t >= CLIMB.CINE.leave or climb.skip_pressed(c) then
      climb.finish_leave(c)
    end
    return
  end

  if c.phase == "late" then
    c.cine_t = c.cine_t + dt
    if c.cine_t >= CLIMB.CINE.late or climb.skip_pressed(c) then
      climb.finish_late(c)
    end
  end
end

-- ============================================================================
-- EVENTS
-- ============================================================================

local EVENTS = {
  {
    id = "flavor", weight = { easy = 4, normal = 3, hard = 2 },
    run = function()
      return {
        title = "A Nice Moment",
        text = FLAVOR_LINES[math.random(#FLAVOR_LINES)],
        choices = { { label = "Continue", effect = function() return nil end } },
      }
    end,
  },
  {
    id = "scratch", weight = { easy = 1, normal = 3, hard = 4 },
    cond = function() return pick_kid_alive() ~= nil end,
    run = function()
      local kid = pick_kid_alive()
      if kid.quirk == "lucky" and math.random() < 0.5 then
        return {
          title = "Close Call",
          text = kid.name .. " nearly tripped on a root — but caught their balance!",
          choices = {
            { label = "Phew!", effect = function()
              return "Crisis averted. Lucky " .. kid.name .. "."
            end },
          },
        }
      end
      damage_kid(kid, 1)
      local choices = {}
      if game.band_aids > 0 then
        table.insert(choices, {
          label = "Use a band-aid (" .. game.band_aids .. " left)",
          effect = function()
            game.band_aids = game.band_aids - 1
            heal_kid(kid, 1)
            return kid.name .. " is patched up. Good as new!"
          end,
        })
      end
      table.insert(choices, {
        label = "Walk it off",
        effect = function() return kid.name .. " limps along bravely." end,
      })
      return {
        title = "Scratched Knee",
        text = kid.name .. " tripped on a root and scratched their knee!",
        choices = choices,
      }
    end,
  },
  {
    id = "run_trip", weight = { easy = 2, normal = 3, hard = 5 },
    run_only = true,
    cond = function() return any_alive() end,
    run = function()
      local kid = pick_kid_alive()
      if not kid then return nil end
      local text
      if game.band_aids > 0 then
        game.band_aids = game.band_aids - 1
        add_popup("-1 band-aid", 450, 340, "#ff8a80")
        sfx("hurt")
        text = kid.name .. " trips on a branch while running! You patch the scrape"
          .. " with a band-aid. (-1 band-aid)"
      else
        damage_kid(kid, 1)
        text = kid.name .. " trips on a branch while running and scrapes a knee!"
          .. " No band-aids left."
      end
      return {
        title = "Tripped on a Branch",
        text = text,
        choices = {
          { label = "Keep going", effect = function() return nil end },
        },
      }
    end,
  },
  {
    id = "tired", weight = { easy = 1, normal = 3, hard = 4 },
    cond = function() return pick_kid_hurt() ~= nil end,
    run = function()
      local kid = pick_kid_hurt()
      damage_kid(kid, 1)
      local choices = {}
      if game.snacks > 0 then
        table.insert(choices, {
          label = "Give a snack (" .. game.snacks .. " left)",
          effect = function()
            game.snacks = game.snacks - 1
            heal_kid(kid, 1)
            return kid.name .. " munches happily. Better!"
          end,
        })
      end
      table.insert(choices, {
        label = "Push on",
        effect = function() return kid.name .. " sighs and keeps walking." end,
      })
      return {
        title = "Tired Feet",
        text = kid.name .. " is dragging their feet. 'I'm hungry,' they say.",
        choices = choices,
      }
    end,
  },
  {
    id = "candy_find", weight = { easy = 3, normal = 2, hard = 1 },
    run = function()
      local bonus = has_quirk("finds") and 1 or 0
      game.candies = game.candies + 1 + bonus
      add_popup("+" .. (1 + bonus) .. " candy" ..
        (bonus > 0 and " (Maya!)" or ""), 450, 340, "#ffeb3b")
      sfx("find")
      return {
        title = "A Sweet Find",
        text = "You spot a shiny candy wrapper on the path. Still sealed! +"
          .. (1 + bonus) .. " candy."
          .. (bonus > 0 and " Maya spots one more nearby!" or ""),
        choices = {
          { label = "Nice!", effect = function() return "Maya pockets the candy." end },
        },
      }
    end,
  },
  {
    id = "snack_find", weight = { easy = 3, normal = 2, hard = 1 },
    run = function()
      local bonus = has_quirk("finds") and 1 or 0
      game.snacks = game.snacks + 2 + bonus
      add_popup("+" .. (2 + bonus) .. " snacks" ..
        (bonus > 0 and " (Maya!)" or ""), 450, 340, "#8bc34a")
      sfx("find")
      return {
        title = "A Tasty Find",
        text = "A forgotten lunchbox sits under a bush. Jackpot! +"
          .. (2 + bonus) .. " snacks."
          .. (bonus > 0 and " Maya digs out an extra granola bar." or ""),
        choices = {
          { label = "Jackpot!", effect = function()
            return "You split the snacks evenly."
          end },
        },
      }
    end,
  },
  {
    id = "trade", weight = { easy = 3, normal = 2, hard = 1 },
    run = function()
      local hiker = HIKER_NAMES[math.random(#HIKER_NAMES)]
      local affordable = {}
      for _, offer in ipairs(TRADE_OFFERS) do
        if can_afford(offer.give) then table.insert(affordable, offer) end
      end
      if #affordable == 0 then
        return {
          title = "A Friendly Hiker",
          text = hiker .. " waves hello. 'Nice day for a walk!' You chat for a moment.",
          choices = {
            { label = "Wave goodbye", effect = function()
              return "You part ways and keep walking."
            end },
          },
        }
      end
      local offer = affordable[math.random(#affordable)]
      return {
        title = "A Friendly Hiker",
        text = hiker .. " says: '" .. offer.quote .. "'",
        choices = {
          {
            label = "Accept the trade",
            effect = function()
              apply_trade(offer.give, offer.get)
              sfx("find")
              return hiker .. ": 'Pleasure doing business! Enjoy!'"
            end,
          },
          {
            label = "Decline politely",
            effect = function()
              return hiker .. ": 'No worries! Have a good walk.'"
            end,
          },
        },
      }
    end,
  },
  {
    id = "fork", weight = { easy = 1, normal = 1, hard = 2 },
    run = function()
      return {
        title = "The Trail Splits",
        text = "The trail splits! Left looks muddy and slow. Right looks rocky and risky.",
        choices = {
          {
            label = "Take the muddy path (safe)",
            effect = function()
              return "You squelch through the mud. Slow but safe."
            end,
          },
          {
            label = "Take the rocky shortcut",
            effect = function()
              if math.random() < 0.5 then
                local gained = change_miles(2)
                game.pending_animation = { delta = gained, speed = 2 }
                sfx("good")
                return "You scramble over the rocks and save time! +"
                  .. gained .. " miles."
              else
                local kid = pick_kid_healthy() or pick_kid_alive()
                if kid then
                  damage_kid(kid, 1)
                  return kid.name .. " slipped on a rock and hurt their knee."
                end
                return "You scramble over the rocks but don't make much progress."
              end
            end,
          },
        },
      }
    end,
  },
  {
    id = "lost", weight = { easy = 0, normal = 1, hard = 2 },
    run = function()
      local lost = change_miles(-1)
      sfx("turn")
      local text = lost < 0
        and ("You took a wrong turn and had to double back. " .. lost .. " mile.")
        or "You took a wrong turn, but the trail loops right back here."
      return {
        title = "Wrong Turn",
        text = text,
        choices = {
          { label = "Oops", effect = function() return "You find the trail again." end },
        },
      }
    end,
  },
  {
    id = "detour", weight = { easy = 1, normal = 2, hard = 3 },
    run = function()
      local extra = math.random() < 0.5 and 10 or 20
      game.time = game.time + extra
      sfx("turn")
      return {
        title = "Detour",
        text = "A fallen tree blocks the trail. You have to go around. +"
          .. extra .. " min.",
        choices = {
          { label = "Climb over", effect = function()
            return "You scramble over the trunk and keep going."
          end },
        },
      }
    end,
  },
  {
    id = "dog_chase", weight = { easy = 1, normal = 1, hard = 2 },
    cond = function()
      for _, kid in ipairs(game.kids) do
        if kid.is_dog and kid.hearts > 0 then return true end
      end
      return false
    end,
    run = function()
      local dog = nil
      for _, kid in ipairs(game.kids) do
        if kid.is_dog then dog = kid; break end
      end
      sfx("run")
      return {
        title = "Squirrel!",
        text = "Waffles spots a squirrel and bolts!",
        choices = {
          {
            label = "Chase after Waffles",
            effect = function()
              damage_kid(dog, 1)
              local gained = change_miles(1)
              game.pending_animation = { delta = gained, speed = 2 }
              return "You catch Waffles, but he's tired. +" .. gained
                .. " mile from the detour."
            end,
          },
          {
            label = "Call Waffles back",
            effect = function()
              if has_quirk("loyal") then
                local gained = change_miles(1)
                game.pending_animation = { delta = gained, speed = 2 }
                return "Waffles comes back — via a shortcut! +" .. gained .. " mile."
              end
              return "Waffles comes back, slightly disappointed."
            end,
          },
        },
      }
    end,
  },
  {
    id = "treasure", weight = { easy = 2, normal = 1, hard = 1 },
    run = function()
      local bonus = has_quirk("finds") and 1 or 0
      game.snacks = game.snacks + 2 + bonus
      game.candies = game.candies + 1 + bonus
      add_popup("+treasure!", 450, 340, "#ffeb3b")
      sfx("find")
      return {
        title = "Treasure!",
        text = "A picnic basket sits by the trail, left behind. +"
          .. (2 + bonus) .. " snacks, +" .. (1 + bonus) .. " candy!"
          .. (bonus > 0 and " Maya even finds a hidden pocket of sweets." or ""),
        choices = {
          { label = "Finders keepers!", effect = function()
            return "You pack it all up and keep going."
          end },
        },
      }
    end,
  },
}

local function event_weight(ev)
  local w = ev.weight
  if type(w) == "table" then
    w = w[game.difficulty] or w.normal
  end
  return w or 0
end

local function trigger_event_scene(action)
  local eligible = {}
  local total_weight = 0
  for _, ev in ipairs(EVENTS) do
    local weight = event_weight(ev)
    if weight > 0
      and (not ev.run_only or action == "run")
      and (not ev.cond or ev.cond()) then
      table.insert(eligible, ev)
      total_weight = total_weight + weight
    end
  end
  if #eligible == 0 then return nil end

  local r = math.random() * total_weight
  local acc = 0
  local picked = eligible[1]
  for _, ev in ipairs(eligible) do
    acc = acc + event_weight(ev)
    if r <= acc then picked = ev; break end
  end

  return picked.run()
end

-- ============================================================================
-- ACTIONS
-- ============================================================================

local function do_forage()
  local r = math.random()
  local bonus = has_quirk("finds") and 1 or 0
  local text
  if r < 0.4 then
    local amt = 2 + bonus
    game.snacks = game.snacks + amt
    add_popup("+" .. amt .. " snacks" .. (bonus > 0 and " (Maya!)" or ""),
      450, 340, "#8bc34a")
    text = "You found a berry bush! +" .. amt .. " snacks."
  elseif r < 0.7 then
    local amt = 1 + bonus
    game.candies = game.candies + amt
    add_popup("+" .. amt .. " candy" .. (bonus > 0 and " (Maya!)" or ""),
      450, 340, "#ffeb3b")
    text = "You found a dropped candy! +" .. amt .. " candy."
  elseif r < 0.8 then
    game.band_aids = game.band_aids + 1
    add_popup("+1 band-aid", 450, 340, "#ff8a80")
    text = "You found a band-aid in the grass! +1 band-aid."
  else
    text = "You looked around but didn't find anything."
  end
  if r < 0.8 then sfx("find") end
  return {
    title = "Foraging",
    text = text,
    choices = {
      { label = "Continue", effect = function() return nil end },
    },
  }
end

local function do_action(action)
  if game.anim.moving then return end
  sfx(action)

  local start_miles = game.miles
  local scene = nil
  local requested = 0

  if action == "walk" then
    requested = 1
    change_miles(1)
  elseif action == "run" then
    if not any_alive() or game.candies <= 0 then return end
    game.candies = game.candies - 1
    add_popup("-1 candy", 450, 340, "#ffeb3b")
    requested = 2
    change_miles(2)
  elseif action == "rest" then
    local kid = pick_kid_hurt()
    if kid then heal_kid(kid, 1) end
  elseif action == "forage" then
    scene = do_forage()
  end

  game.time = game.time + roll_action_time(action)
  game.turns = game.turns + 1

  -- Running costs one candy and one hunger per kid; other actions cost one
  -- hunger. Hunger is refilled by snacks.
  local hunger_cost = (action == "run") and #game.kids or 1
  for _ = 1, hunger_cost do
    game.hunger = game.hunger - 1
    if game.hunger <= 0 then
      game.hunger = game.hunger_max
      if game.snacks > 0 then
        game.snacks = game.snacks - 1
        add_popup("Snack!", 450, 340, "#8bc34a")
        sfx("snack")
      else
        local kid = pick_kid_alive()
        if kid then damage_kid(kid, 1) end
        add_popup("Hungry!", 450, 340, "#ff5252")
        sfx("hungry")
      end
    end
  end

  local ended = check_end()

  local next_scene = scene
  local climb_requested = false
  if not ended and not next_scene then
    if not game.at_oak and game.miles >= OAK_MILE then
      climb_requested = true
    elseif action == "walk" or action == "run" then
      local chance = action == "run" and 0.9 or 0.65
      if math.random() < chance then
        next_scene = trigger_event_scene(action)
      end
    end
  end

  local delta = game.miles - start_miles
  if delta ~= 0 then
    local speed = (action == "run") and 1 or 2
    start_animation(delta, speed, math.max(0, requested - delta))
  end

  if not ended and climb_requested then
    climb.open()
  elseif not ended and next_scene then
    open_scene(next_scene)
  end
end

local function resolve_scene()
  game.scene = nil
  game.state = "playing"
  game.time = game.time + math.random(EVENT_DELAY.min, EVENT_DELAY.max)

  local pa = game.pending_animation
  game.pending_animation = nil
  if pa then
    start_animation(pa.delta, pa.speed)
  end

  if check_end() then return end

  if not game.at_oak and game.miles >= OAK_MILE then
    climb.open()
    return
  end
end

-- ============================================================================
-- MENU INTEGRATION
-- ============================================================================

local menu_handles = {
  diff_items    = {},
  volume_items  = {},
  music_on_item = nil,
  sound_on_item = nil,
}

local function sync_difficulty_checks()
  if not game or not game.difficulty then return end
  for did, handle in pairs(menu_handles.diff_items) do
    menu.set_checked(handle, did == game.difficulty)
  end
end

local function refresh_volume_checks()
  for _, pair in ipairs(menu_handles.volume_items) do
    local v, handle = pair[1], pair[2]
    menu.set_checked(handle, math.abs(music_state.volume - v) < 0.01)
  end
end

local function start_game(id)
  id = id or (game and game.difficulty) or get_setting("difficulty") or "normal"
  game = new_game(id)
  game.state = "playing"
  set_setting("difficulty", id)
  sync_difficulty_checks()
  sfx("good")
end

local function set_difficulty(id)
  if not DIFFICULTIES[id] then return end
  if not game then
    game = new_game(id)
    game.state = "title"
  end
  local d = DIFFICULTIES[id]
  game.difficulty = id
  game.dinner_time = d.dinner
  game.hunger_max = d.hunger_max
  game.hunger = math.min(game.hunger, d.hunger_max)
  set_setting("difficulty", id)
  sync_difficulty_checks()
  sfx("click")
end

local function build_menus()
  if type(menu) ~= "table" then return end

  local game_menu = menu.add("Game")

  menu.item(game_menu, "New Game", {
    accelerator = "CmdOrCtrl+N",
    on_click = function()
      start_game(game.difficulty or "normal")
    end,
  })

  menu.item(game_menu, "Title Screen", {
    on_click = function()
      if game.state ~= "title" then
        game = new_game(game.difficulty or "normal")
        game.state = "title"
        sync_difficulty_checks()
        sfx("click")
      end
    end,
  })

  menu.separator(game_menu)

  local diff_sub = menu.submenu(game_menu, "Difficulty")
  for _, id in ipairs(DIFFICULTY_ORDER) do
    local d = DIFFICULTIES[id]
    menu_handles.diff_items[id] = menu.item(
      diff_sub,
      d.label .. "  (" .. format_time(d.dinner) .. " dinner)",
      {
        checked = (game.difficulty == id),
        on_click = function()
          set_difficulty(id)
        end,
      }
    )
  end

  local audio_menu = menu.add("Audio")

  menu_handles.music_on_item = menu.item(audio_menu, "Music Playing", {
    checked = music_state.enabled,
    enabled = music_state.available,
    on_click = function()
      if not music_state.available then return end
      set_music_enabled(not music_state.enabled)
      menu.set_checked(menu_handles.music_on_item, music_state.enabled)
      sfx("click")
    end,
  })

  menu_handles.sound_on_item = menu.item(audio_menu, "Sound Effects", {
    checked = sound_state.enabled,
    enabled = sound_state.available,
    on_click = function()
      set_sound_enabled(not sound_state.enabled)
      menu.set_checked(menu_handles.sound_on_item, sound_state.enabled)
    end,
  })

  menu.separator(audio_menu)

  local vol_sub = menu.submenu(audio_menu, "Music Volume")
  for _, pct in ipairs({ 25, 50, 75, 100 }) do
    local v = pct / 100
    local handle = menu.item(vol_sub, pct .. "%", {
      checked = math.abs(music_state.volume - v) < 0.01,
      enabled = music_state.available,
      on_click = function()
        set_music_volume(v)
        refresh_volume_checks()
        sfx("click")
      end,
    })
    table.insert(menu_handles.volume_items, { v, handle })
  end

  local help_menu = menu.add("Help")
  menu.item(help_menu, "How to Play", {
    on_click = function()
      if (game.state == "title" or game.state == "playing"
          or game.state == "scene" or game.state == "climb")
          and not game.anim.moving then
        game.help_return = game.state
        game.state = "help"
      end
    end,
  })
end

-- ============================================================================
-- DRAWING: BACKGROUNDS
-- ============================================================================

local function draw_sky(progress, y1, y2)
  local strips = 24
  local sh = (y2 - y1) / strips
  local top_c = color_stops(SKY_TOP, progress)
  local bot_c = color_stops(SKY_BOT, progress)
  for i = 0, strips - 1 do
    local t = i / (strips - 1)
    pen(lerp_color(top_c, bot_c, t))
    fullrectangle(0, y1 + i * sh, CANVAS_W, sh + 1)
  end
end

local function draw_sun(cx, cy, r, progress)
  local core = color_stops(SUN_CORE, progress)
  local glow = color_stops(SUN_GLOW, progress)
  for i = 4, 1, -1 do
    fullcircle(cx, cy, r + i * 8, glow)
  end
  fullcircle(cx, cy, r, core)
end

local function draw_cloud(cx, cy, w, color, shadow)
  local h = w * 0.4
  pen(shadow)
  fullcircle(cx + 3, cy + 4, h * 0.5, shadow)
  fullcircle(cx - w * 0.2 + 3, cy + 4, h * 0.38, shadow)
  fullcircle(cx + w * 0.2 + 3, cy + 4, h * 0.38, shadow)
  pen(color)
  fullcircle(cx, cy, h * 0.5, color)
  fullcircle(cx - w * 0.2, cy + 2, h * 0.38, color)
  fullcircle(cx + w * 0.2, cy + 2, h * 0.38, color)
end

local function draw_clouds(progress, scroll_override)
  local scroll = scroll_override or game.anim.display_miles
  local color = lerp_color("#ffffff", "#ffd0a0", progress)
  local shadow = lerp_color("#c0d8e8", "#c08060", progress)
  for _, c in ipairs(CLOUDS) do
    local x = (c.x - scroll * c.speed * 14) % (CANVAS_W + 200)
    if x < 0 then x = x + CANVAS_W + 200 end
    x = x - 100
    draw_cloud(x, WORLD_Y + c.y, c.w, color, shadow)
  end
end

local function draw_hill_layer(horizon_y, amp, freq, phase, color, base_y)
  pen(color)
  local step = 24
  for x = -step, CANVAS_W, step do
    local h = math.sin((x + phase) * freq) * amp
    local top = horizon_y - h
    fullrectangle(x, top, step + 1, base_y - top)
  end
end

local function draw_hills(progress)
  local scroll = game.anim.display_miles
  local back = color_stops(HILL_BACK, progress)
  local front = color_stops(HILL_FRONT, progress)
  draw_hill_layer(262, 22, 0.008, scroll * 6, back, WORLD_B)
  draw_hill_layer(292, 18, 0.012, scroll * 13, front, WORLD_B)
end

local function draw_ground(progress)
  pen(color_stops(GRASS, progress))
  fullrectangle(0, GROUND_Y, CANVAS_W, WORLD_B - GROUND_Y)
  pen(color_stops(TRAIL, progress))
  fullrectangle(0, TRAIL_Y, CANVAS_W, TRAIL_H)
end

-- ============================================================================
-- DRAWING: SPRITES
-- ============================================================================

local function draw_kid_sprite(cx, foot_y, kid, t, phase)
  local shake = game.anim.flash * 8
  if shake > 0.5 then
    cx = cx + math.sin(game.anim.t * 53 + phase * 7) * shake
    foot_y = foot_y + math.sin(game.anim.t * 47 + phase * 5) * shake * 0.5
  end

  if kid.is_dog then
    local bob = math.sin(t * 8 + phase) * 1.5
    local body_y = foot_y - 14 + bob
    local swing = math.sin(t * 8 + phase) * 3

    pen("#3f2a14", 2)
    line(cx - 7, body_y + 8, cx - 7 + swing, foot_y)
    line(cx - 2, body_y + 8, cx - 2 - swing, foot_y)
    line(cx + 2, body_y + 8, cx + 2 + swing, foot_y)
    line(cx + 7, body_y + 8, cx + 7 - swing, foot_y)

    pen(kid.color)
    fullrectangle(cx - 10, body_y, 16, 10)
    fullcircle(cx - 10, body_y + 5, 5, kid.color)
    fullcircle(cx + 6, body_y + 5, 5, kid.color)
    fullcircle(cx + 12, body_y + 2, 6, kid.color)
    fullcircle(cx + 9, body_y - 3, 3, "#8a5a2e")
    fullcircle(cx + 15, body_y + 1, 1.5, "#000000")
    fullcircle(cx + 16, body_y + 4, 3, "#f4c99a")
    pen(kid.color, 3)
    line(cx - 10, body_y + 3, cx - 14, body_y - 3)
  else
    local bob = math.sin(t * 8 + phase) * 1.5
    local body_y = foot_y - 14 + bob
    local swing = math.sin(t * 8 + phase) * 3

    pen("#5a3a1a", 2)
    line(cx - 3, body_y + 8, cx - 3 + swing, foot_y)
    line(cx + 3, body_y + 8, cx + 3 - swing, foot_y)

    pen(kid.color)
    fullrectangle(cx - 6, body_y, 12, 12)
    fullcircle(cx, body_y, 6, kid.color)
    fullcircle(cx, body_y + 12, 6, kid.color)

    fullcircle(cx, body_y - 5, 6, "#f4c99a")
    fullcircle(cx, body_y - 10, 3, "#3a2a15")
    fullcircle(cx - 2, body_y - 5, 1, "#000000")
    fullcircle(cx + 2, body_y - 5, 1, "#000000")
  end
end

local function draw_oak(cx, base_y, scale, dark)
  scale = scale or 1
  local trunk_w = 14 * scale
  local trunk_h = 60 * scale
  local trunk_top = base_y - trunk_h

  local c_trunk = dark or "#6d4a2a"
  local c_leaf_d = dark or "#2d5a2d"
  local c_leaf_m = dark or "#3a7a3a"
  local c_leaf_h = dark or "#4a9a4a"

  pen(c_trunk)
  fullrectangle(cx - trunk_w / 2, trunk_top, trunk_w, trunk_h)

  if not dark then
    pen("#5a3a1a", 2)
    line(cx - 3 * scale, trunk_top + 10 * scale, cx - 3 * scale, base_y - 5 * scale)
    line(cx + 3 * scale, trunk_top + 15 * scale, cx + 3 * scale, base_y - 8 * scale)
  end

  pen(c_trunk, 5 * scale)
  line(cx, trunk_top + 20 * scale, cx - 25 * scale, trunk_top - 5 * scale)
  line(cx, trunk_top + 15 * scale, cx + 25 * scale, trunk_top - 8 * scale)
  line(cx, trunk_top + 5 * scale, cx - 15 * scale, trunk_top - 15 * scale)
  line(cx, trunk_top + 8 * scale, cx + 18 * scale, trunk_top - 18 * scale)

  local sway = math.sin(game.anim.t * 1.5) * 2 * scale
  local canopy_cy = trunk_top - 25 * scale
  local leaves = {
    {0, -20, 30}, {-25, -10, 25}, {25, -10, 25},
    {-18, 10, 22}, {18, 10, 22}, {0, 5, 28},
    {-10, -25, 20}, {12, -25, 20},
    {-30, -20, 18}, {30, -20, 18},
  }
  pen(c_leaf_d)
  for _, c in ipairs(leaves) do
    fullcircle(cx + sway + c[1] * scale, canopy_cy + c[2] * scale,
      c[3] * scale, c_leaf_d)
  end
  if not dark then
    for i = 1, 7 do
      local c = leaves[i]
      fullcircle(cx + sway + (c[1] - 3) * scale,
        canopy_cy + (c[2] - 3) * scale,
        (c[3] - 3) * scale, c_leaf_m)
    end
    fullcircle(cx + sway - 12 * scale, canopy_cy - 18 * scale, 14 * scale, c_leaf_h)
    fullcircle(cx + sway + 5 * scale, canopy_cy - 22 * scale, 12 * scale, c_leaf_h)
    fullcircle(cx + sway - 22 * scale, canopy_cy - 10 * scale, 10 * scale, c_leaf_h)
  end
end

local function draw_house(cx, base_y)
  local w, h = 34, 28
  local body_y = base_y - h
  local roof_h = 22
  local rw = w + 8

  pen("#e8d0a0")
  fullrectangle(cx - w / 2, body_y, w, h)
  pen("#8a5a3a", 2)
  line(cx - w / 2, body_y, cx - w / 2, base_y)
  line(cx + w / 2, body_y, cx + w / 2, base_y)
  line(cx - w / 2, base_y, cx + w / 2, base_y)

  pen("#c94a2a")
  local steps = 10
  for i = 0, steps - 1 do
    local t = i / steps
    local sw = rw * (i + 1) / steps
    fullrectangle(cx - sw / 2, body_y - roof_h + t * roof_h,
      sw, roof_h / steps + 1)
  end

  pen("#6d3a1a")
  fullrectangle(cx - 5, body_y + 10, 10, h - 10)

  pen("#ffe066")
  fullrectangle(cx - 12, body_y + 6, 7, 7)
  fullrectangle(cx + 5, body_y + 6, 7, 7)
  pen("#b89868", 1)
  rectangle(cx - 12, body_y + 6, 7, 7)
  rectangle(cx + 5, body_y + 6, 7, 7)
end

local function draw_post(x, foot_y, label)
  pen("#6d4a2a")
  fullrectangle(x - 3, foot_y - 24, 6, 24)
  pen("#8a5a2a")
  fullrectangle(x - 14, foot_y - 32, 28, 12)
  pen("#c9a87a")
  fullrectangle(x - 12, foot_y - 30, 24, 8)
  local tw = text.measure(label, { size = 10, weight = 700 })
  text.draw(label, x - tw / 2, foot_y - 29,
    { size = 10, weight = 700, color = "#3d2a15" })
end

local function draw_heart(cx, cy, size, color)
  local r = size * 0.28
  local off = size * 0.22
  local lobe_y = cy - off * 0.4
  fullcircle(cx - off, lobe_y, r, color)
  fullcircle(cx + off, lobe_y, r, color)
  pen(color)
  local top = lobe_y + r * 0.4
  local bot = cy + size * 0.55
  local steps = 8
  for i = 0, steps - 1 do
    local t = i / steps
    local w = size * 0.85 * (1 - t)
    fullrectangle(cx - w / 2, top + t * (bot - top),
      w, (bot - top) / steps + 1)
  end
end

local function draw_heart_outline(cx, cy, size, color)
  pen(color, 2)
  local r = size * 0.28
  local off = size * 0.22
  local lobe_y = cy - off * 0.4
  arc(cx - off, lobe_y, r, 180, 360)
  arc(cx + off, lobe_y, r, 180, 360)
  local px = off + r
  local tip_y = cy + size * 0.5
  line(cx - px, lobe_y, cx, tip_y)
  line(cx + px, lobe_y, cx, tip_y)
end

-- ============================================================================
-- DRAWING: WORLD
-- ============================================================================

local function draw_world()
  local progress = 0
  if game.dinner_time and game.dinner_time > START_TIME then
    progress = (game.anim.display_time - START_TIME) /
      (game.dinner_time - START_TIME)
  end
  progress = math.max(0, math.min(1, progress))

  draw_sky(progress, WORLD_Y, WORLD_B)

  local sun_x = 200 + progress * 520
  local sun_y = 90 + progress * progress * 150
  local sun_r = 26 + progress * 10
  draw_sun(sun_x, sun_y, sun_r, progress)

  draw_clouds(progress)
  draw_hills(progress)
  draw_ground(progress)

  draw_house(45, FOOT_Y - 4)
  draw_oak(TRAIL_RIGHT + 25, FOOT_Y, 1.15)

  draw_post(TRAIL_MID, FOOT_Y - 2, "3")

  local base_x = trail_x()
  local t = game.anim.t
  local offsets = { -24, 0, 24 }
  for i, kid in ipairs(game.kids) do
    if kid.hearts > 0 then
      draw_kid_sprite(base_x + offsets[i], FOOT_Y, kid, t, i * 1.7)
    end
  end
end

-- ============================================================================
-- DRAWING: HEADER
-- ============================================================================

local function draw_header(sub_override)
  pen("#2a1a0a")
  fullrectangle(0, 0, CANVAS_W, HEADER_H)
  pen("#6d4a2a")
  fullrectangle(0, HEADER_H - 2, CANVAS_W, 2)

  local title_w = text.measure("TRAIL", { size = 22, weight = 900 })
  text.draw("TRAIL", 16, 6,
    { size = 22, weight = 900, color = "#f8ecc8" })
  text.draw("to the Old Oak Tree", 16 + title_w + 8, 16,
    { size = 11, color = "#b89868" })

  local time_color = "#f8ecc8"
  if game.time >= game.dinner_time - 60 then time_color = "#ff6b6b" end
  local time_str = format_time(math.floor(game.anim.display_time))
  local tw = text.measure(time_str, { size = 16, weight = 700 })
  text.draw(time_str, CANVAS_W - tw - 16, 6,
    { size = 16, weight = 700, color = time_color })

  local d = DIFFICULTIES[game.difficulty] or DIFFICULTIES.normal
  local sub = sub_override or ("Mile " .. math.min(game.miles, GOAL_MILES)
    .. "/" .. GOAL_MILES
    .. "  ·  Dinner " .. format_time(game.dinner_time)
    .. "  ·  " .. d.label)
  local sw = text.measure(sub, { size = 11 })
  text.draw(sub, CANVAS_W - sw - 16, 28,
    { size = 11, color = "#b89868" })
end

-- ============================================================================
-- DRAWING: WOOD TABLE
-- ============================================================================

local function draw_wood_table()
  pen("#4a2a1a", 1)
  for y = TABLE_Y + 36, CANVAS_H, 48 do
    line(0, y, CANVAS_W, y)
  end
  pen("#6d4a2a", 3)
  line(0, TABLE_Y, CANVAS_W, TABLE_Y)
end

-- ============================================================================
-- DRAWING: PANELS
-- ============================================================================

local function draw_party()
  local x, y, w, h = 20, HUD_Y, 425, HUD_H
  ui.begin_panel(x, y, w, h)

  text.draw("Party", x + 8, y + 8,
    { size = 15, weight = 700, color = ui.theme.text })

  for i, kid in ipairs(game.kids) do
    local row_y = y + 36 + (i - 1) * 30
    text.draw(kid.name, x + 8, row_y,
      { size = 14, weight = 700, color = kid.color })

    local q = QUIRK_LABELS[kid.quirk]
    if q then
      text.draw(q, x + 92, row_y + 3,
        { size = 11, color = "#7a5a3a" })
    end

    local pulse = game.anim.pulse[i] or 0
    local heart_size = 14 + pulse * 8
    for hh = 1, kid.max_hearts do
      local hx = x + 310 + (hh - 1) * 26
      local hy = row_y + 8
      if hh <= kid.hearts then
        draw_heart(hx, hy, heart_size, kid.color)
      else
        draw_heart_outline(hx, hy, 14, "#c9ad7a")
      end
    end
  end

  ui.end_panel()
end

local function draw_supplies()
  local x, y, w, h = 455, HUD_Y, 425, HUD_H
  ui.begin_panel(x, y, w, h)

  text.draw("Supplies", x + 8, y + 8,
    { size = 15, weight = 700, color = ui.theme.text })

  local rows = {
    { label = "Candies",   value = tostring(game.candies),   color = "#ffeb3b" },
    { label = "Snacks",    value = tostring(game.snacks),    color = "#8bc34a" },
    { label = "Band-aids", value = tostring(game.band_aids), color = "#ff8a80" },
    { label = "Hunger",    value = game.hunger .. "/" .. game.hunger_max,
      color = "#ff9800" },
  }
  for i, row in ipairs(rows) do
    local row_y = y + 34 + (i - 1) * 25
    pen(row.color)
    fullcircle(x + 16, row_y + 8, 6, row.color)
    text.draw(row.label, x + 32, row_y,
      { size = 14, color = ui.theme.text })
    text.draw(row.value, x + 360, row_y,
      { size = 14, weight = 700, color = ui.theme.text })
  end

  ui.end_panel()
end

-- ============================================================================
-- DRAWING: ACTIONS
-- ============================================================================

local function draw_actions()
  ui.at(20, ACTIONS_Y)
  ui.label("What do you do?", { weight = 700, size = 16, color = "#f8ecc8" })
  ui.at(20, ACTIONS_Y + 26)

  local busy = game.anim.moving
  local alive = any_alive()
  local can_run = alive and game.candies > 0
  local hurt = any_hurt()
  local run_cost = #game.kids
  local run_label = game.candies > 0 and "Run (2 mi)" or "Run (need a candy)"

  if ui.button("Walk (1 mi)", { width = 205, enabled = not busy }) then
    do_action("walk")
  end
  ui.same_line()
  if ui.button(run_label, {
    width = 205, enabled = not busy and can_run,
  }) then
    do_action("run")
  end
  ui.same_line()
  if ui.button("Rest (heal 1)", {
    width = 205, enabled = not busy and hurt,
  }) then
    do_action("rest")
  end
  ui.same_line()
  if ui.button("Forage", { width = 205, enabled = not busy }) then
    do_action("forage")
  end

  if busy then
    ui.at(20, ACTIONS_Y + 66)
    ui.label("(walking...)", { color = "#b89868", size = 12 })
  elseif not alive then
    ui.at(20, ACTIONS_Y + 66)
    ui.label("(Everyone is exhausted)",
      { color = "#b89868", size = 12 })
  elseif game.candies <= 0 then
    ui.at(20, ACTIONS_Y + 66)
    ui.label("No candy left — walk, forage, or trade for more.",
      { color = "#b89868", size = 12 })
  else
    ui.at(20, ACTIONS_Y + 66)
    ui.label("Run uses 1 candy and " .. run_cost
      .. " hunger · band-aids patch running trips",
      { color = "#b89868", size = 12 })
  end
end

-- ============================================================================
-- DRAWING: SCENE
-- ============================================================================

local function draw_scene()
  local s = game.scene
  local w, h = SCENE_W, SCENE_H
  local x = (CANVAS_W - w) / 2
  local slide = 1 - math.min(1, game.anim.scene_t / 0.18)
  local y = 135 + slide * 40

  ui.begin_panel(x, y, w, h)

  pen("#d9722a")
  fullrectangle(x + 6, y + 6, w - 12, 44)
  pen("#b85818")
  fullrectangle(x + 6, y + 48, w - 12, 2)

  text.draw(s.title, x + 20, y + 16,
    { size = 20, weight = 700, color = "#f8ecc8" })

  ui.at(x + 18, y + 64)

  local chars = math.floor(game.anim.scene_t * 100)
  local shown = ""
  if chars > 0 then
    -- Measure the reveal in characters, not bytes: cutting a multibyte
    -- character in half makes text.measure reject the string.
    local stop = utf8.offset(s.text, chars + 1)
    shown = stop and s.text:sub(1, stop - 1) or s.text
  end
  ui.label(shown, { size = 15 })
  ui.spacing(18)

  if s.phase == "choices" then
    local ready = game.anim.scene_t >= 0.15
    for _, choice in ipairs(s.choices) do
      if ui.button(choice.label, {
        enabled = choice.enabled ~= false and ready,
        width = w - 32,
      }) then
        sfx("click")
        local result = choice.effect()
        if result and result ~= "" then
          s.result_text = result
          s.phase = "result"
          game.anim.scene_result_t = 0
        else
          -- Nothing to report (flavor moments, foraging): close the scene
          -- right away instead of showing an empty result and a second
          -- Continue the player has to press for no visible effect.
          resolve_scene()
        end
        break
      end
    end
  elseif s.phase == "result" then
    local rt = game.anim.scene_result_t
    if s.result_text and s.result_text ~= "" then
      ui.label(s.result_text, { color = ui.theme.accent, weight = 700 })
      ui.spacing(14)
    end
    if ui.button("Continue", {
      width = w - 32,
      enabled = rt >= 0.12,
      size = 16,
    }) then
      sfx("click")
      resolve_scene()
    end
  end

  ui.end_panel()
end

-- ============================================================================
-- DRAWING: OAK CLIMB
-- ============================================================================

function climb.time_progress()
  local progress = 0
  if game.dinner_time and game.dinner_time > START_TIME then
    progress = (game.anim.display_time - START_TIME) /
      (game.dinner_time - START_TIME)
  end
  return math.max(0, math.min(1, progress))
end

function climb.center_text(str, y, size, color, weight)
  local opts = { size = size, weight = weight, color = color }
  local w = text.measure(str, opts)
  local x = (CANVAS_W - w) / 2
  text.draw(str, x + 2, y + 2,
    { size = size, weight = weight, color = "#1a1008" })
  text.draw(str, x, y, opts)
end

function climb.draw_center_banner(title, sub, color)
  local tw = text.measure(title, { size = 38, weight = 900 })
  local sw = sub and text.measure(sub, { size = 13 }) or 0
  local w = math.max(tw, sw) + 60
  local x = (CANVAS_W - w) / 2
  local h = sub and 84 or 62
  pen("#2a1a0a")
  fullrectangle(x, 150, w, h)
  pen("#8a5a2a")
  rectangle(x, 150, w, h)
  climb.center_text(title, 158, 38, color or "#fff8e8", 900)
  if sub then climb.center_text(sub, 205, 13, "#ffe0b0") end
end

function climb.draw_canopy()
  local sway = math.sin(game.anim.t * 1.2) * 4
  local colors = { "#2d5a2d", "#3a7a3a", "#4a9a4a" }
  local spots = {
    { 0, 60, 90 }, { 120, 30, 70 }, { 240, 55, 80 }, { 360, 25, 75 },
    { 500, 50, 85 }, { 640, 30, 70 }, { 780, 60, 95 }, { 880, 40, 75 },
    { 60, 150, 60 }, { 860, 150, 65 },
  }
  for i, s in ipairs(spots) do
    fullcircle(s[1] + sway, HEADER_H + s[2], s[3], colors[(i % 3) + 1])
  end
end

function climb.draw_branch(c, i)
  local b = c.branches[i]
  local x, y = climb.pad_pos(c, i)
  if not x or y < HEADER_H - 60 or y > CANVAS_H + 60 then return end

  local summit = (i == CLIMB.BRANCHES)
  local leaf_sway = math.sin(c.t * 1.4 + i * 0.8) * 3
  if summit then
    pen("#8a5a2a")
    fullrectangle(x - 60, y - 4, 120, 12)
    pen("#6d4a2a")
    fullrectangle(x - 52, y + 8, 104, 8)
    for _, sx in ipairs({ -48, -24, 0, 24, 48 }) do
      fullcircle(x + sx, y - 14 + leaf_sway, 20, "#2d5a2d")
      fullcircle(x + sx + 6, y - 20 + leaf_sway, 14, "#4a9a4a")
    end
  else
    pen("#6d4a2a", 8)
    line(CLIMB.TRUNK_X, y + 8, x, y)
    pen("#8a5a2a", 2)
    line(CLIMB.TRUNK_X, y + 2, x, y - 6)

    fullcircle(x + 8 * b.side, y - 10 + leaf_sway, 16,
      (i % 3 == 0) and "#2d5a2d" or "#3a7a3a")
    fullcircle(x - 6 * b.side, y - 14 + leaf_sway, 12, "#4a9a4a")
    fullcircle(x + 18 * b.side, y - 4 + leaf_sway, 10, "#2d5a2d")

    fullcircle(x, y, CLIMB.PAD_R, "#8a5a2a")
    fullcircle(x, y, CLIMB.PAD_R - 4, "#c9a76a")
  end

  if b.has_acorn and not b.taken then
    pen("#6d4a2a")
    fullrectangle(x - 5, y - 9, 10, 4)
    fullcircle(x, y - 3, 4, "#b07a3a")
    line(x, y - 12, x, y - 9)
  end

  if i == c.branch + 1 and c.phase == "climb" then
    local glow = c.glow_t >= 0
      and (c.glow_t % CLIMB.GLOW_PERIOD) < climb.glow_window()
    if glow then
      for r = 1, 3 do
        pen("#fff59d", 3)
        circle(x, y, CLIMB.PAD_R + r * 5)
      end
    else
      pen("#b89868", 2)
      circle(x, y, CLIMB.PAD_R + 4)
    end
    pen(glow and "#fff59d" or "#ffe066", 3)
    line(x + b.side * 22, y - 8, x + b.side * 30, y)
    line(x + b.side * 22, y + 8, x + b.side * 30, y)
  end

  if summit then
    text.draw("TOP", x - 15, y - 46,
      { size = 12, weight = 900, color = "#ffe066" })
  end
end

function climb.climber_pos(c)
  if c.hop then
    local a = math.min(1, c.hop.t / c.hop.dur)
    local e = a * a * (3 - 2 * a)
    local ax, ay = climb.pad_pos(c, c.hop.from)
    local bx, by = climb.pad_pos(c, c.hop.to)
    if not ax or not bx then return CLIMB.TRUNK_X, CLIMB.ANCHOR_Y, "idle" end
    return ax + (bx - ax) * e,
      ay + (by - ay) * e - math.sin(a * math.pi) * 26, "hop"
  end
  local x, y = climb.pad_pos(c, c.branch)
  if not x then return CLIMB.TRUNK_X, CLIMB.ANCHOR_Y, "idle" end
  if c.branch >= CLIMB.BRANCHES then return x, y, "summit" end
  return x, y, (c.stun > 0) and "slip" or "idle"
end

function climb.draw_climber(c, x, y, pose)
  local kid = c.climber
  local color = (kid and kid.color) or "#e91e63"
  local skin = "#f4c99a"
  local hair = "#3a2a15"
  local swing = math.sin(c.t * 7) * 3
  local bob = math.sin(c.t * 5) * 1

  if pose == "slip" then
    pen(skin, 3)
    line(x, y, x - 8 + swing, y + 16)
    line(x, y, x + 10 - swing, y + 12)
    pen(color)
    fullrectangle(x - 5, y + 23, 10, 13)
    fullcircle(x, y + 16, 7, skin)
    fullcircle(x, y + 12, 6, hair)
    pen(color, 3)
    line(x - 3, y + 36, x - 9 + swing, y + 50)
    line(x + 3, y + 36, x + 9 - swing, y + 46)
  elseif pose == "summit" then
    local cheer = math.sin(c.t * 4) * 3
    pen(skin, 3)
    line(x - 5, y - 24, x - 14, y - 36 + cheer)
    line(x + 5, y - 24, x + 14, y - 36 - cheer)
    pen(color)
    fullrectangle(x - 5, y - 25, 10, 15)
    fullcircle(x, y - 31, 7, skin)
    fullcircle(x, y - 36, 6, hair)
    fullcircle(x - 3, y - 31, 1, "#000000")
    fullcircle(x + 3, y - 31, 1, "#000000")
    pen(color, 3)
    line(x - 3, y - 10, x - 6, y - 2)
    line(x + 3, y - 10, x + 6, y - 2)
  else
    pen(skin, 3)
    line(x, y, x - 7, y + 16)
    line(x, y, x + 7, y + 16)
    fullcircle(x, y + 17 + bob, 7, skin)
    fullcircle(x, y + 12 + bob, 6, hair)
    fullcircle(x - 3, y + 17 + bob, 1, "#000000")
    fullcircle(x + 3, y + 17 + bob, 1, "#000000")
    pen(color)
    fullrectangle(x - 5, y + 24 + bob, 10, 13)
    pen(color, 3)
    line(x - 3, y + 37 + bob, x - 9 + swing, y + 50)
    line(x + 3, y + 37 + bob, x + 9 - swing, y + 48)
    pen("#5a3a1a")
    fullrectangle(x - 9, y + 26 + bob, 5, 9)
  end
end

function climb.draw_backdrop(c)
  local progress = climb.time_progress()
  draw_sky(progress, 0, CANVAS_H)

  local sun_x = 200 + progress * 520
  local sun_y = 90 + progress * progress * 150
  draw_sun(sun_x, sun_y, 26 + progress * 10, progress)
  draw_clouds(progress, c.t * 4 + c.cam_h * 3)

  local back = color_stops(HILL_BACK, progress)
  local front = color_stops(HILL_FRONT, progress)
  if c.cam_h > 2 then
    draw_hill_layer(566, 22, 0.008, c.cam_h * 6, back, CANVAS_H)
    draw_hill_layer(606, 18, 0.012, 100 + c.cam_h * 10, front, CANVAS_H)
  end

  -- From high up, the house and trail are tiny down in the valley.
  if c.cam_h > 20 then
    draw_house(760, 618)
    pen("#c9a76a", 3)
    line(760, 626, 812, 648)
    line(812, 648, 872, 638)
    pen("#3a7a3a")
    fullrectangle(688, 620, 4, 16)
    fullcircle(690, 618, 11, "#3a7a3a")
    fullcircle(684, 622, 8, "#4a9a4a")
  end

  local gy = CLIMB.ANCHOR_Y + 55 + c.cam_h * CLIMB.BRANCH_DY
  if gy < CANVAS_H + 40 then
    pen(color_stops(GRASS, progress))
    fullrectangle(0, gy, CANVAS_W, CANVAS_H - gy)
    pen(color_stops(TRAIL, progress))
    fullrectangle(0, gy + 14, CANVAS_W, 14)
    draw_house(110, gy + 18)
    local run_in = 0
    if c.phase == "arrive" then
      run_in = math.max(0, 1 - c.cine_t / 0.8) * 220
    end
    local offsets = { -24, 0, 24 }
    for i, kid in ipairs(game.kids) do
      if kid.hearts > 0 and kid ~= c.climber then
        draw_kid_sprite(180 + offsets[i] - run_in, gy + 18,
          kid, c.t, i * 1.7)
      end
    end
  end

  local top_y, bot_y = HEADER_H, CANVAS_H
  local steps = 26
  for i = 0, steps - 1 do
    local t0 = i / steps
    local t1 = (i + 1) / steps
    local y = top_y + (bot_y - top_y) * t0
    local h = (bot_y - top_y) / steps + 1
    local w = 30 + 26 * t1
    local sway = math.sin(c.t * 0.9 + t0 * 2.2) * 3
    pen("#6d4a2a")
    fullrectangle(CLIMB.TRUNK_X - w / 2 + sway, y, w, h)
  end
  pen("#5a3a1a", 2)
  local scroll = c.cam_h * CLIMB.BRANCH_DY
  for k = 0, 16 do
    local y = HEADER_H + k * 46 - (scroll % 46)
    line(CLIMB.TRUNK_X - 10, y, CLIMB.TRUNK_X - 5, y + 20)
    line(CLIMB.TRUNK_X + 5, y + 12, CLIMB.TRUNK_X + 10, y + 30)
  end

  local sx, sy = climb.pad_pos(c, 0)
  if sy and sy < CANVAS_H + 30 then
    pen("#8a5a2a")
    fullrectangle(sx - 46, sy - 4, 92, 10)
    pen("#6d4a2a")
    fullrectangle(sx - 40, sy + 6, 80, 6)
  end

  local first = math.max(1, math.floor(c.cam_h) - 2)
  local last = math.min(CLIMB.BRANCHES, math.ceil(c.cam_h) + 11)
  for i = first, last do
    climb.draw_branch(c, i)
  end

  if c.cam_h > CLIMB.BRANCHES - 14 then
    climb.draw_canopy()
  end

  if c.cam_h > 4 then
    pen("#3a2a15", 2)
    local bx = 180 + ((c.t * 18) % 460)
    line(bx - 7, 300, bx, 295)
    line(bx, 295, bx + 7, 300)
    line(bx + 46, 330, bx + 53, 325)
    line(bx + 53, 325, bx + 60, 330)
  end

  for _, p in ipairs(c.particles) do
    pen(p.color, 1)
    if p.kind == "dust" then
      fullcircle(p.x, p.y, p.size * (1 + p.t * 1.5), p.color)
    elseif p.kind == "leaf" then
      fullrectangle(p.x, p.y, p.size, p.size * 0.7)
    else
      fullcircle(p.x, p.y, p.size * 0.5, p.color)
    end
  end

  local cx, cy, pose = climb.climber_pos(c)
  climb.draw_climber(c, cx, cy, pose)
end

function climb.draw_hud(c)
  local bx, by, bw, bh = 24, 150, 14, 360
  pen("#3a2414")
  fullrectangle(bx - 3, by - 3, bw + 6, bh + 6)
  pen("#8a5a2a")
  fullrectangle(bx, by, bw, bh)
  local frac = math.max(0, math.min(1, c.branch / CLIMB.BRANCHES))
  pen("#8bc34a")
  fullrectangle(bx, by + bh * (1 - frac), bw, bh * frac + 1)
  for i = 0, 8 do
    local y = by + bh * i / 8
    pen("#6d4a2a", 1)
    line(bx - 2, y, bx + bw + 2, y)
  end
  text.draw("TOP", bx - 6, by - 18,
    { size = 10, weight = 700, color = "#f8ecc8" })
  text.draw(tostring(c.branch), bx - 5, by + bh + 8,
    { size = 12, weight = 700, color = "#f8ecc8" })

  pen("#2a1a0a")
  fullrectangle(56, 56, 190, 58)
  pen("#6d4a2a")
  fullrectangle(56, 112, 190, 2)
  pen("#b07a3a")
  fullcircle(74, 78, 7, "#b07a3a")
  pen("#6d4a2a")
  fullrectangle(67, 70, 14, 4)
  text.draw("×" .. c.acorns, 88, 68,
    { size = 16, weight = 700, color = "#f8ecc8" })
  if c.combo > 0 then
    text.draw("COMBO ×" .. c.combo, 88, 92,
      { size = 13, weight = 700, color = "#ffe066" })
  else
    text.draw("COMBO —", 88, 92,
      { size = 13, color = "#b89868" })
  end

  if c.banner and c.banner_t > 0 then
    local w = text.measure(c.banner, { size = 15, weight = 700 }) + 40
    local x = (CANVAS_W - w) / 2
    pen("#8a1f1f")
    fullrectangle(x, 54, w, 34)
    pen("#ff8a80")
    rectangle(x, 54, w, 34)
    text.draw(c.banner, x + 20, 61,
      { size = 15, weight = 700, color = "#fff0d0" })
  end

  if c.msg and c.msg_t > 0 then
    local w = text.measure(c.msg, { size = 14, weight = 700 }) + 30
    local x = (CANVAS_W - w) / 2
    pen("#2a1a0a")
    fullrectangle(x, 560, w, 26)
    text.draw(c.msg, x + 15, 565,
      { size = 14, weight = 700, color = "#ffe066" })
  end

  if c.phase == "climb" then
    local hint = "Left / Right or A / D to hop  ·  click a side  ·  time the glow"
    local w = text.measure(hint, { size = 12 })
    text.draw(hint, (CANVAS_W - w) / 2, 622,
      { size = 12, color = "#e8d0a0" })
  end

  if c.phase == "arrive" or c.phase == "climb" then
    local lock = "Head home unlocks at the top of the tree"
    local w = text.measure(lock, { size = 13, weight = 700 }) + 44
    local x = (CANVAS_W - w) / 2
    pen("#2a1a0a")
    fullrectangle(x, 592, w, 26)
    pen("#b89868", 2)
    rectangle(x + 14, 601, 10, 8)
    arc(x + 19, 601, 4, 180, 360)
    text.draw(lock, x + 32, 597,
      { size = 13, weight = 700, color = "#b89868" })
  end
end

function climb.draw_header(c)
  local remaining = math.max(0, game.dinner_time - game.time)
  local d = DIFFICULTIES[game.difficulty] or DIFFICULTIES.normal
  draw_header("Old Oak  ·  Height " .. math.min(c.branch, CLIMB.BRANCHES)
    .. "/" .. CLIMB.BRANCHES .. "  ·  Acorns " .. c.acorns
    .. "  ·  Dinner in " .. remaining .. "m  ·  " .. d.label)
end

function climb.draw_summit_panel(c)
  local x, y, w, h = 510, 90, 370, 430
  ui.begin_panel(x, y, w, h)
  text.draw("The Top of the Old Oak", x + 20, y + 14,
    { size = 21, weight = 700, color = ui.theme.text })
  ui.at(x + 20, y + 50)
  ui.label("Height " .. CLIMB.BRANCHES .. "/" .. CLIMB.BRANCHES
    .. "  ·  Acorns " .. c.acorns, { size = 13 })
  ui.label("Climb " .. string.format("%.1f", c.climb_seconds or 0)
    .. "s  ·  Best combo " .. c.best_combo, { size = 13 })
  if c.new_best_time then
    ui.colored_label("New fastest climb!", "#c55e1f",
      { size = 12, weight = 700 })
  end
  if c.second_wind then
    ui.colored_label("Second wind! " .. c.second_wind .. " +1 heart",
      "#4a8a3a", { size = 12 })
  end
  ui.separator()
  ui.label("One more? Each costs time:", { size = 13, weight = 700 })
  ui.spacing(4)

  for _, play in ipairs(CLIMB.PLAYS) do
    local used = c.played[play.id]
    local risky = game.time + play.mins >= game.dinner_time
    local label = play.label .. "  ·  " .. play.mins .. "m, +"
      .. play.acorns .. " acorn" .. (play.acorns > 1 and "s" or "")
    if risky then label = label .. "  LATE!" end
    if ui.button(label, { width = w - 40, size = 13, enabled = not used }) then
      climb.summit_play(c, play)
      ui.end_panel()
      return
    end
    if used then
      ui.colored_label("Already did that.", ui.theme.text_dim, { size = 11 })
    elseif risky then
      ui.colored_label("This would make you late for dinner!",
        "#ff5252", { size = 11 })
    end
  end

  ui.separator()
  local remaining = math.max(0, game.dinner_time - game.time)
  local line = "Dinner in " .. remaining .. " min  ·  walk home ~"
    .. CLIMB.EST_RETURN_MIN .. " min"
  if game.time + CLIMB.EST_RETURN_MIN >= game.dinner_time then
    ui.colored_label(line .. " — leave now!", "#ff5252", { size = 12 })
  else
    ui.label(line, { size = 12 })
  end
  ui.spacing(4)

  if ui.button("Head home — walk back before dinner",
      { width = w - 40, height = 38, size = 14 }) then
    climb.start_leave(c)
    ui.end_panel()
    return
  end

  ui.spacing(4)
  ui.colored_label("Acorns become snacks when you leave ("
    .. CLIMB.ACORNS_PER_SNACK .. " = 1, max +"
    .. CLIMB.MAX_SNACKS_FROM_ACORNS .. ").", ui.theme.text_dim, { size = 11 })
  ui.end_panel()
end

function climb.draw_leave(c)
  local progress = climb.time_progress()
  draw_sky(progress, 0, CANVAS_H)
  local gy = CANVAS_H - 74
  pen(color_stops(GRASS, progress))
  fullrectangle(0, gy, CANVAS_W, CANVAS_H - gy)
  pen(color_stops(TRAIL, progress))
  fullrectangle(0, gy + 14, CANVAS_W, 14)

  draw_house(110, gy + 18)
  pen("#3a7a3a")
  fullrectangle(818, gy - 40, 4, 40)
  fullcircle(820, gy - 52, 18, "#3a7a3a")
  fullcircle(810, gy - 46, 12, "#4a9a4a")

  pen("#6d4a2a")
  fullrectangle(CLIMB.TRUNK_X - 34, HEADER_H, 68, gy - HEADER_H)
  pen("#5a3a1a", 2)
  for k = 0, 12 do
    local y = HEADER_H + k * 44
    line(CLIMB.TRUNK_X - 12, y, CLIMB.TRUNK_X - 6, y + 20)
  end

  for i = 1, 10 do
    local lx = CLIMB.TRUNK_X + math.sin(c.t * 1.3 + i * 1.1) * 70
    local ly = HEADER_H + ((i * 57 + c.t * 40) % (gy - HEADER_H))
    pen((i % 2 == 0) and "#3a7a3a" or "#4a9a4a", 1)
    fullrectangle(lx, ly, 5, 3)
  end

  local t = math.min(1, c.cine_t / CLIMB.CINE.leave)
  local y = 150 + t * (gy - 210)
  climb.draw_climber(c, CLIMB.TRUNK_X + 30, y, "idle")

  if t > 0.65 then
    local d = (t - 0.65) / 0.35
    for i = 1, 6 do
      local a = i * 1.7
      fullcircle(CLIMB.TRUNK_X + math.cos(a) * 30,
        gy - 6 + math.sin(a) * 6, 5 + d * 26, "#c9a76a")
    end
  end

  for i, kid in ipairs(game.kids) do
    if kid.hearts > 0 and kid ~= c.climber then
      draw_kid_sprite(CLIMB.TRUNK_X + 90 - t * 210 + i * 22,
        gy + 14, kid, c.t, i * 1.7)
    end
  end

  climb.draw_center_banner("Down you go!",
    "Time to head home before dinner.", "#fff8e8")
end

function climb.draw_night_sky()
  local top, bot = "#141020", "#4a2438"
  local strips = 24
  local sh = CANVAS_H / strips
  for i = 0, strips - 1 do
    pen(lerp_color(top, bot, i / (strips - 1)))
    fullrectangle(0, i * sh, CANVAS_W, sh + 1)
  end
end

function climb.draw_late(c)
  climb.draw_night_sky()

  -- crescent moon
  pen("#fff8e8", 1)
  fullcircle(760, 92, 28, "#fff8e8")
  fullcircle(774, 84, 24, "#141020")

  pen("#fff8e8", 1)
  for i = 1, 60 do
    local x = (i * 137) % CANVAS_W
    local y = (i * 53) % 300
    local tw = 0.6 + 0.4 * math.sin(c.t * 2 + i)
    fullcircle(x, y, 0.7 + tw, "#fff8e8")
  end
  draw_hill_layer(520, 26, 0.008, 0, "#2a1a3a", CANVAS_H)
  draw_hill_layer(570, 20, 0.012, 100, "#1a1024", CANVAS_H)
  draw_oak(660, 610, 2.1, "#1a1010")

  pen("#2a1a24")
  fullrectangle(740, 566, 46, 30)
  for i = 0, 9 do
    local w = 56 * (i + 1) / 10
    fullrectangle(763 - w / 2, 546 + i * 2, w, 3)
  end
  pen("#ffd060")
  fullrectangle(750, 574, 8, 8)
  fullrectangle(768, 574, 8, 8)
  local pulse = 1 + math.sin(c.t * 4) * 0.15
  for r = 4, 1, -1 do
    fullcircle(772, 568, (5 + r * 4) * pulse, "#ffd060")
  end
  fullcircle(772, 568, 5, "#fff8e8")

  climb.center_text("It's dark. Dinner is over.", 110, 36, "#ffb0b0", 900)
  local line = (c.late_from == "summit")
    and "You played too long at the top of the Old Oak."
    or "You were still up the Old Oak when the sun went down."
  climb.center_text(line, 168, 16, "#fff0d0")
  climb.center_text("The porch light is on. Mom is not amused.",
    202, 13, "#d0b090")
end

function climb.draw()
  local c = game.climb
  if not c then return end

  if c.phase == "late" then
    climb.draw_late(c)
    return
  end

  if c.phase == "leave" then
    climb.draw_leave(c)
    climb.draw_hud(c)
    climb.draw_header(c)
    return
  end

  climb.draw_backdrop(c)
  if c.phase == "summit" then
    climb.draw_summit_panel(c)
    if c.phase ~= "summit" then return end
  elseif c.phase == "arrive" then
    climb.draw_center_banner("The Old Oak!",
      "The kids scramble up the trunk. Click or press a key to start.",
      "#fff8e8")
  elseif c.phase == "summit_cine" then
    climb.draw_center_banner("You made it to the top!",
      "The whole valley is below you.", "#ffe066")
  end
  climb.draw_hud(c)
  climb.draw_header(c)
end

-- ============================================================================
-- DRAWING: HELP PANEL
-- ============================================================================

local function draw_help()
  if game.help_return == "playing" or game.help_return == "scene" then
    draw_world()
    draw_header()
    draw_wood_table()
    draw_party()
    draw_supplies()
  elseif game.help_return == "climb" and game.climb then
    climb.draw_backdrop(game.climb)
    climb.draw_header(game.climb)
  else
    draw_sky(0.85, 0, CANVAS_H)
    draw_hill_layer(480, 30, 0.007, 0, "#4a3a5a", CANVAS_H)
    draw_hill_layer(540, 24, 0.011, 100, "#2a2030", CANVAS_H)
    draw_oak(700, 620, 2, "#2a1a0a")
  end

  local cx = CANVAS_W / 2
  local w, h = 660, 510
  local x, y = cx - w / 2, (CANVAS_H - h) / 2

  ui.begin_panel(x, y, w, h)

  text.draw("How to Play", x + 20, y + 16,
    { size = 22, weight = 700, color = ui.theme.text })
  ui.at(x + 20, y + 52)

  ui.label(table.concat({
    "GOAL: Reach the top of the Old Oak (mile 6), then walk home (mile 12) before dinner.",
    "",
    "ACTIONS (minutes)",
    "  Walk  +1 mi (" .. ACTION_TIME.walk .. ")      Run +2 mi, 1 candy, "
      .. #game.kids .. " hunger (" .. ACTION_TIME.run .. ")",
    "  Rest  heal 1 (" .. ACTION_TIME.rest .. ")    Forage supplies ("
      .. ACTION_TIME.forage .. ")",
    "  Candies fuel runs. Snacks refill hunger. Band-aids patch running trips.",
    "",
    "CLIMBING",
    "  Left/Right or A/D, or click a side. Hop when the next branch glows.",
    "  Perfect hops build combo and earn acorns. Wrong side slips (+12 min).",
    "  Waiting costs clock time. Head home is locked until you reach the top.",
    "  At the top, playing longer costs extra minutes.",
    "  Acorns become snacks when you leave (3 = 1, max +4).",
    "",
    "TIPS",
    "  · The clock ticks while you climb — don't linger.",
    "  · Dinner warnings at 60, 30, and 10 minutes. Past dinner = late.",
    "  · Running can trip on a branch: a band-aid is used, or a heart is lost.",
    "  · Walking past the oak or home wastes the extra mile.",
    "  · Harder settings bring a faster climb clock and more mishaps.",
    "",
    "Maya finds goodies. Leo is lucky. Waffles is loyal.",
  }, "\n"), { size = 12 })
  ui.spacing(14)

  if ui.button("Got it!", { width = w - 40, size = 16 }) then
    sfx("click")
    game.state = game.help_return or "title"
  end

  ui.end_panel()
end

-- ============================================================================
-- DRAWING: TEXT SHADOW HELPER
-- ============================================================================

local function draw_text_shadow(str, x, y, opts, shadow_color)
  local s = {}
  for k, v in pairs(opts) do s[k] = v end
  s.color = shadow_color or "#2a1a0a"
  text.draw(str, x + 3, y + 3, s)
  text.draw(str, x, y, opts)
end

-- ============================================================================
-- DRAWING: TITLE
-- ============================================================================

local function draw_title()
  draw_sky(0.85, 0, CANVAS_H)
  draw_sun(180, 420, 48, 0.85)
  draw_hill_layer(480, 30, 0.007, 0, "#4a3a5a", CANVAS_H)
  draw_hill_layer(540, 24, 0.011, 100, "#2a2030", CANVAS_H)
  draw_oak(700, 620, 2, "#2a1a0a")

  local cx = CANVAS_W / 2

  local tw = text.measure("TRAIL", { size = 80, weight = 900 })
  draw_text_shadow("TRAIL", cx - tw / 2, 60,
    { size = 80, weight = 900, color = "#fff8e8" }, "#2a1a0a")

  local sw = text.measure("To the Old Oak Tree", { size = 24 })
  draw_text_shadow("To the Old Oak Tree", cx - sw / 2, 155,
    { size = 24, weight = 700, color = "#fff8e8" }, "#2a1a0a")

  local lines = {
    "Three friends and a dog are walking to the Old Oak Tree.",
    "Climb to the top, then get home before dinner.",
    "",
    "Left/Right or A/D, or click a side. Hop when the branch glows.",
    "Perfect hops earn acorns; acorns become snacks.",
    "Candies fuel your runs; band-aids patch running trips.",
    "The clock runs while you climb — don't play too long!",
  }
  local line_h = 21
  local start_y = 205
  for i, line in ipairs(lines) do
    if line ~= "" then
      local lw = text.measure(line, { size = 14 })
      draw_text_shadow(line, cx - lw / 2, start_y + (i - 1) * line_h,
        { size = 14, color = "#fff0d0" }, "#2a1a0a")
    end
  end

  local best = get_best()
  local best_str
  if best.win_time then
    best_str = "Best time: " .. format_time(best.win_time)
    if (best.streak or 0) >= 2 then
      best_str = best_str .. "   ·   Streak: " .. best.streak
    end
  else
    best_str = "No best time yet — be the first!"
  end
  local bw = text.measure(best_str, { size = 14, weight = 700 })
  draw_text_shadow(best_str, cx - bw / 2, 355,
    { size = 14, weight = 700, color = "#ffe066" }, "#2a1a0a")

  local cb = climb.get_best()
  if cb.time or cb.acorns then
    local parts = {}
    if cb.time then
      parts[#parts + 1] = "Fastest climb: " .. string.format("%.1fs", cb.time)
    end
    if cb.acorns then
      parts[#parts + 1] = "Most acorns: " .. cb.acorns
    end
    local cbs = table.concat(parts, "   ·   ")
    local cbw = text.measure(cbs, { size = 12, weight = 700 })
    draw_text_shadow(cbs, cx - cbw / 2, 378,
      { size = 12, weight = 700, color = "#ffd060" }, "#2a1a0a")
  end

  local btn_y = 420
  local btn_w = 220
  local btn_h = 48
  local gap = 20
  local total_w = 3 * btn_w + 2 * gap
  local start_x = (CANVAS_W - total_w) / 2

  for i, id in ipairs(DIFFICULTY_ORDER) do
    local d = DIFFICULTIES[id]
    local bx = start_x + (i - 1) * (btn_w + gap)
    ui.at(bx, btn_y)
    local label = d.label .. " · " .. format_time(d.dinner)
    if ui.button(label, { width = btn_w, height = btn_h, size = 15 }) then
      start_game(id)
    end
  end

  local note = "Easier: later dinner, slower climb  ·  Harder: earlier dinner, faster climb, more mishaps"
  local nw = text.measure(note, { size = 11 })
  local nx = cx - nw / 2
  local ny = btn_y + btn_h + 14
  pen("#2a1a0a")
  fullrectangle(nx - 12, ny - 5, nw + 24, 24)
  text.draw(note, nx, ny, { size = 11, color = "#ffe0b0" })
end

-- ============================================================================
-- DRAWING: END SCREENS
-- ============================================================================

local function draw_confetti()
  for i = 1, 40 do
    local t = game.anim.t
    local x = (i * 137.5 - t * 50 * (1 + (i % 3))) % CANVAS_W
    if x < 0 then x = x + CANVAS_W end
    local y = (t * (60 + (i % 5) * 18) + i * 57) % (CANVAS_H + 30) - 15
    if y < 0 then y = y + CANVAS_H + 30 end
    pen(CONFETTI_COLORS[(i % 5) + 1])
    fullrectangle(x, y, 6, 6)
  end
end

local function draw_end()
  record_result()

  local cx = CANVAS_W / 2
  local win = game.state == "win"

  if not win and game.lose_reason == "late_tree" then
    climb.draw_night_sky()
  else
    draw_sky(win and 0.15 or 1.0, 0, CANVAS_H)
  end
  local back = win and "#5a7a4a" or "#3a2a4a"
  local front = win and "#4a6a3a" or "#2a1a3a"
  draw_hill_layer(500, 28, 0.007, 0, back, CANVAS_H)
  draw_hill_layer(560, 22, 0.011, 100, front, CANVAS_H)

  if win then
    draw_confetti()
    local tw = text.measure("You Made It Home!", { size = 42, weight = 900 })
    draw_text_shadow("You Made It Home!", cx - tw / 2, 90,
      { size = 42, weight = 900, color = "#fff8e8" }, "#2a1a0a")
    local line = "Dinner is on the table. You're just in time!"
    local lw = text.measure(line, { size = 17 })
    draw_text_shadow(line, cx - lw / 2, 160,
      { size = 17, color = "#fff0d0" }, "#2a1a0a")
  else
    local tw = text.measure("In Trouble!", { size = 42, weight = 900 })
    draw_text_shadow("In Trouble!", cx - tw / 2, 90,
      { size = 42, weight = 900, color = "#ffb0b0" }, "#2a1a0a")
    local reasons = {
      dinner = "It's dinner time and you're still on the trail!",
      late_tree = "Dinner is over and you're still at the Old Oak.",
      exhausted = "Everyone's sitting on a log.",
    }
    local reason = reasons[game.lose_reason] or reasons.exhausted
    local rw = text.measure(reason, { size = 17 })
    draw_text_shadow(reason, cx - rw / 2, 160,
      { size = 17, color = "#fff0d0" }, "#2a1a0a")
  end

  local d = DIFFICULTIES[game.difficulty] or DIFFICULTIES.normal
  local stat_lines = {
    "Difficulty: " .. d.label,
    "Miles traveled: " .. game.miles,
    "Time: " .. format_time(game.time),
    "Turns: " .. game.turns,
    "Candies: " .. game.candies .. "   Snacks: " .. game.snacks ..
      "   Band-aids: " .. game.band_aids,
  }
  local cr = game.climb_result
  if cr then
    stat_lines[#stat_lines + 1] = "Acorns: " .. cr.acorns
      .. "   Best combo: " .. cr.combo
      .. "   Climb: " .. string.format("%.1fs", cr.seconds or 0)
  end
  local stats = table.concat(stat_lines, "\n")
  local stw = text.measure(stats, { size = 14 })
  draw_text_shadow(stats, cx - stw / 2, 232,
    { size = 14, color = "#fff0d0" }, "#2a1a0a")

  local best = get_best()
  local best_parts = {}
  if best.win_time then
    best_parts[#best_parts + 1] = "Best time: " .. format_time(best.win_time)
  else
    best_parts[#best_parts + 1] = "No best time yet"
  end
  local cb = climb.get_best()
  if cb.time then
    best_parts[#best_parts + 1] = "Fastest climb: "
      .. string.format("%.1fs", cb.time)
  end
  if cb.acorns then
    best_parts[#best_parts + 1] = "Most acorns: " .. cb.acorns
  end
  local best_line = table.concat(best_parts, "   ·   ")
  local blw = text.measure(best_line, { size = 14, weight = 700 })
  draw_text_shadow(best_line, cx - blw / 2, 362,
    { size = 14, weight = 700, color = "#ffe066" }, "#2a1a0a")

  if game.is_new_best then
    local nb = "★ NEW BEST! ★"
    local nw = text.measure(nb, { size = 26, weight = 900 })
    local pulse = 1 + math.sin(game.anim.t * 6) * 0.06
    draw_text_shadow(nb, cx - nw / 2, 398,
      { size = 26 * pulse, weight = 900, color = "#ffe066" }, "#2a1a0a")
  end

  ui.at(cx - 120, 470)
  if ui.button("Play Again", { width = 240, height = 48, size = 18 }) then
    start_game(game.difficulty or "normal")
  end
end

-- ============================================================================
-- DRAWING: POPUPS & FLASH
-- ============================================================================

local function draw_popups()
  for _, p in ipairs(game.anim.popups) do
    local k = p.t / p.life
    local y = p.y - k * 26
    text.draw(p.text, p.x + 1, y + 1,
      { size = 13, weight = 700, color = "#2a1a0a" })
    text.draw(p.text, p.x, y,
      { size = 13, weight = 700, color = p.color })
  end
end

local function draw_flash()
  local f = game.anim.flash
  if f <= 0 then return end
  local t = math.min(1, f) * 36
  pen("#ff5252")
  fullrectangle(0, 0, CANVAS_W, t)
  fullrectangle(0, CANVAS_H - t, CANVAS_W, t)
  fullrectangle(0, 0, t, CANVAS_H)
  fullrectangle(CANVAS_W - t, 0, t, CANVAS_H)
end

-- ============================================================================
-- EFFECTIVE DRAW STATE (accounts for animation gates)
-- ============================================================================

local function effective_state()
  if game.anim.moving then
    if game.state == "win" or game.state == "lose" then
      return "playing"
    end
  end
  return game.state
end

-- ============================================================================
-- MAIN LOOP
-- ============================================================================

local function main()
  pcall(function() math.randomseed(os.time()) end)
  canvas.reset(CANVAS_W, CANVAS_H)
  flipon(60)
  ui.init()

  music_state.enabled = get_setting("music_enabled")
  -- Older builds stored a 0..100 volume; keep saved values usable.
  music_state.volume  = math.max(0, math.min(1,
    tonumber(get_setting("music_volume")) or 0.75))

  game = new_game(get_setting("difficulty"))

  init_sound()
  init_music()
  build_menus()

  local dt = 1 / 60
  while true do
    ui.frame()
    update_anim(dt)
    if game.state == "climb" then climb.update(dt) end
    clear("#5a3a2a")

    local st = effective_state()
    if st == "title" then
      draw_title()
    elseif st == "playing" then
      draw_world()
      draw_header()
      draw_wood_table()
      draw_party()
      draw_supplies()
      draw_actions()
      draw_popups()
      draw_flash()
    elseif st == "scene" then
      draw_world()
      draw_header()
      draw_wood_table()
      draw_party()
      draw_supplies()
      draw_scene()
      draw_popups()
      draw_flash()
    elseif st == "climb" then
      climb.draw()
    elseif st == "help" then
      draw_help()
    elseif st == "win" or st == "lose" then
      draw_end()
    end

    ui.end_frame()
    flip()
  end
end

main()